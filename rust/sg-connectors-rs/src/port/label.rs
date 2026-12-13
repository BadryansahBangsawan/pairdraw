//! `label.ts`: a connector's label plate and where a dragged label goes.

use super::geo::{EPSILON, P, exit_point, is_straight, piece_length, point_at, sub_piece};
use super::jsv::{J, R, hypot, max, merge, min, obj, s, sign};

const CURVE_SAMPLES: usize = 32;
const OFF_AXIS_SCALE: f64 = 0.7;
const OFF_AXIS_OFFSET: f64 = 12.3;
const OFF_AXIS_SLACK: f64 = 12.0;

fn inside_rect((x, y): P, rect: &J) -> R<bool> {
    Ok(x > rect.x()? + EPSILON
        && x < rect.x()? + rect.n("width")? - EPSILON
        && y > rect.y()? + EPSILON
        && y < rect.y()? + rect.n("height")? - EPSILON)
}

fn crossing(piece: &J, rect: &J, inside: f64, outside: f64) -> R<f64> {
    let end = point_at(piece, outside)?;
    if inside_rect(end, rect)? {
        return Ok(outside);
    }
    if is_straight(piece)? {
        let start = point_at(piece, inside)?;
        let exit = exit_point(rect, start, end)?;
        let share = hypot(exit.0 - start.0, exit.1 - start.1) / piece_length(piece)?;
        return Ok(inside + sign(outside - inside) * share);
    }
    let mut low = inside;
    let mut high = outside;
    for _ in 0..40 {
        let t = (low + high) / 2.0;
        if inside_rect(point_at(piece, t)?, rect)? {
            low = t;
        } else {
            high = t;
        }
    }
    Ok(high)
}

fn length_of(piece: &J) -> R<f64> {
    if is_straight(piece)? {
        return piece_length(piece);
    }
    let mut length = 0.0;
    let mut last = super::geo::xy(&piece.get("from")?)?;
    for step in 1..=CURVE_SAMPLES {
        let point = point_at(piece, step as f64 / CURVE_SAMPLES as f64)?;
        length += hypot(point.0 - last.0, point.1 - last.1);
        last = point;
    }
    Ok(length)
}

struct Along {
    index: usize,
    t: f64,
    point: P,
    direction: P,
}

fn along_route(pieces: &[J], distance: f64) -> R<Option<Along>> {
    let mut left = max(0.0, distance);
    for (index, piece) in pieces.iter().enumerate() {
        let length = length_of(piece)?;
        if left <= length || index == pieces.len() - 1 {
            let t = if length > 0.0 {
                min(1.0, left / length)
            } else {
                0.0
            };
            return Ok(Some(Along {
                index,
                t,
                point: point_at(piece, t)?,
                direction: direction_at(piece, t)?,
            }));
        }
        left -= length;
    }
    Ok(None)
}

fn direction_at(piece: &J, t: f64) -> R<P> {
    let a = point_at(piece, max(0.0, t - 0.001))?;
    let b = point_at(piece, min(1.0, t + 0.001))?;
    let length = hypot(b.0 - a.0, b.1 - a.1);
    Ok(if length > 0.0 {
        ((b.0 - a.0) / length, (b.1 - a.1) / length)
    } else {
        (1.0, 0.0)
    })
}

fn above((x, y): P) -> P {
    (y, -x)
}

fn extent_across(size: &J, (x, y): P) -> R<f64> {
    Ok(y.abs() * size.n("width")? + x.abs() * size.n("height")?)
}

fn plate_at((x, y): P, size: &J) -> R<J> {
    let base = vec![
        ("x".to_string(), J::Num(x - size.n("width")? / 2.0)),
        ("y".to_string(), J::Num(y - size.n("height")? / 2.0)),
    ];
    Ok(merge(base, size.spread()))
}

fn cut_around(pieces: &[J], index: usize, t: f64, plate: &J) -> R<Vec<J>> {
    let piece = &pieces[index];
    if piece_length(piece)? <= EPSILON {
        return Ok(pieces.to_vec());
    }
    let t0 = crossing(piece, plate, t, 0.0)?;
    let t1 = crossing(piece, plate, t, 1.0)?;
    let mut out = pieces[..index].to_vec();
    if t0 > EPSILON {
        out.push(sub_piece(piece, 0.0, t0)?);
    }
    if t1 < 1.0 - EPSILON {
        out.push(sub_piece(piece, t1, 1.0)?);
    }
    out.extend_from_slice(&pieces[index + 1..]);
    Ok(out)
}

fn layout(pieces: Vec<J>, plate: J) -> J {
    obj(vec![("pieces", J::Arr(pieces)), ("plate", plate)])
}

fn place_dragged(pieces: &J, size: &J, position: &J) -> R<J> {
    if !matches!(pieces, J::Arr(_)) {
        return Err("TypeError: pieces.reduce is not a function".into());
    }
    let items = pieces.iter_named("pieces")?;
    let section = position.get("section")?;
    let offset = position.get("offset")?.num();
    let off_axis = position.get("offAxis")?;
    let mut total = 0.0;
    for piece in &items {
        total += length_of(piece)?;
    }
    let half = total / 2.0;
    let signed = if section.is("MIDDLE_TO_END") {
        offset
    } else {
        -offset
    };
    let Some(at) = along_route(&items, half + signed * half)? else {
        return Ok(J::Null);
    };
    if off_axis.is("NONE") {
        let plate = plate_at(at.point, size)?;
        return Ok(layout(cut_around(&items, at.index, at.t, &plate)?, plate));
    }
    let side = above(at.direction);
    let sign = if off_axis.is("ABOVE") { 1.0 } else { -1.0 };
    let distance = OFF_AXIS_SCALE * extent_across(size, at.direction)? + OFF_AXIS_OFFSET;
    let centre = (
        at.point.0 + side.0 * sign * distance,
        at.point.1 + side.1 * sign * distance,
    );
    Ok(layout(items.clone(), plate_at(centre, size)?))
}

struct Nearest {
    distance: f64,
    along: f64,
    direction: P,
    across: f64,
}

pub fn connector_label_position_at(pieces: &J, size: &J, point: &J) -> R<J> {
    let mut best: Option<Nearest> = None;
    let mut before = 0.0;
    for piece in pieces.iter_named("pieces")? {
        let length = length_of(&piece)?;
        let samples = if is_straight(&piece)? {
            1
        } else {
            CURVE_SAMPLES
        };
        for step in 0..samples {
            let a = point_at(&piece, step as f64 / samples as f64)?;
            let b = point_at(&piece, (step + 1) as f64 / samples as f64)?;
            let dx = b.0 - a.0;
            let dy = b.1 - a.1;
            let span = hypot(dx, dy);
            let u = if span > 0.0 {
                let along = (point.x()? - a.0) * dx + (point.y()? - a.1) * dy;
                max(0.0, min(1.0, along / (span * span)))
            } else {
                0.0
            };
            let near = (a.0 + dx * u, a.1 + dy * u);
            let distance = hypot(point.x()? - near.0, point.y()? - near.1);
            if best
                .as_ref()
                .is_some_and(|b| distance >= b.distance - EPSILON)
            {
                continue;
            }
            let direction = if span > 0.0 {
                (dx / span, dy / span)
            } else {
                direction_at(&piece, step as f64 / samples as f64)?
            };
            let side = above(direction);
            best = Some(Nearest {
                distance,
                along: before + (length * (step as f64 + u)) / samples as f64,
                direction,
                across: (point.x()? - near.0) * side.0 + (point.y()? - near.1) * side.1,
            });
        }
        before += length;
    }
    let Some(best) = best else {
        return Ok(J::Null);
    };
    if before <= 0.0 {
        return Ok(J::Null);
    }
    let half = before / 2.0;
    let beside = best.distance > extent_across(size, best.direction)? / 2.0 + OFF_AXIS_SLACK;
    let side = if best.across > 0.0 { "ABOVE" } else { "BELOW" };
    Ok(obj(vec![
        (
            "section",
            s(if best.along > half + EPSILON {
                "MIDDLE_TO_END"
            } else {
                "MIDDLE_TO_START"
            }),
        ),
        ("offset", J::Num(min(1.0, (best.along - half).abs() / half))),
        ("offAxis", s(if beside { side } else { "NONE" })),
    ]))
}

pub fn place_connector_label(pieces: &J, plate_size: &J, position: Option<J>) -> R<J> {
    if matches!(pieces.get("length")?, J::Num(n) if n == 0.0) {
        return Ok(J::Null);
    }
    let position = position.unwrap_or(J::Null);
    if position.truthy() {
        return place_dragged(pieces, plate_size, &position);
    }
    if !matches!(pieces, J::Arr(_) | J::Str(_)) {
        return Err(
            "TypeError: Cannot destructure property 'from' of 'piece' as it is undefined.".into(),
        );
    }
    let items = pieces.iter_named("pieces")?;
    let mut index = 0;
    for n in 1..items.len() {
        if piece_length(&items[n])? > piece_length(&items[index])? + EPSILON {
            index = n;
        }
    }
    let middle = point_at(&items[index], 0.5)?;
    let plate = obj(vec![
        ("x", J::Num(middle.0 - plate_size.n("width")? / 2.0)),
        ("y", J::Num(middle.1 - plate_size.n("height")? / 2.0)),
        ("width", plate_size.get("width")?),
        ("height", plate_size.get("height")?),
    ]);
    Ok(layout(cut_around(&items, index, 0.5, &plate)?, plate))
}
