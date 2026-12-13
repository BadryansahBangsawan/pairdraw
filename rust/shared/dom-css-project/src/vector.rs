//! `vectorElement` (`packages/core/src/io/formats/html/vectors.ts`): a vector-shaped layer as
//! the SVG export's inline `<svg>`, sized to the layer, so the HTML export draws its paths.
//!
//! An icon layer passes the SVG renderer its tint (`readIconTint`), so its paths draw
//! `currentColor` as `vectorElement` does. Boolean operations wait for
//! `booleanPathResolver(context?.canvasKit, context?.renderer)`: milestone 3, the renderer.

use std::cmp::Ordering;

use core_svg_export::RenderColorSpace;
use js_value::{JsValue, ops};
use scene_graph::scene::Graph;
use scene_graph::scene::icons::read_icon_tint;
use scene_graph::types::{Color, SceneNode};

use crate::DesignNode;
use crate::Element;

/// `localeCompare` as the glyph hash's comparator sorts (`dom-css-graph`'s `locale_order`).
fn locale_order(a: &[u16], b: &[u16]) -> Ordering {
    scene_graph::scene::components::locale_compare(a, b)
        .partial_cmp(&0.0)
        .unwrap_or(Ordering::Equal)
}

/// `iconColor`: the color an icon's tinted paths have, or null when none takes it.
fn icon_color(g: &Graph, frame: &SceneNode) -> Option<Color> {
    let frame_id = frame.id.value().cloned().unwrap_or_default();
    for id in g.get_children(&frame_id) {
        let Some(path) = g.node(&id) else { continue };
        let JsValue::Array(tint) = read_icon_tint(path) else {
            continue;
        };
        let includes = |kind: &str| {
            tint.iter().any(
                |item| matches!(item, JsValue::String(units) if String::from_utf16_lossy(units) == kind),
            )
        };
        if includes("fill")
            && let Some(fill) = path.fills.value().and_then(|fills| fills.first())
        {
            return Some(fill.color.clone());
        }
        if includes("stroke")
            && let Some(stroke) = path.strokes.value().and_then(|strokes| strokes.first())
        {
            return Some(stroke.color.clone());
        }
    }
    None
}

/// `colorToHex(color)` for the inline `color` the HTML export writes on an icon.
fn color_hex(color: &Color) -> Result<String, String> {
    sg_color::color_to_hex(serde_json::json!({
        "r": color.r,
        "g": color.g,
        "b": color.b,
        "a": color.a,
    }))
}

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
    let icon = scene_graph::scene::icons::read_icon(node);
    let tint: Option<fn(&SceneNode) -> Vec<core_svg_export::TintPaint>> = if icon.is_some() {
        Some(core_svg_export::icon_tint)
    } else {
        None
    };
    let Some(drawn) = core_svg_export::render_node_svg_element(
        graph,
        node,
        &core_svg_export::SvgElementOptions {
            id_prefix: format!("{}-", id_part(id)),
            color_space,
            document_color_space: None,
            tint,
        },
    )?
    else {
        return Ok(None);
    };
    let mut element = design_element(&drawn);
    // An icon whose paths were edited no longer draws the named icon, so it goes unnamed.
    if let Some(icon) = &icon
        && !graph.is_icon_modified(node, &mut locale_order)?
        && let JsValue::String(name) = ops::get(icon, "name")?
    {
        element
            .attrs
            .insert("data-icon".to_owned(), String::from_utf16_lossy(&name));
    }
    let mut style = indexmap::IndexMap::new();
    style.insert("overflow".to_owned(), "visible".to_owned());
    if icon.is_some()
        && let Some(color) = icon_color(graph, node)
    {
        style.insert("color".to_owned(), color_hex(&color)?);
    }
    element.inline_style = Some(style);
    Ok(Some(element))
}
