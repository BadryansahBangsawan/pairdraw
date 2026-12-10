//! Port of `packages/fig/src/node-change/instance/linkage/index.ts`.

use std::collections::HashSet;

use js_value::JsValue;
use scene_graph::scene::Graph;
use scene_graph::scene::instances::set_instance_override;
use scene_graph::types::{JsString, NodeField, NodePatch, NodeType, Slot};

fn link_subtree(
    graph: &mut Graph,
    comp_parent_id: &JsString,
    inst_parent_id: &JsString,
    inst_root_id: &JsString,
) -> Result<(), String> {
    let Some(comp_child_ids) = graph
        .node(comp_parent_id)
        .and_then(|n| n.child_ids.value().cloned())
    else {
        return Ok(());
    };
    let Some(inst_child_ids) = graph
        .node(inst_parent_id)
        .and_then(|n| n.child_ids.value().cloned())
    else {
        return Ok(());
    };

    let comp_children: Vec<(JsString, Option<NodeType>, Option<JsString>, bool)> = comp_child_ids
        .into_iter()
        .filter_map(|id| {
            let n = graph.node(&id)?;
            Some((
                id,
                n.type_.value().copied(),
                n.override_key
                    .value()
                    .and_then(|o| o.as_ref())
                    .filter(|s| !s.0.is_empty())
                    .cloned(),
                n.child_ids.value().is_some_and(|c| !c.is_empty()),
            ))
        })
        .collect();

    let inst_children: Vec<(JsString, Option<NodeType>, Option<JsString>, bool)> = inst_child_ids
        .into_iter()
        .filter_map(|id| {
            let n = graph.node(&id)?;
            Some((
                id,
                n.type_.value().copied(),
                n.override_key
                    .value()
                    .and_then(|o| o.as_ref())
                    .filter(|s| !s.0.is_empty())
                    .cloned(),
                n.child_ids.value().is_some_and(|c| !c.is_empty()),
            ))
        })
        .collect();

    let mut linked_comp: HashSet<JsString> = HashSet::new();
    let mut linked_inst: HashSet<JsString> = HashSet::new();
    let mut pairs: Vec<(JsString, JsString, bool)> = Vec::new();

    // Pass 1: match by stable overrideKey before position.
    for (inst_id, inst_type, inst_key, inst_has_children) in &inst_children {
        let Some(key) = inst_key else {
            continue;
        };
        if linked_inst.contains(inst_id) {
            continue;
        }
        let found = comp_children
            .iter()
            .find(|(comp_id, comp_type, comp_key, _)| {
                !linked_comp.contains(comp_id)
                    && comp_key.as_ref() == Some(key)
                    && comp_type == inst_type
            });
        if let Some((comp_id, _, _, comp_has_children)) = found {
            linked_comp.insert(comp_id.clone());
            linked_inst.insert(inst_id.clone());
            let recurse =
                *inst_type != Some(NodeType::Instance) && *comp_has_children && *inst_has_children;
            pairs.push((comp_id.clone(), inst_id.clone(), recurse));
        }
    }

    // Pass 2: positional matching for remaining nodes.
    let remaining_comp: Vec<_> = comp_children
        .iter()
        .filter(|(id, _, _, _)| !linked_comp.contains(id))
        .collect();
    let remaining_inst: Vec<_> = inst_children
        .iter()
        .filter(|(id, _, _, _)| !linked_inst.contains(id))
        .collect();
    let compatible = remaining_comp.len() == remaining_inst.len()
        && remaining_comp
            .iter()
            .zip(remaining_inst.iter())
            .all(|(c, i)| c.1 == i.1);
    if compatible {
        for (c, i) in remaining_comp.into_iter().zip(remaining_inst) {
            let recurse = i.1 != Some(NodeType::Instance) && c.3 && i.3;
            pairs.push((c.0.clone(), i.0.clone(), recurse));
        }
    }

    for (comp_id, inst_id, recurse) in pairs {
        let inst_is_instance = graph
            .node(&inst_id)
            .is_some_and(|n| matches!(n.type_.value(), Some(NodeType::Instance)));
        if inst_is_instance {
            if let Some(mut overrides) = graph
                .node(inst_root_id)
                .and_then(|r| r.instance_overrides.value().cloned())
            {
                set_instance_override(
                    &mut overrides,
                    inst_root_id,
                    &inst_id,
                    &JsString::from("sourceComponentId"),
                    JsValue::String(comp_id.0.clone()),
                );
                graph.assign_in_place(
                    inst_root_id,
                    &NodePatch(vec![NodeField::Instanceoverrides(Slot::Value(overrides))]),
                )?;
            }
        } else {
            let has_comp_id = graph
                .node(&inst_id)
                .and_then(|n| n.component_id.value())
                .and_then(|o| o.as_ref())
                .is_some_and(|s| !s.0.is_empty());
            if !has_comp_id {
                graph.assign_in_place(
                    &inst_id,
                    &NodePatch(vec![NodeField::Componentid(Slot::Value(Some(
                        comp_id.clone(),
                    )))]),
                )?;
            }
        }
        if recurse {
            link_subtree(graph, &comp_id, &inst_id, inst_root_id)?;
        }
    }
    Ok(())
}

/// `linkImportedInstanceChildren(graph, instanceIds)` (`linkage/index.ts:87`).
pub fn link_imported_instance_children(
    graph: &mut Graph,
    instance_ids: Option<&HashSet<JsString>>,
) -> Result<(), String> {
    graph.preserve_source_metadata_during(|g| {
        let targets: Vec<(JsString, JsString)> = g
            .nodes()
            .filter_map(|node| {
                if !matches!(node.type_.value(), Some(NodeType::Instance)) {
                    return None;
                }
                let comp_id = node
                    .component_id
                    .value()
                    .and_then(|o| o.as_ref())
                    .filter(|s| !s.0.is_empty())?;
                let id = node.id.value()?;
                if let Some(filter) = instance_ids
                    && !filter.contains(id)
                {
                    return None;
                }
                g.node(comp_id)?;
                Some((comp_id.clone(), id.clone()))
            })
            .collect();
        for (comp_id, inst_id) in targets {
            link_subtree(g, &comp_id, &inst_id, &inst_id)?;
        }
        Ok(())
    })
}
