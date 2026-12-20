//! The editor operations the browser snapshot logic calls (the `Editor` subsets of
//! `node/apply.ts` and `node/panel.ts`). The native editor implements this trait; the parity
//! harness records its calls.

use serde_json::Value;

use crate::browser_node::PluginDataEntry;

/// One node as the snapshot logic reads it: its `pluginData` entries and its fills (as JSON fill
/// objects, in document order).
#[derive(Clone, Debug, PartialEq)]
pub struct NodeSnapshot {
    pub plugin_data: Vec<PluginDataEntry>,
    pub fills: Vec<Value>,
}

/// The props a new browser snapshot layer is created with (`graph.createNode` overrides).
#[derive(Clone, Debug, PartialEq)]
pub struct ImageNodeProps {
    pub name: String,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub fills: Vec<Value>,
    pub plugin_data: Vec<PluginDataEntry>,
}

/// A `graph.updateNode(id, patch)` change.
#[derive(Clone, Debug, PartialEq)]
pub struct NodePatch {
    pub width: Option<f64>,
    pub height: Option<f64>,
    pub fills: Option<Vec<Value>>,
    pub plugin_data: Option<Vec<PluginDataEntry>>,
}

pub trait BrowserEditor {
    /// `editor.graph.getNode(nodeId)`.
    fn node(&self, node_id: &str) -> Option<NodeSnapshot>;
    /// `editor.state.currentPageId`.
    fn current_page_id(&self) -> String;
    /// `editor.recordEdit({label}, run)`; the operations that follow are the edit's body and one
    /// undo step.
    fn record_edit(&mut self, label: &str);
    /// `editor.graph.images.set(hash, png)`.
    fn store_image(&mut self, hash: &str, png: &[u8]);
    /// `editor.graph.createNode('RECTANGLE', pageId, props)`; returns the new node's id.
    fn create_image_node(&mut self, kind: &str, page_id: &str, props: ImageNodeProps) -> String;
    /// `editor.graph.updateNode(nodeId, patch)`.
    fn update_node(&mut self, node_id: &str, patch: NodePatch);
    /// `editor.updateNodeWithUndo(nodeId, { pluginData }, label)`.
    fn update_plugin_data_with_undo(
        &mut self,
        node_id: &str,
        plugin_data: Vec<PluginDataEntry>,
        label: &str,
    );
    /// `editor.select([id])`.
    fn select(&mut self, ids: &[String]);
}
