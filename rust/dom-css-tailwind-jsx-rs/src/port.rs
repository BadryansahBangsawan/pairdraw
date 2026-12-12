//! The Rust port of `tailwind-jsx-export.ts`: `designDocumentToTailwindJSX` over
//! `rust/shared/dom-css-tailwind-jsx`.

#![forbid(unsafe_code)]

use dom_css_tailwind_jsx::{
    Component, Document, Element, Node, Preset, Shader, SourceNode, design_document_to_tailwind_jsx,
};
use indexmap::IndexMap;
use js_out::V;
use serde_json::Value;

fn invalid(message: impl Into<String>) -> String {
    format!("InvalidOp: {}", message.into())
}

fn object<'a>(value: &'a Value, what: &str) -> Result<&'a serde_json::Map<String, Value>, String> {
    value
        .as_object()
        .ok_or_else(|| invalid(format!("{what} must be an object")))
}

fn text_member(value: &serde_json::Map<String, Value>, key: &str) -> Result<String, String> {
    value
        .get(key)
        .and_then(Value::as_str)
        .map(str::to_owned)
        .ok_or_else(|| invalid(format!("\"{key}\" must be a string")))
}

fn style_of(value: Option<&Value>, what: &str) -> Result<Option<IndexMap<String, String>>, String> {
    let Some(value) = value else {
        return Ok(None);
    };
    if value.is_null() {
        return Ok(None);
    }
    let map = object(value, what)?;
    let mut style = IndexMap::new();
    for (key, item) in map {
        let Some(item) = item.as_str() else {
            return Err(invalid(format!("{what} values must be text")));
        };
        style.insert(key.clone(), item.to_owned());
    }
    Ok(Some(style))
}

fn component_of(value: &Value) -> Result<Component, String> {
    let component = object(value, "a component")?;
    let type_name = text_member(component, "type")?;
    let props = match component.get("props") {
        None | Some(Value::Null) => IndexMap::new(),
        Some(props) => object(props, "\"props\"")?
            .iter()
            .map(|(key, value)| (key.clone(), value.clone()))
            .collect(),
    };
    let children = match component.get("children") {
        None => Vec::new(),
        Some(children) => {
            let Some(children) = children.as_array() else {
                return Err(invalid("\"children\" must be a list"));
            };
            children
                .iter()
                .map(component_of)
                .collect::<Result<Vec<_>, _>>()?
        }
    };
    Ok(Component {
        type_name,
        props,
        children,
    })
}

fn shader_of(value: &Value) -> Result<Shader, String> {
    let shader = object(value, "\"shader\"")?;
    let preset = object(
        shader
            .get("preset")
            .ok_or_else(|| invalid("\"preset\" must be an object"))?,
        "\"preset\"",
    )?;
    let Some(components) = preset.get("components").and_then(Value::as_array) else {
        return Err(invalid("\"components\" must be a list"));
    };
    Ok(Shader {
        preset: Preset {
            components: components
                .iter()
                .map(component_of)
                .collect::<Result<Vec<_>, _>>()?,
        },
    })
}

fn node_of(value: &Value) -> Result<Node, String> {
    let node = object(value, "a node")?;
    match node.get("type").and_then(Value::as_str) {
        Some("text") => Ok(Node::Text(text_member(node, "text")?)),
        Some("element") => {
            let tag_name = text_member(node, "tagName")?;
            let Some(_children) = node.get("children").and_then(Value::as_array) else {
                return Err(invalid("\"children\" must be a list"));
            };
            let source = match node.get("sourceSceneNode") {
                None | Some(Value::Null) => None,
                Some(source) => {
                    let source = object(source, "\"sourceSceneNode\"")?;
                    let type_name = text_member(source, "type")?;
                    let name = match source.get("name") {
                        None | Some(Value::Null) => None,
                        Some(name) => Some(
                            name.as_str()
                                .ok_or_else(|| invalid("\"name\" must be a string"))?
                                .to_owned(),
                        ),
                    };
                    Some(SourceNode { type_name, name })
                }
            };
            // The original's object literal reads attrs, then inlineStyle, then children, then
            // shader; a malformed field earlier in that order is the error it reports.
            let attrs = style_of(node.get("attrs"), "\"attrs\"")?.unwrap_or_default();
            let inline_style = style_of(node.get("inlineStyle"), "\"inlineStyle\"")?;
            let children = node
                .get("children")
                .and_then(Value::as_array)
                .map(|children| children.iter().map(node_of).collect::<Result<Vec<_>, _>>())
                .transpose()?
                .unwrap_or_default();
            // `node.shader === undefined` skips it; `null` reaches `member`, which refuses it.
            let shader = match node.get("shader") {
                None => None,
                Some(shader) => Some(shader_of(shader)?),
            };
            Ok(Node::Element(Box::new(Element {
                tag_name,
                attrs,
                children,
                inline_style,
                source,
                shader,
            })))
        }
        _ => Err(invalid("\"type\" must be element or text")),
    }
}

fn document_of(op: &serde_json::Map<String, Value>) -> Result<Document, String> {
    let raw = object(
        op.get("document")
            .ok_or_else(|| invalid("\"document\" must be an object"))?,
        "\"document\"",
    )?;
    if raw.get("type").and_then(Value::as_str) != Some("document") {
        return Err(invalid("\"document\" must be a document"));
    }
    let Some(children) = raw.get("children").and_then(Value::as_array) else {
        return Err(invalid("\"children\" must be a list"));
    };
    // The nodes are read first: the tokens getter throws only when the export asks for it.
    let children = children
        .iter()
        .map(node_of)
        .collect::<Result<Vec<_>, _>>()?;
    let theme_variables = match raw.get("tokens") {
        None | Some(Value::Null) => None,
        Some(tokens) => {
            let tokens = object(tokens, "\"tokens\"")?;
            let Some(list) = tokens.get("themeVariables").and_then(Value::as_array) else {
                return Err(invalid("\"themeVariables\" must be a list of strings"));
            };
            Some(
                list.iter()
                    .map(|item| {
                        item.as_str()
                            .map(str::to_owned)
                            .ok_or_else(|| invalid("\"themeVariables\" must be a list of strings"))
                    })
                    .collect::<Result<Vec<_>, _>>()?,
            )
        }
    };
    Ok(Document {
        children,
        theme_variables,
    })
}

pub fn run_tailwind_jsx_script(script: String) -> Result<String, String> {
    let value: Value =
        serde_json::from_str(&script).map_err(|_| invalid("the script must be an object"))?;
    let op = object(&value, "the script")?;
    let document = document_of(op)?;
    let jsx = design_document_to_tailwind_jsx(&document)?;
    Ok(V::Str(jsx.encode_utf16().collect()).json())
}
