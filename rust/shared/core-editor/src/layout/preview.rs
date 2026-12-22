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

    /// Applies several preview updates as one batch: the same writes, preview capture and undo
    /// step as calling [`Editor::preview_update`] for each, with one layout pass at the end for
    /// the top-most updated layers. Falls back to sequential updates when layout is not clean
    /// and settled at the start, so every update sees the state a sequential preview would.
    pub fn preview_update_many(
        &mut self,
        g: &mut Graph,
        updates: Vec<(JsString, NodePatch)>,
    ) -> R<()> {
        if self.open_preview().is_none() {
            return Ok(());
        }
        let has_instance = updates.iter().any(|(id, _)| {
            g.node(id).is_some_and(|node| {
                node.type_
                    .value()
                    .is_some_and(|kind| kind.as_str() == "INSTANCE")
            }) || g.find_instance_ancestor(id).is_some()
        });
        if !g.layout_dirty_is_empty() || !g.layout_is_settled() || has_instance {
            for (id, changes) in updates {
                self.preview_update(g, &id, changes)?;
            }
            return Ok(());
        }
        if !updates.iter().any(|(id, _)| g.node(id).is_some()) {
            return Ok(());
        }
        let mut capture = PreviewCapture::default();
        let mut begin_interaction = false;
        if let Some(p) = self.layout.preview.as_mut() {
            begin_interaction = !std::mem::replace(&mut p.interacting, true);
            capture = std::mem::take(&mut p.capture);
        }
        if begin_interaction {
            self.request_repaint();
        }
        let result = g.run_preview_updates_capturing(&mut capture, |g| {
            let mut layout_ids: Vec<JsString> = Vec::new();
            for (id, changes) in &updates {
                if g.node(id).is_none() {
                    continue;
                }
                if let Some(p) = self.layout.preview.as_mut() {
                    p.targets.insert(id.clone());
                }
                if self.preview_geometry_noop_with_clean(g, id, changes, true) {
                    assert_node_editable(g, id)?;
                    continue;
                }
                assert_node_editable(g, id)?;
                if self.preview_update_deferred(g, id, changes)? {
                    if !layout_ids.contains(id) {
                        layout_ids.push(id.clone());
                    }
                } else {
                    g.layout_clear_dirty_node(id);
                }
            }
            let roots: Vec<JsString> = layout_ids
                .iter()
                .filter(|id| {
                    let mut parent = g
                        .node(id)
                        .and_then(|n| n.parent_id.value().cloned().flatten());
                    while let Some(parent_id) = parent {
                        if layout_ids.contains(&parent_id) {
                            return false;
                        }
                        parent = g
                            .node(&parent_id)
                            .and_then(|n| n.parent_id.value().cloned().flatten());
                    }
                    true
                })
                .cloned()
                .collect();
            for root in roots {
                self.run_layout_for_node(g, &root)?;
            }
            Ok(())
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

#[cfg(test)]
mod tests {
    use super::*;
    use scene_graph::scene::layout::enforced_aspect_ratio;
    use scene_graph::scene::{Delivery, Flags, NodeEvent};
    use scene_graph::types::{Field, NodeField, Slot, encode_node, encode_node_patch};

    fn num(field: &Field<f64>) -> f64 {
        field.value().copied().unwrap_or(f64::NAN)
    }

    fn assert_same_document(seq: &Graph, batch: &Graph, context: &str) {
        let seq_nodes: Vec<&scene_graph::types::SceneNode> = seq.nodes().collect();
        let batch_nodes: Vec<&scene_graph::types::SceneNode> = batch.nodes().collect();
        assert_eq!(seq_nodes, batch_nodes, "{context}");
    }

    fn event_text(event: &(Delivery, Flags)) -> String {
        match &event.0 {
            Delivery::Node(NodeEvent::Created(node)) => {
                format!("created:{}", encode_node(node))
            }
            Delivery::Node(NodeEvent::Updated(id, changes)) => {
                format!("updated:{}:{}", id.spelled(), encode_node_patch(changes))
            }
            Delivery::Node(NodeEvent::PreviewUpdated(id, changes)) => {
                format!(
                    "previewUpdated:{}:{}",
                    id.spelled(),
                    encode_node_patch(changes)
                )
            }
            Delivery::Node(NodeEvent::Deleted(id, parent)) => {
                format!("deleted:{}:{:?}", id.spelled(), parent)
            }
            Delivery::Node(NodeEvent::Reparented(id, old, new)) => {
                format!("reparented:{}:{:?}:{}", id.spelled(), old, new.spelled())
            }
            Delivery::Node(NodeEvent::Reordered(id, parent, index, previous)) => {
                format!(
                    "reordered:{}:{}:{}:{:?}",
                    id.spelled(),
                    parent.spelled(),
                    index,
                    previous
                )
            }
            Delivery::Before { observer, node } => {
                format!("before:{observer}:{}", encode_node(node))
            }
            Delivery::ObserverCreated { observer, id } => {
                format!("observerCreated:{observer}:{id:?}")
            }
            Delivery::BeforeVariables { observer } => format!("beforeVariables:{observer}"),
            Delivery::PreviewBefore { id, changes } => {
                format!("previewBefore:{id:?}:{}", encode_node_patch(changes))
            }
        }
    }

    fn axis_updates(
        g: &Graph,
        id: &JsString,
        axis: &str,
        value: f64,
    ) -> Vec<(JsString, NodePatch)> {
        let Some(node) = g.node(id) else {
            panic!("no layer");
        };
        let width = axis == "HORIZONTAL";
        let mut patch = if g.layout_sizing(node, axis) == "FIXED" {
            NodePatch::default()
        } else {
            g.layout_sizing_updates(node, axis, "FIXED")
        };
        let (w, h) = (num(&node.width), num(&node.height));
        let size = match enforced_aspect_ratio(node) {
            Some(ratio) if width => (value, value / ratio),
            Some(ratio) => (value * ratio, value),
            None if width => (value, h),
            None => (w, value),
        };
        patch.0.push(NodeField::Width(Slot::Value(size.0)));
        patch.0.push(NodeField::Height(Slot::Value(size.1)));
        let originals = g.collect_resize_descendants(id).ok().flatten();
        let placed = originals
            .as_ref()
            .and_then(|o| {
                g.compute_constrained_resize_changes(id, (w, h), size, o)
                    .ok()
            })
            .unwrap_or_default();
        let mut updates = vec![(id.clone(), patch)];
        updates.extend(placed);
        updates
    }

    fn apply_updates(
        g: &mut Graph,
        editor: &mut Editor,
        batched: bool,
        updates: Vec<(JsString, NodePatch)>,
    ) -> R<()> {
        if batched {
            editor.preview_update_many(g, updates)?;
        } else {
            for (id, changes) in updates {
                editor.preview_update(g, &id, changes)?;
            }
        }
        Ok(())
    }

    fn apply_axis(
        g: &mut Graph,
        editor: &mut Editor,
        layer: &JsString,
        axis: &str,
        value: f64,
        batched: bool,
    ) -> R<()> {
        let updates = axis_updates(g, layer, axis, value);
        let label = if axis == "HORIZONTAL" {
            "Change width"
        } else {
            "Change height"
        };
        editor.begin_node_preview(g, JsString::from(label))?;
        apply_updates(g, editor, batched, updates)?;
        editor.commit_preview(g)
    }

    fn apply_two_in_one_preview(
        g: &mut Graph,
        editor: &mut Editor,
        layer: &JsString,
        width: f64,
        height: f64,
        batched: bool,
    ) -> R<()> {
        editor.begin_node_preview(g, JsString::from("Change width"))?;
        let first = axis_updates(g, layer, "HORIZONTAL", width);
        apply_updates(g, editor, batched, first)?;
        let second = axis_updates(g, layer, "VERTICAL", height);
        apply_updates(g, editor, batched, second)?;
        editor.commit_preview(g)
    }

    fn open_fixture(name: &str) -> (Graph, Editor, Vec<JsString>) {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../parity/fixtures/").to_owned() + name;
        let bytes = std::fs::read(&path).unwrap_or_else(|error| panic!("read {path}: {error}"));
        let (mut session, _info) =
            crate::e9::open_session_with_info(&bytes, fig_session::Populate::All)
                .unwrap_or_else(|error| panic!("open {name}: {error}"));
        let pages = session.graph.get_pages(false);
        let mut layout_state = super::super::State::default();
        let _ = session.graph.apply_derived_layout_during(|g| {
            super::super::compute_all_layouts(&mut layout_state, g, None)
        });
        for page in &pages {
            let mut layout_state = super::super::State::default();
            let _ = session.graph.apply_derived_layout_during(|g| {
                super::super::compute_all_layouts(&mut layout_state, g, Some(page))
            });
        }
        let editor = Editor::new(&session.graph).expect("editor");
        session.graph.drain();
        (session.graph, editor, pages)
    }

    fn layers_with_children(g: &Graph, pages: &[JsString]) -> Vec<JsString> {
        let root = g.root_id();
        let mut layers: Vec<JsString> = g
            .nodes()
            .filter_map(|node| {
                let id = node.id.value()?;
                (id != root
                    && !pages.contains(id)
                    && node
                        .child_ids
                        .value()
                        .is_some_and(|children| !children.is_empty()))
                .then(|| id.clone())
            })
            .collect();
        layers.sort_by_key(|id| id.spelled());
        layers
    }

    fn parent_is_auto(g: &Graph, layer: &JsString) -> bool {
        g.node(layer)
            .and_then(|node| node.parent_id.value().and_then(|parent| parent.clone()))
            .and_then(|parent| g.node(&parent))
            .is_some_and(|parent| {
                parent
                    .layout_mode
                    .value()
                    .is_some_and(|mode| mode.as_str() != "NONE")
            })
    }

    fn has_fill_and_hug_children(g: &Graph, layer: &JsString) -> bool {
        let Some(node) = g.node(layer) else {
            return false;
        };
        let Some(children) = node.child_ids.value() else {
            return false;
        };
        let mut fill = false;
        let mut hug = false;
        for child in children {
            let Some(child_node) = g.node(child) else {
                continue;
            };
            for axis in ["HORIZONTAL", "VERTICAL"] {
                match g.layout_sizing(child_node, axis) {
                    "FILL" => fill = true,
                    "HUG" => hug = true,
                    _ => {}
                }
            }
        }
        fill && hug
    }

    fn has_locked_ratio(g: &Graph, layer: &JsString) -> bool {
        g.node(layer)
            .is_some_and(|node| enforced_aspect_ratio(node).is_some())
    }

    fn descendant_count(g: &Graph, id: &JsString) -> usize {
        let mut count = 0usize;
        let mut stack = vec![id.clone()];
        while let Some(current) = stack.pop() {
            let Some(node) = g.node(&current) else {
                continue;
            };
            if let Some(children) = node.child_ids.value() {
                count += children.len();
                stack.extend(children.iter().cloned());
            }
        }
        count
    }

    fn choose_layers(g: &Graph, pages: &[JsString]) -> (Vec<JsString>, [usize; 3]) {
        const CAP: usize = 4;
        let all = layers_with_children(g, pages);
        let counts = [
            all.iter().filter(|id| parent_is_auto(g, id)).count(),
            all.iter()
                .filter(|id| has_fill_and_hug_children(g, id))
                .count(),
            all.iter().filter(|id| has_locked_ratio(g, id)).count(),
        ];
        let mut chosen: Vec<JsString> = Vec::new();
        let categories = [
            |g: &Graph, id: &JsString| parent_is_auto(g, id),
            |g: &Graph, id: &JsString| has_fill_and_hug_children(g, id),
            |g: &Graph, id: &JsString| has_locked_ratio(g, id),
        ];
        for check in categories {
            let matching: Vec<&JsString> = all.iter().filter(|id| check(g, id)).collect();
            if let Some(first) = matching
                .into_iter()
                .min_by_key(|id| descendant_count(g, id))
                .cloned()
                && !chosen.contains(&first)
            {
                chosen.push(first);
            }
        }
        for page in pages {
            let on_page = |id: &JsString| {
                g.node(id)
                    .and_then(|node| node.parent_id.value().and_then(|parent| parent.clone()))
                    == Some(page.clone())
            };
            if !all.iter().any(&on_page) || chosen.iter().any(&on_page) {
                continue;
            }
            if let Some(first) = all.iter().find(|id| on_page(id) && !chosen.contains(id)) {
                chosen.push(first.clone());
            }
        }
        if all.len() <= CAP {
            for id in &all {
                if !chosen.contains(id) {
                    chosen.push(id.clone());
                }
            }
        } else if chosen.len() < CAP {
            let remaining: Vec<&JsString> = all.iter().filter(|id| !chosen.contains(id)).collect();
            let want = CAP - chosen.len();
            for slot in 0..want {
                let index = slot * remaining.len() / want;
                let id = remaining[index].clone();
                if !chosen.contains(&id) {
                    chosen.push(id);
                }
            }
        }
        (chosen, counts)
    }

    fn size_values(value: f64) -> [f64; 4] {
        [
            (value * 0.5).max(1.0),
            value * 1.5 + 8.0,
            1.0,
            (value * 0.5).floor().max(10.0) + 0.5,
        ]
    }

    fn assert_step(
        seq_g: &mut Graph,
        seq_e: &mut Editor,
        batch_g: &mut Graph,
        batch_e: &mut Editor,
        context: &str,
        run: impl Fn(&mut Graph, &mut Editor, bool) -> R<()>,
    ) -> R<()> {
        seq_g.drain();
        batch_g.drain();
        run(seq_g, seq_e, false)?;
        run(batch_g, batch_e, true)?;
        assert_same_document(seq_g, batch_g, &format!("{context}: document after commit"));
        assert_eq!(
            seq_e.undo.undo_label(),
            batch_e.undo.undo_label(),
            "{context}: undo label"
        );
        let seq_events: Vec<String> = seq_g.drain().iter().map(event_text).collect();
        let batch_events: Vec<String> = batch_g.drain().iter().map(event_text).collect();
        if seq_events != batch_events {
            let first = seq_events
                .iter()
                .zip(batch_events.iter())
                .position(|(a, b)| a != b);
            let detail = first.map_or_else(String::new, |_at| {
                let list = |events: &[String]| {
                    events
                        .iter()
                        .take(20)
                        .map(|event| format!("    {}", &event[..event.len().min(160)]))
                        .collect::<Vec<_>>()
                        .join("\n")
                };
                format!(
                    "\n  seq:\n{}\n  batch:\n{}",
                    list(&seq_events),
                    list(&batch_events)
                )
            });
            panic!(
                "{context}: node events differ: sequential={} batched={} first={first:?}{detail}",
                seq_events.len(),
                batch_events.len()
            );
        }
        seq_e.undo_or_redo(seq_g, false)?;
        batch_e.undo_or_redo(batch_g, false)?;
        assert_same_document(seq_g, batch_g, &format!("{context}: after undo"));
        seq_e.undo_or_redo(seq_g, true)?;
        batch_e.undo_or_redo(batch_g, true)?;
        assert_same_document(seq_g, batch_g, &format!("{context}: after redo"));
        seq_g.drain();
        batch_g.drain();
        Ok(())
    }

    #[test]
    fn preview_update_many_matches_sequential_width_edit() -> R<()> {
        let mut total_layers = 0usize;
        for name in ["gold-preview.fig", "slots.fig", "design-system.fig"] {
            let (mut seq_g, mut seq_e, pages) = open_fixture(name);
            let (mut batch_g, mut batch_e, _) = open_fixture(name);
            let (chosen, counts) = choose_layers(&seq_g, &pages);
            total_layers += chosen.len();
            eprintln!(
                "{name}: {} pages, {} layers with children, chosen {} (auto-parent {}, fill+hug {}, ratio {})",
                pages.len(),
                layers_with_children(&seq_g, &pages).len(),
                chosen.len(),
                counts[0],
                counts[1],
                counts[2]
            );
            for layer in &chosen {
                let (w, h) = {
                    let node = seq_g.node(layer).expect("layer");
                    (num(&node.width), num(&node.height))
                };
                for value in size_values(w) {
                    assert_step(
                        &mut seq_g,
                        &mut seq_e,
                        &mut batch_g,
                        &mut batch_e,
                        &format!("{name} width {layer:?} -> {value}"),
                        |g, e, batched| apply_axis(g, e, layer, "HORIZONTAL", value, batched),
                    )?;
                }
                for value in size_values(h) {
                    assert_step(
                        &mut seq_g,
                        &mut seq_e,
                        &mut batch_g,
                        &mut batch_e,
                        &format!("{name} height {layer:?} -> {value}"),
                        |g, e, batched| apply_axis(g, e, layer, "VERTICAL", value, batched),
                    )?;
                }
                let (big_w, small_h) = (w * 1.25 + 6.0, (h * 0.75).max(1.0));
                assert_step(
                    &mut seq_g,
                    &mut seq_e,
                    &mut batch_g,
                    &mut batch_e,
                    &format!("{name} two updates {layer:?}"),
                    |g, e, batched| apply_two_in_one_preview(g, e, layer, big_w, small_h, batched),
                )?;
            }
        }
        eprintln!("preview_update_many: ran {total_layers} layers");
        Ok(())
    }
}
