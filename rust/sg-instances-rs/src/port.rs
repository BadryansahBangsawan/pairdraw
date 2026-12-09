//! The Rust port of `packages/scene-graph/src/instances/overrides.ts`.
//!
//! An override state is `{ self: Map, descendants: Map<string, Map> }`; Maps cross as
//! `{"$map": [[key, value], ...]}`. The port models the JavaScript it replaces for any value:
//! property reads on `null`/`undefined` throw, a missing Map method throws, Map keys compare with
//! SameValueZero, and spreading accepts any iterable (Map, array, string).

#![forbid(unsafe_code)]

use serde_json::{Map, Value, json};

use crate::js;

const BINDING_OVERRIDE_PREFIX: &str = "boundVariables/";
const VARIABLE_MODE_OVERRIDE_PREFIX: &str = "variableModes/";
const ASSIGNMENT_OVERRIDE_PREFIX: &str = "componentPropertyAssignments/";

const MARKERS: [&str; 10] = [
    "$undefined",
    "$utf16",
    "$num",
    "$bigint",
    "$date",
    "$bytes",
    "$buffer",
    "$map",
    "$set",
    "$object",
];

fn marker<'a>(v: &'a Value, name: &str) -> Option<&'a Value> {
    match v {
        Value::Object(o) if o.len() == 1 => o.get(name),
        _ => None,
    }
}

fn is_marker(v: &Value) -> bool {
    MARKERS.iter().any(|m| marker(v, m).is_some())
}

fn is_nullish(v: &Value) -> bool {
    v.is_null() || js::is_undefined(v)
}

fn nullish_name(v: &Value) -> &'static str {
    if v.is_null() { "null" } else { "undefined" }
}

fn map_entries(v: &Value) -> Option<&Vec<Value>> {
    marker(v, "$map")?.as_array()
}

fn map_entries_mut(v: &mut Value) -> Option<&mut Vec<Value>> {
    match v {
        Value::Object(o) if o.len() == 1 => o.get_mut("$map")?.as_array_mut(),
        _ => None,
    }
}

/// `v[key]` for a JS value: throws on `null`/`undefined`, `None` for a missing property.
fn prop<'a>(v: &'a Value, key: &str) -> Result<Option<&'a Value>, String> {
    if is_nullish(v) {
        return Err(format!(
            "TypeError: Cannot read properties of {} (reading '{key}')",
            nullish_name(v)
        ));
    }
    match v {
        Value::Object(o) if !is_marker(v) => Ok(o.get(key)),
        _ => Ok(None),
    }
}

fn prop_mut<'a>(v: &'a mut Value, key: &str) -> Option<&'a mut Value> {
    if is_marker(v) {
        return None;
    }
    v.as_object_mut()?.get_mut(key)
}

/// JS `typeof v === 'string'`.
fn is_string(v: &Value) -> bool {
    v.is_string() || marker(v, "$utf16").is_some()
}

/// SameValueZero, the equality Map keys use. Objects compare by identity, so two decoded
/// objects are never the same key.
fn same_value_zero(a: &Value, b: &Value) -> bool {
    if let (Some(x), Some(y)) = (js::as_number(a), js::as_number(b)) {
        return x == y || (x.is_nan() && y.is_nan());
    }
    match (a, b) {
        (Value::String(x), Value::String(y)) => x == y,
        (Value::Bool(x), Value::Bool(y)) => x == y,
        (Value::Null, Value::Null) => true,
        _ => {
            (js::is_undefined(a) && js::is_undefined(b))
                || ["$utf16", "$bigint"]
                    .iter()
                    .any(|m| matches!((marker(a, m), marker(b, m)), (Some(x), Some(y)) if x == y))
        }
    }
}

fn entry_key(entry: &Value) -> &Value {
    entry.get(0).unwrap_or(&Value::Null)
}

/// `map.get(key)` on a Map's entries.
fn map_get(entries: &[Value], key: &Value) -> Value {
    entries
        .iter()
        .find(|e| same_value_zero(entry_key(e), key))
        .and_then(|e| e.get(1).cloned())
        .unwrap_or_else(js::undefined)
}

fn map_has(entries: &[Value], key: &Value) -> bool {
    entries.iter().any(|e| same_value_zero(entry_key(e), key))
}

/// `new Map(pairs)`: a repeated key keeps its first place and takes the last value.
fn map_from(pairs: Vec<(Value, Value)>) -> Value {
    let mut entries: Vec<Value> = Vec::new();
    for (k, v) in pairs {
        match entries
            .iter_mut()
            .find(|e| same_value_zero(entry_key(e), &k))
        {
            Some(e) => e[1] = v,
            None => entries.push(json!([k, v])),
        }
    }
    json!({ "$map": entries })
}

/// The receiver of a Map method call: the Map's entries, or the TypeError JS throws.
fn method_target<'a>(
    v: Option<&'a Value>,
    expr: &str,
    method: &str,
) -> Result<&'a Vec<Value>, String> {
    match v {
        None => Err(format!(
            "TypeError: Cannot read properties of undefined (reading '{method}')"
        )),
        Some(v) if is_nullish(v) => Err(format!(
            "TypeError: Cannot read properties of {} (reading '{method}')",
            nullish_name(v)
        )),
        Some(v) => {
            map_entries(v).ok_or_else(|| format!("TypeError: {expr}.{method} is not a function"))
        }
    }
}

/// The values `[...v]` spreads.
fn spread(v: Option<&Value>, expr: &str) -> Result<Vec<Value>, String> {
    let not_iterable = || format!("TypeError: {expr} is not iterable");
    let Some(v) = v else {
        return Err(not_iterable());
    };
    if let Some(entries) = map_entries(v) {
        return Ok(entries.clone());
    }
    if let Some(units) = js::string_units(v) {
        return Ok(code_points(&units));
    }
    match v {
        Value::Array(items) if !is_marker(v) => Ok(items.clone()),
        Value::String(s) => Ok(s.chars().map(|c| Value::String(c.to_string())).collect()),
        _ => Err(not_iterable()),
    }
}

/// The strings iterating a UTF-16 string yields: code points, lone surrogates alone.
fn code_points(units: &[u16]) -> Vec<Value> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < units.len() {
        let pair = (0xD800..0xDC00).contains(&units[i])
            && units
                .get(i + 1)
                .is_some_and(|u| (0xDC00..0xE000).contains(u));
        let n = if pair { 2 } else { 1 };
        out.push(js::utf16_string(&units[i..i + n]));
        i += n;
    }
    out
}

/// `const [a, b] = item`.
fn destructure_pair(item: &Value) -> Result<(Value, Value), String> {
    let items = spread(Some(item), "object").map_err(|_| {
        "TypeError: object is not iterable (cannot read property Symbol(Symbol.iterator))"
            .to_string()
    })?;
    let mut it = items.into_iter();
    Ok((
        it.next().unwrap_or_else(js::undefined),
        it.next().unwrap_or_else(js::undefined),
    ))
}

fn prefixed(prefix: &str, field: &str) -> String {
    format!("{prefix}{field}")
}

fn unprefixed(prefix: &str, field: &str) -> Option<String> {
    field.strip_prefix(prefix).map(str::to_string)
}

/// Port of `bindingOverrideField` (`packages/scene-graph/src/instances/overrides.ts:16`).
pub fn binding_override_field(field: String) -> Result<String, String> {
    Ok(prefixed(BINDING_OVERRIDE_PREFIX, &field))
}

/// Port of `overriddenBindingField` (`packages/scene-graph/src/instances/overrides.ts:21`).
pub fn overridden_binding_field(field: String) -> Result<Option<String>, String> {
    Ok(unprefixed(BINDING_OVERRIDE_PREFIX, &field))
}

/// Port of `variableModeOverrideField` (`packages/scene-graph/src/instances/overrides.ts:33`).
pub fn variable_mode_override_field(collection_id: String) -> Result<String, String> {
    Ok(prefixed(VARIABLE_MODE_OVERRIDE_PREFIX, &collection_id))
}

/// Port of `overriddenVariableModeCollection` (`packages/scene-graph/src/instances/overrides.ts:38`).
pub fn overridden_variable_mode_collection(field: String) -> Result<Option<String>, String> {
    Ok(unprefixed(VARIABLE_MODE_OVERRIDE_PREFIX, &field))
}

/// Port of `assignmentOverrideField` (`packages/scene-graph/src/instances/overrides.ts:50`).
pub fn assignment_override_field(property_id: String) -> Result<String, String> {
    Ok(prefixed(ASSIGNMENT_OVERRIDE_PREFIX, &property_id))
}

/// Port of `overriddenAssignmentId` (`packages/scene-graph/src/instances/overrides.ts:55`).
pub fn overridden_assignment_id(field: String) -> Result<Option<String>, String> {
    Ok(unprefixed(ASSIGNMENT_OVERRIDE_PREFIX, &field))
}

/// Port of `isLayerReferenceOverride` (`packages/scene-graph/src/instances/overrides.ts:69`).
pub fn is_layer_reference_override(field: String) -> Result<bool, String> {
    Ok(matches!(
        field.as_str(),
        "componentId" | "sourceComponentId" | "replacedLayer"
    ))
}

/// Port of `createInstanceOverrideState` (`packages/scene-graph/src/instances/overrides.ts:75`).
pub fn create_instance_override_state() -> Result<serde_json::Value, String> {
    Ok(json!({ "self": { "$map": [] }, "descendants": { "$map": [] } }))
}

/// `v.size === 0`.
fn size_is_zero(v: Option<&Value>) -> Result<bool, String> {
    let Some(v) = v else {
        return Err("TypeError: Cannot read properties of undefined (reading 'size')".into());
    };
    if let Some(entries) = map_entries(v) {
        return Ok(entries.is_empty());
    }
    Ok(prop(v, "size")?.and_then(js::as_number) == Some(0.0))
}

/// Port of `isEmptyInstanceOverrideState` (`packages/scene-graph/src/instances/overrides.ts:110`).
pub fn is_empty_instance_override_state(state: serde_json::Value) -> Result<bool, String> {
    Ok(size_is_zero(prop(&state, "self")?)? && size_is_zero(prop(&state, "descendants")?)?)
}

fn serialize_override_value(value: Value) -> Value {
    if js::is_undefined(&value) {
        json!({ "defined": false })
    } else {
        json!({ "defined": true, "value": value })
    }
}

fn serialize_entries(v: Option<&Value>, expr: &str) -> Result<Vec<Value>, String> {
    spread(v, expr)?
        .iter()
        .map(|item| {
            let (field, value) = destructure_pair(item)?;
            Ok(json!([field, serialize_override_value(value)]))
        })
        .collect()
}

/// Port of `serializeInstanceOverrideState` (`packages/scene-graph/src/instances/overrides.ts:166`).
pub fn serialize_instance_override_state(
    state: serde_json::Value,
) -> Result<serde_json::Value, String> {
    let self_entries = serialize_entries(prop(&state, "self")?, "state.self")?;
    let descendants = spread(prop(&state, "descendants")?, "state.descendants")?
        .iter()
        .map(|item| {
            let (node_id, fields) = destructure_pair(item)?;
            Ok(json!([
                node_id,
                serialize_entries(Some(&fields), "fields")?
            ]))
        })
        .collect::<Result<Vec<_>, String>>()?;
    Ok(json!({ "self": self_entries, "descendants": descendants }))
}

/// JS truthiness.
fn truthy(v: &Value) -> bool {
    if let Some(n) = js::as_number(v) {
        return n != 0.0 && !n.is_nan();
    }
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::String(s) => !s.is_empty(),
        _ => {
            if js::is_undefined(v) {
                return false;
            }
            !matches!(marker(v, "$utf16").and_then(Value::as_array), Some(u) if u.is_empty())
        }
    }
}

/// `typeof v === 'object' && !Array.isArray(v)` for a truthy value, with its own keys when it
/// is a plain object (a Map, Set, Date or byte array has none of the keys read here).
fn plain_object(v: &Value) -> Option<Option<&Map<String, Value>>> {
    if !truthy(v) || js::as_number(v).is_some() || is_string(v) || marker(v, "$bigint").is_some() {
        return None;
    }
    match v {
        Value::Array(_) => None,
        Value::Object(_) if is_marker(v) => Some(None),
        Value::Object(o) => Some(Some(o)),
        _ => None,
    }
}

fn deserialize_override_value(value: &Value) -> Option<Value> {
    let fields = plain_object(value)??;
    match fields.get("defined")? {
        Value::Bool(true) => fields.get("value").cloned(),
        Value::Bool(false) => Some(js::undefined()),
        _ => None,
    }
}

/// The `[string, value]` pairs of an array, as `entry.length !== 2 || typeof entry[0] !== 'string'` filters.
fn string_pairs(value: &Value) -> Vec<(&Value, &Value)> {
    let Value::Array(entries) = value else {
        return Vec::new();
    };
    entries
        .iter()
        .filter_map(|entry| match entry {
            Value::Array(pair) if pair.len() == 2 && is_string(&pair[0]) => {
                Some((&pair[0], &pair[1]))
            }
            _ => None,
        })
        .collect()
}

fn deserialize_entries(value: Option<&Value>) -> Value {
    let pairs = value.map(string_pairs).unwrap_or_default();
    map_from(
        pairs
            .into_iter()
            .filter_map(|(k, v)| deserialize_override_value(v).map(|v| (k.clone(), v)))
            .collect(),
    )
}

/// Port of `deserializeInstanceOverrideState` (`packages/scene-graph/src/instances/overrides.ts:178`).
pub fn deserialize_instance_override_state(
    state: serde_json::Value,
) -> Result<serde_json::Value, String> {
    let Some(fields) = plain_object(&state) else {
        return create_instance_override_state();
    };
    let fields = fields.cloned().unwrap_or_default();
    let self_map = match fields.get("self") {
        Some(v) => deserialize_entries(Some(v)),
        None => json!({ "$map": [] }),
    };
    let pairs = fields
        .get("descendants")
        .map(string_pairs)
        .unwrap_or_default();
    let descendants = map_from(
        pairs
            .into_iter()
            .map(|(k, v)| (k.clone(), deserialize_entries(Some(v))))
            .collect(),
    );
    Ok(json!({ "self": self_map, "descendants": descendants }))
}

/// `new Map([...entries].map(([k, v]) => [k, structuredClone(v)]))`.
fn clone_map(
    v: Option<&Value>,
    expr: &str,
    value: impl Fn(Value) -> Result<Value, String>,
) -> Result<Value, String> {
    let pairs = spread(v, expr)?
        .iter()
        .map(|item| {
            let (k, v) = destructure_pair(item)?;
            Ok((k, value(v)?))
        })
        .collect::<Result<Vec<_>, String>>()?;
    Ok(map_from(pairs))
}

/// Port of `cloneInstanceOverrideState` (`packages/scene-graph/src/instances/overrides.ts:194`).
pub fn clone_instance_override_state(
    state: serde_json::Value,
) -> Result<serde_json::Value, String> {
    let self_map = clone_map(prop(&state, "self")?, "state.self", Ok)?;
    let descendants = clone_map(
        prop(&state, "descendants")?,
        "state.descendants",
        |fields| clone_map(Some(&fields), "fields", Ok),
    )?;
    Ok(json!({ "self": self_map, "descendants": descendants }))
}

/// `state.descendants.get(nodeId)`.
fn descendant_fields(state: &Value, node_id: &Value) -> Result<Value, String> {
    let entries = method_target(prop(state, "descendants")?, "state.descendants", "get")?;
    Ok(map_get(entries, node_id))
}

fn get_override(
    state: &Value,
    instance_id: &str,
    node_id: &Value,
    field: &str,
) -> Result<Value, String> {
    let key = Value::String(field.to_string());
    if node_id.as_str() == Some(instance_id) {
        let entries = method_target(prop(state, "self")?, "state.self", "get")?;
        return Ok(map_get(entries, &key));
    }
    let fields = descendant_fields(state, node_id)?;
    if is_nullish(&fields) {
        return Ok(js::undefined());
    }
    let entries = method_target(Some(&fields), "state.descendants.get(...)", "get")?;
    Ok(map_get(entries, &key))
}

/// Port of `getInstanceOverride` (`packages/scene-graph/src/instances/overrides.ts:251`).
pub fn get_instance_override(
    state: serde_json::Value,
    instance_id: String,
    node_id: String,
    field: String,
) -> Result<serde_json::Value, String> {
    get_override(&state, &instance_id, &Value::String(node_id), &field)
}

/// Port of `copiedComponentLayerId` (`packages/scene-graph/src/instances/overrides.ts:264`).
pub fn copied_component_layer_id(
    state: serde_json::Value,
    instance_id: String,
    node: serde_json::Value,
) -> Result<serde_json::Value, String> {
    let node_id = prop(&node, "id")?.cloned().unwrap_or_else(js::undefined);
    let recorded = get_override(&state, &instance_id, &node_id, "sourceComponentId")?;
    if is_string(&recorded) {
        return Ok(recorded);
    }
    Ok(match prop(&node, "componentId")? {
        Some(v) if !is_nullish(v) => v.clone(),
        _ => js::undefined(),
    })
}

/// `nodeId === instanceId ? state.self : state.descendants.get(nodeId)`.
fn override_fields(state: &Value, instance_id: &str, node_id: &str) -> Result<Value, String> {
    if node_id == instance_id {
        return Ok(prop(state, "self")?.cloned().unwrap_or_else(js::undefined));
    }
    descendant_fields(state, &Value::String(node_id.to_string()))
}

/// Port of `hasInstanceOverride` (`packages/scene-graph/src/instances/overrides.ts:273`).
pub fn has_instance_override(
    state: serde_json::Value,
    instance_id: String,
    node_id: String,
    field: String,
) -> Result<bool, String> {
    let fields = override_fields(&state, &instance_id, &node_id)?;
    if is_nullish(&fields) {
        return Ok(false);
    }
    let entries = method_target(Some(&fields), "fields", "has")?;
    Ok(map_has(entries, &Value::String(field)))
}

/// Port of `deleteInstanceOverride` (`packages/scene-graph/src/instances/overrides.ts:299`).
pub fn delete_instance_override(
    state: &mut serde_json::Value,
    instance_id: String,
    node_id: String,
    field: String,
) -> Result<serde_json::Value, String> {
    delete_override(state, &instance_id, &node_id, field).map(Value::Bool)
}

fn delete_override(
    state: &mut Value,
    instance_id: &str,
    node_id: &str,
    field: String,
) -> Result<bool, String> {
    let fields = override_fields(state, instance_id, node_id)?;
    if is_nullish(&fields) {
        return Ok(false);
    }
    method_target(Some(&fields), "fields", "delete")?;
    let key = Value::String(field);
    let node_key = Value::String(node_id.to_string());
    let fields_mut = if node_id == instance_id {
        prop_mut(state, "self").and_then(map_entries_mut)
    } else {
        prop_mut(state, "descendants")
            .and_then(map_entries_mut)
            .and_then(|entries| {
                entries
                    .iter_mut()
                    .find(|e| same_value_zero(entry_key(e), &node_key))
            })
            .and_then(|entry| entry.get_mut(1))
            .and_then(map_entries_mut)
    };
    let Some(entries) = fields_mut else {
        return Ok(false);
    };
    let Some(at) = entries
        .iter()
        .position(|e| same_value_zero(entry_key(e), &key))
    else {
        return Ok(false);
    };
    entries.remove(at);
    if node_id != instance_id
        && entries.is_empty()
        && let Some(descendants) = prop_mut(state, "descendants").and_then(map_entries_mut)
        && let Some(at) = descendants
            .iter()
            .position(|e| same_value_zero(entry_key(e), &node_key))
    {
        descendants.remove(at);
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deletes_and_drops_empty_descendants() {
        let mut state = json!({"self": {"$map": []}, "descendants": {"$map": [["c", {"$map": [["t", true]]}]]}});
        assert_eq!(
            delete_instance_override(&mut state, "i".into(), "c".into(), "t".into()),
            Ok(Value::Bool(true))
        );
        assert_eq!(
            state,
            json!({"self": {"$map": []}, "descendants": {"$map": []}})
        );
    }

    #[test]
    fn deserializes() {
        let out = deserialize_instance_override_state(
            json!({"self": [["a", {"defined": false}], ["b", {"defined": true}]]}),
        );
        assert_eq!(
            out,
            Ok(
                json!({"self": {"$map": [["a", {"$undefined": true}]]}, "descendants": {"$map": []}})
            )
        );
        assert!(get_instance_override(Value::Null, "a".into(), "b".into(), "f".into()).is_err());
        assert_eq!(
            overridden_binding_field("boundVariables/x".into()),
            Ok(Some("x".into()))
        );
    }
}
