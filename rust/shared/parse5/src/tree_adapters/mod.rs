//! `dist/tree-adapters/interface.js`: the tree adapter contract the parser uses. Handles are
//! `usize` indices into an adapter's arena.

pub mod default;

use crate::common::html::DocumentMode;
use crate::common::token::Attr;

/// The tree adapter contract (`interface.js`; the default implementation is `default.js`).
pub trait TreeAdapter {
    // Node construction
    fn create_document(&mut self) -> usize;
    fn create_document_fragment(&mut self) -> usize;
    fn create_element(&mut self, tag_name: &str, namespace_uri: &str, attrs: Vec<Attr>) -> usize;
    fn create_comment_node(&mut self, data: &str) -> usize;
    fn create_text_node(&mut self, value: &str) -> usize;

    // Tree mutation
    fn append_child(&mut self, parent_node: usize, new_node: usize);
    fn insert_before(&mut self, parent_node: usize, new_node: usize, reference_node: usize);
    fn set_template_content(&mut self, template_element: usize, content_element: usize);
    fn get_template_content(&mut self, template_element: usize) -> usize;
    fn set_document_type(&mut self, document: usize, name: &str, public_id: &str, system_id: &str);
    fn set_document_mode(&mut self, document: usize, mode: DocumentMode);
    fn get_document_mode(&mut self, document: usize) -> DocumentMode;
    fn detach_node(&mut self, node: usize);
    fn insert_text(&mut self, parent_node: usize, text: &str);
    fn insert_text_before(&mut self, parent_node: usize, text: &str, reference_node: usize);
    fn adopt_attributes(&mut self, recipient: usize, attrs: &[Attr]);

    // Tree traversing
    fn get_first_child(&self, node: usize) -> Option<usize>;
    fn get_child_nodes(&self, node: usize) -> Vec<usize>;
    fn get_parent_node(&self, node: usize) -> Option<usize>;
    fn get_attr_list(&self, element: usize) -> Vec<Attr>;

    // Node data
    fn get_tag_name(&self, element: usize) -> String;
    fn get_namespace_uri(&self, element: usize) -> String;
    fn get_text_node_content(&self, text_node: usize) -> String;
    fn get_comment_node_content(&self, comment_node: usize) -> String;
    fn get_document_type_node_name(&self, doctype_node: usize) -> String;
    fn get_document_type_node_public_id(&self, doctype_node: usize) -> String;
    fn get_document_type_node_system_id(&self, doctype_node: usize) -> String;

    // Node types
    fn is_text_node(&self, node: usize) -> bool;
    fn is_comment_node(&self, node: usize) -> bool;
    fn is_document_type_node(&self, node: usize) -> bool;
    fn is_element_node(&self, node: usize) -> bool;
}
