//! The Rust port of `packages/core/src/tools/stock-photo/`.
//!
//! Only `parsePhotoRequests`, which reads its argument with destr 2.0.5's `safeDestr`
//! (`rust/shared/destr`). The provider registry (module state), the key check (a network
//! request) and applying a photo (an editor and `instanceof`) stay in TypeScript.

#![forbid(unsafe_code)]

use js_value::{JsObject, JsValue, ops};

/// Port of `parsePhotoRequests` (`packages/core/src/tools/stock-photo/requests.ts:5`).
pub fn parse_photo_requests(value: serde_json::Value) -> Result<serde_json::Value, String> {
    let value = js_value::from_marker_json(&value.to_string())?;
    let text = ops::to_js_string(&value)?;
    let error = |message: &str| {
        let object: JsObject = [("error", JsValue::string(message))].into_iter().collect();
        JsValue::Object(object)
    };
    let result = match destr::safe_destr(&text) {
        Err(_) => error("Invalid JSON in requests"),
        Ok(JsValue::Array(items)) if items.is_empty() => error("Empty requests array"),
        Ok(array @ JsValue::Array(_)) => array,
        Ok(parsed) => JsValue::Array(vec![parsed]),
    };
    serde_json::from_str(&js_value::to_marker_json(&result)).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn wraps_one_request() {
        assert_eq!(
            parse_photo_requests(json!("{\"query\":\"cat\"}")),
            Ok(json!([{"query": "cat"}]))
        );
        assert_eq!(
            parse_photo_requests(json!("[]")),
            Ok(json!({"error": "Empty requests array"}))
        );
    }

    #[test]
    fn refuses_bad_text() {
        let invalid = Ok(json!({"error": "Invalid JSON in requests"}));
        assert_eq!(parse_photo_requests(json!("{bad}")), invalid);
        assert_eq!(parse_photo_requests(json!("abc")), invalid.clone());
        assert_eq!(parse_photo_requests(json!("12345678901234567")), invalid);
    }
}
