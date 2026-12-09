//! The Rust port of `isShaderFill` from `packages/design-jsx/src/paints.ts`.
//!
//! The paint builders stay in TypeScript: they parse colours with culori, validate with Valibot
//! and build shader paints with the `shaders` library.

#![forbid(unsafe_code)]

use serde_json::Value;

use crate::js;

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
}
