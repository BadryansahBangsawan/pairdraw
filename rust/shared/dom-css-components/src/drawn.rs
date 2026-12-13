//! `components/drawn.ts`: whether an instance draws exactly as its main component.

use scene_graph::scene::Graph;
use scene_graph::types::SceneNode;

fn same(drawn: &SceneNode, main: &SceneNode) -> bool {
    drawn.fills == main.fills
        && drawn.strokes == main.strokes
        && drawn.effects == main.effects
        && drawn.opacity == main.opacity
        && drawn.corner_radius == main.corner_radius
        && drawn.font_family == main.font_family
        && drawn.font_size == main.font_size
        && drawn.font_weight == main.font_weight
        && drawn.italic == main.italic
        && drawn.layout_mode == main.layout_mode
        && drawn.item_spacing == main.item_spacing
        && drawn.padding_top == main.padding_top
        && drawn.padding_right == main.padding_right
        && drawn.padding_bottom == main.padding_bottom
        && drawn.padding_left == main.padding_left
        && drawn.primary_axis_align == main.primary_axis_align
        && drawn.counter_axis_align == main.counter_axis_align
}

fn bound(node: &SceneNode, field: scene_graph::types::ComponentPropertyReferenceField) -> bool {
    node.component_property_references
        .value()
        .is_some_and(|references| references.iter().any(|reference| reference.field == field))
}

fn children_match(graph: &Graph, drawn: &SceneNode, main: &SceneNode) -> bool {
    let Some(drawn_id) = drawn.id.value() else {
        return false;
    };
    let Some(main_id) = main.id.value() else {
        return false;
    };
    let children = graph.get_children(drawn_id);
    let mains = graph.get_children(main_id);
    if children.len() != mains.len() {
        return false;
    }
    children.iter().enumerate().all(|(index, child)| {
        let Some(drawn_child) = graph.node(child) else {
            return false;
        };
        let Some(main_child) = mains.get(index).and_then(|id| graph.node(id)) else {
            return false;
        };
        layer_matches(graph, drawn_child, main_child)
    })
}

fn layer_matches(graph: &Graph, drawn: &SceneNode, main: &SceneNode) -> bool {
    use scene_graph::types::{ComponentPropertyReferenceField, NodeType};
    if drawn.type_.value() != main.type_.value() {
        return false;
    }
    if !bound(main, ComponentPropertyReferenceField::Visible)
        && drawn.visible.value() != main.visible.value()
    {
        return false;
    }
    if drawn.type_.value() == Some(&NodeType::Text)
        && !bound(main, ComponentPropertyReferenceField::Text)
        && drawn.text.value() != main.text.value()
    {
        return false;
    }
    if drawn.type_.value() == Some(&NodeType::Instance) && drawn.component_id != main.component_id {
        return false;
    }
    same(drawn, main) && children_match(graph, drawn, main)
}

/// Whether an instance draws exactly as the variant it shows.
pub fn draws_as_main(graph: &Graph, instance: &SceneNode, main: &SceneNode) -> bool {
    same(instance, main) && children_match(graph, instance, main)
}
