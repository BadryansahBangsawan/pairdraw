//! The Rust port of `packages/scene-graph/src/resize.ts`: the helpers that take plain boxes and
//! vector networks. Fields are read as JS reads them: a missing one is `undefined`, and arithmetic
//! converts with `ToNumber`.

#![forbid(unsafe_code)]

use serde_json::{Map, Value, json};

use crate::js;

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

/// JS `ToNumber` for a value that crossed as JSON.
fn num(value: &Value) -> f64 {
    if js::is_undefined(value) {
        return f64::NAN;
    }
    if let Some(n) = js::as_number(value) {
        return n;
    }
    match value {
        Value::Null => 0.0,
        Value::Bool(b) => f64::from(u8::from(*b)),
        Value::String(_) => {
            let text = to_text(value);
            let text = text.trim();
            if text.is_empty() {
                0.0
            } else if text
                .bytes()
                .all(|b| b.is_ascii_digit() || b"+-.eE".contains(&b))
            {
                text.parse().unwrap_or(f64::NAN)
            } else {
                match text {
                    "Infinity" | "+Infinity" => f64::INFINITY,
                    "-Infinity" => f64::NEG_INFINITY,
                    _ => f64::NAN,
                }
            }
        }
        _ if js::string_units(value).is_some() => f64::NAN,
        _ => num(&Value::String(to_text(value))),
    }
}

fn is_plain_object(value: &Value) -> bool {
    value.is_object()
        && js::as_number(value).is_none()
        && js::string_units(value).is_none()
        && !js::is_undefined(value)
}

/// `value[key]`, throwing as JS does on null and undefined.
fn get(value: &Value, key: &str) -> Result<Value, String> {
    if value.is_null() || js::is_undefined(value) {
        let what = if value.is_null() { "null" } else { "undefined" };
        return Err(format!(
            "TypeError: Cannot read properties of {what} (reading '{key}')"
        ));
    }
    Ok(if is_plain_object(value) {
        value.get(key).cloned().unwrap_or_else(js::undefined)
    } else if let Value::Array(items) = value {
        key.parse::<usize>()
            .ok()
            .and_then(|i| items.get(i).cloned())
            .unwrap_or_else(js::undefined)
    } else {
        js::undefined()
    })
}

/// One axis of a box: its position and size, as given or as computed.
struct Axis {
    position: Value,
    size: Value,
}

/// `a + b`: a string on either side concatenates, as JS `+` does.
fn js_add(a: &Value, b: &Value) -> Value {
    if js::string_units(a).is_some() || js::string_units(b).is_some() {
        Value::String(format!("{}{}", to_text(a), to_text(b)))
    } else {
        js::number(num(a) + num(b))
    }
}

fn resized_in_place(placed: Axis, size: Value, constraint: &str) -> Axis {
    let size_n = num(&placed.size);
    match constraint {
        "MAX" => Axis {
            // `placed.position + placed.size - size`: the sum may concatenate, the subtraction not.
            position: js::number(num(&js_add(&placed.position, &placed.size)) - num(&size)),
            size,
        },
        "CENTER" => Axis {
            position: js_add(&placed.position, &js::number((size_n - num(&size)) / 2.0)),
            size,
        },
        _ => Axis {
            position: placed.position,
            size,
        },
    }
}

/// Port of `resizedChildRect` (`packages/scene-graph/src/resize.ts:111`).
pub fn resized_child_rect(
    placed: serde_json::Value,
    size: serde_json::Value,
    horizontal: String,
    vertical: String,
) -> Result<serde_json::Value, String> {
    let placed_x = Axis {
        position: get(&placed, "x")?,
        size: get(&placed, "width")?,
    };
    let x = resized_in_place(placed_x, get(&size, "width")?, &horizontal);
    let placed_y = Axis {
        position: get(&placed, "y")?,
        size: get(&placed, "height")?,
    };
    let y = resized_in_place(placed_y, get(&size, "height")?, &vertical);
    Ok(json!({ "x": x.position, "y": y.position, "width": x.size, "height": y.size }))
}

/// `constrainedAxis` with a SCALE constraint and no scale step, then `limitedAxis` with no limits.
fn scaled_axis(position: Value, size: Value, before: &Value, after: &Value) -> Axis {
    let before = num(before);
    let placed = if before > 0.0 {
        let scale = num(after) / before;
        Axis {
            position: js::number(num(&position) * scale),
            size: js::number(num(&size) * scale),
        }
    } else {
        Axis { position, size }
    };
    // `Math.min(Infinity, Math.max(-Infinity, size))` keeps a number as it is, NaN included.
    let limited = num(&placed.size);
    let same = js::as_number(&placed.size).is_some_and(|n| n == limited);
    Axis {
        position: placed.position,
        size: if same {
            placed.size
        } else {
            js::number(limited)
        },
    }
}

/// Port of `scaledChildRect` (`packages/scene-graph/src/resize.ts:232`).
pub fn scaled_child_rect(
    child: serde_json::Value,
    parent_before: serde_json::Value,
    parent_after: serde_json::Value,
) -> Result<serde_json::Value, String> {
    let x = scaled_axis(
        get(&child, "x")?,
        get(&child, "width")?,
        &get(&parent_before, "width")?,
        &get(&parent_after, "width")?,
    );
    let y = scaled_axis(
        get(&child, "y")?,
        get(&child, "height")?,
        &get(&parent_before, "height")?,
        &get(&parent_after, "height")?,
    );
    Ok(json!({ "x": x.position, "y": y.position, "width": x.size, "height": y.size }))
}

/// `{ ...value }`: the own enumerable properties of a value that crossed as JSON.
fn spread(value: &Value) -> Map<String, Value> {
    if is_plain_object(value) {
        return value.as_object().cloned().unwrap_or_default();
    }
    if let Some(units) = js::string_units(value) {
        return units
            .iter()
            .enumerate()
            .map(|(i, unit)| (i.to_string(), js::utf16_string(&[*unit])))
            .collect();
    }
    match value {
        Value::Array(items) => items
            .iter()
            .enumerate()
            .map(|(i, item)| (i.to_string(), item.clone()))
            .collect(),
        _ => Map::new(),
    }
}

fn mapped(
    network: &Value,
    key: &str,
    mut each: impl FnMut(&Value) -> Result<Value, String>,
) -> Result<Value, String> {
    let list = get(network, key)?;
    if list.is_null() || js::is_undefined(&list) {
        get(&list, "map")?;
    }
    let Value::Array(items) = list else {
        return Err(format!(
            "TypeError: vectorNetwork.{key}.map is not a function"
        ));
    };
    items
        .iter()
        .map(&mut each)
        .collect::<Result<Vec<_>, _>>()
        .map(Value::Array)
}

fn scaled_point(point: &Value, scale_x: f64, scale_y: f64) -> Result<Value, String> {
    let x = num(&get(point, "x")?) * scale_x;
    let y = num(&get(point, "y")?) * scale_y;
    Ok(json!({ "x": js::number(x), "y": js::number(y) }))
}

fn is_truthy(value: &Value) -> bool {
    if js::is_undefined(value) {
        return false;
    }
    if let Some(n) = js::as_number(value) {
        return n != 0.0 && !n.is_nan();
    }
    match value {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::String(s) => !s.is_empty(),
        _ => true,
    }
}

/// Port of `scaleVectorNetworkForResize` (`packages/scene-graph/src/resize.ts:240`).
pub fn scale_vector_network_for_resize(
    vector_network: Option<serde_json::Value>,
    original_width: f64,
    original_height: f64,
    width: f64,
    height: f64,
) -> Result<Option<serde_json::Value>, String> {
    let Some(network) = vector_network.filter(is_truthy) else {
        return Ok(None);
    };
    if original_width <= 0.0 && original_height <= 0.0 {
        return Ok(None);
    }
    let scale_x = if original_width > 0.0 {
        width / original_width
    } else {
        1.0
    };
    let scale_y = if original_height > 0.0 {
        height / original_height
    } else {
        1.0
    };
    if scale_x == 1.0 && scale_y == 1.0 {
        return Ok(None);
    }
    let vertices = mapped(&network, "vertices", |vertex| {
        let mut out = spread(vertex);
        let x = num(&get(vertex, "x")?) * scale_x;
        out.insert("x".into(), js::number(x));
        let y = num(&get(vertex, "y")?) * scale_y;
        out.insert("y".into(), js::number(y));
        Ok(Value::Object(out))
    })?;
    let segments = mapped(&network, "segments", |segment| {
        let mut out = spread(segment);
        let start = scaled_point(&get(segment, "tangentStart")?, scale_x, scale_y)?;
        out.insert("tangentStart".into(), start);
        let end = scaled_point(&get(segment, "tangentEnd")?, scale_x, scale_y)?;
        out.insert("tangentEnd".into(), end);
        Ok(Value::Object(out))
    })?;
    let regions = get(&network, "regions")?;
    Ok(Some(
        json!({ "vertices": vertices, "segments": segments, "regions": regions }),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn places_and_scales() {
        let placed = json!({"x": 10, "y": 10, "width": 20, "height": 20});
        let size = json!({"width": 10, "height": 30});
        assert_eq!(
            resized_child_rect(placed.clone(), size, "MAX".into(), "CENTER".into()),
            Ok(json!({"x": 20, "y": 5, "width": 10, "height": 30}))
        );
        let before = json!({"width": 100, "height": 100});
        let after = json!({"width": 200, "height": 50});
        assert_eq!(
            scaled_child_rect(placed, before, after),
            Ok(json!({"x": 20, "y": 5, "width": 40, "height": 10}))
        );
        let network = json!({"vertices": [{"x": 1, "y": 2}], "segments": [], "regions": []});
        let scaled = scale_vector_network_for_resize(Some(network), 10.0, 10.0, 20.0, 10.0);
        assert_eq!(
            scaled,
            Ok(Some(
                json!({"vertices": [{"x": 2, "y": 2}], "segments": [], "regions": []})
            ))
        );
    }
}
