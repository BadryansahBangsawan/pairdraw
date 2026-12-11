//! `parseFragment` and `parse` of parse5 8 (`packages/dom-css/src/runtime/headless/runtime.ts`,
//! `import/html.ts`, `packages/core/src/io/formats/drawio/label.ts`) on html5ever 0.39, as the
//! tree the importers read: element names and attributes as parse5 reports them, text and comment
//! nodes, and a template's contents apart from its children. Both parsers follow the WHATWG
//! tree-construction algorithm with scripting enabled, so the trees agree; `html_parse` ops in the
//! E9 parity driver compare them on real and generated markup.

#![forbid(unsafe_code)]

use std::borrow::Cow;
use std::cell::{Ref, RefCell};

use html5ever::interface::tree_builder::{ElementFlags, NodeOrText, QuirksMode, TreeSink};
use html5ever::tendril::{StrTendril, TendrilSink};
use html5ever::tokenizer::TokenizerOpts;
use html5ever::{
    Attribute, LocalName, ParseOpts, QualName, local_name, ns, parse_document, parse_fragment,
};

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

enum Data {
    Document,
    Doctype(String, String, String),
    Text(String),
    Comment(String),
    Element {
        attrs: Vec<Attribute>,
        template: Option<usize>,
        annotation_xml_point: bool,
    },
}

struct Entry {
    data: Data,
    children: Vec<usize>,
    parent: Option<usize>,
}

/// The tree under construction: nodes by index, so a handle is a `usize` the builder may copy.
struct Sink {
    nodes: RefCell<Vec<Entry>>,
    names: RefCell<Vec<Option<QualName>>>,
}

impl Sink {
    fn new() -> Sink {
        let sink = Sink {
            nodes: RefCell::new(Vec::new()),
            names: RefCell::new(Vec::new()),
        };
        sink.alloc(Data::Document, None);
        sink
    }

    fn alloc(&self, data: Data, name: Option<QualName>) -> usize {
        let mut nodes = self.nodes.borrow_mut();
        nodes.push(Entry {
            data,
            children: Vec::new(),
            parent: None,
        });
        self.names.borrow_mut().push(name);
        nodes.len() - 1
    }

    fn detach(&self, id: usize) {
        let mut nodes = self.nodes.borrow_mut();
        if let Some(parent) = nodes[id].parent.take() {
            nodes[parent].children.retain(|&c| c != id);
        }
    }

    /// Adds `child` before `before` among `parent`'s children (or at the end), joining text to a
    /// text neighbour as the DOM does.
    fn insert(&self, parent: usize, before: Option<usize>, child: NodeOrText<usize>) {
        let child = match child {
            NodeOrText::AppendText(text) => {
                let mut nodes = self.nodes.borrow_mut();
                let at = Self::position(&nodes, parent, before);
                if at > 0 {
                    let previous = nodes[parent].children[at - 1];
                    if let Data::Text(existing) = &mut nodes[previous].data {
                        existing.push_str(&text);
                        return;
                    }
                }
                drop(nodes);
                self.alloc(Data::Text(text.to_string()), None)
            }
            NodeOrText::AppendNode(node) => node,
        };
        self.detach(child);
        let mut nodes = self.nodes.borrow_mut();
        let at = Self::position(&nodes, parent, before);
        nodes[parent].children.insert(at, child);
        nodes[child].parent = Some(parent);
    }

    fn position(nodes: &[Entry], parent: usize, before: Option<usize>) -> usize {
        let children = &nodes[parent].children;
        before
            .and_then(|sibling| children.iter().position(|c| *c == sibling))
            .unwrap_or(children.len())
    }
}

impl TreeSink for &Sink {
    type Handle = usize;
    type Output = ();
    type ElemName<'a>
        = Ref<'a, QualName>
    where
        Self: 'a;

    fn finish(self) -> Self::Output {}

    fn parse_error(&self, _: Cow<'static, str>) {}

    fn get_document(&self) -> usize {
        0
    }

    fn set_quirks_mode(&self, _: QuirksMode) {}

    fn same_node(&self, x: &usize, y: &usize) -> bool {
        x == y
    }

    fn elem_name<'a>(&'a self, target: &'a usize) -> Ref<'a, QualName> {
        Ref::map(self.names.borrow(), |names| {
            names[*target].as_ref().unwrap_or(&FALLBACK_NAME)
        })
    }

    fn get_template_contents(&self, target: &usize) -> usize {
        match &self.nodes.borrow()[*target].data {
            Data::Element {
                template: Some(content),
                ..
            } => *content,
            _ => *target,
        }
    }

    fn is_mathml_annotation_xml_integration_point(&self, target: &usize) -> bool {
        matches!(
            self.nodes.borrow()[*target].data,
            Data::Element {
                annotation_xml_point: true,
                ..
            }
        )
    }

    fn create_element(&self, name: QualName, attrs: Vec<Attribute>, flags: ElementFlags) -> usize {
        let template = flags.template.then(|| self.alloc(Data::Document, None));
        self.alloc(
            Data::Element {
                attrs,
                template,
                annotation_xml_point: flags.mathml_annotation_xml_integration_point,
            },
            Some(name),
        )
    }

    fn create_comment(&self, text: StrTendril) -> usize {
        self.alloc(Data::Comment(text.to_string()), None)
    }

    fn create_pi(&self, target: StrTendril, data: StrTendril) -> usize {
        // HTML has no processing instructions; the tokenizer turns `<?` into a comment.
        self.alloc(Data::Comment(format!("{target}{data}")), None)
    }

    fn append(&self, parent: &usize, child: NodeOrText<usize>) {
        self.insert(*parent, None, child);
    }

    fn append_before_sibling(&self, sibling: &usize, child: NodeOrText<usize>) {
        let Some(parent) = self.nodes.borrow()[*sibling].parent else {
            return;
        };
        self.insert(parent, Some(*sibling), child);
    }

    fn append_based_on_parent_node(
        &self,
        element: &usize,
        prev_element: &usize,
        child: NodeOrText<usize>,
    ) {
        if self.nodes.borrow()[*element].parent.is_some() {
            self.append_before_sibling(element, child);
        } else {
            self.append(prev_element, child);
        }
    }

    fn append_doctype_to_document(
        &self,
        name: StrTendril,
        public_id: StrTendril,
        system_id: StrTendril,
    ) {
        let doctype = self.alloc(
            Data::Doctype(
                name.to_string(),
                public_id.to_string(),
                system_id.to_string(),
            ),
            None,
        );
        self.insert(0, None, NodeOrText::AppendNode(doctype));
    }

    fn add_attrs_if_missing(&self, target: &usize, attrs: Vec<Attribute>) {
        if let Data::Element {
            attrs: existing, ..
        } = &mut self.nodes.borrow_mut()[*target].data
        {
            for attr in attrs {
                if !existing.iter().any(|e| e.name == attr.name) {
                    existing.push(attr);
                }
            }
        }
    }

    fn remove_from_parent(&self, target: &usize) {
        self.detach(*target);
    }

    fn reparent_children(&self, node: &usize, new_parent: &usize) {
        let moved = std::mem::take(&mut self.nodes.borrow_mut()[*node].children);
        for child in moved {
            self.nodes.borrow_mut()[child].parent = None;
            self.insert(*new_parent, None, NodeOrText::AppendNode(child));
        }
    }
}

static FALLBACK_NAME: QualName = QualName {
    prefix: None,
    ns: ns!(html),
    local: local_name!(""),
};

fn convert_children(sink: &Sink, id: usize) -> Vec<Node> {
    let children = sink.nodes.borrow()[id].children.clone();
    children
        .into_iter()
        .filter_map(|child| convert(sink, child))
        .collect()
}

fn convert(sink: &Sink, id: usize) -> Option<Node> {
    let nodes = sink.nodes.borrow();
    Some(match &nodes[id].data {
        Data::Document => return None,
        Data::Doctype(name, public_id, system_id) => Node::Doctype {
            name: name.clone(),
            public_id: public_id.clone(),
            system_id: system_id.clone(),
        },
        Data::Text(text) => Node::Text(text.clone()),
        Data::Comment(text) => Node::Comment(text.clone()),
        Data::Element {
            attrs, template, ..
        } => {
            let template = *template;
            let attrs: Vec<Attr> = attrs.iter().map(attr).collect();
            drop(nodes);
            let names = sink.names.borrow();
            let name = names[id].as_ref().unwrap_or(&FALLBACK_NAME);
            let tag = name.local.to_string();
            let namespace = name.ns.to_string();
            drop(names);
            Node::Element(Element {
                tag,
                namespace,
                attrs,
                children: if template.is_some() {
                    Vec::new()
                } else {
                    convert_children(sink, id)
                },
                content: template.map(|content| convert_children(sink, content)),
            })
        }
    })
}

fn attr(attribute: &Attribute) -> Attr {
    let namespace = attribute.name.ns.to_string();
    Attr {
        name: attribute.name.local.to_string(),
        value: attribute.value.to_string(),
        namespace: (!namespace.is_empty()).then_some(namespace),
        prefix: attribute.name.prefix.as_ref().map(ToString::to_string),
    }
}

/// parse5 keeps a leading byte order mark as text; html5ever drops it unless told not to.
fn opts() -> ParseOpts {
    ParseOpts {
        tokenizer: TokenizerOpts {
            discard_bom: false,
            ..Default::default()
        },
        ..Default::default()
    }
}

/// parse5's `parseFragment(html)`: the nodes of the fragment, parsed with a `template` as the
/// context element (parse5's default), so table parts and `<html>`/`<body>` tags parse as they
/// do inside a template.
pub fn parse_fragment_nodes(html: &str) -> Vec<Node> {
    let sink = Sink::new();
    let context = QualName::new(None, ns!(html), LocalName::from("template"));
    parse_fragment(&sink, opts(), context, Vec::new(), true).one(html);
    // html5ever builds an `html` root element for the fragment; its children are the fragment.
    let root = sink.nodes.borrow()[0].children.first().copied();
    root.map(|root| convert_children(&sink, root))
        .unwrap_or_default()
}

/// parse5's `parse(html)`: the document's children (doctype, comments and the `html` element).
pub fn parse_document_nodes(html: &str) -> Vec<Node> {
    let sink = Sink::new();
    parse_document(&sink, opts()).one(html);
    convert_children(&sink, 0)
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
