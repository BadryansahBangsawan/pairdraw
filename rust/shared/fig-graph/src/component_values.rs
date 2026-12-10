//! Port of `packages/fig/src/document/component/values.ts`.

use std::collections::HashMap;

use indexmap::IndexMap;
use scene_graph::scene::Graph;
use scene_graph::types::{
    ComponentPropertyType, JsString, NodeField, NodePatch, NodeType, Record, Slot,
};

/// `linkComponentPropertyValues(graph, sources, materialized, definitionTypes)` (`values.ts:10`).
pub fn link_component_property_values(
    graph: &mut Graph,
    sources: &IndexMap<JsString, JsString>,
    materialized_ids: &[JsString],
    definition_types: Option<&mut IndexMap<JsString, ComponentPropertyType>>,
) -> Result<(), String> {
    let mut local_defs = IndexMap::new();
    let definitions = match definition_types {
        Some(existing) => existing,
        None => {
            for node in graph.nodes() {
                if let Some(list) = node.component_property_definitions.value() {
                    for def in list {
                        local_defs.insert(def.id.clone(), def.type_);
                    }
                }
            }
            &mut local_defs
        }
    };

    for id in materialized_ids {
        let Some(defs) = graph
            .node(id)
            .and_then(|n| n.component_property_definitions.value().cloned())
        else {
            continue;
        };
        let mut linked = None;
        for (idx, def) in defs.iter().enumerate() {
            definitions.insert(def.id.clone(), def.type_);
            if def.type_ != ComponentPropertyType::InstanceSwap {
                continue;
            }
            let Some(target) = sources.get(&def.default_value) else {
                continue;
            };
            let list = linked.get_or_insert_with(|| defs.clone());
            list[idx].default_value = target.clone();
        }
        if let Some(list) = linked {
            graph.assign_in_place(
                id,
                &NodePatch(vec![NodeField::Componentpropertydefinitions(Slot::Value(
                    list,
                ))]),
            )?;
        }
    }

    for id in materialized_ids {
        let Some(assignments) = graph
            .node(id)
            .and_then(|n| n.component_property_assignments.value().cloned())
        else {
            continue;
        };
        let mut linked = None;
        for (idx, (prop_id, val)) in assignments.0.iter().enumerate() {
            if definitions.get(prop_id) != Some(&ComponentPropertyType::InstanceSwap) {
                continue;
            }
            let Some(target) = sources.get(val) else {
                continue;
            };
            let rec = linked.get_or_insert_with(|| assignments.0.clone());
            rec[idx].1 = target.clone();
        }
        if let Some(rec) = linked {
            graph.assign_in_place(
                id,
                &NodePatch(vec![NodeField::Componentpropertyassignments(Slot::Value(
                    Record(rec),
                ))]),
            )?;
        }
    }
    Ok(())
}

/// `resolveVariantPropertyValues(graph, materialized)` (`values.ts:53`).
pub fn resolve_variant_property_values(
    graph: &mut Graph,
    materialized_ids: &[JsString],
) -> Result<(), String> {
    for id in materialized_ids {
        let Some(node) = graph.node(id) else {
            continue;
        };
        if !matches!(node.type_.value(), Some(NodeType::Component)) {
            continue;
        }
        let Some(parent_id) = node
            .parent_id
            .value()
            .and_then(|p| p.as_ref())
            .filter(|p| !p.0.is_empty())
            .cloned()
        else {
            continue;
        };
        let Some(specs) = node
            .variant_prop_specs
            .value()
            .filter(|s| !s.is_empty())
            .cloned()
        else {
            continue;
        };
        let Some(parent) = graph.node(&parent_id) else {
            continue;
        };
        if !matches!(parent.type_.value(), Some(NodeType::ComponentSet)) {
            continue;
        }
        let mut names: HashMap<JsString, JsString> = HashMap::new();
        if let Some(defs) = parent.component_property_definitions.value() {
            for def in defs {
                names.insert(def.id.clone(), def.name.clone());
            }
        }
        let mut values: IndexMap<JsString, JsString> = IndexMap::new();
        for spec in specs {
            let key = names
                .get(&spec.prop_def_id)
                .cloned()
                .unwrap_or(spec.prop_def_id);
            values.insert(key, spec.value);
        }
        let record = Record(values.into_iter().collect());
        graph.update_node(
            id,
            NodePatch(vec![NodeField::Componentpropertyvalues(Slot::Value(
                record,
            ))]),
        )?;
    }
    Ok(())
}
