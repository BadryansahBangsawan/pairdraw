//! The Rust port of the plain-value helpers of `packages/core/src/library/`.
//!
//! Everything that takes a `SceneGraph`, a revision, a catalog class or an error class stays in
//! TypeScript, as do the `assert*` functions, which return nothing. Arguments arrive as
//! [`JsValue`]s so a malformed one fails, or is converted, as JavaScript does it.

#![forbid(unsafe_code)]

use js_json::Json;
use js_value::{JsObject, JsValue, ops, units};
use sha2::{Digest, Sha256};

use crate::js;

fn value(arg: &serde_json::Value) -> Result<JsValue, String> {
    js_value::from_marker_json(&arg.to_string())
}

fn output(value: &JsValue) -> Result<serde_json::Value, String> {
    serde_json::from_str(&js_value::to_marker_json(value)).map_err(|e| e.to_string())
}

/// `Object.entries(value)` of an object that is not an array.
fn own_entries(value: &JsValue) -> Vec<(Vec<u16>, JsValue)> {
    let indexed = |n: usize| units(&n.to_string());
    match value {
        JsValue::Object(object) => object
            .iter()
            .map(|(k, v)| (k.to_vec(), v.clone()))
            .collect(),
        JsValue::Bytes(bytes) | JsValue::Buffer(bytes) => bytes
            .iter()
            .enumerate()
            .map(|(i, b)| (indexed(i), JsValue::Number(f64::from(*b))))
            .collect(),
        _ => Vec::new(),
    }
}

fn is_object(value: &JsValue) -> bool {
    !matches!(
        value,
        JsValue::Undefined
            | JsValue::Null
            | JsValue::Bool(_)
            | JsValue::Number(_)
            | JsValue::String(_)
            | JsValue::BigInt(_)
    )
}

fn canonicalize(value: &JsValue) -> JsValue {
    match value {
        JsValue::Bytes(bytes) | JsValue::Buffer(bytes) => {
            let items = bytes
                .iter()
                .map(|b| JsValue::Number(f64::from(*b)))
                .collect();
            JsValue::Object(JsObject::from_iter([("$bytes", JsValue::Array(items))]))
        }
        JsValue::Array(items) => JsValue::Array(items.iter().map(canonicalize).collect()),
        other if is_object(other) => {
            let mut entries: Vec<(Vec<u16>, JsValue)> = own_entries(other)
                .into_iter()
                .filter(|(_, v)| *v != JsValue::Undefined)
                .collect();
            entries.sort_by(|a, b| a.0.cmp(&b.0));
            let mut out = JsObject::new();
            for (key, entry) in entries {
                out.insert(&key, canonicalize(&entry));
            }
            JsValue::Object(out)
        }
        other => other.clone(),
    }
}

const BIGINT: &str = "TypeError: Do not know how to serialize a BigInt";

/// `JSON.stringify`'s view of a canonical value; `None` for `undefined`.
fn to_json(value: &JsValue) -> Result<Option<Json>, String> {
    Ok(Some(match value {
        JsValue::Undefined => return Ok(None),
        JsValue::Null => Json::Null,
        JsValue::Bool(b) => Json::Bool(*b),
        JsValue::Number(n) => Json::Num(*n),
        JsValue::String(s) => Json::Str(s.clone()),
        JsValue::BigInt(_) => return Err(BIGINT.into()),
        JsValue::Array(items) => Json::Arr(
            items
                .iter()
                .map(|item| Ok(to_json(item)?.unwrap_or(Json::Null)))
                .collect::<Result<_, String>>()?,
        ),
        JsValue::Object(object) => {
            let mut entries = Vec::new();
            for (key, entry) in object.iter() {
                if let Some(json) = to_json(entry)? {
                    js_json::set_key(&mut entries, key.to_vec(), json);
                }
            }
            Json::Obj(entries)
        }
        _ => Json::Obj(Vec::new()),
    }))
}

fn canonical(value: &serde_json::Value) -> Result<Option<Vec<u16>>, String> {
    let json = to_json(&canonicalize(&self::value(value)?))?;
    Ok(json.map(|json| js_json::stringify(&json)))
}

/// Port of `canonicalJSONString` (`packages/core/src/library/hash.ts:21`).
pub fn canonical_json_string(value: serde_json::Value) -> Result<serde_json::Value, String> {
    Ok(canonical(&value)?.map_or_else(js::undefined, |text| js::utf16_string(&text)))
}

/// Port of `contentHash` (`packages/core/src/library/hash.ts:29`).
pub async fn content_hash(value: serde_json::Value) -> Result<String, String> {
    // `TextEncoder` writes `undefined` as no text; `JSON.stringify` escapes lone surrogates.
    let text = canonical(&value)?.unwrap_or_default();
    let digest = Sha256::digest(String::from_utf16_lossy(&text).as_bytes());
    Ok(digest.iter().map(|byte| format!("{byte:02x}")).collect())
}

fn matches_key(value: &str, extra: &[char], max_rest: usize) -> bool {
    let mut chars = value.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    let rest: Vec<char> = chars.collect();
    first.is_ascii_alphanumeric()
        && rest.len() <= max_rest
        && rest
            .iter()
            .all(|c| c.is_ascii_alphanumeric() || extra.contains(c))
}

/// Port of `isValidLibraryId` (`packages/core/src/library/identity.ts:4`).
pub fn is_valid_library_id(value: String) -> Result<bool, String> {
    Ok(matches_key(&value, &['.', '_', ':', '-'], 127))
}

/// Port of `isValidLibraryAssetKey` (`packages/core/src/library/identity.ts:8`).
pub fn is_valid_library_asset_key(value: String) -> Result<bool, String> {
    Ok(matches_key(&value, &['.', '_', ':', '/', '-'], 255))
}

/// Port of `libraryAssetIdentityKey` (`packages/core/src/library/identity.ts:20`).
pub fn library_asset_identity_key(library_id: String, asset_key: String) -> Result<String, String> {
    if !is_valid_library_id(library_id.clone())? {
        return Err(format!("Error: Invalid library ID: {library_id}"));
    }
    if !is_valid_library_asset_key(asset_key.clone())? {
        return Err(format!("Error: Invalid library asset key: {asset_key}"));
    }
    Ok(format!("{library_id}\u{0}{asset_key}"))
}

const MAP_TAG: &str = "pairdraw/map";
const OBJECT_TAG: &str = "pairdraw/object";

fn own(value: &JsValue, key: &str) -> Option<JsValue> {
    match value {
        JsValue::Object(object) => object.get(key).cloned(),
        _ => None,
    }
}

/// es-toolkit's `mapValues`: a fresh object, where a `__proto__` key sets no own property.
fn map_values(value: &JsValue) -> Result<JsValue, String> {
    let mut out = JsObject::new();
    for (key, entry) in own_entries(value) {
        let decoded = decode(&entry)?;
        if key != units("__proto__") {
            out.insert(&key, decoded);
        }
    }
    Ok(JsValue::Object(out))
}

/// js-base64's `isValid`.
fn is_valid_base64(src: &[u16]) -> bool {
    let stripped: Vec<u16> = src
        .iter()
        .copied()
        .filter(|u| !char::from_u32(u32::from(*u)).is_some_and(ops::is_js_space))
        .collect();
    let trailing = stripped
        .iter()
        .rev()
        .take(2)
        .take_while(|u| **u == u16::from(b'='))
        .count();
    let s = &stripped[..stripped.len() - trailing];
    let alnum = |u: u16| u8::try_from(u).is_ok_and(|b| b.is_ascii_alphanumeric());
    s.iter()
        .all(|&u| alnum(u) || u == u16::from(b'+') || u == u16::from(b'/'))
        || s.iter()
            .all(|&u| alnum(u) || u == u16::from(b'-') || u == u16::from(b'_'))
}

/// js-base64's `toUint8Array` on Node: URL-safe letters mapped, other letters dropped, then
/// `Uint8Array.fromBase64` with loose last-chunk handling.
fn base64_bytes(src: &[u16]) -> Result<Vec<u8>, String> {
    let digit = |u: u16| -> Option<u32> {
        let b = u8::try_from(u).ok()?;
        Some(u32::from(match b {
            b'A'..=b'Z' => b - b'A',
            b'a'..=b'z' => b - b'a' + 26,
            b'0'..=b'9' => b - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            _ => return None,
        }))
    };
    let digits: Vec<u32> = src.iter().filter_map(|u| digit(*u)).collect();
    if digits.len() % 4 == 1 {
        return Err("SyntaxError: Invalid base64 string".into());
    }
    let mut out = Vec::with_capacity(digits.len() * 3 / 4);
    for chunk in digits.chunks(4) {
        let n = chunk
            .iter()
            .enumerate()
            .fold(0u32, |acc, (i, d)| acc | (d << (18 - 6 * i)));
        let bytes = n.to_be_bytes();
        out.extend_from_slice(&bytes[1..chunk.len()]);
    }
    Ok(out)
}

fn decode(value: &JsValue) -> Result<JsValue, String> {
    if let JsValue::Array(items) = value {
        return Ok(JsValue::Array(
            items.iter().map(decode).collect::<Result<_, _>>()?,
        ));
    }
    if !is_object(value) {
        return Ok(value.clone());
    }
    if let Some(tag) = own(value, "$pairdrawType") {
        let inner = own(value, "value");
        if tag == JsValue::string(OBJECT_TAG)
            && let Some(inner) = inner.filter(|v| is_object(v) && !matches!(v, JsValue::Array(_)))
        {
            return map_values(&inner);
        }
        if tag == JsValue::string(MAP_TAG)
            && let Some(JsValue::Array(entries)) = own(value, "entries")
        {
            let mut map: Vec<(JsValue, JsValue)> = Vec::new();
            for entry in &entries {
                let JsValue::Array(pair) = entry else {
                    continue;
                };
                let [k, v] = pair.as_slice() else { continue };
                // A `Map` stores the key -0 as +0.
                let mut key = decode(k)?;
                if let JsValue::Number(n) = &mut key {
                    *n += 0.0;
                }
                let item = decode(v)?;
                match map.iter_mut().find(|(e, _)| ops::same_value_zero(e, &key)) {
                    Some(slot) => slot.1 = item,
                    None => map.push((key, item)),
                }
            }
            return Ok(JsValue::Map(map));
        }
    }
    if let Some(JsValue::String(text)) = own(value, "$bytes")
        && is_valid_base64(&text)
    {
        return Ok(JsValue::Bytes(base64_bytes(&text)?));
    }
    map_values(value)
}

/// Port of `decodeStoredLibraryValue` (`packages/core/src/library/serialization.ts:72`).
pub fn decode_stored_library_value(value: serde_json::Value) -> Result<serde_json::Value, String> {
    output(&decode(&self::value(&value)?)?)
}

/// Port of `libraryUpdateImpact` (`packages/core/src/library/update.ts:65`).
pub fn library_update_impact(updates: serde_json::Value) -> Result<serde_json::Value, String> {
    let updates = value(&updates)?;
    let length = ops::get(&updates, "length")?;
    let items: Vec<JsValue> = match &updates {
        JsValue::Array(items) => items.clone(),
        JsValue::Bytes(bytes) | JsValue::Buffer(bytes) => bytes
            .iter()
            .map(|b| JsValue::Number(f64::from(*b)))
            .collect(),
        _ => return Err("TypeError: updates.filter is not a function".into()),
    };
    let mut fallback = 0usize;
    for update in &items {
        if ops::truthy(&ops::get(update, "fallback")?) {
            fallback += 1;
        }
    }
    output(&JsValue::Object(JsObject::from_iter([
        ("affectedInstanceCount", length),
        ("fallbackInstanceCount", JsValue::Number(fallback as f64)),
    ])))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn canonical_json_sorts_keys() {
        assert_eq!(
            canonical_json_string(json!({"b": 1, "a": [1, {"$undefined": true}], "10": 2, "2": 3})),
            Ok(json!("{\"2\":3,\"10\":2,\"a\":[1,null],\"b\":1}"))
        );
    }

    #[test]
    fn validates_keys() {
        assert_eq!(is_valid_library_id("a.b:c-d_e".into()), Ok(true));
        assert_eq!(is_valid_library_id(".a".into()), Ok(false));
        assert_eq!(is_valid_library_asset_key("a/b".into()), Ok(true));
        assert!(library_asset_identity_key("a".into(), "/".into()).is_err());
    }

    #[test]
    fn decodes_base64_loosely() {
        assert_eq!(base64_bytes(&units("AQID")), Ok(vec![1, 2, 3]));
        assert_eq!(base64_bytes(&units("AQ==")), Ok(vec![1]));
        assert!(base64_bytes(&units("A")).is_err());
        assert!(is_valid_base64(&units("a-b_")));
        assert!(!is_valid_base64(&units("a-b+")));
    }

    #[test]
    fn counts_fallbacks() {
        let updates = json!([{"fallback": true}, {"fallback": false}]);
        assert_eq!(
            library_update_impact(updates),
            Ok(json!({"affectedInstanceCount": 2, "fallbackInstanceCount": 1}))
        );
    }
}
