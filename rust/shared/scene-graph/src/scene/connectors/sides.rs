//! `connectors/sides.ts` and `connectors/gaps.ts`: the sides a route leaves and enters by, and
//! how far its ends stop short of their layers.

use ferrigura_jsmath::node::hypot;

use super::pieces::Pt;
use super::pieces::{EPSILON, v};
use crate::scene::coordinate::Bounds;
use crate::types::{ConnectorMagnet, StrokeCap};

/// `ConnectorSide`, in `SIDES` order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Top,
    Right,
    Bottom,
    Left,
}

pub const SIDES: [Side; 4] = [Side::Top, Side::Right, Side::Bottom, Side::Left];

impl Side {
    pub fn index(self) -> usize {
        match self {
            Side::Top => 0,
            Side::Right => 1,
            Side::Bottom => 2,
            Side::Left => 3,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Side::Top => "TOP",
            Side::Right => "RIGHT",
            Side::Bottom => "BOTTOM",
            Side::Left => "LEFT",
        }
    }

    /// `OUTWARD[side]`.
    pub fn outward(self) -> Pt {
        match self {
            Side::Top => v(0.0, -1.0),
            Side::Right => v(1.0, 0.0),
            Side::Bottom => v(0.0, 1.0),
            Side::Left => v(-1.0, 0.0),
        }
    }

    /// `opposite(side)`.
    pub fn opposite(self) -> Side {
        SIDES[(self.index() + 2) % 4]
    }
}

/// One end as the router sees it (`ConnectorRouteEnd`).
#[derive(Clone, Debug)]
pub struct RouteEnd {
    pub r#box: Option<Bounds>,
    pub point: Pt,
    pub magnet: ConnectorMagnet,
    /// `None` when the connector's cap is `undefined`.
    pub cap: Option<StrokeCap>,
    pub outline: f64,
}

pub fn side_midpoint(b: &Bounds, side: Side) -> Pt {
    let o = side.outward();
    v(
        b.x + (b.width * (o.x + 1.0)) / 2.0,
        b.y + (b.height * (o.y + 1.0)) / 2.0,
    )
}

/// `sidesFor(magnet)`.
pub fn sides_for(magnet: ConnectorMagnet) -> Vec<Side> {
    match magnet {
        ConnectorMagnet::AutoHorizontal => vec![Side::Right, Side::Left],
        ConnectorMagnet::Top => vec![Side::Top],
        ConnectorMagnet::Right => vec![Side::Right],
        ConnectorMagnet::Bottom => vec![Side::Bottom],
        ConnectorMagnet::Left => vec![Side::Left],
        _ => SIDES.to_vec(),
    }
}

/// `attachment(end, side)`.
pub fn attachment(end: &RouteEnd, side: Side) -> Pt {
    match &end.r#box {
        Some(b) => side_midpoint(b, side),
        None => end.point,
    }
}

fn free_side(point: Pt, from: Pt) -> Side {
    let dx = point.x - from.x;
    let dy = point.y - from.y;
    if dx.abs() >= dy.abs() {
        return if dx >= 0.0 { Side::Left } else { Side::Right };
    }
    if dy >= 0.0 { Side::Top } else { Side::Bottom }
}

fn anchors_of(end: &RouteEnd) -> Vec<(Side, Pt)> {
    match &end.r#box {
        None => SIDES.iter().map(|s| (*s, end.point)).collect(),
        Some(b) => sides_for(end.magnet)
            .into_iter()
            .map(|s| (s, side_midpoint(b, s)))
            .collect(),
    }
}

/// `connectorSides(start, end)`.
pub fn connector_sides(start: &RouteEnd, end: &RouteEnd) -> (Side, Side) {
    if start.r#box.is_none() && end.r#box.is_none() {
        let side = free_side(end.point, start.point);
        return (side.opposite(), side);
    }
    let mut best_distance = f64::INFINITY;
    let mut best = (Side::Top, Side::Top);
    let mut from = start.point;
    let mut to = end.point;
    for (sa, a) in anchors_of(start) {
        for (sb, b) in anchors_of(end) {
            let distance = hypot(b.x - a.x, b.y - a.y);
            if distance >= best_distance - EPSILON {
                continue;
            }
            best_distance = distance;
            best = (sa, sb);
            from = a;
            to = b;
        }
    }
    let (start_side, end_side) = best;
    if start.r#box.is_none() {
        return (free_side(from, to), end_side);
    }
    if end.r#box.is_none() {
        return (start_side, free_side(to, from));
    }
    (start_side, end_side)
}

type GapTable = &'static [(f64, f64)];

const ROUND_GAP: GapTable = &[(1.0, 3.0), (2.0, 3.5), (4.0, 6.0), (8.0, 10.5)];
const ARROW_LINES_GAP: GapTable = &[(1.0, 3.0), (2.0, 3.5), (4.0, 6.5), (8.0, 10.5)];
const TRIANGLE_GAP: GapTable = &[(1.0, 3.0), (4.0, 4.5), (8.0, 6.5)];
const ON_EDGE: GapTable = &[(1.0, 0.0)];

/// `CAP_GAPS[cap][at]`.
fn cap_gaps(cap: StrokeCap, start: bool) -> GapTable {
    match cap {
        StrokeCap::None | StrokeCap::Round | StrokeCap::Square => ROUND_GAP,
        StrokeCap::ArrowLines => ARROW_LINES_GAP,
        StrokeCap::ArrowEquilateral if start => &[(1.0, 3.25)],
        StrokeCap::ArrowEquilateral => &[(1.0, 2.75), (4.0, 3.34), (8.0, 3.39)],
        StrokeCap::TriangleFilled => TRIANGLE_GAP,
        StrokeCap::DiamondFilled | StrokeCap::CircleFilled => ON_EDGE,
    }
}

fn interpolate(table: GapTable, x: f64) -> f64 {
    let (first_x, first_y) = table[0];
    if x <= first_x {
        return first_y;
    }
    for i in 1..table.len() {
        let (x1, y1) = table[i];
        if x <= x1 {
            let (x0, y0) = table[i - 1];
            return y0 + ((y1 - y0) * (x - x0)) / (x1 - x0);
        }
    }
    table[table.len() - 1].1
}

/// `connectorEndGap(end, strokeWeight, at)`.
pub fn connector_end_gap(end: &RouteEnd, stroke_weight: f64, start: bool) -> Result<f64, String> {
    let Some(cap) = end.cap else {
        let at = if start { "start" } else { "end" };
        return Err(format!(
            "TypeError: Cannot read properties of undefined (reading '{at}')"
        ));
    };
    let gap = interpolate(cap_gaps(cap, start), stroke_weight);
    Ok(if gap > 0.0 { gap + end.outline } else { 0.0 })
}
