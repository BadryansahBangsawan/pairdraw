//! The play runtime of `packages/core/src/prototype/` that needs no editor: hit testing
//! (`hit.ts`), scroll offsets (`scroll.ts`), reactions an instance inherits (`reactions.ts`) and
//! the start-frame pick (`session.ts`), over the Rust scene graph.

use std::collections::{HashMap, HashSet};

use scene_graph::scene::Graph;

pub use crate::port::rt::Vector;
use scene_graph::types::{JsString, PrototypeReaction, PrototypeTriggerType, SceneNode};

/// `node.type` as its name.
pub fn kind(node: &SceneNode) -> &'static str {
    node.type_.value().map_or("", |t| t.as_str())
}

/// `node.id`.
pub fn node_id(node: &SceneNode) -> JsString {
    node.id.value().cloned().unwrap_or_default()
}

/// `node.parentId` when truthy.
pub fn parent_node_id(node: &SceneNode) -> Option<JsString> {
    match &node.parent_id {
        scene_graph::types::Field::Value(Some(p)) if !p.0.is_empty() => Some(p.clone()),
        _ => None,
    }
}

/// `node.childIds`.
pub fn child_ids(node: &SceneNode) -> &[JsString] {
    node.child_ids.value().map_or(&[], Vec::as_slice)
}

/// `sameReaction(a, b)` on two typed reactions: equal field by field, whatever their ids.
pub fn same_reaction_pair(a: &PrototypeReaction, b: &PrototypeReaction) -> bool {
    a.trigger == b.trigger && a.actions == b.actions
}

// --- reactions.ts -------------------------------------------------------------------------------

/// `effectiveReactions(graph, node)`: a layer's reactions with the ones it inherits.
pub fn effective_reactions(graph: &Graph, node: &SceneNode) -> Vec<PrototypeReaction> {
    reactions_with_inherited(node, &inherited_reactions(graph, node))
}

/// `reactionsWithInherited(node, inherited)`: the inherited reactions run unless the layer
/// overrides their trigger; a reaction the layer holds under a main's id gives way to the main's.
pub fn reactions_with_inherited(
    node: &SceneNode,
    inherited: &[PrototypeReaction],
) -> Vec<PrototypeReaction> {
    let own = node
        .prototype_reactions
        .value()
        .map_or(&[][..], Vec::as_slice);
    if inherited.is_empty() {
        return own.to_vec();
    }
    let kept: Vec<PrototypeReaction> = own
        .iter()
        .filter(|reaction| !inherited.iter().any(|main| main.id == reaction.id))
        .cloned()
        .collect();
    let mut out = kept.clone();
    for reaction in inherited {
        if !kept
            .iter()
            .any(|mine| mine.trigger.type_ == reaction.trigger.type_)
        {
            out.push(reaction.clone());
        }
    }
    out
}

fn inherited_reactions(graph: &Graph, node: &SceneNode) -> Vec<PrototypeReaction> {
    if kind(node) == "INSTANCE" {
        return graph
            .instance_main_component(&node_id(node))
            .and_then(|id| graph.node(&id))
            .and_then(|main| main.prototype_reactions.value().cloned())
            .unwrap_or_default();
    }
    match component_layer(graph, node) {
        Some(source) if node_id(&source) != node_id(node) => source
            .prototype_reactions
            .value()
            .cloned()
            .unwrap_or_default(),
        _ => Vec::new(),
    }
}

/// `componentLayer(graph, node)`: the main layer a copy stands for, through nested instances.
pub fn component_layer(graph: &Graph, node: &SceneNode) -> Option<SceneNode> {
    follow_component_layer(graph, node, &mut |graph, instance, copy| {
        copied_source(graph, instance, copy)
    })
}

/// `componentLayerResolver(graph)`: reads each instance's copy-to-main map once.
pub struct ComponentLayerResolver {
    sources_by_instance: HashMap<JsString, HashMap<JsString, SceneNode>>,
    resolved: HashMap<JsString, Option<SceneNode>>,
}

impl ComponentLayerResolver {
    pub fn new() -> Self {
        Self {
            sources_by_instance: HashMap::new(),
            resolved: HashMap::new(),
        }
    }

    /// The component layer `node` stands for.
    pub fn resolve(&mut self, graph: &Graph, node: &SceneNode) -> Option<SceneNode> {
        let id = node_id(node);
        if let Some(known) = self.resolved.get(&id) {
            return known.clone();
        }
        let Self {
            sources_by_instance,
            ..
        } = self;
        let layer = follow_component_layer(graph, node, &mut |graph, instance, copy| {
            sources_by_instance
                .entry(node_id(instance))
                .or_insert_with(|| instance_sources(graph, instance))
                .get(copy)
                .cloned()
        });
        self.resolved.insert(id, layer.clone());
        layer
    }
}

impl Default for ComponentLayerResolver {
    fn default() -> Self {
        Self::new()
    }
}

fn instance_sources(graph: &Graph, instance: &SceneNode) -> HashMap<JsString, SceneNode> {
    let mut sources = HashMap::new();
    let _ = graph.walk_instance_sources(
        &node_id(instance),
        &mut |source, copy| {
            if let Some(node) = graph.node(source) {
                sources.insert(copy.clone(), node.clone());
            }
            true
        },
        true,
    );
    sources
}

fn follow_component_layer(
    graph: &Graph,
    node: &SceneNode,
    source_of: &mut dyn FnMut(&Graph, &SceneNode, &JsString) -> Option<SceneNode>,
) -> Option<SceneNode> {
    let mut seen: HashSet<JsString> = HashSet::new();
    let mut current = node.clone();
    loop {
        let id = node_id(&current);
        if !seen.insert(id.clone()) {
            return None;
        }
        let owner = parent_node_id(&current).and_then(|p| graph.find_instance_ancestor(&p));
        let Some(owner) = owner else {
            return Some(current);
        };
        let instance = graph.node(&owner)?;
        graph.instance_main_component(&owner)?;
        let source = source_of(graph, instance, &id)?;
        if node_id(&source) == id {
            return None;
        }
        current = source;
    }
}

fn copied_source(graph: &Graph, instance: &SceneNode, copy_id: &JsString) -> Option<SceneNode> {
    let mut found = None;
    let _ = graph.walk_instance_sources(
        &node_id(instance),
        &mut |source, copy| {
            if copy != copy_id {
                return true;
            }
            found = graph.node(source).cloned();
            false
        },
        true,
    );
    found
}

/// `withoutInheritedCopies(own, previousMain)`: the instance's own reactions without the copies
/// of the main's, under one of its ids or equal to one.
pub fn without_inherited_copies(
    own: &[PrototypeReaction],
    previous_main: Option<&SceneNode>,
) -> Vec<PrototypeReaction> {
    let inherited = previous_main
        .and_then(|main| main.prototype_reactions.value().cloned())
        .unwrap_or_default();
    own.iter()
        .filter(|reaction| {
            !inherited
                .iter()
                .any(|main| main.id == reaction.id || same_reaction_pair(main, reaction))
        })
        .cloned()
        .collect()
}

// --- scroll.ts ----------------------------------------------------------------------------------

const NO_SCROLL: Vector = Vector { x: 0.0, y: 0.0 };

/// `scrollsInPlay(node)`: a frame, component or instance with overflow scrolling that clips and
/// is not rotated.
pub fn scrolls_in_play(node: &SceneNode) -> bool {
    use scene_graph::types::OverflowDirection;
    matches!(kind(node), "FRAME" | "COMPONENT" | "INSTANCE")
        && !matches!(
            node.overflow_direction,
            scene_graph::types::Field::Absent
                | scene_graph::types::Field::Value(OverflowDirection::None)
        )
        && node.clips_content.value().copied() == Some(true)
        && node.rotation.value().copied().unwrap_or(0.0) == 0.0
}

/// `scrollRange(graph, nodeId)`: how far play may scroll a frame's content.
pub fn scroll_range(graph: &Graph, node_id: &JsString) -> Vector {
    use scene_graph::types::{Field, LayoutMode, OverflowDirection};
    let Some(node) = graph.node(node_id) else {
        return NO_SCROLL;
    };
    if !scrolls_in_play(node) {
        return NO_SCROLL;
    }
    let frame = graph.axis_aligned_world_bounds(node);
    let mut right: f64 = 0.0;
    let mut bottom: f64 = 0.0;
    for child in graph.get_children(node_id) {
        let Some(child) = graph.node(&child) else {
            continue;
        };
        if child.visible.value().copied() != Some(true) {
            continue;
        }
        let bounds = graph.axis_aligned_world_bounds(child);
        let child_right = bounds.x + bounds.width - frame.x;
        let child_bottom = bounds.y + bounds.height - frame.y;
        if child_right > right {
            right = child_right;
        }
        if child_bottom > bottom {
            bottom = child_bottom;
        }
    }
    let flows = !matches!(
        node.layout_mode,
        Field::Absent | Field::Value(LayoutMode::None)
    );
    let overflow = node.overflow_direction.value().copied();
    let horizontal = matches!(
        overflow,
        Some(OverflowDirection::Horizontal | OverflowDirection::Both)
    );
    let vertical = matches!(
        overflow,
        Some(OverflowDirection::Vertical | OverflowDirection::Both)
    );
    let padding_right = if flows {
        node.padding_right.value().copied().unwrap_or(0.0)
    } else {
        0.0
    };
    let padding_bottom = if flows {
        node.padding_bottom.value().copied().unwrap_or(0.0)
    } else {
        0.0
    };
    Vector {
        x: if horizontal {
            (right + padding_right - frame.width).max(0.0)
        } else {
            0.0
        },
        y: if vertical {
            (bottom + padding_bottom - frame.height).max(0.0)
        } else {
            0.0
        },
    }
}

fn clamp(value: f64, low: f64, high: f64) -> f64 {
    if value.is_nan() {
        f64::NAN
    } else if value < low {
        low
    } else if value > high {
        high
    } else {
        value
    }
}

/// `scrollAlong(graph, scroll, path, dx, dy)`: scrolls along a pointer's path, innermost first,
/// and returns what none of them could take.
pub fn scroll_along(
    graph: &Graph,
    scroll: &mut HashMap<JsString, Vector>,
    path: &[JsString],
    dx: f64,
    dy: f64,
) -> Vector {
    let mut rest = Vector { x: dx, y: dy };
    for id in path.iter().rev() {
        if rest.x == 0.0 && rest.y == 0.0 {
            break;
        }
        let range = scroll_range(graph, id);
        if range.x == 0.0 && range.y == 0.0 {
            continue;
        }
        let current = scroll.get(id).copied().unwrap_or(NO_SCROLL);
        let next = Vector {
            x: clamp(current.x + rest.x, 0.0, range.x),
            y: clamp(current.y + rest.y, 0.0, range.y),
        };
        rest.x -= next.x - current.x;
        rest.y -= next.y - current.y;
        scroll.insert(id.clone(), next);
    }
    rest
}

/// `clampScroll(graph, scroll)`: keeps every offset within its frame's range.
pub fn clamp_scroll(graph: &Graph, scroll: &mut HashMap<JsString, Vector>) {
    for (id, offset) in scroll.iter_mut() {
        if graph.node(id).is_none() {
            continue;
        }
        let range = scroll_range(graph, id);
        offset.x = offset.x.min(range.x);
        offset.y = offset.y.min(range.y);
    }
}

/// One frame a Scroll to moved (`ScrollChange`).
#[derive(Clone, Debug, PartialEq)]
pub struct ScrollChange {
    pub id: JsString,
    pub from: Vector,
    pub to: Vector,
}

/// `scrollIntoView(graph, scroll, rootId, targetId)`: scrolls every frame around a layer so it
/// meets each one's top left, and returns the frames it moved and where the layer is drawn now.
pub fn scroll_into_view(
    graph: &Graph,
    scroll: &mut HashMap<JsString, Vector>,
    root_id: &JsString,
    target_id: &JsString,
) -> (Vec<ScrollChange>, Option<Vector>) {
    let Some(target) = graph.node(target_id) else {
        return (Vec::new(), None);
    };
    if target_id == root_id || !graph.is_descendant(target_id, root_id) {
        return (Vec::new(), None);
    }
    let place = graph.axis_aligned_world_bounds(target);
    let mut scrolled = Vec::new();
    let (mut shift_x, mut shift_y) = (0.0, 0.0);
    let start = parent_node_id(target).unwrap_or_else(|| root_id.clone());
    let mut result = (Vec::new(), None);
    let _ = graph.closest(&start, &mut |graph, frame| {
        let frame_id = node_id(frame);
        let range = scroll_range(graph, &frame_id);
        if range.x > 0.0 || range.y > 0.0 {
            let box_ = graph.axis_aligned_world_bounds(frame);
            let from = scroll.get(&frame_id).copied().unwrap_or(NO_SCROLL);
            let to = Vector {
                x: clamp(place.x - shift_x - box_.x, 0.0, range.x),
                y: clamp(place.y - shift_y - box_.y, 0.0, range.y),
            };
            scroll.insert(frame_id.clone(), to);
            scrolled.push(ScrollChange {
                id: frame_id.clone(),
                from,
                to,
            });
            shift_x += to.x;
            shift_y += to.y;
        }
        if frame_id == *root_id {
            result = (
                scrolled.clone(),
                Some(Vector {
                    x: place.x - shift_x,
                    y: place.y - shift_y,
                }),
            );
        }
        Ok(frame_id == *root_id)
    });
    if result.1.is_none() {
        (
            scrolled,
            Some(Vector {
                x: place.x - shift_x,
                y: place.y - shift_y,
            }),
        )
    } else {
        result
    }
}

fn scroll_shift(node: &SceneNode, scroll: Option<Vector>, axis: usize) -> f64 {
    use scene_graph::types::ScrollBehavior;
    let Some(scroll) = scroll else {
        return 0.0;
    };
    let behavior = node.scroll_behavior.value().copied();
    if behavior == Some(ScrollBehavior::Scrolls) {
        return 0.0;
    }
    let (offset, position) = if axis == 0 {
        (scroll.x, node.x.value().copied().unwrap_or(f64::NAN))
    } else {
        (scroll.y, node.y.value().copied().unwrap_or(f64::NAN))
    };
    if behavior == Some(ScrollBehavior::Fixed) {
        return offset;
    }
    (offset - position).max(0.0)
}

/// `scrollShiftX(node, scroll)`.
pub fn scroll_shift_x(node: &SceneNode, scroll: Option<Vector>) -> f64 {
    scroll_shift(node, scroll, 0)
}

/// `scrollShiftY(node, scroll)`.
pub fn scroll_shift_y(node: &SceneNode, scroll: Option<Vector>) -> f64 {
    scroll_shift(node, scroll, 1)
}

/// `liftedChildIds(graph, childIds, scroll)`: children in drawing order, fixed and sticky ones
/// above the scrolling content unless a mask run holds them.
pub fn lifted_child_ids(
    graph: &Graph,
    child_ids_in: &[JsString],
    scroll: Option<Vector>,
) -> Vec<JsString> {
    use scene_graph::types::ScrollBehavior;
    if scroll.is_none() {
        return child_ids_in.to_vec();
    }
    let nodes: Vec<Option<&SceneNode>> = child_ids_in.iter().map(|id| graph.node(id)).collect();
    let lifts: Vec<bool> = nodes
        .iter()
        .map(|node| {
            node.is_some_and(|n| {
                n.is_mask.value().copied() != Some(true)
                    && n.scroll_behavior.value().copied() != Some(ScrollBehavior::Scrolls)
            })
        })
        .collect();
    if !lifts.iter().any(|l| *l) {
        return child_ids_in.to_vec();
    }
    let mut masked = false;
    let lift: Vec<bool> = nodes
        .iter()
        .zip(&lifts)
        .map(|(node, lifts)| {
            if node.is_some_and(|n| n.is_mask.value().copied() == Some(true)) {
                masked = true;
            }
            *lifts && !masked
        })
        .collect();
    let mut scrolling = Vec::new();
    let mut staying = Vec::new();
    for (index, id) in child_ids_in.iter().enumerate() {
        if lift.get(index).copied().unwrap_or(false) {
            staying.push(id.clone());
        } else {
            scrolling.push(id.clone());
        }
    }
    scrolling.extend(staying);
    scrolling
}

// --- hit.ts -------------------------------------------------------------------------------------

/// `playHitTest(graph, rootId, x, y, scroll, takes)`: the deepest layer under a point inside a
/// frame that `takes` the pointer (or shows a paint there), else the root over the point.
pub fn play_hit_test(
    graph: &mut Graph,
    root_id: &JsString,
    x: f64,
    y: f64,
    scroll: &HashMap<JsString, Vector>,
    takes: &mut dyn FnMut(&SceneNode) -> bool,
) -> Option<JsString> {
    let root = graph.node(root_id)?.clone();
    if let Some(hit) = deepest_in(graph, &root, x, y, scroll, takes) {
        return Some(hit);
    }
    let over = graph.is_point_in_node(root_id, x, y).ok().unwrap_or(false);
    over.then(|| root_id.clone())
}

/// `deepestIn(graph, parent, x, y, scroll, takes)`: the deepest layer of `parent` that takes the
/// point; `parent` is a copy so the graph can be queried mutably while walking.
fn deepest_in(
    graph: &mut Graph,
    parent: &SceneNode,
    x: f64,
    y: f64,
    scroll: &HashMap<JsString, Vector>,
    takes: &mut dyn FnMut(&SceneNode) -> bool,
) -> Option<JsString> {
    use scene_graph::scene::draw_order::drawn_child_ids;
    let parent_id = node_id(parent);
    if parent.clips_content.value().copied() == Some(true)
        && !graph
            .is_point_in_node(&parent_id, x, y)
            .ok()
            .unwrap_or(false)
    {
        return None;
    }
    let offset = scroll.get(&parent_id).copied();
    let inner_x = x + offset.map_or(0.0, |o| o.x);
    let inner_y = y + offset.map_or(0.0, |o| o.y);
    let drawn = lifted_child_ids(graph, &drawn_child_ids(parent), offset);
    let masks = graph.clipping_masks(&drawn);
    for index in (0..drawn.len()).rev() {
        let Some(child_id) = drawn.get(index) else {
            continue;
        };
        let Some(child) = graph.node(child_id).cloned() else {
            continue;
        };
        if child.visible.value().copied() != Some(true)
            || child.internal_only.value().copied() == Some(true)
            || child.is_mask.value().copied() == Some(true)
        {
            continue;
        }
        let mask = masks.get(index).map(Vec::as_slice);
        if graph
            .is_point_masked_out(mask, inner_x, inner_y)
            .unwrap_or(false)
        {
            continue;
        }
        let child_x = inner_x - scroll_shift_x(&child, offset);
        let child_y = inner_y - scroll_shift_y(&child, offset);
        if let Some(hit) = deepest_in(graph, &child, child_x, child_y, scroll, takes) {
            return Some(hit);
        }
        let captures = takes(&child) || scene_graph::scene::hit_test::shows_paint(&child);
        if captures
            && graph
                .is_point_in_node(child_id, child_x, child_y)
                .ok()
                .unwrap_or(false)
        {
            return Some(child_id.clone());
        }
    }
    None
}

/// The triggers the pointer runs by moving over a layer or pressing on it (`pointer.ts:13`).
pub const POINTER_TRIGGERS: [PrototypeTriggerType; 4] = [
    PrototypeTriggerType::OnHover,
    PrototypeTriggerType::OnPress,
    PrototypeTriggerType::MouseEnter,
    PrototypeTriggerType::MouseLeave,
];

/// `hasPointerTriggers(graph, rootId)`: whether any layer reacts to the pointer.
pub fn has_pointer_triggers(graph: &Graph, root_id: &JsString) -> bool {
    fn reacts(graph: &Graph, id: &JsString) -> bool {
        let Some(node) = graph.node(id) else {
            return false;
        };
        let own = effective_reactions(graph, node)
            .iter()
            .any(|reaction| POINTER_TRIGGERS.contains(&reaction.trigger.type_));
        own || child_ids(node).iter().any(|child| reacts(graph, child))
    }
    reacts(graph, root_id)
}

/// `pointerPath(graph, rootId, x, y, scroll, takes)`: the layers under a point, frame first.
pub fn pointer_path(
    graph: &mut Graph,
    root_id: &JsString,
    x: f64,
    y: f64,
    scroll: &HashMap<JsString, Vector>,
    takes: &mut dyn FnMut(&SceneNode) -> bool,
) -> Vec<JsString> {
    let mut path = Vec::new();
    let Some(deepest) = play_hit_test(graph, root_id, x, y, scroll, takes) else {
        return path;
    };
    let _ = graph.closest(&deepest, &mut |_graph, node| {
        path.insert(0, node_id(node));
        Ok(node_id(node) == *root_id)
    });
    path
}

/// A reaction the pointer runs, with its delay (`PlayPointerReaction`).
#[derive(Clone, Debug, PartialEq)]
pub struct PlayPointerReaction {
    pub source_id: JsString,
    pub action: scene_graph::types::PrototypeAction,
    pub transition: Option<scene_graph::types::PrototypeTransition>,
    pub delay_ms: f64,
}

/// `pointerReactions(graph, nodeId, trigger)`: a layer's reactions to a trigger, first action
/// each, an instance's from the variant it shows.
pub fn pointer_reactions(
    graph: &Graph,
    node_id_in: &JsString,
    trigger: PrototypeTriggerType,
) -> Vec<PlayPointerReaction> {
    use scene_graph::types::PrototypeAction;
    let Some(node) = graph.node(node_id_in) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for reaction in effective_reactions(graph, node) {
        if reaction.trigger.type_ != trigger {
            continue;
        }
        let Some(action) = reaction.actions.first().cloned() else {
            continue;
        };
        let transition = match &action {
            PrototypeAction::PrototypeNodeAction(node) => Some(node.transition.clone()),
            _ => None,
        };
        out.push(PlayPointerReaction {
            source_id: node_id_in.clone(),
            action,
            transition,
            delay_ms: reaction.trigger.delay * 1000.0,
        });
    }
    out
}

// --- session.ts, timeline.ts, frames.ts over the graph ------------------------------------------

use scene_graph::types::PrototypeAction;

/// `PLAY_SCENE_LIMIT` (`scenes.ts:30`).
pub const PLAY_SCENE_LIMIT: usize = 4;

/// `MAX_TIMELINE_STEPS` (`timeline.ts:120`).
pub const MAX_TIMELINE_STEPS: usize = 10_000;

/// `DISSOLVE_EASING` (`timeline.ts:147`): CSS `ease-out`'s two control points.
pub const DISSOLVE_EASING: [f64; 4] = [0.0, 0.0, 0.58, 1.0];

/// `DISSOLVE_EASING_CSS`.
pub const DISSOLVE_EASING_CSS: &str = "cubic-bezier(0, 0, 0.58, 1)";

/// Where play is (`session.ts:23`): the frame it shows, the frame it started from, and the frames
/// it came through.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlaySession {
    /// The base frame under any open overlays.
    pub frame_id: JsString,
    /// The frame play started from, which Restart returns to.
    pub start_frame_id: JsString,
    /// Frames shown before this one, oldest first; Back returns to the last.
    pub history: Vec<JsString>,
    /// Overlay frames open over the base frame, bottom first; the last is the one shown.
    pub overlays: Vec<JsString>,
}

/// `startSession(frameId)` (`session.ts:79`).
pub fn start_session(frame_id: &JsString) -> PlaySession {
    PlaySession {
        frame_id: frame_id.clone(),
        start_frame_id: frame_id.clone(),
        history: Vec::new(),
        overlays: Vec::new(),
    }
}

/// `shownFrame(session)` (`session.ts:84`): the top overlay when one is open, else the base frame.
pub fn shown_frame(session: &PlaySession) -> JsString {
    session
        .overlays
        .last()
        .cloned()
        .unwrap_or_else(|| session.frame_id.clone())
}

/// `restartSession(session)` (`session.ts:89`).
pub fn restart_session(session: &PlaySession) -> PlaySession {
    start_session(&session.start_frame_id)
}

/// `sessionDrawKey(session)` (`timeline.ts:162`): base frame and overlays joined by a space.
pub fn session_draw_key(session: &PlaySession) -> String {
    let mut ids = Vec::with_capacity(session.overlays.len() + 1);
    ids.push(session.frame_id.spelled());
    ids.extend(session.overlays.iter().map(JsString::spelled));
    ids.join(" ")
}

/// `framesOnPage(graph, pageId)` (`frames.ts:7`): the page's top-level frames, in page order.
pub fn frames_on_page(graph: &Graph, page_id: &JsString) -> Vec<JsString> {
    graph
        .get_children(page_id)
        .into_iter()
        .filter(|id| graph.node(id).is_some_and(|node| kind(node) == "FRAME"))
        .collect()
}

/// `topFrameOf(graph, node)` (`session.ts:65`): the page's direct child above a node, when that
/// child is a frame.
pub fn top_frame_of(graph: &Graph, node: Option<&SceneNode>) -> Option<JsString> {
    let mut top = node;
    while let Some(current) = top {
        let Some(parent) = parent_node_id(current).and_then(|p| graph.node(&p)) else {
            break;
        };
        if kind(parent) == "CANVAS" {
            break;
        }
        top = Some(parent);
    }
    let top = top?;
    (kind(top) == "FRAME").then(|| node_id(top))
}

/// `startFrame(graph, pageId, selectedIds)` (`session.ts:50`): the selected frame, the frame
/// holding the selection, or the page's first frame; `None` when the page has no frames.
pub fn start_frame(
    graph: &Graph,
    page_id: &JsString,
    selected_ids: &[JsString],
) -> Option<JsString> {
    let frames = frames_on_page(graph, page_id);
    let ids: HashSet<&JsString> = frames.iter().collect();
    for id in selected_ids {
        if ids.contains(id) {
            return Some(id.clone());
        }
        if let Some(frame) = top_frame_of(graph, graph.node(id))
            && ids.contains(&frame)
        {
            return Some(frame);
        }
    }
    frames.first().cloned()
}

/// `step(graph, session, action)` (`session.ts:137`): the session after an action runs.
pub fn step(graph: &Graph, session: &PlaySession, action: &PrototypeAction) -> PlaySession {
    use scene_graph::types::PrototypeNavigationType;
    match action {
        PrototypeAction::PrototypeBackAction(_) => {
            let Some(previous) = session.history.last() else {
                return session.clone();
            };
            PlaySession {
                frame_id: previous.clone(),
                start_frame_id: session.start_frame_id.clone(),
                history: session.history[..session.history.len() - 1].to_vec(),
                overlays: Vec::new(),
            }
        }
        PrototypeAction::PrototypeCloseAction(_) => {
            if session.overlays.is_empty() {
                return session.clone();
            }
            PlaySession {
                overlays: session.overlays[..session.overlays.len() - 1].to_vec(),
                ..session.clone()
            }
        }
        PrototypeAction::PrototypeNodeAction(node) => {
            let Some(target) = node.node_id.clone() else {
                return session.clone();
            };
            if top_frame_of(graph, graph.node(&target)) != Some(target.clone()) {
                return session.clone();
            }
            if node.navigation == PrototypeNavigationType::Overlay {
                if target == shown_frame(session) {
                    return session.clone();
                }
                let mut overlays = session.overlays.clone();
                overlays.push(target);
                return PlaySession {
                    overlays,
                    ..session.clone()
                };
            }
            if target == session.frame_id {
                return session.clone();
            }
            let mut history = session.history.clone();
            history.push(session.frame_id.clone());
            PlaySession {
                frame_id: target,
                start_frame_id: session.start_frame_id.clone(),
                history,
                overlays: Vec::new(),
            }
        }
        _ => session.clone(),
    }
}

/// `transitionMs(action)` (`timeline.ts:123`): the transition's length in milliseconds, 0 for a
/// cut. The type is read as text, so a value outside the enum is no INSTANT, as in TS.
pub fn transition_ms(action: &PrototypeAction) -> f64 {
    let PrototypeAction::PrototypeNodeAction(node) = action else {
        return 0.0;
    };
    transition_ms_of(node.transition.type_.as_str(), node.transition.duration)
}

/// The `transitionMs` rule over the transition's type text and duration: a cut takes none.
pub fn transition_ms_of(transition_type: &str, duration: f64) -> f64 {
    if transition_type == "INSTANT" {
        return 0.0;
    }
    let ms = duration * 1000.0;
    if ms.is_nan() || ms < 0.0 { 0.0 } else { ms }
}

/// How play shows a step (`timeline.ts:130`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlayAnimation {
    Cut,
    Dissolve,
    Smart,
}

impl PlayAnimation {
    pub fn as_str(self) -> &'static str {
        match self {
            PlayAnimation::Cut => "cut",
            PlayAnimation::Dissolve => "dissolve",
            PlayAnimation::Smart => "smart",
        }
    }
}

/// `animationFor(session, action)` (`timeline.ts:136`).
pub fn animation_for(session: &PlaySession, action: &PrototypeAction) -> PlayAnimation {
    let PrototypeAction::PrototypeNodeAction(node) = action else {
        return PlayAnimation::Cut;
    };
    animation_for_of(
        session.overlays.len(),
        node.transition.type_.as_str(),
        node.navigation.as_str(),
        node.transition.duration,
    )
}

/// The `animationFor` rule over the shown overlays and the action's type text, navigation and
/// duration: a value outside an enum never equals a TS string, so it takes the fallback.
pub fn animation_for_of(
    overlays: usize,
    transition_type: &str,
    navigation: &str,
    duration: f64,
) -> PlayAnimation {
    if transition_ms_of(transition_type, duration) == 0.0 {
        return PlayAnimation::Cut;
    }
    if transition_type != "SMART_ANIMATE" {
        return PlayAnimation::Dissolve;
    }
    match navigation {
        "CHANGE_TO" => PlayAnimation::Smart,
        "NAVIGATE" if overlays == 0 => PlayAnimation::Smart,
        _ => PlayAnimation::Dissolve,
    }
}

// --- session.ts: PlayClick, reactionAt and timeoutReactions ------------------------------------

/// One reaction a pointer or timer runs (`PlayClick`): the layer it runs from, its action and the
/// transition the action asked for.
#[derive(Clone, Debug, PartialEq)]
pub struct PlayClick {
    pub source_id: JsString,
    pub action: PrototypeAction,
    pub transition: Option<scene_graph::types::PrototypeTransition>,
}

/// One `AFTER_TIMEOUT` reaction of a shown frame, with its delay in milliseconds.
#[derive(Clone, Debug, PartialEq)]
pub struct TimeoutReaction {
    pub action: PrototypeAction,
    pub delay_ms: f64,
}

/// `timeoutReactions(graph, session)`: the shown frame's After delay reactions, first action each.
pub fn timeout_reactions(graph: &Graph, session: &PlaySession) -> Vec<TimeoutReaction> {
    let Some(node) = graph.node(&shown_frame(session)) else {
        return Vec::new();
    };
    node.prototype_reactions
        .value()
        .map_or(&[][..], Vec::as_slice)
        .iter()
        .filter(|reaction| reaction.trigger.type_ == PrototypeTriggerType::AfterTimeout)
        .filter_map(|reaction| {
            reaction.actions.first().map(|action| TimeoutReaction {
                action: action.clone(),
                delay_ms: reaction.trigger.delay * 1000.0,
            })
        })
        .collect()
}

/// `reactionAt(graph, session, x, y, trigger, scroll)`: the reaction a click at a document point
/// runs, walking up from the deepest layer under the point inside the shown frame.
pub fn reaction_at(
    graph: &mut Graph,
    session: &PlaySession,
    x: f64,
    y: f64,
    trigger: PrototypeTriggerType,
    scroll: &HashMap<JsString, Vector>,
) -> Option<PlayClick> {
    let shown = shown_frame(session);
    let reacting: HashSet<JsString> = graph
        .nodes()
        .filter_map(|layer| {
            let id = layer.id.value()?.clone();
            effective_reactions(graph, layer)
                .iter()
                .any(|reaction| reaction.trigger.type_ == trigger)
                .then_some(id)
        })
        .collect();
    let mut takes = |layer: &SceneNode| reacting.contains(&node_id(layer));
    let mut node = play_hit_test(graph, &shown, x, y, scroll, &mut takes);
    while let Some(id) = node {
        let current = graph.node(&id).cloned();
        let layer = current?;
        let reaction = effective_reactions(graph, &layer)
            .into_iter()
            .find(|candidate| candidate.trigger.type_ == trigger);
        if let Some(reaction) = reaction
            && let Some(action) = reaction.actions.first().cloned()
        {
            let transition = match &action {
                PrototypeAction::PrototypeNodeAction(node_action) => {
                    Some(node_action.transition.clone())
                }
                _ => None,
            };
            return Some(PlayClick {
                source_id: id,
                action,
                transition,
            });
        }
        if id == shown {
            return None;
        }
        node = parent_node_id(&layer);
    }
    None
}

// --- reactions.ts: asInstanceEdit (ADR-024) -----------------------------------------------------

/// `asInstanceEdit(reaction, inherited)`: the reaction an instance keeps after an edit. Figma's
/// copy of a main's interaction keeps the main's id, which play reads as the main's; edited to
/// do something else it takes an id of its own, which `mint` supplies (ADR-024: the id counter is
/// never a module-level global here; the caller lends the source).
pub fn as_instance_edit(
    reaction: &PrototypeReaction,
    inherited: &[PrototypeReaction],
    mint: &mut dyn FnMut() -> JsString,
) -> PrototypeReaction {
    let main = inherited
        .iter()
        .find(|candidate| candidate.id == reaction.id);
    match main {
        Some(main) if !same_reaction_pair(main, reaction) => {
            let mut edited = reaction.clone();
            edited.id = mint();
            edited
        }
        _ => reaction.clone(),
    }
}

// --- easing playback over the typed transition values ------------------------------------------

/// `EasingPlayback`: the curve, spring and duration a transition asks the easing to use.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EasingPlayback {
    pub curve: Option<scene_graph::types::PrototypeCubicBezier>,
    pub spring: Option<scene_graph::types::PrototypeSpring>,
    pub duration: Option<f64>,
}

/// `easingAt(easing, progress, playback)` over typed values: `None` is `undefined`.
pub fn ease_playback(
    easing: Option<scene_graph::types::PrototypeEasingType>,
    progress: f64,
    playback: &EasingPlayback,
) -> Result<f64, String> {
    use crate::port::proto::ease;
    use crate::port::rt::{V, num, obj, s};
    let easing_value = match easing {
        Some(kind) => s(kind.as_str()),
        None => V::Undefined,
    };
    let curve = match &playback.curve {
        Some(curve) => obj(vec![
            ("x1", num(curve.x1)),
            ("x2", num(curve.x2)),
            ("y1", num(curve.y1)),
            ("y2", num(curve.y2)),
        ]),
        None => V::Undefined,
    };
    let spring = match &playback.spring {
        Some(spring) => obj(vec![
            ("mass", num(spring.mass)),
            ("stiffness", num(spring.stiffness)),
            ("damping", num(spring.damping)),
            ("initialVelocity", num(spring.initial_velocity)),
        ]),
        None => V::Undefined,
    };
    let duration = match playback.duration {
        Some(duration) => num(duration),
        None => V::Undefined,
    };
    let playback_value = obj(vec![
        ("curve", curve),
        ("spring", spring),
        ("duration", duration),
    ]);
    let eased = ease(&easing_value, progress, &playback_value)?;
    Ok(eased)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn as_instance_edit_mints_an_id_only_for_an_edited_copy() {
        use scene_graph::types::{PrototypeTrigger, PrototypeTriggerType};
        let main = PrototypeReaction {
            actions: Vec::new(),
            id: JsString::from("r1"),
            trigger: PrototypeTrigger {
                delay: 0.0,
                type_: PrototypeTriggerType::OnClick,
            },
        };
        let mut minted = 0;
        let same = as_instance_edit(&main, std::slice::from_ref(&main), &mut || {
            minted += 1;
            JsString::from("0:1")
        });
        assert_eq!(same.id, main.id);
        assert_eq!(minted, 0);
        let mut edited = main.clone();
        edited.trigger.delay = 1.0;
        let result = as_instance_edit(&edited, std::slice::from_ref(&main), &mut || {
            minted += 1;
            JsString::from("0:1")
        });
        assert_eq!(minted, 1);
        assert_eq!(result.id, JsString::from("0:1"));
    }

    #[test]
    fn a_session_shows_its_top_overlay() {
        let mut session = start_session(&JsString::from("a"));
        assert_eq!(shown_frame(&session).spelled(), "a");
        session.overlays.push(JsString::from("b"));
        assert_eq!(shown_frame(&session).spelled(), "b");
        assert_eq!(session_draw_key(&session), "a b");
        assert_eq!(
            restart_session(&session),
            start_session(&JsString::from("a"))
        );
    }
}
