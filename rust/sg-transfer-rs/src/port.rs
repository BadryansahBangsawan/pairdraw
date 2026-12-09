//! The Rust port of `packages/scene-graph/src/transfer/`.
//!
//! `ids` is a JS `Map`, which crosses as `{"$map": [[key, value], ...]}`.

#![forbid(unsafe_code)]

use serde_json::Value;

use crate::js;

/// JS truthiness of a value that crossed as JSON.
fn truthy(v: &Value) -> bool {
    if let Some(n) = js::as_number(v) {
        return n != 0.0 && !n.is_nan();
    }
    if let Some(units) = js::string_units(v) {
        return !units.is_empty();
    }
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::String(s) => !s.is_empty(),
        _ => !js::is_undefined(v),
    }
}

/// The entries of a `{"$map": [...]}` value.
fn map_entries(v: &Value) -> Option<&Vec<Value>> {
    match v {
        Value::Object(o) if o.len() == 1 => o.get("$map")?.as_array(),
        _ => None,
    }
}

/// Port of `requireTransferReference` (`packages/scene-graph/src/transfer/references.ts:1`).
pub fn require_transfer_reference(
    ids: serde_json::Value,
    id: String,
    kind: String,
) -> Result<serde_json::Value, String> {
    if ids.is_null() || js::is_undefined(&ids) {
        let what = if ids.is_null() { "null" } else { "undefined" };
        return Err(format!(
            "TypeError: Cannot read properties of {what} (reading 'get')"
        ));
    }
    let entries = map_entries(&ids).ok_or("TypeError: ids.get is not a function")?;
    let value = entries
        .iter()
        .find(|entry| entry.get(0).and_then(Value::as_str) == Some(id.as_str()))
        .and_then(|entry| entry.get(1).cloned())
        .unwrap_or_else(js::undefined);
    if !truthy(&value) {
        return Err(format!("Missing {kind} transfer mapping: {id}"));
    }
    Ok(value)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn looks_up_ids() {
        let ids = json!({"$map": [["a", "b"], ["c", ""]]});
        assert_eq!(
            require_transfer_reference(ids.clone(), "a".into(), "node".into()),
            Ok(json!("b"))
        );
        assert_eq!(
            require_transfer_reference(ids, "c".into(), "node".into()),
            Err("Missing node transfer mapping: c".into())
        );
        assert!(require_transfer_reference(Value::Null, "a".into(), "node".into()).is_err());
    }
}
