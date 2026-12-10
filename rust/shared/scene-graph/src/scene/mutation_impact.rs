//! What a run of edits touched (slice S7): `mutation-impact.ts`. The TS recorder is an
//! `onNodeEvents` subscriber; here [`SceneMutationImpact::record`] reads the node events the caller
//! drains from the graph's journal, in delivery order.

use indexmap::IndexSet;

use super::{Delivery, Graph, NodeEvent, truthy_id};
use crate::types::{Field, JsString};

/// `CollectedSceneMutation<T>` (mutation-impact.ts:25).
#[derive(Clone, Debug)]
pub struct CollectedSceneMutation<T> {
    pub result: T,
    pub impact: SceneMutationImpact,
}

/// `collectSceneMutation(graph, operation)` (mutation-impact.ts:70): runs `operation` against
/// `graph` while recording node events appended to its journal into a fresh
/// [`SceneMutationImpact`], returning both the operation's result and the impact.
pub fn collect_scene_mutation<T, F>(
    graph: &mut Graph,
    operation: F,
) -> Result<CollectedSceneMutation<T>, String>
where
    F: FnOnce(&mut Graph) -> Result<T, String>,
{
    let start = graph.journal.borrow().len();
    let result = operation(graph)?;
    let mut impact = SceneMutationImpact::new();
    let journal = graph.journal.borrow();
    for (delivery, _) in journal.iter().skip(start) {
        if let Delivery::Node(event) = delivery {
            impact.record(event);
        }
    }
    drop(journal);
    Ok(CollectedSceneMutation { result, impact })
}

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
