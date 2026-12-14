//! `canvas/shadows/shape.ts`: a shadow cast by the layer's own outline, grown by its stroke and
//! spread, often without a layer.

use scene_graph::scene::geometry::visual::blur_sigma;
use scene_graph::scene::values::num;
use scene_graph::types::{Color, Field, SceneNode, SceneNodeStrokeAlign, ShadowEffect, Stroke};
use skia_safe::{
    BlendMode, Canvas, Color4f, ImageFilter, MaskFilter, Paint, Path, PathBuilder, PathFillType,
    Rect,
};

use crate::SkiaState;
use crate::blend::set_paint_blend_mode;
use crate::colors::render_color;
use crate::effects::get_cached_decal_blur;
use crate::shapes::{draw_outline, make_node_shape_path, node_has_radius, node_outline};
use crate::strokes::sides::{side_stroke_rrects, stroke_align_share};

use super::silhouette::{fills_cast_shadow, paint_casts_shadow};

fn kind_of(node: &SceneNode) -> &str {
    node.type_.value().map_or("", |kind| kind.as_str())
}

fn items<T>(field: &Field<Vec<T>>) -> &[T] {
    field.value().map_or(&[], Vec::as_slice)
}

/// Distances from each side of a rectangle: top, right, bottom, left.
pub type Sides = [f64; 4];

/// How far a shape's stroke reaches past each side of it (`outset`) and into it (`inset`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StrokeOutline {
    pub outset: Sides,
    pub inset: Sides,
    /// Every side reaches as far, so the outline is the shape itself grown.
    pub even: bool,
    pub align: SceneNodeStrokeAlign,
}

fn even_sides(distance: f64) -> Sides {
    [distance; 4]
}

fn side_outline(sides: Sides, align: SceneNodeStrokeAlign) -> StrokeOutline {
    let share = stroke_align_share(&align);
    StrokeOutline {
        outset: sides.map(|side| side * share),
        inset: sides.map(|side| side * (1.0 - share)),
        even: false,
        align,
    }
}

fn even_outline(weight: f64, align: SceneNodeStrokeAlign) -> StrokeOutline {
    let outset = weight * stroke_align_share(&align);
    StrokeOutline {
        outset: even_sides(outset),
        inset: even_sides(weight - outset),
        even: true,
        align,
    }
}

/// A pie, donut, or open arc (`isPartialArc`, `shadows/shape.ts:46`).
fn is_partial_arc(node: &SceneNode) -> bool {
    if kind_of(node) != "ELLIPSE" {
        return false;
    }
    let Some(arc) = node.arc_data.value().and_then(Option::as_ref) else {
        return false;
    };
    arc.inner_radius > 0.0
        || (arc.ending_angle - arc.starting_angle).abs() < 2.0 * std::f64::consts::PI - 1e-6
}

/// `castsFromOwnShape` (`shadows/shape.ts:12`): the fill outline is the whole shadow.
pub fn casts_from_own_shape(node: &SceneNode) -> bool {
    kind_of(node) != "TEXT"
        && kind_of(node) != "BOOLEAN_OPERATION"
        && !is_partial_arc(node)
        && fills_cast_shadow(node)
        && items(&node.strokes).iter().all(|stroke| {
            !paint_casts_shadow(stroke) || stroke.align == SceneNodeStrokeAlign::Inside
        })
}

/// `castsOwnShapeDropShadow` (`shadows/shape.ts:23`).
pub fn casts_own_shape_drop_shadow(node: &SceneNode, spread: f64) -> bool {
    regular_stroke_outline(node, spread).is_some() || casts_from_own_shape(node)
}

const OUTLINE_SHAPE_TYPES: [&str; 8] = [
    "RECTANGLE",
    "ROUNDED_RECTANGLE",
    "ELLIPSE",
    "FRAME",
    "COMPONENT",
    "COMPONENT_SET",
    "INSTANCE",
    "SECTION",
];

/// `regularStrokeOutline(node, spread)` (`shadows/shape.ts:82`): the outline a rectangle, ellipse
/// or frame's at most one plain stroke gives it.
pub fn regular_stroke_outline(node: &SceneNode, spread: f64) -> Option<StrokeOutline> {
    if !OUTLINE_SHAPE_TYPES.contains(&kind_of(node)) || is_partial_arc(node) {
        return None;
    }
    let strokes: Vec<&Stroke> = items(&node.strokes)
        .iter()
        .filter(|stroke| paint_casts_shadow(*stroke))
        .collect();
    if strokes.is_empty() {
        return Some(even_outline(0.0, SceneNodeStrokeAlign::Inside));
    }
    let stroke = strokes[0];
    if strokes.len() > 1
        || stroke
            .dash_pattern
            .value()
            .is_some_and(|pattern| !pattern.is_empty())
    {
        return None;
    }
    let sharp = kind_of(node) != "ELLIPSE" && !node_has_radius(node);
    let join = stroke
        .join
        .value()
        .or(node.stroke_join.value())
        .map_or("MITER", |join| join.as_str());
    if node
        .independent_stroke_weights
        .value()
        .copied()
        .unwrap_or(false)
        && kind_of(node) != "ELLIPSE"
    {
        let sides: Sides = [
            num(&node.border_top_weight),
            num(&node.border_right_weight),
            num(&node.border_bottom_weight),
            num(&node.border_left_weight),
        ];
        if sides.iter().all(|weight| *weight == sides[0]) {
            return Some(even_outline(sides[0], stroke.align));
        }
        if spread != 0.0 {
            return Some(even_outline(num(&node.stroke_weight), stroke.align));
        }
        return Some(side_outline(sides, stroke.align));
    }
    if sharp && join != "MITER" {
        return None;
    }
    Some(even_outline(stroke.weight, stroke.align))
}

/// `strokeOutlinePath(r, node, outline, spread)` (`shadows/shape.ts:114`).
fn stroke_outline_path(
    state: &mut SkiaState,
    node: &SceneNode,
    outline: &StrokeOutline,
    spread: f64,
) -> Result<Path, String> {
    if outline.even {
        return make_node_shape_path(state, node, outline.outset[0] + spread);
    }
    let mut builder = PathBuilder::new();
    builder.add_rrect(
        side_stroke_rrects(node, &outline.align, spread, stroke_weights(node)).0,
        None::<skia_safe::PathDirection>,
        None::<usize>,
    );
    Ok(builder.detach())
}

/// The sides a frame's stroke puts on its box, which `sideStrokeRRects` grows.
fn stroke_weights(node: &SceneNode) -> Sides {
    [
        num(&node.border_top_weight),
        num(&node.border_right_weight),
        num(&node.border_bottom_weight),
        num(&node.border_left_weight),
    ]
}

/// `drawMaskShadow(r, canvas, effect, blendMode, draw)` (`shadows/shape.ts:129`): what `draw`
/// paints, offset and blurred as a mask, so Skia blurs rounded rectangles analytically.
fn draw_mask_shadow(
    state: &mut SkiaState,
    canvas: &Canvas,
    effect: &ShadowEffect,
    blend_mode: Option<&str>,
    draw: impl FnOnce(&mut SkiaState, &Paint),
) {
    let color = render_color(state, &effect.color);
    set_aux_color(state, &color);
    let mask = crate::effects::get_cached_mask_blur(state, blur_sigma(effect.radius));
    state.paints.aux_fill.set_mask_filter(mask);
    state.paints.aux_fill.set_image_filter(None::<ImageFilter>);
    set_paint_blend_mode(&mut state.blenders, &mut state.paints.aux_fill, blend_mode);
    canvas.save();
    canvas.translate((effect.offset.x as f32, effect.offset.y as f32));
    let paint = state.paints.aux_fill.clone();
    draw(state, &paint);
    canvas.restore();
    state.paints.aux_fill.set_mask_filter(None::<MaskFilter>);
    state.paints.aux_fill.set_blend_mode(BlendMode::SrcOver);
}

fn set_aux_color(state: &mut SkiaState, color: &Color) {
    state.paints.aux_fill.set_color4f(
        Color4f::new(
            color.r as f32,
            color.g as f32,
            color.b as f32,
            color.a as f32,
        ),
        None,
    );
}

/// `drawShapeDropShadow(r, canvas, node, effect, spread, blendMode)` (`shadows/shape.ts:157`).
pub fn draw_shape_drop_shadow(
    state: &mut SkiaState,
    canvas: &Canvas,
    node: &SceneNode,
    effect: &ShadowEffect,
    spread: f64,
    blend_mode: Option<&str>,
) {
    draw_mask_shadow(state, canvas, effect, blend_mode, |state, paint| {
        if let Ok(outline) = node_outline(state, node, spread) {
            draw_outline(canvas, &outline, paint);
        }
    });
}

/// `strokeGrowsOutline(outline)` (`shadows/shape.ts:162`).
pub fn stroke_grows_outline(outline: &StrokeOutline) -> bool {
    outline.outset.iter().any(|distance| *distance > 0.0)
}

/// `drawOutlineDropShadow(r, canvas, node, effect, outline, spread, blendMode)`
/// (`shadows/shape.ts:167`): the shape grown by its stroke and the spread.
pub fn draw_outline_drop_shadow(
    state: &mut SkiaState,
    canvas: &Canvas,
    node: &SceneNode,
    effect: &ShadowEffect,
    outline: &StrokeOutline,
    spread: f64,
    blend_mode: Option<&str>,
) {
    draw_mask_shadow(state, canvas, effect, blend_mode, |state, paint| {
        if outline.even {
            let grow = outline.outset[0] + spread;
            if let Ok(shape) = node_outline(state, node, grow) {
                draw_outline(canvas, &shape, paint);
            }
        } else {
            canvas.draw_rrect(
                side_stroke_rrects(node, &outline.align, spread, stroke_weights(node)).0,
                paint,
            );
        }
    });
}

/// `drawRingDropShadow(r, canvas, node, effect, outline, spread, blendMode)`
/// (`shadows/shape.ts:183`): the shadow of a stroke without a fill, the ring between its outline
/// and its inner edge.
pub fn draw_ring_drop_shadow(
    state: &mut SkiaState,
    canvas: &Canvas,
    node: &SceneNode,
    effect: &ShadowEffect,
    outline: &StrokeOutline,
    spread: f64,
    blend_mode: Option<&str>,
) {
    let mut builder = PathBuilder::new();
    if outline.even {
        if let Ok(outer) = stroke_outline_path(state, node, outline, spread) {
            builder.add_path(&outer, None::<skia_safe::path::AddPathMode>);
        }
        let inset = outline.inset[0] + spread;
        if inset * 2.0 < num(&node.width).min(num(&node.height))
            && let Ok(inner) = make_node_shape_path(state, node, -inset)
        {
            builder.add_path(&inner, None::<skia_safe::path::AddPathMode>);
        }
    } else {
        let (outer, inner) = side_stroke_rrects(node, &outline.align, spread, stroke_weights(node));
        builder.add_rrect(outer, None::<skia_safe::PathDirection>, None::<usize>);
        if let Some(inner) = inner {
            builder.add_rrect(inner, None::<skia_safe::PathDirection>, None::<usize>);
        }
    }
    let mut ring = builder.detach();
    ring.set_fill_type(PathFillType::EvenOdd);
    draw_mask_shadow(state, canvas, effect, blend_mode, |_, paint| {
        canvas.draw_path(&ring, paint);
    });
}

/// `clipOutShapeKnockout(r, canvas, node, outline)` (`shadows/shape.ts:211`): clips out the area a
/// shape hides its shadow under, the shape grown by its stroke.
pub fn clip_out_shape_knockout(
    state: &mut SkiaState,
    canvas: &Canvas,
    node: &SceneNode,
    outline: Option<&StrokeOutline>,
) -> Result<(), String> {
    let path = match outline {
        Some(outline) => stroke_outline_path(state, node, outline, 0.0)?,
        None => make_node_shape_path(state, node, 0.0)?,
    };
    canvas.clip_path(&path, skia_safe::ClipOp::Difference, true);
    Ok(())
}

/// `drawShapeInnerShadow(r, canvas, node, effect, spread, isolated)` (`shadows/shape.ts:223`).
pub fn draw_shape_inner_shadow(
    state: &mut SkiaState,
    canvas: &Canvas,
    node: &SceneNode,
    effect: &ShadowEffect,
    spread: f64,
    isolated: bool,
) {
    let color = render_color(state, &effect.color);
    set_aux_color(state, &color);
    let blur = get_cached_decal_blur(state, blur_sigma(effect.radius));
    state.paints.aux_fill.set_image_filter(blur);

    canvas.save();
    let expand = effect.radius * 2.0;
    let offset_x = effect.offset.x;
    let offset_y = effect.offset.y;
    let spread_padding = if spread < 0.0 { -spread } else { 0.0 };
    let mut area = PathBuilder::new();
    area.add_rect(
        Rect::new(
            (-expand).min(-expand + offset_x - spread_padding) as f32,
            (-expand).min(-expand + offset_y - spread_padding) as f32,
            (num(&node.width) + expand).max(num(&node.width) + expand + offset_x + spread_padding)
                as f32,
            (num(&node.height) + expand).max(num(&node.height) + expand + offset_y + spread_padding)
                as f32,
        ),
        None,
        None,
    );
    let area_path = area.detach();
    let moved = make_node_shape_path(state, node, -spread).map(|shrunk| {
        let mut moved = PathBuilder::new();
        moved.add_path_with_offset(
            &shrunk,
            (offset_x as f32, offset_y as f32),
            None::<skia_safe::path::AddPathMode>,
        );
        moved.detach()
    });
    let Ok(shape_path) = moved else {
        canvas.restore();
        state.paints.aux_fill.set_image_filter(None::<ImageFilter>);
        state.paints.aux_fill.set_blend_mode(BlendMode::SrcOver);
        return;
    };
    let Some(shadow_path) = Path::op(&area_path, &shape_path, skia_safe::PathOp::Difference) else {
        canvas.restore();
        state.paints.aux_fill.set_image_filter(None::<ImageFilter>);
        state.paints.aux_fill.set_blend_mode(BlendMode::SrcOver);
        return;
    };
    if isolated {
        // Alone over the fills, the shadow takes the fill out from under it before it is clipped,
        // so the outline's antialiased edge applies once and no fill shows through it.
        state.paints.aux_fill.set_blend_mode(BlendMode::DstOut);
        canvas.draw_path(&shadow_path, &state.paints.aux_fill);
        state.paints.aux_fill.set_blend_mode(BlendMode::Plus);
    } else {
        set_paint_blend_mode(
            &mut state.blenders,
            &mut state.paints.aux_fill,
            effect.blend_mode.value().map(|mode| mode.as_str()),
        );
    }
    let _ = crate::shapes::clip_node_shape(state, canvas, node);
    canvas.draw_path(&shadow_path, &state.paints.aux_fill);
    canvas.restore();
    state.paints.aux_fill.set_image_filter(None::<ImageFilter>);
    state.paints.aux_fill.set_blend_mode(BlendMode::SrcOver);
}

#[cfg(test)]
mod tests {
    use super::*;
    use scene_graph::scene::defaults::create_default_node;
    use scene_graph::types::{JsString, NodePatch};

    fn node(kind: &str) -> SceneNode {
        create_default_node(JsString::from("0:3"), kind, &NodePatch::default())
            .expect("a default node")
    }

    #[test]
    fn a_plain_shape_casts_from_its_fill() {
        let mut rectangle = node("RECTANGLE");
        rectangle.fills = Field::Value(vec![super::super::silhouette::silhouette_paint()]);
        assert!(casts_from_own_shape(&rectangle));
        assert!(casts_own_shape_drop_shadow(&rectangle, 0.0));

        let mut text = node("TEXT");
        text.fills = Field::Value(vec![super::super::silhouette::silhouette_paint()]);
        assert!(!casts_from_own_shape(&text));
    }

    #[test]
    fn a_shape_without_a_stroke_has_the_plain_outline() {
        let frame = node("FRAME");
        let outline = regular_stroke_outline(&frame, 0.0).expect("an outline");
        assert!(outline.even);
        assert_eq!(outline.outset, [0.0; 4]);
        assert_eq!(outline.inset, [0.0; 4]);
        assert_eq!(outline.align, SceneNodeStrokeAlign::Inside);
        assert!(!stroke_grows_outline(&outline));
    }

    #[test]
    fn a_text_or_star_never_takes_a_spread() {
        let mut star = node("STAR");
        star.fills = Field::Value(vec![super::super::silhouette::silhouette_paint()]);
        // A star casts from its own fill, but its shadow outline is not its shape grown.
        assert!(casts_from_own_shape(&star));
        assert_eq!(regular_stroke_outline(&star, 0.0), None);
    }
}
