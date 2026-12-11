//! `sceneNodesToDesignDocument` (`packages/dom-css/src/export/projection.ts`) for the part of a
//! SceneGraph the HTML and Tailwind JSX exports read today: layer boxes, paint, layout, masks and
//! plain scene text.
//!
//! Declined, each with `Unported: <what>`: variable-bound fields and token references
//! (`DesignTokens` is not ported), styled text runs and links, text lists and paragraph spacing,
//! vector shapes and icons (the renderer's `<svg>` service), and image paints (data URLs and the
//! background placement need the image helpers not in a shared crate). The CLI falls back to the
//! TS export on a decline.

pub mod css;
pub mod layout;
pub mod project;
pub mod text;

pub use project::{ProjectOptions, scene_nodes_to_design_document};

use indexmap::IndexMap;
use layout::Style;

#[derive(Clone, Debug)]
pub enum DesignNode {
    Text(String),
    Element(Box<Element>),
}

#[derive(Clone, Debug)]
pub struct Element {
    pub tag_name: String,
    pub attrs: IndexMap<String, String>,
    pub inline_style: Option<Style>,
    pub children: Vec<DesignNode>,
    pub source_id: String,
    pub source_type: String,
    pub source_name: Option<String>,
}

#[derive(Clone, Debug)]
pub struct Document {
    pub children: Vec<DesignNode>,
}

/// The document as `rust/shared/dom-css-html` serializes it.
pub fn to_html_document(document: &Document) -> dom_css_html::Document {
    dom_css_html::Document {
        children: document.children.iter().map(to_html_node).collect(),
        theme_variables: None,
    }
}

fn to_html_node(node: &DesignNode) -> dom_css_html::Node {
    match node {
        DesignNode::Text(text) => dom_css_html::Node::Text(text.clone()),
        DesignNode::Element(element) => {
            dom_css_html::Node::Element(Box::new(dom_css_html::Element {
                tag_name: element.tag_name.clone(),
                attrs: element.attrs.clone(),
                children: element.children.iter().map(to_html_node).collect(),
                inline_style: element.inline_style.clone(),
                shader_frame: None,
            }))
        }
    }
}

/// The document as `rust/shared/dom-css-tailwind-jsx` prints it.
pub fn to_tailwind_jsx_document(document: &Document) -> dom_css_tailwind_jsx::Document {
    dom_css_tailwind_jsx::Document {
        children: document.children.iter().map(to_jsx_node).collect(),
        theme_variables: None,
    }
}

fn to_jsx_node(node: &DesignNode) -> dom_css_tailwind_jsx::Node {
    use dom_css_tailwind_jsx::{Element as JsxElement, Node as JsxNode, SourceNode};
    match node {
        DesignNode::Text(text) => JsxNode::Text(text.clone()),
        DesignNode::Element(element) => JsxNode::Element(Box::new(JsxElement {
            tag_name: element.tag_name.clone(),
            attrs: element.attrs.clone(),
            children: element.children.iter().map(to_jsx_node).collect(),
            inline_style: element.inline_style.clone(),
            source: Some(SourceNode {
                type_name: element.source_type.clone(),
                name: element.source_name.clone(),
            }),
            shader: None,
        })),
    }
}
