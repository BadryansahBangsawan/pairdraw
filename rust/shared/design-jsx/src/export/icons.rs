//! `export/icons.ts`: an icon frame as `<Icon>` props.

use std::cmp::Ordering;

use js_value::{JsValue, ops};
use scene_graph::scene::Graph;
use scene_graph::scene::icons::{read_icon, read_icon_tint};
use scene_graph::types::{JsString, SceneNode};

use crate::values::{hex, js_round, n, prop, s};

/// `iconLayerName(name)`: what follows the first `:`.
fn icon_layer_name(name: &[u16]) -> &[u16] {
    let at = name.iter().position(|unit| *unit == u16::from(b':'));
    &name[at.map_or(0, |at| at + 1)..]
}

/// `isPlacedIconName(layerName, name)`.
fn is_placed_icon_name(layer_name: &[u16], name: &[u16]) -> bool {
    let long: Vec<u16> = "Icon / "
        .encode_utf16()
        .chain(name.iter().copied())
        .collect();
    layer_name == icon_layer_name(name) || layer_name == long.as_slice()
}

/// `tintColor(graph, frame)`: the first tinted path's color, as hex.
fn tint_color(graph: &Graph, frame: &SceneNode) -> Result<Option<String>, String> {
    let Some(id) = frame.id.value() else {
        return Ok(None);
    };
    for child in graph.get_children(id) {
        let Some(path) = graph.node(&child) else {
            continue;
        };
        let JsValue::Array(tint) = read_icon_tint(path) else {
            continue;
        };
        let includes = |what: &str| tint.iter().any(|t| *t == s(what));
        let paint = if includes("fill") {
            path.fills.value().and_then(|f| f.first())
        } else {
            None
        };
        let stroke = if includes("stroke") {
            path.strokes.value().and_then(|f| f.first())
        } else {
            None
        };
        if let Some(color) = paint.map(|p| &p.color).or(stroke.map(|p| &p.color)) {
            return hex(color).map(Some);
        }
    }
    Ok(None)
}

/// `iconProps(node, graph)`: `None` for a layer that is not an icon, or no longer draws one.
///
/// # Errors
/// The glyph hash or the color helper's error.
pub fn icon_props(
    graph: &Graph,
    node: &SceneNode,
    compare: &mut dyn FnMut(&[u16], &[u16]) -> Ordering,
) -> Result<Option<Vec<JsValue>>, String> {
    let Some(icon) = read_icon(node) else {
        return Ok(None);
    };
    if ops::get(&icon, "options")? != JsValue::Undefined || graph.is_icon_modified(node, compare)? {
        return Ok(None);
    }
    let JsValue::String(name) = ops::get(&icon, "name")? else {
        return Err("TypeError: icon name is not a string".into());
    };
    let color = tint_color(graph, node)?;
    let width = node.width.value().copied().unwrap_or(f64::NAN);
    let height = node.height.value().copied().unwrap_or(f64::NAN);
    let mut props = vec![
        prop("name", JsValue::String(name.clone())),
        prop(
            "size",
            n(js_round(if width.is_nan() || height.is_nan() {
                f64::NAN
            } else {
                width.min(height)
            })),
        ),
    ];
    if let Some(color) = color.filter(|c| c.to_lowercase() != "#000000") {
        props.push(prop("color", s(&color)));
    }
    let layer_name = node.name.value().cloned().unwrap_or(JsString(Vec::new()));
    if !is_placed_icon_name(&layer_name.0, &name) {
        props.push(prop("label", JsValue::String(layer_name.0)));
    }
    Ok(Some(props))
}
