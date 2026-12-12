//! The Rust port of `runLibraryScript` (`rust/parity/core/library.ts`): the value-level library
//! codec and stored schemas over marker JSON. Chained functions and error text follow the TS
//! exports they stand for.

#![forbid(unsafe_code)]

use core_library::{schemas, stored};
use js_value::JsValue;
use serde_json::{Map, Value};

type R<T> = Result<T, String>;

/// `String(value)` for the op name, as the TS driver prints it.
fn js_text(value: &JsValue) -> String {
    match value {
        JsValue::Undefined => "undefined".to_owned(),
        JsValue::Null => "null".to_owned(),
        JsValue::Bool(b) => b.to_string(),
        JsValue::Number(n) => js_json::number_to_string(*n),
        JsValue::String(units) => String::from_utf16_lossy(units),
        JsValue::Array(items) => items.iter().map(js_text).collect::<Vec<_>>().join(","),
        JsValue::Object(_) => "[object Object]".to_owned(),
        JsValue::Map(_) => "[object Map]".to_owned(),
        JsValue::Set(_) => "[object Set]".to_owned(),
        _ => String::new(),
    }
}

fn field(op: &JsValue, key: &str) -> R<JsValue> {
    stored::own(op, key).ok_or_else(|| format!("\"{key}\" is required"))
}

/// `runLibraryScript(script)`: a JSON list of ops, their results as encoded strings.
pub fn run_library_script(script: String) -> R<String> {
    let parsed: Value =
        serde_json::from_str(&script).map_err(|_| "invalid script JSON".to_owned())?;
    let Value::Array(ops) = parsed else {
        return Err("script is not a JSON list".into());
    };
    let mut results: Vec<String> = Vec::new();
    for raw in ops {
        let json = serde_json::to_string(&raw).map_err(|error| error.to_string())?;
        let op = decode_marker(&serde_json::from_str(&json).map_err(|e| e.to_string())?)?;
        if !matches!(op, JsValue::Object(_)) {
            return Err("op is not an object".into());
        }
        let name = js_text(&stored::own(&op, "op").unwrap_or(JsValue::Undefined));
        let encoded = match name.as_str() {
            "deserializeRevision" => {
                let revision = field(&op, "revision")?;
                core_library::revision::deserialize_revision(&revision)?;
                core_library::revision::dump_revision(&revision)
            }
            "validateRevision" => {
                let revision = field(&op, "revision")?;
                let graph = core_library::revision::deserialize_revision(&revision)?;
                match core_library::validate::validate_revision(&revision, &graph) {
                    Ok(()) => JsValue::Object(js_value::JsObject::from_iter([(
                        "ok",
                        JsValue::Bool(true),
                    )])),
                    Err(message) => {
                        return Err(format!("LibraryRevisionIntegrityError: {message}"));
                    }
                }
            }
            "canonicalCreate" => core_library::create::create_canonicals(&field(&op, "input")?)?,
            "createRevision" => {
                let (manifest, graph) =
                    core_library::create::create_revision(&field(&op, "input")?)?;
                core_library::create::dump_create(&manifest, &graph)
            }
            "roundTripRevision" => {
                let revision = field(&op, "revision")?;
                let graph_value = stored::own(&revision, "graph").unwrap_or(JsValue::Undefined);
                if let Some(JsValue::Array(pairs)) = stored::own(&graph_value, "nodes") {
                    for pair in pairs {
                        let JsValue::Array(pair) = pair else { continue };
                        let [_, node] = pair.as_slice() else {
                            continue;
                        };
                        core_library::revision::check_typed_node(node)?;
                    }
                }
                let graph = core_library::revision::deserialize_revision(&revision)?;
                let manifest = stored::own(&revision, "manifest").unwrap_or(JsValue::Undefined);
                stored::serialize_typed_revision(&manifest, &graph)?
            }
            "serializeRevision" => stored::serialize_revision(&field(&op, "revision")?)?,
            "encodeStoredRevision" => stored::encode_stored_revision(&field(&op, "revision")?)?,
            "decodeStoredValue" => stored::decode_stored_value(&field(&op, "value")?)?,
            "parseStoredRevisionSchema" => schemas::parse_stored_revision(&field(&op, "value")?)?,
            "parseLibrarySummarySchema" => schemas::parse_summary(&field(&op, "value")?),
            "parseStoredLatestManifestSchema" => {
                schemas::parse_latest_manifest(&field(&op, "value")?)
            }
            other => return Err(format!("unknown op \"{other}\"")),
        };
        results.push(encode(&encoded));
    }
    serde_json::to_string(&results).map_err(|error| error.to_string())
}

/// The parity driver's `decode` markers: `$map`, `$bytes` (only as a byte array), `$undefined`,
/// `$num`, `$object`, `$set`, `$buffer` and `$utf16`. A `$bytes` with any other value stays a
/// plain object, as the TS decoder leaves it.
fn decode_marker(json: &Value) -> R<JsValue> {
    match json {
        Value::Null => Ok(JsValue::Null),
        Value::Bool(b) => Ok(JsValue::Bool(*b)),
        Value::Number(n) => Ok(JsValue::Number(n.as_f64().unwrap_or(f64::NAN))),
        Value::String(units) => Ok(JsValue::String(units.encode_utf16().collect())),
        Value::Array(items) => Ok(JsValue::Array(
            items.iter().map(decode_marker).collect::<Result<_, _>>()?,
        )),
        Value::Object(entries) => {
            if entries.len() == 1 {
                let Some((key, inner)) = entries.iter().next() else {
                    return Ok(JsValue::Undefined);
                };
                match (key.as_str(), inner) {
                    ("$undefined", Value::Bool(true)) => return Ok(JsValue::Undefined),
                    ("$object", Value::Object(inner)) => {
                        return object_marker(inner);
                    }
                    ("$map", Value::Array(pairs)) => {
                        let mut map = Vec::new();
                        for pair in pairs {
                            let Value::Array(pair) = pair else { continue };
                            let [k, v] = pair.as_slice() else { continue };
                            let mut key = decode_marker(k)?;
                            if let JsValue::Number(n) = &mut key {
                                *n += 0.0;
                            }
                            map.push((key, decode_marker(v)?));
                        }
                        return Ok(JsValue::Map(map));
                    }
                    ("$set", Value::Array(items)) => {
                        return Ok(JsValue::Set(
                            items.iter().map(decode_marker).collect::<Result<_, _>>()?,
                        ));
                    }
                    ("$bytes", Value::Array(items)) => {
                        let bytes = items.iter().map(byte_of).collect::<Option<Vec<u8>>>();
                        if let Some(bytes) = bytes {
                            return Ok(JsValue::Bytes(bytes));
                        }
                    }
                    ("$buffer", Value::Array(items)) => {
                        let bytes = items.iter().map(byte_of).collect::<Option<Vec<u8>>>();
                        if let Some(bytes) = bytes {
                            return Ok(JsValue::Bytes(bytes));
                        }
                    }
                    ("$num", Value::String(kind)) => {
                        return Ok(match kind.as_str() {
                            "NaN" => JsValue::Number(f64::NAN),
                            "Infinity" => JsValue::Number(f64::INFINITY),
                            "-Infinity" => JsValue::Number(f64::NEG_INFINITY),
                            "-0" => JsValue::Number(-0.0),
                            _ => JsValue::Undefined,
                        });
                    }
                    _ => {}
                }
            }
            object_marker(entries)
        }
    }
}

fn object_marker(entries: &Map<String, Value>) -> R<JsValue> {
    let mut object = js_value::JsObject::new();
    for (key, value) in entries {
        object.insert(key.as_str(), decode_marker(value)?);
    }
    Ok(JsValue::Object(object))
}

/// The parity `encode`: plain JSON, `undefined` and `-0`/NaN markers, `Map`/`Set`/bytes markers.
/// Unlike `js_value::to_marker_json`, a plain object that happens to look like a marker is written
/// as it is, which the library codec uses for its `{$bytes: base64}` tags.
fn encode(value: &JsValue) -> String {
    match value {
        JsValue::Undefined => "{\"$undefined\":true}".to_owned(),
        JsValue::Null => "null".to_owned(),
        JsValue::Bool(b) => b.to_string(),
        JsValue::Number(n) => sg_json_number(*n),
        JsValue::String(units) => {
            if char::decode_utf16(units.iter().copied()).all(|c| c.is_ok()) {
                String::from_utf16_lossy(&js_json::stringify(&js_json::Json::Str(units.clone())))
            } else {
                let items: Vec<String> = units.iter().map(|u| u.to_string()).collect();
                format!("{{\"$utf16\":[{}]}}", items.join(","))
            }
        }
        JsValue::BigInt(text) => format!(
            "{{\"$bigint\":{}}}",
            String::from_utf16_lossy(&js_json::stringify(&js_json::Json::Str(
                text.encode_utf16().collect()
            )))
        ),
        JsValue::Array(items) => format!(
            "[{}]",
            items.iter().map(encode).collect::<Vec<_>>().join(",")
        ),
        JsValue::Object(object) => {
            let parts: Vec<String> = object
                .iter()
                .map(|(key, item)| {
                    let key = String::from_utf16_lossy(&js_json::stringify(&js_json::Json::Str(
                        key.to_vec(),
                    )));
                    format!("{key}:{}", encode(item))
                })
                .collect();
            format!("{{{}}}", parts.join(","))
        }
        JsValue::Map(entries) => {
            let parts: Vec<String> = entries
                .iter()
                .map(|(key, item)| format!("[{},{}]", encode(key), encode(item)))
                .collect();
            format!("{{\"$map\":[{}]}}", parts.join(","))
        }
        JsValue::Set(items) => format!(
            "{{\"$set\":[{}]}}",
            items.iter().map(encode).collect::<Vec<_>>().join(",")
        ),
        JsValue::Bytes(bytes) | JsValue::Buffer(bytes) => format!(
            "{{\"$bytes\":[{}]}}",
            bytes
                .iter()
                .map(|b| b.to_string())
                .collect::<Vec<_>>()
                .join(",")
        ),
        _ => "{\"$undefined\":true}".to_owned(),
    }
}

fn sg_json_number(n: f64) -> String {
    if n.is_nan() {
        return "{\"$num\":\"NaN\"}".to_owned();
    }
    if n == f64::INFINITY {
        return "{\"$num\":\"Infinity\"}".to_owned();
    }
    if n == f64::NEG_INFINITY {
        return "{\"$num\":\"-Infinity\"}".to_owned();
    }
    if n == 0.0 && n.is_sign_negative() {
        return "{\"$num\":\"-0\"}".to_owned();
    }
    js_json::number_to_string(n)
}

/// `isByte`: an integer number from 0 to 255, as `100.0` counts too.
fn byte_of(item: &Value) -> Option<u8> {
    let n = item.as_f64()?;
    if n.fract() != 0.0 || !(0.0..=255.0).contains(&n) {
        return None;
    }
    Some(n as u8)
}
