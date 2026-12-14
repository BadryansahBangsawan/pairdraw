//! `canvas/strokes/line.ts`: a LINE stroked as Figma does.

use ferrigura_jsmath::hypot;
use scene_graph::scene::values::num;
use scene_graph::types::{Color, SceneNode, Stroke, StrokeCap, VectorNetwork};
use skia_safe::{Canvas, Path, PathBuilder, Point};

use crate::SkiaState;
use crate::paths::arrows::{
    collect_arrow_endpoints, has_trimmed_shaft, line_network, line_stroke_ends, trim_arrow_shafts,
};
use crate::strokes::sides::{side_dash_spans, stroke_cap};
use crate::strokes::{
    StrokeOptions, arrow_head_path, configure_stroke_paint, draw_arrow_heads,
    get_stroke_cap_entity, make_stroked, stroke_dash_pattern,
};

/// The path Figma strokes for a LINE, and the ends of its shaft.
pub struct LineStrokePath {
    /// The network the arrow heads follow, before any trim.
    pub network: VectorNetwork,
    pub from: (f64, f64),
    pub to: (f64, f64),
}

/// `lineStrokePath(node, weight, cap)` (`line.ts:24`): a one-segment network its arrow heads
/// follow, and the ends of its shaft, which stops short of a triangle or equilateral head.
pub fn line_stroke_path(
    node: &SceneNode,
    weight: f64,
    cap: Option<StrokeCap>,
) -> Result<LineStrokePath, String> {
    let (start, end) = line_stroke_ends(num(&node.width), num(&node.height), weight, cap);
    let network = line_network(start, end);
    let fallback = cap.unwrap_or(StrokeCap::None);
    let shaft = if has_trimmed_shaft(&network, fallback) {
        trim_arrow_shafts(&network, fallback, weight)?
    } else {
        network.clone()
    };
    let from = (shaft.vertices[0].x, shaft.vertices[0].y);
    let to = (shaft.vertices[1].x, shaft.vertices[1].y);
    Ok(LineStrokePath { network, from, to })
}

/// `drawLineStroke(r, canvas, node, stroke, color)` (`line.ts:40`): a LINE to one side of the
/// line whatever the alignment, with caps and heads inside its length, dashes stretched to whole
/// periods like a rectangle's side.
pub fn draw_line_stroke(
    state: &mut SkiaState,
    canvas: &Canvas,
    node: &SceneNode,
    stroke: &Stroke,
    color: &Color,
) -> Result<(), String> {
    let cap = stroke_cap(node, stroke);
    let path = line_stroke_path(node, stroke.weight, cap)?;
    let (from, to) = (path.from, path.to);
    let length = hypot(to.0 - from.0, to.1 - from.1);
    let pattern = stroke_dash_pattern(stroke);
    let spans: Vec<(f64, f64)> = if pattern.is_empty() {
        vec![(0.0, length)]
    } else {
        side_dash_spans(length, &pattern)
    };
    configure_stroke_paint(state, node, stroke, color);
    state.paints.stroke.set_path_effect(None);
    let at = |distance: f64| if length > 0.0 { distance / length } else { 0.0 };
    for (start, end) in spans {
        canvas.draw_line(
            Point::new(
                (from.0 + (to.0 - from.0) * at(start)) as f32,
                (from.1 + (to.1 - from.1) * at(start)) as f32,
            ),
            Point::new(
                (from.0 + (to.0 - from.0) * at(end)) as f32,
                (from.1 + (to.1 - from.1) * at(end)) as f32,
            ),
            &state.paints.stroke,
        );
    }
    let heads = collect_arrow_endpoints(&path.network, cap.unwrap_or(StrokeCap::None));
    draw_arrow_heads(state, canvas, &heads, stroke.weight, color, stroke.opacity);
    Ok(())
}

/// `makeLineStrokeOutline(r, node)` (`line.ts:85`): the outline of a LINE's first visible stroke,
/// as booleans and flattening take it: its shaft, its caps, and its heads, without dashes.
pub fn make_line_stroke_outline(node: &SceneNode) -> Result<Option<Path>, String> {
    let visible = node
        .strokes
        .value()
        .and_then(|strokes| strokes.iter().find(|stroke| stroke.visible));
    let weight = visible.map_or(1.0, |stroke| stroke.weight);
    let cap = visible
        .and_then(|stroke| stroke.cap.value().copied())
        .or_else(|| node.stroke_cap.value().copied());
    let path = line_stroke_path(node, weight, cap)?;
    let mut builder = PathBuilder::new();
    builder.move_to(Point::new(path.from.0 as f32, path.from.1 as f32));
    builder.line_to(Point::new(path.to.0 as f32, path.to.1 as f32));
    let source = builder.detach();
    let Some(outline) = make_stroked(
        &source,
        &StrokeOptions {
            width: weight as f32,
            cap: get_stroke_cap_entity(cap.as_ref()),
            ..StrokeOptions::default()
        },
    ) else {
        return Ok(None);
    };
    let mut builder = PathBuilder::new();
    builder.add_path(&outline, None);
    for endpoint in collect_arrow_endpoints(&path.network, cap.unwrap_or(StrokeCap::None)) {
        if let Some(head) = arrow_head_path(&endpoint, weight) {
            builder.add_path(&head, None);
        }
    }
    Ok(Some(builder.detach()))
}
