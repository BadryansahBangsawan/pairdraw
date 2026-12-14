//! Port of `packages/core/src/canvas/images/adjustments.ts` (`hasImageAdjustments`).

use serde_json::Value;

use crate::js_helpers::{is_js_strict_zero, is_js_truthy, is_js_undefined};

/// `hasImageAdjustments` (`images/adjustments.ts:165`).
pub fn has_image_adjustments_value(filters: Option<&Value>) -> bool {
    let Some(v) = filters else {
        return false;
    };
    if !is_js_truthy(v) {
        return false;
    }
    match v {
        Value::Object(m) => m
            .values()
            .any(|val| !is_js_undefined(val) && !is_js_strict_zero(val)),
        Value::Array(arr) => arr
            .iter()
            .any(|val| !is_js_undefined(val) && !is_js_strict_zero(val)),
        Value::String(s) => !s.is_empty(),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn adjustments_check() {
        assert!(!has_image_adjustments_value(None));
        assert!(!has_image_adjustments_value(Some(&json!({}))));
        assert!(!has_image_adjustments_value(Some(&json!({"exposure": 0}))));
        assert!(has_image_adjustments_value(Some(&json!({"exposure": 0.1}))));
    }
}
