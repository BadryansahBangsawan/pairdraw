//! `components/references.ts`: how a parent places the layers it does not draw itself.

use crate::model_types::{
    ComponentModel, ComponentReference, IconReference, ReferenceProp, UsedLayer,
};
use dom_css_states::layers::layer_kind;
use dom_css_states::layers::{StateElement, StateNode};
use indexmap::IndexMap;
use scene_graph::scene::Graph;
use scene_graph::types::{ComponentPropertyReferenceField, JsString, NodeType, SceneNode};

fn text(value: &JsString) -> String {
    String::from_utf16_lossy(&value.0)
}

/// The words an instance shows for a text property: an assignment that overrides the default,
/// else what its bound text layer reads, else the assignment.
pub fn shown_text(graph: &Graph, instance: &SceneNode, property_id: &str) -> Option<String> {
    let assigned = instance
        .component_property_assignments
        .value()
        .and_then(|record| record.get(property_id))
        .map(text);
    let main = instance
        .id
        .value()
        .and_then(|id| graph.instance_main_component(id))
        .and_then(|id| graph.node(&id));
    let default = main
        .and_then(|main| graph.behaviour_owner(main))
        .and_then(|owner| owner.component_property_definitions.value())
        .and_then(|definitions| {
            definitions
                .iter()
                .find(|item| item.id.0.iter().copied().eq(property_id.encode_utf16()))
        })
        .map(|definition| text(&definition.default_value));
    if let Some(assigned) = &assigned
        && Some(assigned) != default.as_ref()
    {
        return Some(assigned.clone());
    }
    let property = JsString(property_id.encode_utf16().collect());
    let target = instance
        .id
        .value()
        .and_then(|id| graph.find_component_property_targets(id, &property).ok())
        .unwrap_or_default()
        .into_iter()
        .find(|target| target.field == ComponentPropertyReferenceField::Text)
        .and_then(|target| graph.node(&target.node));
    let drawn = target
        .filter(|node| node.type_.value() == Some(&NodeType::Text))
        .and_then(|node| node.text.value())
        .map(text);
    drawn.or(assigned)
}

/// Whether a declaration places a layer rather than drawing it.
pub fn is_placement(property: &str) -> bool {
    let rest = |text: &str, head: &str| text.strip_prefix(head).map(str::to_owned);
    if matches!(
        property,
        "position" | "inset" | "left" | "top" | "right" | "bottom"
    ) {
        return true;
    }
    if let Some(rest) = rest(property, "min-").or_else(|| rest(property, "max-")) {
        return matches!(rest.as_str(), "width" | "height");
    }
    if matches!(property, "width" | "height") {
        return true;
    }
    if property == "margin" {
        return true;
    }
    if let Some(rest) = rest(property, "margin-") {
        return !rest.is_empty();
    }
    if property == "flex" {
        return true;
    }
    if let Some(rest) = rest(property, "flex-") {
        return matches!(rest.as_str(), "grow" | "shrink" | "basis");
    }
    if matches!(
        property,
        "align-self"
            | "justify-self"
            | "order"
            | "transform"
            | "rotate"
            | "translate"
            | "scale"
            | "z-index"
    ) {
        return true;
    }
    if property == "transform-origin" {
        return true;
    }
    for head in ["grid-area", "grid-column", "grid-row"] {
        if property == head {
            return true;
        }
        if let Some(rest) = rest(property, head)
            && let Some(rest) = rest.strip_prefix('-')
        {
            return !rest.is_empty();
        }
    }
    false
}

/// Whether a declaration hides or shows a layer by state, which the parent decides too.
fn is_visibility(property: &str, value: &str) -> bool {
    property == "display" && matches!(value, "none" | "revert")
}

fn placement(style: &IndexMap<String, String>) -> IndexMap<String, String> {
    style
        .iter()
        .filter(|(property, value)| is_placement(property) || is_visibility(property, value))
        .map(|(property, value)| (property.clone(), value.clone()))
        .collect()
}

/// Keeps only where the parent places a layer, and whether a state shows it.
pub fn placement_only(element: &mut StateElement) {
    element.base = placement(&element.base);
    for rule in &mut element.rules {
        rule.style = placement(&rule.style);
    }
    element.rules.retain(|rule| !rule.style.is_empty());
}

fn member<'a>(value: &'a js_value::JsValue, key: &str) -> Option<&'a js_value::JsValue> {
    match value {
        js_value::JsValue::Object(object) => object.get(key),
        _ => None,
    }
}

fn units(value: Option<&js_value::JsValue>) -> Option<String> {
    match value {
        Some(js_value::JsValue::String(units)) => Some(String::from_utf16_lossy(units)),
        _ => None,
    }
}

fn values(instance: &SceneNode) -> std::collections::HashMap<String, String> {
    instance
        .component_property_values
        .value()
        .map(|record| {
            record
                .0
                .iter()
                .map(|(key, value)| (text(key), text(value)))
                .collect()
        })
        .unwrap_or_default()
}

/// The set a component belongs to, or the component itself when it stands alone.
fn owner_id(graph: &Graph, component: &SceneNode) -> String {
    let parent = component
        .parent_id
        .value()
        .and_then(|id| id.clone())
        .and_then(|id| graph.node(&id));
    match parent {
        Some(parent) if parent.type_.value() == Some(&NodeType::ComponentSet) => {
            parent.id.value().map(text).unwrap_or_default()
        }
        _ => component.id.value().map(text).unwrap_or_default(),
    }
}

/// What `instance` sets on `component`: its props and the model it is drawn on.
pub fn reference_values(
    graph: &Graph,
    instance: &SceneNode,
    component: &ComponentModel,
) -> (Vec<ReferenceProp>, Option<String>) {
    let values = instance
        .id
        .value()
        .and_then(|id| graph.instance_main_component(id))
        .and_then(|id| graph.node(&id))
        .map(values)
        .unwrap_or_default();
    let mut props = Vec::new();
    let mut model = None;
    if let Some(js_value::JsValue::Map(booleans)) = member(&component.args, "booleans") {
        for (property, arg) in booleans {
            let Some(property) = units(Some(property)) else {
                continue;
            };
            let on = units(member(arg, "on"));
            if values.get(&property) != on.as_ref() {
                continue;
            }
            let name = units(member(arg, "name")).unwrap_or_default();
            let model_arg = component.model.as_deref() == Some(name.as_str())
                || (component.value_prop && name != "disabled");
            if model_arg {
                model = Some(name);
            } else {
                props.push(ReferenceProp {
                    name,
                    value: js_value::JsValue::Bool(true),
                });
            }
        }
    }
    if let Some(states) = member(&component.args, "states") {
        let property = units(member(states, "property"));
        let disabled = units(member(states, "disabled"));
        if let (Some(property), Some(disabled)) = (property, disabled)
            && values.get(&property) == Some(&disabled)
        {
            props.push(ReferenceProp {
                name: "disabled".into(),
                value: js_value::JsValue::Bool(true),
            });
        }
    }
    for prop in &component.props {
        let Some(value) = values.get(&prop.property) else {
            continue;
        };
        if *value != prop.default {
            props.push(ReferenceProp {
                name: prop.name.clone(),
                value: js_value::JsValue::String(value.encode_utf16().collect()),
            });
        }
    }
    for text_prop in &component.texts {
        let Some(value) = shown_text(
            graph,
            instance,
            &String::from_utf16_lossy(&text_prop.id.encode_utf16().collect::<Vec<_>>()),
        ) else {
            continue;
        };
        if value != text_prop.default {
            props.push(ReferenceProp {
                name: text_prop.name.clone(),
                value: js_value::JsValue::String(value.encode_utf16().collect()),
            });
        }
    }
    for prop in &component.booleans {
        let assignment = instance
            .component_property_assignments
            .value()
            .and_then(|record| record.get(prop.id.as_str()));
        let value = match assignment {
            Some(value) => text(value) == "true",
            None => prop.default,
        };
        if value != prop.default {
            props.push(ReferenceProp {
                name: prop.name.clone(),
                value: js_value::JsValue::Bool(value),
            });
        }
    }
    (props, model)
}

/// What the layer at `element` uses in place of drawing itself, if anything.
fn used_layer(
    graph: &Graph,
    variant_ids: &[JsString],
    element: &StateElement,
    references: &std::collections::HashMap<String, ComponentModel>,
) -> Option<UsedLayer> {
    let path = element.key.split('\0').next().unwrap_or_default();
    let path = JsString(path.encode_utf16().collect());
    let node = variant_ids.iter().find_map(|variant| {
        let id = graph.find_layer_by_path(variant, &path).ok()??;
        let node = graph.node(&id)?;
        (layer_kind(graph, Some(node)) == element.kind).then_some(node)
    })?;
    let main = (node.type_.value() == Some(&NodeType::Instance))
        .then(|| {
            node.id
                .value()
                .and_then(|id| graph.instance_main_component(id))
        })
        .flatten()
        .and_then(|id| graph.node(&id));
    let component = main.and_then(|main| {
        let drawn = crate::drawn::draws_as_main(graph, node, main);
        drawn
            .then(|| {
                references
                    .get(&owner_id(graph, main))
                    .map(|component| (main, component))
            })
            .flatten()
    });
    if let Some((_main, component)) = component {
        let (props, model) = reference_values(graph, node, component);
        return Some(UsedLayer::Reference(ComponentReference {
            layer_id: None,
            component: component.name.clone(),
            class_name: String::new(),
            props,
            model,
        }));
    }
    let icon = scene_graph::scene::icons::read_icon(node)?;
    let named = member(&icon, "options").is_none();
    let modified = graph
        .is_icon_modified(node, &mut |a, b| a.cmp(b))
        .unwrap_or(false);
    if named && !modified {
        Some(UsedLayer::Icon(IconReference {
            layer_id: None,
            icon: units(member(&icon, "name")).unwrap_or_default(),
            class_name: String::new(),
        }))
    } else {
        None
    }
}

/// The layers of a set's merged markup that are used rather than drawn.
pub fn referenced_layers(
    graph: &Graph,
    root: &mut StateElement,
    variant_ids: &[JsString],
    references: &std::collections::HashMap<String, ComponentModel>,
    taken: &std::collections::HashSet<String>,
) -> Vec<(String, UsedLayer)> {
    fn visit(
        graph: &Graph,
        variant_ids: &[JsString],
        element: &mut StateElement,
        references: &std::collections::HashMap<String, ComponentModel>,
        taken: &std::collections::HashSet<String>,
        used: &mut Vec<(String, UsedLayer)>,
    ) {
        for child in &mut element.children {
            let StateNode::Element(child) = child else {
                continue;
            };
            if taken.contains(&child.key) {
                continue;
            }
            match used_layer(graph, variant_ids, child, references) {
                Some(layer) => {
                    child.children.clear();
                    if matches!(layer, UsedLayer::Reference(_)) {
                        placement_only(child);
                    }
                    used.push((child.key.clone(), layer));
                }
                None => visit(
                    graph,
                    variant_ids,
                    element_of_child(child),
                    references,
                    taken,
                    used,
                ),
            }
        }
    }
    fn element_of_child(element: &mut StateElement) -> &mut StateElement {
        element
    }
    let mut element = root.clone();
    let mut used = Vec::new();
    visit(
        graph,
        variant_ids,
        &mut element,
        references,
        taken,
        &mut used,
    );
    *root = element;
    used
}
