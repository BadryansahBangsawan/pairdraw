//! The Rust port of `packages/core/src/io/formats/design-tokens/sync/`.
//!
//! Replace each `unimplemented!` with the port of the source function. Return `Err` where
//! the source throws or raises: the caller gets an error there too. After changing a
//! signature, run `rust-anything refresh` to regenerate the bindings. `rust-anything diff` checks
//! behavior against what the source recorded.

#![forbid(unsafe_code)]

use js_value::{JsValue, ops};

/// Port of `driftNeedsChoice` (`packages/core/src/io/formats/design-tokens/sync/drift.ts:73`).
pub fn drift_needs_choice(drift: serde_json::Value) -> Result<bool, String> {
    let drift = js_value::from_marker_json(&drift.to_string())?;
    let kind = ops::get(&drift, "kind")?;
    Ok(["canvas", "conflict", "deleted"]
        .iter()
        .any(|k| ops::strict_equals(&kind, &JsValue::string(k))))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn person_decides_canvas_conflict_and_deleted() {
        assert_eq!(drift_needs_choice(json!({ "kind": "conflict" })), Ok(true));
        assert_eq!(drift_needs_choice(json!({ "kind": "code" })), Ok(false));
        assert_eq!(drift_needs_choice(json!("canvas")), Ok(false));
        assert!(drift_needs_choice(json!(null)).is_err());
    }
}
