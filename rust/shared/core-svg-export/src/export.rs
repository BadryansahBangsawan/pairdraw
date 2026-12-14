//! `packages/core/src/io/formats/svg/export.ts` (headless, without CanvasKit callbacks).

use js_value::JsValue;
use scene_graph::matrix::{IDENTITY, Mat3, invert, multiply};
use scene_graph::scene::Graph;
use scene_graph::scene::coordinate::{
    local_transform_from_world, node_local_matrix, node_rotation_origin,
};
use scene_graph::scene::geometry::ancestor_turn::VisualBounds;
use scene_graph::scene::geometry::visual::compute_descendant_visual_bounds;
use scene_graph::types::{
    BlendMode, Field, Fill, FillType, JsString, KeyOrder, MaskType, NodeType, SceneNode,
    SceneNodeStrokeAlign, Stroke, StrokeCap, StrokeJoin, VectorNetwork, WindingRule,
};
use serde_json::json;

use crate::arrows::{
    arrow_head_elements, clear_network_error, loose_segments, network_has_vertices,
    open_path_elements, take_network_error, vector_arrow_heads,
};
use crate::defs::{
    BooleanPathResolver, DrawnVariationsResolver, RenderColorSpace, StrokeOutlineResolver,
    SvgExportContext, SvgFontAlias, SvgTextLayout, TintPaint, format_solid_color, resolve_fill,
    solid_fill_opacity, svg_blend_mode, svg_stroke_cap, svg_stroke_join,
};
use crate::effects::create_filter_def;
use crate::node::{AttrVal, SvgChild, SvgNode, render_svg_node, svg};
use crate::paths::{
    box_outline_path, fmt_num, fmt2, geometry_blob_to_svg_path, has_radius, has_smooth_corners,
    make_polygon_points, round, round2, rounded_polygon_path, shape_with_text_outline_path,
    vector_network_to_json,
};
use crate::strokes::{
    aligned_stroke, aligned_stroke_element, fitted_dash_pattern, line_stroke_path,
    normalize_dash_pattern, shape_with_text_detail_elements,
};
use crate::text::render_text_node;

#[derive(Clone)]
pub struct SvgExportOptions<'a> {
    pub xml_declaration: bool,
    pub color_space: RenderColorSpace,
    pub document_color_space: Option<String>,
    /// `textLayout`: line breaks of text nodes as the editor laid them out, wraps included.
    pub text_layout: Option<SvgTextLayout<'a>>,
    /// `fontAlias`: the family to name an embedded PDF font face by instead of its own.
    pub font_alias: Option<SvgFontAlias<'a>>,
    /// `drawnFontVariations`: resolves a run's drawn axis values for fallback font requests.
    pub drawn_variations: Option<DrawnVariationsResolver<'a>>,
    /// `booleanPath`: the live result path of a boolean operation made in Pairdraw.
    pub boolean_path: Option<BooleanPathResolver<'a>>,
    /// `strokeOutline`: a vector mask layer's stroke band as filled path data.
    pub stroke_outline: Option<StrokeOutlineResolver<'a>>,
}

impl Default for SvgExportOptions<'_> {
    fn default() -> Self {
        Self {
            xml_declaration: true,
            color_space: RenderColorSpace::Srgb,
            document_color_space: None,
            text_layout: None,
            font_alias: None,
            drawn_variations: None,
            boolean_path: None,
            stroke_outline: None,
        }
    }
}

impl std::fmt::Debug for SvgExportOptions<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SvgExportOptions")
            .field("xml_declaration", &self.xml_declaration)
            .field("color_space", &self.color_space)
            .field("document_color_space", &self.document_color_space)
            .finish_non_exhaustive()
    }
}

/// The paint CSS `color` sets, for a tinted icon path (`CURRENT_COLOR`, `svg/export.ts`).
const CURRENT_COLOR: &str = "currentColor";

/// `ctx.tint` as `vectorElement` passes it: `readIconTint(node)` with its `fill`/`stroke`
/// paints, for the icon paths and nothing else.
pub fn icon_tint(node: &SceneNode) -> Vec<TintPaint> {
    match scene_graph::scene::icons::read_icon_tint(node) {
        JsValue::Array(items) => items
            .iter()
            .filter_map(|item| match item {
                JsValue::String(units) => match String::from_utf16_lossy(units).as_str() {
                    "fill" => Some(TintPaint::Fill),
                    "stroke" => Some(TintPaint::Stroke),
                    _ => None,
                },
                _ => None,
            })
            .collect(),
        _ => Vec::new(),
    }
}

fn translated(dx: f64, dy: f64) -> Mat3 {
    [1.0, 0.0, dx, 0.0, 1.0, dy, 0.0, 0.0, 1.0]
}

fn with_attrs(mut node: SvgNode, extra: &[(String, AttrVal)]) -> SvgNode {
    for (k, v) in extra {
        node.set_attr(k, v.clone());
    }
    node
}

fn network_elements(
    node: &SceneNode,
    network: &VectorNetwork,
    common: &[(String, AttrVal)],
) -> Vec<SvgNode> {
    // Every segment is read to build the regions' and open segments' paths, so a segment that
    // names no vertex is the TypeError the original throws at the first such read.
    if !network_has_vertices(network) {
        return Vec::new();
    }
    let regions_d = sg_vector_network::region_svg_paths(vector_network_to_json(network), json!(2))
        .unwrap_or_default();
    let mut regions: Vec<SvgNode> = regions_d
        .into_iter()
        .map(|d| {
            with_attrs(
                svg("path", vec![("d", Some(AttrVal::Str(d)))], Vec::new()),
                common,
            )
        })
        .collect();
    if loose_segments(network).is_empty() {
        return regions;
    }
    regions.extend(open_path_elements(node, network, common, true));
    regions
}

fn vector_fill_elements(
    attrs: &[(String, AttrVal)],
    visible_fills: &[Fill],
    stroke_attrs: &[(String, AttrVal)],
    common: &[(String, AttrVal)],
    node: &SceneNode,
    ctx: &mut SvgExportContext<'_>,
) -> Vec<SvgNode> {
    let mut elements = Vec::new();
    let common_stroke = common
        .iter()
        .find(|(k, _)| k == "stroke")
        .map(|(_, v)| v.as_str());
    for (index, fill) in visible_fills.iter().enumerate() {
        let Some(fill_attr) = resolve_fill(fill, node, ctx) else {
            continue;
        };
        let style = paint_blend_style(Some(fill));
        let last = index + 1 == visible_fills.len();
        let split_stroke = style.is_some() && last && common_stroke.as_deref() != Some("none");
        let stroke = if last && !split_stroke {
            common_stroke.clone()
        } else {
            Some("none".to_owned())
        };
        let mut p = with_attrs(svg("path", Vec::new(), Vec::new()), attrs);
        p.set_attr("fill", AttrVal::Str(fill_attr));
        if let Some(fo) = solid_fill_opacity(fill, ctx.color_space, false) {
            p.set_attr("fill-opacity", AttrVal::Num(fo));
        }
        if let Some(st) = style {
            p.set_attr("style", AttrVal::Str(st));
        }
        if let Some(stroke) = stroke {
            p.set_attr("stroke", AttrVal::Str(stroke));
        }
        elements.push(p);
        if split_stroke {
            let d = attrs.iter().find(|(k, _)| k == "d").map(|(_, v)| v.clone());
            let fr = attrs
                .iter()
                .find(|(k, _)| k == "fill-rule")
                .map(|(_, v)| v.clone());
            let mut sp = svg(
                "path",
                vec![
                    ("d", d),
                    ("fill-rule", fr),
                    ("fill", Some(AttrVal::Str("none".into()))),
                ],
                Vec::new(),
            );
            for (k, v) in stroke_attrs {
                sp.set_attr(k, v.clone());
            }
            elements.push(sp);
        }
    }
    elements
}

fn vector_shape_elements(
    node: &SceneNode,
    common: &[(String, AttrVal)],
    stroke_attrs: &[(String, AttrVal)],
    ctx: &mut SvgExportContext<'_>,
    fallback_fills: Option<&[Fill]>,
) -> Vec<SvgNode> {
    let mut elements = Vec::new();
    let fill_geo = node.fill_geometry.value().map_or(&[][..], Vec::as_slice);
    if !fill_geo.is_empty() {
        for geo in fill_geo {
            let d = geometry_blob_to_svg_path(&geo.commands_blob, Some(2));
            if d.is_empty() {
                continue;
            }
            let mut attrs = vec![("d".to_owned(), AttrVal::Str(d))];
            if geo.winding_rule == WindingRule::Evenodd {
                attrs.push(("fill-rule".to_owned(), AttrVal::Str("evenodd".into())));
            }
            attrs.extend(common.iter().cloned());
            let path_fills = geo
                .fills
                .value()
                .filter(|f| !f.is_empty())
                .map(Vec::as_slice)
                .or(fallback_fills);
            let Some(pf) = path_fills else {
                elements.push(with_attrs(svg("path", Vec::new(), Vec::new()), &attrs));
                continue;
            };
            let visible_fills: Vec<Fill> = pf.iter().filter(|f| f.visible).cloned().collect();
            if visible_fills.is_empty() {
                let mut p = with_attrs(svg("path", Vec::new(), Vec::new()), &attrs);
                p.set_attr("fill", AttrVal::Str("none".into()));
                elements.push(p);
                continue;
            }
            elements.extend(vector_fill_elements(
                &attrs,
                &visible_fills,
                stroke_attrs,
                common,
                node,
                ctx,
            ));
        }
    } else if let Some(Some(net)) = node.vector_network.value() {
        elements.extend(network_elements(node, net, common));
    }
    elements.extend(vector_stroke_tail(node, stroke_attrs));
    with_vector_fallback(elements, node, common)
}

fn with_vector_fallback(
    elements: Vec<SvgNode>,
    node: &SceneNode,
    common: &[(String, AttrVal)],
) -> Vec<SvgNode> {
    if !elements.is_empty() {
        return elements;
    }
    let w = round2(node.width.value().copied().unwrap_or(0.0));
    let h = round2(node.height.value().copied().unwrap_or(0.0));
    vec![with_attrs(
        svg(
            "rect",
            vec![
                ("width", Some(AttrVal::Num(w))),
                ("height", Some(AttrVal::Num(h))),
            ],
            Vec::new(),
        ),
        common,
    )]
}

fn vector_stroke_tail(node: &SceneNode, stroke_attrs: &[(String, AttrVal)]) -> Vec<SvgNode> {
    let mut elements = Vec::new();
    let stroke_geo = node.stroke_geometry.value().map_or(&[][..], Vec::as_slice);
    let stroke_color = stroke_attrs.iter().find(|(k, _)| k == "stroke");
    if !stroke_geo.is_empty()
        && let Some((_, sc)) = stroke_color
        && sc.as_str() != "none"
    {
        let opacity = stroke_attrs
            .iter()
            .find(|(k, _)| k == "stroke-opacity")
            .map(|(_, v)| v.clone());
        for geo in stroke_geo {
            let d = geometry_blob_to_svg_path(&geo.commands_blob, Some(2));
            if !d.is_empty() {
                elements.push(svg(
                    "path",
                    vec![
                        ("d", Some(AttrVal::Str(d))),
                        ("fill", Some(sc.clone())),
                        ("fill-opacity", opacity.clone()),
                        ("stroke", Some(AttrVal::Str("none".into()))),
                    ],
                    Vec::new(),
                ));
            }
        }
    }
    if let Some(Some(net)) = node.vector_network.value() {
        elements.extend(vector_arrow_heads(node, net, stroke_attrs));
    }
    elements
}

fn vector_stroke_elements(node: &SceneNode, stroke_attrs: &[(String, AttrVal)]) -> Vec<SvgNode> {
    let mut elements = Vec::new();
    let mut common = vec![("fill".to_owned(), AttrVal::Str("none".into()))];
    common.extend(stroke_attrs.iter().cloned());
    let fill_geo = node.fill_geometry.value().map_or(&[][..], Vec::as_slice);
    if !fill_geo.is_empty() {
        for geo in fill_geo {
            let d = geometry_blob_to_svg_path(&geo.commands_blob, Some(2));
            if !d.is_empty() {
                let mut p = svg(
                    "path",
                    vec![
                        ("d", Some(AttrVal::Str(d))),
                        (
                            "fill-rule",
                            (geo.winding_rule == WindingRule::Evenodd)
                                .then(|| AttrVal::Str("evenodd".into())),
                        ),
                    ],
                    Vec::new(),
                );
                p = with_attrs(p, &common);
                elements.push(p);
            }
        }
    } else if let Some(Some(net)) = node.vector_network.value() {
        elements.extend(network_elements(node, net, &common));
    }
    elements.extend(vector_stroke_tail(node, stroke_attrs));
    with_vector_fallback(elements, node, &common)
}

fn line_dash_attrs(stroke: Option<&Stroke>, length: f64) -> Vec<(String, AttrVal)> {
    let pat = stroke
        .and_then(|s| s.dash_pattern.value().map(Vec::as_slice))
        .map(normalize_dash_pattern)
        .unwrap_or_default();
    let Some((intervals, offset)) = fitted_dash_pattern(length, &pat) else {
        return Vec::new();
    };
    let dasharray = intervals
        .iter()
        .map(|s| fmt2(*s))
        .collect::<Vec<_>>()
        .join(" ");
    vec![
        ("stroke-dasharray".into(), AttrVal::Str(dasharray)),
        ("stroke-dashoffset".into(), AttrVal::Num(round2(offset))),
    ]
}

fn node_shape_elements(
    node: &SceneNode,
    fill_attr: Option<&str>,
    fill_opacity: Option<f64>,
    stroke_attrs: &[(String, AttrVal)],
    ctx: &mut SvgExportContext<'_>,
    stroke: Option<&Stroke>,
) -> Vec<SvgNode> {
    let mut common: Vec<(String, AttrVal)> = vec![(
        "fill".into(),
        AttrVal::Str(fill_attr.unwrap_or("none").to_owned()),
    )];
    if let Some(fo) = fill_opacity {
        common.push(("fill-opacity".into(), AttrVal::Num(fo)));
    }
    common.extend(stroke_attrs.iter().cloned());

    let kind = node.type_.value().copied().unwrap_or(NodeType::Rectangle);
    match kind {
        NodeType::Ellipse => {
            if matches!(node.arc_data.value(), Some(Some(_))) {
                let d = crate::paths::arc_path(node);
                vec![with_attrs(
                    svg("path", vec![("d", Some(AttrVal::Str(d)))], Vec::new()),
                    &common,
                )]
            } else {
                let w = node.width.value().copied().unwrap_or(0.0);
                let h = node.height.value().copied().unwrap_or(0.0);
                vec![with_attrs(
                    svg(
                        "ellipse",
                        vec![
                            ("cx", Some(AttrVal::Num(round2(w / 2.0)))),
                            ("cy", Some(AttrVal::Num(round2(h / 2.0)))),
                            ("rx", Some(AttrVal::Num(round2(w / 2.0)))),
                            ("ry", Some(AttrVal::Num(round2(h / 2.0)))),
                        ],
                        Vec::new(),
                    ),
                    &common,
                )]
            }
        }
        NodeType::Line => {
            let line_stroke = stroke.or_else(|| {
                node.strokes
                    .value()
                    .and_then(|list| list.iter().find(|s| s.visible))
            });
            let weight = line_stroke.map_or(0.0, |s| s.weight);
            let cap = line_stroke
                .and_then(|s| s.cap.value().copied())
                .or_else(|| node.stroke_cap.value().copied())
                .unwrap_or(StrokeCap::None);
            let (network, start, end) = line_stroke_path(node, weight, cap);
            let mut line_node = svg(
                "line",
                vec![
                    ("x1", Some(AttrVal::Num(round2(start.0)))),
                    ("y1", Some(AttrVal::Num(round2(start.1)))),
                    ("x2", Some(AttrVal::Num(round2(end.0)))),
                    ("y2", Some(AttrVal::Num(round2(end.1)))),
                    ("fill", Some(AttrVal::Str("none".into()))),
                ],
                Vec::new(),
            );
            line_node = with_attrs(line_node, stroke_attrs);
            let len = (end.0 - start.0).hypot(end.1 - start.1);
            line_node = with_attrs(line_node, &line_dash_attrs(line_stroke, len));
            let mut out = vec![line_node];
            out.extend(arrow_head_elements(
                node,
                &network,
                line_stroke,
                stroke_attrs,
            ));
            out
        }
        NodeType::Star | NodeType::Polygon => {
            if node.corner_radius.value().copied().unwrap_or(0.0) > 0.0 {
                let d = rounded_polygon_path(node);
                vec![with_attrs(
                    svg("path", vec![("d", Some(AttrVal::Str(d)))], Vec::new()),
                    &common,
                )]
            } else {
                let pts = make_polygon_points(node);
                vec![with_attrs(
                    svg(
                        "polygon",
                        vec![("points", Some(AttrVal::Str(pts)))],
                        Vec::new(),
                    ),
                    &common,
                )]
            }
        }
        NodeType::Vector => vector_shape_elements(node, &common, stroke_attrs, ctx, None),
        NodeType::ShapeWithText => {
            let mut out = vec![with_attrs(
                svg(
                    "path",
                    vec![("d", Some(AttrVal::Str(shape_with_text_outline_path(node))))],
                    Vec::new(),
                ),
                &common,
            )];
            out.extend(shape_with_text_detail_elements(node, stroke_attrs, ctx));
            out
        }
        _ => vec![box_outline_element(node, &common)],
    }
}

fn box_outline_element(node: &SceneNode, attrs: &[(String, AttrVal)]) -> SvgNode {
    let w = node.width.value().copied().unwrap_or(0.0);
    let h = node.height.value().copied().unwrap_or(0.0);
    let width = round2(w);
    let height = round2(h);
    if !has_radius(node) {
        return with_attrs(
            svg(
                "rect",
                vec![
                    ("width", Some(AttrVal::Num(width))),
                    ("height", Some(AttrVal::Num(height))),
                ],
                Vec::new(),
            ),
            attrs,
        );
    }
    if node.independent_corners.value().copied().unwrap_or(false) || has_smooth_corners(node) {
        return with_attrs(
            svg(
                "path",
                vec![("d", Some(AttrVal::Str(box_outline_path(node))))],
                Vec::new(),
            ),
            attrs,
        );
    }
    let cr = node.corner_radius.value().copied().unwrap_or(0.0);
    let radius = round2(cr.min(w / 2.0).min(h / 2.0));
    with_attrs(
        svg(
            "rect",
            vec![
                ("width", Some(AttrVal::Num(width))),
                ("height", Some(AttrVal::Num(height))),
                ("rx", Some(AttrVal::Num(radius))),
                ("ry", Some(AttrVal::Num(radius))),
            ],
            Vec::new(),
        ),
        attrs,
    )
}

fn build_flip_transform(node: &SceneNode) -> Option<String> {
    let fx = node.flip_x.value().copied().unwrap_or(false);
    let fy = node.flip_y.value().copied().unwrap_or(false);
    if !fx && !fy {
        return None;
    }
    let tx = if fx {
        round2(node.width.value().copied().unwrap_or(0.0))
    } else {
        0.0
    };
    let ty = if fy {
        round2(node.height.value().copied().unwrap_or(0.0))
    } else {
        0.0
    };
    Some(format!(
        "translate({}, {}) scale({}, {})",
        fmt_num(tx),
        fmt_num(ty),
        if fx { -1 } else { 1 },
        if fy { -1 } else { 1 }
    ))
}

fn build_rotate_transform(node: &SceneNode) -> Option<String> {
    let rotation = round2(node.rotation.value().copied().unwrap_or(0.0));
    if rotation == 0.0 {
        return None;
    }
    let pivot = node_rotation_origin(node);
    let px = round2(pivot.x);
    let py = round2(pivot.y);
    if px == 0.0 && py == 0.0 {
        return Some(format!("rotate({})", fmt_num(rotation)));
    }
    let fx = node.flip_x.value().copied().unwrap_or(false);
    let fy = node.flip_y.value().copied().unwrap_or(false);
    if fx || fy {
        return Some(format!(
            "translate({}, {}) rotate({}) translate({}, {})",
            fmt_num(px),
            fmt_num(py),
            fmt_num(rotation),
            fmt_num(-px),
            fmt_num(-py)
        ));
    }
    Some(format!(
        "rotate({}, {}, {})",
        fmt_num(rotation),
        fmt_num(px),
        fmt_num(py)
    ))
}

fn build_transform_attr(node: &SceneNode) -> Option<String> {
    let mut transforms = Vec::new();
    let x = round2(node.x.value().copied().unwrap_or(0.0));
    let y = round2(node.y.value().copied().unwrap_or(0.0));
    if x != 0.0 || y != 0.0 {
        transforms.push(format!("translate({}, {})", fmt_num(x), fmt_num(y)));
    }
    if let Some(flip) = build_flip_transform(node) {
        transforms.push(flip);
    }
    if let Some(rot) = build_rotate_transform(node) {
        transforms.push(rot);
    }
    (!transforms.is_empty()).then(|| transforms.join(" "))
}

fn build_group_attrs(
    node: &SceneNode,
    ctx: &mut SvgExportContext<'_>,
) -> (Vec<(String, AttrVal)>, Option<String>) {
    let mut attrs: Vec<(String, AttrVal)> = Vec::new();
    if let Some(t) = build_transform_attr(node) {
        attrs.push(("transform".into(), AttrVal::Str(t)));
    }
    let opacity = node.opacity.value().copied().unwrap_or(1.0);
    if opacity < 1.0 {
        attrs.push(("opacity".into(), AttrVal::Num(round2(opacity))));
    }
    if let Some(bm) = node.blend_mode.value().copied()
        && bm != BlendMode::PassThrough
        && let Some(css) = svg_blend_mode(bm.as_str())
        && css != "normal"
    {
        attrs.push((
            "style".into(),
            AttrVal::Str(format!("mix-blend-mode: {css}")),
        ));
    }
    if let Some((fid, fnode)) = create_filter_def(node, ctx) {
        ctx.defs.push(fnode);
        attrs.push(("filter".into(), AttrVal::Str(format!("url(#{fid})"))));
    }
    let mut clip_id = None;
    let clips = node.clips_content.value().copied().unwrap_or(false);
    let has_kids = node.child_ids.value().is_some_and(|c| !c.is_empty());
    if clips && has_kids {
        let cid = ctx.next_def_id("clip");
        let box_el = box_outline_element(node, &[]);
        ctx.defs.push(svg(
            "clipPath",
            vec![("id", Some(AttrVal::Str(cid.clone())))],
            vec![Some(SvgChild::Node(box_el))],
        ));
        clip_id = Some(cid);
    }
    (attrs, clip_id)
}

fn build_svg_stroke_attrs(
    stroke: &Stroke,
    node: &SceneNode,
    ctx: &mut SvgExportContext<'_>,
) -> Vec<(String, AttrVal)> {
    let cap = stroke
        .cap
        .value()
        .copied()
        .or_else(|| node.stroke_cap.value().copied())
        .unwrap_or(StrokeCap::None);
    let stroke_paint = if stroke.type_ == FillType::Solid {
        format_solid_color(
            &stroke.color,
            1.0,
            ctx.color_space,
            &ctx.document_color_space,
        )
    } else {
        resolve_fill(&stroke.as_fill(), node, ctx).unwrap_or_else(|| {
            format_solid_color(
                &stroke.color,
                1.0,
                ctx.color_space,
                &ctx.document_color_space,
            )
        })
    };
    let mut attrs = vec![
        ("stroke".into(), AttrVal::Str(stroke_paint)),
        ("stroke-width".into(), AttrVal::Num(round2(stroke.weight))),
    ];
    if stroke.opacity < 1.0 {
        attrs.push((
            "stroke-opacity".into(),
            AttrVal::Num(round2(stroke.opacity)),
        ));
    }
    if cap != StrokeCap::None {
        // `SVG_STROKE_CAP[cap] ?? 'butt'`.
        let c = svg_stroke_cap(cap.as_str()).unwrap_or("butt");
        attrs.push(("stroke-linecap".into(), AttrVal::Str(c.into())));
    }
    if let Some(join) = stroke.join.value().copied()
        && join != StrokeJoin::Miter
        && let Some(j) = svg_stroke_join(join.as_str())
    {
        attrs.push(("stroke-linejoin".into(), AttrVal::Str(j.into())));
    }
    if let Some(dash) = stroke.dash_pattern.value()
        && !dash.is_empty()
    {
        let pat = dash.iter().map(|n| fmt2(*n)).collect::<Vec<_>>().join(" ");
        attrs.push(("stroke-dasharray".into(), AttrVal::Str(pat)));
    }
    attrs
}

trait AsFill {
    fn as_fill(&self) -> Fill;
}

impl AsFill for Stroke {
    fn as_fill(&self) -> Fill {
        Fill {
            blend_mode: self.blend_mode.clone(),
            color: self.color.clone(),
            custom_effect_id: self.custom_effect_id.clone(),
            density: self.density.clone(),
            filters: self.filters.clone(),
            gradient_stops: self.gradient_stops.clone(),
            gradient_transform: self.gradient_transform.clone(),
            horizontal_alignment: self.horizontal_alignment.clone(),
            image_hash: self.image_hash.clone(),
            image_rotation: self.image_rotation.clone(),
            image_scale_mode: self.image_scale_mode.clone(),
            image_transform: self.image_transform.clone(),
            mesh_columns: self.mesh_columns.clone(),
            mesh_points: self.mesh_points.clone(),
            mesh_rows: self.mesh_rows.clone(),
            noise_size: self.noise_size.clone(),
            noise_type: self.noise_type.clone(),
            opacity: self.opacity,
            pattern_spacing: self.pattern_spacing.clone(),
            pattern_tile_type: self.pattern_tile_type.clone(),
            scale: self.scale.clone(),
            source_node_id: self.source_node_id.clone(),
            spacing: self.spacing.clone(),
            type_: self.type_,
            vertical_alignment: self.vertical_alignment.clone(),
            visible: self.visible,
            key_order: KeyOrder::default(),
        }
    }
}

fn paint_blend_style(fill: Option<&Fill>) -> Option<String> {
    let bm = fill?.blend_mode.value().copied()?;
    let css = svg_blend_mode(bm.as_str())?;
    (css != "normal").then(|| format!("mix-blend-mode: {css}"))
}

fn with_paint_blend(mut elements: Vec<SvgNode>, fill: Option<&Fill>) -> Vec<SvgNode> {
    if let Some(style) = paint_blend_style(fill) {
        for el in &mut elements {
            el.set_attr("style", AttrVal::Str(style.clone()));
        }
    }
    elements
}

fn shape_with_paint(
    node: &SceneNode,
    fill_attr: Option<&str>,
    fill_opacity: Option<f64>,
    stroke_attrs: &[(String, AttrVal)],
    fill: Option<&Fill>,
    ctx: &mut SvgExportContext<'_>,
) -> Vec<SvgNode> {
    let blends = paint_blend_style(fill).is_some();
    let has_stroke = stroke_attrs.iter().any(|(k, _)| k == "stroke");
    if !blends || !has_stroke {
        return with_paint_blend(
            node_shape_elements(node, fill_attr, fill_opacity, stroke_attrs, ctx, None),
            fill,
        );
    }
    let mut out = with_paint_blend(
        node_shape_elements(node, fill_attr, fill_opacity, &[], ctx, None),
        fill,
    );
    out.extend(node_shape_elements(
        node,
        None,
        None,
        stroke_attrs,
        ctx,
        None,
    ));
    out
}

fn has_path_level_fills(node: &SceneNode) -> bool {
    node.type_.value() == Some(&NodeType::Vector)
        && node.fill_geometry.value().is_some_and(|fg| {
            fg.iter()
                .any(|g| g.fills.value().is_some_and(|f| !f.is_empty()))
        })
}

fn stroke_elements(
    node: &SceneNode,
    stroke: &Stroke,
    stroke_attrs: &[(String, AttrVal)],
    ctx: &mut SvgExportContext<'_>,
) -> Vec<SvgNode> {
    let aligned = if has_path_level_fills(node) {
        None
    } else {
        aligned_stroke(node, Some(stroke))
    };
    if let Some(al) = aligned {
        let mut out = aligned_stroke_element(node, al, stroke_attrs, ctx, None);
        if node.type_.value() == Some(&NodeType::ShapeWithText) {
            out.extend(shape_with_text_detail_elements(node, stroke_attrs, ctx));
        }
        return out;
    }
    if node.type_.value() == Some(&NodeType::Vector) {
        return vector_stroke_elements(node, stroke_attrs);
    }
    node_shape_elements(node, None, None, stroke_attrs, ctx, Some(stroke))
}

fn build_shape_children(
    node: &SceneNode,
    visible_fills: &[Fill],
    fill_attr: Option<&str>,
    fill_opacity: Option<f64>,
    stroke_attrs: &[Vec<(String, AttrVal)>],
    visible_strokes: &[Stroke],
    ctx: &mut SvgExportContext<'_>,
) -> Vec<SvgNode> {
    if visible_strokes.is_empty() {
        return fill_and_stroke_elements(node, visible_fills, fill_attr, fill_opacity, &[], 0, ctx);
    }
    let first = &visible_strokes[0];
    let first_attrs = &stroke_attrs[0];
    let mut elements = if aligned_stroke(node, Some(first)).is_some() {
        let mut out =
            fill_and_stroke_elements(node, visible_fills, fill_attr, fill_opacity, &[], 0, ctx);
        out.extend(stroke_elements(node, first, first_attrs, ctx));
        out
    } else {
        fill_and_stroke_elements(
            node,
            visible_fills,
            fill_attr,
            fill_opacity,
            first_attrs,
            visible_strokes.len(),
            ctx,
        )
    };
    for i in 1..visible_strokes.len() {
        elements.extend(stroke_elements(
            node,
            &visible_strokes[i],
            &stroke_attrs[i],
            ctx,
        ));
    }
    elements
}

fn fill_and_stroke_elements(
    node: &SceneNode,
    visible_fills: &[Fill],
    fill_attr: Option<&str>,
    fill_opacity: Option<f64>,
    stroke_attrs: &[(String, AttrVal)],
    visible_stroke_count: usize,
    ctx: &mut SvgExportContext<'_>,
) -> Vec<SvgNode> {
    if has_path_level_fills(node) {
        let mut common = vec![(
            "fill".into(),
            AttrVal::Str(fill_attr.unwrap_or("none").to_owned()),
        )];
        if let Some(fo) = fill_opacity {
            common.push(("fill-opacity".into(), AttrVal::Num(fo)));
        }
        common.extend(stroke_attrs.iter().cloned());
        return vector_shape_elements(node, &common, stroke_attrs, ctx, Some(visible_fills));
    }

    if visible_fills.len() > 1 {
        let mut elements = Vec::new();
        for (i, fill) in visible_fills.iter().enumerate() {
            if let Some(ref_str) = resolve_fill(fill, node, ctx) {
                let sa = if i + 1 == visible_fills.len() {
                    stroke_attrs
                } else {
                    &[]
                };
                elements.extend(shape_with_paint(
                    node,
                    Some(&ref_str),
                    solid_fill_opacity(fill, ctx.color_space, false),
                    sa,
                    Some(fill),
                    ctx,
                ));
            }
        }
        return elements;
    }

    let has_fill_or_stroke = fill_attr.is_some() || visible_stroke_count > 0;
    if has_fill_or_stroke && !is_group_like(node) {
        return shape_with_paint(
            node,
            fill_attr,
            fill_opacity,
            stroke_attrs,
            visible_fills.first(),
            ctx,
        );
    }
    Vec::new()
}

fn exported_fill(
    fill: Option<&Fill>,
    node: &SceneNode,
    ctx: &mut SvgExportContext<'_>,
) -> (Option<String>, Option<f64>) {
    let Some(f) = fill else {
        return (None, None);
    };
    (
        resolve_fill(f, node, ctx),
        solid_fill_opacity(f, ctx.color_space, false),
    )
}

#[derive(Clone)]
struct ClipLayer {
    elements: Vec<SvgNode>,
    matrix: Mat3,
}

fn combine_transform(outer: Option<&str>, inner: Option<&str>) -> Option<String> {
    match (outer, inner) {
        (None | Some(""), None | Some("")) => None,
        (None | Some(""), Some(i)) => Some(i.to_owned()),
        (Some(o), None | Some("")) => Some(o.to_owned()),
        (Some(o), Some(i)) => Some(format!("{o} {i}")),
    }
}

fn matrix_attr(matrix: &Mat3) -> Option<String> {
    let m: [f64; 9] = matrix.map(|v| round(v, 6));
    let [a, c, e, b, d, f, _, _, _] = m;
    if a == 1.0 && b == 0.0 && c == 0.0 && d == 1.0 && e == 0.0 && f == 0.0 {
        return None;
    }
    Some(format!(
        "matrix({} {} {} {} {} {})",
        fmt_num(a),
        fmt_num(b),
        fmt_num(c),
        fmt_num(d),
        fmt_num(e),
        fmt_num(f)
    ))
}

fn to_clip_path_element(
    element: &SvgNode,
    transform: Option<&str>,
    clip_path_id: Option<&str>,
) -> SvgNode {
    let mut el = element.clone();
    let inner = el.get_attr("transform").map(AttrVal::as_str);
    if let Some(combined) = combine_transform(transform, inner.as_deref()) {
        el.set_attr("transform", AttrVal::Str(combined));
    }
    if el
        .get_attr("fill-rule")
        .is_some_and(|v| v.as_str() == "evenodd")
    {
        el.set_attr("clip-rule", AttrVal::Str("evenodd".into()));
    }
    if let Some(cid) = clip_path_id {
        el.set_attr("clip-path", AttrVal::Str(format!("url(#{cid})")));
    }
    el.remove_attr("style");
    el
}

fn resolve_clip_path_id(clips: &[ClipLayer], ctx: &mut SvgExportContext<'_>) -> Option<String> {
    let mut current_clip_id = None;
    for i in 0..clips.len() {
        let clip = &clips[i];
        let Some(inverse) = invert(&clip.matrix) else {
            continue;
        };
        let next_matrix = if i + 1 < clips.len() {
            clips[i + 1].matrix
        } else {
            IDENTITY
        };
        let transform = matrix_attr(&multiply(&next_matrix, &inverse));
        let id = ctx.next_def_id("clip");
        let children: Vec<Option<SvgChild>> = clip
            .elements
            .iter()
            .map(|el| {
                Some(SvgChild::Node(to_clip_path_element(
                    el,
                    transform.as_deref(),
                    current_clip_id.as_deref(),
                )))
            })
            .collect();
        ctx.defs.push(svg(
            "clipPath",
            vec![
                ("id", Some(AttrVal::Str(id.clone()))),
                ("clipPathUnits", Some(AttrVal::Str("userSpaceOnUse".into()))),
            ],
            children,
        ));
        current_clip_id = Some(id);
    }
    current_clip_id
}

fn vector_mask_fill_attr(
    visible_fills: &[Fill],
    node: &SceneNode,
    ctx: &mut SvgExportContext<'_>,
) -> (Option<String>, Option<f64>) {
    if visible_fills.is_empty() {
        return (None, None);
    }
    let Some(solid) = visible_fills.iter().find(|f| f.type_ == FillType::Solid) else {
        return (Some("#000000".into()), None);
    };
    let (c, o) = exported_fill(Some(solid), node, ctx);
    (Some(c.unwrap_or_else(|| "#000000".into())), o)
}

fn vector_mask_fill_geometry_paths(
    node: &SceneNode,
    visible_fills: &[Fill],
    has_visible_strokes: bool,
    fill_attr: Option<&str>,
) -> Vec<SvgNode> {
    let mut elements = Vec::new();
    let fill_geo = node.fill_geometry.value().map_or(&[][..], Vec::as_slice);
    for geo in fill_geo {
        let d = geometry_blob_to_svg_path(&geo.commands_blob, Some(2));
        if d.is_empty() {
            continue;
        }
        let path_fills = geo
            .fills
            .value()
            .filter(|f| !f.is_empty())
            .map(Vec::as_slice)
            .unwrap_or(visible_fills);
        if !has_visible_strokes && path_fills.iter().all(|f| !f.visible) {
            continue;
        }
        elements.push(svg(
            "path",
            vec![
                ("d", Some(AttrVal::Str(d))),
                (
                    "fill-rule",
                    (geo.winding_rule == WindingRule::Evenodd)
                        .then(|| AttrVal::Str("evenodd".into())),
                ),
                (
                    "fill",
                    Some(AttrVal::Str(fill_attr.unwrap_or("none").to_owned())),
                ),
            ],
            Vec::new(),
        ));
    }
    elements
}

fn vector_mask_network_paths(
    node: &SceneNode,
    network: &VectorNetwork,
    fill_attr: Option<&str>,
    stroke_attrs: &[(String, AttrVal)],
    has_visible_strokes: bool,
) -> Vec<SvgNode> {
    let mut elements = Vec::new();
    let regions_d = sg_vector_network::region_svg_paths(vector_network_to_json(network), json!(2))
        .unwrap_or_default();
    for (index, d) in regions_d.into_iter().enumerate() {
        if d.is_empty() {
            continue;
        }
        let evenodd = network
            .regions
            .get(index)
            .is_some_and(|r| r.winding_rule == WindingRule::Evenodd);
        elements.push(svg(
            "path",
            vec![
                ("d", Some(AttrVal::Str(d))),
                ("fill-rule", evenodd.then(|| AttrVal::Str("evenodd".into()))),
                (
                    "fill",
                    Some(AttrVal::Str(fill_attr.unwrap_or("none").to_owned())),
                ),
            ],
            Vec::new(),
        ));
    }
    if has_visible_strokes && !loose_segments(network).is_empty() {
        let mut common = vec![("fill".to_owned(), AttrVal::Str("none".into()))];
        common.extend(stroke_attrs.iter().cloned());
        elements.extend(open_path_elements(node, network, &common, true));
    }
    elements
}

fn vector_mask_for_vector_node(
    node: &SceneNode,
    visible_fills: &[Fill],
    visible_strokes: &[Stroke],
    fill_attr: Option<&str>,
    allow_fallback: bool,
) -> Vec<SvgNode> {
    let has_visible_strokes = !visible_strokes.is_empty();
    let stroke_attrs: Vec<(String, AttrVal)> = if has_visible_strokes {
        vec![
            ("stroke".into(), AttrVal::Str("#000000".into())),
            (
                "stroke-width".into(),
                AttrVal::Num(round2(visible_strokes[0].weight)),
            ),
        ]
    } else {
        Vec::new()
    };
    let stroke_geo_empty = node.stroke_geometry.value().is_none_or(Vec::is_empty);
    let draw_fill_geo = !visible_fills.is_empty() || stroke_geo_empty;
    let fill_geo_empty = node.fill_geometry.value().is_none_or(Vec::is_empty);
    let mut elements = Vec::new();
    if draw_fill_geo && !fill_geo_empty {
        elements =
            vector_mask_fill_geometry_paths(node, visible_fills, has_visible_strokes, fill_attr);
    } else if draw_fill_geo && let Some(Some(net)) = node.vector_network.value() {
        elements =
            vector_mask_network_paths(node, net, fill_attr, &stroke_attrs, has_visible_strokes);
    }
    elements.extend(vector_stroke_tail(node, &stroke_attrs));
    if allow_fallback
        && elements.is_empty()
        && fill_geo_empty
        && !matches!(node.vector_network.value(), Some(Some(_)))
    {
        return with_vector_fallback(
            elements,
            node,
            &[(
                "fill".into(),
                AttrVal::Str(fill_attr.unwrap_or("none").to_owned()),
            )],
        );
    }
    elements
}

/// A mask's stored stroke band as filled paths, the geometry the canvas paints when a layer saves
/// it.
fn stored_stroke_geometry_paths(node: &SceneNode) -> Vec<SvgNode> {
    let mut elements = Vec::new();
    for geo in node.stroke_geometry.value().map_or(&[][..], Vec::as_slice) {
        let d = geometry_blob_to_svg_path(&geo.commands_blob, Some(2));
        if d.is_empty() {
            continue;
        }
        elements.push(svg(
            "path",
            vec![
                ("d", Some(AttrVal::Str(d))),
                (
                    "fill-rule",
                    (geo.winding_rule == WindingRule::Evenodd)
                        .then(|| AttrVal::Str("evenodd".into())),
                ),
                ("fill", Some(AttrVal::Str("#000000".into()))),
            ],
            Vec::new(),
        ));
    }
    elements
}

/// A mask's stroke band as a filled path, because a clip path ignores the stroke it would paint.
fn stroke_outline_shapes(
    node: &SceneNode,
    visible_strokes: &[Stroke],
    ctx: &SvgExportContext<'_>,
) -> Vec<SvgNode> {
    let Some(resolver) = ctx.stroke_outline else {
        return Vec::new();
    };
    if visible_strokes.is_empty() || is_group_like(node) {
        return Vec::new();
    }
    // A saved band is the geometry the canvas paints; the outline only stands in for a live shape.
    let stored = stored_stroke_geometry_paths(node);
    if !stored.is_empty() {
        return stored;
    }
    match resolver(ctx.graph, node) {
        Some(outline) => vec![svg(
            "path",
            vec![
                ("d", Some(AttrVal::Str(outline.d))),
                (
                    "fill-rule",
                    outline.even_odd.then(|| AttrVal::Str("evenodd".into())),
                ),
                ("fill", Some(AttrVal::Str("#000000".into()))),
            ],
            Vec::new(),
        )],
        None => Vec::new(),
    }
}

/// A boolean's live result path in the paints its fills and strokes give it.
#[expect(
    clippy::too_many_arguments,
    reason = "the original passes the same seven paint arguments"
)]
fn boolean_path_elements(
    node: &SceneNode,
    d: &str,
    visible_fills: &[Fill],
    fill_attr: Option<&str>,
    fill_opacity: Option<f64>,
    stroke_attrs: &[Vec<(String, AttrVal)>],
    visible_strokes: &[Stroke],
    ctx: &mut SvgExportContext<'_>,
) -> Vec<SvgNode> {
    // A centred first stroke joins the fill element, as a shape's does; every later stroke, and
    // every inside or outside stroke, is drawn over the result outline on its own. An unset
    // alignment strokes the centred way, as `alignedStroke` treats it.
    let centered = |stroke: &Stroke| {
        stroke.align != SceneNodeStrokeAlign::Inside
            && stroke.align != SceneNodeStrokeAlign::Outside
    };
    let first_joins = visible_strokes.first().is_some_and(centered);
    let joined: &[(String, AttrVal)] = if first_joins { &stroke_attrs[0] } else { &[] };
    let mut elements: Vec<SvgNode> = if visible_fills.len() <= 1 {
        let mut p = svg(
            "path",
            vec![
                ("d", Some(AttrVal::Str(d.to_owned()))),
                ("fill-rule", Some(AttrVal::Str("evenodd".into()))),
                (
                    "fill",
                    Some(AttrVal::Str(fill_attr.unwrap_or("none").to_owned())),
                ),
                ("fill-opacity", fill_opacity.map(AttrVal::Num)),
            ],
            Vec::new(),
        );
        for (k, v) in joined {
            p.set_attr(k, v.clone());
        }
        vec![p]
    } else {
        visible_fills
            .iter()
            .enumerate()
            .map(|(index, fill)| {
                let mut p = svg(
                    "path",
                    vec![
                        ("d", Some(AttrVal::Str(d.to_owned()))),
                        ("fill-rule", Some(AttrVal::Str("evenodd".into()))),
                        (
                            "fill",
                            Some(AttrVal::Str(
                                resolve_fill(fill, node, ctx).unwrap_or_else(|| "none".into()),
                            )),
                        ),
                        (
                            "fill-opacity",
                            solid_fill_opacity(fill, ctx.color_space, false).map(AttrVal::Num),
                        ),
                    ],
                    Vec::new(),
                );
                if index + 1 == visible_fills.len() {
                    for (k, v) in joined {
                        p.set_attr(k, v.clone());
                    }
                }
                p
            })
            .collect()
    };
    let mut index = if first_joins { 1 } else { 0 };
    while index < visible_strokes.len() {
        let stroke = &visible_strokes[index];
        let attrs = &stroke_attrs[index];
        if centered(stroke) {
            let mut p = svg(
                "path",
                vec![
                    ("d", Some(AttrVal::Str(d.to_owned()))),
                    ("fill", Some(AttrVal::Str("none".into()))),
                ],
                Vec::new(),
            );
            for (k, v) in attrs {
                p.set_attr(k, v.clone());
            }
            elements.push(p);
        } else {
            elements.extend(aligned_stroke_element(node, stroke, attrs, ctx, Some(d)));
        }
        index += 1;
    }
    elements
}

/// A boolean made in Pairdraw draws its computed result path instead of its operands.
#[expect(
    clippy::too_many_arguments,
    reason = "the original passes the same eight paint arguments"
)]
fn render_boolean_node(
    node: &SceneNode,
    ctx: &mut SvgExportContext<'_>,
    group_attrs: &[(String, AttrVal)],
    visible_fills: &[Fill],
    fill_attr: Option<&str>,
    fill_opacity: Option<f64>,
    stroke_attrs: &[Vec<(String, AttrVal)>],
    visible_strokes: &[Stroke],
) -> Option<SvgNode> {
    if node.type_.value().copied() != Some(NodeType::BooleanOperation)
        || node.fill_geometry.value().is_some_and(|g| !g.is_empty())
    {
        return None;
    }
    let resolver = ctx.boolean_path?;
    let d = resolver(ctx.graph, node)?;
    let elements = boolean_path_elements(
        node,
        &d,
        visible_fills,
        fill_attr,
        fill_opacity,
        stroke_attrs,
        visible_strokes,
        ctx,
    );
    let attrs: Vec<(&str, Option<AttrVal>)> = group_attrs
        .iter()
        .map(|(k, v)| (k.as_str(), Some(v.clone())))
        .collect();
    let children: Vec<Option<SvgChild>> = elements
        .into_iter()
        .map(|n| Some(SvgChild::Node(n)))
        .collect();
    Some(svg("g", attrs, children))
}

fn vector_mask_own_shapes(node: &SceneNode, ctx: &mut SvgExportContext<'_>) -> Vec<SvgNode> {
    let visible_fills: Vec<Fill> = node
        .fills
        .value()
        .map(|l| l.iter().filter(|f| f.visible).cloned().collect())
        .unwrap_or_default();
    let visible_strokes: Vec<Stroke> = node
        .strokes
        .value()
        .map(|l| {
            l.iter()
                .filter(|s| s.visible && s.weight > 0.0 && s.opacity > 0.0)
                .cloned()
                .collect()
        })
        .unwrap_or_default();
    if visible_fills.is_empty() && visible_strokes.is_empty() {
        return Vec::new();
    }
    let (fill_attr, fill_opacity) = vector_mask_fill_attr(&visible_fills, node, ctx);
    let kind = node.type_.value().copied().unwrap_or(NodeType::Rectangle);
    // The resolver paints the stroke band as a filled path, so the clip keeps only fill geometry:
    // a shape with no fill would otherwise add all of its area through its stroke-less outline.
    let stroke_outlined =
        !visible_strokes.is_empty() && !is_group_like(node) && ctx.stroke_outline.is_some();
    let mut shapes: Vec<SvgNode>;
    if visible_fills.is_empty() && stroke_outlined {
        shapes = Vec::new();
    } else if kind == NodeType::Text {
        shapes = vec![render_text_node(node, fill_attr, ctx, fill_opacity)];
    } else if kind == NodeType::BooleanOperation
        && node.fill_geometry.value().is_none_or(Vec::is_empty)
        && ctx.boolean_path.is_some()
    {
        let resolver = ctx.boolean_path;
        let d = resolver.and_then(|resolve| resolve(ctx.graph, node));
        shapes = match d {
            Some(d) => vec![svg(
                "path",
                vec![
                    ("d", Some(AttrVal::Str(d))),
                    ("fill-rule", Some(AttrVal::Str("evenodd".into()))),
                    (
                        "fill",
                        Some(AttrVal::Str(fill_attr.unwrap_or_else(|| "none".into()))),
                    ),
                ],
                Vec::new(),
            )],
            None => Vec::new(),
        };
    } else if is_group_like(node) {
        shapes = Vec::new();
    } else if kind == NodeType::Vector {
        shapes = vector_mask_for_vector_node(
            node,
            &visible_fills,
            if stroke_outlined {
                &[]
            } else {
                &visible_strokes
            },
            fill_attr.as_deref(),
            !stroke_outlined,
        );
    } else {
        let stroke_attrs: Vec<(String, AttrVal)> =
            if !visible_strokes.is_empty() && !stroke_outlined {
                vec![
                    ("stroke".into(), AttrVal::Str("#000000".into())),
                    (
                        "stroke-width".into(),
                        AttrVal::Num(round2(visible_strokes[0].weight)),
                    ),
                ]
            } else {
                Vec::new()
            };
        shapes = node_shape_elements(
            node,
            fill_attr.as_deref(),
            None,
            &stroke_attrs,
            ctx,
            if stroke_outlined {
                None
            } else {
                visible_strokes.first()
            },
        );
    }
    shapes.extend(stroke_outline_shapes(node, &visible_strokes, ctx));
    shapes
}

fn vector_mask_children(
    node: &SceneNode,
    ctx: &mut SvgExportContext<'_>,
    parent_transform: Option<&str>,
    clips: &[ClipLayer],
) -> Vec<SvgNode> {
    let mut elements = Vec::new();
    let mut active_masks: Vec<ClipLayer> = Vec::new();
    let mut after_mask = false;
    let mut after_vector_mask = false;
    let child_ids = node.child_ids.value().map_or(&[][..], Vec::as_slice);
    for cid in child_ids {
        let Some(child) = ctx.graph.node(cid) else {
            continue;
        };
        let visible = child.visible.value().copied().unwrap_or(true);
        let is_mask = child.is_mask.value().copied().unwrap_or(false);
        if visible && is_mask {
            if child.mask_type.value().copied() == Some(MaskType::Vector) {
                let mask_els = vector_mask_elements(child, ctx, None, &[]);
                if after_vector_mask && let Some(last) = active_masks.last_mut() {
                    last.elements.extend(mask_els);
                } else {
                    let mask_clip = ClipLayer {
                        elements: mask_els,
                        matrix: IDENTITY,
                    };
                    if after_mask {
                        active_masks.push(mask_clip);
                    } else {
                        active_masks = vec![mask_clip];
                    }
                }
                after_vector_mask = true;
            } else {
                after_vector_mask = false;
            }
            after_mask = true;
            continue;
        }
        after_mask = false;
        after_vector_mask = false;
        let mut combined_clips = clips.to_vec();
        combined_clips.extend(active_masks.iter().cloned());
        let next_clips = if combined_clips.is_empty() {
            Vec::new()
        } else {
            let child_matrix = node_local_matrix(child);
            combined_clips
                .into_iter()
                .map(|c| ClipLayer {
                    elements: c.elements,
                    matrix: multiply(&c.matrix, &child_matrix),
                })
                .collect()
        };
        elements.extend(vector_mask_elements(
            child,
            ctx,
            parent_transform,
            &next_clips,
        ));
    }
    elements
}

fn vector_mask_elements(
    node: &SceneNode,
    ctx: &mut SvgExportContext<'_>,
    parent_transform: Option<&str>,
    clips: &[ClipLayer],
) -> Vec<SvgNode> {
    let visible = node.visible.value().copied().unwrap_or(true);
    let kind = node.type_.value().copied().unwrap_or(NodeType::Rectangle);
    let opacity = node.opacity.value().copied().unwrap_or(1.0);
    if !visible || kind == NodeType::Slice || opacity <= 0.0 {
        return Vec::new();
    }
    let transform = combine_transform(parent_transform, build_transform_attr(node).as_deref());
    let own_clip_id = resolve_clip_path_id(clips, ctx);
    let mut own: Vec<SvgNode> = vector_mask_own_shapes(node, ctx)
        .iter()
        .map(|el| to_clip_path_element(el, transform.as_deref(), own_clip_id.as_deref()))
        .collect();
    let owns_its_geom = kind == NodeType::BooleanOperation
        && node.fill_geometry.value().is_none_or(Vec::is_empty)
        && (ctx.boolean_path.is_some()
            || node
                .fills
                .value()
                .is_none_or(|f| f.iter().all(|fill| !fill.visible)));
    if owns_its_geom {
        return own;
    }
    let mut child_clips = clips.to_vec();
    if node.clips_content.value().copied().unwrap_or(false)
        && node.child_ids.value().is_some_and(|c| !c.is_empty())
    {
        child_clips.push(ClipLayer {
            elements: vec![box_outline_element(node, &[])],
            matrix: IDENTITY,
        });
    }
    own.extend(vector_mask_children(
        node,
        ctx,
        transform.as_deref(),
        &child_clips,
    ));
    own
}

struct MaskWire {
    attribute: &'static str,
    id: String,
}

fn mask_wire(mask: &SceneNode, ctx: &mut SvgExportContext<'_>) -> MaskWire {
    if mask.mask_type.value().copied() == Some(MaskType::Vector) {
        let id = ctx.next_def_id("clip");
        let children: Vec<Option<SvgChild>> = vector_mask_elements(mask, ctx, None, &[])
            .into_iter()
            .map(|n| Some(SvgChild::Node(n)))
            .collect();
        ctx.defs.push(svg(
            "clipPath",
            vec![
                ("id", Some(AttrVal::Str(id.clone()))),
                ("clipPathUnits", Some(AttrVal::Str("userSpaceOnUse".into()))),
            ],
            children,
        ));
        return MaskWire {
            attribute: "clip-path",
            id,
        };
    }
    let content = render_node(mask, ctx);
    let id = ctx.next_def_id("mask");
    let mask_type = if mask.mask_type.value().copied() == Some(MaskType::Alpha) {
        Some(AttrVal::Str("alpha".into()))
    } else {
        None
    };
    ctx.defs.push(svg(
        "mask",
        vec![
            ("id", Some(AttrVal::Str(id.clone()))),
            (
                "maskContentUnits",
                Some(AttrVal::Str("userSpaceOnUse".into())),
            ),
            ("mask-type", mask_type),
        ],
        vec![content.map(SvgChild::Node)],
    ));
    MaskWire {
        attribute: "mask",
        id,
    }
}

fn mask_run_wires(masks: &[&SceneNode], ctx: &mut SvgExportContext<'_>) -> Vec<MaskWire> {
    if !masks
        .iter()
        .all(|m| m.mask_type.value().copied() == Some(MaskType::Vector))
    {
        return masks.iter().map(|m| mask_wire(m, ctx)).collect();
    }
    let id = ctx.next_def_id("clip");
    let shapes: Vec<Option<SvgChild>> = masks
        .iter()
        .flat_map(|m| vector_mask_elements(m, ctx, None, &[]))
        .map(|n| Some(SvgChild::Node(n)))
        .collect();
    ctx.defs.push(svg(
        "clipPath",
        vec![
            ("id", Some(AttrVal::Str(id.clone()))),
            ("clipPathUnits", Some(AttrVal::Str("userSpaceOnUse".into()))),
        ],
        shapes,
    ));
    vec![MaskWire {
        attribute: "clip-path",
        id,
    }]
}

fn masked_child_nodes(child_ids: &[JsString], ctx: &mut SvgExportContext<'_>) -> Vec<SvgNode> {
    let mut content = Vec::new();
    let mut masks: Vec<MaskWire> = Vec::new();
    let children: Vec<&SceneNode> = child_ids
        .iter()
        .filter_map(|id| ctx.graph.node(id))
        .collect();
    let mut index = 0;
    while index < children.len() {
        let child = children[index];
        let visible = child.visible.value().copied().unwrap_or(true);
        let is_mask = child.is_mask.value().copied().unwrap_or(false);
        if visible && is_mask {
            let mut run = vec![child];
            while index + 1 < children.len() {
                let next = children[index + 1];
                if !next.visible.value().copied().unwrap_or(true)
                    || !next.is_mask.value().copied().unwrap_or(false)
                {
                    break;
                }
                run.push(next);
                index += 1;
            }
            masks = mask_run_wires(&run, ctx);
            index += 1;
            continue;
        }
        if let Some(rendered) = render_node(child, ctx) {
            let mut wrapped = rendered;
            for wire in &masks {
                wrapped = svg(
                    "g",
                    vec![(
                        wire.attribute,
                        Some(AttrVal::Str(format!("url(#{})", wire.id))),
                    )],
                    vec![Some(SvgChild::Node(wrapped))],
                );
            }
            content.push(wrapped);
        }
        index += 1;
    }
    content
}

fn render_node(node: &SceneNode, ctx: &mut SvgExportContext<'_>) -> Option<SvgNode> {
    let visible = node.visible.value().copied().unwrap_or(true);
    let kind = node.type_.value().copied().unwrap_or(NodeType::Rectangle);
    if !visible || kind == NodeType::Slice {
        return None;
    }

    let (group_attrs, clip_id) = build_group_attrs(node, ctx);
    let group_attrs_opt: Vec<(&str, Option<AttrVal>)> = group_attrs
        .iter()
        .map(|(k, v)| (k.as_str(), Some(v.clone())))
        .collect();

    if kind == NodeType::Text {
        let visible_fill = node
            .fills
            .value()
            .and_then(|list| list.iter().find(|f| f.visible));
        let (fill_color, fill_opacity) = exported_fill(visible_fill, node, ctx);
        return Some(svg(
            "g",
            group_attrs_opt,
            vec![Some(SvgChild::Node(render_text_node(
                node,
                fill_color,
                ctx,
                fill_opacity,
            )))],
        ));
    }

    let visible_fills: Vec<Fill> = node
        .fills
        .value()
        .map(|l| l.iter().filter(|f| f.visible).cloned().collect())
        .unwrap_or_default();
    let visible_strokes: Vec<Stroke> = node
        .strokes
        .value()
        .map(|l| l.iter().filter(|s| s.visible).cloned().collect())
        .unwrap_or_default();
    let own_fill = if !visible_fills.is_empty() && !has_path_level_fills(node) {
        Some(&visible_fills[0])
    } else {
        None
    };
    let tint = ctx.tint.map_or_else(Vec::new, |tint| tint(node));
    let (fill_color, fill_opacity) = exported_fill(own_fill, node, ctx);
    let tinted_fill = fill_color.is_some() && tint.contains(&TintPaint::Fill);
    let fill_color = if tinted_fill {
        Some(CURRENT_COLOR.to_owned())
    } else {
        fill_color
    };
    // `currentColor` has no alpha. Display P3 normally bakes solid opacity into the color, which
    // a tint throws away, so a tinted solid keeps `fill-opacity` in every color space.
    let fill_opacity = match own_fill {
        Some(fill) => solid_fill_opacity(fill, ctx.color_space, tinted_fill),
        None => fill_opacity,
    };
    let stroke_attrs: Vec<Vec<(String, AttrVal)>> = visible_strokes
        .iter()
        .map(|s| {
            let mut attrs = build_svg_stroke_attrs(s, node, ctx);
            if tint.contains(&TintPaint::Stroke) {
                match attrs.iter_mut().find(|(key, _)| key == "stroke") {
                    Some((_, value)) => *value = AttrVal::Str(CURRENT_COLOR.to_owned()),
                    None => {
                        attrs.push(("stroke".to_owned(), AttrVal::Str(CURRENT_COLOR.to_owned())))
                    }
                }
            }
            attrs
        })
        .collect();

    if let Some(drawn) = render_boolean_node(
        node,
        ctx,
        &group_attrs,
        &visible_fills,
        fill_color.as_deref(),
        fill_opacity,
        &stroke_attrs,
        &visible_strokes,
    ) {
        return Some(drawn);
    }

    let mut children = build_shape_children(
        node,
        &visible_fills,
        fill_color.as_deref(),
        fill_opacity,
        &stroke_attrs,
        &visible_strokes,
        ctx,
    );

    let child_ids = node.child_ids.value().map_or(&[][..], Vec::as_slice);
    let child_content = masked_child_nodes(child_ids, ctx);
    if let Some(cid) = clip_id
        && !child_content.is_empty()
    {
        let cc: Vec<Option<SvgChild>> = child_content
            .into_iter()
            .map(|n| Some(SvgChild::Node(n)))
            .collect();
        children.push(svg(
            "g",
            vec![("clip-path", Some(AttrVal::Str(format!("url(#{cid})"))))],
            cc,
        ));
    } else {
        children.extend(child_content);
    }

    if children.is_empty() && group_attrs.is_empty() {
        return None;
    }
    if children.len() == 1 && group_attrs.is_empty() {
        return children.into_iter().next();
    }
    let ch: Vec<Option<SvgChild>> = children
        .into_iter()
        .map(|n| Some(SvgChild::Node(n)))
        .collect();
    Some(svg("g", group_attrs_opt, ch))
}

fn is_group_like(node: &SceneNode) -> bool {
    node.type_.value() == Some(&NodeType::Group)
}

/// `getWorldMatrix(node, graph)` over the graph's public readers (coordinate.ts:7).
fn world_matrix(graph: &Graph, node: &SceneNode) -> Mat3 {
    let mut chain: Vec<&SceneNode> = Vec::new();
    let mut current = Some(node);
    while let Some(n) = current {
        if chain.iter().any(|seen| seen.id == n.id) {
            break;
        }
        chain.push(n);
        current = n
            .parent_id
            .value()
            .and_then(|parent| parent.as_ref())
            .and_then(|parent| graph.node(parent));
    }
    chain
        .iter()
        .rev()
        .fold(IDENTITY, |m, n| multiply(&m, &node_local_matrix(n)))
}

fn compute_content_bounds(
    graph: &Graph,
    node_ids: &[JsString],
) -> Result<Option<VisualBounds>, String> {
    // A network segment naming no vertex throws here, as the original's bounds walk does; the
    // error is the JS TypeError and must reach the caller instead of reading as "no bounds".
    compute_descendant_visual_bounds(node_ids, &|id| graph.node(id), &mut |id| {
        graph.node(id).map_or((0.0, 0.0), |n| {
            let m = world_matrix(graph, n);
            scene_graph::matrix::map_point(&m, 0.0, 0.0)
        })
    })
}

pub fn slice_region(graph: &Graph, node_ids: &[JsString]) -> Result<Option<VisualBounds>, String> {
    if node_ids.len() != 1 {
        return Ok(None);
    }
    let Some(node) = graph.node(&node_ids[0]) else {
        return Ok(None);
    };
    if node.type_.value() != Some(&NodeType::Slice) {
        return Ok(None);
    }
    compute_content_bounds(graph, std::slice::from_ref(&node_ids[0]))
}

fn place_node_in_viewport(node: &SceneNode, graph: &Graph, min_x: f64, min_y: f64) -> SceneNode {
    let world = world_matrix(graph, node);
    let target = multiply(&translated(-min_x, -min_y), &world);
    let Some(placed) = local_transform_from_world(node, &target, &IDENTITY) else {
        return node.clone();
    };
    // `round(placed.x) || 0`: a NaN or a zero reads as 0.
    let js_or_zero = |n: f64| if n == 0.0 || n.is_nan() { 0.0 } else { n };
    let x = js_or_zero(round2(placed.x));
    let y = js_or_zero(round2(placed.y));
    let rotation = js_or_zero(round2(placed.rotation));
    let nx = node.x.value().copied().unwrap_or(0.0);
    let ny = node.y.value().copied().unwrap_or(0.0);
    let nrot = node.rotation.value().copied().unwrap_or(0.0);
    let nfx = node.flip_x.value().copied().unwrap_or(false);
    let nfy = node.flip_y.value().copied().unwrap_or(false);
    if x == nx && y == ny && rotation == nrot && placed.flip_x == nfx && placed.flip_y == nfy {
        return node.clone();
    }
    let mut copy = node.clone();
    copy.x = Field::Value(x);
    copy.y = Field::Value(y);
    copy.rotation = Field::Value(rotation);
    copy.flip_x = Field::Value(placed.flip_x);
    copy.flip_y = Field::Value(placed.flip_y);
    copy
}

/// `renderNodeSVGElement` (`svg/export.ts`): one layer as the inline `<svg>` sized to its box,
/// with its defs beside its own drawing. The layer is drawn at the origin, unrotated and opaque,
/// because the placement wrapper in the HTML export carries its position, turn and opacity.
pub struct SvgElementOptions {
    pub id_prefix: String,
    pub color_space: RenderColorSpace,
    pub document_color_space: Option<String>,
    /// `tint`: the paints an icon's colour sets, read per layer in the drawing.
    pub tint: Option<fn(&SceneNode) -> Vec<TintPaint>>,
}

pub fn render_node_svg_element(
    graph: &Graph,
    node: &SceneNode,
    options: &SvgElementOptions,
) -> Result<Option<SvgNode>, String> {
    clear_network_error();
    let result = render_node_svg_element_inner(graph, node, options);
    match take_network_error() {
        Some(error) => Err(error),
        None => Ok(result),
    }
}

fn render_node_svg_element_inner(
    graph: &Graph,
    node: &SceneNode,
    options: &SvgElementOptions,
) -> Option<SvgNode> {
    let mut placed = node.clone();
    placed.x = Field::Value(0.0);
    placed.y = Field::Value(0.0);
    placed.rotation = Field::Value(0.0);
    placed.opacity = Field::Value(1.0);
    let doc_space = options
        .document_color_space
        .clone()
        .unwrap_or_else(|| String::from_utf16_lossy(&graph.document_color_space.0));
    let mut ctx = SvgExportContext {
        defs: Vec::new(),
        def_id_counter: 0,
        graph,
        color_space: options.color_space,
        document_color_space: doc_space,
        id_prefix: Some(options.id_prefix.clone()),
        tint: options.tint,
        text_layout: None,
        font_alias: None,
        drawn_variations: None,
        boolean_path: None,
        stroke_outline: None,
    };
    let drawn = render_node(&placed, &mut ctx)?;
    // `Math.max(1, round(width))`: a straight line has no height or width, but its stroke still
    // needs a viewport to draw in.
    let boxed = |value: f64| {
        let rounded = round2(value);
        if rounded < 1.0 { 1.0 } else { rounded }
    };
    let width = boxed(node.width.value().copied().unwrap_or(f64::NAN));
    let height = boxed(node.height.value().copied().unwrap_or(f64::NAN));
    let mut children = Vec::new();
    if !ctx.defs.is_empty() {
        let defs: Vec<Option<SvgChild>> = ctx
            .defs
            .into_iter()
            .map(|def| Some(SvgChild::Node(def)))
            .collect();
        children.push(Some(SvgChild::Node(svg("defs", Vec::new(), defs))));
    }
    children.push(Some(SvgChild::Node(drawn)));
    Some(svg(
        "svg",
        vec![
            ("width", Some(AttrVal::Num(width))),
            ("height", Some(AttrVal::Num(height))),
            (
                "viewBox",
                Some(AttrVal::Str(format!(
                    "0 0 {} {}",
                    fmt_num(width),
                    fmt_num(height)
                ))),
            ),
        ],
        children,
    ))
}

pub fn render_region_svg(
    graph: &Graph,
    page_id: &JsString,
    bounds: &VisualBounds,
    options: &SvgExportOptions<'_>,
) -> Result<Option<String>, String> {
    clear_network_error();
    let result = render_region_svg_inner(graph, page_id, bounds, options);
    match take_network_error() {
        Some(error) => Err(error),
        None => Ok(result),
    }
}

fn render_region_svg_inner(
    graph: &Graph,
    page_id: &JsString,
    bounds: &VisualBounds,
    options: &SvgExportOptions<'_>,
) -> Option<String> {
    let page = graph.node(page_id)?;
    let width = round2(bounds.max_x - bounds.min_x);
    let height = round2(bounds.max_y - bounds.min_y);
    if width <= 0.0 || height <= 0.0 {
        return None;
    }
    let doc_space = options
        .document_color_space
        .clone()
        .unwrap_or_else(|| String::from_utf16_lossy(&graph.document_color_space.0));
    let mut ctx = SvgExportContext {
        defs: Vec::new(),
        def_id_counter: 0,
        graph,
        color_space: options.color_space,
        document_color_space: doc_space,
        id_prefix: None,
        tint: None,
        text_layout: options.text_layout,
        font_alias: options.font_alias,
        drawn_variations: options.drawn_variations,
        boolean_path: options.boolean_path,
        stroke_outline: options.stroke_outline,
    };
    let mut content_nodes = Vec::new();
    let child_ids = page.child_ids.value().map_or(&[][..], Vec::as_slice);
    for id in child_ids {
        let Some(node) = graph.node(id) else {
            continue;
        };
        if !node.visible.value().copied().unwrap_or(true)
            || node.type_.value() == Some(&NodeType::Slice)
        {
            continue;
        }
        let placed = place_node_in_viewport(node, graph, bounds.min_x, bounds.min_y);
        if let Some(rendered) = render_node(&placed, &mut ctx) {
            content_nodes.push(rendered);
        }
    }
    if content_nodes.is_empty() {
        return None;
    }
    let clip_id = ctx.next_def_id("slice");
    ctx.defs.push(svg(
        "clipPath",
        vec![
            ("id", Some(AttrVal::Str(clip_id.clone()))),
            ("clipPathUnits", Some(AttrVal::Str("userSpaceOnUse".into()))),
        ],
        vec![Some(SvgChild::Node(svg(
            "rect",
            vec![
                ("x", Some(AttrVal::Num(0.0))),
                ("y", Some(AttrVal::Num(0.0))),
                ("width", Some(AttrVal::Num(width))),
                ("height", Some(AttrVal::Num(height))),
            ],
            Vec::new(),
        )))],
    ));
    let defs_children: Vec<Option<SvgChild>> = ctx
        .defs
        .into_iter()
        .map(|n| Some(SvgChild::Node(n)))
        .collect();
    let content_children: Vec<Option<SvgChild>> = content_nodes
        .into_iter()
        .map(|n| Some(SvgChild::Node(n)))
        .collect();
    let root = svg(
        "svg",
        vec![
            (
                "xmlns",
                Some(AttrVal::Str("http://www.w3.org/2000/svg".into())),
            ),
            (
                "xmlns:xlink",
                Some(AttrVal::Str("http://www.w3.org/1999/xlink".into())),
            ),
            ("width", Some(AttrVal::Num(width))),
            ("height", Some(AttrVal::Num(height))),
            (
                "viewBox",
                Some(AttrVal::Str(format!(
                    "0 0 {} {}",
                    fmt_num(width),
                    fmt_num(height)
                ))),
            ),
        ],
        vec![
            Some(SvgChild::Node(svg("defs", Vec::new(), defs_children))),
            Some(SvgChild::Node(svg(
                "g",
                vec![("clip-path", Some(AttrVal::Str(format!("url(#{clip_id})"))))],
                content_children,
            ))),
        ],
    );
    let svg_str = render_svg_node(&root, 0);
    if options.xml_declaration {
        Some(format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n{svg_str}"
        ))
    } else {
        Some(svg_str)
    }
}

pub fn render_nodes_to_svg(
    graph: &Graph,
    page_id: &JsString,
    node_ids: &[JsString],
    options: &SvgExportOptions<'_>,
) -> Result<Option<String>, String> {
    clear_network_error();
    let result = render_nodes_to_svg_inner(graph, page_id, node_ids, options);
    match take_network_error() {
        Some(error) => Err(error),
        None => result,
    }
}

fn render_nodes_to_svg_inner(
    graph: &Graph,
    page_id: &JsString,
    node_ids: &[JsString],
    options: &SvgExportOptions<'_>,
) -> Result<Option<String>, String> {
    if let Some(bx) = slice_region(graph, node_ids)? {
        return render_region_svg(graph, page_id, &bx, options);
    }
    let Some(bounds) = compute_content_bounds(graph, node_ids)? else {
        return Ok(None);
    };
    let width = round2(bounds.max_x - bounds.min_x);
    let height = round2(bounds.max_y - bounds.min_y);
    let doc_space = options
        .document_color_space
        .clone()
        .unwrap_or_else(|| String::from_utf16_lossy(&graph.document_color_space.0));
    let mut ctx = SvgExportContext {
        defs: Vec::new(),
        def_id_counter: 0,
        graph,
        color_space: options.color_space,
        document_color_space: doc_space,
        id_prefix: None,
        tint: None,
        text_layout: options.text_layout,
        font_alias: options.font_alias,
        drawn_variations: options.drawn_variations,
        boolean_path: options.boolean_path,
        stroke_outline: options.stroke_outline,
    };
    let mut content_nodes = Vec::new();
    for id in node_ids {
        let Some(node) = graph.node(id) else {
            continue;
        };
        if !node.visible.value().copied().unwrap_or(true) {
            continue;
        }
        let placed = place_node_in_viewport(node, graph, bounds.min_x, bounds.min_y);
        if let Some(rendered) = render_node(&placed, &mut ctx) {
            content_nodes.push(rendered);
        }
    }
    if content_nodes.is_empty() {
        return Ok(None);
    }
    let mut root_children: Vec<Option<SvgChild>> = Vec::new();
    if !ctx.defs.is_empty() {
        let defs_children: Vec<Option<SvgChild>> = ctx
            .defs
            .into_iter()
            .map(|n| Some(SvgChild::Node(n)))
            .collect();
        root_children.push(Some(SvgChild::Node(svg("defs", Vec::new(), defs_children))));
    }
    root_children.extend(content_nodes.into_iter().map(|n| Some(SvgChild::Node(n))));
    let root = svg(
        "svg",
        vec![
            (
                "xmlns",
                Some(AttrVal::Str("http://www.w3.org/2000/svg".into())),
            ),
            (
                "xmlns:xlink",
                Some(AttrVal::Str("http://www.w3.org/1999/xlink".into())),
            ),
            ("width", Some(AttrVal::Num(width))),
            ("height", Some(AttrVal::Num(height))),
            (
                "viewBox",
                Some(AttrVal::Str(format!(
                    "0 0 {} {}",
                    fmt_num(width),
                    fmt_num(height)
                ))),
            ),
        ],
        root_children,
    );
    let svg_str = render_svg_node(&root, 0);
    Ok(Some(if options.xml_declaration {
        format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n{svg_str}")
    } else {
        svg_str
    }))
}
