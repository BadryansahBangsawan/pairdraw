//! The Rust port of `packages/pen/src/paints.ts`.
//!
//! `strokeFields` runs as plain JavaScript on whatever node it gets, so the port reads properties,
//! `??`, `typeof` and `in` the way JavaScript does on a structured argument with the bridge's
//! markers. `convertPaints` and `applyStroke` stay in TypeScript: they build and change scene
//! nodes through variable contexts.

#![forbid(unsafe_code)]

use serde_json::{Map, Value};

use crate::js;

/// Port of `mapBlendMode` (`packages/pen/src/paints.ts:85`).
pub fn map_blend_mode(value: Option<String>) -> Result<Option<String>, String> {
    let Some(value) = value else { return Ok(None) };
    let mode = match value.as_str() {
        "normal" => "NORMAL",
        "darken" => "DARKEN",
        "multiply" => "MULTIPLY",
        "colorBurn" => "COLOR_BURN",
        "light" => "LIGHTEN",
        "screen" => "SCREEN",
        "colorDodge" => "COLOR_DODGE",
        "overlay" => "OVERLAY",
        "softLight" => "SOFT_LIGHT",
        "hardLight" => "HARD_LIGHT",
        "difference" => "DIFFERENCE",
        "exclusion" => "EXCLUSION",
        "hue" => "HUE",
        "saturation" => "SATURATION",
        "color" => "COLOR",
        "luminosity" => "LUMINOSITY",
        _ => return Ok(None),
    };
    Ok(Some(mode.into()))
}

/// Whether a structured value is a JavaScript object (`typeof` "object" and not null) rather
/// than one of the bridge's markers for a primitive.
fn is_plain_object(value: &Value) -> bool {
    match value {
        Value::Object(_) => js::as_number(value).is_none() && !js::is_undefined(value),
        _ => false,
    }
}

/// `value[key]`, or `None` for `undefined`. Reading a property of `undefined` or `null` throws.
fn property<'a>(value: &'a Value, key: &str) -> Result<Option<&'a Value>, String> {
    if value.is_null() || js::is_undefined(value) {
        let what = if value.is_null() { "null" } else { "undefined" };
        return Err(format!(
            "TypeError: Cannot read properties of {what} (reading '{key}')"
        ));
    }
    Ok(match value {
        Value::Object(o) if is_plain_object(value) => o.get(key).filter(|v| !js::is_undefined(v)),
        _ => None,
    })
}

/// `Array.prototype.join` as the bridge returns a function.
static ARRAY_JOIN: std::sync::LazyLock<Value> =
    std::sync::LazyLock::new(|| serde_json::json!({ "$function": "join" }));

/// `base?.[key]`.
fn optional_property<'a>(base: Option<&'a Value>, key: &str) -> Result<Option<&'a Value>, String> {
    match base {
        None | Some(Value::Null) => Ok(None),
        Some(base) if js::is_undefined(base) => Ok(None),
        // An array inherits `Array.prototype.join`, which crosses back as a function marker.
        Some(Value::Array(_)) if key == "join" => Ok(Some(&ARRAY_JOIN)),
        Some(base) => property(base, key),
    }
}

/// `a ?? b`.
fn coalesce<'a>(a: Option<&'a Value>, b: Option<&'a Value>) -> Option<&'a Value> {
    a.filter(|v| !v.is_null()).or(b)
}

fn fields(values: [Option<&Value>; 5]) -> Value {
    let keys = ["paints", "width", "alignment", "cap", "join"];
    let mut out = Map::new();
    for (key, value) in keys.into_iter().zip(values) {
        out.insert(key.into(), value.cloned().unwrap_or_else(js::undefined));
    }
    Value::Object(out)
}

/// Port of `strokeFields` (`packages/pen/src/paints.ts:340`).
pub fn stroke_fields(
    pen: serde_json::Value,
    base: Option<serde_json::Value>,
) -> Result<serde_json::Value, String> {
    let stroke = property(&pen, "stroke")?;
    // `typeof null` is "object", and `'thickness' in null` throws.
    if stroke.is_some_and(Value::is_null) {
        return Err("TypeError: Cannot use 'in' operator to search for 'thickness' in null".into());
    }
    let legacy = stroke.filter(|s| {
        is_plain_object(s) && s.as_object().is_some_and(|o| o.contains_key("thickness"))
    });
    if let Some(legacy) = legacy {
        return Ok(fields([
            property(legacy, "fill")?,
            property(legacy, "thickness")?,
            property(legacy, "align")?,
            property(legacy, "cap")?,
            property(legacy, "join")?,
        ]));
    }
    let base = base.as_ref();
    Ok(fields([
        coalesce(stroke, optional_property(base, "paints")?),
        coalesce(
            property(&pen, "strokeWidth")?,
            optional_property(base, "width")?,
        ),
        coalesce(
            property(&pen, "strokeAlignment")?,
            optional_property(base, "alignment")?,
        ),
        coalesce(
            property(&pen, "strokeLinecap")?,
            optional_property(base, "cap")?,
        ),
        coalesce(
            property(&pen, "strokeLinejoin")?,
            optional_property(base, "join")?,
        ),
    ]))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn blend_modes_and_strokes() {
        assert_eq!(
            map_blend_mode(Some("light".into())),
            Ok(Some("LIGHTEN".into()))
        );
        assert_eq!(map_blend_mode(Some("linearBurn".into())), Ok(None));
        let legacy = stroke_fields(
            json!({ "stroke": { "thickness": 2, "fill": "#000" } }),
            None,
        );
        assert_eq!(legacy.map(|f| f["width"].clone()), Ok(json!(2)));
        let base = json!({ "paints": "#fff", "width": 1 });
        let inherited = stroke_fields(json!({ "strokeWidth": 3 }), Some(base));
        assert_eq!(
            inherited.map(|f| (f["paints"].clone(), f["width"].clone())),
            Ok((json!("#fff"), json!(3)))
        );
        assert!(stroke_fields(json!({ "stroke": null }), None).is_err());
        assert!(stroke_fields(Value::Null, None).is_err());
    }
}
