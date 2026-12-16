//! The Rust port of `extra-ops.ts`: the design-jsx graph-taking exports the renderer port
//! unblocked, on a fresh `scene_graph::scene::Graph`.
//!
//! The script is `{"nodes": [...], "op": {...}, "seed"?: number}`; `nodes` builds a graph in
//! order (`key`, `type`, `parent` alias, `fields`), then one op runs. `seed` pins component
//! property ids. Results are canonical JSON; errors are the thrown `.message`.

#![forbid(unsafe_code)]

use std::cell::RefCell;
use std::time::Duration;

use js_sandbox::{Limits, Sandbox};
use scene_graph::scene::defaults::create_default_node;
use scene_graph::types::NodePatch;
use std::rc::Rc;

use design_jsx::component_properties::{
    PropertyIds, bind_properties, infer_component_set_properties, lookup_by_name,
};
use design_jsx::cooperative::CooperativeRender;
use design_jsx::design_renderer::DesignJSXRenderer;
use design_jsx::export::node::{
    design_jsx_element, scene_node_attributes, selection_to_jsx_with_layers,
};
use design_jsx::export::node::{scene_node_to_jsx, selection_to_jsx};
use design_jsx::export::reka::reka_export;
use design_jsx::helpers::{helper, unsupported_option_warnings};
use design_jsx::own_layer::{render_connector_node, render_shape_node, render_sticky_node};
use design_jsx::reconcile::reconcile_rendered_layers;
use design_jsx::reka::{bind_input, bind_part, create_scope, finish_root};
use design_jsx::renderer::{
    NoLayout, RenderOptions, RenderResult, TreeNode, bind_variable_prop_api, element_overrides,
    prepare_scalar_bindings_api, render_tree, resolve_for_layer_api, tree_from_json,
};
use design_jsx::variable_defs::apply_variable_definitions;
use design_jsx::vector_paths::place_vector_paths;
use js_json::Json;
use js_value::{JsObject, JsValue};
use scene_graph::scene::{Graph, IdGen};
use scene_graph::types::{JsString, decode_node_patch, encode_node};

struct NodeSpec {
    key: String,
    type_: String,
    parent: Option<String>,
    fields: Option<Json>,
}

struct Script {
    nodes: Vec<NodeSpec>,
    variables: Option<Json>,
    op_name: String,
    op: Vec<(Vec<u16>, Json)>,
    seed: Option<u32>,
}

fn entries_of(value: &Json) -> Option<&Vec<(Vec<u16>, Json)>> {
    match value {
        Json::Obj(entries) => Some(entries),
        _ => None,
    }
}

fn field<'j>(entries: &'j [(Vec<u16>, Json)], key: &str) -> Option<&'j Json> {
    entries
        .iter()
        .find(|(name, _)| String::from_utf16(name).is_ok_and(|name| name == key))
        .map(|(_, value)| value)
}

fn string_of(value: Option<&Json>) -> Option<String> {
    match value {
        Some(Json::Str(units)) => String::from_utf16(units).ok(),
        _ => None,
    }
}

/// The node types a script may create, as the driver's `NODE_TYPES` lists them.
const NODE_TYPES: [&str; 21] = [
    "CANVAS",
    "FRAME",
    "RECTANGLE",
    "ROUNDED_RECTANGLE",
    "ELLIPSE",
    "TEXT",
    "LINE",
    "STAR",
    "POLYGON",
    "VECTOR",
    "BOOLEAN_OPERATION",
    "GROUP",
    "SECTION",
    "COMPONENT",
    "COMPONENT_SET",
    "INSTANCE",
    "CONNECTOR",
    "SHAPE_WITH_TEXT",
    "STICKY",
    "SLICE",
    "SCRIPT",
];

/// JS truthiness of a script field: `op.parent ? … : page` in the driver.
fn json_truthy(value: Option<&Json>) -> bool {
    match value {
        None | Some(Json::Null) => false,
        Some(Json::Bool(flag)) => *flag,
        Some(Json::Num(number)) => *number != 0.0,
        Some(Json::Str(units)) => !units.is_empty(),
        Some(_) => true,
    }
}

fn node_spec(value: &Json) -> Result<NodeSpec, String> {
    let entries = entries_of(value).ok_or("invalid script")?;
    let key = string_of(field(entries, "key")).ok_or("invalid script")?;
    let type_ = string_of(field(entries, "type")).ok_or("invalid script")?;
    if !NODE_TYPES.contains(&type_.as_str()) {
        return Err("invalid script".to_owned());
    }
    let parent = match field(entries, "parent") {
        None | Some(Json::Null) => None,
        Some(value) => Some(string_of(Some(value)).ok_or("invalid script")?),
    };
    let fields = match field(entries, "fields") {
        None => None,
        Some(Json::Obj(_)) => field(entries, "fields").cloned(),
        Some(_) => return Err("invalid script".to_owned()),
    };
    Ok(NodeSpec {
        key,
        type_,
        parent,
        fields,
    })
}

fn script_of(script: &str) -> Result<Script, String> {
    let units: Vec<u16> = script.encode_utf16().collect();
    let parsed = js_json::parse(&units);
    let Some(Json::Obj(entries)) = &parsed else {
        return Err("invalid script".to_owned());
    };
    let mut nodes = Vec::new();
    if let Some(Json::Arr(items)) = field(entries, "nodes") {
        for item in items {
            nodes.push(node_spec(item)?);
        }
    } else if field(entries, "nodes").is_some() {
        return Err("invalid script".to_owned());
    }
    let Some(Json::Obj(op)) = field(entries, "op") else {
        return Err("invalid script".to_owned());
    };
    let op = op.clone();
    let op_name = string_of(field(&op, "name")).ok_or("invalid script")?;
    let seed = match field(entries, "seed") {
        None => None,
        Some(Json::Num(number)) => Some(to_uint32(*number)),
        Some(_) => return Err("invalid script".to_owned()),
    };
    let variables = field(entries, "variables").cloned();
    Ok(Script {
        nodes,
        variables,
        op_name,
        op,
        seed,
    })
}

fn to_uint32(number: f64) -> u32 {
    if !number.is_finite() {
        return 0;
    }
    number.trunc().rem_euclid(4_294_967_296.0) as u32
}

fn fresh_graph() -> Result<Graph, String> {
    let mut counter = 0u64;
    let ids: IdGen = Rc::new(RefCell::new(move |_: &Graph| {
        counter += 1;
        format!("0:{counter}")
    }));
    Graph::new(ids)
}

fn patch_of(fields: &Json) -> Result<scene_graph::types::NodePatch, String> {
    let text = String::from_utf16_lossy(&js_json::stringify(fields));
    decode_node_patch(&text)
}

fn build_graph(graph: &mut Graph, nodes: &[NodeSpec]) -> Result<Vec<(String, JsString)>, String> {
    let page = graph
        .get_pages(true)
        .first()
        .cloned()
        .ok_or_else(|| "no page in the graph".to_owned())?;
    let mut ids: Vec<(String, JsString)> = Vec::new();
    for node in nodes {
        let parent = match &node.parent {
            Some(key) if !key.is_empty() => match ids.iter().find(|(known, _)| known == key) {
                Some((_, id)) => id.clone(),
                None => return Err("invalid script".to_owned()),
            },
            None | Some(_) => page.clone(),
        };
        let fields = match &node.fields {
            Some(fields) => fields.clone(),
            None => Json::Obj(Vec::new()),
        };
        let id = match patch_of(&fields)
            .and_then(|patch| graph.create_node(&node.type_, &parent, &patch))
        {
            Ok(id) => id,
            Err(_) => return Err("invalid script".to_owned()),
        };
        ids.push((node.key.clone(), id));
    }
    Ok(ids)
}

fn canonical(value: &Json) -> Json {
    match value {
        Json::Obj(entries) => {
            let mut sorted: Vec<(Vec<u16>, Json)> = entries
                .iter()
                .map(|(key, item)| (key.clone(), canonical(item)))
                .collect();
            sorted.sort_by(|a, b| a.0.cmp(&b.0));
            Json::Obj(sorted)
        }
        Json::Arr(items) => Json::Arr(items.iter().map(canonical).collect()),
        other => other.clone(),
    }
}

/// `JSON.stringify` of a value the way the TS driver canonicalizes it: object keys whose value
/// is `undefined` are left out (and arrays keep a null hole, as `JSON.stringify` writes it).
fn js_canonical(value: &JsValue) -> Json {
    match value {
        JsValue::Object(object) => {
            // A revived variable handle carries a symbol marker, so `JSON.stringify` writes only
            // its `name` and `collection`; the seam's `$var` spelling never reaches the output.
            if let Some(JsValue::String(name)) = object.get("$var") {
                let mut entries = vec![("name".encode_utf16().collect(), Json::Str(name.to_vec()))];
                match object.get("collection") {
                    Some(JsValue::Undefined) | None => {}
                    Some(collection) => entries.push((
                        "collection".encode_utf16().collect(),
                        js_canonical(collection),
                    )),
                }
                return Json::Obj(entries);
            }
            let mut entries = Vec::new();
            for (key, item) in object.iter() {
                if matches!(item, JsValue::Undefined) {
                    continue;
                }
                entries.push((key.to_vec(), js_canonical(item)));
            }
            Json::Obj(entries)
        }
        JsValue::Array(items) => Json::Arr(
            items
                .iter()
                .map(|item| {
                    if matches!(item, JsValue::Undefined) {
                        Json::Null
                    } else {
                        js_canonical(item)
                    }
                })
                .collect(),
        ),
        // `JSON.stringify` of a Map or Set writes its enumerable own properties, which are none.
        JsValue::Map(_) | JsValue::Set(_) => Json::Obj(Vec::new()),
        other => js_value::to_json(other),
    }
}

fn canonical_text(value: &Json) -> String {
    String::from_utf16_lossy(&js_json::stringify(&canonical(value)))
}

fn text(value: &str) -> Json {
    Json::Str(value.encode_utf16().collect())
}

/// A design-JSX source as its code units: the export spells a lone surrogate (`spell_units`).
fn spelled_text(value: &str) -> Json {
    Json::Str(scene_graph::types::read_spelled(value))
}

fn known_tree_type(tag: &str) -> bool {
    matches!(
        tag,
        "frame"
            | "text"
            | "rectangle"
            | "rounded-rectangle"
            | "ellipse"
            | "line"
            | "star"
            | "polygon"
            | "vector"
            | "boolean-operation"
            | "group"
            | "section"
            | "component"
            | "component-set"
            | "instance"
            | "connector"
            | "shape"
            | "sticky"
            | "slice"
            | "script"
    )
}

thread_local! {
    static NODE_FIELDS_SANDBOX: RefCell<Option<Sandbox>> = const { RefCell::new(None) };
}

fn render_source(source: &str) -> Result<Json, String> {
    NODE_FIELDS_SANDBOX.with(|cell| {
        let mut slot = cell.borrow_mut();
        if slot.is_none() {
            *slot = Some(Sandbox::new(Limits::default()).map_err(|error| error.to_string())?);
        }
        let sandbox = slot.as_ref().ok_or_else(|| "no sandbox".to_owned())?;
        let reply = sandbox
            .render_design_jsx(source, None, Some(Duration::from_secs(60)))
            .map_err(|error| error.to_string())?;
        let units: Vec<u16> = reply.encode_utf16().collect();
        let parsed = js_json::parse(&units).ok_or_else(|| "invalid engine reply".to_owned())?;
        if let Some(error) = parsed.get("error").and_then(|value| match value {
            Json::Str(units) => Some(String::from_utf16_lossy(units)),
            _ => None,
        }) {
            return Err(error);
        }
        parsed
            .get("ok")
            .and_then(|ok| ok.get("tree"))
            .cloned()
            .ok_or_else(|| "invalid engine reply".to_owned())
    })
}

fn valid_property_handles(value: &Json) -> bool {
    match value {
        Json::Arr(items) => items.iter().all(valid_property_handles),
        Json::Obj(entries) => {
            if let Some(handle) = field(entries, "$property") {
                return match handle {
                    Json::Obj(handle) => string_of(field(handle, "name")).is_some(),
                    _ => false,
                };
            }
            entries.iter().all(|(_, item)| valid_property_handles(item))
        }
        _ => true,
    }
}

fn variable_id(graph: &Graph, name: &str) -> Option<JsString> {
    graph
        .vars()
        .variables()
        .values()
        .find(|variable| String::from_utf16_lossy(&variable.name.0) == name)
        .map(|variable| variable.id.clone())
}

/// Replaces the `name` of the property definition `id` in an encoded node dump with
/// `$undefined`, which `JSON.stringify` writes for the original's undefined name.
fn undefined_property_name(result: &mut Json, id: &JsString) {
    fn units(text: &str) -> Vec<u16> {
        text.encode_utf16().collect()
    }
    let Json::Obj(entries) = result else {
        return;
    };
    let Some((_, Json::Obj(ok))) = entries.iter_mut().find(|(key, _)| *key == units("ok")) else {
        return;
    };
    let Some((_, Json::Arr(nodes))) = ok.iter_mut().find(|(key, _)| *key == units("nodes")) else {
        return;
    };
    for node in nodes {
        let Json::Str(text) = node else {
            continue;
        };
        let Some(mut parsed) = js_json::parse(text) else {
            continue;
        };
        let Json::Obj(fields) = &mut parsed else {
            continue;
        };
        let Some((_, Json::Arr(definitions))) = fields
            .iter_mut()
            .find(|(key, _)| *key == units("componentPropertyDefinitions"))
        else {
            continue;
        };
        let mut changed = false;
        for definition in definitions.iter_mut() {
            let Json::Obj(properties) = definition else {
                continue;
            };
            let same_id = properties
                .iter()
                .any(|(key, value)| *key == units("id") && *value == Json::Str(id.0.clone()));
            if !same_id {
                continue;
            }
            js_json::set_key(
                properties,
                units("name"),
                Json::Obj(vec![(units("$undefined"), Json::Bool(true))]),
            );
            changed = true;
        }
        if changed {
            *node = Json::Str(js_json::stringify(&parsed));
        }
    }
}

fn with_nodes(graph: &Graph, value: Json) -> Json {
    let nodes: Vec<Json> = graph
        .nodes()
        .map(|node| Json::Str(encode_node(node).encode_utf16().collect()))
        .collect();
    Json::Obj(vec![(
        "ok".encode_utf16().collect(),
        Json::Obj(vec![
            ("value".encode_utf16().collect(), value),
            ("nodes".encode_utf16().collect(), Json::Arr(nodes)),
        ]),
    )])
}

fn ok_canonical(graph: &Graph, value: &Json) -> Json {
    with_nodes(
        graph,
        Json::Str(canonical_text(value).encode_utf16().collect()),
    )
}

/// A renderer result as `render.ts` reports it.
fn rendered_tree_json(graph: &Graph, result: &RenderResult) -> Json {
    let mut entries = vec![
        ("id".encode_utf16().collect(), text(&result.id)),
        ("name".encode_utf16().collect(), text(&result.name)),
        ("type".encode_utf16().collect(), text(&result.node_type)),
        (
            "childIds".encode_utf16().collect(),
            Json::Arr(result.child_ids.iter().map(|id| text(id)).collect()),
        ),
    ];
    if !result.warnings.is_empty() {
        entries.push((
            "warnings".encode_utf16().collect(),
            Json::Arr(
                result
                    .warnings
                    .iter()
                    .map(|warning| text(warning))
                    .collect(),
            ),
        ));
    }
    ok_json(graph, Json::Obj(entries))
}

fn ok_json(graph: &Graph, value: Json) -> Json {
    with_nodes(graph, value)
}

fn null_ok(graph: &Graph) -> Json {
    with_nodes(graph, Json::Null)
}

fn clean_error(message: &str) -> &str {
    message.strip_prefix("Error: ").unwrap_or(message)
}

fn error_json(message: &str) -> Json {
    Json::Obj(vec![(
        "error".encode_utf16().collect(),
        Json::Str(message.encode_utf16().collect()),
    )])
}

fn encode(value: &Json) -> String {
    String::from_utf16_lossy(&js_json::stringify(value))
}

fn json_strings(value: Option<&Json>) -> Result<Vec<String>, String> {
    match value {
        None => Ok(Vec::new()),
        Some(Json::Arr(items)) => Ok(items
            .iter()
            .filter_map(|item| string_of(Some(item)))
            .collect()),
        Some(_) => Err("invalid script".to_owned()),
    }
}

/// Every `$var` marker names a collection whose modes each hold a `values` object.
fn valid_variable_value(value: &Json) -> bool {
    match value {
        Json::Str(_) | Json::Num(_) | Json::Bool(_) => true,
        Json::Obj(entries) => {
            if field(entries, "$var").is_some() {
                return valid_variable_definitions(value);
            }
            ["r", "g", "b", "a"]
                .iter()
                .all(|key| matches!(field(entries, key), Some(Json::Num(n)) if n.is_finite()))
        }
        _ => false,
    }
}

fn valid_variable_definitions(value: &Json) -> bool {
    match value {
        Json::Arr(items) => items.iter().all(valid_variable_definitions),
        Json::Obj(entries) => {
            let get = |name: &str| field(entries, name);
            if get("$var").is_some() && get("collection").is_some() {
                if string_of(get("$var")).is_none() {
                    return false;
                }
                let Some(Json::Obj(collection)) = get("collection") else {
                    return false;
                };
                if string_of(field(collection, "name")).is_none() {
                    return false;
                }
                let Some(Json::Arr(modes)) = field(collection, "modes") else {
                    return false;
                };
                return modes.iter().all(|mode| {
                    let Json::Obj(mode) = mode else {
                        return false;
                    };
                    string_of(field(mode, "name")).is_some()
                        && matches!(field(mode, "values"), Some(Json::Obj(values)) if values.iter().all(|(_, value)| valid_variable_value(value)))
                });
            }
            entries
                .iter()
                .all(|(_, item)| valid_variable_definitions(item))
        }
        _ => true,
    }
}

/// Color objects in a tree carry four finite numbers.
fn valid_colors(value: &Json) -> bool {
    match value {
        Json::Arr(items) => items.iter().all(valid_colors),
        Json::Obj(entries) => {
            if ["r", "g", "b", "a"]
                .iter()
                .any(|key| field(entries, key).is_some())
            {
                return ["r", "g", "b", "a"]
                    .iter()
                    .all(|key| matches!(field(entries, key), Some(Json::Num(n)) if n.is_finite()));
            }
            entries.iter().all(|(_, item)| valid_colors(item))
        }
        _ => true,
    }
}

fn op_tree(op: &[(Vec<u16>, Json)]) -> Result<TreeNode, String> {
    let tree = field(op, "tree").ok_or_else(|| "invalid script".to_owned())?;
    if !valid_colors(tree) {
        return Err("invalid script".to_owned());
    }
    tree_from_json(tree).ok_or_else(|| "invalid script".to_owned())
}

/// An op's node reference: an alias from the setup, or the raw id TS would read.
fn resolve_key(ids: &[(String, JsString)], key: &str) -> JsString {
    ids.iter()
        .find(|(known, _)| known == key)
        .map(|(_, id)| id.clone())
        .unwrap_or_else(|| JsString::from(key))
}

fn op_node(
    graph: &Graph,
    ids: &[(String, JsString)],
    op: &[(Vec<u16>, Json)],
    field_name: &str,
) -> Result<JsString, String> {
    let key = string_of(field(op, field_name)).ok_or("invalid script")?;
    let id = resolve_key(ids, &key);
    if graph.node(&id).is_none() {
        return Err(format!("no node \"{key}\""));
    }
    Ok(id)
}

fn layer_of(op: &[(Vec<u16>, Json)]) -> JsObject {
    match field(op, "layer").and_then(|value| js_value::from_json(value).ok()) {
        Some(JsValue::Object(object)) => object,
        _ => JsObject::new(),
    }
}

fn reference_json(reference: &scene_graph::types::ComponentPropertyReference) -> Json {
    Json::Obj(vec![
        (
            "field".encode_utf16().collect(),
            text(reference.field.as_str()),
        ),
        (
            "propertyId".encode_utf16().collect(),
            Json::Str(reference.property_id.0.clone()),
        ),
    ])
}

/// Port of `runExtraOpsScript` (`extra-ops.ts`).
pub fn run_extra_ops_script(script: String) -> Result<String, String> {
    let parsed = match script_of(&script) {
        Ok(parsed) => parsed,
        Err(error) => return Ok(encode(&error_json(&error))),
    };
    let mut graph = match fresh_graph() {
        Ok(graph) => graph,
        Err(error) => return Ok(encode(&error_json(&error))),
    };
    let ids = match build_graph(&mut graph, &parsed.nodes) {
        Ok(ids) => ids,
        Err(error) => return Ok(encode(&error_json(&error))),
    };
    if let Some(variables) = parsed.variables.as_ref() {
        let Some(tree) = tree_from_json(variables) else {
            return Ok(encode(&error_json("invalid script")));
        };
        if let Err(error) = apply_variable_definitions(&mut graph, &tree) {
            return Ok(encode(&error_json(clean_error(&error))));
        }
    }
    let mut property_ids = PropertyIds::new(Some(parsed.seed.unwrap_or(20_261_212)));
    let reply = match parsed.op_name.as_str() {
        "rekaExport" => {
            let id = match op_node(&graph, &ids, &parsed.op, "id") {
                Ok(id) => id,
                Err(error) => return Ok(encode(&error_json(&error))),
            };
            let Some(owner) = graph.node(&id) else {
                return Ok(encode(&error_json("no node")));
            };
            match reka_export(&graph, owner) {
                None => null_ok(&graph),
                Some(export) => {
                    let mut tags = Vec::new();
                    for (id, tag) in &export.tags {
                        tags.push(Json::Arr(vec![Json::Str(id.0.clone()), text(tag)]));
                    }
                    let mut props = Vec::new();
                    for (id, list) in &export.props {
                        let mut pairs = Vec::new();
                        for pair in list {
                            pairs.push(pair.clone());
                        }
                        props.push(Json::Arr(vec![
                            Json::Str(id.0.clone()),
                            Json::Arr(pairs.iter().map(js_value::to_json).collect()),
                        ]));
                    }
                    let flatten: Vec<Json> = export
                        .flatten
                        .iter()
                        .map(|id| Json::Str(id.0.clone()))
                        .collect();
                    let value = Json::Obj(vec![
                        ("flatten".encode_utf16().collect(), Json::Arr(flatten)),
                        ("props".encode_utf16().collect(), Json::Arr(props)),
                        ("tags".encode_utf16().collect(), Json::Arr(tags)),
                    ]);
                    ok_canonical(&graph, &value)
                }
            }
        }
        "selectionToJSX" => {
            let keys = match json_strings(field(&parsed.op, "ids")) {
                Ok(keys) => keys,
                Err(error) => return Ok(encode(&error_json(&error))),
            };
            let node_ids: Vec<JsString> = keys
                .iter()
                .map(|key| JsString::from(key.as_str()))
                .collect();
            match selection_to_jsx(&graph, &node_ids) {
                Ok(text) => ok_json(&graph, spelled_text(&text)),
                Err(error) => error_json(clean_error(&error)),
            }
        }
        "placeVectorPaths" => {
            let id = match op_node(&graph, &ids, &parsed.op, "id") {
                Ok(id) => id,
                Err(error) => return Ok(encode(&error_json(&error))),
            };
            let Some(node) = graph.node(&id).cloned() else {
                return Ok(encode(&error_json("no node")));
            };
            let props = field(&parsed.op, "props")
                .and_then(|value| js_value::from_json(value).ok())
                .unwrap_or(js_value::JsValue::Undefined);
            let bounds = field(&parsed.op, "bounds")
                .and_then(|value| js_value::from_json(value).ok())
                .unwrap_or(js_value::JsValue::Undefined);
            match place_vector_paths(&mut graph, &node, &props, || bounds) {
                Ok(()) => null_ok(&graph),
                Err(error) => error_json(clean_error(&error)),
            }
        }
        "bindPart" => {
            let owner = match op_node(&graph, &ids, &parsed.op, "owner") {
                Ok(id) => id,
                Err(error) => return Ok(encode(&error_json(&error))),
            };
            let frame = match op_node(&graph, &ids, &parsed.op, "frame") {
                Ok(id) => id,
                Err(error) => return Ok(encode(&error_json(&error))),
            };
            let kind = string_of(field(&parsed.op, "kind")).unwrap_or_default();
            let part = string_of(field(&parsed.op, "part")).unwrap_or_default();
            let mut scope = create_scope(&kind, owner);
            match bind_part(&mut graph, &mut scope, &frame, &part, &mut property_ids) {
                Ok(()) => null_ok(&graph),
                Err(error) => error_json(clean_error(&error)),
            }
        }
        "bindInput" => {
            let owner = match op_node(&graph, &ids, &parsed.op, "owner") {
                Ok(id) => id,
                Err(error) => return Ok(encode(&error_json(&error))),
            };
            let text = match op_node(&graph, &ids, &parsed.op, "text") {
                Ok(id) => id,
                Err(error) => return Ok(encode(&error_json(&error))),
            };
            let kind = string_of(field(&parsed.op, "kind")).unwrap_or_default();
            let value = string_of(field(&parsed.op, "value")).unwrap_or_default();
            let property_name =
                field(&parsed.op, "propertyName").and_then(|value| string_of(Some(value)));
            // The original passes an absent `propertyName` through as `undefined`, which its
            // encoder writes as `$undefined`; the graph model cannot hold that, so the dump is
            // patched for the definition this call created.
            let name = property_name.clone().unwrap_or_default();
            let mut scope = create_scope(&kind, owner);
            match bind_input(
                &mut graph,
                &mut scope,
                &text,
                &value,
                &name,
                &mut property_ids,
            ) {
                Ok(created) => {
                    let mut result = null_ok(&graph);
                    if let (true, Some(id)) = (property_name.is_none(), created) {
                        undefined_property_name(&mut result, &id);
                    }
                    result
                }
                Err(error) => error_json(clean_error(&error)),
            }
        }
        "finishRoot" => {
            let owner = match op_node(&graph, &ids, &parsed.op, "owner") {
                Ok(id) => id,
                Err(error) => return Ok(encode(&error_json(&error))),
            };
            let kind = string_of(field(&parsed.op, "kind")).unwrap_or_default();
            let props = field(&parsed.op, "props")
                .and_then(|value| js_value::from_json(value).ok())
                .unwrap_or(js_value::JsValue::Undefined);
            let scope = create_scope(&kind, owner);
            match finish_root(&mut graph, &scope, &props) {
                Ok(()) => null_ok(&graph),
                Err(error) => error_json(clean_error(&error)),
            }
        }
        "resolveForLayer" => {
            let variable = match field(&parsed.op, "variable") {
                None => "undefined".to_owned(),
                Some(Json::Str(units)) => String::from_utf16_lossy(units),
                Some(Json::Null) => "null".to_owned(),
                Some(Json::Bool(value)) => value.to_string(),
                Some(Json::Num(value)) => format!("{value}"),
                Some(other) => String::from_utf16_lossy(&js_json::stringify(other)),
            };
            let Some(variable_id) = variable_id(&graph, &variable) else {
                return Ok(encode(&error_json(&format!("no variable {variable}"))));
            };
            let parent = match op_node(&graph, &ids, &parsed.op, "parent") {
                Ok(id) => id,
                Err(error) => return Ok(encode(&error_json(&error))),
            };
            let modes =
                field(&parsed.op, "modes").and_then(|value| js_value::from_json(value).ok());
            let value = match resolve_for_layer_api(&graph, &variable_id, &parent, modes) {
                Some(value) => Json::Str(
                    canonical_text(&js_value::to_json(&value))
                        .encode_utf16()
                        .collect(),
                ),
                None => Json::Null,
            };
            ok_json(&graph, value)
        }
        "bindVariableProp" => {
            let parent = match op_node(&graph, &ids, &parsed.op, "parent") {
                Ok(id) => id,
                Err(error) => return Ok(encode(&error_json(&error))),
            };
            let Some(js_value::JsValue::Object(mut target)) =
                field(&parsed.op, "target").and_then(|value| js_value::from_json(value).ok())
            else {
                return Ok(encode(&error_json("invalid script")));
            };
            let mut bindings: Vec<(String, String)> = Vec::new();
            if let Some(js_value::JsValue::Object(initial)) =
                field(&parsed.op, "bindings").and_then(|value| js_value::from_json(value).ok())
            {
                for (key, value) in initial.iter() {
                    if let js_value::JsValue::String(units) = value {
                        bindings.push((
                            String::from_utf16_lossy(key),
                            String::from_utf16_lossy(units),
                        ));
                    }
                }
            }
            let Some(key) = string_of(field(&parsed.op, "key")) else {
                return Ok(encode(&error_json("invalid script")));
            };
            let Some(field_name) = string_of(field(&parsed.op, "field")) else {
                return Ok(encode(&error_json("invalid script")));
            };
            let modes =
                field(&parsed.op, "modes").and_then(|value| js_value::from_json(value).ok());
            if let Err(error) = bind_variable_prop_api(
                &graph,
                &mut target,
                &mut bindings,
                &key,
                &field_name,
                &parent,
                modes,
            ) {
                return Ok(encode(&error_json(clean_error(&error))));
            }
            let mut binding_pairs = js_value::JsObject::new();
            for (key, value) in bindings {
                binding_pairs.insert(key.as_str(), js_value::JsValue::string(&value));
            }
            let value = Json::Obj(vec![
                (
                    "target".encode_utf16().collect(),
                    js_canonical(&js_value::JsValue::Object(target)),
                ),
                (
                    "bindings".encode_utf16().collect(),
                    js_canonical(&js_value::JsValue::Object(binding_pairs)),
                ),
            ]);
            ok_canonical(&graph, &value)
        }
        "prepareScalarBindings" => {
            let parent = match op_node(&graph, &ids, &parsed.op, "parent") {
                Ok(id) => id,
                Err(error) => return Ok(encode(&error_json(&error))),
            };
            let Some(js_value::JsValue::Object(mut props)) =
                field(&parsed.op, "props").and_then(|value| js_value::from_json(value).ok())
            else {
                return Ok(encode(&error_json("invalid script")));
            };
            let mut bindings: Vec<(String, String)> = Vec::new();
            let modes =
                field(&parsed.op, "modes").and_then(|value| js_value::from_json(value).ok());
            let is_text = matches!(field(&parsed.op, "isText"), Some(Json::Bool(true)));
            if let Err(error) = prepare_scalar_bindings_api(
                &graph,
                &mut props,
                &mut bindings,
                is_text,
                &parent,
                modes,
            ) {
                return Ok(encode(&error_json(clean_error(&error))));
            }
            let mut binding_pairs = js_value::JsObject::new();
            for (key, value) in bindings {
                binding_pairs.insert(key.as_str(), js_value::JsValue::string(&value));
            }
            let value = Json::Obj(vec![
                (
                    "props".encode_utf16().collect(),
                    js_canonical(&js_value::JsValue::Object(props)),
                ),
                (
                    "bindings".encode_utf16().collect(),
                    js_canonical(&js_value::JsValue::Object(binding_pairs)),
                ),
            ]);
            ok_canonical(&graph, &value)
        }
        "reconcileRenderedLayers" => {
            // `(op.existing as string[]).map` throws V8's TypeError when the key is not there.
            let Some(Json::Arr(existing)) = field(&parsed.op, "existing") else {
                return Ok(encode(&error_json(
                    "Cannot read properties of undefined (reading 'map')",
                )));
            };
            let mut existing_ids = Vec::new();
            for key in existing {
                let Some(key) = string_of(Some(key)) else {
                    return Ok(encode(&error_json("invalid script")));
                };
                let id = resolve_key(&ids, &key);
                if graph.node(&id).is_none() {
                    return Ok(encode(&error_json(&format!("no node \"{key}\""))));
                }
                existing_ids.push(id);
            }
            let Some(Json::Arr(rendered)) = field(&parsed.op, "rendered") else {
                return Ok(encode(&error_json(
                    "Cannot read properties of undefined (reading 'map')",
                )));
            };
            let mut rendered_ids = Vec::new();
            for key in rendered {
                let Some(key) = string_of(Some(key)) else {
                    return Ok(encode(&error_json("invalid script")));
                };
                let id = resolve_key(&ids, &key);
                if graph.node(&id).is_none() {
                    return Ok(encode(&error_json(&format!("no node \"{key}\""))));
                }
                rendered_ids.push(id);
            }
            match reconcile_rendered_layers(&mut graph, &existing_ids, &rendered_ids) {
                Ok((root_ids, pairs)) => {
                    let roots: Vec<Json> =
                        root_ids.iter().map(|id| Json::Str(id.0.clone())).collect();
                    let ids_json: Vec<(Vec<u16>, Json)> = pairs
                        .iter()
                        .map(|(rendered, existing)| {
                            (
                                rendered.encode_utf16().collect(),
                                Json::Str(existing.encode_utf16().collect()),
                            )
                        })
                        .collect();
                    let value = Json::Obj(vec![
                        ("rootIds".encode_utf16().collect(), Json::Arr(roots)),
                        ("ids".encode_utf16().collect(), Json::Obj(ids_json)),
                    ]);
                    ok_canonical(&graph, &value)
                }
                Err(error) => error_json(clean_error(&error)),
            }
        }
        "selectionToJSXWithLayers" => {
            let node_ids: Vec<JsString> = match json_strings(field(&parsed.op, "ids")) {
                Ok(ids) => ids
                    .into_iter()
                    .map(|id| JsString::from(id.as_str()))
                    .collect(),
                Err(error) => return Ok(encode(&error_json(&error))),
            };
            let declare = field(&parsed.op, "declarations")
                .and_then(|value| match value {
                    Json::Bool(value) => Some(*value),
                    _ => None,
                })
                .unwrap_or(true);
            match selection_to_jsx_with_layers(&graph, &node_ids, declare) {
                Ok((code, layer_ids)) => {
                    let ids: Vec<Json> = layer_ids
                        .into_iter()
                        .map(|id| id.map_or(Json::Null, |id| Json::Str(id.0)))
                        .collect();
                    let value = Json::Obj(vec![
                        ("code".encode_utf16().collect(), spelled_text(&code)),
                        ("layerIds".encode_utf16().collect(), Json::Arr(ids)),
                    ]);
                    ok_canonical(&graph, &value)
                }
                Err(error) => error_json(clean_error(&error)),
            }
        }
        "sceneNodeAttributes" => {
            let id = match op_node(&graph, &ids, &parsed.op, "id") {
                Ok(id) => id,
                Err(error) => return Ok(encode(&error_json(&error))),
            };
            match scene_node_attributes(&graph, &id) {
                Ok(None) => ok_json(&graph, Json::Null),
                Ok(Some(attributes)) => {
                    let items: Vec<Json> = attributes
                        .iter()
                        .map(|attribute| {
                            Json::Obj(vec![
                                (
                                    "name".encode_utf16().collect(),
                                    spelled_text(&attribute.name),
                                ),
                                (
                                    "source".encode_utf16().collect(),
                                    spelled_text(&attribute.source),
                                ),
                            ])
                        })
                        .collect();
                    ok_canonical(&graph, &Json::Arr(items))
                }
                Err(error) => error_json(clean_error(&error)),
            }
        }
        "designJSXElement" => {
            let id = match op_node(&graph, &ids, &parsed.op, "id") {
                Ok(id) => id,
                Err(error) => return Ok(encode(&error_json(&error))),
            };
            match design_jsx_element(&graph, &id) {
                Ok(None) => ok_json(&graph, Json::Null),
                Ok(Some(element)) => {
                    let attributes: Vec<(Vec<u16>, Json)> = element
                        .attributes
                        .iter()
                        .map(|(name, source)| (name.encode_utf16().collect(), spelled_text(source)))
                        .collect();
                    let value = Json::Obj(vec![
                        ("tag".encode_utf16().collect(), text(&element.tag)),
                        ("attributes".encode_utf16().collect(), Json::Obj(attributes)),
                        (
                            "text".encode_utf16().collect(),
                            element.text.as_deref().map_or(Json::Null, spelled_text),
                        ),
                        (
                            "childIds".encode_utf16().collect(),
                            Json::Arr(
                                element
                                    .child_ids
                                    .iter()
                                    .map(|id| Json::Str(id.0.clone()))
                                    .collect(),
                            ),
                        ),
                    ]);
                    ok_canonical(&graph, &value)
                }
                Err(error) => error_json(clean_error(&error)),
            }
        }
        "sceneNodeToJSX" => {
            let id = match op_node(&graph, &ids, &parsed.op, "id") {
                Ok(id) => id,
                Err(error) => return Ok(encode(&error_json(&error))),
            };
            match scene_node_to_jsx(&graph, &id) {
                Ok(text) => ok_json(&graph, spelled_text(&text)),
                Err(error) => error_json(clean_error(&error)),
            }
        }
        "applyVariableDefinitions" => {
            let tree = match op_tree(&parsed.op) {
                Ok(tree) => tree,
                Err(error) => return Ok(encode(&error_json(&error))),
            };
            if field(&parsed.op, "tree").is_some_and(|value| !valid_variable_definitions(value)) {
                return Ok(encode(&error_json("invalid script")));
            }
            match apply_variable_definitions(&mut graph, &tree) {
                Ok(()) => null_ok(&graph),
                Err(error) => error_json(clean_error(&error)),
            }
        }
        "bindProperties" => {
            // The driver validates the script (its handles included) before any node lookup.
            let node_type = string_of(field(&parsed.op, "nodeType")).unwrap_or_default();
            let props_json = match field(&parsed.op, "props") {
                Some(value) if valid_property_handles(value) => value,
                _ => return Ok(encode(&error_json("invalid script"))),
            };
            let parent = match op_node(&graph, &ids, &parsed.op, "parent") {
                Ok(id) => id,
                Err(error) => return Ok(encode(&error_json(&error))),
            };
            let props = match js_value::from_json(props_json).ok() {
                Some(JsValue::Object(object)) => JsValue::Object(object),
                _ => return Ok(encode(&error_json("invalid script"))),
            };
            let lookup = |graph: &Graph, name: &JsString| lookup_by_name(graph, name);
            match bind_properties(
                &mut graph,
                &props,
                &node_type,
                &parent,
                &lookup,
                &mut property_ids,
            ) {
                Ok(bound) => {
                    let mut references = Vec::new();
                    for reference in &bound.references {
                        references.push(reference_json(reference));
                    }
                    let value = Json::Obj(vec![
                        ("props".encode_utf16().collect(), js_canonical(&bound.props)),
                        ("references".encode_utf16().collect(), Json::Arr(references)),
                    ]);
                    ok_canonical(&graph, &value)
                }
                Err(error) => error_json(clean_error(&error)),
            }
        }
        "inferComponentSetProperties" => {
            let id = match op_node(&graph, &ids, &parsed.op, "id") {
                Ok(id) => id,
                Err(error) => return Ok(encode(&error_json(&error))),
            };
            match infer_component_set_properties(&mut graph, &id, &mut property_ids) {
                Ok(()) => null_ok(&graph),
                Err(error) => error_json(clean_error(&error)),
            }
        }
        "elementOverrides" => {
            let tree = match op_tree(&parsed.op) {
                Ok(tree) => tree,
                Err(error) => return Ok(encode(&error_json(&error))),
            };
            let parent = match op_node(&graph, &ids, &parsed.op, "parent") {
                Ok(id) => id,
                Err(error) => return Ok(encode(&error_json(&error))),
            };
            let node_type = string_of(field(&parsed.op, "nodeType")).unwrap_or_default();
            let lookup = |graph: &Graph, name: &JsString| lookup_by_name(graph, name);
            let mut fresh = |_: &mut Graph| Ok(());
            match element_overrides(
                &mut graph,
                &node_type,
                &tree,
                &parent,
                &lookup,
                &mut property_ids,
                &mut fresh,
            ) {
                Ok((overrides, bindings)) => {
                    let mut binding_entries = Vec::new();
                    for (field, variable) in &bindings {
                        binding_entries.push((
                            field.encode_utf16().collect(),
                            Json::Str(variable.encode_utf16().collect()),
                        ));
                    }
                    let value = Json::Obj(vec![
                        (
                            "bindings".encode_utf16().collect(),
                            Json::Obj(binding_entries),
                        ),
                        (
                            "overrides".encode_utf16().collect(),
                            js_canonical(&JsValue::Object(overrides)),
                        ),
                    ]);
                    ok_canonical(&graph, &value)
                }
                Err(error) => error_json(clean_error(&error)),
            }
        }
        "renderStickyNode" | "renderShapeNode" | "renderConnectorNode" => {
            let tree = match op_tree(&parsed.op) {
                Ok(tree) => tree,
                Err(error) => return Ok(encode(&error_json(&error))),
            };
            let parent = match op_node(&graph, &ids, &parsed.op, "parent") {
                Ok(id) => id,
                Err(error) => return Ok(encode(&error_json(&error))),
            };
            let layer = layer_of(&parsed.op);
            let result = match parsed.op_name.as_str() {
                "renderStickyNode" => render_sticky_node(&mut graph, &tree, &parent, &layer),
                "renderShapeNode" => render_shape_node(&mut graph, &tree, &parent, &layer),
                _ => render_connector_node(&mut graph, &tree, &parent, &layer),
            };
            match result {
                Ok(id) => ok_json(&graph, Json::Str(id.0)),
                Err(error) => error_json(clean_error(&error)),
            }
        }
        "jsxNodeFields" => {
            let Some(node_type) = string_of(field(&parsed.op, "nodeType")) else {
                return Ok(encode(&error_json("invalid script")));
            };
            // The driver refuses a type the list does not hold before it reads the parent.
            if !NODE_TYPES.contains(&node_type.as_str()) {
                return Ok(encode(&error_json("invalid script")));
            }
            let parent = if json_truthy(field(&parsed.op, "parent")) {
                match op_node(&graph, &ids, &parsed.op, "parent") {
                    Ok(id) => id,
                    Err(error) => return Ok(encode(&error_json(&error))),
                }
            } else {
                match graph.get_pages(true).first().cloned() {
                    Some(page) => page,
                    None => return Ok(encode(&error_json("no page in the graph"))),
                }
            };
            let empty = Vec::new();
            let attributes = match field(&parsed.op, "attributes") {
                None | Some(Json::Null) => &empty,
                Some(Json::Arr(attributes)) => attributes,
                Some(_) => {
                    return Ok(encode(&error_json("attributes.map is not a function")));
                }
            };
            let mut sources = Vec::new();
            for attribute in attributes {
                if matches!(attribute, Json::Null) {
                    return Ok(encode(&error_json(
                        "Cannot read properties of null (reading 'source')",
                    )));
                }
                // `.source` of a primitive is undefined, which `join` writes as empty.
                sources.push(
                    attribute
                        .get("source")
                        .and_then(|value| string_of(Some(value)))
                        .unwrap_or_default(),
                );
            }
            let source = format!("<Frame {} />", sources.join(" "));
            let tree_json = match render_source(&source) {
                Ok(tree) => tree,
                Err(error) => return Ok(encode(&error_json(clean_error(&error)))),
            };
            let Some(tree) = tree_from_json(&tree_json) else {
                return Ok(encode(&error_json("invalid script")));
            };
            let lookup = |graph: &Graph, name: &JsString| lookup_by_name(graph, name);
            let mut fresh = |_: &mut Graph| Ok(());
            let (overrides, bindings) = match element_overrides(
                &mut graph,
                &node_type,
                &tree,
                &parent,
                &lookup,
                &mut property_ids,
                &mut fresh,
            ) {
                Ok(value) => value,
                Err(error) => return Ok(encode(&error_json(clean_error(&error)))),
            };
            let default =
                match create_default_node(JsString::from(""), &node_type, &NodePatch(Vec::new())) {
                    Ok(node) => node,
                    Err(_) => return Ok(encode(&error_json("invalid script"))),
                };
            let encoded = encode_node(&default);
            let mut fields = js_value::JsObject::new();
            if let Some(Json::Obj(entries)) =
                &js_json::parse(&encoded.encode_utf16().collect::<Vec<_>>())
            {
                for (key, value) in entries.iter() {
                    let key_text = String::from_utf16_lossy(key);
                    if matches!(key_text.as_str(), "id" | "parentId" | "childIds") {
                        continue;
                    }
                    if let Ok(value) = js_value::from_json(value) {
                        fields.insert(key_text.as_str(), value);
                    }
                }
            }
            for (key, value) in overrides.iter() {
                fields.insert(key, value.clone());
            }
            let mut binding_pairs = js_value::JsObject::new();
            for (key, value) in bindings {
                binding_pairs.insert(
                    key.as_str(),
                    js_value::JsValue::String(value.encode_utf16().collect()),
                );
            }
            let value = Json::Obj(vec![
                (
                    "fields".encode_utf16().collect(),
                    js_canonical(&js_value::JsValue::Object(fields)),
                ),
                (
                    "bindings".encode_utf16().collect(),
                    js_canonical(&js_value::JsValue::Object(binding_pairs)),
                ),
            ]);
            ok_canonical(&graph, &value)
        }
        "renderRoots" => {
            // This driver's TS services have no layout host, so `renderRoots` always throws
            // before rendering; the layout path is covered by the shared renderer's own tests.
            let tree = match op_tree(&parsed.op) {
                Ok(tree) => tree,
                Err(error) => return Ok(encode(&error_json(&error))),
            };
            let roots: Vec<&TreeNode> = if tree.kind.is_empty() {
                tree.children
                    .iter()
                    .filter_map(|child| match child {
                        design_jsx::renderer::TreeChild::Node(node) => Some(node.as_ref()),
                        design_jsx::renderer::TreeChild::Text(_) => None,
                    })
                    .collect()
            } else {
                vec![&tree]
            };
            if roots.is_empty() {
                return Ok(encode(&error_json(
                    "JSX must return a Figma element (Frame, Text, etc)",
                )));
            }
            if let Some(root) = roots.iter().find(|root| !known_tree_type(&root.kind)) {
                return Ok(encode(&error_json(&format!(
                    "Unknown element: <{}>",
                    root.kind
                ))));
            }
            error_json("layout needs the renderer host")
        }
        "renderTree" => {
            let tree = match op_tree(&parsed.op) {
                Ok(tree) => tree,
                Err(error) => return Ok(encode(&error_json(&error))),
            };
            let options = RenderOptions {
                defer_layout: true,
                property_seed: parsed.seed.or(Some(20_261_212)),
                ..RenderOptions::default()
            };
            match render_tree(&NoLayout, &mut graph, &tree, &options) {
                Ok(result) => rendered_tree_json(&graph, &result),
                Err(error) => error_json(clean_error(&error)),
            }
        }
        "designRenderer" => {
            let tree = match op_tree(&parsed.op) {
                Ok(tree) => tree,
                Err(error) => return Ok(encode(&error_json(&error))),
            };
            let options = RenderOptions {
                defer_layout: true,
                property_seed: parsed.seed.or(Some(20_261_212)),
                ..RenderOptions::default()
            };
            let renderer = DesignJSXRenderer::new(&NoLayout);
            match renderer.render_tree(&mut graph, &tree, &options) {
                Ok(result) => rendered_tree_json(&graph, &result),
                Err(error) => error_json(clean_error(&error)),
            }
        }
        "emitPadding" => {
            // `op.padding ?? [0, 0, 0, 0]`, destructured: each edge as the JS value it is.
            let fallback = vec![Json::Num(0.0); 4];
            let items = match field(&parsed.op, "padding") {
                None | Some(Json::Null) => &fallback,
                Some(Json::Arr(items)) if items.len() >= 4 => items,
                Some(_) => return Ok(encode(&error_json("invalid script"))),
            };
            let edges: Vec<js_value::JsValue> = items[..4]
                .iter()
                .map(|item| js_value::from_json(item).unwrap_or(js_value::JsValue::Undefined))
                .collect();
            let equal =
                |a: &js_value::JsValue, b: &js_value::JsValue| js_value::ops::strict_equals(a, b);
            let label = |prefix: &str, value: &js_value::JsValue| -> Json {
                let mut text: Vec<u16> = prefix.encode_utf16().collect();
                text.extend(js_value::ops::to_js_string(value).unwrap_or_default());
                Json::Str(text)
            };
            let [pt, pr, pb, pl] = [&edges[0], &edges[1], &edges[2], &edges[3]];
            let emitted = if equal(pt, pr) && equal(pr, pb) && equal(pb, pl) {
                vec![label("u", pt)]
            } else if equal(pt, pb) && equal(pl, pr) {
                vec![label("y", pt), label("x", pl)]
            } else {
                vec![
                    label("pt", pt),
                    label("pr", pr),
                    label("pb", pb),
                    label("pl", pl),
                ]
            };
            ok_json(&graph, Json::Arr(emitted))
        }
        "cooperativeRender" => {
            let mut render = CooperativeRender::new(0.0);
            let mut due = Vec::new();
            if let Some(Json::Arr(steps)) = field(&parsed.op, "steps") {
                for step in steps {
                    let Json::Arr(pair) = step else {
                        return Ok(encode(&error_json("invalid script")));
                    };
                    let Some(Json::Num(now)) = pair.first() else {
                        return Ok(encode(&error_json("invalid script")));
                    };
                    let hidden = json_truthy(pair.get(1));
                    let due_now = render.yield_if_due(*now, hidden);
                    if due_now {
                        render.resumed(*now);
                    }
                    due.push(Json::Bool(due_now));
                }
            }
            ok_json(&graph, Json::Arr(due))
        }
        "helperWarnings" => {
            let Some(name) = string_of(field(&parsed.op, "helper")) else {
                return Ok(encode(&error_json("invalid script")));
            };
            let Some(spec) = helper(&name) else {
                return Ok(encode(&error_json("invalid script")));
            };
            // `Object.keys` of the options object spells each key with `String()`.
            let empty = Json::Arr(Vec::new());
            let Some(Json::Arr(items)) = field(&parsed.op, "keys").or(Some(&empty)) else {
                return Ok(encode(&error_json("invalid script")));
            };
            let keys: Vec<String> = items
                .iter()
                .map(|item| {
                    js_value::from_json(item)
                        .ok()
                        .and_then(|value| js_value::ops::to_js_string(&value).ok())
                        .map(|units| String::from_utf16_lossy(&units))
                        .unwrap_or_default()
                })
                .collect();
            let passed: Vec<&str> = keys.iter().map(String::as_str).collect();
            let warnings: Vec<Json> = unsupported_option_warnings(spec, &passed)
                .iter()
                .map(|warning| text(warning))
                .collect();
            ok_json(&graph, Json::Arr(warnings))
        }
        "parseJSXAttributes" => {
            // The parse runs the pinned real Lezer parser in the QuickJS sandbox (as
            // `transform.ts` runs sucrase/acorn); see `design_jsx::attributes`.
            let value = field(&parsed.op, "source")
                .and_then(|value| js_value::from_json(value).ok())
                .unwrap_or(js_value::JsValue::Undefined);
            let spelled = js_value::ops::to_js_string(&value).unwrap_or_default();
            match design_jsx::attributes::parse_jsx_attributes(&spelled) {
                Ok(attributes) => {
                    let items = attributes
                        .into_iter()
                        .map(|attribute| {
                            Json::Obj(vec![
                                ("name".encode_utf16().collect(), Json::Str(attribute.name)),
                                (
                                    "source".encode_utf16().collect(),
                                    Json::Str(attribute.source),
                                ),
                            ])
                        })
                        .collect();
                    ok_json(&graph, Json::Arr(items))
                }
                Err(message) => error_json(&message),
            }
        }
        "isVariableInput" => {
            // The driver revives a `$var` marker into a design-variable handle, which the wire
            // carries as an object whose name is a string. A `$mode` handle is not a variable
            // input (`isVariable` checks the variable symbol only).
            let value = field(&parsed.op, "value")
                .and_then(|value| js_value::from_json(value).ok())
                .unwrap_or(js_value::JsValue::Undefined);
            let handle = match &value {
                js_value::JsValue::Object(object) => ["$var"].iter().any(|key| {
                    object
                        .get(*key)
                        .is_some_and(|name| matches!(name, js_value::JsValue::String(_)))
                }),
                _ => false,
            };
            let input = if handle {
                design_jsx::variable_input::VariableInput::Handle
            } else {
                design_jsx::variable_input::VariableInput::Literal(&value)
            };
            ok_json(
                &graph,
                Json::Bool(design_jsx::variable_input::is_variable_input(input)),
            )
        }
        _ => error_json("invalid script"),
    };
    Ok(encode(&reply))
}
