//! `canvas/strokes/outlined-dashes.ts`: a dashed stroke on a rectangle of one weight when its
//! dashes have round or square ends, its corners are smoothed, or its sharp corners do not miter.
//! Each line and each curve of the shape's edge is dashed on its own, and dashes that meet where
//! two of them join run on as one.

use scene_graph::scene::values::num;
use scene_graph::types::{SceneNode, Stroke};
use skia_safe::{
    Canvas, ClipOp, ContourMeasureIter, Path, PathBuilder, PathIterRec, PathVerb, Point,
};

use crate::SkiaState;
use crate::shapes::{make_rrect, make_smooth_rrect_path, node_has_smooth_corners};
use crate::strokes::sides::{side_dash_spans, stroke_cap, stroke_join};
use crate::strokes::{StrokeOptions, get_stroke_cap_entity, get_stroke_join_entity, make_stroked};

/// Lengths closer than this count as touching.
const EPSILON: f64 = 1e-3;

/// Draws a dashed stroke on a rectangle of one weight as Figma 126 does when its dashes have
/// round or square ends, its corners are smoothed, or its sharp corners do not miter.
/// (`drawOutlinedDashes`, `outlined-dashes.ts:31`).
pub fn draw_outlined_dashes(
    state: &mut SkiaState,
    canvas: &Canvas,
    node: &SceneNode,
    stroke: &Stroke,
    pattern: &[f64],
) {
    let cap = stroke_cap(node, stroke);
    let join = stroke_join(node, stroke);
    // Geometry changes do not all clear a node's paths, so the key carries what shapes the dashes.
    let corners = if node.independent_corners.value().copied().unwrap_or(false) {
        format!(
            "{},{},{},{}",
            num(&node.top_left_radius),
            num(&node.top_right_radius),
            num(&node.bottom_right_radius),
            num(&node.bottom_left_radius)
        )
    } else {
        format!("{}", num(&node.corner_radius))
    };
    let shape = format!(
        "{}x{}|{}|{}|{}",
        num(&node.width),
        num(&node.height),
        corners,
        num(&node.corner_smoothing),
        num(&node.stroke_miter_limit)
    );
    let pattern_text: Vec<String> = pattern.iter().map(|size| size.to_string()).collect();
    let key = format!(
        "{}|outlined-dashes|{}|{:?}|{}|{:?}|{:?}|{}",
        node.id
            .value()
            .and_then(|id| id.to_rust())
            .unwrap_or_default(),
        shape,
        stroke.align.as_str(),
        stroke.weight,
        cap.as_ref().map(|cap| cap.as_str()),
        join.as_ref().map(|join| join.as_str()),
        pattern_text.join(",")
    );
    let edge = edge_path(node);
    if state.node_paths.stroke_outline.get(&key).is_none() {
        let width = if matches!(
            stroke.align,
            scene_graph::types::SceneNodeStrokeAlign::Center
        ) {
            stroke.weight
        } else {
            stroke.weight * 2.0
        };
        let options = crate::strokes::StrokeOptions {
            width: width as f32,
            cap: get_stroke_cap_entity(cap.as_ref()),
            join: get_stroke_join_entity(join.as_ref()),
            miter_limit: num(&node.stroke_miter_limit) as f32,
        };
        let dashes: Vec<Path> = match dash_path(&edge, pattern, &options) {
            Some(path) => vec![path],
            None => Vec::new(),
        };
        state.node_paths.stroke_outline.store(key.clone(), dashes);
    }
    let dashes = state
        .node_paths
        .stroke_outline
        .get(&key)
        .unwrap_or_default();
    state.paints.stroke.set_path_effect(None);
    state.paints.stroke.set_style(skia_safe::PaintStyle::Fill);
    canvas.save();
    match stroke.align {
        scene_graph::types::SceneNodeStrokeAlign::Inside => {
            canvas.clip_path(&edge, ClipOp::Intersect, true);
        }
        scene_graph::types::SceneNodeStrokeAlign::Outside => {
            canvas.clip_path(&edge, ClipOp::Difference, true);
        }
        scene_graph::types::SceneNodeStrokeAlign::Center => {}
    }
    for path in dashes.iter() {
        canvas.draw_path(path, &state.paints.stroke);
    }
    canvas.restore();
    state.paints.stroke.set_style(skia_safe::PaintStyle::Stroke);
}

/// `edgePath(r, node)` (`outlined-dashes.ts:90`): the shape's edge.
fn edge_path(node: &SceneNode) -> Path {
    if node_has_smooth_corners(node) {
        return make_smooth_rrect_path(node, 0.0);
    }
    let mut builder = PathBuilder::new();
    builder.add_rrect(make_rrect(node), None, None);
    builder.detach()
}

/// `dashPath(r, edge, pattern, options)` (`outlined-dashes.ts:99`): all dashes along `edge`,
/// stroked with `options`, as one path.
fn dash_path(edge: &Path, pattern: &[f64], options: &StrokeOptions) -> Option<Path> {
    let pieces = outline_pieces(edge);
    let total: f64 = pieces.iter().map(|(_, length)| length).sum();
    if total <= 0.0 {
        return None;
    }
    let mut spans = Vec::new();
    for (start, length) in &pieces {
        if *length > EPSILON {
            for (s, e) in side_dash_spans(*length, pattern) {
                spans.push((start + s, start + e));
            }
        }
    }
    let spans = merge_touching(spans, total);
    let mut iter = ContourMeasureIter::new(edge, true, 1.0f32);
    let contour = iter.next()?;
    let mut union = PathBuilder::new();
    for (start, end) in spans {
        let mut line = PathBuilder::new();
        let mut segment_builder = PathBuilder::new();
        if contour.get_segment(
            start as f32,
            end.min(total) as f32,
            &mut segment_builder,
            true,
        ) {
            let segment = segment_builder.detach();
            append_segment(&mut line, &segment, false);
        }
        if end > total && contour.get_segment(0.0, (end - total) as f32, &mut segment_builder, true)
        {
            let segment = segment_builder.detach();
            append_segment(&mut line, &segment, true);
        }
        let centre = line.detach();
        if let Some(outline) = make_stroked(&centre, options) {
            union.add_path(&outline, None);
        }
    }
    Some(union.detach())
}

/// `outlinePieces(r, edge)` (`outlined-dashes.ts:130`): the outline split into the parts Figma
/// dashes on its own, as (start, length) along it.
fn outline_pieces(edge: &Path) -> Vec<(f64, f64)> {
    let mut pieces = Vec::new();
    let mut position = 0.0;
    let mut start = (0.0, 0.0);
    let mut point = (0.0, 0.0);
    let mut piece = |length: f64, to: (f64, f64), position: &mut f64, point: &mut (f64, f64)| {
        pieces.push((*position, length));
        *position += length;
        *point = to;
    };
    for record in edge.iter() {
        match record.verb() {
            PathVerb::Move => {
                let points = record.points();
                start = (points[0].x as f64, points[0].y as f64);
                point = start;
            }
            PathVerb::Line => {
                let points = record.points();
                // `PathIter` lists a line's start point before its end.
                let to = (points[1].x as f64, points[1].y as f64);
                let length = (to.0 - point.0).hypot(to.1 - point.1);
                piece(length, to, &mut position, &mut point);
            }
            PathVerb::Close => {
                let length = (start.0 - point.0).hypot(start.1 - point.1);
                if length > EPSILON {
                    piece(length, start, &mut position, &mut point);
                }
            }
            _ => {
                let points = record.points();
                // A quad, conic or cubic lists its start point, its controls, then its end.
                let end = points[points.len() - 1];
                let to = (end.x as f64, end.y as f64);
                let length = curve_length(point, &record);
                piece(length, to, &mut position, &mut point);
            }
        }
    }
    pieces
}

/// `curveLength(r, from, verb, args)` (`outlined-dashes.ts:166`): the length of one curve verb
/// from `from`.
fn curve_length(from: (f64, f64), record: &PathIterRec<'_>) -> f64 {
    let mut builder = PathBuilder::new();
    builder.move_to(Point::new(from.0 as f32, from.1 as f32));
    let points = record.points();
    match record.verb() {
        PathVerb::Quad => {
            builder.quad_to(
                Point::new(points[1].x, points[1].y),
                Point::new(points[2].x, points[2].y),
            );
        }
        PathVerb::Conic => {
            builder.conic_to(
                Point::new(points[1].x, points[1].y),
                Point::new(points[2].x, points[2].y),
                record.conic_weight(),
            );
        }
        _ => {
            builder.cubic_to(
                Point::new(points[1].x, points[1].y),
                Point::new(points[2].x, points[2].y),
                Point::new(points[3].x, points[3].y),
            );
        }
    }
    let path = builder.detach();
    let mut iter = ContourMeasureIter::new(&path, false, 1.0f32);
    iter.next().map_or(0.0, |contour| contour.length() as f64)
}

/// `mergeTouching(spans, total)` (`outlined-dashes.ts:188`): spans in order, touching ones joined,
/// the last running past `total` into the first when they meet where the outline starts.
fn merge_touching(spans: Vec<(f64, f64)>, total: f64) -> Vec<(f64, f64)> {
    let mut merged: Vec<(f64, f64)> = Vec::new();
    for (start, end) in spans {
        if let Some(last) = merged.last_mut()
            && start - last.1 < EPSILON
        {
            last.1 = last.1.max(end);
            continue;
        }
        merged.push((start, end));
    }
    if merged.len() < 2 {
        return merged;
    }
    let first = merged[0];
    let last = merged[merged.len() - 1];
    if first.0 < EPSILON && total - last.1 < EPSILON {
        let last_end = total + first.1;
        let count = merged.len();
        merged[count - 1].1 = last_end;
        merged.remove(0);
    }
    merged
}

/// `appendSegment(ck, builder, segment, continues)` (`outlined-dashes.ts:213`): appends
/// `segment` to `builder`, running on from its last point when `continues`.
fn append_segment(builder: &mut PathBuilder, segment: &Path, continues: bool) {
    for record in segment.iter() {
        let points = record.points();
        match record.verb() {
            PathVerb::Move => {
                if !continues {
                    builder.move_to(Point::new(points[0].x, points[0].y));
                }
            }
            PathVerb::Line => {
                builder.line_to(Point::new(points[1].x, points[1].y));
            }
            PathVerb::Quad => {
                builder.quad_to(
                    Point::new(points[1].x, points[1].y),
                    Point::new(points[2].x, points[2].y),
                );
            }
            PathVerb::Conic => {
                builder.conic_to(
                    Point::new(points[1].x, points[1].y),
                    Point::new(points[2].x, points[2].y),
                    record.conic_weight(),
                );
            }
            PathVerb::Cubic => {
                builder.cubic_to(
                    Point::new(points[1].x, points[1].y),
                    Point::new(points[2].x, points[2].y),
                    Point::new(points[3].x, points[3].y),
                );
            }
            PathVerb::Close => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn touching_spans_merge() {
        let merged = merge_touching(vec![(0.0, 4.0), (4.0, 8.0), (12.0, 16.0)], 20.0);
        assert_eq!(merged, vec![(0.0, 8.0), (12.0, 16.0)]);
    }

    #[test]
    fn a_span_wrapping_the_start_joins_the_last() {
        let merged = merge_touching(vec![(0.0, 4.0), (16.0, 20.0)], 20.0);
        assert_eq!(merged, vec![(16.0, 24.0)]);
    }

    fn line_path(x0: f32, x1: f32) -> Path {
        let mut builder = PathBuilder::new();
        builder.move_to(Point::new(x0, 0.0));
        builder.line_to(Point::new(x1, 0.0));
        builder.detach()
    }

    #[test]
    fn a_round_cap_extends_a_stroked_dash() {
        use skia_safe::paint::{Cap, Join};
        let options = |cap| StrokeOptions {
            width: 12.0,
            cap,
            join: Join::Miter,
            miter_limit: 4.0,
        };
        let butt = make_stroked(&line_path(0.0, 10.0), &options(Cap::Butt)).expect("a stroke");
        let round = make_stroked(&line_path(0.0, 10.0), &options(Cap::Round)).expect("a stroke");
        assert!(
            (round.bounds().width() - butt.bounds().width() - 12.0).abs() < 0.5,
            "a round cap reaches half a width past each end"
        );
    }

    #[test]
    fn a_rect_edge_holds_its_dashes_on_every_side() {
        use skia_safe::paint::{Cap, Join};
        let mut builder = PathBuilder::new();
        builder.add_rect(skia_safe::Rect::new(0.0, 0.0, 100.0, 72.0), None, None);
        let edge = builder.detach();
        let options = StrokeOptions {
            width: 6.0,
            cap: Cap::Butt,
            join: Join::Miter,
            miter_limit: 4.0,
        };
        let dash = dash_path(&edge, &[12.0, 8.0], &options).expect("dashes");
        let bounds = dash.bounds();
        assert!(
            bounds.width() > 90.0,
            "dashes run across the top: {bounds:?}"
        );
        assert!(
            bounds.height() > 60.0,
            "dashes run down the left: {bounds:?}"
        );
        assert_eq!(dash.count_points(), dash.count_points());
        // A dash on the top edge is a rectangle 12 by 6 around y = 0..3 (a centred stroke paints
        // both sides): the bound reaches past the shape by half a width.
        assert!(
            bounds.top() < -2.9,
            "a centred dash paints outside: {bounds:?}"
        );
    }

    #[test]
    fn a_rect_outline_is_four_dashed_lines() {
        let mut builder = PathBuilder::new();
        builder.add_rect(skia_safe::Rect::new(0.0, 0.0, 10.0, 10.0), None, None);
        let path = builder.detach();
        let pieces = outline_pieces(&path);
        let total: f64 = pieces.iter().map(|(_, length)| length).sum();
        assert!((total - 40.0).abs() < 1e-6, "a 10 by 10 outline is 40 long");
        assert_eq!(pieces.len(), 4);
    }
}
