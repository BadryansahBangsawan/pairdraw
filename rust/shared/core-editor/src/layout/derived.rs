//! `layout/derived.ts`: whether layout keeps the geometry a file saved.
//!
//! The TS keeps three per-graph `WeakMap`s: the flow each frame had when layout first saw it
//! (`savedFlows`), the frames whose flow changed since (`restructured`, fed by the editor's graph
//! events through `markFlowChanged`) and the frames that last laid out without their saved
//! geometry (`reflowed`). Here they are [`Flows`], kept in the graph's extension slot so they
//! live as long as the graph does, as the `WeakMap` entries do.

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use scene_graph::scene::{Flags, Graph, NodeEvent, ParentArg};
use scene_graph::types::{JsString, SceneNode};
use sg_script::RecorderLog;

use super::build::Axis;
use super::build::own_axis_sizing;
use super::{State, children_of, kind, mode, num};
use crate::R;
use crate::follow::EditLog;

/// `LAYOUT_EDIT_FIELDS`: `LAYOUT_AFFECTING_KEYS`, `visible` and `derivedLayout`.
const LAYOUT_EDIT_FIELDS: [&str; 39] = [
    "x",
    "y",
    "rotation",
    "flipX",
    "flipY",
    "width",
    "height",
    "layoutMode",
    "layoutDirection",
    "layoutWrap",
    "primaryAxisAlign",
    "counterAxisAlign",
    "counterAxisAlignContent",
    "primaryAxisSizing",
    "counterAxisSizing",
    "itemSpacing",
    "counterAxisSpacing",
    "paddingTop",
    "paddingRight",
    "paddingBottom",
    "paddingLeft",
    "strokesIncludedInLayout",
    "gridTemplateColumns",
    "gridTemplateRows",
    "gridColumnGap",
    "gridRowGap",
    "layoutPositioning",
    "layoutGrow",
    "layoutAlignSelf",
    "horizontalConstraint",
    "verticalConstraint",
    "gridPosition",
    "minWidth",
    "maxWidth",
    "minHeight",
    "maxHeight",
    "targetAspectRatio",
    "visible",
    "derivedLayout",
];

/// The per-graph flow memory of `derived.ts`.
#[derive(Clone, Debug, Default)]
pub(crate) struct Flows {
    /// `savedFlows`: each frame's flow ids joined with `,`, as layout first saw them.
    saved: HashMap<JsString, Vec<u16>>,
    /// `restructured`: frames whose flow, or a flow inside it, lost or gained a layer.
    restructured: HashSet<JsString>,
    /// `reflowed`: frames that last laid out without their saved geometry.
    reflowed: HashSet<JsString>,
    /// The editor's graph events not read yet, for `markFlowChanged` (`graph-events.ts`).
    events: Option<Rc<RecorderLog>>,
    /// The same events, kept for the app's editor.
    edits: Option<EditLog>,
}

/// The parents whose flow `event` changed (`graph-events.ts` `flowChanged`).
pub(crate) fn changed_flows(event: &NodeEvent, flags: Flags) -> Vec<JsString> {
    if flags.imported_state || flags.layout {
        return Vec::new();
    }
    let parent = |p: &ParentArg| p.value().cloned().flatten();
    let parents = match event {
        NodeEvent::Created(node) => vec![parent(&node.parent_id)],
        NodeEvent::Deleted(_, p) => vec![parent(p)],
        NodeEvent::Reparented(_, old, new) => vec![parent(old), Some(new.clone())],
        NodeEvent::Reordered(_, current, _, previous) => {
            vec![Some(current.clone()), parent(previous)]
        }
        _ => Vec::new(),
    };
    let named = parents.into_iter().flatten();
    named.filter(|id| !id.0.is_empty()).collect()
}

impl Flows {
    /// `markFlowChanged(graph, parentId)` (`graph-events.ts`): loading a page and laying out are
    /// not edits, so their events leave the frame keeping its saved geometry.
    fn mark_event(&mut self, event: &NodeEvent, flags: Flags) {
        self.restructured.extend(changed_flows(event, flags));
    }

    /// `flowChanged(parentId)` of `graph-events.ts` for every event delivered since the last
    /// read: loading and laying out are not edits.
    fn read_events(&mut self) {
        if let Some(log) = &self.edits {
            self.restructured.extend(log.take_flows());
        }
        let Some(log) = &self.events else {
            return;
        };
        for recorded in log.take() {
            self.mark_event(&recorded.event, recorded.flags);
        }
    }
}

impl State {
    /// Subscribes layout to the editor's graph events, as `createGraphEvents` does for
    /// `markFlowChanged`.
    pub fn observe_flow_events(&mut self, log: RecorderLog) {
        self.flows.events = Some(Rc::new(log));
    }
}

/// The recorder check of [`State::observe_flow_events`]'s log: every event is kept.
pub fn keep_flow_event(_: &NodeEvent) -> R<()> {
    Ok(())
}

/// [`State::observe_flow_events`] for a graph whose sink feeds an [`EditLog`].
pub fn follow_flows(g: &Graph, log: EditLog) {
    g.extension::<Flows, _>(|flows| flows.edits = Some(log));
}

/// Ends a dropped graph's flow memory? The memory lives in the graph's extension table and is
/// dropped with it; no call-site cleanup is needed.
/// `markFlowChanged(graph, parentId)` as the graph delivers a node event: the graph's flow
/// memory marks the parents a layer joined, left or moved in.
pub fn note_flow_event(g: &Graph, event: &NodeEvent, flags: Flags) {
    if flags.imported_state || flags.layout {
        return;
    }
    g.extension::<Flows, _>(|flows| flows.mark_event(event, flags));
}

/// Runs a layout pass with the graph's flow memory.
pub(super) fn scoped<T>(
    st: &mut State,
    g: &mut Graph,
    f: impl FnOnce(&mut State, &mut Graph) -> R<T>,
) -> R<T> {
    if let Some(events) = st.flows.events.take() {
        g.extension::<Flows, _>(|flows| {
            if flows.events.is_none() {
                flows.events = Some(events);
            }
        });
    }
    f(st, g)
}

fn with_flows<T>(g: &Graph, f: impl FnOnce(&mut Flows) -> T) -> T {
    g.extension::<Flows, _>(f)
}

pub(super) fn from_fig(node: &SceneNode) -> bool {
    node.source
        .value()
        .and_then(|s| s.format.as_ref())
        .is_some_and(|f| f.as_str() == "fig")
}

pub(super) fn has_derived(node: &SceneNode) -> bool {
    matches!(node.derived_layout.value(), Some(Some(_)))
}

/// `hasEditedLayout(node)`.
fn has_edited_layout(node: &SceneNode) -> bool {
    node.source.value().is_some_and(|s| {
        s.edited_fields.iter().any(|f| {
            LAYOUT_EDIT_FIELDS
                .iter()
                .any(|k| f.0.iter().copied().eq(k.encode_utf16()))
        })
    })
}

/// `flowOf(graph, node)`.
fn flow_of<'g>(g: &'g Graph, node: &SceneNode) -> Vec<&'g SceneNode> {
    children_of(g, node)
        .into_iter()
        .filter(|child| {
            kind(child) != "SLICE"
                && super::e(&child.layout_positioning, |p| p.as_str()) != "ABSOLUTE"
        })
        .collect()
}

/// `flowChanged(graph, node, flow)`.
fn flow_changed(flows: &mut Flows, node: &SceneNode, flow: &[&SceneNode]) -> bool {
    let mut ids: Vec<u16> = Vec::new();
    for (at, child) in flow.iter().enumerate() {
        if at > 0 {
            ids.push(u16::from(b','));
        }
        ids.extend_from_slice(&crate::node_id(child).0);
    }
    let id = crate::node_id(node);
    match flows.saved.get(&id) {
        None => {
            flows.saved.insert(id, ids);
            false
        }
        Some(saved) => *saved != ids,
    }
}

/// `keepsSavedLayout(graph, frame)`.
pub(super) fn keeps_saved_layout(g: &Graph, frame: &SceneNode) -> R<bool> {
    let flow = flow_of(g, frame);
    if !from_fig(frame) && !has_derived(frame) && !flow.iter().copied().any(has_derived) {
        return Ok(true);
    }
    let id = crate::node_id(frame);
    Ok(with_flows(g, |flows| {
        flows.read_events();
        if flows.restructured.contains(&id) {
            return false;
        }
        // Layout runs inner frames first, so a changed flow deep inside is already marked.
        let changed = flow_changed(flows, frame, &flow)
            || flow.iter().any(|child| {
                flows.restructured.contains(&crate::node_id(child)) || {
                    let inner = flow_of(g, child);
                    flow_changed(flows, child, &inner)
                }
            });
        if changed {
            flows.restructured.insert(id);
            return false;
        }
        // A flow inside edited by now resizes this one, but a cancelled preview gives it back.
        let keeps = !has_edited_layout(frame)
            && !flow.iter().any(|child| {
                has_edited_layout(child) || flows.reflowed.contains(&crate::node_id(child))
            });
        if keeps {
            flows.reflowed.remove(&id);
        } else {
            flows.reflowed.insert(id);
        }
        keeps
    }))
}

/// `usesDetachedDerivedLayout(graph, child)`.
pub(super) fn uses_detached_derived_layout(g: &Graph, child: &SceneNode) -> R<bool> {
    if !has_derived(child) || mode(child) == "NONE" || num(&child.layout_grow) > 0.0 {
        return Ok(false);
    }
    let width_hug = own_axis_sizing(child, Axis::Width) == "HUG"
        && super::build::derived(child, "width").is_some();
    let height_hug = own_axis_sizing(child, Axis::Height) == "HUG"
        && super::build::derived(child, "height").is_some();
    Ok((width_hug || height_hug) && keeps_saved_layout(g, child)?)
}

/// `keepsSavedFrameSize(graph, frame)`.
pub(super) fn keeps_saved_frame_size(g: &Graph, frame: &SceneNode) -> R<bool> {
    let id = crate::node_id(frame);
    if kind(frame) == "INSTANCE" || !g.takes_own_size(&id) {
        return Ok(true);
    }
    let read_from_file = from_fig(frame) || has_derived(frame);
    Ok(read_from_file && keeps_saved_layout(g, frame)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use scene_graph::scene::Graph;
    use scene_graph::types::{
        NodeField, NodePatch, SceneNodeDerivedLayout, SceneNodeDerivedLayoutEntry, Slot,
    };
    use std::cell::RefCell;
    use std::sync::Arc;

    fn graph() -> Graph {
        let mut next = 0u64;
        let ids: scene_graph::scene::IdGen = Rc::new(RefCell::new(move |_: &Graph| {
            next += 1;
            format!("0:{next}")
        }));
        Graph::new(ids).unwrap_or_else(|error| panic!("{error}"))
    }

    fn derived_frame(g: &mut Graph) -> JsString {
        let page = g.get_pages(false).into_iter().next().expect("a page");
        let derived = SceneNodeDerivedLayout(vec![
            SceneNodeDerivedLayoutEntry::Width(Slot::Value(100.0)),
            SceneNodeDerivedLayoutEntry::Height(Slot::Value(50.0)),
        ]);
        g.create_node(
            "FRAME",
            &page,
            &NodePatch(vec![
                NodeField::Width(Slot::Value(100.0)),
                NodeField::Height(Slot::Value(50.0)),
                NodeField::Derivedlayout(Slot::Value(Some(derived))),
            ]),
        )
        .expect("a frame")
    }

    fn kept(g: &mut Graph, id: &JsString) -> bool {
        let frame = g.node(id).cloned().expect("a frame");
        let mut state = State::default();
        scoped(&mut state, g, |_, g| keeps_saved_layout(g, &frame)).expect("kept")
    }

    #[test]
    fn flow_memory_is_per_graph() {
        let mut g = graph();
        let frame = derived_frame(&mut g);
        assert!(
            kept(&mut g, &frame),
            "the first layout keeps saved geometry"
        );
        g.create_node(
            "RECTANGLE",
            &frame,
            &NodePatch(vec![
                NodeField::Width(Slot::Value(10.0)),
                NodeField::Height(Slot::Value(10.0)),
            ]),
        )
        .expect("a child");
        assert!(
            !kept(&mut g, &frame),
            "a later layout in a fresh state still sees the changed flow"
        );
        let mut other = graph();
        let other_frame = derived_frame(&mut other);
        assert!(
            kept(&mut other, &other_frame),
            "a second graph has its own fresh flow memory"
        );
        let mut third = graph();
        let third_frame = derived_frame(&mut third);
        assert!(
            kept(&mut third, &third_frame),
            "a third graph starts with its own fresh flow memory"
        );
    }

    #[test]
    fn restore_events_mark_the_parent_flow_changed() {
        let mut g = graph();
        let frame = derived_frame(&mut g);
        assert!(
            kept(&mut g, &frame),
            "the first layout keeps saved geometry"
        );
        let checkpoint = scene_graph::scene::checkpoint::capture_graph_checkpoint(&g);
        g.create_node(
            "RECTANGLE",
            &frame,
            &NodePatch(vec![
                NodeField::Width(Slot::Value(10.0)),
                NodeField::Height(Slot::Value(10.0)),
            ]),
        )
        .expect("a child");
        checkpoint.restore(&mut g).expect("restore");
        crate::edit_scope::after_restore(&mut g);
        assert!(
            !kept(&mut g, &frame),
            "undone layers announce their parent as a changed flow, as TS's graph events do"
        );
    }

    #[test]
    fn flow_events_mark_the_parent_and_skip_layout_and_imported_state() {
        let flags = |layout: bool, imported_state: bool| Flags {
            layout,
            derived_layout: false,
            imported_state,
            component_derived: false,
            source_metadata: false,
        };
        let add_then_remove = |g: &mut Graph, frame: &JsString| {
            let child = g
                .create_node(
                    "RECTANGLE",
                    frame,
                    &NodePatch(vec![
                        NodeField::Width(Slot::Value(10.0)),
                        NodeField::Height(Slot::Value(10.0)),
                    ]),
                )
                .expect("a child");
            let node = g.node(&child).cloned().expect("a child");
            g.delete_node(&child).expect("delete");
            node
        };
        let mut g = graph();
        let frame = derived_frame(&mut g);
        assert!(kept(&mut g, &frame));
        let node = add_then_remove(&mut g, &frame);
        note_flow_event(&g, &NodeEvent::Created(Arc::new(node)), flags(false, false));
        assert!(
            !kept(&mut g, &frame),
            "a created layer marks its parent even when the flow returns to its saved layers"
        );

        let mut g = graph();
        let frame = derived_frame(&mut g);
        assert!(kept(&mut g, &frame));
        let node = add_then_remove(&mut g, &frame);
        note_flow_event(
            &g,
            &NodeEvent::Created(Arc::new(node.clone())),
            flags(true, false),
        );
        note_flow_event(&g, &NodeEvent::Created(Arc::new(node)), flags(false, true));
        assert!(
            kept(&mut g, &frame),
            "layout and imported-state events are not edits"
        );
    }
}
