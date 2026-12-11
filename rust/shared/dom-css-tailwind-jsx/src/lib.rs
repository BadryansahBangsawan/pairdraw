//! `packages/dom-css/src/export/tailwind-jsx.ts`: a `DesignDocument` printed as Tailwind JSX, the
//! JSX AST from `rust/shared/emit` printed by its esrap port (`emit::print::print_jsx`).
//!
//! `sceneNodesToTailwindJSX*` stays in TS with the projection it calls: `sceneNodeToDesignDocument`
//! builds the document from a `SceneGraph`.

use dom_css_html::serialize_tailwind_classes;
use emit::{estree, jsx, print};
use indexmap::IndexMap;
use serde_json::Value;

#[derive(Clone, Debug, Default)]
pub struct Document {
    pub children: Vec<Node>,
    /// `document.tokens?.themeVariables()`.
    pub theme_variables: Option<Vec<String>>,
}

#[derive(Clone, Debug)]
pub enum Node {
    Text(String),
    Element(Box<Element>),
}

/// The fields of `SceneNode` this exporter reads.
#[derive(Clone, Debug)]
pub struct SourceNode {
    pub type_name: String,
    pub name: Option<String>,
}

#[derive(Clone, Debug)]
pub struct Element {
    pub tag_name: String,
    pub attrs: IndexMap<String, String>,
    pub children: Vec<Node>,
    pub inline_style: Option<IndexMap<String, String>>,
    pub source: Option<SourceNode>,
    pub shader: Option<Shader>,
}

#[derive(Clone, Debug)]
pub struct Shader {
    pub preset: Preset,
}

#[derive(Clone, Debug)]
pub struct Preset {
    pub components: Vec<Component>,
}

#[derive(Clone, Debug)]
pub struct Component {
    pub type_name: String,
    pub props: IndexMap<String, Value>,
    pub children: Vec<Component>,
}

/// HTML attribute names that JSX spells differently.
fn jsx_attribute_name(name: &str) -> String {
    match name {
        "class" => "className".to_owned(),
        "for" => "htmlFor".to_owned(),
        "xlink:href" => "xlinkHref".to_owned(),
        _ if name.starts_with("data-") || name.starts_with("aria-") => name.to_owned(),
        _ => {
            let mut out = String::with_capacity(name.len());
            let mut chars = name.chars().peekable();
            while let Some(c) = chars.next() {
                if c == '-'
                    && let Some(next) = chars.peek().copied()
                    && next.is_ascii_lowercase()
                {
                    out.push(next.to_ascii_uppercase());
                    chars.next();
                } else {
                    out.push(c);
                }
            }
            out
        }
    }
}

/// `ownLayerName`: the layer's own name, unless it still says what kind it is.
fn own_layer_name(node: &SourceNode) -> Option<String> {
    node.name
        .clone()
        .filter(|name| !name.is_empty() && *name != node.type_name)
}

/// `tagName`: a scene text layer in a `<span>` becomes a paragraph.
fn tag_name(node: &Element) -> String {
    if node
        .source
        .as_ref()
        .is_some_and(|source| source.type_name == "TEXT")
        && node.tag_name == "span"
    {
        return "p".to_owned();
    }
    node.tag_name.clone()
}

fn as_html_element(node: &Element) -> dom_css_html::Element {
    dom_css_html::Element {
        tag_name: node.tag_name.clone(),
        attrs: node.attrs.clone(),
        children: Vec::new(),
        inline_style: node.inline_style.clone(),
        shader_frame: None,
    }
}

fn attributes(node: &Element, theme_variables: &[String]) -> Result<Value, String> {
    let class_name = node.attrs.get("class").cloned();
    let data_name = node.source.as_ref().and_then(own_layer_name);
    let html_element = as_html_element(node);
    let tailwind = serialize_tailwind_classes(&html_element, theme_variables);
    let class_value =
        dom_css_html::merge_class_names(&[class_name.as_deref(), tailwind.as_deref()]);
    let mut entries: Vec<(String, Option<String>)> = Vec::new();
    entries.push(("data-name".to_owned(), data_name));
    for (key, value) in &node.attrs {
        if key == "class" {
            continue;
        }
        entries.push((key.clone(), Some(value.clone())));
    }
    entries.push(("className".to_owned(), class_value));
    let mut out = Vec::new();
    for (key, value) in entries {
        let Some(value) = value else {
            continue;
        };
        out.push(jsx::attribute(
            &jsx_attribute_name(&key),
            Some(jsx::string_value(value)),
        ));
    }
    Ok(Value::Array(out))
}

/// `shaderEffectAttributes`: each prop as its attribute.
fn shader_effect_attributes(component: &Component) -> Result<Value, String> {
    let mut out = Vec::new();
    for (key, value) in &component.props {
        let attribute = match value.as_str() {
            Some(text) => jsx::attribute(key, Some(jsx::string_value(text.to_owned()))),
            None => jsx::attribute(key, Some(jsx::container(estree::json(value)?))),
        };
        out.push(attribute);
    }
    Ok(Value::Array(out))
}

/// A layer's shader as the `shaders` library's `<Shader>`, telemetry off.
const SHADER_UTILITIES: &str = "pointer-events-none absolute inset-0 -z-10 rounded-[inherit]";

fn shader_element(preset: &Preset, depth: f64) -> Result<Value, String> {
    fn effect(component: &Component, depth: f64) -> Result<Value, String> {
        let mut children = Vec::new();
        for child in &component.children {
            children.push(effect(child, depth + 1.0)?);
        }
        jsx::element(
            &component.type_name,
            shader_effect_attributes(component)?,
            Value::Array(children),
            depth,
            None,
        )
    }
    let mut children = Vec::new();
    for component in &preset.components {
        children.push(effect(component, depth + 1.0)?);
    }
    jsx::element(
        "Shader",
        Value::Array(vec![
            jsx::attribute(
                "className",
                Some(jsx::string_value(SHADER_UTILITIES.to_owned())),
            ),
            jsx::attribute("disableTelemetry", None),
        ]),
        Value::Array(children),
        depth,
        None,
    )
}

fn jsx_node(node: &Node, depth: f64, theme_variables: &[String]) -> Result<Value, String> {
    match node {
        Node::Text(text) => Ok(jsx::text(text.clone())),
        Node::Element(element) => element_node(element, depth, theme_variables),
    }
}

fn element_node(node: &Element, depth: f64, theme_variables: &[String]) -> Result<Value, String> {
    let mut children = Vec::new();
    if let Some(shader) = &node.shader {
        children.push(shader_element(&shader.preset, depth + 1.0)?);
    }
    for child in &node.children {
        children.push(jsx_node(child, depth + 1.0, theme_variables)?);
    }
    // A lone text child stays on the element's line.
    let inline = children.len() == 1 && matches!(node.children.first(), Some(Node::Text(_)));
    jsx::element(
        &tag_name(node),
        attributes(node, theme_variables)?,
        Value::Array(children),
        depth,
        Some(inline),
    )
}

/// Print a design document as Tailwind JSX, one top-level element per block.
pub fn design_document_to_tailwind_jsx(document: &Document) -> Result<String, String> {
    let theme_variables = document.theme_variables.clone().unwrap_or_default();
    let mut blocks = Vec::new();
    for child in &document.children {
        blocks.push(print::print_jsx(&jsx_node(child, 0.0, &theme_variables)?)?);
    }
    Ok(blocks.join("\n\n"))
}

#[cfg(test)]
mod tests;
