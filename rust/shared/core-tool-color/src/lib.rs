//! Shared Rust port of `parseToolColor` and `parseOptionalToolColor` from
//! `packages/core/src/tools/schema.ts`, shared by `core-tools-rs` and `core-gradient-css-rs`.

#![forbid(unsafe_code)]

use js_value::{JsValue, ops};

fn to_js(value: &serde_json::Value) -> Result<JsValue, String> {
    js_value::from_marker_json(&value.to_string())
}

fn from_js(value: &JsValue) -> Result<serde_json::Value, String> {
    serde_json::from_str(&js_value::to_marker_json(value)).map_err(|e| e.to_string())
}

/// `parseToolColor` over a JS value: culori reads only strings, so anything else is no color.
pub fn tool_color(value: &JsValue, profile: Option<String>) -> Result<JsValue, String> {
    if let JsValue::String(units) = value
        && let Some(color) = sg_color::try_parse_color(String::from_utf16_lossy(units), profile)?
    {
        return to_js(&color);
    }
    let mut message = js_value::units("\"");
    message.extend(ops::to_js_string(value)?);
    message.extend(js_value::units(
        "\" is not a color; use a hex value, a color name, or a color function",
    ));
    Ok(JsValue::Object(
        [("error", JsValue::String(message))].into_iter().collect(),
    ))
}

/// Port of `parseToolColor` (`packages/core/src/tools/schema.ts:331`).
pub fn parse_tool_color(
    value: serde_json::Value,
    profile: Option<String>,
) -> Result<serde_json::Value, String> {
    from_js(&tool_color(&to_js(&value)?, profile)?)
}

/// Port of `parseOptionalToolColor` (`packages/core/src/tools/schema.ts:346`).
pub fn parse_optional_tool_color(
    value: serde_json::Value,
    profile: Option<String>,
) -> Result<serde_json::Value, String> {
    let value = to_js(&value)?;
    if value == JsValue::Undefined {
        return from_js(&JsValue::Object(
            [("color", JsValue::Undefined)].into_iter().collect(),
        ));
    }
    let parsed = tool_color(&value, profile)?;
    if matches!(&parsed, JsValue::Object(o) if o.contains_key("error")) {
        return from_js(&parsed);
    }
    from_js(&JsValue::Object([("color", parsed)].into_iter().collect()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parses_valid_and_rejects_invalid_colors() {
        let red = parse_tool_color(json!("#f00"), None);
        assert_eq!(red, Ok(json!({ "r": 1, "g": 0, "b": 0, "a": 1 })));

        let p3 = parse_tool_color(json!("color(display-p3 1 0 0)"), Some("display-p3".into()));
        assert_eq!(p3, Ok(json!({ "r": 1, "g": 0, "b": 0, "a": 1 })));

        let bad = parse_optional_tool_color(json!("#GGG"), None);
        let message = "\"#GGG\" is not a color; use a hex value, a color name, or a color function";
        assert_eq!(bad, Ok(json!({ "error": message })));

        let missing = parse_optional_tool_color(json!({ "$undefined": true }), None);
        assert_eq!(missing, Ok(json!({ "color": { "$undefined": true } })));
    }
}
