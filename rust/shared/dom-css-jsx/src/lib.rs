//! `packages/dom-css/src/import/jsx/core.ts`: `jsx`/`jsxs`/`Fragment` and
//! `jsxToDesignDocumentCore` over the driver's JSON transport. Nodes are the reduced document
//! shape (`type`, `tagName`, `attrs`, `inlineStyle`, `children`), exactly what the TS driver
//! encodes: an object child is kept as written, not validated, as the JS runtime does.
//!
//! Tag transport: a string, or `{ "$fragment": true }`. A function cannot cross as JSON.
#![forbid(unsafe_code)]

use indexmap::IndexMap;
use serde_json::{Map, Value, json};

fn is_undefined(value: &Value) -> bool {
    value
        .as_object()
        .is_some_and(|object| object.len() == 1 && object.contains_key("$undefined"))
}

fn js_trim(text: &str) -> &str {
    text.trim_matches(|c: char| c.is_whitespace() || c == '\u{feff}')
}

/// `String(value)` for the values `attributeValue` and the style writer stringify.
fn js_string(value: &Value) -> Option<String> {
    if is_undefined(value) {
        return None;
    }
    match value {
        Value::String(text) => Some(text.clone()),
        Value::Number(number) => number.as_f64().map(js_json::number_to_string),
        Value::Bool(flag) => Some(if *flag { "true" } else { "false" }.into()),
        Value::Null => Some("null".into()),
        Value::Array(items) => Some(
            items
                .iter()
                .map(|item| match item {
                    Value::Null => String::new(),
                    other => js_string(other).unwrap_or_default(),
                })
                .collect::<Vec<_>>()
                .join(","),
        ),
        Value::Object(_) => Some("[object Object]".into()),
    }
}

/// `cssPropertyName`.
fn css_property_name(name: &str) -> String {
    if name.starts_with("--") {
        return name.to_owned();
    }
    let mut out = String::with_capacity(name.len());
    for c in name.chars() {
        if c.is_ascii_uppercase() {
            out.push('-');
            out.push(c.to_ascii_lowercase());
        } else {
            out.push(c);
        }
    }
    out
}

/// `styleObjectToDeclaration`: null/undefined dropped, empty values dropped.
fn style_object_to_declaration(style: &Map<String, Value>) -> Option<IndexMap<String, String>> {
    let mut declaration = IndexMap::new();
    for (property, value) in style {
        if value.is_null() || is_undefined(value) {
            continue;
        }
        let Some(text) = js_string(value) else {
            continue;
        };
        if text.is_empty() {
            continue;
        }
        declaration.insert(css_property_name(property), text);
    }
    (!declaration.is_empty()).then_some(declaration)
}

/// `splitDeclarations`: `;` outside quotes and parentheses.
fn split_declarations(style: &str) -> Vec<&str> {
    let mut declarations = Vec::new();
    let mut depth = 0i32;
    let mut quote: Option<char> = None;
    let mut start = 0usize;
    let chars: Vec<(usize, char)> = style.char_indices().collect();
    let mut index = 0usize;
    while index < chars.len() {
        let (offset, character) = chars[index];
        if let Some(q) = quote {
            if character == '\\' {
                index += 1;
            } else if character == q {
                quote = None;
            }
        } else if character == '"' || character == '\'' {
            quote = Some(character);
        } else if character == '(' {
            depth += 1;
        } else if character == ')' {
            depth = (depth - 1).max(0);
        } else if character == ';' && depth == 0 {
            declarations.push(&style[start..offset]);
            start = offset + 1;
        }
        index += 1;
    }
    declarations.push(&style[start..]);
    declarations
}

fn style_string_to_declaration(style: &str) -> Option<IndexMap<String, String>> {
    let mut declaration = IndexMap::new();
    for item in split_declarations(style) {
        let Some(colon) = item.find(':') else {
            continue;
        };
        let property = js_trim(&item[..colon]).to_lowercase();
        let value = js_trim(&item[colon + 1..]).to_owned();
        if property.is_empty() || value.is_empty() {
            continue;
        }
        declaration.insert(property, value);
    }
    (!declaration.is_empty()).then_some(declaration)
}

fn style_to_declaration(style: Option<&Value>) -> Option<IndexMap<String, String>> {
    match style {
        Some(Value::String(text)) => style_string_to_declaration(text),
        Some(Value::Object(map)) => style_object_to_declaration(map),
        _ => None,
    }
}

/// `attributeValue`.
fn attribute_value(value: &Value) -> Option<Value> {
    if value.is_null() || is_undefined(value) || value == &Value::Bool(false) {
        return None;
    }
    if value == &Value::Bool(true) {
        return Some(Value::String(String::new()));
    }
    match value {
        Value::String(_) => Some(value.clone()),
        Value::Object(map) if map.len() == 1 && map.contains_key("$utf16") => Some(value.clone()),
        Value::Number(number) => number
            .as_f64()
            .map(|number| Value::String(js_json::number_to_string(number))),
        _ => None,
    }
}

fn props_to_attrs(props: &PropsView<'_>) -> Map<String, Value> {
    let mut attrs = Map::new();
    let class_value = props.class().ok().flatten();
    match class_value {
        Some(Value::String(class)) if !class.is_empty() => {
            attrs.insert("class".into(), json!(class));
        }
        Some(Value::Number(number)) => {
            attrs.insert("class".into(), json!(number));
        }
        Some(Value::Bool(true)) => {
            attrs.insert("class".into(), json!(true));
        }
        _ => {}
    }
    for (name, value) in props.entries() {
        if matches!(name.as_str(), "children" | "class" | "className" | "style") {
            continue;
        }
        if name == "key" || name.starts_with("on") {
            continue;
        }
        if let Some(attr) = attribute_value(&value) {
            attrs.insert(name, attr);
        }
    }
    attrs
}

fn style_json(style: Option<IndexMap<String, String>>) -> Option<Value> {
    style.map(|style| {
        Value::Object(
            style
                .into_iter()
                .map(|(name, value)| (name, json!(value)))
                .collect(),
        )
    })
}

/// `normalizeChild` into the reduced document nodes: text for strings and numbers, arrays
/// flattened, null/undefined/booleans skipped, any other object kept (reduced) as the JS runtime
/// keeps it.
fn normalize_child(child: &Value, nodes: &mut Vec<Value>) {
    if child.is_null() || is_undefined(child) || child.is_boolean() {
        return;
    }
    if let Value::Array(items) = child {
        for item in items {
            normalize_child(item, nodes);
        }
        return;
    }
    if let Value::String(text) = child {
        nodes.push(json!({ "type": "text", "text": text }));
        return;
    }
    if let Some(number) = child.as_f64() {
        nodes.push(json!({ "type": "text", "text": js_json::number_to_string(number) }));
        return;
    }
    if let Value::Object(object) = child {
        nodes.push(reduced_node(object));
    }
}

fn normalize_children(children: Option<&Value>) -> Vec<Value> {
    let mut nodes = Vec::new();
    if let Some(children) = children {
        normalize_child(children, &mut nodes);
    }
    nodes
}

/// The driver's `reducedNode`: the fields both sides carry, with missing values as the codec's
/// undefined marker where the JS value is `undefined`.
fn reduced_node(object: &Map<String, Value>) -> Value {
    if object.get("type").and_then(Value::as_str) == Some("text") {
        return json!({
            "type": "text",
            "text": object.get("text").cloned().unwrap_or_else(undefined_marker),
        });
    }
    let mut out = Map::new();
    out.insert("type".into(), json!("element"));
    out.insert(
        "tagName".into(),
        object
            .get("tagName")
            .cloned()
            .unwrap_or_else(undefined_marker),
    );
    out.insert(
        "attrs".into(),
        object
            .get("attrs")
            .cloned()
            .unwrap_or_else(undefined_marker),
    );
    if let Some(style) = object.get("inlineStyle")
        && !is_undefined(style)
    {
        out.insert("inlineStyle".into(), style.clone());
    }
    let children = match object.get("children") {
        Some(Value::Array(items)) => items
            .iter()
            .map(|child| match child {
                Value::Object(map) => reduced_node(map),
                _ => child.clone(),
            })
            .collect(),
        _ => Vec::new(),
    };
    out.insert("children".into(), Value::Array(children));
    Value::Object(out)
}

fn undefined_marker() -> Value {
    json!({ "$undefined": true })
}

/// `jsx(tag, props)`: the nodes the call makes.
pub fn jsx(tag: &Value, props: &Value) -> Result<Vec<Value>, String> {
    let fragment = matches!(
        tag,
        Value::Object(map) if map.get("$fragment").and_then(Value::as_bool) == Some(true)
    );
    let props = PropsView(props);
    props.class()?;
    let children = props.get("children");
    if fragment {
        return Ok(normalize_children(children));
    }
    let mut element = Map::new();
    element.insert("type".into(), json!("element"));
    element.insert("tagName".into(), tag.clone());
    element.insert("attrs".into(), Value::Object(props_to_attrs(&props)));
    if let Some(style) = style_json(style_to_declaration(props.get("style"))) {
        element.insert("inlineStyle".into(), style);
    }
    element.insert(
        "children".into(),
        Value::Array(normalize_children(children)),
    );
    Ok(vec![Value::Object(element)])
}

struct PropsView<'a>(&'a Value);

impl PropsView<'_> {
    fn get(&self, name: &str) -> Option<&Value> {
        match self.0 {
            Value::Object(map) if !is_undefined(self.0) => map.get(name),
            _ => None,
        }
    }

    fn class(&self) -> Result<Option<&Value>, String> {
        if self.0.is_null() || is_undefined(self.0) {
            let kind = if self.0.is_null() {
                "null"
            } else {
                "undefined"
            };
            return Err(format!(
                "TypeError: Cannot read properties of {kind} (reading 'class')"
            ));
        }
        Ok(self.get("class").or_else(|| self.get("className")))
    }

    fn entries(&self) -> Vec<(String, Value)> {
        match self.0 {
            Value::Object(map) if !is_undefined(self.0) => map
                .iter()
                .map(|(key, value)| (key.clone(), value.clone()))
                .collect(),
            Value::Array(items) => items
                .iter()
                .enumerate()
                .map(|(index, value)| (index.to_string(), value.clone()))
                .collect(),
            Value::String(text) => text
                .encode_utf16()
                .enumerate()
                .map(|(index, unit)| {
                    let value = if (0xD800..=0xDFFF).contains(&unit) {
                        json!({ "$utf16": [unit] })
                    } else {
                        Value::String(String::from_utf16_lossy(&[unit]))
                    };
                    (index.to_string(), value)
                })
                .collect(),
            _ => Vec::new(),
        }
    }
}

/// `jsxToDesignDocumentCore(input)`.
pub fn jsx_to_design_document_core(input: &Value) -> Value {
    json!({ "type": "document", "children": normalize_children(Some(input)) })
}

/// The document's typed form, for the headless runtime.
fn typed_node(value: &Value) -> Option<dom_css_import::DesignNode> {
    use dom_css_import::{DesignElement, DesignNode, StyleMap};
    let object = value.as_object()?;
    if object.get("type").and_then(Value::as_str) == Some("text") {
        return Some(DesignNode::Text(object.get("text")?.as_str()?.to_owned()));
    }
    let map = |value: Option<&Value>| -> StyleMap {
        value
            .and_then(Value::as_object)
            .map(|entries| {
                entries
                    .iter()
                    .filter_map(|(key, value)| {
                        value.as_str().map(|text| (key.clone(), text.to_owned()))
                    })
                    .collect()
            })
            .unwrap_or_default()
    };
    Some(DesignNode::Element(Box::new(DesignElement {
        tag_name: object.get("tagName")?.as_str()?.to_owned(),
        attrs: map(object.get("attrs")),
        children: object
            .get("children")
            .and_then(Value::as_array)
            .map(|children| children.iter().filter_map(typed_node).collect())
            .unwrap_or_default(),
        inline_style: object.get("inlineStyle").map(|value| map(Some(value))),
        computed_style: object.get("computedStyle").map(|value| map(Some(value))),
    })))
}

fn transport_node(node: &dom_css_import::DesignNode) -> Value {
    use dom_css_import::DesignNode;
    match node {
        DesignNode::Text(text) => json!({ "type": "text", "text": text }),
        DesignNode::Element(element) => {
            let mut object = Map::new();
            object.insert("type".into(), json!("element"));
            object.insert("tagName".into(), json!(element.tag_name));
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
            let inline = match &element.inline_style {
                Some(style) => {
                    Value::Object(style.iter().map(|(k, v)| (k.clone(), json!(v))).collect())
                }
                None => json!({ "$undefined": true }),
            };
            object.insert("inlineStyle".into(), inline);
            object.insert(
                "children".into(),
                Value::Array(element.children.iter().map(transport_node).collect()),
            );
            let computed = match &element.computed_style {
                Some(style) => {
                    Value::Object(style.iter().map(|(k, v)| (k.clone(), json!(v))).collect())
                }
                None => json!({ "$undefined": true }),
            };
            object.insert("computedStyle".into(), computed);
            Value::Object(object)
        }
    }
}

fn jsx_to_typed_document(
    input: &Value,
    css_text: Option<&str>,
) -> Result<dom_css_import::DesignDocument, String> {
    let document = jsx_to_design_document_core(input);
    let children = document
        .get("children")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let typed = dom_css_import::DesignDocument {
        children: children.iter().filter_map(typed_node).collect(),
    };
    fn has_inline(node: &dom_css_import::DesignNode) -> bool {
        match node {
            dom_css_import::DesignNode::Text(_) => false,
            dom_css_import::DesignNode::Element(element) => {
                element.inline_style.is_some() || element.children.iter().any(has_inline)
            }
        }
    }
    Ok(match css_text {
        Some(css_text) => dom_css_import::compute_headless_styles(&typed, css_text),
        None if typed.children.iter().any(has_inline) => {
            dom_css_import::compute_headless_styles(&typed, "")
        }
        None => typed,
    })
}

/// `jsxToDesignDocument(input, { cssText })` over the headless runtime.
pub fn jsx_to_design_document(input: &Value, css_text: Option<&str>) -> Result<Value, String> {
    if has_untyped_tag(input) {
        let mut children = Vec::new();
        normalize_child(input, &mut children);
        return Ok(json!({
            "type": "document",
            "children": children.iter().map(unshaped_node).collect::<Vec<_>>(),
        }));
    }
    let shaped = jsx_to_typed_document(input, css_text)?;
    Ok(json!({
        "type": "document",
        "children": shaped.children.iter().map(transport_node).collect::<Vec<_>>(),
    }))
}

fn has_untyped_tag(value: &Value) -> bool {
    match value {
        Value::Array(items) => items.iter().any(has_untyped_tag),
        Value::Object(map) => {
            if map.get("type").and_then(Value::as_str) == Some("element")
                && !map.get("tagName").is_some_and(Value::is_string)
            {
                return true;
            }
            map.get("children").is_some_and(has_untyped_tag)
        }
        _ => false,
    }
}

fn unshaped_node(value: &Value) -> Value {
    let Some(map) = value.as_object() else {
        return value.clone();
    };
    if map.get("type").and_then(Value::as_str) == Some("text") {
        return json!({ "type": "text", "text": map.get("text").cloned().unwrap_or_default() });
    }
    let children = map
        .get("children")
        .and_then(Value::as_array)
        .map(|items| items.iter().map(unshaped_node).collect::<Vec<_>>())
        .unwrap_or_default();
    json!({
        "type": "element",
        "tagName": map.get("tagName").cloned().unwrap_or(undefined_marker()),
        "attrs": map.get("attrs").cloned().unwrap_or_else(|| json!({})),
        "inlineStyle": map.get("inlineStyle").cloned().unwrap_or_else(undefined_marker),
        "children": children,
        "computedStyle": undefined_marker(),
    })
}

/// `jsxToSceneGraph(input, { cssText, pageName })` over the headless runtime.
pub fn jsx_to_scene_graph(
    input: &Value,
    css_text: Option<&str>,
    page_name: &str,
) -> Result<scene_graph::scene::Graph, String> {
    use std::cell::RefCell;
    use std::rc::Rc;
    let document = jsx_to_typed_document(input, css_text)?;
    let next = Rc::new(RefCell::new(1u32));
    let ids: scene_graph::scene::IdGen =
        Rc::new(RefCell::new(move |_: &scene_graph::scene::Graph| {
            let mut counter = next.borrow_mut();
            let id = format!("2:{}", *counter);
            *counter += 1;
            id
        }));
    core_html_import::design_document_to_scene_graph(
        &document,
        &core_html_import::Options {
            page_name: Some(page_name.to_owned()),
            available_families: None,
        },
        ids,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn element_with_attrs_and_style() {
        let nodes = jsx(
            &json!("div"),
            &json!({
                "className": "p-2",
                "hidden": true,
                "data-x": 3,
                "onClick": "ignored",
                "style": { "backgroundColor": "red", "width": 10, "empty": "" },
                "children": ["a", 2, false, null, ["b"]]
            }),
        )
        .expect("jsx");
        let element = &nodes[0];
        assert_eq!(element["tagName"], json!("div"));
        assert_eq!(element["attrs"]["class"], json!("p-2"));
        assert_eq!(element["attrs"]["hidden"], json!(""));
        assert_eq!(element["attrs"]["data-x"], json!("3"));
        assert!(element["attrs"].get("onClick").is_none());
        assert_eq!(element["inlineStyle"]["background-color"], json!("red"));
        assert_eq!(element["inlineStyle"]["width"], json!("10"));
        assert!(element["inlineStyle"].get("empty").is_none());
        assert_eq!(element["children"].as_array().map(Vec::len), Some(3));
    }

    #[test]
    fn fragment_flattens() {
        let nodes = jsx(
            &json!({"$fragment": true}),
            &json!({"children": [{"type":"text","text":"x"}]}),
        )
        .expect("jsx");
        assert_eq!(nodes.len(), 1);
    }
}
