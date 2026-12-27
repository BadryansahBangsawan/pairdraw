//! The Rust port of `graph.ts`: chains `sg-script`, `sg-instance-ops`, `sg-variable-ops`
//! and `pairdraw-fig-graph` for `packages/fig`'s SceneGraph-taking exports (21 ops).

#![forbid(unsafe_code)]

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use fig_graph::checkpoint::{
    ComponentCheckpoint, RawCheckpoint, checkpoint_component, restore_component_checkpoint,
};
use fig_graph::component_values::{
    link_component_property_values, resolve_variant_property_values,
};
use fig_graph::connector::relink_connector_ends;
use fig_graph::export::text::{style_override_to_js, text_style_overrides};
use fig_graph::export::{SceneNodeToKiwiOptions, scene_node_to_kiwi};
use fig_graph::export_index::build_component_prop_index;
use fig_graph::fill_sizing::{OwnSizingField, fills_own_sizing_axis};
use fig_graph::fonts::{FontInput, derived_symbol_data_of, fig_font_entries, symbol_data_of};
use fig_graph::geometry::{definition_source, instance_export_address, snapshot_instance_geometry};
use fig_graph::guid::{Guid, string_to_guid};
use fig_graph::interpret::closure::{arena_from_occ, materialize_component_closure};
use fig_graph::interpret::{Interpreter, Options as InterpretOptions, Sink, Tree};
use fig_graph::linkage::link_imported_instance_children;
use fig_graph::live_edits::{reconcile_live_component_edits, sync_source_layers};
use fig_graph::materialize::{Occ, Options as MaterializeOptions, materialize_instance};
use fig_graph::metadata::apply_document_metadata;
use fig_graph::occurrence::{ComponentOccurrence, Occurrence};
use fig_graph::paint_bindings::apply_document_paint_bindings;
use fig_graph::replaced_layers::sync_instances_of_replacing_components;
use fig_graph::resolved_bindings::{
    apply_document_layout_bindings, apply_document_value_bindings, exported_node,
};
use fig_graph::source_children::{
    link_instance_source_children, map_instance_source_children, map_materialized_component_nodes,
    reconcile_occurrence_structure,
};
use fig_graph::variable_bindings::{
    build_asset_ref_to_var_guid_map, exported_variable_consumption_entries,
    override_variable_binding_entry, text_run_variable_entries, variable_alias,
    variable_binding_entry,
};
use fig_graph::variable_metadata::variable_metadata_node_change;
use fig_graph::variable_resources::{
    VariableResourceReporters, VariableResourceReports, holds_only_modelable_values,
    materialize_variable_resources,
};
use indexmap::IndexMap;
use js_json::Json;
use js_value::{JsObject, JsValue};
use scene_graph::scene::Graph;
use scene_graph::types::decode_node_patch;
use scene_graph::types::{
    ComponentPropertyType, JsString, NodeField, NodePatch, SceneNode, Slot, encode_node,
};
use sg_script::encode::{UNDEFINED, enc_ids, enc_js, enc_patch};
use sg_script::{Op, Script, read};

type R<T> = Result<T, String>;

/// The blob table as `{"$bytes":[..]}` markers, or `None` when an entry is not a byte array.
fn byte_blobs(blobs: &serde_json::Value) -> Option<serde_json::Value> {
    let mut out = Vec::new();
    for blob in blobs.as_array()? {
        let entries = blob.as_object()?;
        let (key, inner) = entries.iter().next()?;
        if entries.len() != 1 || (key != "$bytes" && key != "$buffer") {
            return None;
        }
        let bytes = inner
            .as_array()?
            .iter()
            .map(|b| b.as_u64().and_then(|b| u8::try_from(b).ok()))
            .collect::<Option<Vec<u8>>>()?;
        out.push(serde_json::json!({ "$bytes": bytes }));
    }
    Some(serde_json::Value::Array(out))
}

/// A thrown error as the script runner prints it: `Name: message`, `Error` when none is named.
fn thrown(message: String) -> String {
    let named = message.split_once(": ").is_some_and(|(name, _)| {
        !name.is_empty()
            && name.bytes().all(|b| b.is_ascii_alphanumeric())
            && name.ends_with("Error")
    });
    if named {
        message
    } else {
        format!("Error: {message}")
    }
}

fn units_str(units: &[u16]) -> String {
    String::from_utf16_lossy(units)
}

/// A parsed number as `serde_json` would write it: whole values in range stay integers (a byte
/// list is read back with `as_u64`), everything else is a float, and `-0` keeps its sign.
fn json_number(n: f64) -> serde_json::Number {
    let zero = n == 0.0;
    if n.is_finite() && !(zero && n.is_sign_negative()) && n.fract() == 0.0 {
        if (0.0..=u64::MAX as f64).contains(&n) {
            return serde_json::Number::from(n as u64);
        }
        if (i64::MIN as f64..=i64::MAX as f64).contains(&n) {
            return serde_json::Number::from(n as i64);
        }
    }
    serde_json::Number::from_f64(n).unwrap_or_else(|| serde_json::Number::from(0))
}

fn json_of(value: &Json) -> R<serde_json::Value> {
    // Built directly rather than through `js_json::stringify`, whose `String(x)` prints `-0` as
    // `0`: the script's `-0` must reach the port negative, as `JSON.parse` leaves it.
    Ok(match value {
        Json::Null => serde_json::Value::Null,
        Json::Bool(b) => serde_json::Value::Bool(*b),
        Json::Num(n) => serde_json::Value::Number(json_number(*n)),
        Json::Str(units) => serde_json::Value::String(String::from_utf16_lossy(units)),
        Json::Arr(items) => {
            serde_json::Value::Array(items.iter().map(json_of).collect::<R<Vec<_>>>()?)
        }
        Json::Obj(entries) => serde_json::Value::Object(
            entries
                .iter()
                .map(|(key, value)| Ok((String::from_utf16_lossy(key), json_of(value)?)))
                .collect::<R<serde_json::Map<_, _>>>()?,
        ),
    })
}

fn json_value(op: Op<'_>, key: &str) -> R<serde_json::Value> {
    match read::field(op, key) {
        Some(raw) => json_of(raw),
        None => Err(read::invalid(format!("\"{key}\" must be an object"))),
    }
}

fn node_ref<'g>(g: &'g Graph, op: Op<'_>, key: &str) -> R<&'g SceneNode> {
    let id = read::text(op, key)?;
    g.node(&id).ok_or_else(|| read::invalid("no such node"))
}

fn node_id_list(g: &Graph, op: Op<'_>, key: &str) -> R<Vec<JsString>> {
    let list = read::text_list(op, key)?;
    let mut out = Vec::with_capacity(list.len());
    for s in list {
        let id = JsString::from(s.as_str());
        if g.node(&id).is_none() {
            return Err(read::invalid("no such node"));
        }
        out.push(id);
    }
    Ok(out)
}

fn nullable_text(op: Op<'_>, key: &str) -> R<Option<JsString>> {
    match read::field(op, key) {
        None | Some(Json::Null) => Ok(None),
        Some(Json::Str(units)) => Ok(Some(JsString(units.clone()))),
        Some(_) => Err(read::invalid(format!("\"{key}\" must be a string or null"))),
    }
}

fn optional_num(op: Op<'_>, key: &str) -> R<Option<f64>> {
    match read::field(op, key) {
        None => Ok(None),
        Some(v) => match js_value::from_json(v)? {
            JsValue::Number(n) => Ok(Some(n)),
            _ => Err(read::invalid(format!("\"{key}\" must be a number"))),
        },
    }
}

fn read_guid(val: &JsValue, label: &str) -> R<Guid> {
    let JsValue::Object(obj) = val else {
        return Err(read::invalid(format!(
            "{label} must be {{sessionID, localID}}"
        )));
    };
    Guid::from_js_object(obj)
        .ok_or_else(|| read::invalid(format!("{label} must be {{sessionID, localID}}")))
}

fn optional_guid_map(op: Op<'_>, key: &str) -> R<Option<IndexMap<JsString, Guid>>> {
    match read::field(op, key) {
        None => Ok(None),
        Some(Json::Obj(entries)) => {
            let mut out = IndexMap::new();
            for (k, v) in entries {
                let decoded = js_value::from_json(v)?;
                let label = format!("\"{key}.{}\"", String::from_utf16_lossy(k));
                out.insert(JsString(k.clone()), read_guid(&decoded, &label)?);
            }
            Ok(Some(out))
        }
        Some(_) => Err(read::invalid(format!("\"{key}\" must be an object"))),
    }
}

fn guid_map(op: Op<'_>, key: &str) -> R<IndexMap<JsString, Guid>> {
    Ok(optional_guid_map(op, key)?.unwrap_or_default())
}

fn string_map(op: Op<'_>, key: &str, required: bool) -> R<Option<IndexMap<JsString, JsString>>> {
    match read::field(op, key) {
        None => {
            if required {
                Err(read::invalid(format!("\"{key}\" must be an object")))
            } else {
                Ok(None)
            }
        }
        Some(Json::Obj(entries)) => {
            let mut out = IndexMap::new();
            for (k, v) in entries {
                match v {
                    Json::Str(u) => {
                        out.insert(JsString(k.clone()), JsString(u.clone()));
                    }
                    _ => {
                        return Err(read::invalid(format!(
                            "\"{key}.{}\" must be a string",
                            String::from_utf16_lossy(k)
                        )));
                    }
                }
            }
            Ok(Some(out))
        }
        Some(_) => Err(read::invalid(format!("\"{key}\" must be an object"))),
    }
}

fn number_map(op: Op<'_>, key: &str) -> R<IndexMap<JsString, f64>> {
    let mut out = IndexMap::new();
    match read::field(op, key) {
        None => Ok(out),
        Some(Json::Obj(entries)) => {
            for (k, v) in entries {
                match js_value::from_json(v)? {
                    JsValue::Number(n) => {
                        out.insert(JsString(k.clone()), n);
                    }
                    _ => {
                        return Err(read::invalid(format!(
                            "\"{key}.{}\" must be a number",
                            String::from_utf16_lossy(k)
                        )));
                    }
                }
            }
            Ok(out)
        }
        Some(_) => Err(read::invalid(format!("\"{key}\" must be an object"))),
    }
}

fn optional_text_set(op: Op<'_>, key: &str) -> R<Option<HashSet<JsString>>> {
    if read::field(op, key).is_none() {
        return Ok(None);
    }
    let list = read::text_list(op, key)?;
    Ok(Some(
        list.into_iter()
            .map(|s| JsString::from(s.as_str()))
            .collect(),
    ))
}

enum ResolverMode {
    Map,
    Parse,
    MapOrParse,
}

fn read_resolver(op: Op<'_>) -> R<(ResolverMode, IndexMap<JsString, Guid>)> {
    let mode = match read::field(op, "resolver") {
        None => ResolverMode::Map,
        Some(Json::Str(u)) => match String::from_utf16_lossy(u).as_str() {
            "map" => ResolverMode::Map,
            "parse" => ResolverMode::Parse,
            "mapOrParse" => ResolverMode::MapOrParse,
            _ => {
                return Err(read::invalid(
                    "\"resolver\" must be \"map\", \"parse\", or \"mapOrParse\"",
                ));
            }
        },
        Some(_) => {
            return Err(read::invalid(
                "\"resolver\" must be \"map\", \"parse\", or \"mapOrParse\"",
            ));
        }
    };
    let guids = guid_map(op, "guids")?;
    Ok((mode, guids))
}

fn apply_resolver(
    mode: &ResolverMode,
    guids: &IndexMap<JsString, Guid>,
    id: &JsString,
) -> Option<Guid> {
    match mode {
        ResolverMode::Map => guids.get(id).copied(),
        ResolverMode::Parse => Some(string_to_guid(&String::from_utf16_lossy(&id.0))),
        ResolverMode::MapOrParse => guids
            .get(id)
            .copied()
            .or_else(|| Some(string_to_guid(&String::from_utf16_lossy(&id.0)))),
    }
}

fn check_geometry_mode(op: Op<'_>) -> R<()> {
    match read::field(op, "geometry") {
        None => Ok(()),
        Some(Json::Str(u)) if String::from_utf16_lossy(u) == "box" => Ok(()),
        Some(_) => Err(read::invalid("\"geometry\" must be \"box\"")),
    }
}

fn box_geometry(node: &SceneNode) -> JsObject {
    let width = node.width.value().copied().unwrap_or(0.0);
    let height = node.height.value().copied().unwrap_or(0.0);
    let x = node.x.value().copied().unwrap_or(0.0);
    let y = node.y.value().copied().unwrap_or(0.0);
    let mut size = JsObject::new();
    size.insert("x", JsValue::Number(width));
    size.insert("y", JsValue::Number(height));
    let mut transform = JsObject::new();
    transform.insert("m00", JsValue::Number(1.0));
    transform.insert("m01", JsValue::Number(0.0));
    transform.insert("m02", JsValue::Number(x));
    transform.insert("m10", JsValue::Number(0.0));
    transform.insert("m11", JsValue::Number(1.0));
    transform.insert("m12", JsValue::Number(y));
    let mut obj = JsObject::new();
    obj.insert("size", JsValue::Object(size));
    obj.insert("transform", JsValue::Object(transform));
    obj
}

fn object_array(op: Op<'_>, key: &str, required: bool) -> R<Vec<JsObject>> {
    match read::field(op, key) {
        None => {
            if required {
                Err(read::invalid(format!("\"{key}\" must be an array")))
            } else {
                Ok(Vec::new())
            }
        }
        Some(Json::Arr(items)) => {
            let mut out = Vec::with_capacity(items.len());
            for (i, item) in items.iter().enumerate() {
                match js_value::from_json(item)? {
                    JsValue::Object(obj) => out.push(obj),
                    _ => return Err(read::invalid(format!("\"{key}[{i}]\" must be an object"))),
                }
            }
            Ok(out)
        }
        Some(_) => Err(read::invalid(format!("\"{key}\" must be an array"))),
    }
}

fn plain_object(op: Op<'_>, key: &str) -> R<JsObject> {
    let Some(raw) = read::field(op, key) else {
        return Err(read::invalid(format!("\"{key}\" must be an object")));
    };
    match js_value::from_json(raw)? {
        JsValue::Object(obj) => Ok(obj),
        _ => Err(read::invalid(format!("\"{key}\" must be an object"))),
    }
}

fn optional_plain_object(op: Op<'_>, key: &str) -> R<Option<JsObject>> {
    match read::field(op, key) {
        None | Some(Json::Null) => Ok(None),
        Some(raw) => match js_value::from_json(raw)? {
            JsValue::Object(obj) => Ok(Some(obj)),
            _ => Err(read::invalid(format!("\"{key}\" must be an object"))),
        },
    }
}

/// An occurrence tree as a script gives it (`readTree` of `graph.ts`), numbered in pre-order.
fn read_tree(value: &JsValue, label: &str) -> R<Occurrence> {
    fn build(value: &JsValue, label: &str, next: &mut usize) -> R<Occurrence> {
        let JsValue::Object(obj) = value else {
            return Err(read::invalid(format!(
                "{label} must be an occurrence object"
            )));
        };
        let Some(JsValue::String(source_id)) = obj.get("sourceId") else {
            return Err(read::invalid(format!("{label}.sourceId must be a string")));
        };
        let main_component_id = match obj.get("mainComponentId") {
            Some(JsValue::Null) => None,
            Some(JsValue::String(id)) => Some(JsString(id.clone())),
            _ => {
                return Err(read::invalid(format!(
                    "{label}.mainComponentId must be a string or null"
                )));
            }
        };
        let Some(JsValue::Array(children)) = obj.get("children") else {
            return Err(read::invalid(format!("{label}.children must be an array")));
        };
        let slot_content_id = match obj.get("slotContentId") {
            Some(JsValue::String(id)) => Some(JsString(id.clone())),
            _ => None,
        };
        let index = *next;
        *next += 1;
        let children = children
            .iter()
            .map(|child| build(child, label, next))
            .collect::<R<Vec<_>>>()?;
        Ok(Occurrence {
            index,
            source_id: JsString(source_id.clone()),
            main_component_id,
            slot_content_id,
            children,
        })
    }
    build(value, label, &mut 0)
}

/// The `[index, nodeId]` pairs of a tree's layers (`readTreeNodes`).
fn read_tree_nodes(
    g: &Graph,
    tree: &Occurrence,
    value: Option<&JsValue>,
    label: &str,
) -> R<HashMap<usize, JsString>> {
    let Some(JsValue::Array(pairs)) = value else {
        return Err(read::invalid(format!("{label} must be an array")));
    };
    let mut count = 0usize;
    fn size(o: &Occurrence, count: &mut usize) {
        *count += 1;
        for child in &o.children {
            size(child, count);
        }
    }
    size(tree, &mut count);
    let mut nodes = HashMap::new();
    for pair in pairs {
        let (Some(JsValue::Number(index)), Some(JsValue::String(id))) = (
            match pair {
                JsValue::Array(p) => p.first(),
                _ => None,
            },
            match pair {
                JsValue::Array(p) => p.get(1),
                _ => None,
            },
        ) else {
            return Err(read::invalid(format!(
                "{label} entries must be [index, nodeId]"
            )));
        };
        let id = JsString(id.clone());
        let at = *index as usize;
        if index.fract() != 0.0 || *index < 0.0 || at >= count || g.node(&id).is_none() {
            return Err(read::invalid(format!(
                "{label} names a missing occurrence or node"
            )));
        }
        nodes.insert(at, id);
    }
    Ok(nodes)
}

fn write_tree(o: &Occurrence) -> JsValue {
    let mut out = JsObject::new();
    out.insert("index", JsValue::Number(o.index as f64));
    out.insert("sourceId", JsValue::String(o.source_id.0.clone()));
    out.insert(
        "children",
        JsValue::Array(o.children.iter().map(write_tree).collect()),
    );
    JsValue::Object(out)
}

/// `{"$num": s}` with an `s` the codec has no number for stays a plain record in the driver's
/// decoder, where `js_value` reads it as `Number(s)`: wrap it so both read the record.
fn keep_unknown_numbers(json: &Json) -> Json {
    match json {
        Json::Arr(items) => Json::Arr(items.iter().map(keep_unknown_numbers).collect()),
        Json::Obj(entries) => {
            let named = |units: &[u16], name: &str| units.iter().copied().eq(name.encode_utf16());
            let unknown = match entries.as_slice() {
                [(key, Json::Str(s))] if named(key, "$num") => {
                    !["NaN", "Infinity", "-Infinity", "-0"]
                        .iter()
                        .any(|known| named(s, known))
                }
                _ => false,
            };
            let inner = Json::Obj(
                entries
                    .iter()
                    .map(|(key, value)| (key.clone(), keep_unknown_numbers(value)))
                    .collect(),
            );
            if unknown {
                Json::Obj(vec![("$object".encode_utf16().collect(), inner)])
            } else {
                inner
            }
        }
        other => other.clone(),
    }
}

/// The value of an op key, decoded.
fn op_value(op: Op<'_>, key: &str) -> R<Option<JsValue>> {
    read::field(op, key)
        .map(|json| js_value::from_json(&keep_unknown_numbers(json)))
        .transpose()
}

fn js_text_array(items: &[JsString]) -> JsValue {
    JsValue::Array(items.iter().map(|s| JsValue::String(s.0.clone())).collect())
}

fn component_of(g: &Graph, entry: &JsValue, prefix: &str) -> R<ComponentOccurrence> {
    let name = |field: &str| {
        if prefix.is_empty() {
            format!("\"{field}\"")
        } else {
            format!("\"{prefix}.{field}\"")
        }
    };
    let JsValue::Object(obj) = entry else {
        return Err(read::invalid(format!("\"{prefix}\" must be an object")));
    };
    let tree = read_tree(
        obj.get("tree").unwrap_or(&JsValue::Undefined),
        &name("tree"),
    )?;
    let nodes = read_tree_nodes(g, &tree, obj.get("nodes"), &name("nodes"))?;
    Ok(ComponentOccurrence {
        root_id: nodes.get(&tree.index).cloned(),
        occurrence: tree,
        nodes,
    })
}

fn read_checkpoint(value: &JsValue) -> RawCheckpoint {
    let field = |name: &str| match value {
        JsValue::Object(obj) => obj.get(name).cloned().unwrap_or(JsValue::Undefined),
        _ => JsValue::Undefined,
    };
    RawCheckpoint {
        root_id: field("rootId"),
        nodes: field("nodes"),
    }
}

fn checkpoint_js(checkpoint: &ComponentCheckpoint) -> JsValue {
    let mut out = JsObject::new();
    out.insert("rootId", JsValue::String(checkpoint.root_id.0.clone()));
    let nodes = checkpoint
        .nodes
        .iter()
        .map(|node| {
            let mut n = JsObject::new();
            n.insert("path", js_text_array(&node.path));
            n.insert("nodeId", JsValue::String(node.node_id.0.clone()));
            n.insert(
                "mainComponentId",
                match &node.main_component_id {
                    Some(Some(id)) => JsValue::String(id.0.clone()),
                    Some(None) => JsValue::Null,
                    None => JsValue::Undefined,
                },
            );
            JsValue::Object(n)
        })
        .collect();
    out.insert("nodes", JsValue::Array(nodes));
    JsValue::Object(out)
}

fn enc_js_map(map: &IndexMap<JsString, JsValue>) -> String {
    let entries: Vec<String> = map
        .iter()
        .map(|(k, v)| format!("[{},{}]", enc_js(k), js_value::to_marker_json(v)))
        .collect();
    format!(r#"{{"$map":[{}]}}"#, entries.join(","))
}

fn parse_prop_type(s: &str) -> Option<ComponentPropertyType> {
    match s {
        "BOOLEAN" => Some(ComponentPropertyType::Boolean),
        "TEXT" => Some(ComponentPropertyType::Text),
        "INSTANCE_SWAP" => Some(ComponentPropertyType::InstanceSwap),
        "VARIANT" => Some(ComponentPropertyType::Variant),
        "SLOT" => Some(ComponentPropertyType::Slot),
        _ => None,
    }
}

/// The `[index, string]` pairs of an op key, each index naming an occurrence of the tree
/// (`readPairs`).
fn read_pairs(op: Op<'_>, key: &str, count: usize) -> R<Vec<(usize, JsString)>> {
    let label = format!("\"{key}\"");
    let Some(raw) = op_value(op, key)? else {
        return Ok(Vec::new());
    };
    let JsValue::Array(items) = raw else {
        return Err(read::invalid(format!("{label} must be an array")));
    };
    let mut out = Vec::new();
    for item in &items {
        let pair = match item {
            JsValue::Array(p) => (p.first(), p.get(1)),
            _ => (None, None),
        };
        let (Some(JsValue::Number(index)), Some(JsValue::String(id))) = pair else {
            return Err(read::invalid(format!(
                "{label} entries must be [index, string]"
            )));
        };
        if index.fract() != 0.0 || *index < 0.0 || *index as usize >= count {
            return Err(read::invalid(format!("{label} names a missing occurrence")));
        }
        out.push((*index as usize, JsString(id.clone())));
    }
    Ok(out)
}

fn occ_count(occ: &Occ) -> usize {
    1 + occ.children.iter().map(occ_count).sum::<usize>()
}

/// `readGuid(value, label)` as a record value.
fn guid_value(value: &JsValue, label: &str) -> R<serde_json::Value> {
    let guid = read_guid(value, label)?;
    Ok(serde_json::json!({ "sessionID": guid.session_id, "localID": guid.local_id }))
}

fn pairs_js(pairs: impl Iterator<Item = (usize, JsString)>) -> String {
    let items = pairs
        .map(|(index, id)| {
            JsValue::Array(vec![JsValue::Number(index as f64), JsValue::String(id.0)])
        })
        .collect();
    js_value::to_marker_json(&JsValue::Array(items))
}

/// The occurrences of a component map (`readComponents`).
fn read_components(g: &Graph, op: Op<'_>) -> R<IndexMap<JsString, ComponentOccurrence>> {
    let Some(JsValue::Object(raw)) = op_value(op, "components")? else {
        return Err(read::invalid("\"components\" must be an object"));
    };
    let mut components: IndexMap<JsString, ComponentOccurrence> = IndexMap::new();
    for (id, entry) in raw.iter() {
        let label = format!("components.{}", String::from_utf16_lossy(id));
        components.insert(JsString(id.to_vec()), component_of(g, entry, &label)?);
    }
    Ok(components)
}

fn read_op_tree(op: Op<'_>, key: &str) -> R<Occurrence> {
    let tree = op_value(op, key)?.unwrap_or(JsValue::Undefined);
    read_tree(&tree, &format!("\"{key}\""))
}

/// The result text of a structured value as the driver writes it: JavaScript number formatting
/// and key order.
fn marker_text(value: &serde_json::Value) -> R<String> {
    let text = serde_json::to_string(value).map_err(|e| e.to_string())?;
    Ok(js_value::to_marker_json(&js_value::from_marker_json(
        &text,
    )?))
}

/// `digestOf(text)`: the length as UTF-8 and two 32-bit hashes.
fn digest_text(text: &str) -> String {
    let (mut h1, mut h2): (u32, u32) = (0x811c_9dc5, 7);
    for b in text.bytes() {
        h1 = (h1 ^ u32::from(b)).wrapping_mul(16_777_619);
        h2 = h2
            .wrapping_mul(31)
            .wrapping_add(u32::from(b))
            .wrapping_add(1);
    }
    format!("{{\"length\":{},\"h1\":{h1},\"h2\":{h2}}}", text.len())
}

/// `bigValue(value, digest)`.
fn big_value(value: &serde_json::Value, digest: bool) -> R<String> {
    let text = marker_text(value)?;
    Ok(if digest { digest_text(&text) } else { text })
}

/// `joined(fields)`: `{"key":text,...}` over values already written.
fn joined(fields: &[(&str, String)]) -> String {
    let items: Vec<String> = fields
        .iter()
        .map(|(k, v)| format!("{}:{v}", serde_json::to_string(k).unwrap_or_default()))
        .collect();
    format!("{{{}}}", items.join(","))
}

fn seen_fields(sink: &Sink) -> R<Vec<(&'static str, String)>> {
    let list = |items: &[serde_json::Value]| marker_text(&serde_json::Value::Array(items.to_vec()));
    Ok(vec![
        ("unresolvedProperty", list(&sink.unresolved_property)?),
        ("unresolvedAssignment", list(&sink.unresolved_assignment)?),
        ("missingComponent", list(&sink.missing_component)?),
        ("missingSlotContent", list(&sink.missing_slot_content)?),
        ("progress", sink.progress.to_string()),
    ])
}

/// `records(op)`: a list of record objects.
fn op_records(op: Op<'_>) -> R<Vec<serde_json::Value>> {
    let Some(raw) = read::field(op, "records") else {
        return Err(read::invalid("\"records\" must be an array"));
    };
    let serde_json::Value::Array(items) = json_of(raw)? else {
        return Err(read::invalid("\"records\" must be an array"));
    };
    for (i, item) in items.iter().enumerate() {
        if !item.is_object() {
            return Err(read::invalid(format!("\"records[{i}]\" must be an object")));
        }
    }
    Ok(items)
}

fn interpret_options(op: Op<'_>) -> R<InterpretOptions> {
    let flag = |key: &str| read::optional_bool(op, key).map(|b| b.unwrap_or(false));
    Ok(InterpretOptions {
        derived_bounds: flag("derivedBounds")?,
        on_unresolved_property: flag("onUnresolvedProperty")?,
        on_unresolved_assignment: flag("onUnresolvedAssignment")?,
        on_missing_component: flag("onMissingComponent")?,
        on_missing_slot_content: flag("onMissingSlotContent")?,
    })
}

fn fig_ops(script: &mut Script, g: &mut Graph, name: &str, op: Op<'_>) -> Option<R<String>> {
    match name {
        // Wave 1
        "fillsOwnSizingAxis" => Some((|| {
            let node = node_ref(g, op, "id")?;
            let field_str = String::from_utf16_lossy(&read::text(op, "field")?.0);
            let field = match field_str.as_str() {
                "stackPrimarySizing" => OwnSizingField::StackPrimarySizing,
                "stackCounterSizing" => OwnSizingField::StackCounterSizing,
                _ => {
                    return Err(read::invalid(
                        "\"field\" must be \"stackPrimarySizing\" or \"stackCounterSizing\"",
                    ));
                }
            };
            Ok(if fills_own_sizing_axis(g, node, field) {
                "true".to_owned()
            } else {
                "false".to_owned()
            })
        })()),
        "buildComponentPropIndex" => Some({
            let defs: Vec<_> = build_component_prop_index(g).into_values().collect();
            Ok(enc_patch(&NodePatch(vec![
                NodeField::Componentpropertydefinitions(Slot::Value(defs)),
            ])))
        }),
        "relinkConnectorEnds" => Some((|| {
            let mut records = object_array(op, "records", true)?;
            let node_id_to_guid = guid_map(op, "nodeIdToGuid")?;
            relink_connector_ends(&mut records, g, &node_id_to_guid);
            let arr = JsValue::Array(records.into_iter().map(JsValue::Object).collect());
            Ok(js_value::to_marker_json(&arr))
        })()),
        "definitionSource" => Some((|| {
            let id = nullable_text(op, "id")?;
            Ok(match definition_source(g, id.as_ref()) {
                Some(found) => enc_js(&found),
                None => UNDEFINED.to_owned(),
            })
        })()),
        "instanceExportAddress" => Some((|| {
            let owner = node_ref(g, op, "ownerId")?;
            let target = node_ref(g, op, "targetId")?;
            let (mode, guids) = read_resolver(op)?;
            let addr =
                instance_export_address(g, owner, target, &|id| apply_resolver(&mode, &guids, id));
            Ok(match addr {
                Some(path) => {
                    let arr = JsValue::Array(
                        path.into_iter()
                            .map(|g| JsValue::Object(g.to_js_object()))
                            .collect(),
                    );
                    js_value::to_marker_json(&arr)
                }
                None => UNDEFINED.to_owned(),
            })
        })()),
        "snapshotInstanceGeometry" => Some((|| {
            let owner = node_ref(g, op, "ownerId")?;
            let (mode, guids) = read_resolver(op)?;
            let retained = object_array(op, "retained", false)?;
            check_geometry_mode(op)?;
            let entries = snapshot_instance_geometry(
                g,
                owner,
                &|id| apply_resolver(&mode, &guids, id),
                &retained,
                &box_geometry,
            )?;
            let arr = JsValue::Array(entries.into_iter().map(JsValue::Object).collect());
            Ok(js_value::to_marker_json(&arr))
        })()),

        // Wave 2
        "buildAssetRefToVarGuidMap" => Some((|| {
            let var_id_to_guid = guid_map(op, "varIdToGuid")?;
            let map = build_asset_ref_to_var_guid_map(g, &var_id_to_guid);
            let entries: Vec<String> = map
                .into_iter()
                .map(|(k, v)| {
                    format!(
                        "[{},{}]",
                        enc_js(&k),
                        js_value::to_marker_json(&JsValue::Object(v.to_js_object()))
                    )
                })
                .collect();
            Ok(format!(r#"{{"$map":[{}]}}"#, entries.join(",")))
        })()),
        "variableAlias" => Some((|| {
            let variable_id = read::text(op, "variableId")?;
            let ids = optional_guid_map(op, "ids")?;
            let alias = variable_alias(g, &variable_id, ids.as_ref());
            Ok(js_value::to_marker_json(&JsValue::Object(alias)))
        })()),
        "variableBindingEntry" => Some((|| {
            let field = String::from_utf16_lossy(&read::text(op, "field")?.0);
            let variable_id = read::optional_text(op, "variableId")?;
            let ids = optional_guid_map(op, "ids")?;
            let multiplier = optional_num(op, "multiplier")?.unwrap_or(1.0);
            let expression = read::optional_bool(op, "expression")?.unwrap_or(false);
            let entry = variable_binding_entry(
                &field,
                variable_id.as_ref(),
                g,
                ids.as_ref(),
                multiplier,
                expression,
            )?;
            Ok(match entry {
                Some(obj) => js_value::to_marker_json(&JsValue::Object(obj)),
                None => UNDEFINED.to_owned(),
            })
        })()),
        "textRunVariableEntries" => Some((|| {
            let node = node_ref(g, op, "nodeId")?;
            let style = plain_object(op, "style")?;
            let ids = optional_guid_map(op, "ids")?;
            let entries = text_run_variable_entries(node, &style, g, ids.as_ref())?;
            let arr = JsValue::Array(entries.into_iter().map(JsValue::Object).collect());
            Ok(js_value::to_marker_json(&arr))
        })()),
        "overrideVariableBindingEntry" => Some((|| {
            let field = String::from_utf16_lossy(&read::text(op, "field")?.0);
            let target = node_ref(g, op, "targetId")?;
            let owner = node_ref(g, op, "ownerId")?;
            let ids = optional_guid_map(op, "ids")?;
            let entry = override_variable_binding_entry(&field, target, owner, g, ids.as_ref())?;
            Ok(match entry {
                Some(obj) => js_value::to_marker_json(&JsValue::Object(obj)),
                None => UNDEFINED.to_owned(),
            })
        })()),
        "exportedVariableConsumptionEntries" => Some((|| {
            let node = node_ref(g, op, "nodeId")?;
            let ids = optional_guid_map(op, "ids")?;
            let entries = exported_variable_consumption_entries(node, g, ids.as_ref())?;
            let arr = JsValue::Array(entries.into_iter().map(JsValue::Object).collect());
            Ok(js_value::to_marker_json(&arr))
        })()),
        "exportedNode" => Some((|| {
            let node = node_ref(g, op, "nodeId")?;
            let resolved = exported_node(g, node);
            Ok(encode_node(&resolved))
        })()),
        "applyDocumentValueBindings" => Some((|| {
            let ids = node_id_list(g, op, "nodeIds")?;
            apply_document_value_bindings(g, &ids)?;
            Ok(UNDEFINED.to_owned())
        })()),
        "applyDocumentLayoutBindings" => Some((|| {
            let saved = optional_text_set(op, "savedSizeNodes")?.unwrap_or_default();
            let ids = node_id_list(g, op, "nodeIds")?;
            let scales = number_map(op, "layoutScales")?;
            apply_document_layout_bindings(g, &saved, &ids, &scales)?;
            Ok(UNDEFINED.to_owned())
        })()),
        "applyDocumentPaintBindings" => Some((|| {
            let ids = node_id_list(g, op, "nodeIds")?;
            apply_document_paint_bindings(g, &ids)?;
            Ok(UNDEFINED.to_owned())
        })()),
        "applyDocumentMetadata" => Some((|| {
            let doc = optional_plain_object(op, "document")?;
            apply_document_metadata(g, doc.as_ref())?;
            Ok(format!(
                r#"{{"annotationCategories":{},"enabledLibraries":{}}}"#,
                enc_js_map(&g.annotation_categories),
                enc_js_map(&g.enabled_libraries)
            ))
        })()),

        // Wave 3
        "linkImportedInstanceChildren" => Some((|| {
            let instance_ids = optional_text_set(op, "instanceIds")?;
            link_imported_instance_children(g, instance_ids.as_ref())?;
            Ok(UNDEFINED.to_owned())
        })()),
        "syncSourceLayers" => Some((|| {
            let target = node_ref(g, op, "targetId")?;
            let sources = sync_source_layers(g, target);
            Ok(enc_ids(&sources))
        })()),
        "reconcileLiveComponentEdits" => Some((|| {
            let ids = node_id_list(g, op, "nodeIds")?;
            reconcile_live_component_edits(g, &ids)?;
            Ok(UNDEFINED.to_owned())
        })()),
        "linkComponentPropertyValues" => Some((|| {
            let sources = string_map(op, "sources", true)?.unwrap_or_default();
            let ids = node_id_list(g, op, "nodeIds")?;
            let raw_defs = string_map(op, "definitionTypes", false)?;
            let mut defs = raw_defs.map(|m| {
                m.into_iter()
                    .filter_map(|(k, v)| parse_prop_type(&v.to_string()).map(|t| (k, t)))
                    .collect::<IndexMap<JsString, ComponentPropertyType>>()
            });
            link_component_property_values(g, &sources, &ids, defs.as_mut())?;
            Ok(UNDEFINED.to_owned())
        })()),
        "resolveVariantPropertyValues" => Some((|| {
            let ids = node_id_list(g, op, "nodeIds")?;
            resolve_variant_property_values(g, &ids)?;
            Ok(UNDEFINED.to_owned())
        })()),
        "syncInstancesOfReplacingComponents" => Some((|| {
            let ids = node_id_list(g, op, "nodeIds")?;
            let synced = sync_instances_of_replacing_components(g, &ids)?;
            Ok(if synced {
                "true".to_owned()
            } else {
                "false".to_owned()
            })
        })()),

        // Wave 4: Kiwi serializer
        // Lane F3c: the instance materializer and the source-child functions.
        "materializeInstance" => Some((|| {
            let parent = read::text(op, "parentId")?;
            let tree = op_value(op, "tree")?.unwrap_or(JsValue::Undefined);
            let occ = Occ::read(&tree, "\"tree\"")?;
            let Some(JsValue::Object(raw)) = op_value(op, "components")? else {
                return Err(read::invalid("\"components\" must be an object"));
            };
            let mut components: HashMap<String, JsString> = HashMap::new();
            for (id, value) in raw.iter() {
                let name = String::from_utf16_lossy(id);
                let JsValue::String(node) = value else {
                    return Err(read::invalid(format!(
                        "\"components.{name}\" must be a string"
                    )));
                };
                components.insert(name, JsString(node.clone()));
            }
            let blobs = match read::field(op, "blobs") {
                None => serde_json::json!([]),
                Some(raw) => json_of(raw)?,
            };
            let blobs = byte_blobs(&blobs)
                .ok_or_else(|| read::invalid("\"blobs\" must be a list of byte arrays"))?;
            let count = occ_count(&occ);
            let source_children = read_pairs(op, "sourceChildren", count)?;
            let record_ids = read_pairs(op, "recordIds", count)?;
            let mut existing_nodes = IndexMap::new();
            for (index, id) in read_pairs(op, "existingNodes", count)? {
                if g.node(&id).is_none() {
                    return Err(read::invalid("\"existingNodes\" names a missing node"));
                }
                existing_nodes.insert(index, id);
            }
            let options = MaterializeOptions {
                blobs: std::rc::Rc::new(blobs.into()),
                source_children: source_children.into_iter().collect(),
                existing_nodes,
                record_ids: record_ids.into_iter().collect(),
            };
            let done = materialize_instance(
                g,
                &parent,
                &occ,
                &|main| components.get(main).cloned(),
                &options,
            )?;
            let mut out = JsObject::new();
            out.insert("root", JsValue::String(done.root.0));
            out.insert(
                "nodes",
                js_value::from_marker_json(&pairs_js(done.nodes.into_iter()))?,
            );
            Ok(js_value::to_marker_json(&JsValue::Object(out)))
        })()),
        "linkInstanceSourceChildren" => Some((|| {
            let tree = read_op_tree(op, "tree")?;
            let nodes = op_value(op, "nodes")?;
            let nodes = read_tree_nodes(g, &tree, nodes.as_ref(), "\"nodes\"")?;
            let components = read_components(g, op)?;
            link_instance_source_children(g, &tree, &nodes, &components)?;
            Ok("null".to_owned())
        })()),
        "mapInstanceSourceChildren" => Some((|| {
            let tree = read_op_tree(op, "tree")?;
            let components = read_components(g, op)?;
            let mapped = map_instance_source_children(&tree, &components)?;
            Ok(pairs_js(mapped.into_iter()))
        })()),
        "mapMaterializedComponentNodes" => Some((|| {
            let tree = read_op_tree(op, "tree")?;
            let entry = op_value(op, "component")?.unwrap_or(JsValue::Undefined);
            let component = component_of(g, &entry, "components.component")?;
            let mapped = map_materialized_component_nodes(&tree, &component)?;
            Ok(pairs_js(mapped.into_iter()))
        })()),

        // Lane F4: the occurrence interpreter and the component closure.
        "interpretOccurrence" => Some((|| {
            let changes = op_records(op)?;
            let kind = String::from_utf16_lossy(&read::text(op, "kind")?.0);
            let expected = match kind.as_str() {
                "instance" => "INSTANCE",
                "component" => "SYMBOL",
                "page" => "CANVAS",
                _ => {
                    return Err(read::invalid(
                        "\"kind\" must be \"instance\", \"component\" or \"page\"",
                    ));
                }
            };
            let options = interpret_options(op)?;
            let interpreter = Interpreter::new(&changes).map_err(|e| e.text())?;
            let id = read::text(op, "id")?;
            let mut sink = Sink::default();
            let tree = interpreter
                .root(&id.spelled(), expected, &options, &mut sink)
                .map_err(|e| e.text())?;
            let digest = read::optional_bool(op, "digest")?.unwrap_or(false);
            let mut fields = vec![(
                "occurrence",
                big_value(&tree.arena.to_json(tree.root), digest)?,
            )];
            fields.extend(seen_fields(&sink)?);
            Ok(joined(&fields))
        })()),
        "resolveOccurrencePath" => Some((|| {
            let tree = op_value(op, "tree")?.unwrap_or(JsValue::Undefined);
            let occ = Occ::read(&tree, "\"tree\"")?;
            let Some(JsValue::Array(raw)) = op_value(op, "path")? else {
                return Err(read::invalid("\"path\" must be an array"));
            };
            let mut path = Vec::new();
            for (i, guid) in raw.iter().enumerate() {
                path.push(guid_value(guid, &format!("\"path[{i}]\""))?);
            }
            let arena = arena_from_occ(&occ);
            match arena.resolve_path(0, &path) {
                Ok(found) => Ok(found.to_string()),
                Err((count, guid)) => Err(fig_graph::interpret::E::Seg(count, guid).text()),
            }
        })()),
        "materializeComponentClosure" => Some((|| {
            let changes = op_records(op)?;
            let parent = read::text(op, "parentId")?;
            let blobs = match read::field(op, "blobs") {
                None => serde_json::json!([]),
                Some(raw) => json_of(raw)?,
            };
            let blobs = byte_blobs(&blobs)
                .ok_or_else(|| read::invalid("\"blobs\" must be a list of byte arrays"))?;
            let digest = read::optional_bool(op, "digest")?.unwrap_or(false);
            let options = interpret_options(op)?;
            let interpreter = Interpreter::new(&changes).map_err(|e| e.text())?;
            let id = read::text(op, "id")?;
            let mut sink = Sink::default();
            let root: Tree = interpreter
                .root(&id.spelled(), "INSTANCE", &options, &mut sink)
                .map_err(|e| e.text())?;
            let closure = materialize_component_closure(
                g,
                &parent,
                &changes,
                &root,
                std::rc::Rc::new(blobs.into()),
                &options,
                &mut sink,
            )
            .map_err(|e| e.text())?;
            let mut components = Vec::new();
            for (id, entry) in &closure.components {
                let nodes = pairs_js(entry.nodes.iter().map(|(k, v)| (*k, v.clone())));
                let item = joined(&[
                    (
                        "rootId",
                        marker_text(&serde_json::Value::String(entry.root_id.spelled()))?,
                    ),
                    ("nodes", nodes),
                    (
                        "occurrence",
                        big_value(&entry.tree.arena.to_json(entry.tree.root), digest)?,
                    ),
                ]);
                components.push(format!(
                    "[{},{item}]",
                    marker_text(&serde_json::Value::String(id.clone()))?
                ));
            }
            let keys: Vec<serde_json::Value> = closure
                .external_preferred_keys
                .iter()
                .map(|k| serde_json::Value::String(k.clone()))
                .collect();
            let mut fields = vec![
                ("root", big_value(&root.arena.to_json(root.root), digest)?),
                ("components", format!("[{}]", components.join(","))),
                (
                    "externalPreferredKeys",
                    marker_text(&serde_json::Value::Array(keys))?,
                ),
            ];
            fields.extend(seen_fields(&sink)?);
            Ok(joined(&fields))
        })()),

        "reconcileOccurrenceStructure" => Some((|| {
            let target = op_value(op, "target")?.unwrap_or(JsValue::Undefined);
            let mut target = read_tree(&target, "\"target\"")?;
            let Some(JsValue::Object(raw)) = op_value(op, "components")? else {
                return Err(read::invalid("\"components\" must be an object"));
            };
            let mut components: IndexMap<JsString, ComponentOccurrence> = IndexMap::new();
            for (id, entry) in raw.iter() {
                let label = format!("components.{}", String::from_utf16_lossy(id));
                components.insert(JsString(id.to_vec()), component_of(g, entry, &label)?);
            }
            reconcile_occurrence_structure(&mut target, g, &components)?;
            Ok(js_value::to_marker_json(&write_tree(&target)))
        })()),
        "checkpointComponent" => Some((|| {
            let entry = {
                let mut obj = JsObject::new();
                obj.insert("tree", op_value(op, "tree")?.unwrap_or(JsValue::Undefined));
                obj.insert(
                    "nodes",
                    op_value(op, "nodes")?.unwrap_or(JsValue::Undefined),
                );
                JsValue::Object(obj)
            };
            let component = component_of(g, &entry, "")?;
            let checkpoint = checkpoint_component(&component)?;
            Ok(js_value::to_marker_json(&checkpoint_js(&checkpoint)))
        })()),
        "restoreComponentCheckpoint" => Some((|| {
            let tree = op_value(op, "tree")?.unwrap_or(JsValue::Undefined);
            let tree = read_tree(&tree, "\"tree\"")?;
            let checkpoint = plain_object(op, "checkpoint")?;
            let checkpoint = read_checkpoint(&JsValue::Object(checkpoint));
            let restored = restore_component_checkpoint(g, &tree, &checkpoint)?;
            let mut out = JsObject::new();
            out.insert("rootId", JsValue::String(restored.root_id.0.clone()));
            let nodes = restored
                .nodes
                .iter()
                .map(|(index, id)| {
                    JsValue::Array(vec![
                        JsValue::Number(*index as f64),
                        JsValue::String(id.0.clone()),
                    ])
                })
                .collect();
            out.insert("nodes", JsValue::Array(nodes));
            Ok(js_value::to_marker_json(&JsValue::Object(out)))
        })()),
        "nodeChangeToProps" => Some((|| {
            let record = json_value(op, "record")?;
            if !record.is_object() {
                return Err(read::invalid("\"record\" must be an object"));
            }
            let blobs = match read::field(op, "blobs") {
                None => serde_json::json!([]),
                Some(raw) => json_of(raw)?,
            };
            let blobs = byte_blobs(&blobs)
                .ok_or_else(|| read::invalid("\"blobs\" must be a list of byte arrays"))?;
            let metadata = match read::field(op, "metadata") {
                Some(Json::Str(units)) if units_str(units) == "occurrence" => "occurrence",
                _ => "source",
            };
            let placements = match read::field(op, "placements") {
                None | Some(Json::Null) => None,
                Some(Json::Obj(entries)) => {
                    let mut map = HashMap::new();
                    for (key, value) in entries {
                        if let Json::Str(units) = value {
                            map.insert(units_str(key), units_str(units));
                        }
                    }
                    Some(map)
                }
                Some(_) => return Err(read::invalid("\"placements\" must be an object")),
            };
            let mut props = fig_import::convert::node_change_to_props(
                &record,
                &blobs,
                metadata,
                placements.as_ref(),
            )
            .map_err(thrown)?;
            let node_type = props
                .shift_remove("nodeType")
                .and_then(|v| v.as_str().map(str::to_owned))
                .unwrap_or_default();
            let text = serde_json::to_string(&serde_json::Value::Object(props))
                .map_err(|e| e.to_string())?;
            let patch = decode_node_patch(&text)?;
            Ok(format!(
                "{{\"nodeType\":\"{node_type}\",\"fields\":{}}}",
                enc_patch(&patch)
            ))
        })()),
        "materializeVariableResources" => Some((|| {
            let resources = object_array(op, "resources", true)?;
            if !resources
                .iter()
                .all(|r| holds_only_modelable_values(&JsValue::Object(r.clone())))
            {
                return Err(read::invalid(
                    "\"resources\" hold a value the typed variable model cannot hold",
                ));
            }
            let flag = |key: &str| read::optional_bool(op, key).map(|b| b.unwrap_or(false));
            let reporters = VariableResourceReporters {
                on_unsupported: flag("onUnsupported")?,
                on_unsupported_expression: flag("onUnsupportedExpression")?,
                on_unsupported_type: flag("onUnsupportedType")?,
            };
            let mut reports = VariableResourceReports::default();
            materialize_variable_resources(g, &resources, reporters, &mut reports)?;
            let list = |items: Vec<JsObject>| {
                JsValue::Array(items.into_iter().map(JsValue::Object).collect())
            };
            let mut out = JsObject::new();
            out.insert("unsupported", list(reports.unsupported));
            out.insert("expressions", list(reports.expressions));
            out.insert("types", list(reports.types));
            Ok(js_value::to_marker_json(&JsValue::Object(out)))
        })()),
        "sceneNodeToKiwi" => Some((|| {
            let node = node_ref(g, op, "id")?.clone();
            let parent_guid = match read::field(op, "parentGuid") {
                None => Guid {
                    session_id: 0.0,
                    local_id: 1.0,
                },
                Some(raw) => {
                    let v = js_value::from_json(raw)?;
                    read_guid(&v, "\"parentGuid\"")?
                }
            };
            #[expect(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "childIndex"
            )]
            let child_index = optional_num(op, "childIndex")?.unwrap_or(0.0).max(0.0) as usize;
            let local_id_start = optional_num(op, "localIdStart")?.unwrap_or(100.0);
            let node_id_to_guid = optional_guid_map(op, "nodeIdToGuid")?;
            let var_id_to_guid = optional_guid_map(op, "varIdToGuid")?;
            let mode_id_to_guid = optional_guid_map(op, "modeIdToGuid")?;
            let property_id_to_guid = optional_guid_map(op, "propertyIdToGuid")?;
            let record_owners = string_map(op, "recordOwners", false)?;
            let order_keys = string_map(op, "orderKeys", false)?;
            let write_children = read::optional_bool(op, "writeChildren")?;
            let collect_slot_content =
                read::optional_bool(op, "collectSlotContent")?.unwrap_or(false);
            let font_digest_map = match read::field(op, "fontDigestMap") {
                None => None,
                Some(raw) => match js_value::from_json(raw)? {
                    JsValue::Object(obj) => {
                        let mut map = IndexMap::new();
                        for (k, v) in obj.iter() {
                            match v {
                                JsValue::Bytes(b) => {
                                    map.insert(JsString(k.to_vec()), b.clone());
                                }
                                _ => {
                                    return Err(read::invalid(format!(
                                        "\"fontDigestMap.{}\" must be Uint8Array",
                                        String::from_utf16_lossy(k)
                                    )));
                                }
                            }
                        }
                        Some(map)
                    }
                    _ => return Err(read::invalid("\"fontDigestMap\" must be an object")),
                },
            };
            let opts = SceneNodeToKiwiOptions {
                node_id_to_guid,
                font_digest_map,
                var_id_to_guid,
                mode_id_to_guid,
                property_id_to_guid,
                collect_slot_content_records: collect_slot_content,
                record_owners: record_owners.map(Rc::new),
                order_keys: order_keys.map(Rc::new),
                write_children,
                ..SceneNodeToKiwiOptions::default()
            };
            let res = scene_node_to_kiwi(
                &node,
                parent_guid,
                child_index,
                local_id_start,
                g,
                Vec::new(),
                opts,
            )?;
            for (id, entries) in res.live_plugin_data {
                g.assign_in_place(
                    &id,
                    &NodePatch(vec![NodeField::Plugindata(Slot::Value(entries))]),
                )?;
            }
            let mut out = JsObject::new();
            out.insert(
                "records",
                JsValue::Array(res.records.into_iter().map(JsValue::Object).collect()),
            );
            out.insert("nextLocalId", JsValue::Number(res.next_local_id));
            out.insert(
                "blobs",
                JsValue::Array(res.blobs.into_iter().map(JsValue::Bytes).collect()),
            );
            if let Some(slot_recs) = res.slot_content_records {
                out.insert(
                    "slotContentRecords",
                    JsValue::Array(slot_recs.into_iter().map(JsValue::Object).collect()),
                );
            }
            Ok(js_value::to_marker_json(&JsValue::Object(out)))
        })()),
        "figFontEntries" => Some((|| {
            let Some(Json::Arr(raw)) = read::field(op, "fonts") else {
                return Err(read::invalid("\"fonts\" must be an array"));
            };
            let mut inputs = Vec::with_capacity(raw.len());
            for (i, item) in raw.iter().enumerate() {
                let decoded = js_value::from_json(item)?;
                let JsValue::Object(obj) = decoded else {
                    return Err(read::invalid(format!("\"fonts[{i}]\" must be an object")));
                };
                let family = match obj.get("family") {
                    Some(JsValue::String(u)) => units_str(u),
                    _ => {
                        return Err(read::invalid(format!(
                            "\"fonts[{i}].family\" must be a string"
                        )));
                    }
                };
                let style = match obj.get("style") {
                    Some(JsValue::String(u)) => units_str(u),
                    _ => {
                        return Err(read::invalid(format!(
                            "\"fonts[{i}].style\" must be a string"
                        )));
                    }
                };
                let data = match obj.get("data") {
                    Some(JsValue::Bytes(b)) => b.clone(),
                    _ => return Err(read::invalid(format!("\"fonts[{i}].data\" must be bytes"))),
                };
                inputs.push(FontInput {
                    family,
                    style,
                    data,
                });
            }
            let entries = fig_font_entries(&inputs);
            let out = JsValue::Array(
                entries
                    .into_iter()
                    .map(|e| {
                        let mut o = JsObject::new();
                        o.insert("name", JsValue::string(&e.name));
                        o.insert("data", JsValue::Bytes(e.data));
                        o.insert("family", JsValue::string(&e.family));
                        o.insert("style", JsValue::string(&e.style));
                        JsValue::Object(o)
                    })
                    .collect(),
            );
            Ok(js_value::to_marker_json(&out))
        })()),
        "setImage" => Some((|| {
            let hash = read::text(op, "hash")?;
            let Some(raw) = read::field(op, "bytes") else {
                return Err(read::invalid("\"bytes\" must be an array"));
            };
            let JsValue::Array(items) = js_value::from_json(raw)? else {
                return Err(read::invalid("\"bytes\" must be an array"));
            };
            let mut bytes = Vec::with_capacity(items.len());
            for item in &items {
                // `Uint8Array.from`: ToNumber, then modulo 256 (`-7` becomes 249).
                bytes.push(js_value::ops::to_uint8(js_value::ops::to_number(item)?));
            }
            g.images.insert(hash, bytes);
            Ok(js_value::to_marker_json(&JsValue::Undefined))
        })()),
        "symbolDataOf" => Some((|| {
            let Some(raw) = read::field(op, "record") else {
                return Err(read::invalid("\"record\" must be an object"));
            };
            let JsValue::Object(rec) = js_value::from_json(raw)? else {
                return Err(read::invalid("\"record\" must be an object"));
            };
            let out = symbol_data_of(&rec).cloned().unwrap_or(JsValue::Undefined);
            Ok(js_value::to_marker_json(&out))
        })()),
        "derivedSymbolDataOf" => Some((|| {
            let Some(raw) = read::field(op, "record") else {
                return Err(read::invalid("\"record\" must be an object"));
            };
            let JsValue::Object(rec) = js_value::from_json(raw)? else {
                return Err(read::invalid("\"record\" must be an object"));
            };
            let out = JsValue::Array(derived_symbol_data_of(&rec));
            Ok(js_value::to_marker_json(&out))
        })()),
        "textStyleOverrides" => Some((|| {
            let node = node_ref(g, op, "id")?;
            let overrides = text_style_overrides(node);
            let out = JsValue::Array(
                overrides
                    .into_iter()
                    .map(|(id, style)| {
                        let mut o = JsObject::new();
                        o.insert("id", JsValue::Number(id as f64));
                        o.insert("style", JsValue::Object(style_override_to_js(&style)));
                        JsValue::Object(o)
                    })
                    .collect(),
            );
            Ok(js_value::to_marker_json(&out))
        })()),
        "variableMetadataNodeChange" => Some((|| {
            let id = read::text(op, "id")?;
            let Some(variable) = g.vars().variables().get(&id) else {
                return Err(read::invalid("no such variable"));
            };
            let mode_map: Option<JsObject> = match read::field(op, "modes") {
                None | Some(Json::Null) => None,
                Some(raw) => match js_value::from_json(raw)? {
                    JsValue::Object(o) => Some(o),
                    _ => return Err(read::invalid("\"modes\" must be an object")),
                },
            };
            let mode_key = |mode_id: &JsString| -> String {
                if let Some(map) = &mode_map
                    && let Some(JsValue::String(u)) = map.get(mode_id.0.as_slice())
                {
                    return units_str(u);
                }
                mode_id.to_string()
            };
            let nc = variable_metadata_node_change(variable, &mode_key);
            Ok(js_value::to_marker_json(&JsValue::Object(nc)))
        })()),

        _ => sg_instance_ops::instance_ops(script, g, name, op)
            .or_else(|| sg_variable_ops::variable_ops(script, g, name, op)),
    }
}

/// Port of `runFigScript` (`graph.ts`).
pub fn run_fig_script(script: String) -> Result<String, String> {
    sg_script::run_graph_script_with(&script, fig_ops)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runs_fills_own_sizing_and_component_prop_index() {
        let script = r#"[{"op":"buildComponentPropIndex"}]"#;
        let out = run_fig_script(script.into()).unwrap_or_default();
        assert!(
            out.starts_with(r#"{"results":[{"ok":{"componentPropertyDefinitions":[]}}]"#),
            "{out}"
        );
    }

    #[test]
    fn variable_binding_entry_reports_missing_and_non_finite_errors() {
        let script = r#"[{"op":"variableBindingEntry","field":"width","variableId":"9:9"},{"op":"variableBindingEntry","field":"unknownField","variableId":"9:9"}]"#;
        let out = run_fig_script(script.into()).unwrap_or_default();
        assert!(
            out.contains(r#"{"error":"Error: Missing bound variable 9:9"}"#),
            "{out}"
        );
        assert!(out.contains(r#"{"ok":{"$undefined":true}}"#), "{out}");
    }
}
