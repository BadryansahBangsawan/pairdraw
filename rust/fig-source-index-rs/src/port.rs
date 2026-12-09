//! The Rust port of `packages/fig/src/instance-overrides/source-index.ts`.

#![forbid(unsafe_code)]

mod jsv;

use serde_json::{Map, Value, json};

use crate::js;
use jsv::{Res, defined, prop, strict_equals, to_js_string, truthy};

/// `guidToString` (`packages/kiwi/src/fig/guid.ts`).
fn guid_to_string(guid: Option<&Value>) -> Res<String> {
    let session = prop(guid, "sessionID")?;
    let local = prop(guid, "localID")?;
    Ok(format!(
        "{}:{}",
        to_js_string(session.as_ref()),
        to_js_string(local.as_ref())
    ))
}

/// `a?.key`.
fn optional(v: Option<&Value>, key: &str) -> Res<Option<Value>> {
    match v {
        None | Some(Value::Null) => Ok(None),
        v => prop(v, key),
    }
}

fn id_of_value(record: Option<&Value>) -> Res<Option<String>> {
    let guid = prop(record, "guid")?;
    if truthy(guid.as_ref()) {
        guid_to_string(guid.as_ref()).map(Some)
    } else {
        Ok(None)
    }
}

/// Port of `idOf` (`packages/fig/src/instance-overrides/source-index.ts:22`).
pub fn id_of(record: serde_json::Value) -> Result<Option<String>, String> {
    id_of_value(defined(&record))
}

/// Port of `parentIdOf` (`packages/fig/src/instance-overrides/source-index.ts:26`).
pub fn parent_id_of(record: serde_json::Value) -> Result<Option<String>, String> {
    let guid = optional(prop(defined(&record), "parentIndex")?.as_ref(), "guid")?;
    if truthy(guid.as_ref()) {
        guid_to_string(guid.as_ref()).map(Some)
    } else {
        Ok(None)
    }
}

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

/// Port of `indexRecords` (`packages/fig/src/instance-overrides/source-index.ts:31`).
pub fn index_records(changes: serde_json::Value) -> Result<serde_json::Value, String> {
    let mut sources = Map::new();
    for change in iterate(defined(&changes), "changes")? {
        if let Some(id) = id_of_value(defined(&change))? {
            sources.insert(id, change);
        }
    }
    let entries: Vec<Value> = sources.into_iter().map(|(k, v)| json!([k, v])).collect();
    Ok(json!({ "$map": entries }))
}

/// JS `ToPrimitive` for the values a position can hold: objects print as text.
fn primitive(v: Option<&Value>) -> Option<Value> {
    match v {
        Some(Value::Array(_)) => Some(Value::String(to_js_string(v))),
        Some(Value::Object(o)) if jsv::marker(o).is_none_or(|(k, _)| k != "$num") => {
            Some(Value::String(to_js_string(v)))
        }
        v => v.cloned(),
    }
}

/// `compareOrderKeys` (`packages/scene-graph/src/order-keys.ts`) on any values.
fn compare_order_keys(a: Option<&Value>, b: Option<&Value>) -> f64 {
    if strict_equals(a, b) {
        return 0.0;
    }
    let (pa, pb) = (primitive(a), primitive(b));
    let less = match (&pa, &pb) {
        (Some(Value::String(x)), Some(Value::String(y))) => x.encode_utf16().lt(y.encode_utf16()),
        _ => {
            jsv::to_number(pa.as_ref()).unwrap_or(f64::NAN)
                < jsv::to_number(pb.as_ref()).unwrap_or(f64::NAN)
        }
    };
    if less { -1.0 } else { 1.0 }
}

fn saved_position(record: &Value) -> Res<Value> {
    let position = optional(prop(defined(record), "parentIndex")?.as_ref(), "position")?;
    Ok(match position {
        None | Some(Value::Null) => json!(""),
        Some(p) => p,
    })
}

/// Port of `bySavedPosition` (`packages/fig/src/instance-overrides/source-index.ts:41`).
pub fn by_saved_position(a: serde_json::Value, b: serde_json::Value) -> Result<f64, String> {
    let (a, b) = (saved_position(&a)?, saved_position(&b)?);
    Ok(compare_order_keys(Some(&a), Some(&b)))
}

/// Port of `isActiveRecord` (`packages/fig/src/instance-overrides/source-index.ts:46`).
pub fn is_active_record(record: serde_json::Value) -> Result<bool, String> {
    let phase = prop(defined(&record), "phase")?;
    Ok(!strict_equals(phase.as_ref(), Some(&json!("REMOVED"))))
}

fn same(left: Option<&Value>, right: Option<&Value>) -> Res<bool> {
    let session = optional(left, "sessionID")?;
    if !strict_equals(session.as_ref(), prop(right, "sessionID")?.as_ref()) {
        return Ok(false);
    }
    Ok(strict_equals(
        prop(left, "localID")?.as_ref(),
        prop(right, "localID")?.as_ref(),
    ))
}

/// Port of `sameGuid` (`packages/fig/src/instance-overrides/source-index.ts:69`).
pub fn same_guid(left: serde_json::Value, right: serde_json::Value) -> Result<bool, String> {
    same(defined(&left), defined(&right))
}

fn override_key(value: Option<&Value>) -> Option<Value> {
    let is_object = matches!(value, Some(Value::Array(_) | Value::Object(_)));
    if !truthy(value) || !is_object {
        return None;
    }
    let session = prop(value, "sessionID").ok().flatten()?;
    let local = prop(value, "localID").ok().flatten()?;
    let (session, local) = (js::as_number(&session)?, js::as_number(&local)?);
    let unset = f64::from(u32::MAX);
    if session == unset && local == unset {
        return None;
    }
    Some(json!({ "sessionID": js::number(session), "localID": js::number(local) }))
}

/// Port of `readOverrideKey` (`packages/fig/src/instance-overrides/source-index.ts:73`).
pub fn read_override_key(value: serde_json::Value) -> Result<Option<serde_json::Value>, String> {
    Ok(override_key(defined(&value)))
}

/// Port of `recordMatches` (`packages/fig/src/instance-overrides/source-index.ts:83`).
pub fn record_matches(record: serde_json::Value, guid: serde_json::Value) -> Result<bool, String> {
    let record = defined(&record);
    let guid = defined(&guid);
    if same(prop(record, "guid")?.as_ref(), guid)? {
        return Ok(true);
    }
    let key = override_key(prop(record, "overrideKey")?.as_ref());
    same(key.as_ref(), guid)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn override_keys_skip_the_unset_guid() {
        let key = json!({ "sessionID": 1, "localID": 2 });
        assert_eq!(read_override_key(key.clone()), Ok(Some(key)));
        let unset = json!({ "sessionID": 4_294_967_295_u32, "localID": 4_294_967_295_u32 });
        assert_eq!(read_override_key(unset), Ok(None));
        assert_eq!(
            read_override_key(json!({ "sessionID": "1", "localID": 2 })),
            Ok(None)
        );
    }

    #[test]
    fn positions_compare_as_text() {
        let at = |p: &str| json!({ "parentIndex": { "position": p } });
        assert_eq!(by_saved_position(at("a"), at("b")), Ok(-1.0));
        assert_eq!(by_saved_position(at("~"), at("!")), Ok(1.0));
        assert_eq!(by_saved_position(json!({}), at("")), Ok(0.0));
    }

    #[test]
    fn records_match_by_guid_or_override_key() {
        let guid = json!({ "sessionID": 0, "localID": 1 });
        let record = json!({ "guid": { "sessionID": 0, "localID": 2 }, "overrideKey": guid });
        assert_eq!(record_matches(record, guid.clone()), Ok(true));
        assert_eq!(id_of(json!({ "guid": guid })), Ok(Some("0:1".to_owned())));
    }
}
