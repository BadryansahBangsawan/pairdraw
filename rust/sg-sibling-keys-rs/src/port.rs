//! The Rust port of `sibling-keys.ts` (`siblingOrderKeys` in
//! `packages/scene-graph/src/order-keys.ts:122`), delegating to `shared/sg-order-keys`.

#![forbid(unsafe_code)]

use serde_json::Value;

/// Port of `siblingOrderKeysWith` (`sibling-keys.ts:9`).
pub fn sibling_order_keys_with(source_keys: Value, suffix: Value) -> Result<Vec<Value>, String> {
    sg_order_keys::sibling_order_keys(source_keys, suffix)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::js;
    use serde_json::json;

    #[test]
    fn generates_keys_without_and_with_suffix() {
        assert_eq!(
            sibling_order_keys_with(json!([null, null, null]), js::undefined()),
            Ok(vec![json!("!"), json!("\""), json!("#")])
        );
        let with_suf = sibling_order_keys_with(
            json!(["!", { "$undefined": true }, { "$undefined": true }, "%"]),
            json!("Q"),
        )
        .unwrap_or_default();
        assert_eq!(with_suf[0], json!("!"));
        assert_eq!(with_suf[3], json!("%"));
        assert!(with_suf[1].as_str().is_some_and(|s| s.ends_with('Q')));
    }
}
