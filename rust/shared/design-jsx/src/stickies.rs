//! `stickies.ts`: a note's own props and body.

use js_value::JsValue;
use scene_graph::scene::Graph;
use scene_graph::scene::sticky::{STICKY_SIZE, STICKY_WIDE_WIDTH, sticky_color, sticky_scale};
use scene_graph::types::{JsString, SceneNode};

use crate::figjam_text::fig_jam_text_props;
use crate::values::{hex, n, prop, s};

/// `STICKY_COLORS`' names, in the order the table has them.
const COLOR_NAMES: [&str; 10] = [
    "white", "gray", "red", "orange", "yellow", "green", "teal", "blue", "violet", "pink",
];

/// `colorName(color)`: its palette name, or a hex colour off the palette.
fn color_name(color: &scene_graph::types::Color) -> Result<String, String> {
    let wanted = hex(color)?;
    for name in COLOR_NAMES {
        let Some([r, g, b, a]) = sticky_color(name) else {
            continue;
        };
        let candidate = scene_graph::types::Color { r, g, b, a };
        if hex(&candidate)? == wanted {
            return Ok(name.to_owned());
        }
    }
    Ok(wanted)
}

/// A note's body and author layers.
fn sublayers<'g>(graph: &'g Graph, node: &SceneNode) -> Option<(&'g SceneNode, &'g SceneNode)> {
    let id = node.id.value()?;
    let (body, author) = graph.sticky_sublayers(id)?;
    Some((graph.node(&body)?, graph.node(&author)?))
}

fn font_size(node: &SceneNode) -> f64 {
    node.font_size.value().copied().unwrap_or(f64::NAN)
}

/// `stickyProps(graph, node)`: the note's own props after its name and position.
///
/// # Errors
/// The color helper's error.
pub fn sticky_props(graph: &Graph, node: &SceneNode) -> Result<Vec<JsValue>, String> {
    let layers = sublayers(graph, node);
    let mut props = Vec::new();
    let color = node
        .fills
        .value()
        .and_then(|fills| fills.first())
        .map(|f| &f.color);
    if let Some(color) = color {
        props.push(prop("color", s(&color_name(color)?)));
    }
    if let Some((_, author)) = layers {
        let author_text = author.text.value().cloned().unwrap_or(JsString(Vec::new()));
        if !author_text.0.is_empty() {
            props.push(prop("author", JsValue::String(author_text.0)));
            if author.visible.value() != Some(&true) {
                props.push(prop("authorVisible", JsValue::Bool(false)));
            }
        }
    }
    if is_wide_sticky(graph, node) {
        props.push(prop("wide", JsValue::Bool(true)));
    }
    if let Some((body, _)) = layers {
        props.extend(fig_jam_text_props(body));
    }
    let scale = layers.map_or(1.0, |(_, author)| sticky_scale(Some(font_size(author))));
    if scale != 1.0 {
        props.push(prop("scale", n(scale)));
    }
    Ok(props)
}

/// `isWideSticky(graph, sticky)`.
fn is_wide_sticky(graph: &Graph, sticky: &SceneNode) -> bool {
    let scale = sticky_scale(sublayers(graph, sticky).map(|(_, author)| font_size(author)));
    let width = sticky.width.value().copied().unwrap_or(f64::NAN);
    width > ((STICKY_SIZE + STICKY_WIDE_WIDTH) / 2.0) * scale
}

/// `stickyBody(graph, node)`: the body a note writes as its children.
#[must_use]
pub fn sticky_body(graph: &Graph, node: &SceneNode) -> JsValue {
    JsValue::String(
        sublayers(graph, node)
            .and_then(|(body, _)| body.text.value().cloned())
            .unwrap_or_default()
            .0,
    )
}
