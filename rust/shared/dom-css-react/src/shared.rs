//! `react/shared.ts`: what a component's markup uses, and its class and drawing helpers.

use std::collections::HashMap;

use dom_css_components::icons::{IconImport, IconNamer};
use dom_css_components::model_types::{ComponentModel, ComponentNode};
use dom_css_components::repeats::ChoiceModel;
use emit::{estree as es, jsx};
use serde_json::{Value, json};

/// What a component's markup uses, which its module imports.
pub struct MarkupUses {
    pub component: ComponentModel,
    pub kind: String,
    pub choice: Option<ChoiceModel>,
    /// Other generated components, in first-use order.
    pub components: Vec<String>,
    /// Whether an icon is drawn by Iconify.
    pub icons: bool,
    /// The package icons come from, and what the icons drawn from it import.
    pub icon_package: String,
    pub icon_imports: Vec<IconImport>,
    /// Names an icon's imports apart from the component's other names.
    pub namer: IconNamer,
    /// How the component is styled, and the class each readable class stands for under Tailwind.
    pub styling: String,
    pub classes: HashMap<String, String>,
    /// Effects of the `shaders` library its layers fill with, in first-use order.
    pub shaders: Vec<String>,
}

impl MarkupUses {
    /// A layer's class as the component is styled: its CSS module class, or its utilities.
    pub fn class_of(&self, class_name: &str) -> Value {
        if self.styling == "css" {
            module_class(class_name)
        } else {
            es::string(
                self.classes
                    .get(class_name)
                    .cloned()
                    .unwrap_or_else(|| class_name.to_owned()),
            )
        }
    }

    /// Records a component the markup uses.
    pub fn use_component(&mut self, name: &str) {
        if !self.components.iter().any(|used| used == name) {
            self.components.push(name.to_owned());
        }
    }

    /// Records a shader effect the markup draws.
    pub fn use_shader(&mut self, kind: &str) {
        if !self.shaders.iter().any(|used| used == kind) {
            self.shaders.push(kind.to_owned());
        }
    }
}

/// `styles.thumb`, or `styles['switch-thumb']` for a class that isn't an identifier.
pub fn module_class(class_name: &str) -> Value {
    let plain = es::is_identifier_name(class_name);
    let property = if plain {
        es::identifier(class_name)
    } else {
        es::string(class_name.to_owned())
    };
    json!({
        "type": "MemberExpression",
        "object": es::identifier("styles"),
        "property": property,
        "computed": !plain,
        "optional": false
    })
}

/// `jsx.attribute(name, jsx.container(es.number(value)))`.
pub fn numeric(name: &str, value: f64) -> Result<Value, String> {
    let number = es::number(value)?;
    Ok(jsx::attribute(name, Some(jsx::container(number))))
}

/// A `className` value: a plain string as an attribute string, anything else in braces.
pub fn class_value(value: Value) -> Value {
    match &value {
        Value::Object(object)
            if object.get("type").and_then(Value::as_str) == Some("Literal")
                && object.get("value").is_some_and(Value::is_string) =>
        {
            jsx::string_value(
                object
                    .get("value")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_owned(),
            )
        }
        _ => jsx::container(value),
    }
}

/// Marks a JSX element with the layer it draws, for `element_layers`.
const LAYER_KEY: &str = "$layer";

/// `element`, recorded as drawing `layer_id`, so code can link back to that layer.
pub fn drawing(mut element: Value, layer_id: Option<&str>, _uses: &MarkupUses) -> Value {
    if let (Some(layer_id), Value::Object(object)) = (layer_id, &mut element) {
        object.insert(LAYER_KEY.to_owned(), Value::String(layer_id.to_owned()));
    }
    element
}

/// The layer of each JSX element in `program`, in the order the elements open.
pub fn element_layers(program: &Value) -> Vec<Option<String>> {
    let mut found = Vec::new();
    visit(program, &mut found);
    found
}

fn visit(value: &Value, found: &mut Vec<Option<String>>) {
    match value {
        Value::Array(items) => {
            for item in items {
                visit(item, found);
            }
        }
        Value::Object(object) => {
            let node_type = object.get("type").and_then(Value::as_str);
            if node_type.is_some() {
                let is_element = node_type == Some("JSXElement");
                if is_element {
                    let layer = object
                        .get(LAYER_KEY)
                        .and_then(Value::as_str)
                        .map(str::to_owned);
                    found.push(layer);
                }
            }
            for item in object.values() {
                visit(item, found);
            }
        }
        _ => {}
    }
}

/// The drawing without the marker `drawing` leaves on its JSX elements, as the TypeScript
/// WeakMap keeps it out of the AST.
pub fn without_layer_markers(value: &Value) -> Value {
    match value {
        Value::Array(items) => Value::Array(items.iter().map(without_layer_markers).collect()),
        Value::Object(object) => Value::Object(
            object
                .iter()
                .filter(|(key, _)| key.as_str() != LAYER_KEY)
                .map(|(key, value)| (key.clone(), without_layer_markers(value)))
                .collect(),
        ),
        other => other.clone(),
    }
}

/// Whether a node's part makes it draw as a native button.
pub fn is_native_button(
    node: &dom_css_components::model_types::ComponentElement,
    kind: &str,
) -> bool {
    if kind == "button" && node.part.as_deref() == Some("root") {
        return true;
    }
    kind == "numberField"
        && node
            .part
            .as_ref()
            .is_some_and(|part| crate::fields::STEPS.iter().any(|(name, _, _)| name == part))
}

/// A markup node as a `ComponentNode`, which references and icons carry too.
pub fn node_is_element(node: &ComponentNode) -> bool {
    matches!(node, ComponentNode::Element(_))
}
