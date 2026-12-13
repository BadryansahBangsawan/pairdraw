//! parse5 8.0.1's `serialize` over the tree `html-dom` reads: the HTML string `parseFragment`
//! gives back, with void elements, foreign attribute prefixes, and the elements whose text is
//! written as it is.

use crate::Node;

/// parse5's `VOID_ELEMENTS`, by lowercase tag name.
const VOID_ELEMENTS: [&str; 18] = [
    "area", "base", "basefont", "bgsound", "br", "col", "embed", "frame", "hr", "img", "input",
    "keygen", "link", "meta", "param", "source", "track", "wbr",
];

const XML_NAMESPACE: &str = "http://www.w3.org/XML/1998/namespace";
const XMLNS_NAMESPACE: &str = "http://www.w3.org/2000/xmlns/";
const XLINK_NAMESPACE: &str = "http://www.w3.org/1999/xlink";
const HTML_NAMESPACE: &str = "http://www.w3.org/1999/xhtml";

/// `hasUnescapedText`: elements whose text is written without escaping.
fn has_unescaped_text(tag: &str) -> bool {
    matches!(
        tag,
        "script" | "style" | "xmp" | "iframe" | "noembed" | "noframes" | "plaintext" | "noscript"
    )
}

/// `escapeText` of `entities@8.0.0`: `&`, `<`, `>` and U+00A0.
pub fn escape_text(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for c in value.chars() {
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

/// `escapeAttribute`: `"`, `&` and U+00A0.
pub fn escape_attribute(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for c in value.chars() {
        match c {
            '"' => out.push_str("&quot;"),
            '&' => out.push_str("&amp;"),
            '\u{a0}' => out.push_str("&nbsp;"),
            _ => out.push(c),
        }
    }
    out
}

fn is_void(tag: &str, namespace: &str) -> bool {
    namespace == HTML_NAMESPACE && VOID_ELEMENTS.contains(&tag)
}

/// `serialize(nodes)`: every root written in order, as parse5's serializer writes them.
#[must_use]
pub fn serialize_nodes(nodes: &[Node]) -> String {
    serialize_children(nodes, None)
}

fn serialize_children(nodes: &[Node], parent: Option<(&str, &str)>) -> String {
    let mut out = String::new();
    for node in nodes {
        serialize_node(node, parent, &mut out);
    }
    out
}

fn serialize_node(node: &Node, parent: Option<(&str, &str)>, out: &mut String) {
    match node {
        Node::Text(text) => match parent {
            Some((tag, namespace)) if namespace == HTML_NAMESPACE && has_unescaped_text(tag) => {
                out.push_str(text);
            }
            _ => out.push_str(&escape_text(text)),
        },
        Node::Comment(text) => {
            out.push_str("<!--");
            out.push_str(text);
            out.push_str("-->");
        }
        Node::Doctype { name, .. } => {
            out.push_str("<!DOCTYPE ");
            out.push_str(name);
            out.push('>');
        }
        Node::Element(element) => {
            out.push('<');
            out.push_str(&element.tag);
            for attr in &element.attrs {
                out.push(' ');
                match attr.namespace.as_deref() {
                    Some(XML_NAMESPACE) => {
                        out.push_str("xml:");
                        out.push_str(&attr.name);
                    }
                    Some(XMLNS_NAMESPACE) => {
                        if attr.name != "xmlns" {
                            out.push_str("xmlns:");
                        }
                        out.push_str(&attr.name);
                    }
                    Some(XLINK_NAMESPACE) => {
                        out.push_str("xlink:");
                        out.push_str(&attr.name);
                    }
                    Some(_) => {
                        if let Some(prefix) = &attr.prefix {
                            out.push_str(prefix);
                            out.push(':');
                        }
                        out.push_str(&attr.name);
                    }
                    None => out.push_str(&attr.name),
                }
                out.push_str("=\"");
                out.push_str(&escape_attribute(&attr.value));
                out.push('"');
            }
            out.push('>');
            if is_void(&element.tag, &element.namespace) {
                return;
            }
            // An HTML template's children live in its content, apart from its children.
            let children = if element.tag == "template" && element.namespace == HTML_NAMESPACE {
                element.content.as_deref().unwrap_or(&element.children)
            } else {
                &element.children
            };
            out.push_str(&serialize_children(
                children,
                Some((&element.tag, &element.namespace)),
            ));
            out.push_str("</");
            out.push_str(&element.tag);
            out.push('>');
        }
    }
}
