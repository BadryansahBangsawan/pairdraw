//! Guides: `guides.ts` (slice S2). The set of layers that carry guides, kept current from node
//! events as `ownerSet` keeps it, and the owners on one page.
//!
//! The TS set listens on the graph itself. Here the caller feeds it the node events it saw, in
//! delivery order: [`GuideOwners::created`], [`GuideOwners::updated`] with the node as it was when
//! the `updated` handler ran, and [`GuideOwners::deleted`].

use indexmap::IndexSet;

use super::{Graph, GraphResult, NodeEvent};
use crate::types::{Field, JsString, NodeField, SceneNode, Slot};

const NO_GUIDES: &str = "TypeError: Cannot read properties of undefined (reading 'length')";

/// `node.guides.length > 0`, throwing as JavaScript does when `guides` is undefined.
fn carries_guides(node: &SceneNode) -> GraphResult<bool> {
    match &node.guides {
        Field::Value(guides) => Ok(!guides.is_empty()),
        Field::Absent | Field::Undefined => Err(NO_GUIDES.into()),
    }
}

/// What the `ownerSet` handlers throw on, at delivery: a created node without guides, or an
/// update that sets `guides` to `undefined` (the handler reads the updated node's `guides`).
pub fn guide_event_check(event: &NodeEvent) -> GraphResult<()> {
    match event {
        NodeEvent::Created(node) => carries_guides(node).map(|_| ()),
        NodeEvent::Updated(_, changes)
            if changes
                .0
                .iter()
                .any(|f| matches!(f, NodeField::Guides(Slot::Undefined))) =>
        {
            Err(NO_GUIDES.into())
        }
        _ => Ok(()),
    }
}

/// `ownerSet(graph)` (guides.ts:14): the ids of layers with guides, in the order a JS `Set` keeps.
#[derive(Clone, Debug, Default)]
pub struct GuideOwners {
    owners: IndexSet<JsString>,
}

impl GuideOwners {
    /// The set as `ownerSet` first builds it, from every node in the graph's order.
    pub fn scan(graph: &Graph) -> GraphResult<Self> {
        let mut owners = IndexSet::new();
        for node in graph.nodes() {
            if carries_guides(node)? {
                owners.insert(node.id.value().cloned().unwrap_or_default());
            }
        }
        Ok(GuideOwners { owners })
    }

    /// `track(node, id)` (guides.ts:19).
    fn track(&mut self, node: Option<&SceneNode>, id: &JsString) {
        if node.is_some_and(|n| matches!(&n.guides, Field::Value(g) if !g.is_empty())) {
            self.owners.insert(id.clone());
        } else {
            self.owners.shift_remove(id);
        }
    }

    /// The `created` handler.
    pub fn created(&mut self, node: &SceneNode) {
        let id = node.id.value().cloned().unwrap_or_default();
        self.track(Some(node), &id);
    }

    /// The `updated` handler: `node` is `graph.getNode(id)` when the handler ran.
    pub fn updated(&mut self, id: &JsString, changes: &[NodeField], node: Option<&SceneNode>) {
        if changes.iter().any(|f| matches!(f, NodeField::Guides(_))) {
            self.track(node, id);
        }
    }

    /// The `deleted` handler.
    pub fn deleted(&mut self, id: &JsString) {
        self.owners.shift_remove(id);
    }

    /// `guideOwnersOnPage(graph, pageId)` (guides.ts:40) over this set: the ids of the owners that
    /// still carry guides and sit on `page_id`.
    pub fn on_page(&self, graph: &Graph, page_id: &JsString) -> Vec<JsString> {
        self.owners
            .iter()
            .filter(|id| {
                graph
                    .node(id)
                    .is_some_and(|n| matches!(&n.guides, Field::Value(g) if !g.is_empty()))
                    && graph.page_of(id).as_ref() == Some(page_id)
            })
            .cloned()
            .collect()
    }
}
