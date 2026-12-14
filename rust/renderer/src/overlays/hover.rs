//! `canvas/overlays/selection.ts`'s hover and code-focus outlines: the layer's own shape stroked
//! in its screen position, sized in screen pixels.

use skia_safe::Canvas;

use scene_graph::scene::Graph;
use scene_graph::scene::values::num;
use scene_graph::types::{JsString, SceneNode};

use crate::SkiaState;
use crate::overlays::outline::{in_node_space, screen_matrix};

/// `CODE_FOCUS_FILL_ALPHA` (`core/src/constants.ts:86`).
const CODE_FOCUS_FILL_ALPHA: f64 = 0.1;
/// `SECTION_HOVER_STROKE_WIDTH` (`constants.ts:125`).
const SECTION_HOVER_STROKE_WIDTH: f64 = 2.0;

fn kind_of(node: &SceneNode) -> String {
    node.type_
        .value()
        .map(|kind| kind.as_str().to_owned())
        .unwrap_or_default()
}

/// `drawHoverHighlight(r, canvas, graph, hoveredNodeId, preview)` (`selection.ts:36`).
pub fn draw_hover_highlight(
    state: &mut SkiaState,
    canvas: &Canvas,
    graph: &Graph,
    hovered_node_id: Option<&JsString>,
    preview: Option<crate::RotationPreview<'_>>,
) {
    let Some(node) = hovered_node_id.and_then(|id| graph.node(id)) else {
        return;
    };
    if kind_of(node) == "CONNECTOR" {
        crate::overlays::connectors::draw_connector_hover(state, canvas, graph, node, preview);
        return;
    }
    let width = if kind_of(node) == "SECTION" {
        SECTION_HOVER_STROKE_WIDTH
    } else {
        1.0
    } / state.zoom;
    let color = state.outline_color(node, graph);
    state.paints.stroke.set_color4f(color, None);
    state.paints.stroke.set_stroke_width(width as f32);
    state.paints.stroke.set_path_effect(None);
    let matrix = screen_matrix(graph, node, preview, state.pan_x, state.pan_y, state.zoom);
    in_node_space(canvas, &matrix, || {
        let _ = crate::strokes::stroke_node_shape(state, canvas, node);
    });
}

/// `drawCodeFocus(r, canvas, graph, nodeId, preview)` (`selection.ts:62`).
pub fn draw_code_focus(
    state: &mut SkiaState,
    canvas: &Canvas,
    graph: &Graph,
    node_id: Option<&JsString>,
    preview: Option<crate::RotationPreview<'_>>,
) {
    let Some(node) = node_id.and_then(|id| graph.node(id)) else {
        return;
    };
    let component = matches!(
        kind_of(node).as_str(),
        "COMPONENT" | "COMPONENT_SET" | "INSTANCE"
    );
    let fill = if component {
        state.comp_color(CODE_FOCUS_FILL_ALPHA)
    } else {
        state.sel_color(CODE_FOCUS_FILL_ALPHA)
    };
    let stroke = if component {
        state.comp_color(1.0)
    } else {
        state.sel_color(1.0)
    };
    let matrix = screen_matrix(graph, node, preview, state.pan_x, state.pan_y, state.zoom);
    let width = 1.0 / state.zoom;
    in_node_space(canvas, &matrix, || {
        state.paints.stroke.set_color4f(fill, None);
        state.paints.stroke.set_style(skia_safe::paint::Style::Fill);
        state.paints.stroke.set_path_effect(None);
        let _ = crate::strokes::stroke_node_shape(state, canvas, node);
        state
            .paints
            .stroke
            .set_style(skia_safe::paint::Style::Stroke);
        state.paints.stroke.set_color4f(stroke, None);
        state.paints.stroke.set_stroke_width(width as f32);
        let _ = crate::strokes::stroke_node_shape(state, canvas, node);
        state
            .paints
            .stroke
            .set_style(skia_safe::paint::Style::Stroke);
    });
    let _ = num(&node.width);
}
