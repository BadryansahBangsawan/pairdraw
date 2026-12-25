//! `transfer/validation.ts`, `transfer/apply.ts`, `transfer/remove.ts`, and `transfer/history.ts`.

use std::collections::HashSet;

use indexmap::IndexMap;

use super::super::defaults::create_default_node;
use super::super::fields::PatchExt;
use super::super::images::Images;
use super::super::variables::model::{Operand, VarValue};
use super::super::{Graph, GraphResult};
use super::nodes::{
    NodeTransferReferences, clone_node_props_for_transfer, prepare_node_transfer,
    semantic_transfer_references,
};
use super::variables::{prepare_variable_transfer, variable_identity_references};
use super::{GraphTransferPlan, TransferNode};
use crate::types::{ComponentPropertyType, Field, JsString, NodeField, SceneNode, Slot};

/// `validateTransferReferences(target, plan)` (`transfer/validation.ts:9`).
pub fn validate_transfer_references(target: &Graph, plan: &GraphTransferPlan) -> GraphResult<()> {
    let mut nodes: IndexMap<JsString, SceneNode> = IndexMap::new();
    for entry in &plan.nodes {
        let kind = String::from_utf16_lossy(&entry.type_.0);
        let built = create_default_node(entry.id.clone(), &kind, &entry.props)?;
        nodes.insert(entry.id.clone(), built);
    }

    let mut identities: IndexMap<JsString, JsString> = IndexMap::new();
    for id in nodes.keys() {
        identities.insert(id.clone(), id.clone());
    }

    let mut properties: IndexMap<JsString, JsString> = IndexMap::new();
    let mut property_types: IndexMap<JsString, ComponentPropertyType> = IndexMap::new();
    for node in nodes.values() {
        if let Field::Value(defs) = &node.component_property_definitions {
            for def in defs {
                if let Some(prev) = property_types.get(&def.id)
                    && *prev != def.type_
                {
                    return Err(format!(
                        "Error: Conflicting transfer property {}",
                        def.id.spelled()
                    ));
                }
                properties.insert(def.id.clone(), def.id.clone());
                property_types.insert(def.id.clone(), def.type_);
            }
        }
    }

    let collections: IndexMap<&JsString, _> = plan.collections.iter().map(|c| (&c.id, c)).collect();
    let mut styles: IndexMap<JsString, JsString> = IndexMap::new();
    for node in nodes.values() {
        if matches!(node.shared_style_type, Field::Value(Some(_)))
            && let Field::Value(src) = &node.source
            && let Some(id) = &src.id
            && !id.0.is_empty()
        {
            styles.insert(id.clone(), id.clone());
        }
    }

    let references = NodeTransferReferences {
        variables: variable_identity_references(&plan.variables, &plan.collections),
        nodes: identities,
        styles,
        properties,
        property_types,
    };

    for node in nodes.values() {
        prepare_node_transfer(node, &references)?;
        if let Field::Value(vm) = &node.variable_modes {
            let node_id = node.id.value().cloned().unwrap_or_default();
            for (collection, mode) in &vm.0 {
                let valid = collections
                    .get(collection)
                    .is_some_and(|c| c.modes.iter().any(|m| &m.mode_id == mode));
                if !valid {
                    return Err(format!(
                        "Error: Invalid node variable mode {}",
                        node_id.spelled()
                    ));
                }
            }
        }
    }

    let mut roots: HashSet<&JsString> = HashSet::new();
    for id in plan.root_ids.iter().chain(plan.dependency_page_ids.iter()) {
        roots.insert(id);
    }
    if roots.len() != plan.root_ids.len() + plan.dependency_page_ids.len() {
        return Err("Error: Repeated transfer root".into());
    }

    for entry in &plan.nodes {
        if roots.contains(&entry.id) == nodes.contains_key(&entry.parent_id) {
            return Err(format!(
                "Error: Invalid transfer root topology {}",
                entry.id.spelled()
            ));
        }
        if plan.dependency_page_ids.contains(&entry.id) {
            let is_canvas = String::from_utf16_lossy(&entry.type_.0) == "CANVAS";
            let is_internal = entry
                .props
                .0
                .iter()
                .any(|f| matches!(f, NodeField::Internalonly(Slot::Value(true))));
            if !is_canvas || !is_internal || &entry.parent_id != target.root_id() {
                return Err(format!(
                    "Error: Invalid transfer dependency page {}",
                    entry.id.spelled()
                ));
            }
        }
    }
    Ok(())
}

fn validate(target: &Graph, plan: &GraphTransferPlan) -> GraphResult<()> {
    validate_transfer_references(target, plan)?;

    let mut reserved: HashSet<JsString> = HashSet::new();
    for id in target.nodes.keys() {
        reserved.insert(id.clone());
    }
    for id in target.vars.variables().keys() {
        reserved.insert(id.clone());
    }
    for id in target.vars.collections().keys() {
        reserved.insert(id.clone());
    }
    let mut claim = |id: &JsString| -> GraphResult<()> {
        if !reserved.insert(id.clone()) {
            return Err(format!(
                "Error: Transfer identity collision {}",
                id.spelled()
            ));
        }
        Ok(())
    };

    prepare_variable_transfer(
        &plan.variables,
        &plan.collections,
        &variable_identity_references(&plan.variables, &plan.collections),
    )?;

    for (id, mode) in &plan.active_modes {
        let valid = plan
            .collections
            .iter()
            .find(|c| &c.id == id)
            .is_some_and(|c| c.modes.iter().any(|m| &m.mode_id == mode));
        if !valid {
            return Err(format!(
                "Error: Invalid transferred active mode {}:{}",
                id.spelled(),
                mode.spelled()
            ));
        }
    }

    for collection in &plan.collections {
        claim(&collection.id)?;
    }
    for variable in &plan.variables {
        claim(&variable.id)?;
    }

    let mut parents: HashSet<JsString> = target.nodes.keys().cloned().collect();
    for node in &plan.nodes {
        claim(&node.id)?;
        let overrides_hierarchy = node.props.0.iter().any(|f| {
            matches!(
                f,
                NodeField::Id(_) | NodeField::Parentid(_) | NodeField::Childids(_)
            )
        });
        if overrides_hierarchy {
            return Err("Error: Transfer props cannot override hierarchy identity".into());
        }
        if !parents.contains(&node.parent_id) {
            return Err(format!(
                "Error: Missing transfer parent {}",
                node.parent_id.spelled()
            ));
        }
        parents.insert(node.id.clone());
    }

    for id in plan.root_ids.iter().chain(plan.dependency_page_ids.iter()) {
        if !plan.nodes.iter().any(|n| &n.id == id) {
            return Err(format!("Error: Missing transfer root {}", id.spelled()));
        }
    }

    for node in &plan.nodes {
        let comp_id = node.props.0.iter().find_map(|f| match f {
            NodeField::Componentid(Slot::Value(Some(cid))) if !cid.0.is_empty() => Some(cid),
            _ => None,
        });
        if let Some(cid) = comp_id
            && !parents.contains(cid)
        {
            return Err(format!(
                "Error: Missing transfer component {}",
                cid.spelled()
            ));
        }
    }

    for (hash, bytes) in &plan.images {
        if let Some(existing) = target.images.get(hash)
            && existing != bytes
        {
            return Err(format!(
                "Error: Transfer image collision {}",
                hash.spelled()
            ));
        }
    }
    Ok(())
}

/// `applyGraphTransfer(target, input)` (`transfer/apply.ts:59`).
pub fn apply_graph_transfer(target: &mut Graph, input: &GraphTransferPlan) -> GraphResult<()> {
    let plan = input.clone();
    validate(target, &plan)?;
    let image_ids: Vec<JsString> = plan
        .images
        .keys()
        .filter(|hash| !target.images.contains_key(hash))
        .cloned()
        .collect();
    target.with_buffered_events(|target| {
        let applied: GraphResult<()> = (|| {
            for collection in &plan.collections {
                target.add_collection(collection.clone())?;
            }
            for variable in &plan.variables {
                target.add_variable(variable.clone())?;
            }
            for (id, mode) in &plan.active_modes {
                target.vars.active_mode.insert(id.clone(), mode.clone());
            }
            for (hash, bytes) in &plan.images {
                if !target.images.contains_key(hash) {
                    target.set_image(hash.clone(), bytes.clone());
                }
            }
            for node in &plan.nodes {
                let mut props = node.props.clone();
                props.put(NodeField::Childids(Slot::Value(Vec::new())));
                let kind = String::from_utf16_lossy(&node.type_.0);
                target.create_node_with_id(&node.id, &kind, Some(&node.parent_id), &props)?;
            }
            Ok(())
        })();
        if let Err(error) = applied {
            for node in plan.nodes.iter().rev() {
                if target.node(&node.id).is_some() {
                    let _ = target.delete_node(&node.id);
                }
            }
            let _ = target.will_change_variables();
            for variable in &plan.variables {
                target.vars.variables.shift_remove(&variable.id);
                target.var_identities.remove(&variable.id);
            }
            for collection in &plan.collections {
                target.vars.collections.shift_remove(&collection.id);
                target.vars.active_mode.shift_remove(&collection.id);
            }
            for hash in &image_ids {
                target.delete_image(hash);
            }
            return Err(error);
        }
        Ok(())
    })
}

fn value_references_owned(
    value: &VarValue,
    nodes: &HashSet<&JsString>,
    variables: &HashSet<&JsString>,
    collections: &HashSet<&JsString>,
) -> bool {
    let owned =
        |id: &JsString| nodes.contains(id) || variables.contains(id) || collections.contains(id);
    match value {
        VarValue::Str(s) => owned(s),
        VarValue::Alias(id) => owned(id),
        VarValue::Formula { node, .. } => {
            super::super::variables::formula::tree::formula_references(node)
                .unwrap_or_default()
                .iter()
                .any(owned)
        }
        VarValue::Compose { color, opacity } => {
            matches!(color, Operand::Alias(id) if owned(id))
                || matches!(opacity, Operand::Alias(id) if owned(id))
        }
        VarValue::Unsupported {
            references, modes, ..
        } => references.iter().flatten().any(owned) || modes.iter().any(owned),
        _ => false,
    }
}

/// `removeGraphTransfer(graph, plan)` (`transfer/remove.ts:6`).
pub fn remove_graph_transfer(graph: &mut Graph, plan: &GraphTransferPlan) -> GraphResult<()> {
    let nodes: HashSet<&JsString> = plan.nodes.iter().map(|n| &n.id).collect();
    let variables: HashSet<&JsString> = plan.variables.iter().map(|v| &v.id).collect();
    let collections: HashSet<&JsString> = plan.collections.iter().map(|c| &c.id).collect();

    let owned =
        |id: &JsString| nodes.contains(id) || variables.contains(id) || collections.contains(id);

    for node in graph.nodes() {
        let id = node.id.value().cloned().unwrap_or_default();
        if nodes.contains(&id) {
            if let Field::Value(children) = &node.child_ids
                && children.iter().any(|c| !nodes.contains(c))
            {
                return Err("Error: Transferred node has non-owned children".into());
            }
            continue;
        }
        if semantic_transfer_references(node).iter().any(owned) {
            return Err(format!(
                "Error: Transferred content is referenced by {}",
                id.spelled()
            ));
        }
    }

    for variable in graph.vars.variables().values() {
        if !variables.contains(&variable.id) {
            let has_ext = variable
                .values_by_mode
                .0
                .iter()
                .any(|(_, val)| value_references_owned(val, &nodes, &variables, &collections));
            if has_ext {
                return Err("Error: Transferred variable has external aliases".into());
            }
        }
    }

    let node_ids: Vec<JsString> = plan.nodes.iter().rev().map(|n| n.id.clone()).collect();
    let var_ids: Vec<JsString> = plan.variables.iter().map(|v| v.id.clone()).collect();
    let col_ids: Vec<JsString> = plan.collections.iter().map(|c| c.id.clone()).collect();
    graph.with_buffered_events(|graph| {
        for id in &node_ids {
            graph.delete_node(id)?;
        }
        if !var_ids.is_empty() || !col_ids.is_empty() {
            graph.will_change_variables()?;
        }
        for id in &var_ids {
            graph.vars.variables.shift_remove(id);
            graph.var_identities.remove(id);
        }
        for id in &col_ids {
            graph.vars.collections.shift_remove(id);
            graph.vars.active_mode.shift_remove(id);
        }
        Ok(())
    })
}

/// `captureTransferredState(graph, original)` (`transfer/history.ts:6`).
pub fn capture_transferred_state(
    graph: &Graph,
    original: &GraphTransferPlan,
) -> GraphResult<GraphTransferPlan> {
    let mut out_nodes = Vec::with_capacity(original.nodes.len());
    for entry in &original.nodes {
        let Some(node) = graph.node(&entry.id) else {
            return Err(format!(
                "Error: Missing transferred node {}",
                entry.id.spelled()
            ));
        };
        let parent_id = match &node.parent_id {
            Field::Value(Some(p)) if !p.0.is_empty() => p.clone(),
            _ => {
                return Err(format!(
                    "Error: Missing transferred parent {}",
                    entry.id.spelled()
                ));
            }
        };
        let id = node.id.value().cloned().unwrap_or_default();
        let type_ = JsString::from(node.type_.value().map_or("", |t| t.as_str()));
        out_nodes.push(TransferNode {
            id,
            type_,
            parent_id,
            props: clone_node_props_for_transfer(node)?,
        });
    }

    let mut out_vars = Vec::with_capacity(original.variables.len());
    for variable in &original.variables {
        let Some(v) = graph.vars.variables().get(&variable.id) else {
            return Err(format!(
                "Error: Missing transferred variable {}",
                variable.id.spelled()
            ));
        };
        out_vars.push(v.clone());
    }

    let mut out_cols = Vec::with_capacity(original.collections.len());
    for collection in &original.collections {
        let Some(c) = graph.vars.collections().get(&collection.id) else {
            return Err(format!(
                "Error: Missing transferred collection {}",
                collection.id.spelled()
            ));
        };
        out_cols.push(c.clone());
    }

    let mut active_modes = IndexMap::new();
    for collection in &original.collections {
        let Some(mode) = graph.vars.active_mode().get(&collection.id) else {
            return Err(format!(
                "Error: Missing transferred active mode {}",
                collection.id.spelled()
            ));
        };
        active_modes.insert(collection.id.clone(), mode.clone());
    }

    let mut images = Images::new();
    for hash in original.images.keys() {
        let Some(bytes) = graph.images.get(hash) else {
            return Err(format!(
                "Error: Missing transferred image {}",
                hash.spelled()
            ));
        };
        images.insert(hash.clone(), bytes.clone());
    }

    Ok(GraphTransferPlan {
        node_ids: original.node_ids.clone(),
        root_ids: original.root_ids.clone(),
        dependency_page_ids: original.dependency_page_ids.clone(),
        nodes: out_nodes,
        variables: out_vars,
        collections: out_cols,
        active_modes,
        images,
    })
}
