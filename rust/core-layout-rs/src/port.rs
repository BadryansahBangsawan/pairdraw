//! The Rust port of `packages/core/src/layout/`: the auto layout handle helpers that take plain
//! values. Layout itself stays on Yoga in TypeScript until the taffy port (ADR-012).

#![forbid(unsafe_code)]

use js_value::{JsValue, ops};
use serde_json::Value;

use crate::js::math_round;

fn js(value: &Value) -> Result<JsValue, String> {
    js_value::from_marker_json(&value.to_string())
}

fn back(value: &JsValue) -> Result<Value, String> {
    serde_json::from_str(&js_value::to_marker_json(value)).map_err(|e| format!("TypeError: {e}"))
}

fn get(value: &JsValue, key: &str) -> Result<JsValue, String> {
    ops::get(value, key)
}

fn num(value: &JsValue) -> Result<f64, String> {
    ops::to_number(value)
}

fn is(value: &JsValue, text: &str) -> bool {
    *value == JsValue::string(text)
}

/// `ToPrimitive` with no hint, for the operands of `+` and `<`.
fn primitive(value: JsValue) -> Result<JsValue, String> {
    Ok(match value {
        JsValue::Array(_)
        | JsValue::Object(_)
        | JsValue::Map(_)
        | JsValue::Set(_)
        | JsValue::Bytes(_)
        | JsValue::Buffer(_) => JsValue::String(ops::to_js_string(&value)?),
        other => other,
    })
}

/// `a + b`: strings concatenate, anything else adds as numbers.
fn add(a: JsValue, b: JsValue) -> Result<JsValue, String> {
    let (a, b) = (primitive(a)?, primitive(b)?);
    if matches!(a, JsValue::String(_)) || matches!(b, JsValue::String(_)) {
        let mut text = ops::to_js_string(&a)?;
        text.extend(ops::to_js_string(&b)?);
        return Ok(JsValue::String(text));
    }
    Ok(JsValue::Number(num(&a)? + num(&b)?))
}

/// The items `for (… of value)` visits.
fn iterate(value: &JsValue, what: &str) -> Result<Vec<JsValue>, String> {
    Ok(match value {
        JsValue::Array(items) | JsValue::Set(items) => items.clone(),
        JsValue::String(units) => char::decode_utf16(units.iter().copied())
            .map(|c| match c {
                Ok(c) => JsValue::string(&c.to_string()),
                Err(e) => JsValue::String(vec![e.unpaired_surrogate()]),
            })
            .collect(),
        JsValue::Map(entries) => entries
            .iter()
            .map(|(k, v)| JsValue::Array(vec![k.clone(), v.clone()]))
            .collect(),
        JsValue::Bytes(bytes) | JsValue::Buffer(bytes) => bytes
            .iter()
            .map(|b| JsValue::Number(f64::from(*b)))
            .collect(),
        _ => return Err(format!("TypeError: {what} is not iterable")),
    })
}

/// The items `value.find(…)` visits: arrays and typed arrays have `find`.
fn findable(value: &JsValue, what: &str) -> Result<Vec<JsValue>, String> {
    match value {
        JsValue::Array(items) => Ok(items.clone()),
        JsValue::Bytes(bytes) | JsValue::Buffer(bytes) => Ok(bytes
            .iter()
            .map(|b| JsValue::Number(f64::from(*b)))
            .collect()),
        JsValue::Undefined | JsValue::Null => get(value, "find").map(|_| Vec::new()),
        _ => Err(format!("TypeError: {what}.find is not a function")),
    }
}

/// `low <= high`, false when either is NaN.
fn within(low: f64, high: f64) -> bool {
    low <= high
}

/// `x >= rect.x - 0 && x <= rect.x + rect.width + 0 && …`, with `+` as JavaScript adds.
fn contains(rect: &JsValue, x: f64, y: f64) -> Result<bool, String> {
    for (at, start, size) in [(x, "x", "width"), (y, "y", "height")] {
        if !within(num(&get(rect, start)?)?, at) {
            return Ok(false);
        }
        let end = add(get(rect, start)?, get(rect, size)?)?;
        if !within(at, num(&add(end, JsValue::Number(0.0))?)?) {
            return Ok(false);
        }
    }
    Ok(true)
}

fn edge_distance(handle: &JsValue, x: f64, y: f64) -> Result<f64, String> {
    let side = get(handle, "side")?;
    let rect = || get(handle, "rect");
    if is(&side, "top") {
        Ok(y)
    } else if is(&side, "bottom") {
        let r = rect()?;
        Ok(num(&add(get(&r, "y")?, get(&r, "height")?)?)? - y)
    } else if is(&side, "left") {
        Ok(x)
    } else if is(&side, "right") {
        let r = rect()?;
        Ok(num(&add(get(&r, "x")?, get(&r, "width")?)?)? - x)
    } else {
        Err("Unknown padding side".into())
    }
}

fn object(entries: Vec<(&str, JsValue)>) -> JsValue {
    let mut object = js_value::JsObject::new();
    for (key, value) in entries {
        object.insert(key, value);
    }
    JsValue::Object(object)
}

/// Port of `hitAutoLayoutHandle` (`packages/core/src/layout/auto-layout-handles.ts:275`).
pub fn hit_auto_layout_handle(
    layout: Option<Value>,
    x: f64,
    y: f64,
) -> Result<Option<Value>, String> {
    let layout = match layout {
        Some(layout) => js(&layout)?,
        None => return Ok(None),
    };
    if !ops::truthy(&layout) {
        return Ok(None);
    }
    let mut nearest: Option<JsValue> = None;
    for handle in iterate(&get(&layout, "padding")?, "layout.padding")? {
        if !contains(&get(&handle, "rect")?, x, y)? {
            continue;
        }
        let closer = match &nearest {
            None => true,
            Some(n) => edge_distance(&handle, x, y)? <= edge_distance(n, x, y)?,
        };
        if closer {
            nearest = Some(handle);
        }
    }
    if let Some(n) = nearest {
        let hit = object(vec![
            ("kind", JsValue::string("padding")),
            ("side", get(&n, "side")?),
        ]);
        return back(&hit).map(Some);
    }
    for handle in iterate(&get(&layout, "gaps")?, "layout.gaps")? {
        if contains(&get(&handle, "rect")?, x, y)? {
            let hit = object(vec![
                ("kind", JsValue::string("gap")),
                ("axis", get(&handle, "axis")?),
                ("index", get(&handle, "index")?),
            ]);
            return back(&hit).map(Some);
        }
    }
    Ok(None)
}

fn handle_for(layout: &JsValue, hit: &JsValue) -> Result<Option<JsValue>, String> {
    if is(&get(hit, "kind")?, "padding") {
        for handle in findable(&get(layout, "padding")?, "layout.padding")? {
            if ops::strict_equals(&get(&handle, "side")?, &get(hit, "side")?) {
                return Ok(Some(handle));
            }
        }
        return Ok(None);
    }
    for handle in findable(&get(layout, "gaps")?, "layout.gaps")? {
        if ops::strict_equals(&get(&handle, "axis")?, &get(hit, "axis")?)
            && ops::strict_equals(&get(&handle, "index")?, &get(hit, "index")?)
        {
            return Ok(Some(handle));
        }
    }
    Ok(None)
}

/// `a > 0`, comparing as numbers after `ToPrimitive`, as no operand here is two strings.
fn positive(value: &JsValue) -> Result<bool, String> {
    Ok(num(&primitive(value.clone())?)? > 0.0)
}

/// Port of `autoLayoutDragValue` (`packages/core/src/layout/auto-layout-handles.ts:336`).
pub fn auto_layout_drag_value(layout: Value, hit: Value, input: Value) -> Result<f64, String> {
    let (layout, hit, input) = (js(&layout)?, js(&hit)?, js(&input)?);
    let Some(handle) = handle_for(&layout, &hit)?.filter(ops::truthy) else {
        return Ok(0.0);
    };
    let zoom = get(&input, "zoom")?;
    let zoom = if positive(&zoom)? {
        zoom
    } else {
        JsValue::Number(1.0)
    };
    let (dx, dy) = (get(&input, "dx")?, get(&input, "dy")?);
    let delta = if is(&get(&handle, "kind")?, "padding") {
        let side = get(&handle, "side")?;
        if is(&side, "top") {
            num(&dy)?
        } else if is(&side, "bottom") {
            -num(&dy)?
        } else if is(&side, "left") {
            num(&dx)?
        } else if is(&side, "right") {
            -num(&dx)?
        } else {
            return Err("Unknown padding side".into());
        }
    } else {
        let horizontal = is(&get(&layout, "layoutMode")?, "HORIZONTAL");
        let counter = is(&get(&handle, "axis")?, "counter");
        num(if counter == horizontal { &dy } else { &dx })?
    };
    let raw = add(get(&handle, "value")?, JsValue::Number(delta / num(&zoom)?))?;
    let nudge = get(&input, "bigNudge")?;
    let step = if ops::truthy(&nudge) && positive(&nudge)? {
        num(&nudge)?
    } else {
        10.0
    };
    let rounded = if ops::truthy(&get(&input, "shift")?) {
        math_round(num(&raw)? / step) * step
    } else {
        math_round(num(&raw)?)
    };
    // `Math.max(0, rounded)`: NaN stays NaN, and -0 gives 0.
    Ok(if rounded.is_nan() || rounded > 0.0 {
        rounded
    } else {
        0.0
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn layout() -> Value {
        json!({
            "nodeId": "1",
            "layoutMode": "HORIZONTAL",
            "editable": true,
            "padding": [
                { "kind": "padding", "side": "top", "rect": { "x": 0, "y": 0, "width": 100, "height": 10 }, "value": 10 },
                { "kind": "padding", "side": "left", "rect": { "x": 0, "y": 0, "width": 10, "height": 100 }, "value": 10 }
            ],
            "gaps": [
                { "kind": "gap", "axis": "primary", "index": 0, "rect": { "x": 40, "y": 10, "width": 8, "height": 80 }, "value": 8 }
            ]
        })
    }

    #[test]
    fn hits() {
        assert_eq!(
            hit_auto_layout_handle(Some(layout()), 3.0, 5.0),
            Ok(Some(json!({ "kind": "padding", "side": "left" })))
        );
        assert_eq!(
            hit_auto_layout_handle(Some(layout()), 44.0, 50.0),
            Ok(Some(
                json!({ "kind": "gap", "axis": "primary", "index": 0 })
            ))
        );
        assert_eq!(hit_auto_layout_handle(None, 0.0, 0.0), Ok(None));
    }

    #[test]
    fn drags() {
        let input = json!({ "dx": 0, "dy": 26, "zoom": 2, "alt": false, "shift": true });
        let hit = json!({ "kind": "padding", "side": "top" });
        assert_eq!(auto_layout_drag_value(layout(), hit, input), Ok(20.0));
    }
}
