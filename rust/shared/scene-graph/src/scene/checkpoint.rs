//! Rollback checkpoints (`checkpoint.ts`, slice S7): [`capture_graph_checkpoint`] and
//! [`capture_edit_checkpoint`].

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

use indexmap::{IndexMap, IndexSet};
use js_value::JsValue;

use super::fields::{FIELD_NAMES, get};
use super::images::Images;
use super::variables::{Collection, Variable};
use super::variations::NODE_KEY_ORDER;
use super::{Graph, GraphResult, Layers, NodeEvent};
use crate::types::{JsString, SceneNode, encode_node};

/// Snapshot of the document state outside its layers (`captureTables`, checkpoint.ts:11).
struct TablesSnapshot {
    variables: IndexMap<JsString, Variable>,
    var_identities: HashMap<JsString, u64>,
    variable_collections: IndexMap<JsString, Collection>,
    active_mode: IndexMap<JsString, JsString>,
    instance_index: IndexMap<JsString, IndexSet<JsString>>,
    connector_ids: IndexSet<JsString>,
    enabled_libraries: IndexMap<JsString, JsValue>,
    /// The buffers the graph has, not copies of every bitmap.
    images: Images,
    image_identities: HashMap<JsString, u64>,
    root_id: JsString,
    document_kind: JsString,
    fig_kiwi_version: Option<f64>,
    fig_schema_deflated: Option<Vec<u8>>,
    document_color_space: JsString,
}

impl TablesSnapshot {
    fn capture(graph: &Graph) -> Self {
        Self {
            variables: graph.vars.variables.clone(),
            var_identities: graph.var_identities.clone(),
            variable_collections: graph.vars.collections.clone(),
            active_mode: graph.vars.active_mode.clone(),
            instance_index: graph.instance_index.clone(),
            connector_ids: graph.connector_ids.clone(),
            enabled_libraries: graph.enabled_libraries.clone(),
            images: graph.images.clone(),
            image_identities: graph.image_identities.clone(),
            root_id: graph.root_id.clone(),
            document_kind: graph.document_kind.clone(),
            fig_kiwi_version: graph.fig_kiwi_version,
            fig_schema_deflated: graph.fig_schema_deflated.clone(),
            document_color_space: graph.document_color_space.clone(),
        }
    }

    fn assert_variables_kept(&self, graph: &Graph) -> GraphResult<()> {
        for (id, before) in &self.variables {
            let after = graph.vars.variables.get(id);
            let same_ref = graph.var_identities.get(id) == self.var_identities.get(id);
            if after.is_none_or(|after| {
                !same_ref
                    || before.id != after.id
                    || before.collection_id != after.collection_id
                    || before.type_ != after.type_
            }) {
                return Err("Error: Atomic tools must not change variable identity".into());
            }
        }
        Ok(())
    }

    fn assert_document_unchanged(&self, graph: &Graph) -> GraphResult<()> {
        let same_images = self.images == graph.images
            && self
                .images
                .keys()
                .all(|id| graph.image_identities.get(id) == self.image_identities.get(id));
        let same_fig_version = match (self.fig_kiwi_version, graph.fig_kiwi_version) {
            (None, None) => true,
            (Some(a), Some(b)) => a == b,
            _ => false,
        };
        if self.variable_collections != graph.vars.collections
            || self.active_mode != graph.vars.active_mode
            || self.instance_index != graph.instance_index
            || self.enabled_libraries != graph.enabled_libraries
            || !same_images
            || graph.root_id != self.root_id
            || graph.document_kind != self.document_kind
            || graph.document_color_space != self.document_color_space
            || !same_fig_version
            || graph.fig_schema_deflated != self.fig_schema_deflated
        {
            return Err(
                "Error: Atomic tools must not change collections, assets or document metadata"
                    .into(),
            );
        }
        Ok(())
    }

    fn restore(&self, graph: &mut Graph) {
        graph.vars.variables = self.variables.clone();
        graph.var_identities = self.var_identities.clone();
        graph.vars.collections = self.variable_collections.clone();
        graph.vars.active_mode = self.active_mode.clone();
        graph.instance_index = self.instance_index.clone();
        graph.connector_ids = self.connector_ids.clone();
        graph.enabled_libraries = self.enabled_libraries.clone();
        graph.images = self.images.clone();
        graph.image_identities = self.image_identities.clone();
        graph.root_id = self.root_id.clone();
        graph.document_kind = self.document_kind.clone();
        graph.fig_kiwi_version = self.fig_kiwi_version;
        graph.fig_schema_deflated = self.fig_schema_deflated.clone();
        graph.document_color_space = self.document_color_space.clone();
    }
}

fn assert_same_nodes(graph: &Graph, node_count: usize, variable_count: usize) -> GraphResult<()> {
    if node_count != graph.nodes.len() || variable_count != graph.vars.variables.len() {
        return Err("Error: Atomic tools must not create or remove nodes or variables".into());
    }
    Ok(())
}

fn assert_hierarchy_kept(
    graph: &Graph,
    node_identities: &HashMap<JsString, u64>,
    before: &SceneNode,
    id: &JsString,
) -> GraphResult<()> {
    let after = graph.nodes.get(id);
    let same_ref = graph.node_identities.get(id) == node_identities.get(id);
    if after.is_none_or(|after| {
        !same_ref
            || before.id != after.id
            || before.type_ != after.type_
            || before.parent_id != after.parent_id
            || before.component_id != after.component_id
            || before.child_ids != after.child_ids
    }) {
        return Err("Error: Atomic tools must not change node hierarchy or identity".into());
    }
    Ok(())
}

/// `announceRestore(graph, failedNodes, changed)` (checkpoint.ts:116).
fn announce_restore(
    graph: &mut Graph,
    failed_nodes: &Layers,
    changed: &[JsString],
) -> GraphResult<()> {
    for (id, node) in failed_nodes.iter() {
        if !graph.nodes.contains_key(id) {
            graph.emit(NodeEvent::Deleted(id.clone(), node.parent_id.clone()))?;
        }
    }
    for id in changed {
        if failed_nodes.contains_key(id)
            && let Some(node) = graph.nodes.get(id)
        {
            let fields = in_key_order(node);
            graph.emit(NodeEvent::Updated(id.clone(), fields))?;
        }
    }
    let created: Vec<Arc<SceneNode>> = graph
        .nodes
        .shared_from(0)
        .filter(|(_, node)| {
            node.id
                .value()
                .is_none_or(|id| !failed_nodes.contains_key(id))
        })
        .map(|(_, node)| Arc::clone(node))
        .collect();
    for node in created {
        graph.emit(NodeEvent::Created(node))?;
    }
    Ok(())
}

fn is_canvas(node: &SceneNode) -> bool {
    node.type_
        .value()
        .is_some_and(|kind| kind.as_str() == "CANVAS")
}

fn page_in_nodes(nodes: &Layers, id: &JsString) -> Option<JsString> {
    let mut current = nodes.get(id)?;
    let mut id = id.clone();
    loop {
        if is_canvas(current) {
            return Some(id);
        }
        let parent = current.parent_id.value()?.clone()?;
        id = parent.clone();
        current = nodes.get(&parent)?;
    }
}

fn page_in_graph(graph: &Graph, id: &JsString) -> Option<JsString> {
    let mut current = graph.node(id)?;
    let mut id = id.clone();
    loop {
        if is_canvas(current) {
            return Some(id);
        }
        let parent = current.parent_id.value()?.clone()?;
        id = parent.clone();
        current = graph.node(&parent)?;
    }
}

/// Whether `current` differs from `saved` (`differs`, checkpoint.ts:221).
/// Compares the typed fields; only a layer they tell apart is compared by its canonical text,
/// where `NaN` equals `NaN`.
fn node_differs(current: &SceneNode, saved: &SceneNode) -> bool {
    // A layer no one has written since is the same one.
    !std::ptr::eq(current, saved) && current != saved && encode_node(current) != encode_node(saved)
}

/// Result of [`capture_graph_checkpoint`] (`checkpoint.ts:134`).
pub struct GraphCheckpoint {
    nodes: Layers,
    node_identities: HashMap<JsString, u64>,
    tables: TablesSnapshot,
}

impl GraphCheckpoint {
    pub fn nodes(&self) -> &Layers {
        &self.nodes
    }

    pub fn variables(&self) -> &IndexMap<JsString, Variable> {
        &self.tables.variables
    }

    /// `checkpoint.assertPropertiesOnly()` (checkpoint.ts:139).
    pub fn assert_properties_only(&self, graph: &Graph) -> GraphResult<()> {
        assert_same_nodes(graph, self.nodes.len(), self.tables.variables.len())?;
        for (id, before) in self.nodes.iter() {
            assert_hierarchy_kept(graph, &self.node_identities, before, id)?;
        }
        self.tables.assert_variables_kept(graph)?;
        self.tables.assert_document_unchanged(graph)
    }

    /// Pages whose layers or variables differ between this checkpoint and `graph`: the pages
    /// `restoreDocumentChange` lays out again after an undo or redo (`document-change.ts:610`).
    /// A variable change also relayouts `current_page`, whose bound values follow their variables.
    pub fn changed_pages(&self, graph: &Graph, current_page: Option<&JsString>) -> Vec<JsString> {
        let mut pages: Vec<JsString> = Vec::new();
        let add = |page: Option<JsString>, pages: &mut Vec<JsString>| {
            if let Some(page) = page
                && !pages.contains(&page)
            {
                pages.push(page);
            }
        };
        for (id, saved) in self.nodes.iter() {
            let current = graph.node(id);
            if current.is_some_and(|current| !node_differs(current, saved)) {
                continue;
            }
            if current.is_some() {
                add(page_in_graph(graph, id), &mut pages);
            }
            add(page_in_nodes(&self.nodes, id), &mut pages);
        }
        for node in graph.nodes() {
            let id = node.id.value().cloned().unwrap_or_default();
            if !self.nodes.contains_key(&id) {
                add(page_in_graph(graph, &id), &mut pages);
            }
        }
        if self.tables.variables != *graph.vars().variables()
            && let Some(page) = current_page
        {
            add(Some(page.clone()), &mut pages);
        }
        pages
    }

    /// `checkpoint.restore()` (checkpoint.ts:146).
    pub fn restore(&self, graph: &mut Graph) -> GraphResult<()> {
        let failed_nodes = graph.nodes.clone();
        graph.nodes = self.nodes.clone();
        graph.node_identities = self.node_identities.clone();
        // Each layer takes a deep copy of its saved fields (`restoreObjects`).
        for id in self.nodes.keys() {
            let token = graph.fresh_identity();
            graph.value_identities.insert(id.clone(), token);
        }
        self.tables.restore(graph);
        graph.clear_abs_pos_cache();
        let changed: Vec<JsString> = graph.nodes.keys().cloned().collect();
        announce_restore(graph, &failed_nodes, &changed)
    }
}

/// `captureGraphCheckpoint(graph)` (checkpoint.ts:134).
pub fn capture_graph_checkpoint(graph: &Graph) -> GraphCheckpoint {
    GraphCheckpoint {
        nodes: graph.nodes.clone(),
        node_identities: graph.node_identities.clone(),
        tables: TablesSnapshot::capture(graph),
    }
}

/// Result of [`capture_edit_checkpoint`] (`checkpoint.ts:247`).
pub struct EditCheckpoint {
    references: Layers,
    node_identities: HashMap<JsString, u64>,
    value_identities: HashMap<JsString, u64>,
    announced: Rc<RefCell<IndexSet<JsString>>>,
    observer: u64,
    tables: TablesSnapshot,
}

impl EditCheckpoint {
    pub fn variables(&self) -> &IndexMap<JsString, Variable> {
        &self.tables.variables
    }

    /// `checkpoint.changedNodes()` (checkpoint.ts:266).
    pub fn changed_nodes(&self, graph: &Graph) -> IndexMap<JsString, SceneNode> {
        let mut changed = IndexMap::new();
        for id in self.announced.borrow().iter() {
            if let Some(saved) = self.references.get(id) {
                changed.insert(id.clone(), saved.clone());
            }
        }
        for (id, node) in graph.nodes.iter() {
            if let Some(saved) = self.references.get(id)
                && !changed.contains_key(id)
                && (graph.value_identities.get(id) != self.value_identities.get(id)
                    || node_differs(node, saved))
            {
                changed.insert(id.clone(), saved.clone());
            }
        }
        changed
    }

    /// `checkpoint.assertPropertiesOnly()` (checkpoint.ts:276).
    pub fn assert_properties_only(
        &self,
        graph: &Graph,
    ) -> GraphResult<IndexMap<JsString, SceneNode>> {
        assert_same_nodes(graph, self.references.len(), self.tables.variables.len())?;
        for id in self.references.keys() {
            if !graph.nodes.contains_key(id)
                || graph.node_identities.get(id) != self.node_identities.get(id)
            {
                return Err(
                    "Error: Atomic tools must not change node hierarchy or identity".into(),
                );
            }
        }
        let changed = self.changed_nodes(graph);
        for (id, before) in &changed {
            assert_hierarchy_kept(graph, &self.node_identities, before, id)?;
        }
        self.tables.assert_variables_kept(graph)?;
        self.tables.assert_document_unchanged(graph)?;
        Ok(changed)
    }

    /// `checkpoint.restore()` (checkpoint.ts:289).
    pub fn restore(&self, graph: &mut Graph) -> GraphResult<()> {
        let changed = self.changed_nodes(graph);
        let failed_nodes = graph.nodes.clone();
        // A changed layer takes back the values it had: the announced ones as a deep copy.
        for id in changed.keys() {
            if self.announced.borrow().contains(id) {
                let token = graph.fresh_identity();
                graph.value_identities.insert(id.clone(), token);
            } else if let Some(token) = self.value_identities.get(id) {
                graph.value_identities.insert(id.clone(), *token);
            } else {
                graph.value_identities.remove(id);
            }
        }
        graph.nodes = self.references.clone();
        graph.node_identities = self.node_identities.clone();
        self.tables.restore(graph);
        graph.clear_abs_pos_cache();
        let changed_ids: Vec<JsString> = changed.keys().cloned().collect();
        announce_restore(graph, &failed_nodes, &changed_ids)
    }

    /// `checkpoint.release()` (checkpoint.ts:256).
    pub fn release(&self, graph: &mut Graph) {
        graph.unobserve_node_changes(self.observer);
    }
}

/// `captureEditCheckpoint(graph)` (checkpoint.ts:247).
pub fn capture_edit_checkpoint(graph: &mut Graph) -> EditCheckpoint {
    let references = graph.nodes.clone();
    let node_identities = graph.node_identities.clone();
    let value_identities = graph.value_identities.clone();
    let announced = Rc::new(RefCell::new(IndexSet::new()));
    let observer = graph.observe_before_hook(Rc::clone(&announced));
    let tables = TablesSnapshot::capture(graph);
    EditCheckpoint {
        references,
        node_identities,
        value_identities,
        announced,
        observer,
        tables,
    }
}

/// `node` as `Object.keys(node)` lists it: `createDefaultNode`'s order, then any other member.
fn in_key_order(node: &SceneNode) -> crate::types::NodePatch {
    let rest = FIELD_NAMES.iter().filter(|n| !NODE_KEY_ORDER.contains(n));
    crate::types::NodePatch(
        NODE_KEY_ORDER
            .iter()
            .chain(rest)
            .filter_map(|name| get(node, name))
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::{capture_graph_checkpoint, node_differs};
    use crate::scene::Graph;
    use crate::types::{JsString, decode_node_patch};
    use std::cell::RefCell;
    use std::rc::Rc;

    fn graph_with_text(letter_spacing: &str) -> (Graph, JsString, JsString) {
        let mut next = 0u64;
        let ids: crate::scene::IdGen = Rc::new(RefCell::new(move |_: &Graph| {
            next += 1;
            format!("0:{next}")
        }));
        let mut graph = Graph::new(ids).expect("graph");
        let page = graph.get_pages(false).into_iter().next().expect("page");
        let props =
            decode_node_patch(&format!(r#"{{"letterSpacing":{letter_spacing}}}"#)).expect("patch");
        let id = graph.create_node("TEXT", &page, &props).expect("text");
        (graph, page, id)
    }

    #[test]
    fn checkpoint_diff_ignores_text_length_key_order() {
        let (mut graph, page, id) = graph_with_text(r#"{"unit":"PIXELS","value":4}"#);
        let saved = capture_graph_checkpoint(&graph);
        graph
            .node_mut(&id)
            .expect("node")
            .text_length_orders
            .letter_spacing = crate::types::KeyOrder(vec!["value", "unit"]);
        let before = saved.nodes.get(&id).expect("saved node");
        let after = graph.node(&id).expect("current node");
        assert!(!node_differs(after, before));
        assert!(saved.changed_pages(&graph, Some(&page)).is_empty());
    }

    /// A checkpoint takes no copy of the layers, and a write after it leaves it as it was.
    #[test]
    fn a_checkpoint_shares_its_layers_until_one_is_written() {
        let (mut graph, page, id) = graph_with_text(r#"{"unit":"PIXELS","value":4}"#);
        let saved = capture_graph_checkpoint(&graph);
        let stands = |graph: &Graph, id| std::ptr::from_ref(graph.node(id).expect("layer"));
        let kept = |id| std::ptr::from_ref(saved.nodes.get(id).expect("kept layer"));
        assert_eq!(stands(&graph, &id), kept(&id));

        let patch = decode_node_patch(r#"{"name":"Written"}"#).expect("patch");
        graph.update_node(&id, patch).expect("write");
        assert_ne!(stands(&graph, &id), kept(&id));
        assert_eq!(stands(&graph, &page), kept(&page));
        let name = |node: &crate::types::SceneNode| node.name.value().cloned();
        assert_eq!(
            name(graph.node(&id).expect("layer")),
            Some("Written".into())
        );
        assert_ne!(
            name(saved.nodes.get(&id).expect("kept")),
            Some("Written".into())
        );

        saved.restore(&mut graph).expect("restore");
        assert_eq!(stands(&graph, &id), kept(&id));
    }
}
