//! `components/properties.ts`: setting and reading an instance's component properties.

use std::rc::Rc;

use scene_graph::scene::Graph;
use scene_graph::types::{
    ComponentPropertyDefinition, ComponentPropertyReferenceField as Field_, ComponentPropertyType,
    InstanceOverrideState, JsString, NodeField, Record, Slot,
};

use super::Act;
use super::overrides::state_of;
use super::swap::measure_property_text;
use crate::{Act as RootAct, Editor, R, assert_node_editable, kind, patch};
use scene_graph::scene::undo::Program;

/// What an instance's property edit puts back on undo.
#[derive(Clone, Debug)]
pub struct Assign {
    instance: JsString,
    definition: ComponentPropertyDefinition,
    /// The value to apply on redo.
    value: JsString,
    before: Option<Before>,
}

#[derive(Clone, Debug)]
pub struct Before {
    assignments: Record<JsString>,
    overrides: InstanceOverrideState,
    assignment_override: Option<(JsString, InstanceOverrideState)>,
    values: Vec<JsString>,
}

fn js_bool(value: bool) -> JsString {
    JsString::from(if value { "true" } else { "false" })
}

impl Editor {
    /// `applyPropertyValue(ctx, instanceId, definition, value)` (properties.ts:50).
    fn apply_property_value(
        &mut self,
        g: &mut Graph,
        instance: &JsString,
        definition: &ComponentPropertyDefinition,
        value: &JsString,
    ) -> R<bool> {
        let result = g.apply_component_property_value(instance, definition, value)?;
        measure_property_text(g, instance, definition, Some(&self.e10.font_manager))?;
        Ok(definition.type_ != ComponentPropertyType::InstanceSwap || result.is_some())
    }

    /// `targetValue(target)` (properties.ts:28).
    fn target_value(
        &self,
        g: &Graph,
        target: &scene_graph::scene::components::ComponentPropertyTarget,
    ) -> JsString {
        let node = g.node(&target.node);
        match target.field {
            Field_::Text => node
                .and_then(|n| n.text.value().cloned())
                .unwrap_or_default(),
            Field_::Visible => js_bool(
                node.and_then(|n| n.visible.value().copied())
                    .unwrap_or(false),
            ),
            _ => g
                .node(&target.source)
                .and_then(|s| s.component_id.value().cloned().flatten())
                .filter(|c| !c.0.is_empty())
                .or_else(|| node.and_then(|n| n.component_id.value().cloned().flatten()))
                .unwrap_or_default(),
        }
    }

    /// `getInstanceComponentPropertyValue(instanceId, definition)` (properties.ts:100).
    pub fn instance_component_property_value(
        &self,
        g: &Graph,
        instance: &JsString,
        property: &JsString,
    ) -> R<Option<JsString>> {
        let Some(node) = g.node(instance).filter(|n| kind(n) == "INSTANCE") else {
            return Ok(None);
        };
        let Some(definition) = g
            .component_property_definitions(node)
            .into_iter()
            .find(|d| d.id == *property)
        else {
            return Ok(None);
        };
        if definition.type_ == ComponentPropertyType::Variant {
            let component = node
                .component_id
                .value()
                .cloned()
                .flatten()
                .filter(|c| !c.0.is_empty())
                .and_then(|c| g.node(&c));
            let found = component.and_then(|c| {
                c.component_property_values.value().and_then(|v| {
                    v.0.iter()
                        .find(|(k, _)| *k == definition.name)
                        .map(|(_, v)| v.clone())
                })
            });
            return Ok(Some(found.unwrap_or(definition.default_value)));
        }
        let assigned = node
            .component_property_assignments
            .value()
            .and_then(|a| {
                a.0.iter()
                    .find(|(k, _)| *k == definition.id)
                    .map(|(_, v)| v.clone())
            })
            .unwrap_or_else(|| definition.default_value.clone());
        if definition.type_ == ComponentPropertyType::InstanceSwap {
            return Ok(Some(
                g.resolve_component_property_value(&assigned)?
                    .unwrap_or(assigned),
            ));
        }
        Ok(Some(assigned))
    }

    /// `setInstanceComponentProperty(instanceId, propertyId, value)` (properties.ts:127).
    pub fn set_instance_component_property(
        &mut self,
        g: &mut Graph,
        instance_id: &JsString,
        property: &JsString,
        value: &JsString,
    ) -> R<()> {
        let Some(instance) = g
            .node(instance_id)
            .filter(|n| kind(n) == "INSTANCE")
            .cloned()
        else {
            return Ok(());
        };
        assert_node_editable(g, instance_id)?;
        let Some(definition) = g
            .component_property_definitions(&instance)
            .into_iter()
            .find(|d| d.id == *property)
        else {
            return Ok(());
        };
        if definition.type_ == ComponentPropertyType::Variant {
            self.switch_instance_variant(g, instance_id, &definition.name, value)?;
            return Ok(());
        }
        if definition.type_ == ComponentPropertyType::InstanceSwap {
            let label = format!("Change {}", definition.name.spelled());
            self.record_edit(g, &label, false, false, |e, g| {
                if e.apply_property_value(g, instance_id, &definition, value)? {
                    e.run_layout_for_node(g, instance_id)?;
                }
                Ok(())
            })?;
            self.request_render();
            return Ok(());
        }
        let assignments = instance
            .component_property_assignments
            .value()
            .cloned()
            .unwrap_or_default();
        let overrides = state_of(g, instance_id);
        let assignment_override = g.take_assignment_override_state(instance_id)?;
        let values: Vec<JsString> = g
            .find_component_property_targets(instance_id, property)?
            .iter()
            .map(|t| self.target_value(g, t))
            .collect();
        if !self.apply_property_value(g, instance_id, &definition, value)? {
            return Ok(());
        }
        self.run_layout_for_node(g, instance_id)?;
        let label = JsString::from(format!("Change {}", definition.name.spelled()).as_str());
        let forward = Assign {
            instance: instance_id.clone(),
            definition: definition.clone(),
            value: value.clone(),
            before: None,
        };
        let inverse = Assign {
            before: Some(Before {
                assignments,
                overrides,
                assignment_override,
                values,
            }),
            ..forward.clone()
        };
        self.push(
            g,
            &label,
            Program::Run(RootAct::E4(Act::Assign(Rc::new(forward)))),
            Program::Run(RootAct::E4(Act::Assign(Rc::new(inverse)))),
        );
        self.request_render();
        Ok(())
    }

    pub(super) fn run_assign(&mut self, g: &mut Graph, assign: &Assign) -> R<()> {
        let Some(before) = &assign.before else {
            self.apply_property_value(g, &assign.instance, &assign.definition, &assign.value)?;
            self.run_layout_for_node(g, &assign.instance)?;
            self.request_render();
            return Ok(());
        };
        if g.node(&assign.instance).is_some() {
            let targets =
                g.find_component_property_targets(&assign.instance, &assign.definition.id)?;
            g.update_node(
                &assign.instance,
                patch(vec![
                    NodeField::Componentpropertyassignments(Slot::Value(
                        before.assignments.clone(),
                    )),
                    NodeField::Instanceoverrides(Slot::Value(before.overrides.clone())),
                ]),
            )?;
            if let Some((owner, state)) = &before.assignment_override {
                g.restore_assignment_override_state(owner, state.clone())?;
            }
            for (index, target) in targets.iter().enumerate() {
                let value = before.values.get(index).cloned().unwrap_or_default();
                let is_text = g.node(&target.node).is_some_and(|n| kind(n) == "TEXT");
                if target.field == Field_::Text && is_text {
                    g.update_node(
                        &target.node,
                        patch(vec![NodeField::Text(Slot::Value(value))]),
                    )?;
                } else if target.field == Field_::Visible {
                    g.update_node(
                        &target.node,
                        patch(vec![NodeField::Visible(Slot::Value(
                            value.0 == "true".encode_utf16().collect::<Vec<u16>>(),
                        ))]),
                    )?;
                }
            }
            measure_property_text(
                g,
                &assign.instance,
                &assign.definition,
                Some(&self.e10.font_manager),
            )?;
            self.run_layout_for_node(g, &assign.instance)?;
        }
        self.request_render();
        Ok(())
    }
}
