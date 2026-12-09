//! The Rust port of `packages/pen/src/annotations.ts`.

#![forbid(unsafe_code)]

use serde_json::Value;

use crate::js;

/// The annotation types `ANNOTATION_COLORS` holds as own keys.
const ANNOTATION_TYPES: [&str; 3] = ["note", "prompt", "context"];

/// JS `String(value)` (ToPropertyKey) for a value that crossed as JSON.
fn property_key(value: &Value) -> String {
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
            .map(|item| match item {
                Value::Null => String::new(),
                item if js::is_undefined(item) => String::new(),
                item => property_key(item),
            })
            .collect::<Vec<_>>()
            .join(","),
        _ => "[object Object]".into(),
    }
}

/// Port of `isAnnotation` (`packages/pen/src/annotations.ts:36`).
pub fn is_annotation(pen: serde_json::Value) -> Result<bool, String> {
    if pen.is_null() || js::is_undefined(&pen) {
        let what = if pen.is_null() { "null" } else { "undefined" };
        return Err(format!(
            "TypeError: Cannot read properties of {what} (reading 'type')"
        ));
    }
    let kind = match &pen {
        Value::Object(fields) if !js::is_undefined(&pen) => {
            fields.get("type").cloned().unwrap_or_else(js::undefined)
        }
        _ => js::undefined(),
    };
    Ok(ANNOTATION_TYPES.contains(&property_key(&kind).as_str()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn matches_annotation_types() {
        assert_eq!(is_annotation(json!({"type": "note"})), Ok(true));
        assert_eq!(is_annotation(json!({"type": ["prompt"]})), Ok(true));
        assert_eq!(is_annotation(json!({"type": "constructor"})), Ok(false));
        assert!(is_annotation(Value::Null).is_err());
    }
}
