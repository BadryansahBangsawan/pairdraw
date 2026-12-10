//! Port of `reconcileOccurrenceStructure` of `instance-overrides/source-children.ts`.

use std::collections::HashMap;

use indexmap::IndexMap;
use js_value::JsValue;
use scene_graph::scene::Graph;
use scene_graph::types::JsString;

use crate::materialize::set_override;
use crate::occurrence::{ComponentOccurrence, Occurrence};

type Components = IndexMap<JsString, ComponentOccurrence>;

/// `reconcileOccurrenceStructure(target, graph, components)`: the target's children follow the
/// order of the live layers of its component, and children whose layer is gone are dropped.
pub fn reconcile_occurrence_structure(
    target: &mut Occurrence,
    graph: &Graph,
    components: &Components,
) -> Result<(), String> {
    let Some(main) = target.main_component_id.clone() else {
        for child in &mut target.children {
            reconcile_occurrence_structure(child, graph, components)?;
        }
        return Ok(());
    };
    let Some(component) = components.get(&main) else {
        return Err(format!(
            "Error: Missing component occurrence {}",
            main.spelled()
        ));
    };
    reconcile_layers(target, &component.occurrence, component, graph, components)
}

/// Walks the component's own layers, frames inside it included, beside the instance's.
fn reconcile_layers(
    current: &mut Occurrence,
    source: &Occurrence,
    component: &ComponentOccurrence,
    graph: &Graph,
    components: &Components,
) -> Result<(), String> {
    let live_order: HashMap<JsString, usize> = component
        .nodes
        .get(&source.index)
        .map(|layer| graph.get_children(layer))
        .unwrap_or_default()
        .into_iter()
        .enumerate()
        .map(|(index, id)| (id, index))
        .collect();
    // `new Map(source.children.map(...))`: a later child with the same source id wins.
    let mut source_children: HashMap<&JsString, &Occurrence> = HashMap::new();
    for child in &source.children {
        source_children.insert(&child.source_id, child);
    }
    let live_index = |child: &Occurrence| -> Option<usize> {
        let counterpart = source_children.get(&child.source_id)?;
        let node = component.nodes.get(&counterpart.index)?;
        live_order.get(node).copied()
    };
    let mut kept: Vec<(usize, Occurrence)> = std::mem::take(&mut current.children)
        .into_iter()
        .filter_map(|child| live_index(&child).map(|at| (at, child)))
        .collect();
    kept.sort_by_key(|(at, _)| *at);
    current.children = kept.into_iter().map(|(_, child)| child).collect();
    for child in &mut current.children {
        let counterpart = source_children.get(&child.source_id).copied();
        // Nested instances answer to their own components; slot content is the instance's own.
        match counterpart {
            Some(counterpart) if child.main_component_id.is_none() && !child.has_slot_content() => {
                reconcile_layers(child, counterpart, component, graph, components)?;
            }
            _ => reconcile_occurrence_structure(child, graph, components)?,
        }
    }
    Ok(())
}

// ---- linking and mapping source children --------------------------------------------------

/// The part of `pairSourceChildren` that runs before its first pair: the source's children by
/// source identity, refusing a repeated one.
fn source_index(source: &Occurrence) -> Result<HashMap<&JsString, &Occurrence>, String> {
    let mut by_source: HashMap<&JsString, &Occurrence> = HashMap::new();
    for child in &source.children {
        if by_source.contains_key(&child.source_id) {
            return Err(format!(
                "Error: Ambiguous source child {}",
                child.source_id.spelled()
            ));
        }
        by_source.insert(&child.source_id, child);
    }
    Ok(by_source)
}

fn counterpart<'a>(
    by_source: &HashMap<&JsString, &'a Occurrence>,
    child: &Occurrence,
) -> Result<&'a Occurrence, String> {
    by_source
        .get(&child.source_id)
        .copied()
        .ok_or_else(|| format!("Error: Missing source child {}", child.source_id.spelled()))
}

/// `mapMaterializedComponentNodes(target, component)`: a built definition's layers under the
/// occurrences of an enclosing tree.
pub fn map_materialized_component_nodes(
    target: &Occurrence,
    component: &ComponentOccurrence,
) -> Result<IndexMap<usize, JsString>, String> {
    fn visit(
        current: &Occurrence,
        source: &Occurrence,
        component: &ComponentOccurrence,
        nodes: &mut IndexMap<usize, JsString>,
    ) -> Result<(), String> {
        let Some(node) = component.nodes.get(&source.index) else {
            return Ok(());
        };
        nodes.insert(current.index, node.clone());
        let by_source = source_index(source)?;
        for child in &current.children {
            let counterpart = counterpart(&by_source, child)?;
            visit(child, counterpart, component, nodes)?;
        }
        Ok(())
    }
    let mut nodes = IndexMap::new();
    visit(target, &component.occurrence, component, &mut nodes)?;
    Ok(nodes)
}

/// `mapInstanceSourceChildren(instance, components)`: children matched within one component
/// occurrence, never across instance boundaries.
pub fn map_instance_source_children(
    instance: &Occurrence,
    components: &Components,
) -> Result<IndexMap<usize, JsString>, String> {
    fn match_children(
        target: &Occurrence,
        source: &Occurrence,
        nodes: &HashMap<usize, JsString>,
        components: &Components,
        result: &mut IndexMap<usize, JsString>,
    ) -> Result<(), String> {
        let by_source = source_index(source)?;
        for child in &target.children {
            let counterpart = counterpart(&by_source, child)?;
            let Some(node) = nodes.get(&counterpart.index) else {
                return Err(format!(
                    "Error: Unmaterialized source child {}",
                    counterpart.source_id.spelled()
                ));
            };
            result.insert(child.index, node.clone());
            if child.main_component_id.is_some() {
                expand(child, components, result)?;
            } else if child.has_slot_content() {
                for content in &child.children {
                    visit(content, components, result)?;
                }
            } else {
                match_children(child, counterpart, nodes, components, result)?;
            }
        }
        Ok(())
    }
    fn expand(
        target: &Occurrence,
        components: &Components,
        result: &mut IndexMap<usize, JsString>,
    ) -> Result<(), String> {
        let Some(main) = &target.main_component_id else {
            return Err("Error: Expected instance occurrence".to_owned());
        };
        let Some(component) = components.get(main) else {
            return Err(format!(
                "Error: Missing component occurrence {}",
                main.spelled()
            ));
        };
        match_children(
            target,
            &component.occurrence,
            &component.nodes,
            components,
            result,
        )
    }
    fn visit(
        target: &Occurrence,
        components: &Components,
        result: &mut IndexMap<usize, JsString>,
    ) -> Result<(), String> {
        if target.main_component_id.is_some() {
            return expand(target, components, result);
        }
        for child in &target.children {
            visit(child, components, result)?;
        }
        Ok(())
    }
    let mut result = IndexMap::new();
    visit(instance, components, &mut result)?;
    Ok(result)
}

/// `linkInstanceSourceChildren(root, materialized, components)`: each instance owner addresses
/// descendants in its own component expansion, so a nested instance has both its own
/// correspondence and the outer owner's.
pub fn link_instance_source_children(
    graph: &mut Graph,
    root: &Occurrence,
    materialized: &HashMap<usize, JsString>,
    components: &Components,
) -> Result<(), String> {
    type Link = (JsString, JsString, JsString);
    fn pair(
        target: &Occurrence,
        source: &Occurrence,
        owner: &JsString,
        source_nodes: &HashMap<usize, JsString>,
        materialized: &HashMap<usize, JsString>,
        links: &mut Vec<Link>,
    ) -> Result<(), String> {
        let by_source = source_index(source)?;
        for child in &target.children {
            let counterpart = counterpart(&by_source, child)?;
            let (Some(target_node), Some(source_node)) = (
                materialized.get(&child.index),
                source_nodes.get(&counterpart.index),
            ) else {
                return Err(format!(
                    "Error: Missing materialized correspondence for {}",
                    child.source_id.spelled()
                ));
            };
            links.push((owner.clone(), target_node.clone(), source_node.clone()));
            // Slot content is the instance's own; its instances are owners in their own right.
            if child.has_slot_content() {
                continue;
            }
            if child.main_component_id == counterpart.main_component_id {
                pair(child, counterpart, owner, source_nodes, materialized, links)?;
            }
        }
        Ok(())
    }
    fn walk<'a>(node: &'a Occurrence, out: &mut Vec<&'a Occurrence>) {
        out.push(node);
        for child in &node.children {
            walk(child, out);
        }
    }
    let mut links: Vec<Link> = Vec::new();
    let mut all = Vec::new();
    walk(root, &mut all);
    for current in all {
        let Some(main) = &current.main_component_id else {
            continue;
        };
        let component = components.get(main);
        let owner = materialized.get(&current.index);
        let (Some(component), Some(owner)) = (component, owner) else {
            return Err(format!("Error: Missing component {}", main.spelled()));
        };
        pair(
            current,
            &component.occurrence,
            owner,
            &component.nodes,
            materialized,
            &mut links,
        )?;
    }
    for (owner, target, source) in links {
        set_override(
            graph,
            &owner,
            &target,
            &JsString::from("sourceComponentId"),
            JsValue::String(source.0.clone()),
        )?;
        let component_of =
            |id: &JsString| graph.node(id).and_then(|n| n.component_id.value().cloned());
        let is_instance = graph
            .node(&target)
            .is_some_and(|n| n.type_.value().is_some_and(|t| t.as_str() == "INSTANCE"));
        let (target_component, source_component) = (component_of(&target), component_of(&source));
        if is_instance && target_component != source_component {
            let value = match target_component {
                Some(Some(id)) => JsValue::String(id.0),
                Some(None) => JsValue::Null,
                None => JsValue::Undefined,
            };
            set_override(
                graph,
                &owner,
                &target,
                &JsString::from("componentId"),
                value,
            )?;
        }
    }
    Ok(())
}
