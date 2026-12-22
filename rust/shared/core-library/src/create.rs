//! `createLibraryRevision`: the snapshot graph a publish stores, and its manifest.

use std::collections::{HashMap, HashSet};

use js_value::{JsValue, ops};
use scene_graph::scene::Graph;
use scene_graph::scene::extra::content_plugin_data;
use scene_graph::scene::fields::PatchExt;
use scene_graph::scene::transfer::clone_node_props_for_transfer;
use scene_graph::types::{
    Field, JsString, NodeField, NodeType, SceneNode, Slot, decode_node_patch, encode_node,
    encode_node_patch,
};
use serde_json::{Map, Value, json};

use crate::copied_references::remap_copied_references;
use crate::hash::content_hash;
use crate::revision::deserialize_revision;

use crate::stored::own;

type R<T> = Result<T, String>;

/// `String(value)`, for the input values TS interpolates into a message or regex-tests.
fn js_display(value: &JsValue) -> String {
    match value {
        JsValue::Undefined => "undefined".to_owned(),
        JsValue::Null => "null".to_owned(),
        JsValue::Bool(flag) => flag.to_string(),
        JsValue::Number(number) => js_json::number_to_string(*number),
        JsValue::String(units) => String::from_utf16_lossy(units),
        JsValue::BigInt(text) => text.clone(),
        JsValue::Array(items) => items
            .iter()
            .map(|item| match item {
                JsValue::Undefined | JsValue::Null => String::new(),
                other => js_display(other),
            })
            .collect::<Vec<_>>()
            .join(","),
        JsValue::Bytes(bytes) | JsValue::Buffer(bytes) => bytes
            .iter()
            .map(|byte| byte.to_string())
            .collect::<Vec<_>>()
            .join(","),
        JsValue::Object(_) => "[object Object]".to_owned(),
        JsValue::Map(_) => "[object Map]".to_owned(),
        JsValue::Set(_) => "[object Set]".to_owned(),
        _ => "undefined".to_owned(),
    }
}

fn marker_value(value: &JsValue) -> R<Value> {
    serde_json::from_str(&js_value::to_marker_json(value)).map_err(|error| error.to_string())
}

/// `value.trim()` as the TS input fields call it.
fn trim_input(value: Option<JsValue>, what: &str) -> R<String> {
    match value {
        Some(JsValue::String(units)) => Ok(String::from_utf16_lossy(&units).trim().to_owned()),
        Some(JsValue::Undefined) | None => {
            Err("TypeError: Cannot read properties of undefined (reading 'trim')".to_owned())
        }
        Some(JsValue::Null) => {
            Err("TypeError: Cannot read properties of null (reading 'trim')".to_owned())
        }
        Some(_) => Err(format!("TypeError: {what}.trim is not a function")),
    }
}

fn node_id(node: &SceneNode) -> JsString {
    node.id
        .value()
        .cloned()
        .unwrap_or_else(|| JsString::from(""))
}

fn node_type(node: &SceneNode) -> Option<&'static str> {
    match node.type_.value() {
        Some(NodeType::Component) => Some("COMPONENT"),
        Some(NodeType::ComponentSet) => Some("COMPONENT_SET"),
        _ => None,
    }
}

/// The node type every closure node is created as; `createNode` keeps the source's type.
fn kind_name(node: &SceneNode) -> &'static str {
    node.type_.value().map_or("FRAME", |kind| kind.as_str())
}

/// `isValidLibraryId` (`identity.ts`).
pub fn is_valid_library_id(value: &str) -> bool {
    let mut chars = value.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    let rest: Vec<char> = chars.collect();
    first.is_ascii_alphanumeric()
        && rest.len() <= 127
        && rest
            .iter()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | ':' | '-'))
}

fn assert_library_id(value: &str) -> R<()> {
    if !is_valid_library_id(value) {
        return Err(format!("Invalid library ID: {value}"));
    }
    Ok(())
}

fn closure_of(graph: &Graph, root_ids: &[JsString]) -> indexmap::IndexSet<JsString> {
    // TS's `Set` keeps insertion order, and the snapshot graph names its nodes in that order.
    let mut ids = indexmap::IndexSet::new();
    let mut pending: Vec<JsString> = root_ids.to_vec();
    while let Some(id) = pending.pop() {
        if !ids.insert(id.clone()) {
            continue;
        }
        let Some(node) = graph.node(&id) else {
            ids.shift_remove(&id);
            continue;
        };
        for child in node.child_ids.value().map(Vec::as_slice).unwrap_or(&[]) {
            pending.push(child.clone());
        }
        if let Some(component) = node.component_id.value().and_then(|id| id.as_ref()) {
            pending.push(component.clone());
        }
    }
    ids
}

fn add_snapshot_node(
    source: &Graph,
    target: &mut Graph,
    source_values: &HashMap<String, Value>,
    source_id: &JsString,
    parent: &JsString,
    mapped: &mut indexmap::IndexMap<JsString, JsString>,
) -> R<()> {
    if mapped.contains_key(source_id) {
        return Ok(());
    }
    let Some(node) = source.node(source_id) else {
        return Ok(());
    };
    let raw_value = source_values.get(&String::from_utf16_lossy(&source_id.0));
    if let Some(value) = raw_value {
        check_clone_fields(value)?;
        match field_state(value, "type") {
            FieldState::Missing | FieldState::Undefined => {
                return Err(
                    "TypeError: Cannot read properties of undefined (reading 'charAt')".to_owned(),
                );
            }
            FieldState::Null => {
                return Err(
                    "TypeError: Cannot read properties of null (reading 'charAt')".to_owned(),
                );
            }
            FieldState::Value if !matches!(value.get("type"), Some(Value::String(_))) => {
                return Err("TypeError: type.charAt is not a function".to_owned());
            }
            FieldState::Value => {}
        }
    }
    let mut patch = clone_node_props_for_transfer(node)?;
    // `cloneNodeProps`'s `copyOpt(undefined)` leaves a missing list undefined on the copy; the
    // typed node's default list would otherwise hide it from `strokeLineChanges` (`strokes.length`)
    // and the text-link remap (`runs.map`).
    if raw_value.is_some_and(|value| {
        matches!(
            field_state(value, "strokes"),
            FieldState::Missing | FieldState::Undefined
        )
    }) {
        return Err("TypeError: Cannot read properties of undefined (reading 'length')".to_owned());
    }
    if raw_value.is_some_and(|value| {
        matches!(
            field_state(value, "styleRuns"),
            FieldState::Missing | FieldState::Undefined
        )
    }) {
        patch.put(NodeField::Styleruns(Slot::Undefined));
    }
    let created = target.create_node(kind_name(node), parent, &patch)?;
    if let Some(made) = target.node_mut(&created) {
        made.plugin_data = Field::Value(content_plugin_data(
            node.plugin_data.value().map(Vec::as_slice).unwrap_or(&[]),
        ));
    }
    crate::revision::copy_raw_node(source, source_id, target, &created);
    mapped.insert(source_id.clone(), created.clone());
    for child in node.child_ids.value().map(Vec::as_slice).unwrap_or(&[]) {
        add_snapshot_node(source, target, source_values, child, &created, mapped)?;
    }
    Ok(())
}

#[derive(Clone, Copy, PartialEq)]
enum FieldState {
    Missing,
    Undefined,
    Null,
    Value,
}

fn field_state(value: &Value, key: &str) -> FieldState {
    match value.get(key) {
        None => FieldState::Missing,
        Some(value) if is_undefined_marker(value) => FieldState::Undefined,
        Some(Value::Null) => FieldState::Null,
        Some(_) => FieldState::Value,
    }
}

/// A JS value the marker codec makes iterable: an array, a string, a Map, a Set or bytes.
fn js_iterable(value: &Value) -> bool {
    match value {
        Value::Array(_) | Value::String(_) => true,
        Value::Object(entries) => {
            entries.len() == 1
                && matches!(
                    entries.keys().next().map(String::as_str),
                    Some("$map" | "$set" | "$bytes" | "$buffer")
                )
        }
        _ => false,
    }
}

fn map_pairs(value: &Value) -> &[Value] {
    match value {
        Value::Array(items) => items,
        Value::Object(entries) if entries.contains_key("$map") => entries
            .get("$map")
            .and_then(Value::as_array)
            .map_or(&[], Vec::as_slice),
        _ => &[],
    }
}

/// `copySpread`: a present value that is neither `null`/`undefined` nor an array fails at `arr?.map`.
fn spread_fails(value: &Value, key: &str) -> bool {
    match field_state(value, key) {
        FieldState::Value => !matches!(value.get(key), Some(Value::Array(_))),
        _ => false,
    }
}

/// `cloneInstanceOverrideState(state)`: the spreads V8 runs over `self` and each descendant.
fn check_instance_overrides(state: &Value) -> R<()> {
    let Some(entries) = state.as_object() else {
        return Err("TypeError: state.self is not iterable".into());
    };
    if !entries.get("self").is_some_and(js_iterable) {
        return Err("TypeError: state.self is not iterable".into());
    }
    let Some(descendants) = entries.get("descendants") else {
        return Err("TypeError: state.descendants is not iterable".into());
    };
    if !js_iterable(descendants) {
        return Err("TypeError: state.descendants is not iterable".into());
    }
    for pair in map_pairs(descendants) {
        let Value::Array(pair) = pair else {
            return Err("TypeError: fields is not iterable".into());
        };
        let Some((_, fields)) = pair.split_first() else {
            return Err("TypeError: fields is not iterable".into());
        };
        let fields = fields.first().unwrap_or(&Value::Null);
        if !js_iterable(fields) {
            return Err("TypeError: fields is not iterable".into());
        }
    }
    Ok(())
}

/// The TypeError `cloneNodeProps` (then `contentPluginData`) throws for a source node whose field
/// cannot be copied, in the order the TS evaluates them.
fn check_clone_fields(value: &Value) -> R<()> {
    let read = |key: &str, action: &str| -> R<()> {
        let what = match field_state(value, key) {
            FieldState::Missing | FieldState::Undefined => "undefined",
            FieldState::Null => "null",
            FieldState::Value => return Ok(()),
        };
        Err(format!(
            "TypeError: Cannot read properties of {what} (reading '{action}')"
        ))
    };
    read("instanceOverrides", "self")?;
    if let Some(state) = value.get("instanceOverrides") {
        check_instance_overrides(state)?;
    }
    // `copyOpt`: a null list reads `.length`; a string reaches the copy helper's `.map`.
    for (key, map_of) in [
        ("fills", "fills"),
        ("strokes", "strokes"),
        ("effects", "effects"),
        ("layoutGrids", "grids"),
        ("guides", "guides"),
        ("styleRuns", "runs"),
        ("dashPattern", ""),
        ("fontVariations", "a"),
        ("fontFeatures", "a"),
        ("textParagraphs", "a"),
        ("textDecorationFills", "fills"),
        ("fillGeometry", "paths"),
        ("strokeGeometry", "paths"),
    ] {
        match field_state(value, key) {
            FieldState::Null => {
                return Err(
                    "TypeError: Cannot read properties of null (reading 'length')".to_owned(),
                );
            }
            FieldState::Value
                if !map_of.is_empty() && matches!(value.get(key), Some(Value::String(_))) =>
            {
                return Err(format!("TypeError: {map_of}.map is not a function"));
            }
            _ => {}
        }
    }
    // `copySpread`: null and undefined copy to `[]`; any other non-array reaches `arr?.map`.
    for key in [
        "gridTemplateColumns",
        "gridTemplateRows",
        "componentPropertyReferences",
        "symbolLinks",
        "variantPropSpecs",
        "pluginRelaunchData",
        "exportSettings",
    ] {
        if spread_fails(value, key) {
            return Err("TypeError: arr?.map is not a function".to_owned());
        }
    }
    if field_state(value, "componentPropertyDefinitions") == FieldState::Value
        && !matches!(
            value.get("componentPropertyDefinitions"),
            Some(Value::Array(_))
        )
    {
        return Err("TypeError: defs?.map is not a function".to_owned());
    }
    read("annotations", "map")?;
    read("measurements", "map")?;
    if spread_fails(value, "pluginData") {
        return Err("TypeError: arr?.map is not a function".to_owned());
    }
    read("prototypeReactions", "map")?;
    read("pluginData", "filter")?;
    // `createDefaultNode` normalizes the copied effects; an absent or undefined list throws.
    if matches!(
        field_state(value, "effects"),
        FieldState::Missing | FieldState::Undefined
    ) {
        return Err(
            "TypeError: Cannot read properties of undefined (reading 'entries')".to_owned(),
        );
    }
    Ok(())
}

/// `createLibraryRevision(input)`: the revision's manifest and its snapshot graph, with the
/// current clock for an absent `publishedAt`.
pub fn create_revision(input: &JsValue) -> R<(JsValue, Graph)> {
    create_revision_with_now(input, &crate::util::now_iso())
}

/// `createLibraryRevision(input)` with `now` as the clock when `publishedAt` is absent.
pub fn create_revision_with_now(input: &JsValue, now: &str) -> R<(JsValue, Graph)> {
    create_revision_inner(input, 1, now).map(|(manifest, graph, _)| (manifest, graph))
}

/// `createRevision` after `start - 1` ids were already handed out: the app's seed builds its
/// source graph with the same counter the snapshot continues.
pub fn create_revision_after(input: &JsValue, start: u64) -> R<(JsValue, Graph)> {
    create_revision_inner(input, start, &crate::util::now_iso())
        .map(|(manifest, graph, _)| (manifest, graph))
}

/// The canonical node of every asset root, for comparing hashes field by field.
pub fn create_canonicals(input: &JsValue) -> R<JsValue> {
    let (_, _, canonicals) = create_revision_inner(input, 1, &crate::util::now_iso())?;
    let mut out = Vec::new();
    for canonical in canonicals {
        out.push(
            js_value::from_marker_json(&canonical.to_string())
                .map_err(|error| error.to_string())?,
        );
    }
    Ok(JsValue::Array(out))
}

fn create_revision_inner(
    input: &JsValue,
    start: u64,
    now: &str,
) -> R<(JsValue, Graph, Vec<Value>)> {
    let library_id = own(input, "libraryId").unwrap_or(JsValue::Undefined);
    assert_library_id(&js_display(&library_id))?;
    let graph_value = own(input, "graph").unwrap_or(JsValue::Undefined);
    let mut revision = js_value::JsObject::new();
    revision.insert("graph", graph_value.clone());
    revision.insert("manifest", JsValue::Undefined);
    let source = deserialize_revision(&JsValue::Object(revision))?;
    let asset_ids: Option<Vec<String>> = match own(input, "assetNodeIds") {
        Some(JsValue::Array(items)) => Some(
            items
                .iter()
                .filter_map(|item| match item {
                    JsValue::String(units) => Some(String::from_utf16_lossy(units)),
                    _ => None,
                })
                .collect(),
        ),
        _ => None,
    };
    let mut roots: Vec<JsString> = Vec::new();
    // TS maps `assetNodeIds` in the order given (duplicates included) and only falls back to
    // every node when the list is absent.
    let candidates: Vec<JsString> = match &asset_ids {
        Some(ids) => ids.iter().map(|id| JsString::from(id.as_str())).collect(),
        // TS reads each node's `id` property (`node.id`) and looks it up with `getNode`, so a
        // node whose object id differs from its map key is not found.
        None => {
            let keys: Vec<JsString> = source.nodes().map(node_id).collect();
            keys.into_iter()
                .map(|key| crate::revision::node_id(&source, &key).unwrap_or(key))
                .collect()
        }
    };
    for id in candidates {
        let Some(node) = source.node(&id) else {
            continue;
        };
        if node_type(node).is_none() {
            continue;
        }
        // TS's `node.parentId &&`: an empty id is no parent at all.
        let parent_id = node
            .parent_id
            .value()
            .and_then(|id| id.clone())
            .filter(|id| !id.0.is_empty());
        let parent = parent_id.as_ref().and_then(|id| source.node(id));
        if parent_id.is_none()
            || parent.is_some_and(|parent| parent.type_.value() == Some(&NodeType::ComponentSet))
        {
            continue;
        }
        roots.push(node_id(node));
    }
    let closure = closure_of(&source, &roots);
    let source_values = source_values(&graph_value)?;
    for id in &closure {
        let value = source_values.get(&String::from_utf16_lossy(&id.0));
        let Some(value) = value else { continue };
        match value.get("childIds") {
            Some(Value::Array(_)) => {}
            Some(Value::Null) => {
                return Err(
                    "TypeError: node.childIds is not iterable (cannot read property null)"
                        .to_owned(),
                );
            }
            Some(Value::Object(marker)) if marker.get("$undefined") == Some(&json!(true)) => {
                return Err(
                    "TypeError: node.childIds is not iterable (cannot read property undefined)"
                        .to_owned(),
                );
            }
            Some(Value::String(_)) => {}
            Some(other) if js_iterable(other) => {}
            Some(_) => {
                return Err(
                    "TypeError: Spread syntax requires ...iterable[Symbol.iterator] to be a function"
                        .to_owned(),
                );
            }
            None => {
                return Err(
                    "TypeError: node.childIds is not iterable (cannot read property undefined)"
                        .to_owned(),
                );
            }
        }
        match value.get("pluginData") {
            Some(Value::Array(_)) => {}
            Some(Value::Null) => {
                return Err(
                    "TypeError: Cannot read properties of null (reading 'filter')".to_owned(),
                );
            }
            Some(Value::Object(marker)) if marker.get("$undefined") == Some(&json!(true)) => {
                return Err(
                    "TypeError: Cannot read properties of undefined (reading 'filter')".to_owned(),
                );
            }
            // `copySpread(src.pluginData)` runs first in `cloneNodeProps`, before
            // `contentPluginData`; only null/undefined reach the filter.
            Some(_) => {
                return Err("TypeError: arr?.map is not a function".to_owned());
            }
            None => {}
        }
    }
    let avoid: HashSet<JsString> = crate::util::graph_ids(&source).into_iter().collect();
    let ids = crate::util::fresh_ids("library-snapshot:", start, &avoid);
    let mut snapshot = Graph::new(ids)?;
    let page = snapshot
        .get_pages(false)
        .into_iter()
        .next()
        .unwrap_or_else(|| snapshot.root_id().clone());
    if let Some(made) = snapshot.node_mut(&page) {
        made.name = Field::Value(JsString::from("Library definitions"));
        made.internal_only = Field::Value(true);
    }
    let mut mapped: indexmap::IndexMap<JsString, JsString> = indexmap::IndexMap::new();
    // TS creates the closure's roots depth first in the order `collectNodeClosure` inserted them,
    // so the snapshot graph's ids follow that order.
    let closure_roots: Vec<JsString> = closure
        .iter()
        .filter(|id| {
            source.node(id).is_some_and(|node| {
                node.parent_id
                    .value()
                    .and_then(|parent| parent.clone())
                    .is_none_or(|parent| !closure.contains(&parent))
            })
        })
        .cloned()
        .collect();
    for id in &closure_roots {
        add_snapshot_node(
            &source,
            &mut snapshot,
            &source_values,
            id,
            &page,
            &mut mapped,
        )?;
    }
    for (from, to) in &mapped {
        if from == to {
            return Err("Snapshot IDs must be remapped".to_owned());
        }
    }
    remap_copied_references(&mut snapshot, &mapped, true)?;
    for id in &closure {
        if source_values
            .get(&String::from_utf16_lossy(&id.0))
            .is_some_and(|value| {
                matches!(
                    field_state(value, "fills"),
                    FieldState::Missing | FieldState::Undefined
                )
            })
        {
            return Err(
                "TypeError: Cannot read properties of undefined (reading 'flatMap')".to_owned(),
            );
        }
    }
    let mut images: HashSet<JsString> = HashSet::new();
    for id in &closure {
        if let Some(node) = source.node(id)
            && let Some(fills) = node.fills.value()
        {
            for paint in fills {
                if paint.type_ == scene_graph::types::FillType::Image
                    && let Some(hash) = paint.image_hash.value()
                {
                    images.insert(hash.clone());
                }
            }
        }
    }
    for hash in images {
        if let Some(bytes) = source.images.get(&hash) {
            snapshot.set_image(hash, bytes.clone());
        }
    }
    let values = snapshot_values(&snapshot, &mapped, &source_values);
    let root_ids: Vec<String> = roots
        .iter()
        .filter_map(|from| mapped.get(from))
        .map(|to| String::from_utf16_lossy(&to.0))
        .collect();
    let described = crate::snapshot::describe_snapshot_assets(&values, &root_ids)?;
    let canonicals: Vec<Value> = root_ids
        .iter()
        .filter_map(|id| values.get(id))
        .map(|node| crate::snapshot::canonical_library_node(&values, node, &mut Vec::new()))
        .collect::<Result<_, _>>()?;
    let mut assets = Vec::new();
    let mut hashed_assets = Vec::new();
    for (index, asset) in described.into_iter().enumerate() {
        let source_node_id = roots
            .get(index)
            .and_then(|root| mapped.get(root))
            .map(|id| String::from_utf16_lossy(&id.0))
            .unwrap_or_default();
        assets.push(json!({
            "key": asset.key,
            "type": asset.type_,
            "name": asset.name,
            "description": asset.description,
            "sourceNodeId": source_node_id,
            "contentHash": asset.content_hash,
        }));
        let mut entry = Map::new();
        entry.insert("key".to_owned(), json!(asset.key));
        entry.insert("type".to_owned(), json!(asset.type_));
        entry.insert("name".to_owned(), json!(asset.name));
        entry.insert("description".to_owned(), json!(asset.description));
        entry.insert("contentHash".to_owned(), json!(asset.content_hash));
        hashed_assets.push(Value::Object(entry));
    }
    // The manifest literal's own evaluation order: name, previousRevisionId, publishedAt, description.
    let name = trim_input(own(input, "name"), "input.name")?;
    let previous_revision_id = match own(input, "previousRevisionId") {
        Some(JsValue::Undefined) | Some(JsValue::Null) | None => Value::Null,
        Some(value) => marker_value(&value)?,
    };
    let published_at = match own(input, "publishedAt") {
        Some(JsValue::Undefined) | Some(JsValue::Null) | None => json!(now),
        Some(value) => marker_value(&value)?,
    };
    let description = match own(input, "description") {
        Some(JsValue::Undefined) | Some(JsValue::Null) | None => String::new(),
        value => trim_input(value, "input.description")?,
    };
    let hash_input = json!({
        "schemaVersion": 1,
        "libraryId": marker_value(&library_id)?,
        "previousRevisionId": previous_revision_id,
        "assets": hashed_assets,
    });
    let revision_id = content_hash(
        &js_value::from_marker_json(&hash_input.to_string()).map_err(|error| error.to_string())?,
    );
    let manifest = json!({
        "schemaVersion": 1,
        "libraryId": marker_value(&library_id)?,
        "name": name,
        "revisionId": revision_id,
        "previousRevisionId": previous_revision_id,
        "publishedAt": published_at,
        "description": description,
        "assets": assets,
    });
    let manifest = js_value::from_marker_json(&manifest.to_string()).map_err(|e| e.to_string())?;
    Ok((manifest, snapshot, canonicals))
}

fn source_values(graph: &JsValue) -> R<HashMap<String, Value>> {
    let mut values = HashMap::new();
    if let Some(JsValue::Array(pairs)) = own(graph, "nodes") {
        for pair in pairs {
            if let JsValue::Array(pair) = pair
                && let [JsValue::String(id), node] = pair.as_slice()
            {
                let value =
                    serde_json::from_str(&js_value::to_marker_json(node)).unwrap_or(Value::Null);
                values.insert(String::from_utf16_lossy(id), value);
            }
        }
    }
    Ok(values)
}

/// Fields `cloneNodeProps` never copies from the source; the snapshot node writes its own.
const STRUCTURAL_KEYS: [&str; 5] = ["id", "parentId", "childIds", "componentId", "source"];

fn is_undefined_marker(value: &Value) -> bool {
    matches!(value, Value::Object(entries) if entries.len() == 1 && entries.get("$undefined") == Some(&json!(true)))
}

/// JavaScript object spread: an object copies, everything else spreads to nothing useful here.
fn spread(value: &Value) -> Value {
    match value {
        Value::Object(entries) => Value::Object(entries.clone()),
        _ => Value::Object(Map::new()),
    }
}

fn truthy(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(flag) => *flag,
        Value::Number(number) => number.as_f64().is_some_and(|number| number != 0.0),
        Value::String(text) => !text.is_empty(),
        Value::Array(_) | Value::Object(_) => true,
    }
}

/// `copyFill`: the paint spread and its color spread, so a paint without one keeps `{}`.
fn copy_paint(paint: &Value) -> Value {
    let Value::Object(entries) = paint else {
        return paint.clone();
    };
    let mut out = entries.clone();
    let color = match entries.get("color") {
        Some(Value::Object(color)) => Value::Object(color.clone()),
        _ => Value::Object(Map::new()),
    };
    out.insert("color".to_owned(), color);
    Value::Object(out)
}

fn copy_paints(value: &Value) -> Value {
    match value {
        Value::Array(items) => Value::Array(items.iter().map(copy_paint).collect()),
        _ => value.clone(),
    }
}

/// `copyStyleRun`: the run spread, with its style's paints and spreads copied.
fn copy_style_runs(value: &Value) -> Value {
    let Value::Array(items) = value else {
        return value.clone();
    };
    Value::Array(
        items
            .iter()
            .map(|run| {
                let Value::Object(entries) = run else {
                    return run.clone();
                };
                let mut copy = entries.clone();
                if let Some(Value::Object(style)) = entries.get("style") {
                    let mut next = style.clone();
                    if let Some(fills) = style.get("fills") {
                        next.insert("fills".to_owned(), copy_paints(fills));
                    }
                    if let Some(fills) = style.get("textDecorationFills") {
                        next.insert("textDecorationFills".to_owned(), copy_paints(fills));
                    }
                    for key in ["letterSpacing", "boundVariables", "variableBindingScales"] {
                        if let Some(value) = style.get(key) {
                            next.insert(key.to_owned(), spread(value));
                        }
                    }
                    if let Some(line_height) = style.get("lineHeight")
                        && truthy(line_height)
                    {
                        next.insert("lineHeight".to_owned(), line_height.clone());
                    }
                    copy.insert("style".to_owned(), Value::Object(next));
                }
                Value::Object(copy)
            })
            .collect(),
    )
}

/// `copyEffect`: normalizes the paint parts a copied effect always holds.
fn copy_effect(effect: &Value) -> Value {
    let Value::Object(entries) = effect else {
        return effect.clone();
    };
    let kind = entries.get("type").and_then(Value::as_str).unwrap_or("");
    let mut out = entries.clone();
    if kind == "SHADER" {
        return Value::Object(out);
    }
    if kind == "NOISE" {
        out.insert("color".to_owned(), spread(&Value::Null));
        if let Some(Value::Object(noise)) = entries.get("noise") {
            let mut copy = noise.clone();
            if let Some(size) = noise.get("noiseSize") {
                copy.insert("noiseSize".to_owned(), spread(size));
            }
            if let Some(secondary) = noise.get("secondaryColor")
                && truthy(secondary)
            {
                copy.insert("secondaryColor".to_owned(), spread(secondary));
            }
            out.insert("noise".to_owned(), Value::Object(copy));
        }
        return Value::Object(out);
    }
    if kind == "TEXTURE" {
        out.insert("color".to_owned(), spread(&Value::Null));
        if let Some(Value::Object(texture)) = entries.get("texture") {
            let mut copy = texture.clone();
            if let Some(size) = texture.get("noiseSize") {
                copy.insert("noiseSize".to_owned(), spread(size));
            }
            out.insert("texture".to_owned(), Value::Object(copy));
        }
        return Value::Object(out);
    }
    out.insert(
        "color".to_owned(),
        spread(entries.get("color").unwrap_or(&Value::Null)),
    );
    out.insert(
        "offset".to_owned(),
        spread(entries.get("offset").unwrap_or(&Value::Null)),
    );
    Value::Object(out)
}

/// `contentPluginData` over the source's plugin entries, through the typed decoder; `None` when
/// an entry itself is outside the typed shape (the base node already holds what decoded).
fn content_plugin_data_value(value: &Value) -> Option<Value> {
    let text = serde_json::to_string(&json!({"pluginData": value})).ok()?;
    let mut patch = decode_node_patch(&text).ok()?;
    for field in &mut patch.0 {
        if let NodeField::Plugindata(slot) = field {
            let entries = match slot {
                Slot::Value(entries) => entries.as_slice(),
                _ => &[],
            };
            *slot = Slot::Value(content_plugin_data(entries));
        }
    }
    let encoded = encode_node_patch(&patch);
    let parsed: Value = serde_json::from_str(&encoded).ok()?;
    parsed.get("pluginData").cloned()
}

/// A source field as `createLibraryRevision`'s snapshot node holds it: `cloneNodeProps` copies,
/// `createNode` fills the missing defaults, and the canonical node sees the source's values for
/// every field the typed decoder would otherwise drop. `None` means the field is `undefined`.
fn snapshot_field(key: &str, value: &Value, has_component: bool) -> Option<Value> {
    if is_undefined_marker(value) {
        return None;
    }
    Some(match key {
        "fills" | "strokes" | "textDecorationFills" => copy_paints(value),
        "styleRuns" => copy_style_runs(value),
        "effects" => match value {
            Value::Array(items) => Value::Array(items.iter().map(copy_effect).collect()),
            _ => value.clone(),
        },
        "letterSpacing" => spread(value),
        "derivedLayout" | "arcData" | "vectorNetwork" | "textPicture" | "derivedTextGlyphs"
        | "textPathData" => {
            if truthy(value) {
                value.clone()
            } else {
                Value::Null
            }
        }
        "status" => {
            if has_component {
                Value::Null
            } else {
                value.clone()
            }
        }
        "pluginData" => content_plugin_data_value(value).unwrap_or_else(|| value.clone()),
        _ => value.clone(),
    })
}

/// The serialized node objects of the snapshot graph: the typed node (its defaults and
/// `createNode` changes), with the source serialized object's fields laid over it the way
/// `cloneNodeProps` and `createNode` leave them.
fn snapshot_values(
    graph: &Graph,
    mapped: &indexmap::IndexMap<JsString, JsString>,
    source: &HashMap<String, Value>,
) -> HashMap<String, Value> {
    let by_snapshot: HashMap<JsString, &JsString> =
        mapped.iter().map(|(from, to)| (to.clone(), from)).collect();
    let mut values = HashMap::new();
    for node in graph.nodes() {
        let id = String::from_utf16_lossy(&node_id(node).0);
        let text = encode_node(node);
        let mut value: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
        if let Some(from) = by_snapshot.get(&node_id(node)) {
            let from_id = String::from_utf16_lossy(&from.0);
            if let Some(original) = source.get(&from_id).and_then(Value::as_object) {
                let has_component =
                    matches!(node.component_id.value(), Some(Some(id)) if !id.0.is_empty());
                if let Value::Object(entries) = &mut value {
                    for (key, field) in original {
                        if STRUCTURAL_KEYS.contains(&key.as_str()) {
                            continue;
                        }
                        match snapshot_field(key, field, has_component) {
                            Some(next) => {
                                entries.insert(key.clone(), next);
                            }
                            None => {
                                entries.remove(key);
                            }
                        }
                    }
                    // Fields cloneNodeProps sets even when the source object has none.
                    for key in [
                        "fills",
                        "strokes",
                        "effects",
                        "layoutGrids",
                        "guides",
                        "styleRuns",
                        "dashPattern",
                        "fontVariations",
                        "fontFeatures",
                        "textParagraphs",
                        "textDecorationFills",
                        "fillGeometry",
                        "strokeGeometry",
                    ] {
                        if !original.contains_key(key) {
                            entries.remove(key);
                        }
                    }
                    for key in [
                        "gridTemplateColumns",
                        "gridTemplateRows",
                        "componentPropertyDefinitions",
                        "componentPropertyReferences",
                        "symbolLinks",
                        "variantPropSpecs",
                        "pluginRelaunchData",
                        "exportSettings",
                    ] {
                        if !original.contains_key(key) {
                            entries.insert(key.to_owned(), Value::Array(Vec::new()));
                        }
                    }
                    for key in [
                        "boundVariables",
                        "variableBindingScales",
                        "variableAssignmentScales",
                        "variableModes",
                        "componentPropertyValues",
                        "componentPropertyAssignments",
                    ] {
                        if !original.contains_key(key) {
                            entries.insert(key.to_owned(), Value::Object(Map::new()));
                        }
                    }
                    if !original.contains_key("letterSpacing") {
                        entries.insert("letterSpacing".to_owned(), Value::Object(Map::new()));
                    }
                    for key in [
                        "lineHeight",
                        "connectorControlPoints",
                        "connectorCurveHandles",
                        "gridChildHorizontalAlign",
                        "gridChildVerticalAlign",
                    ] {
                        if !original.contains_key(key) {
                            entries.remove(key);
                        }
                    }
                    for key in [
                        "derivedLayout",
                        "arcData",
                        "vectorNetwork",
                        "textPicture",
                        "derivedTextGlyphs",
                        "textPathData",
                        "textPathBox",
                        "gridPosition",
                        "targetAspectRatio",
                        "connectorStart",
                        "connectorEnd",
                        "connectorLabelPosition",
                    ] {
                        if !original.contains_key(key) {
                            entries.insert(key.to_owned(), Value::Null);
                        }
                    }
                    if has_component {
                        entries.insert("status".to_owned(), Value::Null);
                    } else if !original.contains_key("status") {
                        entries.remove("status");
                    }
                }
            }
        }
        values.insert(id, value);
    }
    values
}

/// The manifest and graph facts a create case compares, with snapshot ids normalized out.
pub fn dump_create(manifest: &JsValue, graph: &Graph) -> JsValue {
    let manifest = match manifest {
        JsValue::Object(object) => object.clone(),
        _ => js_value::JsObject::new(),
    };
    let mut normalized = js_value::JsObject::new();
    for (key, value) in manifest.iter() {
        let name = String::from_utf16_lossy(key);
        if name == "assets" {
            continue;
        }
        normalized.insert(key, value.clone());
    }
    let manifest_value = JsValue::Object(manifest.clone());
    let assets = match own(&manifest_value, "assets") {
        Some(JsValue::Array(items)) => items
            .iter()
            .map(|asset| {
                let mut out = js_value::JsObject::new();
                for (key, value) in match asset {
                    JsValue::Object(object) => object
                        .iter()
                        .map(|(k, v)| (k.to_vec(), v.clone()))
                        .collect::<Vec<_>>(),
                    _ => Vec::new(),
                } {
                    let name = String::from_utf16_lossy(&key);
                    if name == "sourceNodeId" {
                        continue;
                    }
                    out.insert(key.as_slice(), value);
                }
                JsValue::Object(out)
            })
            .collect(),
        _ => Vec::new(),
    };
    normalized.insert("assets", JsValue::Array(assets));
    JsValue::Object(js_value::JsObject::from_iter([
        ("manifest", JsValue::Object(normalized)),
        ("nodeCount", JsValue::Number(graph.nodes().count() as f64)),
        ("imageCount", JsValue::Number(graph.images.len() as f64)),
    ]))
}

#[allow(dead_code)]
fn _ops() -> bool {
    ops::truthy(&JsValue::Bool(true))
}
