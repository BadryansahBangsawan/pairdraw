// @xmldom/xmldom 0.9.12 (https://github.com/xmldom/xmldom), mirrored in Rust. Its license:
//
// Copyright 2019 - present Christopher J. Brody and other contributors, as listed in: https://github.com/xmldom/xmldom/graphs/contributors
// Copyright 2012 - 2017 @jindw <jindw@xidea.org> and other contributors, as listed in: https://github.com/jindw/xmldom/graphs/contributors
//
// Permission is hereby granted, free of charge, to any person obtaining a copy of this software and associated documentation files (the "Software"), to deal in the Software without restriction, including without limitation the rights to use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of the Software, and to permit persons to whom the Software is furnished to do so, subject to the following conditions:
//
// The above copyright notice and this permission notice shall be included in all copies or substantial portions of the Software.
//
// THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.

//! `new DOMParser({ onError }).parseFromString(source, 'text/xml')` of xmldom 0.9.12, for an
//! `onError` that throws on every `error` and `fatalError` and ignores warnings: parsing stops at
//! the first error, which [`parse_from_string`] returns.
//!
//! Mirrored: line-ending normalization, the SAX parser for XML (tags, attributes and their
//! normalization, entity and character references, comments, CDATA, processing instructions, the
//! XML declaration, DOCTYPE with its internal subset), namespace scoping, the DOM checks that turn
//! a bad tree into a `fatalError` (`validateAndExtract`, one root, one doctype), attribute
//! replacement by namespace and local name, and the node tree with `textContent`.
//!
//! Left out: HTML mime types and HTML entities, the locator (line and column), warnings, recovery
//! after an error that `onError` does not throw for, and DOM mutation after parsing. Values that
//! entity references can make ill-formed UTF-16 (`&#xD800;`) are kept as UTF-16 code units.

#![forbid(unsafe_code)]

mod grammar;
mod sax;

/// The XML namespace, which the `xml` prefix is bound to.
pub const NAMESPACE_XML: &str = "http://www.w3.org/XML/1998/namespace";
/// The namespace of `xmlns` declarations.
pub const NAMESPACE_XMLNS: &str = "http://www.w3.org/2000/xmlns/";

/// The level `onError` is called with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    Error,
    FatalError,
}

/// The first error or fatal error xmldom reports for a source.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParseError {
    pub level: Level,
    pub message: String,
}

/// A node's index in its [`Document`]; the document itself is [`Document::ROOT`].
pub type NodeId = usize;

/// An attribute as `Attr` holds it: qualified name, namespace, local name, value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Attr {
    pub name: String,
    pub namespace: Option<Vec<u16>>,
    pub local_name: String,
    pub value: Vec<u16>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Element {
    pub tag_name: String,
    pub prefix: Option<String>,
    pub local_name: String,
    pub namespace: Option<Vec<u16>>,
    /// In `NamedNodeMap` order.
    pub attributes: Vec<Attr>,
}

impl Element {
    /// `getAttribute(name)`: the first attribute whose qualified name is `name`.
    pub fn get_attribute(&self, name: &str) -> Option<&[u16]> {
        let attr = self.attributes.iter().find(|a| a.name == name)?;
        Some(&attr.value)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NodeKind {
    Document,
    Element(Element),
    Text(Vec<u16>),
    CData(Vec<u16>),
    Comment(Vec<u16>),
    ProcessingInstruction(String),
    DocumentType(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Node {
    pub kind: NodeKind,
    pub parent: Option<NodeId>,
    pub children: Vec<NodeId>,
}

/// A parsed document: node 0 and the tree under it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Document {
    nodes: Vec<Node>,
}

impl Document {
    pub const ROOT: NodeId = 0;

    fn new() -> Self {
        let root = Node {
            kind: NodeKind::Document,
            parent: None,
            children: Vec::new(),
        };
        Self { nodes: vec![root] }
    }

    pub fn node(&self, id: NodeId) -> Option<&Node> {
        self.nodes.get(id)
    }

    /// The node's children in order, `firstChild` through `nextSibling`.
    pub fn children(&self, id: NodeId) -> &[NodeId] {
        self.nodes.get(id).map_or(&[], |n| &n.children)
    }

    /// The node as an element, when it is one.
    pub fn element(&self, id: NodeId) -> Option<&Element> {
        match &self.nodes.get(id)?.kind {
            NodeKind::Element(e) => Some(e),
            _ => None,
        }
    }

    /// `documentElement`.
    pub fn document_element(&self) -> Option<NodeId> {
        self.child_of_kind(Self::ROOT, |k| matches!(k, NodeKind::Element(_)))
    }

    fn child_of_kind(&self, id: NodeId, test: impl Fn(&NodeKind) -> bool) -> Option<NodeId> {
        self.children(id)
            .iter()
            .copied()
            .find(|&c| self.nodes.get(c).is_some_and(|n| test(&n.kind)))
    }

    /// `textContent` of an element: its text and CDATA descendants, in document order.
    pub fn text_content(&self, id: NodeId) -> Vec<u16> {
        let mut out = Vec::new();
        // Holds the nodes still to visit instead of recursing: a file chooses its own depth.
        let mut pending: Vec<NodeId> = self.children(id).iter().rev().copied().collect();
        while let Some(node) = pending.pop() {
            match self.nodes.get(node).map(|n| &n.kind) {
                Some(NodeKind::Text(t) | NodeKind::CData(t)) => out.extend_from_slice(t),
                Some(NodeKind::Element(_)) => {
                    pending.extend(self.children(node).iter().rev().copied());
                }
                _ => {}
            }
        }
        out
    }

    /// `parent.appendChild(node)` with the pre-insertion checks a parse can reach; a failed
    /// check is the `HierarchyRequestError` message.
    fn append(&mut self, parent: NodeId, kind: NodeKind) -> Result<NodeId, String> {
        let parent_is_document =
            matches!(self.node(parent).map(|n| &n.kind), Some(NodeKind::Document));
        if matches!(kind, NodeKind::DocumentType(_)) && !parent_is_document {
            return Err("Unexpected node type 10 for parent node type 1".into());
        }
        if parent_is_document {
            let has_element = self.document_element().is_some();
            let has_doctype = self
                .child_of_kind(parent, |k| matches!(k, NodeKind::DocumentType(_)))
                .is_some();
            match kind {
                NodeKind::Element(_) if has_element => {
                    return Err("Only one element can be added and only after doctype".into());
                }
                NodeKind::DocumentType(_) if has_doctype => {
                    return Err("Only one doctype is allowed".into());
                }
                NodeKind::DocumentType(_) if has_element => {
                    return Err("Doctype can not be appended since element is present".into());
                }
                _ => {}
            }
        }
        let id = self.nodes.len();
        self.nodes.push(Node {
            kind,
            parent: Some(parent),
            children: Vec::new(),
        });
        if let Some(p) = self.nodes.get_mut(parent) {
            p.children.push(id);
        }
        Ok(id)
    }
}

/// `parseFromString(source, 'text/xml')`: the document, or the first error or fatal error.
pub fn parse_from_string(source: &str) -> Result<Document, ParseError> {
    sax::parse(&normalize_line_endings(source))
}

/// `normalizeLineEndings`: `\r\n`, `\r\u0085`, and a lone `\r`, `\u0085`, ` ` or ` `
/// each become `\n`.
pub fn normalize_line_endings(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut chars = input.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\r' => {
                if matches!(chars.peek(), Some('\n' | '\u{85}')) {
                    chars.next();
                }
                out.push('\n');
            }
            '\u{85}' | '\u{2028}' | '\u{2029}' => out.push('\n'),
            c => out.push(c),
        }
    }
    out
}

/// JavaScript's `\s`: `WhiteSpace` and `LineTerminator`.
pub fn is_js_space(c: char) -> bool {
    matches!(
        c,
        '\t' | '\n' | '\u{b}' | '\u{c}' | '\r' | ' ' | '\u{a0}' | '\u{1680}' | '\u{2000}'
            ..='\u{200a}'
                | '\u{2028}'
                | '\u{2029}'
                | '\u{202f}'
                | '\u{205f}'
                | '\u{3000}'
                | '\u{feff}'
    )
}

#[cfg(test)]
mod tests;
