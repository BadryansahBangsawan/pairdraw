//! The Rust port of `packages/fig/src/document/variables.ts`.

#![forbid(unsafe_code)]

const MODELED: [&str; 4] = ["COLOR", "BOOLEAN", "STRING", "FLOAT"];

/// Port of `isModeledVariableType` (`packages/fig/src/document/variables.ts:263`).
pub fn is_modeled_variable_type(r#type: serde_json::Value) -> Result<bool, String> {
    Ok(r#type.as_str().is_some_and(|kind| MODELED.contains(&kind)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn only_the_four_modeled_types() {
        assert_eq!(is_modeled_variable_type(json!("COLOR")), Ok(true));
        assert_eq!(is_modeled_variable_type(json!("FLOAT")), Ok(true));
        assert_eq!(is_modeled_variable_type(json!("PAINT")), Ok(false));
        assert_eq!(is_modeled_variable_type(json!("color")), Ok(false));
        assert_eq!(is_modeled_variable_type(json!(1)), Ok(false));
    }
}
