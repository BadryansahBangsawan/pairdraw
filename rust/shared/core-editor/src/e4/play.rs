//! `play/islands.ts`: the layers a previewing canvas runs as live islands. (`play/states.ts`
//! builds a private page-context graph through `io/subgraph`, which is not ported.)

use scene_graph::scene::Graph;
use scene_graph::types::{JsString, SceneNode};

use crate::{child_ids, kind, node_id};

fn contains_control(g: &Graph, node: &SceneNode) -> bool {
    if g.has_behaviour(node) {
        return true;
    }
    child_ids(node)
        .iter()
        .filter_map(|c| g.node(c))
        .any(|child| contains_control(g, child))
}

/// `playIslandRoots(graph, pageId)`.
pub fn play_island_roots(g: &Graph, page: &JsString) -> Vec<JsString> {
    let Some(page) = g.node(page) else {
        return Vec::new();
    };
    child_ids(page)
        .iter()
        .filter_map(|c| g.node(c))
        .filter(|n| {
            n.visible.value().copied() == Some(true)
                && !matches!(kind(n), "COMPONENT" | "COMPONENT_SET")
        })
        .filter(|n| contains_control(g, n))
        .map(node_id)
        .collect()
}
