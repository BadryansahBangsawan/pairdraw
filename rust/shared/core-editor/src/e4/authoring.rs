//! `components/authoring/visibility-edit.ts`: showing or hiding a layer of an instance that a
//! boolean component property drives sets the property.

use std::rc::Rc;

use scene_graph::scene::Graph;
use scene_graph::scene::undo::Program;
use scene_graph::types::{
    ComponentPropertyType, InstanceOverrideState, JsString, NodeField, Record, Slot,
};

use super::Act;
use crate::{Act as RootAct, Editor, R, kind, patch, truthy_parent};

/// The instance's state around a bound visibility edit, put back by undo and redo.
#[derive(Clone, Debug)]
pub struct BoundState {
    instance: JsString,
    assignments: Record<JsString>,
    overrides: InstanceOverrideState,
    layers: Vec<(JsString, bool)>,
    /// The override recorded on the instance above, taken back with the edit.
    assignment: Option<(JsString, InstanceOverrideState)>,
}

fn same_record(a: &Record<JsString>, b: &Record<JsString>) -> bool {
    a.0.len() == b.0.len()
        && a.0
            .iter()
            .all(|(k, v)| b.0.iter().any(|(k2, v2)| k == k2 && v == v2))
}

impl Editor {
    /// `refitGroupsAroundLayers(ctx, layerIds)`: the groups around the layers fit again, as no step
    /// of their own.
    fn refit_groups_around_layers(&mut self, g: &mut Graph, layers: &[JsString]) -> R<()> {
        let parents: Vec<JsString> = layers
            .iter()
            .filter_map(|id| g.node(id).and_then(truthy_parent).cloned())
            .collect();
        let mut fits = 0.0;
        g.fit_enclosing_groups(&parents, &mut fits)?;
        Ok(())
    }

    /// The `apply` of `applyBoundVisibilityEdit`.
    pub(super) fn apply_bound_state(&mut self, g: &mut Graph, state: &BoundState) -> R<()> {
        g.update_node(
            &state.instance,
            patch(vec![
                NodeField::Componentpropertyassignments(Slot::Value(state.assignments.clone())),
                NodeField::Instanceoverrides(Slot::Value(state.overrides.clone())),
            ]),
        )?;
        for (id, shown) in &state.layers {
            g.update_node(id, patch(vec![NodeField::Visible(Slot::Value(*shown))]))?;
        }
        if let Some((owner, overrides)) = &state.assignment {
            g.restore_assignment_override_state(owner, overrides.clone())?;
        }
        let layers: Vec<JsString> = state.layers.iter().map(|(id, _)| id.clone()).collect();
        self.refit_groups_around_layers(g, &layers)?;
        self.run_layout_for_node(g, &state.instance)?;
        self.request_render();
        Ok(())
    }

    /// `applyBoundVisibilityEdit(ctx, nodeId, visible)`: whether a property drives the layer, and
    /// so took the value.
    pub(crate) fn apply_bound_visibility_edit(
        &mut self,
        g: &mut Graph,
        id: &JsString,
        shown: bool,
    ) -> R<bool> {
        let Some(node) = g.node(id) else {
            return Ok(false);
        };
        let property = node
            .component_property_references
            .value()
            .and_then(|refs| refs.iter().find(|r| r.field.as_str() == "VISIBLE"))
            .map(|r| r.property_id.clone());
        let (Some(parent), Some(property)) = (truthy_parent(node).cloned(), property) else {
            return Ok(false);
        };
        let instance = g.closest(&parent, &mut |graph, item| {
            Ok(kind(item) == "INSTANCE"
                && graph
                    .component_property_definitions(item)
                    .iter()
                    .any(|d| d.id == property))
        })?;
        let Some(instance) = instance else {
            return Ok(false);
        };
        let definition = g
            .node(&instance)
            .map(|n| g.component_property_definitions(n))
            .and_then(|defs| defs.into_iter().find(|d| d.id == property));
        let Some(definition) = definition else {
            return Ok(false);
        };
        if definition.type_ != ComponentPropertyType::Boolean {
            return Ok(false);
        }
        let layers: Vec<JsString> = g
            .find_component_property_targets(&instance, &property)?
            .into_iter()
            .filter(|t| t.field.as_str() == "VISIBLE")
            .map(|t| t.node)
            .collect();
        let snapshot = |g: &Graph, assignment| {
            let node = g.node(&instance);
            BoundState {
                instance: instance.clone(),
                assignments: node
                    .and_then(|n| n.component_property_assignments.value().cloned())
                    .unwrap_or_default(),
                overrides: node
                    .and_then(|n| n.instance_overrides.value().cloned())
                    .unwrap_or(InstanceOverrideState {
                        descendants: Vec::new(),
                        self_: Vec::new(),
                    }),
                layers: layers
                    .iter()
                    .map(|l| {
                        (
                            l.clone(),
                            g.node(l)
                                .and_then(|n| n.visible.value().copied())
                                .unwrap_or(true),
                        )
                    })
                    .collect(),
                assignment,
            }
        };
        let before_assignment = g.take_assignment_override_state(&instance)?;
        let before = snapshot(g, before_assignment);
        let value = JsString::from(if shown { "true" } else { "false" });
        g.apply_component_property_value(&instance, &definition, &value)?;
        let after_assignment = g.take_assignment_override_state(&instance)?;
        let after = snapshot(g, after_assignment);
        // The property already had the value, as when another layer it drives was just shown.
        if same_record(&before.assignments, &after.assignments)
            && before.overrides == after.overrides
            && before.layers == after.layers
        {
            return Ok(true);
        }
        self.refit_groups_around_layers(g, &layers)?;
        self.run_layout_for_node(g, &instance)?;
        let step = |state: BoundState| Program::Run(RootAct::E4(Act::Bound(Rc::new(state))));
        self.push(
            g,
            &JsString::from(if shown { "Show layer" } else { "Hide layer" }),
            step(after),
            step(before),
        );
        Ok(true)
    }
}
