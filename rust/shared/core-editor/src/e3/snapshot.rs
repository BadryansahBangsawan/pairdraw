//! Page snapshots (`editor/history/snapshot/page.ts`): a page's layers and the document's
//! variables, and putting the page back as it was.

use indexmap::IndexMap;
use scene_graph::scene::Graph;
use scene_graph::scene::fields::{PatchExt, to_patch};
use scene_graph::scene::variables::model::{Collection, Variable};
use scene_graph::types::{JsString, NodeField, SceneNode, Slot};

use crate::{Editor, R, child_ids, kind, node_id, unported};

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
    /// `restorePageFromSnapshot(ctx, snapshot)` (page.ts:61), when the snapshot's variables are
    /// the document's.
    pub fn restore_page_from_snapshot(&mut self, g: &mut Graph, snapshot: &PageSnapshot) -> R<()> {
        let Some(page_snap) = snapshot.nodes.values().next() else {
            return Ok(());
        };
        let page_id = node_id(page_snap);
        let Some(page) = g.node(&page_id) else {
            return Ok(());
        };
        let current_children = child_ids(page).to_vec();
        if *g.vars().variables() != snapshot.variables
            || *g.vars().collections() != snapshot.collections
        {
            return Err(unported(
                "restoring a page snapshot whose variables differ from the document's",
            ));
        }
        for child in current_children {
            g.delete_node(&child)?;
        }
        restore_children(g, &snapshot.nodes, &page_id, child_ids(page_snap))?;
        g.clear_abs_pos_cache();
        crate::layout::compute_all_layouts(&mut self.layout, g, Some(&page_id))?;
        if page_id == self.state.current_page_id {
            self.set_selected_ids(Vec::new());
            self.view.hovered_node_id = None;
        }
        self.request_render();
        Ok(())
    }
}
