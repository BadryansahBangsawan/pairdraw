//! What Copy writes on the system clipboard: `buildFigmaClipboardHTML`
//! (`packages/core/src/clipboard.ts`) over the copied snapshot alone, as `prepareCopy`
//! (`editor/clipboard/copy.ts`) calls it, on the `.fig` writer's records and
//! `rust/shared/fig-clipboard`'s encoder.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use fig_graph::export::context::{
    SceneNodeToKiwiContext, SceneNodeToKiwiOptions, bytes_to_hex, resolve_instance_component_id,
};
use fig_graph::export::scene_node_to_kiwi_with_context;
use fig_graph::export::text::figma_line_height;
use fig_graph::guid::Guid;
use indexmap::{IndexMap, IndexSet};
use js_value::{JsObject, JsValue};
use scene_graph::scene::Graph;
use scene_graph::scene::images::Images;
use scene_graph::scene::variables::model::enc_value;
use scene_graph::scene::variables::{Collection, VarValue, Variable};
use scene_graph::types::{ComponentPropertyDefinition, Field, JsString, SceneNode};

use super::fig_write::{
    IMAGE_FIELDS, append_variable_node_changes, assign_shared_style_guids, assign_variable_guids,
    collect_component_property_ids, count_canvas_children, first_unclaimed_local_id, is_text,
    key_of, make_canvas_node_change, make_document_node_change, name_images_for_figma,
    needs_shaping, node_id, place_slot_content, rest_string, source_id,
};
use super::{FontDigestMap, FontDigestProvider, ShapeTextFn};
use crate::e3::ClipboardSnapshot;
use crate::e3::clipboard::Tree;
use crate::{R, child_ids, kind};

const DOCUMENT: Guid = Guid {
    session_id: 0.0,
    local_id: 0.0,
};
const CANVAS: Guid = Guid {
    session_id: 0.0,
    local_id: 1.0,
};
const DEPENDENCY_CANVAS: Guid = Guid {
    session_id: 0.0,
    local_id: 2.0,
};

/// `JSON.stringify(value)` of a variable's value, a color in its own key order.
fn value_js(value: &VarValue) -> R<JsValue> {
    if let VarValue::Color(color) = value {
        return Ok(JsValue::Object(
            [
                ("r", color.r),
                ("g", color.g),
                ("b", color.b),
                ("a", color.a),
            ]
            .into_iter()
            .map(|(key, channel)| (key, JsValue::Number(channel)))
            .collect(),
        ));
    }
    let mut text = Vec::new();
    enc_value(value, &mut text);
    js_value::from_marker_json(&String::from_utf16_lossy(&text))
}

fn text(value: &JsString) -> JsValue {
    JsValue::String(value.0.clone())
}

fn insert_rest(object: &mut JsObject, deleted: &Field<bool>, rest: &[(JsString, JsValue)]) {
    if let Field::Value(deleted) = deleted {
        object.insert("deleted", JsValue::Bool(*deleted));
    }
    for (key, value) in rest {
        object.insert(key.0.as_slice(), value.clone());
    }
}

fn collection_js(collection: &Collection) -> JsValue {
    let modes = collection.modes.iter().map(|mode| {
        let mut object = JsObject::new();
        object.insert("modeId", text(&mode.mode_id));
        object.insert("name", text(&mode.name));
        for (key, field) in [
            ("condition", &mode.condition),
            ("sortPosition", &mode.sort_position),
        ] {
            if let Field::Value(value) = field {
                object.insert(key, text(value));
            }
        }
        JsValue::Object(object)
    });
    let mut object = JsObject::new();
    object.insert("id", text(&collection.id));
    object.insert("name", text(&collection.name));
    object.insert("modes", JsValue::Array(modes.collect()));
    object.insert("defaultModeId", text(&collection.default_mode_id));
    object.insert(
        "variableIds",
        JsValue::Array(collection.variable_ids.iter().map(text).collect()),
    );
    insert_rest(&mut object, &collection.deleted, &collection.rest);
    JsValue::Object(object)
}

fn variable_js(variable: &Variable) -> R<JsValue> {
    let mut values = JsObject::new();
    for (mode, value) in &variable.values_by_mode.0 {
        values.insert(mode.0.as_slice(), value_js(value)?);
    }
    let mut object = JsObject::new();
    object.insert("id", text(&variable.id));
    object.insert("name", text(&variable.name));
    object.insert("type", JsValue::string(variable.type_.as_str()));
    object.insert("collectionId", text(&variable.collection_id));
    object.insert("valuesByMode", JsValue::Object(values));
    object.insert("description", text(&variable.description));
    object.insert(
        "hiddenFromPublishing",
        JsValue::Bool(variable.hidden_from_publishing),
    );
    insert_rest(&mut object, &variable.deleted, &variable.rest);
    Ok(JsValue::Object(object))
}

/// `key` and `version` of an asset made in Pairdraw (`clipboardGraph`, clipboard.ts:75):
/// `derivedAssetKey(seed)`, and `derivedAssetVersion` of its content, so an edited variable
/// pastes with its new value.
fn give_key(rest: &mut Vec<(JsString, JsValue)>, seed: &str, content: &JsValue) {
    let content = String::from_utf16_lossy(&js_json::stringify(&js_value::to_json(content)));
    let digest = sg_images::compute_image_hash(content.as_bytes());
    // The first two words of the SHA-1, each kept inside a signed 32-bit integer.
    let part = |at: usize| u32::from_str_radix(&digest[at..at + 8], 16).unwrap_or(0) & 0x7fff_ffff;
    let version = format!("{}:{}", part(0), part(8));
    let key = sg_images::compute_image_hash(seed.as_bytes());
    for (name, value) in [("key", key), ("version", version)] {
        rest.retain(|(field, _)| *field != *name);
        rest.push((JsString::from(name), JsValue::string(&value)));
    }
}

/// `graphForSnapshot(ctx, snapshot)` (copy.ts:29), with the asset keys of `clipboardGraph`.
fn snapshot_graph(snapshot: &ClipboardSnapshot, color_space: &JsString) -> R<Graph> {
    fn index(tree: &Tree, nodes: &mut IndexMap<JsString, SceneNode>) {
        nodes.insert(node_id(&tree.node), tree.node.clone());
        for child in &tree.children {
            index(child, nodes);
        }
    }
    let ids: scene_graph::scene::IdGen =
        Rc::new(RefCell::new(|_: &Graph| pen::read::ids::generate_id()));
    let mut graph = Graph::new(ids)?;
    graph.document_color_space = color_space.clone();
    graph.images = snapshot.images.clone();
    let mut nodes: IndexMap<JsString, SceneNode> = graph
        .nodes()
        .map(|node| (node_id(node), node.clone()))
        .collect();
    for tree in snapshot
        .nodes
        .iter()
        .chain(&snapshot.component_dependencies)
    {
        index(tree, &mut nodes);
    }
    for style in &snapshot.style_definitions {
        nodes.insert(node_id(style), style.clone());
    }
    let root = graph.root_id().clone();
    graph.replace_nodes(nodes, root);
    let dependencies = &snapshot.variable_dependencies;
    let has_key = |rest: &[(JsString, JsValue)]| {
        rest_string(rest, "key").is_some_and(|key| !key.0.is_empty())
    };
    for collection in &dependencies.collections {
        let mut collection = collection.clone();
        if !has_key(&collection.rest) {
            let content = collection_js(&collection);
            let seed = format!("collection:{}", collection.id);
            give_key(&mut collection.rest, &seed, &content);
        }
        graph.add_collection(collection)?;
    }
    for variable in &dependencies.variables {
        let mut variable = variable.clone();
        if !has_key(&variable.rest) {
            let content = variable_js(&variable)?;
            let seed = format!("variable:{}", variable.id);
            give_key(&mut variable.rest, &seed, &content);
        }
        graph.add_variable(variable)?;
    }
    Ok(graph)
}

/// The GUIDs and blobs the clipboard's records share.
#[derive(Default)]
struct Records {
    counter: f64,
    node_guids: IndexMap<JsString, Guid>,
    assigned: HashSet<String>,
    variable_guids: IndexMap<JsString, Guid>,
    mode_guids: IndexMap<JsString, Guid>,
    property_guids: IndexMap<JsString, Guid>,
    digests: FontDigestMap,
    blobs: Vec<Vec<u8>>,
    slot_content: Vec<JsObject>,
    /// Read from the whole graph for the first record that asks, and good for the rest.
    component_defs: Option<IndexMap<JsString, ComponentPropertyDefinition>>,
    asset_ref_to_var_guid: Option<IndexMap<JsString, Guid>>,
    overlay_placements: Option<HashMap<JsString, &'static str>>,
}

impl Records {
    /// `sceneNodeToKiwi(node, parent, index, ...)` over the shared maps.
    fn write<'g>(
        &mut self,
        g: &'g Graph,
        shape_text: Option<&'g ShapeTextFn<'g>>,
        node: &SceneNode,
        parent: Guid,
        index: usize,
    ) -> R<Vec<JsObject>> {
        let options = SceneNodeToKiwiOptions {
            node_id_to_guid: Some(std::mem::take(&mut self.node_guids)),
            font_digest_map: Some(std::mem::take(&mut self.digests)),
            var_id_to_guid: Some(std::mem::take(&mut self.variable_guids)),
            assigned_guid_values: Some(std::mem::take(&mut self.assigned)),
            mode_id_to_guid: Some(std::mem::take(&mut self.mode_guids)),
            property_id_to_guid: Some(std::mem::take(&mut self.property_guids)),
            collect_slot_content_records: true,
            component_property_definitions_by_id: self.component_defs.take(),
            asset_ref_to_var_guid: self.asset_ref_to_var_guid.take(),
            overlay_placements: self.overlay_placements.take(),
            ..SceneNodeToKiwiOptions::default()
        };
        let blobs = std::mem::take(&mut self.blobs);
        let mut context = SceneNodeToKiwiContext::new_with_shaper(g, blobs, options, shape_text);
        let records =
            scene_node_to_kiwi_with_context(node, parent, index, &mut self.counter, &mut context);
        self.blobs = std::mem::take(&mut context.blobs);
        self.node_guids = context.node_id_to_guid.take().unwrap_or_default();
        self.digests = context.font_digest_map.take().unwrap_or_default();
        self.variable_guids = context.var_id_to_guid.take().unwrap_or_default();
        self.assigned = context.assigned_guid_values.take().unwrap_or_default();
        self.mode_guids = context.mode_id_to_guid.take().unwrap_or_default();
        self.property_guids = std::mem::take(&mut context.property_id_to_guid);
        self.component_defs = Some(std::mem::take(
            &mut context.component_property_definitions_by_id,
        ));
        self.asset_ref_to_var_guid = context.asset_ref_to_var_guid.take();
        self.overlay_placements = context.overlay_placements.take();
        self.slot_content
            .extend(context.slot_content_records.take().unwrap_or_default());
        records
    }
}

/// A layer and the layers in it, over `node.childIds`.
fn subtree(g: &Graph, id: &JsString, out: &mut IndexSet<JsString>) {
    let Some(node) = g.node(id) else { return };
    out.insert(id.clone());
    for child in child_ids(node) {
        subtree(g, child, out);
    }
}

/// `visitDependencies(node)` (clipboard.ts:219): the components its instances draw.
fn visit_dependencies(
    g: &Graph,
    id: &JsString,
    selected: &IndexSet<JsString>,
    found: &mut IndexSet<JsString>,
) {
    let Some(node) = g.node(id) else { return };
    if kind(node) == "INSTANCE"
        && let Some(Some(component)) = node.component_id.value()
        && !component.0.is_empty()
    {
        let component = resolve_instance_component_id(g, component);
        let is_main = g
            .node(&component)
            .is_some_and(|node| matches!(kind(node), "COMPONENT" | "COMPONENT_SET"));
        if is_main && !selected.contains(&component) && found.insert(component.clone()) {
            visit_dependencies(g, &component, selected, found);
        }
    }
    for child in child_ids(node) {
        visit_dependencies(g, child, selected, found);
    }
}

/// `embedClipboardImages(changes, blobs, images)` (`packages/fig/src/clipboard/images.ts`): the
/// images the records use travel as blobs, each once.
fn embed_images(changes: &mut [JsObject], blobs: &mut Vec<Vec<u8>>, images: &Images) {
    fn walk(
        value: &mut JsValue,
        blobs: &mut Vec<Vec<u8>>,
        by_name: &HashMap<String, &Vec<u8>>,
        indexes: &mut HashMap<String, usize>,
    ) {
        match value {
            JsValue::Array(items) => {
                for item in items {
                    walk(item, blobs, by_name, indexes);
                }
            }
            JsValue::Object(object) => {
                if object.contains_key("pluginID") && object.contains_key("key") {
                    return;
                }
                for field in IMAGE_FIELDS {
                    let Some(JsValue::Object(image)) = object.get_mut(field) else {
                        continue;
                    };
                    let name = match image.get("hash") {
                        Some(JsValue::String(units)) => String::from_utf16_lossy(units),
                        Some(JsValue::Bytes(bytes)) => bytes_to_hex(bytes),
                        _ => continue,
                    };
                    let Some(bytes) = by_name.get(&name) else {
                        continue;
                    };
                    let index = *indexes.entry(name).or_insert_with(|| {
                        blobs.push((*bytes).clone());
                        blobs.len() - 1
                    });
                    image.insert("dataBlob", JsValue::Number(index as f64));
                }
                for child in object.values_mut() {
                    walk(child, blobs, by_name, indexes);
                }
            }
            _ => {}
        }
    }
    let names = name_images_for_figma(changes, images);
    let by_name: HashMap<String, &Vec<u8>> = images
        .iter()
        .map(|(name, bytes)| {
            let name = name.to_string();
            (names.get(&name).cloned().unwrap_or(name), bytes)
        })
        .collect();
    let mut indexes = HashMap::new();
    for change in changes {
        let mut value = JsValue::Object(std::mem::take(change));
        walk(&mut value, blobs, &by_name, &mut indexes);
        if let JsValue::Object(object) = value {
            *change = object;
        }
    }
}

/// `buildFigmaClipboardHTML(snapshot.nodes, graphForSnapshot(ctx, snapshot), assetType)`. Copy
/// properties (`properties`) marks its layers for Paste properties only. `paste_id` is the
/// `randomInt()` that tells one copy from another.
pub fn build_figma_clipboard_html(
    snapshot: &ClipboardSnapshot,
    color_space: &JsString,
    properties: bool,
    paste_id: f64,
    shape_text: Option<&ShapeTextFn<'static>>,
    font_digests: &FontDigestProvider,
) -> R<String> {
    let graph = snapshot_graph(snapshot, color_space)?;
    let g = &graph;
    let shape_text = shape_text.filter(|_| needs_shaping(g));
    let property_ids = collect_component_property_ids(g);
    let mut records = Records {
        counter: first_unclaimed_local_id(g, &property_ids).max(100.0),
        digests: font_digests(g),
        ..Records::default()
    };
    let mut changes = vec![
        make_document_node_change(DOCUMENT, &g.document_color_space),
        make_canvas_node_change(
            CANVAS,
            DOCUMENT,
            &js_value::units("!"),
            &JsString::from("Page 1"),
            Vec::new(),
        ),
    ];
    let source_guids: HashSet<JsString> = g.nodes().filter_map(source_id).cloned().collect();
    assign_variable_guids(
        g,
        &mut records.counter,
        &mut records.variable_guids,
        &mut records.mode_guids,
        &mut records.assigned,
        &source_guids,
        &|_, _| true,
    );
    let styles: Vec<&SceneNode> = g
        .nodes()
        .filter(|node| node.shared_style_type.value().is_some_and(Option::is_some))
        .collect();
    assign_shared_style_guids(
        &styles,
        &mut records.counter,
        &mut records.node_guids,
        &mut records.assigned,
    );
    let roots: Vec<JsString> = snapshot
        .nodes
        .iter()
        .map(|tree| node_id(&tree.node))
        .collect();
    let mut selected: IndexSet<JsString> = IndexSet::new();
    for (index, id) in roots.iter().enumerate() {
        let Some(node) = g.node(id) else { continue };
        subtree(g, id, &mut selected);
        changes.extend(records.write(g, shape_text, node, CANVAS, index)?);
    }
    let mut dependencies: IndexSet<JsString> = IndexSet::new();
    for id in &roots {
        visit_dependencies(g, id, &selected, &mut dependencies);
    }
    dependencies.extend(
        styles
            .iter()
            .map(|style| node_id(style))
            .filter(|id| !selected.contains(id)),
    );
    let has_slot_content = selected
        .iter()
        .filter_map(|id| g.node(id))
        .any(|node| g.owns_slot_content(node, None));
    if !dependencies.is_empty() || !g.vars().collections().is_empty() || has_slot_content {
        changes.push(make_canvas_node_change(
            DEPENDENCY_CANVAS,
            DOCUMENT,
            &js_value::units("\""),
            &JsString::from("Clipboard dependencies"),
            vec![("internalOnly", JsValue::Bool(true))],
        ));
    }
    let mut written_text = selected;
    for id in &dependencies {
        let Some(node) = g.node(id) else { continue };
        subtree(g, id, &mut written_text);
        changes.extend(records.write(g, shape_text, node, DEPENDENCY_CANVAS, 0)?);
    }
    append_variable_node_changes(
        g,
        &mut changes,
        DEPENDENCY_CANVAS,
        &records.variable_guids,
        &records.mode_guids,
        0,
    )?;
    let first = count_canvas_children(&changes, DEPENDENCY_CANVAS);
    let mut slot_content = std::mem::take(&mut records.slot_content);
    place_slot_content(&mut slot_content, DEPENDENCY_CANVAS, first)?;
    changes.extend(slot_content);
    fig_graph::connector::relink_connector_ends(&mut changes, g, &records.node_guids);
    // Each text record takes the line height of the layer it was written from.
    let sources: HashMap<String, &SceneNode> = records
        .node_guids
        .iter()
        .filter(|(id, _)| written_text.contains(*id))
        .filter_map(|(id, guid)| Some((key_of(guid), g.node(id).filter(|node| is_text(node))?)))
        .collect();
    for change in &mut changes {
        if !matches!(change.get("type"), Some(JsValue::String(kind)) if *kind == js_value::units("TEXT"))
        {
            continue;
        }
        let source = match change.get("guid") {
            Some(JsValue::Object(guid)) => Guid::from_js_object(guid),
            _ => None,
        }
        .and_then(|guid| sources.get(&key_of(&guid)));
        if let Some(source) = source {
            let line_height = source.line_height.value().and_then(Option::as_ref);
            change.insert(
                "lineHeight",
                JsValue::Object(figma_line_height(line_height)),
            );
        }
    }
    let mut blobs = std::mem::take(&mut records.blobs);
    embed_images(&mut changes, &mut blobs, &g.images);
    fig_clipboard::encode_figma_clipboard(
        JsValue::Array(changes.into_iter().map(JsValue::Object).collect()),
        JsValue::Array(blobs.into_iter().map(JsValue::Bytes).collect()),
        &JsValue::Number(paste_id),
        JsValue::string(if properties {
            "STYLE_PROPERTIES"
        } else {
            "UNKNOWN"
        }),
    )
}
