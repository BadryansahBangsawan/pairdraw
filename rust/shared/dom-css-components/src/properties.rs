//! `components/properties.ts`: the set's text, boolean and slot properties as props, and the
//! layers each draws.

use crate::names::{claim_prop_name, identifier_name};
use dom_css_graph::behaviour::owner_variants;
use dom_css_states::layers::StateElement;
use scene_graph::scene::Graph;
use scene_graph::types::{ComponentPropertyReferenceField, ComponentPropertyType, SceneNode};
use std::collections::{HashMap, HashSet};

#[derive(Clone, Debug, PartialEq)]
pub struct TextProp {
    pub name: String,
    pub id: String,
    pub property: String,
    pub default: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct BooleanProp {
    pub name: String,
    pub id: String,
    pub property: String,
    pub default: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SlotProp {
    pub name: String,
    pub id: String,
    pub property: String,
}

fn js(value: &scene_graph::types::JsString) -> String {
    String::from_utf16_lossy(&value.0)
}

fn prop_name(property: &str, taken: &mut HashSet<String>, fallback: &str) -> String {
    let _ = identifier_name(property, fallback);
    claim_prop_name(property, taken, fallback)
}

/// The layers bound to a property through `field`, each with the prop it draws.
fn bound_layers(
    graph: &Graph,
    set: &SceneNode,
    elements: &[StateElement],
    field: ComponentPropertyReferenceField,
    props: &HashMap<String, String>,
) -> Vec<(String, String)> {
    let variants = owner_variants(graph, set);
    let mut bound = Vec::new();
    for element in elements {
        let path = element.key.split('\0').next().unwrap_or_default();
        let path = scene_graph::types::JsString(path.encode_utf16().collect());
        for variant in &variants {
            let Ok(Some(id)) = graph.find_layer_by_path(variant, &path) else {
                continue;
            };
            let Some(node) = graph.node(&id) else {
                continue;
            };
            let reference = node
                .component_property_references
                .value()
                .and_then(|references| {
                    references
                        .iter()
                        .find(|item| item.field == field)
                        .map(|item| js(&item.property_id))
                });
            if let Some(prop) = reference.and_then(|id| props.get(&id).cloned()) {
                bound.push((element.key.clone(), prop));
                break;
            }
        }
    }
    bound
}

/// The set's boolean properties as props, and the layers each shows while it is on.
pub fn boolean_props(
    graph: &Graph,
    set: &SceneNode,
    elements: &[StateElement],
    taken: &mut HashSet<String>,
) -> (Vec<BooleanProp>, Vec<(String, String)>) {
    let booleans: Vec<BooleanProp> = graph
        .behaviour_properties(set)
        .into_iter()
        .filter(|definition| definition.type_ == ComponentPropertyType::Boolean)
        .map(|definition| BooleanProp {
            name: prop_name(&js(&definition.name), taken, "Shown"),
            id: js(&definition.id),
            property: js(&definition.name),
            default: js(&definition.default_value) == "true",
        })
        .collect();
    let by_id: HashMap<String, String> = booleans
        .iter()
        .map(|prop| (prop.id.clone(), prop.name.clone()))
        .collect();
    let shown = bound_layers(
        graph,
        set,
        elements,
        ComponentPropertyReferenceField::Visible,
        &by_id,
    );
    (booleans, shown)
}

/// The set's slot properties as props, and the frame each fills, except frames a behaviour draws.
pub fn slot_props(
    graph: &Graph,
    set: &SceneNode,
    elements: &[StateElement],
    taken: &mut HashSet<String>,
    parts: &HashMap<String, String>,
) -> (Vec<SlotProp>, Vec<(String, String)>) {
    let definitions: Vec<_> = graph
        .behaviour_properties(set)
        .into_iter()
        .filter(|definition| definition.type_ == ComponentPropertyType::Slot)
        .collect();
    let frames: Vec<StateElement> = elements
        .iter()
        .filter(|element| !parts.contains_key(&element.key))
        .cloned()
        .collect();
    let slots: Vec<SlotProp> = definitions
        .iter()
        .map(|definition| SlotProp {
            name: prop_name(&js(&definition.name), taken, "Content"),
            id: js(&definition.id),
            property: js(&definition.name),
        })
        .collect();
    let by_id: HashMap<String, String> = slots
        .iter()
        .map(|prop| (prop.id.clone(), prop.name.clone()))
        .collect();
    let slot_of = bound_layers(
        graph,
        set,
        &frames,
        ComponentPropertyReferenceField::SlotContent,
        &by_id,
    );
    let drawn: HashSet<&str> = slot_of.iter().map(|(_, name)| name.as_str()).collect();
    let slots = slots
        .into_iter()
        .filter(|slot| drawn.contains(slot.name.as_str()))
        .collect();
    (slots, slot_of)
}

/// The set's text properties as props, the layers bound to each, and the input's layers.
pub fn text_props(
    graph: &Graph,
    set: &SceneNode,
    elements: &[StateElement],
    taken: &mut HashSet<String>,
    input: Option<&str>,
) -> (Vec<TextProp>, Vec<(String, String)>, Vec<String>) {
    let definitions: Vec<_> = graph
        .behaviour_properties(set)
        .into_iter()
        .filter(|item| item.type_ == ComponentPropertyType::Text)
        .filter(|item| input != Some(js(&item.id).as_str()))
        .collect();
    let texts: Vec<TextProp> = definitions
        .iter()
        .map(|definition| TextProp {
            name: prop_name(&js(&definition.name), taken, "Text"),
            id: js(&definition.id),
            property: js(&definition.name),
            default: js(&definition.default_value),
        })
        .collect();
    let by_id: HashMap<String, String> = definitions
        .iter()
        .zip(&texts)
        .map(|(definition, prop)| (js(&definition.id), prop.name.clone()))
        .collect();
    let variants = owner_variants(graph, set);
    let mut bound = Vec::new();
    let mut inputs = Vec::new();
    for element in elements {
        let path = element.key.split('\0').next().unwrap_or_default();
        let path = scene_graph::types::JsString(path.encode_utf16().collect());
        for variant in &variants {
            let Ok(Some(id)) = graph.find_layer_by_path(variant, &path) else {
                continue;
            };
            let Some(node) = graph.node(&id) else {
                continue;
            };
            let reference = node
                .component_property_references
                .value()
                .and_then(|references| {
                    references
                        .iter()
                        .find(|item| item.field == ComponentPropertyReferenceField::Text)
                        .map(|item| js(&item.property_id))
                });
            if reference.is_some()
                && (reference.as_deref() == input
                    || (input.is_none() && reference.as_deref() == Some("")))
            {
                inputs.push(element.key.clone());
                break;
            }
            if let Some(prop) = reference.and_then(|id| by_id.get(&id).cloned()) {
                bound.push((element.key.clone(), prop));
                break;
            }
        }
    }
    (texts, bound, inputs)
}
