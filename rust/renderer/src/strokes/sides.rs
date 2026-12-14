//! `canvas/strokes/sides.ts`: a rectangle's stroke weights side by side, and Figma 126's dash
//! layout along each side and around each corner.

use ferrigura_jsmath::node::{cos, sin};
use scene_graph::scene::coordinate::{js_max, js_min};
use scene_graph::scene::values::num;
use scene_graph::types::{SceneNode, SceneNodeStrokeAlign, Stroke, StrokeCap, StrokeJoin};
use skia_safe::paint::{Cap, Style};
use skia_safe::{Canvas, ClipOp, PathBuilder, PathEffect, RRect, Rect, Vector};

use crate::SkiaState;
use crate::shapes::node_has_smooth_corners;

/// Arc points per wedge: a chord across at most this many degrees stays clear of the ring.
const WEDGE_STEP: f64 = 30.0;

/// A rectangle's stroke weights, side by side: top, right, bottom, left.
pub type SideWeights = [f64; 4];

/// The cap a stroke draws with: its own, else the node's.
pub fn stroke_cap(node: &SceneNode, stroke: &Stroke) -> Option<StrokeCap> {
    stroke
        .cap
        .value()
        .copied()
        .or_else(|| node.stroke_cap.value().copied())
}

/// The join a stroke draws with: its own, else the node's.
pub fn stroke_join(node: &SceneNode, stroke: &Stroke) -> Option<StrokeJoin> {
    stroke
        .join
        .value()
        .copied()
        .or_else(|| node.stroke_join.value().copied())
}

/// `strokeSideWeights(node, stroke)` (`sides.ts:15`): each side's weight, the stroke's own when
/// the node's sides share one.
pub fn stroke_side_weights(node: &SceneNode, stroke: &Stroke) -> SideWeights {
    if !node
        .independent_stroke_weights
        .value()
        .copied()
        .unwrap_or(false)
    {
        return [stroke.weight; 4];
    }
    [
        num(&node.border_top_weight),
        num(&node.border_right_weight),
        num(&node.border_bottom_weight),
        num(&node.border_left_weight),
    ]
}

/// `strokeAlignShare(align)` (`sides.ts:27`) from `shared/canvas-pure`: the share of a stroke's
/// weight outside the shape.
pub fn stroke_align_share(align: &SceneNodeStrokeAlign) -> f64 {
    canvas_pure::strokes::stroke_align_share_str(align.as_str())
}

fn corner_radii(node: &SceneNode) -> SideWeights {
    if !node.independent_corners.value().copied().unwrap_or(false) {
        return [num(&node.corner_radius); 4];
    }
    [
        num(&node.top_left_radius),
        num(&node.top_right_radius),
        num(&node.bottom_right_radius),
        num(&node.bottom_left_radius),
    ]
}

/// `sideStrokeRRects(node, align, grow, weights)` (`sides.ts:50`): the outer and inner edges of a
/// frame's stroke with sides of their own weights, as rounded rectangles. The inner one is
/// `None` where the sides leave no gap.
pub fn side_stroke_rrects(
    node: &SceneNode,
    align: &SceneNodeStrokeAlign,
    grow: f64,
    weights: SideWeights,
) -> (RRect, Option<RRect>) {
    let share = stroke_align_share(align);
    let outgrow: SideWeights = weights.map(|weight| weight * share + grow);
    let ingrow: SideWeights = weights.map(|weight| weight * (1.0 - share) + grow);
    let [top_in, right_in, bottom_in, left_in] = ingrow;
    let [t_weight, r_weight, b_weight, l_weight] = weights;
    let [tl, tr, br, bl] = corner_radii(node);
    let out = |radius: f64, a: f64, a_weight: f64, b: f64, b_weight: f64| -> f64 {
        if radius <= 0.0 {
            return 0.0;
        }
        let mut stroked: Vec<f64> = Vec::new();
        if a_weight > 0.0 {
            stroked.push(a);
        }
        if b_weight > 0.0 {
            stroked.push(b);
        }
        let base = if stroked.is_empty() {
            grow
        } else {
            stroked.iter().copied().fold(f64::INFINITY, js_min)
        };
        js_max(0.0, radius + base)
    };
    let into = |radius: f64, side: f64| js_max(0.0, radius - side);
    let [top, right, bottom, left] = outgrow;
    let tl_out = out(tl, top, t_weight, left, l_weight);
    let tr_out = out(tr, top, t_weight, right, r_weight);
    let br_out = out(br, bottom, b_weight, right, r_weight);
    let bl_out = out(bl, bottom, b_weight, left, l_weight);
    let outer_rect = Rect::new(
        (-left) as f32,
        (-top) as f32,
        (num(&node.width) + right) as f32,
        (num(&node.height) + bottom) as f32,
    );
    let outer = RRect::new_rect_radii(
        outer_rect,
        &[
            Vector::new(tl_out as f32, tl_out as f32),
            Vector::new(tr_out as f32, tr_out as f32),
            Vector::new(br_out as f32, br_out as f32),
            Vector::new(bl_out as f32, bl_out as f32),
        ],
    );
    let width = num(&node.width);
    let height = num(&node.height);
    if left_in + right_in >= width || top_in + bottom_in >= height {
        return (outer, None);
    }
    let inner_rect = Rect::new(
        left_in as f32,
        top_in as f32,
        (width - right_in) as f32,
        (height - bottom_in) as f32,
    );
    let inner = RRect::new_rect_radii(
        inner_rect,
        &[
            Vector::new(into(tl, left_in) as f32, into(tl, top_in) as f32),
            Vector::new(into(tr, right_in) as f32, into(tr, top_in) as f32),
            Vector::new(into(br, right_in) as f32, into(br, bottom_in) as f32),
            Vector::new(into(bl, left_in) as f32, into(bl, bottom_in) as f32),
        ],
    );
    (outer, Some(inner))
}

/// `drawIndividualSideStrokes(r, canvas, node, stroke)` (`sides.ts:124`): a frame whose sides have
/// their own weights, as one ring like Figma, dashed or not.
pub fn draw_individual_side_strokes(
    state: &mut SkiaState,
    canvas: &Canvas,
    node: &SceneNode,
    stroke: &Stroke,
) {
    let pattern = crate::strokes::normalize_dash_pattern(
        stroke
            .dash_pattern
            .value()
            .map_or(&[][..], |dash| dash.as_slice()),
    );
    if !pattern.is_empty() && has_flat_dashes(node, stroke) {
        let weights = stroke_side_weights(node, stroke);
        draw_dashed_rect_stroke(state, canvas, node, stroke, weights, &pattern);
        return;
    }
    if !pattern.is_empty() {
        draw_dashed_side_lines(state, canvas, node, &stroke.align);
        return;
    }
    state.paints.stroke.set_style(Style::Fill);
    let weights = stroke_side_weights(node, stroke);
    let (outer, inner) = side_stroke_rrects(node, &stroke.align, 0.0, weights);
    if let Some(inner) = inner {
        canvas.draw_drrect(outer, inner, &state.paints.stroke);
    } else {
        canvas.draw_rrect(outer, &state.paints.stroke);
    }
    state.paints.stroke.set_style(Style::Stroke);
}

/// `fittedDashPattern(length, pattern)` (`sides.ts:166`) from `shared/canvas-pure`: `length`
/// holding a whole number of periods, rounded to the nearest, with half a dash at each end.
pub fn fitted_dash_pattern(length: f64, pattern: &[f64]) -> Option<(Vec<f64>, f64)> {
    let fitted = canvas_pure::strokes::fitted_dash_pattern(length, pattern)?;
    Some((fitted.intervals, fitted.offset))
}

/// `sideDashSpans(length, pattern)` (`sides.ts:180`) from `shared/canvas-pure`: where one side's
/// dashes fall along it.
pub fn side_dash_spans(length: f64, pattern: &[f64]) -> Vec<(f64, f64)> {
    canvas_pure::strokes::side_dash_spans(length, pattern)
}

/// `hasFlatDashes(node, stroke)` (`sides.ts:203`): flat ends on corners without smoothing.
fn has_flat_dashes(node: &SceneNode, stroke: &Stroke) -> bool {
    !node_has_smooth_corners(node) && stroke_cap(node, stroke).as_ref() == Some(&StrokeCap::None)
}

/// `strokeDashesByOutline(node, stroke)` (`sides.ts:212`): whether Figma's dash layout applies.
pub fn stroke_dashes_by_outline(node: &SceneNode, stroke: &Stroke) -> bool {
    if !has_flat_dashes(node, stroke) {
        return false;
    }
    let rounded = fitted_corner_radii(node).iter().any(|radius| *radius > 0.0);
    rounded || stroke_join(node, stroke).as_ref() == Some(&StrokeJoin::Miter)
}

/// A dashed rectangle stroke: the node, its alignment and side weights, and the corners Skia
/// draws.
struct DashedRect<'a> {
    node: &'a SceneNode,
    align: SceneNodeStrokeAlign,
    weights: SideWeights,
    pattern: Vec<f64>,
    radii: SideWeights,
}

/// `drawDashedRectStroke(r, canvas, node, stroke, weights, pattern)` (`sides.ts:233`).
pub fn draw_dashed_rect_stroke(
    state: &mut SkiaState,
    canvas: &Canvas,
    node: &SceneNode,
    stroke: &Stroke,
    weights: SideWeights,
    pattern: &[f64],
) {
    // Skia draws a stroke of width 0 as a hairline, so a ring without weight draws nothing.
    if weights.iter().all(|weight| *weight <= 0.0) {
        return;
    }
    let dashed = DashedRect {
        node,
        align: stroke.align,
        weights,
        pattern: pattern.to_vec(),
        radii: fitted_corner_radii(node),
    };
    let inset = weights[0] * (1.0 - stroke_align_share(&dashed.align));
    let even = weights.iter().all(|weight| *weight == weights[0]);
    state.paints.stroke.set_path_effect(None);
    draw_dash_rects(state, canvas, &dashed);
    if even
        && dashed
            .radii
            .iter()
            .all(|radius| *radius == 0.0 || *radius >= inset)
    {
        draw_dashed_arcs(state, canvas, &dashed);
    } else {
        draw_clipped_corner_dashes(state, canvas, &dashed);
    }
}

/// `drawDashRects(r, canvas, dashed)` (`sides.ts:262`): the dashes along the straight sides, and
/// the squares of sharp corners between stroked sides, as one path.
fn draw_dash_rects(state: &mut SkiaState, canvas: &Canvas, dashed: &DashedRect<'_>) {
    let node = dashed.node;
    let align = &dashed.align;
    let weights = dashed.weights;
    let pattern = &dashed.pattern;
    let [tl, tr, br, bl] = dashed.radii;
    let share = stroke_align_share(align);
    let w = num(&node.width);
    let h = num(&node.height);
    let [top, right, bottom, left] = weights;
    let out = |weight: f64| weight * share;
    let into = |weight: f64| weight * (1.0 - share);
    let mut builder = PathBuilder::new();
    let rect = |l: f64, t: f64, rr: f64, b: f64, builder: &mut PathBuilder| {
        builder.add_rect(
            Rect::new(l as f32, t as f32, rr as f32, b as f32),
            None,
            None,
        );
    };
    // Each side: its weight, the length between its corners, and the rectangle of one dash.
    let sides: [(f64, f64); 4] = [
        (top, w - tl - tr),
        (bottom, w - bl - br),
        (left, h - tl - bl),
        (right, h - tr - br),
    ];
    for (index, (weight, length)) in sides.iter().enumerate() {
        if *weight <= 0.0 {
            continue;
        }
        for (start, end) in side_dash_spans(*length, pattern) {
            match index {
                0 => rect(tl + start, -out(top), tl + end, into(top), &mut builder),
                1 => rect(
                    bl + start,
                    h - into(bottom),
                    bl + end,
                    h + out(bottom),
                    &mut builder,
                ),
                2 => rect(-out(left), tl + start, into(left), tl + end, &mut builder),
                _ => rect(
                    w - into(right),
                    tr + start,
                    w + out(right),
                    tr + end,
                    &mut builder,
                ),
            }
        }
    }
    // Each sharp corner between two stroked sides: its square, outside the shape.
    let corners: [(f64, f64, f64); 4] = [
        (tl, top, left),
        (tr, top, right),
        (br, bottom, right),
        (bl, bottom, left),
    ];
    for (index, (radius, a, b)) in corners.iter().enumerate() {
        if *radius != 0.0 || *a <= 0.0 || *b <= 0.0 {
            continue;
        }
        match index {
            0 => rect(-out(left), -out(top), 0.0, 0.0, &mut builder),
            1 => rect(w, -out(top), w + out(right), 0.0, &mut builder),
            2 => rect(w, h, w + out(right), h + out(bottom), &mut builder),
            _ => rect(-out(left), h, 0.0, h + out(bottom), &mut builder),
        }
    }
    let path = builder.detach();
    // An outer corner grown by its narrower side starts curving before the shape's corner does.
    let rounded = tl > 0.0 || tr > 0.0 || br > 0.0 || bl > 0.0;
    state.paints.stroke.set_style(Style::Fill);
    canvas.save();
    if rounded {
        let (outer, _) = side_stroke_rrects(node, align, 0.0, weights);
        canvas.clip_rrect(outer, ClipOp::Intersect, true);
    }
    canvas.draw_path(&path, &state.paints.stroke);
    canvas.restore();
    state.paints.stroke.set_style(Style::Stroke);
}

/// `drawDashedArcs(r, canvas, dashed)` (`sides.ts:327`): the dashes around rounded corners of a
/// stroke with one weight, as arcs with flat ends.
fn draw_dashed_arcs(state: &mut SkiaState, canvas: &Canvas, dashed: &DashedRect<'_>) {
    let node = dashed.node;
    let align = &dashed.align;
    let pattern = &dashed.pattern;
    let weight = dashed.weights[0];
    let [tl, tr, br, bl] = dashed.radii;
    let w = num(&node.width);
    let h = num(&node.height);
    // The stroke's centre line runs this far outside the shape's edge.
    let shift = weight * (stroke_align_share(align) - 0.5);
    state.paints.stroke.set_stroke_width(weight as f32);
    state.paints.stroke.set_stroke_cap(Cap::Butt);
    let arc = std::f64::consts::FRAC_PI_2;
    let corner = |state: &mut SkiaState,
                  canvas: &Canvas,
                  radius: f64,
                  cx: f64,
                  cy: f64,
                  start_angle: f64| {
        if radius <= 0.0 {
            return;
        }
        let arc = arc * radius;
        let line = radius + shift;
        let oval = Rect::new(
            (cx - line) as f32,
            (cy - line) as f32,
            (cx + line) as f32,
            (cy + line) as f32,
        );
        for (start, end) in side_dash_spans(arc, pattern) {
            canvas.draw_arc(
                oval,
                (start_angle + (start / arc) * 90.0) as f32,
                ((end - start) / arc * 90.0) as f32,
                false,
                &state.paints.stroke,
            );
        }
    };
    corner(state, canvas, tl, tl, tl, 180.0);
    corner(state, canvas, tr, w - tr, tr, 270.0);
    corner(state, canvas, br, w - br, h - br, 0.0);
    corner(state, canvas, bl, bl, h - bl, 90.0);
}

/// `drawClippedCornerDashes(r, canvas, dashed)` (`sides.ts:359`): the dashes around rounded
/// corners of any other ring, as the ring clipped to each corner's box and to a wedge for every
/// dash along its arc.
fn draw_clipped_corner_dashes(state: &mut SkiaState, canvas: &Canvas, dashed: &DashedRect<'_>) {
    let node = dashed.node;
    let align = &dashed.align;
    let weights = dashed.weights;
    let pattern = &dashed.pattern;
    let radii = dashed.radii;
    let w = num(&node.width);
    let h = num(&node.height);
    let share = stroke_align_share(align);
    let [top, right, bottom, left] = weights.map(|weight| weight * share);
    let [tl, tr, br, bl] = radii;
    let (outer, inner) = side_stroke_rrects(node, align, 0.0, weights);
    state.paints.stroke.set_style(Style::Fill);
    let corner = |state: &mut SkiaState,
                  canvas: &Canvas,
                  radius: f64,
                  cx: f64,
                  cy: f64,
                  start_angle: f64,
                  box_: Rect| {
        if radius <= 0.0 {
            return;
        }
        // Far enough that a chord across a wedge clears the corner's whole box.
        let far = 2.0 * (radius + js_max(js_max(top, right), js_max(bottom, left))) + 2.0;
        let mut builder = PathBuilder::new();
        let arc = std::f64::consts::FRAC_PI_2 * radius;
        for (start, end) in side_dash_spans(arc, pattern) {
            let from = start_angle + (start / arc) * 90.0;
            let to = start_angle + (end / arc) * 90.0;
            let steps = js_max(1.0, ((to - from) / WEDGE_STEP).ceil()) as usize;
            let mut points = vec![Vector::new(cx as f32, cy as f32)];
            for step in 0..=steps {
                let angle = ((from + ((to - from) * step as f64) / steps as f64)
                    * std::f64::consts::PI)
                    / 180.0;
                points.push(Vector::new(
                    (cx + far * cos(angle)) as f32,
                    (cy + far * sin(angle)) as f32,
                ));
            }
            builder.add_polygon(&points, true);
        }
        let wedges = builder.detach();
        canvas.save();
        canvas.clip_rect(box_, ClipOp::Intersect, true);
        canvas.clip_path(&wedges, ClipOp::Intersect, true);
        if let Some(inner) = &inner {
            canvas.draw_drrect(outer, inner, &state.paints.stroke);
        } else {
            canvas.draw_rrect(outer, &state.paints.stroke);
        }
        canvas.restore();
    };
    corner(
        state,
        canvas,
        tl,
        tl,
        tl,
        180.0,
        Rect::new((-left) as f32, (-top) as f32, tl as f32, tl as f32),
    );
    corner(
        state,
        canvas,
        tr,
        w - tr,
        tr,
        270.0,
        Rect::new(
            (w - tr) as f32,
            (-top) as f32,
            (w + right) as f32,
            tr as f32,
        ),
    );
    corner(
        state,
        canvas,
        br,
        w - br,
        h - br,
        0.0,
        Rect::new(
            (w - br) as f32,
            (h - br) as f32,
            (w + right) as f32,
            (h + bottom) as f32,
        ),
    );
    corner(
        state,
        canvas,
        bl,
        bl,
        h - bl,
        90.0,
        Rect::new(
            (-left) as f32,
            (h - bl) as f32,
            bl as f32,
            (h + bottom) as f32,
        ),
    );
    state.paints.stroke.set_style(Style::Stroke);
}

/// `fittedCornerRadii(node)` (`sides.ts:397`): radii as Skia draws them, scaled down together when
/// two corners overflow a side.
fn fitted_corner_radii(node: &SceneNode) -> SideWeights {
    let [tl, tr, br, bl] = corner_radii(node);
    let fit = |length: f64, a: f64, b: f64| {
        if a + b > length {
            length / (a + b)
        } else {
            1.0
        }
    };
    let scale = js_min(
        js_min(fit(num(&node.width), tl, tr), fit(num(&node.width), bl, br)),
        js_min(
            fit(num(&node.height), tl, bl),
            fit(num(&node.height), tr, br),
        ),
    );
    [tl * scale, tr * scale, br * scale, bl * scale]
}

/// `drawDashedSideLines(r, canvas, node, align)` (`sides.ts:410`): straight dashed lines along
/// each side, with the stroke paint's own dash effect and caps.
fn draw_dashed_side_lines(
    state: &mut SkiaState,
    canvas: &Canvas,
    node: &SceneNode,
    align: &SceneNodeStrokeAlign,
) {
    let w = num(&node.width);
    let h = num(&node.height);
    let inside = matches!(align, SceneNodeStrokeAlign::Inside);
    let outside = matches!(align, SceneNodeStrokeAlign::Outside);

    let tw = num(&node.border_top_weight);
    if tw > 0.0 {
        let y = if inside {
            tw / 2.0
        } else if outside {
            -tw / 2.0
        } else {
            0.0
        };
        state.paints.stroke.set_stroke_width(tw as f32);
        canvas.draw_line(
            Vector::new(0.0, y as f32),
            Vector::new(w as f32, y as f32),
            &state.paints.stroke,
        );
    }
    let rw = num(&node.border_right_weight);
    if rw > 0.0 {
        let x = if inside {
            w - rw / 2.0
        } else if outside {
            w + rw / 2.0
        } else {
            w
        };
        state.paints.stroke.set_stroke_width(rw as f32);
        canvas.draw_line(
            Vector::new(x as f32, 0.0),
            Vector::new(x as f32, h as f32),
            &state.paints.stroke,
        );
    }
    let bw = num(&node.border_bottom_weight);
    if bw > 0.0 {
        let y = if inside {
            h - bw / 2.0
        } else if outside {
            h + bw / 2.0
        } else {
            h
        };
        state.paints.stroke.set_stroke_width(bw as f32);
        canvas.draw_line(
            Vector::new(0.0, y as f32),
            Vector::new(w as f32, y as f32),
            &state.paints.stroke,
        );
    }
    let lw = num(&node.border_left_weight);
    if lw > 0.0 {
        let x = if inside {
            lw / 2.0
        } else if outside {
            -lw / 2.0
        } else {
            0.0
        };
        state.paints.stroke.set_stroke_width(lw as f32);
        canvas.draw_line(
            Vector::new(x as f32, 0.0),
            Vector::new(x as f32, h as f32),
            &state.paints.stroke,
        );
    }
}

/// The dash effect `dash` asks for, at `phase`, or none for an empty pattern.
pub fn dash_effect(dash: &[f64], phase: f64) -> Option<PathEffect> {
    if dash.is_empty() {
        return None;
    }
    let intervals: Vec<f32> = dash.iter().map(|size| *size as f32).collect();
    PathEffect::dash(&intervals, phase as f32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_dash_pattern_with_a_whole_number_of_periods_keeps_half_a_dash_at_each_end() {
        let (intervals, offset) = fitted_dash_pattern(100.0, &[6.0, 4.0]).expect("a pattern");
        assert_eq!(intervals, vec![6.0, 4.0]);
        assert_eq!(offset, 3.0);
    }

    #[test]
    fn a_pattern_squeezes_into_the_length() {
        let (intervals, _) = fitted_dash_pattern(25.0, &[6.0, 4.0]).expect("a pattern");
        let period: f64 = intervals.iter().sum();
        // Three periods round 25/10 up from 2.5, each scaled to a third of the length.
        assert!((period - 25.0 / 3.0).abs() < 1e-9);
    }

    #[test]
    fn spans_alternate_dashes_and_gaps() {
        let spans = side_dash_spans(20.0, &[4.0, 4.0]);
        // Three periods of 24 fill 20, so one 4-unit dash is 10/3 long, half of it before the
        // start.
        let interval = 4.0 * 20.0 / 24.0;
        let half = interval / 2.0;
        let expected = [
            (0.0, half),
            (2.0 * interval - half, 3.0 * interval - half),
            (4.0 * interval - half, 5.0 * interval - half),
            (6.0 * interval - half, 20.0),
        ];
        assert_eq!(spans.len(), expected.len());
        for (span, want) in spans.iter().zip(expected) {
            assert!((span.0 - want.0).abs() < 1e-9, "{span:?} against {want:?}");
            assert!((span.1 - want.1).abs() < 1e-9, "{span:?} against {want:?}");
        }
    }

    #[test]
    fn a_length_without_a_period_is_one_span() {
        assert_eq!(side_dash_spans(10.0, &[0.0, 0.0]), vec![(0.0, 10.0)]);
        assert_eq!(side_dash_spans(0.0, &[2.0]), vec![(0.0, 0.0)]);
    }

    #[test]
    fn the_align_share_is_the_part_outside_the_shape() {
        assert_eq!(stroke_align_share(&SceneNodeStrokeAlign::Inside), 0.0);
        assert_eq!(stroke_align_share(&SceneNodeStrokeAlign::Center), 0.5);
        assert_eq!(stroke_align_share(&SceneNodeStrokeAlign::Outside), 1.0);
    }
}
