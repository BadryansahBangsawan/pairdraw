//! `canvas/renderer/colors.ts`: the colour a paint draws, resolved the way Skia is given it.

use ferrigura_jsmath::node::pow;
use scene_graph::scene::Graph;
use scene_graph::types::{Color, Fill, JsString, SceneNode};

/// The profile a document's colours are stored in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ColorProfile {
    Srgb,
    DisplayP3,
}

impl ColorProfile {
    /// `graph.documentColorSpace`, as the renderer reads it.
    pub fn of(space: &JsString) -> Self {
        if space.to_rust().as_deref() == Some("display-p3") {
            ColorProfile::DisplayP3
        } else {
            ColorProfile::Srgb
        }
    }
}

/// Display P3's matrix into linear sRGB, as `linearSRGBMatrix('display-p3')` computes it from the
/// culori mirror (`color/profile.ts:85`). Every paint of a P3 document converts through it.
const P3_TO_LINEAR_SRGB: [f64; 9] = [
    1.224_940_176_280_559_8,
    -0.224_940_176_280_559_82,
    0.0,
    -0.042_056_954_709_688_06,
    1.042_056_954_709_687_8,
    2.081_668_171_172_168_5e-17,
    -0.019_637_554_590_334_404,
    -0.078_636_045_550_631_8,
    1.098_273_600_140_966,
];

/// `toExtendedSRGB(color, profile)` (`color/profile.ts:103`): `color`, whose components are in
/// `profile`, as the sRGB components of the same colour, past 0 and 1 where it lies outside sRGB.
pub fn to_extended_srgb(color: &Color, profile: ColorProfile) -> Color {
    if profile == ColorProfile::Srgb {
        return color.clone();
    }
    let m = P3_TO_LINEAR_SRGB;
    let r = decode_srgb(color.r);
    let g = decode_srgb(color.g);
    let b = decode_srgb(color.b);
    Color {
        r: encode_srgb(m[0] * r + m[1] * g + m[2] * b),
        g: encode_srgb(m[3] * r + m[4] * g + m[5] * b),
        b: encode_srgb(m[6] * r + m[7] * g + m[8] * b),
        a: color.a,
    }
}

/// `drawnColor(color, graph)` (`colors.ts:49`): the stored colour in the document's profile, as
/// extended sRGB.
pub fn drawn_color(color: &Color, graph: &Graph) -> Color {
    to_extended_srgb(color, ColorProfile::of(&graph.document_color_space))
}

/// The sRGB transfer curve, mirrored below zero as extended sRGB and culori's `lrgb` take it.
fn decode_srgb(channel: f64) -> f64 {
    let magnitude = channel.abs();
    if magnitude <= 0.04045 {
        return channel / 12.92;
    }
    sign_or_one(channel) * pow((magnitude + 0.055) / 1.055, 2.4)
}

fn encode_srgb(channel: f64) -> f64 {
    let magnitude = channel.abs();
    if magnitude <= 0.003_130_8 {
        return channel * 12.92;
    }
    sign_or_one(channel) * (1.055 * pow(magnitude, 1.0 / 2.4) - 0.055)
}

/// `Math.sign(channel) || 1`.
fn sign_or_one(channel: f64) -> f64 {
    if channel == 0.0 || channel.is_nan() {
        1.0
    } else {
        channel.signum()
    }
}

fn id_of(node: &SceneNode) -> JsString {
    node.id.value().cloned().unwrap_or_default()
}

/// `storedColor(node, list, index, graph, fallback)` (`colors.ts:58`): the colour a paint stores,
/// or the colour its variable binding resolves to before a write records one.
fn stored_color(
    node: &SceneNode,
    list: &str,
    index: usize,
    graph: &Graph,
    fallback: &Color,
) -> Color {
    let field = format!("{list}/{index}/color");
    let bound = node
        .bound_variables
        .value()
        .and_then(|variables| variables.get(field.as_str()));
    if bound.is_some() && !graph.paint_color_applied(&id_of(node), &JsString::from(field.as_str()))
    {
        // A bound paint whose colour was not written yet draws the colour its variable resolves
        // to (`graph.resolveColorVariableForNode`). The Rust resolver is private to
        // `scene/variables/paints.rs` today, so R1 draws the stored colour; R4 wires it in.
    }
    fallback.clone()
}

/// `resolveFillColor(fill, fillIndex, node, graph)` (`colors.ts:100`).
pub fn resolve_fill_color(
    fill: &Fill,
    fill_index: usize,
    node: &SceneNode,
    graph: &Graph,
) -> Color {
    drawn_color(
        &stored_color(node, "fills", fill_index, graph, &fill.color),
        graph,
    )
}

/// `resolveFillColorInDocumentSpace(fill, fillIndex, node, graph)` (`colors.ts:114`): the colour
/// in the document's own space, which the noise grain draws with (R4).
pub fn resolve_fill_color_in_document_space(
    fill: &Fill,
    fill_index: usize,
    node: &SceneNode,
    graph: &Graph,
) -> Color {
    stored_color(node, "fills", fill_index, graph, &fill.color)
}

/// `resolveStrokeColor(stroke, strokeIndex, node, graph)` (`colors.ts:137`).
pub fn resolve_stroke_color(
    stroke: &scene_graph::types::Stroke,
    stroke_index: usize,
    node: &SceneNode,
    graph: &Graph,
) -> Color {
    drawn_color(
        &stored_color(node, "strokes", stroke_index, graph, &stroke.color),
        graph,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn p3_matrix_matches_culori() {
        let values = sg_color::linear_srgb_matrix("display-p3".to_owned()).unwrap();
        assert_eq!(P3_TO_LINEAR_SRGB.to_vec(), values);
    }

    #[test]
    fn srgb_profile_keeps_the_colour() {
        let color = Color {
            r: 0.2,
            g: 0.4,
            b: 0.6,
            a: 0.8,
        };
        assert_eq!(to_extended_srgb(&color, ColorProfile::Srgb), color);
    }

    #[test]
    fn p3_white_maps_to_srgb_white() {
        let white = Color {
            r: 1.0,
            g: 1.0,
            b: 1.0,
            a: 1.0,
        };
        let drawn = to_extended_srgb(&white, ColorProfile::DisplayP3);
        assert!((drawn.r - 1.0).abs() < 1e-6);
        assert!((drawn.g - 1.0).abs() < 1e-6);
        assert!((drawn.b - 1.0).abs() < 1e-6);
        assert_eq!(drawn.a, 1.0);
    }
}
