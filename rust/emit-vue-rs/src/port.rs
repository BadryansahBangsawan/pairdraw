//! The Rust port of `packages/emit/src/vue.ts`: the template node builders and the printers
//! (`printTemplate`, `componentElements`, `printComponent`), whose scripts and expressions run
//! `rust/shared/esrap` through `rust/shared/emit`. The builders keep a value as given, and a
//! missing optional argument as JavaScript does.

#![forbid(unsafe_code)]

use serde_json::{Value, json};

use crate::js;

/// A parameter default: `undefined`, passed or left out, takes `fallback`; `null` stays.
fn or_default(value: Value, fallback: Value) -> Value {
    if js::is_undefined(&value) {
        fallback
    } else {
        value
    }
}

/// Port of `printTemplate` (`packages/emit/src/vue.ts:118`).
pub fn print_template(node: serde_json::Value) -> Result<String, String> {
    emit::vue::print_template(&node)
}

/// Port of `componentElements` (`packages/emit/src/vue.ts:149`).
pub fn component_elements(node: serde_json::Value) -> Result<serde_json::Value, String> {
    Ok(serde_json::Value::Array(emit::vue::component_elements(
        &node,
    )?))
}

/// Port of `printComponent` (`packages/emit/src/vue.ts:163`).
pub fn print_component(node: serde_json::Value) -> Result<String, String> {
    emit::vue::print_component(&node)
}

/// Port of `attribute` (`packages/emit/src/vue.ts:48`).
pub fn attribute(name: String, value: String) -> Result<serde_json::Value, String> {
    Ok(json!({ "type": "static", "name": name, "value": value }))
}

/// Port of `bound` (`packages/emit/src/vue.ts:54`).
pub fn bound(name: String, expression: serde_json::Value) -> Result<serde_json::Value, String> {
    Ok(json!({ "type": "bound", "name": name, "expression": expression }))
}

/// Port of `model` (`packages/emit/src/vue.ts:60`).
pub fn model(
    expression: serde_json::Value,
    argument: serde_json::Value,
) -> Result<serde_json::Value, String> {
    Ok(json!({ "type": "model", "argument": argument, "expression": expression }))
}

/// Port of `renderIf` (`packages/emit/src/vue.ts:66`).
pub fn render_if(expression: serde_json::Value) -> Result<serde_json::Value, String> {
    Ok(json!({ "type": "if", "expression": expression }))
}

/// Port of `spread` (`packages/emit/src/vue.ts:68`).
pub fn spread(expression: serde_json::Value) -> Result<serde_json::Value, String> {
    Ok(json!({ "type": "spread", "expression": expression }))
}

/// Port of `element` (`packages/emit/src/vue.ts:70`).
pub fn element(
    tag: String,
    attributes: serde_json::Value,
    children: serde_json::Value,
) -> Result<serde_json::Value, String> {
    Ok(json!({
        "type": "element",
        "tag": tag,
        "attributes": or_default(attributes, json!([])),
        "children": or_default(children, json!([]))
    }))
}

/// Port of `text` (`packages/emit/src/vue.ts:76`).
pub fn text(value: String) -> Result<serde_json::Value, String> {
    Ok(json!({ "type": "text", "value": value }))
}

/// Port of `interpolation` (`packages/emit/src/vue.ts:78`).
pub fn interpolation(expression: serde_json::Value) -> Result<serde_json::Value, String> {
    Ok(json!({ "type": "interpolation", "expression": expression }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn element_defaults_only_undefined_lists() {
        let node = element("p".into(), js::undefined(), Value::Null).unwrap();
        assert_eq!(node["attributes"], json!([]));
        assert_eq!(node["children"], Value::Null);
    }

    #[test]
    fn model_keeps_a_missing_argument_undefined() {
        let node = model(json!({ "type": "Identifier" }), js::undefined()).unwrap();
        assert!(js::is_undefined(&node["argument"]));
        assert_eq!(node["type"], "model");
    }
}
