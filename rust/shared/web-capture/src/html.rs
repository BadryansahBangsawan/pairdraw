//! `html.ts`: a capture as static HTML with inline styles.

use std::collections::HashSet;
use std::sync::LazyLock;

use html_dom::serialize::{escape_attribute, escape_text};
use serde_json::Value;

use crate::design_document::{
    WebCaptureDesignElement, WebCaptureDesignNode, web_capture_design_document,
};
use crate::format::WebCapture;
use crate::record::own_str;

static VOID_TAGS: LazyLock<HashSet<&'static str>> = LazyLock::new(|| {
    ["area", "br", "col", "hr", "img", "input", "source", "wbr"]
        .into_iter()
        .collect()
});

/// Tags whose start ends an open `<p>` when HTML is parsed, which would lift them out of it.
static CLOSES_PARAGRAPH: LazyLock<HashSet<&'static str>> = LazyLock::new(|| {
    [
        "address",
        "article",
        "aside",
        "blockquote",
        "details",
        "div",
        "dl",
        "fieldset",
        "figcaption",
        "figure",
        "footer",
        "form",
        "h1",
        "h2",
        "h3",
        "h4",
        "h5",
        "h6",
        "header",
        "hgroup",
        "hr",
        "main",
        "menu",
        "nav",
        "ol",
        "p",
        "pre",
        "section",
        "table",
        "ul",
    ]
    .into_iter()
    .collect()
});

/// The tag an element is written with. A script can put a block inside a `<p>`, as the capture's
/// own spacers around a margined box do, but parsing would end the paragraph there; a `<div>`
/// holds it in place, and the element's styles say how it lays out either way.
fn written_tag(element: &WebCaptureDesignElement) -> String {
    let holds_block = element.children.iter().any(|child| match child {
        WebCaptureDesignNode::Element(child) => CLOSES_PARAGRAPH.contains(child.tag_name.as_str()),
        WebCaptureDesignNode::Text(_) => false,
    });
    if element.tag_name == "p" && holds_block {
        "div".to_owned()
    } else {
        element.tag_name.clone()
    }
}

/// `webCaptureToHTML` options.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WebCaptureHtmlOptions {
    /// Keep inlined images; without them an image keeps only its size and description.
    pub images: Option<bool>,
}

fn style_attribute(style: &serde_json::Map<String, Value>) -> String {
    style
        .iter()
        .map(|(property, value)| format!("{property}: {}", value.as_str().unwrap_or("")))
        .collect::<Vec<_>>()
        .join("; ")
}

fn attributes(element: &WebCaptureDesignElement, options: WebCaptureHtmlOptions) -> String {
    let mut attrs = element.attrs.clone();
    if options.images == Some(false)
        && own_str(&attrs, "src").is_some_and(|src| src.starts_with("data:"))
    {
        attrs.shift_remove("src");
    }
    // A captured field holds the text it showed; an `<input>` holds it as its value.
    if element.tag_name == "input" {
        let text: String = element
            .children
            .iter()
            .filter_map(|child| match child {
                WebCaptureDesignNode::Text(text) => Some(text.text.as_str()),
                WebCaptureDesignNode::Element(_) => None,
            })
            .collect();
        if !text.is_empty() {
            attrs.insert("value".into(), Value::String(text));
        }
    }
    let style = style_attribute(&element.computed_style);
    if !style.is_empty() {
        attrs.insert("style".into(), Value::String(style));
    }
    attrs
        .iter()
        .map(|(name, value)| {
            format!(
                " {name}=\"{}\"",
                escape_attribute(value.as_str().unwrap_or(""))
            )
        })
        .collect()
}

fn serialize(node: &WebCaptureDesignNode, options: WebCaptureHtmlOptions) -> String {
    match node {
        WebCaptureDesignNode::Text(text) => escape_text(&text.text),
        WebCaptureDesignNode::Element(element) => {
            let tag = written_tag(element);
            let open = format!("<{tag}{}>", attributes(element, options));
            if VOID_TAGS.contains(tag.as_str()) {
                return open;
            }
            let children: String = element
                .children
                .iter()
                .map(|child| serialize(child, options))
                .collect();
            format!("{open}{children}</{tag}>")
        }
    }
}

/// The capture as static HTML whose elements carry their styles inline, for applications that
/// read clipboard HTML but not the capture itself, and for importing it as HTML. It is the styled
/// DOM a paste builds layers from, so the HTML importer reads the capture as the paste does.
pub fn web_capture_to_html(capture: &WebCapture, options: WebCaptureHtmlOptions) -> String {
    let document = web_capture_design_document(capture);
    document
        .children
        .iter()
        .map(|node| serialize(node, options))
        .collect()
}

/// Reads the `images` option the way the driver passes it (`undefined` means keep them).
pub fn html_options(images: Option<&Value>) -> WebCaptureHtmlOptions {
    WebCaptureHtmlOptions {
        images: images.and_then(Value::as_bool),
    }
}
