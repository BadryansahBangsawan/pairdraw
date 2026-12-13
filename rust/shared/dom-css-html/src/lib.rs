//! `packages/dom-css/src/export/html.ts`: a `DesignDocument` (the fields the serializer reads)
//! written as an HTML fragment, either with inline styles or with Tailwind classes from
//! `rust/shared/twirlwind`.
//!
//! `serializedElements` stays in TS: its result is a list of the document's own node objects, which
//! only `components/layers.ts` (Storybook) reads, and the CLI's HTML export does not.

use indexmap::IndexMap;
use regex::Regex;
use twirlwind::Options as TwirlOptions;

pub type Style = IndexMap<String, String>;

#[derive(Clone, Debug)]
pub enum Node {
    Text(String),
    Element(Box<Element>),
}

#[derive(Clone, Debug)]
pub struct Element {
    pub tag_name: String,
    pub attrs: Style,
    pub children: Vec<Node>,
    pub inline_style: Option<Style>,
    /// `shader.frame`, the still frame a static page shows in front of the layer's content.
    pub shader_frame: Option<String>,
}

#[derive(Clone, Debug, Default)]
pub struct Document {
    pub children: Vec<Node>,
    /// `document.tokens?.themeVariables()`.
    pub theme_variables: Option<Vec<String>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HtmlStyle {
    Inline,
    Tailwind,
}

#[derive(Clone, Debug, Default)]
pub struct Options {
    pub style: Option<HtmlStyle>,
    pub theme_variables: Option<Vec<String>>,
    pub indent: bool,
}

const VOID_ELEMENTS: [&str; 14] = [
    "area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "param", "source",
    "track", "wbr",
];

/// Characters that end an attribute name or quote one.
fn unsafe_attribute_name(name: &str) -> bool {
    name.chars()
        .any(|c| c.is_whitespace() || matches!(c, '"' | '\'' | '/' | '=' | '>'))
}

/// HTML, SVG, and custom element names; another name is written as a `div`.
fn safe_tag_name(tag_name: &str) -> &str {
    let mut chars = tag_name.chars();
    let Some(first) = chars.next() else {
        return "div";
    };
    if !first.is_ascii_alphabetic() {
        return "div";
    }
    if chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | ':' | '-')) {
        tag_name
    } else {
        "div"
    }
}

/// `entities`: characters that have to be escaped in an HTML attribute.
fn escape_attribute(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '"' => out.push_str("&quot;"),
            '&' => out.push_str("&amp;"),
            '\u{a0}' => out.push_str("&nbsp;"),
            _ => out.push(c),
        }
    }
    out
}

/// `entities`: characters that have to be escaped in text.
fn escape_text(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '\u{a0}' => out.push_str("&nbsp;"),
            _ => out.push(c),
        }
    }
    out
}

/// `splitWhitespace`: ` `, `\n`, `\t`, `\r` and `\f`, iterated by code point.
pub fn split_whitespace(value: &str) -> Vec<String> {
    value
        .split([' ', '\n', '\t', '\r', '\u{c}'])
        .filter(|part| !part.is_empty())
        .map(str::to_owned)
        .collect()
}

pub fn merge_class_names(values: &[Option<&str>]) -> Option<String> {
    let class_name = values
        .iter()
        .flat_map(|value| value.map(split_whitespace).unwrap_or_default())
        .map(|value| twirlwind::js_trim(&value).to_owned())
        .filter(|value| !value.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    (!class_name.is_empty()).then_some(class_name)
}

/// `serializeStyle`: the entry list as CSS text, or an empty string when there is none.
fn serialize_style(node: &Element) -> String {
    let Some(style) = &node.inline_style else {
        return String::new();
    };
    style
        .iter()
        .filter(|(_, value)| !value.is_empty())
        .map(|(property, value)| format!("{property}: {value}"))
        .collect::<Vec<_>>()
        .join("; ")
}

/// `validFontSizeClass`: twirlwind names a literal font size that is a multiple of four
/// `text-<px / 4>`, a class Tailwind never generates; that token becomes the arbitrary value.
pub fn valid_font_size_class(class_name: &str, css: &str) -> String {
    let size = Regex::new(r"(?:^|;)\s*font-size:\s*(\d+(?:\.\d+)?)px")
        .ok()
        .and_then(|regex| regex.captures(css))
        .and_then(|captures| captures.get(1).map(|size| size.as_str().to_owned()));
    // The `regex` crate has no look-ahead: `(?:^|\s)text-(\d+)(\s|$)` and the digits' own range.
    let numeric = Regex::new(r"(?:^|\s)text-(\d+)(\s|$)")
        .ok()
        .and_then(|regex| regex.captures(class_name))
        .and_then(|captures| {
            captures
                .get(1)
                .map(|digits| (digits.start(), digits.end(), digits.as_str().to_owned()))
        });
    let (Some(size), Some((start, end, numeric))) = (size, numeric) else {
        return class_name.to_owned();
    };
    let Ok(size_value) = size.parse::<f64>() else {
        return class_name.to_owned();
    };
    let Ok(numeric_value) = numeric.parse::<f64>() else {
        return class_name.to_owned();
    };
    if numeric_value * 4.0 != size_value {
        return class_name.to_owned();
    }
    let text_start = start.saturating_sub("text-".len());
    format!(
        "{}text-[{size}px]{}",
        &class_name[..text_start],
        &class_name[end..]
    )
}

/// `serializeTailwindClasses`.
pub fn serialize_tailwind_classes(node: &Element, theme_variables: &[String]) -> Option<String> {
    let style = serialize_style(node);
    if style.is_empty() {
        return None;
    }
    let options = TwirlOptions {
        theme_variables: theme_variables.to_vec(),
        ..TwirlOptions::default()
    };
    let class_name = valid_font_size_class(&twirlwind::twirl(&style, &options), &style);
    (!class_name.is_empty()).then_some(class_name)
}

fn serialize_attrs(node: &Element, options: &Options, theme_variables: &[String]) -> String {
    let style = serialize_style(node);
    let tailwind_class = if options.style == Some(HtmlStyle::Tailwind) {
        serialize_tailwind_classes(node, theme_variables)
    } else {
        None
    };
    let mut without_style = node.attrs.clone();
    without_style.shift_remove("style");
    let source_attrs = if options.style == Some(HtmlStyle::Tailwind) && tailwind_class.is_some() {
        without_style
    } else {
        node.attrs.clone()
    };
    let mut attrs: IndexMap<String, Option<String>> = source_attrs
        .into_iter()
        .map(|(key, value)| (key, Some(value)))
        .collect();
    if let Some(tailwind_class) = &tailwind_class {
        let existing = attrs.get("class").and_then(|value| value.as_deref());
        attrs.insert(
            "class".to_owned(),
            merge_class_names(&[existing, Some(tailwind_class)]),
        );
    }
    if !style.is_empty() && options.style != Some(HtmlStyle::Tailwind) {
        attrs.insert("style".to_owned(), Some(style));
    }
    let serialized: Vec<String> = attrs
        .iter()
        .filter(|(name, _)| !name.is_empty() && !unsafe_attribute_name(name))
        .filter_map(|(name, value)| {
            let value = value.as_ref()?;
            (!value.is_empty()).then(|| format!("{name}=\"{}\"", escape_attribute(value)))
        })
        .collect();
    if serialized.is_empty() {
        String::new()
    } else {
        format!(" {}", serialized.join(" "))
    }
}

/// Static HTML cannot play a shader, so its layer shows the still frame behind its content.
fn shader_frame(node: &Element) -> String {
    let Some(frame) = &node.shader_frame else {
        return String::new();
    };
    format!(
        "<img src=\"{}\" alt=\"\" style=\"position:absolute;inset:0;width:100%;height:100%;object-fit:cover;z-index:-1;border-radius:inherit;pointer-events:none\">",
        escape_attribute(frame)
    )
}

fn serialize_node(
    node: &Node,
    options: &Options,
    theme_variables: &[String],
    depth: usize,
) -> String {
    match node {
        Node::Text(text) => escape_text(text),
        Node::Element(element) => serialize_element(element, options, theme_variables, depth),
    }
}

fn serialize_element(
    node: &Element,
    options: &Options,
    theme_variables: &[String],
    depth: usize,
) -> String {
    // SVG names such as `linearGradient` keep their case, as an SVG parser needs them.
    let tag_name = safe_tag_name(&node.tag_name);
    let attrs = serialize_attrs(node, options, theme_variables);
    if VOID_ELEMENTS.contains(&tag_name.to_ascii_lowercase().as_str()) {
        return format!("<{tag_name}{attrs}>");
    }
    let mut children = Vec::new();
    let frame = shader_frame(node);
    if !frame.is_empty() {
        children.push(frame);
    }
    for child in &node.children {
        let serialized = serialize_node(child, options, theme_variables, depth + 1);
        if !serialized.is_empty() {
            children.push(serialized);
        }
    }
    let block = options.indent
        && !children.is_empty()
        && node
            .children
            .iter()
            .all(|child| !matches!(child, Node::Text(_)));
    if !block {
        return format!("<{tag_name}{attrs}>{}</{tag_name}>", children.join(""));
    }
    let inner = "  ".repeat(depth + 1);
    let outer = "  ".repeat(depth);
    let body = children
        .iter()
        .map(|child| format!("{inner}{child}"))
        .collect::<Vec<_>>()
        .join("\n");
    format!("<{tag_name}{attrs}>\n{body}\n{outer}</{tag_name}>")
}

pub fn serialize_html(document: &Document, options: &Options) -> String {
    let theme_variables = options
        .theme_variables
        .clone()
        .or_else(|| document.theme_variables.clone())
        .unwrap_or_default();
    let mut out = Vec::new();
    for child in &document.children {
        out.push(serialize_node(child, options, &theme_variables, 0));
    }
    let separator = if options.indent { "\n" } else { "" };
    out.join(separator)
}

#[cfg(test)]
mod tests;

/// The attributes an element node carries.
fn attrs_of(value: &serde_json::Value) -> IndexMap<String, String> {
    let mut attrs = IndexMap::new();
    if let Some(serde_json::Value::Object(entries)) = value.get("attrs") {
        for (name, attr) in entries {
            if let Some(text) = attr.as_str() {
                attrs.insert(name.clone(), text.to_owned());
            }
        }
    }
    attrs
}

/// A design document node as the serializer's tree: text, or an element with its children.
fn node_of(value: &serde_json::Value) -> Option<Node> {
    match value.get("type").and_then(serde_json::Value::as_str) {
        Some("text") => Some(Node::Text(
            value
                .get("text")
                .and_then(serde_json::Value::as_str)
                .unwrap_or_default()
                .to_owned(),
        )),
        Some("element") => {
            let children = value
                .get("children")
                .and_then(serde_json::Value::as_array)
                .map(|children| children.iter().filter_map(node_of).collect())
                .unwrap_or_default();
            Some(Node::Element(Box::new(Element {
                tag_name: value
                    .get("tagName")
                    .and_then(serde_json::Value::as_str)
                    .unwrap_or("div")
                    .to_owned(),
                attrs: attrs_of(value),
                children,
                inline_style: None,
                shader_frame: None,
            })))
        }
        _ => None,
    }
}

impl Document {
    /// The serializer's document for a design document's JSON, as `stateStylesToCSS` and
    /// `stateStylesToTailwind` write one.
    #[must_use]
    pub fn from_value(value: &serde_json::Value) -> Self {
        let children = value
            .get("children")
            .and_then(serde_json::Value::as_array)
            .map(|children| children.iter().filter_map(node_of).collect())
            .unwrap_or_default();
        Self {
            children,
            theme_variables: None,
        }
    }
}
