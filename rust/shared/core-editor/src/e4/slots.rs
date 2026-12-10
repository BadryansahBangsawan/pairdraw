//! `components/slots/index.ts` (`createSlotActions`) and `components/slots/authoring.ts`: slot
//! content edits on instances and slot definitions on components.

use std::rc::Rc;

use scene_graph::scene::Graph;
use scene_graph::scene::slots::{SlotPropertyPatch, SlotScope, slot_property_id};
use scene_graph::scene::undo::Program;
use scene_graph::types::{
    ComponentPropertyDefinition, ComponentPropertyReference, JsString, NodeField, Slot,
};

use super::Act;
use crate::{Act as RootAct, Editor, R, child_ids, kind, node_id, patch};

/// `PropertyFields`: a layer's property definitions and references.
#[derive(Clone, Debug)]
pub struct PropertyFields {
    id: JsString,
    definitions: Vec<ComponentPropertyDefinition>,
    references: Vec<ComponentPropertyReference>,
}

fn run(act: Act) -> Program<RootAct> {
    Program::Run(RootAct::E4(act))
}

fn property_fields(g: &Graph, ids: &[JsString]) -> Vec<PropertyFields> {
    let mut fields: Vec<PropertyFields> = Vec::new();
    for id in ids {
        let Some(node) = g.node(id) else { continue };
        let entry = PropertyFields {
            id: id.clone(),
            definitions: node
                .component_property_definitions
                .value()
                .cloned()
                .unwrap_or_default(),
            references: node
                .component_property_references
                .value()
                .cloned()
                .unwrap_or_default(),
        };
        // A `Map` keyed by id: a repeated id keeps its place and takes the later value.
        match fields.iter_mut().find(|f| f.id == *id) {
            Some(existing) => *existing = entry,
            None => fields.push(entry),
        }
    }
    fields
}

impl Editor {
    fn slot_at(g: &Graph, frame_id: &JsString) -> Option<(JsString, JsString)> {
        match g.slot_scope(frame_id) {
            SlotScope::Slot {
                frame,
                instance,
                property_id,
            } if frame == *frame_id => Some((instance, property_id)),
            _ => None,
        }
    }

    /// `resetSlot(frameId)` (slots/index.ts:62).
    pub fn reset_slot(&mut self, g: &mut Graph, frame_id: &JsString) -> R<()> {
        let Some((instance, property_id)) = Self::slot_at(g, frame_id) else {
            return Ok(());
        };
        self.record_subtree_edit(g, "Reset slot", std::slice::from_ref(&instance), |_, g| {
            g.reset_slot_content(frame_id, &instance, &property_id)
        })
    }

    /// `clearSlot(frameId)` (slots/index.ts:70).
    pub fn clear_slot(&mut self, g: &mut Graph, frame_id: &JsString) -> R<()> {
        let Some((instance, property_id)) = Self::slot_at(g, frame_id) else {
            return Ok(());
        };
        self.record_subtree_edit(
            g,
            "Delete slot contents",
            std::slice::from_ref(&instance),
            |_, g| g.clear_slot_content(frame_id, &instance, &property_id),
        )
    }

    /// `addInstanceToSlot(frameId, componentId)` (slots/index.ts:80).
    pub fn add_instance_to_slot(
        &mut self,
        g: &mut Graph,
        frame_id: &JsString,
        component_id: &JsString,
    ) -> R<Option<JsString>> {
        let Some((instance, property_id)) = Self::slot_at(g, frame_id) else {
            return Ok(None);
        };
        if !g.node(component_id).is_some_and(|c| kind(c) == "COMPONENT") {
            return Ok(None);
        }
        let previous = self.state.selected_ids.clone();
        let mut created: Option<JsString> = None;
        self.run_batch(g, &JsString::from("Add instance"), |e, g| {
            e.record_subtree_edit(
                g,
                "Add instance",
                std::slice::from_ref(&instance),
                |_, g| {
                    g.claim_slot_content(frame_id, &instance, &property_id)?;
                    created = g.create_instance(component_id, frame_id, &Default::default())?;
                    Ok(())
                },
            )?;
            let Some(id) = created.clone() else {
                return Ok(());
            };
            e.set_selected_ids(vec![id.clone()]);
            e.push(
                g,
                &JsString::from("Add instance"),
                Program::Run(RootAct::Select(vec![id])),
                Program::Run(RootAct::Select(previous)),
            );
            Ok(())
        })?;
        Ok(created)
    }

    /// `recordDefinitionEdit(ctx, label, nodeIds, instanceIds, mutate)` (slots/authoring.ts:40).
    fn record_definition_edit(
        &mut self,
        g: &mut Graph,
        label: &str,
        node_ids: &[JsString],
        instance_ids: &[JsString],
        mutate: impl FnOnce(&mut Self, &mut Graph) -> R<()>,
    ) -> R<()> {
        self.run_batch(g, &JsString::from(label), |e, g| {
            let before = property_fields(g, node_ids);
            if instance_ids.is_empty() {
                mutate(e, g)?;
            } else {
                e.record_subtree_edit(g, label, instance_ids, mutate)?;
            }
            let after = property_fields(g, node_ids);
            e.request_render();
            e.push(
                g,
                &JsString::from(label),
                run(Act::Fields(Rc::new(after))),
                run(Act::Fields(Rc::new(before))),
            );
            Ok(())
        })
    }

    /// `apply(fields)` of a definition edit.
    pub(super) fn apply_property_fields(
        &mut self,
        g: &mut Graph,
        fields: &[PropertyFields],
    ) -> R<()> {
        for entry in fields {
            g.update_node(
                &entry.id,
                patch(vec![
                    NodeField::Componentpropertydefinitions(Slot::Value(entry.definitions.clone())),
                    NodeField::Componentpropertyreferences(Slot::Value(entry.references.clone())),
                ]),
            )?;
        }
        self.request_render();
        Ok(())
    }

    /// `convertToSlot(frameId)` (slots/authoring.ts:77).
    pub fn convert_to_slot(&mut self, g: &mut Graph, frame_id: &JsString) -> R<Option<JsString>> {
        let Some(frame) = g.node(frame_id).cloned() else {
            return Ok(None);
        };
        let owner = if g.can_create_slot(&frame) {
            g.slot_owner(&frame)
        } else {
            None
        };
        let Some(owner) = owner else {
            return Ok(None);
        };
        let id = self.mint_property_id();
        self.record_definition_edit(g, "Create slot", &[owner, frame_id.clone()], &[], |_, g| {
            g.create_slot_property(frame_id, &id).map(|_| ())
        })?;
        Ok(Some(id))
    }

    /// `createSlot(nodes)` (slots/authoring.ts:89).
    pub fn create_slot(&mut self, g: &mut Graph) -> R<Option<JsString>> {
        let nodes = self.selected_nodes(g);
        let Some(first) = nodes.first() else {
            return Ok(None);
        };
        if nodes.len() == 1 && g.can_create_slot(first) {
            return self.convert_to_slot(g, &node_id(first));
        }
        if g.slot_owner(first).is_none() {
            return Ok(None);
        }
        self.run_batch(g, &JsString::from("Create slot"), |e, g| {
            let Some(frame) = e.wrap_in_auto_layout(g, &nodes)? else {
                return Ok(None);
            };
            g.update_node(
                &frame,
                patch(vec![NodeField::Name(Slot::Value(JsString::from("Slot")))]),
            )?;
            e.convert_to_slot(g, &frame)
        })
    }

    /// `updateSlot(ownerId, propertyId, patch)` (slots/authoring.ts:104).
    pub fn update_slot(
        &mut self,
        g: &mut Graph,
        owner_id: &JsString,
        property_id: &JsString,
        change: &SlotPropertyPatch,
    ) -> R<()> {
        self.record_definition_edit(
            g,
            "Edit slot",
            std::slice::from_ref(owner_id),
            &[],
            |_, g| {
                g.update_slot_property(owner_id, property_id, change)
                    .map(|_| ())
            },
        )
    }

    /// `removeSlot(ownerId, propertyId)` (slots/authoring.ts:112).
    pub fn remove_slot(
        &mut self,
        g: &mut Graph,
        owner_id: &JsString,
        property_id: &JsString,
    ) -> R<()> {
        let Some(owner) = g.node(owner_id).cloned() else {
            return Ok(());
        };
        // `boundFrames`: layers bound to the slot property, not looking inside instances.
        let mut frames: Vec<JsString> = Vec::new();
        fn visit(g: &Graph, id: &JsString, property_id: &JsString, frames: &mut Vec<JsString>) {
            let Some(node) = g.node(id) else { return };
            for child in child_ids(node) {
                let Some(child_node) = g.node(child) else {
                    continue;
                };
                if slot_property_id(child_node).as_ref() == Some(property_id) {
                    frames.push(child.clone());
                }
                if kind(child_node) != "INSTANCE" {
                    visit(g, child, property_id, frames);
                }
            }
        }
        visit(g, owner_id, property_id, &mut frames);
        let mut components = vec![owner_id.clone()];
        components.extend(child_ids(&owner).iter().cloned());
        let owning: Vec<JsString> = g
            .nodes()
            .filter(|n| {
                kind(n) == "INSTANCE"
                    && n.component_id
                        .value()
                        .cloned()
                        .flatten()
                        .is_some_and(|c| !c.0.is_empty() && components.contains(&c))
                    && n.component_property_assignments
                        .value()
                        .is_some_and(|a| a.0.iter().any(|(k, _)| k == property_id))
            })
            .map(node_id)
            .collect();
        let mut node_ids = vec![owner_id.clone()];
        node_ids.extend(frames);
        self.record_definition_edit(g, "Remove slot", &node_ids, &owning, |_, g| {
            g.remove_component_property(owner_id, property_id)
                .map(|_| ())
        })
    }
}
