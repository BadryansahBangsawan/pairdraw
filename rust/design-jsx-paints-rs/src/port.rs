//! The Rust port of `packages/design-jsx/src/paints.ts`: `isShaderFill`, `solid`, `gradient` and
//! the four gradient helpers.
//!
//! `shader` and `shaderSource` stay in TypeScript: their paints name a `randomHex(20)` image no
//! recording can reproduce.

#![forbid(unsafe_code)]

use serde_json::Value;

use crate::js;
use js_value::{JsObject, JsValue as Js, ops};

mod gradient;

use gradient::or_default;

/// The text V8 writes for a primitive on the right of a failed `in`.
fn primitive_text(value: &Value) -> Option<String> {
    Some(match value {
        Value::Null => "null".into(),
        Value::Bool(b) => b.to_string(),
        Value::Number(_) => js::number_to_string(js::as_number(value)?),
        Value::String(s) => s.clone(),
        Value::Object(o) if o.len() == 1 => {
            let (key, inner) = o.iter().next()?;
            match key.as_str() {
                "$undefined" => "undefined".into(),
                "$num" => js::number_to_string(js::as_number(value)?),
                "$bigint" => inner.as_str()?.into(),
                "$utf16" => String::from_utf16_lossy(&js::string_units(value)?),
                _ => return None,
            }
        }
        _ => return None,
    })
}

/// Port of `isShaderFill` (`packages/design-jsx/src/paints.ts:131`).
pub fn is_shader_fill(value: serde_json::Value) -> Result<bool, String> {
    if let Some(text) = primitive_text(&value) {
        return Err(format!(
            "TypeError: Cannot use 'in' operator to search for 'shader' in {text}"
        ));
    }
    Ok(match &value {
        Value::Object(o) => match o.get("$object") {
            Some(Value::Object(inner)) if o.len() == 1 => inner.contains_key("shader"),
            _ => o.contains_key("shader"),
        },
        _ => false,
    })
}

fn to_js(value: &Value) -> Result<Js, String> {
    js_value::from_marker_json(&value.to_string())
}

/// Port of `solid` (`packages/design-jsx/src/paints.ts:96`).
pub fn solid(
    color: serde_json::Value,
    options: serde_json::Value,
) -> Result<serde_json::Value, String> {
    let fill = to_js(&sg_color::color_to_fill(color, None)?)?;
    // `options` stays a plain value so `null` (which throws) and `undefined` stay apart.
    let options = options_or_empty(&options)?;
    let Js::Object(mut out) = fill else {
        return Err("colorToFill returned no object".into());
    };
    let opacity = out.get("opacity").cloned().unwrap_or(Js::Undefined);
    out.insert("opacity", or_default(&options, "opacity", opacity)?);
    out.insert("visible", or_default(&options, "visible", Js::Bool(true))?);
    out.insert("blendMode", ops::get(&options, "blendMode")?);
    js::from_json(&js_value::to_marker_json(&Js::Object(out)))
}

/// A paint helper's `options = {}`: `undefined` becomes `{}`; `null` stays and throws on read.
fn options_or_empty(options: &Value) -> Result<Js, String> {
    Ok(match to_js(options)? {
        Js::Undefined => Js::Object(JsObject::new()),
        o => o,
    })
}

fn gradient_of(kind: Js, stops: &Value, options: &Value) -> Result<serde_json::Value, String> {
    let out = gradient::gradient(kind, to_js(stops)?, &options_or_empty(options)?)?;
    js::from_json(&js_value::to_marker_json(&out))
}

/// Port of `gradient` (`packages/design-jsx/src/paints.ts:106`).
pub fn gradient(
    type_: serde_json::Value,
    stops: serde_json::Value,
    options: serde_json::Value,
) -> Result<serde_json::Value, String> {
    gradient_of(to_js(&type_)?, &stops, &options)
}

/// Port of `linearGradient` (`packages/design-jsx/src/paints.ts:216`).
pub fn linear_gradient(
    stops: serde_json::Value,
    options: serde_json::Value,
) -> Result<serde_json::Value, String> {
    gradient_of(Js::string("GRADIENT_LINEAR"), &stops, &options)
}

/// Port of `radialGradient` (`packages/design-jsx/src/paints.ts:220`).
pub fn radial_gradient(
    stops: serde_json::Value,
    options: serde_json::Value,
) -> Result<serde_json::Value, String> {
    gradient_of(Js::string("GRADIENT_RADIAL"), &stops, &options)
}

/// Port of `angularGradient` (`packages/design-jsx/src/paints.ts:224`).
pub fn angular_gradient(
    stops: serde_json::Value,
    options: serde_json::Value,
) -> Result<serde_json::Value, String> {
    gradient_of(Js::string("GRADIENT_ANGULAR"), &stops, &options)
}

/// Port of `diamondGradient` (`packages/design-jsx/src/paints.ts:228`).
pub fn diamond_gradient(
    stops: serde_json::Value,
    options: serde_json::Value,
) -> Result<serde_json::Value, String> {
    gradient_of(Js::string("GRADIENT_DIAMOND"), &stops, &options)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn finds_the_shader_key_on_objects_only() {
        assert!(is_shader_fill(json!({ "shader": null })).unwrap());
        assert!(!is_shader_fill(json!(["shader"])).unwrap());
        assert!(is_shader_fill(json!(1.5)).unwrap_err().ends_with("in 1.5"));
        assert!(
            is_shader_fill(js::undefined())
                .unwrap_err()
                .ends_with("in undefined")
        );
    }

    #[test]
    fn solid_keeps_the_fill_and_reads_options() {
        let color = json!({ "r": 0.1, "g": 0.2, "b": 0.3, "a": 0.4 });
        let out = solid(color.clone(), json!({ "opacity": null, "visible": false })).unwrap();
        assert_eq!(
            out.to_string(),
            r#"{"type":"SOLID","color":{"r":0.1,"g":0.2,"b":0.3,"a":0.4},"opacity":0.4,"visible":false,"blendMode":{"$undefined":true}}"#
        );
        assert_eq!(
            solid(color, Value::Null).unwrap_err(),
            "TypeError: Cannot read properties of null (reading 'opacity')"
        );
    }

    // Expected texts are what the TS original threw under Node during `record`.
    #[test]
    fn gradient_errors_name_the_helper_and_the_path() {
        let err = linear_gradient(json!([["#fff"]]), js::undefined()).unwrap_err();
        assert_eq!(
            err,
            "linearGradient() expects an array of stops, such as [['#3b82f6', 0], ['#8b5cf6', 1]]:\n× Expected [color, position] or { color, position } but received Array\n  → at 0"
        );
        let err = gradient(json!("toString"), json!("x"), js::undefined()).unwrap_err();
        assert!(err.starts_with("function toString() { [native code] }() expects"));
        assert!(err.ends_with("× Invalid type: Expected Array but received \"x\""));
    }

    #[test]
    fn gradient_reads_rows_into_fields() {
        let out = radial_gradient(
            json!([["#000000", 0]]),
            json!({ "transform": [[0, 1, 0], [-1, 0, 1]] }),
        )
        .unwrap();
        assert_eq!(
            out["gradientTransform"].to_string(),
            r#"{"m00":0,"m01":1,"m02":0,"m10":-1,"m11":0,"m12":1}"#
        );
        assert_eq!(out["type"], "GRADIENT_RADIAL");
    }
}
