//! `canvas/overlays/measurement.ts`: distance measurement lines, target outline, and size pills.

use std::collections::BTreeSet;

use canvas_pure::js_helpers::js_math_round;
use canvas_pure::overlays::{Rect as PureRect, compute_measurement_segments};
use scene_graph::matrix::{map_point, multiply};
use scene_graph::scene::Graph;
use scene_graph::scene::coordinate::axis_aligned_bounds_at;
use scene_graph::scene::geometry::compute_bounds;
use scene_graph::scene::values::num;
use scene_graph::types::{JsString, SceneNode};
use skia_safe::{Canvas, Color4f, PathBuilder};

use crate::SkiaState;
use crate::overlays::outline::viewport_matrix;
use crate::overlays::spacing::draw_pill;
use crate::overlays::state::GuideRedline;
use crate::scene::world_matrix;

/// `MEASUREMENT_COLOR` (`core/src/constants.ts:32`).
const MEASUREMENT_COLOR: (f64, f64, f64) = (0.949, 0.282, 0.133);

fn center(start: f64, size: f64) -> f64 {
    start + size / 2.0
}

fn is_measurement_parent(node: &SceneNode) -> bool {
    matches!(
        node.type_.value().map(|t| t.as_str()),
        Some("FRAME" | "SECTION" | "COMPONENT" | "COMPONENT_SET" | "INSTANCE")
    )
}

/// `measurementParentId(graph, selectedIds)` (`measurement.ts:153`).
pub fn measurement_parent_id(graph: &Graph, selected_ids: &BTreeSet<JsString>) -> Option<JsString> {
    let mut parent_id: Option<JsString> = None;
    for id in selected_ids {
        let mut node = graph.node(id);
        let mut candidate: Option<JsString> = None;
        while let Some(cur) = node {
            let Some(pid) = cur.parent_id.value().and_then(Option::as_ref) else {
                break;
            };
            let Some(parent) = graph.node(pid) else {
                break;
            };
            if parent.type_.value().map(|t| t.as_str()) == Some("CANVAS") {
                break;
            }
            if is_measurement_parent(parent) {
                candidate = parent.id.value().cloned();
                break;
            }
            node = Some(parent);
        }
        let cand = candidate?;
        if let Some(ref existing) = parent_id
            && existing != &cand
        {
            return None;
        }
        parent_id = Some(cand);
    }
    parent_id
}

fn selected_bounds(graph: &Graph, selected_ids: &BTreeSet<JsString>) -> Option<PureRect> {
    let mut boxes = Vec::new();
    for id in selected_ids {
        if let Some(node) = graph.node(id) {
            let world = world_matrix(graph, node, None);
            boxes.push(axis_aligned_bounds_at(node, &world));
        }
    }
    if boxes.is_empty() {
        return None;
    }
    let b = compute_bounds(&boxes);
    Some(PureRect {
        x: b.x,
        y: b.y,
        width: b.width,
        height: b.height,
    })
}

fn draw_target_outline(state: &mut SkiaState, canvas: &Canvas, graph: &Graph, target: &SceneNode) {
    let world = world_matrix(graph, target, None);
    let view = viewport_matrix(state.pan_x, state.pan_y, state.zoom);
    let matrix = multiply(&view, &world);
    let w = num(&target.width);
    let h = num(&target.height);
    let p0 = map_point(&matrix, 0.0, 0.0);
    let p1 = map_point(&matrix, w, 0.0);
    let p2 = map_point(&matrix, w, h);
    let p3 = map_point(&matrix, 0.0, h);
    let mut pb = PathBuilder::new();
    pb.move_to((p0.0 as f32, p0.1 as f32));
    pb.line_to((p1.0 as f32, p1.1 as f32));
    pb.line_to((p2.0 as f32, p2.1 as f32));
    pb.line_to((p3.0 as f32, p3.1 as f32));
    pb.close();
    let path = pb.detach();
    canvas.draw_path(&path, &state.paints.aux_stroke);
}

fn draw_segment(
    state: &mut SkiaState,
    canvas: &Canvas,
    axis: &str,
    from: f64,
    to: f64,
    cross: f64,
    value: f64,
) {
    state.paints.aux_stroke.set_stroke_width(1.0);
    state.paints.aux_stroke.set_color4f(
        Color4f::new(
            MEASUREMENT_COLOR.0 as f32,
            MEASUREMENT_COLOR.1 as f32,
            MEASUREMENT_COLOR.2 as f32,
            1.0,
        ),
        None,
    );
    state.paints.aux_stroke.set_path_effect(None);
    let label = format!("{}", js_math_round(value) as i64);
    if axis == "x" {
        let x1 = from * state.zoom + state.pan_x;
        let x2 = to * state.zoom + state.pan_x;
        let y = cross * state.zoom + state.pan_y;
        canvas.draw_line(
            (x1 as f32, y as f32),
            (x2 as f32, y as f32),
            &state.paints.aux_stroke,
        );
        draw_pill(
            state,
            canvas,
            &label,
            center(x1, x2 - x1),
            y,
            MEASUREMENT_COLOR,
        );
    } else {
        let x = cross * state.zoom + state.pan_x;
        let y1 = from * state.zoom + state.pan_y;
        let y2 = to * state.zoom + state.pan_y;
        canvas.draw_line(
            (x as f32, y1 as f32),
            (x as f32, y2 as f32),
            &state.paints.aux_stroke,
        );
        draw_pill(
            state,
            canvas,
            &label,
            x,
            center(y1, y2 - y1),
            MEASUREMENT_COLOR,
        );
    }
}

/// `drawMeasurementSegment(r, canvas, segment)` (`measurement.ts:251`).
pub fn draw_measurement_segment(state: &mut SkiaState, canvas: &Canvas, segment: &GuideRedline) {
    draw_segment(
        state,
        canvas,
        &segment.axis,
        segment.from,
        segment.to,
        segment.cross,
        segment.value,
    );
}

/// `drawMeasurements(r, canvas, graph, selectedIds, targetId)` (`measurement.ts:276`).
pub fn draw_measurements(
    state: &mut SkiaState,
    canvas: &Canvas,
    graph: &Graph,
    selected_ids: &BTreeSet<JsString>,
    target_id: Option<&JsString>,
) {
    if selected_ids.is_empty() || target_id.is_some_and(|id| selected_ids.contains(id)) {
        return;
    }
    let Some(from) = selected_bounds(graph, selected_ids) else {
        return;
    };
    let mut target = target_id.and_then(|id| graph.node(id));
    if target.is_none() {
        target = measurement_parent_id(graph, selected_ids).and_then(|pid| graph.node(&pid));
    }
    let Some(target) = target else {
        return;
    };
    let to_world = world_matrix(graph, target, None);
    let to_bounds = axis_aligned_bounds_at(target, &to_world);
    let to = PureRect {
        x: to_bounds.x,
        y: to_bounds.y,
        width: to_bounds.width,
        height: to_bounds.height,
    };
    let segments = compute_measurement_segments(from, to);

    state.paints.aux_stroke.set_stroke_width(1.0);
    state.paints.aux_stroke.set_color4f(
        Color4f::new(
            MEASUREMENT_COLOR.0 as f32,
            MEASUREMENT_COLOR.1 as f32,
            MEASUREMENT_COLOR.2 as f32,
            1.0,
        ),
        None,
    );
    state.paints.aux_stroke.set_path_effect(None);

    draw_target_outline(state, canvas, graph, target);
    if segments.is_empty() {
        return;
    }

    for segment in &segments {
        let Some(axis) = segment.get("axis").and_then(|v| v.as_str()) else {
            continue;
        };
        let (Some(s_from), Some(s_to), Some(s_cross), Some(s_value)) = (
            segment.get("from").and_then(|v| v.as_f64()),
            segment.get("to").and_then(|v| v.as_f64()),
            segment.get("cross").and_then(|v| v.as_f64()),
            segment.get("value").and_then(|v| v.as_f64()),
        ) else {
            continue;
        };
        draw_segment(state, canvas, axis, s_from, s_to, s_cross, s_value);
    }
}
