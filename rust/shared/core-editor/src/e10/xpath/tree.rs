//! The XPath data model over one page: each layer is an element named by its type, a document
//! node holds the page, and the queryable attributes hang off their layer.

use std::collections::HashMap;

use scene_graph::scene::Graph;
use scene_graph::types::JsString;

use super::Failure;
use super::ast::Axis;
use crate::e8::value::{self, V};

pub(crate) const ATTRIBUTES: [&str; 27] = [
    "id",
    "name",
    "width",
    "height",
    "x",
    "y",
    "visible",
    "opacity",
    "cornerRadius",
    "fontSize",
    "fontFamily",
    "fontWeight",
    "textDirection",
    "layoutMode",
    "layoutDirection",
    "itemSpacing",
    "paddingTop",
    "paddingBottom",
    "paddingLeft",
    "paddingRight",
    "strokeWeight",
    "rotation",
    "locked",
    "blendMode",
    "text",
    "lineHeight",
    "letterSpacing",
];

/// JS's `Cannot read properties of undefined (reading '...')` for a facade call fontoxpath makes
/// on the document and this model cannot answer.
pub(crate) fn js_missing(method: &str) -> Failure {
    Failure::Query(format!(
        "Cannot read properties of undefined (reading '{method}')"
    ))
}

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub(crate) enum Node {
    Doc,
    Element(JsString),
    Attribute(JsString, usize),
}

pub(crate) struct Tree<'g> {
    pub graph: &'g Graph,
    page: JsString,
    order: HashMap<JsString, usize>,
    parents: HashMap<JsString, Option<JsString>>,
    children: HashMap<JsString, Vec<JsString>>,
    attributes: HashMap<JsString, Vec<(&'static str, String)>>,
}

fn number_text(value: f64) -> String {
    emit::js::number_to_string(value)
}

pub(crate) fn lossy(text: &[u16]) -> String {
    String::from_utf16_lossy(text)
}

/// `String(value)` of an attribute value; `None` for what the original skips.
fn attribute_text(value: &V) -> Option<String> {
    Some(match value {
        V::Undef | V::Null => return None,
        V::Str(text) => lossy(text),
        V::Num(n) => number_text(*n),
        V::Bool(b) => b.to_string(),
        V::Arr(_) | V::Obj(_) => value::encode(value),
        _ => return None,
    })
}

impl<'g> Tree<'g> {
    pub fn new(graph: &'g Graph, page: &JsString) -> Self {
        let mut tree = Tree {
            graph,
            page: page.clone(),
            order: HashMap::new(),
            parents: HashMap::new(),
            children: HashMap::new(),
            attributes: HashMap::new(),
        };
        tree.map();
        tree.collect_attributes();
        tree
    }

    fn map(&mut self) {
        self.parents.insert(self.page.clone(), None);
        let mut next = 0_usize;
        let mut stack = vec![self.page.clone()];
        while let Some(id) = stack.pop() {
            self.order.insert(id.clone(), next);
            next += 1;
            let kids = self.raw_children(&id);
            self.children.insert(id.clone(), kids.clone());
            for kid in kids.iter().rev() {
                self.parents.insert(kid.clone(), Some(id.clone()));
                stack.push(kid.clone());
            }
        }
    }

    fn raw_children(&self, id: &JsString) -> Vec<JsString> {
        self.graph
            .node(id)
            .and_then(|node| node.child_ids.value().cloned())
            .unwrap_or_default()
            .into_iter()
            .filter(|child| self.graph.node(child).is_some())
            .collect()
    }

    fn collect_attributes(&mut self) {
        for (id, _) in self.order.clone() {
            let Some(node) = self.graph.node(&id) else {
                continue;
            };
            let fields = value::node_object(node);
            let font_size = match fields.get("fontSize") {
                V::Num(n) => n,
                _ => f64::NAN,
            };
            let length = |key: &str| -> Option<f64> {
                let length = fields.get(key);
                let amount = match length.get("value") {
                    V::Num(n) => n,
                    _ => return None,
                };
                match length.get("unit") {
                    V::Str(unit) if lossy(&unit) == "PIXELS" => Some(amount),
                    _ => Some(amount / 100.0 * font_size),
                }
            };
            let mut found = Vec::new();
            for name in ATTRIBUTES {
                let raw = match name {
                    "lineHeight" | "letterSpacing" => match fields.get(name) {
                        V::Undef | V::Null => V::Undef,
                        _ => length(name).map_or(V::Undef, V::Num),
                    },
                    _ => fields.get(name),
                };
                if let Some(text) = attribute_text(&raw) {
                    found.push((name, text));
                }
            }
            self.attributes.insert(id, found);
        }
    }

    pub fn kind(&self, id: &JsString) -> String {
        self.graph
            .node(id)
            .map(|node| crate::kind(node).to_owned())
            .unwrap_or_default()
    }

    pub fn attributes(&self, id: &JsString) -> &[(&'static str, String)] {
        self.attributes.get(id).map_or(&[], Vec::as_slice)
    }

    pub fn children(&self, node: &Node) -> Vec<Node> {
        match node {
            Node::Doc => vec![Node::Element(self.page.clone())],
            Node::Element(id) => self
                .children
                .get(id)
                .map(|kids| kids.iter().cloned().map(Node::Element).collect())
                .unwrap_or_default(),
            Node::Attribute(..) => Vec::new(),
        }
    }

    pub fn parent(&self, node: &Node) -> Option<Node> {
        match node {
            Node::Doc => None,
            Node::Element(id) => {
                if *id == self.page {
                    Some(Node::Doc)
                } else {
                    self.parents.get(id).cloned().flatten().map(Node::Element)
                }
            }
            Node::Attribute(id, _) => Some(Node::Element(id.clone())),
        }
    }

    pub fn order_of(&self, id: &JsString) -> usize {
        self.order.get(id).copied().unwrap_or(usize::MAX)
    }

    /// Document order of an attribute: (owner position, attribute index).
    fn attr_position(&self, id: &JsString, index: usize) -> (usize, usize) {
        (self.order_of(id), index)
    }

    pub fn descendants(&self, node: &Node, out: &mut Vec<Node>) {
        for child in self.children(node) {
            out.push(child.clone());
            self.descendants(&child, out);
        }
    }

    /// All non-attribute nodes of the page in document order.
    pub fn flat(&self) -> Vec<Node> {
        let mut ordered: Vec<&JsString> = self.order.keys().collect();
        ordered.sort_by_key(|id| self.order_of(id));
        std::iter::once(Node::Doc)
            .chain(ordered.into_iter().map(|id| Node::Element(id.clone())))
            .collect()
    }

    pub fn string_value(&self, node: &Node) -> String {
        match node {
            // No layer holds a text node, so an element's string value is empty.
            Node::Doc | Node::Element(_) => String::new(),
            Node::Attribute(id, index) => self
                .attributes(id)
                .get(*index)
                .map(|(_, text)| text.clone())
                .unwrap_or_default(),
        }
    }

    pub fn name_of(&self, node: &Node) -> String {
        match node {
            Node::Doc => String::new(),
            Node::Element(id) => self.kind(id),
            // fontoxpath's `name()` answers "" for these facade attributes.
            Node::Attribute(..) => String::new(),
        }
    }

    pub fn local_name_of(&self, node: &Node) -> String {
        match node {
            Node::Doc => String::new(),
            Node::Element(id) => self.kind(id),
            Node::Attribute(id, index) => self
                .attributes(id)
                .get(*index)
                .map(|(name, _)| (*name).to_owned())
                .unwrap_or_default(),
        }
    }

    /// Fontoxpath's document-order sort. Attributes sort by local name first, then owner position,
    /// then facade index; a set that mixes attributes with other nodes makes the reference throw.
    pub fn sort(&self, mut nodes: Vec<Node>) -> Result<Vec<Node>, Failure> {
        let attributes = nodes.iter().any(|n| matches!(n, Node::Attribute(..)));
        let others = nodes.len()
            != nodes
                .iter()
                .filter(|n| matches!(n, Node::Attribute(..)))
                .count();
        if attributes && others {
            return Err(js_missing("node"));
        }
        if attributes {
            let named = |n: &Node| match n {
                Node::Attribute(id, index) => {
                    let local = self
                        .attributes(id)
                        .get(*index)
                        .map(|(name, _)| *name)
                        .unwrap_or("");
                    (local.to_owned(), self.order_of(id), *index)
                }
                _ => (String::new(), 0, 0),
            };
            nodes.sort_by_key(named);
        } else {
            nodes.sort_by_key(|node| match node {
                Node::Doc => (0, 0),
                Node::Element(id) => (self.order_of(id) + 1, 0),
                Node::Attribute(id, index) => {
                    let (owner, index) = self.attr_position(id, *index);
                    (owner + 1, index)
                }
            });
        }
        nodes.dedup();
        Ok(nodes)
    }

    pub fn axis(&self, axis: Axis, from: &Node) -> Vec<Node> {
        match axis {
            Axis::Child => self.children(from),
            Axis::Descendant => {
                let mut out = Vec::new();
                self.descendants(from, &mut out);
                out
            }
            Axis::DescendantOrSelf => {
                let mut out = vec![from.clone()];
                self.descendants(from, &mut out);
                out
            }
            Axis::Self_ => vec![from.clone()],
            Axis::Parent => self.parent(from).into_iter().collect(),
            Axis::Ancestor | Axis::AncestorOrSelf => {
                let mut out = Vec::new();
                if axis == Axis::AncestorOrSelf {
                    out.push(from.clone());
                }
                let mut current = self.parent(from);
                while let Some(node) = current {
                    current = self.parent(&node);
                    out.push(node);
                }
                out
            }
            Axis::FollowingSibling | Axis::PrecedingSibling => {
                let Some(parent) = self.parent(from) else {
                    return Vec::new();
                };
                if matches!(from, Node::Attribute(..)) {
                    return Vec::new();
                }
                let siblings = self.children(&parent);
                let Some(at) = siblings.iter().position(|n| n == from) else {
                    return Vec::new();
                };
                match axis {
                    Axis::FollowingSibling => siblings[at + 1..].to_vec(),
                    _ => {
                        // A reverse axis yields reverse document order (nearest first).
                        let mut before = siblings[..at].to_vec();
                        before.reverse();
                        before
                    }
                }
            }
            Axis::Attribute => match from {
                Node::Element(id) => (0..self.attributes(id).len())
                    .map(|i| Node::Attribute(id.clone(), i))
                    .collect(),
                _ => Vec::new(),
            },
            Axis::Following | Axis::Preceding => {
                let anchor = match from {
                    Node::Attribute(id, _) => Node::Element(id.clone()),
                    other => other.clone(),
                };
                let flat = self.flat();
                let Some(at) = flat.iter().position(|n| *n == anchor) else {
                    return Vec::new();
                };
                let ancestors: Vec<Node> = match axis {
                    Axis::Following => {
                        let mut excluded = Vec::new();
                        self.descendants(&anchor, &mut excluded);
                        flat[at + 1..]
                            .iter()
                            .filter(|n| !excluded.contains(n))
                            .cloned()
                            .collect()
                    }
                    _ => {
                        let mut excluded = Vec::new();
                        let mut current = self.parent(&anchor);
                        while let Some(node) = current {
                            excluded.push(node.clone());
                            current = self.parent(&node);
                        }
                        let mut before: Vec<Node> = flat[..at]
                            .iter()
                            .filter(|n| !excluded.contains(n))
                            .cloned()
                            .collect();
                        before.reverse();
                        before
                    }
                };
                ancestors
            }
        }
    }

    /// `fn:root`.
    pub fn root(&self, node: &Node) -> Node {
        let mut current = node.clone();
        while let Some(parent) = self.parent(&current) {
            current = parent;
        }
        current
    }

    pub fn has_children(&self, node: &Node) -> bool {
        !self.children(node).is_empty()
    }
}
