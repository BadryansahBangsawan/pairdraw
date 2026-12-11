//! `vectorElement` (`packages/core/src/io/formats/html/vectors.ts`): a vector-shaped layer as
//! the SVG export's inline `<svg>`, sized to the layer, so the HTML export draws its paths.
//!
//! Icons take their tint and boolean operations their resolved path from the engine, which is
//! not ported here; the projection declines both before reaching this renderer.

use core_svg_export::RenderColorSpace;
use scene_graph::scene::Graph;
use scene_graph::types::SceneNode;

use crate::DesignNode;
use crate::Element;

/// A layer id as an id-safe string, one to one: letters, digits and `-` stay, and anything
/// else, `_` included, becomes `_<code point>_`, so `a:b` and `a-b` never meet.
pub fn id_part(id: &[u16]) -> String {
    let mut out = String::new();
    for c in String::from_utf16_lossy(id).chars() {
        if c.is_ascii_alphanumeric() || c == '-' {
            out.push(c);
        } else {
            out.push('_');
            out.push_str(&format!("{:x}", c as u32));
            out.push('_');
        }
    }
    out
}

fn design_element(node: &core_svg_export::SvgNode) -> Element {
    let attrs = node
        .attrs
        .iter()
        .map(|(key, value)| (key.clone(), value.as_str()))
        .collect();
    let children = node
        .children
        .iter()
        .map(|child| match child {
            core_svg_export::SvgChild::Node(child) => {
                DesignNode::Element(Box::new(design_element(child)))
            }
            core_svg_export::SvgChild::Text(text) => DesignNode::Text(text.clone()),
        })
        .collect();
    Element {
        tag_name: node.tag.clone(),
        attrs,
        inline_style: None,
        children,
        source_id: String::new(),
        source_type: String::new(),
        source_name: None,
        source: None,
    }
}

/// A vector layer as the renderer's `<svg>`, sized to its box: strokes and shadows can reach
/// past the box, which an inline SVG would clip, so its style keeps `overflow: visible`.
pub fn vector_element(graph: &Graph, node: &SceneNode) -> Result<Option<Element>, String> {
    let id = node
        .id
        .value()
        .map(|id| id.0.as_slice())
        .unwrap_or_default();
    let profile = String::from_utf16_lossy(&graph.document_color_space.0);
    let color_space = if profile == "display-p3" {
        RenderColorSpace::DisplayP3
    } else {
        RenderColorSpace::Srgb
    };
    let Some(drawn) = core_svg_export::render_node_svg_element(
        graph,
        node,
        &core_svg_export::SvgElementOptions {
            id_prefix: format!("{}-", id_part(id)),
            color_space,
            document_color_space: None,
        },
    )?
    else {
        return Ok(None);
    };
    let mut element = design_element(&drawn);
    let mut style = indexmap::IndexMap::new();
    style.insert("overflow".to_owned(), "visible".to_owned());
    element.inline_style = Some(style);
    Ok(Some(element))
}
