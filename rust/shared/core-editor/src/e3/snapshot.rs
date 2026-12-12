//! Page snapshots (`editor/history/snapshot/page.ts`): a page's layers and the document's
//! variables, and putting the page back as it was.

use indexmap::IndexMap;
use scene_graph::scene::Graph;
use scene_graph::scene::fields::{PatchExt, to_patch};
use scene_graph::scene::variables::model::{Collection, Variable};
use scene_graph::types::{JsString, NodeField, SceneNode, Slot};

use crate::{Editor, R, child_ids, kind, node_id};

/// `PageSnapshot` (page.ts:16).
#[derive(Debug)]
pub struct PageSnapshot {
    nodes: IndexMap<JsString, SceneNode>,
    variables: IndexMap<JsString, Variable>,
    collections: IndexMap<JsString, Collection>,
}

/// `snapshotPage(graph, pageId)` (page.ts:22).
pub fn snapshot_page(g: &Graph, page: &JsString) -> PageSnapshot {
    fn walk(g: &Graph, id: &JsString, nodes: &mut IndexMap<JsString, SceneNode>) {
        let Some(node) = g.node(id) else { return };
        nodes.insert(id.clone(), node.clone());
        for child in child_ids(node) {
            walk(g, child, nodes);
        }
    }
    let mut nodes = IndexMap::new();
    walk(g, page, &mut nodes);
    PageSnapshot {
        nodes,
        variables: g.vars().variables().clone(),
        collections: g.vars().collections().clone(),
    }
}

/// `restoreChildren(graph, snapshot, parentId, childIds)` (page.ts:85).
fn restore_children(
    g: &mut Graph,
    snapshot: &IndexMap<JsString, SceneNode>,
    parent: &JsString,
    children: &[JsString],
) -> R<()> {
    for child in children {
        let Some(snap) = snapshot.get(child) else {
            continue;
        };
        let mut props = to_patch(snap);
        props.drop_key("parentId");
        props.drop_key("childIds");
        props.put(NodeField::Childids(Slot::Value(Vec::new())));
        g.create_node(kind(snap), parent, &props)?;
        let index = crate::index_of(children, child);
        g.insert_child_at(&node_id(snap), parent, index)?;
        restore_children(g, snapshot, &node_id(snap), child_ids(snap))?;
    }
    Ok(())
}

impl Editor {
    /// `restorePageFromSnapshot(ctx, snapshot)` (page.ts:61): the page and its variables.
    pub fn restore_page_from_snapshot(&mut self, g: &mut Graph, snapshot: &PageSnapshot) -> R<()> {
        let Some(page_snap) = snapshot.nodes.values().next() else {
            return Ok(());
        };
        let page_id = node_id(page_snap);
        let Some(page) = g.node(&page_id) else {
            return Ok(());
        };
        let current_children = child_ids(page).to_vec();
        // `changedVariables`: what differs now, plus every variable of a changed collection.
        let changed_collections: std::collections::HashSet<JsString> = snapshot
            .collections
            .keys()
            .chain(g.vars().collections().keys())
            .filter(|id| g.vars().collections().get(*id) != snapshot.collections.get(*id))
            .cloned()
            .collect();
        let mut changed_variables: Vec<JsString> = snapshot
            .variables
            .keys()
            .chain(g.vars().variables().keys())
            .filter(|id| g.vars().variables().get(*id) != snapshot.variables.get(*id))
            .cloned()
            .collect();
        for variable in g
            .vars()
            .variables()
            .values()
            .chain(snapshot.variables.values())
        {
            if changed_collections.contains(&variable.collection_id) {
                changed_variables.push(variable.id.clone());
            }
        }
        // `restoreRecords`: the tables hold exactly the snapshot's records. The app writes the
        // maps directly, so no observer hears a variable change here either.
        g.run_outside_edits(|g| -> R<()> {
            for id in g.vars().collections().keys().cloned().collect::<Vec<_>>() {
                if !snapshot.collections.contains_key(&id) {
                    g.remove_collection(&id)?;
                }
            }
            for collection in snapshot.collections.values() {
                g.add_collection(collection.clone())?;
            }
            for id in g.vars().variables().keys().cloned().collect::<Vec<_>>() {
                if !snapshot.variables.contains_key(&id) {
                    g.remove_variable(&id)?;
                }
            }
            for variable in snapshot.variables.values() {
                g.add_variable(variable.clone())?;
            }
            Ok(())
        })?;
        for child in current_children {
            g.delete_node(&child)?;
        }
        restore_children(g, &snapshot.nodes, &page_id, child_ids(page_snap))?;
        g.clear_abs_pos_cache();
        crate::layout::compute_all_layouts(&mut self.layout, g, Some(&page_id))?;
        // Layers on other pages that bind a restored variable take its restored value.
        if !changed_variables.is_empty() {
            self.reconcile_variable_layouts(g, &crate::e7::Scope::Variables(changed_variables))?;
        }
        if page_id == self.state.current_page_id {
            self.set_selected_ids(Vec::new());
            self.view.hovered_node_id = None;
        }
        self.request_render();
        Ok(())
    }
}
