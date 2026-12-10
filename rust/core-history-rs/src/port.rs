//! The Rust port of `packages/core/src/editor/history/`: `diffFields` and `writeRecord`, the two
//! exports that take plain values. Values cross as the bindings' marker JSON and are worked on as
//! [`JsValue`], with `Object.keys`, `Object.hasOwn`, `structuredClone` and es-toolkit's `isEqual`
//! (1.52.0) as V8 runs them.

#![forbid(unsafe_code)]

use js_value::{JsObject, JsValue, ops};

fn arg(value: &serde_json::Value) -> Result<JsValue, String> {
    js_value::from_marker_json(&value.to_string())
}

fn out(value: &JsValue) -> Result<serde_json::Value, String> {
    serde_json::from_str(&js_value::to_marker_json(value)).map_err(|e| e.to_string())
}

fn index_key(i: usize) -> Vec<u16> {
    js_value::units(&i.to_string())
}

fn index_of(key: &[u16]) -> Option<usize> {
    js_json::array_index(key).map(|i| i as usize)
}

fn is_length(key: &[u16]) -> bool {
    "length".encode_utf16().eq(key.iter().copied())
}

/// `Object.keys(value)`.
fn own_keys(value: &JsValue) -> Result<Vec<Vec<u16>>, String> {
    let indexes = |n: usize| (0..n).map(index_key).collect();
    Ok(match value {
        JsValue::Undefined | JsValue::Null => {
            return Err("TypeError: Cannot convert undefined or null to object".into());
        }
        JsValue::String(s) => indexes(s.len()),
        JsValue::Array(items) => indexes(items.len()),
        JsValue::Bytes(b) | JsValue::Buffer(b) => indexes(b.len()),
        JsValue::Object(object) => object.keys().map(<[u16]>::to_vec).collect(),
        _ => Vec::new(),
    })
}

/// `Object.hasOwn(value, key)` for a value `Object.keys` accepted.
fn has_own(value: &JsValue, key: &[u16]) -> bool {
    let within = |n: usize| index_of(key).is_some_and(|i| i < n);
    match value {
        JsValue::String(s) => within(s.len()) || is_length(key),
        JsValue::Array(items) => within(items.len()) || is_length(key),
        JsValue::Bytes(b) | JsValue::Buffer(b) => within(b.len()),
        JsValue::Object(object) => object.contains_key(key),
        _ => false,
    }
}

/// `value[key]`, own properties and `length`; other inherited properties read as `undefined`.
fn get(value: &JsValue, key: &[u16]) -> JsValue {
    let length = |n: usize| JsValue::Number(n as f64);
    let at = index_of(key);
    match value {
        JsValue::String(s) if is_length(key) => length(s.len()),
        JsValue::String(s) => at
            .and_then(|i| s.get(i))
            .map_or(JsValue::Undefined, |u| JsValue::String(vec![*u])),
        JsValue::Array(items) if is_length(key) => length(items.len()),
        JsValue::Array(items) => at
            .and_then(|i| items.get(i))
            .cloned()
            .unwrap_or(JsValue::Undefined),
        JsValue::Bytes(b) | JsValue::Buffer(b) if is_length(key) => length(b.len()),
        JsValue::Bytes(b) | JsValue::Buffer(b) => at
            .and_then(|i| b.get(i))
            .map_or(JsValue::Undefined, |n| JsValue::Number(f64::from(*n))),
        JsValue::Object(object) => object.get(key).cloned().unwrap_or(JsValue::Undefined),
        _ => JsValue::Undefined,
    }
}

/// `structuredClone(value)`: a `Buffer` comes back as a plain `Uint8Array`.
fn clone(value: &JsValue) -> JsValue {
    match value {
        JsValue::Buffer(b) => JsValue::Bytes(b.clone()),
        JsValue::Array(items) => JsValue::Array(items.iter().map(clone).collect()),
        JsValue::Object(object) => {
            let mut copy = JsObject::new();
            for (key, item) in object.iter() {
                copy.insert(key, clone(item));
            }
            JsValue::Object(copy)
        }
        JsValue::Map(entries) => {
            JsValue::Map(entries.iter().map(|(k, v)| (clone(k), clone(v))).collect())
        }
        JsValue::Set(items) => JsValue::Set(items.iter().map(clone).collect()),
        other => other.clone(),
    }
}

/// es-toolkit `isEqual`.
fn is_equal(a: &JsValue, b: &JsValue) -> bool {
    use JsValue as V;
    match (a, b) {
        (V::Number(x), V::Number(y)) => x == y || (x.is_nan() && y.is_nan()),
        (V::Date(x), V::Date(y)) => x == y,
        (V::Array(x), V::Array(y)) => {
            x.len() == y.len() && x.iter().zip(y).all(|(p, q)| is_equal(p, q))
        }
        (V::Bytes(x), V::Bytes(y)) | (V::Buffer(x), V::Buffer(y)) => x == y,
        (V::Object(x), V::Object(y)) => {
            x.len() == y.len()
                && x.iter()
                    .all(|(key, p)| y.get(key).is_some_and(|q| is_equal(p, q)))
        }
        (V::Map(x), V::Map(y)) => {
            x.len() == y.len()
                && x.iter().all(|(key, p)| {
                    y.iter()
                        .find(|(k, _)| ops::same_value_zero(k, key))
                        .is_some_and(|(_, q)| is_equal(p, q))
                })
        }
        (V::Set(x), V::Set(y)) => {
            let mut rest: Vec<&JsValue> = y.iter().collect();
            x.len() == y.len()
                && x.iter()
                    .all(|p| match rest.iter().position(|q| is_equal(p, q)) {
                        Some(i) => {
                            rest.remove(i);
                            true
                        }
                        None => false,
                    })
        }
        _ => ops::strict_equals(a, b),
    }
}

/// `skip.has(key)`.
fn skips(skip: &JsValue, key: &[u16]) -> Result<bool, String> {
    let key = JsValue::String(key.to_vec());
    match skip {
        JsValue::Undefined => Ok(false),
        JsValue::Set(items) => Ok(items.iter().any(|item| ops::same_value_zero(item, &key))),
        JsValue::Map(entries) => Ok(entries.iter().any(|(k, _)| ops::same_value_zero(k, &key))),
        JsValue::Null => Err("TypeError: Cannot read properties of null (reading 'has')".into()),
        _ => Err("TypeError: skip.has is not a function".into()),
    }
}

/// Port of `diffFields` (`packages/core/src/editor/history/diff.ts:13`).
pub fn diff_fields(
    id: String,
    previous: serde_json::Value,
    current: serde_json::Value,
    skip: Option<serde_json::Value>,
) -> Result<Option<serde_json::Value>, String> {
    let (previous, current) = (arg(&previous)?, arg(&current)?);
    let skip = skip
        .as_ref()
        .map(arg)
        .transpose()?
        .unwrap_or(JsValue::Undefined);
    let mut keys = own_keys(&previous)?;
    for key in own_keys(&current)? {
        if !keys.contains(&key) {
            keys.push(key);
        }
    }
    let (mut before, mut after) = (JsObject::new(), JsObject::new());
    let (mut absent_before, mut absent_after) = (Vec::new(), Vec::new());
    for key in keys {
        if skips(&skip, &key)? {
            continue;
        }
        let (existed, exists) = (has_own(&previous, &key), has_own(&current, &key));
        let (was, is) = (get(&previous, &key), get(&current, &key));
        if existed == exists && is_equal(&was, &is) {
            continue;
        }
        before.insert(&key, clone(&was));
        after.insert(&key, clone(&is));
        if !existed {
            absent_before.push(JsValue::String(key.clone()));
        }
        if !exists {
            absent_after.push(JsValue::String(key));
        }
    }
    if after.is_empty() {
        return Ok(None);
    }
    let absent: JsObject = [
        ("before", JsValue::Array(absent_before)),
        ("after", JsValue::Array(absent_after)),
    ]
    .into_iter()
    .collect();
    let changes: JsObject = [
        ("id", JsValue::string(&id)),
        ("before", JsValue::Object(before)),
        ("after", JsValue::Object(after)),
        ("absent", JsValue::Object(absent)),
    ]
    .into_iter()
    .collect();
    out(&JsValue::Object(changes)).map(Some)
}

/// `Reflect.deleteProperty(existing, key)` on a value inside the map.
fn delete_property(existing: &mut JsValue, key: &[u16]) -> Result<(), String> {
    match existing {
        JsValue::Object(object) => {
            object.remove(key);
        }
        JsValue::Array(items) => {
            if let Some(slot) = index_of(key).and_then(|i| items.get_mut(i)) {
                // A hole, which JSON writes as `null`.
                *slot = JsValue::Null;
            }
        }
        JsValue::String(_) => {
            return Err("TypeError: Reflect.deleteProperty called on non-object".into());
        }
        _ => {}
    }
    Ok(())
}

/// `existing[key] = item`, as `Object.assign` sets it.
fn assign(existing: &mut JsValue, key: &[u16], item: JsValue) -> Result<(), String> {
    match existing {
        JsValue::Object(object) => {
            object.insert(key, item);
        }
        JsValue::Array(items) => {
            if let Some(i) = index_of(key) {
                if i >= items.len() {
                    items.resize(i + 1, JsValue::Null);
                }
                items[i] = item;
            } else if is_length(key) {
                let n = ops::to_number(&item)?;
                if f64::from(ops::to_uint32(n)) != n {
                    return Err("RangeError: Invalid array length".into());
                }
                items.resize(n as usize, JsValue::Null);
            }
        }
        JsValue::String(s) if index_of(key).is_some_and(|i| i < s.len()) || is_length(key) => {
            let name = String::from_utf16_lossy(key);
            return Err(format!(
                "TypeError: Cannot assign to read only property '{name}' of object '[object String]'"
            ));
        }
        JsValue::Bytes(b) | JsValue::Buffer(b) => {
            if let Some(slot) = index_of(key).and_then(|i| b.get_mut(i)) {
                *slot = ops::to_uint8(ops::to_number(&item)?);
            }
        }
        _ => {}
    }
    Ok(())
}

fn map_entries<'a>(
    target: &'a mut JsValue,
    method: &str,
) -> Result<&'a mut Vec<(JsValue, JsValue)>, String> {
    match target {
        JsValue::Map(entries) => Ok(entries),
        other => {
            ops::check_readable(other, method)?;
            Err(format!("TypeError: target.{method} is not a function"))
        }
    }
}

/// Port of `writeRecord` (`packages/core/src/editor/history/document-change.ts:210`).
///
/// The original changes `target` in place: this port takes it by `&mut` and leaves it as the
/// original does.
pub fn write_record(
    target: &mut serde_json::Value,
    id: String,
    value: Option<serde_json::Value>,
) -> Result<(), String> {
    let mut map = arg(target)?;
    let value = value
        .as_ref()
        .map(arg)
        .transpose()?
        .unwrap_or(JsValue::Undefined);
    let result = write(&mut map, &id, &value);
    *target = out(&map)?;
    result
}

fn write(map: &mut JsValue, id: &str, value: &JsValue) -> Result<(), String> {
    let key = JsValue::string(id);
    let entries = map_entries(map, "get")?;
    let at = entries
        .iter()
        .position(|(k, _)| ops::same_value_zero(k, &key));
    if !ops::truthy(value) {
        if let Some(i) = at {
            entries.remove(i);
        }
        return Ok(());
    }
    match at
        .map(|i| &mut entries[i].1)
        .filter(|existing| ops::truthy(existing))
    {
        Some(existing) => {
            for name in own_keys(existing)? {
                if !has_own(value, &name) {
                    delete_property(existing, &name)?;
                }
            }
            let copy = clone(value);
            for name in own_keys(&copy)? {
                assign(existing, &name, get(&copy, &name))?;
            }
        }
        None => match at {
            Some(i) => entries[i].1 = clone(value),
            None => entries.push((key, clone(value))),
        },
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn diff_reports_changed_and_absent_fields() {
        let got = diff_fields(
            "n".into(),
            json!({"a": 1, "b": 2}),
            json!({"a": 1, "c": 3}),
            None,
        );
        assert_eq!(
            got,
            Ok(Some(json!({
                "id": "n",
                "before": {"b": 2, "c": {"$undefined": true}},
                "after": {"b": {"$undefined": true}, "c": 3},
                "absent": {"before": ["c"], "after": ["b"]}
            })))
        );
        assert_eq!(
            diff_fields("n".into(), json!({"a": [1]}), json!({"a": [1]}), None),
            Ok(None)
        );
        assert!(diff_fields("n".into(), json!(null), json!({}), None).is_err());
    }

    #[test]
    fn diff_skips_fields_in_the_set() {
        let skip = Some(json!({"$set": ["a"]}));
        assert_eq!(
            diff_fields("n".into(), json!({"a": 1}), json!({"a": 2}), skip),
            Ok(None)
        );
    }

    #[test]
    fn write_rewrites_an_existing_record_in_place() {
        let mut target = json!({"$map": [["x", {"a": 1, "b": 2}]]});
        assert_eq!(
            write_record(&mut target, "x".into(), Some(json!({"b": 3, "c": 4}))),
            Ok(())
        );
        assert_eq!(target, json!({"$map": [["x", {"b": 3, "c": 4}]]}));
        let mut holes = json!({"$map": [["x", ["a", 1]]]});
        assert_eq!(
            write_record(&mut holes, "x".into(), Some(json!(true))),
            Ok(())
        );
        assert_eq!(holes, json!({"$map": [["x", [null, null]]]}));
        assert_eq!(
            write_record(&mut holes, "x".into(), Some(json!(null))),
            Ok(())
        );
        assert_eq!(holes, json!({"$map": []}));
    }
}
