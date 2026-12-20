//! `deserializeLibraryRevision`: a graph built from the serialized revision shape, decoded the
//! way the E3c pairdraw paste decodes a node object (`decode_node_patch`, missing members filled
//! with the canonical `$undefined` marker, `createNode` defaults applied).

use std::cell::RefCell;
use std::rc::Rc;

use js_value::{JsObject, JsValue};
use scene_graph::scene::Graph;
use scene_graph::scene::fields::PatchExt;
use scene_graph::scene::variables::{model::read_collection, model::read_variable};
use scene_graph::types::{Field, JsString, NodePatch, SceneNode, Val, decode_node_patch};
use serde_json::{Value, json};

use crate::stored::own;

type R<T> = Result<T, String>;

/// The input fields the typed decoder refused, by serialized node id.
pub type NodeOverlays = std::collections::HashMap<String, Vec<(String, Value)>>;

/// Per-graph memory of the input revision: each node's original JSON value, the fields the
/// typed decoder refused, and the original `rootId`. A port keeps what the typed graph cannot
/// hold and restores it when serializing, as TS keeps the raw node objects.
#[derive(Clone, Default)]
pub struct GraphRaw {
    pub nodes: std::collections::HashMap<JsString, JsValue>,
    pub overlays: NodeOverlays,
    pub root_id: Option<JsValue>,
}

fn with_graph_raw<R>(graph: &Graph, f: impl FnOnce(&mut GraphRaw) -> R) -> R {
    graph.extension::<GraphRaw, R>(f)
}

/// The original node values and refused fields stored for `graph`.
pub fn graph_raw(graph: &Graph) -> GraphRaw {
    with_graph_raw(graph, |raw| raw.clone())
}

/// Copies a node's original value and refused fields when a copy creates a new node.
pub fn copy_raw_node(source: &Graph, source_id: &JsString, target: &Graph, target_id: &JsString) {
    let raw = with_graph_raw(source, |raw| {
        (
            raw.nodes.get(source_id).cloned(),
            raw.overlays
                .get(&String::from_utf16_lossy(&source_id.0))
                .cloned(),
        )
    });
    with_graph_raw(target, |target_raw| {
        if let Some(node) = raw.0 {
            target_raw.nodes.insert(target_id.clone(), node);
        }
        if let Some(overlays) = raw.1 {
            target_raw
                .overlays
                .insert(String::from_utf16_lossy(&target_id.0), overlays);
        }
    });
}

fn top_level_path(path: &str) -> String {
    if let Some(inner) = path
        .strip_prefix("[\"")
        .and_then(|rest| rest.strip_suffix("\"]"))
    {
        return inner.replace("\\\"", "\"");
    }
    let end = path.find(['.', '[']).unwrap_or(path.len());
    path[..end].to_owned()
}

/// `updateNode` marks the node's source metadata edited; a raw node whose `source` object is
/// missing throws as TS's `markSourceFieldsEdited` does.
pub fn assert_raw_source_editable(graph: &Graph, id: &JsString) -> R<()> {
    let raw = with_graph_raw(graph, |raw| raw.nodes.get(id).cloned());
    let Some(JsValue::Object(object)) = raw else {
        return Ok(());
    };
    match object.get("source") {
        None | Some(JsValue::Undefined) => Err(
            "TypeError: Cannot read properties of undefined (reading 'editedFields')".into(),
        ),
        Some(JsValue::Null) => {
            Err("TypeError: Cannot read properties of null (reading 'editedFields')".into())
        }
        Some(JsValue::Object(source)) => match source.get("editedFields") {
            None | Some(JsValue::Undefined) => Err(
                "TypeError: undefined is not iterable (cannot read property Symbol(Symbol.iterator))"
                    .into(),
            ),
            _ => Ok(()),
        },
        Some(_) => Err(
            "TypeError: undefined is not iterable (cannot read property Symbol(Symbol.iterator))"
                .into(),
        ),
    }
}

/// Drops the refused-field records of fields an update rewrote (the new typed value wins).
pub fn clear_raw_overlays(graph: &Graph, id: &JsString, patch: &NodePatch) {
    let names: Vec<&str> = patch.0.iter().map(|field| field.name()).collect();
    with_graph_raw(graph, |raw| {
        let key = String::from_utf16_lossy(&id.0);
        if let Some(list) = raw.overlays.get_mut(&key) {
            list.retain(|(path, _)| !names.contains(&top_level_path(path).as_str()));
            if list.is_empty() {
                raw.overlays.remove(&key);
            }
        }
    });
}

fn merge_ts_value(
    raw: &JsValue,
    typed: &JsValue,
    overrides: &std::collections::HashSet<String>,
) -> JsValue {
    match (raw, typed) {
        (JsValue::Object(raw_object), JsValue::Object(typed_object)) => {
            let mut out = JsObject::new();
            for (key, raw_value) in raw_object.iter() {
                let name = String::from_utf16_lossy(key);
                if overrides.contains(&name) {
                    out.insert(key, raw_value.clone());
                } else if let Some(typed_value) = typed_object.get(key) {
                    out.insert(key, merge_ts_value(raw_value, typed_value, overrides));
                } else {
                    out.insert(key, raw_value.clone());
                }
            }
            JsValue::Object(out)
        }
        (JsValue::Array(raw_items), JsValue::Array(typed_items))
            if raw_items.len() == typed_items.len() =>
        {
            JsValue::Array(
                raw_items
                    .iter()
                    .zip(typed_items)
                    .map(|(raw, typed)| merge_ts_value(raw, typed, overrides))
                    .collect(),
            )
        }
        (_, typed) => typed.clone(),
    }
}

/// Merges a node's original value order with the typed graph's values, keeping a refused field's
/// original value whole.
pub fn merge_node_with_raw(id: &JsString, typed: &JsValue, raw: &GraphRaw) -> JsValue {
    let Some(raw_node) = raw.nodes.get(id) else {
        return typed.clone();
    };
    let overrides: std::collections::HashSet<String> = raw
        .overlays
        .get(&String::from_utf16_lossy(&id.0))
        .map(|list| list.iter().map(|(path, _)| top_level_path(path)).collect())
        .unwrap_or_default();
    merge_ts_value(raw_node, typed, &overrides)
}

fn list_field(graph: &JsValue, key: &str) -> R<Vec<JsValue>> {
    match own(graph, key) {
        Some(JsValue::Array(items)) => Ok(items),
        Some(JsValue::Undefined) | None => {
            Err("TypeError: Cannot read properties of undefined (reading 'map')".to_owned())
        }
        Some(JsValue::Null) => {
            Err("TypeError: Cannot read properties of null (reading 'map')".to_owned())
        }
        Some(_) => Err(format!(
            "TypeError: revision.graph.{key}.map is not a function"
        )),
    }
}

pub fn text(value: &JsValue) -> String {
    match value {
        JsValue::String(units) => String::from_utf16_lossy(units),
        _ => String::new(),
    }
}

fn entries(value: Option<JsValue>) -> Vec<(JsValue, JsValue)> {
    match value {
        Some(JsValue::Map(entries)) => entries,
        // A serialized revision keeps its tables as ordered pair lists; the marker form passes
        // them as a Map. `new Map(pairs)` accepts both.
        Some(JsValue::Array(items)) => items
            .into_iter()
            .filter_map(|item| match item {
                JsValue::Array(pair) => {
                    let mut pair = pair.into_iter();
                    Some((pair.next()?, pair.next()?))
                }
                _ => None,
            })
            .collect(),
        _ => Vec::new(),
    }
}

/// `fillUndefined` of the paste decoder: mark the member at `path` with `$undefined`.
fn fill_undefined(value: &mut Value, path: &str) -> bool {
    let segments = path_segments(path);
    let Some((last, parents)) = segments.split_last() else {
        return false;
    };
    let mut current = value;
    for segment in parents {
        current = match segment.parse::<usize>() {
            Ok(index) => match current {
                Value::Array(items) => match items.get_mut(index) {
                    Some(item) => item,
                    None => return false,
                },
                _ => return false,
            },
            Err(_) => match current {
                Value::Object(entries) => match entries.get_mut(segment.as_str()) {
                    Some(item) => item,
                    None => return false,
                },
                _ => return false,
            },
        };
    }
    if let Ok(index) = last.parse::<usize>() {
        matches!(current, Value::Array(items) if items.get(index).is_some())
    } else if let Value::Object(entries) = current {
        entries
            .insert(last.clone(), json!({"$undefined": true}))
            .is_none()
    } else {
        false
    }
}

/// A serialized node object as the patch `createNode` applies, filling absent members the way a
/// canonical node spells `undefined`.
fn node_patch(node: &JsValue) -> Option<(NodePatch, Vec<(String, Value)>)> {
    let mut value: Value = serde_json::from_str(&js_value::to_marker_json(node)).ok()?;
    if let Value::Object(entries) = &mut value
        && let Some(Value::Array(fills)) = entries.get_mut("fills")
    {
        for fill in fills {
            if let Value::Object(fill) = fill {
                if !fill.contains_key("color") {
                    fill.insert("color".to_owned(), json!({"r": 0, "g": 0, "b": 0, "a": 0}));
                }
                if !fill.contains_key("visible") {
                    fill.insert("visible".to_owned(), json!(true));
                }
                if !fill.contains_key("opacity") {
                    fill.insert("opacity".to_owned(), json!(1));
                }
            }
        }
    }
    let mut overlays = Vec::new();
    let mut filled: std::collections::HashSet<String> = std::collections::HashSet::new();
    for _ in 0..1000 {
        match decode_node_patch(&serde_json::to_string(&value).ok()?) {
            Ok(patch) => return Some((patch, overlays)),
            Err(error) => {
                let rest = error.strip_prefix("InvalidField: ")?;
                if let Some(path) = rest.strip_suffix(": missing") {
                    if filled.insert(path.to_owned()) {
                        if !fill_undefined(&mut value, path) {
                            return None;
                        }
                    } else {
                        let parent = path.rsplit_once('.').map_or(path, |(parent, _)| parent);
                        let (path, removed) = remove_field(&mut value, parent)?;
                        overlays.push((path, removed));
                    }
                } else {
                    let path = rest.rsplit_once(": ").map_or(rest, |(path, _)| path);
                    let (path, removed) = remove_field(&mut value, path)?;
                    overlays.push((path, removed));
                }
            }
        }
    }
    None
}

/// Removes the value at `path`, returning it with the path when the path leads into the value.
fn remove_field(value: &mut Value, path: &str) -> Option<(String, Value)> {
    if let Some(inner) = path
        .strip_prefix("[\"")
        .and_then(|rest| rest.strip_suffix("\"]"))
    {
        let key = inner.replace("\\\"", "\"");
        return value
            .as_object_mut()?
            .remove(&key)
            .map(|removed| (path.to_owned(), removed));
    }
    let segments = path_segments(path);
    let (last, parents) = segments.split_last()?;
    let mut current = value;
    for segment in parents {
        current = match segment.parse::<usize>() {
            Ok(index) => current.as_array_mut()?.get_mut(index)?,
            Err(_) => current.as_object_mut()?.get_mut(segment.as_str())?,
        };
    }
    if let Ok(index) = last.parse::<usize>() {
        let items = current.as_array_mut()?;
        if index >= items.len() {
            return None;
        }
        Some((path.to_owned(), items.remove(index)))
    } else {
        current
            .as_object_mut()?
            .remove(last.as_str())
            .map(|removed| (path.to_owned(), removed))
    }
}

fn path_segments(path: &str) -> Vec<String> {
    path.split('.')
        .flat_map(|part| {
            let mut out = Vec::new();
            let (name, mut rest) = match part.find('[') {
                None => (part, ""),
                Some(at) => (&part[..at], &part[at..]),
            };
            out.push(name.to_owned());
            while let Some(inner) = rest.strip_prefix('[') {
                let Some(end) = inner.find(']') else { break };
                out.push(inner[..end].to_owned());
                rest = &inner[end + 1..];
            }
            out
        })
        .filter(|segment| !segment.is_empty())
        .collect()
}

/// The typed checker's verdict on a serialized node object (`decode_node`, whole node).
pub fn check_typed_node(node: &JsValue) -> R<()> {
    let value: Value =
        serde_json::from_str(&js_value::to_marker_json(node)).map_err(|error| error.to_string())?;
    let text = serde_json::to_string(&value).map_err(|error| error.to_string())?;
    scene_graph::types::decode_node(&text).map(|_| ())
}

/// `deserializeLibraryRevision(revision)`: the revision's graph, with node ids as serialized.
pub fn deserialize_revision(revision: &JsValue) -> R<Graph> {
    deserialize_revision_with_overlays(revision).map(|(graph, _)| graph)
}

/// `deserialize_revision`, plus the input fields the typed decoder refused, by node id.
pub fn deserialize_revision_with_overlays(revision: &JsValue) -> R<(Graph, NodeOverlays)> {
    let graph_value = own(revision, "graph").ok_or_else(|| {
        "TypeError: Cannot read properties of undefined (reading 'rootId')".to_owned()
    })?;
    // TS reads `revision.graph.rootId` before anything else on the graph.
    match &graph_value {
        JsValue::Undefined => {
            return Err(
                "TypeError: Cannot read properties of undefined (reading 'rootId')".to_owned(),
            );
        }
        JsValue::Null => {
            return Err("TypeError: Cannot read properties of null (reading 'rootId')".to_owned());
        }
        _ => {}
    }
    let mut counter = 0u64;
    let ids: scene_graph::scene::IdGen = Rc::new(RefCell::new(move |_: &Graph| {
        counter += 1;
        format!("library-scratch:{counter}")
    }));
    let mut scratch = Graph::new(ids)?;
    let page = scratch
        .get_pages(false)
        .into_iter()
        .next()
        .unwrap_or_else(|| scratch.root_id().clone());
    let root_id = own(&graph_value, "rootId").map_or(JsString::from("0:1"), |v| {
        JsString(text(&v).encode_utf16().collect())
    });
    let mut nodes: indexmap::IndexMap<JsString, SceneNode> = indexmap::IndexMap::new();
    let mut raw_nodes: std::collections::HashMap<JsString, JsValue> =
        std::collections::HashMap::new();
    let mut overlays: NodeOverlays = std::collections::HashMap::new();
    let node_values = list_field(&graph_value, "nodes")?;
    let image_values = list_field(&graph_value, "images")?;
    for pair in node_values {
        let JsValue::Array(pair) = pair else { continue };
        let [id, node] = pair.as_slice() else {
            continue;
        };
        let id_text = JsString::from(text(id).as_str());
        raw_nodes.insert(id_text.clone(), node.clone());
        let kind = own(node, "type").map_or_else(|| "RECTANGLE".to_owned(), |v| text(&v));
        let decoded = node_patch(node)
            .and_then(|(mut patch, dropped)| {
                if !dropped.is_empty() {
                    overlays.insert(String::from_utf16_lossy(&id_text.0), dropped);
                }
                patch.drop_key("id");
                patch.drop_key("parentId");
                patch.drop_key("childIds");
                scratch.create_node(&kind, &page, &patch).ok()
            })
            .unwrap_or_else(|| {
                scratch
                    .create_node(&kind, &page, &NodePatch(Vec::new()))
                    .or_else(|_| scratch.create_node("RECTANGLE", &page, &NodePatch(Vec::new())))
                    .unwrap_or_else(|_| page.clone())
            });
        let Some(mut built) = scratch.node(&decoded).cloned() else {
            continue;
        };
        built.id = Field::Value(id_text.clone());
        built.parent_id = match own(node, "parentId") {
            Some(JsValue::String(parent)) => Field::Value(Some(JsString(parent))),
            Some(JsValue::Null) => Field::Value(None),
            _ => Field::Absent,
        };
        built.child_ids = match own(node, "childIds") {
            Some(JsValue::Array(ids)) => Field::Value(
                ids.iter()
                    .map(|id| JsString(text(id).encode_utf16().collect()))
                    .collect(),
            ),
            _ => Field::Absent,
        };
        if matches!(built.guides, Field::Absent | Field::Undefined) {
            built.guides = Field::Value(Vec::new());
        }
        nodes.insert(id_text, built);
    }
    scratch.replace_nodes(nodes, root_id.clone());
    for pair in image_values {
        let JsValue::Array(pair) = pair else { continue };
        let [hash, bytes] = pair.as_slice() else {
            continue;
        };
        let bytes = match bytes {
            JsValue::Bytes(bytes) | JsValue::Buffer(bytes) => bytes.clone(),
            JsValue::Array(items) => items
                .iter()
                .map(|item| match item {
                    JsValue::Number(n) => (n.trunc().rem_euclid(256.0)) as u8,
                    _ => 0,
                })
                .collect(),
            _ => Vec::new(),
        };
        scratch.set_image(JsString(text(hash).encode_utf16().collect()), bytes);
    }
    for (_, collection) in entries(own(&graph_value, "variableCollections")) {
        scratch.add_collection(read_collection(Val::revive(js_value::to_json(
            &collection,
        )))?)?;
    }
    for (_, variable) in entries(own(&graph_value, "variables")) {
        scratch.add_variable(read_variable(Val::revive(js_value::to_json(&variable)))?)?;
    }
    for (collection, mode) in entries(own(&graph_value, "activeMode")) {
        scratch.set_active_mode(
            JsString::from(text(&collection).as_str()),
            JsString::from(text(&mode).as_str()),
        );
    }
    if let Some(color) = own(&graph_value, "documentColorSpace") {
        scratch.document_color_space = JsString::from(text(&color).as_str());
    }
    let raw_root = own(&graph_value, "rootId").unwrap_or(JsValue::Undefined);
    with_graph_raw(&scratch, |raw| {
        raw.nodes = raw_nodes;
        raw.overlays = overlays.clone();
        raw.root_id = Some(raw_root);
    });
    Ok((scratch, overlays))
}

/// The fields both sides can read from the input, plus the counts the built graph reports.
pub fn dump_revision(revision: &JsValue) -> JsValue {
    let graph_value = own(revision, "graph").unwrap_or(JsValue::Undefined);
    let nodes: Vec<JsValue> = match own(&graph_value, "nodes") {
        Some(JsValue::Array(items)) => items
            .iter()
            .filter_map(|pair| {
                let JsValue::Array(pair) = pair else {
                    return None;
                };
                let [id, node] = pair.as_slice() else {
                    return None;
                };
                let field = |key: &str| own(node, key).unwrap_or(JsValue::Undefined);
                Some(JsValue::Array(vec![
                    id.clone(),
                    JsValue::Object(JsObject::from_iter([
                        ("type", field("type")),
                        ("name", field("name")),
                        ("parentId", field("parentId")),
                        ("childIds", field("childIds")),
                        ("width", field("width")),
                        ("height", field("height")),
                    ])),
                ]))
            })
            .collect(),
        _ => Vec::new(),
    };
    let images = entries(own(&graph_value, "images"))
        .into_iter()
        .map(|(hash, bytes)| {
            let length = match bytes {
                JsValue::Bytes(bytes) | JsValue::Buffer(bytes) => bytes.len() as f64,
                JsValue::Array(items) => items.len() as f64,
                _ => 0.0,
            };
            JsValue::Array(vec![hash, JsValue::Number(length)])
        })
        .collect();
    JsValue::Object(JsObject::from_iter([
        (
            "rootId",
            own(&graph_value, "rootId").unwrap_or(JsValue::Undefined),
        ),
        ("nodes", JsValue::Array(nodes)),
        ("images", JsValue::Array(images)),
    ]))
}
