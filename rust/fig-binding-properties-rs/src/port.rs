//! The Rust port of `packages/fig/src/instance-overrides/bindings/properties.ts`.

#![forbid(unsafe_code)]

mod jsv;

use serde_json::{Map, Value, json};

use crate::js;
use jsv::{Res, defined, prop, strict_equals, truthy};

/// `[...v]` and `for (const x of v)`.
fn iterate(v: Option<&Value>, name: &str) -> Res<Vec<Value>> {
    let not_iterable = || Err(format!("TypeError: {name} is not iterable"));
    match v {
        Some(Value::Array(items)) => Ok(items.clone()),
        Some(Value::String(s)) => Ok(s
            .encode_utf16()
            .collect::<Vec<_>>()
            .chunk_by(|a, b| (0xd800..0xdc00).contains(a) && (0xdc00..0xe000).contains(b))
            .map(js::utf16_string)
            .collect()),
        Some(Value::Object(o)) => match jsv::marker(o) {
            Some(("$set" | "$map", items)) => Ok(items.as_array().cloned().unwrap_or_default()),
            Some(("$bytes" | "$buffer", _)) => Ok(jsv::bytes(v.unwrap_or(&Value::Null))
                .unwrap_or_default()
                .into_iter()
                .map(|b| js::number(f64::from(b)))
                .collect()),
            _ => not_iterable(),
        },
        _ => not_iterable(),
    }
}

/// `a?.key`.
fn optional(v: Option<&Value>, key: &str) -> Res<Option<Value>> {
    match v {
        None | Some(Value::Null) => Ok(None),
        v => prop(v, key),
    }
}

/// `sameGuid` (`packages/fig/src/instance-overrides/source-index.ts`).
fn same_guid(left: Option<&Value>, right: Option<&Value>) -> Res<bool> {
    let session = optional(left, "sessionID")?;
    if !strict_equals(session.as_ref(), prop(right, "sessionID")?.as_ref()) {
        return Ok(false);
    }
    Ok(strict_equals(
        prop(left, "localID")?.as_ref(),
        prop(right, "localID")?.as_ref(),
    ))
}

fn assignment_value(assignment: Option<&Value>) -> Res<Option<Value>> {
    let value = prop(assignment, "value")?;
    if truthy(value.as_ref()) {
        for key in ["boolValue", "textValue", "guidValue", "textDataValue"] {
            if prop(value.as_ref(), key)?.is_some() {
                return Ok(value);
            }
        }
    }
    let variable = optional(prop(assignment, "varValue")?.as_ref(), "value")?;
    let variable = variable.as_ref();
    let symbol = optional(optional(variable, "symbolIdValue")?.as_ref(), "guid")?;
    if truthy(symbol.as_ref()) {
        return Ok(Some(json!({ "guidValue": symbol })));
    }
    for key in ["boolValue", "textValue", "textDataValue"] {
        if let Some(v) = optional(variable, key)? {
            return Ok(Some(json!({ key: v })));
        }
    }
    let slot = optional(variable, "slotContentIdValue")?;
    if truthy(slot.as_ref()) {
        return Ok(Some(json!({ "slotContentIdValue": slot })));
    }
    Ok(None)
}

/// Port of `instanceBindings` (`packages/fig/src/instance-overrides/bindings/properties.ts:43`).
pub fn instance_bindings(
    defaults: serde_json::Value,
    assignments: serde_json::Value,
    rank: serde_json::Value,
) -> Result<Vec<serde_json::Value>, String> {
    let mut result = iterate(defined(&defaults), "defaults")?;
    for assignment in iterate(defined(&assignments), "assignments")? {
        let assignment = defined(&assignment);
        let value = assignment_value(assignment)?;
        let id = prop(assignment, "defID")?;
        let (Some(id), Some(value)) = (id.filter(|id| truthy(Some(id))), value) else {
            continue;
        };
        if !truthy(Some(&value)) {
            continue;
        }
        let mut binding = Map::new();
        binding.insert("id".into(), id.clone());
        binding.insert("value".into(), value);
        binding.insert("origin".into(), json!("assignment"));
        if let Some(rank) = defined(&rank) {
            binding.insert("rank".into(), rank.clone());
        }
        let mut index = None;
        for (i, entry) in result.iter().enumerate() {
            if same_guid(prop(defined(entry), "id")?.as_ref(), Some(&id))? {
                index = Some(i);
                break;
            }
        }
        let Some(index) = index else {
            result.push(Value::Object(binding));
            continue;
        };
        let previous = &result[index];
        let mut superseded = match prop(Some(previous), "superseded")? {
            None | Some(Value::Null) => Vec::new(),
            s => iterate(s.as_ref(), "(previous.superseded ?? [])")?,
        };
        superseded.push(prop(Some(previous), "value")?.unwrap_or_else(js::undefined));
        binding.insert("superseded".into(), Value::Array(superseded));
        result[index] = Value::Object(binding);
    }
    Ok(result)
}

/// Port of `componentBindings` (`packages/fig/src/instance-overrides/bindings/properties.ts:71`).
pub fn component_bindings(source: serde_json::Value) -> Result<Vec<serde_json::Value>, String> {
    let definitions = match prop(defined(&source), "componentPropDefs")? {
        None | Some(Value::Null) => return Ok(Vec::new()),
        Some(Value::Array(items)) => items,
        Some(_) => {
            return Err("TypeError: (definitions ?? []).flatMap is not a function".into());
        }
    };
    let mut out = Vec::new();
    for definition in &definitions {
        let definition = defined(definition);
        let id = prop(definition, "id")?;
        if !truthy(id.as_ref()) {
            continue;
        }
        let initial = prop(definition, "initialValue")?;
        if truthy(initial.as_ref()) {
            out.push(json!({ "id": id, "value": initial, "origin": "default" }));
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn assignments_supersede_defaults() {
        let id = json!({ "sessionID": 0, "localID": 1 });
        let defaults = json!([{ "id": id, "value": { "boolValue": true }, "origin": "default" }]);
        let assignments = json!([{ "defID": id, "value": { "boolValue": false } }]);
        let out = instance_bindings(defaults, assignments, json!(2)).unwrap_or_default();
        assert_eq!(out.len(), 1);
        assert_eq!(out[0]["origin"], "assignment");
        assert_eq!(out[0]["rank"], 2);
        assert_eq!(out[0]["superseded"], json!([{ "boolValue": true }]));
    }

    #[test]
    fn component_defaults_need_an_id_and_value() {
        let source = json!({ "componentPropDefs": [
            { "id": { "sessionID": 0, "localID": 1 }, "initialValue": { "boolValue": true } },
            { "id": { "sessionID": 0, "localID": 2 } }
        ] });
        let out = component_bindings(source).unwrap_or_default();
        assert_eq!(out.len(), 1);
        assert_eq!(out[0]["origin"], "default");
        assert!(component_bindings(json!(null)).is_err());
    }
}
