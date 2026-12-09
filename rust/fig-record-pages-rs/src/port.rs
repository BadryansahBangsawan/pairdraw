//! The Rust port of `packages/fig/src/record-patch/record-pages.ts`.

#![forbid(unsafe_code)]

mod jsv;

use std::collections::HashSet;

use serde_json::{Map, Value, json};

use crate::js;
use jsv::{Res, defined, prop, strict_equals, to_js_string, truthy};

/// `for (const x of v)`.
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

/// `guid ? guidToString(guid) : undefined`.
fn key(guid: Option<&Value>) -> Res<Option<String>> {
    if !truthy(guid) {
        return Ok(None);
    }
    let session = prop(guid, "sessionID")?;
    let local = prop(guid, "localID")?;
    Ok(Some(format!(
        "{}:{}",
        to_js_string(session.as_ref()),
        to_js_string(local.as_ref())
    )))
}

/// A JS `Map`'s entries.
type Entries = Vec<(Value, Value)>;

fn map_entries(by_id: Option<&Value>) -> Res<Entries> {
    match by_id {
        None | Some(Value::Null) => {
            let name = if by_id.is_none() { "undefined" } else { "null" };
            Err(format!(
                "TypeError: Cannot read properties of {name} (reading 'get')"
            ))
        }
        Some(Value::Object(o)) => match jsv::marker(o) {
            Some(("$map", Value::Array(items))) => Ok(items
                .iter()
                .filter_map(|pair| match pair.as_array().map(Vec::as_slice) {
                    Some([k, v]) => Some((k.clone(), v.clone())),
                    _ => None,
                })
                .collect()),
            _ => Err("TypeError: byId.get is not a function".into()),
        },
        Some(_) => Err("TypeError: byId.get is not a function".into()),
    }
}

/// `Map.prototype.get`: SameValueZero, so NaN finds NaN.
fn get(entries: &Entries, id: Option<&Value>) -> Option<Value> {
    let nan = |v: Option<&Value>| v.and_then(js::as_number).is_some_and(f64::is_nan);
    entries
        .iter()
        .find(|(k, _)| strict_equals(defined(k), id) || (nan(defined(k)) && nan(id)))
        .and_then(|(_, v)| defined(v).cloned())
}

fn nearest(entries: &Entries, id: Option<&Value>, kind: Option<&Value>) -> Res<Option<String>> {
    let mut seen = HashSet::new();
    let mut current = get(entries, id);
    while truthy(current.as_ref()) {
        let record = current.as_ref();
        let Some(current_id) = key(prop(record, "guid")?.as_ref())? else {
            return Ok(None);
        };
        if !seen.insert(current_id.clone()) {
            return Ok(None);
        }
        if strict_equals(prop(record, "type")?.as_ref(), kind) {
            return Ok(Some(current_id));
        }
        let parent_index = prop(record, "parentIndex")?;
        let parent_guid = match parent_index.as_ref() {
            None | Some(Value::Null) => None,
            p => prop(p, "guid")?,
        };
        current = match key(parent_guid.as_ref())? {
            Some(parent) => get(entries, Some(&json!(parent))),
            None => None,
        };
    }
    Ok(None)
}

/// Port of `nearestOfType` (`packages/fig/src/record-patch/record-pages.ts:96`).
pub fn nearest_of_type(
    by_id: serde_json::Value,
    id: serde_json::Value,
    r#type: serde_json::Value,
) -> Result<Option<String>, String> {
    let entries = map_entries(defined(&by_id))?;
    nearest(&entries, defined(&id), defined(&r#type))
}

fn index(records: &Value) -> Res<Map<String, Value>> {
    let mut by_id = Map::new();
    for record in iterate(defined(records), "records")? {
        if let Some(id) = key(prop(defined(&record), "guid")?.as_ref())? {
            by_id.insert(id, record);
        }
    }
    Ok(by_id)
}

/// Port of `recordsById` (`packages/fig/src/record-patch/record-pages.ts:114`).
pub fn records_by_id(records: serde_json::Value) -> Result<serde_json::Value, String> {
    let entries: Vec<Value> = index(&records)?
        .into_iter()
        .map(|(k, v)| json!([k, v]))
        .collect();
    Ok(json!({ "$map": entries }))
}

/// Port of `figRecordPages` (`packages/fig/src/record-patch/record-pages.ts:124`).
pub fn fig_record_pages(
    records: serde_json::Value,
    ids: serde_json::Value,
) -> Result<Vec<Option<String>>, String> {
    let entries: Entries = index(&records)?
        .into_iter()
        .map(|(k, v)| (Value::String(k), v))
        .collect();
    let ids = match defined(&ids) {
        None => {
            return Err("TypeError: Cannot read properties of undefined (reading 'map')".into());
        }
        Some(Value::Null) => {
            return Err("TypeError: Cannot read properties of null (reading 'map')".into());
        }
        Some(Value::Array(items)) => items,
        Some(_) => return Err("TypeError: ids.map is not a function".into()),
    };
    let canvas = json!("CANVAS");
    ids.iter()
        .map(|id| nearest(&entries, defined(id), Some(&canvas)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(local: u32, kind: &str, parent: Option<u32>) -> Value {
        let mut r = json!({ "guid": { "sessionID": 0, "localID": local }, "type": kind });
        if let Some(p) = parent {
            r["parentIndex"] = json!({ "guid": { "sessionID": 0, "localID": p }, "position": "!" });
        }
        r
    }

    #[test]
    fn records_find_their_page() {
        let records = json!([
            record(0, "DOCUMENT", None),
            record(1, "CANVAS", Some(0)),
            record(2, "FRAME", Some(1)),
            record(3, "FRAME", Some(9))
        ]);
        let pages = fig_record_pages(records, json!(["0:2", "0:1", "0:3", "0:0", "9:9"]));
        let one = Some("0:1".to_owned());
        assert_eq!(pages, Ok(vec![one.clone(), one, None, None, None]));
    }

    #[test]
    fn cycles_end_the_walk() {
        let records = json!([record(1, "FRAME", Some(2)), record(2, "FRAME", Some(1))]);
        assert_eq!(fig_record_pages(records, json!(["0:1"])), Ok(vec![None]));
    }
}
