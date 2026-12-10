//! `transfer/copied.ts`: [`remap_copied_references`].

use std::collections::HashSet;

use indexmap::IndexMap;

use super::super::{Graph, GraphResult};
use super::nodes::remap_instance_override_state;
use crate::types::{
    ComponentPropertyDefinition, ComponentPropertyType, Field, JsString, NodeField, NodePatch,
    Record, SceneNode, Slot,
};

fn swap_property_ids(defs: &[ComponentPropertyDefinition]) -> Vec<JsString> {
    defs.iter()
        .filter(|d| d.type_ == ComponentPropertyType::InstanceSwap)
        .map(|d| d.id.clone())
        .collect()
}

fn remapped_references(
    node: &SceneNode,
    mapped_ids: &IndexMap<JsString, JsString>,
    swap_properties: &HashSet<JsString>,
) -> GraphResult<NodePatch> {
    let mapped =
        |id: &JsString| -> JsString { mapped_ids.get(id).cloned().unwrap_or_else(|| id.clone()) };
    let mut changes = NodePatch::default();

    if let Field::Value(Some(cid)) = &node.component_id
        && !cid.0.is_empty()
    {
        let next = mapped(cid);
        if next != *cid {
            changes
                .0
                .push(NodeField::Componentid(Slot::Value(Some(next))));
        }
    }

    if let Field::Value(overrides) = &node.instance_overrides {
        let next = remap_instance_override_state(
            overrides,
            |id| Ok(mapped(id)),
            |id| Ok(id.clone()),
            None::<fn(&JsString) -> Option<JsString>>,
            None::<fn(&JsString) -> Option<JsString>>,
        )?;
        if next != *overrides {
            changes
                .0
                .push(NodeField::Instanceoverrides(Slot::Value(next)));
        }
    }

    if let Field::Value(defs) = &node.component_property_definitions {
        let next: Vec<ComponentPropertyDefinition> = defs
            .iter()
            .map(|def| {
                if def.type_ == ComponentPropertyType::InstanceSwap
                    && !def.default_value.0.is_empty()
                {
                    ComponentPropertyDefinition {
                        default_value: mapped(&def.default_value),
                        ..def.clone()
                    }
                } else {
                    def.clone()
                }
            })
            .collect();
        if next != *defs {
            changes
                .0
                .push(NodeField::Componentpropertydefinitions(Slot::Value(next)));
        }
    }

    if let Field::Value(assignments) = &node.component_property_assignments {
        let mut next: Record<JsString> = Record::default();
        for (id, value) in &assignments.0 {
            let next_val = if swap_properties.contains(id) {
                mapped(value)
            } else {
                value.clone()
            };
            next.insert(id.clone(), next_val);
        }
        if next != *assignments {
            changes
                .0
                .push(NodeField::Componentpropertyassignments(Slot::Value(next)));
        }
    }

    if let Field::Value(Some(ep)) = &node.connector_start
        && let Some(nid) = &ep.node_id
        && !nid.0.is_empty()
    {
        let next_nid = mapped(nid);
        if next_nid != *nid {
            let mut next_ep = ep.clone();
            next_ep.node_id = Some(next_nid);
            changes
                .0
                .push(NodeField::Connectorstart(Slot::Value(Some(next_ep))));
        }
    }
    if let Field::Value(Some(ep)) = &node.connector_end
        && let Some(nid) = &ep.node_id
        && !nid.0.is_empty()
    {
        let next_nid = mapped(nid);
        if next_nid != *nid {
            let mut next_ep = ep.clone();
            next_ep.node_id = Some(next_nid);
            changes
                .0
                .push(NodeField::Connectorend(Slot::Value(Some(next_ep))));
        }
    }

    Ok(changes)
}

/// `remapCopiedReferences(graph, mappedIds)` (`transfer/copied.ts:56`).
pub fn remap_copied_references(
    graph: &mut Graph,
    mapped_ids: &IndexMap<JsString, JsString>,
) -> GraphResult<()> {
    let copy_ids: Vec<JsString> = mapped_ids
        .values()
        .filter(|id| graph.node(id).is_some())
        .cloned()
        .collect();
    let mut copied_swaps: Vec<JsString> = Vec::new();
    for id in &copy_ids {
        if let Some(node) = graph.node(id)
            && let Field::Value(defs) = &node.component_property_definitions
        {
            copied_swaps.extend(swap_property_ids(defs));
        }
    }
    for id in &copy_ids {
        let Some(node) = graph.node(id).cloned() else {
            continue;
        };
        let mut swap_properties: HashSet<JsString> = copied_swaps.iter().cloned().collect();
        let comp_defs = graph.component_property_definitions(&node);
        swap_properties.extend(swap_property_ids(&comp_defs));
        let changes = remapped_references(&node, mapped_ids, &swap_properties)?;
        if !changes.0.is_empty() {
            graph.update_node(id, changes)?;
        }
    }
    Ok(())
}
