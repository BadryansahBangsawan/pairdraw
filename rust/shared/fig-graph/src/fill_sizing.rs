//! Port of `packages/fig/src/node-change/export/fill-sizing.ts`.

use scene_graph::scene::Graph;
use scene_graph::types::{LayoutMode, SceneNode};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OwnSizingField {
    StackPrimarySizing,
    StackCounterSizing,
}

/// `fillsOwnSizingAxis(graph, node, field)` (`fill-sizing.ts:11`).
pub fn fills_own_sizing_axis(graph: &Graph, node: &SceneNode, field: OwnSizingField) -> bool {
    let (primary, counter) = match node.layout_mode.value() {
        Some(LayoutMode::Horizontal) => ("HORIZONTAL", "VERTICAL"),
        Some(LayoutMode::Vertical) => ("VERTICAL", "HORIZONTAL"),
        _ => return false,
    };
    let axis = match field {
        OwnSizingField::StackPrimarySizing => primary,
        OwnSizingField::StackCounterSizing => counter,
    };
    graph.layout_sizing(node, axis) == "FILL"
}
