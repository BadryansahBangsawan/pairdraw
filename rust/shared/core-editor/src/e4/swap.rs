//! `components/replace.ts`, `components/to-frame.ts` and the swap of `components/properties.ts`:
//! replacing layers inside an instance, swapping an instance's component, and turning a main
//! component back into a frame.

use scene_graph::scene::Graph;
use scene_graph::types::{
    ComponentPropertyType, JsString, NodeField, NodePatch, NodeType, Record, Slot,
};

use crate::{Editor, R, assert_node_editable, kind, patch, truthy_parent};

/// `canConvertComponentToFrame(graph, node)`: a main component that is not a variant and not a
/// library's.
fn can_convert(g: &Graph, id: &JsString) -> bool {
    let Some(node) = g.node(id) else {
        return false;
    };
    if kind(node) != "COMPONENT" {
        return false;
    }
    if truthy_parent(node)
        .and_then(|p| g.node(p))
        .is_some_and(|p| kind(p) == "COMPONENT_SET")
    {
        return false;
    }
    assert_node_editable(g, id).is_ok()
}

/// `collectComponentInstances(graph, componentId)`: its instances and theirs, in discovery order.
fn collect_instances(g: &Graph, component: &JsString) -> Vec<JsString> {
    let mut found: Vec<JsString> = Vec::new();
    let mut pending = vec![component.clone()];
    while let Some(main) = pending.pop() {
        for instance in g.get_instances(&main) {
            if found.contains(&instance) {
                continue;
            }
            found.push(instance.clone());
            pending.push(instance);
        }
    }
    found
}

/// `measurePropertyText(ctx, instanceId, definition)` (properties.ts:38): the text layers a text
/// property gave new characters take the size the text engine gives them (slice E6).
pub(super) fn measure_property_text(
    g: &mut Graph,
    instance: &JsString,
    definition: &scene_graph::types::ComponentPropertyDefinition,
) -> R<()> {
    if definition.type_ != ComponentPropertyType::Text || g.node(instance).is_none() {
        return Ok(());
    }
    let targets = g.find_component_property_targets(instance, &definition.id)?;
    for target in targets {
        if target.field.as_str() != "TEXT" {
            continue;
        }
        let Some(node) = g.node(&target.node) else {
            continue;
        };
        let text = NodePatch(vec![NodeField::Text(crate::slot(&node.text))]);
        let changes = crate::e6::text_auto_resize_changes(node, &text);
        if !changes.0.is_empty() {
            g.update_node(&target.node, changes)?;
        }
    }
    Ok(())
}

impl Editor {
    /// `reapplyInstanceComponentProperties(ctx, instanceId)` (properties.ts:60).
    pub(crate) fn reapply_component_properties(&mut self, g: &mut Graph, id: &JsString) -> R<()> {
        let Some(instance) = g.node(id).cloned() else {
            return Ok(());
        };
        if kind(&instance) != "INSTANCE" {
            return Ok(());
        }
        let definitions = g.component_property_definitions(&instance);
        let assignments: Record<JsString> = instance
            .component_property_assignments
            .value()
            .cloned()
            .unwrap_or_default();
        for (property, value) in &assignments.0 {
            let Some(definition) = definitions.iter().find(|d| d.id == *property) else {
                continue;
            };
            if definition.type_ == ComponentPropertyType::Variant {
                continue;
            }
            g.apply_component_property_value(id, definition, value)?;
            measure_property_text(g, id, definition)?;
        }
        Ok(())
    }

    /// `reapplyInstanceComponentProperties(ctx, instanceId)` (`properties.ts:60`).
    pub fn reapply_instance_component_properties(&mut self, g: &mut Graph, id: &JsString) -> R<()> {
        self.reapply_component_properties(g, id)
    }

    /// `replaceableInstanceLayers(ctx, ids)`.
    pub fn replaceable_instance_layers(&self, g: &Graph, ids: &[JsString]) -> Vec<JsString> {
        ids.iter()
            .filter(|id| {
                g.node(id).is_some_and(|n| {
                    n.locked.value().copied() != Some(true)
                        && g.can_replace_instance_layer(id)
                        && assert_node_editable(g, id).is_ok()
                })
            })
            .cloned()
            .collect()
    }

    /// `replaceInstanceLayersWith(ctx, targetIds, layerIds)` (replace.ts:39).
    pub fn replace_instance_layers_with(
        &mut self,
        g: &mut Graph,
        target_ids: &[JsString],
        layer_ids: &[JsString],
    ) -> R<Vec<JsString>> {
        let Some(replacement) = layer_ids.first().cloned() else {
            return Ok(Vec::new());
        };
        let targets = self.replaceable_instance_layers(g, target_ids);
        if targets.is_empty() {
            return Ok(Vec::new());
        }
        for id in &targets {
            assert_node_editable(g, id)?;
        }
        let placed = self.record_edit(g, "Replace in instance", false, false, |e, g| {
            let Some(parent) = g.node(&replacement).and_then(truthy_parent).cloned() else {
                return Ok(Vec::new());
            };
            // Copies first, while the replacement is still where it was put.
            let mut replacements: Vec<Option<JsString>> = Vec::new();
            for index in 0..targets.len() {
                replacements.push(if index == 0 {
                    Some(replacement.clone())
                } else {
                    g.clone_tree(&replacement, &parent, &Default::default())?
                });
            }
            let mut placed = Vec::new();
            for (index, target) in targets.iter().enumerate() {
                let target_parent = g.node(target).and_then(truthy_parent).cloned();
                let Some(id) = replacements[index].clone() else {
                    continue;
                };
                if !g.replace_instance_layer(target, &id)? {
                    if index > 0 {
                        g.delete_node(&id)?;
                    }
                    continue;
                }
                if let Some(target_parent) = target_parent {
                    e.run_layout_for_node(g, &target_parent)?;
                }
                placed.push(id);
            }
            Ok(placed)
        })?;
        if !placed.is_empty() {
            self.set_selected_ids(placed.clone());
        }
        self.request_render();
        Ok(placed)
    }

    /// `restoreReplacedInstanceLayer(nodeId)` (replace.ts:81).
    pub fn restore_replaced_instance_layer(&mut self, g: &mut Graph, id: &JsString) -> R<bool> {
        if g.node(id).is_none() || !g.is_replaced_layer(id) {
            return Ok(false);
        }
        assert_node_editable(g, id)?;
        let parent = g.node(id).and_then(truthy_parent).cloned();
        let restored = self.record_edit(g, "Restore layer", false, false, |e, g| {
            let done = g.restore_replaced_layer(id)?;
            if done && let Some(parent) = &parent {
                e.run_layout_for_node(g, parent)?;
            }
            Ok(done)
        })?;
        if restored && let Some(parent) = parent {
            self.set_selected_ids(vec![parent]);
        }
        self.request_render();
        Ok(restored)
    }

    /// `swapInstance(instanceId, componentId)` (replace.ts:99).
    pub fn swap_instance(
        &mut self,
        g: &mut Graph,
        instance_id: &JsString,
        component_id: &JsString,
    ) -> R<bool> {
        let (Some(instance), Some(component)) = (g.node(instance_id), g.node(component_id)) else {
            return Ok(false);
        };
        if kind(instance) != "INSTANCE" || kind(component) != "COMPONENT" {
            return Ok(false);
        }
        if instance.component_id.value().cloned().flatten().as_ref() == Some(component_id) {
            return Ok(false);
        }
        if let Some(parent) = truthy_parent(instance)
            && !g.can_create_instance(component_id, parent)
        {
            return Ok(false);
        }
        assert_node_editable(g, instance_id)?;
        self.record_edit(g, "Swap instance", false, false, |e, g| {
            g.swap_instance_component(instance_id, component_id, false, true)?;
            e.reapply_component_properties(g, instance_id)?;
            e.run_layout_for_node(g, instance_id)
        })?;
        self.request_render();
        Ok(true)
    }

    /// `canConvertToFrame(componentId)`.
    pub fn can_convert_to_frame(&self, g: &Graph, id: &JsString) -> bool {
        can_convert(g, id)
    }

    /// `componentInstanceCount(componentId)`.
    pub fn component_instance_count(&self, g: &Graph, id: &JsString) -> usize {
        collect_instances(g, id).len()
    }

    /// `convertComponentToFrame(componentId)` (to-frame.ts:66).
    pub fn convert_component_to_frame(&mut self, g: &mut Graph, id: &JsString) -> R<bool> {
        if !can_convert(g, id) {
            return Ok(false);
        }
        let definitions = g
            .node(id)
            .and_then(|n| n.component_property_definitions.value().cloned())
            .unwrap_or_default();
        self.record_edit(g, "Convert to frame", false, false, |_, g| {
            for instance in collect_instances(g, id) {
                g.detach_instance(&instance)?;
            }
            for definition in &definitions {
                g.remove_component_property(id, &definition.id)?;
            }
            g.update_node(
                id,
                patch(vec![
                    NodeField::Type(Slot::Value(NodeType::Frame)),
                    NodeField::Componentpropertydefinitions(Slot::Value(Vec::new())),
                    NodeField::Componentkey(Slot::Value(None)),
                    NodeField::Ispublishable(Slot::Value(false)),
                    NodeField::Issymbolpublishable(Slot::Value(false)),
                ]),
            )?;
            Ok(())
        })?;
        self.set_selected_ids(vec![id.clone()]);
        self.request_render();
        Ok(true)
    }
}
