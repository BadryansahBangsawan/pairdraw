//! `makeLineStrokeOutline` (`canvas/strokes/line.ts:84`): the outline of a LINE's stroke as
//! booleans and Flatten take it, its shaft, its caps and its arrow heads.

use ferrigura_jsmath::hypot;
use scene_graph::scene::geometry::arrow_caps::{
    SHAFT_TRIM, arrow_lines_wings, circle_cap_radius, diamond_cap_points, equilateral_arrow_points,
    line_stroke_ends, triangle_cap_points,
};
use scene_graph::types::{SceneNode, StrokeCap};
use skia_safe::{Path, PathBuilder, Point, paint};

use crate::{StrokeOptions, cap_entity, stroke_outline};

type End = (f64, f64);

fn point((x, y): End) -> Point {
    Point::new(x as f32, y as f32)
}

fn polyline(points: &[End]) -> PathBuilder {
    let mut builder = PathBuilder::default();
    for (index, at) in points.iter().enumerate() {
        if index == 0 {
            builder.move_to(point(*at));
        } else {
            builder.line_to(point(*at));
        }
    }
    builder
}

/// `makeLineStrokeOutline(r, node)`: the outline of a LINE's first visible stroke, without dashes.
pub fn line_stroke_outline(node: &SceneNode) -> Option<Path> {
    let stroke = node
        .strokes
        .value()
        .and_then(|strokes| strokes.iter().find(|stroke| stroke.visible));
    let weight = stroke.map_or(1.0, |stroke| stroke.weight);
    let cap = stroke
        .and_then(|stroke| stroke.cap.value().copied())
        .or(node.stroke_cap.value().copied());
    let plain = matches!(
        cap,
        None | Some(StrokeCap::None | StrokeCap::ArrowEquilateral)
    );
    let (start, end) = line_stroke_ends(
        node.width.value().copied().unwrap_or(0.0),
        node.height.value().copied().unwrap_or(0.0),
        weight,
        plain,
    );
    let (from, to) = trimmed_shaft(start, end, cap, weight);
    let shaft = stroke_outline(
        &polyline(&[from, to]).detach(),
        &StrokeOptions {
            width: weight as f32,
            cap: cap_entity(cap),
            ..StrokeOptions::default()
        },
    )?;
    let mut builder = PathBuilder::default();
    builder.add_path(&shaft, None);
    // `collectArrowEndpoints`: a head at each end, pointing away from the other; a line with no
    // length has no direction, and no head.
    if start != end {
        for (at, other) in [(start, end), (end, start)] {
            let angle = (at.1 - other.1).atan2(at.0 - other.0);
            if let Some(head) = cap.and_then(|cap| arrow_head_path(at, angle, cap, weight)) {
                builder.add_path(&head, None);
            }
        }
    }
    Some(builder.detach())
}

/// `trimArrowShafts` for a one-segment line: each end pulled back from its triangle or equilateral
/// head, the start first.
fn trimmed_shaft(start: End, end: End, cap: Option<StrokeCap>, weight: f64) -> (End, End) {
    if !matches!(
        cap,
        Some(StrokeCap::TriangleFilled | StrokeCap::ArrowEquilateral)
    ) {
        return (start, end);
    }
    let distance = SHAFT_TRIM * weight;
    let pulled_back = |from: End, to: End| -> End {
        let length = hypot(to.0 - from.0, to.1 - from.1);
        if length <= distance {
            return to;
        }
        let keep = (length - distance) / length;
        (
            from.0 + (to.0 - from.0) * keep,
            from.1 + (to.1 - from.1) * keep,
        )
    };
    let start = pulled_back(end, start);
    (start, pulled_back(start, end))
}

/// `arrowHeadPath(r, endpoint, weight)` (`canvas/strokes.ts:142`): the filled outline of the head
/// at an end, or `None` for a cap that draws none. A line arrow's wings are one stroked path, so
/// they meet in a round join.
fn arrow_head_path((x, y): End, angle: f64, cap: StrokeCap, weight: f64) -> Option<Path> {
    let polygon = |points: &[End]| {
        let mut builder = polyline(points);
        builder.close();
        Some(builder.detach())
    };
    match cap {
        StrokeCap::ArrowLines => {
            let [first, second] = arrow_lines_wings(x, y, angle, weight);
            stroke_outline(
                &polyline(&[first, (x, y), second]).detach(),
                &StrokeOptions {
                    width: weight as f32,
                    cap: paint::Cap::Round,
                    join: paint::Join::Round,
                    ..StrokeOptions::default()
                },
            )
        }
        StrokeCap::CircleFilled => {
            let mut builder = PathBuilder::default();
            builder.add_circle(point((x, y)), circle_cap_radius(weight) as f32, None);
            Some(builder.detach())
        }
        StrokeCap::ArrowEquilateral => polygon(&equilateral_arrow_points(x, y, angle, weight)),
        StrokeCap::TriangleFilled => polygon(&triangle_cap_points(x, y, angle, weight)),
        StrokeCap::DiamondFilled => polygon(&diamond_cap_points(x, y, angle, weight)),
        _ => None,
    }
}
