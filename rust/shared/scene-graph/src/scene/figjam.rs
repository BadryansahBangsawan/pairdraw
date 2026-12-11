//! FigJam text and line presets read from a layer: the node-taking readers of `figjam/`
//! (slice S5).

use super::GraphResult;
use crate::types::{
    Color, Field, Fill, NodeField, NodePatch, SceneNode, Slot, Stroke, decode_node_patch,
};

/// `FIGJAM_TEXT_SIZES` (text.ts:8) by font size.
const TEXT_SIZES: [(&str, f64); 5] = [
    ("small", 16.0),
    ("medium", 24.0),
    ("large", 40.0),
    ("extraLarge", 64.0),
    ("huge", 96.0),
];

/// `FIGJAM_TYPEFACES` (text.ts:22) by font family.
const TYPEFACES: [(&str, &str); 4] = [
    ("simple", "Inter"),
    ("bookish", "Merriweather"),
    ("technical", "Roboto Mono"),
    ("scribbled", "Figma Hand"),
];

/// `figJamTextSize(text)` (text.ts:51): the nearest preset, the first on a tie.
pub fn fig_jam_text_size(node: &SceneNode) -> &'static str {
    let size = node.font_size.value().copied().unwrap_or(f64::NAN);
    let mut best = TEXT_SIZES[0];
    for entry in TEXT_SIZES {
        if (entry.1 - size).abs() < (best.1 - size).abs() {
            best = entry;
        }
    }
    best.0
}

/// `figJamTypeface(text)` (text.ts:61).
pub fn fig_jam_typeface(node: &SceneNode) -> Option<&'static str> {
    let family = node.font_family.value()?;
    TYPEFACES
        .iter()
        .find(|(_, face)| *family == **face)
        .map(|(name, _)| *name)
}

/// `figJamLineStyle(shape)` (palette.ts:279).
pub fn fig_jam_line_style(node: &SceneNode) -> Result<&'static str, String> {
    let strokes = node
        .strokes
        .value()
        .ok_or("TypeError: Cannot read properties of undefined (reading 'at')")?;
    let Some(stroke) = strokes.first() else {
        return Ok("none");
    };
    if !stroke.visible || stroke.opacity == 0.0 {
        return Ok("none");
    }
    let dashes = stroke.dash_pattern.value().map_or(0, Vec::len);
    Ok(if dashes > 0 { "dashed" } else { "solid" })
}

/// `PALETTE` (palette.ts:8): name, fill, stroke, light label, transparent opacity, transparent
/// stroke.
const PALETTE: [(&str, u32, u32, bool, f64, u32); 21] = [
    ("black", 0x1e1e1e, 0x242424, true, 0.5, 0x929292),
    ("darkGray", 0x757575, 0x424242, true, 0.5, 0xa1a1a1),
    ("red", 0xf24822, 0xbd2915, true, 0.5, 0xc7968f),
    ("orange", 0xff9e42, 0xeb7500, false, 0.5, 0xe9b780),
    ("yellow", 0xffc943, 0xe8a302, false, 0.5, 0xf5d280),
    ("green", 0x66d575, 0x3e9b4b, false, 0.5, 0x80c79e),
    ("teal", 0x5ad8cc, 0x369e94, false, 0.5, 0x80c9c6),
    ("blue", 0x3dadff, 0x007ad2, true, 0.7, 0x4d99d3),
    ("violet", 0x874fff, 0x5427b4, true, 0.5, 0xa792d0),
    ("pink", 0xf849c1, 0xb42487, true, 0.5, 0xce92bb),
    ("white", 0xffffff, 0x757575, false, 0.5, 0xf1f1f1),
    ("gray", 0xb3b3b3, 0x797979, false, 0.5, 0xbcbcbc),
    ("lightGray", 0xd9d9d9, 0xa5a5a5, false, 0.7, 0xc0c0c0),
    ("lightRed", 0xffc7c2, 0xf24822, false, 0.7, 0xff9d8f),
    ("lightOrange", 0xffe0c2, 0xff9e42, false, 0.7, 0xf6c34d),
    ("lightYellow", 0xffecbd, 0xffc943, false, 0.7, 0xefd54d),
    ("lightGreen", 0xcdf4d3, 0x66d575, false, 0.7, 0xa8d7b4),
    ("lightTeal", 0xc6faf6, 0x5ad8cc, false, 0.5, 0xbcebeb),
    ("lightBlue", 0xc2e5ff, 0x3dadff, false, 0.7, 0x76ccff),
    ("lightViolet", 0xdcccff, 0x874fff, false, 0.7, 0xd5a3ff),
    ("lightPink", 0xffc2ec, 0xf849c1, false, 0.5, 0xffaaeb),
];

/// FigJam's color names, in palette order (`FIGJAM_COLOR_NAMES`).
pub fn fig_jam_color_names() -> impl Iterator<Item = &'static str> {
    PALETTE.iter().map(|entry| entry.0)
}

/// `parseColor('#rrggbb')`.
fn hex(rgb: u32) -> Color {
    let channel = |shift: u32| f64::from((rgb >> shift) & 0xff) / 255.0;
    Color {
        r: channel(16),
        g: channel(8),
        b: channel(0),
        a: 1.0,
    }
}

fn entry(name: &str) -> GraphResult<&'static (&'static str, u32, u32, bool, f64, u32)> {
    PALETTE
        .iter()
        .find(|e| e.0 == name)
        .ok_or_else(|| format!("InvalidOp: unknown FigJam color \"{name}\""))
}

/// `figJamColor(name)` (palette.ts:175).
pub fn fig_jam_color(name: &str) -> GraphResult<Color> {
    entry(name).map(|e| hex(e.1))
}

/// `sameColor(a, b)` (palette.ts:180).
fn same_color(a: Option<&Color>, b: &Color) -> bool {
    let close = |x: f64, y: f64| (x - y).abs() < 1.0 / 512.0;
    a.is_some_and(|a| close(a.r, b.r) && close(a.g, b.g) && close(a.b, b.b))
}

/// `figJamColorName(color)` (palette.ts:186).
pub fn fig_jam_color_name(color: Option<&Color>) -> Option<&'static str> {
    PALETTE
        .iter()
        .find(|e| same_color(color, &hex(e.1)))
        .map(|e| e.0)
}

/// `figJamFillMode(fill)` (palette.ts:191).
pub fn fig_jam_fill_mode(fill: Option<&Fill>) -> &'static str {
    match fill {
        Some(f) if f.visible && f.opacity != 0.0 => {
            if f.opacity < 1.0 {
                "transparent"
            } else {
                "fill"
            }
        }
        _ => "none",
    }
}

/// `figJamPairedStroke(name, mode)` (palette.ts:197).
fn paired_stroke(name: &str, mode: &str) -> GraphResult<Color> {
    entry(name).map(|e| hex(if mode == "fill" { e.2 } else { e.5 }))
}

/// `pairedLabel(name, mode)` (palette.ts:202): its color and opacity.
fn paired_label(name: &str, mode: &str) -> GraphResult<(Color, f64)> {
    let light = entry(name)?.3 && (mode == "fill" || name == "black") && mode != "none";
    Ok(if light {
        (hex(0xffffff), 1.0)
    } else {
        (hex(0x000000), 0.8)
    })
}

/// A solid paint as a one-paint patch of `key`, read through the node checker.
fn solid_patch(key: &str, color: &Color, opacity: f64, extra: &str) -> GraphResult<NodePatch> {
    let n = js_json::number_to_string;
    decode_node_patch(&format!(
        r#"{{"{key}":[{{"type":"SOLID","color":{{"r":{},"g":{},"b":{},"a":{}}},"opacity":{},"visible":true{extra}}}]}}"#,
        n(color.r),
        n(color.g),
        n(color.b),
        n(color.a),
        n(opacity)
    ))
}

fn strokes_of<'n>(node: &'n SceneNode, method: &str) -> GraphResult<&'n [Stroke]> {
    node.strokes.value().map(Vec::as_slice).ok_or_else(|| {
        format!("TypeError: Cannot read properties of undefined (reading '{method}')")
    })
}

/// `figJamLineStyleFields(shape, style)` (palette.ts:265).
pub fn fig_jam_line_style_fields(node: &SceneNode, style: &str) -> GraphResult<NodePatch> {
    let dash: Vec<f64> = if style == "dashed" {
        vec![16.0, 10.0]
    } else {
        Vec::new()
    };
    let strokes = strokes_of(node, "map")?
        .iter()
        .map(|stroke| Stroke {
            opacity: if style == "none" { 0.0 } else { 1.0 },
            dash_pattern: Field::Value(dash.clone()),
            ..stroke.clone()
        })
        .collect();
    Ok(NodePatch(vec![
        NodeField::Strokes(Slot::Value(strokes)),
        NodeField::Dashpattern(Slot::Value(dash)),
    ]))
}

/// `figJamLineColorFields(shape, name)` (palette.ts:289).
pub fn fig_jam_line_color_fields(node: &SceneNode, name: &str) -> GraphResult<NodePatch> {
    let color = fig_jam_color(name)?;
    let strokes = strokes_of(node, "length")?;
    if strokes.is_empty() {
        return solid_patch("strokes", &color, 1.0, r#","weight":4,"align":"CENTER""#);
    }
    let strokes = strokes
        .iter()
        .map(|stroke| Stroke {
            color: color.clone(),
            opacity: 1.0,
            ..stroke.clone()
        })
        .collect();
    Ok(NodePatch(vec![NodeField::Strokes(Slot::Value(strokes))]))
}

/// `figJamShapePaint(shape, label, name, mode)` (palette.ts:227): the shape's and the label's
/// changes.
pub fn fig_jam_shape_paint(
    shape: &SceneNode,
    label: Option<&SceneNode>,
    name: &str,
    mode: &str,
) -> GraphResult<(NodePatch, NodePatch)> {
    let fills = shape
        .fills
        .value()
        .ok_or("TypeError: Cannot read properties of undefined (reading 'at')")?;
    let fill = fills.first();
    let current = fig_jam_color_name(fill.map(|f| &f.color));
    let current_mode = fig_jam_fill_mode(fill);
    let opacity = match mode {
        "transparent" => entry(name)?.4,
        "fill" => 1.0,
        _ => 0.0,
    };
    let mut shape_patch = solid_patch("fills", &fig_jam_color(name)?, opacity, "")?;
    let strokes = strokes_of(shape, "at")?;
    let stroke = strokes.first();
    let stroke_follows = match (stroke, current) {
        (Some(stroke), Some(current)) => {
            same_color(Some(&stroke.color), &paired_stroke(current, current_mode)?)
        }
        _ => true,
    };
    if let Some(stroke) = stroke
        && stroke_follows
    {
        let mut next = vec![Stroke {
            color: paired_stroke(name, mode)?,
            ..stroke.clone()
        }];
        next.extend(strokes[1..].iter().cloned());
        shape_patch.0.push(NodeField::Strokes(Slot::Value(next)));
    }
    let label_fill = match label {
        Some(label) => label
            .fills
            .value()
            .ok_or("TypeError: Cannot read properties of undefined (reading 'at')")?
            .first(),
        None => None,
    };
    let paired = current.map(|c| paired_label(c, current_mode)).transpose()?;
    let label_follows = match (label_fill, &paired) {
        (Some(f), Some((color, opacity))) => {
            same_color(Some(&f.color), color) && (f.opacity - opacity).abs() < 0.01
        }
        _ => true,
    };
    let label_patch = if label.is_some() && label_follows {
        let (color, opacity) = paired_label(name, mode)?;
        solid_patch("fills", &color, opacity, "")?
    } else {
        NodePatch::default()
    };
    Ok((shape_patch, label_patch))
}

/// `FIGJAM_TEXT_SIZES` trackings and `FIGJAM_TYPEFACES` faces (text.ts:8, :22).
const TRACKING: [f64; 5] = [-1.1, -1.9, -2.2, -2.2, -2.3];
const FACES: [(&str, f64, bool); 4] = [
    ("simple", 500.0, true),
    ("bookish", 400.0, true),
    ("technical", 500.0, true),
    ("scribbled", 400.0, false),
];

fn face(typeface: &str) -> GraphResult<usize> {
    FACES
        .iter()
        .position(|f| f.0 == typeface)
        .ok_or_else(|| format!("InvalidOp: unknown FigJam typeface \"{typeface}\""))
}

fn size_fields_json(size: &str, typeface: &str) -> GraphResult<String> {
    let index = TEXT_SIZES
        .iter()
        .position(|s| s.0 == size)
        .ok_or_else(|| format!("InvalidOp: unknown FigJam text size \"{size}\""))?;
    let tracking = if FACES[face(typeface)?].2 {
        TRACKING[index]
    } else {
        0.0
    };
    let n = js_json::number_to_string;
    Ok(format!(
        r#""fontSize":{},"lineHeight":{{"value":150,"unit":"PERCENT"}},"letterSpacing":{{"value":{},"unit":"PERCENT"}}"#,
        n(TEXT_SIZES[index].1),
        n(tracking)
    ))
}

/// `figJamTextSizeFields(size, typeface)` (text.ts:37).
pub fn fig_jam_text_size_fields(size: &str, typeface: &str) -> GraphResult<NodePatch> {
    decode_node_patch(&format!("{{{}}}", size_fields_json(size, typeface)?))
}

/// `figJamTypefaceFields(typeface, text)` (text.ts:67).
pub fn fig_jam_typeface_fields(typeface: &str, node: &SceneNode) -> GraphResult<NodePatch> {
    let (_, weight, _) = FACES[face(typeface)?];
    let family = TYPEFACES[face(typeface)?].1;
    decode_node_patch(&format!(
        r#"{{"fontFamily":"{family}","fontWeight":{},"italic":false,{}}}"#,
        js_json::number_to_string(weight),
        size_fields_json(fig_jam_text_size(node), typeface)?
    ))
}
