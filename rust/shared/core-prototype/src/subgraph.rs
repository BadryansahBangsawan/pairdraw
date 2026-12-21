//! `io/subgraph.ts` for play's private copies: `extractPageContext` and `findPageId`.
//!
//! `core-editor` owns the same port for export, but its `e9::subgraph` module is crate-private,
//! so play carries the slice it needs over the public `pairdraw-scene-graph` API. When the lead
//! exposes `core_editor::e9::subgraph::extract_page_context`, this copy can give way to it.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use indexmap::{IndexMap, IndexSet};
use scene_graph::scene::transfer::style_run_references;
use scene_graph::scene::{Graph, IdGen};
use scene_graph::types::{Field, JsString, SceneNode};

use crate::play::{child_ids, kind};

/// `ExtractOptions`.
#[derive(Clone, Copy, Debug, Default)]
pub struct ExtractOptions {
    /// Every variant of an instance's set, not only its main component, so it can switch variant.
    pub component_sets: bool,
    /// The source's variables, collections and images copied into the copy, as `shareTables`
    /// shares them in TS (the Rust graph owns its tables, so sharing copies them once).
    pub share_tables: bool,
}

type Ids = IndexSet<JsString>;

fn parent_id(node: &SceneNode) -> Option<&JsString> {
    parent_node_id_ref(node)
}

fn parent_node_id_ref(node: &SceneNode) -> Option<&JsString> {
    match &node.parent_id {
        Field::Value(Some(id)) if !id.0.is_empty() => Some(id),
        _ => None,
    }
}

fn include_referenced_styles(source: &Graph, ids: &mut Ids) {
    let mut referenced: Ids = IndexSet::new();
    for id in ids.iter() {
        let Some(node) = source.node(id) else {
            continue;
        };
        let runs = node.style_runs.value().map_or(&[][..], Vec::as_slice);
        let mut cited: Vec<&JsString> = [
            &node.fill_style_id,
            &node.stroke_style_id,
            &node.text_style_id,
            &node.effect_style_id,
            &node.grid_style_id,
        ]
        .into_iter()
        .filter_map(|field| match field {
            Field::Value(Some(style)) if !style.0.is_empty() => Some(style),
            _ => None,
        })
        .collect();
        let from_runs = style_run_references(runs);
        cited.extend(from_runs.styles.iter());
        for style in cited {
            referenced.insert(style.clone());
        }
    }
    if referenced.is_empty() {
        return;
    }
    for node in source.nodes() {
        let defined = matches!(node.shared_style_type, Field::Value(Some(_)));
        let source_id = node.source.value().and_then(|s| s.id.as_ref());
        if defined
            && let Some(source_id) = source_id
            && !source_id.0.is_empty()
            && referenced.contains(source_id)
            && let Some(id) = node.id.value()
        {
            ids.insert(id.clone());
        }
    }
}

fn depth_of(source: &Graph, id: &JsString) -> usize {
    let mut depth = 0;
    let mut current = source.node(id);
    while let Some(parent) = current.and_then(parent_id) {
        depth += 1;
        current = source.node(parent);
    }
    depth
}

fn new_graph() -> Result<Graph, String> {
    let mut counter = 0u64;
    let ids: IdGen = Rc::new(RefCell::new(move |_: &Graph| {
        counter += 1;
        format!("play-mint:{counter}")
    }));
    Graph::new(ids)
}

fn collect_descendants(source: &Graph, id: &JsString, out: &mut Ids) {
    if out.contains(id) {
        return;
    }
    out.insert(id.clone());
    let Some(node) = source.node(id) else {
        return;
    };
    for child in child_ids(node) {
        collect_descendants(source, child, out);
    }
}

fn collect_ancestors(source: &Graph, id: &JsString, out: &mut Ids) {
    let mut current = source.node(id);
    while let Some(parent) = current.and_then(parent_id) {
        out.insert(parent.clone());
        current = source.node(parent);
    }
}

fn resolve_instance_component_id(source: &Graph, component_id: &JsString) -> JsString {
    let mut seen: Ids = IndexSet::new();
    let mut current = component_id.clone();
    while seen.insert(current.clone()) {
        let node = source.node(&current);
        let next = node
            .filter(|n| kind(n) == "INSTANCE")
            .and_then(|n| match &n.component_id {
                Field::Value(Some(id)) if !id.0.is_empty() => Some(id),
                _ => None,
            });
        match next {
            Some(next) => current = next.clone(),
            None => return current,
        }
    }
    component_id.clone()
}

fn collect_component_dependencies(source: &Graph, ids: &mut Ids, component_sets: bool) {
    let mut changed = true;
    while changed {
        changed = false;
        let snapshot: Vec<JsString> = ids.iter().cloned().collect();
        for id in snapshot {
            let Some(node) = source.node(&id) else {
                continue;
            };
            if kind(node) != "INSTANCE" {
                continue;
            }
            let Some(component) = (match &node.component_id {
                Field::Value(Some(id)) if !id.0.is_empty() => Some(id),
                _ => None,
            }) else {
                continue;
            };
            let component_id = resolve_instance_component_id(source, component);
            let set = source
                .node(&component_id)
                .and_then(parent_id)
                .and_then(|p| source.node(p))
                .filter(|s| kind(s) == "COMPONENT_SET");
            let dependency = match (component_sets, set) {
                (true, Some(set)) => set.id.value().cloned().unwrap_or(component_id),
                _ => component_id,
            };
            if ids.contains(&dependency) {
                continue;
            }
            let before = ids.len();
            collect_ancestors(source, &dependency, ids);
            collect_descendants(source, &dependency, ids);
            changed |= ids.len() != before;
        }
    }
}

fn collect_selection_ids(source: &Graph, node_ids: &[JsString], component_sets: bool) -> Ids {
    let mut ids: Ids = IndexSet::new();
    ids.insert(source.root_id().clone());
    let mut page_ids: Ids = IndexSet::new();
    for node_id in node_ids {
        if source.node(node_id).is_none() {
            continue;
        }
        let mut current = source.node(node_id).and_then(parent_id).cloned();
        while let Some(ancestor) = current {
            if source
                .node(&ancestor)
                .is_some_and(|node| kind(node) == "CANVAS")
            {
                page_ids.insert(ancestor.clone());
                break;
            }
            ids.insert(ancestor.clone());
            current = source.node(&ancestor).and_then(parent_id).cloned();
        }
        collect_descendants(source, node_id, &mut ids);
    }
    for page in page_ids {
        ids.insert(page);
    }
    collect_component_dependencies(source, &mut ids, component_sets);
    ids
}

/// `findPageId(source, nodeId)` (`io/subgraph.ts:238`): the CANVAS page holding a node (itself
/// included).
pub fn find_page_id(source: &Graph, node_id: &JsString) -> Option<JsString> {
    source.page_of(node_id)
}

fn collect_variable_closure(source: &Graph, id: &JsString, out: &mut Ids) {
    if out.contains(id) {
        return;
    }
    let Some(variable) = source.vars().variables().get(id) else {
        return;
    };
    out.insert(id.clone());
    for (_, value) in &variable.values_by_mode.0 {
        for reference in value.references() {
            collect_variable_closure(source, &reference, out);
        }
    }
}

fn copy_referenced_tables(source: &Graph, graph: &mut Graph) -> Result<(), String> {
    let mut image_hashes: Ids = IndexSet::new();
    let mut variable_ids: Ids = IndexSet::new();
    let nodes: Vec<SceneNode> = graph.nodes().cloned().collect();
    for node in &nodes {
        for fill in node.fills.value().map_or(&[][..], Vec::as_slice) {
            if fill.type_.as_str() == "IMAGE"
                && let Field::Value(hash) = &fill.image_hash
                && !hash.0.is_empty()
            {
                image_hashes.insert(hash.clone());
            }
        }
        let runs = node.style_runs.value().map_or(&[][..], Vec::as_slice);
        let mut bound: Vec<JsString> = node
            .bound_variables
            .value()
            .map(|b| b.0.iter().map(|(_, v)| v.clone()).collect())
            .unwrap_or_default();
        bound.extend(style_run_references(runs).variables);
        for variable_id in &bound {
            collect_variable_closure(source, variable_id, &mut variable_ids);
        }
    }
    for hash in &image_hashes {
        if let Some(image) = source.images.get(hash) {
            graph.images.insert(hash.clone(), image.clone());
        }
    }
    for variable_id in &variable_ids {
        let Some(variable) = source.vars().variables().get(variable_id) else {
            continue;
        };
        if let Some(collection) = source.vars().collections().get(&variable.collection_id)
            && !graph.vars().collections().contains_key(&collection.id)
        {
            let mut copy = collection.clone();
            copy.variable_ids = Vec::new();
            graph.add_collection(copy)?;
        }
        graph.add_variable(variable.clone())?;
    }
    Ok(())
}

/// `extractPageContext(source, pageId, nodeIds, options)`: the copy of the page and layers play
/// reads, with the components its instances use and, when asked, every variant of their sets.
pub fn extract_page_context(
    source: &Graph,
    page_ids: &[JsString],
    node_ids: &[JsString],
    options: ExtractOptions,
) -> Result<Graph, String> {
    let mut ids = collect_selection_ids(source, node_ids, options.component_sets);
    for page in page_ids {
        ids.insert(page.clone());
    }
    clone_into_graph(source, ids, options)
}

fn clone_into_graph(
    source: &Graph,
    mut ids: Ids,
    options: ExtractOptions,
) -> Result<Graph, String> {
    let mut graph = new_graph()?;
    let root = source.root_id().clone();
    for (collection, mode) in source.vars().active_mode() {
        graph.set_active_mode(collection.clone(), mode.clone());
    }
    graph.fig_kiwi_version = source.fig_kiwi_version;
    graph.fig_schema_deflated = source.fig_schema_deflated.clone();
    graph.document_color_space = source.document_color_space.clone();
    graph.document_kind = source.document_kind.clone();

    include_referenced_styles(source, &mut ids);

    let mut sorted: Vec<JsString> = ids.iter().cloned().collect();
    // Root first, then by depth, equal depths in the order the ids were added (a stable sort).
    sorted.sort_by_key(|id| (*id != root, depth_of(source, id)));
    let mut nodes: IndexMap<JsString, SceneNode> = IndexMap::new();
    for id in &sorted {
        if let Some(node) = source.node(id) {
            nodes.insert(id.clone(), node.clone());
        }
    }
    if let Some(root_node) = nodes.get_mut(&root) {
        root_node.parent_id = Field::Value(None);
        let kept: Vec<JsString> = child_ids(root_node)
            .iter()
            .filter(|id| ids.contains(*id))
            .cloned()
            .collect();
        root_node.child_ids = Field::Value(kept);
    }
    for id in &sorted {
        if *id == root {
            continue;
        }
        let in_copy = source
            .node(id)
            .and_then(parent_id)
            .is_some_and(|p| ids.contains(p));
        let Some(node) = nodes.get_mut(id) else {
            continue;
        };
        if !in_copy {
            node.parent_id = Field::Value(Some(root.clone()));
            // The ancestor that set a mode is not in the copy, so the node keeps what it inherited.
            node.variable_modes = Field::Value(source.resolved_variable_modes(id));
        }
        let kept: Vec<JsString> = child_ids(node)
            .iter()
            .filter(|child| ids.contains(*child))
            .cloned()
            .collect();
        node.child_ids = Field::Value(kept);
    }
    graph.replace_nodes(nodes, root);

    if options.share_tables {
        graph.images = source.images.clone();
        for collection in source.vars().collections().values() {
            graph.add_collection(collection.clone())?;
        }
        for variable in source.vars().variables().values() {
            graph.add_variable(variable.clone())?;
        }
    } else {
        copy_referenced_tables(source, &mut graph)?;
    }
    graph.clear_abs_pos_cache();
    graph.drain();
    Ok(graph)
}

/// A graph whose nodes are keyed by id, for tests of the copy's shape.
pub type NodeMap = HashMap<JsString, SceneNode>;
