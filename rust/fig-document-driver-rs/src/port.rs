//! The Rust port of `document.ts`: the document-layer exports whose TS form keeps readers,
//! maps and callbacks, driven as records in, records out.

#![forbid(unsafe_code)]

use fig_document::bindings::Normalizer;
use fig_document::reader::inherit_from_ancestors;
use serde_json::Value;

/// `resolveDocumentBindingReferences(changes, report)` with the report collected.
pub fn resolve_document_binding_references(changes: Value) -> Result<Value, String> {
    let items = match changes {
        Value::Array(items) => items,
        Value::String(_) => return Err("TypeError: changes.map is not a function".to_owned()),
        _ => return Err("TypeError: resources is not iterable".to_owned()),
    };
    let normalizer = Normalizer::new(&items).map_err(|error| error.text())?;
    let mut resolved = Vec::with_capacity(items.len());
    let mut diagnostics = Vec::new();
    for item in &items {
        if !matches!(item, Value::Object(_)) {
            return Err("TypeError: Reflect.deleteProperty called on non-object".to_owned());
        }
        let mut record = item.clone();
        normalizer
            .normalize(&mut record, Some(&mut diagnostics))
            .map_err(|error| error.text())?;
        resolved.push(record);
    }
    Ok(serde_json::json!({
        "changes": resolved,
        "diagnostics": diagnostics
            .iter()
            .map(fig_document::bindings::Diagnostic::to_json)
            .collect::<Vec<_>>(),
    }))
}

fn parent_id_of(record: &Value) -> Option<String> {
    record
        .get("parentIndex")
        .and_then(|parent| parent.get("guid"))
        .and_then(|guid| guid.get("localID").map(|_| guid))
        .map(guid_string)
        .filter(|id| id != "0:0")
}

fn guid_string(guid: &Value) -> String {
    let session = guid
        .get("sessionID")
        .and_then(Value::as_f64)
        .unwrap_or_default() as u64;
    let local = guid
        .get("localID")
        .and_then(Value::as_f64)
        .unwrap_or_default() as u64;
    format!("{session}:{local}")
}

/// Bun's iterable error for a value that is not iterable.
fn not_iterable(value: &Value) -> String {
    let described = match value {
        Value::Null => "null".to_owned(),
        Value::Bool(flag) => format!("boolean {flag}"),
        Value::Number(number) => format!(
            "number {}",
            js_number_text(number.as_f64().unwrap_or(f64::NAN))
        ),
        Value::Object(map) if map.contains_key("$undefined") => "undefined".to_owned(),
        _ => "object".to_owned(),
    };
    format!("TypeError: {described} is not iterable (cannot read property Symbol(Symbol.iterator))")
}

/// `String(number)` for the number in an error message.
fn js_number_text(number: f64) -> String {
    js_json::number_to_string(number)
}

/// `String(value)` in an iterator error.
fn meta_stringify(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        Value::Null => "null".to_owned(),
        Value::Bool(flag) => flag.to_string(),
        Value::Number(number) => js_number_text(number.as_f64().unwrap_or(f64::NAN)),
        Value::Array(items) => items
            .iter()
            .map(meta_stringify)
            .collect::<Vec<_>>()
            .join(","),
        Value::Object(_) => "[object Object]".to_owned(),
    }
}

struct Index {
    entries: Vec<(String, Value)>,
}

impl Index {
    /// `new Map(index)` over the entries the driver receives.
    fn new(value: &Value) -> Result<Index, String> {
        let items = match value {
            Value::Null => Vec::new(),
            Value::Object(map) if map.contains_key("$undefined") => Vec::new(),
            Value::Array(items) => items.clone(),
            Value::String(text) => {
                let first = text.chars().next().unwrap_or('\0');
                return Err(format!(
                    "TypeError: Iterator value {first} is not an entry object"
                ));
            }
            Value::Object(map) => match map.get("$map").and_then(Value::as_array) {
                Some(items) => items.clone(),
                None => return Err(not_iterable(value)),
            },
            _ => return Err(not_iterable(value)),
        };
        let mut entries = Vec::new();
        for item in &items {
            let Value::Array(pair) = item else {
                return Err(format!(
                    "TypeError: Iterator value {} is not an entry object",
                    meta_stringify(item)
                ));
            };
            let mut pair = pair.iter();
            let key = pair.next().and_then(Value::as_str).unwrap_or_default();
            let node = pair.next().cloned().unwrap_or(Value::Null);
            entries.push((key.to_owned(), node));
        }
        Ok(Index { entries })
    }

    fn get(&self, key: &str) -> Option<&Value> {
        self.entries
            .iter()
            .find(|(candidate, _)| candidate == key)
            .map(|(_, node)| node)
    }
}

fn node_id(node: &Value) -> String {
    node.get("guid").map(guid_string).unwrap_or_default()
}

/// `inheritComponentPropertyDefinitions(changes, index)`, resolved in place.
pub fn inherit_component_property_definitions(
    changes: Value,
    index: Value,
) -> Result<Value, String> {
    let index = Index::new(&index)?;
    let mut items = match changes {
        Value::Array(items) => items,
        Value::String(_) => return Ok(changes),
        _ => return Err("TypeError: changes is not iterable".to_owned()),
    };
    let mut pending: Vec<String> = Vec::new();
    let mut complete: Vec<String> = Vec::new();
    for position in 0..items.len() {
        inherit_one(&mut items, position, &index, &mut pending, &mut complete)?;
    }
    Ok(Value::Array(items))
}

fn inherit_one(
    items: &mut [Value],
    position: usize,
    index: &Index,
    pending: &mut Vec<String>,
    complete: &mut Vec<String>,
) -> Result<(), String> {
    let id = node_id(&items[position]);
    if complete.contains(&id) {
        return Ok(());
    }
    if pending.contains(&id) {
        return Err("Cyclic component-property ancestry".to_owned());
    }
    pending.push(id.clone());
    let mut ancestors = Vec::new();
    let mut visited = vec![id.clone()];
    let mut parent_id = parent_id_of(&items[position]);
    while let Some(current) = parent_id {
        if visited.contains(&current) {
            return Err("Cyclic component-property ancestry".to_owned());
        }
        visited.push(current.clone());
        if let Some(parent) = index.get(&current) {
            ancestors.push(std::sync::Arc::new(parent.clone()));
        }
        parent_id = index.get(&current).and_then(parent_id_of);
    }
    inherit_from_ancestors(&mut items[position], &ancestors).map_err(|error| {
        let text = error.text();
        text.strip_prefix("Error: ")
            .map(str::to_owned)
            .unwrap_or(text)
    })?;
    pending.retain(|candidate| candidate != &id);
    complete.push(id);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inherits_definitions_from_ancestors_in_order() {
        let parent = serde_json::json!({
            "guid": { "sessionID": 0, "localID": 1 },
            "type": "FRAME",
            "componentPropDefs": [{
                "id": { "sessionID": 0, "localID": 7 },
                "name": "Size"
            }]
        });
        let child = serde_json::json!({
            "guid": { "sessionID": 0, "localID": 2 },
            "parentIndex": { "guid": { "sessionID": 0, "localID": 1 }, "position": "!" },
            "type": "FRAME",
            "componentPropDefs": [{
                "id": { "sessionID": 0, "localID": 9 },
                "parentPropDefId": { "sessionID": 0, "localID": 7 }
            }]
        });
        let index = serde_json::json!([["0:1", parent], ["0:2", child]]);
        let changes = serde_json::json!([child]);
        let out = inherit_component_property_definitions(changes, index).unwrap();
        assert_eq!(out[0]["componentPropDefs"][0]["name"], "Size");
        assert!(out[0]["componentPropDefs"][0]["parentPropDefId"].is_object());
    }

    #[test]
    fn cycles_are_refused() {
        let index = serde_json::json!([
            ["0:1", {
                "guid": { "sessionID": 0, "localID": 1 },
                "parentIndex": { "guid": { "sessionID": 0, "localID": 2 }, "position": "!" }
            }],
            ["0:2", {
                "guid": { "sessionID": 0, "localID": 2 },
                "parentIndex": { "guid": { "sessionID": 0, "localID": 1 }, "position": "!" }
            }]
        ]);
        let changes = serde_json::json!([{
            "guid": { "sessionID": 0, "localID": 1 },
            "parentIndex": { "guid": { "sessionID": 0, "localID": 2 }, "position": "!" }
        }]);
        assert!(inherit_component_property_definitions(changes, index).is_err());
    }

    #[test]
    fn normalizes_references_and_reports_missing_targets() {
        let out = resolve_document_binding_references(serde_json::json!([{
            "guid": { "sessionID": 0, "localID": 1 },
            "type": "FRAME"
        }]))
        .unwrap();
        assert_eq!(out["changes"][0]["type"], "FRAME");
        assert!(out["diagnostics"].is_array());
    }
}
