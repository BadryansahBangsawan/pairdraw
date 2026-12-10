//! `shapes-with-text.ts`: the label a shape writes as its children.

use js_value::JsValue;
use scene_graph::scene::Graph;
use scene_graph::types::SceneNode;

/// `shapeWithTextLabel(graph, shape)`: the shape's one text sublayer.
#[must_use]
pub fn label<'g>(graph: &'g Graph, shape: &SceneNode) -> Option<&'g SceneNode> {
    if shape.type_.value().map(|t| t.as_str()) != Some("SHAPE_WITH_TEXT") {
        return None;
    }
    let children = graph.get_children(shape.id.value()?);
    let [only] = children.as_slice() else {
        return None;
    };
    let label = graph.node(only)?;
    (label.type_.value().map(|t| t.as_str()) == Some("TEXT")).then_some(label)
}

/// `shapeWithTextLabelText(graph, node)`.
#[must_use]
pub fn shape_with_text_label_text(graph: &Graph, node: &SceneNode) -> JsValue {
    JsValue::String(
        label(graph, node)
            .and_then(|label| label.text.value().cloned())
            .unwrap_or_default()
            .0,
    )
}

use scene_graph::types::Field;

use crate::export::paint::{collect_fill_props, collect_stroke_props};
use crate::figjam_text::fig_jam_text_props;
use crate::values::{js_round, n, prop, s};

/// `SHAPE_WITH_TEXT_SIZE` and `SHAPE_WITH_TEXT_CORNER_RADIUS`.
const SIZE: f64 = 176.0;
const CORNER_RADIUS: f64 = 6.0;

fn field(f: &Field<f64>) -> f64 {
    f.value().copied().unwrap_or(f64::NAN)
}

/// `shapeWithTextProps(graph, node)`: a shape's own props after its name and position; the
/// height it was given rather than the height its label grew it to.
///
/// # Errors
/// The paint helpers' errors.
pub fn shape_with_text_props(
    graph: &Graph,
    node: &SceneNode,
    profile: &str,
) -> Result<Vec<JsValue>, String> {
    let mut props = Vec::new();
    let kind = node.shape_with_text_type.value().map(|t| t.as_str());
    if kind != Some("SQUARE") {
        props.push(prop(
            "kind",
            kind.map_or(JsValue::Undefined, |k| s(&k.to_lowercase())),
        ));
    }
    if let Some(label) = label(graph, node) {
        props.extend(fig_jam_text_props(label));
    }
    // A truncating shape keeps the height it has; any other grows from the height it was given.
    let truncates = node.shape_truncates.value() == Some(&true);
    let user_height = field(&node.shape_user_height);
    let height = if !truncates && user_height > 0.0 {
        user_height
    } else {
        field(&node.height)
    };
    let width = field(&node.width);
    if width != SIZE {
        props.push(prop("w", n(width)));
    }
    if height != SIZE {
        props.push(prop("h", n(height)));
    }
    if truncates {
        props.push(prop("truncate", JsValue::Bool(true)));
    }
    let rotation = field(&node.rotation);
    if rotation != 0.0 {
        props.push(prop("rotate", n(js_round(rotation * 100.0) / 100.0)));
    }
    collect_fill_props(node, &mut props, profile)?;
    collect_stroke_props(node, &mut props, profile)?;
    let radius = field(&node.corner_radius);
    if radius != CORNER_RADIUS {
        props.push(prop("rounded", n(radius)));
    }
    Ok(props)
}
