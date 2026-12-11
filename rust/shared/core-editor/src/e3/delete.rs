//! Delete and duplicate (`editor/clipboard.ts`), with the subtree snapshots their undo steps keep
//! (`history/subtree.ts`) and the restore of deleted layers (`clipboard/history.ts`).

use std::rc::Rc;

use indexmap::IndexMap;
use scene_graph::scene::Graph;
use scene_graph::scene::coordinate::Bounds;
use scene_graph::scene::fields::{PatchExt, to_patch};
use scene_graph::scene::slots::{SlotScope, slot_property_id};
use scene_graph::scene::undo::Program;
use scene_graph::types::{InstanceOverrideState, JsString, NodeField, NodePatch, SceneNode, Slot};

use super::Act as E3Act;
use crate::{Act, Editor, R, child_ids, index_of, kind, node_id, parent_or, unique};

/// `DUPLICATE_FRAME_GAP` (constants.ts:307).
const DUPLICATE_FRAME_GAP: f64 = 40.0;

/// `snapshotSubtree(graph, rootId)`: copies of a layer and its layers by id, in walk order.
pub type Subtree = IndexMap<JsString, SceneNode>;

/// `snapshotSubtree(graph, rootId)` (subtree.ts:23).
pub fn snapshot_subtree(g: &Graph, root: &JsString) -> Subtree {
    fn walk(g: &Graph, id: &JsString, index: &mut Subtree) {
        let Some(node) = g.node(id) else { return };
        index.insert(id.clone(), node.clone());
        for child in child_ids(node) {
            walk(g, child, index);
        }
    }
    let mut index = IndexMap::new();
    walk(g, root, &mut index);
    index
}

/// `restoreSubtree(graph, snapshot, parentId, index)` (subtree.ts:42).
pub fn restore_subtree(
    g: &mut Graph,
    snapshot: &SceneNode,
    parent: &JsString,
    index: &Subtree,
) -> R<()> {
    let mut props = to_patch(snapshot);
    props.drop_key("parentId");
    props.drop_key("childIds");
    props.put(NodeField::Id(Slot::Value(node_id(snapshot))));
    g.create_node(kind(snapshot), parent, &props)?;
    for child in child_ids(snapshot) {
        if let Some(child_node) = index.get(child) {
            restore_subtree(g, child_node, &node_id(snapshot), index)?;
        }
    }
    Ok(())
}

/// `DeletedEntry` (clipboard/history.ts:8).
#[derive(Clone, Debug)]
pub struct DeletedEntry {
    pub id: JsString,
    pub parent_id: JsString,
    pub index: f64,
    pub subtree: Subtree,
}

/// `restoreDeletedEntries(ctx, entries)` (clipboard/history.ts:35).
pub fn restore_deleted_entries(g: &mut Graph, entries: &[DeletedEntry]) -> R<()> {
    let reversed: Vec<&DeletedEntry> = entries.iter().rev().collect();
    let mut by_parent: IndexMap<JsString, Vec<&DeletedEntry>> = IndexMap::new();
    for entry in &reversed {
        by_parent
            .entry(entry.parent_id.clone())
            .or_default()
            .push(entry);
    }
    for siblings in by_parent.values_mut() {
        siblings.sort_by(|a, b| {
            (a.index - b.index)
                .partial_cmp(&0.0)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        siblings.reverse();
    }
    let ordered: Vec<&DeletedEntry> = reversed
        .iter()
        .map(|entry| {
            by_parent
                .get_mut(&entry.parent_id)
                .and_then(Vec::pop)
                .unwrap_or(entry)
        })
        .collect();
    for entry in ordered {
        if let Some(root) = entry.subtree.get(&entry.id) {
            restore_subtree(g, root, &entry.parent_id, &entry.subtree)?;
        }
        if entry.index >= 0.0 {
            g.insert_child_at(&entry.id, &entry.parent_id, entry.index)?;
        }
    }
    Ok(())
}

/// A delete's undo step (clipboard.ts:597).
#[derive(Debug)]
pub struct DeleteStep {
    entries: Vec<DeletedEntry>,
    hidden: Vec<(JsString, bool)>,
    overrides: IndexMap<JsString, InstanceOverrideState>,
    prev_selection: Vec<JsString>,
    selection_after: Vec<JsString>,
}

/// A duplicate's undo step (clipboard.ts:162).
#[derive(Debug)]
pub struct DuplicateStep {
    new_roots: Vec<JsString>,
    snapshots: Subtree,
    stacking: Vec<(JsString, JsString, f64)>,
    parents: Vec<JsString>,
    prev_selection: Vec<JsString>,
}

/// `duplicateNode(ctx, node, parentId, position)` (clipboard.ts:83).
pub fn duplicate_node(
    g: &mut Graph,
    node: &SceneNode,
    parent: &JsString,
    x: f64,
    y: f64,
) -> R<Option<JsString>> {
    g.assert_child_placement(parent, "duplicate")?;
    let parent_kind = g.node(parent).map(kind);
    let overrides = NodePatch(vec![
        NodeField::Name(match node.name.value() {
            Some(name) => Slot::Value(name.clone()),
            None => Slot::Undefined,
        }),
        NodeField::X(Slot::Value(x)),
        NodeField::Y(Slot::Value(y)),
    ]);
    if kind(node) == "COMPONENT" && parent_kind != Some("COMPONENT_SET") {
        return g.create_instance(&node_id(node), parent, &overrides);
    }
    g.clone_tree(&node_id(node), parent, &overrides)
}

fn overlaps(a: &Bounds, b: &Bounds) -> bool {
    a.x < b.x + b.width && b.x < a.x + a.width && a.y < b.y + b.height && b.y < a.y + a.height
}

fn num(field: &scene_graph::types::Field<f64>) -> f64 {
    field.value().copied().unwrap_or(f64::NAN)
}

impl Editor {
    /// `acceptsChildren(ctx, parentId)` (slots/index.ts:37).
    fn accepts_children(g: &Graph, parent: &JsString) -> bool {
        if g.node(parent).is_some_and(|n| kind(n) == "SLICE") {
            return false;
        }
        !matches!(g.slot_scope(parent), SlotScope::Locked { .. })
    }

    /// `deletable(id)` (clipboard.ts:513).
    fn deletable(&self, g: &Graph, id: &JsString) -> bool {
        let Some(node) = g.node(id) else {
            return false;
        };
        if node.locked.value() == Some(&true) {
            return false;
        }
        Self::accepts_children(g, &parent_or(node, &self.state.current_page_id))
    }

    /// `insideInstance(id)` (clipboard.ts:523).
    fn inside_instance(g: &Graph, id: &JsString) -> bool {
        let mut parent = g
            .node(id)
            .and_then(|n| n.parent_id.value().cloned().flatten());
        while let Some(parent_id) = parent.filter(|p| !p.0.is_empty()) {
            let Some(node) = g.node(&parent_id) else {
                return false;
            };
            if kind(node) == "INSTANCE" {
                return true;
            }
            if slot_property_id(node).is_some() {
                return false;
            }
            parent = node.parent_id.value().cloned().flatten();
        }
        false
    }

    /// `deleteNodes(nodeIds, nextSelection)` (clipboard.ts:505): one undo step.
    pub fn delete_nodes(
        &mut self,
        g: &mut Graph,
        ids: &[JsString],
        next_selection: Option<Vec<JsString>>,
    ) -> R<()> {
        self.run_batch(g, &JsString::from("Delete"), |e, g| {
            e.delete_layers(g, ids, next_selection)
        })
    }

    fn delete_layers(
        &mut self,
        g: &mut Graph,
        ids: &[JsString],
        next_selection: Option<Vec<JsString>>,
    ) -> R<()> {
        let mut requested: Vec<JsString> = Vec::new();
        let mut hidden: Vec<(JsString, bool)> = Vec::new();
        for id in ids {
            let Some(node) = g.node(id) else { continue };
            if node.locked.value() == Some(&true) {
                continue;
            }
            if Self::inside_instance(g, id) {
                let visible = node.visible.value().copied();
                if visible == Some(true) {
                    hidden.push((id.clone(), true));
                }
            } else if self.deletable(g, id) {
                requested.push(id.clone());
            }
        }
        let attached = g.attached_connectors(&requested);
        let mut targets: Vec<(JsString, JsString, f64)> = Vec::new();
        for id in unique(requested.iter().cloned().chain(attached)) {
            let Some(node) = g.node(&id) else { continue };
            if !self.deletable(g, &id) {
                continue;
            }
            let parent = parent_or(node, &self.state.current_page_id);
            let index = g
                .node(&parent)
                .map_or(-1.0, |p| index_of(child_ids(p), &id));
            targets.push((id, parent, index));
        }
        if targets.is_empty() && hidden.is_empty() {
            return Ok(());
        }
        let parents: Vec<JsString> = targets.iter().map(|t| t.1.clone()).collect();
        self.prepare_slot_edits(g, &parents)?;
        let entries: Vec<DeletedEntry> = targets
            .into_iter()
            .map(|(id, parent_id, index)| DeletedEntry {
                subtree: snapshot_subtree(g, &id),
                id,
                parent_id,
                index,
            })
            .collect();
        let mut overrides: IndexMap<JsString, InstanceOverrideState> = IndexMap::new();
        for (id, _) in &hidden {
            if let Some(instance) = g.find_instance_ancestor(id)
                && let Some(state) = g.node(&instance).and_then(|n| n.instance_overrides.value())
            {
                overrides.insert(instance.clone(), state.clone());
            }
        }
        Self::hide_layers(g, &hidden)?;
        let prev_selection = self.state.selected_ids.clone();
        for entry in &entries {
            g.delete_node(&entry.id)?;
        }
        self.run_layout_for_parents(g, &parents)?;
        let selection_after = match next_selection {
            Some(next) => next,
            None => prev_selection
                .iter()
                .filter(|id| g.node(id).is_some())
                .cloned()
                .collect(),
        };
        let step = Rc::new(DeleteStep {
            entries,
            hidden,
            overrides,
            prev_selection,
            selection_after: selection_after.clone(),
        });
        self.push(
            g,
            &JsString::from("Delete"),
            Program::Run(Act::E3(E3Act::Delete(step.clone(), true))),
            Program::Run(Act::E3(E3Act::Delete(step, false))),
        );
        self.fit_enclosing_groups_with_undo(g, &parents)?;
        self.set_selected_ids(selection_after);
        Ok(())
    }

    /// `hideLayers()` (clipboard.ts:556).
    fn hide_layers(g: &mut Graph, hidden: &[(JsString, bool)]) -> R<()> {
        for (id, _) in hidden {
            g.update_node(id, NodePatch(vec![NodeField::Visible(Slot::Value(false))]))?;
            g.record_instance_override(id, &[JsString::from("visible")])?;
        }
        Ok(())
    }

    pub(crate) fn run_delete_act(&mut self, g: &mut Graph, step: &DeleteStep, redo: bool) -> R<()> {
        let parents: Vec<JsString> = step.entries.iter().map(|e| e.parent_id.clone()).collect();
        if redo {
            for entry in &step.entries {
                g.delete_node(&entry.id)?;
            }
            Self::hide_layers(g, &step.hidden)?;
            self.run_layout_for_parents(g, &parents)?;
            self.set_selected_ids(unique(step.selection_after.iter().cloned()));
        } else {
            restore_deleted_entries(g, &step.entries)?;
            for (id, visible) in &step.hidden {
                g.update_node(
                    id,
                    NodePatch(vec![NodeField::Visible(Slot::Value(*visible))]),
                )?;
            }
            for (instance, state) in &step.overrides {
                g.update_node(
                    instance,
                    NodePatch(vec![NodeField::Instanceoverrides(Slot::Value(
                        state.clone(),
                    ))]),
                )?;
            }
            self.run_layout_for_parents(g, &parents)?;
            self.set_selected_ids(step.prev_selection.clone());
        }
        Ok(())
    }

    /// `duplicateSelected()` (clipboard bridge): one undo step.
    pub fn duplicate_selected(&mut self, g: &mut Graph) -> R<()> {
        let nodes = self.selected_nodes(g);
        self.run_batch(g, &JsString::from("Duplicate"), |e, g| {
            e.duplicate_layers(g, &nodes)
        })
    }

    /// `duplicatePosition(node, placed)` (placement.ts:112).
    fn duplicate_position(&self, g: &Graph, node: &SceneNode, placed: &[Bounds]) -> (f64, f64) {
        let parent_id = parent_or(node, &self.state.current_page_id);
        let parent = g.node(&parent_id);
        let top_level = parent.is_none_or(|p| matches!(kind(p), "CANVAS" | "SECTION"));
        let (x, y) = (num(&node.x), num(&node.y));
        if kind(node) != "FRAME" || !top_level {
            return (x, y);
        }
        let bounds = g.axis_aligned_bounds_in_parent(&[node], &parent_id);
        let mut others: Vec<Bounds> = g
            .get_children(&parent_id)
            .iter()
            .filter_map(|id| g.node(id))
            .map(|sibling| g.axis_aligned_bounds_in_parent(&[sibling], &parent_id))
            .collect();
        others.extend(placed.iter().copied());
        let mut candidate = Bounds {
            x: bounds.x + bounds.width + DUPLICATE_FRAME_GAP,
            ..bounds
        };
        while let Some(blocker) = others.iter().find(|other| overlaps(&candidate, other)) {
            candidate.x = blocker.x + blocker.width + DUPLICATE_FRAME_GAP;
        }
        (x + candidate.x - bounds.x, y)
    }

    fn duplicate_layers(&mut self, g: &mut Graph, selected: &[SceneNode]) -> R<()> {
        let prev_selection = self.state.selected_ids.clone();
        let selected_ids: Vec<JsString> = selected.iter().map(node_id).collect();
        let current = self.state.current_page_id.clone();
        let stack_index = |g: &Graph, node: &SceneNode| {
            g.node(&parent_or(node, &current))
                .map_or(-1.0, |p| index_of(child_ids(p), &node_id(node)))
        };
        let mut top_level: Vec<&SceneNode> = selected
            .iter()
            .filter(|n| match crate::truthy_parent(n) {
                None => true,
                Some(p) => !selected_ids.contains(p),
            })
            .collect();
        top_level.sort_by(|a, b| {
            (stack_index(g, a) - stack_index(g, b))
                .partial_cmp(&0.0)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        let parents: Vec<JsString> = top_level.iter().map(|n| parent_or(n, &current)).collect();
        if !self.prepare_slot_edits(g, &parents)? {
            return Ok(());
        }
        let mut new_roots: Vec<JsString> = Vec::new();
        let mut snapshots: Subtree = IndexMap::new();
        let mut top_source: IndexMap<JsString, f64> = IndexMap::new();
        let mut placed: Vec<Bounds> = Vec::new();
        for node in &top_level {
            let parent_id = parent_or(node, &current);
            let (x, y) = if top_level.len() == 1 {
                self.duplicate_position(g, node, &placed)
            } else {
                (num(&node.x), num(&node.y))
            };
            let source_index = g
                .node(&parent_id)
                .map_or(-1.0, |p| index_of(child_ids(p), &node_id(node)));
            let Some(clone) = duplicate_node(g, node, &parent_id, x, y)? else {
                continue;
            };
            let top = top_source.get(&parent_id).copied().unwrap_or(-1.0);
            top_source.insert(parent_id.clone(), js_max(top, source_index));
            if let Some(copy) = g.node(&clone) {
                placed.push(g.axis_aligned_bounds_in_parent(&[copy], &parent_id));
            }
            new_roots.push(clone.clone());
            for (id, snap) in snapshot_subtree(g, &clone) {
                snapshots.insert(id, snap);
            }
        }
        let mut stacked: IndexMap<JsString, f64> = IndexMap::new();
        let mut stacking: Vec<(JsString, JsString, f64)> = Vec::new();
        for id in &new_roots {
            let Some(parent_id) = g.node(id).and_then(crate::truthy_parent).cloned() else {
                continue;
            };
            let Some(top) = top_source.get(&parent_id).copied() else {
                continue;
            };
            if top < 0.0 {
                continue;
            }
            let offset = stacked.get(&parent_id).copied().unwrap_or(0.0);
            stacked.insert(parent_id.clone(), offset + 1.0);
            stacking.push((id.clone(), parent_id, top + 1.0 + offset));
        }
        Self::stack(g, &stacking)?;
        if !new_roots.is_empty() {
            self.run_layout_for_parents(g, &parents)?;
            self.set_selected_ids(unique(new_roots.iter().cloned()));
            let step = Rc::new(DuplicateStep {
                new_roots,
                snapshots,
                stacking,
                parents,
                prev_selection,
            });
            self.push(
                g,
                &JsString::from("Duplicate"),
                Program::Run(Act::E3(E3Act::Duplicate(step.clone(), true))),
                Program::Run(Act::E3(E3Act::Duplicate(step, false))),
            );
        }
        Ok(())
    }

    fn stack(g: &mut Graph, stacking: &[(JsString, JsString, f64)]) -> R<()> {
        for (id, parent, index) in stacking {
            g.insert_child_at(id, parent, *index)?;
        }
        Ok(())
    }

    pub(crate) fn run_duplicate_act(
        &mut self,
        g: &mut Graph,
        step: &DuplicateStep,
        redo: bool,
    ) -> R<()> {
        if redo {
            for root in &step.new_roots {
                let Some(snapshot) = step.snapshots.get(root) else {
                    continue;
                };
                let parent = parent_or(snapshot, &self.state.current_page_id);
                restore_subtree(g, snapshot, &parent, &step.snapshots)?;
            }
            Self::stack(g, &step.stacking)?;
            self.run_layout_for_parents(g, &step.parents)?;
            self.set_selected_ids(unique(step.new_roots.iter().cloned()));
        } else {
            for id in step.new_roots.iter().rev() {
                g.delete_node(id)?;
            }
            self.run_layout_for_parents(g, &step.parents)?;
            self.set_selected_ids(step.prev_selection.clone());
        }
        Ok(())
    }
}

/// `Math.max(a, b)`.
fn js_max(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else if a == 0.0 && b == 0.0 {
        if a.is_sign_negative() { b } else { a }
    } else {
        a.max(b)
    }
}
