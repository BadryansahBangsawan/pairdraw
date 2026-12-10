//! `connectors/label.ts`: where a connector's label plate sits on its line, and the cut it makes.

use ferrigura_jsmath::node::hypot;

use super::pieces::{
    EPSILON, Piece, exit_point, is_straight, piece_length, point_at, sub_piece, v,
};
use crate::scene::coordinate::{Bounds, js_max, js_min};
use crate::types::{
    ConnectorLabelPosition, ConnectorLabelPositionOffAxis as OffAxis,
    ConnectorLabelPositionSection as Section,
};

use super::pieces::Pt;

/// `CONNECTOR_LABEL_PADDING` (label.ts:14).
pub const CONNECTOR_LABEL_PADDING: f64 = 8.5;
const CURVE_SAMPLES: u32 = 32;
const OFF_AXIS_SCALE: f64 = 0.7;
const OFF_AXIS_OFFSET: f64 = 12.3;

fn inside_rect(point: Pt, r: &Bounds) -> bool {
    point.x > r.x + EPSILON
        && point.x < r.x + r.width - EPSILON
        && point.y > r.y + EPSILON
        && point.y < r.y + r.height - EPSILON
}

fn sign(x: f64) -> f64 {
    if x > 0.0 {
        1.0
    } else if x < 0.0 {
        -1.0
    } else {
        x
    }
}

fn crossing(piece: &Piece, r: &Bounds, inside: f64, outside: f64) -> f64 {
    let end = point_at(piece, outside);
    if inside_rect(end, r) {
        return outside;
    }
    if is_straight(piece) {
        let start = point_at(piece, inside);
        let exit = exit_point(r, start, end);
        let share = hypot(exit.x - start.x, exit.y - start.y) / piece_length(piece);
        return inside + sign(outside - inside) * share;
    }
    let mut low = inside;
    let mut high = outside;
    for _ in 0..40 {
        let t = (low + high) / 2.0;
        if inside_rect(point_at(piece, t), r) {
            low = t;
        } else {
            high = t;
        }
    }
    high
}

/// A label plate and the line with its span cut out (`ConnectorLabelLayout`).
pub struct LabelLayout {
    pub pieces: Vec<Piece>,
    pub plate: Bounds,
}

fn length_of(piece: &Piece) -> f64 {
    if is_straight(piece) {
        return piece_length(piece);
    }
    let mut length = 0.0;
    let mut last = piece.from;
    for step in 1..=CURVE_SAMPLES {
        let point = point_at(piece, f64::from(step) / f64::from(CURVE_SAMPLES));
        length += hypot(point.x - last.x, point.y - last.y);
        last = point;
    }
    length
}

struct At {
    index: usize,
    t: f64,
    point: Pt,
    direction: Pt,
}

fn along_route(pieces: &[Piece], distance: f64) -> Option<At> {
    let mut left = js_max(0.0, distance);
    for (index, piece) in pieces.iter().enumerate() {
        let length = length_of(piece);
        if left <= length || index == pieces.len() - 1 {
            let t = if length > 0.0 {
                js_min(1.0, left / length)
            } else {
                0.0
            };
            return Some(At {
                index,
                t,
                point: point_at(piece, t),
                direction: direction_at(piece, t),
            });
        }
        left -= length;
    }
    None
}

fn direction_at(piece: &Piece, t: f64) -> Pt {
    let a = point_at(piece, js_max(0.0, t - 0.001));
    let b = point_at(piece, js_min(1.0, t + 0.001));
    let length = hypot(b.x - a.x, b.y - a.y);
    if length > 0.0 {
        v((b.x - a.x) / length, (b.y - a.y) / length)
    } else {
        v(1.0, 0.0)
    }
}

fn above(direction: Pt) -> Pt {
    v(direction.y, -direction.x)
}

fn extent_across(size: (f64, f64), direction: Pt) -> f64 {
    direction.y.abs() * size.0 + direction.x.abs() * size.1
}

fn plate_at(centre: Pt, size: (f64, f64)) -> Bounds {
    Bounds {
        x: centre.x - size.0 / 2.0,
        y: centre.y - size.1 / 2.0,
        width: size.0,
        height: size.1,
    }
}

fn cut_around(pieces: &[Piece], index: usize, t: f64, plate: &Bounds) -> Vec<Piece> {
    let piece = &pieces[index];
    if piece_length(piece) <= EPSILON {
        return pieces.to_vec();
    }
    let t0 = crossing(piece, plate, t, 0.0);
    let t1 = crossing(piece, plate, t, 1.0);
    let mut out: Vec<Piece> = pieces[..index].to_vec();
    if t0 > EPSILON {
        out.push(sub_piece(piece, 0.0, t0));
    }
    if t1 < 1.0 - EPSILON {
        out.push(sub_piece(piece, t1, 1.0));
    }
    out.extend_from_slice(&pieces[index + 1..]);
    out
}

fn place_dragged(
    pieces: &[Piece],
    size: (f64, f64),
    position: &ConnectorLabelPosition,
) -> Option<LabelLayout> {
    let total: f64 = pieces.iter().fold(0.0, |sum, p| sum + length_of(p));
    let half = total / 2.0;
    let offset = if position.section == Section::MiddleToEnd {
        position.offset
    } else {
        -position.offset
    };
    let at = along_route(pieces, half + offset * half)?;
    if position.off_axis == OffAxis::None {
        let plate = plate_at(at.point, size);
        return Some(LabelLayout {
            pieces: cut_around(pieces, at.index, at.t, &plate),
            plate,
        });
    }
    let side = above(at.direction);
    let sign = if position.off_axis == OffAxis::Above {
        1.0
    } else {
        -1.0
    };
    let distance = OFF_AXIS_SCALE * extent_across(size, at.direction) + OFF_AXIS_OFFSET;
    let centre = v(
        at.point.x + side.x * sign * distance,
        at.point.y + side.y * sign * distance,
    );
    Some(LabelLayout {
        pieces: pieces.to_vec(),
        plate: plate_at(centre, size),
    })
}

/// `placeConnectorLabel(pieces, plateSize, position)`.
pub fn place_connector_label(
    pieces: &[Piece],
    size: (f64, f64),
    position: Option<&ConnectorLabelPosition>,
) -> Option<LabelLayout> {
    if pieces.is_empty() {
        return None;
    }
    if let Some(position) = position {
        return place_dragged(pieces, size, position);
    }
    let mut index = 0;
    for n in 1..pieces.len() {
        if piece_length(&pieces[n]) > piece_length(&pieces[index]) + EPSILON {
            index = n;
        }
    }
    let middle = point_at(&pieces[index], 0.5);
    let plate = Bounds {
        x: middle.x - size.0 / 2.0,
        y: middle.y - size.1 / 2.0,
        width: size.0,
        height: size.1,
    };
    Some(LabelLayout {
        pieces: cut_around(pieces, index, 0.5, &plate),
        plate,
    })
}
