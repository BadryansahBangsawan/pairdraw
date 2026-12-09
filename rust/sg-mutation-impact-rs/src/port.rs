//! The Rust port of `packages/scene-graph/src/mutation-impact.ts`.

#![forbid(unsafe_code)]

use serde_json::{Value, json};

use crate::js;

/// The fields of a `SceneMutationImpact`, each a `Set<string>`.
const IMPACT_FIELDS: [&str; 5] = [
    "changedNodeIds",
    "previousParentIds",
    "currentParentIds",
    "createdNodeIds",
    "deletedNodeIds",
];

/// The fields `mutationLayoutScopeIds` spreads, in order.
const SCOPE_FIELDS: [&str; 3] = ["changedNodeIds", "previousParentIds", "currentParentIds"];

/// Port of `createSceneMutationImpact` (`packages/scene-graph/src/mutation-impact.ts:13`).
pub fn create_scene_mutation_impact() -> Result<serde_json::Value, String> {
    let fields = IMPACT_FIELDS
        .iter()
        .map(|name| ((*name).to_string(), json!({ "$set": [] })))
        .collect();
    Ok(Value::Object(fields))
}

/// A marker's single payload, such as the items of `{"$set": [...]}`.
fn marker<'a>(value: &'a Value, name: &str) -> Option<&'a Value> {
    value.as_object().filter(|o| o.len() == 1)?.get(name)
}

/// What JS spread (`[...value]`) yields for a value that crossed as JSON, or `None` when the
/// value is not iterable.
fn spread(value: &Value) -> Option<Vec<Value>> {
    if let Some(items) = marker(value, "$set").and_then(Value::as_array) {
        // A Set holds -0 as +0.
        return Some(
            items
                .iter()
                .map(|item| match js::as_number(item) {
                    Some(0.0) => json!(0),
                    _ => item.clone(),
                })
                .collect(),
        );
    }
    if let Some(entries) = marker(value, "$map").and_then(Value::as_array) {
        return Some(entries.clone());
    }
    if let Some(bytes) = marker(value, "$bytes").and_then(Value::as_array) {
        return Some(bytes.clone());
    }
    if let Some(units) = js::string_units(value) {
        return Some(code_points(&units));
    }
    match value {
        Value::Array(items) => Some(items.clone()),
        _ => None,
    }
}

/// A string's iteration: one string per code point, a lone surrogate on its own.
fn code_points(units: &[u16]) -> Vec<Value> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < units.len() {
        let pair = (0xD800..0xDC00).contains(&units[i])
            && units
                .get(i + 1)
                .is_some_and(|u| (0xDC00..0xE000).contains(u));
        let len = if pair { 2 } else { 1 };
        out.push(js::utf16_string(&units[i..i + len]));
        i += len;
    }
    out
}

/// JS SameValueZero for values that crossed as JSON: objects and arrays are distinct references.
fn same_value_zero(a: &Value, b: &Value) -> bool {
    if let (Some(x), Some(y)) = (js::as_number(a), js::as_number(b)) {
        return x == y || (x.is_nan() && y.is_nan());
    }
    if let (Some(x), Some(y)) = (js::string_units(a), js::string_units(b)) {
        return x == y;
    }
    match (a, b) {
        (Value::Null, Value::Null) => true,
        (Value::Bool(x), Value::Bool(y)) => x == y,
        _ => js::is_undefined(a) && js::is_undefined(b),
    }
}

/// Port of `mutationLayoutScopeIds` (`packages/scene-graph/src/mutation-impact.ts:83`).
pub fn mutation_layout_scope_ids(
    impact: serde_json::Value,
) -> Result<Vec<serde_json::Value>, String> {
    if impact.is_null() || js::is_undefined(&impact) {
        let what = if impact.is_null() {
            "null"
        } else {
            "undefined"
        };
        return Err(format!(
            "TypeError: Cannot read properties of {what} (reading 'changedNodeIds')"
        ));
    }
    let plain = impact
        .as_object()
        .filter(|_| js::as_number(&impact).is_none() && js::string_units(&impact).is_none());
    let mut out: Vec<Value> = Vec::new();
    for field in SCOPE_FIELDS {
        let value = plain.and_then(|o| o.get(field));
        let items = value
            .and_then(spread)
            .ok_or_else(|| format!("TypeError: impact.{field} is not iterable"))?;
        for item in items {
            if !out.iter().any(|seen| same_value_zero(seen, &item)) {
                out.push(item);
            }
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spreads_and_dedupes() {
        let impact = json!({
            "changedNodeIds": {"$set": ["a", "b"]},
            "previousParentIds": "ba",
            "currentParentIds": ["c", "a"]
        });
        assert_eq!(
            mutation_layout_scope_ids(impact),
            Ok(vec![json!("a"), json!("b"), json!("c")])
        );
        assert!(mutation_layout_scope_ids(json!({})).is_err());
        assert!(create_scene_mutation_impact().is_ok());
    }
}
