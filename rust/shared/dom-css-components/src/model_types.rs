//! The `model.ts` and reference types a component's markup is built from.

use crate::fields::{RangeModel, TextModel};
use crate::repeats::ChoiceModel;
use dom_css_states::model::StateStyles;
use indexmap::IndexMap;
use js_value::JsValue;

#[derive(Clone, Debug, PartialEq)]
pub struct VariantProp {
    pub name: String,
    pub property: String,
    pub options: Vec<String>,
    pub default: String,
}

#[derive(Clone, Debug, PartialEq)]
pub enum ComponentBinding {
    Model {
        name: String,
    },
    Disabled,
    Value,
    Prop {
        prop: VariantProp,
        attribute: String,
    },
    ModelProp {
        name: String,
        attribute: String,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub struct ShaderLayer {
    pub preset: JsValue,
    pub class_name: String,
    pub positioned: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ComponentElement {
    pub part: Option<String>,
    pub tag: String,
    pub class_name: String,
    pub attrs: IndexMap<String, String>,
    pub bindings: Vec<ComponentBinding>,
    pub shown_by: Option<String>,
    pub slot: Option<String>,
    pub layer_id: Option<String>,
    pub value: Option<String>,
    pub shader: Option<ShaderLayer>,
    pub children: Vec<ComponentNode>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ReferenceProp {
    pub name: String,
    pub value: JsValue,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ComponentReference {
    pub layer_id: Option<String>,
    pub component: String,
    pub class_name: String,
    pub props: Vec<ReferenceProp>,
    pub model: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct IconReference {
    pub layer_id: Option<String>,
    pub icon: String,
    pub class_name: String,
}

#[derive(Clone, Debug, PartialEq)]
pub enum UsedLayer {
    Reference(ComponentReference),
    Icon(IconReference),
}

#[derive(Clone, Debug, PartialEq)]
pub enum ComponentNode {
    Element(Box<ComponentElement>),
    Text(String),
    TextProp(String),
    Input {
        class_name: String,
        layer_id: Option<String>,
    },
    Reference(Box<ComponentReference>),
    Icon(Box<IconReference>),
}

#[derive(Clone, Debug)]
pub struct ComponentModel {
    pub name: String,
    pub kind: String,
    pub styles: StateStyles,
    pub tree: ComponentElement,
    pub model: Option<String>,
    pub choice: Option<ChoiceModel>,
    pub range: Option<RangeModel>,
    pub text: Option<TextModel>,
    pub value_prop: bool,
    pub item: Option<Box<ComponentModel>>,
    pub disabled: bool,
    pub props: Vec<VariantProp>,
    pub texts: Vec<crate::properties::TextProp>,
    pub booleans: Vec<crate::properties::BooleanProp>,
    pub slots: Vec<crate::properties::SlotProp>,
    pub args: JsValue,
}

/// Whether a field's markup always draws its input.
pub fn draws_input(node: &ComponentElement) -> bool {
    node.children.iter().any(|child| match child {
        ComponentNode::Input { .. } => true,
        ComponentNode::Element(child) => child.slot.is_none() && draws_input(child),
        _ => false,
    })
}
