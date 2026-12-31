//! `parseFragment` and `parse` of parse5 8 (`packages/dom-css/src/runtime/headless/runtime.ts`,
//! `import/html.ts`, `packages/core/src/io/formats/drawio/label.ts`), as the tree the importers
//! read: element names and attributes as parse5 reports them, text and comment nodes, and a
//! template's contents apart from its children.
//!
//! The parser is `rust/shared/parse5`, the line-for-line port of parse5 8.0.1's tokenizer and
//! tree builder, so the trees agree with the TypeScript original by construction. The
//! `html_parse` ops in the E9 parity driver compare them on real and generated markup.

#![forbid(unsafe_code)]

pub mod serialize;

use parse5::parser::{parse_document, parse_fragment};
use parse5::tree_adapters::default::{Arena, Node as Parse5Node};

/// An attribute as parse5 reports it: `name` is the local name of a foreign attribute such as
/// `xlink:href`, whose `prefix` and `namespace` are kept beside it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Attr {
    pub name: String,
    pub value: String,
    pub namespace: Option<String>,
    pub prefix: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Element {
    /// parse5's `tagName`: lowercase for HTML, case-adjusted for SVG.
    pub tag: String,
    /// parse5's `namespaceURI`.
    pub namespace: String,
    pub attrs: Vec<Attr>,
    pub children: Vec<Node>,
    /// A `template`'s `content`; its `children` stay empty.
    pub content: Option<Vec<Node>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Node {
    Text(String),
    Comment(String),
    Doctype {
        name: String,
        public_id: String,
        system_id: String,
    },
    Element(Element),
}

fn convert_attrs(attrs: &[parse5::common::token::Attr]) -> Vec<Attr> {
    attrs
        .iter()
        .map(|attr| Attr {
            name: attr.name.clone(),
            value: attr.value.clone(),
            namespace: attr.namespace.clone(),
            prefix: attr.prefix.clone(),
        })
        .collect()
}

/// How deep a tree is given out, as Chrome's parser bounds it. HTML from outside can nest without
/// end, and what walks a tree here does so on the stack.
pub const MAX_DEPTH: usize = 512;

fn convert_children(arena: &Arena, children: &[usize], depth: usize) -> Vec<Node> {
    let mut out = Vec::new();
    // At the limit, what is inside follows its element instead, read here without recursion.
    let mut pending: Vec<usize> = children.iter().rev().copied().collect();
    while let Some(id) = pending.pop() {
        let inside = match arena.node(id) {
            Parse5Node::Element { child_nodes, .. } if depth >= MAX_DEPTH => {
                let nests = child_nodes
                    .iter()
                    .any(|&child| matches!(arena.node(child), Parse5Node::Element { .. }));
                nests.then_some(child_nodes)
            }
            _ => None,
        };
        if let Some(inside) = inside {
            pending.extend(inside.iter().rev().copied());
        }
        out.extend(convert(arena, id, depth, inside.is_some()));
    }
    out
}

fn convert(arena: &Arena, id: usize, depth: usize, emptied: bool) -> Option<Node> {
    Some(match arena.node(id) {
        Parse5Node::Text { value, .. } => Node::Text(value.clone()),
        Parse5Node::Comment { data, .. } => Node::Comment(data.clone()),
        Parse5Node::DocumentType {
            name,
            public_id,
            system_id,
            ..
        } => Node::Doctype {
            name: name.clone(),
            public_id: public_id.clone(),
            system_id: system_id.clone(),
        },
        Parse5Node::Element {
            tag_name,
            namespace_uri,
            attrs,
            child_nodes,
            content,
            ..
        } => {
            let template_content = content.map(|content| match arena.node(content) {
                Parse5Node::DocumentFragment { child_nodes } if depth < MAX_DEPTH => {
                    convert_children(arena, child_nodes, depth + 1)
                }
                _ => Vec::new(),
            });
            Node::Element(Element {
                tag: tag_name.clone(),
                namespace: namespace_uri.clone(),
                attrs: convert_attrs(attrs),
                children: if template_content.is_some() || emptied {
                    Vec::new()
                } else {
                    convert_children(arena, child_nodes, depth + 1)
                },
                content: template_content,
            })
        }
        Parse5Node::Document { .. } | Parse5Node::DocumentFragment { .. } => return None,
    })
}

fn convert_document_children(arena: &Arena, id: usize) -> Vec<Node> {
    match arena.node(id) {
        Parse5Node::Document { child_nodes, .. } | Parse5Node::DocumentFragment { child_nodes } => {
            convert_children(arena, child_nodes, 0)
        }
        _ => Vec::new(),
    }
}

/// parse5's `parseFragment(html)`: the nodes of the fragment, parsed with a `template` as the
/// context element (parse5's default), so table parts and `<html>`/`<body>` tags parse as they
/// do inside a template.
pub fn parse_fragment_nodes(html: &str) -> Vec<Node> {
    let (arena, fragment) = parse_fragment(html);
    convert_document_children(&arena, fragment)
}

/// parse5's `parse(html)`: the document's children (doctype, comments and the `html` element).
pub fn parse_document_nodes(html: &str) -> Vec<Node> {
    let arena = parse_document(html);
    convert_document_children(&arena, 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tags(nodes: &[Node]) -> Vec<String> {
        nodes
            .iter()
            .map(|node| match node {
                Node::Element(element) => element.tag.clone(),
                Node::Text(text) => format!("#{text}"),
                _ => "?".to_owned(),
            })
            .collect()
    }

    #[test]
    fn keeps_a_leading_byte_order_mark() {
        assert!(
            matches!(&parse_fragment_nodes("\u{feff}a")[..], [Node::Text(t)] if t == "\u{feff}a")
        );
    }

    #[test]
    fn a_tree_nested_without_end_is_given_out_at_a_bounded_depth() {
        let html = format!("{}<b>deep</b>", "<div>".repeat(20_000));
        let mut level = parse_fragment_nodes(&html);
        let (mut depth, mut elements, mut text) = (0, 0, String::new());
        while !level.is_empty() {
            depth += 1;
            let mut below = Vec::new();
            for node in level {
                match node {
                    Node::Element(element) => {
                        elements += 1;
                        below.extend(element.children);
                    }
                    Node::Text(found) => text.push_str(&found),
                    _ => {}
                }
            }
            level = below;
        }
        assert!(depth <= MAX_DEPTH + 2, "{depth}");
        assert_eq!((elements, text.as_str()), (20_001, "deep"));
    }

    #[test]
    fn a_fragment_keeps_its_top_level_nodes() {
        assert_eq!(
            tags(&parse_fragment_nodes("<div>a</div>b<p>c")),
            ["div", "#b", "p"]
        );
    }

    #[test]
    fn a_document_has_html_head_and_body() {
        let nodes = parse_document_nodes("<!doctype html><style>a{}</style><p>x");
        assert!(matches!(nodes[0], Node::Doctype { .. }));
        let Node::Element(html) = &nodes[1] else {
            return;
        };
        assert_eq!(tags(&html.children), ["head", "body"]);
    }

    #[test]
    fn table_parts_parse_inside_a_template_context() {
        assert_eq!(tags(&parse_fragment_nodes("<tr><td>x")), ["tr"]);
    }
}
