//! The Rust port of `packages/core/src/figma-api/variables/`.
//!
//! Only `variableAlias` takes plain values; everything else reads or writes a `SceneGraph` or a
//! `SceneNode` and stays in TypeScript.

#![forbid(unsafe_code)]

/// Port of `variableAlias` (`packages/core/src/figma-api/variables/values.ts:32`).
pub fn variable_alias(id: String) -> Result<serde_json::Value, String> {
    Ok(serde_json::json!({ "type": "VARIABLE_ALIAS", "id": id }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn alias_keeps_type_before_id() {
        let alias = variable_alias("VariableID:1:2".into());
        assert_eq!(
            alias.map(|v| v.to_string()),
            Ok(r#"{"type":"VARIABLE_ALIAS","id":"VariableID:1:2"}"#.to_string())
        );
    }
}
