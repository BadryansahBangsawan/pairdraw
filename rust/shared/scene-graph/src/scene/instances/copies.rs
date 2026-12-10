//! How an instance's copies follow the component's layers when its structure changes
//! (`instances/copies.ts`): the sync context, copies moved within the instance, and the per-graph
//! store of copies a sync removed, which a later sync brings back when their layer returns.

use std::collections::{HashMap, VecDeque};

use indexmap::{IndexMap, IndexSet};

use super::overrides::{
    copied_component_layer_id, descendant_fields, empty_state, has_instance_override,
};
use super::{id_of, set_entry};
use crate::scene::fields::{PatchExt, to_patch};
use crate::scene::slots::slot_property_id;
use crate::scene::{Graph, GraphResult, child_ids, kind_of, truthy_id};
use crate::types::{Field, InstanceOverrideState, JsMap, JsString, SceneNode, Unknown};

/// `DEFAULT_HISTORY_LIMIT` (undo.ts:45): how many sync edits keep their removed copies.
const DEFAULT_HISTORY_LIMIT: usize = 200;

/// A removed copy: its subtree's snapshots, root first, and the overrides recorded for them.
struct RemovedCopy {
    nodes: Vec<SceneNode>,
    overrides: JsMap<JsString, JsMap<JsString, Unknown>>,
    /// The `CopyRemovals` group that removed it, by serial number (the TS object's identity).
    group: u64,
}

/// One sync edit's removals: `(instanceId, layerId)` keys.
type Removals = (u64, Vec<(JsString, JsString)>);

/// The instance sync's per-graph state, which the TS module keeps in `WeakMap`s by graph.
#[derive(Default)]
pub struct SyncState {
    /// `syncingComponentsByGraph` (index.ts:232).
    pub(super) syncing: IndexSet<JsString>,
    /// `RemovedCopyStore.byInstance` (copies.ts:126).
    by_instance: IndexMap<JsString, IndexMap<JsString, RemovedCopy>>,
    /// `RemovedCopyStore.removals`, oldest first.
    removals: VecDeque<Removals>,
    /// `activeRemovals` (copies.ts:156).
    active: Option<Removals>,
    next_group: u64,
    /// Writes of each node's `instanceOverrides` through `updateNode`: a write gives the node a
    /// new state object, so a sync holding the old one no longer writes through to the node.
    override_writes: HashMap<JsString, u64>,
}

impl SyncState {
    pub(crate) fn wrote_overrides(&mut self, id: &JsString) {
        *self.override_writes.entry(id.clone()).or_default() += 1;
    }

    fn writes(&self, id: &JsString) -> u64 {
        self.override_writes.get(id).copied().unwrap_or(0)
    }
}

/// `InstanceSyncContext` (copies.ts:22). `overrides` is the state object the sync holds; while
/// the instance still holds the same object (`aliased`), a write to one is a write to both.
pub(super) struct SyncContext {
    pub(super) instance_id: JsString,
    pub(super) overrides: InstanceOverrideState,
    aliased: Option<u64>,
    pub(super) matched: IndexSet<JsString>,
    pub(super) leftovers: IndexSet<JsString>,
    copies: Option<IndexMap<JsString, Vec<JsString>>>,
}

impl Graph {
    /// `ownInstanceOverrides(instance)` then `createInstanceSyncContext(instance.id, owned)`.
    pub(super) fn sync_context(&mut self, instance_id: &JsString) -> SyncContext {
        let overrides = match self.nodes.get_mut(instance_id) {
            Some(node) => match &node.instance_overrides {
                Field::Value(state) => state.clone(),
                _ => {
                    node.instance_overrides = Field::Value(empty_state());
                    empty_state()
                }
            },
            None => empty_state(),
        };
        SyncContext {
            instance_id: instance_id.clone(),
            overrides,
            aliased: Some(self.sync.writes(instance_id)),
            matched: IndexSet::new(),
            leftovers: IndexSet::new(),
            copies: None,
        }
    }

    fn ctx_aliased(&self, ctx: &SyncContext) -> bool {
        ctx.aliased == Some(self.sync.writes(&ctx.instance_id))
    }

    /// A write to the context's override state, and to the instance's while they are one object.
    pub(super) fn ctx_edit(
        &mut self,
        ctx: &mut SyncContext,
        edit: impl Fn(&mut InstanceOverrideState),
    ) {
        edit(&mut ctx.overrides);
        if !self.ctx_aliased(ctx) {
            return;
        }
        if let Some(node) = self.nodes.get_mut(&ctx.instance_id)
            && let Field::Value(state) = &mut node.instance_overrides
        {
            edit(state);
        }
    }

    /// `graph.updateNode(owner.id, { instanceOverrides: owner.instanceOverrides })`: the instance
    /// keeps its own state object, so a context sharing it still does.
    pub(super) fn rewrite_own_overrides(
        &mut self,
        ctx: &mut SyncContext,
        owner: &JsString,
    ) -> GraphResult<()> {
        let was_aliased = *owner == ctx.instance_id && self.ctx_aliased(ctx);
        let Some(state) = self
            .nodes
            .get(owner)
            .and_then(|n| n.instance_overrides.value().cloned())
        else {
            return Ok(());
        };
        self.update_node(owner, super::overrides_patch(state))?;
        if was_aliased {
            ctx.aliased = Some(self.sync.writes(owner));
        }
        Ok(())
    }

    /// `copiedLayerId(graph, node, context)` (copies.ts:34).
    fn copied_layer_id(&self, node: &SceneNode, ctx: &SyncContext) -> Option<JsString> {
        self.replaced_component_layer_id(&id_of(node))
            .or_else(|| copied_component_layer_id(&ctx.overrides, &ctx.instance_id, node))
    }

    /// `syncsInside(graph, node, context)` (copies.ts:46).
    fn syncs_inside(&self, node: &SceneNode, ctx: &SyncContext) -> bool {
        if kind_of(node) == "INSTANCE" {
            return false;
        }
        if has_instance_override(
            &ctx.overrides,
            &ctx.instance_id,
            &id_of(node),
            "componentId",
        ) {
            return false;
        }
        let layer = truthy_id(&node.component_id).and_then(|c| self.nodes.get(c));
        match layer {
            None => true,
            Some(layer) => !self.owns_slot_content(node, slot_property_id(layer).as_ref()),
        }
    }

    /// `copiesOf(graph, context)` (copies.ts:58): each component layer's copies in the instance.
    fn copies_of(&self, ctx: &mut SyncContext) -> IndexMap<JsString, Vec<JsString>> {
        if let Some(copies) = &ctx.copies {
            return copies.clone();
        }
        let mut copies: IndexMap<JsString, Vec<JsString>> = IndexMap::new();
        let mut stack: Vec<JsString> = Vec::new();
        if let Some(instance) = self.nodes.get(&ctx.instance_id) {
            stack.extend(child_ids(instance).iter().rev().cloned());
        }
        // Depth first, in child order, as the recursive visit goes.
        while let Some(id) = stack.pop() {
            let Some(child) = self.nodes.get(&id) else {
                continue;
            };
            if let Some(layer) = self.copied_layer_id(child, ctx) {
                copies.entry(layer).or_default().push(id.clone());
            }
            if self.syncs_inside(child, ctx) {
                stack.extend(child_ids(child).iter().rev().cloned());
            }
        }
        ctx.copies = Some(copies.clone());
        copies
    }

    /// `unplacedCopy(graph, context, layerId, instParentId)` (copies.ts:84).
    pub(super) fn unplaced_copy(
        &self,
        ctx: &mut SyncContext,
        layer: &JsString,
        inst_parent: &JsString,
    ) -> Option<JsString> {
        let copies = self.copies_of(ctx);
        copies
            .get(layer)?
            .iter()
            .find(|copy| {
                !ctx.matched.contains(*copy)
                    && self.nodes.contains_key(*copy)
                    && *copy != inst_parent
                    && !self.is_descendant(inst_parent, copy)
            })
            .cloned()
    }

    /// `hasUnplacedCopiesBelow(graph, context, layerId)` (copies.ts:104).
    pub(super) fn has_unplaced_copies_below(
        &self,
        ctx: &mut SyncContext,
        layer: &JsString,
    ) -> bool {
        let copies = self.copies_of(ctx);
        if copies.is_empty() {
            return false;
        }
        self.unplaced_below(&copies, ctx, layer)
    }

    fn unplaced_below(
        &self,
        copies: &IndexMap<JsString, Vec<JsString>>,
        ctx: &SyncContext,
        layer: &JsString,
    ) -> bool {
        let children = self
            .nodes
            .get(layer)
            .map(|n| child_ids(n).to_vec())
            .unwrap_or_default();
        children.iter().any(|id| {
            copies
                .get(id)
                .is_some_and(|list| list.iter().any(|copy| !ctx.matched.contains(copy)))
                || self.unplaced_below(copies, ctx, id)
        })
    }

    /// `keepCopyRemovals(graph, removals)` (copies.ts:138).
    fn keep_copy_removals(&mut self, removals: Removals) {
        if removals.1.is_empty() {
            return;
        }
        self.sync.removals.push_back(removals);
        while self.sync.removals.len() > DEFAULT_HISTORY_LIMIT {
            let Some((group, keys)) = self.sync.removals.pop_front() else {
                break;
            };
            for (instance, layer) in keys {
                let Some(copies) = self.sync.by_instance.get_mut(&instance) else {
                    continue;
                };
                // A later sync may have removed the same layer's copy again; that one stays.
                if copies.get(&layer).is_none_or(|c| c.group != group) {
                    continue;
                }
                copies.shift_remove(&layer);
                if copies.is_empty() {
                    self.sync.by_instance.shift_remove(&instance);
                }
            }
        }
    }

    /// `groupCopyRemovals(graph, fn)` (copies.ts:162): the copies `f` removes stay restorable
    /// together as one edit.
    pub(super) fn group_copy_removals<T>(
        &mut self,
        f: impl FnOnce(&mut Self) -> GraphResult<T>,
    ) -> GraphResult<T> {
        if self.sync.active.is_some() {
            return f(self);
        }
        let group = self.sync.next_group;
        self.sync.next_group += 1;
        self.sync.active = Some((group, Vec::new()));
        let result = f(self);
        if let Some(removals) = self.sync.active.take() {
            self.keep_copy_removals(removals);
        }
        result
    }

    /// `restoreRemovedCopy(graph, context, layerId, instParentId)` (copies.ts:181).
    pub(super) fn restore_removed_copy(
        &mut self,
        ctx: &mut SyncContext,
        layer: &JsString,
        inst_parent: &JsString,
    ) -> GraphResult<Option<JsString>> {
        let Some(removed) = self.sync.by_instance.get_mut(&ctx.instance_id) else {
            return Ok(None);
        };
        let Some(entry) = removed.shift_remove(layer) else {
            return Ok(None);
        };
        if removed.is_empty() {
            self.sync.by_instance.shift_remove(&ctx.instance_id);
        }
        let Some(root) = entry.nodes.first().map(id_of) else {
            return Ok(None);
        };
        if entry
            .nodes
            .iter()
            .any(|n| self.nodes.contains_key(&id_of(n)))
        {
            return Ok(None);
        }
        for node in &entry.nodes {
            let id = id_of(node);
            let mut props = to_patch(node);
            for key in ["id", "type", "parentId", "childIds"] {
                props.drop_key(key);
            }
            let parent = if id == root {
                Some(inst_parent.clone())
            } else {
                node.parent_id.value().cloned().flatten()
            };
            self.create_node_with_id(&id, kind_of(node), parent.as_ref(), &props)?;
        }
        for (id, fields) in entry.overrides {
            self.ctx_edit(ctx, |state| {
                set_entry(&mut state.descendants, &id, fields.clone())
            });
        }
        Ok(self.nodes.contains_key(&root).then_some(root))
    }

    /// `removeLeftoverCopies(graph, context, removals)` (copies.ts:208).
    pub(super) fn remove_leftover_copies(&mut self, ctx: &mut SyncContext) -> GraphResult<()> {
        let leftovers: Vec<JsString> = ctx.leftovers.iter().cloned().collect();
        for id in leftovers {
            let Some(node) = self.nodes.get(&id) else {
                continue;
            };
            let Some(layer) = self.copied_layer_id(node, ctx) else {
                continue;
            };
            if ctx.matched.contains(&id) {
                continue;
            }
            let mut nodes = Vec::new();
            let mut stack = vec![id.clone()];
            while let Some(current) = stack.pop() {
                let Some(node) = self.nodes.get(&current) else {
                    continue;
                };
                nodes.push(node.clone());
                stack.extend(child_ids(node).iter().rev().cloned());
            }
            let mut overrides = Vec::new();
            for removed in &nodes {
                let removed_id = id_of(removed);
                let Some(fields) = descendant_fields(&ctx.overrides, &removed_id).cloned() else {
                    continue;
                };
                overrides.push((removed_id.clone(), fields));
                self.ctx_edit(ctx, |state| {
                    state.descendants.retain(|(k, _)| *k != removed_id)
                });
            }
            let group = self.sync.active.as_ref().map_or(u64::MAX, |(g, _)| *g);
            self.sync
                .by_instance
                .entry(ctx.instance_id.clone())
                .or_default()
                .insert(
                    layer.clone(),
                    RemovedCopy {
                        nodes,
                        overrides,
                        group,
                    },
                );
            if let Some((_, keys)) = &mut self.sync.active {
                keys.push((ctx.instance_id.clone(), layer));
            }
            self.delete_node(&id)?;
        }
        ctx.leftovers.clear();
        Ok(())
    }
}
