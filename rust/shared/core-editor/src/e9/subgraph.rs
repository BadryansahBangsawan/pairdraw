//! `io/subgraph.ts`: the copy of a graph an export or a preview reads (`extractExportGraph`,
//! `extractPageContext`): the chosen layers with their ancestors, the components their instances
//! use, the styles they cite, and the images and variables they need.

use std::rc::Rc;

use indexmap::{IndexMap, IndexSet};
use scene_graph::scene::transfer::style_run_references;
use scene_graph::scene::{Graph, IdGen};
use scene_graph::types::{Field, JsString, SceneNode};

use crate::R;
use crate::kind;

/// `ExtractOptions`.
#[derive(Clone, Copy, Debug, Default)]
pub struct Options {
    pub component_sets: bool,
    pub share_tables: bool,
}

/// `ExportTarget` of `io/types.ts`; any scope but these four reads as the document.
#[derive(Clone, Debug)]
pub enum Target {
    Document,
    Page(JsString),
    Selection(Vec<JsString>),
    Node(JsString),
}

/// `ExtractedGraph`.
pub struct Extracted {
    pub graph: Graph,
    pub page_id: Option<JsString>,
    pub node_ids: Vec<JsString>,
}

type Ids = IndexSet<JsString>;

fn truthy(field: &Field<Option<JsString>>) -> Option<&JsString> {
    match field {
        Field::Value(Some(id)) if !id.0.is_empty() => Some(id),
        _ => None,
    }
}

fn parent_id(node: &SceneNode) -> Option<&JsString> {
    truthy(&node.parent_id)
}

fn children(node: &SceneNode) -> &[JsString] {
    node.child_ids.value().map_or(&[], Vec::as_slice)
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
        .filter_map(truthy)
        .collect();
        let from_runs = style_run_references(runs);
        cited.extend(from_runs.styles.iter());
        for style in cited {
            referenced.insert(style.clone());
        }
    }
    // Style definitions can sit anywhere in the document; only layers that use one need the search.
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

fn new_graph(source: &Graph) -> R<Graph> {
    let mut prefix = String::from("copy-mint:");
    loop {
        let prefix_units: Vec<u16> = prefix.encode_utf16().collect();
        if !source.nodes().any(|node| {
            node.id
                .value()
                .is_some_and(|id| id.0.starts_with(&prefix_units))
        }) {
            break;
        }
        prefix.insert(0, '_');
    }
    let mut counter = 0u64;
    let ids: IdGen = Rc::new(std::cell::RefCell::new(move |_: &Graph| {
        counter += 1;
        format!("{prefix}{counter}")
    }));
    Graph::new(ids)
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

/// The images and variables the copied layers use, with their collections, copied in.
fn copy_referenced_tables(source: &Graph, graph: &mut Graph) -> R<()> {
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
        let collection = source.vars().collections().get(&variable.collection_id);
        if let Some(collection) = collection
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

fn clone_into_graph(source: &Graph, mut ids: Ids, options: Options) -> R<Graph> {
    let mut graph = new_graph(source)?;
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
        let kept: Vec<JsString> = children(root_node)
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
        let kept: Vec<JsString> = children(node)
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

fn collect_descendants(source: &Graph, id: &JsString, out: &mut Ids) {
    if out.contains(id) {
        return;
    }
    out.insert(id.clone());
    let Some(node) = source.node(id) else {
        return;
    };
    for child in children(node) {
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
            .and_then(|n| truthy(&n.component_id));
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
            let Some(component) = truthy(&node.component_id) else {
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

/// The parents from the root down to `id`'s own parent.
fn ancestor_chain(source: &Graph, id: &JsString) -> Vec<JsString> {
    let mut chain = Vec::new();
    let mut current = source.node(id);
    while let Some(parent) = current.and_then(parent_id) {
        chain.push(parent.clone());
        current = source.node(parent);
    }
    chain.reverse();
    chain
}

fn collect_selection_ids(source: &Graph, node_ids: &[JsString], component_sets: bool) -> Ids {
    let mut ids: Ids = IndexSet::new();
    ids.insert(source.root_id().clone());
    let mut page_ids: Ids = IndexSet::new();
    for node_id in node_ids {
        if source.node(node_id).is_none() {
            continue;
        }
        for ancestor in ancestor_chain(source, node_id) {
            if source.node(&ancestor).is_some_and(|a| kind(a) == "CANVAS") {
                page_ids.insert(ancestor.clone());
            }
            ids.insert(ancestor);
        }
        collect_descendants(source, node_id, &mut ids);
    }
    for page in page_ids {
        ids.insert(page);
    }
    collect_component_dependencies(source, &mut ids, component_sets);
    ids
}

fn page_node_ids(source: &Graph, page_id: &JsString) -> Ids {
    let mut ids: Ids = IndexSet::new();
    ids.insert(source.root_id().clone());
    collect_descendants(source, page_id, &mut ids);
    collect_component_dependencies(source, &mut ids, false);
    ids
}

fn root_node_ids(source: &Graph) -> Ids {
    source
        .nodes()
        .filter_map(|n| n.id.value().cloned())
        .collect()
}

/// `extractPageContext(source, pageId, nodeIds, options)`.
pub fn extract_page_context(
    source: &Graph,
    page_ids: &[JsString],
    node_ids: &[JsString],
    options: Options,
) -> R<Graph> {
    let mut ids = collect_selection_ids(source, node_ids, options.component_sets);
    for page in page_ids {
        ids.insert(page.clone());
    }
    clone_into_graph(source, ids, options)
}

/// `extractExportGraph(source, target)`.
pub fn extract_export_graph(source: &Graph, target: &Target) -> R<Extracted> {
    match target {
        Target::Page(page_id) => {
            let graph =
                clone_into_graph(source, page_node_ids(source, page_id), Options::default())?;
            let page = graph.node(page_id);
            Ok(Extracted {
                page_id: page.and_then(|p| p.id.value().cloned()),
                node_ids: page.map(|p| children(p).to_vec()).unwrap_or_default(),
                graph,
            })
        }
        Target::Selection(node_ids) => {
            let graph = clone_into_graph(
                source,
                collect_selection_ids(source, node_ids, false),
                Options::default(),
            )?;
            let page_id = node_ids
                .first()
                .filter(|first| !first.0.is_empty())
                .and_then(|first| source.node(first))
                .and_then(|first| first.id.value())
                .and_then(|first| {
                    ancestor_chain(source, first)
                        .into_iter()
                        .find(|id| source.node(id).is_some_and(|n| kind(n) == "CANVAS"))
                });
            let kept = node_ids
                .iter()
                .filter(|id| graph.node(id).is_some())
                .cloned()
                .collect();
            Ok(Extracted {
                graph,
                page_id,
                node_ids: kept,
            })
        }
        Target::Node(node_id) => {
            extract_export_graph(source, &Target::Selection(vec![node_id.clone()]))
        }
        Target::Document => {
            let graph = clone_into_graph(source, root_node_ids(source), Options::default())?;
            let first = graph.get_pages(false).into_iter().next();
            Ok(Extracted {
                page_id: first.clone(),
                node_ids: first
                    .and_then(|id| graph.node(&id).map(|p| children(p).to_vec()))
                    .unwrap_or_default(),
                graph,
            })
        }
    }
}
