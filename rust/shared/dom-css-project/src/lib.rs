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

pub use project::{
    ProjectOptions, VectorElementRenderer, scene_graph_to_design_document,
    scene_nodes_to_design_document,
};

use indexmap::IndexMap;
use layout::Style;
use scene_graph::types::JsString;

/// The property prefixes `PAINT_PROPERTY` in `projection.ts` matches.
const PAINT_PROPERTIES: [&str; 9] = [
    "background",
    "backdrop-filter",
    "border",
    "box-shadow",
    "outline",
    "filter",
    "color",
    "fill",
    "stroke",
];

/// `paintsSomething(style)`: a paint property that is not a radius.
pub fn paints_something(style: &Style) -> bool {
    style.keys().any(|property| {
        PAINT_PROPERTIES
            .iter()
            .any(|prefix| property.starts_with(prefix))
            && !property.ends_with("radius")
    })
}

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

/// `sceneNodesToTailwindJSX`: every projected node printed as Tailwind JSX, blocks separated by a
/// blank line.
pub fn scene_nodes_to_tailwind_jsx(
    graph: &scene_graph::scene::Graph,
    node_ids: &[JsString],
    options: &ProjectOptions<'_>,
) -> Result<String, String> {
    Ok(scene_nodes_to_tailwind_jsx_with_layers(graph, node_ids, options)?.code)
}

/// `sceneNodesToTailwindJSXWithLayers`: the code and one layer id per element in pre-order.
#[derive(Clone, Debug, Default)]
pub struct TailwindJsxWithLayers {
    pub code: String,
    pub layer_ids: Vec<Option<String>>,
}

pub fn scene_nodes_to_tailwind_jsx_with_layers(
    graph: &scene_graph::scene::Graph,
    node_ids: &[JsString],
    options: &ProjectOptions<'_>,
) -> Result<TailwindJsxWithLayers, String> {
    let mut layer_ids = Vec::new();
    let mut blocks = Vec::new();
    for id in node_ids {
        let document = scene_nodes_to_design_document(graph, std::slice::from_ref(id), options)?;
        let code = dom_css_tailwind_jsx::design_document_to_tailwind_jsx(
            &to_tailwind_jsx_document(&document),
        )?;
        if code.is_empty() {
            continue;
        }
        blocks.push(code);
        for node in &document.children {
            collect_layer_ids(node, &mut layer_ids);
        }
    }
    Ok(TailwindJsxWithLayers {
        code: blocks.join("\n\n"),
        layer_ids,
    })
}

fn collect_layer_ids(node: &DesignNode, layer_ids: &mut Vec<Option<String>>) {
    let DesignNode::Element(element) = node else {
        return;
    };
    layer_ids.push((!element.source_id.is_empty()).then(|| element.source_id.clone()));
    for child in &element.children {
        collect_layer_ids(child, layer_ids);
    }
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
