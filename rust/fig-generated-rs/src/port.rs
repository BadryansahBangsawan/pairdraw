//! The Rust port of `packages/fig/src/node-change/generated/`: the slots of a generated frame's
//! sublayer entries, and a sublayer as a whole record. The codecs stay in TypeScript (see the
//! crate's README).
//!
//! Arguments arrive as structured values of any shape; [`jsv`] does what property reads, spreads
//! and `for...of` do to them, so a malformed record fails, or passes through, where the original
//! does.

#![forbid(unsafe_code)]

mod jsv;

use serde_json::{Map, Value, json};

use crate::js;
use jsv::Kind;

const GENERATED_SESSION_ID: f64 = 40_000_000.0;

/// `{ ...v }`: an object's own enumerable keys, a string's characters by index.
fn spread(v: &Value) -> Map<String, Value> {
    let indexed = |items: Vec<Value>| {
        items
            .into_iter()
            .enumerate()
            .map(|(i, item)| (i.to_string(), item))
            .collect()
    };
    match jsv::kind(v) {
        Kind::Obj => v.as_object().cloned().unwrap_or_default(),
        Kind::Arr => indexed(v.as_array().cloned().unwrap_or_default()),
        Kind::Str => indexed(
            jsv::iterate_units(v)
                .into_iter()
                .map(|u| js::utf16_string(&[u]))
                .collect(),
        ),
        Kind::Other => match v.get("$bytes").and_then(Value::as_array) {
            Some(bytes) => indexed(bytes.clone()),
            None => Map::new(),
        },
        _ => Map::new(),
    }
}

/// Port of `sublayerRecord` (`packages/fig/src/node-change/generated/entries.ts:15`).
pub fn sublayer_record(
    r#type: String,
    entry: Option<Value>,
    derived: Option<Value>,
) -> Result<Value, String> {
    let entry = entry.filter(|e| !jsv::is_nullish(Some(e)));
    let mut record = entry.as_ref().map(spread).unwrap_or_default();
    record.shift_remove("guidPath");
    record.insert("type".into(), json!(r#type));
    if let Some(derived) = derived.filter(|d| !jsv::is_nullish(Some(d))) {
        for key in ["size", "transform", "vectorData", "derivedTextData"] {
            let value = jsv::get_value(Some(&derived), key)?;
            if jsv::truthy(&value) {
                record.insert(key.into(), value);
            }
        }
    }
    Ok(Value::Object(record))
}

/// Port of `generatedSlotPath` (`packages/fig/src/node-change/generated/records.ts:21`).
pub fn generated_slot_path(slot: f64) -> Result<Value, String> {
    Ok(json!({ "guids": [{ "sessionID": GENERATED_SESSION_ID, "localID": js::number(slot) }] }))
}

/// `v?.length`.
fn length(v: &Value) -> Result<Value, String> {
    Ok(match jsv::kind(v) {
        Kind::Undefined | Kind::Null => js::undefined(),
        Kind::Arr => json!(v.as_array().map_or(0, Vec::len)),
        Kind::Str => json!(jsv::iterate_units(v).len()),
        Kind::Other => v
            .get("$bytes")
            .and_then(Value::as_array)
            .map_or_else(js::undefined, |b| json!(b.len())),
        _ => jsv::get_value(Some(v), "length")?,
    })
}

/// `slotOf(entry)`: the slot an entry's path names, or `None` for `undefined`.
fn slot_of(entry: &Value) -> Result<Option<Value>, String> {
    let path = jsv::get_value(Some(entry), "guidPath")?;
    let guids = if jsv::is_nullish(Some(&path)) {
        js::undefined()
    } else {
        jsv::get_value(Some(&path), "guids")?
    };
    let len = length(&guids)?;
    if !(jsv::kind(&len) == Kind::Num && js::as_number(&len) == Some(1.0)) {
        return Ok(None);
    }
    let first = match jsv::kind(&guids) {
        Kind::Str => js::utf16_string(&jsv::iterate_units(&guids)[..1]),
        Kind::Other => guids
            .get("$bytes")
            .and_then(|b| b.get(0))
            .cloned()
            .unwrap_or_else(js::undefined),
        _ => jsv::get_value(Some(&guids), "0")?,
    };
    let session = jsv::get_value(Some(&first), "sessionID")?;
    if !(jsv::kind(&session) == Kind::Num && js::as_number(&session) == Some(GENERATED_SESSION_ID))
    {
        return Ok(None);
    }
    let slot = jsv::get_value(Some(&first), "localID")?;
    Ok((jsv::kind(&slot) != Kind::Undefined).then_some(slot))
}

/// Map's SameValueZero for keys, which stores `-0` as `0`.
fn same_key(a: &Value, b: &Value) -> bool {
    match (jsv::kind(a), jsv::kind(b)) {
        (Kind::Num, Kind::Num) => {
            let (x, y) = (js::as_number(a), js::as_number(b));
            x == y || x.zip(y).is_some_and(|(x, y)| x.is_nan() && y.is_nan())
        }
        (Kind::Str, Kind::Str) => js::string_units(a) == js::string_units(b),
        (Kind::Bool, Kind::Bool) | (Kind::Null, Kind::Null) => a == b,
        _ => false,
    }
}

/// `bySlot(list)`.
fn by_slot(list: &Value) -> Result<Value, String> {
    let overrides = if jsv::is_nullish(Some(list)) {
        js::undefined()
    } else {
        jsv::get_value(Some(list), "overrides")?
    };
    let items = if jsv::is_nullish(Some(&overrides)) {
        Vec::new()
    } else {
        jsv::iterate(&overrides, "overrides")?
    };
    let mut entries: Vec<(Value, Value)> = Vec::new();
    for entry in items {
        let Some(slot) = slot_of(&entry)? else {
            continue;
        };
        let slot = match js::as_number(&slot) {
            Some(n) if n == 0.0 && jsv::kind(&slot) == Kind::Num => json!(0),
            _ => slot,
        };
        match entries.iter_mut().find(|(k, _)| same_key(k, &slot)) {
            Some(existing) => existing.1 = entry,
            None => entries.push((slot, entry)),
        }
    }
    let pairs: Vec<Value> = entries.into_iter().map(|(k, v)| json!([k, v])).collect();
    Ok(json!({ "$map": pairs }))
}

/// Port of `generationOverridesOf` (`packages/fig/src/node-change/generated/records.ts:43`).
pub fn generation_overrides_of(record: Value) -> Result<Value, String> {
    by_slot(&jsv::get_value(Some(&record), "nodeGenerationData")?)
}

/// Port of `derivedFrameEntriesOf` (`packages/fig/src/node-change/generated/records.ts:48`).
pub fn derived_frame_entries_of(record: Value) -> Result<Value, String> {
    by_slot(&jsv::get_value(Some(&record), "derivedImmutableFrameData")?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_a_sublayer_record() {
        let entry = json!({ "guidPath": {}, "type": "X", "name": "a" });
        let derived = json!({ "size": { "x": 1, "y": 2 }, "vectorData": null });
        assert_eq!(
            sublayer_record("TEXT".into(), Some(entry), Some(derived)),
            Ok(json!({ "type": "TEXT", "name": "a", "size": { "x": 1, "y": 2 } }))
        );
    }

    #[test]
    fn keys_entries_by_slot() {
        let path =
            |s: f64, l: f64| json!({ "guidPath": { "guids": [{ "sessionID": s, "localID": l }] } });
        let record = json!({ "nodeGenerationData": { "overrides": [
            path(40_000_000.0, 1.0), path(1.0, 2.0), path(40_000_000.0, 1.0)
        ] } });
        let out = generation_overrides_of(record);
        assert_eq!(out.map(|m| m["$map"].as_array().map(Vec::len)), Ok(Some(1)));
        assert!(generation_overrides_of(Value::Null).is_err());
    }
}
