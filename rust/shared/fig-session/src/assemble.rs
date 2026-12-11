//! `materializeReader`, `createAssemblyState` and `materializeReaderInto` of
//! `packages/fig/src/document/materialize.ts`, for a fresh open and for page loads into a graph
//! no one has edited (`edited` is false).

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use fig_document::reader::Occurrence as Root;
use fig_graph::component_values::{
    link_component_property_values, resolve_variant_property_values,
};
use fig_graph::interpret::closure::{to_occ, to_occurrence};
use fig_graph::interpret::index::id_of;
use fig_graph::interpret::val::{get, guid_string, str_of};
use fig_graph::interpret::{Sink, Tree};
use fig_graph::live_edits::sync_source_layers;
use fig_graph::materialize::{Occ, Options as MaterializeOptions, materialize_instance, patch_of};
use fig_graph::metadata::apply_document_metadata;
use fig_graph::occurrence::{ComponentOccurrence, Occurrence};
use fig_graph::paint_bindings::apply_document_paint_bindings;
use fig_graph::replaced_layers::sync_instances_of_replacing_components;
use fig_graph::resolved_bindings::{apply_document_layout_bindings, apply_document_value_bindings};
use fig_graph::source_children::{
    link_instance_source_children, map_instance_source_children, map_materialized_component_nodes,
};
use fig_graph::variable_resources::{
    ReportKind, VariableResourceReporters, VariableResourceReports, holds_only_modelable_values,
    materialize_variable_resources,
};
use fig_import::convert::{grid_position_from_anchors, map_grid_child_align, node_change_to_props};
use fig_import::prototype::overlay_position_from_figma;
use indexmap::{IndexMap, IndexSet};
use js_value::{JsObject, JsValue};
use scene_graph::scene::Graph;
use scene_graph::scene::transfer::remap_style_run_references;
use scene_graph::types::{
    ComponentPropertyType, Field, JsString, NodeField, NodePatch, NodeType, Slot,
};
use serde_json::Value;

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
    str_of(get(&occ.properties, "type"))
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
        let record = reader.original(at);
        if let Some(id) = id_of(record) {
            record_ids.insert(id);
        }
        match str_of(get(record, "type")) {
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
    let (mut graph, mint) = imported_graph(root, record_ids)?;
    let document_object = match &document {
        Some(record) => Some(js_object(record)?),
        None => None,
    };
    apply_document_metadata(&mut graph, document_object.as_ref())?;
    for (hash, bytes) in &session.archive_images {
        graph.images.insert(js(hash), bytes.clone());
    }
    let objects = resources.iter().map(js_object).collect::<R<Vec<_>>>()?;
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

/// `materializeReader(reader, blobs, options, previous)` for the pages `page_ids` select.
pub(crate) fn materialize_reader(session: &mut Session, page_ids: &[String]) -> R<()> {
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
    graph.apply_imported_state_during(Some(generator), |g| {
        materialize_into(g, state, blobs, &trees, scoped.pages.len(), &plan)
    })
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

fn component_id_map(state: &State) -> HashMap<String, JsString> {
    state
        .component_ids
        .iter()
        .map(|(k, v)| (k.clone(), v.clone()))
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
    for (index, id) in nodes {
        let Some(occ) = all.iter().find(|o| o.index == *index) else {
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

struct Pass<'a> {
    graph: &'a mut Graph,
    state: &'a mut State,
    blobs: &'a Rc<Value>,
    placements: HashMap<String, String>,
    existing_node_ids: HashSet<JsString>,
    layout_scales: IndexMap<JsString, f64>,
    derived_sizes: IndexMap<JsString, (f64, f64)>,
    linked: Vec<(JsString, Value)>,
}

impl Pass<'_> {
    fn collect_overlay_placements(&mut self, occ: &Occ) {
        let record = &occ.properties;
        let placement =
            str_of(get(record, "overlayPositionType")).and_then(overlay_position_from_figma);
        if let (Some(guid), Some(placement)) = (
            get(record, "guid").filter(|g| fig_import::rec::truthy(g)),
            placement,
        ) {
            self.placements
                .insert(guid_string(guid), placement.to_owned());
        }
        for child in &occ.children {
            self.collect_overlay_placements(child);
        }
    }

    /// `createShells(occurrence, parentId, parentRecord)`.
    fn create_shells(
        &mut self,
        occ: &Occ,
        parent_id: &JsString,
        parent_record: Option<&Value>,
    ) -> R<()> {
        if occ.main_component_id.is_some() {
            return Ok(());
        }
        let source = js(&occ.source_id);
        if let Some(existing) = self.state.sources.get(&source).cloned() {
            for child in &occ.children {
                self.create_shells(child, &existing, Some(&occ.properties))?;
            }
            return Ok(());
        }
        let mut props = node_change_to_props(
            &occ.properties,
            self.blobs,
            "source",
            Some(&self.placements),
        )
        .map_err(fig_import::rec::thrown)?;
        let node_type = props
            .shift_remove("nodeType")
            .and_then(|v| v.as_str().map(str::to_owned))
            .unwrap_or_default();
        if node_type == "DOCUMENT" || node_type == "VARIABLE" {
            return Err(format!("Error: Unsupported scene type {node_type}"));
        }
        if let Some(parent) = parent_record
            && let Some(position) = grid_position_from_anchors(&occ.properties, parent)
                .map_err(fig_import::rec::thrown)?
            && fig_import::rec::truthy(&position)
        {
            props.insert("gridPosition".into(), position);
        }
        for key in ["gridChildHorizontalAlign", "gridChildVerticalAlign"] {
            if let Some(value) = get(&occ.properties, key) {
                props.insert(
                    key.into(),
                    Value::String(map_grid_child_align(value).to_owned()),
                );
            }
        }
        let patch = patch_of(&props)?;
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
            crate::codecs::read(self.graph, &node, &node_type, &occ.properties, self.blobs)?;
            if node_type == "CONNECTOR" {
                self.linked.push((node.clone(), occ.properties.clone()));
            }
        }
        for child in &occ.children {
            self.create_shells(child, &node, Some(&occ.properties))?;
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
                let component_ids = component_id_map(self.state);
                let built =
                    materialize_instance(self.graph, &parent_id, child, &component_ids, &options)?;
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

/// `materializeReaderInto(pages, plan, blobs, state, load)` with `edited` false.
fn materialize_into(
    graph: &mut Graph,
    state: &mut State,
    blobs: &Rc<Value>,
    trees: &[Tree],
    page_count: usize,
    plan: &[fig_document::reader::Construction],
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
    };
    let page_occs: Vec<Occ> = (0..page_count)
        .map(|i| to_occ(&trees[i].arena, trees[i].root))
        .collect();
    let page_lights: Vec<Occurrence> = (0..page_count)
        .map(|i| to_occurrence(&trees[i].arena, trees[i].root))
        .collect();
    for page in &page_occs {
        pass.collect_overlay_placements(page);
    }
    let root = pass.graph.root_id().clone();
    for page in &page_occs {
        pass.create_shells(page, &root, None)?;
    }
    for item in plan {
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
        let tree = &trees[item.occurrence.tree];
        let occ = to_occ(&tree.arena, item.occurrence.node);
        let light = to_occurrence(&tree.arena, item.occurrence.node);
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
        let component_ids = component_id_map(pass.state);
        let built = materialize_instance(pass.graph, &parent_id, &occ, &component_ids, &options)?;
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
    for (page, light) in page_occs.iter().zip(&page_lights) {
        pass.populate(page, light)?;
    }
    let page_nodes = pass.collect_added();
    apply_stored_replaced_layers(pass.graph, &page_nodes)?;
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

/// `applyStoredReplacedLayers`: only the check that no instance carries stored layers.
fn apply_stored_replaced_layers(graph: &Graph, ids: &[JsString]) -> R<()> {
    for id in ids {
        let Some(node) = graph.node(id) else { continue };
        if !matches!(node.type_.value(), Some(NodeType::Instance)) {
            continue;
        }
        let stored = node.plugin_data.value().is_some_and(|entries| {
            entries
                .iter()
                .any(|e| e.plugin_id == js("pairdraw") && e.key == js("replacedLayers"))
        });
        if stored {
            return Err("Unported: stored replaced layers (applyStoredReplacedLayers)".to_owned());
        }
    }
    Ok(())
}
