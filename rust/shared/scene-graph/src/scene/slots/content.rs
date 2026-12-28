//! Slot content writers (`slots/content.ts`): which part of an instance a layer sits in, claiming,
//! resetting and clearing a slot's content, and the instance guard's refusals.

use js_value::JsValue;

use super::super::instances::{get_instance_override, id_of, set_instance_override};
use super::super::{Graph, GraphResult, child_ids, kind_of};
use super::slot_property_id;
use crate::types::{
    Field, FigmaSourcePayload, InstanceOverrideState, JsString, NodeField, NodePatch, Record,
    SceneNode, Shared, Slot, SourceMetadata,
};

/// `SlotScope` (content.ts:15): the part of an instance a parent is in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SlotScope {
    Free,
    Slot {
        frame: JsString,
        instance: JsString,
        property_id: JsString,
    },
    Locked {
        owner: JsString,
    },
}

/// `isGeneratedFrame(node)` (generated/index.ts:35).
fn is_generated_frame(node: &SceneNode) -> bool {
    matches!(kind_of(node), "SHAPE_WITH_TEXT" | "STICKY" | "CONNECTOR")
}

/// `slotPropertyId(node)` when it is truthy.
fn slot_id(node: &SceneNode) -> Option<JsString> {
    slot_property_id(node).filter(|id| !id.0.is_empty())
}

/// `SlotClaimSnapshot` (content.ts:101): what claiming a slot changes besides the edited layer.
#[derive(Clone, Debug, PartialEq)]
pub struct SlotClaimSnapshot {
    pub instance_id: JsString,
    pub assignments: Record<JsString>,
    pub edited_fields: Vec<JsString>,
    pub overrides: InstanceOverrideState,
    /// Each copy's `componentId`, in preorder.
    pub component_ids: Vec<(JsString, Field<Option<JsString>>)>,
    /// Each nested instance's override state, in preorder.
    pub nested_overrides: Vec<(JsString, InstanceOverrideState)>,
}

/// What reading `member` of `undefined` throws.
fn undefined_read(member: &str) -> String {
    format!("TypeError: Cannot read properties of undefined (reading '{member}')")
}

/// `cloneInstanceOverrideState(state)`, which reads `state.self` first.
fn cloned_state(state: &Field<InstanceOverrideState>) -> GraphResult<InstanceOverrideState> {
    state.value().cloned().ok_or_else(|| undefined_read("self"))
}

impl Graph {
    /// `slotScope(graph, parentId)` (content.ts:30).
    pub fn slot_scope(&self, parent: &JsString) -> SlotScope {
        let Some(owner) = self.closest_node(parent, |n| {
            slot_id(n).is_some() || kind_of(n) == "INSTANCE" || is_generated_frame(n)
        }) else {
            return SlotScope::Free;
        };
        let Some(property_id) = slot_id(owner) else {
            return SlotScope::Locked {
                owner: id_of(owner),
            };
        };
        let instance = self
            .parent_node(owner)
            .and_then(|p| self.closest_node(&id_of(p), |n| kind_of(n) == "INSTANCE"));
        match instance {
            Some(instance) => SlotScope::Slot {
                frame: id_of(owner),
                instance: id_of(instance),
                property_id,
            },
            None => SlotScope::Free,
        }
    }

    /// `descendants(graph, node, enterInstances)` (content.ts:44): preorder.
    fn slot_descendants(&self, id: &JsString, enter_instances: bool) -> Vec<JsString> {
        let mut result = Vec::new();
        let mut stack: Vec<JsString> = self
            .nodes
            .get(id)
            .map(|n| child_ids(n).iter().rev().cloned().collect())
            .unwrap_or_default();
        while let Some(child_id) = stack.pop() {
            let Some(child) = self.nodes.get(&child_id) else {
                continue;
            };
            result.push(child_id.clone());
            if enter_instances || kind_of(child) != "INSTANCE" {
                stack.extend(child_ids(child).iter().rev().cloned());
            }
            if result.len() > self.nodes.len() {
                break;
            }
        }
        result
    }

    /// `markAssignmentEdited(instance)` (content.ts:25): in place, as the TS does.
    fn mark_assignment_edited(&mut self, id: &JsString) {
        let Some(node) = self.nodes.get_mut(id) else {
            return;
        };
        let Field::Value(source) = &mut node.source else {
            return;
        };
        let field = JsString::from("componentPropertyAssignments");
        if !source.edited_fields.contains(&field) {
            source.edited_fields.push(field);
        }
    }

    /// `claimSlotContent(graph, scope)` (content.ts:59): the instance takes the slot's content as
    /// its own.
    pub fn claim_slot_content(
        &mut self,
        frame: &JsString,
        instance: &JsString,
        property_id: &JsString,
    ) -> GraphResult<()> {
        let owns = self
            .nodes
            .get(frame)
            .is_some_and(|f| self.owns_slot_content(f, Some(property_id)));
        if owns {
            return Ok(());
        }
        for node_id in self.slot_descendants(frame, false) {
            self.edit_own_overrides(instance, |state| {
                state.descendants.retain(|(k, _)| *k != node_id);
            });
            if self.nodes.get(&node_id).map(kind_of) != Some("INSTANCE") {
                self.update_node(
                    &node_id,
                    NodePatch(vec![NodeField::Componentid(Slot::Value(None))]),
                )?;
                continue;
            }
            for inner in self.slot_descendants(&node_id, true) {
                let fields = self
                    .nodes
                    .get(instance)
                    .and_then(|n| n.instance_overrides.value())
                    .and_then(|s| s.descendants.iter().find(|(k, _)| *k == inner))
                    .map(|(_, fields)| fields.clone());
                let Some(fields) = fields else {
                    continue;
                };
                for (field, value) in fields {
                    if &field != "sourceComponentId" {
                        self.edit_own_overrides(&node_id, |state| {
                            set_instance_override(state, &node_id, &inner, &field, value.clone());
                        });
                    }
                }
                self.edit_own_overrides(instance, |state| {
                    state.descendants.retain(|(k, _)| *k != inner);
                });
            }
            let own = self.own_overrides(&node_id);
            self.update_node(
                &node_id,
                NodePatch(vec![NodeField::Instanceoverrides(Slot::Value(own))]),
            )?;
        }
        let own = self.own_overrides(instance);
        let mut assignments = self
            .nodes
            .get(instance)
            .and_then(|n| n.component_property_assignments.value().cloned())
            .unwrap_or_default();
        assignments.insert(property_id.clone(), JsString::default());
        self.update_node(
            instance,
            NodePatch(vec![
                NodeField::Instanceoverrides(Slot::Value(own)),
                NodeField::Componentpropertyassignments(Slot::Value(assignments)),
            ]),
        )?;
        self.mark_assignment_edited(instance);
        Ok(())
    }

    /// `ownInstanceOverrides(node)` then an in-place edit, as the TS edits the live state.
    fn edit_own_overrides(
        &mut self,
        id: &JsString,
        edit: impl FnOnce(&mut crate::types::InstanceOverrideState),
    ) {
        if let Some(node) = self.nodes.get_mut(id)
            && let Field::Value(state) = &mut node.instance_overrides
        {
            edit(state);
        }
    }

    fn own_overrides(&self, id: &JsString) -> crate::types::InstanceOverrideState {
        self.nodes
            .get(id)
            .and_then(|n| n.instance_overrides.value().cloned())
            .unwrap_or_else(|| crate::types::InstanceOverrideState {
                descendants: Vec::new(),
                self_: Vec::new(),
            })
    }

    /// `snapshotSlotClaim(graph, scope)` (content.ts:113): the state `claim_slot_content` would
    /// replace, or `None` when the instance already owns the slot.
    pub fn snapshot_slot_claim(
        &self,
        frame: &JsString,
        instance: &JsString,
        property_id: &JsString,
    ) -> GraphResult<Option<SlotClaimSnapshot>> {
        let owns = self
            .nodes
            .get(frame)
            .is_some_and(|f| self.owns_slot_content(f, Some(property_id)));
        if owns {
            return Ok(None);
        }
        let Some(owner) = self.nodes.get(instance) else {
            return Ok(None);
        };
        let mut component_ids = Vec::new();
        let mut nested_overrides = Vec::new();
        for id in self.slot_descendants(frame, false) {
            let Some(node) = self.nodes.get(&id) else {
                continue;
            };
            component_ids.push((id.clone(), node.component_id.clone()));
            if kind_of(node) == "INSTANCE" {
                nested_overrides.push((id, cloned_state(&node.instance_overrides)?));
            }
        }
        let assignments = owner
            .component_property_assignments
            .value()
            .cloned()
            .unwrap_or_default();
        let Field::Value(source) = &owner.source else {
            return Err(undefined_read("editedFields"));
        };
        Ok(Some(SlotClaimSnapshot {
            instance_id: instance.clone(),
            assignments,
            edited_fields: source.edited_fields.clone(),
            overrides: cloned_state(&owner.instance_overrides)?,
            component_ids,
            nested_overrides,
        }))
    }

    /// `restoreSlotClaim(graph, snapshot)` (content.ts:139): the instance stops owning the slot
    /// and its copies follow the component again.
    pub fn restore_slot_claim(&mut self, snapshot: &SlotClaimSnapshot) -> GraphResult<()> {
        for (id, component_id) in &snapshot.component_ids {
            if self.nodes.contains_key(id) {
                let value = match component_id {
                    Field::Value(v) => Slot::Value(v.clone()),
                    Field::Absent | Field::Undefined => Slot::Undefined,
                };
                self.update_node(id, NodePatch(vec![NodeField::Componentid(value)]))?;
            }
        }
        for (id, state) in &snapshot.nested_overrides {
            if self.nodes.contains_key(id) {
                self.update_node(
                    id,
                    NodePatch(vec![NodeField::Instanceoverrides(Slot::Value(
                        state.clone(),
                    ))]),
                )?;
            }
        }
        let Some(owner) = self.nodes.get(&snapshot.instance_id) else {
            return Ok(());
        };
        // `source: { ...instance.source, editedFields }`: a missing source spreads to an object
        // holding only the snapshot's edited fields.
        let mut source = match &owner.source {
            Field::Value(source) => source.clone(),
            Field::Absent | Field::Undefined => Shared::from(SourceMetadata {
                drawio: Field::Absent,
                edited_fields: Vec::new(),
                fig: FigmaSourcePayload {
                    component_prop_assignments: Vec::new(),
                    derived_symbol_data: Vec::new(),
                    derived_symbol_data_layout_version: None,
                    layout: None,
                    raw_node_fields: Record::default(),
                    raw_size: None,
                    raw_transform: None,
                    symbol_overrides: Vec::new(),
                    uniform_scale_factor: None,
                },
                format: None,
                id: None,
                order_key: None,
            }),
        };
        source.edited_fields.clone_from(&snapshot.edited_fields);
        self.update_node(
            &snapshot.instance_id,
            NodePatch(vec![
                NodeField::Componentpropertyassignments(Slot::Value(snapshot.assignments.clone())),
                NodeField::Instanceoverrides(Slot::Value(snapshot.overrides.clone())),
                NodeField::Source(Slot::Value(source)),
            ]),
        )
    }

    /// `enclosingSlotScope(graph, fromId)` (content.ts:262): the slot a layer sits inside, walking
    /// out past nested instances. Returns `(frame, instance, propertyId)`.
    pub fn enclosing_slot_scope(&self, from: &JsString) -> Option<(JsString, JsString, JsString)> {
        let mut current = Some(from.clone());
        let mut steps = 0;
        while let Some(id) = current {
            match self.slot_scope(&id) {
                SlotScope::Slot {
                    frame,
                    instance,
                    property_id,
                } => return Some((frame, instance, property_id)),
                SlotScope::Free => return None,
                SlotScope::Locked { .. } => {}
            }
            let node = self.nodes.get(&id)?;
            if kind_of(node) != "INSTANCE" {
                return None;
            }
            current = node
                .parent_id
                .value()
                .cloned()
                .flatten()
                .filter(|p| !p.0.is_empty());
            steps += 1;
            if steps > self.nodes.len() {
                return None;
            }
        }
        None
    }

    /// `resetSlotContent(graph, scope)` (content.ts:294): the slot shows its component's content
    /// again.
    pub fn reset_slot_content(
        &mut self,
        frame: &JsString,
        instance: &JsString,
        property_id: &JsString,
    ) -> GraphResult<()> {
        let children = self
            .nodes
            .get(frame)
            .map(|n| child_ids(n).to_vec())
            .unwrap_or_default();
        for child in children {
            self.delete_node(&child)?;
        }
        let mut assignments = self
            .nodes
            .get(instance)
            .and_then(|n| n.component_property_assignments.value().cloned())
            .unwrap_or_default();
        assignments.0.retain(|(k, _)| k != property_id);
        self.update_node(
            instance,
            NodePatch(vec![NodeField::Componentpropertyassignments(Slot::Value(
                assignments,
            ))]),
        )?;
        self.mark_assignment_edited(instance);
        let source = self.nodes.get(instance).and_then(|owner| {
            let frame_node = self.nodes.get(frame)?;
            let state = owner.instance_overrides.value()?;
            match get_instance_override(state, instance, frame, "sourceComponentId") {
                Some(JsValue::String(units)) => Some(JsString(units.clone())),
                _ => frame_node.component_id.value().cloned().flatten(),
            }
        });
        let Some(source) = source.filter(|s| !s.0.is_empty() && self.nodes.contains_key(s)) else {
            return Ok(());
        };
        self.clone_children_with_mapping(&source, frame, super::super::instances::CloneMode::Deep)?;
        let children = self
            .nodes
            .get(frame)
            .map(|n| child_ids(n).to_vec())
            .unwrap_or_default();
        for child in children {
            self.apply_bound_paint_colors_in(&child)?;
        }
        Ok(())
    }

    /// `clearSlotContent(graph, scope)` (content.ts:316): the instance keeps owning the slot, now
    /// empty.
    pub fn clear_slot_content(
        &mut self,
        frame: &JsString,
        instance: &JsString,
        property_id: &JsString,
    ) -> GraphResult<()> {
        self.claim_slot_content(frame, instance, property_id)?;
        let children = self
            .nodes
            .get(frame)
            .map(|n| child_ids(n).to_vec())
            .unwrap_or_default();
        for child in children {
            self.delete_node(&child)?;
        }
        Ok(())
    }

    fn locked_owner_label(&self, owner: &JsString) -> String {
        let Some(node) = self.nodes.get(owner) else {
            return String::new();
        };
        let name = node.name.value().map(JsString::spelled).unwrap_or_default();
        if kind_of(node) == "INSTANCE" {
            format!(
                "Instance \"{name}\" keeps its own layers; put content in one of its slots, or detach it first."
            )
        } else {
            format!("\"{name}\" keeps its own layers.")
        }
    }

    fn slice_parent_refusal(&self, parent: &JsString, method: &str) -> Option<String> {
        (self.nodes.get(parent).map(kind_of) == Some("SLICE")).then(|| {
            format!("in {method}: Cannot add a layer to a slice: a slice is an export region.")
        })
    }

    fn locked_refusal(&self, owner: &JsString, method: &str, what: &str) -> String {
        format!(
            "in {method}: Cannot move node. {what} {}",
            self.locked_owner_label(owner)
        )
    }

    /// `childPlacementRefusal(graph, parentId, method)` (content.ts:190).
    pub fn child_placement_refusal(&self, parent: &JsString, method: &str) -> Option<String> {
        if let Some(refusal) = self.slice_parent_refusal(parent, method) {
            return Some(refusal);
        }
        match self.slot_scope(parent) {
            SlotScope::Locked { owner } => Some(self.locked_refusal(
                &owner,
                method,
                "New parent is an instance or is inside of an instance.",
            )),
            _ => None,
        }
    }

    /// `assertChildPlacement(graph, parentId, method)` (content.ts:203).
    pub fn assert_child_placement(&mut self, parent: &JsString, method: &str) -> GraphResult<()> {
        if let Some(refusal) = self.child_placement_refusal(parent, method) {
            return Err(format!("InstanceGuardError: {refusal}"));
        }
        self.claim_scope(parent)
    }

    fn claim_scope(&mut self, parent: &JsString) -> GraphResult<()> {
        if let SlotScope::Slot {
            frame,
            instance,
            property_id,
        } = self.slot_scope(parent)
        {
            self.claim_slot_content(&frame, &instance, &property_id)?;
        }
        Ok(())
    }

    /// `groupPlacementRefusal(graph, parentId, memberIds, method)` (content.ts:211).
    pub fn group_placement_refusal(
        &self,
        parent: &JsString,
        members: &[JsString],
        method: &str,
    ) -> Option<String> {
        if let Some(refusal) = self.slice_parent_refusal(parent, method) {
            return Some(refusal);
        }
        if let SlotScope::Locked { owner } = self.slot_scope(parent) {
            return Some(self.locked_refusal(
                &owner,
                method,
                "New parent is an instance or is inside of an instance.",
            ));
        }
        for id in members {
            let Some(member_parent) = self.member_parent(id) else {
                continue;
            };
            if let SlotScope::Locked { owner } = self.slot_scope(&member_parent) {
                return Some(self.locked_refusal(&owner, method, "Node is inside of an instance."));
            }
        }
        None
    }

    /// `graph.getNode(id)?.parentId` when it is truthy.
    fn member_parent(&self, id: &JsString) -> Option<JsString> {
        self.nodes
            .get(id)?
            .parent_id
            .value()
            .cloned()
            .flatten()
            .filter(|p| !p.0.is_empty())
    }

    /// `assertGroupPlacement(graph, parentId, memberIds, method)` (content.ts:233).
    pub fn assert_group_placement(
        &mut self,
        parent: &JsString,
        members: &[JsString],
        method: &str,
    ) -> GraphResult<()> {
        if let Some(refusal) = self.group_placement_refusal(parent, members, method) {
            return Err(format!("InstanceGuardError: {refusal}"));
        }
        self.claim_scope(parent)?;
        for id in members {
            if let Some(member_parent) = self.member_parent(id) {
                self.claim_scope(&member_parent)?;
            }
        }
        Ok(())
    }

    /// `nodeMovementRefusal(graph, nodeId, method)` (content.ts:251).
    pub fn node_movement_refusal(&self, node: &JsString, method: &str) -> Option<String> {
        let parent = self.member_parent(node)?;
        match self.slot_scope(&parent) {
            SlotScope::Locked { owner } => {
                Some(self.locked_refusal(&owner, method, "Node is inside of an instance."))
            }
            _ => None,
        }
    }

    /// `assertNodeMovable(graph, nodeId, method)` (content.ts:262).
    pub fn assert_node_movable(&mut self, node: &JsString, method: &str) -> GraphResult<()> {
        if let Some(refusal) = self.node_movement_refusal(node, method) {
            return Err(format!("InstanceGuardError: {refusal}"));
        }
        match self.member_parent(node) {
            Some(parent) => self.claim_scope(&parent),
            None => Ok(()),
        }
    }
}
