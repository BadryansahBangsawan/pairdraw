//! `dist/tree-adapters/default.js` on an arena: nodes by index.

use crate::common::html::DocumentMode;
use crate::common::token::Attr;

use super::TreeAdapter;

/// A parse5 default-tree node (`default.js`'s node objects).
#[derive(Clone, Debug)]
pub enum Node {
    Document {
        mode: DocumentMode,
        child_nodes: Vec<usize>,
    },
    DocumentFragment {
        child_nodes: Vec<usize>,
    },
    Element {
        tag_name: String,
        namespace_uri: String,
        attrs: Vec<Attr>,
        child_nodes: Vec<usize>,
        parent_node: Option<usize>,
        /// The `template`'s `content` element (`setTemplateContent`), when it is a template.
        content: Option<usize>,
    },
    Comment {
        data: String,
        parent_node: Option<usize>,
    },
    Text {
        value: String,
        parent_node: Option<usize>,
    },
    DocumentType {
        name: String,
        public_id: String,
        system_id: String,
        parent_node: Option<usize>,
    },
}

/// The default tree adapter's arena.
#[derive(Debug, Default)]
pub struct Arena {
    pub nodes: Vec<Node>,
}

impl Arena {
    pub fn new() -> Arena {
        Arena { nodes: Vec::new() }
    }

    pub fn node(&self, id: usize) -> &Node {
        &self.nodes[id]
    }

    pub fn node_mut(&mut self, id: usize) -> &mut Node {
        &mut self.nodes[id]
    }

    fn alloc(&mut self, node: Node) -> usize {
        self.nodes.push(node);
        self.nodes.len() - 1
    }

    fn child_list(&self, node: usize) -> Option<&Vec<usize>> {
        match &self.nodes[node] {
            Node::Document { child_nodes, .. }
            | Node::DocumentFragment { child_nodes }
            | Node::Element { child_nodes, .. } => Some(child_nodes),
            _ => None,
        }
    }

    fn child_list_mut(&mut self, node: usize) -> Option<&mut Vec<usize>> {
        match &mut self.nodes[node] {
            Node::Document { child_nodes, .. }
            | Node::DocumentFragment { child_nodes }
            | Node::Element { child_nodes, .. } => Some(child_nodes),
            _ => None,
        }
    }

    fn set_parent(&mut self, node: usize, parent: Option<usize>) {
        match &mut self.nodes[node] {
            Node::Element { parent_node, .. }
            | Node::Comment { parent_node, .. }
            | Node::Text { parent_node, .. }
            | Node::DocumentType { parent_node, .. } => *parent_node = parent,
            Node::Document { .. } | Node::DocumentFragment { .. } => {}
        }
    }
}

impl TreeAdapter for Arena {
    fn create_document(&mut self) -> usize {
        self.alloc(Node::Document {
            mode: DocumentMode::NoQuirks,
            child_nodes: Vec::new(),
        })
    }

    fn create_document_fragment(&mut self) -> usize {
        self.alloc(Node::DocumentFragment {
            child_nodes: Vec::new(),
        })
    }

    fn create_element(&mut self, tag_name: &str, namespace_uri: &str, attrs: Vec<Attr>) -> usize {
        self.alloc(Node::Element {
            tag_name: tag_name.to_owned(),
            namespace_uri: namespace_uri.to_owned(),
            attrs,
            child_nodes: Vec::new(),
            parent_node: None,
            content: None,
        })
    }

    fn create_comment_node(&mut self, data: &str) -> usize {
        self.alloc(Node::Comment {
            data: data.to_owned(),
            parent_node: None,
        })
    }

    fn create_text_node(&mut self, value: &str) -> usize {
        self.alloc(Node::Text {
            value: value.to_owned(),
            parent_node: None,
        })
    }

    fn append_child(&mut self, parent_node: usize, new_node: usize) {
        if let Some(children) = self.child_list_mut(parent_node) {
            children.push(new_node);
        }
        self.set_parent(new_node, Some(parent_node));
    }

    fn insert_before(&mut self, parent_node: usize, new_node: usize, reference_node: usize) {
        if let Some(children) = self.child_list_mut(parent_node) {
            let at = children
                .iter()
                .position(|&child| child == reference_node)
                .unwrap_or(children.len());
            children.insert(at, new_node);
        }
        self.set_parent(new_node, Some(parent_node));
    }

    fn set_template_content(&mut self, template_element: usize, content_element: usize) {
        if let Node::Element { content, .. } = &mut self.nodes[template_element] {
            *content = Some(content_element);
        }
    }

    fn get_template_content(&mut self, template_element: usize) -> usize {
        match &self.nodes[template_element] {
            Node::Element {
                content: Some(content),
                ..
            } => *content,
            _ => template_element,
        }
    }

    fn set_document_type(&mut self, document: usize, name: &str, public_id: &str, system_id: &str) {
        let existing = self
            .child_list(document)
            .map(|children| {
                children
                    .iter()
                    .copied()
                    .find(|&child| matches!(self.nodes[child], Node::DocumentType { .. }))
            })
            .unwrap_or(None);
        match existing {
            Some(node) => {
                if let Node::DocumentType {
                    name: n,
                    public_id: p,
                    system_id: s,
                    ..
                } = &mut self.nodes[node]
                {
                    *n = name.to_owned();
                    *p = public_id.to_owned();
                    *s = system_id.to_owned();
                }
            }
            None => {
                let node = self.alloc(Node::DocumentType {
                    name: name.to_owned(),
                    public_id: public_id.to_owned(),
                    system_id: system_id.to_owned(),
                    parent_node: None,
                });
                self.append_child(document, node);
            }
        }
    }

    fn set_document_mode(&mut self, document: usize, mode: DocumentMode) {
        if let Node::Document { mode: current, .. } = &mut self.nodes[document] {
            *current = mode;
        }
    }

    fn get_document_mode(&mut self, document: usize) -> DocumentMode {
        match &self.nodes[document] {
            Node::Document { mode, .. } => *mode,
            _ => DocumentMode::NoQuirks,
        }
    }

    fn detach_node(&mut self, node: usize) {
        if let Some(parent) = self.get_parent_node(node) {
            if let Some(children) = self.child_list_mut(parent) {
                children.retain(|&child| child != node);
            }
            self.set_parent(node, None);
        }
    }

    fn insert_text(&mut self, parent_node: usize, text: &str) {
        let previous = self
            .child_list(parent_node)
            .and_then(|children| children.last().copied());
        if let Some(previous) = previous
            && let Node::Text { value, .. } = &mut self.nodes[previous]
        {
            value.push_str(text);
            return;
        }
        let node = self.create_text_node(text);
        self.append_child(parent_node, node);
    }

    fn insert_text_before(&mut self, parent_node: usize, text: &str, reference_node: usize) {
        let children = self.child_list(parent_node).cloned().unwrap_or_default();
        let at = children.iter().position(|&child| child == reference_node);
        let previous = at.and_then(|at| at.checked_sub(1)).map(|at| children[at]);
        if let Some(previous) = previous
            && let Node::Text { value, .. } = &mut self.nodes[previous]
        {
            value.push_str(text);
            return;
        }
        let node = self.create_text_node(text);
        self.insert_before(parent_node, node, reference_node);
    }

    fn adopt_attributes(&mut self, recipient: usize, attrs: &[Attr]) {
        if let Node::Element {
            attrs: existing, ..
        } = &mut self.nodes[recipient]
        {
            let names: Vec<String> = existing.iter().map(|attr| attr.name.clone()).collect();
            for attr in attrs {
                if !names.contains(&attr.name) {
                    existing.push(attr.clone());
                }
            }
        }
    }

    fn get_first_child(&self, node: usize) -> Option<usize> {
        self.child_list(node)
            .and_then(|children| children.first().copied())
    }

    fn get_child_nodes(&self, node: usize) -> Vec<usize> {
        self.child_list(node).cloned().unwrap_or_default()
    }

    fn get_parent_node(&self, node: usize) -> Option<usize> {
        match &self.nodes[node] {
            Node::Element { parent_node, .. }
            | Node::Comment { parent_node, .. }
            | Node::Text { parent_node, .. }
            | Node::DocumentType { parent_node, .. } => *parent_node,
            _ => None,
        }
    }

    fn get_attr_list(&self, element: usize) -> Vec<Attr> {
        match &self.nodes[element] {
            Node::Element { attrs, .. } => attrs.clone(),
            _ => Vec::new(),
        }
    }

    fn get_tag_name(&self, element: usize) -> String {
        match &self.nodes[element] {
            Node::Element { tag_name, .. } => tag_name.clone(),
            _ => String::new(),
        }
    }

    fn get_namespace_uri(&self, element: usize) -> String {
        match &self.nodes[element] {
            Node::Element { namespace_uri, .. } => namespace_uri.clone(),
            _ => String::new(),
        }
    }

    fn get_text_node_content(&self, text_node: usize) -> String {
        match &self.nodes[text_node] {
            Node::Text { value, .. } => value.clone(),
            _ => String::new(),
        }
    }

    fn get_comment_node_content(&self, comment_node: usize) -> String {
        match &self.nodes[comment_node] {
            Node::Comment { data, .. } => data.clone(),
            _ => String::new(),
        }
    }

    fn get_document_type_node_name(&self, doctype_node: usize) -> String {
        match &self.nodes[doctype_node] {
            Node::DocumentType { name, .. } => name.clone(),
            _ => String::new(),
        }
    }

    fn get_document_type_node_public_id(&self, doctype_node: usize) -> String {
        match &self.nodes[doctype_node] {
            Node::DocumentType { public_id, .. } => public_id.clone(),
            _ => String::new(),
        }
    }

    fn get_document_type_node_system_id(&self, doctype_node: usize) -> String {
        match &self.nodes[doctype_node] {
            Node::DocumentType { system_id, .. } => system_id.clone(),
            _ => String::new(),
        }
    }

    fn is_text_node(&self, node: usize) -> bool {
        matches!(self.nodes[node], Node::Text { .. })
    }

    fn is_comment_node(&self, node: usize) -> bool {
        matches!(self.nodes[node], Node::Comment { .. })
    }

    fn is_document_type_node(&self, node: usize) -> bool {
        matches!(self.nodes[node], Node::DocumentType { .. })
    }

    fn is_element_node(&self, node: usize) -> bool {
        matches!(self.nodes[node], Node::Element { .. })
    }
}
