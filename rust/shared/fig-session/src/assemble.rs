//! `materializeReader`, `createAssemblyState` and `materializeReaderInto` of
//! `packages/fig/src/document/materialize.ts`, for a fresh open and for page loads, also into a
//! graph someone has edited since (`edited`).

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use fig_document::reader::Occurrence as Root;
use fig_graph::component_values::{
    link_component_property_values, resolve_variant_property_values,
};
use fig_graph::interpret::closure::{to_occ, to_occurrence};
use fig_graph::interpret::props::{Props, grid_position};
use fig_graph::interpret::val::{get, guid_string, str_of};
use fig_graph::interpret::{Sink, Tree};
use fig_graph::live_edits::{reconcile_live_component_edits, sync_source_layers};
use fig_graph::materialize::{
    Ahead, Occ, Options as MaterializeOptions, materialize_instance, patch_of,
};
use fig_graph::metadata::apply_document_metadata;
use fig_graph::occurrence::{ComponentOccurrence, Occurrence};
use fig_graph::paint_bindings::apply_document_paint_bindings;
use fig_graph::replaced_layers::{REPLACED_LAYERS, sync_instances_of_replacing_components};
use fig_graph::resolved_bindings::{apply_document_layout_bindings, apply_document_value_bindings};
use fig_graph::source_children::{
    link_instance_source_children, map_instance_source_children, map_materialized_component_nodes,
    reconcile_occurrence_structure,
};
use fig_graph::variable_resources::{
    ReportKind, VariableResourceReporters, VariableResourceReports, holds_only_modelable_values,
    materialize_variable_resources,
};
use fig_import::blobs::Blobs;
use fig_import::convert::{map_grid_child_align, node_change_to_props};
use fig_import::prototype::overlay_position_from_figma;
use indexmap::{IndexMap, IndexSet};
use js_value::{JsObject, JsValue};
use scene_graph::scene::Graph;
use scene_graph::scene::plugin_data::{read_plugin_data, with_plugin_data};
use scene_graph::scene::transfer::remap_style_run_references;
use scene_graph::types::{
    ComponentPropertyType, Field, JsString, NodeField, NodePatch, NodeType, Slot,
};
use serde_json::{Map, Value};

use crate::R;
use crate::ids::{Mint, imported_generator, imported_graph};
use crate::session::{Session, error_text, reader_options};

/// `AssemblyState`.
pub(crate) struct State {
    pub mint: Rc<RefCell<Mint>>,
    pub sources: IndexMap<JsString, JsString>,
    pub components: IndexMap<JsString, ComponentOccurrence>,
    pub component_ids: IndexMap<String, JsString>,
    pub saved_size_nodes: IndexSet<JsString>,
    pub definition_types: Option<IndexMap<JsString, ComponentPropertyType>>,
}

fn js_object(value: &Value) -> R<JsObject> {
    match js_value::from_marker_json(&value.to_string())? {
        JsValue::Object(object) => Ok(object),
        _ => Err("TypeError: a record is not an object".to_owned()),
    }
}

fn js(text: &str) -> JsString {
    JsString::from(text)
}

fn type_of(occ: &Occ) -> Option<&str> {
    str_of(occ.properties.at("type"))
}

/// The value of a Pairdraw plugin-data entry on a record, when it is stored.
fn plugin_value<'a>(record: &'a Value, key: &str) -> Option<&'a str> {
    let entries = get(record, "pluginData")?.as_array()?;
    entries
        .iter()
        .find(|entry| {
            str_of(get(entry, "pluginID")) == Some("pairdraw")
                && str_of(get(entry, "key")) == Some(key)
        })
        .and_then(|entry| str_of(get(entry, "value")))
}

/// `documentRootId(document, recordIds)`: the id Pairdraw saved the root under, or else the
/// document record's GUID.
fn document_root_id(document: &Value, record_ids: &HashSet<String>) -> Option<String> {
    let saved = plugin_value(document, "documentId")
        .and_then(|text| serde_json::from_str::<Value>(text).ok())
        .and_then(|value| match value {
            Value::String(text) => Some(text),
            _ => None,
        })
        .filter(|text| !text.is_empty() && text.encode_utf16().count() <= 64);
    if let Some(saved) = saved
        && !record_ids.contains(&saved)
    {
        return Some(saved);
    }
    let guid = get(document, "guid").filter(|g| fig_import::rec::truthy(g))?;
    Some(guid_string(guid))
}

/// `createAssemblyState(reader, options)`.
fn create_state(session: &mut Session) -> R<()> {
    let reader = &mut session.reader;
    let mut document_at = None;
    let mut record_ids = HashSet::new();
    let mut resource_at = Vec::new();
    for at in 0..reader.len() {
        if let Some(id) = reader.id(at) {
            record_ids.insert(id.to_owned());
        }
        match reader.kind(at) {
            Some("DOCUMENT") if document_at.is_none() => document_at = Some(at),
            Some("VARIABLE" | "VARIABLE_SET") => resource_at.push(at),
            _ => {}
        }
    }
    let document = match document_at {
        Some(at) => Some(reader.whole(at).map_err(error_text)?),
        None => None,
    };
    let mut resources = Vec::new();
    for at in resource_at {
        resources.push(reader.whole(at).map_err(error_text)?);
    }
    let root = document
        .as_ref()
        .and_then(|d| document_root_id(d, &record_ids));
    let (mut graph, mint) = imported_graph(root, record_ids, Rc::clone(&session.opened))?;
    let document_object = match &document {
        Some(record) => Some(js_object(record)?),
        None => None,
    };
    apply_document_metadata(&mut graph, document_object.as_ref())?;
    for (hash, bytes) in std::mem::take(&mut session.archive_images) {
        graph.images.insert(js(&hash), bytes);
    }
    let objects = resources
        .iter()
        .map(|r| js_object(r))
        .collect::<R<Vec<_>>>()?;
    if !objects
        .iter()
        .all(|r| holds_only_modelable_values(&JsValue::Object(r.clone())))
    {
        return Err(
            "InvalidOp: \"resources\" hold a value the typed variable model cannot hold".to_owned(),
        );
    }
    let reporters = VariableResourceReporters {
        on_unsupported: false,
        on_unsupported_expression: true,
        on_unsupported_type: true,
    };
    let mut reports = VariableResourceReports::default();
    let generator = imported_generator(&mint);
    let result = graph.apply_imported_state_during(Some(generator), |g| {
        materialize_variable_resources(g, &objects, reporters, &mut reports)
    });
    let (mut expressions, mut types) = (0, 0);
    for kind in &reports.sequence {
        match kind {
            ReportKind::Expression => {
                if let Some(found) = reports.expressions.get(expressions) {
                    session
                        .diagnostics
                        .report("variable-expression", object_value(found)?);
                }
                expressions += 1;
            }
            ReportKind::Type => {
                if let Some(found) = reports.types.get(types) {
                    session
                        .diagnostics
                        .report("variable-type", object_value(found)?);
                }
                types += 1;
            }
            ReportKind::Unsupported => {}
        }
    }
    result?;
    for page in graph.get_pages(false) {
        graph.delete_node(&page)?;
    }
    session.graph = graph;
    session.state = Some(State {
        mint,
        sources: IndexMap::new(),
        components: IndexMap::new(),
        component_ids: IndexMap::new(),
        saved_size_nodes: IndexSet::new(),
        definition_types: None,
    });
    Ok(())
}

/// A `JsObject` as the marker value diagnostics hold.
fn object_value(object: &JsObject) -> R<Value> {
    let text = js_value::to_marker_json(&JsValue::Object(object.clone()));
    serde_json::from_str(&text).map_err(|e| e.to_string())
}

/// `materializeReader(reader, blobs, options, previous, { edited })` for the pages `page_ids`
/// select.
pub(crate) fn materialize_reader(
    session: &mut Session,
    page_ids: &[String],
    edited: bool,
) -> R<()> {
    let scoped = session.reader.scope(Some(page_ids)).map_err(error_text)?;
    for diagnostic in &session.reader.binding_diagnostics {
        session.diagnostics.report("binding", diagnostic.to_json());
    }
    let options = reader_options();
    let mut sink = Sink::default();
    let mut trees: Vec<Tree> = Vec::new();
    let mut failure = None;
    for page in &scoped.pages {
        match session
            .reader
            .read_page_with(&scoped, &page.id, &options, &mut sink)
        {
            Ok(tree) => trees.push(tree),
            Err(error) => {
                failure = Some(error_text(error));
                break;
            }
        }
    }
    session.diagnostics.drain(&mut sink);
    if let Some(error) = failure {
        return Err(error);
    }
    session.pages = scoped.pages.clone();
    if session.state.is_none() {
        create_state(session)?;
    }
    let roots: Vec<Root> = (0..trees.len())
        .map(|tree| Root {
            tree,
            node: trees[tree].root,
        })
        .collect();
    let Some(state) = session.state.as_mut() else {
        return Err("Error: session has no state".to_owned());
    };
    let built: HashSet<String> = state.components.keys().map(|k| k.spelled()).collect();
    let is_built = |id: &str| built.contains(id);
    let plan = session
        .reader
        .plan_components_with(&scoped, &mut trees, &roots, &is_built, &options, &mut sink);
    session.diagnostics.drain(&mut sink);
    let plan = plan.map_err(error_text)?;
    // Every record that the layers are made of has been read.
    if !session.more_follows {
        session.reader.rest();
    }
    let Session {
        graph,
        blobs,
        state,
        ..
    } = session;
    let Some(state) = state.as_mut() else {
        return Err("Error: session has no state".to_owned());
    };
    let generator = imported_generator(&state.mint);
    let page_count = scoped.pages.len();
    let transaction = Transaction::begin(graph, state, &scoped.into_closure());
    let result = graph.apply_imported_state_during(Some(generator), |g| {
        materialize_into(g, state, blobs, trees, page_count, &plan, edited)
    });
    if result.is_err() {
        transaction.roll_back(graph, state);
    }
    result
}

/// `loadPageTransaction` (`document/load-transaction.ts`): what a page load may change, kept
/// to undo a load that fails. The layers the load adds are removed and those it may rewrite (the
/// root, the pages and the closure's layers) get their saved fields back, with the assembly
/// state. The instance index is not rebuilt: `Graph` offers no way to rewrite it, so an instance
/// whose component the failed load changed keeps the entry the load gave it.
struct Transaction {
    existing: HashSet<JsString>,
    snapshots: Vec<(JsString, scene_graph::types::SceneNode)>,
    sources: IndexMap<JsString, JsString>,
    components: IndexMap<JsString, ComponentOccurrence>,
    component_ids: IndexMap<String, JsString>,
    saved_size_nodes: IndexSet<JsString>,
    next_imported_id: usize,
}

impl Transaction {
    fn begin(graph: &Graph, state: &State, closure: &fig_document::closure::Closure) -> Self {
        let mut candidates: IndexSet<JsString> = IndexSet::new();
        candidates.insert(graph.root_id().clone());
        candidates.extend(graph.get_pages(true));
        for source in closure
            .content_ids
            .items
            .iter()
            .chain(&closure.ancestor_ids.items)
        {
            if let Some(id) = state.sources.get(&js(source)) {
                candidates.insert(id.clone());
            }
        }
        let snapshots = candidates
            .into_iter()
            .filter_map(|id| graph.node(&id).cloned().map(|node| (id, node)))
            .collect();
        Self {
            existing: graph
                .nodes()
                .filter_map(|node| node.id.value().cloned())
                .collect(),
            snapshots,
            sources: state.sources.clone(),
            components: state.components.clone(),
            component_ids: state.component_ids.clone(),
            saved_size_nodes: state.saved_size_nodes.clone(),
            next_imported_id: state.mint.borrow().next,
        }
    }

    fn roll_back(self, graph: &mut Graph, state: &mut State) {
        let added: Vec<JsString> = graph
            .nodes()
            .filter_map(|node| node.id.value().cloned())
            .filter(|id| !self.existing.contains(id))
            .collect();
        for id in added {
            if graph.node(&id).is_some() {
                let _ = graph.delete_node(&id);
            }
        }
        for (id, snapshot) in self.snapshots {
            if let Some(node) = graph.node_mut(&id) {
                *node = snapshot;
            }
        }
        state.sources = self.sources;
        state.components = self.components;
        state.component_ids = self.component_ids;
        state.saved_size_nodes = self.saved_size_nodes;
        state.mint.borrow_mut().next = self.next_imported_id;
        graph.clear_abs_pos_cache();
    }
}

/// `recordId(occurrence)` for every occurrence of a tree: the record's GUID unless a layer has it.
fn record_ids(graph: &Graph, root: &Occ) -> HashMap<usize, JsString> {
    let mut all = Vec::new();
    root.walk(&mut all);
    all.into_iter()
        .filter(|occ| !graph.is_entity_id_taken(&js(&occ.source_id)))
        .map(|occ| (occ.index, js(&occ.source_id)))
        .collect()
}

/// `rememberDerivedSizes(nodes)`.
fn remember_derived_sizes(
    graph: &Graph,
    state: &mut State,
    root: &Occ,
    nodes: &IndexMap<usize, JsString>,
    layout_scales: &mut IndexMap<JsString, f64>,
    derived_sizes: &mut IndexMap<JsString, (f64, f64)>,
) {
    let mut all = Vec::new();
    root.walk(&mut all);
    let by_index: HashMap<usize, &Occ> = all.iter().map(|occ| (occ.index, *occ)).collect();
    for (index, id) in nodes {
        let Some(occ) = by_index.get(index) else {
            continue;
        };
        if occ.derived_size.is_some() {
            state.saved_size_nodes.insert(id.clone());
            if let Some(node) = graph.node(id) {
                derived_sizes.insert(
                    id.clone(),
                    (
                        node.width.value().copied().unwrap_or(0.0),
                        node.height.value().copied().unwrap_or(0.0),
                    ),
                );
            }
        }
        if let Some(scale) = occ.layout_scale {
            layout_scales.insert(id.clone(), scale);
        }
    }
}

/// A layer that is made before the instances: its node type, and the patch it is written with.
struct Shell {
    node_type: String,
    patch: R<NodePatch>,
}

impl Shell {
    fn read(
        properties: &Props,
        parent: Option<&Props>,
        blobs: &Blobs,
        placements: &HashMap<String, String>,
    ) -> R<Shell> {
        let record = properties.to_value();
        let props = blobs.with(&record, |blobs| {
            node_change_to_props(&record, blobs, "source", Some(placements))
        });
        let mut props = props.map_err(fig_import::rec::thrown)?;
        let node_type = props
            .shift_remove("nodeType")
            .and_then(|v| v.as_str().map(str::to_owned))
            .unwrap_or_default();
        Ok(Shell {
            node_type,
            patch: Self::patch(props, properties, parent),
        })
    }

    fn patch(
        mut props: Map<String, Value>,
        properties: &Props,
        parent: Option<&Props>,
    ) -> R<NodePatch> {
        if let Some(parent) = parent
            && let Some(position) =
                grid_position(properties, parent).map_err(fig_import::rec::thrown)?
            && fig_import::rec::truthy(&position)
        {
            props.insert("gridPosition".into(), position);
        }
        for key in ["gridChildHorizontalAlign", "gridChildVerticalAlign"] {
            if let Some(value) = properties.at(key) {
                props.insert(
                    key.into(),
                    Value::String(map_grid_child_align(value).to_owned()),
                );
            }
        }
        patch_of(&props)
    }
}

struct Pass<'a> {
    graph: &'a mut Graph,
    state: &'a mut State,
    blobs: &'a Rc<Blobs>,
    placements: HashMap<String, String>,
    existing_node_ids: HashSet<JsString>,
    layout_scales: IndexMap<JsString, f64>,
    derived_sizes: IndexMap<JsString, (f64, f64)>,
    linked: Vec<(JsString, Value)>,
    /// The graph may hold edits made since the file loaded, which new instances must take.
    edited: bool,
    /// The new instances to sync with their components, which may have changed since.
    resync: IndexSet<JsString>,
}

impl Pass<'_> {
    fn collect_overlay_placements(&mut self, occ: &Occ) {
        let record = &occ.properties;
        let placement =
            str_of(record.at("overlayPositionType")).and_then(overlay_position_from_figma);
        if let (Some(guid), Some(placement)) = (
            record.at("guid").filter(|g| fig_import::rec::truthy(g)),
            placement,
        ) {
            self.placements
                .insert(guid_string(guid), placement.to_owned());
        }
        for child in &occ.children {
            self.collect_overlay_placements(child);
        }
    }

    /// The occurrences that `create_shells` makes layers of, in its order.
    fn shells<'a>(
        &self,
        occ: &'a Occ,
        into: &mut Vec<&'a Occ>,
        parents: &mut HashMap<*const Occ, &'a Occ>,
    ) {
        if occ.main_component_id.is_some() {
            return;
        }
        if !self.state.sources.contains_key(&js(&occ.source_id)) {
            into.push(occ);
        }
        for child in &occ.children {
            parents.insert(std::ptr::from_ref(child), occ);
            self.shells(child, into, parents);
        }
    }

    /// `createShells(occurrence, parentId, parentRecord)`; `ahead` knows the parent records.
    fn create_shells(
        &mut self,
        occ: &Occ,
        parent_id: &JsString,
        ahead: &mut Ahead<R<Shell>>,
    ) -> R<()> {
        if occ.main_component_id.is_some() {
            return Ok(());
        }
        let source = js(&occ.source_id);
        if let Some(existing) = self.state.sources.get(&source).cloned() {
            for child in &occ.children {
                self.create_shells(child, &existing, ahead)?;
            }
            return Ok(());
        }
        let Shell { node_type, patch } = ahead
            .of(occ)
            .unwrap_or_else(|| Err("Error: Missing converted occurrence".to_owned()))?;
        if node_type == "DOCUMENT" || node_type == "VARIABLE" {
            return Err(format!("Error: Unsupported scene type {node_type}"));
        }
        let patch = patch?;
        let node = if self.graph.is_entity_id_taken(&source) {
            self.graph.create_node(&node_type, parent_id, &patch)
        } else {
            self.graph
                .create_node_with_id(&source, &node_type, Some(parent_id), &patch)
        }
        .map_err(fig_import::rec::thrown)?;
        self.state.sources.insert(source, node.clone());
        if node_type == "COMPONENT" {
            self.state
                .component_ids
                .insert(occ.source_id.clone(), node.clone());
        }
        if matches!(
            node_type.as_str(),
            "SHAPE_WITH_TEXT" | "STICKY" | "CONNECTOR"
        ) {
            let record = &occ.properties.to_value();
            crate::codecs::read(self.graph, &node, &node_type, record, self.blobs)?;
            if node_type == "CONNECTOR" {
                self.linked.push((node.clone(), record.clone()));
            }
        }
        for child in &occ.children {
            self.create_shells(child, &node, ahead)?;
        }
        Ok(())
    }

    /// `populateInstances(occurrence)`.
    fn populate(&mut self, occ: &Occ, light: &Occurrence) -> R<()> {
        if type_of(occ) == Some("SYMBOL") {
            return Ok(());
        }
        let source = js(&occ.source_id);
        let Some(parent_id) = self.state.sources.get(&source).cloned() else {
            return Err(format!("Error: Missing source container {}", occ.source_id));
        };
        let mut ordered = Vec::new();
        for (child, child_light) in occ.children.iter().zip(&light.children) {
            let child_source = js(&child.source_id);
            if child.main_component_id.is_some() && !self.state.sources.contains_key(&child_source)
            {
                let options = MaterializeOptions {
                    blobs: Rc::clone(self.blobs),
                    source_children: map_instance_source_children(
                        child_light,
                        &self.state.components,
                    )?
                    .into_iter()
                    .collect(),
                    existing_nodes: IndexMap::new(),
                    record_ids: record_ids(self.graph, child),
                };
                let ids = &self.state.component_ids;
                let components = |main: &str| ids.get(main).cloned();
                let built =
                    materialize_instance(self.graph, &parent_id, child, &components, &options)?;
                remember_derived_sizes(
                    self.graph,
                    self.state,
                    child,
                    &built.nodes,
                    &mut self.layout_scales,
                    &mut self.derived_sizes,
                );
                let nodes: HashMap<usize, JsString> =
                    built.nodes.iter().map(|(k, v)| (*k, v.clone())).collect();
                link_instance_source_children(
                    self.graph,
                    child_light,
                    &nodes,
                    &self.state.components,
                )?;
                if self.edited {
                    let layers: Vec<JsString> = built.nodes.values().cloned().collect();
                    reconcile_live_component_edits(self.graph, &layers)?;
                    let has_component = self
                        .graph
                        .node(&built.root)
                        .and_then(|node| node.component_id.value().cloned().flatten())
                        .is_some_and(|id| !id.0.is_empty());
                    if has_component {
                        self.resync.insert(built.root.clone());
                    }
                }
                self.state
                    .sources
                    .insert(child_source.clone(), built.root.clone());
            } else if child.main_component_id.is_none() && type_of(child) != Some("SYMBOL") {
                self.populate(child, child_light)?;
            }
            let Some(id) = self.state.sources.get(&child_source).cloned() else {
                return Err(format!(
                    "Error: Missing assembled child {}",
                    child.source_id
                ));
            };
            let in_parent = self
                .graph
                .node(&id)
                .and_then(|n| n.parent_id.value().cloned().flatten());
            if in_parent.as_ref() == Some(&parent_id) {
                ordered.push(id);
            }
        }
        let current = self
            .graph
            .node(&parent_id)
            .and_then(|n| n.child_ids.value().cloned());
        if let Some(current) = current {
            let merged = merge_saved_order(self.graph, &current, &ordered, &self.existing_node_ids);
            self.graph.assign_in_place(
                &parent_id,
                &NodePatch(vec![NodeField::Childids(Slot::Value(merged))]),
            )?;
        }
        Ok(())
    }

    fn collect_added(&self) -> Vec<JsString> {
        self.graph
            .nodes()
            .filter_map(|n| n.id.value().cloned())
            .filter(|id| !self.existing_node_ids.contains(id))
            .collect()
    }
}

fn order_key(graph: &Graph, id: &JsString) -> Option<String> {
    graph
        .node(id)
        .and_then(|n| n.source.value())
        .and_then(|s| s.order_key.as_ref())
        .map(|k| k.spelled())
}

/// `compareOrderKeys(a, b)`.
fn compare_keys(a: &str, b: &str) -> std::cmp::Ordering {
    a.encode_utf16().cmp(b.encode_utf16())
}

/// `mergeSavedOrder(graph, current, saved, existing)`.
fn merge_saved_order(
    graph: &Graph,
    current: &[JsString],
    saved: &[JsString],
    existing: &HashSet<JsString>,
) -> Vec<JsString> {
    let saved_ids: IndexSet<JsString> = saved.iter().cloned().collect();
    let held: Vec<JsString> = current
        .iter()
        .filter(|id| existing.contains(*id))
        .cloned()
        .collect();
    if held.is_empty() {
        let mut merged: Vec<JsString> = saved_ids.iter().cloned().collect();
        merged.extend(
            current
                .iter()
                .filter(|id| !saved_ids.contains(*id))
                .cloned(),
        );
        return merged;
    }
    let held_ids: HashSet<&JsString> = held.iter().collect();
    let mut anchors: Vec<(JsString, String)> = held
        .iter()
        .filter_map(|id| order_key(graph, id).map(|key| (id.clone(), key)))
        .collect();
    anchors.sort_by(|a, b| compare_keys(&a.1, &b.1));
    let mut before: HashMap<JsString, Vec<JsString>> = HashMap::new();
    let mut after: HashMap<JsString, Vec<JsString>> = HashMap::new();
    let mut unplaced = Vec::new();
    for id in saved_ids.iter().filter(|id| !held_ids.contains(*id)) {
        let Some(key) = order_key(graph, id).filter(|_| !anchors.is_empty()) else {
            unplaced.push(id.clone());
            continue;
        };
        let below = anchors.partition_point(|anchor| compare_keys(&anchor.1, &key).is_lt());
        if below == 0 {
            before
                .entry(anchors[0].0.clone())
                .or_default()
                .push(id.clone());
        } else {
            after
                .entry(anchors[below - 1].0.clone())
                .or_default()
                .push(id.clone());
        }
    }
    let by_key = |mut ids: Vec<JsString>| {
        ids.sort_by(|a, b| {
            compare_keys(
                &order_key(graph, a).unwrap_or_default(),
                &order_key(graph, b).unwrap_or_default(),
            )
        });
        ids
    };
    let mut merged = Vec::new();
    for id in &held {
        merged.extend(by_key(before.remove(id).unwrap_or_default()));
        merged.push(id.clone());
        merged.extend(by_key(after.remove(id).unwrap_or_default()));
    }
    merged.extend(unplaced);
    for id in current {
        if !held_ids.contains(id) && !saved_ids.contains(id) {
            merged.push(id.clone());
        }
    }
    merged
}

/// `restoreDerivedSizes(graph, derivedSizes)`.
fn restore_derived_sizes(graph: &mut Graph, derived: &IndexMap<JsString, (f64, f64)>) -> R<()> {
    graph.preserve_source_metadata_during(|g| {
        for (id, (width, height)) in derived {
            let Some(node) = g.node(id).cloned() else {
                continue;
            };
            let mut edited: HashSet<String> = HashSet::new();
            for layer in sync_source_layers(g, &node) {
                if let Some(source) = g.node(&layer).and_then(|n| n.source.value()) {
                    edited.extend(source.edited_fields.iter().map(|f| f.spelled()));
                }
            }
            let mut fields = Vec::new();
            if node.width.value().copied() != Some(*width) && !edited.contains("width") {
                fields.push(NodeField::Width(Slot::Value(*width)));
            }
            if node.height.value().copied() != Some(*height) && !edited.contains("height") {
                fields.push(NodeField::Height(Slot::Value(*height)));
            }
            if !fields.is_empty() {
                g.update_node(id, NodePatch(fields))?;
            }
        }
        Ok(())
    })
}

/// `seedDefinitionTypes(graph)`.
fn seed_definition_types(graph: &Graph) -> IndexMap<JsString, ComponentPropertyType> {
    let mut types = IndexMap::new();
    for node in graph.nodes() {
        if let Some(list) = node.component_property_definitions.value() {
            for definition in list {
                types.insert(definition.id.clone(), definition.type_);
            }
        }
    }
    types
}

/// Gives `occ` the children `light` kept, in its order: both are the same tree, of which
/// `reconcile_occurrence_structure` changes only the light one.
fn follow_structure(occ: &mut Occ, light: &Occurrence) {
    let mut children: HashMap<usize, Occ> = std::mem::take(&mut occ.children)
        .into_iter()
        .map(|child| (child.index, child))
        .collect();
    for kept in &light.children {
        if let Some(mut child) = children.remove(&kept.index) {
            follow_structure(&mut child, kept);
            occ.children.push(child);
        }
    }
}

/// `materializeReaderInto(pages, plan, blobs, state, load)`.
fn materialize_into(
    graph: &mut Graph,
    state: &mut State,
    blobs: &Rc<Blobs>,
    trees: Vec<Tree>,
    page_count: usize,
    plan: &[fig_document::reader::Construction],
    edited: bool,
) -> R<()> {
    let existing_node_ids: HashSet<JsString> = graph
        .nodes()
        .filter_map(|n| n.id.value().cloned())
        .collect();
    let mut pass = Pass {
        graph,
        state,
        blobs,
        placements: HashMap::new(),
        existing_node_ids,
        layout_scales: IndexMap::new(),
        derived_sizes: IndexMap::new(),
        linked: Vec::new(),
        edited,
        resync: IndexSet::new(),
    };
    let mut page_occs: Vec<Occ> = (0..page_count)
        .map(|i| to_occ(&trees[i].arena, trees[i].root))
        .collect();
    let mut page_lights: Vec<Occurrence> = (0..page_count)
        .map(|i| to_occurrence(&trees[i].arena, trees[i].root))
        .collect();
    // A tree holds as much as the layers made of it, so each goes when nothing reads it any more.
    let mut trees: Vec<Option<Rc<Tree>>> =
        trees.into_iter().map(|tree| Some(Rc::new(tree))).collect();
    let mut last_read = vec![None; trees.len()];
    for (at, item) in plan.iter().enumerate() {
        last_read[item.occurrence.tree] = Some(at);
    }
    for (tree, last) in trees.iter_mut().zip(&last_read) {
        if last.is_none() {
            *tree = None;
        }
    }
    for page in &page_occs {
        pass.collect_overlay_placements(page);
    }
    let root = pass.graph.root_id().clone();
    for page in &page_occs {
        let mut shells = Vec::new();
        let mut parents = HashMap::new();
        pass.shells(page, &mut shells, &mut parents);
        let placements = pass.placements.clone();
        let task = move |occ: &Occ| {
            let parent = parents.get(&std::ptr::from_ref(occ));
            let parent = parent.map(|parent| parent.properties.clone());
            (occ.properties.clone(), parent)
        };
        let mut ahead = Ahead::new(shells, blobs, task, move |(properties, parent), blobs| {
            Shell::read(&properties, parent.as_ref(), blobs, &placements)
        });
        pass.create_shells(page, &root, &mut ahead)?;
    }
    for (at, item) in plan.iter().enumerate() {
        let tree = &mut trees[item.occurrence.tree];
        let tree = if last_read[item.occurrence.tree] == Some(at) {
            tree.take()
        } else {
            tree.clone()
        };
        let source = js(&item.source_id);
        if pass.state.components.contains_key(&source) {
            continue;
        }
        let Some(parent_id) = pass.state.sources.get(&js(&item.parent_source_id)).cloned() else {
            return Err(format!(
                "Error: Unmaterialized component parent {}",
                item.parent_source_id
            ));
        };
        let Some(tree) = tree else {
            return Err("Error: Missing component tree".to_owned());
        };
        let occ = to_occ(&tree.arena, item.occurrence.node);
        let light = to_occurrence(&tree.arena, item.occurrence.node);
        drop(tree);
        let mut existing_nodes: IndexMap<usize, JsString> = IndexMap::new();
        let mut nested: Vec<(Occurrence, ComponentOccurrence)> = Vec::new();
        collect_existing(&pass, &occ, &light, &mut existing_nodes, &mut nested);
        let options = MaterializeOptions {
            blobs: Rc::clone(blobs),
            source_children: map_instance_source_children(&light, &pass.state.components)?
                .into_iter()
                .collect(),
            existing_nodes,
            record_ids: record_ids(pass.graph, &occ),
        };
        let ids = &pass.state.component_ids;
        let components = |main: &str| ids.get(main).cloned();
        let built = materialize_instance(pass.graph, &parent_id, &occ, &components, &options)?;
        remember_derived_sizes(
            pass.graph,
            pass.state,
            &occ,
            &built.nodes,
            &mut pass.layout_scales,
            &mut pass.derived_sizes,
        );
        let mut nodes: IndexMap<usize, JsString> = built.nodes.clone();
        for (target, component) in &nested {
            for (index, layer) in map_materialized_component_nodes(target, component)? {
                nodes.insert(index, layer);
            }
        }
        let materialized: HashMap<usize, JsString> =
            nodes.iter().map(|(k, v)| (*k, v.clone())).collect();
        link_instance_source_children(pass.graph, &light, &materialized, &pass.state.components)?;
        pass.state.components.insert(
            source.clone(),
            ComponentOccurrence {
                occurrence: light,
                root_id: Some(built.root.clone()),
                nodes: materialized,
            },
        );
        pass.state
            .component_ids
            .insert(item.source_id.clone(), built.root.clone());
        pass.state.sources.insert(source, built.root);
    }
    if edited {
        for (page, light) in page_occs.iter_mut().zip(&mut page_lights) {
            for child in &mut light.children {
                reconcile_occurrence_structure(child, pass.graph, &pass.state.components)?;
            }
            follow_structure(page, light);
        }
    }
    for (page, light) in page_occs.into_iter().zip(page_lights) {
        pass.populate(&page, &light)?;
    }
    if !pass.resync.is_empty() {
        for instance in std::mem::take(&mut pass.resync) {
            pass.graph.sync_instance(&instance)?;
        }
        restore_derived_sizes(pass.graph, &pass.derived_sizes)?;
    }
    let page_nodes = pass.collect_added();
    apply_stored_replaced_layers(pass.graph, pass.blobs, &pass.state.sources, &page_nodes)?;
    if sync_instances_of_replacing_components(pass.graph, &page_nodes)? {
        restore_derived_sizes(pass.graph, &pass.derived_sizes)?;
    }
    for (node, record) in std::mem::take(&mut pass.linked) {
        crate::codecs::link(pass.graph, &node, &record, &pass.state.sources)?;
    }
    let added = pass.collect_added();
    let sources = pass.state.sources.clone();
    for id in &added {
        let Some(node) = pass.graph.node(id) else {
            continue;
        };
        let Some(runs) = node.style_runs.value().filter(|r| !r.is_empty()).cloned() else {
            continue;
        };
        let remapped = remap_style_run_references(
            &runs,
            |v| Ok(v.clone()),
            |s| Ok(s.clone()),
            Some(|n: &JsString| sources.get(n).cloned().unwrap_or_else(|| n.clone())),
        )?;
        if let Some(node) = pass.graph.node_mut(id) {
            node.style_runs = Field::Value(remapped);
        }
    }
    if pass.state.definition_types.is_none() {
        pass.state.definition_types = Some(seed_definition_types(pass.graph));
    }
    link_component_property_values(
        pass.graph,
        &sources,
        &added,
        pass.state.definition_types.as_mut(),
    )?;
    let saved: HashSet<JsString> = pass.state.saved_size_nodes.iter().cloned().collect();
    let scales = pass.layout_scales.clone();
    pass.graph.preserve_source_metadata_during(|g| {
        resolve_variant_property_values(g, &added)?;
        apply_document_layout_bindings(g, &saved, &added, &scales)?;
        apply_document_paint_bindings(g, &added)?;
        apply_document_value_bindings(g, &added)
    })?;
    Ok(())
}

/// `collectExisting(node)` of the component loop.
fn collect_existing(
    pass: &Pass<'_>,
    occ: &Occ,
    light: &Occurrence,
    existing: &mut IndexMap<usize, JsString>,
    nested: &mut Vec<(Occurrence, ComponentOccurrence)>,
) {
    let source = js(&occ.source_id);
    let id = pass.state.sources.get(&source);
    let found = id.filter(|id| pass.graph.node(id).is_some());
    if let Some(id) = found {
        existing.insert(occ.index, id.clone());
    }
    let component = found
        .filter(|_| type_of(occ) == Some("SYMBOL"))
        .and_then(|_| pass.state.components.get(&source));
    if let Some(component) = component {
        nested.push((light.clone(), component.clone()));
    } else if occ.main_component_id.is_none() {
        for (child, child_light) in occ.children.iter().zip(&light.children) {
            collect_existing(pass, child, child_light, existing, nested);
        }
    }
}

/// `isValid(value)` of js-base64: only standard characters, or only URL-safe ones, around the padding.
fn base64_is_valid(text: &[u16]) -> bool {
    let mut end = text.len();
    let mut padding = 0;
    while end > 0 && padding < 2 && text[end - 1] == u16::from(b'=') {
        end -= 1;
        padding += 1;
    }
    let body: Vec<u16> = text[..end]
        .iter()
        .copied()
        .filter(|unit| !matches!(unit, 9..=13 | 32 | 0xa0 | 0xfeff | 0x2028 | 0x2029))
        .collect();
    let alnum = |unit: u16| u8::try_from(unit).is_ok_and(|c| c.is_ascii_alphanumeric());
    let std = body
        .iter()
        .all(|&unit| alnum(unit) || unit == u16::from(b'+') || unit == u16::from(b'/'));
    let url = body
        .iter()
        .all(|&unit| alnum(unit) || unit == u16::from(b'-') || unit == u16::from(b'_'));
    std || url
}

/// `toUint8Array(text)` of js-base64 for valid input.
fn base64_decode(text: &[u16]) -> Option<Vec<u8>> {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let values: Vec<u32> = text
        .iter()
        .filter_map(|&unit| {
            let c = match u8::try_from(unit).ok()? {
                b'-' => b'+',
                b'_' => b'/',
                other => other,
            };
            ALPHABET
                .iter()
                .position(|&a| a == c)
                .and_then(|p| u32::try_from(p).ok())
        })
        .collect();
    if values.len() % 4 == 1 {
        return None;
    }
    let mut out = Vec::with_capacity(values.len() * 3 / 4);
    for group in values.chunks(4) {
        let n = group
            .iter()
            .enumerate()
            .fold(0u32, |acc, (i, v)| acc | v << (18 - 6 * i));
        let bytes = n.to_be_bytes();
        out.extend_from_slice(&bytes[1..=group.len().saturating_sub(1)]);
    }
    Some(out)
}

/// `storedRecords(value)`: the records a stored replacement was written as, or none.
fn stored_records(value: &JsString) -> Option<Vec<Value>> {
    if !base64_is_valid(&value.0) {
        return None;
    }
    let bytes = base64_decode(&value.0)?;
    let schema = fig_kiwi::write::default_schema().ok()?;
    let compiled = kiwi::Compiled::new(&schema, None).ok()?;
    let message = compiled
        .definition(&"Message".encode_utf16().collect::<Vec<u16>>())
        .ok()?;
    let kiwi::Decoded::Object { entries, .. } = compiled.decode(message, &bytes).ok()? else {
        return None;
    };
    let name: Vec<u16> = "nodeChanges".encode_utf16().collect();
    let (_, records) = entries.into_iter().find(|(key, _)| *key == name)?;
    let kiwi::Decoded::Array(items) = records else {
        return None;
    };
    if items.is_empty() {
        return None;
    }
    let mut out = Vec::new();
    for item in items {
        let text = js_value::to_marker_json(&item.to_js());
        out.push(serde_json::from_str::<Value>(&text).ok()?);
    }
    Some(out)
}

/// The layer of `instance` an override with this GUID path would address.
fn addressed_layer(
    graph: &Graph,
    sources: &IndexMap<JsString, JsString>,
    instance: &scene_graph::types::SceneNode,
    path: &[String],
) -> Option<JsString> {
    let record_of: HashMap<&JsString, &JsString> = sources.iter().map(|(k, v)| (v, k)).collect();
    let resolve = |id: &JsString| {
        let text = record_of
            .get(id)
            .map_or_else(|| id.to_string(), |r| r.to_string());
        Some(fig_graph::guid::string_to_guid(&text))
    };
    let wanted = path.join("/");
    fn visit(
        graph: &Graph,
        instance: &scene_graph::types::SceneNode,
        node: &JsString,
        wanted: &str,
        resolve: &dyn Fn(&JsString) -> Option<fig_graph::guid::Guid>,
    ) -> Option<JsString> {
        for child_id in graph.get_children(node) {
            if graph.is_in_shown_replaced_layer(&child_id) {
                continue;
            }
            let child = graph.node(&child_id)?;
            if let Some(address) =
                fig_graph::geometry::instance_export_address(graph, instance, child, resolve)
            {
                let text: Vec<String> = address
                    .iter()
                    .map(fig_graph::guid::guid_to_string)
                    .collect();
                if text.join("/") == wanted {
                    return Some(child_id);
                }
            }
            if let Some(found) = visit(graph, instance, &child_id, wanted, resolve) {
                return Some(found);
            }
        }
        None
    }
    visit(graph, instance, instance.id.value()?, &wanted, &resolve)
}

/// `buildRecords(context, records, parentId)`: a replacement's layers from its records under
/// `parent`, parents first.
fn build_records(
    graph: &mut Graph,
    blobs: &Blobs,
    sources: &IndexMap<JsString, JsString>,
    records: &[Value],
    parent: &JsString,
) -> R<Option<JsString>> {
    let mut layers: HashMap<String, JsString> = HashMap::new();
    let mut root: Option<JsString> = None;
    for record in records {
        let Some(guid) = get(record, "guid").filter(|g| !g.is_null()) else {
            continue;
        };
        let parent_id = if root.is_some() {
            get(record, "parentIndex")
                .and_then(|p| get(p, "guid"))
                .and_then(|g| layers.get(&guid_string(g)))
                .cloned()
        } else {
            Some(parent.clone())
        };
        let Some(parent_id) = parent_id else { continue };
        let mut props = blobs
            .with(record, |blobs| {
                node_change_to_props(record, blobs, "source", None)
            })
            .map_err(fig_import::rec::thrown)?;
        let node_type = props
            .shift_remove("nodeType")
            .and_then(|v| v.as_str().map(str::to_owned))
            .unwrap_or_default();
        if matches!(node_type.as_str(), "DOCUMENT" | "VARIABLE" | "CANVAS") {
            continue;
        }
        let component = if node_type == "INSTANCE" {
            get(record, "symbolData")
                .and_then(|s| get(s, "symbolID"))
                .and_then(|id| sources.get(&js(&guid_string(id))))
                .filter(|id| {
                    graph
                        .node(id)
                        .is_some_and(|n| matches!(n.type_.value(), Some(NodeType::Component)))
                })
                .cloned()
        } else {
            None
        };
        let node = if node_type != "INSTANCE" {
            let patch = patch_of(&props)?;
            graph.create_node(&node_type, &parent_id, &patch)?
        } else {
            let made = match &component {
                Some(component) => {
                    let patch = patch_of(&props)?;
                    graph.create_instance(component, &parent_id, &patch)?
                }
                None => None,
            };
            match made {
                Some(id) => id,
                None => {
                    props.insert("componentId".into(), Value::Null);
                    let patch = patch_of(&props)?;
                    graph.create_node("FRAME", &parent_id, &patch)?
                }
            }
        };
        layers.insert(guid_string(guid), node.clone());
        root.get_or_insert(node);
    }
    Ok(root)
}

/// `applyStoredReplacedLayers`: puts back the layers instances showed in place of their
/// components' layers, which the instances' records carry as plugin data, and drops that
/// plugin data. An entry whose layer or records are gone is skipped.
fn apply_stored_replaced_layers(
    graph: &mut Graph,
    blobs: &Blobs,
    sources: &IndexMap<JsString, JsString>,
    ids: &[JsString],
) -> R<()> {
    for id in ids {
        let Some(node) = graph.node(id) else { continue };
        if !matches!(node.type_.value(), Some(NodeType::Instance)) {
            continue;
        }
        let entries = node.plugin_data.value().map(Vec::as_slice);
        let Some(stored) = read_plugin_data(entries, &REPLACED_LAYERS) else {
            continue;
        };
        let cleared = with_plugin_data(entries, &REPLACED_LAYERS, None)?;
        graph.update_node(
            id,
            NodePatch(vec![NodeField::Plugindata(Slot::Value(cleared))]),
        )?;
        if graph.owning_instance(id).is_some() {
            continue;
        }
        let JsValue::Array(items) = stored else {
            continue;
        };
        for item in items {
            let JsValue::Object(entry) = item else {
                continue;
            };
            let (Some(JsValue::Array(path)), Some(JsValue::String(records))) =
                (entry.get("path"), entry.get("records"))
            else {
                continue;
            };
            let path: Vec<String> = path
                .iter()
                .filter_map(|part| match part {
                    JsValue::String(text) => Some(String::from_utf16_lossy(text)),
                    _ => None,
                })
                .collect();
            let Some(instance) = graph.node(id).cloned() else {
                continue;
            };
            let target = addressed_layer(graph, sources, &instance, &path);
            let decoded = stored_records(&JsString(records.clone()));
            let (Some(target), Some(decoded)) = (target, decoded) else {
                continue;
            };
            let Some(target_parent) = graph
                .node(&target)
                .and_then(|n| n.parent_id.value().cloned().flatten())
                .filter(|p| !p.0.is_empty())
            else {
                continue;
            };
            let Some(root) = build_records(graph, blobs, sources, &decoded, &target_parent)? else {
                continue;
            };
            if !graph.replace_instance_layer(&target, &root)? {
                graph.delete_node(&root)?;
            }
        }
    }
    Ok(())
}
