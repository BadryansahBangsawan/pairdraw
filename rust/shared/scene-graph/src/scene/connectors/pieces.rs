//! `connectors/pieces.ts`: a route's pieces, points along them, and the vector network they make.

use ferrigura_jsmath::node::hypot;

use crate::scene::coordinate::{Bounds, js_max, js_min};
use crate::scene::geometry::compute_bounds;
use crate::types::{
    Field, JsString, StrokeCap, Vector, VectorNetwork, VectorSegment, VectorVertex,
};

/// A point or direction (`Vector`), copied freely.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pt {
    pub x: f64,
    pub y: f64,
}

impl Pt {
    pub fn of(vector: &Vector) -> Pt {
        Pt {
            x: vector.x,
            y: vector.y,
        }
    }

    pub fn vector(self) -> Vector {
        Vector {
            x: self.x,
            y: self.y,
        }
    }
}

/// One piece of a route (`ConnectorPiece`): straight when both handles are zero, else a cubic.
#[derive(Clone, Copy, Debug)]
pub struct Piece {
    pub from: Pt,
    pub to: Pt,
    pub handle_from: Pt,
    pub handle_to: Pt,
}

pub const ZERO: Pt = Pt { x: 0.0, y: 0.0 };
pub const EPSILON: f64 = 1e-6;
const CURVE_BOUND_SAMPLES: u32 = 16;

pub fn v(x: f64, y: f64) -> Pt {
    Pt { x, y }
}

pub fn along(point: Pt, direction: Pt, distance: f64) -> Pt {
    v(
        point.x + direction.x * distance,
        point.y + direction.y * distance,
    )
}

pub fn is_straight(piece: &Piece) -> bool {
    let (h0, h1) = (piece.handle_from, piece.handle_to);
    h0.x == 0.0 && h0.y == 0.0 && h1.x == 0.0 && h1.y == 0.0
}

pub fn straight(from: Pt, to: Pt) -> Piece {
    Piece {
        from,
        to,
        handle_from: ZERO,
        handle_to: ZERO,
    }
}

pub fn straight_pieces(points: &[Pt]) -> Vec<Piece> {
    points.windows(2).map(|w| straight(w[0], w[1])).collect()
}

pub fn piece_length(piece: &Piece) -> f64 {
    hypot(piece.to.x - piece.from.x, piece.to.y - piece.from.y)
}

fn controls(piece: &Piece) -> (Pt, Pt) {
    let (a, b) = (piece.from, piece.to);
    (
        v(a.x + piece.handle_from.x, a.y + piece.handle_from.y),
        v(b.x + piece.handle_to.x, b.y + piece.handle_to.y),
    )
}

/// `pointAt(piece, t)`.
pub fn point_at(piece: &Piece, t: f64) -> Pt {
    let (a, b) = (piece.from, piece.to);
    if is_straight(piece) {
        return v(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t);
    }
    let (c1, c2) = controls(piece);
    let u = 1.0 - t;
    v(
        u * u * u * a.x + 3.0 * u * u * t * c1.x + 3.0 * u * t * t * c2.x + t * t * t * b.x,
        u * u * u * a.y + 3.0 * u * u * t * c1.y + 3.0 * u * t * t * c2.y + t * t * t * b.y,
    )
}

fn derivative_at(piece: &Piece, t: f64) -> Pt {
    let (a, b) = (piece.from, piece.to);
    let (c1, c2) = controls(piece);
    let u = 1.0 - t;
    v(
        3.0 * u * u * (c1.x - a.x) + 6.0 * u * t * (c2.x - c1.x) + 3.0 * t * t * (b.x - c2.x),
        3.0 * u * u * (c1.y - a.y) + 6.0 * u * t * (c2.y - c1.y) + 3.0 * t * t * (b.y - c2.y),
    )
}

/// `subPiece(piece, t0, t1)`.
pub fn sub_piece(piece: &Piece, t0: f64, t1: f64) -> Piece {
    let from = point_at(piece, t0);
    let to = point_at(piece, t1);
    if is_straight(piece) {
        return straight(from, to);
    }
    let span = (t1 - t0) / 3.0;
    let d0 = derivative_at(piece, t0);
    let d1 = derivative_at(piece, t1);
    Piece {
        from,
        to,
        handle_from: v(d0.x * span, d0.y * span),
        handle_to: v(-d1.x * span, -d1.y * span),
    }
}

/// `exitPoint(box, from, toward)`.
pub fn exit_point(b: &Bounds, from: Pt, toward: Pt) -> Pt {
    let dx = toward.x - from.x;
    let dy = toward.y - from.y;
    let tx = if dx == 0.0 {
        f64::INFINITY
    } else {
        ((if dx > 0.0 { b.x + b.width } else { b.x }) - from.x) / dx
    };
    let ty = if dy == 0.0 {
        f64::INFINITY
    } else {
        ((if dy > 0.0 { b.y + b.height } else { b.y }) - from.y) / dy
    };
    let t = js_max(0.0, js_min(js_min(tx, ty), 1.0));
    v(from.x + dx * t, from.y + dy * t)
}

/// `piecesBounds(pieces)`.
pub fn pieces_bounds(pieces: &[Piece]) -> Bounds {
    let mut points = Vec::new();
    for piece in pieces {
        let samples = if is_straight(piece) {
            1
        } else {
            CURVE_BOUND_SAMPLES
        };
        for step in 0..=samples {
            let p = point_at(piece, f64::from(step) / f64::from(samples));
            points.push(Bounds {
                x: p.x,
                y: p.y,
                width: 0.0,
                height: 0.0,
            });
        }
    }
    compute_bounds(&points)
}

fn vertex(x: f64, y: f64) -> VectorVertex {
    VectorVertex {
        corner_radius: Field::Absent,
        handle_mirroring: Field::Absent,
        stroke_cap: Field::Absent,
        stroke_join: Field::Absent,
        x,
        y,
    }
}

/// `connectorNetwork(pieces, origin, caps)`.
pub fn connector_network(
    pieces: &[Piece],
    origin: Pt,
    start_cap: Option<StrokeCap>,
    end_cap: Option<StrokeCap>,
) -> VectorNetwork {
    let mut vertices: Vec<VectorVertex> = Vec::new();
    let mut segments = Vec::new();
    let vertex_at = |vertices: &mut Vec<VectorVertex>, point: Pt| -> usize {
        let x = point.x - origin.x;
        let y = point.y - origin.y;
        if let Some(last) = vertices.last()
            && (last.x - x).abs() < EPSILON
            && (last.y - y).abs() < EPSILON
        {
            return vertices.len() - 1;
        }
        vertices.push(vertex(x, y));
        vertices.len() - 1
    };
    for piece in pieces {
        let start = vertex_at(&mut vertices, piece.from);
        let end = vertex_at(&mut vertices, piece.to);
        if start == end {
            continue;
        }
        #[expect(clippy::cast_precision_loss, reason = "vertex indices are small")]
        segments.push(VectorSegment {
            start: start as f64,
            end: end as f64,
            tangent_start: piece.handle_from.vector(),
            tangent_end: piece.handle_to.vector(),
        });
    }
    if vertices.len() > 1 {
        let last = vertices.len() - 1;
        let cap = |c: Option<StrokeCap>| {
            c.map_or(Field::Undefined, |c| {
                Field::Value(JsString::from(c.as_str()))
            })
        };
        vertices[0].stroke_cap = cap(start_cap);
        vertices[last].stroke_cap = cap(end_cap);
    }
    VectorNetwork {
        regions: Vec::new(),
        segments,
        vertices,
    }
}
