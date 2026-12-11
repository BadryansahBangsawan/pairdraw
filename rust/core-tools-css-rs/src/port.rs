//! The Rust port of `parseLengthShorthand` from `packages/core/src/tools/css/`.
//!
//! `value` and `slots` arrive as whatever the caller passed, so both are read as [`JsValue`]s:
//! `slots` compares and prints as JavaScript does. `gradientFillFromCSS` (takes a colour parser
//! function) and `lengthShorthandInput` (returns a Valibot schema) stay in TypeScript.

#![forbid(unsafe_code)]

use core_tool_css::Lengths;
use js_value::JsValue as V;
use serde_json::json;

type R<T> = Result<T, String>;

fn arg(value: &serde_json::Value) -> R<V> {
    js_value::from_marker_json(&value.to_string())
}

/// Port of `parseLengthShorthand` (`packages/core/src/tools/css/shorthand.ts:27`), on the shared
/// `core-tool-css`.
pub fn parse_length_shorthand(
    value: serde_json::Value,
    slots: serde_json::Value,
    field: String,
) -> Result<serde_json::Value, String> {
    let (value, slots) = (arg(&value)?, arg(&slots)?);
    Ok(
        match core_tool_css::parse_length_shorthand(&value, &slots, &field)? {
            Lengths::Values(values) => {
                serde_json::Value::Array(values.iter().map(|n| crate::js::number(*n)).collect())
            }
            Lengths::Error(text) => json!({ "error": text }),
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(value: &str, slots: u32) -> serde_json::Value {
        parse_length_shorthand(json!(value), json!(slots), "padding".to_owned())
            .unwrap_or_else(|e| json!(e))
    }

    #[test]
    fn plain_and_px_numbers_fill_css_order() {
        assert_eq!(run("12px", 4), json!([12, 12, 12, 12]));
        assert_eq!(run("1.5", 2), json!([1.5, 1.5]));
        assert_eq!(run("1 2", 4), json!([1, 2, 1, 2]));
    }

    #[test]
    fn words_and_non_ascii_digits_are_refused() {
        assert!(run("px", 4).get("error").is_some());
        assert!(run("1.", 4).get("error").is_some());
        assert!(run("١٢", 4).get("error").is_some());
        assert!(run("1 2 3 4 5", 4).get("error").is_some());
    }
}
