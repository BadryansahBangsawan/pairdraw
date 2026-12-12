//! `export/helpers.ts`: color and shadow text, the node context, padding, corner radii and grid
//! tracks.

use js_value::{JsObject, JsValue, ops};
use scene_graph::scene::Graph;
use scene_graph::types::{Field, SceneNode};

use crate::values::{n, number_field, object};

/// A plain value as the JSON value the color helpers read.
fn to_serde(value: &JsValue) -> Result<serde_json::Value, String> {
    serde_json::from_str(&js_value::to_marker_json(value))
        .map_err(|_| "TypeError: not a plain value".to_owned())
}

/// `String(value)`.
fn text(value: &JsValue) -> Result<String, String> {
    Ok(String::from_utf16_lossy(&ops::to_js_string(value)?))
}

/// `formatColor(color, opacity, profile)`: a color in the document's profile.
///
/// # Errors
/// The color helper's error.
pub fn format_color(color: &JsValue, opacity: f64, profile: &str) -> Result<String, String> {
    let value = to_serde(color)?;
    if profile == "srgb" {
        return sg_color::color_to_hex8(value, Some(opacity));
    }
    let mut spread = value;
    if let Some(map) = spread.as_object_mut() {
        map.insert("a".into(), serde_json::json!(opacity));
    }
    sg_color::color_to_document_css(spread, Some(profile.to_owned()))
}

/// `formatShadow(effect, profile)`: `null` for an effect that is not a shadow.
///
/// # Errors
/// A read of a missing member, or the color helper's error.
pub fn format_shadow(effect: &JsValue, profile: &str) -> Result<Option<String>, String> {
    let kind = text(&ops::get(effect, "type")?)?;
    if kind != "DROP_SHADOW" && kind != "INNER_SHADOW" {
        return Ok(None);
    }
    let offset = ops::get(effect, "offset")?;
    let color = ops::get(effect, "color")?;
    let alpha = ops::get(&color, "a")?;
    let opacity = match alpha {
        JsValue::Number(a) => a,
        _ => f64::NAN,
    };
    Ok(Some(format!(
        "{} {} {} {}",
        text(&ops::get(&offset, "x")?)?,
        text(&ops::get(&offset, "y")?)?,
        text(&ops::get(effect, "radius")?)?,
        format_color(&color, opacity, profile)?
    )))
}

/// `formatTracks(tracks)`: `1fr 20px auto`.
///
/// # Errors
/// A read of a missing member.
pub fn format_tracks(tracks: &[JsValue]) -> Result<String, String> {
    let mut parts = Vec::with_capacity(tracks.len());
    for track in tracks {
        let sizing = text(&ops::get(track, "sizing")?)?;
        parts.push(match sizing.as_str() {
            "FR" => format!("{}fr", text(&ops::get(track, "value")?)?),
            "FIXED" => format!("{}px", text(&ops::get(track, "value")?)?),
            _ => "auto".to_owned(),
        });
    }
    Ok(parts.join(" "))
}

fn layout_mode(node: &SceneNode) -> Option<&'static str> {
    node.layout_mode.value().map(|mode| mode.as_str())
}

/// `getNodeContext(node, graph)`.
#[must_use]
pub fn get_node_context(graph: &Graph, node: &SceneNode) -> JsValue {
    let mode = layout_mode(node);
    let parent = node
        .parent_id
        .value()
        .and_then(Option::as_ref)
        .filter(|id| !id.0.is_empty())
        .and_then(|id| graph.node(id));
    JsValue::Object({
        let mut out = JsObject::new();
        out.insert("isAutoLayout", JsValue::Bool(mode != Some("NONE")));
        out.insert("isGrid", JsValue::Bool(mode == Some("GRID")));
        out.insert(
            "isFlex",
            JsValue::Bool(matches!(mode, Some("HORIZONTAL" | "VERTICAL"))),
        );
        out.insert(
            "parentIsAutoLayout",
            JsValue::Bool(parent.is_some_and(|p| layout_mode(p) != Some("NONE"))),
        );
        out.insert(
            "parentIsGrid",
            JsValue::Bool(parent.is_some_and(|p| layout_mode(p) == Some("GRID"))),
        );
        out
    })
}

/// `collectPadding(node)`: `{pt, pr, pb, pl}`, or `null` when every edge is 0.
#[must_use]
pub fn collect_padding(node: &SceneNode) -> JsValue {
    let edges = [
        &node.padding_top,
        &node.padding_right,
        &node.padding_bottom,
        &node.padding_left,
    ];
    if edges.iter().all(|e| e.value() == Some(&0.0)) {
        return JsValue::Null;
    }
    object([
        ("pt", number_field(edges[0])),
        ("pr", number_field(edges[1])),
        ("pb", number_field(edges[2])),
        ("pl", number_field(edges[3])),
    ])
}

/// Padding as `collectPadding` reports it: `{pt, pr, pb, pl}`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PaddingEdges {
    pub pt: f64,
    pub pr: f64,
    pub pb: f64,
    pub pl: f64,
}

/// `emitPadding(edges, uniform, symmetric, individual)`: one value when the padding is uniform,
/// the symmetric pair when it is symmetric, and each edge otherwise.
pub fn emit_padding<T>(
    edges: PaddingEdges,
    uniform: impl FnOnce(f64) -> T,
    symmetric: impl FnOnce(f64, f64) -> Vec<T>,
    individual: impl FnOnce(PaddingEdges) -> Vec<T>,
) -> Vec<T> {
    let PaddingEdges { pt, pr, pb, pl } = edges;
    if pt == pr && pr == pb && pb == pl {
        vec![uniform(pt)]
    } else if pt == pb && pl == pr {
        symmetric(pt, pl)
    } else {
        individual(edges)
    }
}

/// `collectCornerRadii(node)`: `{tl, tr, br, bl}`, or `null` for no radius.
#[must_use]
pub fn collect_corner_radii(node: &SceneNode) -> JsValue {
    let radii = |tl: JsValue, tr: JsValue, br: JsValue, bl: JsValue| {
        object([("tl", tl), ("tr", tr), ("br", br), ("bl", bl)])
    };
    if matches!(node.independent_corners, Field::Value(true)) {
        let corners = [
            number_field(&node.top_left_radius),
            number_field(&node.top_right_radius),
            number_field(&node.bottom_right_radius),
            number_field(&node.bottom_left_radius),
        ];
        let any = corners
            .iter()
            .any(|corner| matches!(corner, JsValue::Number(r) if *r > 0.0));
        let [tl, tr, br, bl] = corners;
        return if any {
            radii(tl, tr, br, bl)
        } else {
            JsValue::Null
        };
    }
    match &node.corner_radius {
        Field::Value(r) if *r <= 0.0 => JsValue::Null,
        Field::Value(r) => radii(n(*r), n(*r), n(*r), n(*r)),
        _ => radii(
            JsValue::Undefined,
            JsValue::Undefined,
            JsValue::Undefined,
            JsValue::Undefined,
        ),
    }
}
