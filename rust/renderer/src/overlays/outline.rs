//! `canvas/overlays/outline.ts`: editor chrome drawn in a layer's own coordinates, with strokes
//! and dashes sized in screen pixels at the live zoom.

use scene_graph::matrix::{Mat3, multiply, rotated, scaled};
use scene_graph::scene::Graph;
use scene_graph::types::SceneNode;
use skia_safe::{Canvas, Color4f, PathEffect};

use crate::SkiaState;

/// `viewportMatrix(viewport)` (`geometry/scene.ts:23`).
pub fn viewport_matrix(pan_x: f64, pan_y: f64, zoom: f64) -> Mat3 {
    multiply(
        &[1.0, 0.0, pan_x, 0.0, 1.0, pan_y, 0.0, 0.0, 1.0],
        &scaled(zoom, zoom, 0.0, 0.0),
    )
}

/// `createSceneGeometry(graph, preview).screenMatrix(node, viewport)`.
pub fn screen_matrix(
    graph: &Graph,
    node: &SceneNode,
    preview: Option<crate::RotationPreview<'_>>,
    pan_x: f64,
    pan_y: f64,
    zoom: f64,
) -> Mat3 {
    multiply(
        &viewport_matrix(pan_x, pan_y, zoom),
        &crate::scene::world_matrix(graph, node, preview),
    )
}

/// `inNodeSpace(r, canvas, geometry, node, draw)`: run `draw` with the layer's screen matrix.
pub fn in_node_space(canvas: &Canvas, matrix: &Mat3, draw: impl FnOnce()) {
    canvas.save();
    canvas.concat(&crate::sk_matrix(matrix));
    draw();
    canvas.restore();
}

/// `withScreenStroke(r, stroke, draw)`: `auxStroke` at `width` (1 by default) screen pixels.
pub fn with_screen_stroke(
    state: &mut SkiaState,
    color: Color4f,
    width: f64,
    dash: Option<[f64; 2]>,
    draw: impl FnOnce(&skia_safe::Paint),
) {
    let effect = dash.and_then(|[dash, gap]| {
        PathEffect::dash(
            &[
                dash as f32 / state.zoom as f32,
                gap as f32 / state.zoom as f32,
            ],
            0.0,
        )
    });
    state
        .paints
        .aux_stroke
        .set_stroke_width((width / state.zoom) as f32);
    state.paints.aux_stroke.set_color4f(color, None);
    state.paints.aux_stroke.set_path_effect(effect);
    draw(&state.paints.aux_stroke);
    state.paints.aux_stroke.set_path_effect(None);
}

/// `outlineNode(r, canvas, graph, nodeId, stroke, preview)`: the layer's own box, outlined.
pub fn outline_node(
    state: &mut SkiaState,
    canvas: &Canvas,
    graph: &Graph,
    node_id: Option<&scene_graph::types::JsString>,
    color: Color4f,
    width: f64,
    preview: Option<crate::RotationPreview<'_>>,
) {
    let Some(node) = node_id.and_then(|id| graph.node(id)) else {
        return;
    };
    let matrix = screen_matrix(graph, node, preview, state.pan_x, state.pan_y, state.zoom);
    let box_ = skia_safe::Rect::new(
        0.0,
        0.0,
        scene_graph::scene::values::num(&node.width) as f32,
        scene_graph::scene::values::num(&node.height) as f32,
    );
    in_node_space(canvas, &matrix, || {
        with_screen_stroke(state, color, width, None, |paint| {
            canvas.draw_rect(box_, paint);
        });
    });
}

/// `Matrix.rotated(angle)` around the origin, exposed for callers that place chrome.
pub fn rotated_about_origin(radians: f64) -> Mat3 {
    rotated(radians, 0.0, 0.0)
}
