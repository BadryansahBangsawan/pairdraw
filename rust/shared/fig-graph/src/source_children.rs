//! Port of `reconcileOccurrenceStructure` of `instance-overrides/source-children.ts`.

use std::collections::HashMap;

use indexmap::IndexMap;
use scene_graph::scene::Graph;
use scene_graph::types::JsString;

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
