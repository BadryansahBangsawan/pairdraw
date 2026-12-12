//! The own-root driver of `parseJSXAttributes` (`packages/design-jsx/src/attributes.ts`): the
//! script is `{"source": "..."}`, and the reply is `{"ok": [{"name", "source"}]}` or
//! `{"error": message}`.
//!
//! The parse itself is `design_jsx::attributes::parse_jsx_attributes`, which runs the pinned real
//! Lezer parser in the shared QuickJS sandbox; it is exercised by the differential fuzz test
//! `rust/shared/design-jsx/tests/jsx_attributes_fuzz.rs`.

#![forbid(unsafe_code)]

use design_jsx::attributes::parse_jsx_attributes;
use serde_json::{Value, json};

/// JavaScript's `String(value)`.
fn spell(value: &Value) -> String {
    match js_value::from_marker_json(&value.to_string()) {
        Ok(value) => match js_value::ops::to_js_string(&value) {
            Ok(units) => String::from_utf16_lossy(&units),
            Err(_) => String::new(),
        },
        Err(_) => match value {
            Value::String(text) => text.clone(),
            other => other.to_string(),
        },
    }
}

/// Port of `runAttributesScript` (`rust/parity/design-jsx/attributes.ts`).
pub fn run_attributes_script(script: String) -> Result<String, String> {
    let Ok(parsed) = serde_json::from_str::<Value>(&script) else {
        return Ok(json!({ "error": "invalid script" }).to_string());
    };
    let source = match &parsed {
        Value::Object(object) => object
            .get("source")
            .map_or_else(|| "undefined".to_owned(), spell),
        _ => "undefined".to_owned(),
    };
    let units: Vec<u16> = source.encode_utf16().collect();
    match parse_jsx_attributes(&units) {
        Ok(attributes) => {
            let list: Vec<Value> = attributes
                .into_iter()
                .map(|attribute| {
                    json!({
                        "name": String::from_utf16_lossy(&attribute.name),
                        "source": String::from_utf16_lossy(&attribute.source)
                    })
                })
                .collect();
            Ok(json!({ "ok": list }).to_string())
        }
        Err(message) => Ok(json!({ "error": message }).to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_names_and_values() {
        let reply = run_attributes_script(
            serde_json::json!({ "source": "w={200} bg=\"#fff\"" }).to_string(),
        )
        .unwrap_or_default();
        assert!(reply.contains("\"name\":\"w\""), "{reply}");
        assert!(reply.contains("\"name\":\"bg\""), "{reply}");
    }

    #[test]
    fn refuses_spreads() {
        let reply = run_attributes_script(r#"{"source":"{...s}"}"#.to_owned()).unwrap_or_default();
        assert!(reply.contains("Invalid JSX attributes"), "{reply}");
    }
}
