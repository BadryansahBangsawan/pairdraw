//! Node previews (`editor/node-preview.ts`): one owned edit that writes layers as previews,
//! every layer its layout moves included, then commits as one undo step or cancels back.
//!
//! The graph fills a [`PreviewCapture`] right before each preview write
//! ([`Graph::run_preview_updates_capturing`]), as the TS `capture` observer does. The editor's
//! `node:deleted` subscription is observed after each operation ([`Self::observe_preview_events`]);
//! the `selection:changed`, `page:changed` and `graph:replaced` subscriptions, and the cancel
//! `setReadOnly` makes, are not ported.

use std::rc::Rc;

use indexmap::IndexSet;
use scene_graph::scene::fields::{PatchExt, get};
use scene_graph::scene::group_bounds::GroupFit;
use scene_graph::scene::preview_capture::PreviewCapture;
use scene_graph::scene::undo::Program;
use scene_graph::scene::values::deep_eq;
use scene_graph::scene::{Graph, NodeEvent};
use scene_graph::types::{JsString, NodePatch};
use sg_script::RecordedEvent;

use super::mode;
use crate::{Act, Editor, R, assert_node_editable};

/// A preview begun with `beginNodePreview(label)`; it stays here once closed, so later calls on
/// it do nothing, as on the TS object.
#[derive(Clone, Debug, Default)]
pub struct Preview {
    label: JsString,
    capture: PreviewCapture,
    targets: IndexSet<JsString>,
    closed: bool,
    /// Whether `ctx.beginInteractiveEdit()` ran and its release has not.
    interacting: bool,
}

/// A committed preview's undo step: the edits, the layers only layout wrote, the marks before
/// the preview, and the group fits that followed.
#[derive(Debug)]
pub struct PreviewStep {
    edits: Vec<Edit>,
    capture: PreviewCapture,
    fits: Vec<GroupFit>,
}

#[derive(Debug)]
struct Edit {
    id: JsString,
    before: NodePatch,
    after: NodePatch,
}

/// `pick(node, Object.keys(before))`: the node's own members of those keys, in that order.
fn pick(g: &Graph, id: &JsString, keys: &NodePatch) -> Option<NodePatch> {
    let node = g.node(id)?;
    let mut picked = NodePatch::default();
    for key in keys.keys() {
        if let Some(value) = get(node, key) {
            picked.put(value);
        }
    }
    Some(picked)
}

/// es-toolkit `isEqual` of two field records.
fn same_record(a: &NodePatch, b: &NodePatch) -> bool {
    a.0.len() == b.0.len()
        && a.0.iter().all(|f| {
            let other = b.field(f.name());
            other.is_some() && deep_eq(Some(f), other)
        })
}

/// `placedByParent(graph, id)`: an auto layout frame places this layer.
fn placed_by_parent(g: &Graph, id: &JsString) -> bool {
    let parent = g
        .node(id)
        .and_then(|n| n.parent_id.value().cloned().flatten())
        .unwrap_or_default();
    g.node(&parent).is_some_and(|p| mode(p) != "NONE")
}

impl Editor {
    /// `cancelNodePreviews()`.
    pub fn cancel_node_previews(&mut self, g: &mut Graph) -> R<()> {
        self.cancel_preview(g)
    }

    /// `beginNodePreview(label)`: cancels the open preview and opens a new one.
    pub fn begin_node_preview(&mut self, g: &mut Graph, label: JsString) -> R<()> {
        self.cancel_node_previews(g)?;
        self.layout.preview = Some(Preview {
            label,
            ..Preview::default()
        });
        Ok(())
    }

    fn open_preview(&self) -> Option<&Preview> {
        self.layout.preview.as_ref().filter(|p| !p.closed)
    }

    /// `close()`: ends the interaction the preview began.
    fn close_preview(&mut self) {
        let Some(p) = self.layout.preview.as_mut() else {
            return;
        };
        p.closed = true;
        // The driver's stored preview (`previewClosed`) closes with the editor's.
        if self.layout.driver_preview_closed == Some(false) {
            self.layout.driver_preview_closed = Some(true);
        }
        if std::mem::take(&mut p.interacting) {
            self.request_repaint();
        }
    }

    /// `preview.update(id, changes)`: the editor's `updateNode` as a preview.
    pub fn preview_update(&mut self, g: &mut Graph, id: &JsString, changes: NodePatch) -> R<()> {
        if self.open_preview().is_none() || g.node(id).is_none() {
            return Ok(());
        }
        if self.preview_geometry_noop(g, id, &changes) {
            let mut begin_interaction = false;
            if let Some(p) = self.layout.preview.as_mut() {
                p.targets.insert(id.clone());
                begin_interaction = !std::mem::replace(&mut p.interacting, true);
            }
            if begin_interaction {
                self.request_repaint();
            }
            if let Err(error) = assert_node_editable(g, id) {
                self.cancel_preview(g)?;
                return Err(error);
            }
            self.request_repaint();
            return Ok(());
        }
        let mut capture = PreviewCapture::default();
        let mut begin_interaction = false;
        if let Some(p) = self.layout.preview.as_mut() {
            p.targets.insert(id.clone());
            begin_interaction = !std::mem::replace(&mut p.interacting, true);
            capture = std::mem::take(&mut p.capture);
        }
        if begin_interaction {
            self.request_repaint();
        }
        let result = assert_node_editable(g, id).and_then(|()| {
            g.run_preview_updates_capturing(&mut capture, |g| {
                self.update_node_in_preview(g, id, &changes)
            })
        });
        if let Some(p) = self.layout.preview.as_mut() {
            p.capture = capture;
        }
        match result {
            Ok(()) => {
                self.request_repaint();
                Ok(())
            }
            Err(error) => {
                self.cancel_preview(g)?;
                Err(error)
            }
        }
    }

    /// `preview.commit()`: one undo step with every layer the preview changed.
    pub fn commit_preview(&mut self, g: &mut Graph) -> R<()> {
        let Some(p) = self.open_preview() else {
            return Ok(());
        };
        let targets: Vec<JsString> = p.targets.iter().cloned().collect();
        for id in &targets {
            if let Err(error) = assert_node_editable(g, id) {
                self.cancel_preview(g)?;
                return Err(error);
            }
        }
        let Some(p) = self.open_preview() else {
            return Ok(());
        };
        let label = p.label.clone();
        let capture = p.capture.clone();
        let mut edits = Vec::new();
        for (id, before) in &capture.originals {
            let Some(after) = pick(g, id, before) else {
                continue;
            };
            if !same_record(before, &after) {
                edits.push(Edit {
                    id: id.clone(),
                    before: before.clone(),
                    after,
                });
            }
        }
        self.close_preview();
        if edits.is_empty() {
            if !capture.originals.is_empty() {
                self.request_render();
            }
            return Ok(());
        }
        for edit in &edits {
            g.update_node_preview(&edit.id, edit.before.clone())?;
        }
        let mut step = PreviewStep {
            edits,
            capture,
            fits: Vec::new(),
        };
        self.apply_preview(g, &step, true)?;
        let mut parents: Vec<JsString> = Vec::new();
        for edit in &step.edits {
            if placed_by_parent(g, &edit.id) {
                continue;
            }
            let parent = g
                .node(&edit.id)
                .and_then(|n| n.parent_id.value().cloned().flatten())
                .unwrap_or_default();
            if !parents.contains(&parent) {
                parents.push(parent);
            }
        }
        parents.retain(|p| !p.0.is_empty());
        let mut counted = 0.0;
        for parent in parents {
            if let Some(fit) = g.fit_enclosing_groups(&[parent], &mut counted)? {
                step.fits.push(fit);
            }
        }
        for fit in &step.fits {
            g.redo_group_fit(fit)?;
        }
        // The commit's writes repeat values layout already applied during the preview.
        for edit in &step.edits {
            g.layout_clear_dirty_node(&edit.id);
        }
        let step = Rc::new(step);
        self.push(
            g,
            &label,
            Program::Run(Act::Preview(step.clone(), true)),
            Program::Run(Act::Preview(step, false)),
        );
        Ok(())
    }

    /// The `node:deleted` subscription: a deleted layer clears or restores an open preview.
    /// The subscription runs inside the operation at the first matching delete, so layers that
    /// delete in the same batch (and any node since recreated with their id) are left alone.
    pub(crate) fn observe_preview_events(
        &mut self,
        g: &mut Graph,
        events: &[RecordedEvent],
    ) -> R<()> {
        let Some(trigger) = self.open_preview().and_then(|preview| {
            events.iter().position(|recorded| {
                matches!(
                    &recorded.event,
                    NodeEvent::Deleted(id, _)
                        if preview.targets.contains(id)
                            || preview.capture.originals.contains_key(id)
                )
            })
        }) else {
            return Ok(());
        };
        let skipped: IndexSet<JsString> = events[..=trigger]
            .iter()
            .filter_map(|recorded| match &recorded.event {
                NodeEvent::Deleted(id, _) => Some(id.clone()),
                _ => None,
            })
            .collect();
        let capture = self
            .open_preview()
            .map(|preview| preview.capture.clone())
            .unwrap_or_default();
        self.close_preview();
        for (id, previous) in &capture.originals {
            if skipped.contains(id) {
                continue;
            }
            g.update_node_preview(id, previous.clone())?;
            g.layout_clear_dirty_node(id);
        }
        capture.restore_sources_silently_except(g, &skipped);
        if !capture.originals.is_empty() {
            self.request_render();
        }
        Ok(())
    }

    /// `preview.cancel()`: the layers take their values back.
    pub fn cancel_preview(&mut self, g: &mut Graph) -> R<()> {
        let Some(p) = self.open_preview() else {
            return Ok(());
        };
        let capture = p.capture.clone();
        self.close_preview();
        for (id, previous) in &capture.originals {
            g.update_node_preview(id, previous.clone())?;
            g.layout_clear_dirty_node(id);
        }
        capture.restore_sources_silently(g);
        if !capture.originals.is_empty() {
            self.request_render();
        }
        Ok(())
    }

    /// `apply(direction)`: `after` (`true`) or `before` (`false`) values to every edited layer.
    fn apply_preview(&mut self, g: &mut Graph, step: &PreviewStep, after: bool) -> R<()> {
        for edit in &step.edits {
            let values = if after { &edit.after } else { &edit.before }.clone();
            if step.capture.layout_only.contains(&edit.id) {
                g.with_layout_mutations(|g| g.update_node(&edit.id, values))?;
            } else {
                g.update_node(&edit.id, values)?;
            }
        }
        if !after {
            step.capture.restore_sources(g)?;
        }
        self.request_render();
        Ok(())
    }

    /// A committed preview's redo (`true`) or undo (`false`).
    pub(crate) fn run_preview_act(
        &mut self,
        g: &mut Graph,
        step: &PreviewStep,
        redo: bool,
    ) -> R<()> {
        if redo {
            self.apply_preview(g, step, true)?;
            for fit in &step.fits {
                g.redo_group_fit(fit)?;
            }
        } else {
            for fit in &step.fits {
                g.undo_group_fit(fit)?;
            }
            self.apply_preview(g, step, false)?;
        }
        Ok(())
    }
}
