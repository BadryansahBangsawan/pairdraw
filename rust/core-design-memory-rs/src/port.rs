//! The Rust port of `packages/core/src/design-memory/`: `isColor`, the one export that takes a
//! plain value. Every other export reads a `SceneGraph`, design rules or Valibot output and stays
//! in TypeScript.

#![forbid(unsafe_code)]

use js_value::JsValue;

/// Port of `isColor` (`packages/core/src/design-memory/rules.ts:71`): an object, not null, with
/// `r`, `g` and `b` (`in` also finds inherited keys, and no prototype a value can carry here
/// holds those names).
pub fn is_color(value: serde_json::Value) -> Result<bool, String> {
    let value = js_value::from_marker_json(&value.to_string())?;
    Ok(match value {
        JsValue::Object(o) => ["r", "g", "b"].iter().all(|k| o.contains_key(*k)),
        _ => false,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn needs_all_three_channels() {
        assert_eq!(is_color(json!({"r": 0, "g": 0, "b": 0})), Ok(true));
        assert_eq!(is_color(json!({"r": 0, "g": 0})), Ok(false));
        assert_eq!(is_color(json!(null)), Ok(false));
        assert_eq!(is_color(json!(["r", "g", "b"])), Ok(false));
    }
}
