//! `canvas/strokes.ts`: a stroke's paint, its alignment, its dashes, its arrow heads, and the
//! outline it paints.

pub mod line;
pub mod outlined_dashes;
pub mod render;
pub mod sides;

use scene_graph::scene::coordinate::js_max;
use scene_graph::scene::values::num;
use scene_graph::types::{Color, SceneNode, SceneNodeStrokeAlign, Stroke, StrokeCap, StrokeJoin};
use skia_safe::paint::{Cap, Join, Style};
use skia_safe::{
    Canvas, ClipOp, Color4f, Paint, Path, PathBuilder, Point, RRect, Rect, StrokeRec, Vector,
};

use crate::SkiaState;
use crate::blend::set_paint_blend_mode;
use crate::paths::arrows::{ArrowEndpoint, arrow_lines_segments, circle_radius, head_polygon};
use crate::shapes::{
    clip_node_shape, draw_outline, get_vector_paths, make_node_shape_path,
    make_shape_with_text_details_path, node_has_smooth_corners, node_outline,
};
use crate::strokes::sides::{dash_effect, draw_dashed_rect_stroke, stroke_cap, stroke_join};

/// The `StrokeOpts` a `makeStroked` call takes, at CanvasKit's defaults.
pub struct StrokeOptions {
    pub width: f32,
    pub cap: Cap,
    pub join: Join,
    pub miter_limit: f32,
}

impl Default for StrokeOptions {
    fn default() -> Self {
        StrokeOptions {
            width: 0.0,
            cap: Cap::Butt,
            join: Join::Miter,
            miter_limit: 4.0,
        }
    }
}

/// `path.makeStroked(options)`: the area the stroke paints, or `None` where CanvasKit returns
/// null (a hairline stroke, which a zero width makes).
pub fn make_stroked(source: &Path, options: &StrokeOptions) -> Option<Path> {
    let mut paint = Paint::default();
    paint.set_style(Style::Stroke);
    paint.set_stroke_cap(options.cap);
    paint.set_stroke_join(options.join);
    paint.set_stroke_width(options.width);
    paint.set_stroke_miter(options.miter_limit);
    let rec = StrokeRec::from_paint(&paint, Some(Style::Stroke), 1.0);
    let mut builder = PathBuilder::default();
    let outline = if rec.apply_to_path(&mut builder, source) {
        builder.detach()
    } else {
        source.clone()
    };
    (!rec.is_hairline_style()).then_some(outline)
}

/// `getStrokeCapEntity(r, cap)` (`strokes.ts:26`).
pub fn get_stroke_cap_entity(cap: Option<&StrokeCap>) -> Cap {
    match cap {
        Some(StrokeCap::Round) => Cap::Round,
        Some(StrokeCap::Square) => Cap::Square,
        _ => Cap::Butt,
    }
}

/// `getStrokeJoinEntity(r, join)` (`strokes.ts:37`).
pub fn get_stroke_join_entity(join: Option<&StrokeJoin>) -> Join {
    match join {
        Some(StrokeJoin::Round) => Join::Round,
        Some(StrokeJoin::Bevel) => Join::Bevel,
        _ => Join::Miter,
    }
}

/// `normalizeDashPattern(dash)` (`strokes.ts:48`): an odd alternating pattern repeated, so every
/// cycle has its pair.
pub fn normalize_dash_pattern(dash: &[f64]) -> Vec<f64> {
    if dash.is_empty() {
        return Vec::new();
    }
    if dash.len().is_multiple_of(2) {
        return dash.to_vec();
    }
    dash.iter().chain(dash.iter()).copied().collect()
}

/// `strokeInset(stroke)` (`strokes.ts:55`): how far the stroke's centre line moves inside.
fn stroke_inset(stroke: &Stroke) -> f64 {
    match stroke.align {
        SceneNodeStrokeAlign::Inside => stroke.weight / 2.0,
        SceneNodeStrokeAlign::Outside => -stroke.weight / 2.0,
        SceneNodeStrokeAlign::Center => 0.0,
    }
}

/// The dash pattern a stroke draws with, normalized.
pub fn stroke_dash_pattern(stroke: &Stroke) -> Vec<f64> {
    normalize_dash_pattern(stroke.dash_pattern.value().map_or(&[][..], Vec::as_slice))
}

/// `drawDashedRRectWithSolidCorners(r, canvas, node, stroke, color, cornerRadius, dashPhase)`
/// (`strokes.ts:63`).
pub fn draw_dashed_rrect_with_solid_corners(
    state: &mut SkiaState,
    canvas: &Canvas,
    node: &SceneNode,
    stroke: &Stroke,
    color: &Color,
    corner_radius: f64,
    dash_phase: f64,
) {
    let dash = stroke_dash_pattern(stroke);
    let inset = stroke_inset(stroke);
    let left = inset;
    let top = inset;
    let right = num(&node.width) - inset;
    let bottom = num(&node.height) - inset;
    let radius = js_max(0.0, corner_radius - inset);
    let paint = &mut state.paints.stroke;
    paint.set_color4f(
        Color4f::new(
            color.r as f32,
            color.g as f32,
            color.b as f32,
            color.a as f32,
        ),
        None,
    );
    paint.set_stroke_width(stroke.weight as f32);
    paint.set_alpha_f(stroke.opacity as f32);
    paint.set_stroke_cap(Cap::Butt);
    paint.set_stroke_join(get_stroke_join_entity(stroke_join(node, stroke).as_ref()));
    paint.set_stroke_miter(num(&node.stroke_miter_limit) as f32);
    paint.set_path_effect(None);
    canvas.draw_arc(
        Rect::new(
            left as f32,
            top as f32,
            (left + radius * 2.0) as f32,
            (top + radius * 2.0) as f32,
        ),
        180.0,
        90.0,
        false,
        paint,
    );
    canvas.draw_arc(
        Rect::new(
            (right - radius * 2.0) as f32,
            top as f32,
            right as f32,
            (top + radius * 2.0) as f32,
        ),
        270.0,
        90.0,
        false,
        paint,
    );
    canvas.draw_arc(
        Rect::new(
            (right - radius * 2.0) as f32,
            (bottom - radius * 2.0) as f32,
            right as f32,
            bottom as f32,
        ),
        0.0,
        90.0,
        false,
        paint,
    );
    canvas.draw_arc(
        Rect::new(
            left as f32,
            (bottom - radius * 2.0) as f32,
            (left + radius * 2.0) as f32,
            bottom as f32,
        ),
        90.0,
        90.0,
        false,
        paint,
    );
    state
        .paints
        .stroke
        .set_path_effect(dash_effect(&dash, dash_phase));
    canvas.draw_line(
        Vector::new((left + radius) as f32, top as f32),
        Vector::new((right - radius) as f32, top as f32),
        &state.paints.stroke,
    );
    canvas.draw_line(
        Vector::new(right as f32, (top + radius) as f32),
        Vector::new(right as f32, (bottom - radius) as f32),
        &state.paints.stroke,
    );
    canvas.draw_line(
        Vector::new((right - radius) as f32, bottom as f32),
        Vector::new((left + radius) as f32, bottom as f32),
        &state.paints.stroke,
    );
    canvas.draw_line(
        Vector::new(left as f32, (bottom - radius) as f32),
        Vector::new(left as f32, (top + radius) as f32),
        &state.paints.stroke,
    );
    state.paints.stroke.set_path_effect(None);
}

/// `polygonPath(r, points)` (`strokes.ts:127`): the outline a polygonal head fills.
fn polygon_path(points: &[(f64, f64)]) -> Path {
    let mut builder = PathBuilder::new();
    if let Some(first) = points.first() {
        builder.move_to(Point::new(first.0 as f32, first.1 as f32));
        for point in &points[1..] {
            builder.line_to(Point::new(point.0 as f32, point.1 as f32));
        }
    }
    builder.close();
    builder.detach()
}

/// `arrowHeadPath(r, endpoint, weight)` (`strokes.ts:144`): the filled outline of the head at
/// `endpoint`, or none for a cap this build cannot draw.
pub fn arrow_head_path(endpoint: &ArrowEndpoint, weight: f64) -> Option<Path> {
    match endpoint.cap {
        StrokeCap::ArrowLines => {
            let [first, second] =
                arrow_lines_segments(endpoint.x, endpoint.y, endpoint.angle, weight);
            let mut builder = PathBuilder::new();
            builder.move_to(Point::new(first.to.0 as f32, first.to.1 as f32));
            builder.line_to(Point::new(first.from.0 as f32, first.from.1 as f32));
            builder.line_to(Point::new(second.to.0 as f32, second.to.1 as f32));
            let wings = builder.detach();
            make_stroked(
                &wings,
                &StrokeOptions {
                    width: weight as f32,
                    cap: Cap::Round,
                    join: Join::Round,
                    ..StrokeOptions::default()
                },
            )
        }
        StrokeCap::CircleFilled => {
            let mut builder = PathBuilder::new();
            builder.add_circle(
                Point::new(endpoint.x as f32, endpoint.y as f32),
                circle_radius(weight) as f32,
                None,
            );
            Some(builder.detach())
        }
        _ => head_polygon(endpoint, weight).map(|points| polygon_path(&points)),
    }
}

/// `drawArrowHeads(r, canvas, endpoints, weight, color, opacity)` (`strokes.ts:166`): arrow heads
/// drawn in the stroke's colour, over its terminal segment.
pub fn draw_arrow_heads(
    state: &mut SkiaState,
    canvas: &Canvas,
    endpoints: &[ArrowEndpoint],
    weight: f64,
    color: &Color,
    opacity: f64,
) {
    for endpoint in endpoints {
        let (x, y) = (endpoint.x, endpoint.y);
        match endpoint.cap {
            StrokeCap::ArrowLines => {
                let paint = &mut state.paints.stroke;
                paint.set_color4f(
                    Color4f::new(
                        color.r as f32,
                        color.g as f32,
                        color.b as f32,
                        color.a as f32,
                    ),
                    None,
                );
                paint.set_alpha_f(opacity as f32);
                paint.set_stroke_width(weight as f32);
                // One path, so the wings meet in a round join rather than overlapping at the tip.
                paint.set_stroke_cap(Cap::Round);
                paint.set_stroke_join(Join::Round);
                paint.set_path_effect(None);
                stroke_wings(
                    state,
                    canvas,
                    &arrow_lines_segments(x, y, endpoint.angle, weight),
                );
            }
            StrokeCap::CircleFilled => {
                set_head_paint(state, color, opacity);
                canvas.draw_circle(
                    Point::new(x as f32, y as f32),
                    circle_radius(weight) as f32,
                    &state.paints.fill,
                );
            }
            _ => {
                if let Some(points) = head_polygon(endpoint, weight) {
                    fill_head(state, canvas, &points, color, opacity);
                }
            }
        }
    }
}

/// `strokeWings(r, canvas, [first, second])`.
fn stroke_wings(
    state: &mut SkiaState,
    canvas: &Canvas,
    wings: &[crate::paths::arrows::ArrowWing; 2],
) {
    let mut builder = PathBuilder::new();
    builder.move_to(Point::new(wings[0].to.0 as f32, wings[0].to.1 as f32));
    builder.line_to(Point::new(wings[0].from.0 as f32, wings[0].from.1 as f32));
    builder.line_to(Point::new(wings[1].to.0 as f32, wings[1].to.1 as f32));
    let path = builder.detach();
    canvas.draw_path(&path, &state.paints.stroke);
}

/// `setHeadPaint(r, color, opacity)`.
fn set_head_paint(state: &mut SkiaState, color: &Color, opacity: f64) {
    let paint = &mut state.paints.fill;
    paint.set_color4f(
        Color4f::new(
            color.r as f32,
            color.g as f32,
            color.b as f32,
            color.a as f32,
        ),
        None,
    );
    paint.set_alpha_f(opacity as f32);
}

/// `fillHead(r, canvas, points, color, opacity)`.
fn fill_head(
    state: &mut SkiaState,
    canvas: &Canvas,
    points: &[(f64, f64)],
    color: &Color,
    opacity: f64,
) {
    let path = polygon_path(points);
    set_head_paint(state, color, opacity);
    canvas.draw_path(&path, &state.paints.fill);
}

/// `applyStrokeShader(r, stroke, strokeIndex, node, graph)` (`strokes.ts:222`): a gradient or
/// image stroke paints through a shader, the way the same paint does as a fill. Returns whether
/// the stroke draws at all: a shader CanvasKit cannot build skips the stroke rather than drawing
/// it in its fallback colour, as a fill does.
pub fn apply_stroke_shader(
    state: &mut SkiaState,
    stroke: &Stroke,
    stroke_index: usize,
    node: &SceneNode,
    graph: &scene_graph::scene::Graph,
) -> bool {
    state.paints.stroke.set_shader(None);
    state.paints.fill.set_shader(None);
    let kind = stroke.type_.as_str();
    if kind.starts_with("GRADIENT")
        && stroke.gradient_stops.value().is_some()
        && stroke.gradient_transform.value().is_some()
    {
        // Every stop resolves against this stroke's own binding, not the stop's position (R4).
        return crate::gradients::apply_gradient_stroke(state, stroke, stroke_index, node, graph);
    }
    if kind == "IMAGE" && stroke.image_hash.value().is_some() {
        return crate::images::apply_image_stroke(state, stroke, node, graph);
    }
    if kind == "MESH" {
        return crate::gradients::apply_mesh_stroke(state, stroke, stroke_index, node, graph);
    }
    true
}

/// `setStrokeBlendMode(r, mode)` (`strokes.ts:264`): both paints, since a vector stroke's outline
/// and an arrowhead are filled shapes.
pub fn set_stroke_blend_mode(state: &mut SkiaState, mode: Option<&str>) {
    set_paint_blend_mode(&mut state.blenders, &mut state.paints.stroke, mode);
    set_paint_blend_mode(&mut state.blenders, &mut state.paints.fill, mode);
}

/// `configureStrokePaint(r, node, stroke, color)` (`strokes.ts:271`): leaves any shader in place.
pub fn configure_stroke_paint(
    state: &mut SkiaState,
    node: &SceneNode,
    stroke: &Stroke,
    color: &Color,
) {
    let paint = &mut state.paints.stroke;
    paint.set_color4f(
        Color4f::new(
            color.r as f32,
            color.g as f32,
            color.b as f32,
            color.a as f32,
        ),
        None,
    );
    paint.set_stroke_width(stroke.weight as f32);
    paint.set_alpha_f(stroke.opacity as f32);
    paint.set_stroke_cap(get_stroke_cap_entity(stroke_cap(node, stroke).as_ref()));
    paint.set_stroke_join(get_stroke_join_entity(stroke_join(node, stroke).as_ref()));
    paint.set_stroke_miter(num(&node.stroke_miter_limit) as f32);
}

/// `drawStyledRRectStroke(r, canvas, rrect, node, stroke, color, dashPhase)` (`strokes.ts:285`).
pub fn draw_styled_rrect_stroke(
    state: &mut SkiaState,
    canvas: &Canvas,
    rrect: &RRect,
    node: &SceneNode,
    stroke: &Stroke,
    color: &Color,
    dash_phase: f64,
) {
    let dash = stroke_dash_pattern(stroke);
    configure_stroke_paint(state, node, stroke, color);
    state
        .paints
        .stroke
        .set_path_effect(dash_effect(&dash, dash_phase));
    draw_rrect_stroke_with_align(state, canvas, rrect, node, stroke);
    state.paints.stroke.set_path_effect(None);
}

/// `drawNodeStroke(r, canvas, node)` (`strokes.ts:299`): strokes a layer's outline, or a vector's
/// own paths, open ones included.
pub fn draw_node_stroke(
    state: &mut SkiaState,
    canvas: &Canvas,
    node: &SceneNode,
) -> Result<(), String> {
    stroke_node_shape(state, canvas, node)
}

/// `drawStrokeWithAlign(r, canvas, node, align)` (`strokes.ts:303`).
pub fn draw_stroke_with_align(
    state: &mut SkiaState,
    canvas: &Canvas,
    node: &SceneNode,
    align: &SceneNodeStrokeAlign,
) -> Result<(), String> {
    match align {
        SceneNodeStrokeAlign::Inside => {
            canvas.save();
            clip_node_shape(state, canvas, node)?;
            let original = state.paints.stroke.stroke_width();
            state.paints.stroke.set_stroke_width(original * 2.0);
            draw_node_stroke(state, canvas, node)?;
            state.paints.stroke.set_stroke_width(original);
            canvas.restore();
        }
        SceneNodeStrokeAlign::Outside => {
            canvas.save();
            let width = num(&node.width);
            let height = num(&node.height);
            let mut outer_builder = PathBuilder::new();
            outer_builder.add_rect(
                Rect::new(
                    (-width) as f32,
                    (-height) as f32,
                    (width * 2.0) as f32,
                    (height * 2.0) as f32,
                ),
                None,
                None,
            );
            let outer = outer_builder.detach();
            let inner = make_node_shape_path(state, node, 0.0)?;
            let Some(clip_path) = skia_safe::op(&outer, &inner, skia_safe::PathOp::Difference)
            else {
                canvas.restore();
                return Ok(());
            };
            canvas.clip_path(&clip_path, ClipOp::Intersect, true);
            let original = state.paints.stroke.stroke_width();
            state.paints.stroke.set_stroke_width(original * 2.0);
            draw_node_stroke(state, canvas, node)?;
            state.paints.stroke.set_stroke_width(original);
            canvas.restore();
        }
        SceneNodeStrokeAlign::Center => {
            draw_node_stroke(state, canvas, node)?;
        }
    }
    // Inner lines, such as a database's front rim, lie inside the outline: they keep the stroke's
    // own weight whatever its alignment, and end where the outline does.
    if let Some(details) = make_shape_with_text_details_path(node) {
        canvas.save();
        clip_node_shape(state, canvas, node)?;
        canvas.draw_path(&details, &state.paints.stroke);
        canvas.restore();
    }
    Ok(())
}

/// `drawRRectStrokeWithAlign(r, canvas, rrect, node, stroke)` (`strokes.ts:340`).
pub fn draw_rrect_stroke_with_align(
    state: &mut SkiaState,
    canvas: &Canvas,
    rrect: &RRect,
    node: &SceneNode,
    stroke: &Stroke,
) {
    if node_has_smooth_corners(node) {
        let _ = draw_stroke_with_align(state, canvas, node, &stroke.align);
        return;
    }
    match stroke.align {
        SceneNodeStrokeAlign::Inside => {
            canvas.save();
            canvas.clip_rrect(rrect, ClipOp::Intersect, true);
            state
                .paints
                .stroke
                .set_stroke_width((stroke.weight * 2.0) as f32);
            canvas.draw_rrect(rrect, &state.paints.stroke);
            state.paints.stroke.set_stroke_width(stroke.weight as f32);
            canvas.restore();
        }
        SceneNodeStrokeAlign::Outside => {
            canvas.save();
            let width = num(&node.width);
            let height = num(&node.height);
            let mut outer_builder = PathBuilder::new();
            outer_builder.add_rect(
                Rect::new(
                    (-width) as f32,
                    (-height) as f32,
                    (width * 2.0) as f32,
                    (height * 2.0) as f32,
                ),
                None,
                None,
            );
            let outer = outer_builder.detach();
            let mut inner_builder = PathBuilder::new();
            inner_builder.add_rrect(rrect, None, None);
            let inner = inner_builder.detach();
            let Some(clip_path) = skia_safe::op(&outer, &inner, skia_safe::PathOp::Difference)
            else {
                canvas.restore();
                return;
            };
            canvas.clip_path(&clip_path, ClipOp::Intersect, true);
            state
                .paints
                .stroke
                .set_stroke_width((stroke.weight * 2.0) as f32);
            canvas.draw_rrect(rrect, &state.paints.stroke);
            state.paints.stroke.set_stroke_width(stroke.weight as f32);
            canvas.restore();
        }
        SceneNodeStrokeAlign::Center => {
            canvas.draw_rrect(rrect, &state.paints.stroke);
        }
    }
}

/// `strokeNodeShape(r, canvas, node, paint)` (`strokes.ts:394`): strokes a layer's outline with
/// the stroke paint: a vector's own paths, open ones included, and a line.
pub fn stroke_node_shape(
    state: &mut SkiaState,
    canvas: &Canvas,
    node: &SceneNode,
) -> Result<(), String> {
    match node.type_.value().map_or("", |kind| kind.as_str()) {
        "VECTOR" => {
            if let Some(paths) = get_vector_paths(state, node)? {
                for path in paths.iter() {
                    canvas.draw_path(path, &state.paints.stroke);
                }
            }
        }
        "LINE" => {
            canvas.draw_line(
                Point::new(0.0, 0.0),
                Point::new(num(&node.width) as f32, num(&node.height) as f32),
                &state.paints.stroke,
            );
        }
        _ => {
            let outline = node_outline(state, node, 0.0)?;
            draw_outline(canvas, &outline, &state.paints.stroke);
        }
    }
    Ok(())
}

/// `drawDashedRectStroke` re-exported for `renderSection`, which computes the weights first.
pub use sides::stroke_side_weights;

/// `drawIndividualSideStrokes` re-exported for the scene's `renderComponentSet` path.
pub use sides::draw_individual_side_strokes;

/// `drawDashedRRectWithSolidCorners`'s dash helper, drawn for a component set.
pub fn draw_dashed_rect_with_weights(
    state: &mut SkiaState,
    canvas: &Canvas,
    node: &SceneNode,
    stroke: &Stroke,
    weights: sides::SideWeights,
    pattern: &[f64],
) {
    draw_dashed_rect_stroke(state, canvas, node, stroke, weights, pattern);
}
