//! `layout/derived.ts`: whether layout keeps the geometry a file saved.
//!
//! The TS keeps three per-graph `WeakMap`s: the flow each frame had when layout first saw it
//! (`savedFlows`), the frames whose flow changed since (`restructured`, fed by the editor's graph
//! events through `markFlowChanged`) and the frames that last laid out without their saved
//! geometry (`reflowed`). Here they are [`Flows`], kept in the layout [`State`] and lent to the
//! layout pass that runs ([`scoped`]), since the tree builders read them without the state.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use scene_graph::scene::{Graph, NodeEvent, ParentArg};
use scene_graph::types::{JsString, SceneNode};
use sg_script::RecorderLog;

use super::build::Axis;
use super::build::own_axis_sizing;
use super::{State, children_of, kind, mode, num};
use crate::R;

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
}

impl Flows {
    /// `flowChanged(parentId)` of `graph-events.ts` for every event delivered since the last
    /// read: loading and laying out are not edits.
    fn read_events(&mut self) {
        let Some(log) = &self.events else {
            return;
        };
        let parent = |p: &ParentArg| p.value().cloned().flatten();
        for recorded in log.take() {
            if recorded.flags.imported_state || recorded.flags.layout {
                continue;
            }
            let parents = match &recorded.event {
                NodeEvent::Created(node) => vec![parent(&node.parent_id)],
                NodeEvent::Deleted(_, p) => vec![parent(p)],
                NodeEvent::Reparented(_, old, new) => vec![parent(old), Some(new.clone())],
                NodeEvent::Reordered(_, current, _, previous) => {
                    vec![Some(current.clone()), parent(previous)]
                }
                _ => Vec::new(),
            };
            for id in parents.into_iter().flatten() {
                if !id.0.is_empty() {
                    self.restructured.insert(id);
                }
            }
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

thread_local! {
    /// The flow memory of the layout pass running now, lent by [`scoped`].
    static ACTIVE: RefCell<Option<Flows>> = const { RefCell::new(None) };
}

/// Runs a layout pass with `st`'s flow memory lent to the code below it; a nested pass shares it.
pub(super) fn scoped<T>(st: &mut State, f: impl FnOnce(&mut State) -> R<T>) -> R<T> {
    if ACTIVE.with(|a| a.borrow().is_some()) {
        return f(st);
    }
    let flows = std::mem::take(&mut st.flows);
    ACTIVE.with(|a| *a.borrow_mut() = Some(flows));
    let result = f(st);
    if let Some(flows) = ACTIVE.with(|a| a.borrow_mut().take()) {
        st.flows = flows;
    }
    result
}

fn with_flows<T>(f: impl FnOnce(&mut Flows) -> T) -> T {
    ACTIVE.with(|a| match a.borrow_mut().as_mut() {
        Some(flows) => f(flows),
        None => f(&mut Flows::default()),
    })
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
fn flow_of(g: &Graph, node: &SceneNode) -> Vec<SceneNode> {
    children_of(g, node)
        .into_iter()
        .filter(|child| {
            kind(child) != "SLICE"
                && super::e(&child.layout_positioning, |p| p.as_str()) != "ABSOLUTE"
        })
        .collect()
}

/// `flowChanged(graph, node, flow)`.
fn flow_changed(flows: &mut Flows, node: &SceneNode, flow: &[SceneNode]) -> bool {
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
    if !from_fig(frame) && !has_derived(frame) && !flow.iter().any(has_derived) {
        return Ok(true);
    }
    let id = crate::node_id(frame);
    Ok(with_flows(|flows| {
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
