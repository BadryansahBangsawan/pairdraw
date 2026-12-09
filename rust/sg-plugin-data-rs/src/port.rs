//! The Rust port of `packages/scene-graph/src/plugin-data/`: the entry filters that take plain
//! values. Arguments are JS values, so a wrong shape throws where JavaScript throws.

#![forbid(unsafe_code)]

use serde_json::Value;

use crate::js;

/// The plugin id Pairdraw keeps its own state under.
const PAIRDRAW_PLUGIN_ID: &str = "pairdraw";
/// The plugin id documents saved before the rename used.
const LEGACY_PLUGIN_ID: &str = "open-pencil";

fn is_nullish(v: &Value) -> bool {
    v.is_null() || js::is_undefined(v)
}

fn nullish_error(v: &Value, key: &str) -> String {
    let what = if v.is_null() { "null" } else { "undefined" };
    format!("TypeError: Cannot read properties of {what} (reading '{key}')")
}

/// `v[key]`: throws on `null`/`undefined`, `undefined` for a missing property.
fn prop(v: &Value, key: &str) -> Result<Value, String> {
    if is_nullish(v) {
        return Err(nullish_error(v, key));
    }
    let own = match v {
        Value::Object(o) if js::as_number(v).is_none() && js::string_units(v).is_none() => {
            o.get(key)
        }
        _ => None,
    };
    Ok(own.cloned().unwrap_or_else(js::undefined))
}

/// JS `a === b` for values that crossed as JSON; objects are never the same reference.
fn strict_equals(a: &Value, b: &Value) -> bool {
    if let (Some(x), Some(y)) = (js::as_number(a), js::as_number(b)) {
        return x == y;
    }
    if let (Some(x), Some(y)) = (js::string_units(a), js::string_units(b)) {
        return x == y;
    }
    match (a, b) {
        (Value::Bool(x), Value::Bool(y)) => x == y,
        (Value::Null, Value::Null) => true,
        _ => js::is_undefined(a) && js::is_undefined(b),
    }
}

fn is_entry(entry: &Value, field: &Value) -> Result<bool, String> {
    let plugin_id = prop(entry, "pluginId")?;
    let ours = matches!(
        plugin_id.as_str(),
        Some(PAIRDRAW_PLUGIN_ID | LEGACY_PLUGIN_ID)
    );
    if !ours {
        return Ok(false);
    }
    let key = prop(entry, "key")?;
    Ok(strict_equals(&key, &prop(field, "key")?))
}

/// The items of `v` for a call of the array method `method`, or the TypeError JS throws.
fn array<'a>(v: &'a Value, expr: &str, method: &str) -> Result<&'a Vec<Value>, String> {
    if is_nullish(v) {
        return Err(nullish_error(v, method));
    }
    v.as_array()
        .ok_or_else(|| format!("TypeError: {expr}.{method} is not a function"))
}

fn some_entry(entries: &[Value], field: &Value) -> Result<bool, String> {
    for entry in entries {
        if is_entry(entry, field)? {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Port of `isPluginDataEntry` (`packages/scene-graph/src/plugin-data/field.ts:76`).
pub fn is_plugin_data_entry(
    entry: serde_json::Value,
    field: serde_json::Value,
) -> Result<bool, String> {
    is_entry(&entry, &field)
}

/// Port of `hasPluginData` (`packages/scene-graph/src/plugin-data/field.ts:83`).
pub fn has_plugin_data(
    entries: serde_json::Value,
    field: serde_json::Value,
) -> Result<bool, String> {
    if is_nullish(&entries) {
        return Ok(false);
    }
    let entries = entries
        .as_array()
        .ok_or("TypeError: entries?.some is not a function")?;
    some_entry(entries, &field)
}

/// Port of `withoutPluginData` (`packages/scene-graph/src/plugin-data/field.ts:114`).
pub fn without_plugin_data(
    entries: serde_json::Value,
    fields: serde_json::Value,
) -> Result<Vec<serde_json::Value>, String> {
    let mut kept = Vec::new();
    for entry in array(&entries, "entries", "filter")? {
        let mut matched = false;
        for field in array(&fields, "fields", "some")? {
            if is_entry(entry, field)? {
                matched = true;
                break;
            }
        }
        if !matched {
            kept.push(entry.clone());
        }
    }
    Ok(kept)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn filters_entries() {
        let ours = json!({"pluginId": "open-pencil", "key": "k", "value": "v"});
        let theirs = json!({"pluginId": "other", "key": "k", "value": "v"});
        let field = json!({"key": "k", "role": "content"});
        assert_eq!(is_plugin_data_entry(ours.clone(), field.clone()), Ok(true));
        assert_eq!(
            has_plugin_data(json!([theirs.clone()]), field.clone()),
            Ok(false)
        );
        assert_eq!(
            without_plugin_data(json!([ours, theirs.clone()]), json!([field])),
            Ok(vec![theirs])
        );
        assert!(has_plugin_data(json!("x"), Value::Null).is_err());
    }
}
