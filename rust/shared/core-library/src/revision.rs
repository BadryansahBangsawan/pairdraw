//! `deserializeLibraryRevision`: a graph built from the serialized revision shape, decoded the
//! way the E3c pairdraw paste decodes a node object (`decode_node_patch`, missing members filled
//! with the canonical `$undefined` marker, `createNode` defaults applied).

use std::cell::RefCell;
use std::rc::Rc;

use js_value::{JsObject, JsValue};
use scene_graph::scene::Graph;
use scene_graph::scene::fields::PatchExt;
use scene_graph::scene::variables::{model::read_collection, model::read_variable};
use scene_graph::types::{
    Field, JsString, NodePatch, SceneNode, Val, decode_node_patch, encode_node,
};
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
    /// The revision's original `activeMode` pairs and collection ids, to undo the typed
    /// `add_collection` default modes that TS's direct `activeMode` map never had.
    pub active_mode: Option<JsValue>,
    pub collection_ids: std::collections::HashSet<JsString>,
    /// Nodes copied by `createNode` + `cloneNodeProps`: their TS result has the node defaults.
    pub copied: std::collections::HashSet<JsString>,
    /// Each decoded node's typed value at decode time, to tell changed fields from raw ones.
    pub baseline: std::collections::HashMap<JsString, JsValue>,
}

fn with_graph_raw<R>(graph: &Graph, f: impl FnOnce(&mut GraphRaw) -> R) -> R {
    graph.extension::<GraphRaw, R>(f)
}

/// The original node values and refused fields stored for `graph`.
pub fn graph_raw(graph: &Graph) -> GraphRaw {
    with_graph_raw(graph, |raw| raw.clone())
}

/// TS `graph.getNode(id).id`: a decoded node keeps its raw `id` even when the graph table key
/// differs; a graph that never came from a revision uses its typed id.
pub fn node_id(graph: &Graph, id: &JsString) -> Option<JsString> {
    let (raw, copied) = with_graph_raw(graph, |raw| {
        (raw.nodes.get(id).cloned(), raw.copied.contains(id))
    });
    if copied {
        // A copied node's TS object is the fresh `createNode` result, whose id is the target id.
        return graph.node(id).and_then(|node| node.id.value().cloned());
    }
    match raw {
        Some(node) => match own(&node, "id") {
            Some(JsValue::String(units)) => Some(JsString(units)),
            _ => None,
        },
        None => graph.node(id).and_then(|node| node.id.value().cloned()),
    }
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
            target_raw.copied.insert(target_id.clone());
        }
        if let Some(overlays) = raw.1 {
            target_raw
                .overlays
                .insert(String::from_utf16_lossy(&target_id.0), overlays);
        }
    });
}

fn top_level_path(path: &str) -> String {
    path_segments(path).into_iter().next().unwrap_or_default()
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

/// Value equality for a decoded node's field against its decode baseline, ignoring object key
/// order (a construction-order pass may reorder keys without changing a field).
fn field_equal(left: &JsValue, right: &JsValue) -> bool {
    match (left, right) {
        (JsValue::Object(a), JsValue::Object(b)) => {
            a.len() == b.len()
                && a.iter()
                    .all(|(key, value)| b.get(key).is_some_and(|other| field_equal(value, other)))
        }
        (JsValue::Array(a), JsValue::Array(b)) => {
            a.len() == b.len() && a.iter().zip(b).all(|(x, y)| field_equal(x, y))
        }
        _ => left == right,
    }
}

/// A mutated field of a decoded node: the typed change wins where it differs from the decode
/// baseline, while raw nested fields the typed decoder could not hold keep their input values.
fn merge_changed_value(raw: &JsValue, typed: &JsValue, baseline: Option<&JsValue>) -> JsValue {
    if let (JsValue::Array(raw_items), JsValue::Array(typed_items)) = (raw, typed) {
        if raw_items.len() != typed_items.len() {
            return typed.clone();
        }
        let base_items = match baseline {
            Some(JsValue::Array(items)) => Some(items.as_slice()),
            _ => None,
        };
        return JsValue::Array(
            raw_items
                .iter()
                .zip(typed_items)
                .enumerate()
                .map(|(index, (raw_item, typed_item))| {
                    merge_changed_value(
                        raw_item,
                        typed_item,
                        base_items.and_then(|items| items.get(index)),
                    )
                })
                .collect(),
        );
    }
    let (JsValue::Object(raw_object), JsValue::Object(typed_object)) = (raw, typed) else {
        return typed.clone();
    };
    let base_object = match baseline {
        Some(JsValue::Object(object)) => Some(object),
        _ => None,
    };
    let unchanged = |key: &[u16], typed_value: &JsValue| {
        base_object
            .and_then(|base| base.get(key))
            .is_some_and(|base_value| field_equal(base_value, typed_value))
    };
    let mut out = JsObject::new();
    for (key, raw_value) in raw_object.iter() {
        let value = match typed_object.get(key) {
            Some(typed_value) if unchanged(key, typed_value) => raw_value.clone(),
            Some(typed_value) => merge_changed_value(
                raw_value,
                typed_value,
                base_object.and_then(|base| base.get(key)),
            ),
            None => raw_value.clone(),
        };
        out.insert(key, value);
    }
    for (key, typed_value) in typed_object.iter() {
        if !raw_object.contains_key(key) && !unchanged(key, typed_value) {
            out.insert(key, typed_value.clone());
        }
    }
    JsValue::Object(out)
}

/// Typed values win for a copied node (the `cloneNodeProps` result), keeping any raw-only nested
/// fields the typed decoder could not hold.
fn merge_typed_value(
    raw: &JsValue,
    typed: &JsValue,
    overrides: &std::collections::HashSet<String>,
) -> JsValue {
    match (raw, typed) {
        (JsValue::Object(raw_object), JsValue::Object(typed_object)) => {
            let mut out = JsObject::new();
            for (key, raw_value) in raw_object.iter() {
                let name = String::from_utf16_lossy(key);
                let value = if overrides.contains(&name) {
                    raw_value.clone()
                } else if let Some(typed_value) = typed_object.get(key) {
                    merge_typed_value(raw_value, typed_value, overrides)
                } else {
                    raw_value.clone()
                };
                out.insert(key, value);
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
                    .map(|(raw, typed)| merge_typed_value(raw, typed, overrides))
                    .collect(),
            )
        }
        (_, typed) => typed.clone(),
    }
}

/// Fields `cloneNodeProps` copies from a missing source property as `undefined` (`copyOpt`,
/// `structuredClone(undefined)` and plain reads), so a copied node keeps them as `undefined`
/// rather than the typed node default.
const CLONE_UNDEFINED_FIELDS: [&str; 18] = [
    "fills",
    "strokes",
    "effects",
    "layoutGrids",
    "styleRuns",
    "dashPattern",
    "fontVariations",
    "lineHeight",
    "fontFeatures",
    "textParagraphs",
    "textDecorationFills",
    "fillGeometry",
    "strokeGeometry",
    "gridChildHorizontalAlign",
    "gridChildVerticalAlign",
    "connectorControlPoints",
    "connectorCurveHandles",
    "source",
];

fn raw_component_is_null(raw: &JsObject) -> bool {
    matches!(raw.get("componentId"), Some(JsValue::Null))
}

/// A node's serialized value. A decoded node keeps its raw object for fields no library operation
/// wrote (the typed value replaces a mutated field). A copied node is a fresh `createNode`
/// result: typed values win, plus the defaults its raw source lacked, at their construction
/// positions.
pub fn merge_node_with_raw(id: &JsString, typed: &JsValue, raw: &GraphRaw) -> JsValue {
    let Some(raw_node) = raw.nodes.get(id) else {
        return typed.clone();
    };
    let (JsValue::Object(raw_object), JsValue::Object(typed_object)) = (raw_node, typed) else {
        return typed.clone();
    };
    let mut merged: Vec<(Vec<u16>, JsValue)> = Vec::new();
    if raw.copied.contains(id) {
        let overrides: std::collections::HashSet<String> = raw
            .overlays
            .get(&String::from_utf16_lossy(&id.0))
            .map(|list| list.iter().map(|(path, _)| top_level_path(path)).collect())
            .unwrap_or_default();
        // `createNode` keeps its defaults' key order and `Object.assign` appends raw-only keys
        // (unknown or extra node fields) at the end in the raw source's order.
        for (key, typed_value) in typed_object.iter() {
            let name = String::from_utf16_lossy(key);
            let value = match raw_object.get(key) {
                Some(raw_value) => {
                    if name == "type" {
                        // An unknown node type survives on the raw node object.
                        raw_value.clone()
                    } else if overrides.contains(&name) {
                        raw_value.clone()
                    } else if name == "id" || name == "parentId" || name == "childIds" {
                        // `cloneNodeProps` strips these; `createNode` assigns the copied node's own.
                        typed_value.clone()
                    } else {
                        merge_typed_value(raw_value, typed_value, &overrides)
                    }
                }
                None if CLONE_UNDEFINED_FIELDS.contains(&name.as_str()) => {
                    if name == "source" && !raw_component_is_null(raw_object) {
                        typed_value.clone()
                    } else {
                        JsValue::Undefined
                    }
                }
                None if name == "status" && raw_component_is_null(raw_object) => JsValue::Undefined,
                None => typed_value.clone(),
            };
            merged.push((key.to_vec(), value));
        }
        for (key, raw_value) in raw_object.iter() {
            if !typed_object.contains_key(key) {
                merged.push((key.to_vec(), raw_value.clone()));
            }
        }
    } else {
        let baseline = raw.baseline.get(id).and_then(|value| match value {
            JsValue::Object(object) => Some(object),
            _ => None,
        });
        let changed = |name: &str, typed_value: &JsValue| {
            !baseline.is_some_and(|base| {
                base.get(name)
                    .is_some_and(|base_value| field_equal(base_value, typed_value))
            })
        };
        for (key, raw_value) in raw_object.iter() {
            let name = String::from_utf16_lossy(key);
            let value = match typed_object.get(key) {
                Some(typed_value) if changed(&name, typed_value) => merge_changed_value(
                    raw_value,
                    typed_value,
                    baseline.and_then(|base| base.get(&name)),
                ),
                _ => raw_value.clone(),
            };
            merged.push((key.to_vec(), value));
        }
        for (typed_key, typed_value) in typed_object.iter() {
            let name = String::from_utf16_lossy(typed_key);
            if raw_object.contains_key(typed_key) || name == "guides" {
                continue;
            }
            if changed(&name, typed_value) {
                merged.push((typed_key.to_vec(), typed_value.clone()));
            }
        }
        if raw_object.get("guides").is_none()
            && let Some(guides) = typed_object.get("guides")
        {
            // `cloneLibraryNode` adds `guides: []` to a decoded node that lacks it, at the end.
            merged.push(("guides".encode_utf16().collect(), guides.clone()));
        }
    }
    let mut out = JsObject::new();
    for (key, value) in merged {
        out.insert(key.as_slice(), value);
    }
    JsValue::Object(out)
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
    let mut out = Vec::new();
    let mut rest = path;
    while !rest.is_empty() {
        if let Some(after) = rest.strip_prefix('.') {
            rest = after;
            continue;
        }
        if let Some(inner) = rest.strip_prefix('[') {
            if inner.starts_with('"') {
                // A quoted member (`Path::Member` writes keys that are not identifiers); scan the
                // JSON string so dots and closing brackets inside the key stay part of it.
                let mut escaped = false;
                let mut end = None;
                for (index, ch) in inner.char_indices() {
                    if escaped {
                        escaped = false;
                    } else if ch == '\\' {
                        escaped = true;
                    } else if ch == '"' {
                        end = Some(index);
                        break;
                    }
                }
                let Some(end) = end else { break };
                let quoted = &inner[..=end];
                let decoded = serde_json::from_str::<String>(quoted)
                    .unwrap_or_else(|_| quoted.trim_matches('"').to_owned());
                out.push(decoded);
                let Some(tail) = inner[end + 1..].strip_prefix(']') else {
                    break;
                };
                rest = tail;
            } else {
                let Some(end) = inner.find(']') else { break };
                out.push(inner[..end].to_owned());
                rest = &inner[end + 1..];
            }
        } else {
            let end = rest.find(['.', '[']).unwrap_or(rest.len());
            if end > 0 {
                out.push(rest[..end].to_owned());
            }
            rest = &rest[end..];
        }
    }
    out.into_iter()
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
                match scratch.create_node(&kind, &page, &patch) {
                    Ok(created) => Some(created),
                    // An unknown type has no typed defaults; keep the raw node's fields on a
                    // RECTANGLE stand-in so what was not mutated serializes as TS stored it.
                    Err(_) => scratch.create_node("RECTANGLE", &page, &patch).ok(),
                }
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
    let mut collection_ids: std::collections::HashSet<JsString> = std::collections::HashSet::new();
    for (id, collection) in entries(own(&graph_value, "variableCollections")) {
        collection_ids.insert(JsString::from(text(&id).as_str()));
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
    let raw_active_mode = own(&graph_value, "activeMode").unwrap_or(JsValue::Undefined);
    let mut baseline = std::collections::HashMap::new();
    for node in scratch.nodes() {
        let id = node.id.value().cloned().unwrap_or_default();
        if let Ok(value) = js_value::from_marker_json(&encode_node(node)) {
            baseline.insert(id, value);
        }
    }
    with_graph_raw(&scratch, |raw| {
        raw.nodes = raw_nodes;
        raw.overlays = overlays.clone();
        raw.baseline = baseline;
        raw.root_id = Some(raw_root);
        raw.active_mode = Some(raw_active_mode);
        raw.collection_ids = collection_ids;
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
