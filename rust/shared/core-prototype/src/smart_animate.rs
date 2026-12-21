//! `smart-animate/match.ts` and `smart-animate/animation.ts`: which layers of two frames match,
//! and the animation from one frame to the other drawn as a posed copy of the destination.

use std::collections::{HashMap, HashSet};

use indexmap::{IndexMap, IndexSet};
use scene_graph::scene::Graph;
use scene_graph::types::{
    Color, Field, Fill, JsString, NodeField, NodePatch, PrototypeEasingType, SceneNode, Slot,
};

use crate::play::{EasingPlayback, ease_playback, kind, node_id, parent_node_id};
use crate::subgraph::{ExtractOptions, extract_page_context, find_page_id};

/// A layer of `from` matched to the layer of `to` it animates to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LayerPair {
    pub from: JsString,
    pub to: JsString,
}

/// Which layers of two frames Smart animate moves, and which it fades (`LayerMatch`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LayerMatch {
    pub pairs: Vec<LayerPair>,
    pub leaving: Vec<JsString>,
    pub entering: Vec<JsString>,
}

fn is_container(type_name: &str) -> bool {
    matches!(
        type_name,
        "FRAME" | "GROUP" | "SECTION" | "COMPONENT" | "COMPONENT_SET" | "INSTANCE"
    )
}

/// Whether two layers of the same name at the same place animate from one to the other.
fn animates(from: &SceneNode, to: &SceneNode) -> bool {
    let visible = |node: &SceneNode| node.visible.value().copied() == Some(true);
    if !visible(from) || !visible(to) {
        return false;
    }
    let (a, b) = (kind(from), kind(to));
    if a != b && !(is_container(a) && is_container(b)) {
        return false;
    }
    if a == "TEXT" {
        let text = |node: &SceneNode| node.text.value().cloned().unwrap_or_default();
        return text(from) == text(to);
    }
    true
}

fn text_of(value: &JsString) -> String {
    String::from_utf16_lossy(&value.0)
}

/// A key per child naming its place among its siblings: its name and how many earlier siblings
/// share that name.
fn sibling_keys(children: &[SceneNode]) -> Vec<String> {
    let mut seen: HashMap<String, usize> = HashMap::new();
    children
        .iter()
        .map(|child| {
            let name = child.name.value().map(text_of).unwrap_or_default();
            let count = seen.get(&name).copied().unwrap_or(0);
            seen.insert(name.clone(), count + 1);
            format!("{count}:{name}")
        })
        .collect()
}

/// `matchLayers(from, fromRootId, to, toRootId)`: matches the layers by name and place in the
/// hierarchy, the n-th of several siblings with one name to the n-th there.
pub fn match_layers(
    from: &Graph,
    from_root_id: &JsString,
    to: &Graph,
    to_root_id: &JsString,
) -> LayerMatch {
    let mut out = LayerMatch::default();
    visit_match(from, from_root_id, to, to_root_id, &mut out);
    out
}

fn children_nodes(graph: &Graph, parent: &JsString) -> Vec<SceneNode> {
    graph
        .get_children(parent)
        .into_iter()
        .filter_map(|id| graph.node(&id).cloned())
        .collect()
}

fn visit_match(
    from: &Graph,
    from_parent: &JsString,
    to: &Graph,
    to_parent: &JsString,
    out: &mut LayerMatch,
) {
    let from_children = children_nodes(from, from_parent);
    let to_children = children_nodes(to, to_parent);
    let to_keys = sibling_keys(&to_children);
    let by_key: HashMap<&str, &SceneNode> = to_keys
        .iter()
        .zip(to_children.iter())
        .map(|(key, node)| (key.as_str(), node))
        .collect();
    let from_keys = sibling_keys(&from_children);
    let mut taken: HashSet<JsString> = HashSet::new();
    for (index, child) in from_children.iter().enumerate() {
        let child_id = node_id(child);
        let partner = from_keys
            .get(index)
            .and_then(|key| by_key.get(key.as_str()).copied());
        let Some(partner) = partner.filter(|partner| animates(child, partner)) else {
            out.leaving.push(child_id);
            continue;
        };
        let partner_id = node_id(partner);
        taken.insert(partner_id.clone());
        out.pairs.push(LayerPair {
            from: child_id.clone(),
            to: partner_id.clone(),
        });
        visit_match(from, &child_id, to, &partner_id, out);
    }
    for child in &to_children {
        let id = node_id(child);
        if !taken.contains(&id) {
            out.entering.push(id);
        }
    }
}

/// A top-level frame and the graph play reads it from: the document, or play's copy of it.
pub struct PlayFrame<'g> {
    pub graph: &'g Graph,
    pub root_id: JsString,
}

/// The numbers Smart animate moves from one layer's value to its match's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AnimatedField {
    X,
    Y,
    Width,
    Height,
    Rotation,
    Opacity,
    CornerRadius,
    TopLeftRadius,
    TopRightRadius,
    BottomRightRadius,
    BottomLeftRadius,
}

const ANIMATED_FIELDS: [AnimatedField; 11] = [
    AnimatedField::X,
    AnimatedField::Y,
    AnimatedField::Width,
    AnimatedField::Height,
    AnimatedField::Rotation,
    AnimatedField::Opacity,
    AnimatedField::CornerRadius,
    AnimatedField::TopLeftRadius,
    AnimatedField::TopRightRadius,
    AnimatedField::BottomRightRadius,
    AnimatedField::BottomLeftRadius,
];

fn read_field(node: &SceneNode, field: AnimatedField) -> Option<f64> {
    match field {
        AnimatedField::X => node.x.value().copied(),
        AnimatedField::Y => node.y.value().copied(),
        AnimatedField::Width => node.width.value().copied(),
        AnimatedField::Height => node.height.value().copied(),
        AnimatedField::Rotation => node.rotation.value().copied(),
        AnimatedField::Opacity => node.opacity.value().copied(),
        AnimatedField::CornerRadius => node.corner_radius.value().copied(),
        AnimatedField::TopLeftRadius => node.top_left_radius.value().copied(),
        AnimatedField::TopRightRadius => node.top_right_radius.value().copied(),
        AnimatedField::BottomRightRadius => node.bottom_right_radius.value().copied(),
        AnimatedField::BottomLeftRadius => node.bottom_left_radius.value().copied(),
    }
}

fn field_node_field(field: AnimatedField, value: f64) -> NodeField {
    match field {
        AnimatedField::X => NodeField::X(Slot::Value(value)),
        AnimatedField::Y => NodeField::Y(Slot::Value(value)),
        AnimatedField::Width => NodeField::Width(Slot::Value(value)),
        AnimatedField::Height => NodeField::Height(Slot::Value(value)),
        AnimatedField::Rotation => NodeField::Rotation(Slot::Value(value)),
        AnimatedField::Opacity => NodeField::Opacity(Slot::Value(value)),
        AnimatedField::CornerRadius => NodeField::Cornerradius(Slot::Value(value)),
        AnimatedField::TopLeftRadius => NodeField::Topleftradius(Slot::Value(value)),
        AnimatedField::TopRightRadius => NodeField::Toprightradius(Slot::Value(value)),
        AnimatedField::BottomRightRadius => NodeField::Bottomrightradius(Slot::Value(value)),
        AnimatedField::BottomLeftRadius => NodeField::Bottomleftradius(Slot::Value(value)),
    }
}

/// One field moving from `from` to `to`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NumberTrack {
    pub field: AnimatedField,
    pub from: f64,
    pub to: f64,
}

/// Solid fills whose colours blend.
#[derive(Clone, Debug, PartialEq)]
pub struct FillsTrack {
    pub from: Vec<Fill>,
    pub to: Vec<Fill>,
}

/// A layer of the copy and what moves on it.
#[derive(Clone, Debug, PartialEq)]
pub struct LayerTrack {
    pub id: JsString,
    pub numbers: Vec<NumberTrack>,
    pub fills: Option<FillsTrack>,
}

/// A copy's own id for a layer of the start frame that fades out.
fn leaving_id(id: &JsString) -> JsString {
    let mut units: Vec<u16> = "smart-animate:".encode_utf16().collect();
    units.extend_from_slice(&id.0);
    JsString(units)
}

fn lerp(from: f64, to: f64, amount: f64) -> f64 {
    from + (to - from) * amount
}

/// Wraps an angle into (-180, 180].
fn wrap_angle(degrees: f64) -> f64 {
    let wrapped = ((degrees % 360.0) + 360.0) % 360.0;
    if wrapped > 180.0 {
        wrapped - 360.0
    } else {
        wrapped
    }
}

fn blend(from: &Color, to: &Color, amount: f64) -> Color {
    Color {
        r: lerp(from.r, to.r, amount),
        g: lerp(from.g, to.g, amount),
        b: lerp(from.b, to.b, amount),
        a: lerp(from.a, to.a, amount),
    }
}

/// The fills to blend between two layers: lists of the same length whose fills are solid at the
/// same places, when at least one differs.
fn fill_track(from: &[Fill], to: &[Fill]) -> Option<FillsTrack> {
    if from.len() != to.len() || from.is_empty() {
        return None;
    }
    let mut differs = false;
    for (index, fill) in to.iter().enumerate() {
        let start = from.get(index)?;
        if start.type_.as_str() != "SOLID" || fill.type_.as_str() != "SOLID" {
            return None;
        }
        let (s, e) = (&start.color, &fill.color);
        if s.r != e.r || s.g != e.g || s.b != e.b || s.a != e.a || start.opacity != fill.opacity {
            differs = true;
        }
    }
    if differs {
        Some(FillsTrack {
            from: from.to_vec(),
            to: to.to_vec(),
        })
    } else {
        None
    }
}

fn blend_fills(track: &FillsTrack, amount: f64) -> Vec<Fill> {
    track
        .to
        .iter()
        .enumerate()
        .map(|(index, fill)| {
            let Some(start) = track.from.get(index) else {
                return fill.clone();
            };
            let mut blended = fill.clone();
            blended.color = blend(&start.color, &fill.color, amount);
            blended.opacity = lerp(start.opacity, fill.opacity, amount);
            blended
        })
        .collect()
}

/// What moves on a matched layer, or `None` when nothing does.
fn pair_track(from: &SceneNode, to: &SceneNode, fields: &[AnimatedField]) -> Option<LayerTrack> {
    let mut numbers = Vec::new();
    for &field in fields {
        let start = read_field(from, field);
        let end = read_field(to, field);
        if start == end {
            continue;
        }
        let (start_num, end_num) = (start.unwrap_or(f64::NAN), end.unwrap_or(f64::NAN));
        let delta = if field == AnimatedField::Rotation {
            (((end_num - start_num) % 360.0) + 540.0) % 360.0 - 180.0
        } else {
            end_num - start_num
        };
        numbers.push(NumberTrack {
            field,
            from: start_num,
            to: start_num + delta,
        });
    }
    let from_fills = from.fills.value().map_or(&[][..], Vec::as_slice);
    let to_fills = to.fills.value().map_or(&[][..], Vec::as_slice);
    let fills = fill_track(from_fills, to_fills);
    if numbers.is_empty() && fills.is_none() {
        return None;
    }
    Some(LayerTrack {
        id: node_id(to),
        numbers,
        fills,
    })
}

/// Copies a start-frame layer that fades out, with all it holds, under `parent_id` in the copy's
/// node table at `index`, under ids of its own.
fn carry_leaving(
    from: &Graph,
    nodes: &mut IndexMap<JsString, SceneNode>,
    id: &JsString,
    parent_id: &JsString,
    index: i64,
) -> Option<JsString> {
    if !nodes.contains_key(parent_id) {
        return None;
    }
    let source = from.node(id)?.clone();
    fn copy_node(
        from: &Graph,
        nodes: &mut IndexMap<JsString, SceneNode>,
        node: &SceneNode,
        copy_parent_id: &JsString,
    ) -> JsString {
        let mut cloned = node.clone();
        let cloned_id = leaving_id(&node_id(node));
        cloned.id = Field::Value(cloned_id.clone());
        cloned.parent_id = Field::Value(Some(copy_parent_id.clone()));
        let children: Vec<JsString> = node
            .child_ids
            .value()
            .map_or(&[][..], Vec::as_slice)
            .iter()
            .filter_map(|child_id| {
                from.node(child_id)
                    .map(|child| copy_node(from, nodes, child, &cloned_id))
            })
            .collect();
        cloned.child_ids = Field::Value(children);
        nodes.insert(cloned_id.clone(), cloned);
        cloned_id
    }
    let copied = copy_node(from, nodes, &source, parent_id);
    let parent = nodes.get_mut(parent_id)?;
    let mut child_ids = parent.child_ids.value().cloned().unwrap_or_default();
    let len = child_ids.len();
    let at = if index < 0 {
        let start = len as i64 + index;
        start.clamp(0, len as i64) as usize
    } else {
        (index as usize).min(len)
    };
    child_ids.insert(at, copied.clone());
    parent.child_ids = Field::Value(child_ids);
    Some(copied)
}

/// A fade of one layer's opacity, or `None` for a layer already at that opacity.
fn fade_track(id: JsString, from: f64, to: f64) -> Option<LayerTrack> {
    if from == to {
        return None;
    }
    Some(LayerTrack {
        id,
        numbers: vec![NumberTrack {
            field: AnimatedField::Opacity,
            from,
            to,
        }],
        fills: None,
    })
}

fn animation_tracks(
    from: &PlayFrame<'_>,
    to_graph: &Graph,
    to_root: &JsString,
) -> Result<(Vec<LayerTrack>, IndexMap<JsString, SceneNode>), String> {
    let matched = match_layers(from.graph, &from.root_id, to_graph, to_root);
    let mut track_ids: Vec<Option<LayerTrack>> = Vec::new();
    let mut push_track = |track: Option<LayerTrack>| track_ids.push(track);
    let from_root_node = from.graph.node(&from.root_id).cloned();
    let to_root_node = to_graph.node(to_root).cloned();
    if let (Some(a), Some(b)) = (&from_root_node, &to_root_node) {
        push_track(pair_track(a, b, &[]));
    }
    let mut match_of: HashMap<JsString, JsString> =
        HashMap::from([(from.root_id.clone(), to_root.clone())]);
    for pair in &matched.pairs {
        match_of.insert(pair.from.clone(), pair.to.clone());
        let start = from.graph.node(&pair.from).cloned();
        let end = to_graph.node(&pair.to).cloned();
        if let (Some(a), Some(b)) = (&start, &end) {
            push_track(pair_track(a, b, &ANIMATED_FIELDS));
        }
    }
    for id in &matched.entering {
        if let Some(node) = to_graph.node(id).cloned()
            && node.visible.value().copied() == Some(true)
        {
            let opacity = node.opacity.value().copied().unwrap_or(f64::NAN);
            push_track(fade_track(id.clone(), 0.0, opacity));
        }
    }
    let mut nodes: IndexMap<JsString, SceneNode> = to_graph
        .nodes()
        .filter_map(|node| node.id.value().map(|id| (id.clone(), node.clone())))
        .collect();
    for id in &matched.leaving {
        let Some(node) = from.graph.node(id).cloned() else {
            continue;
        };
        if node.visible.value().copied() != Some(true) {
            continue;
        }
        let Some(parent_id) = parent_node_id(&node) else {
            continue;
        };
        let Some(mapped_parent) = match_of.get(&parent_id).cloned() else {
            continue;
        };
        let index = from
            .graph
            .node(&parent_id)
            .and_then(|parent| {
                parent
                    .child_ids
                    .value()
                    .map(|ids| ids.iter().position(|child| child == id))
            })
            .flatten()
            .map_or(-1, |position| position as i64);
        let copied = carry_leaving(from.graph, &mut nodes, id, &mapped_parent, index);
        if let Some(copied) = copied {
            let opacity = node.opacity.value().copied().unwrap_or(f64::NAN);
            push_track(fade_track(copied, opacity, 0.0));
        }
    }
    let tracks = track_ids.into_iter().flatten().collect();
    Ok((tracks, nodes))
}

/// A Smart animate from one frame to another, drawn as a view of the destination frame: a
/// private copy, which `seek` poses at a moment of the transition (`SmartAnimation`).
pub struct SmartAnimation {
    /// The private copy of the destination frame.
    pub graph: Graph,
    /// The destination frame id.
    pub root_id: JsString,
    /// The layers the animation writes.
    pub touched: IndexSet<JsString>,
    /// Counts every seek.
    pub revision: u64,
    tracks: Vec<LayerTrack>,
    easing: Option<PrototypeEasingType>,
    playback: EasingPlayback,
}

impl SmartAnimation {
    /// Poses the copy `progress` of the way through the transition's time, from 0 to 1, eased as
    /// the transition asks. Writes only the layers that change.
    pub fn seek(&mut self, progress: f64) -> Result<(), String> {
        self.pose(progress)?;
        self.revision += 1;
        Ok(())
    }

    fn pose(&mut self, progress: f64) -> Result<(), String> {
        let amount = ease_playback(self.easing, progress, &self.playback)?;
        for track in &self.tracks {
            let mut fields: Vec<NodeField> = Vec::new();
            for number in &track.numbers {
                let value = lerp(number.from, number.to, amount);
                let value = if number.field == AnimatedField::Rotation {
                    wrap_angle(value)
                } else {
                    value
                };
                fields.push(field_node_field(number.field, value));
            }
            if let Some(fills) = &track.fills {
                fields.push(NodeField::Fills(Slot::Value(blend_fills(fills, amount))));
            }
            if !fields.is_empty() {
                self.graph.update_node(&track.id, NodePatch(fields))?;
            }
        }
        Ok(())
    }
}

/// `createSmartAnimation(from, to, easing, playback)`: a copy of the destination frame in which
/// each matched layer moves from the start layer's values to its own, unmatched start layers fade
/// out and the destination's fade in. Neither frame changes.
pub fn create_smart_animation(
    from: &PlayFrame<'_>,
    to: &PlayFrame<'_>,
    easing: Option<PrototypeEasingType>,
    playback: EasingPlayback,
) -> Result<SmartAnimation, String> {
    let page_id = find_page_id(to.graph, &to.root_id).unwrap_or_else(|| to.graph.root_id().clone());
    let mut graph = extract_page_context(
        to.graph,
        std::slice::from_ref(&page_id),
        std::slice::from_ref(&to.root_id),
        ExtractOptions {
            component_sets: false,
            share_tables: true,
        },
    )?;
    let (tracks, nodes) = animation_tracks(from, &graph, &to.root_id)?;
    graph.replace_nodes(nodes, graph.root_id().clone());
    graph.clear_abs_pos_cache();
    let mut touched = IndexSet::new();
    let root_id = to.root_id.clone();
    for track in &tracks {
        let _ = graph.closest(&track.id, &mut |_graph, node| {
            if let Some(id) = node.id.value() {
                touched.insert(id.clone());
            }
            Ok(node_id(node) == root_id)
        });
    }
    let mut animation = SmartAnimation {
        graph,
        root_id: to.root_id.clone(),
        touched,
        revision: 0,
        tracks,
        easing,
        playback,
    };
    animation.pose(0.0)?;
    Ok(animation)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wrap_angle_turns_the_short_way() {
        assert_eq!(wrap_angle(190.0), -170.0);
        assert_eq!(wrap_angle(-190.0), 170.0);
        assert_eq!(wrap_angle(180.0), 180.0);
        assert_eq!(wrap_angle(540.0), 180.0);
    }
}
