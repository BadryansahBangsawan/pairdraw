//! `writeDocument` of a `.fig` for a document that holds no archive: `exportFigFile`
//! (`io/formats/fig/export/index.ts`, `setup.ts`) down to the archive's bytes, on
//! `rust/shared/fig-graph`'s `sceneNodeToKiwi` and `rust/shared/fig-kiwi`'s writers.
//!
//! Left to later work, each answered with `Unported: ...` where no recorded case reaches it:
//! variable collections (`export/variables.ts`), images (`nameImagesForFigma`), text TS must
//! shape with CanvasKit, the patched write and the reuse of an opened archive, which need the
//! archive's session, and a rendered thumbnail (the placeholder is what a headless write gives).

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use fig_graph::export::context::{
    SceneNodeToKiwiContext, SceneNodeToKiwiOptions, bytes_to_hex, hex_to_bytes, parse_guid_or_null,
};
use fig_graph::export::scene_node_to_kiwi_with_context;
use fig_graph::fonts::{FontInput, fig_font_entries, fig_fonts_manifest};
use fig_graph::guid::{Guid, guid_to_string, string_to_guid};
use fig_graph::variable_bindings::variable_alias;
use fig_kiwi::container::Kind;
use fig_kiwi::write::{ArchiveInput, write_fig_archive};
use fig_patch::{FigUnreadVariable, append_fig_record_bytes, fig_record_bytes};
use indexmap::IndexMap;
use js_value::{JsObject, JsValue};
use scene_graph::scene::Graph;
use scene_graph::scene::behaviours::{read_behaviour, with_behaviour};
use scene_graph::scene::extra::rename_behaviour_properties;
use scene_graph::scene::images::Images;
use scene_graph::scene::variables::formula::check::infer_type;
use scene_graph::scene::variables::formula::tree::{FormulaNode, Literal};
use scene_graph::scene::variables::model::Operand;
use scene_graph::scene::variables::{Collection, Mode, VarType, VarValue, Variable};
use scene_graph::types::{
    CanvasGuide, CanvasGuideAxis, Color, ComponentPropertyDefinition, Field, JsString, NodeType,
    PluginDataEntry, SceneNode,
};

use super::fig;
use crate::R;

/// `CANVAS_BG_COLOR` (`constants.ts`).
const CANVAS_BG: [(&str, f64); 4] = [("r", 0.96), ("g", 0.96), ("b", 0.96), ("a", 1.0)];
pub(crate) const UNTITLED_FILE_NAME: &str = "Untitled";
/// The 1x1 placeholder PNG `setup.ts` writes when no thumbnail is drawn.
pub(crate) const THUMBNAIL_1X1: [u8; 70] = [
    0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x48, 0x44, 0x52,
    0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1f, 0x15, 0xc4,
    0x89, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x44, 0x41, 0x54, 0x78, 0xda, 0x63, 0xfc, 0xff, 0x9f, 0xa1,
    0x1e, 0x00, 0x07, 0x82, 0x02, 0x7f, 0x3d, 0xc8, 0x48, 0xef, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45,
    0x4e, 0x44, 0xae, 0x42, 0x60, 0x82,
];

/// The placeholder PNG with its IHDR size changed to the headless render's size, so the archive
/// records the same thumbnail dimensions a CanvasKit render would (pixels stay untouched).
#[must_use]
pub fn png_with_size(width: u32, height: u32) -> Vec<u8> {
    let mut bytes = THUMBNAIL_1X1.to_vec();
    bytes[16..20].copy_from_slice(&width.to_be_bytes());
    bytes[20..24].copy_from_slice(&height.to_be_bytes());
    let crc = fig_kiwi::zip::crc32(&bytes[12..29]);
    bytes[29..33].copy_from_slice(&crc.to_be_bytes());
    bytes
}

fn unported(what: &str) -> String {
    format!("Unported: {what} (slice E9 .fig write)")
}

fn s(text: &str) -> JsValue {
    JsValue::string(text)
}

fn n(value: f64) -> JsValue {
    JsValue::Number(value)
}

fn obj<const N: usize>(entries: [(&str, JsValue); N]) -> JsObject {
    entries.into_iter().collect()
}

fn identity_transform() -> JsValue {
    JsValue::Object(obj([
        ("m00", n(1.0)),
        ("m01", n(0.0)),
        ("m02", n(0.0)),
        ("m10", n(0.0)),
        ("m11", n(1.0)),
        ("m12", n(0.0)),
    ]))
}

fn sanitize_nan_guid(guid: Guid) -> Guid {
    Guid {
        session_id: if guid.session_id.is_nan() {
            0.0
        } else {
            guid.session_id
        },
        local_id: if guid.local_id.is_nan() {
            0.0
        } else {
            guid.local_id
        },
    }
}

fn guid_value(guid: Guid) -> JsValue {
    JsValue::Object(sanitize_nan_guid(guid).to_js_object())
}

fn variable_alias_kiwi(g: &Graph, id: &JsString, ids: &IndexMap<JsString, Guid>) -> JsObject {
    let mut out = variable_alias(g, id, Some(ids));
    if let Some(JsValue::Object(mut guid)) = out.get("guid").cloned() {
        for field in ["sessionID", "localID"] {
            if let Some(JsValue::Number(v)) = guid.get(field)
                && v.is_nan()
            {
                guid.insert(field, n(0.0));
            }
        }
        out.insert("guid", JsValue::Object(guid));
    }
    out
}

/// `makeDocumentNodeChange(guid, colorSpace)`.
pub(super) fn make_document_node_change(guid: Guid, color_space: &JsString) -> JsObject {
    let display_p3 = color_space.0 == "display-p3".encode_utf16().collect::<Vec<u16>>();
    obj([
        ("guid", guid_value(guid)),
        ("type", s("DOCUMENT")),
        ("name", s("Document")),
        ("visible", JsValue::Bool(true)),
        ("opacity", n(1.0)),
        ("phase", s("CREATED")),
        ("transform", identity_transform()),
        ("strokeWeight", n(1.0)),
        ("strokeAlign", s("CENTER")),
        ("strokeJoin", s("MITER")),
        (
            "documentColorProfile",
            s(if display_p3 { "DISPLAY_P3" } else { "SRGB" }),
        ),
    ])
}

/// `makeCanvasNodeChange(guid, parentGuid, position, name, extra)`.
pub(super) fn make_canvas_node_change(
    guid: Guid,
    parent: Guid,
    position: &[u16],
    name: &JsString,
    extra: Vec<(&str, JsValue)>,
) -> JsObject {
    let mut nc = obj([
        ("guid", guid_value(guid)),
        (
            "parentIndex",
            JsValue::Object(obj([
                ("guid", guid_value(parent)),
                ("position", JsValue::String(position.to_vec())),
            ])),
        ),
        ("type", s("CANVAS")),
        ("name", JsValue::String(name.0.clone())),
        ("visible", JsValue::Bool(true)),
        ("opacity", n(1.0)),
        ("phase", s("CREATED")),
        ("transform", identity_transform()),
        ("strokeWeight", n(1.0)),
        ("strokeAlign", s("CENTER")),
        ("strokeJoin", s("MITER")),
        ("pageType", s("DESIGN")),
    ]);
    for (key, value) in extra {
        nc.insert(key, value);
    }
    nc
}

fn canvas_bg() -> JsValue {
    JsValue::Object(CANVAS_BG.into_iter().map(|(k, v)| (k, n(v))).collect())
}

pub(super) fn key_of(guid: &Guid) -> String {
    guid_to_string(guid)
}

/// One canvas record and the page it writes: `page` is `None` for the internal canvas a write adds.
pub(crate) struct CanvasEntry {
    pub(crate) page: Option<JsString>,
    pub(crate) internal_only: bool,
    pub(crate) guid: Guid,
    pub(crate) nc: JsObject,
}

/// `FigExportSetupOptions` (`setup.ts:393`).
#[derive(Default)]
pub(crate) struct SetupOptions<'a> {
    pub(crate) archive_record_ids: &'a [String],
    /// `settleFontDigestMap`'s digests, by `family|style` (`documentFontKeys`).
    pub(crate) font_digest_map: Option<IndexMap<JsString, Vec<u8>>>,
    pub(crate) next_local_id: Option<f64>,
    pub(crate) blobs: Option<Vec<Vec<u8>>>,
    pub(crate) record_owners: Option<&'a IndexMap<JsString, JsString>>,
    pub(crate) archive_resource_ids: Option<&'a HashSet<String>>,
    pub(crate) unread_variables: &'a [FigUnreadVariable],
}

/// What one write shares across every record: `FigExportSetup`.
pub(crate) struct Setup<'g> {
    pub(crate) g: &'g Graph,
    pub(crate) doc_guid: Guid,
    pub(crate) document_nc: JsObject,
    pub(crate) local_id: f64,
    pub(crate) blobs: Vec<Vec<u8>>,
    pub(crate) canvases: Vec<CanvasEntry>,
    pub(crate) internal_canvas: Option<Guid>,
    pub(crate) node_id_to_guid: IndexMap<JsString, Guid>,
    pub(crate) assigned: HashSet<String>,
    pub(crate) var_id_to_guid: IndexMap<JsString, Guid>,
    pub(crate) mode_id_to_guid: IndexMap<JsString, Guid>,
    pub(crate) property_id_to_guid: IndexMap<JsString, Guid>,
    pub(crate) plugin_data_overrides: IndexMap<JsString, Vec<PluginDataEntry>>,
    pub(crate) font_digest_map: IndexMap<JsString, Vec<u8>>,
    pub(crate) glyph_blob_map: HashMap<String, usize>,
    pub(crate) blob_index_by_hex: HashMap<String, usize>,
    pub(crate) component_defs: IndexMap<JsString, ComponentPropertyDefinition>,
    pub(crate) record_owners: Option<Rc<IndexMap<JsString, JsString>>>,
    /// Read from the whole graph for the first record that asks, and good for the rest.
    pub(crate) asset_ref_to_var_guid: Option<IndexMap<JsString, Guid>>,
    pub(crate) overlay_placements: Option<HashMap<JsString, &'static str>>,
    /// The export runtime's `shapeText`; `None` writes text without saved glyphs unshaped.
    pub(crate) shape_text: Option<&'g fig_graph::export::context::ShapeTextFn<'g>>,
}

pub(super) fn source_id(node: &SceneNode) -> Option<&JsString> {
    node.source
        .value()
        .and_then(|s| s.id.as_ref())
        .filter(|id| !id.0.is_empty())
}

pub(super) fn node_id(node: &SceneNode) -> JsString {
    node.id.value().cloned().unwrap_or_default()
}

fn is_internal_only(node: &SceneNode) -> bool {
    node.internal_only.value().copied().unwrap_or(false)
}

pub(super) fn is_text(node: &SceneNode) -> bool {
    node.type_.value().copied() == Some(NodeType::Text)
}

/// `ownGuid(id, sourceOwners, assignedGuidValues)`.
fn own_guid(
    id: &JsString,
    owners: &HashMap<JsString, JsString>,
    assigned: &HashSet<String>,
) -> Option<Guid> {
    let guid = parse_guid_or_null(&id.to_string())?;
    let key = key_of(&guid);
    let taken = owners
        .get(&JsString(key.encode_utf16().collect()))
        .is_some_and(|owner| owner != id)
        || assigned.contains(&key);
    if taken { None } else { Some(guid) }
}

/// `savedFromFile(node)`.
fn saved_from_file(node: &SceneNode) -> bool {
    let Some(source) = source_id(node) else {
        return false;
    };
    node.shared_style_type.value().is_none_or(Option::is_none)
        || parse_guid_or_null(&source.to_string()).is_some()
}

/// `assignVariableGuid(id, counter, assigned, nodeSourceGuidValues, keepsGuid)`.
fn assign_variable_guid_with(
    id: &JsString,
    counter: &mut f64,
    assigned: &mut HashSet<String>,
    source_guids: &HashSet<JsString>,
    keeps_guid: &dyn Fn(&str, &HashSet<String>) -> bool,
) -> Guid {
    let text = id.to_string();
    if keeps_guid(&text, assigned)
        && let Some(own) = parse_guid_or_null(&text)
        && !assigned.contains(&text)
        && !source_guids.contains(id)
    {
        assigned.insert(text);
        return own;
    }
    let guid = Guid {
        session_id: 0.0,
        local_id: *counter,
    };
    *counter += 1.0;
    assigned.insert(key_of(&guid));
    guid
}

/// `assignVariableGuids` (`variables.ts:56`).
pub(super) fn assign_variable_guids(
    g: &Graph,
    counter: &mut f64,
    var_id_to_guid: &mut IndexMap<JsString, Guid>,
    mode_id_to_guid: &mut IndexMap<JsString, Guid>,
    assigned: &mut HashSet<String>,
    source_guids: &HashSet<JsString>,
    keeps_guid: &dyn Fn(&str, &HashSet<String>) -> bool,
) {
    for (col_id, col) in g.vars().collections() {
        let col_guid =
            assign_variable_guid_with(col_id, counter, assigned, source_guids, keeps_guid);
        var_id_to_guid.insert(col_id.clone(), col_guid);
        for mode in &col.modes {
            let mode_guid = assign_variable_guid_with(
                &mode.mode_id,
                counter,
                assigned,
                source_guids,
                keeps_guid,
            );
            mode_id_to_guid.insert(mode.mode_id.clone(), mode_guid);
        }
        let mut var_ids: Vec<JsString> = col.variable_ids.clone();
        var_ids.extend(g.deleted_variables_of(col_id));
        for var_id in &var_ids {
            let var_guid =
                assign_variable_guid_with(var_id, counter, assigned, source_guids, keeps_guid);
            var_id_to_guid.insert(var_id.clone(), var_guid);
        }
    }
}

pub(super) fn first_unclaimed_local_id(g: &Graph, property_ids: &[JsString]) -> f64 {
    let mut last = 0.0f64;
    let mut see = |id: &JsString| {
        if let Some(guid) = parse_guid_or_null(&id.to_string())
            && guid.session_id <= 1.0
        {
            last = last.max(guid.local_id);
        }
    };
    for id in property_ids {
        see(id);
    }
    for id in g.vars().variables().keys() {
        see(id);
    }
    for node in g.nodes() {
        see(source_id(node).unwrap_or(&node_id(node)));
    }
    for (id, collection) in g.vars().collections() {
        see(id);
        for mode in &collection.modes {
            see(&mode.mode_id);
        }
    }
    last + 1.0
}

pub(super) fn collect_component_property_ids(g: &Graph) -> Vec<JsString> {
    let mut ids: Vec<JsString> = Vec::new();
    let mut add = |id: &JsString| {
        if !ids.contains(id) {
            ids.push(id.clone());
        }
    };
    for node in g.nodes() {
        for definition in node
            .component_property_definitions
            .value()
            .map_or(&[][..], Vec::as_slice)
        {
            add(&definition.id);
        }
        for reference in node
            .component_property_references
            .value()
            .map_or(&[][..], Vec::as_slice)
        {
            add(&reference.property_id);
        }
        if let Some(assignments) = node.component_property_assignments.value() {
            for (key, _) in &assignments.0 {
                add(key);
            }
        }
        for spec in node
            .variant_prop_specs
            .value()
            .map_or(&[][..], Vec::as_slice)
        {
            add(&spec.prop_def_id);
        }
    }
    ids
}

fn sibling_order_keys(keys: &[Option<Vec<u16>>]) -> Vec<Vec<u16>> {
    let items: Vec<serde_json::Value> = keys
        .iter()
        .map(|key| {
            key.as_deref()
                .map_or(serde_json::Value::Null, emit::js::utf16_string)
        })
        .collect();
    sg_order_keys::sibling_order_keys(serde_json::Value::Array(items), emit::js::undefined())
        .unwrap_or_default()
        .iter()
        .map(|key| emit::js::string_units(key).unwrap_or_default())
        .collect()
}

fn page_node<'g>(g: &'g Graph, id: &JsString) -> R<&'g SceneNode> {
    g.node(id)
        .ok_or_else(|| format!("Error: missing page {id}"))
}

impl<'g> Setup<'g> {
    /// `prepareFigExport(graph, runtime, options)`.
    pub(crate) fn prepare_with(g: &'g Graph, options: &SetupOptions<'_>) -> R<Self> {
        let doc_guid = Guid {
            session_id: 0.0,
            local_id: 0.0,
        };
        let mut counter = 2.0f64;
        let mut document_nc = make_document_node_change(doc_guid, &g.document_color_space);
        if let Some(root) = g.node(g.root_id())
            && let Some(source) = root.source.value()
        {
            for (key, value) in &source.fig.raw_node_fields.0 {
                document_nc.insert(&key.0, value.clone());
            }
        }
        if !g.annotation_categories.is_empty() {
            let items = g
                .annotation_categories
                .values()
                .map(category_to_change)
                .collect::<R<Vec<_>>>()?;
            let mut annotations = JsObject::new();
            annotations.insert("version", JsValue::Number(3.0));
            annotations.insert("items", JsValue::Array(items));
            document_nc.insert("annotationCategories", JsValue::Object(annotations));
        }
        document_nc.insert("pluginData", JsValue::Array(fig::document_plugin_data(g)?));

        let pages = g.get_pages(true);
        let mut node_id_to_guid: IndexMap<JsString, Guid> = IndexMap::new();
        let mut assigned: HashSet<String> = HashSet::new();
        assigned.insert(key_of(&doc_guid));
        for unread in options.unread_variables {
            if let Some(guid) = unread.record.get("guid").and_then(|v| match v {
                JsValue::Object(o) => Guid::from_js_object(o),
                _ => None,
            }) {
                assigned.insert(key_of(&guid));
            }
        }
        let source_guids: HashSet<JsString> =
            g.nodes().filter_map(|n| source_id(n).cloned()).collect();
        let mut owners: HashMap<JsString, JsString> = HashMap::new();
        for node in g.nodes() {
            if let Some(source) = source_id(node) {
                owners.insert(source.clone(), node_id(node));
            }
        }
        let archive_record_ids: HashSet<&str> = options
            .archive_record_ids
            .iter()
            .map(String::as_str)
            .collect();
        let property_ids = collect_component_property_ids(g);
        let mut claimed = property_ids.clone();
        claimed.extend(
            assigned
                .iter()
                .map(|key| JsString(key.encode_utf16().collect())),
        );
        counter = counter
            .max(first_unclaimed_local_id(g, &claimed))
            .max(options.next_local_id.unwrap_or(0.0));

        // buildCanvasEntries
        let mut canvases: Vec<CanvasEntry> = Vec::new();
        let mut internal_canvas: Option<Guid> = None;
        let page_keys: Vec<Option<Vec<u16>>> = pages
            .iter()
            .map(|id| {
                g.node(id)
                    .and_then(|p| p.source.value())
                    .and_then(|s| s.order_key.as_ref())
                    .map(|k| k.0.clone())
            })
            .collect();
        let order_keys = sibling_order_keys(&page_keys);
        for (index, page_id) in pages.iter().enumerate() {
            let page = page_node(g, page_id)?;
            let guid = match source_id(page) {
                None => own_guid(page_id, &owners, &assigned).unwrap_or_else(|| {
                    let guid = Guid {
                        session_id: 0.0,
                        local_id: counter,
                    };
                    counter += 1.0;
                    guid
                }),
                Some(source) => {
                    let imported = string_to_guid(&source.to_string());
                    if assigned.contains(&key_of(&imported)) {
                        let guid = Guid {
                            session_id: 0.0,
                            local_id: counter,
                        };
                        counter += 1.0;
                        guid
                    } else {
                        imported
                    }
                }
            };
            if source_id(page).is_some() && guid.session_id == 0.0 {
                counter = counter.max(guid.local_id + 1.0);
            }
            node_id_to_guid.insert(page_id.clone(), guid);
            assigned.insert(key_of(&guid));
            let internal = is_internal_only(page);
            if internal {
                internal_canvas = Some(guid);
            }
            let name = page.name.value().cloned().unwrap_or_default();
            let mut nc = make_canvas_node_change(
                guid,
                doc_guid,
                &order_keys[index],
                &name,
                vec![
                    ("backgroundOpacity", n(1.0)),
                    ("backgroundColor", canvas_bg()),
                    ("backgroundEnabled", JsValue::Bool(true)),
                ],
            );
            apply_imported_canvas_fields(page, &mut nc)?;
            if internal {
                nc.insert("internalOnly", JsValue::Bool(true));
            }
            canvases.push(CanvasEntry {
                page: Some(page_id.clone()),
                internal_only: internal,
                guid,
                nc,
            });
        }
        let has_shared_styles = g
            .nodes()
            .any(|node| node.shared_style_type.value().is_some_and(Option::is_some));
        let has_slot_content = g.nodes().any(|node| g.owns_slot_content(node, None));
        let has_variables =
            !g.vars().collections().is_empty() || !options.unread_variables.is_empty();
        if (has_variables || has_shared_styles || has_slot_content) && internal_canvas.is_none() {
            let guid = Guid {
                session_id: 0.0,
                local_id: counter,
            };
            counter += 1.0;
            internal_canvas = Some(guid);
            assigned.insert(key_of(&guid));
            let last = order_keys.last().map(Vec::as_slice);
            let key =
                sg_order_keys::key_between(last, None).unwrap_or_else(|| vec![u16::from(b'O')]);
            canvases.push(CanvasEntry {
                page: None,
                internal_only: true,
                guid,
                nc: make_canvas_node_change(
                    guid,
                    doc_guid,
                    &key,
                    &JsString("Internal Only Canvas".encode_utf16().collect()),
                    vec![("internalOnly", JsValue::Bool(true))],
                ),
            });
        }

        // Archive records keep their GUIDs: claim them before any copy that kept one can.
        if let Some(rec_owners) = options.record_owners {
            for (guid_str, nid) in rec_owners {
                if node_id_to_guid.contains_key(nid) || g.node(nid).is_none() {
                    continue;
                }
                let text = guid_str.to_string();
                node_id_to_guid.insert(nid.clone(), string_to_guid(&text));
                assigned.insert(text);
            }
        }

        let mut var_id_to_guid: IndexMap<JsString, Guid> = IndexMap::new();
        let mut mode_id_to_guid: IndexMap<JsString, Guid> = IndexMap::new();
        assign_variable_guids(
            g,
            &mut counter,
            &mut var_id_to_guid,
            &mut mode_id_to_guid,
            &mut assigned,
            &source_guids,
            &|id, cur_assigned| match options.archive_resource_ids {
                None => true,
                Some(archived) => {
                    archived.contains(id)
                        || (!archive_record_ids.contains(id)
                            && own_guid(&JsString::from(id), &owners, cur_assigned).is_some())
                }
            },
        );

        let mut property_id_to_guid: IndexMap<JsString, Guid> = IndexMap::new();
        for id in &property_ids {
            let guid = assign_variable_guid_with(
                id,
                &mut counter,
                &mut assigned,
                &source_guids,
                &|_, _| true,
            );
            property_id_to_guid.insert(id.clone(), guid);
        }
        // `renamedBehaviourPluginData`: behaviours bind property ids, so they follow the ids'
        // new GUIDs. The document keeps its ids.
        let mut plugin_data_overrides: IndexMap<JsString, Vec<PluginDataEntry>> = IndexMap::new();
        for node in g.nodes() {
            let Some(behaviour) = read_behaviour(node) else {
                continue;
            };
            let renamed = rename_behaviour_properties(&behaviour, |property_id| {
                match property_id_to_guid.get(&JsString(property_id.encode_utf16().collect())) {
                    Some(guid) => format!(
                        "{}:{}",
                        emit::js::number_to_string(guid.session_id),
                        emit::js::number_to_string(guid.local_id)
                    ),
                    None => property_id.to_owned(),
                }
            });
            plugin_data_overrides.insert(node_id(node), with_behaviour(node, renamed.as_ref())?);
        }
        // assignOwnLayerGuids
        for node in g.nodes() {
            let id = node_id(node);
            if saved_from_file(node) || id == *g.root_id() || node_id_to_guid.contains_key(&id) {
                continue;
            }
            let Some(guid) = own_guid(&id, &owners, &assigned) else {
                continue;
            };
            node_id_to_guid.insert(id, guid);
            assigned.insert(key_of(&guid));
        }

        Ok(Self {
            g,
            doc_guid,
            document_nc,
            local_id: counter,
            blobs: options.blobs.clone().unwrap_or_default(),
            canvases,
            internal_canvas,
            node_id_to_guid,
            assigned,
            var_id_to_guid,
            mode_id_to_guid,
            property_id_to_guid,
            plugin_data_overrides,
            font_digest_map: options.font_digest_map.clone().unwrap_or_default(),
            glyph_blob_map: HashMap::new(),
            blob_index_by_hex: HashMap::new(),
            component_defs: fig_graph::export_index::build_component_prop_index(g),
            record_owners: options.record_owners.cloned().map(Rc::new),
            asset_ref_to_var_guid: None,
            overlay_placements: None,
            shape_text: None,
        })
    }

    /// The runtime `withFigExportRuntime` installs for the write: its `shapeText`, or none when
    /// the caller has no shaper.
    pub(crate) fn with_shaper(
        mut self,
        shape_text: Option<&'g fig_graph::export::context::ShapeTextFn<'g>>,
    ) -> Self {
        self.shape_text = shape_text;
        self
    }

    /// `sceneNodeToKiwi(node, parent, index, counter, graph, blobs, recordOptions)` over the
    /// shared maps: they go into the call's context and come back out of it.
    pub(crate) fn node_records_with(
        &mut self,
        node: &SceneNode,
        parent: Guid,
        index: usize,
        slot_records: Option<&mut Vec<JsObject>>,
        order_keys: Option<&Rc<IndexMap<JsString, JsString>>>,
        write_children: Option<bool>,
    ) -> R<Vec<JsObject>> {
        let options = SceneNodeToKiwiOptions {
            node_id_to_guid: Some(std::mem::take(&mut self.node_id_to_guid)),
            font_digest_map: Some(std::mem::take(&mut self.font_digest_map)),
            var_id_to_guid: Some(std::mem::take(&mut self.var_id_to_guid)),
            glyph_blob_map: Some(std::mem::take(&mut self.glyph_blob_map)),
            blob_index_by_hex: Some(std::mem::take(&mut self.blob_index_by_hex)),
            assigned_guid_values: Some(std::mem::take(&mut self.assigned)),
            component_property_definitions_by_id: Some(std::mem::take(&mut self.component_defs)),
            mode_id_to_guid: Some(std::mem::take(&mut self.mode_id_to_guid)),
            property_id_to_guid: Some(std::mem::take(&mut self.property_id_to_guid)),
            plugin_data_overrides: Some(std::mem::take(&mut self.plugin_data_overrides)),
            collect_slot_content_records: slot_records.is_some(),
            record_owners: self.record_owners.clone(),
            order_keys: order_keys.cloned(),
            write_children,
            asset_ref_to_var_guid: self.asset_ref_to_var_guid.take(),
            overlay_placements: self.overlay_placements.take(),
        };
        let blobs = std::mem::take(&mut self.blobs);
        let mut ctx =
            SceneNodeToKiwiContext::new_with_shaper(self.g, blobs, options, self.shape_text);
        let mut counter = self.local_id;
        let records = scene_node_to_kiwi_with_context(node, parent, index, &mut counter, &mut ctx);
        self.local_id = counter;
        self.blobs = std::mem::take(&mut ctx.blobs);
        self.node_id_to_guid = ctx.node_id_to_guid.take().unwrap_or_default();
        self.font_digest_map = ctx.font_digest_map.take().unwrap_or_default();
        self.var_id_to_guid = ctx.var_id_to_guid.take().unwrap_or_default();
        self.glyph_blob_map = std::mem::take(&mut ctx.glyph_blob_map);
        self.blob_index_by_hex = ctx.blob_index_by_hex.take().unwrap_or_default();
        self.assigned = ctx.assigned_guid_values.take().unwrap_or_default();
        self.component_defs = std::mem::take(&mut ctx.component_property_definitions_by_id);
        self.mode_id_to_guid = ctx.mode_id_to_guid.take().unwrap_or_default();
        self.property_id_to_guid = std::mem::take(&mut ctx.property_id_to_guid);
        self.plugin_data_overrides = ctx.plugin_data_overrides.take().unwrap_or_default();
        self.asset_ref_to_var_guid = ctx.asset_ref_to_var_guid.take();
        self.overlay_placements = ctx.overlay_placements.take();
        if let Some(slots) = slot_records {
            slots.extend(ctx.slot_content_records.take().unwrap_or_default());
        }
        records
    }

    fn node_records(
        &mut self,
        node: &SceneNode,
        parent: Guid,
        index: usize,
        slot_records: &mut Vec<JsObject>,
    ) -> R<Vec<JsObject>> {
        self.node_records_with(node, parent, index, Some(slot_records), None, None)
    }
}

/// `categoryToChange` (`packages/fig/src/node-change/annotations.ts:199`).
const CATEGORY_PRESETS: [(&str, &str); 5] = [
    ("ACCESSIBILITY", "Accessibility"),
    ("BEHAVIOR", "Behavior"),
    ("CONTENT", "Content"),
    ("DEVELOPMENT", "Development"),
    ("INTERACTION", "Interaction"),
];
const CATEGORY_COLORS: [(&str, &str); 8] = [
    ("YELLOW", "yellow"),
    ("ORANGE", "orange"),
    ("RED", "red"),
    ("PINK", "pink"),
    ("VIOLET", "violet"),
    ("BLUE", "blue"),
    ("TEAL", "teal"),
    ("GREEN", "green"),
];

fn value_text(value: &JsValue, key: &str) -> Option<String> {
    match value {
        JsValue::Object(object) => match object.get(key) {
            Some(JsValue::String(units)) => Some(String::from_utf16_lossy(units)),
            _ => None,
        },
        _ => None,
    }
}

fn category_to_change(category: &JsValue) -> R<JsValue> {
    let id = value_text(category, "id")
        .ok_or_else(|| "Error: annotation category id is missing".to_owned())?;
    let label = value_text(category, "label").unwrap_or_default();
    let is_preset = matches!(
        category,
        JsValue::Object(object) if matches!(object.get("isPreset"), Some(JsValue::Bool(true)))
    );
    let preset = if is_preset {
        CATEGORY_PRESETS
            .iter()
            .find(|(_, name)| *name == label)
            .map_or("NONE", |(kiwi, _)| *kiwi)
    } else {
        "NONE"
    };
    let mut change = JsObject::new();
    change.insert("id", JsValue::Object(string_to_guid(&id).to_js_object()));
    change.insert("preset", JsValue::string(preset));
    if !is_preset {
        let color = value_text(category, "color").unwrap_or_default();
        let color = CATEGORY_COLORS
            .iter()
            .find(|(_, name)| *name == color)
            .map_or(JsValue::Undefined, |(kiwi, _)| JsValue::string(kiwi));
        let mut custom = JsObject::new();
        custom.insert("color", color);
        custom.insert("label", JsValue::String(label.encode_utf16().collect()));
        if let JsValue::Object(object) = category
            && let Some(custom_color @ JsValue::Object(_)) = object.get("customColor")
        {
            custom.insert("customColor", custom_color.clone());
        }
        change.insert("custom", JsValue::Object(custom));
    }
    Ok(JsValue::Object(change))
}

/// `importCanvasGuides` (`packages/fig/src/node-change/canvas-guides.ts:20`).
fn import_canvas_guides(value: Option<&JsValue>) -> Vec<JsValue> {
    let Some(JsValue::Array(items)) = value else {
        return Vec::new();
    };
    let mut guides = Vec::new();
    for (index, raw) in items.iter().enumerate() {
        let JsValue::Object(guide) = raw else {
            continue;
        };
        let Some(JsValue::Number(offset)) = guide.get("offset") else {
            continue;
        };
        if !offset.is_finite() {
            continue;
        }
        let axis = match guide.get("axis") {
            Some(JsValue::String(units)) => match String::from_utf16_lossy(units).as_str() {
                "X" => "x",
                "Y" => "y",
                _ => continue,
            },
            _ => continue,
        };
        let fig_guid = match guide.get("guid") {
            Some(JsValue::Object(guid)) => match (guid.get("sessionID"), guid.get("localID")) {
                (Some(JsValue::Number(session)), Some(JsValue::Number(local)))
                    if session.is_finite() && local.is_finite() =>
                {
                    Some((*session, *local))
                }
                _ => None,
            },
            _ => None,
        };
        let id = match fig_guid {
            Some((session, local)) => format!(
                "fig-guide:{}:{}",
                emit::js::number_to_string(session),
                emit::js::number_to_string(local)
            ),
            None => format!("guide:{index}"),
        };
        let mut out = JsObject::new();
        out.insert("id", JsValue::String(id.encode_utf16().collect()));
        out.insert("axis", JsValue::string(axis));
        out.insert("position", JsValue::Number(*offset));
        if let Some((session, local)) = fig_guid {
            let mut guid = JsObject::new();
            guid.insert("sessionID", JsValue::Number(session));
            guid.insert("localID", JsValue::Number(local));
            out.insert("figGuid", JsValue::Object(guid));
        }
        guides.push(JsValue::Object(out));
    }
    guides
}

/// The app shape `CanvasGuide` reads and writes as, for the reuse comparison.
fn guides_to_js(guides: &[CanvasGuide]) -> Vec<JsValue> {
    guides
        .iter()
        .map(|guide| {
            let mut out = JsObject::new();
            out.insert("id", JsValue::String(guide.id.0.clone()));
            out.insert(
                "axis",
                JsValue::string(if guide.axis == CanvasGuideAxis::X {
                    "x"
                } else {
                    "y"
                }),
            );
            out.insert("position", JsValue::Number(guide.position));
            if let Some(fig) = guide.fig_guid.value() {
                let mut guid = JsObject::new();
                guid.insert("sessionID", JsValue::Number(fig.session_id));
                guid.insert("localID", JsValue::Number(fig.local_id));
                out.insert("figGuid", JsValue::Object(guid));
            }
            JsValue::Object(out)
        })
        .collect()
}

fn guides_json(guides: Vec<JsValue>) -> String {
    js_value::to_marker_json(&JsValue::Array(guides))
}

/// `nameImagesForFigma` (`packages/fig/src/node-change/images.ts:76`): Figma reads an image only
/// under the SHA-1 of its bytes, so every reference and the shader plugin data take that name.
fn figma_image_name(
    name: &str,
    images: &Images,
    names: &mut IndexMap<String, String>,
) -> Option<String> {
    if let Some(known) = names.get(name) {
        return Some(known.clone());
    }
    let key = JsString(name.encode_utf16().collect());
    let bytes = images.get(&key)?;
    let hash = sg_images::compute_image_hash(bytes);
    names.insert(name.to_owned(), hash.clone());
    Some(hash)
}

fn rename_image_reference(
    value: &mut JsValue,
    images: &Images,
    names: &mut IndexMap<String, String>,
) {
    let JsValue::Object(object) = value else {
        return;
    };
    let (name, was_bytes) = match object.get("hash") {
        Some(JsValue::String(units)) => (String::from_utf16_lossy(units), false),
        Some(JsValue::Bytes(bytes)) => (bytes_to_hex(bytes), true),
        _ => return,
    };
    let Some(renamed) = figma_image_name(&name, images, names) else {
        return;
    };
    if renamed == name {
        return;
    }
    let next = if was_bytes {
        match hex_to_bytes(&renamed) {
            Ok(bytes) => JsValue::Bytes(bytes),
            Err(_) => return,
        }
    } else {
        JsValue::String(renamed.encode_utf16().collect())
    };
    object.insert("hash", next);
}

fn rename_shader_plugin_data(
    value: &mut JsValue,
    images: &Images,
    names: &mut IndexMap<String, String>,
) {
    let JsValue::Object(entry) = value else {
        return;
    };
    let Some(JsValue::String(text)) = entry.get("value") else {
        return;
    };
    let Some(json) = js_json::parse(text) else {
        return;
    };
    let Ok(mut paint) = js_value::from_json(&json) else {
        return;
    };
    let JsValue::Object(paint) = &mut paint else {
        return;
    };
    let Some(JsValue::String(image)) = paint.get("image") else {
        return;
    };
    let name = String::from_utf16_lossy(image);
    let Some(renamed) = figma_image_name(&name, images, names) else {
        return;
    };
    if renamed == name {
        return;
    }
    paint.insert("image", JsValue::String(renamed.encode_utf16().collect()));
    entry.insert(
        "value",
        JsValue::String(js_json::stringify(&js_value::to_json(&JsValue::Object(
            paint.clone(),
        )))),
    );
}

pub(super) const IMAGE_FIELDS: [&str; 3] = ["image", "imageThumbnail", "animatedImage"];

fn walk_image_references(
    value: &mut JsValue,
    images: &Images,
    names: &mut IndexMap<String, String>,
) {
    let plugin_data = match value {
        JsValue::Object(object) => object.get("pluginID").is_some() && object.get("key").is_some(),
        _ => false,
    };
    if plugin_data {
        let shader = match value {
            JsValue::Object(entry) => {
                let text = |key: &str| match entry.get(key) {
                    Some(JsValue::String(units)) => Some(String::from_utf16_lossy(units)),
                    _ => None,
                };
                text("pluginID").as_deref() == Some("pairdraw")
                    && text("key").as_deref() == Some("shader")
            }
            _ => false,
        };
        if shader {
            rename_shader_plugin_data(value, images, names);
        }
        return;
    }
    match value {
        JsValue::Array(items) => {
            for item in items {
                walk_image_references(item, images, names);
            }
        }
        JsValue::Object(object) => {
            for field in IMAGE_FIELDS {
                if let Some(image) = object.get_mut(field)
                    && matches!(image, JsValue::Object(_))
                    && matches!(image, JsValue::Object(object) if object.get("hash").is_some())
                {
                    rename_image_reference(image, images, names);
                }
            }
            for child in object.values_mut() {
                walk_image_references(child, images, names);
            }
        }
        _ => {}
    }
}

pub(super) fn name_images_for_figma(
    changes: &mut [JsObject],
    images: &Images,
) -> IndexMap<String, String> {
    let mut names = IndexMap::new();
    for change in changes.iter_mut() {
        let mut value = JsValue::Object(std::mem::replace(change, JsObject::new()));
        walk_image_references(&mut value, images, &mut names);
        if let JsValue::Object(object) = value {
            *change = object;
        }
    }
    names
}

/// `figImageEntries` (`packages/fig/src/node-change/images.ts:104`).
pub(super) fn fig_image_entries(
    images: &Images,
    names: &IndexMap<String, String>,
) -> Vec<(String, Vec<u8>)> {
    let mut entries: IndexMap<String, Vec<u8>> = IndexMap::new();
    for (name, data) in images {
        let name = String::from_utf16_lossy(&name.0);
        let final_name = names
            .get(&name)
            .cloned()
            .unwrap_or_else(|| sg_images::compute_image_hash(data));
        entries.insert(final_name, data.clone());
    }
    entries
        .into_iter()
        .map(|(name, data)| (format!("images/{name}"), data))
        .collect()
}

/// `applyImportedCanvasFields(page, canvasNc)`.
fn apply_imported_canvas_fields(page: &SceneNode, nc: &mut JsObject) -> R<()> {
    let Some(source) = page.source.value() else {
        return Ok(());
    };
    let raw = &source.fig.raw_node_fields;
    if let Some(color) = raw.get("backgroundColor") {
        nc.insert("backgroundColor", color.clone());
    }
    if let Some(paints) = raw.get("backgroundPaints") {
        nc.insert("backgroundPaints", paints.clone());
    }
    if source.id.as_ref().is_none_or(|id| id.0.is_empty()) {
        return Ok(());
    }
    if raw.get("pageType").is_none() {
        nc.remove("pageType");
    }
    if let Some(guides) = page.guides.value().filter(|guides| !guides.is_empty()) {
        let raw_guides = raw.get("guides");
        let reuse = raw_guides.is_some_and(|raw| {
            guides_json(import_canvas_guides(Some(raw))) == guides_json(guides_to_js(guides))
        });
        nc.insert(
            "guides",
            match (reuse, raw_guides) {
                (true, Some(raw)) => raw.clone(),
                _ => JsValue::Array(fig_graph::export::generated::export_canvas_guides(guides)),
            },
        );
    }
    if let Some(join @ JsValue::String(_)) = raw.get("strokeJoin") {
        nc.insert("strokeJoin", join.clone());
    }
    if let Some(weight @ JsValue::Number(_)) = raw.get("strokeWeight") {
        nc.insert("strokeWeight", weight.clone());
    }
    Ok(())
}

/// `countCanvasChildren(changes, canvas)`.
pub(super) fn count_canvas_children(changes: &[JsObject], canvas: Guid) -> usize {
    changes
        .iter()
        .filter(|change| {
            let Some(JsValue::Object(index)) = change.get("parentIndex") else {
                return false;
            };
            let Some(JsValue::Object(guid)) = index.get("guid") else {
                return false;
            };
            Guid::from_js_object(guid).is_some_and(|g| g == canvas)
        })
        .count()
}

/// `needsShaping(graph)`: text the TS writer shapes with CanvasKit.
pub(crate) fn needs_shaping(g: &Graph) -> bool {
    g.nodes().any(|node| {
        is_text(node)
            && node.text.value().is_some_and(|t| !t.0.is_empty())
            && node
                .derived_text_glyphs
                .value()
                .and_then(|glyphs| glyphs.as_ref())
                .is_none_or(Vec::is_empty)
    })
}

/// `placeSlotContent(records, canvas, firstIndex, fractionalPosition)`.
pub(crate) fn place_slot_content(records: &mut [JsObject], canvas: Guid, first: usize) -> R<()> {
    let mut index = first;
    for record in records {
        if matches!(record.get("isSlotContent"), Some(JsValue::Bool(true))) {
            let position = sg_order_keys::fractional_position(index as f64)?;
            record.insert(
                "parentIndex",
                JsValue::Object(obj([
                    ("guid", guid_value(canvas)),
                    ("position", s(&position)),
                ])),
            );
            index += 1;
        }
    }
    Ok(())
}

fn node_changes_message(mut changes: Vec<JsObject>, blobs: &[Vec<u8>]) -> JsValue {
    let mut message = obj([
        ("type", s("NODE_CHANGES")),
        ("sessionID", n(0.0)),
        ("ackID", n(0.0)),
        (
            "nodeChanges",
            JsValue::Array(changes.drain(..).map(JsValue::Object).collect()),
        ),
    ]);
    if !blobs.is_empty() {
        message.insert(
            "blobs",
            JsValue::Array(
                blobs
                    .iter()
                    .map(|bytes| JsValue::Object(obj([("bytes", JsValue::Bytes(bytes.clone()))])))
                    .collect(),
            ),
        );
    }
    JsValue::Object(message)
}

/// `getPageColor(page)` for a page with no stored background paints.
pub(crate) fn page_color(page: Option<&SceneNode>) -> R<[f64; 4]> {
    let mut color = [0.96, 0.96, 0.96, 1.0];
    let Some(source) = page.and_then(|p| p.source.value()) else {
        return Ok(color);
    };
    let raw = &source.fig.raw_node_fields;
    if let Some(paints @ JsValue::Array(_)) = raw.get("backgroundPaints") {
        let marker: serde_json::Value = serde_json::from_str(&js_value::to_marker_json(paints))
            .map_err(|error| format!("Error: {error}"))?;
        let fills = fig_paint::convert_fills_with(marker, serde_json::Value::Null)
            .map_err(|error| format!("TypeError: {error}"))?;
        let paint = fills.iter().find(|fill| {
            fill.get("visible").and_then(serde_json::Value::as_bool) == Some(true)
                && fill.get("type").and_then(serde_json::Value::as_str) == Some("SOLID")
        });
        let Some(paint) = paint else {
            return Ok(color);
        };
        let channel = |key: &str| {
            paint
                .get("color")
                .and_then(|color| color.get(key))
                .and_then(serde_json::Value::as_f64)
        };
        let opacity = paint
            .get("opacity")
            .and_then(serde_json::Value::as_f64)
            .unwrap_or(1.0);
        if let (Some(r), Some(g), Some(b), Some(a)) =
            (channel("r"), channel("g"), channel("b"), channel("a"))
        {
            return Ok([r, g, b, a * opacity]);
        }
    }
    if let Some(JsValue::Object(c)) = raw.get("backgroundColor") {
        let channel = |key: &str| match c.get(key) {
            Some(JsValue::Number(v)) => Some(*v),
            _ => None,
        };
        if let (Some(r), Some(g), Some(b), Some(a)) =
            (channel("r"), channel("g"), channel("b"), channel("a"))
        {
            color = [r, g, b, a];
        }
    }
    Ok(color)
}

fn number_text(value: f64) -> Vec<u16> {
    js_value::ops::to_js_string(&JsValue::Number(value)).unwrap_or_default()
}

/// The same meta with a thumbnail's pixel size and page rectangle.
pub(crate) fn meta_json_sized(
    file_name: &str,
    color: [f64; 4],
    size: [f64; 2],
    region: [f64; 4],
) -> String {
    let fround = |v: f64| f64::from(v as f32);
    let mut text: Vec<u16> = "{\"client_meta\":{\"background_color\":{"
        .encode_utf16()
        .collect();
    for (i, key) in ["r", "g", "b", "a"].iter().enumerate() {
        if i > 0 {
            text.push(u16::from(b','));
        }
        text.extend(format!("\"{key}\":").encode_utf16());
        text.extend(number_text(fround(color[i])));
    }
    text.extend(format!("}},\"thumbnail_size\":{{\"width\":{},\"height\":{}}},\"render_coordinates\":{{\"x\":{},\"y\":{},\"width\":{},\"height\":{}}}}},\"file_name\":", size[0], size[1], region[0], region[1], region[2], region[3]).encode_utf16());
    text.extend(js_json::stringify(&js_json::Json::Str(
        file_name.encode_utf16().collect(),
    )));
    text.extend(
        format!(
            ",\"developer_related_links\":[],\"exported_at\":\"{}\"}}",
            iso_now()
        )
        .encode_utf16(),
    );
    String::from_utf16_lossy(&text)
}

/// The instant the parity driver pinned for the script (`run_editor_e10_script`), or
/// `i64::MIN` when the clock runs.
static PINNED_NOW_MS: std::sync::atomic::AtomicI64 = std::sync::atomic::AtomicI64::new(i64::MIN);

/// Pins `new Date()` at `millis` for the next scripts, as the TS driver's fixed clock does.
pub(crate) fn set_pinned_now(millis: Option<i64>) {
    PINNED_NOW_MS.store(
        millis.unwrap_or(i64::MIN),
        std::sync::atomic::Ordering::Relaxed,
    );
}

/// `new Date().toISOString()`.
pub fn iso_now() -> String {
    let pinned = PINNED_NOW_MS.load(std::sync::atomic::Ordering::Relaxed);
    if pinned != i64::MIN {
        return iso_from_millis(pinned);
    }
    let millis = std::env::var("RUST_ANYTHING_NOW_MS")
        .ok()
        .and_then(|v| v.parse::<i64>().ok())
        .unwrap_or_else(|| {
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_millis() as i64)
        });
    iso_from_millis(millis)
}

fn iso_from_millis(millis: i64) -> String {
    let days = millis.div_euclid(86_400_000);
    let ms = millis.rem_euclid(86_400_000);
    // Civil date from days since 1970-01-01 (Howard Hinnant's algorithm).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let year = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if month <= 2 { year + 1 } else { year };
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}.{:03}Z",
        ms / 3_600_000,
        ms / 60_000 % 60,
        ms / 1000 % 60,
        ms % 1000
    )
}

/// The thumbnail a headless write carries when no CanvasKit renderer draws one: the meta size
/// and page rectangle, plus PNG bytes whose header names the rendered size (pixels are not
/// compared; `fig-dump` reads the size only).
#[derive(Clone)]
pub struct HeadlessThumbnail {
    pub png: Vec<u8>,
    pub size: [f64; 2],
    pub region: [f64; 4],
}

/// What `exportFigFile` options carry in this driver.
#[derive(Clone)]
pub struct Options {
    pub document_name: Option<JsString>,
    pub thumbnail_page_id: Option<JsString>,
    /// A headless thumbnail; `None` writes the 1x1 placeholder and refuses unshaped text.
    pub headless_thumbnail: Option<HeadlessThumbnail>,
    /// `settleFontDigestMap`'s digests, by `family|style` (`documentFontKeys`,
    /// `kiwi/fig/node-change/font/digests.ts`).
    pub font_digest_map: Option<IndexMap<JsString, Vec<u8>>>,
}

/// `exportFigFile(graph, options)` for a graph with no archive: `(bytes, extension)`.
pub fn export_fig_file(g: &Graph, options: &Options) -> R<(Vec<u8>, &'static str)> {
    write_fig_file_with_archive(g, options, &[], None)
}

/// `exportFigFile` with `withFigExportRuntime`'s `shapeText` installed, for a write whose text
/// has no saved glyphs.
pub fn export_fig_file_with_shaper(
    g: &Graph,
    options: &Options,
    shape_text: Option<&fig_graph::export::context::ShapeTextFn<'_>>,
) -> R<(Vec<u8>, &'static str)> {
    write_fig_file_with_archive_and_shaper(g, options, &[], None, shape_text)
}

/// [`export_fig_file`] with the fonts the document carries (`documentFontsOf(graph)`).
pub fn export_fig_file_with_fonts<'a>(
    g: &'a Graph,
    options: &Options,
    fonts: &[FontInput],
    shape_text: &'a fig_graph::export::context::ShapeTextFn<'a>,
) -> R<(Vec<u8>, &'static str)> {
    write_fig_file(g, options, &[], None, Some(shape_text), fonts)
}

/// `writeFigFile(sourceGraph, runtime, options)` with optional archive unread variables & original bytes.
pub(crate) fn write_fig_file_with_archive(
    g: &Graph,
    options: &Options,
    unread: &[FigUnreadVariable],
    original_archive: Option<&[u8]>,
) -> R<(Vec<u8>, &'static str)> {
    write_fig_file_with_archive_and_shaper(g, options, unread, original_archive, None)
}

pub(crate) fn write_fig_file_with_archive_and_shaper<'a>(
    g: &'a Graph,
    options: &Options,
    unread: &[FigUnreadVariable],
    original_archive: Option<&[u8]>,
    shape_text: Option<&'a fig_graph::export::context::ShapeTextFn<'a>>,
) -> R<(Vec<u8>, &'static str)> {
    write_fig_file(g, options, unread, original_archive, shape_text, &[])
}

fn write_fig_file<'a>(
    g: &'a Graph,
    options: &Options,
    unread: &[FigUnreadVariable],
    original_archive: Option<&[u8]>,
    shape_text: Option<&'a fig_graph::export::context::ShapeTextFn<'a>>,
    fonts: &[FontInput],
) -> R<(Vec<u8>, &'static str)> {
    let message = build_fig_message(g, options, unread, original_archive, shape_text)?;
    let png = options
        .headless_thumbnail
        .as_ref()
        .map(|thumbnail| thumbnail.png.as_slice());
    let drew = png.is_some_and(|png| !png.is_empty());
    finish_fig(
        message,
        g,
        options,
        png,
        preview_meta_size(drew, options.headless_thumbnail.as_ref()),
        fonts,
    )
}

/// `writeFigFile` with a deferred preview: the records are encoded first, then the preview draws
/// on the layout it settles (`figFileExtras` runs after `encodeMessage`), so the preview's
/// layout pass never reaches the records.
pub(crate) fn write_fig_file_with_archive_with_preview<'a>(
    g: &'a mut Graph,
    options: &Options,
    unread: &[FigUnreadVariable],
    original_archive: Option<&[u8]>,
    shape_text: Option<&'a fig_graph::export::context::ShapeTextFn<'a>>,
    mut preview: Option<&mut PreviewFn<'_>>,
    fonts: &[FontInput],
) -> R<(Vec<u8>, &'static str)> {
    let message = build_fig_message(g, options, unread, original_archive, shape_text)?;
    let png: Option<Vec<u8>> = match preview.as_mut() {
        Some(preview) => preview(g),
        None => options
            .headless_thumbnail
            .as_ref()
            .map(|thumbnail| thumbnail.png.clone()),
    };
    let drew = png.as_deref().is_some_and(|png| !png.is_empty());
    finish_fig(
        message,
        &*g,
        options,
        png.as_deref(),
        preview_meta_size(drew, options.headless_thumbnail.as_ref()),
        fonts,
    )
}

/// `exportFigFile` as the CLI writes a document: the records are encoded first, then the
/// preview draws on the layout it settles (`figFileExtras` runs after `encodeMessage`), so the
/// preview's layout pass never reaches the records.
pub fn export_fig_file_with_preview<'a>(
    g: &'a mut Graph,
    options: &Options,
    shape_text: Option<&'a fig_graph::export::context::ShapeTextFn<'a>>,
    preview: &mut PreviewFn<'_>,
) -> R<(Vec<u8>, &'static str)> {
    write_fig_file_with_archive_with_preview(g, options, &[], None, shape_text, Some(preview), &[])
}

/// A `.fig` preview renderer (`renderFigThumbnailPNG`): the page preview's PNG, drawn on the
/// layout the preview itself settles.
pub type PreviewFn<'a> = dyn FnMut(&mut Graph) -> Option<Vec<u8>> + 'a;

/// `renderFigThumbnail` (`setup.ts:97`): a preview that draws nothing leaves the 1x1 placeholder,
/// whose size and empty region `meta.json` records; one that draws keeps the frame's.
pub(crate) fn preview_meta_size(
    drew: bool,
    thumbnail: Option<&HeadlessThumbnail>,
) -> Option<([f64; 2], [f64; 4])> {
    if drew {
        thumbnail.map(|thumbnail| (thumbnail.size, thumbnail.region))
    } else {
        Some(([1.0, 1.0], [0.0, 0.0, 0.0, 0.0]))
    }
}

/// What a `.fig` write holds after `encodeMessage`: the schema, the encoded records and the
/// images beside them.
struct FigMessage {
    schema_deflated: Vec<u8>,
    kiwi_data: Vec<u8>,
    images: Vec<(String, Vec<u8>)>,
}

fn build_fig_message<'a>(
    g: &'a Graph,
    options: &Options,
    unread: &[FigUnreadVariable],
    original_archive: Option<&[u8]>,
    shape_text: Option<&'a fig_graph::export::context::ShapeTextFn<'a>>,
) -> R<FigMessage> {
    if needs_shaping(g) && options.headless_thumbnail.is_none() && shape_text.is_none() {
        return Err(unported("text the writer shapes with CanvasKit"));
    }
    let setup_opts = SetupOptions {
        unread_variables: unread,
        font_digest_map: options.font_digest_map.clone(),
        ..SetupOptions::default()
    };
    let mut setup = Setup::prepare_with(g, &setup_opts)?.with_shaper(shape_text);
    // exportSchema(graph): a document opened from a file keeps that file's schema.
    let (schema, schema_deflated) = match &g.fig_schema_deflated {
        Some(deflated) => {
            let inflated = fig_kiwi::container::inflate_chunk(
                deflated,
                &fig_kiwi::container::FIG_DATA_LIMITS,
            )?;
            (kiwi::decode_binary_schema(&inflated)?, deflated.clone())
        }
        None => (
            fig_kiwi::write::default_schema()?,
            fflate::deflate_sync(fig_kiwi::write::default_schema_bytes()),
        ),
    };
    let encoder = kiwi::Encoder::new(&schema)?;

    let mut changes: Vec<JsObject> = vec![setup.document_nc.clone()];
    changes.extend(setup.canvases.iter().map(|entry| entry.nc.clone()));
    // appendInternalResources: shared styles and variables.
    if let Some(internal) = setup.internal_canvas {
        let styles: Vec<&SceneNode> = g
            .nodes()
            .filter(|node| node.shared_style_type.value().is_some_and(Option::is_some))
            .collect();
        let written = count_canvas_children(&changes, internal);
        assign_shared_style_guids(
            &styles,
            &mut setup.local_id,
            &mut setup.node_id_to_guid,
            &mut setup.assigned,
        );
        for (index, style) in styles.iter().enumerate() {
            let mut slots = Vec::new();
            changes.extend(setup.node_records(style, internal, written + index, &mut slots)?);
        }
        if !g.vars().collections().is_empty() {
            append_variable_node_changes(
                g,
                &mut changes,
                internal,
                &setup.var_id_to_guid,
                &setup.mode_id_to_guid,
                written + styles.len(),
            )?;
        }
    }

    let order: Vec<usize> = (0..setup.canvases.len())
        .filter(|i| setup.canvases[*i].internal_only)
        .chain((0..setup.canvases.len()).filter(|i| !setup.canvases[*i].internal_only))
        .collect();
    let mut slot_records: Vec<JsObject> = Vec::new();
    for index in order {
        let (Some(page), guid) = (
            setup.canvases[index].page.clone(),
            setup.canvases[index].guid,
        ) else {
            continue;
        };
        let children: Vec<SceneNode> = g
            .get_children(&page)
            .iter()
            .filter_map(|id| g.node(id))
            .filter(|child| {
                !is_internal_only(child)
                    && child.shared_style_type.value().is_none_or(Option::is_none)
            })
            .cloned()
            .collect();
        let base = count_canvas_children(&changes, guid);
        for (i, child) in children.iter().enumerate() {
            changes.extend(setup.node_records(child, guid, base + i, &mut slot_records)?);
        }
    }
    if let Some(internal) = setup.internal_canvas {
        let first = count_canvas_children(&changes, internal);
        place_slot_content(&mut slot_records, internal, first)?;
        changes.extend(slot_records);
    }

    let image_names = name_images_for_figma(&mut changes, &g.images);
    let message = node_changes_message(changes, &setup.blobs);
    let mut kiwi_data = encoder.encode("Message", &message)?;
    if !unread.is_empty()
        && let Some(original) = original_archive
    {
        let parts = fig_kiwi::archive::read_fig_archive_parts(original)?;
        let ids: Vec<String> = unread
            .iter()
            .filter_map(|u| {
                u.record
                    .get("guid")
                    .and_then(|v| match v {
                        JsValue::Object(o) => Guid::from_js_object(o),
                        _ => None,
                    })
                    .map(|g| key_of(&g))
            })
            .collect();
        let chunks = fig_record_bytes(&parts.schema_deflated, &parts.data_raw, &ids)?;
        kiwi_data = append_fig_record_bytes(&parts.schema_deflated, &kiwi_data, &chunks)?;
    }
    Ok(FigMessage {
        schema_deflated,
        kiwi_data,
        images: fig_image_entries(&g.images, &image_names),
    })
}

/// `size` overrides the thumbnail size and region `meta.json` records; `None` takes the write's
/// headless thumbnail.
fn finish_fig(
    message: FigMessage,
    g: &Graph,
    options: &Options,
    thumbnail_png: Option<&[u8]>,
    size: Option<([f64; 2], [f64; 4])>,
    fonts: &[FontInput],
) -> R<(Vec<u8>, &'static str)> {
    let fonts = fig_font_entries(fonts);
    let fonts_json = fig_fonts_manifest(&fonts);
    let (meta, level, board) = fig_extras_meta(g, options, size)?;
    let bytes = write_fig_archive(&ArchiveInput {
        schema_deflated: &message.schema_deflated,
        kiwi_data: &message.kiwi_data,
        thumbnail_png: thumbnail_png
            .filter(|png| !png.is_empty())
            .unwrap_or(&THUMBNAIL_1X1),
        meta_json: &meta,
        images: message.images,
        fonts: fonts
            .into_iter()
            .map(|entry| (entry.name, entry.data))
            .collect(),
        fonts_json: Some(&fonts_json),
        fig_kiwi_version: g.fig_kiwi_version,
        level,
        kind: if board { Kind::Board } else { Kind::Design },
    })?;
    Ok((bytes, if board { "jam" } else { "fig" }))
}

/// Shared `meta.json`, compression level, and `board` flag for both fresh and patched writes.
pub(crate) fn fig_extras_meta(
    g: &Graph,
    options: &Options,
    thumbnail: Option<([f64; 2], [f64; 4])>,
) -> R<(String, i32, bool)> {
    let page_id = options.thumbnail_page_id.clone().or_else(|| {
        let pages: Vec<(JsString, JsString)> = g
            .get_pages(false)
            .into_iter()
            .map(|id| {
                let name = g
                    .node(&id)
                    .and_then(|p| p.name.value().cloned())
                    .unwrap_or_default();
                (id, name)
            })
            .collect();
        fig::thumbnail_page_id(&pages)
    });
    let color = page_color(page_id.as_ref().and_then(|id| g.node(id)))?;
    let name = options
        .document_name
        .as_ref()
        .filter(|name| !name.0.is_empty())
        .map_or_else(|| UNTITLED_FILE_NAME.to_owned(), |name| name.to_string());
    let (size, region) = thumbnail
        .or_else(|| {
            options
                .headless_thumbnail
                .as_ref()
                .map(|thumbnail| (thumbnail.size, thumbnail.region))
        })
        .unwrap_or(([1.0, 1.0], [0.0, 0.0, 0.0, 0.0]));
    let meta = meta_json_sized(&name, color, size, region);
    let board = g.document_kind.to_string() == "board";
    let level = fig::compression_level(g) as i32;
    Ok((meta, level, board))
}

/// `assignSharedStyleGuids(styles, counter, nodeIdToGuid, assigned)`.
pub(super) fn assign_shared_style_guids(
    styles: &[&SceneNode],
    counter: &mut f64,
    node_id_to_guid: &mut IndexMap<JsString, Guid>,
    assigned: &mut HashSet<String>,
) {
    for style in styles {
        let id = node_id(style);
        if node_id_to_guid.contains_key(&id) {
            continue;
        }
        let imported = style
            .source
            .value()
            .and_then(|s| s.id.as_ref())
            .and_then(|s| parse_guid_or_null(&s.to_string()));
        if let Some(guid) = imported
            && !assigned.contains(&key_of(&guid))
        {
            node_id_to_guid.insert(id, guid);
            assigned.insert(key_of(&guid));
            continue;
        }
        let guid = loop {
            let guid = Guid {
                session_id: 1.0,
                local_id: *counter,
            };
            *counter += 1.0;
            if !assigned.contains(&key_of(&guid)) {
                break guid;
            }
        };
        node_id_to_guid.insert(id, guid);
        assigned.insert(key_of(&guid));
    }
}

#[allow(dead_code)]
fn unused(_: &PluginDataEntry) {}

// --- Variable export (`packages/core/src/io/formats/fig/export/variables.ts`) ------------------

fn rest_field<'a>(rest: &'a [(JsString, JsValue)], key: &str) -> Option<&'a JsValue> {
    let want: Vec<u16> = key.encode_utf16().collect();
    rest.iter().find(|(k, _)| k.0 == want).map(|(_, v)| v)
}

pub(super) fn rest_string(rest: &[(JsString, JsValue)], key: &str) -> Option<JsString> {
    match rest_field(rest, key) {
        Some(JsValue::String(u)) => Some(JsString(u.clone())),
        _ => None,
    }
}

fn safe_color_obj(color: &Color) -> JsObject {
    let f = |v: f64, fallback: f64| if v.is_finite() { v } else { fallback };
    obj([
        ("r", n(f(color.r, 0.0))),
        ("g", n(f(color.g, 0.0))),
        ("b", n(f(color.b, 0.0))),
        ("a", n(f(color.a, 1.0))),
    ])
}

fn figma_formula_function(op: &str) -> Option<&'static str> {
    Some(match op {
        "add" => "ADDITION",
        "subtract" => "SUBTRACTION",
        "multiply" => "MULTIPLY",
        "divide" => "DIVIDE",
        "negate" => "NEGATE",
        "equal" => "EQUALS",
        "notEqual" => "NOT_EQUAL",
        "less" => "LESS_THAN",
        "lessOrEqual" => "LESS_THAN_OR_EQUAL",
        "greater" => "GREATER_THAN",
        "greaterOrEqual" => "GREATER_THAN_OR_EQUAL",
        "and" => "AND",
        "or" => "OR",
        "not" => "NOT",
        "text" => "STRINGIFY",
        "truthy" => "IS_TRUTHY",
        "if" => "TERNARY",
        _ => return None,
    })
}

fn formula_to_kiwi(g: &Graph, node: &FormulaNode, ids: &IndexMap<JsString, Guid>) -> R<JsObject> {
    match node {
        FormulaNode::Lit(lit) => match lit {
            Literal::Num(v) => {
                variable_value_to_kiwi(g, &VarValue::Num(*v), VarType::Float, ids, None)
            }
            Literal::Str(v) => {
                variable_value_to_kiwi(g, &VarValue::Str(v.clone()), VarType::String, ids, None)
            }
            Literal::Bool(v) => {
                variable_value_to_kiwi(g, &VarValue::Bool(*v), VarType::Boolean, ids, None)
            }
            Literal::Color(v) => {
                variable_value_to_kiwi(g, &VarValue::Color(v.clone()), VarType::Color, ids, None)
            }
        },
        FormulaNode::Alias(id) => {
            let var_type = g
                .vars()
                .variables()
                .get(id)
                .map(|v| v.type_)
                .ok_or_else(|| "Error: Formula references a missing variable".to_owned())?;
            variable_value_to_kiwi(g, &VarValue::Alias(id.clone()), var_type, ids, None)
        }
        FormulaNode::Op { operator, operands } => {
            let mut args = Vec::with_capacity(operands.len());
            for operand in operands {
                args.push(JsValue::Object(formula_to_kiwi(g, operand, ids)?));
            }
            let inferred =
                infer_type(node, &|id| g.vars().variables().get(id).map(|v| v.type_))?
                    .ok_or_else(|| "Error: Formula references a missing variable".to_owned())?;
            let op_str = operator.to_string();
            let func = figma_formula_function(&op_str)
                .ok_or_else(|| format!("Error: Unknown formula operator {op_str}"))?;
            Ok(obj([
                ("dataType", s("EXPRESSION")),
                ("resolvedDataType", s(inferred.as_str())),
                (
                    "value",
                    JsValue::Object(obj([(
                        "expressionValue",
                        JsValue::Object(obj([
                            ("expressionFunction", s(func)),
                            ("expressionArguments", JsValue::Array(args)),
                        ])),
                    )])),
                ),
            ]))
        }
    }
}

struct UnsupportedRefCtx<'a> {
    g: &'a Graph,
    ids: &'a IndexMap<JsString, Guid>,
    modes: Option<&'a IndexMap<JsString, Guid>>,
    references: &'a [Option<JsString>],
    mode_refs: &'a [JsString],
    alias_idx: usize,
    mode_idx: usize,
}

fn map_unsupported_refs(entry: &mut JsObject, ctx: &mut UnsupportedRefCtx<'_>) {
    let Some(JsValue::Object(mut val)) = entry.get("value").cloned() else {
        return;
    };
    if val.get("alias").is_some() {
        let i = ctx.alias_idx;
        ctx.alias_idx += 1;
        if let Some(Some(id)) = ctx.references.get(i)
            && ctx.g.vars().variables().contains_key(id)
        {
            val.insert(
                "alias",
                JsValue::Object(variable_alias_kiwi(ctx.g, id, ctx.ids)),
            );
        }
    }
    if let Some(JsValue::Object(mut ev)) = val.get("expressionValue").cloned()
        && let Some(JsValue::Array(mut args)) = ev.get("expressionArguments").cloned()
    {
        for item in &mut args {
            if let JsValue::Object(o) = item {
                map_unsupported_refs(o, ctx);
            }
        }
        ev.insert("expressionArguments", JsValue::Array(args));
        val.insert("expressionValue", JsValue::Object(ev));
    }
    if let Some(JsValue::Object(mut cav)) = val.get("colorArrayValue").cloned()
        && let Some(JsValue::Array(mut colors)) = cav.get("colors").cloned()
    {
        for item in &mut colors {
            if let JsValue::Object(o) = item {
                map_unsupported_refs(o, ctx);
            }
        }
        cav.insert("colors", JsValue::Array(colors));
        val.insert("colorArrayValue", JsValue::Object(cav));
    }
    if let Some(JsValue::Object(mut fsv)) = val.get("fontStyleValue").cloned() {
        for key in ["asString", "asFloat", "asVariations"] {
            if let Some(JsValue::Object(mut o)) = fsv.get(key).cloned() {
                map_unsupported_refs(&mut o, ctx);
                fsv.insert(key, JsValue::Object(o));
            }
        }
        val.insert("fontStyleValue", JsValue::Object(fsv));
    }
    if let Some(JsValue::Object(mut mv)) = val.get("mapValue").cloned()
        && let Some(JsValue::Array(mut values)) = mv.get("values").cloned()
    {
        for item in &mut values {
            if let JsValue::Object(o) = item {
                if o.get("guidKey").is_some() {
                    let mi = ctx.mode_idx;
                    ctx.mode_idx += 1;
                    if let Some(mode_id) = ctx.mode_refs.get(mi)
                        && let Some(guid) = ctx.modes.and_then(|m| m.get(mode_id))
                    {
                        o.insert("guidKey", guid_value(*guid));
                    }
                }
                if let Some(JsValue::Object(mut inner)) = o.get("value").cloned() {
                    map_unsupported_refs(&mut inner, ctx);
                    o.insert("value", JsValue::Object(inner));
                }
            }
        }
        mv.insert("values", JsValue::Array(values));
        val.insert("mapValue", JsValue::Object(mv));
    }
    entry.insert("value", JsValue::Object(val));
}

fn variable_value_to_kiwi(
    g: &Graph,
    value: &VarValue,
    var_type: VarType,
    ids: &IndexMap<JsString, Guid>,
    modes: Option<&IndexMap<JsString, Guid>>,
) -> R<JsObject> {
    match value {
        VarValue::Unsupported {
            value: raw,
            references,
            modes: mode_refs,
            ..
        } => {
            let JsValue::Object(mut data) = raw.clone() else {
                return Err("Error: Invalid unsupported variable expression".into());
            };
            let is_expr = matches!(data.get("dataType"), Some(JsValue::String(u)) if u == &"EXPRESSION".encode_utf16().collect::<Vec<u16>>());
            let has_ev = matches!(
                data.get("value"),
                Some(JsValue::Object(v)) if matches!(v.get("expressionValue"), Some(JsValue::Object(_)))
            );
            if !is_expr || !has_ev {
                return Err("Error: Invalid unsupported variable expression".into());
            }
            let mut ctx = UnsupportedRefCtx {
                g,
                ids,
                modes,
                references,
                mode_refs,
                alias_idx: 0,
                mode_idx: 0,
            };
            map_unsupported_refs(&mut data, &mut ctx);
            Ok(data)
        }
        VarValue::Formula { type_, node } => {
            if *type_ != var_type {
                return Err("Error: Formula type does not match variable type".into());
            }
            formula_to_kiwi(g, node, ids)
        }
        VarValue::Compose { color, opacity } => {
            if var_type != VarType::Color {
                return Err("Error: Color expression requires a color variable".into());
            }
            let c_val = match color {
                Operand::Value(c) => VarValue::Color(c.clone()),
                Operand::Alias(id) => VarValue::Alias(id.clone()),
            };
            let o_val = match opacity {
                Operand::Value(v) => VarValue::Num(*v),
                Operand::Alias(id) => VarValue::Alias(id.clone()),
            };
            Ok(obj([
                ("dataType", s("EXPRESSION")),
                ("resolvedDataType", s("COLOR")),
                (
                    "value",
                    JsValue::Object(obj([(
                        "expressionValue",
                        JsValue::Object(obj([
                            ("expressionFunction", s("COMPOSE_COLOR")),
                            (
                                "expressionArguments",
                                JsValue::Array(vec![
                                    JsValue::Object(variable_value_to_kiwi(
                                        g,
                                        &c_val,
                                        VarType::Color,
                                        ids,
                                        None,
                                    )?),
                                    JsValue::Object(variable_value_to_kiwi(
                                        g,
                                        &o_val,
                                        VarType::Float,
                                        ids,
                                        None,
                                    )?),
                                ]),
                            ),
                        ])),
                    )])),
                ),
            ]))
        }
        VarValue::Alias(alias_id) => Ok(obj([
            (
                "value",
                JsValue::Object(obj([(
                    "alias",
                    JsValue::Object(variable_alias_kiwi(g, alias_id, ids)),
                )])),
            ),
            ("dataType", s("ALIAS")),
            ("resolvedDataType", s(var_type.as_str())),
        ])),
        VarValue::Color(c) if var_type == VarType::Color => Ok(obj([
            (
                "value",
                JsValue::Object(obj([("colorValue", JsValue::Object(safe_color_obj(c)))])),
            ),
            ("dataType", s("COLOR")),
            ("resolvedDataType", s("COLOR")),
        ])),
        other => match var_type {
            VarType::Boolean => {
                let b = match other {
                    VarValue::Bool(b) => *b,
                    VarValue::Num(v) => *v != 0.0 && !v.is_nan(),
                    VarValue::Str(u) => !u.0.is_empty(),
                    VarValue::Undefined => false,
                    _ => true,
                };
                Ok(obj([
                    (
                        "value",
                        JsValue::Object(obj([("boolValue", JsValue::Bool(b))])),
                    ),
                    ("dataType", s("BOOLEAN")),
                    ("resolvedDataType", s("BOOLEAN")),
                ]))
            }
            VarType::String => {
                let text = match other {
                    VarValue::Str(u) => JsValue::String(u.0.clone()),
                    VarValue::Num(v) => JsValue::String(number_text(*v)),
                    VarValue::Bool(b) => s(if *b { "true" } else { "false" }),
                    _ => s(""),
                };
                Ok(obj([
                    ("value", JsValue::Object(obj([("textValue", text)]))),
                    ("dataType", s("STRING")),
                    ("resolvedDataType", s("STRING")),
                ]))
            }
            _ => {
                let num = match other {
                    VarValue::Num(v) => *v,
                    VarValue::Bool(b) => {
                        if *b {
                            1.0
                        } else {
                            0.0
                        }
                    }
                    VarValue::Undefined => f64::NAN,
                    _ => 0.0,
                };
                Ok(obj([
                    ("value", JsValue::Object(obj([("floatValue", n(num))]))),
                    ("dataType", s("FLOAT")),
                    ("resolvedDataType", s("FLOAT")),
                ]))
            }
        },
    }
}

fn mode_sort_positions(modes: &[Mode]) -> R<Vec<(&Mode, Vec<u16>)>> {
    let any_pos = modes
        .iter()
        .any(|m| matches!(&m.sort_position, Field::Value(p) if !p.0.is_empty()));
    if !any_pos {
        let mut out = Vec::with_capacity(modes.len());
        for (index, mode) in modes.iter().enumerate() {
            let pos = sg_order_keys::fractional_position(index as f64)?;
            out.push((mode, pos.encode_utf16().collect()));
        }
        return Ok(out);
    }
    let mut last: Option<Vec<u16>> = None;
    for mode in modes {
        if let Field::Value(p) = &mode.sort_position
            && !p.0.is_empty()
            && last.as_ref().is_none_or(|h| p.0.as_slice() > h.as_slice())
        {
            last = Some(p.0.clone());
        }
    }
    let mut out = Vec::with_capacity(modes.len());
    for mode in modes {
        if let Field::Value(p) = &mode.sort_position
            && !p.0.is_empty()
        {
            out.push((mode, p.0.clone()));
        } else {
            let next = sg_order_keys::key_between(last.as_deref(), None)
                .ok_or_else(|| "Error: failed to compute mode order key".to_owned())?;
            last = Some(next.clone());
            out.push((mode, next));
        }
    }
    Ok(out)
}

fn extract_raw_plugin_data(rest: &[(JsString, JsValue)]) -> Vec<(String, String, String)> {
    let Some(JsValue::Array(items)) = rest_field(rest, "pluginData") else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for item in items {
        let JsValue::Object(o) = item else {
            continue;
        };
        let get = |k: &str| match o.get(k) {
            Some(JsValue::String(u)) => Some(String::from_utf16_lossy(u)),
            _ => None,
        };
        if let (Some(pid), Some(key), Some(val)) = (get("pluginId"), get("key"), get("value")) {
            let is_token_key = (pid == "pairdraw" || pid == "open-pencil")
                && matches!(key.as_str(), "token" | "modeConditions" | "modeAttribute");
            if !is_token_key {
                out.push((pid, key, val));
            }
        }
    }
    out
}

fn plugin_data_entries_to_kiwi(entries: Vec<(String, String, String)>) -> Option<JsValue> {
    if entries.is_empty() {
        return None;
    }
    // mergePluginData deduplicates by (pluginId, key), last wins, preserving first-seen order.
    let mut merged: IndexMap<(String, String), String> = IndexMap::new();
    for (pid, key, val) in entries {
        merged.insert((pid, key), val);
    }
    Some(JsValue::Array(
        merged
            .into_iter()
            .map(|((pid, key), val)| {
                JsValue::Object(obj([
                    ("pluginID", s(&pid)),
                    ("key", s(&key)),
                    ("value", s(&val)),
                ]))
            })
            .collect(),
    ))
}

fn collection_plugin_data(
    collection: &Collection,
    mode_key: &dyn Fn(&JsString) -> String,
) -> Option<JsValue> {
    let mut entries = extract_raw_plugin_data(&collection.rest);
    let mut cond_entries: Vec<(Vec<u16>, js_json::Json)> = Vec::new();
    for mode in &collection.modes {
        if let Field::Value(cond) = &mode.condition
            && !cond.0.is_empty()
        {
            cond_entries.push((
                mode_key(&mode.mode_id).encode_utf16().collect(),
                js_json::Json::Str(cond.0.clone()),
            ));
        }
    }
    if !cond_entries.is_empty() {
        let json = String::from_utf16_lossy(&js_json::stringify(&js_json::Json::Obj(cond_entries)));
        entries.push(("pairdraw".into(), "modeConditions".into(), json));
    }
    if let Some(attr) = rest_string(&collection.rest, "modeAttribute")
        && !attr.0.is_empty()
    {
        let json = String::from_utf16_lossy(&js_json::stringify(&js_json::Json::Str(attr.0)));
        entries.push(("pairdraw".into(), "modeAttribute".into(), json));
    }
    plugin_data_entries_to_kiwi(entries)
}

fn variable_token_plugin_data(
    variable: &Variable,
    mode_key: &dyn Fn(&JsString) -> String,
) -> Option<(String, String, String)> {
    let unit = rest_string(&variable.rest, "unit").filter(|u| !u.0.is_empty());
    let mut expr_entries: Vec<(Vec<u16>, js_json::Json)> = Vec::new();
    if let Some(JsValue::Object(exprs)) = rest_field(&variable.rest, "expressions") {
        for (mode_u16, val) in exprs.iter() {
            let mapped = mode_key(&JsString(mode_u16.to_vec()));
            if let Ok(json_val) = js_value_to_json(val) {
                expr_entries.push((mapped.encode_utf16().collect(), json_val));
            }
        }
    }
    if unit.is_none() && expr_entries.is_empty() {
        return None;
    }
    let mut stored: Vec<(Vec<u16>, js_json::Json)> = Vec::new();
    if let Some(u) = unit {
        stored.push(("unit".encode_utf16().collect(), js_json::Json::Str(u.0)));
    }
    if !expr_entries.is_empty() {
        stored.push((
            "expressions".encode_utf16().collect(),
            js_json::Json::Obj(expr_entries),
        ));
    }
    let json = String::from_utf16_lossy(&js_json::stringify(&js_json::Json::Obj(stored)));
    Some(("pairdraw".into(), "token".into(), json))
}

fn js_value_to_json(value: &JsValue) -> R<js_json::Json> {
    Ok(match value {
        JsValue::Null | JsValue::Undefined => js_json::Json::Null,
        JsValue::Bool(b) => js_json::Json::Bool(*b),
        JsValue::Number(v) => js_json::Json::Num(*v),
        JsValue::String(u) => js_json::Json::Str(u.clone()),
        JsValue::Array(items) => {
            let mut out = Vec::with_capacity(items.len());
            for item in items {
                out.push(js_value_to_json(item)?);
            }
            js_json::Json::Arr(out)
        }
        JsValue::Object(o) => {
            let mut out = Vec::new();
            for (k, v) in o.iter() {
                if !matches!(v, JsValue::Undefined) {
                    out.push((k.to_vec(), js_value_to_json(v)?));
                }
            }
            js_json::Json::Obj(out)
        }
        _ => js_json::Json::Null,
    })
}

/// `appendVariableNodeChanges` (`packages/core/src/io/formats/fig/export/variables.ts:245`).
pub(crate) fn append_variable_node_changes(
    g: &Graph,
    changes: &mut Vec<JsObject>,
    parent: Guid,
    ids: &IndexMap<JsString, Guid>,
    modes: &IndexMap<JsString, Guid>,
    mut position_index: usize,
) -> R<()> {
    let mut next_position = || -> R<JsValue> {
        let pos = sg_order_keys::fractional_position(position_index as f64)?;
        position_index += 1;
        Ok(s(&pos))
    };
    let mode_key = |mode_id: &JsString| -> String {
        let guid = modes
            .get(mode_id)
            .copied()
            .unwrap_or_else(|| string_to_guid(&mode_id.to_string()));
        key_of(&guid)
    };
    for collection in g.vars().collections().values() {
        let guid = ids
            .get(&collection.id)
            .copied()
            .unwrap_or_else(|| string_to_guid(&collection.id.to_string()));
        let sorted_modes = mode_sort_positions(&collection.modes)?;
        let mode_entries: Vec<JsValue> = sorted_modes
            .into_iter()
            .map(|(mode, sort_pos)| {
                let m_guid = modes
                    .get(&mode.mode_id)
                    .copied()
                    .unwrap_or_else(|| string_to_guid(&mode.mode_id.to_string()));
                JsValue::Object(obj([
                    ("id", guid_value(m_guid)),
                    ("name", JsValue::String(mode.name.0.clone())),
                    ("sortPosition", JsValue::String(sort_pos)),
                ]))
            })
            .collect();
        let mut set_nc = obj([
            ("guid", guid_value(guid)),
            (
                "parentIndex",
                JsValue::Object(obj([
                    ("guid", guid_value(parent)),
                    ("position", next_position()?),
                ])),
            ),
            ("type", s("VARIABLE_SET")),
            ("name", JsValue::String(collection.name.0.clone())),
            ("phase", s("CREATED")),
            ("strokeAlign", s("CENTER")),
            ("strokeJoin", s("BEVEL")),
            ("variableSetModes", JsValue::Array(mode_entries)),
        ]);
        if let Some(pd) = collection_plugin_data(collection, &mode_key) {
            set_nc.insert("pluginData", pd);
        }
        if let Some(k) = rest_string(&collection.rest, "key") {
            set_nc.insert("key", JsValue::String(k.0));
        }
        if let Some(v) = rest_string(&collection.rest, "version") {
            set_nc.insert("version", JsValue::String(v.0));
        }
        if collection.is_deleted() {
            set_nc.insert("isSoftDeleted", JsValue::Bool(true));
        }
        changes.push(set_nc);

        let mut var_ids: Vec<JsString> = collection.variable_ids.clone();
        var_ids.extend(g.deleted_variables_of(&collection.id));
        for var_id in var_ids {
            let Some(variable) = g.vars().variables().get(&var_id) else {
                continue;
            };
            let var_guid = ids
                .get(&variable.id)
                .copied()
                .unwrap_or_else(|| string_to_guid(&variable.id.to_string()));
            let var_set_id = if let Some(col_key) = rest_string(&collection.rest, "key") {
                let mut asset = obj([("key", JsValue::String(col_key.0))]);
                if let Some(col_ver) = rest_string(&collection.rest, "version") {
                    asset.insert("version", JsValue::String(col_ver.0));
                }
                obj([("assetRef", JsValue::Object(asset))])
            } else {
                obj([("guid", guid_value(guid))])
            };
            let mut data_entries: Vec<JsValue> = Vec::new();
            for (mode_id, value) in &variable.values_by_mode.0 {
                let m_guid = modes
                    .get(mode_id)
                    .copied()
                    .unwrap_or_else(|| string_to_guid(&mode_id.to_string()));
                let var_data = variable_value_to_kiwi(g, value, variable.type_, ids, Some(modes))?;
                data_entries.push(JsValue::Object(obj([
                    ("modeID", guid_value(m_guid)),
                    ("variableData", JsValue::Object(var_data)),
                ])));
            }
            let mut var_nc = obj([
                ("guid", guid_value(var_guid)),
                (
                    "parentIndex",
                    JsValue::Object(obj([
                        ("guid", guid_value(parent)),
                        ("position", next_position()?),
                    ])),
                ),
                ("type", s("VARIABLE")),
                ("name", JsValue::String(variable.name.0.clone())),
                ("phase", s("CREATED")),
                ("strokeAlign", s("CENTER")),
                ("strokeJoin", s("BEVEL")),
                ("variableSetID", JsValue::Object(var_set_id)),
                ("variableResolvedType", s(variable.type_.as_str())),
                (
                    "variableDataValues",
                    JsValue::Object(obj([("entries", JsValue::Array(data_entries))])),
                ),
                (
                    "isPublishable",
                    JsValue::Bool(!variable.hidden_from_publishing),
                ),
            ]);
            let scopes = match rest_field(&variable.rest, "scopes") {
                Some(JsValue::Array(arr)) if !arr.is_empty() => arr.clone(),
                _ => vec![s("ALL_SCOPES")],
            };
            var_nc.insert("variableScopes", JsValue::Array(scopes));
            let mut pd_entries = extract_raw_plugin_data(&variable.rest);
            if let Some(tok) = variable_token_plugin_data(variable, &mode_key) {
                pd_entries.push(tok);
            }
            if let Some(pd) = plugin_data_entries_to_kiwi(pd_entries) {
                var_nc.insert("pluginData", pd);
            }
            if !variable.description.0.is_empty() {
                var_nc.insert(
                    "description",
                    JsValue::String(variable.description.0.clone()),
                );
                var_nc.insert(
                    "symbolDescription",
                    JsValue::String(variable.description.0.clone()),
                );
            }
            if let Some(JsValue::Object(cs)) = rest_field(&variable.rest, "codeSyntax") {
                let mut cs_entries = Vec::new();
                for (platform, val) in cs.iter() {
                    if let JsValue::String(v) = val
                        && !v.is_empty()
                    {
                        cs_entries.push(JsValue::Object(obj([
                            ("platform", JsValue::String(platform.to_vec())),
                            ("value", JsValue::String(v.clone())),
                        ])));
                    }
                }
                if !cs_entries.is_empty() {
                    var_nc.insert(
                        "codeSyntax",
                        JsValue::Object(obj([("entries", JsValue::Array(cs_entries))])),
                    );
                }
            }
            if let Some(k) = rest_string(&variable.rest, "key") {
                var_nc.insert("key", JsValue::String(k.0));
            }
            if let Some(v) = rest_string(&variable.rest, "version") {
                var_nc.insert("version", JsValue::String(v.0));
            }
            if variable.is_deleted() {
                var_nc.insert("isSoftDeleted", JsValue::Bool(true));
            }
            changes.push(var_nc);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{HeadlessThumbnail, Options, fig_extras_meta, preview_meta_size};
    use crate::e9::pen_io::fresh_pen_graph;

    #[test]
    fn a_failed_preview_records_the_placeholder_size() {
        let graph = fresh_pen_graph().expect("graph");
        let options = Options {
            document_name: None,
            thumbnail_page_id: None,
            headless_thumbnail: Some(HeadlessThumbnail {
                png: vec![1],
                size: [512.0, 256.0],
                region: [0.0, 0.0, 520.0, 240.0],
            }),
            font_digest_map: None,
        };
        // `renderFigThumbnail` (`setup.ts:97`): a render that throws or draws nothing writes the
        // 1x1 placeholder and its empty region, not the frame the preview would have shown.
        let (meta, _, _) = fig_extras_meta(
            &graph,
            &options,
            preview_meta_size(false, options.headless_thumbnail.as_ref()),
        )
        .expect("meta");
        assert!(
            meta.contains("\"thumbnail_size\":{\"width\":1,\"height\":1}"),
            "{meta}"
        );
        assert!(
            meta.contains("\"render_coordinates\":{\"x\":0,\"y\":0,\"width\":0,\"height\":0}"),
            "{meta}"
        );
        let (meta, _, _) = fig_extras_meta(
            &graph,
            &options,
            preview_meta_size(true, options.headless_thumbnail.as_ref()),
        )
        .expect("meta");
        assert!(
            meta.contains("\"thumbnail_size\":{\"width\":512,\"height\":256}"),
            "{meta}"
        );
    }
}
