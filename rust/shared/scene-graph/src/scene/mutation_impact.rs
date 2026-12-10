//! What a run of edits touched (slice S7): `mutation-impact.ts`. The TS recorder is an
//! `onNodeEvents` subscriber; here [`SceneMutationImpact::record`] reads the node events the caller
//! drains from the graph's journal, in delivery order.

use indexmap::IndexSet;

use super::{NodeEvent, truthy_id};
use crate::types::{Field, JsString};

/// `SceneMutationImpact` (mutation-impact.ts:5); each set keeps insertion order.
#[derive(Clone, Debug, Default)]
pub struct SceneMutationImpact {
    pub changed_node_ids: IndexSet<JsString>,
    pub previous_parent_ids: IndexSet<JsString>,
    pub current_parent_ids: IndexSet<JsString>,
    pub created_node_ids: IndexSet<JsString>,
    pub deleted_node_ids: IndexSet<JsString>,
}

fn truthy(parent: &Field<Option<JsString>>) -> Option<&JsString> {
    truthy_id(parent)
}

impl SceneMutationImpact {
    /// `createSceneMutationImpact()` (mutation-impact.ts:13).
    pub fn new() -> Self {
        Self::default()
    }

    /// One handler call of `recordSceneMutations` (mutation-impact.ts:31) whose `shouldRecord()`
    /// answered true; events it has no handler for are ignored.
    pub fn record(&mut self, event: &NodeEvent) {
        match event {
            NodeEvent::Created(node) => {
                let id = node.id.value().cloned().unwrap_or_default();
                self.created_node_ids.insert(id.clone());
                self.changed_node_ids.insert(id);
                if let Some(parent) = truthy(&node.parent_id) {
                    self.current_parent_ids.insert(parent.clone());
                }
            }
            NodeEvent::Updated(id, _) => {
                self.changed_node_ids.insert(id.clone());
            }
            NodeEvent::Deleted(id, parent) => {
                if let Some(parent) = truthy(parent) {
                    self.previous_parent_ids.insert(parent.clone());
                }
                self.deleted_node_ids.insert(id.clone());
                self.changed_node_ids.insert(id.clone());
            }
            NodeEvent::Reparented(id, old_parent, new_parent) => {
                self.changed_node_ids.insert(id.clone());
                if let Some(parent) = truthy(old_parent) {
                    self.previous_parent_ids.insert(parent.clone());
                }
                self.current_parent_ids.insert(new_parent.clone());
            }
            NodeEvent::Reordered(id, parent, _, previous) => {
                self.changed_node_ids.insert(id.clone());
                if let Some(previous) = truthy(previous)
                    && previous != parent
                {
                    self.previous_parent_ids.insert(previous.clone());
                }
                self.current_parent_ids.insert(parent.clone());
            }
            NodeEvent::PreviewUpdated(..) => {}
        }
    }

    /// `mutationLayoutScopeIds(impact)` (mutation-impact.ts:82).
    pub fn layout_scope_ids(&self) -> Vec<JsString> {
        let mut ids: IndexSet<JsString> = IndexSet::new();
        for id in self
            .changed_node_ids
            .iter()
            .chain(&self.previous_parent_ids)
            .chain(&self.current_parent_ids)
        {
            ids.insert(id.clone());
        }
        ids.into_iter().collect()
    }
}
