//! The Rust port of `packages/scene-graph/src/snap.ts`: the equal-spacing snap and guides.

#![forbid(unsafe_code)]

use serde_json::{Value, json};

use crate::js;

const DEFAULT_SNAP_THRESHOLD: f64 = 5.0;
const SPACING_MATCH_TOLERANCE: f64 = 0.01;

#[derive(Clone, Copy, PartialEq)]
enum Axis {
    X,
    Y,
}

/// A layer's extent along one axis and across it, with the values `start` and `end` were given.
#[derive(Clone)]
struct Span {
    start: f64,
    end: f64,
    cross_start: f64,
    cross_end: f64,
    start_raw: Value,
    end_raw: Value,
}

struct Pair {
    before: Span,
    after: Span,
    gap: f64,
}

/// JS `ToNumber` for a field that crossed as JSON.
fn to_number(value: &Value) -> f64 {
    if let Some(n) = js::as_number(value) {
        return n;
    }
    if let Some(units) = js::string_units(value) {
        let text = String::from_utf16_lossy(&units);
        let text = text.trim();
        if text.is_empty() {
            return 0.0;
        }
        if text
            .bytes()
            .all(|b| b.is_ascii_digit() || b"+-.eE".contains(&b))
        {
            return text.parse().unwrap_or(f64::NAN);
        }
        return match text {
            "Infinity" | "+Infinity" => f64::INFINITY,
            "-Infinity" => f64::NEG_INFINITY,
            _ => f64::NAN,
        };
    }
    match value {
        Value::Null => 0.0,
        Value::Bool(b) => f64::from(u8::from(*b)),
        // An object or array becomes its text first, so `["7"]` is 7.
        _ if js::is_undefined(value) => f64::NAN,
        _ => to_number(&Value::String(to_text(value))),
    }
}

/// JS `String(value)` for a value that crossed as JSON.
fn to_text(value: &Value) -> String {
    if js::is_undefined(value) {
        return "undefined".into();
    }
    if let Some(n) = js::as_number(value) {
        return js::number_to_string(n);
    }
    if let Some(units) = js::string_units(value) {
        return String::from_utf16_lossy(&units);
    }
    match value {
        Value::Null => "null".into(),
        Value::Bool(b) => b.to_string(),
        Value::Array(items) => items
            .iter()
            .map(|item| {
                if item.is_null() || js::is_undefined(item) {
                    String::new()
                } else {
                    to_text(item)
                }
            })
            .collect::<Vec<_>>()
            .join(","),
        _ => "[object Object]".into(),
    }
}

/// `a + b` for two raw JS values: a string on either side concatenates.
fn add_values(a: &Value, b: &Value) -> Value {
    let textual = js::string_units(a).is_some()
        || js::string_units(b).is_some()
        || (!js::is_undefined(a) && (a.is_object() || a.is_array()))
        || (!js::is_undefined(b) && (b.is_object() || b.is_array()));
    if textual {
        Value::String(format!("{}{}", to_text(a), to_text(b)))
    } else {
        js::number(to_number(a) + to_number(b))
    }
}

/// A property read: `undefined` for a missing key or a primitive.
fn field<'a>(value: &'a Value, key: &str) -> Option<&'a Value> {
    value
        .as_object()
        .filter(|_| js::as_number(value).is_none() && js::string_units(value).is_none())
        .and_then(|o| o.get(key))
}

fn read_error(value: &Value, key: &str) -> Result<(), String> {
    let what = if value.is_null() {
        "null"
    } else if js::is_undefined(value) {
        "undefined"
    } else {
        return Ok(());
    };
    Err(format!(
        "TypeError: Cannot read properties of {what} (reading '{key}')"
    ))
}

fn number_field(value: &Value, key: &str) -> f64 {
    field(value, key).map_or(f64::NAN, |v| {
        if js::is_undefined(v) {
            f64::NAN
        } else {
            to_number(v)
        }
    })
}

fn raw_field(value: &Value, key: &str) -> Value {
    field(value, key).cloned().unwrap_or_else(js::undefined)
}

fn bounds_span(bounds: &Value, axis: Axis) -> Result<Span, String> {
    let (start_key, size_key, cross_key, cross_size_key) = match axis {
        Axis::X => ("x", "width", "y", "height"),
        Axis::Y => ("y", "height", "x", "width"),
    };
    read_error(bounds, start_key)?;
    let start_raw = raw_field(bounds, start_key);
    let end_raw = add_values(&start_raw, &raw_field(bounds, size_key));
    let cross_raw = raw_field(bounds, cross_key);
    let cross_end_raw = add_values(&cross_raw, &raw_field(bounds, cross_size_key));
    Ok(Span {
        start: to_number(&start_raw),
        end: to_number(&end_raw),
        cross_start: to_number(&cross_raw),
        cross_end: to_number(&cross_end_raw),
        start_raw,
        end_raw,
    })
}

fn target_spans(targets: &Value, axis: Axis) -> Result<Vec<Span>, String> {
    let key = if axis == Axis::X { "x" } else { "y" };
    read_error(targets, key)?;
    let list = field(targets, key).cloned().unwrap_or_else(js::undefined);
    read_error(&list, "filter")?;
    let Some(items) = list.as_array().filter(|_| !js::is_undefined(&list)) else {
        return Err("TypeError: sorted.filter is not a function".into());
    };
    items
        .iter()
        .map(|item| {
            read_error(item, "crossStart")?;
            Ok(Span {
                start: number_field(item, "start"),
                end: number_field(item, "end"),
                cross_start: number_field(item, "crossStart"),
                cross_end: number_field(item, "crossEnd"),
                start_raw: raw_field(item, "start"),
                end_raw: raw_field(item, "end"),
            })
        })
        .collect()
}

fn cross_overlaps(a: &Span, b: &Span) -> bool {
    a.cross_start < b.cross_end && a.cross_end > b.cross_start
}

fn row_of(moving: &Span, sorted: &[Span]) -> Vec<Span> {
    sorted
        .iter()
        .filter(|s| cross_overlaps(s, moving))
        .cloned()
        .collect()
}

fn neighbour_pairs(row: &[Span], moving: &Span) -> Vec<Pair> {
    let mut pairs = Vec::new();
    let mut frontier: Option<&Span> = None;
    for span in row {
        if let Some(f) = frontier
            && span.start >= f.end
            && cross_overlaps(span, f)
            && !(moving.start < span.start && moving.end > f.end)
        {
            pairs.push(Pair {
                before: f.clone(),
                after: span.clone(),
                gap: span.start - f.end,
            });
        }
        if frontier.is_none_or(|f| span.end > f.end) {
            frontier = Some(span);
        }
    }
    pairs
}

/// The nearest layers before and after the moving one; `slack` is added and subtracted as JS does.
fn neighbours_of<'a>(
    row: &'a [Span],
    moving: &Span,
    slack: &Value,
) -> (Option<&'a Span>, Option<&'a Span>) {
    let mut before: Option<&Span> = None;
    let mut after: Option<&Span> = None;
    let start_limit = to_number(&add_values(&moving.start_raw, slack));
    let end_limit = moving.end - to_number(slack);
    for span in row {
        if span.start < moving.start
            && span.end <= start_limit
            && before.is_none_or(|b| span.end > b.end)
        {
            before = Some(span);
        }
        if span.end > moving.end
            && span.start >= end_limit
            && after.is_none_or(|a| span.start < a.start)
        {
            after = Some(span);
        }
    }
    (before, after)
}

fn spacing_delta(moving: &Span, sorted: &[Span], threshold: &Value) -> Option<f64> {
    let row = row_of(moving, sorted);
    let (before, after) = neighbours_of(&row, moving, threshold);
    if before.is_none() && after.is_none() {
        return None;
    }
    let size = moving.end - moving.start;
    let mut starts = Vec::new();
    if let (Some(b), Some(a)) = (before, after)
        && a.start - b.end - size >= 0.0
    {
        starts.push((b.end + a.start - size) / 2.0);
    }
    for pair in neighbour_pairs(&row, moving) {
        if let Some(b) = before {
            starts.push(b.end + pair.gap);
        }
        if let Some(a) = after {
            starts.push(a.start - pair.gap - size);
        }
    }
    let limit = to_number(threshold);
    let mut best: Option<f64> = None;
    for start in starts {
        let delta = start - moving.start;
        if delta.abs() >= limit {
            continue;
        }
        if best.is_none_or(|b| delta.abs() < b.abs()) {
            best = Some(delta);
        }
    }
    best
}

/// Port of `computeSpacingSnap` (`packages/scene-graph/src/snap.ts:301`).
pub fn compute_spacing_snap(
    targets: serde_json::Value,
    moving_bounds: serde_json::Value,
    threshold: Option<serde_json::Value>,
) -> Result<serde_json::Value, String> {
    let threshold = threshold
        .filter(|t| !js::is_undefined(t))
        .unwrap_or_else(|| json!(DEFAULT_SNAP_THRESHOLD));
    let delta = |axis| -> Result<Value, String> {
        let moving = bounds_span(&moving_bounds, axis)?;
        let sorted = target_spans(&targets, axis)?;
        Ok(spacing_delta(&moving, &sorted, &threshold).map_or(Value::Null, js::number))
    };
    let dx = delta(Axis::X)?;
    let dy = delta(Axis::Y)?;
    Ok(json!({ "dx": dx, "dy": dy }))
}

fn gap_guide(before: &Span, after: &Span, axis: Axis) -> Value {
    let position = (before.cross_start.max_js(after.cross_start)
        + before.cross_end.min_js(after.cross_end))
        / 2.0;
    json!({
        "axis": if axis == Axis::X { "y" } else { "x" },
        "position": js::number(position),
        "from": before.end_raw,
        "to": after.start_raw,
        "spacing": true
    })
}

/// `Math.max` and `Math.min`: NaN wins, and -0 is below +0.
trait JsMinMax {
    fn max_js(self, other: f64) -> f64;
    fn min_js(self, other: f64) -> f64;
}

impl JsMinMax for f64 {
    fn max_js(self, other: f64) -> f64 {
        if self.is_nan() || other.is_nan() {
            f64::NAN
        } else if self == other {
            if self.is_sign_negative() { other } else { self }
        } else {
            self.max(other)
        }
    }

    fn min_js(self, other: f64) -> f64 {
        if self.is_nan() || other.is_nan() {
            f64::NAN
        } else if self == other {
            if self.is_sign_negative() { self } else { other }
        } else {
            self.min(other)
        }
    }
}

fn same_gap(a: f64, b: f64) -> bool {
    (a - b).abs() < SPACING_MATCH_TOLERANCE
}

fn axis_spacing_guides(bounds: &Value, targets: &Value, axis: Axis) -> Result<Vec<Value>, String> {
    let moving = bounds_span(bounds, axis)?;
    let sorted = target_spans(targets, axis)?;
    let row = row_of(&moving, &sorted);
    let (before, after) = neighbours_of(&row, &moving, &json!(SPACING_MATCH_TOLERANCE));
    let pairs = neighbour_pairs(&row, &moving);
    let mut sides = Vec::new();
    if let Some(b) = before {
        sides.push(Pair {
            before: b.clone(),
            after: moving.clone(),
            gap: moving.start - b.end,
        });
    }
    if let Some(a) = after {
        sides.push(Pair {
            before: moving.clone(),
            after: a.clone(),
            gap: a.start - moving.end,
        });
    }
    let matched: Vec<&Pair> = sides
        .iter()
        .enumerate()
        .filter(|(i, side)| {
            side.gap > SPACING_MATCH_TOLERANCE
                && (sides
                    .iter()
                    .enumerate()
                    .any(|(j, other)| j != *i && same_gap(other.gap, side.gap))
                    || pairs.iter().any(|pair| same_gap(pair.gap, side.gap)))
        })
        .map(|(_, side)| side)
        .collect();
    let gaps: Vec<f64> = matched.iter().map(|side| side.gap).collect();
    let shown = matched.into_iter().chain(
        pairs
            .iter()
            .filter(|pair| gaps.iter().any(|gap| same_gap(pair.gap, *gap))),
    );
    Ok(shown
        .map(|pair| gap_guide(&pair.before, &pair.after, axis))
        .collect())
}

/// Port of `computeSpacingGuides` (`packages/scene-graph/src/snap.ts:354`).
pub fn compute_spacing_guides(
    targets: serde_json::Value,
    moving_bounds: serde_json::Value,
) -> Result<Vec<serde_json::Value>, String> {
    let mut guides = axis_spacing_guides(&moving_bounds, &targets, Axis::X)?;
    guides.extend(axis_spacing_guides(&moving_bounds, &targets, Axis::Y)?);
    Ok(guides)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn span(start: f64, end: f64) -> Value {
        json!({"start": start, "end": end, "crossStart": 0, "crossEnd": 10})
    }

    #[test]
    fn snaps_to_equal_gap() {
        let targets = json!({"x": [span(0.0, 10.0), span(20.0, 30.0), span(40.0, 50.0)], "y": []});
        let bounds = json!({"x": 61, "y": 0, "width": 10, "height": 10});
        let snap = compute_spacing_snap(targets.clone(), bounds, None);
        assert_eq!(snap, Ok(json!({"dx": -1, "dy": null})));
        let at = json!({"x": 60, "y": 0, "width": 10, "height": 10});
        assert_eq!(compute_spacing_guides(targets, at).map(|g| g.len()), Ok(3));
    }
}
