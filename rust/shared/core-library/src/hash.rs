//! `library/hash.ts`: canonical JSON (sorted keys, undefined dropped, bytes as lists) and its
//! SHA-256 hex digest.

use js_json::Json;
use js_value::{JsObject, JsValue, ops, units};
use sha2::{Digest, Sha256};

fn own_entries(value: &JsValue) -> Vec<(Vec<u16>, JsValue)> {
    match value {
        JsValue::Object(object) => object
            .iter()
            .map(|(k, v)| (k.to_vec(), v.clone()))
            .collect(),
        JsValue::Bytes(bytes) | JsValue::Buffer(bytes) => bytes
            .iter()
            .enumerate()
            .map(|(i, b)| (units(&i.to_string()), JsValue::Number(f64::from(*b))))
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
                out.insert(key.as_slice(), canonicalize(&entry));
            }
            JsValue::Object(out)
        }
        other => other.clone(),
    }
}

fn to_json(value: &JsValue) -> Option<Json> {
    Some(match value {
        JsValue::Undefined => return None,
        JsValue::Null => Json::Null,
        JsValue::Bool(b) => Json::Bool(*b),
        JsValue::Number(n) => Json::Num(*n),
        JsValue::String(s) => Json::Str(s.clone()),
        JsValue::Array(items) => Json::Arr(
            items
                .iter()
                .map(|item| to_json(item).unwrap_or(Json::Null))
                .collect(),
        ),
        JsValue::Object(object) => {
            let mut entries = Vec::new();
            for (key, entry) in object.iter() {
                if let Some(json) = to_json(entry) {
                    js_json::set_key(&mut entries, key.to_vec(), json);
                }
            }
            Json::Obj(entries)
        }
        _ => Json::Obj(Vec::new()),
    })
}

/// `canonicalJSONString(value)`.
pub fn canonical_json_string(value: &JsValue) -> String {
    let json = to_json(&canonicalize(value)).unwrap_or(Json::Null);
    String::from_utf16_lossy(&js_json::stringify(&json))
}

/// `contentHash(value)`.
pub fn content_hash(value: &JsValue) -> String {
    let text = canonical_json_string(value);
    let digest = Sha256::digest(text.as_bytes());
    digest.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// `TextEncoder().encode(text).byteLength`: UTF-8 bytes.
pub fn text_bytes(text: &str) -> usize {
    text.len()
}

// keep the ops import used by callers that add entries
#[allow(dead_code)]
fn _ops() -> bool {
    ops::truthy(&JsValue::Bool(true))
}
