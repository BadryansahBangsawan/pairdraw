//! `arrow-caps.ts`: how far arrow heads reach and the points they are drawn with, on plain
//! numbers. `rust/arrow-caps-rs` reads JavaScript values into these and gates them.

use std::f64::consts::PI;

use ferrigura_jsmath::node::{cos, hypot, sin};

use super::super::coordinate::{js_max, js_min};
use crate::types::{Field, Stroke, StrokeCap, VectorNetwork};

pub const ARROW_CAPS: [&str; 5] = [
    "ARROW_LINES",
    "ARROW_EQUILATERAL",
    "TRIANGLE_FILLED",
    "DIAMOND_FILLED",
    "CIRCLE_FILLED",
];
pub const TRIANGLE_HEAD_DEPTH: f64 = 5.0;
pub const CIRCLE_HEAD_RADIUS: f64 = 8.0 / 3.0;
pub const WING_LENGTH: f64 = 4.5;
pub const WING_SWEEP: f64 = PI / 4.0;
/// `SHAFT_TRIM` (arrow-caps.ts:43).
pub const SHAFT_TRIM: f64 = TRIANGLE_HEAD_DEPTH - 0.5;

/// `TRIANGLE_HEAD_HALF_WIDTH` (arrow-caps.ts:38).
pub fn half_width() -> f64 {
    5.0 / 3f64.sqrt()
}

/// `HEAD_REACH` (arrow-caps.ts:48).
pub fn head_reach() -> f64 {
    let reach = hypot(TRIANGLE_HEAD_DEPTH, half_width());
    js_max(js_max(WING_LENGTH + 0.5, reach), CIRCLE_HEAD_RADIUS)
}

/// `isArrowCap(cap)` (arrow-caps.ts:62) of a string.
pub fn is_arrow_cap(cap: &str) -> bool {
    ARROW_CAPS.contains(&cap)
}

/// `stroke.cap ?? fallbackCap`.
fn cap_of(cap: &Field<StrokeCap>, fallback: &Field<StrokeCap>) -> Option<StrokeCap> {
    cap.value().or(fallback.value()).copied()
}

/// `arrowCapOverflow(strokes, fallbackCap, network)` (arrow-caps.ts:71).
pub fn arrow_cap_overflow(
    strokes: &[Stroke],
    fallback_cap: &Field<StrokeCap>,
    network: Option<&VectorNetwork>,
) -> f64 {
    let network_has_arrow = network.is_some_and(|n| {
        n.vertices.iter().any(|v| {
            v.stroke_cap
                .value()
                .and_then(|c| c.to_rust())
                .is_some_and(|c| is_arrow_cap(&c))
        })
    });
    let mut overflow = 0.0;
    for stroke in strokes {
        if !stroke.visible {
            continue;
        }
        if network_has_arrow
            || cap_of(&stroke.cap, fallback_cap).is_some_and(|c| is_arrow_cap(c.as_str()))
        {
            overflow = js_max(overflow, head_reach() * stroke.weight);
        }
    }
    overflow
}

/// `headAxes(angle)` (arrow-caps.ts:181): the direction and its perpendicular.
pub fn head_axes(angle: f64) -> ((f64, f64), (f64, f64)) {
    let dir = (cos(angle), sin(angle));
    (dir, (-dir.1, dir.0))
}

/// `equilateralArrowPoints` (arrow-caps.ts:146).
pub fn equilateral_arrow_points(x: f64, y: f64, angle: f64, weight: f64) -> [(f64, f64); 3] {
    let (dir, perp) = head_axes(angle);
    let half = half_width() * weight;
    let base_x = x - TRIANGLE_HEAD_DEPTH * weight * dir.0;
    let base_y = y - TRIANGLE_HEAD_DEPTH * weight * dir.1;
    [
        (x, y),
        (base_x - half * perp.0, base_y - half * perp.1),
        (base_x + half * perp.0, base_y + half * perp.1),
    ]
}

/// `arrowLinesSegments` (arrow-caps.ts:164): each wing's far end; both start at the tip.
pub fn arrow_lines_wings(x: f64, y: f64, angle: f64, weight: f64) -> [(f64, f64); 2] {
    let wing_length = WING_LENGTH * weight;
    let wing = |a: f64| (x + wing_length * cos(a), y + wing_length * sin(a));
    [wing(angle + PI - WING_SWEEP), wing(angle + PI + WING_SWEEP)]
}

/// `triangleCapPoints` (arrow-caps.ts:188).
pub fn triangle_cap_points(x: f64, y: f64, angle: f64, weight: f64) -> [(f64, f64); 4] {
    let (dir, perp) = head_axes(angle);
    let back = (
        x - TRIANGLE_HEAD_DEPTH * weight * dir.0,
        y - TRIANGLE_HEAD_DEPTH * weight * dir.1,
    );
    let at = |p: (f64, f64), side: f64| (p.0 + side * perp.0, p.1 + side * perp.1);
    let half = half_width() * weight;
    [
        at(back, weight / 2.0),
        at((x, y), half),
        at((x, y), -half),
        at(back, -weight / 2.0),
    ]
}

/// `diamondCapPoints` (arrow-caps.ts:209).
pub fn diamond_cap_points(x: f64, y: f64, angle: f64, weight: f64) -> [(f64, f64); 4] {
    let (dir, perp) = head_axes(angle);
    let reach = half_width() * weight;
    [
        (x + reach * dir.0, y + reach * dir.1),
        (x + reach * perp.0, y + reach * perp.1),
        (x - reach * dir.0, y - reach * dir.1),
        (x - reach * perp.0, y - reach * perp.1),
    ]
}

/// `circleCapRadius` (arrow-caps.ts:225).
pub fn circle_cap_radius(weight: f64) -> f64 {
    CIRCLE_HEAD_RADIUS * weight
}

/// `lineStrokeEnds(width, height, weight, cap)` (arrow-caps.ts:340); `plain` is a cap that
/// insets nothing (`undefined`, `'NONE'` or `'ARROW_EQUILATERAL'`).
pub fn line_stroke_ends(
    width: f64,
    height: f64,
    weight: f64,
    plain: bool,
) -> ((f64, f64), (f64, f64)) {
    let length = hypot(width, height);
    if length == 0.0 {
        return ((0.0, 0.0), (0.0, 0.0));
    }
    let (ux, uy) = (width / length, height / length);
    let inset = if plain {
        0.0
    } else {
        js_min(weight, length) / 2.0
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

/// A cubic's four points.
pub type Cubic = [(f64, f64); 4];

/// `cubicAt` (arrow-caps.ts:263).
pub fn cubic_at([a, b, c, d]: &Cubic, t: f64) -> (f64, f64) {
    let u = 1.0 - t;
    let at = |a: f64, b: f64, c: f64, d: f64| {
        u * u * u * a + 3.0 * u * u * t * b + 3.0 * u * t * t * c + t * t * t * d
    };
    (at(a.0, b.0, c.0, d.0), at(a.1, b.1, c.1, d.1))
}

fn lerp(a: (f64, f64), b: (f64, f64), t: f64) -> (f64, f64) {
    (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t)
}

/// `cubicHead` (arrow-caps.ts:276).
pub fn cubic_head(&[a, b, c, d]: &Cubic, t: f64) -> Cubic {
    let (ab, bc, cd) = (lerp(a, b, t), lerp(b, c, t), lerp(c, d, t));
    let (abc, bcd) = (lerp(ab, bc, t), lerp(bc, cd, t));
    [a, ab, abc, lerp(abc, bcd, t)]
}
