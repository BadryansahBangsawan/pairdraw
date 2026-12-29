//! Patched `.fig` export (`packages/core/src/io/formats/fig/export/patch/{index,fields}.ts`),
//! archive change tracking (`packages/core/src/kiwi/fig/session/archive/changes.ts`,
//! `population/client.ts`), and the E9 driver ops (`figOpenPatchable`, `figPatchEdit`,
//! `figPatchSave`, `figRecordPatch`).

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use fig_graph::fonts::{
    FigFontEntry, FontInput, fig_font_entries, fig_fonts_manifest, resolve_fig_fonts,
};
use fig_graph::guid::{Guid, guid_to_string, string_to_guid};
use fig_kiwi::container::Kind;
use fig_patch::{
    FigArchiveRecordInfo, FigEntryListPatch, FigEntryPatch, FigFileEntry, FigFilePayloadParts,
    FigPatchedArchiveInput, FigRecordFieldPatch, FigRecordPatch, Guid as PatchGuid, RecordInfo,
    append_fig_record_bytes, encode_fig_file_payload, entry_path_key,
    fig_archive_component_use_pages, fig_component_use_pages, fig_record_bytes, patch_fig_archive,
    patch_fig_message, patch_fig_records, rename_fig_archive,
};
use fig_session::records::{Contents, Opened, read_archive};
use fig_session::{Checkpoint, Populate, Session};
use indexmap::{IndexMap, IndexSet};
use js_json::Json;
use js_value::{JsObject, JsValue};
use scene_graph::scene::variables::{Collection, Variable};
use scene_graph::scene::{Delivery, Flags, Graph, IdGen, NodeEvent};
use scene_graph::types::{
    Field, JsString, NodeType, SceneNode, Slot, TextBoundVariablesEntry, decode_node_patch,
};
use sg_script::read::{field, invalid, optional_text, text};
use sg_script::{Op, Script};
use sha2::{Digest, Sha256};

use crate::R;

use super::fig_io::{file_of, object, parse_buffer_result, script_error};
use super::fig_write::{
    Options as WriteOptions, Setup, SetupOptions, THUMBNAIL_1X1, append_variable_node_changes,
    fig_extras_meta, fig_image_entries, name_images_for_figma, needs_shaping, place_slot_content,
};

// --- Helpers -----------------------------------------------------------------------------------

fn to_patch_guid(g: Guid) -> PatchGuid {
    PatchGuid {
        session_id: g.session_id,
        local_id: g.local_id,
    }
}

fn js_equal(a: &JsValue, b: &JsValue) -> bool {
    match (a, b) {
        (JsValue::Undefined, JsValue::Undefined) | (JsValue::Null, JsValue::Null) => true,
        (JsValue::Bool(x), JsValue::Bool(y)) => x == y,
        (JsValue::Number(x), JsValue::Number(y)) => (x.is_nan() && y.is_nan()) || (*x == *y),
        (JsValue::String(x), JsValue::String(y)) => x == y,
        (JsValue::BigInt(x), JsValue::BigInt(y)) => x == y,
        (JsValue::Bytes(x), JsValue::Bytes(y)) => x == y,
        (JsValue::Array(xs), JsValue::Array(ys)) => {
            xs.len() == ys.len() && xs.iter().zip(ys.iter()).all(|(x, y)| js_equal(x, y))
        }
        (JsValue::Object(xo), JsValue::Object(yo)) => {
            if xo.len() != yo.len() {
                return false;
            }
            for (k, xv) in xo.iter() {
                let Some(yv) = yo.get(k) else {
                    return false;
                };
                if !js_equal(xv, yv) {
                    return false;
                }
            }
            true
        }
        _ => false,
    }
}

fn without_unset(value: &JsValue) -> JsValue {
    match value {
        JsValue::Array(items) => JsValue::Array(items.iter().map(without_unset).collect()),
        JsValue::Object(o) => {
            let mut out = JsObject::new();
            for (k, v) in o.iter() {
                if !matches!(v, JsValue::Undefined) {
                    out.insert(k, without_unset(v));
                }
            }
            JsValue::Object(out)
        }
        other => other.clone(),
    }
}

fn is_variable_type_str(value: Option<&JsValue>) -> bool {
    match value {
        Some(JsValue::String(u)) => {
            let s = String::from_utf16_lossy(u);
            s == "VARIABLE" || s == "VARIABLE_SET"
        }
        _ => false,
    }
}

fn is_type(record: &JsObject, name: &str) -> bool {
    matches!(record.get("type"), Some(JsValue::String(u)) if String::from_utf16_lossy(u) == name)
}

fn guid_of_record(rec: &JsObject) -> Option<Guid> {
    match rec.get("guid") {
        Some(JsValue::Object(o)) => Guid::from_js_object(o),
        _ => None,
    }
}

/// `isGeneratedFrame` (`scene-graph/src/generated/index.ts`): a connector, sticky note or
/// shape-with-text writes its sublayers on its own record.
fn is_generated_frame(node: &SceneNode) -> bool {
    matches!(
        node.type_.value().copied(),
        Some(NodeType::Connector | NodeType::Sticky | NodeType::ShapeWithText)
    )
}

/// `figCheckpointRecords(checkpoint)` (`packages/fig/src/document/materialize.ts:145`).
pub fn fig_checkpoint_records(checkpoint: &Checkpoint) -> IndexMap<JsString, JsString> {
    let mut records: IndexMap<JsString, JsString> = IndexMap::new();
    for (source_id, graph_id) in &checkpoint.sources {
        records.insert(source_id.clone(), graph_id.clone());
    }
    for (component_id, component) in &checkpoint.components {
        records.insert(component_id.clone(), component.root_id.clone());
        let mut instances: Vec<&[JsString]> = Vec::new();
        for entry in &component.nodes {
            let Some(source_id) = entry.path.last() else {
                continue;
            };
            let in_instance = instances.iter().any(|prefix| {
                prefix.len() < entry.path.len()
                    && prefix
                        .iter()
                        .enumerate()
                        .all(|(i, id)| entry.path.get(i) == Some(id))
            });
            if in_instance {
                continue;
            }
            records.insert(source_id.clone(), entry.node_id.clone());
            if matches!(entry.main_component_id, Some(Some(_)) | None) {
                instances.push(entry.path.as_slice());
            }
        }
    }
    records
}

// --- Archive change tracking (`kiwi/fig/session/archive/changes.ts`) ---------------------------

#[derive(Clone, Debug, PartialEq)]
struct SettingsSnapshot {
    color_space: JsString,
    kind: JsString,
    libraries: Vec<(JsString, JsValue)>,
}

impl SettingsSnapshot {
    fn of(g: &Graph) -> Self {
        Self {
            color_space: g.document_color_space.clone(),
            kind: g.document_kind.clone(),
            libraries: g
                .enabled_libraries
                .iter()
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect(),
        }
    }

    fn matches(&self, other: &Self) -> bool {
        self.color_space == other.color_space
            && self.kind == other.kind
            && self.libraries.len() == other.libraries.len()
            && self
                .libraries
                .iter()
                .zip(other.libraries.iter())
                .all(|((k1, v1), (k2, v2))| k1 == k2 && js_equal(v1, v2))
    }
}

#[derive(Clone, Debug)]
struct CollectionsSnapshot {
    collections: Vec<(JsString, Collection)>,
    active_mode: Vec<(JsString, JsString)>,
}

impl CollectionsSnapshot {
    fn of(g: &Graph) -> Self {
        Self {
            collections: g
                .vars()
                .collections()
                .iter()
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect(),
            active_mode: g
                .vars()
                .active_mode()
                .iter()
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect(),
        }
    }

    fn matches(&self, other: &Self) -> bool {
        if self.active_mode != other.active_mode
            || self.collections.len() != other.collections.len()
        {
            return false;
        }
        self.collections
            .iter()
            .zip(other.collections.iter())
            .all(|((k1, c1), (k2, c2))| k1 == k2 && collections_equal(c1, c2))
    }
}

fn clean_rest(list: &[(JsString, JsValue)]) -> IndexMap<&JsString, JsValue> {
    let mut out = IndexMap::new();
    for (k, v) in list {
        if !matches!(v, JsValue::Undefined) {
            out.insert(k, without_unset(v));
        }
    }
    out
}

fn rest_equal(a: &[(JsString, JsValue)], b: &[(JsString, JsValue)]) -> bool {
    let ma = clean_rest(a);
    let mb = clean_rest(b);
    ma.len() == mb.len()
        && ma
            .iter()
            .all(|(k, va)| mb.get(k).is_some_and(|vb| js_equal(va, vb)))
}

fn field_eq<T: PartialEq>(a: &Field<T>, b: &Field<T>) -> bool {
    match (a, b) {
        (Field::Value(x), Field::Value(y)) => x == y,
        (Field::Absent | Field::Undefined, Field::Absent | Field::Undefined) => true,
        _ => false,
    }
}

fn collections_equal(a: &Collection, b: &Collection) -> bool {
    a.id == b.id
        && a.name == b.name
        && a.default_mode_id == b.default_mode_id
        && a.variable_ids == b.variable_ids
        && field_eq(&a.deleted, &b.deleted)
        && a.modes.len() == b.modes.len()
        && a.modes.iter().zip(b.modes.iter()).all(|(m1, m2)| {
            m1.mode_id == m2.mode_id
                && m1.name == m2.name
                && field_eq(&m1.condition, &m2.condition)
                && field_eq(&m1.sort_position, &m2.sort_position)
        })
        && rest_equal(&a.rest, &b.rest)
}

fn variables_equal(a: &Variable, b: &Variable) -> bool {
    a.id == b.id
        && a.name == b.name
        && a.type_ == b.type_
        && a.collection_id == b.collection_id
        && a.description == b.description
        && a.hidden_from_publishing == b.hidden_from_publishing
        && field_eq(&a.deleted, &b.deleted)
        && a.values_by_mode.0.len() == b.values_by_mode.0.len()
        && a.values_by_mode.0.iter().all(|(k, va)| {
            b.values_by_mode
                .0
                .iter()
                .any(|(kb, vb)| kb == k && va == vb)
        })
        && rest_equal(&a.rest, &b.rest)
}

/// Tracks edits against the archive a `.fig` document was opened from.
pub struct ArchiveTracker {
    pub bytes: Vec<u8>,
    pub info: FigArchiveRecordInfo,
    pub original_valid: bool,
    observer_id: u64,
    touched: IndexSet<JsString>,
    before: IndexMap<JsString, SceneNode>,
    created: HashSet<JsString>,
    loaded_after_edits: HashSet<JsString>,
    resource_ids: HashSet<String>,
    variables: IndexMap<JsString, Variable>,
    collections: CollectionsSnapshot,
    settings: SettingsSnapshot,
    /// Pages loaded from the archive so far (by source page id).
    pub complete: bool,
    /// The fonts the document carries now (`documentFontsOf(graph)`), which a save adds to the
    /// archive's.
    pub fonts: Vec<FontInput>,
}

impl ArchiveTracker {
    pub fn attach(
        g: &mut Graph,
        bytes: Vec<u8>,
        info: FigArchiveRecordInfo,
        complete: bool,
    ) -> Self {
        g.drain();
        let observer_id = g.observe_node_changes();
        let mut resource_ids = HashSet::new();
        for id in g.vars().variables().keys() {
            resource_ids.insert(id.to_string());
        }
        for (id, col) in g.vars().collections() {
            resource_ids.insert(id.to_string());
            for mode in &col.modes {
                resource_ids.insert(mode.mode_id.to_string());
            }
        }
        let variables: IndexMap<JsString, Variable> = g
            .vars()
            .variables()
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        let collections = CollectionsSnapshot::of(g);
        let settings = SettingsSnapshot::of(g);
        Self {
            bytes,
            info,
            original_valid: true,
            observer_id,
            touched: IndexSet::new(),
            before: IndexMap::new(),
            created: HashSet::new(),
            loaded_after_edits: HashSet::new(),
            resource_ids,
            variables,
            collections,
            settings,
            complete,
            fonts: Vec::new(),
        }
    }

    /// Whether the graph may hold edits made since the file loaded (`watchGraphEdits`).
    pub fn edited(&self) -> bool {
        !self.before.is_empty() || !self.created.is_empty()
    }

    /// Process all pending graph events into the tracker.
    pub fn drain_events(&mut self, g: &mut Graph) {
        let deliveries = g.drain();
        for (delivery, flags) in deliveries {
            self.process(&delivery, flags);
        }
    }

    /// Processes deliveries drained from the graph's journal by the caller.
    pub fn record_events(&mut self, deliveries: &[(Delivery, Flags)]) {
        for (delivery, flags) in deliveries {
            self.process(delivery, *flags);
        }
    }

    /// Takes one delivery of the graph.
    pub fn process(&mut self, delivery: &Delivery, flags: Flags) {
        let edits = !flags.imported_state && !flags.derived_layout;
        match delivery {
            Delivery::Before { observer, node } if *observer == self.observer_id => {
                if !edits {
                    return;
                }
                let Some(id) = node.id.value() else {
                    return;
                };
                if !self.created.contains(id) && !self.before.contains_key(id) {
                    self.before.insert(id.clone(), (**node).clone());
                }
            }
            Delivery::ObserverCreated { observer, id } if *observer == self.observer_id => {
                let Some(id) = id.value() else {
                    return;
                };
                if edits {
                    self.created.insert(id.clone());
                } else if !self.touched.is_empty() {
                    self.loaded_after_edits.insert(id.clone());
                }
            }
            Delivery::Node(event) => {
                let is_mutation = matches!(
                    event,
                    NodeEvent::Created(_)
                        | NodeEvent::Updated(_, _)
                        | NodeEvent::Deleted(_, _)
                        | NodeEvent::Reparented(_, _, _)
                        | NodeEvent::Reordered(_, _, _, _)
                );
                if is_mutation && !flags.layout && !flags.imported_state {
                    self.original_valid = false;
                }
                if !flags.imported_state && !flags.derived_layout && !flags.component_derived {
                    match event {
                        NodeEvent::Created(node) => {
                            if let Some(id) = node.id.value() {
                                self.touched.insert(id.clone());
                            }
                        }
                        NodeEvent::Updated(id, _)
                        | NodeEvent::Reparented(id, _, _)
                        | NodeEvent::Reordered(id, _, _, _) => {
                            self.touched.insert(id.clone());
                        }
                        NodeEvent::Deleted(_, parent_id) => {
                            if let Field::Value(Some(p)) = parent_id
                                && !p.0.is_empty()
                            {
                                self.touched.insert(p.clone());
                            }
                        }
                        NodeEvent::PreviewUpdated(_, _) => {}
                    }
                }
            }
            _ => {}
        }
    }

    fn summary(&self, g: &Graph) -> ArchiveChangeSummary {
        let mut changed_variables = HashSet::new();
        for (id, var) in g.vars().variables() {
            let same = self
                .variables
                .get(id)
                .is_some_and(|prev| variables_equal(prev, var));
            if !same {
                changed_variables.insert(id.clone());
            }
        }
        for id in self.variables.keys() {
            if !g.vars().variables().contains_key(id) {
                changed_variables.insert(id.clone());
            }
        }
        let collections_changed = !self.collections.matches(&CollectionsSnapshot::of(g));
        let document_changed = !self.settings.matches(&SettingsSnapshot::of(g));
        ArchiveChangeSummary {
            touched: self.touched.clone(),
            resource_ids: self.resource_ids.clone(),
            changed_variables,
            collections_changed,
            document_changed,
        }
    }

    fn original_fig_archive(&self, g: &Graph) -> Option<&[u8]> {
        if !self.original_valid {
            return None;
        }
        let summary = self.summary(g);
        if !summary.changed_variables.is_empty()
            || summary.collections_changed
            || summary.document_changed
        {
            return None;
        }
        Some(&self.bytes)
    }
}

struct ArchiveChangeSummary {
    touched: IndexSet<JsString>,
    resource_ids: HashSet<String>,
    changed_variables: HashSet<JsString>,
    collections_changed: bool,
    document_changed: bool,
}

// --- Field narrowing (`export/patch/fields.ts`) ------------------------------------------------

fn new_temp_graph() -> R<Graph> {
    let mut counter = 0u64;
    let ids: IdGen = Rc::new(RefCell::new(move |_: &Graph| {
        counter += 1;
        format!("0:{counter}")
    }));
    Graph::new(ids)
}

/// `archivedGraph(source, baseline)` (`export/patch/fields.ts:35`).
fn archived_graph(source: &Graph, tracker: &ArchiveTracker) -> R<Graph> {
    let mut graph = new_temp_graph()?;
    let root = source.root_id().clone();
    let mut nodes: IndexMap<JsString, SceneNode> = IndexMap::new();
    for node in source.nodes() {
        let Some(id) = node.id.value() else {
            continue;
        };
        if tracker.created.contains(id) {
            continue;
        }
        nodes.insert(id.clone(), node.clone());
    }
    for (id, node) in &tracker.before {
        nodes.insert(id.clone(), node.clone());
    }
    graph.replace_nodes(nodes, root);

    // Restore baseline collections and variables.
    for (_, col) in &tracker.collections.collections {
        let mut copy = col.clone();
        copy.variable_ids = Vec::new();
        graph.add_collection(copy)?;
    }
    let mut added_vars: HashSet<JsString> = HashSet::new();
    for (_, col) in &tracker.collections.collections {
        for var_id in &col.variable_ids {
            if let Some(var) = tracker.variables.get(var_id) {
                graph.add_variable(var.clone())?;
                added_vars.insert(var_id.clone());
            }
        }
    }
    for (var_id, var) in &tracker.variables {
        if !added_vars.contains(var_id) {
            graph.add_variable(var.clone())?;
        }
    }
    for (col_id, mode_id) in &tracker.collections.active_mode {
        graph.set_active_mode(col_id.clone(), mode_id.clone());
    }
    graph.document_color_space = tracker.settings.color_space.clone();
    graph.document_kind = source.document_kind.clone();
    graph.enabled_libraries = tracker
        .settings
        .libraries
        .iter()
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    graph.images = source.images.clone();
    graph.annotation_categories = source.annotation_categories.clone();
    graph.fig_kiwi_version = source.fig_kiwi_version;
    graph.fig_schema_deflated = source.fig_schema_deflated.clone();
    graph.drain();
    Ok(graph)
}

fn entry_guids_from_obj(obj: &JsObject) -> Vec<PatchGuid> {
    let Some(JsValue::Object(gp)) = obj.get("guidPath") else {
        return Vec::new();
    };
    let Some(JsValue::Array(guids)) = gp.get("guids") else {
        return Vec::new();
    };
    guids.iter().filter_map(PatchGuid::from_js).collect()
}

/// `entryListPatch(before, after)` (`export/patch/fields.ts:97`).
/// Returns `None` when a list cannot be matched entry-by-entry (duplicate path),
/// `Some(None)` when nothing changed, `Some(Some(patch))` when changed.
fn entry_list_patch(before: &[JsValue], after: &[JsValue]) -> Option<Option<FigEntryListPatch>> {
    let mut saved: IndexMap<String, &JsObject> = IndexMap::new();
    for item in before {
        let JsValue::Object(o) = item else {
            return None;
        };
        let key = entry_path_key(&entry_guids_from_obj(o));
        if saved.insert(key, o).is_some() {
            return None;
        }
    }
    let mut current: IndexMap<String, &JsObject> = IndexMap::new();
    for item in after {
        let JsValue::Object(o) = item else {
            return None;
        };
        let key = entry_path_key(&entry_guids_from_obj(o));
        if current.insert(key, o).is_some() {
            return None;
        }
    }
    let guid_path_u16: Vec<u16> = "guidPath".encode_utf16().collect();
    let mut entries = Vec::new();
    for (key, entry) in &current {
        let previous = saved.get(key).copied();
        let mut set = JsObject::new();
        for (k, v) in entry.iter() {
            if k == guid_path_u16.as_slice() {
                continue;
            }
            let prev_v = previous.and_then(|p| p.get(k));
            let same = prev_v.is_some_and(|pv| js_equal(pv, v));
            if !same {
                set.insert(k, v.clone());
            }
        }
        let mut unset = Vec::new();
        if let Some(prev) = previous {
            for (k, _) in prev.iter() {
                if k != guid_path_u16.as_slice() && entry.get(k).is_none() {
                    unset.push(String::from_utf16_lossy(k));
                }
            }
        }
        if !set.is_empty() || !unset.is_empty() {
            entries.push(FigEntryPatch {
                path: entry_guids_from_obj(entry),
                set,
                unset,
            });
        }
    }
    let mut removed = Vec::new();
    for (key, entry) in &saved {
        if !current.contains_key(key) {
            removed.push(entry_guids_from_obj(entry));
        }
    }
    if entries.is_empty() && removed.is_empty() {
        Some(None)
    } else {
        Some(Some(FigEntryListPatch { entries, removed }))
    }
}

fn patch_entry_list(
    field_name: &str,
    saved: &JsObject,
    record: &JsObject,
    patch: &mut FigRecordFieldPatch,
) -> bool {
    if field_name == "symbolData" {
        let (Some(JsValue::Object(before)), Some(JsValue::Object(after))) =
            (saved.get("symbolData"), record.get("symbolData"))
        else {
            return false;
        };
        let ov_key: Vec<u16> = "symbolOverrides".encode_utf16().collect();
        let mut before_rest = JsObject::new();
        for (k, v) in before.iter() {
            if k != ov_key.as_slice() {
                before_rest.insert(k, v.clone());
            }
        }
        let mut after_rest = JsObject::new();
        for (k, v) in after.iter() {
            if k != ov_key.as_slice() {
                after_rest.insert(k, v.clone());
            }
        }
        if !js_equal(&JsValue::Object(before_rest), &JsValue::Object(after_rest)) {
            return false;
        }
        let saved_ovs = match before.get("symbolOverrides") {
            Some(JsValue::Array(a)) => a.as_slice(),
            _ => &[],
        };
        let after_ovs = match after.get("symbolOverrides") {
            Some(JsValue::Array(a)) => a.as_slice(),
            _ => &[],
        };
        match entry_list_patch(saved_ovs, after_ovs) {
            None => return false,
            Some(Some(changed)) => patch.symbol_overrides = Some(changed),
            Some(None) => {}
        }
        return true;
    }
    if field_name == "derivedSymbolData"
        && let (Some(JsValue::Array(saved_d)), Some(JsValue::Array(after_d))) = (
            saved.get("derivedSymbolData"),
            record.get("derivedSymbolData"),
        )
    {
        match entry_list_patch(saved_d, after_d) {
            None => return false,
            Some(Some(changed)) => patch.derived_symbol_data = Some(changed),
            Some(None) => {}
        }
        return true;
    }
    false
}

/// Where a connector's record keeps its route. TS writes only those that differ from the document
/// before the edit, which already has the route of the drag before the drop, and of a connector
/// routed as its page opened: the file then keeps part of an old route beside the new one. A
/// route is written whole here.
const ROUTE_FIELDS: [&str; 5] = [
    "transform",
    "size",
    "connectorControlPoints",
    "connectorBezierControlPoints",
    "derivedImmutableFrameData",
];

/// `changedFields(saved, record)` (`export/patch/fields.ts:159`).
fn changed_fields(saved: &JsObject, record: &JsObject) -> Option<FigRecordFieldPatch> {
    let guid = guid_of_record(record)?;
    let mut patch = FigRecordFieldPatch {
        guid: to_patch_guid(guid),
        set: JsObject::new(),
        unset: Vec::new(),
        symbol_overrides: None,
        derived_symbol_data: None,
    };
    let mut keys: IndexSet<&[u16]> = IndexSet::new();
    for (k, _) in saved.iter() {
        keys.insert(k);
    }
    for (k, _) in record.iter() {
        keys.insert(k);
    }
    for key in keys {
        let Some(rec_val) = record.get(key) else {
            patch.unset.push(String::from_utf16_lossy(key));
            continue;
        };
        if saved.get(key).is_some_and(|sv| js_equal(sv, rec_val)) {
            continue;
        }
        let name = String::from_utf16_lossy(key);
        if !patch_entry_list(&name, saved, record, &mut patch) {
            patch.set.insert(key, rec_val.clone());
        }
    }
    if is_type(record, "CONNECTOR") && ROUTE_FIELDS.iter().any(|f| patch.set.get(*f).is_some()) {
        for field in ROUTE_FIELDS {
            if let Some(value) = record.get(field) {
                patch.set.insert(field, value.clone());
            }
        }
    }
    let changed = !patch.set.is_empty()
        || !patch.unset.is_empty()
        || patch.symbol_overrides.is_some()
        || patch.derived_symbol_data.is_some();
    changed.then_some(patch)
}

// --- Patched export (`export/patch/index.ts`) --------------------------------------------------

fn record_owner(g: &Graph, id: &JsString) -> Option<JsString> {
    let start = g.node(id)?;
    let mut owner_id = id.clone();
    let mut current = Some(start);
    while let Some(node) = current {
        let kind = node.type_.value().copied();
        if kind == Some(NodeType::Instance) || is_generated_frame(node) {
            owner_id = node.id.value().cloned().unwrap_or(owner_id);
        }
        if kind == Some(NodeType::Canvas) {
            return Some(owner_id);
        }
        current = match &node.parent_id {
            Field::Value(Some(p)) if !p.0.is_empty() => g.node(p),
            _ => None,
        };
    }
    None
}

fn enclosing_component(g: &Graph, id: &JsString) -> Option<JsString> {
    let mut current = g.node(id);
    while let Some(node) = current {
        match node.type_.value().copied() {
            Some(NodeType::Component) => return node.id.value().cloned(),
            Some(NodeType::Canvas) => return None,
            _ => {}
        }
        current = match &node.parent_id {
            Field::Value(Some(p)) if !p.0.is_empty() => g.node(p),
            _ => None,
        };
    }
    None
}

fn add_component_instances(g: &Graph, records: &mut IndexSet<JsString>) {
    let mut visited: HashSet<JsString> = HashSet::new();
    let mut pending: Vec<JsString> = records.iter().cloned().collect();
    while let Some(id) = pending.pop() {
        let Some(comp_id) = enclosing_component(g, &id) else {
            continue;
        };
        if !visited.insert(comp_id.clone()) {
            continue;
        }
        if let Some(instances) = g.instance_index().get(&comp_id) {
            for inst_id in instances {
                if let Some(owner) = record_owner(g, inst_id) {
                    records.insert(owner.clone());
                    pending.push(owner);
                }
            }
        }
    }
}

fn variables_resolving_through(g: &Graph, ids: &HashSet<JsString>) -> HashSet<JsString> {
    let mut found = ids.clone();
    let mut grew = true;
    while grew {
        grew = false;
        for var in g.vars().variables().values() {
            if found.contains(&var.id) {
                continue;
            }
            let aliases = var
                .values_by_mode
                .0
                .iter()
                .any(|(_, v)| v.references().iter().any(|r| found.contains(r)));
            if aliases {
                found.insert(var.id.clone());
                grew = true;
            }
        }
    }
    found
}

fn add_variable_users(g: &Graph, changes: &ArchiveChangeSummary, records: &mut IndexSet<JsString>) {
    let resolved = variables_resolving_through(g, &changes.changed_variables);
    for node in g.nodes() {
        let Some(id) = node.id.value() else {
            continue;
        };
        let mut uses = false;
        if let Some(bv) = node.bound_variables.value() {
            for (_, v) in &bv.0 {
                if resolved.contains(v) {
                    uses = true;
                    break;
                }
            }
        }
        if !uses && let Some(runs) = node.style_runs.value() {
            'outer: for run in runs {
                if let Some(bv) = run.style.bound_variables.value() {
                    for entry in &bv.0 {
                        let slot = match entry {
                            TextBoundVariablesEntry::Fontfamily(s)
                            | TextBoundVariablesEntry::Fontsize(s)
                            | TextBoundVariablesEntry::Fontstyle(s)
                            | TextBoundVariablesEntry::Fontweight(s)
                            | TextBoundVariablesEntry::Letterspacing(s)
                            | TextBoundVariablesEntry::Lineheight(s)
                            | TextBoundVariablesEntry::Paragraphindent(s)
                            | TextBoundVariablesEntry::Paragraphspacing(s) => s,
                        };
                        if let Slot::Value(v) = slot
                            && resolved.contains(v)
                        {
                            uses = true;
                            break 'outer;
                        }
                    }
                }
            }
        }
        if uses && let Some(owner) = record_owner(g, id) {
            records.insert(owner);
        }
    }
    if changes.collections_changed {
        for node in g.nodes() {
            if let Some(id) = node.id.value()
                && node.variable_modes.value().is_some_and(|m| !m.0.is_empty())
                && let Some(owner) = record_owner(g, id)
            {
                records.insert(owner);
            }
        }
    }
}

fn sibling_order_keys_u16(keys: &[Option<Vec<u16>>]) -> Vec<JsString> {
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
        .map(|key| JsString(emit::js::string_units(key).unwrap_or_default()))
        .collect()
}

fn sibling_positions(g: &Graph, records: &mut IndexSet<JsString>) -> IndexMap<JsString, JsString> {
    let mut order_keys: IndexMap<JsString, JsString> = IndexMap::new();
    let mut parents: IndexSet<JsString> = IndexSet::new();
    for id in records.iter() {
        let Some(node) = g.node(id) else {
            continue;
        };
        if node.type_.value().copied() != Some(NodeType::Canvas)
            && node.shared_style_type.value().is_none_or(Option::is_none)
            && let Field::Value(Some(p)) = &node.parent_id
            && !p.0.is_empty()
        {
            parents.insert(p.clone());
        }
    }
    for parent_id in parents {
        let siblings: Vec<&SceneNode> = g
            .get_children(&parent_id)
            .iter()
            .filter_map(|id| g.node(id))
            .filter(|c| c.shared_style_type.value().is_none_or(Option::is_none))
            .collect();
        let src_keys: Vec<Option<Vec<u16>>> = siblings
            .iter()
            .map(|s| {
                s.source
                    .value()
                    .and_then(|src| src.order_key.as_ref())
                    .map(|k| k.0.clone())
            })
            .collect();
        let keys = sibling_order_keys_u16(&src_keys);
        for (sibling, key) in siblings.into_iter().zip(keys) {
            let Some(sid) = sibling.id.value() else {
                continue;
            };
            let orig = sibling
                .source
                .value()
                .and_then(|src| src.order_key.as_ref());
            if orig != Some(&key) {
                records.insert(sid.clone());
            }
            order_keys.insert(sid.clone(), key);
        }
    }
    order_keys
}

fn style_positions(
    g: &Graph,
    records: &IndexSet<JsString>,
    order_keys: &mut IndexMap<JsString, JsString>,
) {
    let mut placed: Vec<JsString> = Vec::new();
    for id in records {
        let Some(node) = g.node(id) else {
            continue;
        };
        if node.shared_style_type.value().is_none_or(Option::is_none) {
            continue;
        }
        if let Some(key) = node
            .source
            .value()
            .and_then(|s| s.order_key.as_ref())
            .filter(|k| !k.0.is_empty())
        {
            order_keys.insert(id.clone(), key.clone());
        } else {
            placed.push(id.clone());
        }
    }
    if placed.is_empty() {
        return;
    }
    let internal = g.get_pages(true).into_iter().find(|pid| {
        g.node(pid)
            .and_then(|n| n.internal_only.value().copied())
            .unwrap_or(false)
    });
    let mut keys_input: Vec<Option<Vec<u16>>> = Vec::new();
    if let Some(internal_id) = internal {
        for cid in g.get_children(&internal_id) {
            if placed.contains(&cid) {
                continue;
            }
            let k = g
                .node(&cid)
                .and_then(|n| n.source.value())
                .and_then(|s| s.order_key.as_ref())
                .map(|k| k.0.clone());
            keys_input.push(k);
        }
    }
    let saved_len = keys_input.len();
    for _ in &placed {
        keys_input.push(None);
    }
    let computed = sibling_order_keys_u16(&keys_input);
    for (i, id) in placed.into_iter().enumerate() {
        if let Some(k) = computed.get(saved_len + i) {
            order_keys.insert(id, k.clone());
        }
    }
}

struct RecordPlan {
    records: IndexSet<JsString>,
    order_keys: Rc<IndexMap<JsString, JsString>>,
    removed: Vec<PatchGuid>,
    replace_variables: bool,
}

fn plan_records(
    g: &Graph,
    changes: &ArchiveChangeSummary,
    by_guid: &IndexMap<JsString, JsString>,
) -> RecordPlan {
    let mut records: IndexSet<JsString> = IndexSet::new();
    for id in &changes.touched {
        if let Some(owner) = record_owner(g, id) {
            records.insert(owner);
        }
    }
    for id in &changes.touched {
        let Some(node) = g.node(id) else {
            continue;
        };
        let is_grid = matches!(
            node.layout_mode.value(),
            Some(scene_graph::types::LayoutMode::Grid)
        );
        let edited_layout = node
            .source
            .value()
            .is_some_and(|s| s.edited_fields.iter().any(|f| f == "layoutMode"));
        if is_grid || !edited_layout {
            continue;
        }
        for cid in g.get_children(id) {
            if let Some(owner) = record_owner(g, &cid) {
                records.insert(owner);
            }
        }
    }
    add_component_instances(g, &mut records);
    let replace_variables = !changes.changed_variables.is_empty() || changes.collections_changed;
    if replace_variables {
        add_variable_users(g, changes, &mut records);
    }
    let mut order_keys = sibling_positions(g, &mut records);
    style_positions(g, &records, &mut order_keys);
    let mut removed = Vec::new();
    for (guid, node_id) in by_guid {
        if g.node(node_id).is_none() {
            removed.push(to_patch_guid(string_to_guid(&guid.to_string())));
        }
    }
    RecordPlan {
        records,
        order_keys: Rc::new(order_keys),
        removed,
        replace_variables,
    }
}

fn depth_of(g: &Graph, id: &JsString) -> usize {
    let mut count = 0;
    let mut current = g.node(id);
    while let Some(node) = current {
        match &node.parent_id {
            Field::Value(Some(p)) if !p.0.is_empty() => {
                count += 1;
                current = g.node(p);
            }
            _ => break,
        }
    }
    count
}

/// `writeRecords(setup, plan, slotContent)` (`export/patch/index.ts:241`).
fn write_records(
    setup: &mut Setup<'_>,
    plan: &RecordPlan,
    slot_content: bool,
) -> R<Option<Vec<JsObject>>> {
    let g = setup.g;
    let mut ordered: Vec<JsString> = plan.records.iter().cloned().collect();
    ordered.sort_by_key(|id| depth_of(g, id));

    let mut written: Vec<JsObject> = Vec::new();
    let mut slot_records: Vec<JsObject> = Vec::new();
    let internal_idx = setup.canvases.iter().position(|c| c.internal_only);
    let mut internal_written = false;

    for id in ordered {
        let Some(node) = g.node(&id) else {
            continue;
        };
        if node.shared_style_type.value().is_some_and(Option::is_some) {
            let Some(idx) = internal_idx else {
                return Ok(None);
            };
            let internal_guid = setup.canvases[idx].guid;
            if setup.canvases[idx].page.is_none() && !internal_written {
                written.push(setup.canvases[idx].nc.clone());
            }
            internal_written = true;
            let recs = setup.node_records_with(
                node,
                internal_guid,
                0,
                slot_content.then_some(&mut slot_records),
                Some(&plan.order_keys),
                Some(false),
            )?;
            written.extend(recs);
            continue;
        }
        if node.type_.value().copied() == Some(NodeType::Canvas) {
            if let Some(entry) = setup.canvases.iter().find(|c| c.page.as_ref() == Some(&id)) {
                written.push(entry.nc.clone());
            }
            continue;
        }
        let parent_id = match &node.parent_id {
            Field::Value(Some(p)) if !p.0.is_empty() => p.clone(),
            _ => continue,
        };
        let Some(parent) = g.node(&parent_id) else {
            continue;
        };
        let parent_guid = if parent.type_.value().copied() == Some(NodeType::Canvas) {
            setup
                .canvases
                .iter()
                .find(|c| c.page.as_ref() == Some(&parent_id))
                .map(|c| c.guid)
        } else {
            setup.node_id_to_guid.get(&parent_id).copied()
        };
        let Some(parent_guid) = parent_guid else {
            return Ok(None);
        };
        let index = g
            .get_children(&parent_id)
            .iter()
            .position(|c| c == &id)
            .unwrap_or(0);
        let recs = setup.node_records_with(
            node,
            parent_guid,
            index,
            slot_content.then_some(&mut slot_records),
            Some(&plan.order_keys),
            Some(false),
        )?;
        written.extend(recs);
    }
    if slot_records.is_empty() {
        return Ok(Some(written));
    }
    let Some(idx) = internal_idx else {
        return Ok(None);
    };
    let internal_guid = setup.canvases[idx].guid;
    if setup.canvases[idx].page.is_none() && !internal_written {
        written.push(setup.canvases[idx].nc.clone());
    }
    place_slot_content(&mut slot_records, internal_guid, 0)?;
    written.extend(slot_records);
    Ok(Some(written))
}

fn variable_records(setup: &Setup<'_>, archive_internal_canvas: bool) -> R<Vec<JsObject>> {
    let Some(internal) = setup.canvases.iter().find(|c| c.internal_only) else {
        return Ok(Vec::new());
    };
    let mut records: Vec<JsObject> = if archive_internal_canvas {
        Vec::new()
    } else {
        vec![internal.nc.clone()]
    };
    append_variable_node_changes(
        setup.g,
        &mut records,
        internal.guid,
        &setup.var_id_to_guid,
        &setup.mode_id_to_guid,
        0,
    )?;
    Ok(records)
}

fn document_record(setup: &Setup<'_>, info: &FigArchiveRecordInfo) -> JsObject {
    let guid = info
        .document_id
        .as_deref()
        .map(string_to_guid)
        .unwrap_or(setup.doc_guid);
    let mut rec = setup.document_nc.clone();
    rec.insert("guid", JsValue::Object(guid.to_js_object()));
    rec
}

fn baseline_records<'a>(
    source: &Graph,
    tracker: &ArchiveTracker,
    record_owners: &IndexMap<JsString, JsString>,
    guids: &IndexSet<String>,
    font_digest_map: Option<&IndexMap<JsString, Vec<u8>>>,
    shape_text: Option<&'a fig_graph::export::context::ShapeTextFn<'a>>,
) -> R<Option<HashMap<String, JsObject>>> {
    let graph = archived_graph(source, tracker)?;
    let empty_blobs = vec![Vec::new(); tracker.info.blob_count];
    let setup_opts = SetupOptions {
        archive_record_ids: &tracker.info.record_ids,
        next_local_id: Some(tracker.info.next_local_id),
        blobs: Some(empty_blobs),
        record_owners: Some(record_owners),
        archive_resource_ids: None,
        unread_variables: &[],
        font_digest_map: font_digest_map.cloned(),
    };
    let mut setup = Setup::prepare_with(&graph, &setup_opts)?.with_shaper(shape_text);
    let mut ids: IndexSet<JsString> = IndexSet::new();
    for guid in guids {
        let gkey = JsString::from(guid.as_str());
        if let Some(id) = record_owners.get(&gkey)
            && graph.node(id).is_some()
            && !tracker.loaded_after_edits.contains(id)
        {
            ids.insert(id.clone());
        }
    }
    let mut order_keys = IndexMap::new();
    for id in &ids {
        if let Some(ok) = graph
            .node(id)
            .and_then(|n| n.source.value())
            .and_then(|s| s.order_key.as_ref())
            .filter(|k| !k.0.is_empty())
        {
            order_keys.insert(id.clone(), ok.clone());
        }
    }
    let plan = RecordPlan {
        records: ids,
        order_keys: Rc::new(order_keys),
        removed: Vec::new(),
        replace_variables: false,
    };
    let Some(written) = write_records(&mut setup, &plan, false)? else {
        return Ok(None);
    };
    let has_internal_page = graph.get_pages(true).iter().any(|pid| {
        graph
            .node(pid)
            .and_then(|n| n.internal_only.value().copied())
            .unwrap_or(false)
    });
    let mut all = vec![document_record(&setup, &tracker.info)];
    all.extend(written);
    all.extend(variable_records(&setup, has_internal_page)?);
    let mut map = HashMap::new();
    for rec in all {
        if let Some(g) = guid_of_record(&rec) {
            map.insert(guid_to_string(&g), rec);
        }
    }
    Ok(Some(map))
}

fn narrow_to_changed_fields<'a>(
    source: &Graph,
    tracker: &ArchiveTracker,
    record_owners: &IndexMap<JsString, JsString>,
    written: Vec<JsObject>,
    font_digest_map: Option<&IndexMap<JsString, Vec<u8>>>,
    shape_text: Option<&'a fig_graph::export::context::ShapeTextFn<'a>>,
) -> R<(Vec<JsObject>, Vec<FigRecordFieldPatch>)> {
    let archived: HashSet<&str> = tracker.info.record_ids.iter().map(String::as_str).collect();
    let mut guids: IndexSet<String> = IndexSet::new();
    for rec in &written {
        if let Some(g) = guid_of_record(rec) {
            let id = guid_to_string(&g);
            if archived.contains(id.as_str()) {
                guids.insert(id);
            }
        }
    }
    let baseline = if guids.is_empty() {
        None
    } else {
        baseline_records(
            source,
            tracker,
            record_owners,
            &guids,
            font_digest_map,
            shape_text,
        )?
    };
    let mut records = Vec::new();
    let mut fields = Vec::new();
    for rec in written {
        let id = guid_of_record(&rec).map(|g| guid_to_string(&g));
        let owner = id
            .as_deref()
            .and_then(|k| record_owners.get(&JsString::from(k)));
        let slot_edited = owner
            .and_then(|oid| source.node(oid))
            .and_then(|n| n.source.value())
            .is_some_and(|s| {
                s.edited_fields
                    .iter()
                    .any(|f| f == "componentPropertyAssignments")
            });
        if slot_edited {
            records.push(rec);
            continue;
        }
        let saved = id
            .as_deref()
            .and_then(|k| baseline.as_ref().and_then(|b| b.get(k)));
        let (Some(saved), Some(guid)) = (saved, guid_of_record(&rec)) else {
            records.push(rec);
            continue;
        };
        if let Some(changed) = changed_fields(saved, &rec) {
            fields.push(changed);
        } else if is_variable_type_str(rec.get("type")) {
            fields.push(FigRecordFieldPatch {
                guid: to_patch_guid(guid),
                set: JsObject::new(),
                unset: Vec::new(),
                symbol_overrides: None,
                derived_symbol_data: None,
            });
        }
    }
    Ok((records, fields))
}

/// `archiveImagesNamedForFigma(graph)` (`export/patch/index.ts:432`).
fn archive_images_named_for_figma(g: &Graph, info: &FigArchiveRecordInfo) -> bool {
    for name in &info.image_hashes {
        let key = JsString::from(name.as_str());
        if let Some(bytes) = g.images.get(&key)
            && sg_images::compute_image_hash(bytes) != *name
        {
            return false;
        }
    }
    true
}

fn edited_components(
    g: &Graph,
    changes: &ArchiveChangeSummary,
    by_node: &HashMap<JsString, JsString>,
) -> Vec<String> {
    let mut out: IndexSet<String> = IndexSet::new();
    for id in &changes.touched {
        if let Some(comp_id) = enclosing_component(g, id)
            && let Some(guid) = by_node.get(&comp_id)
        {
            out.insert(guid.to_string());
        }
    }
    out.into_iter().collect()
}

fn load_component_use_pages(
    session: &mut Session,
    tracker: &mut ArchiveTracker,
    changes: &ArchiveChangeSummary,
    by_guid: &IndexMap<JsString, JsString>,
) -> R<bool> {
    if tracker.complete {
        return Ok(false);
    }
    let by_node: HashMap<JsString, JsString> = by_guid
        .iter()
        .map(|(g, n)| (n.clone(), g.clone()))
        .collect();
    let components = edited_components(&session.graph, changes, &by_node);
    if components.is_empty() {
        return Ok(false);
    }
    let page_guids = fig_archive_component_use_pages(&tracker.bytes, &components)?;
    let checkpoint = session.checkpoint()?;
    let mut loaded = false;
    for page_guid in page_guids {
        let pending = session.pages.iter().any(|p| p.id == page_guid)
            && !checkpoint.loaded_page_ids.contains(&page_guid);
        if pending {
            session
                .graph
                .apply_imported_state_during(None, |_| Ok::<(), String>(()))?;
            session.load_page_with(&page_guid, tracker.edited())?;
            tracker.drain_events(&mut session.graph);
            loaded = true;
        }
    }
    Ok(loaded)
}

fn build_patch<'a>(
    source: &Graph,
    tracker: &ArchiveTracker,
    changes: &ArchiveChangeSummary,
    by_guid: &IndexMap<JsString, JsString>,
    font_digest_map: Option<&IndexMap<JsString, Vec<u8>>>,
    shape_text: Option<&'a fig_graph::export::context::ShapeTextFn<'a>>,
) -> R<Option<FigRecordPatch>> {
    let plan = plan_records(source, changes, by_guid);
    let empty_blobs = vec![Vec::new(); tracker.info.blob_count];
    let setup_opts = SetupOptions {
        archive_record_ids: &tracker.info.record_ids,
        next_local_id: Some(tracker.info.next_local_id),
        blobs: Some(empty_blobs),
        record_owners: Some(by_guid),
        archive_resource_ids: Some(&changes.resource_ids),
        unread_variables: &tracker.info.unread_variables,
        font_digest_map: font_digest_map.cloned(),
    };
    let mut setup = Setup::prepare_with(source, &setup_opts)?.with_shaper(shape_text);
    let Some(mut records) = write_records(&mut setup, &plan, true)? else {
        return Ok(None);
    };
    if changes.document_changed || changes.touched.contains(source.root_id()) {
        records.insert(0, document_record(&setup, &tracker.info));
    }
    if plan.replace_variables {
        let has_internal_page = source.get_pages(true).iter().any(|pid| {
            source
                .node(pid)
                .and_then(|n| n.internal_only.value().copied())
                .unwrap_or(false)
        });
        let internal_guid = setup
            .canvases
            .iter()
            .find(|c| c.internal_only)
            .map(|c| c.guid);
        let canvas_written =
            internal_guid.is_some_and(|ig| records.iter().any(|r| guid_of_record(r) == Some(ig)));
        for rec in variable_records(&setup, has_internal_page || canvas_written)? {
            records.push(rec);
        }
    }
    let (narrowed_records, narrowed_fields) = narrow_to_changed_fields(
        source,
        tracker,
        by_guid,
        records,
        font_digest_map,
        shape_text,
    )?;
    let new_blobs = setup.blobs[tracker.info.blob_count..].to_vec();
    Ok(Some(FigRecordPatch {
        records: narrowed_records,
        fields: narrowed_fields,
        blobs: new_blobs,
        removed: plan.removed,
        replace_variables: plan.replace_variables,
    }))
}

/// `patchedFonts(graph, original)`: the archive's fonts with the ones the document adds
/// (`mergeArchiveFonts`), or `None` when it adds none and the archive's entries stay.
fn patched_fonts(tracker: &ArchiveTracker) -> R<Option<Vec<FigFontEntry>>> {
    if tracker.fonts.is_empty() {
        return Ok(None);
    }
    let parts = fig_kiwi::archive::read_fig_archive_parts(&tracker.bytes).map_err(script_error)?;
    let mut merged = parts
        .fonts_json
        .as_deref()
        .map(|manifest| resolve_fig_fonts(manifest, &parts.fonts))
        .unwrap_or_default();
    let archived = merged.len();
    for font in &tracker.fonts {
        let known = merged[..archived]
            .iter()
            .any(|kept| kept.family == font.family && kept.style == font.style);
        if !known {
            merged.push(font.clone());
        }
    }
    Ok((merged.len() > archived).then(|| fig_font_entries(&merged)))
}

/// `withFigExportRuntime`'s `shapeText` installed for text
/// with no saved glyphs, as the fresh `.fig` writer takes it.
#[cfg(test)]
fn export_fig_file_with_archive_and_shaper<'a>(
    session: &mut Session,
    tracker: &mut ArchiveTracker,
    options: &WriteOptions,
    shape_text: Option<&'a fig_graph::export::context::ShapeTextFn<'a>>,
) -> R<(Vec<u8>, &'static str)> {
    export_fig_file_with_archive_with_preview(session, tracker, options, shape_text, None)
}

/// [`export_fig_file_with_archive_and_shaper`] with the CLI's deferred preview: the thumbnail
/// draws after the patch records are serialized (`figFileExtras` after `encodeMessage`), so its
/// layout pass never reaches them.
#[cfg(test)]
fn export_fig_file_with_archive_with_preview<'a>(
    session: &mut Session,
    tracker: &mut ArchiveTracker,
    options: &WriteOptions,
    shape_text: Option<&'a fig_graph::export::context::ShapeTextFn<'a>>,
    preview: Option<&mut super::fig_write::PreviewFn<'_>>,
) -> R<(Vec<u8>, &'static str)> {
    export_fig_file_with_archive_with_provider(session, tracker, options, shape_text, None, preview)
}

/// [`export_fig_file_with_archive_with_preview`] with the font digests read from the graph after
/// any pending pages load, as `settleFontDigestMap(graph)` runs inside `prepareFigExport` after
/// TS's `loadComponentUsePages`/`populateReaderExport`.
pub fn export_fig_file_with_archive_with_provider<'a>(
    session: &mut Session,
    tracker: &mut ArchiveTracker,
    options: &WriteOptions,
    shape_text: Option<&'a fig_graph::export::context::ShapeTextFn<'a>>,
    font_digests: Option<&super::FontDigestProvider>,
    mut preview: Option<&mut super::fig_write::PreviewFn<'_>>,
) -> R<(Vec<u8>, &'static str)> {
    tracker.drain_events(&mut session.graph);
    let board = session.graph.document_kind.to_string() == "board";
    let ext = if board { "jam" } else { "fig" };

    let reuse_archive = archive_images_named_for_figma(&session.graph, &tracker.info);
    if reuse_archive && let Some(original) = tracker.original_fig_archive(&session.graph) {
        let reused = match options.document_name.as_ref().filter(|n| !n.0.is_empty()) {
            Some(name) => rename_fig_archive(original, &name.to_string())?,
            None => Some(original.to_vec()),
        };
        if let Some(bytes) = reused {
            return Ok((bytes, ext));
        }
    }

    if needs_shaping(&session.graph) && options.headless_thumbnail.is_none() && shape_text.is_none()
    {
        return Err("Unported: text the writer shapes with CanvasKit (slice E9 .fig write)".into());
    }

    if reuse_archive {
        let changes = tracker.summary(&session.graph);
        let mut by_guid = fig_checkpoint_records(&session.checkpoint()?);
        if load_component_use_pages(session, tracker, &changes, &by_guid)? {
            by_guid = fig_checkpoint_records(&session.checkpoint()?);
        }
        let digests = font_digests
            .map(|provider| provider(&session.graph))
            .or_else(|| options.font_digest_map.clone());
        if let Some(mut patch) = build_patch(
            &session.graph,
            tracker,
            &changes,
            &by_guid,
            digests.as_ref(),
            shape_text,
        )? {
            // `writePatchedFigFile`: name every image reference by its SHA-1, then write the
            // images the archive does not already hold.
            let names = name_images_for_figma(&mut patch.records, &session.graph.images);
            let archived_images: HashSet<String> = tracker
                .info
                .image_hashes
                .iter()
                .map(|hash| format!("images/{hash}"))
                .collect();
            let images: Vec<(String, Vec<u8>)> = fig_image_entries(&session.graph.images, &names)
                .into_iter()
                .filter(|(name, _)| !archived_images.contains(name))
                .collect();
            let thumbnail: Option<Vec<u8>> = match preview.as_mut() {
                Some(preview) => preview(&mut session.graph),
                None => options
                    .headless_thumbnail
                    .as_ref()
                    .map(|thumbnail| thumbnail.png.clone()),
            };
            let drew = thumbnail.as_deref().is_some_and(|png| !png.is_empty());
            let size =
                super::fig_write::preview_meta_size(drew, options.headless_thumbnail.as_ref());
            let (meta, level, board) = fig_extras_meta(&session.graph, options, size)?;
            let thumbnail_png: &[u8] = thumbnail
                .as_deref()
                .filter(|png| !png.is_empty())
                .unwrap_or(&THUMBNAIL_1X1);
            let fonts = patched_fonts(tracker)?;
            let patched = patch_fig_archive(
                &tracker.bytes,
                &patch,
                &FigPatchedArchiveInput {
                    thumbnail_png,
                    meta_json: &meta,
                    images,
                    fonts_json: fonts.as_deref().map(fig_fonts_manifest).as_deref(),
                    fonts: fonts.map(|fonts| {
                        fonts
                            .into_iter()
                            .map(|entry| (entry.name, entry.data))
                            .collect()
                    }),
                    compression_level: level,
                    kind: Some(if board { Kind::Board } else { Kind::Design }),
                },
            )?;
            return Ok((patched, if board { "jam" } else { "fig" }));
        }
    }

    // Fallback to full write (load any pending pages first if needed).
    if !tracker.complete {
        let page_ids: Vec<String> = session.pages.iter().map(|p| p.id.clone()).collect();
        for pid in page_ids {
            session.load_page_with(&pid, tracker.edited())?;
        }
        tracker.complete = true;
    }
    let mut effective = options.clone();
    if let Some(provider) = font_digests {
        effective.font_digest_map = Some(provider(&session.graph));
    }
    super::fig_write::write_fig_file_with_archive_with_preview(
        &mut session.graph,
        &effective,
        &tracker.info.unread_variables,
        Some(&tracker.bytes),
        shape_text,
        preview,
        &tracker.fonts,
    )
}

// --- E9 Driver Ops (`figOpenPatchable`, `figPatchEdit`, `figPatchSave`, `figRecordPatch`) ------

struct PatchableDoc {
    session: Session,
    tracker: ArchiveTracker,
}

thread_local! {
    static PATCHABLE: RefCell<Vec<(String, PatchableDoc)>> = const { RefCell::new(Vec::new()) };
}

pub fn reset_patchable() {
    PATCHABLE.with(|list| list.borrow_mut().clear());
}

fn enc(value: &JsValue) -> String {
    pen::encode(value)
}

fn guid_of(value: &serde_json::Value) -> Option<PatchGuid> {
    Some(PatchGuid {
        session_id: value.get("sessionID")?.as_f64()?,
        local_id: value.get("localID")?.as_f64()?,
    })
}

fn js_of(value: &serde_json::Value) -> R<JsValue> {
    js_value::from_marker_json(&value.to_string())
}

fn locked(seen: &Mutex<RecordInfo>) -> MutexGuard<'_, RecordInfo> {
    seen.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Tells `info` every GUID a whole record holds.
fn see_guids(value: &serde_json::Value, info: &mut RecordInfo) {
    match value {
        serde_json::Value::Array(items) => items.iter().for_each(|item| see_guids(item, info)),
        serde_json::Value::Object(fields) => {
            if let Some(guid) = guid_of(value) {
                info.see(&guid);
            }
            fields.values().for_each(|item| see_guids(item, info));
        }
        _ => {}
    }
}

pub fn open_session_with_info(
    bytes: &[u8],
    populate: Populate,
) -> R<(Session, FigArchiveRecordInfo)> {
    open_session_with_fonts(bytes, populate).map(|(session, info, _)| (session, info))
}

/// The variables and their sets, whole; the GUIDs that the removed records hold go to `seen`.
fn read_resources(
    contents: &Contents,
    removed_at: &[usize],
    resources_at: &[usize],
    seen: &Mutex<RecordInfo>,
) -> R<Vec<JsObject>> {
    let whole = |at: &usize| contents.whole(*at).map_err(script_error);
    for at in removed_at {
        see_guids(&whole(at)?, &mut locked(seen));
    }
    let mut resources = Vec::new();
    for at in resources_at {
        if let JsValue::Object(record) = js_of(&whole(at)?)? {
            resources.push(record);
        }
    }
    Ok(resources)
}

/// [`open_session_with_info`] with the fonts the archive carries (`session.fonts`), which the
/// caller registers for the document.
pub fn open_session_with_fonts(
    bytes: &[u8],
    populate: Populate,
) -> R<(Session, FigArchiveRecordInfo, Vec<FontInput>)> {
    // Opening reads every live record whole once, to check its bindings; none is kept for this.
    let seen = Arc::new(Mutex::new(RecordInfo::default()));
    let each = Arc::clone(&seen);
    let Opened {
        archive,
        contents,
        fonts,
        fonts_json,
    } = read_archive(bytes, move |record| {
        let mut held = RecordInfo::default();
        see_guids(record, &mut held);
        locked(&each).take_seen(&held);
    })
    .map_err(script_error)?;
    let mut resources_at = Vec::new();
    let mut removed_at = Vec::new();
    for (at, head) in archive.records.heads.iter().enumerate() {
        if head.get("phase").and_then(|v| v.as_str()) == Some("REMOVED") {
            removed_at.push(at);
        }
        if matches!(
            head.get("type").and_then(|v| v.as_str()),
            Some("VARIABLE" | "VARIABLE_SET")
        ) {
            resources_at.push(at);
        }
    }
    let blob_count = archive.blobs.len();
    let image_hashes: Vec<String> = archive.images.iter().map(|(h, _)| h.clone()).collect();
    let fonts = fonts_json
        .as_deref()
        .map(|manifest| resolve_fig_fonts(manifest, &fonts))
        .unwrap_or_default();
    let mut info = RecordInfo::default();
    for head in &archive.records.heads {
        info.add_head(
            head.get("guid").and_then(guid_of),
            head.get("type").and_then(|v| v.as_str()),
        );
    }
    // Read while the message is still inflated; what fails here is told after what the session says.
    let resources = read_resources(&contents, &removed_at, &resources_at, &seen);
    let session = Session::open(archive, populate)?;
    let resources = resources?;
    info.take_seen(&locked(&seen));
    let info = info
        .finish(&resources, blob_count, image_hashes)
        .map_err(script_error)?;
    Ok((session, info, fonts))
}

/// `figOpenPatchable`: opens a `.fig` with archive registration and change tracking.
pub fn open_patchable(op: Op<'_>) -> R<String> {
    let populate = match optional_text(op, "populate")?
        .map(|t| String::from_utf16_lossy(&t.0))
        .as_deref()
    {
        None | Some("all") => Populate::All,
        Some("first-page") => Populate::FirstPage,
        Some("none") => Populate::None,
        Some(_) => return Err(invalid("\"populate\" must be all, first-page or none")),
    };
    let bytes = file_of(op)?;
    let name = optional_text(op, "name")?
        .map(|t| String::from_utf16_lossy(&t.0))
        .unwrap_or_else(|| "doc".to_owned());
    let (mut session, info) = match open_session_with_info(&bytes, populate) {
        Ok(pair) => pair,
        Err(error) => {
            return Ok(format!(
                "{{\"error\":{}}}",
                enc(&JsValue::string(&script_error(error)))
            ));
        }
    };
    let every_loaded =
        matches!(populate, Populate::All) && session.pages.iter().all(|p| !p.internal_only);
    let tracker = ArchiveTracker::attach(&mut session.graph, bytes, info, every_loaded);
    let pages = JsValue::Array(
        session
            .pages
            .iter()
            .map(|page| {
                JsValue::Object(object([
                    ("sourceId", JsValue::string(&page.id)),
                    ("name", JsValue::string(&page.name)),
                    (
                        "position",
                        page.position
                            .as_ref()
                            .map_or(JsValue::Null, |p| JsValue::string(p)),
                    ),
                    ("internalOnly", JsValue::Bool(page.internal_only)),
                ]))
            })
            .collect(),
    );
    let node_count = session.graph.nodes().count();
    PATCHABLE.with(|list| {
        let mut list = list.borrow_mut();
        list.retain(|(n, _)| *n != name);
        list.push((name, PatchableDoc { session, tracker }));
    });
    Ok(format!(
        "{{\"pages\":{},\"nodeCount\":{node_count}}}",
        enc(&pages)
    ))
}

fn patch_field(op: Op<'_>, key: &str) -> R<scene_graph::types::NodePatch> {
    match field(op, key) {
        None => Ok(scene_graph::types::NodePatch::default()),
        Some(v) => decode_node_patch(&String::from_utf16_lossy(&js_json::stringify(v))),
    }
}

fn run_core_edit_op(g: &mut Graph, name: &str, op: Op<'_>) -> R<String> {
    match name {
        "createNode" => {
            let kind = text(op, "type")?;
            let node_type =
                NodeType::from_units(&kind.0).ok_or_else(|| invalid("unsupported node type"))?;
            let parent = text(op, "parent")?;
            let overrides = patch_field(op, "overrides")?;
            let id = g.create_node(node_type.as_str(), &parent, &overrides)?;
            Ok(enc(&JsValue::String(id.0)))
        }
        "updateNode" => {
            let id = text(op, "id")?;
            let changes = patch_field(op, "changes")?;
            g.update_node(&id, changes)?;
            Ok(enc(&JsValue::Undefined))
        }
        "deleteNode" => {
            let id = text(op, "id")?;
            g.delete_node(&id)?;
            Ok(enc(&JsValue::Undefined))
        }
        "reparentNode" => {
            let id = text(op, "id")?;
            let parent = text(op, "parent")?;
            g.reparent_node(&id, &parent)?;
            Ok(enc(&JsValue::Undefined))
        }
        "addPage" => {
            let name = text(op, "name")?;
            let id = g.add_page(&name)?;
            Ok(enc(&JsValue::String(id.0)))
        }
        _ => Err(invalid("unknown operation")),
    }
}

/// `figPatchEdit`: runs a sequence of graph edit ops on an opened patchable document.
pub fn edit_patchable(script: &mut Script, op: Op<'_>) -> R<String> {
    let name = optional_text(op, "name")?
        .map(|t| String::from_utf16_lossy(&t.0))
        .unwrap_or_else(|| "doc".to_owned());
    let Some(Json::Arr(ops_list)) = field(op, "ops") else {
        return Err(invalid("\"ops\" must be a list"));
    };
    let mut doc = PATCHABLE
        .with(|list| {
            let mut list = list.borrow_mut();
            let at = list.iter().position(|(n, _)| *n == name)?;
            Some(list.remove(at))
        })
        .ok_or_else(|| invalid(format!("no patchable document \"{name}\"")))?;

    let mut results: Vec<String> = Vec::with_capacity(ops_list.len());
    let run_result = (|| -> R<()> {
        for item in ops_list {
            let Json::Obj(sub_op) = item else {
                return Err(invalid("each edit op must be an object"));
            };
            let sub_name = text(sub_op, "op")?.to_string();
            let out = match sub_name.as_str() {
                "populatePage" => {
                    let source_id = text(sub_op, "sourceId")?.to_string();
                    if !doc.1.session.pages.iter().any(|p| p.id == source_id) {
                        enc(&JsValue::Bool(false))
                    } else {
                        let loaded_before = doc
                            .1
                            .session
                            .checkpoint()?
                            .loaded_page_ids
                            .contains(&source_id);
                        let edited = doc.1.tracker.edited();
                        doc.1.session.load_page_with(&source_id, edited)?;
                        doc.1.tracker.drain_events(&mut doc.1.session.graph);
                        enc(&JsValue::Bool(!loaded_before))
                    }
                }
                "setDocumentSettings" => {
                    if let Some(cs) = optional_text(sub_op, "documentColorSpace")? {
                        doc.1.session.graph.document_color_space = cs;
                    }
                    if let Some(dk) = optional_text(sub_op, "documentKind")? {
                        doc.1.session.graph.document_kind = dk;
                    }
                    enc(&JsValue::Undefined)
                }
                // `Uint8Array.from(bytes)`: every element through `Number`, then the low eight
                // bits of the integer part; a non-array (a `Uint8Array` cannot cross the driver's
                // JSON input) is refused.
                "ioSetImage" => {
                    let Some(Json::Arr(items)) = field(sub_op, "bytes") else {
                        return Err(invalid("\"bytes\" must be an array"));
                    };
                    let mut bytes = Vec::with_capacity(items.len());
                    for item in items {
                        let value = js_value::from_json(item).map_err(invalid)?;
                        let number = js_value::ops::to_number(&value).map_err(invalid)?;
                        bytes.push((number.trunc().rem_euclid(256.0)) as u8);
                    }
                    let hash = text(sub_op, "hash")?;
                    doc.1.session.graph.images.insert(hash, bytes);
                    enc(&JsValue::Undefined)
                }
                // `String(category.id)` keys the category, as the TS map does.
                "setAnnotationCategories" => {
                    let Some(Json::Arr(items)) = field(sub_op, "categories") else {
                        return Err(invalid("\"categories\" must be a list"));
                    };
                    for item in items {
                        let Json::Obj(entries) = item else {
                            return Err(invalid("each category must be an object"));
                        };
                        let id = match field(entries, "id") {
                            Some(id) => {
                                let value = js_value::from_json(id).map_err(invalid)?;
                                JsString(js_value::ops::to_js_string(&value).map_err(invalid)?)
                            }
                            None => JsString("undefined".encode_utf16().collect()),
                        };
                        let value = js_value::from_json(item).map_err(invalid)?;
                        doc.1.session.graph.annotation_categories.insert(id, value);
                    }
                    enc(&JsValue::Undefined)
                }
                other => {
                    let g = &mut doc.1.session.graph;
                    let res = sg_instance_ops::instance_ops(script, g, other, sub_op)
                        .or_else(|| sg_variable_ops::variable_ops(script, g, other, sub_op))
                        .unwrap_or_else(|| run_core_edit_op(g, other, sub_op))?;
                    doc.1.tracker.drain_events(g);
                    res
                }
            };
            results.push(out);
        }
        Ok(())
    })();

    PATCHABLE.with(|list| list.borrow_mut().push(doc));
    run_result?;
    Ok(format!("[{}]", results.join(",")))
}

fn digest(bytes: &[u8]) -> JsValue {
    JsValue::Object(object([
        ("size", JsValue::Number(bytes.len() as f64)),
        (
            "sha256",
            JsValue::string(&format!("{:x}", Sha256::digest(bytes))),
        ),
    ]))
}

fn graph_dump(script: &mut Script, session: &mut Session) -> R<String> {
    let graph = &mut session.graph;
    let tables = sg_variable_ops::variable_ops(script, graph, "variablesState", &[])
        .unwrap_or_else(|| Err("variablesState".to_owned()))?;
    let nodes: Vec<String> = graph.nodes().map(scene_graph::types::encode_node).collect();
    let set = |ids: &mut dyn Iterator<Item = &JsString>| {
        JsValue::Set(ids.map(|i| JsValue::String(i.0.clone())).collect())
    };
    let index = JsValue::Map(
        graph
            .instance_index()
            .iter()
            .map(|(component, ids)| (JsValue::String(component.0.clone()), set(&mut ids.iter())))
            .collect(),
    );
    let mut images = JsObject::new();
    for (hash, bytes) in &graph.images {
        images.insert(hash.0.as_slice(), digest(bytes));
    }
    let map_of = |map: &IndexMap<JsString, JsValue>| {
        JsValue::Map(
            map.iter()
                .map(|(k, v)| (JsValue::String(k.0.clone()), v.clone()))
                .collect(),
        )
    };
    let mut state = JsObject::new();
    state.insert("instanceIndex", index);
    state.insert("connectorIds", set(&mut graph.connector_ids().iter()));
    state.insert("images", JsValue::Object(images));
    state.insert(
        "figKiwiVersion",
        graph
            .fig_kiwi_version
            .map_or(JsValue::Null, JsValue::Number),
    );
    state.insert(
        "figSchemaDeflated",
        graph
            .fig_schema_deflated
            .as_deref()
            .map_or(JsValue::Null, digest),
    );
    state.insert(
        "documentColorSpace",
        JsValue::String(graph.document_color_space.0.clone()),
    );
    state.insert(
        "documentKind",
        JsValue::String(graph.document_kind.0.clone()),
    );
    state.insert("annotationCategories", map_of(&graph.annotation_categories));
    state.insert("enabledLibraries", map_of(&graph.enabled_libraries));
    Ok(format!(
        "{{\"rootId\":{},\"nodes\":[{}],\"tables\":{},\"state\":{}}}",
        enc(&JsValue::String(graph.root_id().0.clone())),
        nodes.join(","),
        tables,
        enc(&JsValue::Object(state))
    ))
}

/// `figPatchSave`: saves an opened patchable document through `exportFigFile`, returning the
/// canonical decoded archive (ADR-031) and optionally the reopened graph dump.
pub fn save_patchable(script: &mut Script, op: Op<'_>) -> R<String> {
    let name = optional_text(op, "name")?
        .map(|t| String::from_utf16_lossy(&t.0))
        .unwrap_or_else(|| "doc".to_owned());
    let reopen = matches!(field(op, "reopen"), Some(Json::Bool(true)));
    let runtime = super::fig_export_runtime();
    let mut doc = PATCHABLE
        .with(|list| {
            let mut list = list.borrow_mut();
            let at = list.iter().position(|(n, _)| *n == name)?;
            Some(list.remove(at))
        })
        .ok_or_else(|| invalid(format!("no patchable document \"{name}\"")))?;
    let options = WriteOptions {
        document_name: optional_text(op, "documentName")?,
        thumbnail_page_id: optional_text(op, "thumbnailPageId")?,
        headless_thumbnail: None,
        font_digest_map: None,
    };
    let shape_text = runtime.as_ref().map(|runtime| &*runtime.shape_text);
    let font_digests = runtime
        .as_ref()
        .map(|runtime| &*runtime.font_digest_map as &super::FontDigestProvider);
    let saved = export_fig_file_with_archive_with_provider(
        &mut doc.1.session,
        &mut doc.1.tracker,
        &options,
        shape_text,
        font_digests,
        None,
    );
    PATCHABLE.with(|list| list.borrow_mut().push(doc));

    let result = saved.and_then(|(bytes, extension)| {
        let archive = parse_buffer_result(&bytes, false, true)?;
        if reopen {
            let (mut reopened, _) = open_session_with_info(&bytes, Populate::All)?;
            let dump = graph_dump(script, &mut reopened)?;
            Ok(format!(
                "{{\"mimeType\":\"application/octet-stream\",\"extension\":\"{extension}\",\"archive\":{archive},\"reopened\":{dump}}}"
            ))
        } else {
            Ok(format!(
                "{{\"mimeType\":\"application/octet-stream\",\"extension\":\"{extension}\",\"archive\":{archive}}}"
            ))
        }
    });
    Ok(result.unwrap_or_else(|error| {
        format!(
            "{{\"error\":{}}}",
            enc(&JsValue::string(&script_error(error)))
        )
    }))
}

// --- Direct unit-level op (`figRecordPatch`) for `packages/fig/src/record-patch/**` & payload --

fn parse_guid_json(v: &JsValue) -> R<PatchGuid> {
    PatchGuid::from_js(v).ok_or_else(|| invalid("expected GUID object"))
}

fn parse_entry_list_patch(v: &JsValue) -> R<FigEntryListPatch> {
    let JsValue::Object(o) = v else {
        return Err(invalid("expected entry list patch object"));
    };
    let mut entries = Vec::new();
    if let Some(JsValue::Array(arr)) = o.get("entries") {
        for item in arr {
            let JsValue::Object(eo) = item else {
                continue;
            };
            let path = match eo.get("path") {
                Some(JsValue::Array(p)) => p.iter().map(parse_guid_json).collect::<R<Vec<_>>>()?,
                _ => Vec::new(),
            };
            let set = match eo.get("set") {
                Some(JsValue::Object(so)) => so.clone(),
                _ => JsObject::new(),
            };
            let unset = match eo.get("unset") {
                Some(JsValue::Array(ua)) => ua
                    .iter()
                    .filter_map(|u| match u {
                        JsValue::String(s) => Some(String::from_utf16_lossy(s)),
                        _ => None,
                    })
                    .collect(),
                _ => Vec::new(),
            };
            entries.push(FigEntryPatch { path, set, unset });
        }
    }
    let mut removed = Vec::new();
    if let Some(JsValue::Array(arr)) = o.get("removed") {
        for item in arr {
            if let JsValue::Array(p) = item {
                removed.push(p.iter().map(parse_guid_json).collect::<R<Vec<_>>>()?);
            }
        }
    }
    Ok(FigEntryListPatch { entries, removed })
}

fn validate_record_guids(rec: &JsObject) -> R<()> {
    if let Some(g) = rec.get("guid")
        && !matches!(g, JsValue::Undefined)
    {
        parse_guid_json(g)?;
    }
    if let Some(JsValue::Object(pi)) = rec.get("parentIndex")
        && let Some(g) = pi.get("guid")
        && !matches!(g, JsValue::Undefined)
    {
        parse_guid_json(g)?;
    }
    Ok(())
}

fn parse_record_patch(value: &JsValue) -> R<FigRecordPatch> {
    let JsValue::Object(o) = value else {
        return Err(invalid("\"patch\" must be an object"));
    };
    let mut records = Vec::new();
    if let Some(JsValue::Array(arr)) = o.get("records") {
        for item in arr {
            if let JsValue::Object(ro) = item {
                validate_record_guids(ro)?;
                records.push(ro.clone());
            }
        }
    }
    let mut fields = Vec::new();
    if let Some(JsValue::Array(arr)) = o.get("fields") {
        for item in arr {
            let JsValue::Object(fo) = item else {
                continue;
            };
            let guid = fo
                .get("guid")
                .map(parse_guid_json)
                .transpose()?
                .ok_or_else(|| invalid("field patch missing guid"))?;
            let set = match fo.get("set") {
                Some(JsValue::Object(so)) => so.clone(),
                _ => JsObject::new(),
            };
            let unset = match fo.get("unset") {
                Some(JsValue::Array(ua)) => ua
                    .iter()
                    .filter_map(|u| match u {
                        JsValue::String(s) => Some(String::from_utf16_lossy(s)),
                        _ => None,
                    })
                    .collect(),
                _ => Vec::new(),
            };
            let symbol_overrides = fo
                .get("symbolOverrides")
                .filter(|v| !matches!(v, JsValue::Undefined | JsValue::Null))
                .map(parse_entry_list_patch)
                .transpose()?;
            let derived_symbol_data = fo
                .get("derivedSymbolData")
                .filter(|v| !matches!(v, JsValue::Undefined | JsValue::Null))
                .map(parse_entry_list_patch)
                .transpose()?;
            fields.push(FigRecordFieldPatch {
                guid,
                set,
                unset,
                symbol_overrides,
                derived_symbol_data,
            });
        }
    }
    let mut blobs = Vec::new();
    if let Some(JsValue::Array(arr)) = o.get("blobs") {
        for item in arr {
            match item {
                JsValue::Bytes(b) => blobs.push(b.clone()),
                JsValue::Array(nums) => {
                    blobs.push(
                        nums.iter()
                            .filter_map(|n| match n {
                                JsValue::Number(v) => Some(*v as u8),
                                _ => None,
                            })
                            .collect(),
                    );
                }
                _ => {}
            }
        }
    }
    let mut removed = Vec::new();
    if let Some(JsValue::Array(arr)) = o.get("removed") {
        for item in arr {
            removed.push(parse_guid_json(item)?);
        }
    }
    let replace_variables = matches!(o.get("replaceVariables"), Some(JsValue::Bool(true)));
    Ok(FigRecordPatch {
        records,
        fields,
        blobs,
        removed,
        replace_variables,
    })
}

fn read_js_value(op: Op<'_>, key: &str) -> R<JsValue> {
    match field(op, key) {
        Some(v) => js_value::from_json(v),
        None => Ok(JsValue::Undefined),
    }
}

fn read_bytes_from_json(raw: Option<&Json>, key: &str) -> R<Vec<u8>> {
    match raw {
        Some(Json::Obj(entries)) if entries.len() == 1 => {
            let tag: Vec<u16> = "$bytes".encode_utf16().collect();
            if entries[0].0 == tag
                && let Json::Arr(items) = &entries[0].1
            {
                let mut out = Vec::with_capacity(items.len());
                for item in items {
                    let Json::Num(v) = item else {
                        return Err(invalid(format!("\"{key}\" must be bytes")));
                    };
                    if !v.is_finite() || v.fract() != 0.0 || *v < 0.0 || *v > 255.0 {
                        return Err(invalid(format!("\"{key}\" must be bytes")));
                    }
                    out.push(*v as u8);
                }
                return Ok(out);
            }
            Err(invalid(format!("\"{key}\" must be bytes")))
        }
        Some(Json::Arr(items)) => {
            let mut out = Vec::with_capacity(items.len());
            for item in items {
                let Json::Num(v) = item else {
                    return Err(invalid(format!("\"{key}\" must be bytes")));
                };
                out.push(v.trunc().rem_euclid(256.0) as u8);
            }
            Ok(out)
        }
        _ => Err(invalid(format!("\"{key}\" must be bytes"))),
    }
}

fn read_bytes_field(op: Op<'_>, key: &str) -> R<Vec<u8>> {
    read_bytes_from_json(field(op, key), key)
}

/// `figRecordPatch`: direct parity harness for `record-patch`, `renameFigArchive`, and `encodeFigFilePayload`.
pub fn record_patch_op(op: Op<'_>) -> R<String> {
    let kind = text(op, "kind")?.to_string();
    let res: R<String> = (|| match kind.as_str() {
        "patchFigRecords" => {
            let JsValue::Array(archive_val) = read_js_value(op, "archive")? else {
                return Err(invalid("\"archive\" must be a list"));
            };
            let archive: Vec<JsObject> = archive_val
                .into_iter()
                .filter_map(|v| match v {
                    JsValue::Object(o) => Some(o),
                    _ => None,
                })
                .collect();
            for rec in &archive {
                validate_record_guids(rec)?;
            }
            let patch = parse_record_patch(&read_js_value(op, "patch")?)?;
            let out = patch_fig_records(&archive, &patch)?;
            Ok(enc(&JsValue::Array(
                out.into_iter().map(JsValue::Object).collect(),
            )))
        }
        "figComponentUsePages" => {
            let JsValue::Array(rec_val) = read_js_value(op, "records")? else {
                return Err(invalid("\"records\" must be a list"));
            };
            let records: Vec<JsObject> = rec_val
                .into_iter()
                .filter_map(|v| match v {
                    JsValue::Object(o) => Some(o),
                    _ => None,
                })
                .collect();
            let JsValue::Array(comp_val) = read_js_value(op, "componentIds")? else {
                return Err(invalid("\"componentIds\" must be a list"));
            };
            for rec in &records {
                validate_record_guids(rec)?;
            }
            let comp_ids: Vec<String> = comp_val
                .into_iter()
                .filter_map(|v| match v {
                    JsValue::String(u) => Some(String::from_utf16_lossy(&u)),
                    _ => None,
                })
                .collect();
            let pages = fig_component_use_pages(&records, &comp_ids);
            Ok(enc(&JsValue::Array(
                pages.into_iter().map(|s| JsValue::string(&s)).collect(),
            )))
        }
        "figArchiveComponentUsePages" => {
            let bytes = file_of(op)?;
            let JsValue::Array(comp_val) = read_js_value(op, "componentIds")? else {
                return Err(invalid("\"componentIds\" must be a list"));
            };
            let comp_ids: Vec<String> = comp_val
                .into_iter()
                .filter_map(|v| match v {
                    JsValue::String(u) => Some(String::from_utf16_lossy(&u)),
                    _ => None,
                })
                .collect();
            let pages = fig_archive_component_use_pages(&bytes, &comp_ids)?;
            Ok(enc(&JsValue::Array(
                pages.into_iter().map(|s| JsValue::string(&s)).collect(),
            )))
        }
        "figRecordBytes" => {
            let schema_deflated = read_bytes_field(op, "schemaDeflated")?;
            let data_raw = read_bytes_field(op, "dataRaw")?;
            let JsValue::Array(ids_val) = read_js_value(op, "ids")? else {
                return Err(invalid("\"ids\" must be a list"));
            };
            let ids: Vec<String> = ids_val
                .into_iter()
                .filter_map(|v| match v {
                    JsValue::String(u) => Some(String::from_utf16_lossy(&u)),
                    _ => None,
                })
                .collect();
            let chunks = fig_record_bytes(&schema_deflated, &data_raw, &ids)?;
            Ok(enc(&JsValue::Array(
                chunks.into_iter().map(JsValue::Bytes).collect(),
            )))
        }
        "appendFigRecordBytes" => {
            let schema_deflated = read_bytes_field(op, "schemaDeflated")?;
            let message = read_bytes_field(op, "message")?;
            let JsValue::Array(chunks_val) = read_js_value(op, "chunks")? else {
                return Err(invalid("\"chunks\" must be a list"));
            };
            let chunks: Vec<Vec<u8>> = chunks_val
                .into_iter()
                .filter_map(|v| match v {
                    JsValue::Bytes(b) => Some(b),
                    JsValue::Array(nums) => Some(
                        nums.into_iter()
                            .filter_map(|n| match n {
                                JsValue::Number(x) => Some(x as u8),
                                _ => None,
                            })
                            .collect(),
                    ),
                    _ => None,
                })
                .collect();
            let out = append_fig_record_bytes(&schema_deflated, &message, &chunks)?;
            Ok(enc(&JsValue::Bytes(out)))
        }
        "patchFigMessage" => {
            let schema_deflated = read_bytes_field(op, "schemaDeflated")?;
            let data_raw = read_bytes_field(op, "dataRaw")?;
            let patch = parse_record_patch(&read_js_value(op, "patch")?)?;
            let out = patch_fig_message(&schema_deflated, &data_raw, &patch)?;
            Ok(enc(&JsValue::Bytes(out)))
        }
        "renameFigArchive" => {
            let bytes = file_of(op)?;
            let file_name = text(op, "fileName")?.to_string();
            match rename_fig_archive(&bytes, &file_name)? {
                None => Ok(enc(&JsValue::Null)),
                Some(renamed) => parse_buffer_result(&renamed, false, true),
            }
        }
        "encodeFigFilePayload" => {
            let schema_deflated = read_bytes_field(op, "schemaDeflated")?;
            let kiwi_data = read_bytes_field(op, "kiwiData")?;
            let thumbnail_png = read_bytes_field(op, "thumbnailPNG")?;
            let meta_json = text(op, "metaJSON")?.to_string();
            let fonts_json = optional_text(op, "fontsJSON")?
                .map(|t| t.to_string())
                .unwrap_or_default();
            let read_entries = |key: &str| -> R<Vec<(String, Vec<u8>)>> {
                let mut out = Vec::new();
                if let Some(Json::Arr(arr)) = field(op, key) {
                    for (idx, item) in arr.iter().enumerate() {
                        let Json::Obj(o) = item else {
                            return Err(invalid(format!("\"entry[{idx}]\" must be an object")));
                        };
                        let name = text(o, "name")?.to_string();
                        let data =
                            read_bytes_from_json(field(o, "data"), &format!("entry[{idx}].data"))?;
                        out.push((name, data));
                    }
                }
                Ok(out)
            };
            let images_owned = read_entries("images")?;
            let fonts_owned = read_entries("fonts")?;
            let images: Vec<FigFileEntry<'_>> = images_owned
                .iter()
                .map(|(name, data)| FigFileEntry { name, data })
                .collect();
            let fonts: Vec<FigFileEntry<'_>> = fonts_owned
                .iter()
                .map(|(name, data)| FigFileEntry { name, data })
                .collect();
            let bytes = encode_fig_file_payload(&FigFilePayloadParts {
                schema_deflated: &schema_deflated,
                kiwi_data: &kiwi_data,
                thumbnail_png: &thumbnail_png,
                meta_json: &meta_json,
                images: &images,
                fonts: &fonts,
                fonts_json: &fonts_json,
            });
            Ok(enc(&JsValue::Bytes(bytes)))
        }
        _ => Err(invalid(format!("unknown figRecordPatch kind \"{kind}\""))),
    })();
    Ok(res.unwrap_or_else(|error| {
        let msg = if error.starts_with("InvalidOp: ") {
            error
        } else {
            script_error(error)
        };
        format!("{{\"error\":{}}}", enc(&JsValue::string(&msg)))
    }))
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use fig_graph::export::text::{ShapedBaseline, ShapedGlyph, ShapedText};
    use fig_kiwi::canvas::parse_fig_buffer;
    use js_value::JsValue;
    use scene_graph::scene::Graph;
    use scene_graph::types::{JsString, NodeField, NodePatch, SceneNode, Slot};

    use super::{ArchiveTracker, export_fig_file_with_archive_and_shaper, open_session_with_info};
    use crate::e9::fig_write;

    fn fake_shape(node: &SceneNode) -> Option<ShapedText> {
        let length = node.text.value().map_or(0usize, |text| text.0.len());
        Some(ShapedText {
            glyphs: vec![ShapedGlyph {
                commands: Some(Vec::new()),
                x: 0.0,
                y: 0.0,
                font_size: 18.0,
                first_character: Some(0.0),
                advance: 10.0,
                emoji_code_points: None,
            }],
            baselines: vec![ShapedBaseline {
                first_character: 0.0,
                end_character: length as f64,
                x: 0.0,
                y: 0.0,
                width: 10.0 * length as f64,
                line_y: 0.0,
                line_height: 20.0,
                line_ascent: 14.0,
            }],
            logical_index_to_character_offset_map: vec![0.0; length],
            decorations: Vec::new(),
        })
    }

    #[test]
    fn patched_write_shapes_text_and_forwards_font_digests() {
        let mut next_id = 0usize;
        let mut graph = Graph::new(Rc::new(RefCell::new(move |_: &Graph| {
            let id = format!("0:{next_id}");
            next_id += 1;
            id
        })))
        .expect("graph creates");
        let page_id = graph.get_pages(false)[0].clone();
        let text_id = graph
            .create_node(
                "TEXT",
                &page_id,
                &NodePatch(vec![
                    NodeField::Text(Slot::Value(JsString::from("Old"))),
                    NodeField::Fontfamily(Slot::Value(JsString::from("Inter"))),
                    NodeField::Fontsize(Slot::Value(18.0)),
                ]),
            )
            .expect("text node creates");
        // The fresh archive carries different digests, so the patched record can only hold
        // `[1, 2, 3, 4]` if `build_patch` forwards the patched options' map.
        let mut first_digests = indexmap::IndexMap::new();
        first_digests.insert(JsString::from("Inter|Regular"), vec![9u8, 9, 9, 9]);
        let mut digests = indexmap::IndexMap::new();
        digests.insert(JsString::from("Inter|Regular"), vec![1u8, 2, 3, 4]);
        let shaper = |node: &SceneNode| fake_shape(node);
        let shaper_fn: &fig_graph::export::context::ShapeTextFn<'_> = &shaper;
        let first = fig_write::export_fig_file_with_shaper(
            &graph,
            &fig_write::Options {
                document_name: None,
                thumbnail_page_id: None,
                headless_thumbnail: None,
                font_digest_map: Some(first_digests),
            },
            Some(shaper_fn),
        )
        .expect("fresh shaped write");

        let (mut session, info) =
            open_session_with_info(&first.0, fig_session::Populate::All).expect("opens");
        let mut tracker = ArchiveTracker::attach(&mut session.graph, first.0.clone(), info, true);
        session
            .graph
            .update_node(
                &text_id,
                NodePatch(vec![
                    NodeField::Text(Slot::Value(JsString::from("New"))),
                    NodeField::Derivedtextglyphs(Slot::Value(None)),
                    NodeField::Fontstyle(Slot::Value(None)),
                ]),
            )
            .expect("edits text");
        let options = fig_write::Options {
            document_name: None,
            thumbnail_page_id: None,
            headless_thumbnail: None,
            font_digest_map: Some(digests),
        };
        let (bytes, _) = export_fig_file_with_archive_and_shaper(
            &mut session,
            &mut tracker,
            &options,
            Some(shaper_fn),
        )
        .expect("patched shaped write");

        let parsed = parse_fig_buffer(&bytes, None).expect("archive parses");
        let mut digests_seen: Vec<Vec<u8>> = Vec::new();
        for record in &parsed.canvas.node_changes {
            let JsValue::Object(object) = record.to_js() else {
                continue;
            };
            let Some(JsValue::Object(derived)) = object.get("derivedTextData") else {
                continue;
            };
            let Some(JsValue::Array(fonts)) = derived.get("fontMetaData") else {
                continue;
            };
            for font in fonts {
                let JsValue::Object(entry) = font else {
                    continue;
                };
                let Some(JsValue::Bytes(digest)) = entry.get("fontDigest") else {
                    continue;
                };
                digests_seen.push(digest.clone());
            }
        }
        assert!(
            digests_seen.contains(&vec![1u8, 2, 3, 4]),
            "patched record carries the forwarded fontDigest: {digests_seen:?}"
        );
        let (reopened, _) =
            open_session_with_info(&bytes, fig_session::Populate::All).expect("reopens");
        let node = reopened.graph.node(&text_id).expect("text node survives");
        assert!(
            node.derived_text_glyphs
                .value()
                .and_then(|glyphs| glyphs.as_ref())
                .is_some_and(|glyphs| !glyphs.is_empty()),
            "patched text carries shaped glyphs"
        );
    }
    #[test]
    fn patched_write_uses_headless_thumbnail_png() {
        let mut next_id = 0usize;
        let mut graph = Graph::new(Rc::new(RefCell::new(move |_: &Graph| {
            let id = format!("0:{next_id}");
            next_id += 1;
            id
        })))
        .expect("graph creates");
        let page_id = graph.get_pages(false)[0].clone();
        let text_id = graph
            .create_node(
                "TEXT",
                &page_id,
                &NodePatch(vec![
                    NodeField::Text(Slot::Value(JsString::from("Old"))),
                    NodeField::Fontfamily(Slot::Value(JsString::from("Inter"))),
                    NodeField::Fontsize(Slot::Value(18.0)),
                ]),
            )
            .expect("text node creates");
        let shaper = |node: &SceneNode| fake_shape(node);
        let shaper_fn: &fig_graph::export::context::ShapeTextFn<'_> = &shaper;
        let first = fig_write::export_fig_file_with_shaper(
            &graph,
            &fig_write::Options {
                document_name: None,
                thumbnail_page_id: None,
                headless_thumbnail: None,
                font_digest_map: None,
            },
            Some(shaper_fn),
        )
        .expect("fresh shaped write");
        let (mut session, info) =
            open_session_with_info(&first.0, fig_session::Populate::All).expect("opens");
        let mut tracker = ArchiveTracker::attach(&mut session.graph, first.0.clone(), info, true);
        session
            .graph
            .update_node(
                &text_id,
                NodePatch(vec![
                    NodeField::Text(Slot::Value(JsString::from("New"))),
                    NodeField::Derivedtextglyphs(Slot::Value(None)),
                ]),
            )
            .expect("edits text");
        let thumbnail = vec![137u8, 80, 78, 71, 1, 2, 3];
        let options = fig_write::Options {
            document_name: None,
            thumbnail_page_id: None,
            headless_thumbnail: Some(fig_write::HeadlessThumbnail {
                png: thumbnail.clone(),
                size: [512.0, 512.0],
                region: [0.0, 0.0, 100.0, 100.0],
            }),
            font_digest_map: None,
        };
        let (bytes, _) =
            export_fig_file_with_archive_and_shaper(&mut session, &mut tracker, &options, None)
                .expect("patched write with a headless thumbnail");
        let parsed = parse_fig_buffer(&bytes, None).expect("archive parses");
        assert_eq!(parsed.thumbnail_png.as_deref(), Some(thumbnail.as_slice()));
    }
    #[test]
    fn patch_save_uses_the_installed_font_runtime() {
        use std::cell::Cell;

        use super::reset_patchable;
        use crate::e9::{FigExportRuntime, set_fig_export_runtime};

        let mut next_id = 0usize;
        let mut graph = Graph::new(Rc::new(RefCell::new(move |_: &Graph| {
            let id = format!("0:{next_id}");
            next_id += 1;
            id
        })))
        .expect("graph creates");
        let page_id = graph.get_pages(false)[0].clone();
        let text_id = graph
            .create_node(
                "TEXT",
                &page_id,
                &NodePatch(vec![
                    NodeField::Text(Slot::Value(JsString::from("Old"))),
                    NodeField::Fontfamily(Slot::Value(JsString::from("Inter"))),
                    NodeField::Fontsize(Slot::Value(18.0)),
                ]),
            )
            .expect("text node creates");
        let shaper = |node: &SceneNode| fake_shape(node);
        let shaper_fn: &fig_graph::export::context::ShapeTextFn<'_> = &shaper;
        let first = fig_write::export_fig_file_with_shaper(
            &graph,
            &fig_write::Options {
                document_name: None,
                thumbnail_page_id: None,
                headless_thumbnail: None,
                font_digest_map: None,
            },
            Some(shaper_fn),
        )
        .expect("fresh shaped write");
        let data = pen::images::encode_base64(&first.0);

        let digests_called = Rc::new(Cell::new(false));
        let shape_called = Rc::new(Cell::new(false));
        let digests_flag = digests_called.clone();
        let shape_flag = shape_called.clone();
        set_fig_export_runtime(Some(Rc::new(FigExportRuntime {
            shape_text: Box::new(move |node: &SceneNode| {
                shape_flag.set(true);
                fake_shape(node)
            }),
            font_digest_map: Box::new(move |_graph: &Graph| {
                digests_flag.set(true);
                indexmap::IndexMap::new()
            }),
        })));
        reset_patchable();
        crate::e9::reset_files();
        crate::e9::reset_deferred_reads();
        let script = format!(
            r#"[{{"op":"editorCreate"}},{{"op":"figOpenPatchable","name":"a","data":"{data}"}},{{"op":"figPatchEdit","name":"a","ops":[{{"op":"updateNode","id":"{text_id}","changes":{{"text":"New","derivedTextGlyphs":null}}}}]}},{{"op":"figPatchSave","name":"a","reopen":false}}]"#
        );
        let out = sg_script::run_graph_script_settling(
            &script,
            |script, g, name, op| {
                crate::driver::editor_ops(script, g, name, op, Some(crate::e9::ops))
            },
            |script, _, out| crate::e9::settle_deferred_reads(script, out),
        )
        .expect("script runs");
        set_fig_export_runtime(None);
        reset_patchable();
        crate::e9::reset_files();
        assert!(
            !out.contains("\"error\""),
            "figPatchSave succeeded: {out:.200}"
        );
        assert!(
            digests_called.get(),
            "save_patchable used the runtime digest provider"
        );
        assert!(shape_called.get(), "save_patchable used the runtime shaper");
    }

    fn patchable_text_doc() -> (fig_session::Session, ArchiveTracker, JsString) {
        let mut next_id = 0usize;
        let mut graph = Graph::new(Rc::new(RefCell::new(move |_: &Graph| {
            let id = format!("0:{next_id}");
            next_id += 1;
            id
        })))
        .expect("graph creates");
        let page_id = graph.get_pages(false)[0].clone();
        let text_id = graph
            .create_node(
                "TEXT",
                &page_id,
                &NodePatch(vec![
                    NodeField::Text(Slot::Value(JsString::from("Old"))),
                    NodeField::Fontfamily(Slot::Value(JsString::from("Inter"))),
                    NodeField::Fontsize(Slot::Value(18.0)),
                ]),
            )
            .expect("text node creates");
        let shaper = |node: &SceneNode| fake_shape(node);
        let shaper_fn: &fig_graph::export::context::ShapeTextFn<'_> = &shaper;
        let first = fig_write::export_fig_file_with_shaper(
            &graph,
            &fig_write::Options {
                document_name: None,
                thumbnail_page_id: None,
                headless_thumbnail: None,
                font_digest_map: None,
            },
            Some(shaper_fn),
        )
        .expect("fresh shaped write");
        let (mut session, info) =
            open_session_with_info(&first.0, fig_session::Populate::All).expect("opens");
        let tracker = ArchiveTracker::attach(&mut session.graph, first.0.clone(), info, true);
        session
            .graph
            .update_node(
                &text_id,
                NodePatch(vec![
                    NodeField::Text(Slot::Value(JsString::from("New"))),
                    NodeField::Derivedtextglyphs(Slot::Value(None)),
                ]),
            )
            .expect("edits text");
        (session, tracker, text_id)
    }

    fn assert_placeholder_thumbnail(bytes: &[u8]) {
        let parsed = parse_fig_buffer(bytes, None).expect("archive parses");
        assert_eq!(
            parsed.thumbnail_png.as_deref(),
            Some(fig_write::THUMBNAIL_1X1.as_slice())
        );
        let meta = parsed.meta_json.expect("meta.json");
        assert!(
            meta.contains("\"thumbnail_size\":{\"width\":1,\"height\":1}"),
            "{meta}"
        );
        assert!(
            meta.contains("\"render_coordinates\":{\"x\":0,\"y\":0,\"width\":0,\"height\":0}"),
            "{meta}"
        );
    }

    #[test]
    fn patched_write_preview_failure_or_empty_png_uses_placeholder() {
        let options = fig_write::Options {
            document_name: None,
            thumbnail_page_id: None,
            headless_thumbnail: Some(fig_write::HeadlessThumbnail {
                png: Vec::new(),
                size: [512.0, 256.0],
                region: [0.0, 0.0, 520.0, 240.0],
            }),
            font_digest_map: None,
        };
        let (mut session, mut tracker, _) = patchable_text_doc();
        let mut failed = |_: &mut Graph| -> Option<Vec<u8>> { None };
        let (bytes, _) = super::export_fig_file_with_archive_with_preview(
            &mut session,
            &mut tracker,
            &options,
            None,
            Some(&mut failed),
        )
        .expect("patched write with failed preview");
        assert_placeholder_thumbnail(&bytes);

        let (mut session, mut tracker, _) = patchable_text_doc();
        let mut empty = |_: &mut Graph| -> Option<Vec<u8>> { Some(Vec::new()) };
        let (bytes, _) = super::export_fig_file_with_archive_with_preview(
            &mut session,
            &mut tracker,
            &options,
            None,
            Some(&mut empty),
        )
        .expect("patched write with empty preview");
        assert_placeholder_thumbnail(&bytes);
    }

    #[test]
    fn patched_write_empty_headless_thumbnail_png_uses_placeholder() {
        let (mut session, mut tracker, _) = patchable_text_doc();
        let options = fig_write::Options {
            document_name: None,
            thumbnail_page_id: None,
            headless_thumbnail: Some(fig_write::HeadlessThumbnail {
                png: Vec::new(),
                size: [512.0, 256.0],
                region: [0.0, 0.0, 520.0, 240.0],
            }),
            font_digest_map: None,
        };
        let (bytes, _) =
            export_fig_file_with_archive_and_shaper(&mut session, &mut tracker, &options, None)
                .expect("patched write with empty headless thumbnail");
        assert_placeholder_thumbnail(&bytes);
    }

    #[test]
    fn digest_provider_runs_after_pending_pages_load() {
        use std::cell::Cell;

        let mut next_id = 0usize;
        let mut graph = Graph::new(Rc::new(RefCell::new(move |_: &Graph| {
            let id = format!("0:{next_id}");
            next_id += 1;
            id
        })))
        .expect("graph creates");
        let second = graph
            .add_page(&JsString::from("Second page"))
            .expect("page creates");
        graph
            .create_node(
                "TEXT",
                &second,
                &NodePatch(vec![
                    NodeField::Text(Slot::Value(JsString::from("Later"))),
                    NodeField::Fontfamily(Slot::Value(JsString::from("Inter"))),
                    NodeField::Fontsize(Slot::Value(18.0)),
                ]),
            )
            .expect("text node creates");
        graph
            .images
            .insert(JsString::from("image-key"), vec![1, 2, 3, 4]);
        let shaper = |node: &SceneNode| fake_shape(node);
        let shaper_fn: &fig_graph::export::context::ShapeTextFn<'_> = &shaper;
        let first = fig_write::export_fig_file_with_shaper(
            &graph,
            &fig_write::Options {
                document_name: None,
                thumbnail_page_id: None,
                headless_thumbnail: None,
                font_digest_map: None,
            },
            Some(shaper_fn),
        )
        .expect("fresh two-page archive");
        let (mut session, info) =
            open_session_with_info(&first.0, fig_session::Populate::FirstPage).expect("opens");
        let hash = info
            .image_hashes
            .first()
            .cloned()
            .expect("archive lists its image");
        let mut tracker = ArchiveTracker::attach(&mut session.graph, first.0.clone(), info, false);
        // The archive image no longer matches its hash, so the write falls back to the full writer,
        // which loads the pending pages before the digests are settled.
        session
            .graph
            .images
            .insert(JsString::from(hash.as_str()), vec![9, 8, 7]);
        let called = Rc::new(Cell::new(false));
        let saw_later = Rc::new(Cell::new(false));
        let called_flag = called.clone();
        let later_flag = saw_later.clone();
        let provider = move |graph: &Graph| {
            called_flag.set(true);
            let later = graph.nodes().any(|node| {
                node.text
                    .value()
                    .is_some_and(|text| text.0 == "Later".encode_utf16().collect::<Vec<_>>())
            });
            later_flag.set(later);
            indexmap::IndexMap::new()
        };
        let options = fig_write::Options {
            document_name: None,
            thumbnail_page_id: None,
            headless_thumbnail: None,
            font_digest_map: None,
        };
        super::export_fig_file_with_archive_with_provider(
            &mut session,
            &mut tracker,
            &options,
            Some(shaper_fn),
            Some(&provider),
            None,
        )
        .expect("fallback write");
        assert!(called.get(), "digest provider was called");
        assert!(
            saw_later.get(),
            "digest provider saw the pending page's text after it loaded"
        );
    }

    #[test]
    fn patched_write_fallback_to_full_write_keeps_preview() {
        let mut next_id = 0usize;
        let mut graph = Graph::new(Rc::new(RefCell::new(move |_: &Graph| {
            let id = format!("0:{next_id}");
            next_id += 1;
            id
        })))
        .expect("graph creates");
        graph
            .images
            .insert(JsString::from("image-key"), vec![1, 2, 3, 4]);
        let first = fig_write::export_fig_file(
            &graph,
            &fig_write::Options {
                document_name: None,
                thumbnail_page_id: None,
                headless_thumbnail: None,
                font_digest_map: None,
            },
        )
        .expect("fresh archive with an image");
        let (mut session, info) =
            open_session_with_info(&first.0, fig_session::Populate::All).expect("opens");
        let hash = info
            .image_hashes
            .first()
            .cloned()
            .expect("archive lists its image");
        let mut tracker = ArchiveTracker::attach(&mut session.graph, first.0.clone(), info, true);
        // The archive image no longer matches its hash, so `archiveImagesNamedForFigma` declines
        // reuse and the write falls back to `writeFigFile`.
        session
            .graph
            .images
            .insert(JsString::from(hash.as_str()), vec![9, 8, 7]);
        let thumbnail = vec![137u8, 80, 78, 71, 1, 2, 3];
        let options = fig_write::Options {
            document_name: None,
            thumbnail_page_id: None,
            headless_thumbnail: Some(fig_write::HeadlessThumbnail {
                png: Vec::new(),
                size: [512.0, 256.0],
                region: [0.0, 0.0, 520.0, 240.0],
            }),
            font_digest_map: None,
        };
        let mut preview = |_: &mut Graph| -> Option<Vec<u8>> { Some(thumbnail.clone()) };
        let (bytes, _) = super::export_fig_file_with_archive_with_preview(
            &mut session,
            &mut tracker,
            &options,
            None,
            Some(&mut preview),
        )
        .expect("fallback full write");
        let parsed = parse_fig_buffer(&bytes, None).expect("archive parses");
        assert_eq!(parsed.thumbnail_png.as_deref(), Some(thumbnail.as_slice()));
        let meta = parsed.meta_json.expect("meta.json");
        assert!(
            meta.contains("\"thumbnail_size\":{\"width\":512,\"height\":256}"),
            "{meta}"
        );
        assert!(
            meta.contains("\"render_coordinates\":{\"x\":0,\"y\":0,\"width\":520,\"height\":240}"),
            "{meta}"
        );
    }
}
