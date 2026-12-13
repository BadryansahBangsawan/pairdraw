//! The Rust side of `components.ts`: element specs in, the helpers' results out.

#![forbid(unsafe_code)]

use dom_css_components::drawn::draws_as_main;
use dom_css_components::fields::{self, RangeModel};
use dom_css_components::groups::group_items;
use dom_css_components::icons::{
    IconDrawing, IconImport, IconNamer, drawing_imports, icon_drawing, icon_import_declarations,
    icon_packages_for, is_icon_package,
};
use dom_css_components::model::component_model;
use dom_css_components::model_types::{
    ComponentBinding, ComponentElement, ComponentModel, ComponentNode, ShaderLayer, VariantProp,
};
use dom_css_components::properties::{boolean_props, slot_props, text_props};
use dom_css_components::references::{
    is_placement, placement_only, reference_values, referenced_layers, shown_text,
};
use dom_css_components::repeats::{
    ChoiceModel, RepeatedPart, active_triggers, element_at, slug_values, tab_parts, text_of,
};
use dom_css_components::shaders::shader_elements_of;
use dom_css_components::shaders::{shader_css, shader_elements, shader_layer};
use dom_css_components::styling::component_classes;
use dom_css_components::tree::{TreeLabels, component_tree};
use dom_css_states::layers::{StateElement, StateNode};
use dom_css_states::model::StateRule;
use indexmap::IndexMap;
use js_value::{JsValue, from_json as js_from_json, to_json as js_to_json};
use scene_graph::scene::{Graph, IdGen};
use scene_graph::types::JsString;
use serde_json::{Map, Value, json};
use sg_script::read::field;
use sg_script::{Op, Script};
use std::collections::HashMap;

fn style_of(value: Option<&Value>) -> IndexMap<String, String> {
    let mut style = IndexMap::new();
    if let Some(Value::Object(entries)) = value {
        for (property, item) in entries {
            if let Some(text) = item.as_str() {
                style.insert(property.clone(), text.to_owned());
            }
        }
    }
    style
}

fn rule_of(value: &Value) -> StateRule {
    let object = value.as_object();
    let conditions = object
        .and_then(|object| object.get("conditions"))
        .cloned()
        .unwrap_or_else(|| json!([]));
    let parsed = serde_json::to_string(&conditions)
        .ok()
        .and_then(|text| js_json::parse(&text.encode_utf16().collect::<Vec<_>>()))
        .unwrap_or(js_json::Json::Arr(Vec::new()));
    let conditions = js_from_json(&parsed).unwrap_or(JsValue::Array(vec![]));
    StateRule {
        conditions,
        on_key: object
            .and_then(|object| object.get("on"))
            .and_then(Value::as_str)
            .map(str::to_owned),
        pseudo: object
            .and_then(|object| object.get("pseudo"))
            .and_then(Value::as_str)
            .map(str::to_owned),
        style: style_of(object.and_then(|object| object.get("style"))),
    }
}

fn element_of(value: &Value) -> StateElement {
    let object = value.as_object();
    let mut element = StateElement {
        key: string_field(value, "key"),
        kind: object
            .and_then(|object| object.get("kind"))
            .and_then(Value::as_str)
            .map(str::to_owned),
        name: string_field(value, "name"),
        tag_name: {
            let tag = string_field(value, "tagName");
            if tag.is_empty() { "div".into() } else { tag }
        },
        attrs: IndexMap::new(),
        base: style_of(object.and_then(|object| object.get("base"))),
        rules: vec![],
        children: vec![],
    };
    if let Some(Value::Array(rules)) = object.and_then(|object| object.get("rules")) {
        element.rules = rules.iter().map(rule_of).collect();
    }
    if let Some(Value::Array(children)) = object.and_then(|object| object.get("children")) {
        element.children = children.iter().map(node_of).collect();
    }
    element
}

fn string_field(value: &Value, key: &str) -> String {
    value
        .get(key)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned()
}

fn node_of(value: &Value) -> StateNode {
    match value {
        Value::String(text) => StateNode::Text(text.clone()),
        other => StateNode::Element(Box::new(element_of(other))),
    }
}

fn serialize_node(node: &StateNode) -> Value {
    match node {
        StateNode::Text(text) => Value::String(text.clone()),
        StateNode::Element(element) => serialize_element(element),
    }
}

fn conditions_json(rule: &StateRule) -> Value {
    let json = js_to_json(&rule.conditions);
    let text = String::from_utf16_lossy(&js_json::stringify(&json));
    serde_json::from_str(&text).unwrap_or_else(|_| json!([]))
}

fn serialize_element(element: &StateElement) -> Value {
    let mut object = Map::new();
    object.insert("key".into(), json!(element.key));
    if let Some(kind) = &element.kind {
        object.insert("kind".into(), json!(kind));
    }
    object.insert("name".into(), json!(element.name));
    object.insert(
        "base".into(),
        Value::Object(
            element
                .base
                .iter()
                .map(|(k, v)| (k.clone(), json!(v)))
                .collect(),
        ),
    );
    object.insert(
        "rules".into(),
        Value::Array(
            element
                .rules
                .iter()
                .map(|rule| {
                    let mut entry = Map::new();
                    entry.insert("conditions".into(), conditions_json(rule));
                    if let Some(on) = &rule.on_key {
                        entry.insert("on".into(), json!(on));
                    }
                    if let Some(pseudo) = &rule.pseudo {
                        entry.insert("pseudo".into(), json!(pseudo));
                    }
                    entry.insert(
                        "style".into(),
                        Value::Object(
                            rule.style
                                .iter()
                                .map(|(k, v)| (k.clone(), json!(v)))
                                .collect(),
                        ),
                    );
                    Value::Object(entry)
                })
                .collect(),
        ),
    );
    object.insert(
        "children".into(),
        Value::Array(element.children.iter().map(serialize_node).collect()),
    );
    Value::Object(object)
}

fn pairs_of(value: Option<&Value>) -> Vec<(String, String)> {
    let Some(Value::Array(items)) = value else {
        return vec![];
    };
    items
        .iter()
        .filter_map(|item| {
            let Value::Array(pair) = item else {
                return None;
            };
            Some((
                pair.first()?.as_str()?.to_owned(),
                pair.get(1)?.as_str()?.to_owned(),
            ))
        })
        .collect()
}

fn element_index(root: &StateElement) -> HashMap<String, &StateElement> {
    let mut index = HashMap::new();
    fn walk<'a>(element: &'a StateElement, index: &mut HashMap<String, &'a StateElement>) {
        index.insert(element.key.clone(), element);
        for child in &element.children {
            if let StateNode::Element(child) = child {
                walk(child, index);
            }
        }
    }
    walk(root, &mut index);
    index
}

fn graph_ops(
    _script: &mut Script,
    graph: &mut Graph,
    name: &str,
    op: Op<'_>,
) -> Option<Result<String, String>> {
    if name == "referencedLayers" {
        return Some({
            let mut root = element_of(json_field(op, "element").as_ref().unwrap_or(&Value::Null));
            let variants: Vec<JsString> = strings_of(json_field(op, "variants").as_ref())
                .into_iter()
                .map(|id| JsString(id.encode_utf16().collect()))
                .collect();
            let taken: std::collections::HashSet<String> =
                strings_of(json_field(op, "taken").as_ref())
                    .into_iter()
                    .collect();
            let references: std::collections::HashMap<String, ComponentModel> =
                Vec::new().into_iter().collect();
            let used = referenced_layers(graph, &mut root, &variants, &references, &taken);
            let entries: Vec<Value> = used
                .iter()
                .map(|(key, layer)| json!([key, used_layer_json(layer)]))
                .collect();
            Ok(Value::Array(entries).to_string())
        });
    }
    if name == "referenceValues" {
        return Some((|| {
            let instance_id = js_text(op, "instance")?;
            let Some(instance) = graph.node(&instance_id) else {
                return Err(
                    "Error: Cannot read properties of undefined (reading 'componentPropertyValues')"
                        .to_owned(),
                );
            };
            let spec = json_field(op, "model").unwrap_or(Value::Null);
            let component = model_from_spec(&spec);
            let (props, model) = reference_values(graph, instance, &component);
            let props: Vec<Value> = props
                .iter()
                .map(|prop| json!({ "name": prop.name, "value": js_to_value(&prop.value) }))
                .collect();
            Ok(json!({ "props": props, "model": model }).to_string())
        })());
    }
    if name == "groupItems" {
        return Some({
            let variants: Vec<JsString> = strings_of(json_field(op, "variants").as_ref())
                .into_iter()
                .map(|id| JsString(id.encode_utf16().collect()))
                .collect();
            let items = json_field(op, "items").map(|items| element_of(&items));
            let spec = json_field(op, "model").unwrap_or(Value::Null);
            let model = model_from_spec(&spec);
            match group_items(graph, &variants, items.as_ref(), |_| Some(model.clone())) {
                Some((item, used, choice)) => {
                    let used: Vec<Value> = used
                        .iter()
                        .map(|(key, layer)| json!([key, used_layer_json(layer)]))
                        .collect();
                    Ok(json!({
                        "item": item.name,
                        "used": used,
                        "choice": { "options": choice.options, "default": choice.default }
                    })
                    .to_string())
                }
                None => Ok("null".into()),
            }
        });
    }
    if name == "componentModel" {
        return Some((|| {
            let set_id = js_text(op, "set")?;
            let Some(set) = graph.node(&set_id) else {
                return Err(invalid_set());
            };
            let mut options = dom_css_components::model::ComponentModelOptions {
                name: json_field(op, "name").and_then(|value| value.as_str().map(str::to_owned)),
                item_name: json_field(op, "itemName")
                    .and_then(|value| value.as_str().map(str::to_owned)),
                item_of: json_field(op, "itemOf").and_then(|value| {
                    let item = value.as_str()?;
                    dom_css_components::groups::GROUP_ITEMS
                        .iter()
                        .find(|(group, _)| *group == item)
                        .map(|(group, _)| *group)
                }),
                ..Default::default()
            };
            if let Some(Value::Array(items)) = json_field(op, "references").as_ref() {
                let mut references = std::collections::HashMap::new();
                for item in items {
                    let Value::Array(pair) = item else {
                        continue;
                    };
                    let (Some(Value::String(name)), Some(spec)) = (pair.first(), pair.get(1))
                    else {
                        continue;
                    };
                    references.insert(name.clone(), model_from_spec(spec));
                }
                options.references = Some(references);
            }
            match component_model(graph, set, &options)? {
                Some(model) => Ok(component_model_json(&model).to_string()),
                None => Ok("null".to_string()),
            }
        })());
    }
    if name == "shownText" {
        return Some((|| {
            let instance_id = js_text(op, "instance")?;
            let Some(instance) = graph.node(&instance_id) else {
                return Err(
                    "Error: Cannot read properties of undefined (reading 'componentPropertyAssignments')"
                        .to_owned(),
                );
            };
            let property = js_text(op, "property")?;
            Ok(
                match shown_text(graph, instance, &String::from_utf16_lossy(&property.0)) {
                    Some(value) => serde_json::to_string(&value).unwrap_or_else(|_| "null".into()),
                    None => "null".into(),
                },
            )
        })());
    }
    if name == "booleanProps" || name == "slotProps" || name == "textProps" {
        return Some((|| {
            let set_id = js_text(op, "set")?;
            let Some(set) = graph.node(&set_id) else {
                return Err(invalid_set());
            };
            let elements = elements_of(json_field(op, "elements").as_ref());
            let mut taken: std::collections::HashSet<String> =
                strings_of(json_field(op, "taken").as_ref())
                    .into_iter()
                    .collect();
            let reply = if name == "booleanProps" {
                let (booleans, shown) = boolean_props(graph, set, &elements, &mut taken);
                json!({
                    "booleans": booleans.iter().map(|prop| json!({
                        "name": prop.name, "id": prop.id, "property": prop.property,
                        "default": prop.default
                    })).collect::<Vec<_>>(),
                    "shownBy": shown,
                })
            } else if name == "slotProps" {
                let parts: std::collections::HashMap<String, String> =
                    pairs_of(json_field(op, "parts").as_ref())
                        .into_iter()
                        .collect();
                let (slots, slot_of) = slot_props(graph, set, &elements, &mut taken, &parts);
                json!({
                    "slots": slots.iter().map(|prop| json!({
                        "name": prop.name, "id": prop.id, "property": prop.property
                    })).collect::<Vec<_>>(),
                    "slotOf": slot_of,
                })
            } else {
                let input = js_text(op, "input")
                    .ok()
                    .map(|id| String::from_utf16_lossy(&id.0));
                let (texts, bound, input) =
                    text_props(graph, set, &elements, &mut taken, input.as_deref());
                json!({
                    "texts": texts.iter().map(|prop| json!({
                        "name": prop.name, "id": prop.id, "property": prop.property,
                        "default": prop.default
                    })).collect::<Vec<_>>(),
                    "bound": bound,
                    "input": input,
                })
            };
            Ok(reply.to_string())
        })());
    }
    if name != "drawsAsMain" {
        return None;
    }
    Some((|| {
        let instance = js_text(op, "instance")?;
        let main = js_text(op, "main")?;
        let answer = match (graph.node(&instance), graph.node(&main)) {
            (Some(instance), Some(main)) => draws_as_main(graph, instance, main),
            _ => false,
        };
        Ok(answer.to_string())
    })())
}

/// A number as JavaScript prints it; other values as they are.
fn js_print(value: &Value) -> Value {
    match value {
        Value::Number(number) => serde_json::from_str(&js_json::number_to_string(
            number.as_f64().unwrap_or(f64::NAN),
        ))
        .unwrap_or(Value::Null),
        other => other.clone(),
    }
}

/// `Number(String(value))` for the width digits: a non-numeric value is `NaN`.
fn js_string_value(value: &Value) -> f64 {
    match value {
        Value::Number(number) => number.as_f64().unwrap_or(f64::NAN),
        Value::String(text) => text.parse().unwrap_or(f64::NAN),
        _ => f64::NAN,
    }
}

/// A `ComponentElement`/`ComponentNode` as the driver compares it.
fn component_element_json(element: &ComponentElement) -> Value {
    let mut object = Map::new();
    object.insert("type".into(), json!("element"));
    object.insert("part".into(), json!(element.part));
    if let Some(value) = &element.value {
        object.insert("value".into(), json!(value));
    }
    object.insert("tag".into(), json!(element.tag));
    object.insert("className".into(), json!(element.class_name));
    if let Some(layer_id) = &element.layer_id {
        object.insert("layerId".into(), json!(layer_id));
    }
    object.insert(
        "attrs".into(),
        Value::Object(
            element
                .attrs
                .iter()
                .map(|(k, v)| (k.clone(), json!(v)))
                .collect(),
        ),
    );
    object.insert(
        "bindings".into(),
        Value::Array(element.bindings.iter().map(binding_json).collect()),
    );
    if let Some(shown_by) = &element.shown_by {
        object.insert("shownBy".into(), json!(shown_by));
    }
    if let Some(slot) = &element.slot {
        object.insert("slot".into(), json!(slot));
    }
    if let Some(shader) = &element.shader {
        object.insert(
            "shader".into(),
            json!({
                "preset": js_to_value(&shader.preset),
                "className": shader.class_name,
                "positioned": shader.positioned
            }),
        );
    }
    object.insert(
        "children".into(),
        Value::Array(element.children.iter().map(component_node_json).collect()),
    );
    Value::Object(object)
}

/// A `ComponentBinding` as the driver compares it.
fn binding_json(binding: &ComponentBinding) -> Value {
    match binding {
        ComponentBinding::Model { name } => json!({ "type": "model", "name": name }),
        ComponentBinding::ModelProp { name, attribute } => {
            json!({ "type": "modelProp", "name": name, "attribute": attribute })
        }
        ComponentBinding::Value => json!({ "type": "value" }),
        ComponentBinding::Disabled => json!({ "type": "disabled" }),
        ComponentBinding::Prop { prop, attribute } => json!({
            "type": "prop",
            "prop": {
                "name": prop.name,
                "property": prop.property,
                "options": prop.options,
                "default": prop.default
            },
            "attribute": attribute
        }),
    }
}

fn component_node_json(node: &ComponentNode) -> Value {
    match node {
        ComponentNode::Text(value) => json!({ "type": "text", "value": value }),
        ComponentNode::TextProp(name) => json!({ "type": "textProp", "name": name }),
        ComponentNode::Input {
            class_name,
            layer_id,
        } => {
            let mut value = json!({ "type": "input", "className": class_name });
            if let Some(layer_id) = layer_id {
                value["layerId"] = json!(layer_id);
            }
            value
        }
        ComponentNode::Reference(reference) => {
            let mut value = json!({
                "type": "reference", "component": reference.component,
                "props": reference.props.iter().map(|prop| json!({
                    "name": prop.name, "value": js_to_value(&prop.value)
                })).collect::<Vec<_>>(),
                "model": reference.model, "className": reference.class_name
            });
            if let Some(layer_id) = &reference.layer_id {
                value["layerId"] = json!(layer_id);
            }
            value
        }
        ComponentNode::Icon(icon) => {
            let mut value = json!({
                "type": "icon", "icon": icon.icon, "className": icon.class_name
            });
            if let Some(layer_id) = &icon.layer_id {
                value["layerId"] = json!(layer_id);
            }
            value
        }
        ComponentNode::Element(element) => component_element_json(element),
    }
}

/// `UsedLayer` as the driver compares it.
fn used_layer_json(layer: &dom_css_components::model_types::UsedLayer) -> Value {
    use dom_css_components::model_types::UsedLayer;
    match layer {
        UsedLayer::Reference(reference) => json!({
            "type": "reference", "component": reference.component,
            "props": reference.props.iter().map(|prop| json!({
                "name": prop.name, "value": js_to_value(&prop.value)
            })).collect::<Vec<_>>(),
            "model": reference.model
        }),
        UsedLayer::Icon(icon) => json!({ "type": "icon", "icon": icon.icon }),
    }
}

/// The args object as the driver compares it.
fn args_json(args: &JsValue) -> Value {
    let mut booleans = Vec::new();
    if let Some(JsValue::Map(entries)) = js_member(args, "booleans") {
        for (property, arg) in entries {
            let JsValue::String(property) = property else {
                continue;
            };
            let JsValue::Object(_) = arg else {
                continue;
            };
            booleans.push(json!([
                String::from_utf16_lossy(property),
                {
                    "name": js_member(arg, "name").and_then(value_text),
                    "on": js_member(arg, "on").and_then(value_text),
                    "off": js_member(arg, "off").and_then(value_text),
                }
            ]));
        }
    }
    let states = match js_member(args, "states") {
        Some(states @ JsValue::Object(_)) => json!({
            "property": js_member(states, "property").and_then(value_text),
            "rest": js_member(states, "rest").and_then(value_text),
            "disabled": match js_member(states, "disabled") {
                Some(JsValue::String(text)) => Value::String(String::from_utf16_lossy(text)),
                _ => Value::Null,
            },
        }),
        _ => Value::Null,
    };
    let filled = match js_member(args, "filled") {
        Some(filled @ JsValue::Object(_)) => json!({
            "property": js_member(filled, "property").and_then(value_text),
            "on": js_member(filled, "on").and_then(value_text),
            "off": js_member(filled, "off").and_then(value_text),
        }),
        _ => Value::Null,
    };
    json!({ "booleans": booleans, "states": states, "filled": filled })
}

fn js_member<'a>(value: &'a JsValue, key: &str) -> Option<&'a JsValue> {
    match value {
        JsValue::Object(object) => object.get(key),
        _ => None,
    }
}

fn value_text(value: &JsValue) -> Option<String> {
    match value {
        JsValue::String(text) => Some(String::from_utf16_lossy(text)),
        _ => None,
    }
}

/// A number as JavaScript prints it (serde writes `0.0` where JS writes `0`).
fn js_number(value: f64) -> Value {
    serde_json::from_str(&js_json::number_to_string(value)).unwrap_or(Value::Null)
}

fn prop_json(prop: &VariantProp) -> Value {
    json!({
        "name": prop.name,
        "property": prop.property,
        "options": prop.options,
        "default": prop.default
    })
}

/// A `ComponentModel` as the driver compares it.
fn component_model_json(model: &ComponentModel) -> Value {
    let texts: Vec<Value> = model
        .texts
        .iter()
        .map(|text| {
            json!({
                "name": text.name, "id": text.id, "property": text.property, "default": text.default
            })
        })
        .collect();
    let booleans: Vec<Value> = model
        .booleans
        .iter()
        .map(|prop| {
            json!({
                "name": prop.name, "id": prop.id, "property": prop.property, "default": prop.default
            })
        })
        .collect();
    let slots: Vec<Value> = model
        .slots
        .iter()
        .map(|slot| json!({ "name": slot.name, "id": slot.id, "property": slot.property }))
        .collect();
    json!({
        "name": model.name,
        "kind": model.kind,
        "styles": {
            "name": model.styles.name,
            "restId": model.styles.rest_id,
            "root": serialize_element(&model.styles.root)
        },
        "tree": component_element_json(&model.tree),
        "model": model.model,
        "choice": model.choice.as_ref().map(|choice| json!({
            "options": choice.options, "default": choice.default
        })).unwrap_or(Value::Null),
        "range": model.range.as_ref().map(|range| json!({
            "min": js_number(range.min),
            "max": js_number(range.max),
            "step": js_number(range.step),
            "default": js_number(range.default)
        })).unwrap_or(Value::Null),
        "text": model.text.as_ref().map(|text| json!({
            "default": text.default, "placeholder": text.placeholder
        })).unwrap_or(Value::Null),
        "valueProp": model.value_prop,
        "item": model.item.as_ref().map(|item| component_model_json(item)).unwrap_or(Value::Null),
        "disabled": model.disabled,
        "props": model.props.iter().map(prop_json).collect::<Vec<_>>(),
        "texts": texts,
        "booleans": booleans,
        "slots": slots,
        "args": args_json(&model.args),
    })
}

/// A `ComponentModel` from a compact driver spec (`name`, `model`, `valueProp`, `args`,
/// `props`, `texts`, `booleans`).
fn model_from_spec(spec: &Value) -> ComponentModel {
    let mut component = stub_component(&Value::Null);
    let string = |key: &str| spec.get(key).and_then(Value::as_str);
    component.name = string("name").unwrap_or_default().to_owned();
    component.model = string("model").map(str::to_owned);
    component.value_prop = spec
        .get("valueProp")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let mut args = js_value::JsObject::new();
    let mut booleans: Vec<(JsValue, JsValue)> = Vec::new();
    if let Some(Value::Array(items)) = spec.get("booleansArgs") {
        for item in items {
            let Some(Value::Array(pair)) = Some(item) else {
                continue;
            };
            let (Some(Value::String(property)), Some(Value::Object(arg))) =
                (pair.first(), pair.get(1))
            else {
                continue;
            };
            let name = arg.get("name").and_then(Value::as_str).unwrap_or_default();
            let on = arg.get("on").and_then(Value::as_str).unwrap_or_default();
            let mut value = js_value::JsObject::new();
            value.insert("name", JsValue::String(name.encode_utf16().collect()));
            value.insert("on", JsValue::String(on.encode_utf16().collect()));
            booleans.push((
                JsValue::String(property.encode_utf16().collect()),
                JsValue::Object(value),
            ));
        }
    }
    args.insert("booleans", JsValue::Map(booleans));
    if let Some(states) = spec.get("states") {
        args.insert("states", js_value(Some(states)));
    }
    component.args = JsValue::Object(args);
    if let Some(Value::Array(props)) = spec.get("props") {
        component.props = props
            .iter()
            .filter_map(|prop| {
                Some(VariantProp {
                    name: prop.get("name")?.as_str()?.to_owned(),
                    property: prop.get("property")?.as_str()?.to_owned(),
                    options: Vec::new(),
                    default: prop.get("default")?.as_str()?.to_owned(),
                })
            })
            .collect();
    }
    if let Some(Value::Array(texts)) = spec.get("texts") {
        component.texts = texts
            .iter()
            .filter_map(|text| {
                Some(dom_css_components::properties::TextProp {
                    name: text.get("name")?.as_str()?.to_owned(),
                    id: text.get("id")?.as_str()?.to_owned(),
                    property: String::new(),
                    default: text.get("default")?.as_str()?.to_owned(),
                })
            })
            .collect();
    }
    if let Some(Value::Array(booleans)) = spec.get("booleans") {
        component.booleans = booleans
            .iter()
            .filter_map(|prop| {
                Some(dom_css_components::properties::BooleanProp {
                    name: prop.get("name")?.as_str()?.to_owned(),
                    id: prop.get("id")?.as_str()?.to_owned(),
                    property: String::new(),
                    default: prop.get("default")?.as_bool()?,
                })
            })
            .collect();
    }
    component
}

/// A `ComponentModel` with only the tree filled, for the helpers that read nothing else.
fn stub_component(tree: &Value) -> ComponentModel {
    ComponentModel {
        name: String::new(),
        kind: "plain".into(),
        styles: dom_css_states::model::StateStyles {
            name: String::new(),
            rest_id: String::new(),
            root: element_of(&Value::Null),
        },
        tree: component_element(tree),
        model: None,
        choice: None,
        range: None,
        text: None,
        value_prop: false,
        item: None,
        disabled: false,
        props: Vec::new(),
        texts: Vec::new(),
        booleans: Vec::new(),
        slots: Vec::new(),
        args: JsValue::Undefined,
    }
}

/// A `ComponentElement` from its driver spec (the fields shaders read).
fn component_element(value: &Value) -> ComponentElement {
    let object = value.as_object();
    let string = |key: &str| {
        object
            .and_then(|o| o.get(key))
            .and_then(Value::as_str)
            .map(str::to_owned)
    };
    let shader = object
        .and_then(|o| o.get("shader"))
        .and_then(Value::as_object)
        .map(|shader| ShaderLayer {
            preset: js_value(shader.get("preset")),
            class_name: shader
                .get("className")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned(),
            positioned: shader
                .get("positioned")
                .and_then(Value::as_bool)
                .unwrap_or(false),
        });
    let children = object
        .and_then(|o| o.get("children"))
        .and_then(Value::as_array)
        .map(|children| {
            children
                .iter()
                .filter_map(|child| match child {
                    Value::String(text) => Some(ComponentNode::Text(text.clone())),
                    Value::Object(child) if child.contains_key("className") => {
                        Some(ComponentNode::Element(Box::new(component_element(
                            &Value::Object(child.clone()),
                        ))))
                    }
                    _ => None,
                })
                .collect()
        })
        .unwrap_or_default();
    ComponentElement {
        part: string("part"),
        tag: string("tag").unwrap_or_else(|| "div".into()),
        class_name: string("className").unwrap_or_default(),
        attrs: IndexMap::new(),
        bindings: Vec::new(),
        shown_by: string("shownBy"),
        slot: string("slot"),
        layer_id: string("layerId"),
        value: string("value"),
        shader,
        children,
    }
}

/// A JavaScript value as plain JSON (for the driver's reply).
fn js_to_value(value: &JsValue) -> Value {
    let json = js_to_json(value);
    serde_json::from_str(&String::from_utf16_lossy(&js_json::stringify(&json)))
        .unwrap_or(Value::Null)
}

/// A `serde_json` value as the JavaScript value the ports read.
fn js_value(value: Option<&Value>) -> JsValue {
    let Some(value) = value else {
        return JsValue::Undefined;
    };
    let text = serde_json::to_string(value).unwrap_or_else(|_| "null".into());
    js_json::parse(&text.encode_utf16().collect::<Vec<_>>())
        .and_then(|json| js_from_json(&json).ok())
        .unwrap_or(JsValue::Undefined)
}

/// A script op's member as a `serde_json` value.
fn json_field(op: Op<'_>, key: &str) -> Option<Value> {
    let json = field(op, key)?;
    serde_json::from_str(&String::from_utf16_lossy(&js_json::stringify(json))).ok()
}

fn invalid_set() -> String {
    "Error: InvalidOp: \"set\" must be a layer".to_owned()
}

fn elements_of(value: Option<&Value>) -> Vec<StateElement> {
    let Some(Value::Array(items)) = value else {
        return Vec::new();
    };
    items
        .iter()
        .filter_map(Value::as_str)
        .map(|key| StateElement {
            key: key.to_owned(),
            kind: None,
            name: String::new(),
            tag_name: "div".into(),
            attrs: IndexMap::new(),
            base: IndexMap::new(),
            rules: Vec::new(),
            children: Vec::new(),
        })
        .collect()
}

fn strings_of(value: Option<&Value>) -> Vec<String> {
    let Some(Value::Array(items)) = value else {
        return Vec::new();
    };
    items
        .iter()
        .filter_map(Value::as_str)
        .map(str::to_owned)
        .collect()
}

/// An `IconImport` from a driver spec.
fn icon_import_of(value: Option<&Value>) -> Option<IconImport> {
    let value = value?;
    Some(IconImport {
        source: value.get("source")?.as_str()?.to_owned(),
        imported: value.get("imported")?.as_str()?.to_owned(),
        local: value.get("local")?.as_str()?.to_owned(),
    })
}

/// An `IconDrawing` from a driver spec.
fn icon_drawing_of(value: &Value) -> Option<IconDrawing> {
    let import = icon_import_of(value.get("import"))?;
    match value.get("type").and_then(Value::as_str) {
        Some("fontawesome") => Some(IconDrawing::FontAwesome {
            import,
            component: icon_import_of(value.get("component"))?,
        }),
        _ => Some(IconDrawing::Component { import }),
    }
}

fn icon_import_json(entry: &IconImport) -> Value {
    json!({ "source": entry.source, "imported": entry.imported, "local": entry.local })
}

fn icon_drawing_json(drawing: &IconDrawing) -> Value {
    match drawing {
        IconDrawing::Component { import } => json!({
            "type": "component",
            "import": icon_import_json(import)
        }),
        IconDrawing::FontAwesome { import, component } => json!({
            "type": "fontawesome",
            "import": icon_import_json(import),
            "component": icon_import_json(component)
        }),
    }
}

/// A `ComponentNode` from a driver spec, references and icons included.
fn component_node_spec(value: &Value) -> ComponentNode {
    match value.get("type").and_then(Value::as_str) {
        Some("text") => ComponentNode::Text(
            value
                .get("value")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned(),
        ),
        Some("textProp") => ComponentNode::TextProp(
            value
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned(),
        ),
        Some("input") => ComponentNode::Input {
            class_name: value
                .get("className")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned(),
            layer_id: value
                .get("layerId")
                .and_then(Value::as_str)
                .map(str::to_owned),
        },
        Some("reference") => ComponentNode::Reference(Box::new(
            dom_css_components::model_types::ComponentReference {
                layer_id: None,
                component: value
                    .get("component")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_owned(),
                class_name: value
                    .get("className")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_owned(),
                props: Vec::new(),
                model: None,
            },
        )),
        Some("icon") => {
            ComponentNode::Icon(Box::new(dom_css_components::model_types::IconReference {
                layer_id: None,
                icon: value
                    .get("icon")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_owned(),
                class_name: value
                    .get("className")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_owned(),
            }))
        }
        _ => {
            let mut element = component_element(value);
            element.children = value
                .get("children")
                .and_then(Value::as_array)
                .map(|children| children.iter().map(component_node_spec).collect())
                .unwrap_or_default();
            ComponentNode::Element(Box::new(element))
        }
    }
}

fn js_text(op: Op<'_>, key: &str) -> Result<scene_graph::types::JsString, String> {
    sg_script::read::text(op, key)
}

/// `IdGen` for scripts: the S1 operations create their own ids; this one is never consulted here.
fn ids() -> IdGen {
    use std::cell::RefCell;
    use std::rc::Rc;
    let next = Rc::new(RefCell::new(1u32));
    Rc::new(RefCell::new(move |_: &Graph| {
        let mut counter = next.borrow_mut();
        let id = format!("2:{}", *counter);
        *counter += 1;
        id
    }))
}

/// Port of `runComponentsScript` (`components.ts`).
pub fn run_components_script(script: String) -> Result<String, String> {
    let Ok(Value::Object(op)) = serde_json::from_str::<Value>(&script) else {
        return Ok(json!({ "error": "invalid script" }).to_string());
    };
    let name = op.get("op").and_then(Value::as_str).unwrap_or_default();
    let out = match name {
        "graph" => {
            let Some(Value::Array(script)) = op.get("script") else {
                return Ok(json!({ "error": "invalid script" }).to_string());
            };
            let script = serde_json::to_string(script).unwrap_or_default();
            let reply = sg_script::run_graph_script_with(&script, graph_ops)?;
            let _ = ids;
            return Ok(reply);
        }
        "inputValue" => json!(
            op.get("kind")
                .and_then(Value::as_str)
                .and_then(dom_css_graph::components::input_value)
        ),
        "rangeModel" => {
            let kind = op.get("kind").and_then(Value::as_str).unwrap_or_default();
            if !matches!(kind, "slider" | "progress" | "numberField") {
                Value::Null
            } else {
                if !matches!(op.get("behaviour"), Some(Value::Object(_))) {
                    return Ok(json!({
                        "error": "Cannot read properties of undefined (reading 'numbers')"
                    })
                    .to_string());
                }
                // `{ ...(behaviour.numbers.value ?? DEFAULT_NUMBER_SETTINGS) }`: a stored
                // answer is spread as JavaScript spreads it; only a missing one takes the defaults.
                let numbers = op
                    .get("behaviour")
                    .and_then(|behaviour| behaviour.get("numbers"));
                if !matches!(numbers, Some(Value::Object(_))) {
                    return Ok(json!({
                        "error": "Cannot convert undefined or null to object"
                    })
                    .to_string());
                }
                let stored = numbers.and_then(|numbers| numbers.get("value"));
                if let Some(stored) = stored {
                    let out: Map<String, Value> = match stored {
                        Value::Object(entries) => entries
                            .iter()
                            .map(|(key, value)| (key.clone(), js_print(value)))
                            .collect(),
                        Value::String(text) => text
                            .chars()
                            .enumerate()
                            .map(|(index, character)| {
                                (index.to_string(), json!(character.to_string()))
                            })
                            .collect(),
                        _ => Map::new(),
                    };
                    Value::Object(out)
                } else {
                    json!({ "min": 0, "max": 100, "step": 1, "default": 50 })
                }
            }
        }
        "textModel" => {
            let kind = op.get("kind").and_then(Value::as_str).unwrap_or_default();
            let default_value = op
                .get("definition")
                .and_then(|definition| definition.get("defaultValue"))
                .and_then(Value::as_str);
            let filled = op
                .get("args")
                .and_then(|args| args.get("filled"))
                .and_then(Value::as_bool)
                .unwrap_or(false);
            match fields::text_model(kind, default_value, filled) {
                Some(text) => json!({
                    "default": text.default, "placeholder": text.placeholder
                }),
                None => Value::Null,
            }
        }
        "inputLayers" => {
            let mut root = element_of(op.get("element").unwrap_or(&Value::Null));
            let bound = strings_of(op.get("bound"));
            match fields::input_layers(&mut root, &bound) {
                Some(layers) => json!({ "element": layers.element, "replaced": layers.replaced }),
                None => Value::Null,
            }
        }
        "numberInput" => {
            let mut root = element_of(op.get("element").unwrap_or(&Value::Null));
            let input = op
                .get("input")
                .and_then(Value::as_object)
                .and_then(|input| {
                    input.get("element").and_then(Value::as_str).map(|element| {
                        fields::InputLayers {
                            element: element.to_owned(),
                            replaced: Vec::new(),
                        }
                    })
                });
            let range: Option<RangeModel> =
                op.get("range")
                    .filter(|range| range.is_object())
                    .map(|range| RangeModel {
                        min: range.get("min").map(js_string_value).unwrap_or(f64::NAN),
                        max: range.get("max").map(js_string_value).unwrap_or(f64::NAN),
                        step: f64::NAN,
                        default: f64::NAN,
                    });
            fields::number_input(&mut root, input.as_ref(), range.as_ref());
            serialize_element(&root)
        }
        "blockRoot" => {
            let mut root = element_of(op.get("element").unwrap_or(&Value::Null));
            fields::block_root(
                op.get("kind").and_then(Value::as_str).unwrap_or_default(),
                &mut root,
            );
            serialize_element(&root)
        }
        "freePlacedParts" => {
            let mut root = element_of(op.get("element").unwrap_or(&Value::Null));
            let parts = pairs_of(op.get("parts"));
            fields::free_placed_parts(
                op.get("kind").and_then(Value::as_str).unwrap_or_default(),
                &mut root,
                &parts,
            );
            serialize_element(&root)
        }
        "shaderLayer" => {
            let element = element_of(op.get("element").unwrap_or(&Value::Null));
            let preset = op.get("preset").map(|preset| js_value(Some(preset)));
            let class_name = op
                .get("className")
                .and_then(Value::as_str)
                .unwrap_or_default();
            match shader_layer(&element, class_name, preset.as_ref()) {
                Some(layer) => json!({
                    "preset": js_to_value(&layer.preset),
                    "className": layer.class_name,
                    "positioned": layer.positioned
                }),
                None => Value::Null,
            }
        }
        "shaderElements" => {
            let tree = component_element(op.get("tree").unwrap_or(&Value::Null));
            let names: Vec<Value> = shader_elements(&ComponentNode::Element(Box::new(tree)))
                .into_iter()
                .map(|element| json!(element.class_name))
                .collect();
            json!(names)
        }
        "shaderCSS" => {
            let tree = component_element(op.get("tree").unwrap_or(&Value::Null));
            json!(shader_css(&tree))
        }
        "componentTree" => {
            let node = element_of(op.get("element").unwrap_or(&Value::Null));
            let mut labels = TreeLabels::default();
            let pairs = |value: Option<&Value>| -> Vec<(String, String)> { pairs_of(value) };
            labels.parts = pairs(op.get("parts")).into_iter().collect();
            labels.classes = pairs(op.get("classes")).into_iter().collect();
            labels.texts = pairs(op.get("texts")).into_iter().collect();
            labels.shown_by = pairs(op.get("shownBy")).into_iter().collect();
            labels.slot_of = pairs(op.get("slotOf")).into_iter().collect();
            labels.layer_ids = pairs(op.get("layerIds")).into_iter().collect();
            if let Some(Value::Array(items)) = op.get("repeated") {
                for item in items {
                    let Some(Value::Array(pair)) = Some(item) else {
                        continue;
                    };
                    let (Some(Value::String(key)), Some(part)) = (pair.first(), pair.get(1)) else {
                        continue;
                    };
                    let (Some(part), Some(value)) = (
                        part.get("part").and_then(Value::as_str),
                        part.get("value").and_then(Value::as_str),
                    ) else {
                        continue;
                    };
                    labels.repeated.insert(
                        key.clone(),
                        dom_css_components::repeats::RepeatedPart {
                            part: part.to_owned(),
                            value: value.to_owned(),
                        },
                    );
                }
            }
            if let Some(Value::Array(items)) = op.get("used") {
                for item in items {
                    let Some(Value::Array(pair)) = Some(item) else {
                        continue;
                    };
                    let (Some(Value::String(key)), Some(layer)) = (pair.first(), pair.get(1))
                    else {
                        continue;
                    };
                    let used = match layer.get("type").and_then(Value::as_str) {
                        Some("icon") => dom_css_components::model_types::UsedLayer::Icon(
                            dom_css_components::model_types::IconReference {
                                layer_id: None,
                                icon: layer
                                    .get("icon")
                                    .and_then(Value::as_str)
                                    .unwrap_or_default()
                                    .to_owned(),
                                class_name: String::new(),
                            },
                        ),
                        Some("reference") => dom_css_components::model_types::UsedLayer::Reference(
                            dom_css_components::model_types::ComponentReference {
                                layer_id: None,
                                component: layer
                                    .get("component")
                                    .and_then(Value::as_str)
                                    .unwrap_or_default()
                                    .to_owned(),
                                class_name: String::new(),
                                props: Vec::new(),
                                model: None,
                            },
                        ),
                        _ => continue,
                    };
                    labels.used.insert(key.clone(), used);
                }
            }
            if let Some(input) = op.get("input").and_then(Value::as_object)
                && let Some(element) = input.get("element").and_then(Value::as_str)
            {
                labels.input = Some(dom_css_components::fields::InputLayers {
                    element: element.to_owned(),
                    replaced: strings_of(input.get("replaced")),
                });
            }
            let tree = component_tree(&node, &labels, &[]);
            component_element_json(&tree)
        }
        "componentClasses" => {
            let styles = op.get("styles").unwrap_or(&Value::Null);
            let mut component = stub_component(op.get("tree").unwrap_or(&Value::Null));
            component.styles.name = styles
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned();
            component.styles.rest_id = styles
                .get("restId")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned();
            component.styles.root = element_of(styles.get("root").unwrap_or(&Value::Null));
            let styling = op.get("styling").and_then(Value::as_str).unwrap_or("css");
            let classes = component_classes(&component, styling);
            let mut names: Vec<String> =
                dom_css_states::names::layer_class_names(&component.styles)
                    .into_iter()
                    .map(|(_, class_name)| class_name)
                    .collect();
            for element in shader_elements_of(&component.tree) {
                if let Some(shader) = &element.shader {
                    names.push(shader.class_name.clone());
                }
            }
            let mut out = Map::new();
            for name in names {
                let resolved = classes.get(&name).cloned().unwrap_or_else(|| name.clone());
                out.insert(name, json!(resolved));
            }
            Value::Object(out)
        }
        "isIconPackage" => json!(is_icon_package(
            op.get("value").and_then(Value::as_str).unwrap_or_default()
        )),
        "iconPackagesFor" => json!(icon_packages_for(
            op.get("framework")
                .and_then(Value::as_str)
                .unwrap_or_default()
        )),
        "iconDrawing" => match icon_drawing(
            op.get("icon").and_then(Value::as_str).unwrap_or_default(),
            op.get("iconPackage")
                .and_then(Value::as_str)
                .unwrap_or_default(),
            op.get("framework")
                .and_then(Value::as_str)
                .unwrap_or_default(),
        ) {
            Some(drawing) => icon_drawing_json(&drawing),
            None => Value::Null,
        },
        "iconNamer" => {
            let spec = op.get("model").cloned().unwrap_or(Value::Null);
            let mut model = stub_component(&Value::Null);
            model.name = spec
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned();
            model.tree = match spec.get("tree") {
                Some(tree) => match component_node_spec(tree) {
                    ComponentNode::Element(element) => *element,
                    _ => component_element(&Value::Null),
                },
                None => component_element(&Value::Null),
            };
            if let Some(item) = spec.get("itemName").and_then(Value::as_str) {
                let mut item_model = stub_component(&Value::Null);
                item_model.name = item.to_owned();
                model.item = Some(Box::new(item_model));
            }
            let reserved: Vec<String> = strings_of(op.get("reserved"));
            let reserved: Vec<&str> = reserved.iter().map(String::as_str).collect();
            let mut namer = IconNamer::new(&model, &reserved);
            let drawings: Vec<Value> = op
                .get("drawings")
                .and_then(Value::as_array)
                .map(|drawings| {
                    drawings
                        .iter()
                        .filter_map(|drawing| {
                            let drawing = icon_drawing_of(drawing)?;
                            Some(icon_drawing_json(&namer.name(&drawing)))
                        })
                        .collect()
                })
                .unwrap_or_default();
            json!(drawings)
        }
        "iconImportDeclarations" => {
            let imports: Vec<IconImport> = op
                .get("imports")
                .and_then(Value::as_array)
                .map(|imports| {
                    imports
                        .iter()
                        .filter_map(|entry| icon_import_of(Some(entry)))
                        .collect()
                })
                .unwrap_or_default();
            json!(icon_import_declarations(&imports))
        }
        "drawingImports" => {
            let imports: Vec<Value> = op
                .get("drawing")
                .and_then(icon_drawing_of)
                .map(|drawing| {
                    drawing_imports(&drawing)
                        .iter()
                        .map(icon_import_json)
                        .collect()
                })
                .unwrap_or_default();
            json!(imports)
        }
        "isPlacement" => json!(is_placement(
            op.get("property")
                .and_then(Value::as_str)
                .unwrap_or_default()
        )),
        "placementOnly" => {
            let mut element = element_of(op.get("element").unwrap_or(&Value::Null));
            placement_only(&mut element);
            serialize_element(&element)
        }
        "textOf" => json!(text_of(&node_of(op.get("node").unwrap_or(&Value::Null)))),
        "slugValues" => {
            let labels: Vec<String> = op
                .get("labels")
                .and_then(Value::as_array)
                .map(|labels| {
                    labels
                        .iter()
                        .filter_map(|label| label.as_str().map(str::to_owned))
                        .collect()
                })
                .unwrap_or_default();
            json!(slug_values(&labels))
        }
        "tabParts" => {
            let root = element_of(op.get("element").unwrap_or(&Value::Null));
            let index = element_index(&root);
            let mut parts = HashMap::new();
            for (key, part) in pairs_of(op.get("parts")) {
                if index.contains_key(&key) {
                    parts.insert(key, part);
                }
            }
            let variant_options: Vec<String> = op
                .get("variantOptions")
                .and_then(Value::as_array)
                .map(|items| {
                    items
                        .iter()
                        .filter_map(|item| item.as_str().map(str::to_owned))
                        .collect()
                })
                .unwrap_or_default();
            let (repeated, choice) = tab_parts(&root, &parts, &variant_options);
            json!({
                "repeated": repeated
                    .iter()
                    .map(|(key, part)| json!([key, { "part": part.part, "value": part.value }]))
                    .collect::<Vec<_>>(),
                "choice": choice.map(|choice| json!({ "options": choice.options, "default": choice.default })),
            })
        }
        "activeTriggers" => {
            let mut root = element_of(op.get("element").unwrap_or(&Value::Null));
            let repeated: Vec<(String, RepeatedPart)> = op
                .get("repeated")
                .and_then(Value::as_array)
                .map(|items| {
                    items
                        .iter()
                        .filter_map(|item| {
                            let Value::Array(pair) = item else {
                                return None;
                            };
                            let key = pair.first()?.as_str()?.to_owned();
                            let part = pair.get(1)?;
                            Some((
                                key,
                                RepeatedPart {
                                    part: part.get("part")?.as_str()?.to_owned(),
                                    value: part.get("value")?.as_str()?.to_owned(),
                                },
                            ))
                        })
                        .collect()
                })
                .unwrap_or_default();
            active_triggers(&mut root, &repeated);
            serialize_element(&root)
        }
        _ => return Ok(json!({ "error": "invalid script" }).to_string()),
    };
    Ok(out.to_string())
}

#[allow(dead_code)]
fn choice_of(choice: &ChoiceModel) -> Value {
    json!({ "options": choice.options, "default": choice.default })
}

#[allow(dead_code)]
fn element_at_key<'a>(root: &'a StateElement, key: &str) -> Option<&'a StateElement> {
    element_at(root, key)
}
