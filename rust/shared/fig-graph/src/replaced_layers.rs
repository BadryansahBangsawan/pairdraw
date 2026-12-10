//! Port of `syncInstancesOfReplacingComponents` from `packages/fig/src/document/replaced-layers.ts`.

use std::collections::HashMap;

use scene_graph::scene::Graph;
use scene_graph::types::{JsString, NodeType};

#[derive(Clone, Copy)]
struct Rank {
    depth: usize,
    replaces: bool,
}

fn rank_component(
    graph: &Graph,
    component_id: &JsString,
    ranks: &mut HashMap<JsString, Option<Rank>>,
) -> Rank {
    if let Some(entry) = ranks.get(component_id) {
        return entry.unwrap_or(Rank {
            depth: 0,
            replaces: false,
        });
    }
    ranks.insert(component_id.clone(), None);
    let mut depth = 0usize;
    let mut replaces = false;
    let mut stack = graph.get_children(component_id);
    stack.reverse();
    while let Some(child_id) = stack.pop() {
        if graph.is_replaced_layer(&child_id) {
            replaces = true;
        }
        if let Some(child) = graph.node(&child_id)
            && matches!(child.type_.value(), Some(NodeType::Instance))
            && let Some(nested_comp) = child
                .component_id
                .value()
                .and_then(|o| o.as_ref())
                .filter(|s| !s.0.is_empty())
        {
            let nested = rank_component(graph, nested_comp, ranks);
            depth = depth.max(nested.depth + 1);
            replaces = replaces || nested.replaces;
        }
        let mut grand = graph.get_children(&child_id);
        grand.reverse();
        stack.extend(grand);
    }
    let result = Rank { depth, replaces };
    ranks.insert(component_id.clone(), Some(result));
    result
}

/// `syncInstancesOfReplacingComponents(graph, nodes)` (`replaced-layers.ts:137`).
pub fn sync_instances_of_replacing_components(
    graph: &mut Graph,
    node_ids: &[JsString],
) -> Result<bool, String> {
    let mut ranks: HashMap<JsString, Option<Rank>> = HashMap::new();
    let mut instances: Vec<(JsString, usize)> = Vec::new();
    for id in node_ids {
        let Some(node) = graph.node(id) else {
            continue;
        };
        if !matches!(node.type_.value(), Some(NodeType::Instance)) {
            continue;
        }
        let Some(comp_id) = node.component_id.value().and_then(|o| o.as_ref()).cloned() else {
            continue;
        };
        if graph.owning_instance(id).is_some() {
            continue;
        }
        let r = rank_component(graph, &comp_id, &mut ranks);
        if r.replaces {
            let depth = if comp_id.0.is_empty() { 0 } else { r.depth };
            instances.push((id.clone(), depth));
        }
    }
    instances.sort_by_key(|(_, depth)| *depth);
    let any = !instances.is_empty();
    for (inst_id, _) in instances {
        graph.sync_instance(&inst_id)?;
    }
    Ok(any)
}
