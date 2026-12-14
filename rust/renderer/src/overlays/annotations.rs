//! `canvas/overlays/annotations.ts`: the annotation dots Figma's View › Annotations shows, and
//! the measured distances between annotated layers.

use scene_graph::scene::Graph;
use scene_graph::scene::coordinate::{Bounds, axis_aligned_bounds_at};
use scene_graph::types::{JsString, SceneNode};
use skia_safe::{Canvas, Color4f, Rect};

use crate::SkiaState;

/// `CATEGORY_COLORS` (`annotations.ts:13`).
const CATEGORY_COLORS: &[(&str, Color4f)] = &[
    ("yellow", Color4f::new(0.96, 0.78, 0.2, 1.0)),
    ("orange", Color4f::new(0.95, 0.55, 0.2, 1.0)),
    ("red", Color4f::new(0.9, 0.3, 0.3, 1.0)),
    ("pink", Color4f::new(0.9, 0.45, 0.7, 1.0)),
    ("violet", Color4f::new(0.6, 0.45, 0.9, 1.0)),
    ("blue", Color4f::new(0.3, 0.55, 0.9, 1.0)),
    ("teal", Color4f::new(0.2, 0.7, 0.65, 1.0)),
    ("green", Color4f::new(0.35, 0.7, 0.35, 1.0)),
];
const MARKER_SIZE: f64 = 8.0;
const DOT_ALPHA: f64 = 0.9;
const MEASUREMENT_COLOR: Color4f = Color4f::new(0.4, 0.4, 0.4, 0.9);

/// The layer's page-space box (`getAxisAlignedWorldBounds` of `coordinate.ts`).
fn world_bounds(graph: &Graph, node: &SceneNode) -> Bounds {
    axis_aligned_bounds_at(node, &crate::scene::world_matrix(graph, node, None))
}

/// `annotationMarker(bounds, r)` (`annotations.ts:29`).
fn marker(bounds: &Bounds, state: &SkiaState) -> Rect {
    Rect::new(
        (bounds.x * state.zoom + state.pan_x) as f32,
        (bounds.y * state.zoom + state.pan_y) as f32,
        (bounds.x * state.zoom + state.pan_x + MARKER_SIZE) as f32,
        (bounds.y * state.zoom + state.pan_y + MARKER_SIZE) as f32,
    )
}

/// `anchor(bounds, side, r)` (`annotations.ts:54`).
fn anchor(bounds: &Bounds, side: &str, state: &SkiaState) -> (f64, f64) {
    let mut x = bounds.x + bounds.width / 2.0;
    if side == "LEFT" {
        x = bounds.x;
    }
    if side == "RIGHT" {
        x = bounds.x + bounds.width;
    }
    let mut y = bounds.y + bounds.height / 2.0;
    if side == "TOP" {
        y = bounds.y;
    }
    if side == "BOTTOM" {
        y = bounds.y + bounds.height;
    }
    (x * state.zoom + state.pan_x, y * state.zoom + state.pan_y)
}

fn category_color(category_id: Option<&JsString>, graph: &Graph) -> Color4f {
    let Some(category) = category_id.and_then(|id| graph.annotation_categories.get(id)) else {
        return Color4f::new(0.96, 0.78, 0.2, 1.0);
    };
    let js_value::JsValue::Object(object) = category else {
        return Color4f::new(0.96, 0.78, 0.2, 1.0);
    };
    let Some(js_value::JsValue::String(units)) = object.get("color") else {
        return Color4f::new(0.96, 0.78, 0.2, 1.0);
    };
    let name = String::from_utf16_lossy(units);
    CATEGORY_COLORS
        .iter()
        .find(|(key, _)| *key == name)
        .map(|(_, color)| *color)
        .unwrap_or(Color4f::new(0.96, 0.78, 0.2, 1.0))
}

/// `drawAnnotationOverlays(r, canvas, graph, overlays)` (`annotations.ts:87`).
pub fn draw_annotation_overlays(
    state: &mut SkiaState,
    canvas: &Canvas,
    graph: &Graph,
    show_annotations: bool,
) {
    if !show_annotations {
        return;
    }
    let annotated: Vec<&SceneNode> = graph
        .nodes()
        .filter(|node| {
            scene_graph::scene::values::bool_truthy(&node.visible)
                && node
                    .annotations
                    .value()
                    .is_some_and(|annotations| !annotations.is_empty())
        })
        .collect();
    if annotated.is_empty()
        && !graph.nodes().any(|node| {
            node.measurements
                .value()
                .is_some_and(|measurements| !measurements.is_empty())
        })
    {
        return;
    }
    state
        .paints
        .aux_stroke
        .set_stroke_width((1.0 / state.zoom) as f32);
    state.paints.aux_stroke.set_color4f(MEASUREMENT_COLOR, None);
    for node in &annotated {
        let bounds = world_bounds(graph, node);
        let area = marker(&bounds, state);
        let category = node
            .annotations
            .value()
            .and_then(|annotations| annotations.first())
            .and_then(|annotation| annotation.category_id.as_ref());
        let color = category_color(category, graph);
        state.paints.aux_fill.set_color4f(
            Color4f::new(color.r, color.g, color.b, DOT_ALPHA as f32),
            None,
        );
        canvas.draw_rect(area, &state.paints.aux_fill);
    }
    for node in graph.nodes() {
        for measurement in node.measurements.value().map_or(&[][..], Vec::as_slice) {
            let (Some(from), Some(to)) = (
                graph.node(&measurement.from_node_id),
                graph.node(&measurement.to_node_id),
            ) else {
                continue;
            };
            let from_bounds = world_bounds(graph, from);
            let to_bounds = world_bounds(graph, to);
            let towards = if measurement.to_same_side {
                measurement.from_node_side
            } else {
                match measurement.from_node_side {
                    scene_graph::types::AnnotationMeasurementSide::Top => {
                        scene_graph::types::AnnotationMeasurementSide::Bottom
                    }
                    scene_graph::types::AnnotationMeasurementSide::Bottom => {
                        scene_graph::types::AnnotationMeasurementSide::Top
                    }
                    scene_graph::types::AnnotationMeasurementSide::Left => {
                        scene_graph::types::AnnotationMeasurementSide::Right
                    }
                    scene_graph::types::AnnotationMeasurementSide::Right => {
                        scene_graph::types::AnnotationMeasurementSide::Left
                    }
                }
            };
            let start = anchor(&from_bounds, side_name(measurement.from_node_side), state);
            let end = anchor(&to_bounds, side_name(towards), state);
            canvas.draw_line(
                (start.0 as f32, start.1 as f32),
                (end.0 as f32, end.1 as f32),
                &state.paints.aux_stroke,
            );
        }
    }
}

fn side_name(side: scene_graph::types::AnnotationMeasurementSide) -> &'static str {
    use scene_graph::types::AnnotationMeasurementSide as Side;
    match side {
        Side::Top => "TOP",
        Side::Bottom => "BOTTOM",
        Side::Left => "LEFT",
        Side::Right => "RIGHT",
    }
}

#[cfg(test)]
mod tests {
    use super::anchor;
    use crate::SkiaState;
    use scene_graph::scene::coordinate::Bounds;

    #[test]
    fn a_measurement_anchor_sits_at_its_side_midpoint() {
        let state = SkiaState::new();
        let bounds = Bounds {
            x: 10.0,
            y: 20.0,
            width: 100.0,
            height: 40.0,
        };
        assert_eq!(anchor(&bounds, "LEFT", &state), (10.0, 40.0));
        assert_eq!(anchor(&bounds, "RIGHT", &state), (110.0, 40.0));
        assert_eq!(anchor(&bounds, "TOP", &state), (60.0, 20.0));
        assert_eq!(anchor(&bounds, "BOTTOM", &state), (60.0, 60.0));
    }
}
