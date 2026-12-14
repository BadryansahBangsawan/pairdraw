//! `canvas/overlays/connectors.ts`: a connector's hover and selection chrome (its line traced as
//! drawn, its route handles and end dots) and the layer an end would attach to.

use scene_graph::matrix::{Mat3, map_point, multiply};
use scene_graph::scene::Graph;
use scene_graph::scene::coordinate::Bounds;
use scene_graph::scene::values::num;
use scene_graph::types::{ConnectorLineType, SceneNode};
use skia_safe::{Canvas, RRect, Rect};

use crate::SkiaState;
use crate::overlays::state::ConnectorTarget;

/// `CONNECTOR_HANDLE_RADIUS` and the magnet dot's radius (`connectors.ts:16`).
const CONNECTOR_HANDLE_RADIUS: f32 = 5.0;
const MAGNET_DOT_RADIUS: f32 = 4.0;
/// `CONNECTOR_SEGMENT_HANDLE` (`geometry/connectors.ts:32`).
const SEGMENT_HANDLE_LENGTH: f64 = 20.0;
const SEGMENT_HANDLE_THICKNESS: f64 = 6.0;

/// `strokeConnectorLine` (`connectors.ts:21`): the connector's line path in screen space.
fn stroke_connector_line(
    canvas: &Canvas,
    graph: &Graph,
    connector: &SceneNode,
    paint: &skia_safe::Paint,
    preview: Option<crate::RotationPreview<'_>>,
    state: &SkiaState,
) {
    let Some(parts) = graph.connector_sublayers(connector) else {
        return;
    };
    let Some(line) = graph.node(&parts.line) else {
        return;
    };
    let Some(network) = line.vector_network.value().and_then(Option::as_ref) else {
        return;
    };
    let corner_radius = num(&line.corner_radius);
    let Ok(paths) = crate::paths::vector_network_to_path(network, corner_radius) else {
        return;
    };
    let matrix = crate::overlays::outline::screen_matrix(
        graph,
        line,
        preview,
        state.pan_x,
        state.pan_y,
        state.zoom,
    );
    canvas.save();
    canvas.concat(&crate::sk_matrix(&matrix));
    for path in &paths {
        canvas.draw_path(path, paint);
    }
    canvas.restore();
}

fn draw_dot(state: &mut SkiaState, canvas: &Canvas, point: (f64, f64), radius: f32, filled: bool) {
    state.paints.aux_fill.set_mask_filter(None);
    let color = if filled {
        state.sel_color(1.0)
    } else {
        skia_safe::Color4f::new(1.0, 1.0, 1.0, 1.0)
    };
    state.paints.aux_fill.set_color4f(color, None);
    canvas.draw_circle(
        (point.0 as f32, point.1 as f32),
        radius,
        &state.paints.aux_fill,
    );
    state.paints.aux_stroke.set_path_effect(None);
    state.paints.aux_stroke.set_stroke_width(1.0);
    state
        .paints
        .aux_stroke
        .set_color4f(state.sel_color(1.0), None);
    canvas.draw_circle(
        (point.0 as f32, point.1 as f32),
        radius,
        &state.paints.aux_stroke,
    );
}

/// `drawConnectorHover` (`connectors.ts:53`): a connector's line, not the box around its route.
pub fn draw_connector_hover(
    state: &mut SkiaState,
    canvas: &Canvas,
    graph: &Graph,
    connector: &SceneNode,
    preview: Option<crate::RotationPreview<'_>>,
) {
    state.paints.aux_stroke.set_path_effect(None);
    state
        .paints
        .aux_stroke
        .set_color4f(state.sel_color(1.0), None);
    state
        .paints
        .aux_stroke
        .set_stroke_width((2.0 / state.zoom) as f32);
    stroke_connector_line(
        canvas,
        graph,
        connector,
        &state.paints.aux_stroke,
        preview,
        state,
    );
}

fn curve_midpoint(piece: &scene_graph::scene::connectors::Piece) -> (f64, f64) {
    (
        (piece.from.x + 3.0 * piece.handle_from.x + 3.0 * piece.handle_to.x + piece.to.x) / 8.0,
        (piece.from.y + 3.0 * piece.handle_from.y + 3.0 * piece.handle_to.y + piece.to.y) / 8.0,
    )
}

/// `drawConnectorRouteHandles` (`connectors.ts:69`).
fn draw_connector_route_handles(
    state: &mut SkiaState,
    canvas: &Canvas,
    graph: &Graph,
    connector: &SceneNode,
    preview: Option<crate::RotationPreview<'_>>,
) {
    let line_type = connector.connector_line_type.value().copied();
    if line_type == Some(ConnectorLineType::Straight) {
        return;
    }
    let Ok(Some(route)) = graph.connector_route(connector) else {
        return;
    };
    // The route runs in the connector's parent's axes; the connector only moves it.
    let screen_matrix = crate::overlays::outline::screen_matrix(
        graph,
        connector,
        preview,
        state.pan_x,
        state.pan_y,
        state.zoom,
    );
    let translate: Mat3 = [
        1.0,
        0.0,
        -num(&connector.x),
        0.0,
        1.0,
        -num(&connector.y),
        0.0,
        0.0,
        1.0,
    ];
    let to_screen = multiply(&screen_matrix, &translate);

    state.paints.aux_fill.set_mask_filter(None);
    state
        .paints
        .aux_fill
        .set_color4f(state.sel_color(1.0), None);
    if line_type == Some(ConnectorLineType::Curved) {
        if let Some(piece) = route.pieces.first() {
            let midpoint = curve_midpoint(piece);
            let point = map_point(&to_screen, midpoint.0, midpoint.1);
            canvas.draw_circle(
                (point.0 as f32, point.1 as f32),
                CONNECTOR_HANDLE_RADIUS,
                &state.paints.aux_fill,
            );
        }
        return;
    }
    for piece in &route.pieces {
        let from = map_point(&to_screen, piece.from.x, piece.from.y);
        let to = map_point(&to_screen, piece.to.x, piece.to.y);
        let length = ((to.0 - from.0).powi(2) + (to.1 - from.1).powi(2)).sqrt();
        if length == 0.0 {
            continue;
        }
        let at = ((from.0 + to.0) / 2.0, (from.1 + to.1) / 2.0);
        let vertical = (to.0 - from.0).abs() < (to.1 - from.1).abs();
        let along = length.min(SEGMENT_HANDLE_LENGTH);
        let (width, height) = if vertical {
            (SEGMENT_HANDLE_THICKNESS, along)
        } else {
            (along, SEGMENT_HANDLE_THICKNESS)
        };
        canvas.draw_rrect(
            RRect::new_rect_xy(
                Rect::new(
                    (at.0 - width / 2.0) as f32,
                    (at.1 - height / 2.0) as f32,
                    (at.0 + width / 2.0) as f32,
                    (at.1 + height / 2.0) as f32,
                ),
                (SEGMENT_HANDLE_THICKNESS / 2.0) as f32,
                (SEGMENT_HANDLE_THICKNESS / 2.0) as f32,
            ),
            &state.paints.aux_fill,
        );
    }
}

/// `drawConnectorSelection` (`connectors.ts:97`).
pub fn draw_connector_selection(
    state: &mut SkiaState,
    canvas: &Canvas,
    graph: &Graph,
    connector: &SceneNode,
    preview: Option<crate::RotationPreview<'_>>,
) {
    draw_connector_hover(state, canvas, graph, connector, preview);
    draw_connector_route_handles(state, canvas, graph, connector, preview);
    let Some((line, start, end)) = graph.connector_line_ends(connector) else {
        return;
    };
    let Some(line) = graph.node(&line) else {
        return;
    };
    let matrix = crate::overlays::outline::screen_matrix(
        graph,
        line,
        preview,
        state.pan_x,
        state.pan_y,
        state.zoom,
    );
    let start = map_point(&matrix, start.x, start.y);
    let end = map_point(&matrix, end.x, end.y);
    draw_dot(state, canvas, start, CONNECTOR_HANDLE_RADIUS, false);
    draw_dot(state, canvas, end, CONNECTOR_HANDLE_RADIUS, false);
}

/// `drawConnectorTarget` (`connectors.ts:115`): the outline and side dots of the layer an end
/// would attach to, the dot of the side it would take filled.
pub fn draw_connector_target(
    state: &mut SkiaState,
    canvas: &Canvas,
    graph: &Graph,
    target: Option<&ConnectorTarget>,
    preview: Option<crate::RotationPreview<'_>>,
) {
    let Some(target) = target else {
        return;
    };
    let Some(node) = graph.node(&target.node_id) else {
        return;
    };
    crate::overlays::hover::draw_hover_highlight(
        state,
        canvas,
        graph,
        Some(&target.node_id),
        preview,
    );
    if graph.page_of(&target.node_id).is_none() {
        return;
    }
    let world = crate::scene::world_matrix(graph, node, None);
    let bounds: Bounds = scene_graph::scene::coordinate::axis_aligned_bounds_at(node, &world);
    let center_x = bounds.x + bounds.width / 2.0;
    let center_y = bounds.y + bounds.height / 2.0;
    let sides = [
        ("TOP", center_x, bounds.y),
        ("RIGHT", bounds.x + bounds.width, center_y),
        ("BOTTOM", center_x, bounds.y + bounds.height),
        ("LEFT", bounds.x, center_y),
    ];
    let view = crate::overlays::outline::viewport_matrix(state.pan_x, state.pan_y, state.zoom);
    for (side, x, y) in sides {
        let point = map_point(&view, x, y);
        draw_dot(
            state,
            canvas,
            point,
            MAGNET_DOT_RADIUS,
            side == target.magnet,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::curve_midpoint;
    use scene_graph::scene::connectors::{Piece, Pt};

    #[test]
    fn a_curve_midpoint_is_the_cubic_at_half() {
        let point = |x, y| Pt { x, y };
        let piece = Piece {
            from: point(0.0, 0.0),
            to: point(10.0, 0.0),
            handle_from: point(2.0, 0.0),
            handle_to: point(8.0, 0.0),
        };
        // (0 + 3*2 + 3*8 + 10) / 8.
        assert!((curve_midpoint(&piece).0 - 5.0).abs() < 1e-12);
        assert!((curve_midpoint(&piece).1).abs() < 1e-12);
    }
}
