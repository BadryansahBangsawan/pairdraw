//! The Rust port of `packages/fig/src/node-change/export/override-claims.ts`.

#![forbid(unsafe_code)]

mod jsv;

use std::collections::HashMap;

use serde_json::{Map, Value, json};

use crate::js;
use jsv::{Res, defined, prop, strict_equals, to_js_string, truthy};

/// `a?.key`.
fn optional(v: Option<&Value>, key: &str) -> Res<Option<Value>> {
    match v {
        None | Some(Value::Null) => Ok(None),
        v => prop(v, key),
    }
}

/// `for (const x of v)` and `[...v]`.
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

/// How V8 names the list `[...(map?.entries ?? [])]` spreads.
const SPREAD: &str = "((intermediate value) ?? [])";

/// `[...(map?.entries ?? [])]`: arrays, maps, sets and typed arrays have an `entries` method,
/// which is not iterable.
fn spread_entries(map: Option<&Value>) -> Res<Vec<Value>> {
    let has_method = match map {
        Some(Value::Array(_)) => true,
        Some(Value::Object(o)) => {
            matches!(
                jsv::marker(o),
                Some(("$map" | "$set" | "$bytes" | "$buffer", _))
            )
        }
        _ => false,
    };
    if has_method {
        return Err(format!("TypeError: {SPREAD} is not iterable"));
    }
    match optional(map, "entries")? {
        None | Some(Value::Null) => Ok(Vec::new()),
        entries => iterate(entries.as_ref(), SPREAD),
    }
}

/// `variableConsumptionEntries` (`packages/fig/src/node-change/variable/bindings.ts`).
fn consumption_entries(node: Option<&Value>) -> Res<Vec<Value>> {
    let parameters = prop(node, "parameterConsumptionMap")?;
    let mut all = spread_entries(optional(node, "variableConsumptionMap")?.as_ref())?;
    all.extend(spread_entries(parameters.as_ref())?);
    let mut unkeyed = Vec::new();
    let mut fields: Vec<(Value, Value)> = Vec::new();
    for entry in all {
        let field = prop(defined(&entry), "variableField")?;
        let Some(field) = field.filter(|f| truthy(Some(f))) else {
            unkeyed.push(entry);
            continue;
        };
        match fields
            .iter_mut()
            .find(|(k, _)| strict_equals(Some(k), Some(&field)))
        {
            Some(slot) => slot.1 = entry,
            None => fields.push((field, entry)),
        }
    }
    unkeyed.extend(fields.into_iter().map(|(_, entry)| entry));
    Ok(unkeyed)
}

/// `mergeVariableConsumptionMaps` (`packages/fig/src/node-change/variable/bindings.ts`).
fn merge_consumption_maps(base: Option<&Value>, patch: Option<&Value>) -> Res<Map<String, Value>> {
    let incoming = consumption_entries(patch)?;
    if incoming.is_empty() {
        return Ok(Map::new());
    }
    let mut entries: Vec<Value> = Vec::new();
    for entry in consumption_entries(base)?.into_iter().chain(incoming) {
        let field = prop(defined(&entry), "variableField")?;
        let index = if truthy(field.as_ref()) {
            let mut found = None;
            for (i, previous) in entries.iter().enumerate() {
                if strict_equals(
                    prop(defined(previous), "variableField")?.as_ref(),
                    field.as_ref(),
                ) {
                    found = Some(i);
                    break;
                }
            }
            found
        } else {
            None
        };
        match index {
            Some(i) => entries[i] = entry,
            None => entries.push(entry),
        }
    }
    let mut out = Map::new();
    out.insert(
        "parameterConsumptionMap".into(),
        json!({ "entries": entries }),
    );
    Ok(out)
}

fn override_path_key(payload: Option<&Value>) -> Res<Option<String>> {
    let guids = optional(prop(payload, "guidPath")?.as_ref(), "guids")?;
    if !truthy(optional(guids.as_ref(), "length")?.as_ref()) {
        return Ok(None);
    }
    let Some(Value::Array(guids)) = guids else {
        return Err("TypeError: guids.map is not a function".into());
    };
    let mut parts = Vec::with_capacity(guids.len());
    for guid in &guids {
        let guid = defined(guid);
        if let None | Some(Value::Null) = guid {
            let name = if guid.is_none() { "undefined" } else { "null" };
            return Err(format!(
                "TypeError: Cannot destructure property 'sessionID' of 'object {name}' as it is {name}."
            ));
        }
        let session = prop(guid, "sessionID")?;
        let local = prop(guid, "localID")?;
        parts.push(format!(
            "{}:{}",
            to_js_string(session.as_ref()),
            to_js_string(local.as_ref())
        ));
    }
    Ok(Some(parts.join("/")))
}

/// Own enumerable properties, as object spread copies them.
fn spread_into(out: &mut Map<String, Value>, v: &Value) {
    match v {
        Value::Object(o) => match jsv::marker(o) {
            None => out.extend(o.iter().map(|(k, v)| (k.clone(), v.clone()))),
            Some(("$object", Value::Object(inner))) => {
                out.extend(inner.iter().map(|(k, v)| (k.clone(), v.clone())));
            }
            Some(_) => {}
        },
        Value::Array(items) => {
            out.extend(
                items
                    .iter()
                    .enumerate()
                    .map(|(i, v)| (i.to_string(), v.clone())),
            );
        }
        Value::String(s) => {
            let units: Vec<u16> = s.encode_utf16().collect();
            for (i, unit) in units.iter().enumerate() {
                out.insert(i.to_string(), js::utf16_string(std::slice::from_ref(unit)));
            }
        }
        _ => {}
    }
}

/// JS property order: integer-like keys first, ascending, then the rest as inserted.
fn js_order(map: Map<String, Value>) -> Map<String, Value> {
    let index = |k: &str| {
        k.parse::<u32>()
            .ok()
            .filter(|i| i.to_string() == k && *i != u32::MAX)
    };
    let (mut ints, rest): (Vec<_>, Vec<_>) = map.into_iter().partition(|(k, _)| index(k).is_some());
    ints.sort_by_key(|(k, _)| index(k));
    ints.into_iter().chain(rest).collect()
}

/// Port of `mergeOverrides` (`packages/fig/src/node-change/export/override-claims.ts:295`).
pub fn merge_overrides(
    symbol_overrides: &mut serde_json::Value,
    new_overrides: serde_json::Value,
) -> Result<(), String> {
    let existing = match defined(symbol_overrides) {
        None => {
            return Err(
                "TypeError: Cannot read properties of undefined (reading 'forEach')".into(),
            );
        }
        Some(Value::Null) => {
            return Err("TypeError: Cannot read properties of null (reading 'forEach')".into());
        }
        Some(Value::Array(items)) => items.clone(),
        Some(_) => return Err("TypeError: symbolOverrides.forEach is not a function".into()),
    };
    let mut last_at: HashMap<String, usize> = HashMap::new();
    for (index, item) in existing.iter().enumerate() {
        if let Some(key) = override_path_key(defined(item))? {
            last_at.insert(key, index);
        }
    }
    let mut list = existing;
    let result = merge_into(&mut list, &mut last_at, &new_overrides);
    *symbol_overrides = Value::Array(list);
    result
}

/// The original pushes and replaces in place, so a throw keeps the overrides merged before it.
fn merge_into(
    list: &mut Vec<Value>,
    last_at: &mut HashMap<String, usize>,
    new_overrides: &Value,
) -> Res<()> {
    for item in iterate(defined(new_overrides), "newOverrides")? {
        let path_key = override_path_key(defined(&item))?;
        let existing_index = path_key.as_ref().and_then(|key| last_at.get(key).copied());
        let Some(index) = existing_index else {
            if let Some(key) = path_key {
                last_at.insert(key, list.len());
            }
            list.push(item);
            continue;
        };
        let merged = merge_consumption_maps(defined(&list[index]), defined(&item))?;
        let mut out = Map::new();
        spread_into(&mut out, &list[index]);
        spread_into(&mut out, &item);
        out.extend(merged);
        list[index] = Value::Object(js_order(out));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn path(local: u32) -> Value {
        json!({ "guids": [{ "sessionID": 0, "localID": local }] })
    }

    #[test]
    fn later_overrides_merge_into_the_last_at_their_path() {
        let mut list = json!([{ "guidPath": path(1), "visible": false, "name": "a" }]);
        let incoming = json!([
            { "guidPath": path(1), "visible": true },
            { "guidPath": path(2), "x": 1 }
        ]);
        assert_eq!(merge_overrides(&mut list, incoming), Ok(()));
        assert_eq!(list[0]["visible"], true);
        assert_eq!(list[0]["name"], "a");
        assert_eq!(list[1]["x"], 1);
    }

    #[test]
    fn a_throw_keeps_what_was_merged() {
        let mut list = json!([]);
        let incoming = json!([{ "guidPath": path(1) }, { "guidPath": { "guids": [null] } }]);
        assert!(merge_overrides(&mut list, incoming).is_err());
        assert_eq!(list.as_array().map(Vec::len), Some(1));
    }
}
