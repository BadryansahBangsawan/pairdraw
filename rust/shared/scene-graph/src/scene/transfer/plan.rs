//! `transfer/plan.ts`: [`prepare_graph_transfer`].

use std::collections::HashSet;

use indexmap::IndexMap;

use super::super::fields::PatchExt;
use super::super::{Graph, GraphResult};
use super::nodes::{NodeTransferReferences, prepare_node_transfer};
use super::variables::{VariableTransferReferences, prepare_variable_transfer};
use super::{GraphTransferPlan, TransferNode, require_transfer_reference};
use crate::types::{ComponentPropertyType, Field, JsString, NodeField, NodePatch, SceneNode, Slot};

/// `GraphTransferInput` (`transfer/plan.ts:7`), with `namespace` replacing `crypto.randomUUID()`
/// (ADR-024).
pub struct GraphTransferInput<'a> {
    pub source: &'a Graph,
    pub root_ids: &'a [JsString],
    pub dependency_page_ids: &'a [JsString],
    pub target: &'a Graph,
    pub parent_id: &'a JsString,
    pub namespace: &'a str,
}

/// `withStyleId(node, props, styles)` (`transfer/plan.ts:16`).
fn with_style_id(
    node: &SceneNode,
    mut props: NodePatch,
    styles: &IndexMap<JsString, JsString>,
) -> NodePatch {
    let has_shared = matches!(node.shared_style_type, Field::Value(Some(_)));
    let src_id = match &node.source {
        Field::Value(src) => src.id.as_ref().filter(|s| !s.0.is_empty()),
        _ => None,
    };
    let Some(src_id) = (has_shared).then_some(src_id).flatten() else {
        return props;
    };
    let Some(mapped) = styles.get(src_id) else {
        return props;
    };
    if mapped == src_id {
        return props;
    }
    let existing_source = props.0.iter().find_map(|f| match f {
        NodeField::Source(Slot::Value(s)) => Some(s.clone()),
        _ => None,
    });
    let Some(mut source) = existing_source.or_else(|| node.source.value().cloned()) else {
        return props;
    };
    source.id = Some(mapped.clone());
    props.put(NodeField::Source(Slot::Value(source)));
    props
}

/// `prepareGraphTransfer(input)` (`transfer/plan.ts:28`).
pub fn prepare_graph_transfer(input: &GraphTransferInput<'_>) -> GraphResult<GraphTransferPlan> {
    let source = input.source;
    let target = input.target;
    if target.node(input.parent_id).is_none() {
        return Err(format!(
            "Error: Missing transfer parent {}",
            input.parent_id.spelled()
        ));
    }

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
    for collection in target.vars.collections().values() {
        for mode in &collection.modes {
            reserved.insert(mode.mode_id.clone());
        }
    }

    let mut sequence: u64 = 0;
    let mut allocate = || -> JsString {
        loop {
            let id = JsString::from(format!("{}:{sequence}", input.namespace).as_str());
            sequence += 1;
            if reserved.insert(id.clone()) {
                return id;
            }
        }
    };

    let mut ordered: Vec<&SceneNode> = Vec::new();
    let mut seen: HashSet<JsString> = HashSet::new();
    fn visit<'a>(
        source: &'a Graph,
        id: &JsString,
        seen: &mut HashSet<JsString>,
        ordered: &mut Vec<&'a SceneNode>,
    ) -> GraphResult<()> {
        if seen.contains(id) {
            return Err(format!("Error: Repeated transfer node {}", id.spelled()));
        }
        let Some(node) = source.node(id) else {
            return Err(format!("Error: Missing transfer source {}", id.spelled()));
        };
        seen.insert(id.clone());
        ordered.push(node);
        if let Field::Value(children) = &node.child_ids {
            for child in children {
                visit(source, child, seen, ordered)?;
            }
        }
        Ok(())
    }

    for id in input
        .dependency_page_ids
        .iter()
        .chain(input.root_ids.iter())
    {
        visit(source, id, &mut seen, &mut ordered)?;
    }

    let mut nodes: IndexMap<JsString, JsString> = IndexMap::new();
    for node in &ordered {
        let id = node.id.value().cloned().unwrap_or_default();
        nodes.insert(id, allocate());
    }
    let mut variables: IndexMap<JsString, JsString> = IndexMap::new();
    for id in source.vars.variables().keys() {
        variables.insert(id.clone(), allocate());
    }
    let mut collections: IndexMap<JsString, JsString> = IndexMap::new();
    for id in source.vars.collections().keys() {
        collections.insert(id.clone(), allocate());
    }
    let mut modes: IndexMap<JsString, JsString> = IndexMap::new();
    for collection in source.vars.collections().values() {
        for mode in &collection.modes {
            if !modes.contains_key(&mode.mode_id) {
                modes.insert(mode.mode_id.clone(), allocate());
            }
        }
    }
    let mut properties: IndexMap<JsString, JsString> = IndexMap::new();
    let mut property_types: IndexMap<JsString, ComponentPropertyType> = IndexMap::new();
    for node in &ordered {
        if let Field::Value(defs) = &node.component_property_definitions {
            for def in defs {
                if let Some(prev) = property_types.get(&def.id)
                    && *prev != def.type_
                {
                    return Err(format!(
                        "Error: Conflicting property type {}",
                        def.id.spelled()
                    ));
                }
                property_types.insert(def.id.clone(), def.type_);
                if !properties.contains_key(&def.id) {
                    properties.insert(def.id.clone(), allocate());
                }
            }
        }
    }

    let mut target_style_ids: HashSet<JsString> = HashSet::new();
    for node in target.nodes() {
        if matches!(node.shared_style_type, Field::Value(Some(_)))
            && let Field::Value(src) = &node.source
            && let Some(id) = &src.id
            && !id.0.is_empty()
        {
            target_style_ids.insert(id.clone());
        }
    }
    let mut styles: IndexMap<JsString, JsString> = IndexMap::new();
    for node in &ordered {
        if !matches!(node.shared_style_type, Field::Value(Some(_))) {
            continue;
        }
        let Some(id) = (match &node.source {
            Field::Value(src) => src.id.as_ref().filter(|s| !s.0.is_empty()),
            _ => None,
        }) else {
            continue;
        };
        let mapped = if target_style_ids.contains(id) {
            allocate()
        } else {
            id.clone()
        };
        styles.insert(id.clone(), mapped);
    }

    let var_refs = VariableTransferReferences {
        variables,
        collections,
        modes,
    };
    let src_vars: Vec<_> = source.vars.variables().values().cloned().collect();
    let src_cols: Vec<_> = source.vars.collections().values().cloned().collect();
    let (plan_variables, plan_collections) =
        prepare_variable_transfer(&src_vars, &src_cols, &var_refs)?;

    let references = NodeTransferReferences {
        variables: var_refs,
        nodes,
        styles,
        properties,
        property_types,
    };

    let mapped_node = |id: &JsString| -> GraphResult<JsString> {
        references
            .nodes
            .get(id)
            .cloned()
            .ok_or_else(|| format!("Error: Missing transfer node mapping {}", id.spelled()))
    };

    let roots: HashSet<&JsString> = input.root_ids.iter().collect();
    let dependencies: HashSet<&JsString> = input.dependency_page_ids.iter().collect();

    let mut plan_root_ids = Vec::with_capacity(input.root_ids.len());
    for id in input.root_ids {
        plan_root_ids.push(mapped_node(id)?);
    }
    let mut plan_dep_ids = Vec::with_capacity(input.dependency_page_ids.len());
    for id in input.dependency_page_ids {
        plan_dep_ids.push(mapped_node(id)?);
    }

    let mut plan_nodes = Vec::with_capacity(ordered.len());
    for node in &ordered {
        let id = node.id.value().cloned().unwrap_or_default();
        let dest_parent = if roots.contains(&id) {
            input.parent_id.clone()
        } else if dependencies.contains(&id) {
            target.root_id().clone()
        } else {
            let parent = match &node.parent_id {
                Field::Value(Some(p)) => p.clone(),
                _ => JsString::default(),
            };
            mapped_node(&parent)?
        };
        let props = with_style_id(
            node,
            prepare_node_transfer(node, &references)?,
            &references.styles,
        );
        let type_ = JsString::from(node.type_.value().map_or("", |t| t.as_str()));
        plan_nodes.push(TransferNode {
            id: mapped_node(&id)?,
            type_,
            parent_id: dest_parent,
            props,
        });
    }

    let mut active_modes = IndexMap::new();
    for (col, mode) in source.vars.active_mode() {
        let mapped_col =
            require_transfer_reference(&references.variables.collections, col, "collection")?;
        let mapped_mode = require_transfer_reference(&references.variables.modes, mode, "mode")?;
        active_modes.insert(mapped_col, mapped_mode);
    }

    let images = source.images.clone();

    Ok(GraphTransferPlan {
        node_ids: references.nodes,
        root_ids: plan_root_ids,
        dependency_page_ids: plan_dep_ids,
        nodes: plan_nodes,
        variables: plan_variables,
        collections: plan_collections,
        active_modes,
        images,
    })
}
