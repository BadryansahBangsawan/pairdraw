//! The Rust side of `react.ts`: a component model spec in, the React generator's results out.

#![forbid(unsafe_code)]

use dom_css_components::fields::{RangeModel, TextModel};
use dom_css_components::model_types::{
    ComponentBinding, ComponentElement, ComponentModel, ComponentNode, ComponentReference,
    IconReference, ReferenceProp, ShaderLayer, VariantProp,
};
use dom_css_components::properties::{BooleanProp, SlotProp, TextProp};
use dom_css_components::repeats::ChoiceModel;
use dom_css_react::fields::{input_element, kind_parameters, part_attributes, prepend};
use dom_css_react::index::{ComponentGeneratorOptions, react_component, uses_for};
use dom_css_react::props::{parameters, props_type, react_import, value_arg};
use dom_css_react::shared::{drawing, element_layers, without_layer_markers};
use dom_css_states::layers::{StateElement, StateNode};
use dom_css_states::model::StateRule;
use emit::estree as es;
use indexmap::IndexMap;
use js_value::{JsValue, from_json as js_from_json};
use serde_json::{Map, Value, json};

fn string_field(value: &Value, key: &str) -> String {
    value
        .get(key)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned()
}

/// Option values: a `null` option keeps its place as `NULL_UNION_OPTION`.
fn options_of(value: Option<&Value>) -> Vec<String> {
    let Some(Value::Array(items)) = value else {
        return Vec::new();
    };
    items
        .iter()
        .map(|item| match item {
            Value::String(text) => text.clone(),
            Value::Null => emit::estree::NULL_UNION_OPTION.to_owned(),
            _ => String::new(),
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

fn number_field(value: &Value, key: &str) -> Option<f64> {
    value.get(key).and_then(Value::as_f64)
}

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

fn js_value(value: Option<&Value>) -> JsValue {
    let Some(value) = value else {
        return JsValue::Undefined;
    };
    let text = serde_json::to_string(value).unwrap_or_else(|_| "null".into());
    js_json::parse(&text.encode_utf16().collect::<Vec<_>>())
        .and_then(|json| js_from_json(&json).ok())
        .unwrap_or(JsValue::Undefined)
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
    StateRule {
        conditions: js_from_json(&parsed).unwrap_or(JsValue::Array(vec![])),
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

fn state_element_of(value: &Value) -> StateElement {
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
        attrs: style_of(object.and_then(|object| object.get("attrs"))),
        base: style_of(object.and_then(|object| object.get("base"))),
        rules: vec![],
        children: vec![],
    };
    if let Some(Value::Array(rules)) = object.and_then(|object| object.get("rules")) {
        element.rules = rules.iter().map(rule_of).collect();
    }
    if let Some(Value::Array(children)) = object.and_then(|object| object.get("children")) {
        element.children = children
            .iter()
            .map(|child| match child {
                Value::String(text) => StateNode::Text(text.clone()),
                other => StateNode::Element(Box::new(state_element_of(other))),
            })
            .collect();
    }
    element
}

fn binding_of(value: &Value) -> Option<ComponentBinding> {
    let kind = value.get("type").and_then(Value::as_str)?;
    Some(match kind {
        "model" => ComponentBinding::Model {
            name: string_field(value, "name"),
        },
        "modelProp" => ComponentBinding::ModelProp {
            name: string_field(value, "name"),
            attribute: string_field(value, "attribute"),
        },
        "value" => ComponentBinding::Value,
        "disabled" => ComponentBinding::Disabled,
        "prop" => {
            let prop = value.get("prop").cloned().unwrap_or(Value::Null);
            ComponentBinding::Prop {
                prop: VariantProp {
                    name: string_field(&prop, "name"),
                    property: string_field(&prop, "property"),
                    options: strings_of(prop.get("options")),
                    default: string_field(&prop, "default"),
                },
                attribute: string_field(value, "attribute"),
            }
        }
        _ => return None,
    })
}

fn shader_of(value: &Value) -> ShaderLayer {
    ShaderLayer {
        preset: js_value(value.get("preset")),
        class_name: string_field(value, "className"),
        positioned: value
            .get("positioned")
            .and_then(Value::as_bool)
            .unwrap_or(false),
    }
}

fn component_element_of(value: &Value) -> ComponentElement {
    let children = value
        .get("children")
        .and_then(Value::as_array)
        .map(|children| children.iter().map(component_node_of).collect())
        .unwrap_or_default();
    ComponentElement {
        part: value.get("part").and_then(Value::as_str).map(str::to_owned),
        tag: {
            let tag = string_field(value, "tag");
            if tag.is_empty() { "div".into() } else { tag }
        },
        class_name: string_field(value, "className"),
        attrs: style_of(value.get("attrs")),
        bindings: value
            .get("bindings")
            .and_then(Value::as_array)
            .map(|bindings| bindings.iter().filter_map(binding_of).collect())
            .unwrap_or_default(),
        shown_by: value
            .get("shownBy")
            .and_then(Value::as_str)
            .map(str::to_owned),
        slot: value.get("slot").and_then(Value::as_str).map(str::to_owned),
        layer_id: value
            .get("layerId")
            .and_then(Value::as_str)
            .map(str::to_owned),
        value: value
            .get("value")
            .and_then(Value::as_str)
            .map(str::to_owned),
        shader: value.get("shader").map(shader_of),
        children,
    }
}

fn component_node_of(value: &Value) -> ComponentNode {
    let layer_id = || {
        value
            .get("layerId")
            .and_then(Value::as_str)
            .map(str::to_owned)
    };
    match value.get("type").and_then(Value::as_str) {
        Some("text") => ComponentNode::Text(string_field(value, "value")),
        Some("textProp") => ComponentNode::TextProp(string_field(value, "name")),
        Some("input") => ComponentNode::Input {
            class_name: string_field(value, "className"),
            layer_id: layer_id(),
        },
        Some("reference") => ComponentNode::Reference(Box::new(ComponentReference {
            layer_id: layer_id(),
            component: string_field(value, "component"),
            class_name: string_field(value, "className"),
            props: value
                .get("props")
                .and_then(Value::as_array)
                .map(|props| {
                    props
                        .iter()
                        .map(|prop| ReferenceProp {
                            name: string_field(prop, "name"),
                            value: js_value(prop.get("value")),
                        })
                        .collect()
                })
                .unwrap_or_default(),
            model: value
                .get("model")
                .and_then(Value::as_str)
                .map(str::to_owned),
        })),
        Some("icon") => ComponentNode::Icon(Box::new(IconReference {
            layer_id: layer_id(),
            icon: string_field(value, "icon"),
            class_name: string_field(value, "className"),
        })),
        _ => ComponentNode::Element(Box::new(component_element_of(value))),
    }
}

fn choice_of(value: &Value) -> ChoiceModel {
    ChoiceModel {
        options: options_of(value.get("options")),
        default: value
            .get("default")
            .and_then(Value::as_str)
            .map(str::to_owned),
    }
}

fn range_of(value: &Value) -> Option<RangeModel> {
    Some(RangeModel {
        min: number_field(value, "min")?,
        max: number_field(value, "max")?,
        step: number_field(value, "step")?,
        default: number_field(value, "default")?,
    })
}

fn text_model_of(value: &Value) -> TextModel {
    TextModel {
        default: string_field(value, "default"),
        placeholder: value
            .get("placeholder")
            .and_then(Value::as_str)
            .map(str::to_owned),
    }
}

/// The `ComponentModel` a serialized model spec stands for.
fn model_of(value: Option<&Value>) -> ComponentModel {
    let spec = value.cloned().unwrap_or(Value::Null);
    let styles = spec.get("styles").cloned().unwrap_or(Value::Null);
    ComponentModel {
        name: string_field(&spec, "name"),
        kind: {
            let kind = string_field(&spec, "kind");
            if kind.is_empty() {
                "plain".into()
            } else {
                kind
            }
        },
        styles: dom_css_states::model::StateStyles {
            name: string_field(&styles, "name"),
            rest_id: string_field(&styles, "restId"),
            root: state_element_of(styles.get("root").unwrap_or(&Value::Null)),
        },
        tree: component_element_of(spec.get("tree").unwrap_or(&Value::Null)),
        model: spec.get("model").and_then(Value::as_str).map(str::to_owned),
        choice: spec
            .get("choice")
            .filter(|value| value.is_object())
            .map(choice_of),
        range: spec.get("range").and_then(range_of),
        text: spec
            .get("text")
            .filter(|value| value.is_object())
            .map(text_model_of),
        value_prop: spec
            .get("valueProp")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        item: spec
            .get("item")
            .filter(|value| value.is_object())
            .map(|item| Box::new(model_of(Some(item)))),
        disabled: spec
            .get("disabled")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        props: spec
            .get("props")
            .and_then(Value::as_array)
            .map(|props| {
                props
                    .iter()
                    .map(|prop| VariantProp {
                        name: string_field(prop, "name"),
                        property: string_field(prop, "property"),
                        options: options_of(prop.get("options")),
                        default: string_field(prop, "default"),
                    })
                    .collect()
            })
            .unwrap_or_default(),
        texts: spec
            .get("texts")
            .and_then(Value::as_array)
            .map(|texts| {
                texts
                    .iter()
                    .map(|text| TextProp {
                        name: string_field(text, "name"),
                        id: string_field(text, "id"),
                        property: string_field(text, "property"),
                        default: string_field(text, "default"),
                    })
                    .collect()
            })
            .unwrap_or_default(),
        booleans: spec
            .get("booleans")
            .and_then(Value::as_array)
            .map(|booleans| {
                booleans
                    .iter()
                    .map(|prop| BooleanProp {
                        name: string_field(prop, "name"),
                        id: string_field(prop, "id"),
                        property: string_field(prop, "property"),
                        default: prop
                            .get("default")
                            .and_then(Value::as_bool)
                            .unwrap_or(false),
                    })
                    .collect()
            })
            .unwrap_or_default(),
        slots: spec
            .get("slots")
            .and_then(Value::as_array)
            .map(|slots| {
                slots
                    .iter()
                    .map(|slot| SlotProp {
                        name: string_field(slot, "name"),
                        id: string_field(slot, "id"),
                        property: string_field(slot, "property"),
                    })
                    .collect()
            })
            .unwrap_or_default(),
        args: js_value(spec.get("args")),
    }
}

fn parameters_json(params: &[dom_css_react::fields::Parameter]) -> Value {
    Value::Array(
        params
            .iter()
            .map(|param| {
                let mut object = Map::new();
                object.insert("name".into(), json!(param.name));
                if let Some(default) = &param.default {
                    object.insert("default".into(), default.clone());
                }
                Value::Object(object)
            })
            .collect(),
    )
}

fn error_text(error: String) -> String {
    json!({ "error": error }).to_string()
}

/// A JSON value as JavaScript writes it: `JSON.parse` loses the same integer precision and
/// `JSON.stringify` spells numbers the same way.
fn js_roundtrip(value: &Value) -> String {
    let text = serde_json::to_string(value).unwrap_or_else(|_| "null".into());
    js_json::parse(&text.encode_utf16().collect::<Vec<_>>())
        .map(|json| String::from_utf16_lossy(&js_json::stringify(&json)))
        .unwrap_or_else(|| text)
}

/// `runReactScript`: one op per script.
pub fn run_react_script(script: String) -> Result<String, String> {
    let Ok(Value::Object(op)) = serde_json::from_str::<Value>(&script) else {
        return Ok(error_text("invalid script".into()));
    };
    let name = op.get("op").and_then(Value::as_str).unwrap_or_default();
    let model = model_of(op.get("model"));
    let styling = op
        .get("styling")
        .and_then(Value::as_str)
        .unwrap_or("css")
        .to_owned();
    let icons = op
        .get("icons")
        .and_then(Value::as_str)
        .unwrap_or("iconify")
        .to_owned();
    let out = (|| -> Result<Value, String> {
        match name {
            "kindParameters" => Ok(parameters_json(&kind_parameters(&model)?)),
            "propsType" => props_type(&model),
            "parameters" => parameters(&model),
            "valueArg" => {
                let (value_arg, value_list) = value_arg(&model.kind, model.model.as_deref());
                let mut object = Map::new();
                object.insert("valueArg".into(), json!(value_arg));
                if let Some(value_list) = value_list {
                    object.insert("valueList".into(), json!(value_list));
                }
                Ok(Value::Object(object))
            }
            "reactImport" => {
                let state = op.get("state").and_then(Value::as_bool).unwrap_or(false);
                let props = op.get("props").and_then(Value::as_bool).unwrap_or(false);
                let slots = op.get("slots").and_then(Value::as_bool).unwrap_or(false);
                Ok(Value::Array(react_import(state, props, slots)?))
            }
            "partAttributes" => {
                let uses = uses_for(&model, &styling, &icons);
                let node = component_element_of(op.get("node").unwrap_or(&Value::Null));
                Ok(Value::Array(part_attributes(&node, &uses)?))
            }
            "inputElement" => {
                let uses = uses_for(&model, &styling, &icons);
                let class_name = op
                    .get("className")
                    .and_then(Value::as_str)
                    .unwrap_or_default();
                let depth = op.get("depth").and_then(Value::as_f64).unwrap_or(1.0);
                input_element(class_name, &uses, depth)
            }
            "drawing" | "elementLayers" => {
                let uses = uses_for(&model, &styling, &icons);
                let nodes = op
                    .get("nodes")
                    .and_then(Value::as_array)
                    .cloned()
                    .unwrap_or_default();
                let layer_ids = op
                    .get("layerIds")
                    .and_then(Value::as_array)
                    .cloned()
                    .unwrap_or_default();
                let drawn: Vec<Value> = nodes
                    .iter()
                    .enumerate()
                    .map(|(index, node)| {
                        let layer = layer_ids
                            .get(index)
                            .and_then(Value::as_str)
                            .map(str::to_owned);
                        drawing(node.clone(), layer.as_deref(), &uses)
                    })
                    .collect();
                let program = es::array(Value::Array(drawn.clone()));
                let layers: Vec<Value> = element_layers(&program)
                    .into_iter()
                    .map(|layer| json!(layer))
                    .collect();
                Ok(json!({
                    "nodes": drawn.iter().map(without_layer_markers).collect::<Vec<_>>(),
                    "layers": layers
                }))
            }
            "prepend" => {
                let mut declaration = op.get("declaration").cloned().unwrap_or(Value::Null);
                let statements = op
                    .get("statements")
                    .and_then(Value::as_array)
                    .cloned()
                    .unwrap_or_default();
                prepend(&mut declaration, &statements);
                Ok(declaration)
            }
            "reactComponent" => {
                let options = ComponentGeneratorOptions {
                    styling: Some(styling.clone()),
                    icons: Some(icons.clone()),
                };
                let generated = react_component(&model, &options)?;
                let files: Vec<Value> = generated
                    .files
                    .iter()
                    .map(|file| {
                        let mut object = Map::new();
                        object.insert("path".into(), json!(file.path));
                        object.insert("content".into(), json!(file.content));
                        if let Some(layer_ids) = &file.layer_ids {
                            object.insert("layerIds".into(), json!(layer_ids));
                        }
                        Value::Object(object)
                    })
                    .collect();
                let mut out = Map::new();
                out.insert("files".into(), Value::Array(files));
                out.insert(
                    "entry".into(),
                    json!({ "path": generated.entry_path, "named": generated.entry_named }),
                );
                out.insert("valueArg".into(), json!(generated.value_arg));
                if let Some(value_list) = generated.value_list {
                    out.insert("valueList".into(), json!(value_list));
                }
                Ok(Value::Object(out))
            }
            _ => Err("invalid script".into()),
        }
    })();
    match out {
        Ok(value) => Ok(js_roundtrip(&value)),
        Err(error) => Ok(js_roundtrip(&json!({ "error": error }))),
    }
}
