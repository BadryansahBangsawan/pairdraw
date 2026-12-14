//! `canvas/overlays/layout-outlines.ts`: dotted outlines showing how an auto-layout frame arranges
//! its children (around visible direct children of a hovered flow frame, and around the flow
//! layout parent of a single selected layer).

use std::collections::BTreeSet;

use scene_graph::scene::Graph;
use scene_graph::scene::values::{bool_truthy, num};
use scene_graph::types::{JsString, SceneNode};
use skia_safe::{Canvas, PathEffect, Rect};

use crate::SkiaState;
use crate::overlays::outline::{in_node_space, screen_matrix};
use crate::overlays::state::ScreenOverlays;

/// `LAYOUT_OUTLINE_DASH` (`core/src/constants.ts:92`).
const LAYOUT_OUTLINE_DASH: f64 = 1.75;
/// `LAYOUT_OUTLINE_GAP` (`core/src/constants.ts:93`).
const LAYOUT_OUTLINE_GAP: f64 = 1.25;

fn is_flow_layout(node: Option<&SceneNode>) -> bool {
    node.and_then(|n| n.layout_mode.value())
        .is_some_and(|mode| matches!(mode.as_str(), "HORIZONTAL" | "VERTICAL"))
}

fn visible_children<'a>(graph: &'a Graph, container: &SceneNode) -> Vec<&'a SceneNode> {
    let Some(ids) = container.child_ids.value() else {
        return Vec::new();
    };
    ids.iter()
        .filter_map(|id| graph.node(id))
        .filter(|child| bool_truthy(&child.visible))
        .collect()
}

/// `strokeLayoutOutlines(r, canvas, graph, container, nodes, preview)` (`layout-outlines.ts:20`).
pub fn stroke_layout_outlines(
    state: &mut SkiaState,
    canvas: &Canvas,
    graph: &Graph,
    container: &SceneNode,
    nodes: &[&SceneNode],
    preview: Option<crate::RotationPreview<'_>>,
) {
    if nodes.is_empty() {
        return;
    }
    let dash = PathEffect::dash(
        &[
            (LAYOUT_OUTLINE_DASH / state.zoom) as f32,
            (LAYOUT_OUTLINE_GAP / state.zoom) as f32,
        ],
        0.0,
    );
    let color = state.outline_color(container, graph);
    state
        .paints
        .aux_stroke
        .set_stroke_width((1.0 / state.zoom) as f32);
    state.paints.aux_stroke.set_color4f(color, None);
    state.paints.aux_stroke.set_path_effect(dash);

    for node in nodes {
        let matrix = screen_matrix(graph, node, preview, state.pan_x, state.pan_y, state.zoom);
        let box_ = Rect::new(0.0, 0.0, num(&node.width) as f32, num(&node.height) as f32);
        in_node_space(canvas, &matrix, || {
            canvas.draw_rect(box_, &state.paints.aux_stroke);
        });
    }

    state.paints.aux_stroke.set_path_effect(None);
}

/// `strokeLayoutChildren(r, canvas, graph, container, preview)` (`layout-outlines.ts:52`).
pub fn stroke_layout_children(
    state: &mut SkiaState,
    canvas: &Canvas,
    graph: &Graph,
    container: &SceneNode,
    preview: Option<crate::RotationPreview<'_>>,
) {
    let children = visible_children(graph, container);
    stroke_layout_outlines(state, canvas, graph, container, &children, preview);
}

/// `drawLayoutOutlines(r, canvas, graph, selectedIds, hoveredNodeId, overlays)`
/// (`layout-outlines.ts:67`).
pub fn draw_layout_outlines(
    state: &mut SkiaState,
    canvas: &Canvas,
    graph: &Graph,
    selected_ids: &BTreeSet<JsString>,
    hovered_node_id: Option<&JsString>,
    overlays: &ScreenOverlays,
) {
    if overlays.transforming || overlays.marquee.is_some() {
        return;
    }
    let preview = overlays.rotation_preview();

    if selected_ids.len() == 1
        && let Some(selected_id) = selected_ids.iter().next()
        && let Some(parent_id) = graph
            .node(selected_id)
            .and_then(|n| n.parent_id.value().and_then(Option::as_ref))
        && let Some(parent) = graph.node(parent_id)
        && is_flow_layout(Some(parent))
        && parent.id.value() != hovered_node_id
    {
        stroke_layout_outlines(state, canvas, graph, parent, &[parent], preview);
    }

    if let Some(hovered_id) = hovered_node_id
        && let Some(hovered) = graph.node(hovered_id)
        && is_flow_layout(Some(hovered))
        && !selected_ids.contains(hovered_id)
        && selected_ids.len() <= 1
    {
        stroke_layout_children(state, canvas, graph, hovered, preview);
    }
}
