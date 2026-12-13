//! Instances (slice S4, `instances/`): creating, populating, detaching, syncing and swapping
//! instances, the component and instance readers, component cycles, replaced layers, assignment
//! overrides, and recording edits of instance layers as overrides (`record`).

mod clone;
pub(crate) use clone::clone_node_props;
mod copies;
mod overrides;
mod record;
mod sync;

use indexmap::{IndexMap, IndexSet};
use js_value::JsValue;

pub use self::clone::CloneMode;
use self::clone::copy_prop;
pub use self::copies::SyncState;
pub use self::overrides::{
    REPLACED_LAYER_OVERRIDE, assignment_override_field, copied_component_layer_id,
    for_each_instance_override, get_instance_override, has_instance_override,
    set_instance_override,
};
use self::overrides::{set_entry, state_of};
pub use self::record::instance_override_fields;
use super::fields::{PatchExt, get, undefined_field};
use super::{Graph, GraphResult, child_ids, kind_of, truthy_id};
use crate::instance_fields::{INSTANCE_FRAME_FOLLOWED_FIELDS, INSTANCE_SYNC_PROPS};
use crate::types::{
    Field, InstanceOverrideState, JsMap, JsString, NodeField, NodePatch, SceneNode, Slot, Unknown,
};

const OWNER_ONLY_FIELDS: [&str; 2] = ["componentId", "sourceComponentId"];

pub(super) fn id_of(node: &SceneNode) -> JsString {
    node.id.value().cloned().unwrap_or_default()
}

fn overrides_patch(state: InstanceOverrideState) -> NodePatch {
    NodePatch(vec![NodeField::Instanceoverrides(Slot::Value(state))])
}

/// `copyInstanceComponentProps(component)` (instances/index.ts:73).
pub fn copy_instance_component_props(component: &SceneNode) -> GraphResult<NodePatch> {
    let mut props = NodePatch::default();
    for key in INSTANCE_SYNC_PROPS
        .iter()
        .chain(INSTANCE_FRAME_FOLLOWED_FIELDS)
    {
        copy_prop(&mut props, component, key)?;
    }
    Ok(props)
}

impl Graph {
    /// The parent of a node when its `parentId` is truthy.
    pub(super) fn parent_node(&self, node: &SceneNode) -> Option<&SceneNode> {
        truthy_id(&node.parent_id).and_then(|p| self.nodes.get(p))
    }

    /// `closest(id, match)` over nodes, for matches that read only the node and the graph.
    pub(super) fn closest_node(
        &self,
        id: &JsString,
        mut matches: impl FnMut(&SceneNode) -> bool,
    ) -> Option<&SceneNode> {
        let mut current = self.nodes.get(id);
        let mut steps = 0;
        while let Some(node) = current {
            if steps >= self.nodes.len() {
                break;
            }
            if matches(node) {
                return Some(node);
            }
            current = self.parent_node(node);
            steps += 1;
        }
        None
    }

    /// The ids `closest` walks from `id`: the node and its ancestors, as many as the graph holds.
    fn closest_chain(&self, id: &JsString) -> Vec<JsString> {
        let mut chain = Vec::new();
        let mut current = self.nodes.get(id);
        while let Some(node) = current {
            if chain.len() >= self.nodes.len() {
                break;
            }
            chain.push(id_of(node));
            current = self.parent_node(node);
        }
        chain
    }

    /// `instanceComponentName(graph, component)` (instances/index.ts:85).
    fn instance_component_name(&self, component: &SceneNode) -> Option<NodeField> {
        let named = match self.parent_node(component) {
            Some(parent) if kind_of(parent) == "COMPONENT_SET" => parent,
            _ => component,
        };
        get(named, "name").or_else(|| undefined_field("name"))
    }

    /// `createInstance(graph, componentId, parentId, overrides)` (instances/index.ts:90).
    pub fn create_instance(
        &mut self,
        component_id: &JsString,
        parent_id: &JsString,
        overrides: &NodePatch,
    ) -> GraphResult<Option<JsString>> {
        let Some(component) = self.nodes.get(component_id) else {
            return Ok(None);
        };
        if kind_of(component) != "COMPONENT" || !self.can_create_instance(component_id, parent_id) {
            return Ok(None);
        }
        let mut props = copy_instance_component_props(component)?;
        if let Some(name) = self.instance_component_name(component) {
            props.put(name);
        }
        let mut given = props.spread(overrides);
        given.put(NodeField::Componentid(Slot::Value(Some(
            component_id.clone(),
        ))));
        let instance = self.create_node("INSTANCE", parent_id, &given)?;
        self.clone_children_with_mapping(component_id, &instance, CloneMode::Deep)?;
        self.apply_bound_paint_colors_in(&instance)?;
        Ok(Some(instance))
    }

    /// `populateInstanceChildren(graph, instanceId, componentId, mode)` (instances/index.ts:113).
    pub fn populate_instance_children(
        &mut self,
        instance_id: &JsString,
        component_id: &JsString,
        mode: CloneMode,
    ) -> GraphResult<()> {
        let Some(instance) = self.nodes.get(instance_id) else {
            return Ok(());
        };
        if !self.nodes.contains_key(component_id) || kind_of(instance) != "INSTANCE" {
            return Ok(());
        }
        self.clone_children_with_mapping(component_id, instance_id, mode)
    }

    /// `detachInstance(graph, instanceId)` (instances/index.ts:337).
    pub fn detach_instance(&mut self, instance_id: &JsString) -> GraphResult<()> {
        if !self
            .nodes
            .get(instance_id)
            .is_some_and(|n| kind_of(n) == "INSTANCE")
        {
            return Ok(());
        }
        for nested in self.outermost_nested_instances(instance_id) {
            self.adopt_nested_overrides(instance_id, &nested)?;
        }
        let changes = NodePatch(vec![
            NodeField::Type(Slot::Value(crate::types::NodeType::Frame)),
            NodeField::Componentid(Slot::Value(None)),
            NodeField::Instanceoverrides(Slot::Value(InstanceOverrideState {
                descendants: Vec::new(),
                self_: Vec::new(),
            })),
        ]);
        self.update_node(instance_id, changes)?;
        self.detach_links(instance_id)
    }

    /// `detachLinks(parentId)` inside `detachInstance`.
    fn detach_links(&mut self, parent: &JsString) -> GraphResult<()> {
        for child in self.get_children(parent) {
            let Some(node) = self.nodes.get(&child) else {
                continue;
            };
            if kind_of(node) == "INSTANCE" {
                continue;
            }
            if truthy_id(&node.component_id).is_some() {
                let changes = NodePatch(vec![NodeField::Componentid(Slot::Value(None))]);
                self.update_node(&child, changes)?;
            }
            self.detach_links(&child)?;
        }
        Ok(())
    }

    /// `outermostNestedInstances(graph, instance)` (instances/index.ts:362).
    fn outermost_nested_instances(&self, id: &JsString) -> Vec<JsString> {
        let mut out = Vec::new();
        for child in self.get_children(id) {
            match self.nodes.get(&child) {
                Some(node) if kind_of(node) == "INSTANCE" => out.push(child),
                Some(_) => out.extend(self.outermost_nested_instances(&child)),
                None => {}
            }
        }
        out
    }

    /// `adoptNestedOverrides(graph, detached, nested)` (instances/index.ts:376).
    fn adopt_nested_overrides(
        &mut self,
        detached: &JsString,
        nested: &JsString,
    ) -> GraphResult<()> {
        let mut own_layer: IndexMap<JsString, JsString> = IndexMap::new();
        self.walk_instance_sources(
            nested,
            &mut |source, target| {
                own_layer.insert(source.clone(), target.clone());
                true
            },
            false,
        )?;
        let (Some(nested_node), Some(detached_node)) =
            (self.nodes.get(nested), self.nodes.get(detached))
        else {
            return Ok(());
        };
        let nested_state = state_of(nested_node, "self")?.clone();
        let outer = state_of(detached_node, "self")?.descendants.clone();
        let mut self_ = nested_state.self_;
        let kept = nested_state.descendants;
        let mut descendants: JsMap<JsString, JsMap<JsString, Unknown>> = Vec::new();
        let mut claim = |layer: &JsString, fields: &JsMap<JsString, Unknown>| match descendants
            .iter_mut()
            .find(|(k, _)| k == layer)
        {
            None => descendants.push((layer.clone(), fields.clone())),
            Some((_, merged)) => {
                for (field, value) in fields {
                    set_entry(merged, field, value.clone());
                }
            }
        };
        for (layer, fields) in &kept {
            if let Some(own) = own_layer.get(layer) {
                claim(own, fields);
            }
        }
        for (layer, fields) in &kept {
            if !own_layer.contains_key(layer) {
                claim(layer, fields);
            }
        }
        for (layer, fields) in &outer {
            if layer == nested {
                for (field, value) in fields {
                    if !OWNER_ONLY_FIELDS.iter().any(|f| *field == **f) {
                        set_entry(&mut self_, field, value.clone());
                    }
                }
            } else if self.is_descendant(layer, nested) {
                claim(layer, fields);
            }
        }
        let state = InstanceOverrideState { descendants, self_ };
        self.update_node(nested, overrides_patch(state))
    }

    /// `getMainComponent(graph, instanceId)` (instances/index.ts:406).
    pub fn get_main_component(&self, instance_id: &JsString) -> Option<JsString> {
        let node = self.nodes.get(instance_id)?;
        let component = truthy_id(&node.component_id)?;
        self.nodes.get(component).map(id_of)
    }

    /// `getInstances(graph, componentId)` (instances/index.ts:412).
    pub fn get_instances(&self, component_id: &JsString) -> Vec<JsString> {
        self.instance_index
            .get(component_id)
            .map(|ids| {
                ids.iter()
                    .filter(|id| self.nodes.contains_key(*id))
                    .cloned()
                    .collect()
            })
            .unwrap_or_default()
    }

    /// `takesOwnSize(graph, node)` (instances/index.ts:437).
    pub fn takes_own_size(&self, id: &JsString) -> bool {
        let Some(node) = self.nodes.get(id) else {
            return false;
        };
        kind_of(node) == "INSTANCE"
            || match truthy_id(&node.parent_id) {
                None => true,
                Some(parent) => self.find_instance_ancestor(parent).is_none(),
            }
    }

    /// `hasInstanceOverride(graph, nodeId, field)` (instances/index.ts:444).
    pub fn has_instance_override_at(&self, node_id: &JsString, field: &str) -> GraphResult<bool> {
        let Some(instance) = self
            .find_instance_ancestor(node_id)
            .and_then(|id| self.nodes.get(&id))
        else {
            return Ok(false);
        };
        let state = state_of(
            instance,
            if *node_id == id_of(instance) {
                "self"
            } else {
                "descendants"
            },
        )?;
        Ok(has_instance_override(
            state,
            &id_of(instance),
            node_id,
            field,
        ))
    }

    /// `assignmentOverrideOwner(graph, instanceId)` (instances/index.ts:485).
    pub fn assignment_override_owner(&self, instance_id: &JsString) -> Option<JsString> {
        let node = self.nodes.get(instance_id)?;
        let parent = truthy_id(&node.parent_id)?;
        self.find_instance_ancestor(parent)
    }

    /// `takeAssignmentOverrideState(graph, instanceId)` (instances/index.ts:500).
    pub fn take_assignment_override_state(
        &self,
        instance_id: &JsString,
    ) -> GraphResult<Option<(JsString, InstanceOverrideState)>> {
        let Some(owner) = self.assignment_override_owner(instance_id) else {
            return Ok(None);
        };
        let Some(node) = self.nodes.get(&owner) else {
            return Ok(None);
        };
        Ok(Some((owner, state_of(node, "self")?.clone())))
    }

    /// `restoreAssignmentOverrideState(graph, state)` (instances/index.ts:510).
    pub fn restore_assignment_override_state(
        &mut self,
        owner: &JsString,
        state: InstanceOverrideState,
    ) -> GraphResult<()> {
        self.update_node(owner, overrides_patch(state))
    }

    /// `recordAssignmentOverride(graph, instanceId, propertyId, value)` (instances/index.ts:524).
    pub fn record_assignment_override(
        &mut self,
        instance_id: &JsString,
        property: &JsString,
        value: &JsString,
    ) -> GraphResult<()> {
        let Some(outer) = self.assignment_override_owner(instance_id) else {
            return Ok(());
        };
        let Some(node) = self.nodes.get(&outer) else {
            return Ok(());
        };
        let mut owned = state_of(node, "self")?.clone();
        set_instance_override(
            &mut owned,
            &outer,
            instance_id,
            &assignment_override_field(property),
            JsValue::String(value.0.clone()),
        );
        self.update_node(&outer, overrides_patch(owned))
    }

    /// `instanceMainComponent(graph, instance)` (main-component.ts:10).
    pub fn instance_main_component(&self, id: &JsString) -> Option<JsString> {
        let node = self.nodes.get(id)?;
        self.main_component_of(node)
    }

    pub(super) fn main_component_of(&self, instance: &SceneNode) -> Option<JsString> {
        let mut seen: IndexSet<JsString> = IndexSet::new();
        let mut current = truthy_id(&instance.component_id).and_then(|c| self.nodes.get(c));
        while let Some(node) = current {
            let id = id_of(node);
            let Some(next) = truthy_id(&node.component_id) else {
                break;
            };
            if kind_of(node) != "INSTANCE" || seen.contains(&id) {
                break;
            }
            seen.insert(id);
            current = self.nodes.get(next);
        }
        current.filter(|n| kind_of(n) == "COMPONENT").map(id_of)
    }

    // --- Cycles (cycles.ts) --------------------------------------------------------------------

    /// `enclosingComponents(graph, parentId)` (cycles.ts:5).
    fn enclosing_components(&self, parent: &JsString) -> IndexSet<JsString> {
        let mut ancestors = IndexSet::new();
        self.closest_node(parent, |node| {
            match kind_of(node) {
                "COMPONENT" => {
                    ancestors.insert(id_of(node));
                }
                "INSTANCE" => {
                    if let Some(main) = self.main_component_of(node) {
                        ancestors.insert(main);
                    }
                }
                _ => {}
            }
            false
        });
        ancestors
    }

    /// `createsComponentCycle(graph, nodeId, parentId)` (cycles.ts:25).
    pub fn creates_component_cycle(&self, node: &JsString, parent: &JsString) -> bool {
        let ancestors = self.enclosing_components(parent);
        if ancestors.is_empty() {
            return false;
        }
        fn reaches(
            g: &Graph,
            ancestors: &IndexSet<JsString>,
            visited: &mut IndexSet<JsString>,
            id: &JsString,
        ) -> bool {
            if ancestors.contains(id) {
                return true;
            }
            if !visited.insert(id.clone()) {
                return false;
            }
            let Some(node) = g.nodes.get(id) else {
                return false;
            };
            if kind_of(node) == "INSTANCE"
                && let Some(component) = truthy_id(&node.component_id)
                && reaches(g, ancestors, visited, component)
            {
                return true;
            }
            child_ids(node)
                .iter()
                .any(|child| reaches(g, ancestors, visited, child))
        }
        reaches(self, &ancestors, &mut IndexSet::new(), node)
    }

    /// `canCreateInstance(graph, componentId, parentId)` (cycles.ts:48).
    pub fn can_create_instance(&self, component: &JsString, parent: &JsString) -> bool {
        self.nodes
            .get(component)
            .is_some_and(|n| kind_of(n) == "COMPONENT")
            && !self.creates_component_cycle(component, parent)
    }

    /// `cycleSafeParent(graph, parentId, nodeIds)` (cycles.ts:62).
    pub fn cycle_safe_parent(&self, parent: &JsString, ids: &[JsString]) -> JsString {
        self.closest_node(parent, |node| {
            let id = id_of(node);
            (id == *parent || kind_of(node) != "COMPONENT_SET")
                && ids.iter().all(|n| !self.creates_component_cycle(n, &id))
        })
        .map_or_else(|| parent.clone(), id_of)
    }

    // --- Source walk (source-walk.ts) ----------------------------------------------------------

    /// `walkInstanceSources(graph, instance, visit, strict)` (source-walk.ts:10).
    pub fn walk_instance_sources(
        &self,
        instance_id: &JsString,
        visit: &mut dyn FnMut(&JsString, &JsString) -> bool,
        strict: bool,
    ) -> GraphResult<()> {
        let Some(instance) = self.nodes.get(instance_id) else {
            return Ok(());
        };
        let Some(component) = truthy_id(&instance.component_id) else {
            return Ok(());
        };
        if kind_of(instance) != "INSTANCE" || !self.nodes.contains_key(component) {
            return Ok(());
        }
        let component = component.clone();
        self.walk_sources(instance, &component, instance_id, visit, strict)
    }

    fn walk_sources(
        &self,
        instance: &SceneNode,
        source_parent: &JsString,
        instance_parent: &JsString,
        visit: &mut dyn FnMut(&JsString, &JsString) -> bool,
        strict: bool,
    ) -> GraphResult<()> {
        let instance_id = id_of(instance);
        let mut by_source: IndexMap<JsString, JsString> = IndexMap::new();
        for child in self.get_children(instance_parent) {
            let Some(node) = self.nodes.get(&child) else {
                continue;
            };
            let state = state_of(instance, "descendants")?;
            let Some(source) =
                copied_component_layer_id(state, &instance_id, node).filter(|s| !s.0.is_empty())
            else {
                continue;
            };
            if strict && by_source.contains_key(&source) {
                return Err(format!(
                    "Error: Ambiguous component-property target {}",
                    String::from_utf16_lossy(&source.0)
                ));
            }
            by_source.insert(source, child);
        }
        let sources = self
            .nodes
            .get(source_parent)
            .map(|n| child_ids(n).to_vec())
            .unwrap_or_default();
        for source in sources {
            let Some(target) = by_source.get(&source) else {
                continue;
            };
            if self.nodes.contains_key(&source) && visit(&source, target) {
                self.walk_sources(instance, &source, target, visit, strict)?;
            }
        }
        Ok(())
    }

    // --- Replaced layers (replacements.ts) -----------------------------------------------------

    /// `owningInstance(graph, node)` (replacements.ts:7).
    pub fn owning_instance(&self, id: &JsString) -> Option<JsString> {
        let node = self.nodes.get(id)?;
        let parent = truthy_id(&node.parent_id)?;
        self.closest_node(parent, |n| kind_of(n) == "INSTANCE")
            .map(id_of)
    }

    /// `replacedLayerIn(owner, nodeId)` (replacements.ts:12).
    fn replaced_layer_in(&self, owner: Option<&JsString>, node: &JsString) -> Option<JsString> {
        let owner = self.nodes.get(owner?)?;
        let state = owner.instance_overrides.value()?;
        let value = state
            .descendants
            .iter()
            .find(|(k, _)| k == node)?
            .1
            .iter()
            .find(|(k, _)| *k == *REPLACED_LAYER_OVERRIDE)?;
        match &value.1 {
            JsValue::String(units) => Some(JsString(units.clone())),
            _ => None,
        }
    }

    /// `replacedComponentLayerId(graph, node)` (replacements.ts:18).
    pub fn replaced_component_layer_id(&self, id: &JsString) -> Option<JsString> {
        self.replaced_layer_in(self.owning_instance(id).as_ref(), id)
    }

    /// `isReplacedLayer(graph, node)` (replacements.ts:22).
    pub fn is_replaced_layer(&self, id: &JsString) -> bool {
        self.replaced_component_layer_id(id).is_some()
    }

    /// `showsReplacedLayer(graph, node)` (replacements.ts:31).
    pub fn shows_replaced_layer(&self, id: &JsString) -> bool {
        let mut seen: IndexSet<JsString> = IndexSet::new();
        let mut current = self.nodes.get(id);
        while let Some(node) = current {
            let node_id = id_of(node);
            if seen.contains(&node_id) {
                break;
            }
            if self.is_replaced_layer(&node_id) {
                return true;
            }
            seen.insert(node_id.clone());
            let source = self
                .owning_instance(&node_id)
                .and_then(|owner| self.nodes.get(&owner))
                .and_then(|owner| {
                    let state = owner.instance_overrides.value()?;
                    copied_component_layer_id(state, &id_of(owner), node)
                })
                .filter(|s| !s.0.is_empty());
            current = source.and_then(|s| self.nodes.get(&s));
        }
        false
    }

    /// `isInShownReplacedLayer(graph, nodeId)` (replacements.ts:46).
    pub fn is_in_shown_replaced_layer(&self, id: &JsString) -> bool {
        self.closest_node(id, |node| self.shows_replaced_layer(&id_of(node)))
            .is_some()
    }

    /// `copiedLayers(graph, id)` (replacements.ts:55).
    fn copied_layers(&self, id: &JsString) -> Vec<JsString> {
        let mut ids: Vec<JsString> = Vec::new();
        let mut current = self.nodes.get(id);
        while let Some(node) = current {
            let node_id = id_of(node);
            if ids.contains(&node_id) {
                break;
            }
            ids.push(node_id);
            let next = truthy_id(&node.component_id).and_then(|c| self.nodes.get(c));
            current = next.filter(|n| kind_of(n) != "COMPONENT");
        }
        ids
    }

    /// `replacedLayerMatch(graph, replaced, layerIds)` (replacements.ts:72).
    pub fn replaced_layer_match(
        &self,
        replaced: &JsString,
        layers: &[JsString],
    ) -> Option<JsString> {
        let chain = self.copied_layers(replaced);
        layers
            .iter()
            .find(|layer| chain.contains(layer) || self.copied_layers(layer).contains(replaced))
            .cloned()
    }

    /// `subtreeIds(graph, rootId)` (instances/index.ts:589): missing children included.
    fn subtree_ids(&self, root: &JsString) -> Vec<JsString> {
        let mut ids = vec![root.clone()];
        if let Some(node) = self.nodes.get(root) {
            for child in child_ids(node) {
                ids.extend(self.subtree_ids(child));
            }
        }
        ids
    }

    /// `forgetOverridesOf(graph, nodeId)` (instances/index.ts:600).
    fn forget_overrides_of(&mut self, node_id: &JsString) -> GraphResult<()> {
        let ids = self.subtree_ids(node_id);
        let Some(parent) = self
            .nodes
            .get(node_id)
            .and_then(|n| truthy_id(&n.parent_id))
            .cloned()
        else {
            return Ok(());
        };
        for ancestor in self.closest_chain(&parent) {
            let Some(node) = self.nodes.get(&ancestor) else {
                continue;
            };
            if kind_of(node) != "INSTANCE" {
                continue;
            }
            let state = state_of(node, "descendants")?;
            if !ids
                .iter()
                .any(|id| state.descendants.iter().any(|(k, _)| k == id))
            {
                continue;
            }
            let mut owned = state.clone();
            owned.descendants.retain(|(k, _)| !ids.contains(k));
            self.update_node(&ancestor, overrides_patch(owned))?;
        }
        Ok(())
    }

    /// `unlink(id)` inside `replaceInstanceLayer`.
    fn unlink_copied_layers(&mut self, id: &JsString) -> GraphResult<()> {
        let Some(node) = self.nodes.get(id) else {
            return Ok(());
        };
        let instance = kind_of(node) == "INSTANCE";
        if !instance && truthy_id(&node.component_id).is_some() {
            let changes = NodePatch(vec![NodeField::Componentid(Slot::Value(None))]);
            self.update_node(id, changes)?;
        }
        if !instance {
            let children = self
                .nodes
                .get(id)
                .map(|n| child_ids(n).to_vec())
                .unwrap_or_default();
            for child in children {
                self.unlink_copied_layers(&child)?;
            }
        }
        Ok(())
    }

    /// `replaceInstanceLayer(graph, targetId, replacementId)` (instances/index.ts:648).
    pub fn replace_instance_layer(
        &mut self,
        target_id: &JsString,
        replacement_id: &JsString,
    ) -> GraphResult<bool> {
        let (Some(target), true) = (
            self.nodes.get(target_id),
            self.nodes.contains_key(replacement_id),
        ) else {
            return Ok(false);
        };
        let Some(parent) = truthy_id(&target.parent_id).cloned() else {
            return Ok(false);
        };
        if target_id == replacement_id {
            return Ok(false);
        }
        let Some(owner) = self.owning_instance(target_id) else {
            return Ok(false);
        };
        if self.is_descendant(&parent, replacement_id)
            || self.creates_component_cycle(replacement_id, &parent)
        {
            return Ok(false);
        }
        let layer = match self.replaced_layer_in(Some(&owner), target_id) {
            Some(layer) => Some(layer),
            None => {
                let (Some(owner_node), Some(target)) =
                    (self.nodes.get(&owner), self.nodes.get(target_id))
                else {
                    return Ok(false);
                };
                copied_component_layer_id(state_of(owner_node, "descendants")?, &owner, target)
            }
        };
        let Some(layer) = layer.filter(|l| !l.0.is_empty()) else {
            return Ok(false);
        };
        self.unlink_copied_layers(replacement_id)?;
        let index = self
            .nodes
            .get(&parent)
            .and_then(|p| child_ids(p).iter().position(|c| c == target_id));
        self.forget_overrides_of(target_id)?;
        self.forget_overrides_of(replacement_id)?;
        let at = index.map_or(9_007_199_254_740_991.0, |i| i as f64);
        self.insert_child_at(replacement_id, &parent, at)?;
        if let Some(target) = self.nodes.get(target_id) {
            let placement: Vec<NodeField> = [
                "x",
                "y",
                "layoutPositioning",
                "horizontalConstraint",
                "verticalConstraint",
            ]
            .iter()
            .filter_map(|key| get(target, key).or_else(|| undefined_field(key)))
            .collect();
            self.update_node(replacement_id, NodePatch(placement))?;
        }
        self.delete_node(target_id)?;
        let Some(owner_node) = self.nodes.get_mut(&owner) else {
            return Ok(true);
        };
        let Field::Value(state) = &mut owner_node.instance_overrides else {
            return Err(
                "TypeError: Cannot read properties of undefined (reading 'descendants')".into(),
            );
        };
        set_instance_override(
            state,
            &owner,
            replacement_id,
            &JsString::from(REPLACED_LAYER_OVERRIDE),
            JsValue::String(layer.0),
        );
        let state = state.clone();
        self.update_node(&owner, overrides_patch(state))?;
        Ok(true)
    }
}
