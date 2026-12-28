//! What a node preview records about each layer it writes (`capture` and `markEdited` of
//! `packages/core/src/editor/node-preview.ts`), as a `runPreviewUpdates` observer.
//!
//! The TS editor passes `runPreviewUpdates` a closure that sees each layer just before a preview
//! write lands. The graph runs no caller closures (ADR-028), so the observer is this record:
//! [`Graph::run_preview_updates_capturing`] lends it to the graph, which fills it in observer
//! order right before each write, and hands it back. The caller reads it to commit or cancel.

use indexmap::{IndexMap, IndexSet};

use super::Graph;
use super::fields::{PatchExt, get};
use crate::types::{Field, JsString, NodeField, NodePatch, SceneNode, Slot};

/// One preview's record of the layers it wrote.
#[derive(Clone, Debug, Default)]
pub struct PreviewCapture {
    /// `originals`: per layer, each field's value before the preview's first write to it, in
    /// the order the fields were first written.
    pub originals: IndexMap<JsString, NodePatch>,
    /// `layoutOnly`: layers only layout wrote, never an edit.
    pub layout_only: IndexSet<JsString>,
    /// `sourcesBefore`: each edited layer's `source` before the preview marked it.
    pub sources_before:
        IndexMap<JsString, Field<crate::types::Shared<crate::types::SourceMetadata>>>,
}

impl PreviewCapture {
    /// `capture(node, changes)`, with `graph.isApplyingLayout` and
    /// `graph.isPreservingSourceMetadata` as they are at the write.
    pub(super) fn capture(
        &mut self,
        node: &mut SceneNode,
        changes: &NodePatch,
        applying_layout: bool,
        preserving_source_metadata: bool,
    ) {
        let id = node.id.value().cloned().unwrap_or_default();
        if !self.originals.contains_key(&id) && applying_layout {
            self.layout_only.insert(id.clone());
        }
        if !applying_layout {
            self.layout_only.shift_remove(&id);
            if !preserving_source_metadata {
                self.mark_edited(&id, node, changes);
            }
        }
        let previous = self.originals.entry(id).or_default();
        let keys: Vec<&str> = changes
            .keys()
            .into_iter()
            .filter(|key| !previous.has(key))
            .collect();
        for key in keys {
            if let Some(value) = get(node, key) {
                previous.put(value);
            }
        }
    }

    /// `markEdited(node, changes)`: the fields count as edited while previewed.
    fn mark_edited(&mut self, id: &JsString, node: &mut SceneNode, changes: &NodePatch) {
        if !self.sources_before.contains_key(id) {
            self.sources_before.insert(id.clone(), node.source.clone());
        }
        if let Field::Value(source) = &mut node.source {
            // `uniq([...editedFields, ...Object.keys(changes)])`.
            let all = source
                .edited_fields
                .drain(..)
                .chain(changes.keys().into_iter().map(JsString::from))
                .collect::<Vec<_>>();
            for key in all {
                if !source.edited_fields.contains(&key) {
                    source.edited_fields.push(key);
                }
            }
        }
    }

    /// The cancel's `node.source = structuredClone(source)` for each marked layer: the marks go
    /// back without a node update, so no event is published.
    pub fn restore_sources_silently(&self, g: &mut Graph) {
        self.restore_sources_silently_except(g, &IndexSet::new());
    }

    /// `restoreSources` silently, leaving the layers in `skip` alone (a deleted layer's
    /// replacement keeps its own source).
    pub fn restore_sources_silently_except(&self, g: &mut Graph, skip: &IndexSet<JsString>) {
        for (id, source) in &self.sources_before {
            if skip.contains(id) {
                continue;
            }
            if let Some(node) = g.nodes.get_mut(id) {
                node.source = source.clone();
            }
        }
    }

    /// `restoreSources(graph, sourcesBefore)` (history/sources.ts:21): the marks go back through
    /// `restoreNodeProperties` while source metadata is preserved.
    pub fn restore_sources(&self, g: &mut Graph) -> Result<(), String> {
        g.preserve_source_metadata_during(|g| {
            for (id, source) in &self.sources_before {
                let field = match source {
                    Field::Value(s) => NodeField::Source(Slot::Value(s.clone())),
                    _ => NodeField::Source(Slot::Undefined),
                };
                g.restore_node_properties(id, NodePatch(vec![field]), &[])?;
            }
            Ok(())
        })
    }
}

/// A `runPreviewUpdates` observer: the script's own (delivered to the sink as
/// [`super::Delivery::PreviewBefore`]) or a [`PreviewCapture`] lent by the caller.
pub(super) enum PreviewObserver {
    Sink,
    Capture(Box<PreviewCapture>),
}
