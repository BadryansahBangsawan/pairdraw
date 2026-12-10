//! Polygons and stars: `polygon.ts` (slice S5) — the rounded, smoothed outline Figma draws.

use ferrigura_jsmath::node::{acos, cos, hypot, sin, tan};

use super::coordinate::{js_max, js_min};
use super::geometry::polygon_vertices;
use crate::types::{Field, SceneNode};

type V = (f64, f64);

/// One outline command (`PolygonOutlineCommand`).
#[derive(Clone, Debug, PartialEq)]
pub enum OutlineCommand {
    M(f64, f64),
    L(f64, f64),
    C([f64; 6]),
    Z,
}

/// `PolygonCorner` (polygon.ts:52).
#[derive(Clone, Debug)]
pub struct PolygonCorner {
    pub vertex: V,
    pub incoming: V,
    pub outgoing: V,
    pub turn: f64,
    pub radius: f64,
    pub extent: f64,
}

/// `outlineSVGPath(commands, round)` (polygon.ts:20).
pub fn outline_svg_path(commands: &[OutlineCommand], round: &mut dyn FnMut(f64) -> f64) -> String {
    let mut n = |v: f64| js_json::number_to_string(round(v));
    commands
        .iter()
        .map(|command| match command {
            OutlineCommand::Z => "Z".to_string(),
            OutlineCommand::C(points) => {
                let parts: Vec<String> = points.iter().map(|p| n(*p)).collect();
                format!("C{}", parts.join(" "))
            }
            OutlineCommand::M(x, y) => format!("M{} {}", n(*x), n(*y)),
            OutlineCommand::L(x, y) => format!("L{} {}", n(*x), n(*y)),
        })
        .collect()
}

/// The default `round`: `Math.round(value * 100) / 100`.
pub fn round_hundredths(value: f64) -> f64 {
    js_round(value * 100.0) / 100.0
}

/// `Math.round(x)`.
pub(crate) fn js_round(x: f64) -> f64 {
    if !x.is_finite() || x == 0.0 {
        return x;
    }
    let floor = x.floor();
    let rounded = if x - floor >= 0.5 { floor + 1.0 } else { floor };
    if rounded == 0.0 && x < 0.0 {
        -0.0
    } else {
        rounded
    }
}

fn num(field: &Field<f64>) -> f64 {
    field.value().copied().unwrap_or(f64::NAN)
}

fn sub(a: V, b: V) -> V {
    (a.0 - b.0, a.1 - b.1)
}

fn along(point: V, direction: V, distance: f64) -> V {
    (
        point.0 + direction.0 * distance,
        point.1 + direction.1 * distance,
    )
}

fn unit(v: V) -> V {
    let length = hypot(v.0, v.1);
    if length > 0.0 {
        (v.0 / length, v.1 / length)
    } else {
        (0.0, 0.0)
    }
}

fn inward(direction: V, towards: V) -> V {
    let normal = (-direction.1, direction.0);
    if normal.0 * towards.0 + normal.1 * towards.1 < 0.0 {
        (direction.1, -direction.0)
    } else {
        normal
    }
}

/// `polygonCorners(node)` (polygon.ts:84).
pub fn polygon_corners(node: &SceneNode) -> Vec<PolygonCorner> {
    let vertices = polygon_vertices(node);
    let count = vertices.len();
    if count == 0 {
        return Vec::new();
    }
    let at = |i: usize, back: bool| {
        if back {
            vertices[(i + count - 1) % count]
        } else {
            vertices[(i + 1) % count]
        }
    };
    let shape: Vec<(V, V, V, f64, f64)> = vertices
        .iter()
        .enumerate()
        .map(|(i, vertex)| {
            let incoming = unit(sub(*vertex, at(i, true)));
            let outgoing = unit(sub(at(i, false), *vertex));
            let cos = js_min(
                1.0,
                js_max(-1.0, incoming.0 * outgoing.0 + incoming.1 * outgoing.1),
            );
            let turn = acos(cos);
            (*vertex, incoming, outgoing, turn, tan(turn / 2.0))
        })
        .collect();
    let edge_limit = |from: usize| {
        let a = &shape[from % count];
        let b = &shape[(from + 1) % count];
        let length = hypot(b.0.0 - a.0.0, b.0.1 - a.0.1);
        let factors = a.4 + b.4;
        if factors > 0.0 {
            length / factors
        } else {
            f64::INFINITY
        }
    };
    let requested = js_max(0.0, num(&node.corner_radius));
    shape
        .iter()
        .enumerate()
        .map(|(i, (vertex, incoming, outgoing, turn, factor))| {
            let radius = js_min(requested, js_min(edge_limit(i + count - 1), edge_limit(i)));
            PolygonCorner {
                vertex: *vertex,
                incoming: *incoming,
                outgoing: *outgoing,
                turn: *turn,
                radius,
                extent: radius * factor,
            }
        })
        .collect()
}

struct Smooth {
    p: f64,
    a: f64,
    b: f64,
    c: f64,
    d: f64,
    ease: f64,
}

fn smooth_corner(corner: &PolygonCorner, smoothing: f64) -> Smooth {
    let (radius, extent) = (corner.radius, corner.extent);
    let p = (1.0 + smoothing) * extent;
    let ease = (corner.turn * smoothing) / 2.0;
    let to_ease = radius * tan(ease / 2.0);
    let c = to_ease * cos(ease);
    let d = to_ease * sin(ease);
    let arc_start = extent - radius * sin(ease) - d;
    let b = (p - arc_start - c - d) / 3.0;
    Smooth {
        p,
        a: 2.0 * b,
        b,
        c,
        d,
        ease,
    }
}

fn rotate(direction: V, towards: V, angle: f64) -> V {
    let normal = inward(direction, towards);
    (
        direction.0 * cos(angle) + normal.0 * sin(angle),
        direction.1 * cos(angle) + normal.1 * sin(angle),
    )
}

fn cubic(c1: V, c2: V, to: V) -> OutlineCommand {
    OutlineCommand::C([c1.0, c1.1, c2.0, c2.1, to.0, to.1])
}

fn corner_commands(corner: &PolygonCorner, s: &Smooth) -> Vec<OutlineCommand> {
    let (vertex, incoming, outgoing) = (corner.vertex, corner.incoming, corner.outgoing);
    let back = (-incoming.0, -incoming.1);
    let start = along(vertex, back, s.p);
    let end = along(vertex, outgoing, s.p);
    let normal_in = inward(incoming, outgoing);
    let normal_out = inward(outgoing, back);
    let arc_from = along(along(start, incoming, s.a + s.b + s.c), normal_in, s.d);
    let arc_to = along(along(end, outgoing, -(s.a + s.b + s.c)), normal_out, s.d);
    let mut commands = Vec::new();
    if s.ease > 0.0 {
        commands.push(cubic(
            along(start, incoming, s.a),
            along(start, incoming, s.a + s.b),
            arc_from,
        ));
    }
    let sweep = corner.turn - 2.0 * s.ease;
    if sweep > 0.0 {
        let handle = (4.0 / 3.0) * tan(sweep / 4.0) * corner.radius;
        let leaving = rotate(incoming, outgoing, s.ease);
        let arriving = rotate(outgoing, incoming, s.ease);
        commands.push(cubic(
            along(arc_from, leaving, handle),
            along(arc_to, arriving, -handle),
            arc_to,
        ));
    }
    if s.ease > 0.0 {
        commands.push(cubic(
            along(end, outgoing, -(s.a + s.b)),
            along(end, outgoing, -s.a),
            end,
        ));
    }
    commands
}

fn fitted_smoothing(corners: &[PolygonCorner], smoothing: f64) -> f64 {
    let count = corners.len();
    let share = |corner: &PolygonCorner, neighbour: &PolygonCorner| {
        let length = hypot(
            neighbour.vertex.0 - corner.vertex.0,
            neighbour.vertex.1 - corner.vertex.1,
        );
        (length * corner.extent) / (corner.extent + neighbour.extent)
    };
    let mut fitted = js_min(js_max(smoothing, 0.0), 1.0);
    for (i, corner) in corners.iter().enumerate() {
        if !positive(corner.extent) {
            continue;
        }
        let budget = js_min(
            share(corner, &corners[(i + count - 1) % count]),
            share(corner, &corners[(i + 1) % count]),
        );
        fitted = js_min(fitted, budget / corner.extent - 1.0);
    }
    fitted
}

/// `polygonOutline(node)` (polygon.ts:200).
pub fn polygon_outline(node: &SceneNode) -> Vec<OutlineCommand> {
    let corners = polygon_corners(node);
    let smoothing = js_max(0.0, fitted_smoothing(&corners, num(&node.corner_smoothing)));
    let mut commands = Vec::new();
    let mut current: Option<V> = None;
    let line_to = |commands: &mut Vec<OutlineCommand>, current: &mut Option<V>, (x, y): V| {
        if let Some(c) = current
            && hypot(x - c.0, y - c.1) < 1e-6
        {
            return;
        }
        commands.push(if current.is_some() {
            OutlineCommand::L(x, y)
        } else {
            OutlineCommand::M(x, y)
        });
        *current = Some((x, y));
    };
    for corner in &corners {
        if !positive(corner.radius) || !positive(corner.turn) {
            line_to(&mut commands, &mut current, corner.vertex);
            continue;
        }
        let smooth = smooth_corner(corner, smoothing);
        let back = (-corner.incoming.0, -corner.incoming.1);
        line_to(
            &mut commands,
            &mut current,
            along(corner.vertex, back, smooth.p),
        );
        for command in corner_commands(corner, &smooth) {
            if let OutlineCommand::C(p) = &command {
                current = Some((p[4], p[5]));
            }
            commands.push(command);
        }
    }
    commands.push(OutlineCommand::Z);
    commands
}

/// `x > 0`, false for NaN.
fn positive(x: f64) -> bool {
    x > 0.0
}
