use core_editor::e11::run_op;
use js_json::Json;
use scene_graph::scene::Graph;
use scene_graph::scene::components::locale_compare;
use scene_graph::types::{JsString, encode_node};
use serde_json::{Map, Value};
use sg_script::Script;
use sha2::{Digest, Sha256};

use crate::convert::{f64_to_json_number, js_value_to_json};

/// The row's `id` field.
fn id_of(value: &Value) -> &str {
    value.get("id").and_then(Value::as_str).unwrap_or("")
}

/// `a.localeCompare(b)`, as the oracle sorts ids (`dump.ts`).
fn locale_cmp(a: &str, b: &str) -> std::cmp::Ordering {
    let a: Vec<u16> = a.encode_utf16().collect();
    let b: Vec<u16> = b.encode_utf16().collect();
    if locale_compare(&a, &b) < 0.0 {
        std::cmp::Ordering::Less
    } else if locale_compare(&a, &b) > 0.0 {
        std::cmp::Ordering::Greater
    } else {
        std::cmp::Ordering::Equal
    }
}

/// Own keys sorted by UTF-16 code units at every level, the order `dump.ts` writes.
fn sort_value(value: Value) -> Value {
    match value {
        Value::Object(map) => {
            let mut keys: Vec<String> = map.keys().cloned().collect();
            keys.sort_by(|a, b| a.encode_utf16().cmp(b.encode_utf16()));
            let mut out = Map::new();
            for key in keys {
                if let Some(v) = map.get(&key) {
                    out.insert(key, sort_value(v.clone()));
                }
            }
            Value::Object(out)
        }
        Value::Array(items) => Value::Array(items.into_iter().map(sort_value).collect()),
        other => other,
    }
}

fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    let mut out = String::with_capacity(64);
    for b in digest {
        use std::fmt::Write as _;
        let _ = write!(out, "{b:02x}");
    }
    out
}

fn normalize_marker_value(value: &Value) -> Value {
    match value {
        Value::Null | Value::Bool(_) | Value::String(_) => value.clone(),
        Value::Number(n) => f64_to_json_number(n.as_f64().unwrap_or(0.0)),
        Value::Array(items) => Value::Array(items.iter().map(normalize_marker_value).collect()),
        Value::Object(map) => {
            if map.len() == 1 {
                if let Some(Value::String(num_str)) = map.get("$num") {
                    return match num_str.as_str() {
                        "-0" => Value::from(0),
                        "NaN" => Value::String("NaN".to_owned()),
                        "Infinity" => Value::String("Infinity".to_owned()),
                        "-Infinity" => Value::String("-Infinity".to_owned()),
                        other => Value::String(other.to_owned()),
                    };
                }
                if map.get("$undefined") == Some(&Value::Bool(true)) {
                    return Value::Null;
                }
                if let Some(Value::Array(units)) = map.get("$utf16") {
                    let u16s: Vec<u16> = units
                        .iter()
                        .filter_map(|v| v.as_u64().map(|n| n as u16))
                        .collect();
                    return Value::String(String::from_utf16_lossy(&u16s));
                }
                if let Some(Value::Array(bytes_arr)) = map.get("$bytes") {
                    let bytes: Vec<u8> = bytes_arr
                        .iter()
                        .filter_map(|v| v.as_u64().map(|n| n as u8))
                        .collect();
                    let mut out = Map::new();
                    out.insert("__bytes".to_owned(), Value::from(bytes.len() as u64));
                    out.insert("sha256".to_owned(), Value::String(sha256_hex(&bytes)));
                    return Value::Object(out);
                }
                if let Some(Value::Array(entries)) = map.get("$map") {
                    let mut pairs: Vec<(String, Value)> = entries
                        .iter()
                        .filter_map(|entry| {
                            let arr = entry.as_array()?;
                            if arr.len() != 2 {
                                return None;
                            }
                            let k = match normalize_marker_value(&arr[0]) {
                                Value::String(s) => s,
                                other => other.to_string(),
                            };
                            let v = normalize_marker_value(&arr[1]);
                            Some((k, v))
                        })
                        .collect();
                    pairs.sort_by(|(a, _), (b, _)| locale_cmp(a, b));
                    let mut out = Map::new();
                    for (k, v) in pairs {
                        out.insert(k, v);
                    }
                    return Value::Object(out);
                }
                if let Some(Value::Array(items)) = map.get("$set") {
                    let mut out: Vec<Value> = items.iter().map(normalize_marker_value).collect();
                    out.sort_by_key(|v| v.to_string());
                    return Value::Array(out);
                }
            }
            let mut out = Map::new();
            for (k, v) in map {
                if let Value::Object(inner) = v
                    && inner.len() == 1
                    && inner.get("$undefined") == Some(&Value::Bool(true))
                {
                    continue;
                }
                out.insert(k.clone(), normalize_marker_value(v));
            }
            Value::Object(out)
        }
    }
}

fn json_str_units(s: &str) -> Json {
    Json::Str(s.encode_utf16().collect())
}

fn units_key(k: &str) -> Vec<u16> {
    k.encode_utf16().collect()
}

fn figma_get(script: &mut Script, g: &mut Graph, node: Option<&str>, prop: &str) -> Option<Value> {
    let mut op = vec![(units_key("prop"), json_str_units(prop))];
    if let Some(n) = node {
        op.push((units_key("node"), json_str_units(n)));
    }
    let raw = run_op(script, g, "figmaGet", &op)?.ok()?;
    serde_json::from_str::<Value>(&raw).ok()
}

/// Produces a deterministic dump of the Rust document's state matching `rust/parity/mcp/dump.ts`.
pub fn dump_graph_state(script: &mut Script, g: &mut Graph) -> Value {
    let root_id = String::from_utf16_lossy(&g.root_id().0);

    let current_page_id = figma_get(script, g, None, "currentPageId")
        .and_then(|v| v.as_str().map(ToOwned::to_owned))
        .unwrap_or_else(|| {
            g.get_pages(false)
                .first()
                .map(|id| String::from_utf16_lossy(&id.0))
                .unwrap_or_else(|| root_id.clone())
        });

    let selection: Vec<Value> = figma_get(script, g, Some(&current_page_id), "selection")
        .and_then(|v| v.as_array().cloned())
        .map(|arr| {
            arr.into_iter()
                .filter_map(|item| {
                    item.get("$node")
                        .and_then(Value::as_str)
                        .map(|s| Value::String(s.to_owned()))
                })
                .collect()
        })
        .unwrap_or_default();

    let viewport = figma_get(script, g, None, "viewport")
        .map(|v| {
            let x = v
                .get("center")
                .and_then(|c| c.get("x"))
                .and_then(Value::as_f64)
                .unwrap_or(0.0);
            let y = v
                .get("center")
                .and_then(|c| c.get("y"))
                .and_then(Value::as_f64)
                .unwrap_or(0.0);
            let zoom = v.get("zoom").and_then(Value::as_f64).unwrap_or(1.0);
            let mut center = Map::new();
            center.insert("x".to_owned(), f64_to_json_number(x));
            center.insert("y".to_owned(), f64_to_json_number(y));
            let mut vp = Map::new();
            vp.insert("center".to_owned(), Value::Object(center));
            vp.insert("zoom".to_owned(), f64_to_json_number(zoom));
            Value::Object(vp)
        })
        .unwrap_or_else(|| {
            let mut center = Map::new();
            center.insert("x".to_owned(), Value::from(0));
            center.insert("y".to_owned(), Value::from(0));
            let mut vp = Map::new();
            vp.insert("center".to_owned(), Value::Object(center));
            vp.insert("zoom".to_owned(), Value::from(1));
            Value::Object(vp)
        });

    let mut nodes_with_id: Vec<(String, Value)> = g
        .nodes()
        .filter_map(|node| {
            let encoded = encode_node(node);
            let parsed = serde_json::from_str::<Value>(&encoded).ok()?;
            let id = parsed
                .get("id")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_owned();
            Some((id, sort_value(normalize_marker_value(&parsed))))
        })
        .collect();
    nodes_with_id.sort_by(|(a, _), (b, _)| locale_cmp(a, b));
    let nodes: Vec<Value> = nodes_with_id.into_iter().map(|(_, v)| v).collect();

    let vars_state = sg_variable_ops::variable_ops(script, g, "variablesState", &[])
        .and_then(Result::ok)
        .and_then(|raw| serde_json::from_str::<Value>(&raw).ok());

    let mut variables: Vec<Value> = vars_state
        .as_ref()
        .and_then(|v| v.get("variables"))
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .map(|v| sort_value(normalize_marker_value(v)))
                .collect()
        })
        .unwrap_or_default();
    variables.sort_by(|a, b| locale_cmp(id_of(a), id_of(b)));
    let mut collections: Vec<Value> = vars_state
        .as_ref()
        .and_then(|v| v.get("collections"))
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .map(|v| sort_value(normalize_marker_value(v)))
                .collect()
        })
        .unwrap_or_default();
    collections.sort_by(|a, b| locale_cmp(id_of(a), id_of(b)));
    let variable_collections = collections;

    let mut images_with_key: Vec<(String, &[u8])> = g
        .images
        .iter()
        .map(|(k, v)| (String::from_utf16_lossy(&k.0), v.as_slice()))
        .collect();
    images_with_key.sort_by(|(a, _), (b, _)| locale_cmp(a, b));
    let images: Vec<Value> = images_with_key
        .into_iter()
        .map(|(key, bytes)| {
            let mut entry = Map::new();
            entry.insert("key".to_owned(), Value::String(key));
            entry.insert("bytes".to_owned(), Value::from(bytes.len() as u64));
            entry.insert("sha256".to_owned(), Value::String(sha256_hex(bytes)));
            Value::Object(entry)
        })
        .collect();

    let design_memory = g
        .read_design_memory()
        .as_ref()
        .map(|value| sort_value(js_value_to_json(value)));

    let mut out = Map::new();
    out.insert("rootId".to_owned(), Value::String(root_id));
    out.insert("currentPageId".to_owned(), Value::String(current_page_id));
    out.insert("selection".to_owned(), Value::Array(selection));
    out.insert("viewport".to_owned(), viewport);
    out.insert("nodes".to_owned(), Value::Array(nodes));
    out.insert("variables".to_owned(), Value::Array(variables));
    out.insert(
        "variableCollections".to_owned(),
        Value::Array(variable_collections),
    );
    out.insert("images".to_owned(), Value::Array(images));
    // `designMemory: undefined` drops from JSON, as `JSON.stringify` drops it in the oracle.
    if let Some(design_memory) = design_memory {
        out.insert("designMemory".to_owned(), design_memory);
    }
    let _ = JsString::default();
    Value::Object(out)
}
