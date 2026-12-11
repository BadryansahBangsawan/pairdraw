//! `packages/core/src/io/formats/svg/strokes.ts` and stroke/dash helpers.

use scene_graph::types::{
    Field, NodeType, SceneNode, SceneNodeStrokeAlign, Stroke, StrokeCap, VectorNetwork,
    VectorSegment, VectorVertex,
};

use crate::arrows::{has_trimmed_shaft, trim_arrow_shafts};
use crate::defs::SvgExportContext;
use crate::node::{AttrVal, SvgChild, SvgNode, svg};
use crate::paths::{
    box_outline_path, fmt2, js_round, node_outline_path, round2, shape_with_text_details_path,
    shape_with_text_outline_path,
};

pub fn normalize_dash_pattern(dash: &[f64]) -> Vec<f64> {
    if dash.is_empty() {
        return Vec::new();
    }
    if dash.len().is_multiple_of(2) {
        dash.to_vec()
    } else {
        let mut out = Vec::with_capacity(dash.len() * 2);
        out.extend_from_slice(dash);
        out.extend_from_slice(dash);
        out
    }
}

pub fn fitted_dash_pattern(length: f64, pattern: &[f64]) -> Option<(Vec<f64>, f64)> {
    let period: f64 = pattern.iter().sum();
    if period <= 0.0 || length <= 0.0 {
        return None;
    }
    let count = js_round(length / period).max(1.0);
    let scale = length / (count * period);
    let intervals: Vec<f64> = pattern.iter().map(|s| s * scale).collect();
    let offset = (pattern[0] * scale) / 2.0;
    Some((intervals, offset))
}

/// `lineStrokeEnds` (arrow-caps.ts:345): the shaft's ends, inset for a cap that covers its tip.
fn line_stroke_ends(
    width: f64,
    height: f64,
    weight: f64,
    cap: StrokeCap,
) -> ((f64, f64), (f64, f64)) {
    let length = width.hypot(height);
    if length == 0.0 {
        return ((0.0, 0.0), (0.0, 0.0));
    }
    let (ux, uy) = (width / length, height / length);
    let inset = if matches!(cap, StrokeCap::None | StrokeCap::ArrowEquilateral) {
        0.0
    } else {
        weight.min(length) / 2.0
    };
    let offset = ((uy * weight) / 2.0, (-ux * weight) / 2.0);
    (
        (ux * inset + offset.0, uy * inset + offset.1),
        (
            width - ux * inset + offset.0,
            height - uy * inset + offset.1,
        ),
    )
}

pub fn line_stroke_path(
    node: &SceneNode,
    weight: f64,
    cap: StrokeCap,
) -> (VectorNetwork, (f64, f64), (f64, f64)) {
    let w = node.width.value().copied().unwrap_or(0.0);
    let h = node.height.value().copied().unwrap_or(0.0);
    let (start, end) = line_stroke_ends(w, h, weight, cap);
    let zero = scene_graph::types::Vector { x: 0.0, y: 0.0 };
    let network = VectorNetwork {
        vertices: vec![
            VectorVertex {
                x: start.0,
                y: start.1,
                stroke_cap: Field::Absent,
                stroke_join: Field::Absent,
                corner_radius: Field::Absent,
                handle_mirroring: Field::Absent,
            },
            VectorVertex {
                x: end.0,
                y: end.1,
                stroke_cap: Field::Absent,
                stroke_join: Field::Absent,
                corner_radius: Field::Absent,
                handle_mirroring: Field::Absent,
            },
        ],
        segments: vec![VectorSegment {
            start: 0.0,
            end: 1.0,
            tangent_start: zero.clone(),
            tangent_end: zero,
        }],
        regions: Vec::new(),
    };
    let trimmed = if has_trimmed_shaft(&network, cap) {
        trim_arrow_shafts(&network, cap, weight)
    } else {
        network.clone()
    };
    let from = (trimmed.vertices[0].x, trimmed.vertices[0].y);
    let to = (trimmed.vertices[1].x, trimmed.vertices[1].y);
    (network, from, to)
}

pub fn closed_outline_path(node: &SceneNode) -> Option<String> {
    let kind = *node.type_.value()?;
    match kind {
        NodeType::Line | NodeType::Vector | NodeType::BooleanOperation => None,
        NodeType::ShapeWithText => Some(shape_with_text_outline_path(node)),
        NodeType::Ellipse => {
            if matches!(node.arc_data.value(), Some(Some(_))) {
                None
            } else {
                node_outline_path(node)
            }
        }
        NodeType::Polygon | NodeType::Star => node_outline_path(node),
        _ => Some(box_outline_path(node)),
    }
}

pub fn aligned_stroke<'a>(node: &SceneNode, stroke: Option<&'a Stroke>) -> Option<&'a Stroke> {
    let s = stroke?;
    if s.align == SceneNodeStrokeAlign::Center {
        return None;
    }
    closed_outline_path(node).map(|_| s)
}

pub fn aligned_stroke_element(
    node: &SceneNode,
    stroke: &Stroke,
    stroke_attrs: &[(String, AttrVal)],
    ctx: &mut SvgExportContext<'_>,
    outline_override: Option<&str>,
) -> Vec<SvgNode> {
    let owned_outline;
    let outline = match outline_override {
        Some(o) => o,
        None => {
            let Some(o) = closed_outline_path(node) else {
                return Vec::new();
            };
            owned_outline = o;
            &owned_outline
        }
    };
    let clip_id = ctx.next_def_id("clip");
    if stroke.align == SceneNodeStrokeAlign::Inside {
        ctx.defs.push(svg(
            "clipPath",
            vec![("id", Some(AttrVal::Str(clip_id.clone())))],
            vec![Some(SvgChild::Node(svg(
                "path",
                vec![("d", Some(AttrVal::Str(outline.to_owned())))],
                Vec::new(),
            )))],
        ));
    } else {
        let miter_limit = node.stroke_miter_limit.value().copied().unwrap_or(4.0);
        let margin = stroke.weight * miter_limit.max(2.0);
        let w = node.width.value().copied().unwrap_or(0.0);
        let h = node.height.value().copied().unwrap_or(0.0);
        let left = fmt2(-margin);
        let top = fmt2(-margin);
        let right = fmt2(w + margin);
        let bottom = fmt2(h + margin);
        let around = format!("M{left} {top}H{right}V{bottom}H{left}Z");
        ctx.defs.push(svg(
            "clipPath",
            vec![("id", Some(AttrVal::Str(clip_id.clone())))],
            vec![Some(SvgChild::Node(svg(
                "path",
                vec![
                    ("d", Some(AttrVal::Str(format!("{around}{outline}")))),
                    ("clip-rule", Some(AttrVal::Str("evenodd".into()))),
                ],
                Vec::new(),
            )))],
        ));
    }
    let mut path_node = svg(
        "path",
        vec![
            ("d", Some(AttrVal::Str(outline.to_owned()))),
            ("fill", Some(AttrVal::Str("none".into()))),
        ],
        Vec::new(),
    );
    for (k, v) in stroke_attrs {
        path_node.set_attr(k, v.clone());
    }
    path_node.set_attr("stroke-width", AttrVal::Num(round2(stroke.weight * 2.0)));
    path_node.set_attr("clip-path", AttrVal::Str(format!("url(#{clip_id})")));
    vec![path_node]
}

pub fn shape_with_text_detail_elements(
    node: &SceneNode,
    stroke_attrs: &[(String, AttrVal)],
    ctx: &mut SvgExportContext<'_>,
) -> Vec<SvgNode> {
    if !stroke_attrs.iter().any(|(k, _)| k == "stroke") {
        return Vec::new();
    }
    let Some(details) = shape_with_text_details_path(node) else {
        return Vec::new();
    };
    let clip_id = ctx.next_def_id("clip");
    ctx.defs.push(svg(
        "clipPath",
        vec![("id", Some(AttrVal::Str(clip_id.clone())))],
        vec![Some(SvgChild::Node(svg(
            "path",
            vec![("d", Some(AttrVal::Str(shape_with_text_outline_path(node))))],
            Vec::new(),
        )))],
    ));
    let mut path_node = svg(
        "path",
        vec![
            ("d", Some(AttrVal::Str(details))),
            ("fill", Some(AttrVal::Str("none".into()))),
        ],
        Vec::new(),
    );
    for (k, v) in stroke_attrs {
        path_node.set_attr(k, v.clone());
    }
    path_node.set_attr("clip-path", AttrVal::Str(format!("url(#{clip_id})")));
    vec![path_node]
}
