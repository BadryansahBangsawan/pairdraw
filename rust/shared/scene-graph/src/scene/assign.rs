//! Silent field writes for readers that build layers in place (the `.pen` reader writes fields
//! with `Object.assign(node, ...)` and no events). Filled by the pen-graph lane.
//!
//! A TS reader holds the node object `getNode` or `createNode` returned and writes its fields:
//! no event, no change hook, no instance reindex, no position-cache reset. These commands do the
//! same to the stored node, so a port can write where the TS writes.

use super::fields::assign;
use super::{Graph, GraphResult};
use crate::types::{JsString, NodePatch, SceneNode};

impl Graph {
    /// `Object.assign(graph.getNode(id), changes)`: writes the fields in place, silently. A
    /// missing node is an error (the TS would throw on `undefined`).
    pub fn assign_in_place(&mut self, id: &JsString, changes: &NodePatch) -> GraphResult<()> {
        let node = self
            .nodes
            .get_mut(id)
            .ok_or_else(|| format!("TypeError: no node {id} to write"))?;
        assign(node, changes);
        Ok(())
    }

    /// Every field of the stored node `node.id` replaced by `node`'s, silently: a reader that
    /// edits a copy of the node and writes it back. The id must name a stored node.
    pub fn replace_in_place(&mut self, node: SceneNode) -> GraphResult<()> {
        let id = node.id.value().cloned().unwrap_or_default();
        let stored = self
            .nodes
            .get_mut(&id)
            .ok_or_else(|| format!("TypeError: no node {id} to write"))?;
        *stored = node;
        Ok(())
    }
}
