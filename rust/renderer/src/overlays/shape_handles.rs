//! `canvas/overlays/shape-handles.ts` and `geometry/handles/{shape,arc}.ts`: the white circles on
//! a selected rectangle's corners, a polygon's or star's points, or an ellipse's arc, and the
//! value the pointer's handle carries.

use std::collections::BTreeSet;

use scene_graph::matrix::map_point;
use scene_graph::scene::Graph;
use scene_graph::scene::polygon::polygon_corners;
use scene_graph::scene::values::{bool_truthy, num};
use scene_graph::types::{ArcData, JsString, SceneNode};
use skia_safe::{Canvas, Color4f, RRect, Rect};

use crate::SkiaState;
use crate::labels::paragraph::{build_label_paragraph, draw_label_paragraph};
use crate::overlays::selection::HANDLE_HALF_SIZE;
use crate::overlays::state::ShapeHandleHover;
use crate::overlays::text::SIZE_FONT_SIZE;

/// `SHAPE_HANDLE.minShapeSize`, `minInset`, `dotRadius` and `labelOffset`
/// (`geometry/handles/shape.ts:20`).
const MIN_SHAPE_SIZE: f64 = 108.0;
const MIN_INSET: f64 = 12.5;
const DOT_RADIUS: f64 = 1.0;
const LABEL_OFFSET_X: f64 = 10.0;
const LABEL_OFFSET_Y: f64 = -20.0;
/// `ARC_HANDLE.minShapeSize` and `edgeInset` (`geometry/handles/arc.ts:11`).
const ARC_MIN_SHAPE_SIZE: f64 = 75.0;
const ARC_EDGE_INSET: f64 = 10.0;
/// `SIZE_PILL_HEIGHT`, `SIZE_PILL_PADDING_X` and `SIZE_PILL_RADIUS` (`core/src/constants.ts:75`).
const SIZE_PILL_HEIGHT: f64 = 18.0;
const SIZE_PILL_PADDING_X: f64 = 6.0;
const SIZE_PILL_RADIUS: f64 = 4.0;

const HALF_DIAGONAL: f64 = std::f64::consts::FRAC_1_SQRT_2;
const FULL_TURN: f64 = 2.0 * std::f64::consts::PI;
/// How close to a full turn a sweep draws and edits as a whole ellipse: 0.01°.
const WHOLE_TOLERANCE: f64 = 0.01 * std::f64::consts::PI / 180.0;

/// A rectangle's corner in `RadiusCorner`'s names, and where it sits in the layer's pixels.
struct RadiusCorner {
    handle: &'static str,
    vertex: (f64, f64),
    inward: (f64, f64),
    factor: f64,
    radius: f64,
}

/// `hasShapeHandles(node)` (`handles/shape.ts:66`).
fn has_shape_handles(node: &SceneNode) -> bool {
    matches!(
        node.type_.value().map(|kind| kind.as_str()),
        Some("RECTANGLE" | "POLYGON" | "STAR" | "ELLIPSE")
    )
}

/// `cornerRadii(node)` (`handles/shape.ts:75`).
fn corner_radii(node: &SceneNode) -> [(&'static str, f64); 4] {
    if !bool_truthy(&node.independent_corners) {
        let radius = num(&node.corner_radius);
        return [
            ("topLeft", radius),
            ("topRight", radius),
            ("bottomRight", radius),
            ("bottomLeft", radius),
        ];
    }
    [
        ("topLeft", num(&node.top_left_radius)),
        ("topRight", num(&node.top_right_radius)),
        ("bottomRight", num(&node.bottom_right_radius)),
        ("bottomLeft", num(&node.bottom_left_radius)),
    ]
}

/// `rectangleCorners(node)` (`handles/shape.ts:112`).
fn rectangle_corners(node: &SceneNode) -> Vec<RadiusCorner> {
    let width = num(&node.width);
    let height = num(&node.height);
    let max = width.min(height) / 2.0;
    corner_radii(node)
        .into_iter()
        .map(|(handle, radius)| {
            let left = handle == "topLeft" || handle == "bottomLeft";
            let top = handle == "topLeft" || handle == "topRight";
            RadiusCorner {
                handle,
                vertex: (
                    if left { 0.0 } else { width },
                    if top { 0.0 } else { height },
                ),
                inward: (
                    (if left { 1.0 } else { -1.0 }) * HALF_DIAGONAL,
                    (if top { 1.0 } else { -1.0 }) * HALF_DIAGONAL,
                ),
                factor: HALF_DIAGONAL,
                radius: radius.min(max),
            }
        })
        .collect()
}

/// `polygonPoint(node)` (`handles/shape.ts:128`): the top point of a polygon or star.
fn polygon_point(node: &SceneNode) -> Option<RadiusCorner> {
    let corners = polygon_corners(node);
    let top = corners.first()?;
    let bisector = (
        top.outgoing.0 - top.incoming.0,
        top.outgoing.1 - top.incoming.1,
    );
    let length = (bisector.0 * bisector.0 + bisector.1 * bisector.1).sqrt();
    if length == 0.0 {
        return None;
    }
    Some(RadiusCorner {
        handle: "point",
        vertex: top.vertex,
        inward: (bisector.0 / length, bisector.1 / length),
        factor: (top.turn / 2.0).cos(),
        radius: top.radius,
    })
}

/// `radiusCorners(node)` (`handles/shape.ts:147`).
fn radius_corners(node: &SceneNode) -> Vec<RadiusCorner> {
    if node.type_.value().map(|kind| kind.as_str()) == Some("RECTANGLE") {
        rectangle_corners(node)
    } else {
        polygon_point(node).into_iter().collect()
    }
}

/// `pointHandles(node)` (`handles/shape.ts:154`): a polygon's count handle and a star's ratio and
/// count handles.
fn point_handles(node: &SceneNode) -> Vec<(&'static str, (f64, f64))> {
    let kind = node.type_.value().map(|kind| kind.as_str());
    if kind != Some("POLYGON") && kind != Some("STAR") {
        return Vec::new();
    }
    let corners = polygon_corners(node);
    let on_outline = |index: usize| -> Option<(f64, f64)> {
        let corner = corners.get(index)?;
        let bisector = (
            corner.outgoing.0 - corner.incoming.0,
            corner.outgoing.1 - corner.incoming.1,
        );
        let length = (bisector.0 * bisector.0 + bisector.1 * bisector.1).sqrt();
        let inset = if length > 0.0 {
            corner.radius / (corner.turn / 2.0).cos() - corner.radius
        } else {
            0.0
        };
        let (offset_x, offset_y) = if length > 0.0 {
            (bisector.0 / length * inset, bisector.1 / length * inset)
        } else {
            (0.0, 0.0)
        };
        Some((corner.vertex.0 + offset_x, corner.vertex.1 + offset_y))
    };
    if kind == Some("POLYGON") {
        return on_outline(1)
            .map(|local| vec![("count", local)])
            .unwrap_or_default();
    }
    let mut handles = Vec::new();
    if let Some(local) = on_outline(1) {
        handles.push(("ratio", local));
    }
    if let Some(local) = on_outline(2) {
        handles.push(("count", local));
    }
    handles
}

/// `arcOf(node)` (`handles/arc.ts:31`).
fn arc_of(node: &SceneNode) -> ArcData {
    node.arc_data
        .value()
        .and_then(Option::as_ref)
        .cloned()
        .unwrap_or(ArcData {
            ending_angle: FULL_TURN,
            inner_radius: 0.0,
            starting_angle: 0.0,
        })
}

fn is_whole_arc(arc: &ArcData) -> bool {
    (arc.ending_angle - arc.starting_angle).abs() >= FULL_TURN - WHOLE_TOLERANCE
}

/// `onEllipse(node, angle, share)` (`handles/arc.ts:43`).
fn on_ellipse(node: &SceneNode, angle: f64, share: f64) -> (f64, f64) {
    let rx = num(&node.width) / 2.0;
    let ry = num(&node.height) / 2.0;
    (rx + rx * share * angle.cos(), ry + ry * share * angle.sin())
}

/// `insideEdge(node, angle, inset)` (`handles/arc.ts:51`).
fn inside_edge(node: &SceneNode, angle: f64, inset: f64) -> (f64, f64) {
    let edge = on_ellipse(node, angle, 1.0);
    let center = (num(&node.width) / 2.0, num(&node.height) / 2.0);
    let dx = edge.0 - center.0;
    let dy = edge.1 - center.1;
    let length = (dx * dx + dy * dy).sqrt();
    if length == 0.0 {
        return edge;
    }
    let share = (length - inset).max(0.0) / length;
    (center.0 + dx * share, center.1 + dy * share)
}

/// `arcHandles(node, zoom)` (`handles/arc.ts:70`).
fn arc_handles(node: &SceneNode, zoom: f64) -> Vec<(&'static str, (f64, f64))> {
    let arc = arc_of(node);
    let middle = (1.0 + arc.inner_radius) / 2.0;
    let ratio = (
        "arcRatio",
        on_ellipse(
            node,
            (arc.starting_angle + arc.ending_angle) / 2.0,
            arc.inner_radius,
        ),
    );
    if is_whole_arc(&arc) {
        if arc.inner_radius == 0.0 {
            return vec![(
                "arcEnd",
                inside_edge(node, arc.starting_angle, ARC_EDGE_INSET / zoom),
            )];
        }
        return vec![
            ("arcEnd", on_ellipse(node, arc.starting_angle, middle)),
            ratio,
        ];
    }
    vec![
        ("arcEnd", on_ellipse(node, arc.ending_angle, middle)),
        ("arcStart", on_ellipse(node, arc.starting_angle, middle)),
        ratio,
    ]
}

/// `shapeHandleLayout(node, geometry, viewport)` (`handles/shape.ts:185`).
fn shape_handle_layout(
    state: &SkiaState,
    graph: &Graph,
    node: &SceneNode,
    preview: Option<crate::RotationPreview<'_>>,
) -> Option<Vec<(&'static str, (f64, f64))>> {
    if !has_shape_handles(node) {
        return None;
    }
    let kind = node.type_.value().map(|kind| kind.as_str());
    let min_size = if kind == Some("ELLIPSE") {
        ARC_MIN_SHAPE_SIZE
    } else {
        MIN_SHAPE_SIZE
    };
    if num(&node.width).min(num(&node.height)) * state.zoom < min_size {
        return None;
    }
    let matrix = crate::overlays::outline::screen_matrix(
        graph,
        node,
        preview,
        state.pan_x,
        state.pan_y,
        state.zoom,
    );
    if kind == Some("ELLIPSE") {
        return Some(
            arc_handles(node, state.zoom)
                .into_iter()
                .map(|(handle, local)| (handle, map_point(&matrix, local.0, local.1)))
                .collect(),
        );
    }
    let min_distance = MIN_INSET / HALF_DIAGONAL / state.zoom;
    let mut handles: Vec<(&'static str, (f64, f64))> = radius_corners(node)
        .into_iter()
        .map(|corner| {
            let distance = (corner.radius / corner.factor).max(min_distance);
            let local = (
                corner.vertex.0 + corner.inward.0 * distance,
                corner.vertex.1 + corner.inward.1 * distance,
            );
            (corner.handle, map_point(&matrix, local.0, local.1))
        })
        .collect();
    for (handle, local) in point_handles(node) {
        handles.push((handle, map_point(&matrix, local.0, local.1)));
    }
    Some(handles)
}

fn one_decimal(value: f64) -> String {
    let rounded = canvas_pure::js_helpers::js_math_round(value * 10.0) / 10.0;
    let value = if rounded == 0.0 { 0.0 } else { rounded };
    format!("{value}")
}

/// `arcHandleValue(node, handle)` (`handles/arc.ts:172`).
fn arc_handle_value(node: &SceneNode, handle: &str) -> String {
    let arc = arc_of(node);
    if handle == "arcStart" {
        return format!(
            "{}°",
            one_decimal(arc.starting_angle * 180.0 / std::f64::consts::PI)
        );
    }
    if handle == "arcEnd" {
        return format!(
            "{}%",
            one_decimal((arc.ending_angle - arc.starting_angle) / FULL_TURN * 100.0)
        );
    }
    format!("{}%", one_decimal(arc.inner_radius * 100.0))
}

fn is_arc_handle(handle: &str) -> bool {
    matches!(handle, "arcStart" | "arcEnd" | "arcRatio")
}

/// `shapeHandleValue(node, handle)` (`handles/shape.ts:240`) after its name.
fn shape_handle_value(node: &SceneNode, handle: &str) -> Option<String> {
    if is_arc_handle(handle) {
        return Some(arc_handle_value(node, handle));
    }
    if handle == "count" {
        return Some(format!("{}", num(&node.point_count)));
    }
    if handle == "ratio" {
        return Some(format!(
            "{}%",
            canvas_pure::js_helpers::js_math_round(num(&node.star_inner_radius) * 100.0)
        ));
    }
    let radius = if handle == "point" {
        num(&node.corner_radius)
    } else {
        corner_radii(node)
            .into_iter()
            .find(|(corner, _)| *corner == handle)
            .map(|(_, radius)| radius)
            .unwrap_or(f64::NAN)
    };
    Some(format!(
        "{}",
        canvas_pure::js_helpers::js_math_round(radius)
    ))
}

/// `drawShapeHandles(r, canvas, graph, selectedIds, hover, preview)` (`shape-handles.ts:29`).
pub fn draw_shape_handles(
    state: &mut SkiaState,
    canvas: &Canvas,
    graph: &Graph,
    selected_ids: &BTreeSet<JsString>,
    hover: Option<&ShapeHandleHover>,
    preview: Option<crate::RotationPreview<'_>>,
) {
    let Some(hover) = hover else {
        return;
    };
    if selected_ids.len() != 1 || !selected_ids.contains(&hover.node_id) {
        return;
    }
    let Some(node) = graph.node(&hover.node_id) else {
        return;
    };
    let Some(handles) = shape_handle_layout(state, graph, node, preview) else {
        return;
    };
    let color = state.outline_color(node, graph);
    state.paints.aux_fill.set_mask_filter(None);
    state.paints.aux_stroke.set_path_effect(None);
    state.paints.aux_stroke.set_stroke_width(1.0);
    state.paints.aux_stroke.set_color4f(color, None);
    for (handle, point) in &handles {
        state.paints.aux_fill.set_color(skia_safe::Color::WHITE);
        let center = (point.0 as f32, point.1 as f32);
        canvas.draw_circle(center, HANDLE_HALF_SIZE as f32, &state.paints.aux_fill);
        canvas.draw_circle(center, HANDLE_HALF_SIZE as f32, &state.paints.aux_stroke);
        if !hover.single && *handle != "arcStart" {
            continue;
        }
        state.paints.aux_fill.set_color4f(color, None);
        canvas.draw_circle(center, DOT_RADIUS as f32, &state.paints.aux_fill);
    }

    let Some(handle) = hover.handle.as_deref() else {
        return;
    };
    let Some(host) = state.font_host.clone() else {
        return;
    };
    let Some(value) = shape_handle_value(node, handle) else {
        return;
    };
    // A paragraph rather than the size label's single font, so every script has a fallback face.
    let text = format!("{} {}", hover.label, value);
    let white = Color4f::new(1.0, 1.0, 1.0, 1.0);
    let units: Vec<u16> = text.encode_utf16().collect();
    let Ok(measured) = build_label_paragraph(
        host.faces(),
        &units,
        SIZE_FONT_SIZE,
        f64::INFINITY,
        white,
        400.0,
    ) else {
        return;
    };
    let left = hover.pointer.x + LABEL_OFFSET_X;
    let top = hover.pointer.y + LABEL_OFFSET_Y - SIZE_PILL_HEIGHT / 2.0;
    state.paints.aux_fill.set_color4f(color, None);
    canvas.draw_rrect(
        RRect::new_rect_xy(
            Rect::new(
                left as f32,
                top as f32,
                (left + measured.width + SIZE_PILL_PADDING_X * 2.0) as f32,
                (top + SIZE_PILL_HEIGHT) as f32,
            ),
            SIZE_PILL_RADIUS as f32,
            SIZE_PILL_RADIUS as f32,
        ),
        &state.paints.aux_fill,
    );
    draw_label_paragraph(
        &measured.paragraph,
        canvas,
        left + SIZE_PILL_PADDING_X,
        top + (SIZE_PILL_HEIGHT - measured.height) / 2.0,
    );
}

#[cfg(test)]
mod tests {
    use super::one_decimal;

    #[test]
    fn handle_values_show_one_decimal_and_zero_for_a_zero_round() {
        assert_eq!(one_decimal(45.0), "45");
        assert_eq!(one_decimal(45.25), "45.3");
        assert_eq!(one_decimal(0.04), "0");
        assert_eq!(one_decimal(-0.04), "0");
        assert_eq!(one_decimal(359.96), "360");
    }
}
