//! The Rust port of `packages/pen/src/plugin-data.ts`.
//!
//! `unresolvedRef` runs as plain JavaScript on whatever value it gets: reading a property of
//! `null` or `undefined` throws, and any other non-object has no such property.

#![forbid(unsafe_code)]

use serde_json::Value;

use crate::js;

/// Port of `unresolvedRef` (`packages/pen/src/plugin-data.ts:51`).
pub fn unresolved_ref(pen: serde_json::Value) -> Result<Option<String>, String> {
    if pen.is_null() || js::is_undefined(&pen) {
        let what = if pen.is_null() { "null" } else { "undefined" };
        return Err(format!(
            "TypeError: Cannot read properties of {what} (reading 'unresolvedRef')"
        ));
    }
    Ok(match &pen {
        Value::Object(o) => match o.get("unresolvedRef") {
            Some(Value::String(s)) => Some(s.clone()),
            _ => None,
        },
        _ => None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn reads_only_string_refs() {
        assert_eq!(
            unresolved_ref(json!({"unresolvedRef": "a"})),
            Ok(Some("a".into()))
        );
        assert_eq!(unresolved_ref(json!({"unresolvedRef": 1})), Ok(None));
        assert_eq!(unresolved_ref(json!("x")), Ok(None));
        assert!(unresolved_ref(Value::Null).is_err());
    }
}
