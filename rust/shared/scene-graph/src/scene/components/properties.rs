//! Component property writers (`components/properties.ts`): assigning a property's value on an
//! instance and removing a property from a main component.

use js_value::JsValue;

use super::super::instances::set_instance_override;
use super::super::{Graph, GraphResult, child_ids, kind_of};
use crate::types::{
    ComponentPropertyDefinition, ComponentPropertyReferenceField, ComponentPropertyType, Field,
    JsString, NodeField, NodePatch, Slot,
};

impl Graph {
    /// `ownInstanceOverrides(owner)` then `setInstanceOverride`, in place as the TS does.
    fn set_own_override(&mut self, owner: &JsString, node: &JsString, field: &str, value: JsValue) {
        if let Some(target) = self.nodes.get_mut(owner)
            && let Field::Value(state) = &mut target.instance_overrides
        {
            set_instance_override(state, owner, node, &JsString::from(field), value);
        }
    }

    /// `applyComponentPropertyValue(graph, instanceId, definition, value)` (properties.ts:154):
    /// the instance (or, for an instance swap, the component swapped in), or `None`.
    pub fn apply_component_property_value(
        &mut self,
        instance_id: &JsString,
        definition: &ComponentPropertyDefinition,
        value: &JsString,
    ) -> GraphResult<Option<JsString>> {
        if self.nodes.get(instance_id).map(kind_of) != Some("INSTANCE") {
            return Ok(None);
        }
        if definition.type_ == ComponentPropertyType::Variant {
            return Ok(None);
        }
        // The TS targets hold the layer objects found here; their types are read from them.
        let targets: Vec<(JsString, ComponentPropertyReferenceField, JsString, String)> = self
            .find_component_property_targets(instance_id, &definition.id)?
            .into_iter()
            .map(|t| {
                let kind = self
                    .nodes
                    .get(&t.node)
                    .map(kind_of)
                    .unwrap_or("")
                    .to_owned();
                (t.node, t.field, t.source, kind)
            })
            .collect();
        let swap = definition.type_ == ComponentPropertyType::InstanceSwap;
        let target = if swap {
            self.resolve_component_property_value(value)?
        } else {
            None
        };
        if swap && target.is_none() {
            return Ok(None);
        }
        match definition.type_ {
            ComponentPropertyType::Text => {
                for (node, field, _, kind) in &targets {
                    if *field != ComponentPropertyReferenceField::Text || kind != "TEXT" {
                        continue;
                    }
                    self.update_node(
                        node,
                        NodePatch(vec![NodeField::Text(Slot::Value(value.clone()))]),
                    )?;
                    if self.find_instance_ancestor(node).is_some() {
                        self.set_own_override(
                            instance_id,
                            node,
                            "text",
                            JsValue::String(value.0.clone()),
                        );
                    }
                }
            }
            ComponentPropertyType::Boolean => {
                for (node, field, _, _) in &targets {
                    if *field != ComponentPropertyReferenceField::Visible {
                        continue;
                    }
                    let inside = self.find_instance_ancestor(node).is_some();
                    let visible = value == "true";
                    self.update_node(
                        node,
                        NodePatch(vec![NodeField::Visible(Slot::Value(visible))]),
                    )?;
                    if inside {
                        self.set_own_override(instance_id, node, "visible", JsValue::Bool(visible));
                    }
                }
            }
            _ => {
                if let Some(target) = &target {
                    let target_name = self
                        .nodes
                        .get(target)
                        .and_then(|n| n.name.value().cloned())
                        .unwrap_or_default();
                    for (node, field, source, kind) in &targets {
                        if *field != ComponentPropertyReferenceField::InstanceSwap
                            || kind != "INSTANCE"
                        {
                            continue;
                        }
                        self.swap_instance_component(node, target, false, true)?;
                        let Some(owner) = self.nodes.get(instance_id) else {
                            continue;
                        };
                        let Field::Value(mut owned) = owner.instance_overrides.clone() else {
                            continue;
                        };
                        for (key, v) in [
                            ("name", &target_name),
                            ("componentId", target),
                            ("sourceComponentId", source),
                        ] {
                            set_instance_override(
                                &mut owned,
                                instance_id,
                                node,
                                &JsString::from(key),
                                JsValue::String(v.0.clone()),
                            );
                        }
                        self.update_node(
                            instance_id,
                            NodePatch(vec![NodeField::Instanceoverrides(Slot::Value(owned))]),
                        )?;
                    }
                }
            }
        }
        let mut assignments = self
            .nodes
            .get(instance_id)
            .and_then(|n| n.component_property_assignments.value().cloned())
            .unwrap_or_default();
        let previous = assignments
            .0
            .iter()
            .find(|(k, _)| *k == definition.id)
            .map(|(_, v)| v.clone());
        let assigned = match (&target, swap) {
            (Some(target), true) => target.clone(),
            _ => value.clone(),
        };
        assignments.insert(definition.id.clone(), assigned.clone());
        self.update_node(
            instance_id,
            NodePatch(vec![NodeField::Componentpropertyassignments(Slot::Value(
                assignments,
            ))]),
        )?;
        if previous.as_ref() != Some(&assigned) {
            self.record_assignment_override(instance_id, &definition.id, value)?;
        }
        Ok(if swap {
            target
        } else {
            Some(instance_id.clone())
        })
    }

    /// `componentSubtree(graph, componentId)` (properties.ts:186): preorder from the component.
    fn component_subtree(&self, id: &JsString) -> Vec<JsString> {
        if !self.nodes.contains_key(id) {
            return Vec::new();
        }
        let mut nodes = Vec::new();
        let mut stack = vec![id.clone()];
        while let Some(current) = stack.pop() {
            let Some(node) = self.nodes.get(&current) else {
                continue;
            };
            nodes.push(current);
            stack.extend(
                child_ids(node)
                    .iter()
                    .rev()
                    .filter(|c| self.nodes.contains_key(*c))
                    .cloned(),
            );
            if nodes.len() > self.nodes.len() {
                break;
            }
        }
        nodes
    }

    /// `componentInstances(graph, componentId)` (properties.ts:199): in document order.
    fn component_instances(&self, id: &JsString) -> Vec<JsString> {
        self.nodes
            .values()
            .filter(|n| {
                kind_of(n) == "INSTANCE"
                    && n.component_id.value().cloned().flatten().as_ref() == Some(id)
            })
            .map(super::super::instances::id_of)
            .collect()
    }

    /// `removePropertyFromNode(graph, node, propertyId)` (properties.ts:205).
    fn remove_property_from_node(&mut self, id: &JsString, property: &JsString) -> GraphResult<()> {
        let Some(node) = self.nodes.get(id) else {
            return Ok(());
        };
        let references = node
            .component_property_references
            .value()
            .cloned()
            .unwrap_or_default();
        if references.iter().any(|r| r.property_id == *property) {
            let kept = references
                .into_iter()
                .filter(|r| r.property_id != *property)
                .collect();
            self.update_node(
                id,
                NodePatch(vec![NodeField::Componentpropertyreferences(Slot::Value(
                    kept,
                ))]),
            )?;
        }
        let Some(node) = self.nodes.get(id) else {
            return Ok(());
        };
        if kind_of(node) != "INSTANCE" {
            return Ok(());
        }
        let Some(mut assignments) = node.component_property_assignments.value().cloned() else {
            return Ok(());
        };
        if assignments.0.iter().any(|(k, _)| k == property) {
            assignments.0.retain(|(k, _)| k != property);
            self.update_node(
                id,
                NodePatch(vec![NodeField::Componentpropertyassignments(Slot::Value(
                    assignments,
                ))]),
            )?;
        }
        Ok(())
    }

    /// `removeComponentProperty(graph, ownerId, propertyId)` (properties.ts:226).
    pub fn remove_component_property(
        &mut self,
        owner_id: &JsString,
        property: &JsString,
    ) -> GraphResult<bool> {
        let Some(owner) = self.nodes.get(owner_id) else {
            return Ok(false);
        };
        let kind = kind_of(owner);
        if kind != "COMPONENT" && kind != "COMPONENT_SET" {
            return Ok(false);
        }
        let is_set = kind == "COMPONENT_SET";
        let definitions = owner
            .component_property_definitions
            .value()
            .cloned()
            .unwrap_or_default()
            .into_iter()
            .filter(|d| d.id != *property)
            .collect();
        self.update_node(
            owner_id,
            NodePatch(vec![NodeField::Componentpropertydefinitions(Slot::Value(
                definitions,
            ))]),
        )?;
        let mut nodes = self.component_subtree(owner_id);
        nodes.extend(self.component_instances(owner_id));
        if is_set {
            let children = self
                .nodes
                .get(owner_id)
                .map(|n| child_ids(n).to_vec())
                .unwrap_or_default();
            for child in children {
                nodes.extend(self.component_subtree(&child));
                nodes.extend(self.component_instances(&child));
            }
        }
        for id in nodes {
            self.remove_property_from_node(&id, property)?;
        }
        Ok(true)
    }
}
