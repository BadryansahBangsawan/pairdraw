//! `sceneNodesToDesignDocument` (`packages/dom-css/src/export/projection.ts`): layer boxes,
//! paint, layout, masks, text with styled runs and lists, and vector shapes as inline SVG
//! ([`vector`]).
//!
//! Declined, each with `Unported: <what>`: variable-bound fields and token references
//! (`DesignTokens` is not ported), icons (their tint is not ported), boolean operations (their
//! resolved path is the renderer's), and image paints (data URLs and the background placement
//! need the image helpers not in a shared crate). The CLI falls back to the TS export on a
//! decline.

pub mod css;
pub mod layout;
pub mod project;
pub mod text;
pub mod tokens;
pub mod vector;

pub use project::{ProjectOptions, VectorElementRenderer, scene_nodes_to_design_document};

use indexmap::IndexMap;
use layout::Style;
use scene_graph::types::JsString;

#[derive(Clone, Debug)]
pub enum DesignNode {
    Text(String),
    Element(Box<Element>),
}

/// Where the layer a projected element stands for sits in its parent, as `sourceSceneNode` gives
/// it: the standalone page places its layers absolutely from this.
#[derive(Clone, Debug)]
pub struct SourcePlacement {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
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
    /// The layer's box; `None` on the elements a text layer's content adds (spans, links, list blocks).
    pub source: Option<SourcePlacement>,
}

#[derive(Clone, Debug)]
pub struct Document {
    pub children: Vec<DesignNode>,
    /// `document.tokens?.themeVariables()`: the `@theme` custom properties.
    pub theme_variables: Vec<String>,
    /// `document.tokens?.stylesheetVariables()`: the tokens the projection references.
    pub stylesheet_variables: Vec<JsString>,
}

/// The document as `rust/shared/dom-css-html` serializes it.
pub fn to_html_document(document: &Document) -> dom_css_html::Document {
    dom_css_html::Document {
        children: document.children.iter().map(to_html_node).collect(),
        theme_variables: (!document.theme_variables.is_empty())
            .then(|| document.theme_variables.clone()),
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
        theme_variables: (!document.theme_variables.is_empty())
            .then(|| document.theme_variables.clone()),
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
