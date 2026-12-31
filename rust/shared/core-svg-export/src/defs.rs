//! `packages/core/src/io/formats/svg/defs.ts`.

use std::rc::Rc;

use scene_graph::scene::Graph;
use scene_graph::types::{Color, Fill, FillType, FontVariation, ImageScaleMode, Matrix, SceneNode};
use serde_json::json;
use sg_gradient::{GradientTransform, gradient_point, invert_gradient_transform};
use sg_images::image_mime_type;

use crate::node::{AttrVal, SvgChild, SvgNode, svg};
use crate::paths::{fmt_num, fmt2, round, round2};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RenderColorSpace {
    Srgb,
    DisplayP3,
}

impl RenderColorSpace {
    pub fn as_str(self) -> &'static str {
        match self {
            RenderColorSpace::Srgb => "srgb",
            RenderColorSpace::DisplayP3 => "display-p3",
        }
    }
}

/// A paint `readIconTint` marks for the icon's colour (`IconPaint`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TintPaint {
    Fill,
    Stroke,
}

/// `SVGCharacterEdges` (`svg/text/lines.ts`): the left and right edges of a character's glyphs,
/// in the node's own coordinates.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct SvgCharacterEdges {
    pub left: f64,
    pub right: f64,
}

/// `SVGFallbackFace`: a face, and which of its style's files, that draws characters their own file
/// has no glyphs for.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct SvgFallbackFace {
    pub family: String,
    pub style: String,
    /// 0 for the style's own file, then its shards.
    pub file: usize,
}

/// `SVGTextLine`: one line of a text node as the editor laid it out, in the node's own
/// coordinates. `start`/`end` index the node's text in UTF-16 units; `end` is exclusive and may
/// include the newline that ends the line.
#[derive(Clone, Debug, Default)]
pub struct SvgTextLine {
    pub start: usize,
    pub end: usize,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    /// `characters`: where each character's glyphs stand, by index in the node's text. An empty
    /// list is a line without edges, as a missing map is in the original. The lines of a text share
    /// the one list.
    pub characters: Rc<Vec<Option<SvgCharacterEdges>>>,
    /// `fallbacks`: the face that draws each character another file than its text's own draws,
    /// by index in the node's text.
    pub fallbacks: Rc<Vec<Option<SvgFallbackFace>>>,
}

impl SvgTextLine {
    /// `line.characters?.get(index)`.
    pub fn character(&self, index: usize) -> Option<&SvgCharacterEdges> {
        self.characters.get(index).and_then(Option::as_ref)
    }

    /// `line.fallbacks?.get(index)`.
    pub fn fallback(&self, index: usize) -> Option<&SvgFallbackFace> {
        self.fallbacks.get(index).and_then(Option::as_ref)
    }

    /// `characters.has(index)`.
    pub fn has_character(&self, index: usize) -> bool {
        self.character(index).is_some()
    }
}

/// `SVGTextLayout`: the measured lines of a text node, or `None` when it has none.
pub type SvgTextLayout<'a> = &'a dyn Fn(&SceneNode) -> Option<Vec<SvgTextLine>>;

/// `SVGFontRequest` (`svg/defs.ts:37`): a face text is drawn in, with what sets its axes.
#[derive(Clone, Debug, PartialEq)]
pub struct SvgFontRequest {
    pub family: String,
    pub style: String,
    pub weight: f64,
    pub italic: bool,
    /// Which of the style's files draws the text, 0 for its own then its shards.
    pub file: usize,
    pub font_size: f64,
    pub variations: Vec<FontVariation>,
    pub optical_size_from_font_size: bool,
}

/// `SVGFontAlias` (`svg/defs.ts:46`): the family to name a font face by instead of its own, or
/// `None` to keep the face.
pub type SvgFontAlias<'a> = &'a dyn Fn(&SvgFontRequest) -> Option<String>;

/// `drawnFontVariations` (`canvas/text/font-families.ts:34`): the axis values a font request is
/// drawn at, used when computing a fallback span's `SvgFontRequest`.
pub type DrawnVariationsResolver<'a> = &'a dyn Fn(&SvgFontRequest) -> Vec<FontVariation>;

/// `BooleanPathResolver`: a boolean operation's live result path as SVG path data.
pub type BooleanPathResolver<'a> = &'a dyn Fn(&Graph, &SceneNode) -> Option<String>;

/// `StrokeOutlinePath`: a node's visible strokes as filled path data in its own box, and the rule
/// that fills it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct StrokeOutlinePath {
    pub d: String,
    /// Path operations that take an area out leave holes that only the even-odd rule keeps.
    pub even_odd: bool,
}

/// `StrokeOutlineResolver`: a node's visible strokes as a filled outline, or `None` when they
/// cover nothing.
pub type StrokeOutlineResolver<'a> = &'a dyn Fn(&Graph, &SceneNode) -> Option<StrokeOutlinePath>;

pub struct SvgExportContext<'g> {
    pub defs: Vec<SvgNode>,
    pub def_id_counter: usize,
    pub graph: &'g Graph,
    pub color_space: RenderColorSpace,
    pub document_color_space: String,
    pub id_prefix: Option<String>,
    /// `ctx.tint?.(node) ?? []`: the paints an icon's colour sets, per layer.
    pub tint: Option<fn(&SceneNode) -> Vec<TintPaint>>,
    /// `ctx.textLayout`: measured line breaks of each text node.
    pub text_layout: Option<SvgTextLayout<'g>>,
    /// `ctx.fontAlias`: family alias for embedded PDF fonts.
    pub font_alias: Option<SvgFontAlias<'g>>,
    /// `drawnFontVariations` resolver for fallback font requests.
    pub drawn_variations: Option<DrawnVariationsResolver<'g>>,
    /// `ctx.booleanPath`: a boolean operation's live result path, which it stores none of.
    pub boolean_path: Option<BooleanPathResolver<'g>>,
    /// `ctx.strokeOutline`: a vector mask's stroke band as filled path data.
    pub stroke_outline: Option<StrokeOutlineResolver<'g>>,
}

impl<'g> SvgExportContext<'g> {
    pub fn next_def_id(&mut self, prefix: &str) -> String {
        let id = format!(
            "{}{prefix}{}",
            self.id_prefix.as_deref().unwrap_or(""),
            self.def_id_counter
        );
        self.def_id_counter += 1;
        id
    }
}

pub fn format_color(
    color: &Color,
    opacity: f64,
    color_space: RenderColorSpace,
    document_space: &str,
) -> String {
    let painted = json!({
        "r": color.r,
        "g": color.g,
        "b": color.b,
        "a": color.a * opacity,
    });
    if color_space == RenderColorSpace::DisplayP3 {
        return sg_color::color_to_profile_css(
            painted,
            document_space.to_owned(),
            "display-p3".to_owned(),
        )
        .unwrap_or_else(|_| "#000000".to_owned());
    }
    let alpha_color =
        sg_color::convert_color(painted, document_space.to_owned(), "srgb".to_owned(), None)
            .unwrap_or_else(|_| json!({ "r": 0.0, "g": 0.0, "b": 0.0, "a": 1.0 }));
    sg_color::color_to_hex(alpha_color).unwrap_or_else(|_| "#000000".to_owned())
}

pub fn format_solid_color(
    color: &Color,
    opacity: f64,
    color_space: RenderColorSpace,
    document_space: &str,
) -> String {
    if color_space == RenderColorSpace::DisplayP3 {
        let opaque = Color {
            a: 1.0,
            ..color.clone()
        };
        return format_color(&opaque, round2(opacity), color_space, document_space);
    }
    format_color(color, 1.0, color_space, document_space)
}

pub fn solid_fill_opacity(
    fill: &Fill,
    color_space: RenderColorSpace,
    separate: bool,
) -> Option<f64> {
    if fill.type_ != FillType::Solid || (color_space == RenderColorSpace::DisplayP3 && !separate) {
        return None;
    }
    let alpha = round2(fill.opacity);
    (alpha < 1.0).then_some(alpha)
}

fn to_sg_grad_transform(t: &Matrix) -> GradientTransform {
    [t.m00, t.m01, t.m02, t.m10, t.m11, t.m12]
}

fn is_identity_gradient_transform(t: GradientTransform) -> bool {
    t[0] == 1.0 && t[1] == 0.0 && t[2] == 0.0 && t[3] == 0.0 && t[4] == 1.0 && t[5] == 0.0
}

fn create_gradient_def(
    fill: &Fill,
    node: &SceneNode,
    ctx: &mut SvgExportContext<'_>,
) -> Option<(String, SvgNode)> {
    let stops = fill.gradient_stops.value()?;
    let t = fill.gradient_transform.value()?;
    let sg_t = to_sg_grad_transform(t);

    let stop_nodes: Vec<Option<SvgChild>> = stops
        .iter()
        .map(|s| {
            let stop_color =
                format_color(&s.color, 1.0, ctx.color_space, &ctx.document_color_space);
            let stop_opacity = (s.color.a < 1.0).then(|| AttrVal::Num(round2(s.color.a)));
            Some(SvgChild::Node(svg(
                "stop",
                vec![
                    (
                        "offset",
                        Some(AttrVal::Str(format!("{}%", fmt2(s.position * 100.0)))),
                    ),
                    ("stop-color", Some(AttrVal::Str(stop_color))),
                    ("stop-opacity", stop_opacity),
                ],
                Vec::new(),
            )))
        })
        .collect();

    let id = ctx.next_def_id("grad");
    let to_layer = invert_gradient_transform(sg_t);
    let transform = if is_identity_gradient_transform(to_layer) {
        None
    } else {
        let vals = [
            to_layer[0],
            to_layer[3],
            to_layer[1],
            to_layer[4],
            to_layer[2],
            to_layer[5],
        ]
        .map(|v| fmt_num(round(v, 6)))
        .join(" ");
        Some(AttrVal::Str(format!("matrix({vals})")))
    };

    match fill.type_ {
        FillType::GradientLinear => Some((
            id.clone(),
            svg(
                "linearGradient",
                vec![
                    ("id", Some(AttrVal::Str(id))),
                    ("x1", Some(AttrVal::Num(0.0))),
                    ("y1", Some(AttrVal::Num(0.5))),
                    ("x2", Some(AttrVal::Num(1.0))),
                    ("y2", Some(AttrVal::Num(0.5))),
                    (
                        "gradientUnits",
                        Some(AttrVal::Str("objectBoundingBox".into())),
                    ),
                    ("gradientTransform", transform),
                ],
                stop_nodes,
            ),
        )),
        FillType::GradientRadial | FillType::GradientDiamond => Some((
            id.clone(),
            svg(
                "radialGradient",
                vec![
                    ("id", Some(AttrVal::Str(id))),
                    ("cx", Some(AttrVal::Num(0.5))),
                    ("cy", Some(AttrVal::Num(0.5))),
                    ("r", Some(AttrVal::Num(0.5))),
                    (
                        "gradientUnits",
                        Some(AttrVal::Str("objectBoundingBox".into())),
                    ),
                    ("gradientTransform", transform),
                ],
                stop_nodes,
            ),
        )),
        FillType::GradientAngular => {
            let center = gradient_point(sg_t, (0.5, 0.5));
            let w = node.width.value().copied().unwrap_or(0.0);
            let h = node.height.value().copied().unwrap_or(0.0);
            let cx = round2(center.0 * w);
            let cy = round2(center.1 * h);
            let r = w.max(h);
            Some((
                id.clone(),
                svg(
                    "radialGradient",
                    vec![
                        ("id", Some(AttrVal::Str(id))),
                        ("cx", Some(AttrVal::Num(cx))),
                        ("cy", Some(AttrVal::Num(cy))),
                        ("r", Some(AttrVal::Num(r))),
                        ("gradientUnits", Some(AttrVal::Str("userSpaceOnUse".into()))),
                    ],
                    stop_nodes,
                ),
            ))
        }
        _ => None,
    }
}

fn base64_encode(data: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for chunk in data.chunks(3) {
        let b0 = u32::from(chunk[0]);
        let b1 = u32::from(*chunk.get(1).unwrap_or(&0));
        let b2 = u32::from(*chunk.get(2).unwrap_or(&0));
        let triple = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((triple >> 18) & 0x3F) as usize] as char);
        out.push(TABLE[((triple >> 12) & 0x3F) as usize] as char);
        out.push(if chunk.len() > 1 {
            TABLE[((triple >> 6) & 0x3F) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            TABLE[(triple & 0x3F) as usize] as char
        } else {
            '='
        });
    }
    out
}

fn invert_3x3(m: [f64; 9]) -> Option<[f64; 9]> {
    let [a, b, c, d, e, f, g, h, i] = m;
    let c00 = e * i - f * h;
    let c01 = f * g - d * i;
    let c02 = d * h - e * g;
    let det = a * c00 + b * c01 + c * c02;
    if det.abs() < 1e-12 || !det.is_finite() {
        return None;
    }
    let inv = 1.0 / det;
    Some([
        c00 * inv,
        (c * h - b * i) * inv,
        (b * f - c * e) * inv,
        c01 * inv,
        (a * i - c * g) * inv,
        (c * d - a * f) * inv,
        c02 * inv,
        (b * g - a * h) * inv,
        (a * e - b * d) * inv,
    ])
}

fn mul_3x3(a: [f64; 9], b: [f64; 9]) -> [f64; 9] {
    [
        a[0] * b[0] + a[1] * b[3] + a[2] * b[6],
        a[0] * b[1] + a[1] * b[4] + a[2] * b[7],
        a[0] * b[2] + a[1] * b[5] + a[2] * b[8],
        a[3] * b[0] + a[4] * b[3] + a[5] * b[6],
        a[3] * b[1] + a[4] * b[4] + a[5] * b[7],
        a[3] * b[2] + a[4] * b[5] + a[5] * b[8],
        a[6] * b[0] + a[7] * b[3] + a[8] * b[6],
        a[6] * b[1] + a[7] * b[4] + a[8] * b[7],
        a[6] * b[2] + a[7] * b[5] + a[8] * b[8],
    ]
}

fn crop_local_matrix(fill: &Fill, w: f64, h: f64) -> [f64; 9] {
    if let Some(t) = fill.image_transform.value()
        && let Some(inv) = invert_3x3([t.m00, t.m01, t.m02, t.m10, t.m11, t.m12, 0.0, 0.0, 1.0])
    {
        return mul_3x3([w, 0.0, 0.0, 0.0, h, 0.0, 0.0, 0.0, 1.0], inv);
    }
    [w, 0.0, 0.0, 0.0, h, 0.0, 0.0, 0.0, 1.0]
}

fn create_image_pattern(
    fill: &Fill,
    node: &SceneNode,
    ctx: &mut SvgExportContext<'_>,
) -> Option<(String, SvgNode)> {
    let hash = fill.image_hash.value()?;
    let data = ctx.graph.images.get(hash)?;
    let id = ctx.next_def_id("img");
    let b64 = base64_encode(data);
    let mime = image_mime_type(data);
    let w = node.width.value().copied().unwrap_or(0.0);
    let h = node.height.value().copied().unwrap_or(0.0);

    if fill.image_scale_mode.value().copied() == Some(ImageScaleMode::Crop) {
        let m = crop_local_matrix(fill, w, h);
        let transform = format!(
            "matrix({} {} {} {} {} {})",
            fmt2(m[0]),
            fmt2(m[3]),
            fmt2(m[1]),
            fmt2(m[4]),
            fmt2(m[2]),
            fmt2(m[5])
        );
        return Some((
            id.clone(),
            svg(
                "pattern",
                vec![
                    ("id", Some(AttrVal::Str(id))),
                    ("patternUnits", Some(AttrVal::Str("userSpaceOnUse".into()))),
                    ("width", Some(AttrVal::Num(w))),
                    ("height", Some(AttrVal::Num(h))),
                ],
                vec![Some(SvgChild::Node(svg(
                    "image",
                    vec![
                        (
                            "href",
                            Some(AttrVal::Str(format!("data:{mime};base64,{b64}"))),
                        ),
                        ("width", Some(AttrVal::Num(1.0))),
                        ("height", Some(AttrVal::Num(1.0))),
                        ("preserveAspectRatio", Some(AttrVal::Str("none".into()))),
                        ("transform", Some(AttrVal::Str(transform))),
                    ],
                    Vec::new(),
                )))],
            ),
        ));
    }

    let pattern_transform = fill
        .image_rotation
        .value()
        .copied()
        .filter(|&r| r != 0.0)
        .map(|r| AttrVal::Str(format!("rotate({} 0.5 0.5)", fmt2(r))));
    let preserve = if fill.image_scale_mode.value().copied() == Some(ImageScaleMode::Fit) {
        "xMidYMid meet"
    } else {
        "xMidYMid slice"
    };
    Some((
        id.clone(),
        svg(
            "pattern",
            vec![
                ("id", Some(AttrVal::Str(id))),
                (
                    "patternUnits",
                    Some(AttrVal::Str("objectBoundingBox".into())),
                ),
                ("width", Some(AttrVal::Num(1.0))),
                ("height", Some(AttrVal::Num(1.0))),
                ("patternTransform", pattern_transform),
            ],
            vec![Some(SvgChild::Node(svg(
                "image",
                vec![
                    (
                        "href",
                        Some(AttrVal::Str(format!("data:{mime};base64,{b64}"))),
                    ),
                    ("width", Some(AttrVal::Num(w))),
                    ("height", Some(AttrVal::Num(h))),
                    ("preserveAspectRatio", Some(AttrVal::Str(preserve.into()))),
                ],
                Vec::new(),
            )))],
        ),
    ))
}

pub fn resolve_fill(
    fill: &Fill,
    node: &SceneNode,
    ctx: &mut SvgExportContext<'_>,
) -> Option<String> {
    if !fill.visible {
        return None;
    }
    match fill.type_ {
        FillType::Solid
        | FillType::Mesh
        | FillType::Pattern
        | FillType::Noise
        | FillType::Custom => Some(format_solid_color(
            &fill.color,
            fill.opacity,
            ctx.color_space,
            &ctx.document_color_space,
        )),
        FillType::GradientLinear
        | FillType::GradientRadial
        | FillType::GradientAngular
        | FillType::GradientDiamond => {
            let (id, def_node) = create_gradient_def(fill, node, ctx)?;
            ctx.defs.push(def_node);
            Some(format!("url(#{id})"))
        }
        FillType::Image => {
            let (id, def_node) = create_image_pattern(fill, node, ctx)?;
            ctx.defs.push(def_node);
            Some(format!("url(#{id})"))
        }
        FillType::Video => None,
    }
}

pub fn svg_stroke_cap(cap: &str) -> Option<&'static str> {
    match cap {
        "NONE" => Some("butt"),
        "ROUND" => Some("round"),
        "SQUARE" => Some("square"),
        _ => None,
    }
}

pub fn svg_stroke_join(join: &str) -> Option<&'static str> {
    match join {
        "MITER" => Some("miter"),
        "ROUND" => Some("round"),
        "BEVEL" => Some("bevel"),
        _ => None,
    }
}

pub fn svg_blend_mode(mode: &str) -> Option<&'static str> {
    match mode {
        "NORMAL" => Some("normal"),
        "DARKEN" => Some("darken"),
        "MULTIPLY" => Some("multiply"),
        "COLOR_BURN" => Some("color-burn"),
        "LIGHTEN" => Some("lighten"),
        "LINEAR_BURN" => Some("plus-darker"),
        "SCREEN" => Some("screen"),
        "LINEAR_DODGE" => Some("plus-lighter"),
        "COLOR_DODGE" => Some("color-dodge"),
        "OVERLAY" => Some("overlay"),
        "SOFT_LIGHT" => Some("soft-light"),
        "HARD_LIGHT" => Some("hard-light"),
        "DIFFERENCE" => Some("difference"),
        "EXCLUSION" => Some("exclusion"),
        "HUE" => Some("hue"),
        "SATURATION" => Some("saturation"),
        "COLOR" => Some("color"),
        "LUMINOSITY" => Some("luminosity"),
        _ => None,
    }
}
