//! `library/copied-references.ts`: remapping references inside library copies, with text links.

use std::collections::HashSet;

use indexmap::IndexMap;
use scene_graph::scene::Graph;
use scene_graph::scene::transfer::{remap_instance_override_state, remap_style_run_references};
use scene_graph::types::{
    ComponentPropertyDefinition, ComponentPropertyType, Field, JsString, NodeField, NodePatch,
    Record, SceneNode, Slot,
};

use crate::util::truthy_id;

fn swap_property_ids(node: &SceneNode) -> Vec<JsString> {
    node.component_property_definitions
        .value()
        .map(|definitions| {
            definitions
                .iter()
                .filter(|definition| definition.type_ == ComponentPropertyType::InstanceSwap)
                .map(|definition| definition.id.clone())
                .collect()
        })
        .unwrap_or_default()
}

fn remapped_references(
    node: &SceneNode,
    mapped_ids: &IndexMap<JsString, JsString>,
    swap_properties: &HashSet<JsString>,
    follow_text_links: bool,
) -> Result<NodePatch, String> {
    let mapped =
        |id: &JsString| -> JsString { mapped_ids.get(id).cloned().unwrap_or_else(|| id.clone()) };
    let mut changes: Vec<NodeField> = Vec::new();

    if let Some(component_id) = truthy_id(&node.component_id) {
        let next = mapped(component_id);
        if next != *component_id {
            changes.push(NodeField::Componentid(Slot::Value(Some(next))));
        }
    }

    if let Field::Value(overrides) = &node.instance_overrides
        && (!overrides.self_.is_empty() || !overrides.descendants.is_empty())
    {
        let next = remap_instance_override_state(
            overrides,
            |id| Ok(mapped(id)),
            |id| Ok(id.clone()),
            None::<fn(&JsString) -> Option<JsString>>,
            None::<fn(&JsString) -> Option<JsString>>,
        )?;
        changes.push(NodeField::Instanceoverrides(Slot::Value(next)));
    }

    if let Field::Value(definitions) = &node.component_property_definitions
        && definitions
            .iter()
            .any(|definition| definition.type_ == ComponentPropertyType::InstanceSwap)
    {
        let next: Vec<ComponentPropertyDefinition> = definitions
            .iter()
            .map(|definition| {
                if definition.type_ == ComponentPropertyType::InstanceSwap
                    && !definition.default_value.0.is_empty()
                {
                    ComponentPropertyDefinition {
                        default_value: mapped(&definition.default_value),
                        ..definition.clone()
                    }
                } else {
                    definition.clone()
                }
            })
            .collect();
        changes.push(NodeField::Componentpropertydefinitions(Slot::Value(next)));
    }

    if let Field::Value(assignments) = &node.component_property_assignments
        && assignments
            .0
            .iter()
            .any(|(id, _)| swap_properties.contains(id))
    {
        let mut next: Record<JsString> = Record::default();
        for (id, value) in &assignments.0 {
            let next_value = if swap_properties.contains(id) {
                mapped(value)
            } else {
                value.clone()
            };
            next.insert(id.clone(), next_value);
        }
        changes.push(NodeField::Componentpropertyassignments(Slot::Value(next)));
    }

    if follow_text_links {
        let Field::Value(runs) = &node.style_runs else {
            return Err("TypeError: Cannot read properties of undefined (reading 'map')".into());
        };
        let next = remap_style_run_references(
            runs,
            |id| Ok(id.clone()),
            |id| Ok(id.clone()),
            Some(mapped),
        )?;
        if next != *runs {
            changes.push(NodeField::Styleruns(Slot::Value(next)));
        }
    }

    Ok(NodePatch(changes))
}

/// `remapCopiedReferences(graph, mappedIds, options)` (`copied-references.ts:62`).
pub fn remap_copied_references(
    graph: &mut Graph,
    mapped_ids: &IndexMap<JsString, JsString>,
    follow_text_links: bool,
) -> Result<(), String> {
    let copies: Vec<JsString> = mapped_ids
        .values()
        .filter(|id| graph.node(id).is_some())
        .cloned()
        .collect();
    let mut swap_properties: HashSet<JsString> = HashSet::new();
    for id in &copies {
        if let Some(node) = graph.node(id) {
            swap_properties.extend(swap_property_ids(node));
        }
    }
    for id in copies {
        let Some(node) = graph.node(&id).cloned() else {
            continue;
        };
        let changes = remapped_references(&node, mapped_ids, &swap_properties, follow_text_links)?;
        if !changes.0.is_empty() {
            let Some(target_id) = crate::revision::node_id(graph, &id) else {
                continue;
            };
            if graph.node(&target_id).is_none() {
                continue;
            }
            crate::revision::assert_raw_source_editable(graph, &target_id)?;
            crate::revision::clear_raw_overlays(graph, &target_id, &changes);
            graph.update_node(&target_id, changes)?;
        }
    }
    Ok(())
}
