//! The Rust port of `packages/pen/src/variables.ts`.

#![forbid(unsafe_code)]

use crate::js;

/// Port of `isVarRef` (`packages/pen/src/variables.ts:43`): a string of more than one UTF-16
/// unit that starts with `$`. A string holding a lone surrogate arrives as a `$utf16` marker.
pub fn is_var_ref(val: serde_json::Value) -> Result<bool, String> {
    Ok(js::string_units(&val).is_some_and(|units| units.len() > 1 && units[0] == u16::from(b'$')))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn needs_a_name_after_the_dollar() {
        assert_eq!(is_var_ref(json!("$a")), Ok(true));
        assert_eq!(is_var_ref(json!("$")), Ok(false));
        assert_eq!(is_var_ref(json!("a$")), Ok(false));
        assert_eq!(is_var_ref(json!(["$a"])), Ok(false));
        assert_eq!(is_var_ref(json!({"$utf16": [36, 55296]})), Ok(true));
    }
}
