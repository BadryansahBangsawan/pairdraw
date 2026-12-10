//! The Rust port of `packages/core/src/editor/views/`.
//!
//! Replace each `unimplemented!` with the port of the source function. Return `Err` where
//! the source throws or raises: the caller gets an error there too. After changing a
//! signature, run `rust-anything refresh` to regenerate the bindings. `rust-anything diff` checks
//! behavior against what the source recorded.

#![forbid(unsafe_code)]

//! The original runs as plain JavaScript on whatever the rectangles hold, so coordinates are
//! [`JsValue`]s and `+`, `/`, `<=`, `Math.min` and `Math.max` follow JavaScript: a string
//! coordinate concatenates, an object becomes `"[object Object]"`, a bigint throws where V8 does.

use js_value::{JsObject, JsValue, ops};

const MIX: &str = "TypeError: Cannot mix BigInt and other types, use explicit conversions";

/// `ToPrimitive(value)` with the default hint; a valid `Date` is refused by `to_js_string`.
fn primitive(value: &JsValue) -> Result<JsValue, String> {
    Ok(match value {
        JsValue::Undefined
        | JsValue::Null
        | JsValue::Bool(_)
        | JsValue::Number(_)
        | JsValue::String(_)
        | JsValue::BigInt(_) => value.clone(),
        other => JsValue::String(ops::to_js_string(other)?),
    })
}

/// `a + b`.
fn add(a: &JsValue, b: &JsValue) -> Result<JsValue, String> {
    let (a, b) = (primitive(a)?, primitive(b)?);
    if matches!(a, JsValue::String(_)) || matches!(b, JsValue::String(_)) {
        let mut text = ops::to_js_string(&a)?;
        text.extend(ops::to_js_string(&b)?);
        return Ok(JsValue::String(text));
    }
    numeric(&a, &b, |x, y| x + y)
}

/// A numeric operator on two primitives: bigints only with bigints, which no caller keeps.
fn numeric(a: &JsValue, b: &JsValue, op: fn(f64, f64) -> f64) -> Result<JsValue, String> {
    match (a, b) {
        (JsValue::BigInt(_), JsValue::BigInt(_)) => Ok(JsValue::BigInt(String::new())),
        (JsValue::BigInt(_), _) | (_, JsValue::BigInt(_)) => Err(MIX.into()),
        _ => Ok(JsValue::Number(op(ops::to_number(a)?, ops::to_number(b)?))),
    }
}

/// `a - b`.
fn sub(a: &JsValue, b: &JsValue) -> Result<JsValue, String> {
    numeric(&primitive(a)?, &primitive(b)?, |x, y| x - y)
}

/// `a / b`.
fn div(a: &JsValue, b: &JsValue) -> Result<JsValue, String> {
    let (a, b) = (primitive(a)?, primitive(b)?);
    if let (JsValue::BigInt(_), JsValue::BigInt(d)) = (&a, &b)
        && d == "0"
    {
        return Err("RangeError: Division by zero".into());
    }
    numeric(&a, &b, |x, y| x / y)
}

/// `ToNumber` as `Math.min` and `Math.max` apply it.
fn number(value: &JsValue) -> Result<f64, String> {
    ops::to_number(&primitive(value)?)
}

/// `Math.min(a, b)` / `Math.max(a, b)`: NaN wins, and -0 is below 0.
fn min_max(a: &JsValue, b: &JsValue, max: bool) -> Result<f64, String> {
    let (x, y) = (number(a)?, number(b)?);
    let r = if x.is_nan() || y.is_nan() {
        f64::NAN
    } else if x == y {
        // Equal values differ only in the sign of zero.
        if max == x.is_sign_negative() { y } else { x }
    } else if (x > y) == max {
        x
    } else {
        y
    };
    Ok(r)
}

/// `a <= b` for a number `b`.
fn at_most(a: &JsValue, b: f64) -> Result<bool, String> {
    Ok(match primitive(a)? {
        JsValue::BigInt(digits) => digits.parse::<f64>().is_ok_and(|n| n <= b),
        other => ops::to_number(&other)? <= b,
    })
}

/// `clampAxis` (`present.ts:32`) with `zoom` 1.
fn clamp_axis(
    start: &JsValue,
    extent: &JsValue,
    screen: &JsValue,
    center: &JsValue,
) -> Result<JsValue, String> {
    let visible = div(screen, &JsValue::Number(1.0))?;
    let half = |v: &JsValue| div(v, &JsValue::Number(2.0));
    let JsValue::Number(visible_n) = visible else {
        return Err(MIX.into());
    };
    if at_most(extent, visible_n)? {
        return add(start, &half(extent)?);
    }
    let low = JsValue::Number(min_max(center, &add(start, &half(&visible)?)?, true)?);
    let high = sub(&add(start, extent)?, &half(&visible)?)?;
    Ok(JsValue::Number(min_max(&low, &high, false)?))
}

fn viewport(x: JsValue, y: JsValue, zoom: f64) -> Result<serde_json::Value, String> {
    let mut object = JsObject::new();
    object.insert("x", x);
    object.insert("y", y);
    object.insert("zoom", JsValue::Number(zoom));
    serde_json::from_str(&js_value::to_marker_json(&JsValue::Object(object)))
        .map_err(|e| format!("Error: {e}"))
}

fn arg(value: &serde_json::Value) -> Result<JsValue, String> {
    js_value::from_marker_json(&value.to_string())
}

/// Port of `presentationViewport` (`packages/core/src/editor/views/present.ts:44`).
pub fn presentation_viewport(
    slide: serde_json::Value,
    screen: serde_json::Value,
    scale: String,
    scrolled_to: Option<serde_json::Value>,
) -> Result<serde_json::Value, String> {
    let (slide, screen) = (arg(&slide)?, arg(&screen)?);
    let get = ops::get;
    if scale == "fit" {
        let wide = div(&get(&screen, "width")?, &get(&slide, "width")?)?;
        let tall = div(&get(&screen, "height")?, &get(&slide, "height")?)?;
        let fitted = min_max(&wide, &tall, false)?;
        let x = add(
            &get(&slide, "x")?,
            &div(&get(&slide, "width")?, &JsValue::Number(2.0))?,
        )?;
        let y = add(
            &get(&slide, "y")?,
            &div(&get(&slide, "height")?, &JsValue::Number(2.0))?,
        )?;
        let zoom = if fitted.is_finite() && fitted > 0.0 {
            fitted
        } else {
            1.0
        };
        return viewport(x, y, zoom);
    }
    let center = match scrolled_to.as_ref().map(arg).transpose()? {
        Some(value) if !ops::nullish(&value) => value,
        _ => {
            let mut fallback = JsObject::new();
            fallback.insert("x", JsValue::Number(f64::NEG_INFINITY));
            fallback.insert("y", JsValue::Number(f64::NEG_INFINITY));
            JsValue::Object(fallback)
        }
    };
    let x = clamp_axis(
        &get(&slide, "x")?,
        &get(&slide, "width")?,
        &get(&screen, "width")?,
        &get(&center, "x")?,
    )?;
    let y = clamp_axis(
        &get(&slide, "y")?,
        &get(&slide, "height")?,
        &get(&screen, "height")?,
        &get(&center, "y")?,
    )?;
    viewport(x, y, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn fits_and_clamps() {
        let slide = json!({ "x": 0, "y": 0, "width": 1920, "height": 1080 });
        let screen = json!({ "width": 960, "height": 1080 });
        assert_eq!(
            presentation_viewport(slide.clone(), screen.clone(), "fit".into(), None),
            Ok(json!({ "x": 960, "y": 540, "zoom": 0.5 }))
        );
        assert_eq!(
            presentation_viewport(slide, screen, "actual".into(), None),
            Ok(json!({ "x": 480, "y": 540, "zoom": 1 }))
        );
        let text = json!({ "x": "5", "y": 1, "width": 10, "height": 10 });
        assert_eq!(
            presentation_viewport(
                text,
                json!({ "width": 100, "height": 100 }),
                "a".into(),
                None
            ),
            Ok(json!({ "x": "55", "y": 6, "zoom": 1 }))
        );
    }
}
