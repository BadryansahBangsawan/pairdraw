//! `react/props.ts`: a generated component's props type, its destructured parameters, and the
//! React names its module imports.

use dom_css_components::model_types::ComponentModel;
use emit::{estree as es, jsx};
use serde_json::{Value, json};

use crate::fields::{Parameter, kind_parameters};
use crate::radix::{default_of, qualified, radix};

/// The props of a group that fixes one choice at a time, without the `type` it fixes.
pub fn single_props(kind: &str) -> Option<&'static str> {
    match kind {
        "toggleGroup" => Some("ToggleGroupSingleProps"),
        "accordion" => Some("AccordionSingleProps"),
        _ => None,
    }
}

/// Props a kind declares itself, where no Radix root has them.
fn own_props(kind: &str) -> Option<&'static str> {
    match kind {
        "progress" => Some(
            "Omit<ComponentProps<typeof ProgressPrimitive.Root>, 'value'> & { value?: number }",
        ),
        "numberField" => Some(
            "Omit<ComponentProps<'div'>, 'defaultValue' | 'onChange'> & { defaultValue?: number; onValueChange?: (value: number) => void; disabled?: boolean }",
        ),
        "textField" => Some("ComponentProps<'input'>"),
        "textarea" => Some("ComponentProps<'textarea'>"),
        _ => None,
    }
}

/// The root's own props, or a single choice group's.
fn root_props_type(kind: &str, tag: &str) -> Result<Value, String> {
    if let Some(own) = own_props(kind) {
        return crate::parse_type(own);
    }
    // A component without a behaviour takes its root element's props.
    if kind == "plain" {
        return crate::parse_type(&format!("ComponentProps<'{tag}'>"));
    }
    let Some((namespace, parts)) = radix(kind) else {
        return crate::parse_type("ComponentProps<'button'>");
    };
    if let Some(single) = single_props(kind) {
        return crate::fill(
            &crate::parse_type("Omit<$Props, 'type'>")?,
            vec![("$Props", qualified(namespace, single))],
        );
    }
    let root = parts
        .iter()
        .find(|(part, _)| *part == "root")
        .map(|(_, component)| *component)
        .unwrap_or("Root");
    crate::fill(
        &crate::parse_type("ComponentProps<typeof $Root>")?,
        vec![("$Root", qualified(namespace, root))],
    )
}

/// The root's own props, extended with the component's variant props when it has any.
pub fn props_type(component: &ComponentModel) -> Result<Value, String> {
    let base = root_props_type(&component.kind, &component.tree.tag)?;
    if component.props.is_empty()
        && component.texts.is_empty()
        && component.booleans.is_empty()
        && component.slots.is_empty()
    {
        return Ok(base);
    }
    let mut entries: Vec<Value> = Vec::new();
    for prop in &component.props {
        entries.push(json!([prop.name, es::union_type(&prop.options), true]));
    }
    for text in &component.texts {
        entries.push(json!([text.name, crate::parse_type("string")?, true]));
    }
    for prop in &component.booleans {
        entries.push(json!([prop.name, crate::parse_type("boolean")?, true]));
    }
    for slot in &component.slots {
        entries.push(json!([slot.name, crate::parse_type("ReactNode")?, true]));
    }
    Ok(json!({
        "type": "TSIntersectionType",
        "types": [base, es::object_type(&Value::Array(entries))?]
    }))
}

/// `{ size = 'Small', label = 'Save', ...props }`: variant and text props with their defaults,
/// kept off the root, and the rest passed on.
pub fn parameters(component: &ComponentModel) -> Result<Value, String> {
    let mut own: Vec<Parameter> = kind_parameters(component)?;
    for prop in &component.props {
        own.push(Parameter {
            name: prop.name.clone(),
            default: Some(es::string(prop.default.clone())),
        });
    }
    for text in &component.texts {
        own.push(Parameter {
            name: text.name.clone(),
            default: Some(es::string(text.default.clone())),
        });
    }
    for prop in &component.booleans {
        own.push(Parameter {
            name: prop.name.clone(),
            default: Some(crate::parse_expression(if prop.default {
                "true"
            } else {
                "false"
            })?),
        });
    }
    // Slots are kept off the root too, which would otherwise get them as attributes.
    for slot in &component.slots {
        own.push(Parameter {
            name: slot.name.clone(),
            default: None,
        });
    }
    if own.is_empty() {
        return Ok(es::identifier("props"));
    }
    let mut properties: Vec<Value> = own
        .iter()
        .map(|prop| {
            let value = match &prop.default {
                Some(default) => json!({
                    "type": "AssignmentPattern",
                    "left": es::identifier(&prop.name),
                    "right": default
                }),
                None => es::identifier(&prop.name),
            };
            json!({
                "type": "Property",
                "kind": "init",
                "key": es::identifier(&prop.name),
                "value": value,
                "computed": false,
                "method": false,
                "shorthand": true
            })
        })
        .collect();
    properties.push(json!({
        "type": "RestElement",
        "argument": es::identifier("props")
    }));
    Ok(json!({ "type": "ObjectPattern", "properties": properties }))
}

/// `import { useState, type ComponentProps, type ReactNode } from 'react'` with only what the
/// component uses: a number field's state, its root's props, and its slots' content.
pub fn react_import(state: bool, props: bool, slots: bool) -> Result<Vec<Value>, String> {
    let mut types: Vec<String> = Vec::new();
    if props {
        types.push("ComponentProps".to_owned());
    }
    if slots {
        types.push("ReactNode".to_owned());
    }
    if !state && types.is_empty() {
        return Ok(Vec::new());
    }
    let specifiers = if state {
        let mut names = vec!["useState".to_owned()];
        names.extend(types.iter().map(|name| format!("type {name}")));
        names.join(", ")
    } else {
        types.join(", ")
    };
    let source = if state {
        format!("import {{ {specifiers} }} from 'react'")
    } else {
        format!("import type {{ {specifiers} }} from 'react'")
    };
    Ok(crate::parse_module(&source)?
        .get("body")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default())
}

/// The prop a story sets the value with.
pub fn value_arg(kind: &str, model: Option<&str>) -> (Option<String>, Option<bool>) {
    let Some(model) = model else {
        return (None, None);
    };
    if kind == "progress" {
        return (Some("value".to_owned()), None);
    }
    (Some(default_of(model)), (kind == "slider").then_some(true))
}

/// `jsx.attribute(name, jsx.container(es.identifier(name)))` for a prop binding.
pub fn prop_attribute(attribute: &str, name: &str) -> Value {
    jsx::attribute(attribute, Some(jsx::container(es::identifier(name))))
}
