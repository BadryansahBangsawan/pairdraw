//! `components/tree.ts`: a layer of the rest variant as the generated markup's element.

use crate::fields::InputLayers;
use crate::model_types::{ComponentBinding, ComponentElement, ComponentNode, UsedLayer};
use crate::repeats::RepeatedPart;
use crate::shaders::shader_layer;
use dom_css_states::layers::{StateElement, StateNode};
use js_value::JsValue;
use std::collections::HashMap;

/// What each layer of the rest variant is to the component.
#[derive(Default)]
pub struct TreeLabels {
    pub parts: HashMap<String, String>,
    pub classes: HashMap<String, String>,
    pub texts: HashMap<String, String>,
    pub used: HashMap<String, UsedLayer>,
    pub repeated: HashMap<String, RepeatedPart>,
    pub input: Option<InputLayers>,
    pub shown_by: HashMap<String, String>,
    pub slot_of: HashMap<String, String>,
    pub shaders: HashMap<String, JsValue>,
    pub layer_ids: HashMap<String, String>,
}

impl TreeLabels {
    fn layer_id(&self, element: &StateElement) -> Option<String> {
        self.layer_ids.get(&element.key).cloned()
    }
}

/// The element a layer draws, its children as text, props, inputs or uses.
pub fn component_tree(
    node: &StateElement,
    labels: &TreeLabels,
    bindings: &[ComponentBinding],
) -> ComponentElement {
    let repeated = labels.repeated.get(&node.key);
    let layer_id = labels.layer_id(node);
    let part = repeated
        .map(|repeated| repeated.part.clone())
        .or_else(|| labels.parts.get(&node.key).cloned());
    let text = labels.texts.get(&node.key);
    let class_name = labels.classes.get(&node.key).cloned().unwrap_or_default();
    let children = match text {
        Some(name) => vec![ComponentNode::TextProp(name.clone())],
        None => node
            .children
            .iter()
            .flat_map(|child| match child {
                StateNode::Text(value) => vec![ComponentNode::Text(value.clone())],
                StateNode::Element(child) => child_node(child, labels),
            })
            .collect(),
    };
    ComponentElement {
        part: part.clone(),
        tag: node.tag_name.clone(),
        class_name: class_name.clone(),
        attrs: node.attrs.clone(),
        bindings: if part.as_deref() == Some("root") {
            bindings.to_vec()
        } else {
            Vec::new()
        },
        shown_by: labels.shown_by.get(&node.key).cloned(),
        slot: labels.slot_of.get(&node.key).cloned(),
        layer_id,
        value: repeated.map(|repeated| repeated.value.clone()),
        shader: shader_layer(node, &class_name, labels.shaders.get(&node.key)),
        children,
    }
}

fn child_node(element: &StateElement, labels: &TreeLabels) -> Vec<ComponentNode> {
    let class_name = labels
        .classes
        .get(&element.key)
        .cloned()
        .unwrap_or_default();
    let layer_id = labels.layer_id(element);
    if labels
        .input
        .as_ref()
        .is_some_and(|input| input.element == element.key)
    {
        return vec![ComponentNode::Input {
            class_name,
            layer_id,
        }];
    }
    if labels
        .input
        .as_ref()
        .is_some_and(|input| input.replaced.contains(&element.key))
    {
        return Vec::new();
    }
    match labels.used.get(&element.key) {
        None => vec![ComponentNode::Element(Box::new(component_tree(
            element,
            labels,
            &[],
        )))],
        Some(used) => vec![match used {
            UsedLayer::Reference(reference) => {
                let mut reference = reference.clone();
                reference.class_name = class_name;
                reference.layer_id = layer_id;
                ComponentNode::Reference(Box::new(reference))
            }
            UsedLayer::Icon(icon) => {
                let mut icon = icon.clone();
                icon.class_name = class_name;
                icon.layer_id = layer_id;
                ComponentNode::Icon(Box::new(icon))
            }
        }],
    }
}
