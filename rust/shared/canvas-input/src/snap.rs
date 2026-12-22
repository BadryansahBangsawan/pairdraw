//! `packages/vue/src/shared/input/snap.ts`: pixel grid snap, grid step, vertex snap.

use scene_graph::scene::coordinate::{js_max, js_min};
use serde_json::{Value, json};

const SNAP_THRESHOLD_SCREEN_PX: f64 = 5.0;
const WHOLE_PIXEL: f64 = 1.0;
const HALF_PIXEL: f64 = 0.5;

pub(crate) fn js_round(value: f64) -> f64 {
    if !value.is_finite() || value == 0.0 {
        return value;
    }
    let floor = value.floor();
    if value - floor >= 0.5 {
        floor + 1.0
    } else {
        floor
    }
}

fn round_to(value: f64, step: f64) -> f64 {
    js_round(value / step) * step
}

/// `computePixelGridSnap(bounds, step)` (snap.ts:33): the delta only (guides are always empty).
pub fn compute_pixel_grid_snap(bounds: (f64, f64, f64, f64), step: f64) -> (f64, f64) {
    let (x, y, _, _) = bounds;
    (round_to(x, step) - x, round_to(y, step) - y)
}

/// `snapGridStep(editor)` (snap.ts:49) from the profile grid and the half-pixel preference.
pub fn snap_grid_step(profile_grid: f64, half_pixel: bool) -> f64 {
    if profile_grid == WHOLE_PIXEL && half_pixel {
        HALF_PIXEL
    } else {
        profile_grid
    }
}

/// `gridRounding(editor)` (snap.ts:55): whether the pixel grid rounds drawn corners, and the step.
pub fn grid_rounding(pixel_grid: bool, profile_grid: f64, half_pixel: bool) -> (bool, f64) {
    if pixel_grid {
        (true, snap_grid_step(profile_grid, half_pixel))
    } else {
        (false, 1.0)
    }
}

pub fn grid_round_value(value: f64, rounded: bool, step: f64) -> f64 {
    if rounded {
        round_to(value, step)
    } else {
        value
    }
}

/// A snap guide (`SnapGuide`): `axis, position, from, to, marks`.
pub struct SnapGuide {
    pub axis: &'static str,
    pub position: f64,
    pub from: f64,
    pub to: f64,
    pub marks: Option<Vec<f64>>,
}

impl SnapGuide {
    pub fn to_json(&self) -> Value {
        match &self.marks {
            Some(marks) => json!({
                "axis": self.axis,
                "position": self.position,
                "from": self.from,
                "to": self.to,
                "marks": marks,
            }),
            None => json!({
                "axis": self.axis,
                "position": self.position,
                "from": self.from,
                "to": self.to,
            }),
        }
    }
}

fn snapping_threshold(zoom: f64) -> f64 {
    let epsilon = f64::EPSILON; // Number.EPSILON = 2^-52
    SNAP_THRESHOLD_SCREEN_PX / js_max(zoom, epsilon)
}

fn nearest_vertex_coordinate(
    point: (f64, f64),
    vertices: &[(f64, f64)],
    axis: &str,
    threshold: f64,
) -> Option<f64> {
    let mut nearest: Option<f64> = None;
    let point_value = if axis == "x" { point.0 } else { point.1 };
    for vertex in vertices {
        let value = if axis == "x" { vertex.0 } else { vertex.1 };
        let distance = (value - point_value).abs();
        if distance >= threshold {
            continue;
        }
        if nearest.is_none_or(|current| distance < (current - point_value).abs()) {
            nearest = Some(value);
        }
    }
    nearest
}

fn uniq(values: Vec<f64>) -> Vec<f64> {
    let mut out = Vec::new();
    for value in values {
        if !out.contains(&value) {
            out.push(value);
        }
    }
    out
}

fn guide_through_vertices(
    axis: &'static str,
    position: f64,
    point_along: f64,
    vertices: &[(f64, f64)],
) -> SnapGuide {
    let mut marks = vec![point_along];
    for vertex in vertices {
        let matches_axis = if axis == "x" {
            vertex.0 == position
        } else {
            vertex.1 == position
        };
        if matches_axis {
            marks.push(if axis == "x" { vertex.1 } else { vertex.0 });
        }
    }
    let marks = uniq(marks);
    let mut from = f64::INFINITY;
    let mut to = f64::NEG_INFINITY;
    for mark in &marks {
        from = js_min(from, *mark);
        to = js_max(to, *mark);
    }
    SnapGuide {
        axis,
        position,
        from,
        to,
        marks: Some(marks),
    }
}

/// `resolveVertexSnap(point, vertices, editor)` (snap.ts:307).
pub fn resolve_vertex_snap(
    point: (f64, f64),
    vertices: &[(f64, f64)],
    geometry: bool,
    zoom: f64,
) -> ((f64, f64), Vec<SnapGuide>) {
    if !geometry {
        return (point, Vec::new());
    }
    let threshold = snapping_threshold(zoom);
    let x = nearest_vertex_coordinate(point, vertices, "x", threshold);
    let y = nearest_vertex_coordinate(point, vertices, "y", threshold);
    let snapped = (x.unwrap_or(point.0), y.unwrap_or(point.1));
    if vertices
        .iter()
        .any(|vertex| vertex.0 == snapped.0 && vertex.1 == snapped.1)
    {
        return (
            snapped,
            vec![SnapGuide {
                axis: "x",
                position: snapped.0,
                from: snapped.1,
                to: snapped.1,
                marks: Some(vec![snapped.1]),
            }],
        );
    }
    let mut guides = Vec::new();
    if let Some(x) = x {
        guides.push(guide_through_vertices("x", x, snapped.1, vertices));
    }
    if let Some(y) = y {
        guides.push(guide_through_vertices("y", y, snapped.0, vertices));
    }
    (snapped, guides)
}
