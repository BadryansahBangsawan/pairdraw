//! The Rust port of `packages/core/src/tools/read/`: `rectsOverlap`, with JavaScript's `+` and
//! `<` applied to whatever the rectangles hold.

#![forbid(unsafe_code)]

use js_value::{JsValue as V, ops};

/// `ToPrimitive(value)` with the default hint, for the values the bindings pass.
fn primitive(value: &V) -> Result<V, String> {
    Ok(match value {
        V::Undefined | V::Null | V::Bool(_) | V::Number(_) | V::String(_) | V::BigInt(_) => {
            value.clone()
        }
        other => V::String(ops::to_js_string(other)?),
    })
}

/// `a + b`.
fn add(a: &V, b: &V) -> Result<V, String> {
    let (a, b) = (primitive(a)?, primitive(b)?);
    if matches!(a, V::String(_)) || matches!(b, V::String(_)) {
        let mut text = ops::to_js_string(&a)?;
        text.extend(ops::to_js_string(&b)?);
        return Ok(V::String(text));
    }
    if matches!(a, V::BigInt(_)) || matches!(b, V::BigInt(_)) {
        return Err(
            "TypeError: Cannot mix BigInt and other types, use explicit conversions".into(),
        );
    }
    Ok(V::Number(ops::to_number(&a)? + ops::to_number(&b)?))
}

/// `a < b`.
fn less(a: &V, b: &V) -> Result<bool, String> {
    let (a, b) = (primitive(a)?, primitive(b)?);
    if let (V::String(a), V::String(b)) = (&a, &b) {
        return Ok(a < b);
    }
    if matches!(a, V::BigInt(_)) || matches!(b, V::BigInt(_)) {
        return Err("unsupported: bigint comparison".into());
    }
    Ok(ops::to_number(&a)? < ops::to_number(&b)?)
}

fn overlap(rect: &V, obstacle: &V, gap: f64) -> Result<bool, String> {
    let gap = V::Number(gap);
    let r = |key: &str| ops::get(rect, key);
    let o = |key: &str| ops::get(obstacle, key);
    let rx = r("x")?;
    let far_x = add(&add(&o("x")?, &o("width")?)?, &gap)?;
    if !less(&rx, &far_x)? {
        return Ok(false);
    }
    let near_x = add(&add(&r("x")?, &r("width")?)?, &gap)?;
    if !less(&o("x")?, &near_x)? {
        return Ok(false);
    }
    let ry = r("y")?;
    let far_y = add(&add(&o("y")?, &o("height")?)?, &gap)?;
    if !less(&ry, &far_y)? {
        return Ok(false);
    }
    let near_y = add(&add(&r("y")?, &r("height")?)?, &gap)?;
    less(&o("y")?, &near_y)
}

/// Port of `rectsOverlap` (`packages/core/src/tools/read/space.ts:33`).
pub fn rects_overlap(
    rect: serde_json::Value,
    obstacle: serde_json::Value,
    gap: f64,
) -> Result<bool, String> {
    let rect = js_value::from_marker_json(&rect.to_string())?;
    let obstacle = js_value::from_marker_json(&obstacle.to_string())?;
    overlap(&rect, &obstacle, gap)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn rect(x: f64, y: f64, w: f64, h: f64) -> serde_json::Value {
        json!({"x": x, "y": y, "width": w, "height": h})
    }

    #[test]
    fn overlaps_within_gap() {
        let a = rect(0.0, 0.0, 10.0, 10.0);
        assert_eq!(
            rects_overlap(a.clone(), rect(15.0, 0.0, 5.0, 5.0), 10.0),
            Ok(true)
        );
        assert_eq!(
            rects_overlap(a.clone(), rect(15.0, 0.0, 5.0, 5.0), 0.0),
            Ok(false)
        );
        assert_eq!(rects_overlap(a, rect(10.0, 0.0, 5.0, 5.0), 0.0), Ok(false));
    }

    #[test]
    fn concatenates_strings_like_js() {
        // "1" + 2 + 0 is "120", and 5 < "120" compares as numbers.
        let o = json!({"x": "1", "y": 0, "width": 2, "height": 10});
        assert_eq!(rects_overlap(rect(5.0, 0.0, 1.0, 1.0), o, 0.0), Ok(true));
        assert!(rects_overlap(json!(null), rect(0.0, 0.0, 1.0, 1.0), 0.0).is_err());
    }
}
