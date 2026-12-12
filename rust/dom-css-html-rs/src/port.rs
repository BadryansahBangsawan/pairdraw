//! The Rust port of `html-export.ts`: `serializeHTML` over `rust/shared/dom-css-html`.

#![forbid(unsafe_code)]

use dom_css_html::{Document, Element, HtmlStyle, Node, Options, Style, serialize_html};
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

fn strings_member(
    value: &serde_json::Map<String, Value>,
    key: &str,
) -> Result<Vec<String>, String> {
    let Some(items) = value.get(key).and_then(Value::as_array) else {
        return Err(invalid(format!("\"{key}\" must be a list of strings")));
    };
    items
        .iter()
        .map(|item| {
            item.as_str()
                .map(str::to_owned)
                .ok_or_else(|| invalid(format!("\"{key}\" must be a list of strings")))
        })
        .collect()
}

fn style_object(value: Option<&Value>, what: &str) -> Result<Option<Style>, String> {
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

fn node_of(value: &Value) -> Result<Node, String> {
    let node = object(value, "a node")?;
    match node.get("type").and_then(Value::as_str) {
        Some("text") => Ok(Node::Text(text_member(node, "text")?)),
        Some("element") => {
            let tag_name = text_member(node, "tagName")?;
            let attrs = style_object(node.get("attrs"), "\"attrs\"")?.unwrap_or_default();
            let inline_style = style_object(node.get("inlineStyle"), "\"inlineStyle\"")?;
            let Some(children) = node.get("children").and_then(Value::as_array) else {
                return Err(invalid("\"children\" must be a list"));
            };
            let children = children
                .iter()
                .map(node_of)
                .collect::<Result<Vec<_>, _>>()?;
            let shader_frame = match node.get("shader") {
                None | Some(Value::Null) => None,
                Some(shader) => {
                    let shader = object(shader, "\"shader\"")?;
                    match shader.get("frame") {
                        None => None,
                        Some(frame) => Some(
                            frame
                                .as_str()
                                .ok_or_else(|| invalid("\"frame\" must be a string"))?
                                .to_owned(),
                        ),
                    }
                }
            };
            Ok(Node::Element(Box::new(Element {
                tag_name,
                attrs,
                children,
                inline_style,
                shader_frame,
            })))
        }
        _ => Err(invalid("\"type\" must be element or text")),
    }
}

/// `documentOf(op)`: the children now and the raw `tokens`, whose `themeVariables()` throws only
/// when the export asks for it (the options' list wins, as in the original).
fn document_of(op: &serde_json::Map<String, Value>) -> Result<(Document, Option<Value>), String> {
    let raw = object(
        op.get("document")
            .ok_or_else(|| invalid("\"document\" must be an object"))?,
        "\"document\"",
    )?;
    if raw.get("type").and_then(Value::as_str) != Some("document") {
        return Err(invalid("\"document\" must be a document"));
    }
    let Some(items) = raw.get("children").and_then(Value::as_array) else {
        return Err(invalid("\"children\" must be a list"));
    };
    let children = items.iter().map(node_of).collect::<Result<Vec<_>, _>>()?;
    let tokens = match raw.get("tokens") {
        None | Some(Value::Null) => None,
        Some(tokens) => Some(tokens.clone()),
    };
    Ok((
        Document {
            children,
            theme_variables: None,
        },
        tokens,
    ))
}

fn theme_variables_of(tokens: &Value) -> Result<Vec<String>, String> {
    let tokens = object(tokens, "\"tokens\"")?;
    strings_member(tokens, "themeVariables")
}

fn options_of(op: &serde_json::Map<String, Value>) -> Result<Options, String> {
    let Some(raw) = op.get("options") else {
        return Ok(Options::default());
    };
    let value = object(raw, "\"options\"")?;
    let mut options = Options::default();
    if let Some(style) = value.get("style") {
        options.style = Some(match style.as_str() {
            Some("inline") => HtmlStyle::Inline,
            Some("tailwind") => HtmlStyle::Tailwind,
            _ => return Err(invalid("\"style\" must be inline or tailwind")),
        });
    }
    if value.contains_key("themeVariables") {
        options.theme_variables = Some(strings_member(value, "themeVariables")?);
    }
    if let Some(indent) = value.get("indent") {
        let Some(indent) = indent.as_bool() else {
            return Err(invalid("\"indent\" must be a boolean"));
        };
        options.indent = indent;
    }
    Ok(options)
}

pub fn run_html_export_script(script: String) -> Result<String, String> {
    let value: Value =
        serde_json::from_str(&script).map_err(|_| invalid("the script must be an object"))?;
    let op = object(&value, "the script")?;
    let (mut document, tokens) = document_of(op)?;
    let options = options_of(op)?;
    if options.theme_variables.is_none()
        && let Some(tokens) = tokens
    {
        document.theme_variables = Some(theme_variables_of(&tokens)?);
    }
    Ok(V::Str(serialize_html(&document, &options).encode_utf16().collect()).json())
}
