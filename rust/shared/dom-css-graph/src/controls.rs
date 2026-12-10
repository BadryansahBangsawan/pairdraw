//! `behaviourControls` (`behaviours/controls.ts`): the controls below a root layer, as the plain
//! value the driver returns (`definition` objects are projected to `{ id, name, type,
//! defaultValue, variantOptions }` on both sides).

use js_value::{JsObject, JsValue};
use scene_graph::scene::Graph;
use scene_graph::scene::behaviours::read_behaviour;
use scene_graph::scene::slots::slot_property_id;
use scene_graph::types::{
    ComponentPropertyDefinition, ComponentPropertyType, JsString, NodeType, SceneNode,
};

use crate::behaviour::{member, object, string, string_member};
use crate::read::R;

type Control = (JsString, JsValue);

fn units(text: &str) -> Vec<u16> {
    js_value::units(text)
}

/// The driver's view of a `ComponentPropertyDefinition`.
fn definition_view(definition: &ComponentPropertyDefinition) -> JsValue {
    object(vec![
        ("id", JsValue::String(definition.id.0.clone())),
        ("name", JsValue::String(definition.name.0.clone())),
        ("type", JsValue::string(definition.type_.as_str())),
        (
            "defaultValue",
            JsValue::String(definition.default_value.0.clone()),
        ),
        (
            "variantOptions",
            definition
                .variant_options
                .value()
                .map_or(JsValue::Undefined, |options| {
                    JsValue::Array(
                        options
                            .iter()
                            .map(|o| JsValue::String(o.0.clone()))
                            .collect(),
                    )
                }),
        ),
    ])
}

fn optional_string(value: Option<&Vec<u16>>) -> JsValue {
    value.map_or(JsValue::Undefined, |text| JsValue::String(text.clone()))
}

/// `component.componentPropertyValues[name]`.
fn property_value<'n>(node: Option<&'n SceneNode>, name: &[u16]) -> Option<&'n Vec<u16>> {
    node?
        .component_property_values
        .value()?
        .0
        .iter()
        .find(|(key, _)| key.0 == name)
        .map(|(_, value)| &value.0)
}

/// `designedBoolean(graph, instance, definition, on)`.
fn designed_boolean(
    instance: &SceneNode,
    component: &SceneNode,
    definition: &ComponentPropertyDefinition,
    on: Option<&Vec<u16>>,
) -> bool {
    if definition.type_ == ComponentPropertyType::Boolean {
        let assigned = instance
            .component_property_assignments
            .value()
            .and_then(|record| record.0.iter().find(|(key, _)| *key == definition.id))
            .map(|(_, value)| &value.0)
            .unwrap_or(&definition.default_value.0);
        return *assigned == units("true");
    }
    property_value(Some(component), &definition.name.0) == on
}

/// `statesModel(graph, instance, owner, behaviour)`.
fn states_model(
    g: &Graph,
    component: &SceneNode,
    owner: &SceneNode,
    behaviour: &JsValue,
) -> JsValue {
    let Some(states) = member(behaviour, "states") else {
        return JsValue::Null;
    };
    let property_id = string_member(states, "propertyId");
    let definition = g.behaviour_properties(owner).into_iter().find(|item| {
        Some(&item.id.0) == property_id && item.type_ == ComponentPropertyType::Variant
    });
    let Some(definition) = definition else {
        return JsValue::Null;
    };
    let authored = property_value(Some(component), &definition.name.0);
    let disabled = string_member(states, "disabled");
    let rest = string_member(states, "rest").or(authored);
    object(vec![
        ("name", JsValue::String(definition.name.0.clone())),
        ("values", states.clone()),
        ("rest", optional_string(rest)),
        (
            "designedDisabled",
            JsValue::Bool(disabled.is_some_and(|d| !d.is_empty()) && authored == disabled),
        ),
    ])
}

/// `partFrames(graph, instance)`: the slot frames below the instance, through frames but not
/// into nested instances.
fn part_frames<'g>(g: &'g Graph, parent: &JsString, frames: &mut Vec<&'g SceneNode>) {
    for id in g.get_children(parent) {
        let Some(child) = g.node(&id) else { continue };
        if slot_property_id(child).is_some_and(|slot| !slot.0.is_empty()) {
            frames.push(child);
        }
        if child.type_.value() != Some(&NodeType::Instance) {
            part_frames(g, &id, frames);
        }
    }
}

fn id_of(node: &SceneNode) -> JsString {
    node.id.value().cloned().unwrap_or_default()
}

/// The kind's part that holds the items (`behaviourContract(kind).parts.find((part) => part.items)`).
fn has_items_part(kind: &[u16]) -> bool {
    ["radioGroup", "toggleGroup", "accordion"]
        .iter()
        .any(|k| units(k) == kind)
}

fn control_model(g: &Graph, root: &JsString, instance: &SceneNode) -> R<Option<Control>> {
    let instance_id = id_of(instance);
    let Some(component) = g
        .instance_main_component(&instance_id)
        .and_then(|id| g.node(&id))
    else {
        return Ok(None);
    };
    let Some(owner) = g.behaviour_owner(component) else {
        return Ok(None);
    };
    let Some(behaviour) = read_behaviour(owner) else {
        return Ok(None);
    };
    let path = g.layer_path(root, &instance_id)?;
    let properties = g.behaviour_properties(owner);
    let kind = string_member(&behaviour, "kind")
        .cloned()
        .unwrap_or_default();

    let mut booleans = JsObject::new();
    if let Some(JsValue::Object(record)) = member(&behaviour, "booleans") {
        for (value_id, binding) in record.iter() {
            let property_id = string_member(binding, "propertyId");
            let Some(definition) = properties
                .iter()
                .find(|item| Some(&item.id.0) == property_id)
            else {
                continue;
            };
            let on = string_member(binding, "on");
            booleans.insert(
                value_id,
                object(vec![
                    ("definition", definition_view(definition)),
                    ("on", optional_string(on)),
                    ("off", optional_string(string_member(binding, "off"))),
                    (
                        "designed",
                        JsValue::Bool(designed_boolean(instance, component, definition, on)),
                    ),
                ]),
            );
        }
    }
    let choice = choice_model(&behaviour, &kind, &properties, component);

    let mut frames = Vec::new();
    part_frames(g, &instance_id, &mut frames);
    let frame_with = |property_id: &[u16]| {
        frames
            .iter()
            .find(|item| slot_property_id(item).is_some_and(|slot| slot.0 == property_id))
            .copied()
    };
    let mut parts = JsObject::new();
    if let Some(JsValue::Object(record)) = member(&behaviour, "parts") {
        for (part_id, property_id) in record.iter() {
            let JsValue::String(property_id) = property_id else {
                continue;
            };
            if let Some(frame) = frame_with(property_id) {
                parts.insert(
                    part_id,
                    JsValue::String(g.layer_path(root, &id_of(frame))?.0),
                );
            }
        }
    }
    let mut texts = JsObject::new();
    if let Some(JsValue::Object(record)) = member(&behaviour, "texts") {
        for (value_id, binding) in record.iter() {
            let Some(property_id) = string_member(binding, "propertyId").filter(|p| !p.is_empty())
            else {
                continue;
            };
            let targets =
                g.find_component_property_targets(&instance_id, &JsString(property_id.clone()))?;
            let target = targets
                .iter()
                .filter_map(|target| g.node(&target.node))
                .find(|node| node.type_.value() == Some(&NodeType::Text));
            if let Some(node) = target {
                texts.insert(
                    value_id,
                    object(vec![
                        ("path", JsValue::String(g.layer_path(root, &id_of(node))?.0)),
                        (
                            "designed",
                            node.text
                                .value()
                                .map_or(JsValue::Undefined, |t| JsValue::String(t.0.clone())),
                        ),
                    ]),
                );
            }
        }
    }
    let frame_of = |part_id: &str| {
        member(&behaviour, "parts")
            .and_then(|record| match record {
                JsValue::Object(record) => record.get(part_id),
                _ => None,
            })
            .and_then(|property| match property {
                JsValue::String(text) if !text.is_empty() => frame_with(text),
                _ => None,
            })
    };
    let items_frame = if has_items_part(&kind) {
        frame_of("items")
    } else {
        None
    };
    let mut items = Vec::new();
    if let Some(frame) = items_frame {
        for id in g.get_children(&id_of(frame)) {
            if let Some(child) = g.node(&id)
                && let Some((_, item)) = control_model(g, root, child)?
            {
                items.push(item);
            }
        }
    }
    let child_paths = |frame: Option<&SceneNode>| -> R<Vec<JsValue>> {
        let Some(frame) = frame else {
            return Ok(Vec::new());
        };
        g.get_children(&id_of(frame))
            .iter()
            .map(|id| Ok(JsValue::String(g.layer_path(root, id)?.0)))
            .collect()
    };
    let tabs = kind == units("tabs");
    let panels = if tabs {
        child_paths(frame_of("panels"))?
    } else {
        Vec::new()
    };
    let content = if kind == units("collapsible") {
        frame_of("content")
    } else {
        None
    };
    let reveal = match content {
        Some(frame) => vec![JsValue::String(g.layer_path(root, &id_of(frame))?.0)],
        None => panels.clone(),
    };
    let triggers = if tabs {
        child_paths(frame_of("list"))?
    } else {
        Vec::new()
    };
    let model = object(vec![
        ("path", JsValue::String(path.0.clone())),
        ("kind", string(&kind)),
        ("behaviour", behaviour.clone()),
        ("booleans", JsValue::Object(booleans)),
        ("choice", choice),
        ("states", states_model(g, component, owner, &behaviour)),
        ("parts", JsValue::Object(parts)),
        ("texts", JsValue::Object(texts)),
        ("items", JsValue::Array(items)),
        ("reveal", JsValue::Array(reveal)),
        ("panels", JsValue::Array(panels)),
        ("triggers", JsValue::Array(triggers)),
    ]);
    Ok(Some((path, model)))
}

/// `choiceModel(behaviour, properties, component)`.
fn choice_model(
    behaviour: &JsValue,
    kind: &[u16],
    properties: &[&ComponentPropertyDefinition],
    component: &SceneNode,
) -> JsValue {
    if kind != units("tabs") {
        return JsValue::Null;
    }
    let binding = match member(behaviour, "booleans") {
        Some(JsValue::Object(record)) => record.get("value"),
        _ => None,
    };
    let property_id = binding.and_then(|b| string_member(b, "propertyId"));
    let definition = properties.iter().find(|item| {
        Some(&item.id.0) == property_id && item.type_ == ComponentPropertyType::Variant
    });
    let Some(definition) = definition else {
        return JsValue::Null;
    };
    let options = definition
        .variant_options
        .value()
        .cloned()
        .unwrap_or_default();
    if options.is_empty() {
        return JsValue::Null;
    }
    let designed = property_value(Some(component), &definition.name.0)
        .cloned()
        .unwrap_or_default();
    let index = options.iter().position(|option| option.0 == designed);
    object(vec![
        ("definition", definition_view(definition)),
        (
            "options",
            JsValue::Array(
                options
                    .iter()
                    .map(|o| JsValue::String(o.0.clone()))
                    .collect(),
            ),
        ),
        ("designed", JsValue::Number(index.map_or(0.0, |i| i as f64))),
    ])
}

fn visit(g: &Graph, root: &JsString, node: &SceneNode, out: &mut Vec<(JsValue, JsValue)>) -> R<()> {
    if g.has_behaviour(node)
        && let Some((path, control)) = control_model(g, root, node)?
    {
        let key = JsValue::String(path.0);
        match out.iter_mut().find(|(k, _)| *k == key) {
            Some(slot) => slot.1 = control,
            None => out.push((key, control)),
        }
    }
    for id in g.get_children(&id_of(node)) {
        if let Some(child) = g.node(&id) {
            visit(g, root, child, out)?;
        }
    }
    Ok(())
}

/// `behaviourControls(graph, rootId)` as a `Map` value.
pub fn behaviour_controls(g: &Graph, root: &JsString) -> R<JsValue> {
    let mut controls = Vec::new();
    if let Some(node) = g.node(root) {
        visit(g, root, node, &mut controls)?;
    }
    Ok(JsValue::Map(controls))
}
