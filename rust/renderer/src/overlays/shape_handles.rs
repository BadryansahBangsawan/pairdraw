//! `canvas/overlays/shape-handles.ts` and the radius handles of `geometry/handles/shape.ts`: the
//! white circles on a selected rectangle's corners and the value the pointer's handle carries.
//! Polygon, star and ellipse (arc) handles and their editor gestures are a later batch.

use std::collections::BTreeSet;

use scene_graph::matrix::map_point;
use scene_graph::scene::Graph;
use scene_graph::scene::values::{bool_truthy, num};
use scene_graph::types::{JsString, SceneNode};
use skia_safe::{Canvas, Color4f, RRect, Rect};

use crate::SkiaState;
use crate::labels::paragraph::{build_label_paragraph, draw_label_paragraph};
use crate::overlays::selection::HANDLE_HALF_SIZE;
use crate::overlays::state::ShapeHandleHover;
use crate::overlays::text::SIZE_FONT_SIZE;

/// `SHAPE_HANDLE.minShapeSize` (`geometry/handles/shape.ts:24`): the shortest on-screen side at
/// which a shape shows its handles.
const MIN_SHAPE_SIZE: f64 = 108.0;
/// `SHAPE_HANDLE.minInset` (:26): the closest a handle comes to its corner, in screen pixels.
const MIN_INSET: f64 = 12.5;
/// `SHAPE_HANDLE.dotRadius` (:28).
const DOT_RADIUS: f64 = 1.0;
/// `SHAPE_HANDLE.labelOffset` (:32): the label's left edge and vertical centre from the pointer.
const LABEL_OFFSET_X: f64 = 10.0;
const LABEL_OFFSET_Y: f64 = -20.0;
/// `SIZE_PILL_HEIGHT`, `SIZE_PILL_PADDING_X` and `SIZE_PILL_RADIUS` (`core/src/constants.ts:75`).
const SIZE_PILL_HEIGHT: f64 = 18.0;
const SIZE_PILL_PADDING_X: f64 = 6.0;
const SIZE_PILL_RADIUS: f64 = 4.0;

const HALF_DIAGONAL: f64 = std::f64::consts::FRAC_1_SQRT_2;

/// A rectangle's corner in `RadiusCorner`'s names, and where it sits in the layer's pixels.
struct RadiusCorner {
    handle: &'static str,
    vertex: (f64, f64),
    inward: (f64, f64),
    radius: f64,
}

/// `hasShapeHandles(node)` (`handles/shape.ts:66`): rectangles take radius handles; the polygon,
/// star and ellipse handles are a later batch.
fn has_shape_handles(node: &SceneNode) -> bool {
    node.type_.value().map(|kind| kind.as_str()) == Some("RECTANGLE")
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
                radius: radius.min(max),
            }
        })
        .collect()
}

/// `shapeHandleLayout(node, geometry, viewport)` (`handles/shape.ts:185`) for a rectangle.
fn shape_handle_layout(
    state: &SkiaState,
    graph: &Graph,
    node: &SceneNode,
    preview: Option<crate::RotationPreview<'_>>,
) -> Option<Vec<(&'static str, (f64, f64))>> {
    if !has_shape_handles(node) {
        return None;
    }
    if num(&node.width).min(num(&node.height)) * state.zoom < MIN_SHAPE_SIZE {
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
    let min_distance = MIN_INSET / HALF_DIAGONAL / state.zoom;
    Some(
        rectangle_corners(node)
            .into_iter()
            .map(|corner| {
                let distance = (corner.radius / HALF_DIAGONAL).max(min_distance);
                let local = (
                    corner.vertex.0 + corner.inward.0 * distance,
                    corner.vertex.1 + corner.inward.1 * distance,
                );
                (corner.handle, map_point(&matrix, local.0, local.1))
            })
            .collect(),
    )
}

/// `shapeHandleValue(node, handle)` (`handles/shape.ts:240`) after its name. An arc handle's value
/// belongs to the ellipse handles; a corner name the node does not have reads `NaN`, as the TS
/// lookup of an unknown corner does.
fn shape_handle_value(node: &SceneNode, handle: &str) -> Option<String> {
    if matches!(handle, "arcStart" | "arcEnd" | "arcRatio") {
        return None;
    }
    if handle == "count" {
        return Some(format!("{}", num(&node.point_count)));
    }
    if handle == "ratio" {
        return Some(format!(
            "{}%",
            (num(&node.star_inner_radius) * 100.0).round()
        ));
    }
    let radius = corner_radii(node)
        .into_iter()
        .find(|(corner, _)| *corner == handle)
        .map(|(_, radius)| radius)
        .unwrap_or(f64::NAN);
    Some(format!("{}", radius.round()))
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
