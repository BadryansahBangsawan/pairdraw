//! `drawsAsMain` (`export/components/drawn.ts`) and `shownText` (`export/components/references.ts`).

use scene_graph::scene::Graph;
use scene_graph::types::{ComponentPropertyReferenceField, Field, JsString, NodeType, SceneNode};

/// `isEqual(a[field], b[field])` of one top-level field: a missing field and `undefined` are the
/// same, NaN equals NaN where the value is a number.
fn same_field<T: PartialEq>(a: &Field<T>, b: &Field<T>) -> bool {
    a.value() == b.value()
}

fn same_number(a: &Field<f64>, b: &Field<f64>) -> bool {
    match (a.value(), b.value()) {
        (Some(x), Some(y)) => x == y || (x.is_nan() && y.is_nan()),
        (x, y) => x == y,
    }
}

/// What a layer draws, which an instance can change without a property, and how it lays out what
/// it holds (`DRAWN` and `LAYOUT`).
fn same_look(a: &SceneNode, b: &SceneNode) -> bool {
    same_field(&a.fills, &b.fills)
        && same_field(&a.strokes, &b.strokes)
        && same_field(&a.effects, &b.effects)
        && same_number(&a.opacity, &b.opacity)
        && same_number(&a.corner_radius, &b.corner_radius)
        && same_field(&a.font_family, &b.font_family)
        && same_number(&a.font_size, &b.font_size)
        && same_number(&a.font_weight, &b.font_weight)
        && same_field(&a.italic, &b.italic)
}

fn same_layout(a: &SceneNode, b: &SceneNode) -> bool {
    same_field(&a.layout_mode, &b.layout_mode)
        && same_number(&a.item_spacing, &b.item_spacing)
        && same_number(&a.padding_top, &b.padding_top)
        && same_number(&a.padding_right, &b.padding_right)
        && same_number(&a.padding_bottom, &b.padding_bottom)
        && same_number(&a.padding_left, &b.padding_left)
        && same_field(&a.primary_axis_align, &b.primary_axis_align)
        && same_field(&a.counter_axis_align, &b.counter_axis_align)
}

/// `bound(node, field)`: whether a component property drives the field.
fn bound(node: &SceneNode, field: ComponentPropertyReferenceField) -> bool {
    node.component_property_references
        .value()
        .is_some_and(|refs| refs.iter().any(|r| r.field == field))
}

fn children_match(g: &Graph, drawn: &SceneNode, main: &SceneNode) -> bool {
    let (Some(drawn_id), Some(main_id)) = (drawn.id.value(), main.id.value()) else {
        return false;
    };
    let children = g.get_children(drawn_id);
    let mains = g.get_children(main_id);
    children.len() == mains.len()
        && children.iter().zip(&mains).all(|(child, counterpart)| {
            match (g.node(child), g.node(counterpart)) {
                (Some(child), Some(counterpart)) => layer_matches(g, child, counterpart),
                _ => false,
            }
        })
}

/// `layerMatches(graph, drawn, main)`.
fn layer_matches(g: &Graph, drawn: &SceneNode, main: &SceneNode) -> bool {
    if drawn.type_.value() != main.type_.value() {
        return false;
    }
    if !bound(main, ComponentPropertyReferenceField::Visible)
        && drawn.visible.value() != main.visible.value()
    {
        return false;
    }
    let kind = drawn.type_.value();
    if kind == Some(&NodeType::Text)
        && !bound(main, ComponentPropertyReferenceField::Text)
        && drawn.text.value() != main.text.value()
    {
        return false;
    }
    if kind == Some(&NodeType::Instance) && drawn.component_id.value() != main.component_id.value()
    {
        return false;
    }
    same_look(drawn, main) && same_layout(drawn, main) && children_match(g, drawn, main)
}

/// `drawsAsMain(graph, instance, main)`.
pub fn draws_as_main(g: &Graph, instance: &SceneNode, main: &SceneNode) -> bool {
    same_look(instance, main) && same_layout(instance, main) && children_match(g, instance, main)
}

/// `shownText(graph, instance, propertyId)`: the words an instance shows for a text property.
pub fn shown_text(
    g: &Graph,
    instance: &SceneNode,
    property_id: &JsString,
) -> Result<Option<JsString>, String> {
    let assigned = instance
        .component_property_assignments
        .value()
        .and_then(|r| r.0.iter().find(|(k, _)| k == property_id))
        .map(|(_, v)| v.clone());
    let owner = instance
        .id
        .value()
        .and_then(|id| g.instance_main_component(id))
        .and_then(|main| g.node(&main))
        .and_then(|main| g.behaviour_owner(main));
    let definition = owner
        .and_then(|o| o.component_property_definitions.value())
        .and_then(|defs| defs.iter().find(|d| d.id == *property_id));
    if let Some(assigned) = &assigned
        && definition.is_none_or(|d| d.default_value != *assigned)
    {
        return Ok(Some(assigned.clone()));
    }
    let Some(id) = instance.id.value() else {
        return Ok(assigned);
    };
    let target = g
        .find_component_property_targets(id, property_id)?
        .into_iter()
        .find(|t| {
            t.field == ComponentPropertyReferenceField::Text
                && g.node(&t.node)
                    .is_some_and(|n| n.type_.value() == Some(&NodeType::Text))
        });
    Ok(target
        .and_then(|t| g.node(&t.node).and_then(|n| n.text.value().cloned()))
        .or(assigned))
}
