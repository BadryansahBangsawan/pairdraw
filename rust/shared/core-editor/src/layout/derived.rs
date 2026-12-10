//! `layout/derived.ts`: whether layout keeps the geometry a file saved.
//!
//! Only the case with nothing saved is ported: a frame not read from `.fig` whose flow carries no
//! `derivedLayout`. Keeping saved geometry needs the flow-change marks the TS editor takes from
//! graph events (`graph-events.ts` `markFlowChanged`) and the per-graph flow memory, which come
//! with document loading (slice E9); until then such a frame is refused as `Unported`.

use scene_graph::scene::Graph;
use scene_graph::types::SceneNode;

use super::build::Axis;
use super::build::own_axis_sizing;
use super::{children_of, kind, mode, num};
use crate::{R, unported};

pub(super) fn from_fig(node: &SceneNode) -> bool {
    node.source
        .value()
        .and_then(|s| s.format.as_ref())
        .is_some_and(|f| f.as_str() == "fig")
}

pub(super) fn has_derived(node: &SceneNode) -> bool {
    matches!(node.derived_layout.value(), Some(Some(_)))
}

/// `keepsSavedLayout(graph, frame)`.
pub(super) fn keeps_saved_layout(g: &Graph, frame: &SceneNode) -> R<bool> {
    let flow_has_derived = children_of(g, frame).iter().any(|child| {
        kind(child) != "SLICE"
            && super::e(&child.layout_positioning, |p| p.as_str()) != "ABSOLUTE"
            && has_derived(child)
    });
    if !from_fig(frame) && !has_derived(frame) && !flow_has_derived {
        return Ok(true);
    }
    Err(unported(
        "layout that keeps the geometry a file saved (slice E9: flow-change marks)",
    ))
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
