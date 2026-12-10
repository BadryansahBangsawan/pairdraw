//! Export index builders from `packages/fig/src/node-change/export/node.ts`.

use indexmap::IndexMap;
use scene_graph::scene::Graph;
use scene_graph::types::{ComponentPropertyDefinition, JsString};

/// `buildComponentPropIndex(graph)` (`node.ts:576`).
pub fn build_component_prop_index(
    graph: &Graph,
) -> IndexMap<JsString, ComponentPropertyDefinition> {
    let mut definitions = IndexMap::new();
    for candidate in graph.nodes() {
        if let Some(list) = candidate.component_property_definitions.value() {
            for definition in list {
                if !definitions.contains_key(&definition.id) {
                    definitions.insert(definition.id.clone(), definition.clone());
                }
            }
        }
    }
    definitions
}
