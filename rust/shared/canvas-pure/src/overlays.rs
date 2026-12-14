//! Port of `packages/core/src/canvas/overlays/{measurement,pixel-grid,presence,prototype,spacing}.ts`.

use serde_json::{Map, Value, json};

use crate::js_helpers::{
    is_js_truthy, js_math_round, js_max, js_min, js_num_value, prop, prop_f64,
};

/// `PIXEL_GRID_MIN_DEVICE_PIXELS` (`overlays/pixel-grid.ts:8`).
pub const PIXEL_GRID_MIN_DEVICE_PIXELS: f64 = 8.0;

const FOCUS_PULSE_MS: f64 = 1200.0;
const FOCUS_FADE_MS: f64 = 200.0;
const GAP_LABEL_PRECISION: f64 = 100.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

fn read_rect(v: &Value) -> Result<Rect, String> {
    let x = prop_f64(v, "x")?;
    let y = prop_f64(v, "y")?;
    let width = prop_f64(v, "width")?;
    let height = prop_f64(v, "height")?;
    Ok(Rect {
        x,
        y,
        width,
        height,
    })
}

fn center(start: f64, size: f64) -> f64 {
    start + size / 2.0
}

fn overlap_center(start_a: f64, end_a: f64, start_b: f64, end_b: f64) -> f64 {
    (js_max(start_a, start_b) + js_min(end_a, end_b)) / 2.0
}

fn horizontal_cross(from: Rect, to: Rect) -> f64 {
    let from_bottom = from.y + from.height;
    let to_bottom = to.y + to.height;
    if from_bottom < to.y {
        return from_bottom;
    }
    if to_bottom < from.y {
        return from.y;
    }
    overlap_center(from.y, from_bottom, to.y, to_bottom)
}

fn vertical_cross(from: Rect, to: Rect) -> f64 {
    let from_right = from.x + from.width;
    let to_right = to.x + to.width;
    if from_right < to.x {
        return to.x;
    }
    if to_right < from.x {
        return to_right;
    }
    overlap_center(from.x, from_right, to.x, to_right)
}

fn segment_value(axis: &str, from: f64, to: f64, cross: f64, value: f64) -> Value {
    let mut m = Map::new();
    m.insert("axis".to_owned(), Value::String(axis.to_owned()));
    m.insert("from".to_owned(), js_num_value(from));
    m.insert("to".to_owned(), js_num_value(to));
    m.insert("cross".to_owned(), js_num_value(cross));
    m.insert("value".to_owned(), js_num_value(value));
    Value::Object(m)
}

/// `computeMeasurementSegments` (`overlays/measurement.ts:50`).
pub fn compute_measurement_segments(from: Rect, to: Rect) -> Vec<Value> {
    let from_right = from.x + from.width;
    let to_right = to.x + to.width;
    let from_bottom = from.y + from.height;
    let to_bottom = to.y + to.height;

    let from_inside_to =
        from.x >= to.x && from_right <= to_right && from.y >= to.y && from_bottom <= to_bottom;
    let to_inside_from =
        to.x >= from.x && to_right <= from_right && to.y >= from.y && to_bottom <= from_bottom;

    if from_inside_to {
        let candidates = [
            (
                "x",
                to.x,
                from.x,
                center(from.y, from.height),
                from.x - to.x,
            ),
            (
                "x",
                from_right,
                to_right,
                center(from.y, from.height),
                to_right - from_right,
            ),
            ("y", to.y, from.y, center(from.x, from.width), from.y - to.y),
            (
                "y",
                from_bottom,
                to_bottom,
                center(from.x, from.width),
                to_bottom - from_bottom,
            ),
        ];
        return candidates
            .into_iter()
            .filter(|&(_, _, _, _, value)| value > 0.0)
            .map(|(axis, f, t, c, v)| segment_value(axis, f, t, c, v))
            .collect();
    }

    if to_inside_from {
        return compute_measurement_segments(to, from);
    }

    let mut segments = Vec::new();
    if from_right <= to.x {
        let cross = horizontal_cross(from, to);
        let value = to.x - from_right;
        if value > 0.0 && cross.is_finite() {
            segments.push(segment_value("x", from_right, to.x, cross, value));
        }
    } else if to_right <= from.x {
        let cross = horizontal_cross(from, to);
        let value = from.x - to_right;
        if value > 0.0 && cross.is_finite() {
            segments.push(segment_value("x", to_right, from.x, cross, value));
        }
    }

    if from_bottom <= to.y {
        let cross = vertical_cross(from, to);
        let value = to.y - from_bottom;
        if value > 0.0 && cross.is_finite() {
            segments.push(segment_value("y", from_bottom, to.y, cross, value));
        }
    } else if to_bottom <= from.y {
        let cross = vertical_cross(from, to);
        let value = from.y - to_bottom;
        if value > 0.0 && cross.is_finite() {
            segments.push(segment_value("y", to_bottom, from.y, cross, value));
        }
    }

    segments
}

pub fn compute_measurement_segments_value(from: &Value, to: &Value) -> Result<Vec<Value>, String> {
    let f = read_rect(from)?;
    let t = read_rect(to)?;
    Ok(compute_measurement_segments(f, t))
}

/// `pixelGridVisible` (`overlays/pixel-grid.ts:18`).
pub fn pixel_grid_visible(zoom: f64, dpr: f64) -> bool {
    zoom * dpr >= PIXEL_GRID_MIN_DEVICE_PIXELS
}

fn same_rect_val(a: &Value, b: &Value) -> Result<bool, String> {
    let ax = prop(a, "x")?;
    let bx = prop(b, "x")?;
    if ax != bx {
        return Ok(false);
    }
    let ay = prop(a, "y")?;
    let by = prop(b, "y")?;
    if ay != by {
        return Ok(false);
    }
    let aw = prop(a, "width")?;
    let bw = prop(b, "width")?;
    if aw != bw {
        return Ok(false);
    }
    let ah = prop(a, "height")?;
    let bh = prop(b, "height")?;
    Ok(ah == bh)
}

/// `nextFocus` (`overlays/presence.ts:56`).
pub fn next_focus_value(state: &Value, focus: Option<&Value>, now: f64) -> Result<Value, String> {
    let Some(f) = focus.filter(|v| is_js_truthy(v)) else {
        return Ok(json!({"current": null, "previous": null, "since": 0}));
    };
    let current = prop(state, "current")?;
    if let Some(cur) = current
        && is_js_truthy(cur)
        && same_rect_val(cur, f)?
    {
        return Ok(state.clone());
    }
    let mut out = Map::new();
    out.insert("current".to_owned(), f.clone());
    out.insert(
        "previous".to_owned(),
        current
            .cloned()
            .unwrap_or_else(crate::js_helpers::js_undefined),
    );
    out.insert("since".to_owned(), js_num_value(now));
    Ok(Value::Object(out))
}

/// `focusOutlines` (`overlays/presence.ts:67`).
pub fn focus_outlines_value(
    state: &Value,
    pulse: Option<bool>,
    now: f64,
) -> Result<Vec<Value>, String> {
    let mut outlines = Vec::new();
    let since = prop_f64(state, "since")?;
    let age = now - since;
    let is_pulse = pulse.unwrap_or(false);
    if is_pulse
        && let Some(prev) = prop(state, "previous")?
        && is_js_truthy(prev)
        && age < FOCUS_FADE_MS
    {
        let mut m = Map::new();
        m.insert("rect".to_owned(), prev.clone());
        m.insert(
            "alpha".to_owned(),
            js_num_value(0.75 * (1.0 - age / FOCUS_FADE_MS)),
        );
        outlines.push(Value::Object(m));
    }
    if let Some(cur) = prop(state, "current")?
        && is_js_truthy(cur)
    {
        let alpha = if is_pulse {
            0.35 + 0.65
                * (0.5
                    + 0.5
                        * ferrigura_jsmath::node::sin(
                            (now / FOCUS_PULSE_MS) * 2.0 * std::f64::consts::PI,
                        ))
        } else {
            0.75
        };
        let mut m = Map::new();
        m.insert("rect".to_owned(), cur.clone());
        m.insert("alpha".to_owned(), js_num_value(alpha));
        outlines.push(Value::Object(m));
    }
    Ok(outlines)
}

/// `edgePoint` (`overlays/prototype.ts:25`).
pub fn edge_point(rect: Rect, toward_x: f64, toward_y: f64) -> (f64, f64) {
    let ox = rect.x + rect.width / 2.0;
    let oy = rect.y + rect.height / 2.0;
    let dx = toward_x - ox;
    let dy = toward_y - oy;
    if dx == 0.0 && dy == 0.0 {
        return (ox, oy);
    }
    let half_w = rect.width / 2.0;
    let half_h = rect.height / 2.0;
    let to_x = if dx == 0.0 {
        f64::INFINITY
    } else {
        half_w / dx.abs()
    };
    let to_y = if dy == 0.0 {
        f64::INFINITY
    } else {
        half_h / dy.abs()
    };
    let t = js_min(to_x, to_y);
    (ox + dx * t, oy + dy * t)
}

pub fn edge_point_value(rect: &Value, toward: &Value) -> Result<Value, String> {
    let r = read_rect(rect)?;
    let tx = prop_f64(toward, "x")?;
    let ty = prop_f64(toward, "y")?;
    let (x, y) = edge_point(r, tx, ty);
    let mut m = Map::new();
    m.insert("x".to_owned(), js_num_value(x));
    m.insert("y".to_owned(), js_num_value(y));
    Ok(Value::Object(m))
}

/// `spacingGuideLabel` (`overlays/spacing.ts:14`).
pub fn spacing_guide_label_value(guide: &Value) -> Result<String, String> {
    let to = prop_f64(guide, "to")?;
    let from = prop_f64(guide, "from")?;
    let gap = (to - from).abs();
    let rounded = js_math_round(gap * GAP_LABEL_PRECISION) / GAP_LABEL_PRECISION;
    Ok(js_json::number_to_string(rounded))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn overlay_helpers() {
        assert!(pixel_grid_visible(4.0, 2.0));
        assert!(!pixel_grid_visible(3.9, 2.0));
        let p = edge_point(
            Rect {
                x: 0.0,
                y: 0.0,
                width: 100.0,
                height: 50.0,
            },
            200.0,
            25.0,
        );
        assert_eq!(p, (100.0, 25.0));
        assert_eq!(
            spacing_guide_label_value(&json!({"from": 0, "to": 12.345})).ok(),
            Some("12.35".to_owned())
        );
    }
}
