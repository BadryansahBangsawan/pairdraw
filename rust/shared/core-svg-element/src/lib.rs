//! The xmldom element walkers of `packages/core/src/icons/svg/` (`presentation.ts`, `scope.ts`,
//! `text.ts`) and `parseSVGFragment` (`packages/core/src/io/formats/svg/document.ts:27`), for the
//! ports that read SVG markup as its elements.
//!
//! The walkers read a [`Tree`]: the elements, text and CDATA of an xmldom document, either parsed
//! ([`parse_svg_fragment`], on the shared `xmldom` mirror) or built the way
//! `DOMImplementation.createDocument` and `createElementNS` build one ([`Tree::create_element_ns`]).
//! Only what the walkers read is kept: the qualified and local name, attributes by qualified name,
//! and child order. Text and attribute values keep their UTF-16 code units, lone surrogates an
//! entity reference makes (`&#xD800;`) included, and serialise as the `$utf16` marker.

#![forbid(unsafe_code)]

pub mod extract;
pub mod icon_data;
mod presentation;
mod text;

use std::sync::LazyLock;

pub use presentation::{
    DEFAULT_PRESENTATION, Layer, LayerKind, Presentation, combined_transform, element_layer,
    inline_style, num, presentation_for, presentation_visible,
};
pub use text::{Anchor, Decoration, TextPiece, TextRun, collect_text_pieces};

/// A node's index in its [`Tree`].
pub type NodeId = usize;

/// The SVG namespace.
pub const SVG_NAMESPACE: &str = "http://www.w3.org/2000/svg";

/// An element as the walkers read it.
#[derive(Clone, Debug, PartialEq)]
pub struct Element {
    /// `localName || tagName`; `None` for an element created with a name that is not a string
    /// (an array that converts to a valid name), which equals no tag name.
    pub tag: Option<String>,
    /// Attributes by qualified name, in `NamedNodeMap` order; names are unique. The Rust text is
    /// the lossy form `getAttribute` callers read; `units` keeps the UTF-16 value.
    attributes: Vec<(String, String, Vec<u16>)>,
}

impl Element {
    /// `getAttribute(name)`.
    pub fn get_attribute(&self, name: &str) -> Option<&str> {
        self.attributes
            .iter()
            .find(|(n, _, _)| n == name)
            .map(|(_, text, _)| text.as_str())
    }

    /// `getAttribute(name)` with the value's UTF-16 code units kept.
    pub fn get_attribute_units(&self, name: &str) -> Option<&[u16]> {
        self.attributes
            .iter()
            .find(|(n, _, _)| n == name)
            .map(|(_, _, units)| units.as_slice())
    }

    /// `hasAttribute(name)`.
    pub fn has_attribute(&self, name: &str) -> bool {
        self.get_attribute(name).is_some()
    }

    /// Whether the element's tag is `name`.
    pub fn is(&self, name: &str) -> bool {
        self.tag.as_deref() == Some(name)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    Element(Element),
    /// A text or CDATA node's `nodeValue`, in UTF-16 code units.
    Text(Vec<u16>),
    /// A comment, processing instruction or doctype.
    Other,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Node {
    pub kind: Kind,
    pub children: Vec<NodeId>,
}

/// The nodes of one document.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tree {
    nodes: Vec<Node>,
}

/// A `DOMException` as `createElementNS` throws it: `"DOMException: <message>"`.
fn dom_exception(message: &str) -> String {
    format!("DOMException: {message}")
}

/// The ASCII names `createElementNS` can be given here (they pass `/^[A-Za-z][\w:.-]*$/`):
/// whether `name` is a `QName`, an `NCName` with at most one `:` inside.
fn is_ascii_qname(name: &str) -> bool {
    let nc_name = |part: &str| {
        let mut chars = part.chars();
        chars
            .next()
            .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
            && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-'))
    };
    match name.split_once(':') {
        Some((prefix, local)) => nc_name(prefix) && nc_name(local),
        None => nc_name(name),
    }
}

impl Tree {
    /// An empty document.
    pub fn new() -> Self {
        Self::default()
    }

    pub fn node(&self, id: NodeId) -> Option<&Node> {
        self.nodes.get(id)
    }

    /// The node as an element, when it is one.
    pub fn element(&self, id: NodeId) -> Option<&Element> {
        match &self.nodes.get(id)?.kind {
            Kind::Element(e) => Some(e),
            _ => None,
        }
    }

    /// `childNodes`.
    pub fn children(&self, id: NodeId) -> &[NodeId] {
        self.nodes.get(id).map_or(&[], |n| &n.children)
    }

    /// `getElementsByTagName('*')`: the element descendants of `id`, in document order.
    pub fn descendant_elements(&self, id: NodeId) -> Vec<NodeId> {
        let mut out = Vec::new();
        let mut stack: Vec<NodeId> = self.children(id).iter().rev().copied().collect();
        while let Some(next) = stack.pop() {
            if self.element(next).is_some() {
                out.push(next);
                stack.extend(self.children(next).iter().rev());
            }
        }
        out
    }

    fn push(&mut self, kind: Kind) -> NodeId {
        self.nodes.push(Node {
            kind,
            children: Vec::new(),
        });
        self.nodes.len() - 1
    }

    /// `document.createElementNS(SVG_NAMESPACE, qualifiedName)` for a string name that passes
    /// `/^[A-Za-z][\w:.-]*$/`, with the `DOMException`s `validateAndExtract` throws.
    pub fn create_element_ns(&mut self, qualified_name: &str) -> Result<NodeId, String> {
        if !is_ascii_qname(qualified_name) {
            return Err(dom_exception(&format!(
                "invalid character in qualified name \"{qualified_name}\""
            )));
        }
        let (prefix, local) = match qualified_name.split_once(':') {
            Some((prefix, local)) => (Some(prefix), local),
            None => (None, qualified_name),
        };
        if prefix == Some("xml") {
            return Err(dom_exception(
                "prefix is \"xml\" and namespace is not the XML namespace",
            ));
        }
        if prefix == Some("xmlns") || qualified_name == "xmlns" {
            return Err(dom_exception(
                "either qualifiedName or prefix is \"xmlns\" and namespace is not the XMLNS namespace",
            ));
        }
        Ok(self.push(Kind::Element(Element {
            tag: Some(local.to_owned()),
            attributes: Vec::new(),
        })))
    }

    /// `createElementNS(SVG_NAMESPACE, qualifiedName)` for an array whose string `name` passes
    /// `/^[A-Za-z][\w:.-]*$/`: the name must be a `QName`, and the element's tag is no string (see
    /// [`Element::tag`]).
    pub fn create_opaque_element(&mut self, name: &str) -> Result<NodeId, String> {
        if !is_ascii_qname(name) {
            return Err(dom_exception(&format!(
                "invalid character in qualified name \"{name}\""
            )));
        }
        Ok(self.push(Kind::Element(Element {
            tag: None,
            attributes: Vec::new(),
        })))
    }

    /// `element.setAttribute(name, value)`: replaces the value of an attribute of that name.
    pub fn set_attribute(&mut self, id: NodeId, name: &str, value: &[u16]) {
        let Some(Node {
            kind: Kind::Element(element),
            ..
        }) = self.nodes.get_mut(id)
        else {
            return;
        };
        let text = String::from_utf16_lossy(value);
        match element.attributes.iter_mut().find(|(n, _, _)| n == name) {
            Some((_, old, units)) => {
                *old = text;
                *units = value.to_vec();
            }
            None => element
                .attributes
                .push((name.to_owned(), text, value.to_vec())),
        }
    }

    /// `parent.appendChild(child)` for a new child.
    pub fn append_child(&mut self, parent: NodeId, child: NodeId) {
        if let Some(node) = self.nodes.get_mut(parent) {
            node.children.push(child);
        }
    }

    /// The tree of a parsed document, and its `documentElement`.
    pub fn from_document(document: &xmldom::Document) -> (Tree, Option<NodeId>) {
        let mut tree = Tree::new();
        let root = document
            .document_element()
            .map(|id| tree.copy_node(document, id));
        (tree, root)
    }

    fn copy_node(&mut self, document: &xmldom::Document, id: xmldom::NodeId) -> NodeId {
        let kind = match document.node(id).map(|n| &n.kind) {
            Some(xmldom::NodeKind::Element(e)) => Kind::Element(Element {
                tag: Some(if e.local_name.is_empty() {
                    e.tag_name.clone()
                } else {
                    e.local_name.clone()
                }),
                attributes: e
                    .attributes
                    .iter()
                    .map(|a| {
                        (
                            a.name.clone(),
                            String::from_utf16_lossy(&a.value),
                            a.value.clone(),
                        )
                    })
                    .collect(),
            }),
            Some(xmldom::NodeKind::Text(t) | xmldom::NodeKind::CData(t)) => Kind::Text(t.clone()),
            _ => Kind::Other,
        };
        let copy = self.push(kind);
        for &child in document.children(id) {
            let child = self.copy_node(document, child);
            self.append_child(copy, child);
        }
        copy
    }
}

/// JavaScript's `\s`, as a regex class body.
const JS_SPACE: &str = r"\t\n\x0B\x0C\r    -     　﻿";

/// `XML_PROLOG` (`document.ts:24`): an XML declaration or doctype at the start.
static XML_PROLOG: LazyLock<Option<regex::Regex>> = LazyLock::new(|| {
    regex::Regex::new(&format!(
        r"(?i)^[{JS_SPACE}]*(?:<\?xml[^>]*\?>[{JS_SPACE}]*)?(?:<!DOCTYPE[^>\[]*(?:\[[^\]]*\])?[{JS_SPACE}]*>)?"
    ))
    .ok()
});

/// `parseSVGFragment(source)` (`document.ts:27`): the markup inside an `<svg>` in the SVG
/// namespace, parsed by xmldom with an `onError` that throws on errors; `None` when it fails.
/// Returns the tree and its `documentElement`.
pub fn parse_svg_fragment(source: &str) -> Option<(Tree, NodeId)> {
    let prolog_end = XML_PROLOG
        .as_ref()
        .and_then(|re| re.find(source))
        .map_or(0, |m| m.end());
    let markup = format!(
        "<svg xmlns=\"{SVG_NAMESPACE}\">{}</svg>",
        &source[prolog_end..]
    );
    let document = xmldom::parse_from_string(&markup).ok()?;
    let (tree, root) = Tree::from_document(&document);
    Some((tree, root?))
}

/// `String.prototype.trim`.
pub fn trim(s: &str) -> &str {
    s.trim_matches(js_value::ops::is_js_space)
}

/// `${n}`: JavaScript's number to string.
pub fn fmt(n: f64) -> String {
    js_json::number_to_string(n)
}

#[cfg(test)]
mod tests;
