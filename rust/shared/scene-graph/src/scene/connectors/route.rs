//! `connectors/route.ts` and the routes of `connectors/controls.ts`: a connector's line between
//! its two ends, straight, curved, or elbowed, and as dragged.

use ferrigura_jsmath::node::hypot;

use super::elbow::{ELBOW_STUB, elbow_route, simplify};
use super::pieces::{EPSILON, Piece, ZERO, along, exit_point, straight_pieces, v};
use super::sides::{
    RouteEnd, Side, attachment, connector_end_gap, connector_sides, side_midpoint, sides_for,
};
use crate::scene::coordinate::{Bounds, js_max};
use crate::types::{
    ConnectorControlPoint, ConnectorControlPointDirection as Direction, ConnectorLineType,
    ConnectorMagnet,
};

use super::pieces::Pt;

const CURVE_HANDLE_RATIO: f64 = 0.42667;

/// Where a connector's line was dragged to (`ConnectorRouteControls`).
#[derive(Clone, Debug, Default)]
pub struct RouteControls {
    pub points: Vec<ConnectorControlPoint>,
    /// `None` is `null` or `undefined`; [`RouteControls::curve_undefined`] tells them apart.
    pub curve: Option<(Pt, Pt)>,
    pub curve_undefined: bool,
}

fn touches(a: &Bounds, b: &Bounds) -> bool {
    let meet_x = a.x <= b.x + b.width && b.x <= a.x + a.width;
    let meet_y = a.y <= b.y + b.height && b.y <= a.y + a.height;
    let overlap_x = a.x < b.x + b.width && b.x < a.x + a.width;
    let overlap_y = a.y < b.y + b.height && b.y < a.y + a.height;
    (overlap_x && meet_y) || (meet_x && overlap_y)
}

fn unit(from: Pt, to: Pt) -> Pt {
    let length = hypot(to.x - from.x, to.y - from.y);
    if length == 0.0 {
        ZERO
    } else {
        v((to.x - from.x) / length, (to.y - from.y) / length)
    }
}

fn straight_anchor(end: &RouteEnd) -> Pt {
    let Some(b) = &end.r#box else {
        return end.point;
    };
    let sides = sides_for(end.magnet);
    if let [side] = sides.as_slice() {
        return side_midpoint(b, *side);
    }
    v(b.x + b.width / 2.0, b.y + b.height / 2.0)
}

fn straight_route(
    start: &RouteEnd,
    end: &RouteEnd,
    (start_gap, end_gap): (f64, f64),
) -> Vec<Piece> {
    let from = straight_anchor(start);
    let to = straight_anchor(end);
    let exit = start
        .r#box
        .as_ref()
        .map_or(from, |b| exit_point(b, from, to));
    let entry = end.r#box.as_ref().map_or(to, |b| exit_point(b, to, from));
    let direction = unit(exit, entry);
    straight_pieces(&[
        along(exit, direction, start_gap),
        along(entry, direction, -end_gap),
    ])
}

fn curved_route(
    start: &RouteEnd,
    end: &RouteEnd,
    (start_side, end_side): (Side, Side),
    (start_gap, end_gap): (f64, f64),
) -> Vec<Piece> {
    let edge_from = attachment(start, start_side);
    let edge_to = attachment(end, end_side);
    let from = along(edge_from, start_side.outward(), start_gap);
    let to = along(edge_to, end_side.outward(), end_gap);
    let vertical = matches!(start_side, Side::Top | Side::Bottom);
    let offset = if vertical {
        from.x - to.x
    } else {
        from.y - to.y
    };
    if offset.abs() < EPSILON && end_side == start_side.opposite() {
        return straight_pieces(&[from, to]);
    }
    let handle = CURVE_HANDLE_RATIO * hypot(edge_to.x - edge_from.x, edge_to.y - edge_from.y);
    vec![Piece {
        from,
        to,
        handle_from: along(ZERO, start_side.outward(), js_max(0.0, handle - start_gap)),
        handle_to: along(ZERO, end_side.outward(), js_max(0.0, handle - end_gap)),
    }]
}

// --- Dragged routes (`controls.ts`) ---------------------------------------------------------------

struct RouteSide {
    at: Pt,
    direction: Direction,
    joint: Pt,
}

fn direction_of(side: Side) -> Direction {
    match side {
        Side::Left | Side::Right => Direction::Horizontal,
        _ => Direction::Vertical,
    }
}

fn route_side(end: &RouteEnd, side: Side) -> RouteSide {
    let at = attachment(end, side);
    RouteSide {
        at,
        direction: direction_of(side),
        joint: if end.r#box.is_some() {
            along(at, side.outward(), ELBOW_STUB)
        } else {
            at
        },
    }
}

fn line_of(point: &ConnectorControlPoint) -> f64 {
    if point.direction == Direction::Vertical {
        point.position.x
    } else {
        point.position.y
    }
}

fn meet(from: Pt, direction: Direction, to: f64) -> Pt {
    if direction == Direction::Horizontal {
        v(to, from.y)
    } else {
        v(from.x, to)
    }
}

fn towards(point: Pt, toward: Pt, distance: f64) -> Pt {
    let length = hypot(toward.x - point.x, toward.y - point.y);
    if length < EPSILON {
        return point;
    }
    along(
        point,
        v((toward.x - point.x) / length, (toward.y - point.y) / length),
        distance,
    )
}

fn inset(point: Pt, toward: Pt, gap: f64) -> Pt {
    let length = hypot(toward.x - point.x, toward.y - point.y);
    if length <= gap {
        point
    } else {
        towards(point, toward, gap)
    }
}

fn across(direction: Direction) -> Direction {
    if direction == Direction::Horizontal {
        Direction::Vertical
    } else {
        Direction::Horizontal
    }
}

/// `controlledElbowRoute(start, end, sides, gaps, controls)`.
fn controlled_elbow_route(
    start: &RouteEnd,
    end: &RouteEnd,
    (start_side, end_side): (Side, Side),
    (start_gap, end_gap): (f64, f64),
    controls: &[ConnectorControlPoint],
) -> Vec<Piece> {
    let from = route_side(start, start_side);
    let to = route_side(end, end_side);
    let mut points = vec![from.at];
    let mut at = from.at;
    let mut direction = from.direction;
    let mut joint = from.joint;
    let turn_onto = |points: &mut Vec<Pt>,
                     at: &mut Pt,
                     direction: &mut Direction,
                     joint: Pt,
                     line: f64,
                     line_direction: Direction| {
        if line_direction == *direction {
            let cross = meet(
                *at,
                *direction,
                if *direction == Direction::Horizontal {
                    joint.x
                } else {
                    joint.y
                },
            );
            points.push(cross);
            *at = cross;
            *direction = across(*direction);
        }
        *at = meet(*at, *direction, line);
        points.push(*at);
        *direction = line_direction;
    };
    for (index, control) in controls.iter().enumerate() {
        let next = controls.get(index + 1);
        turn_onto(
            &mut points,
            &mut at,
            &mut direction,
            joint,
            line_of(control),
            control.direction,
        );
        joint = match next {
            Some(next) if next.direction == control.direction => v(
                (control.position.x + next.position.x) / 2.0,
                (control.position.y + next.position.y) / 2.0,
            ),
            _ => to.joint,
        };
    }
    let own_line = if to.direction == Direction::Horizontal {
        to.at.y
    } else {
        to.at.x
    };
    turn_onto(
        &mut points,
        &mut at,
        &mut direction,
        joint,
        own_line,
        to.direction,
    );
    points.push(to.at);
    let mut route = simplify(&points);
    if route.len() < 2 {
        return straight_pieces(&[from.at, from.at]);
    }
    route[0] = inset(route[0], route[1], start_gap);
    let n = route.len();
    route[n - 1] = inset(route[n - 1], route[n - 2], end_gap);
    straight_pieces(&route)
}

/// `controlledCurveRoute(start, end, sides, gaps, handles)`.
fn controlled_curve_route(
    start: &RouteEnd,
    end: &RouteEnd,
    (start_side, end_side): (Side, Side),
    (start_gap, end_gap): (f64, f64),
    (start_handle, end_handle): (Pt, Pt),
) -> Vec<Piece> {
    let from = towards(attachment(start, start_side), start_handle, start_gap);
    let to = towards(attachment(end, end_side), end_handle, end_gap);
    vec![Piece {
        from,
        to,
        handle_from: v(start_handle.x - from.x, start_handle.y - from.y),
        handle_to: v(end_handle.x - to.x, end_handle.y - to.y),
    }]
}

/// `elbowControlPoints(pieces)`.
pub fn elbow_control_points(pieces: &[Piece]) -> Vec<ConnectorControlPoint> {
    if pieces.len() < 3 {
        return Vec::new();
    }
    pieces[1..pieces.len() - 1]
        .iter()
        .filter_map(|p| {
            let vertical = (p.from.x - p.to.x).abs() < EPSILON;
            if vertical && (p.from.y - p.to.y).abs() < EPSILON {
                return None;
            }
            Some(ConnectorControlPoint {
                position: v((p.from.x + p.to.x) / 2.0, (p.from.y + p.to.y) / 2.0).vector(),
                direction: if vertical {
                    Direction::Vertical
                } else {
                    Direction::Horizontal
                },
            })
        })
        .collect()
}

/// `routeConnector(lineType, start, end, strokeWeight, controls)`.
pub fn route_connector(
    line_type: Option<ConnectorLineType>,
    start: &RouteEnd,
    end: &RouteEnd,
    stroke_weight: f64,
    controls: &RouteControls,
) -> Result<Vec<Piece>, String> {
    let gapped = |e: &RouteEnd| e.magnet != ConnectorMagnet::None;
    let gaps = (
        if gapped(start) {
            connector_end_gap(start, stroke_weight, true)?
        } else {
            0.0
        },
        if gapped(end) {
            connector_end_gap(end, stroke_weight, false)?
        } else {
            0.0
        },
    );
    Ok(route_between(line_type, start, end, gaps, controls))
}

fn route_between(
    line_type: Option<ConnectorLineType>,
    start: &RouteEnd,
    end: &RouteEnd,
    gaps: (f64, f64),
    controls: &RouteControls,
) -> Vec<Piece> {
    if line_type == Some(ConnectorLineType::Straight) {
        return straight_route(start, end, gaps);
    }
    let (start_side, end_side) = connector_sides(start, end);
    if let (Some(a), Some(b)) = (&start.r#box, &end.r#box)
        && touches(a, b)
    {
        let at = side_midpoint(a, start_side);
        return vec![Piece {
            from: at,
            to: at,
            handle_from: ZERO,
            handle_to: ZERO,
        }];
    }
    if line_type == Some(ConnectorLineType::Curved) {
        if let Some(curve) = controls.curve {
            return controlled_curve_route(start, end, (start_side, end_side), gaps, curve);
        }
        let curve_end_side = if end.r#box.is_some() || start.r#box.is_none() {
            end_side
        } else {
            start_side.opposite()
        };
        return curved_route(start, end, (start_side, curve_end_side), gaps);
    }
    if !controls.points.is_empty() {
        return controlled_elbow_route(start, end, (start_side, end_side), gaps, &controls.points);
    }
    elbow_route(start, end, (start_side, end_side), gaps).unwrap_or_default()
}
