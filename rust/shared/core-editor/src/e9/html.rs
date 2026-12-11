//! The HTML reader's driver ops (`rust/parity/core-engine/e9/html.ts`): parse5's tree
//! (`htmlParse`) over `html-dom`.

use dom_css_import::{DesignNode, StyleMap};
use html_dom::{Element, Node};
use js_json::Json;
use js_value::{JsObject, JsValue};
use sg_script::Op;
use sg_script::read::{field, invalid, optional_text, text};

use crate::R;

fn object<const N: usize>(entries: [(&str, JsValue); N]) -> JsValue {
    let mut object = JsObject::new();
    for (key, value) in entries {
        object.insert(key, value);
    }
    JsValue::Object(object)
}

fn nullable(value: &Option<String>) -> JsValue {
    value
        .as_ref()
        .map_or(JsValue::Null, |value| JsValue::string(value))
}

fn dump(node: &Node) -> JsValue {
    match node {
        Node::Text(value) => object([
            ("t", JsValue::string("text")),
            ("v", JsValue::string(value)),
        ]),
        Node::Comment(value) => object([
            ("t", JsValue::string("comment")),
            ("v", JsValue::string(value)),
        ]),
        Node::Doctype {
            name,
            public_id,
            system_id,
        } => object([
            ("t", JsValue::string("doctype")),
            ("name", JsValue::string(name)),
            ("publicId", JsValue::string(public_id)),
            ("systemId", JsValue::string(system_id)),
        ]),
        Node::Element(element) => dump_element(element),
    }
}

fn dump_element(element: &Element) -> JsValue {
    let attrs = element
        .attrs
        .iter()
        .map(|a| {
            JsValue::Array(vec![
                JsValue::string(&a.name),
                JsValue::string(&a.value),
                nullable(&a.namespace),
                nullable(&a.prefix),
            ])
        })
        .collect();
    let mut entries = vec![
        ("t", JsValue::string("el")),
        ("tag", JsValue::string(&element.tag)),
        ("ns", JsValue::string(&element.namespace)),
        ("attrs", JsValue::Array(attrs)),
        (
            "children",
            JsValue::Array(element.children.iter().map(dump).collect()),
        ),
    ];
    if let Some(content) = &element.content {
        entries.push((
            "content",
            JsValue::Array(content.iter().map(dump).collect()),
        ));
    }
    let mut object = JsObject::new();
    for (key, value) in entries {
        object.insert(key, value);
    }
    JsValue::Object(object)
}

/// The op's `html`, as text.
fn html_of(op: Op<'_>) -> R<String> {
    Ok(String::from_utf16_lossy(&text(op, "html")?.0))
}

/// `htmlParse`: parse5's `parseFragment(html)`, or `parse(html)` with `document: true`.
pub fn html_parse(op: Op<'_>) -> R<String> {
    let html = html_of(op)?;
    let document = match field(op, "document") {
        None => false,
        Some(Json::Bool(flag)) => *flag,
        Some(_) => return Err(invalid("\"document\" must be a boolean")),
    };
    let nodes = if document {
        html_dom::parse_document_nodes(&html)
    } else {
        html_dom::parse_fragment_nodes(&html)
    };
    Ok(pen::encode(&JsValue::Array(
        nodes.iter().map(dump).collect(),
    )))
}

/// Whether a property name is a JS array index, which an object lists first.
fn is_array_index(key: &str) -> Option<u32> {
    let canonical = key == "0" || (!key.starts_with('0') && !key.is_empty());
    if canonical && key.bytes().all(|b| b.is_ascii_digit()) {
        key.parse::<u32>().ok().filter(|n| *n != u32::MAX)
    } else {
        None
    }
}

/// `Object.entries(map)`: array-index keys ascending, then the others as inserted.
fn entries(map: &StyleMap) -> JsValue {
    let mut indexed: Vec<(u32, &String, &String)> = Vec::new();
    let mut named: Vec<(&String, &String)> = Vec::new();
    for (key, value) in map {
        match is_array_index(key) {
            Some(n) => indexed.push((n, key, value)),
            None => named.push((key, value)),
        }
    }
    indexed.sort_by_key(|(n, _, _)| *n);
    JsValue::Array(
        indexed
            .into_iter()
            .map(|(_, k, v)| (k, v))
            .chain(named)
            .map(|(k, v)| JsValue::Array(vec![JsValue::string(k), JsValue::string(v)]))
            .collect(),
    )
}

/// `dumpDesign` (`e9/html.ts`).
fn dump_design(node: &DesignNode) -> JsValue {
    match node {
        DesignNode::Text(value) => object([
            ("type", JsValue::string("text")),
            ("text", JsValue::string(value)),
        ]),
        DesignNode::Element(element) => object([
            ("type", JsValue::string("element")),
            ("tagName", JsValue::string(&element.tag_name)),
            ("attrs", entries(&element.attrs)),
            (
                "inline",
                element.inline_style.as_ref().map_or(JsValue::Null, entries),
            ),
            (
                "computed",
                element
                    .computed_style
                    .as_ref()
                    .map_or(JsValue::Null, entries),
            ),
            (
                "children",
                JsValue::Array(element.children.iter().map(dump_design).collect()),
            ),
        ]),
    }
}

/// `htmlStyled`: `htmlToDesignDocument(html, { cssText, runtime })` with the headless runtime.
fn html_styled(op: Op<'_>) -> R<String> {
    let html = html_of(op)?;
    let css = optional_text(op, "cssText")?.map(|t| String::from_utf16_lossy(&t.0));
    let styled = dom_css_import::html_to_design_document(&html, css.as_deref());
    Ok(pen::encode(&JsValue::Array(
        styled.children.iter().map(dump_design).collect(),
    )))
}

/// The slice's HTML operations; `None` for any other op name.
pub fn ops(name: &str, op: Op<'_>) -> Option<R<String>> {
    match name {
        "htmlParse" => Some(html_parse(op)),
        "htmlStyled" => Some(html_styled(op)),
        _ => None,
    }
}
