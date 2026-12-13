//! `pieces.ts`, `sides.ts` and `gaps.ts`: route pieces, the sides a connector attaches by, and
//! the gaps its ends keep.

use super::jsv::{J, R, hypot, max, min, obj, pt, s};

pub const EPSILON: f64 = 1e-6;
const CURVE_BOUND_SAMPLES: usize = 16;
pub const SIDES: [&str; 4] = ["TOP", "RIGHT", "BOTTOM", "LEFT"];
pub const OUTWARD: [(f64, f64); 4] = [(0.0, -1.0), (1.0, 0.0), (0.0, 1.0), (-1.0, 0.0)];

pub type P = (f64, f64);

pub fn zero() -> J {
    pt(0.0, 0.0)
}

pub fn jp(p: P) -> J {
    pt(p.0, p.1)
}

pub fn xy(v: &J) -> R<P> {
    Ok((v.x()?, v.y()?))
}

/// `OUTWARD[side]`: the side's outward direction, looked up by its property key.
pub fn outward(side: &J) -> Option<P> {
    let key = side.key();
    SIDES.iter().position(|s| *s == key).map(|i| OUTWARD[i])
}

/// `Object.prototype` names, which a plain-object `OUTWARD[side]` lookup finds first: reading
/// `x` and `y` of the function or object it finds gives `undefined`, so the sums become `NaN`.
const PROTOTYPE_KEYS: [&str; 12] = [
    "constructor",
    "__proto__",
    "toString",
    "valueOf",
    "hasOwnProperty",
    "isPrototypeOf",
    "propertyIsEnumerable",
    "toLocaleString",
    "__defineGetter__",
    "__defineSetter__",
    "__lookupGetter__",
    "__lookupSetter__",
];

/// `OUTWARD[side]` then `.x`/`.y`: a missing side fails as reading `x` of undefined.
pub fn outward_read(side: &J) -> R<P> {
    if let Some(p) = outward(side) {
        return Ok(p);
    }
    if let J::Str(units) = side {
        let key = String::from_utf16_lossy(units);
        if PROTOTYPE_KEYS.contains(&key.as_str()) {
            return Ok((f64::NAN, f64::NAN));
        }
    }
    Err("TypeError: Cannot read properties of undefined (reading 'x')".into())
}

/// `OUTWARD[side]`, which the caller then reads: a missing side fails as reading its `x`.
pub fn outward_or_fail(side: &J) -> R<P> {
    if let Some(p) = outward(side) {
        return Ok(p);
    }
    if let J::Str(units) = side {
        let key = String::from_utf16_lossy(units);
        if PROTOTYPE_KEYS.contains(&key.as_str()) {
            return Ok((f64::NAN, f64::NAN));
        }
    }
    Err("TypeError: Cannot destructure property 'x' of 'OUTWARD[side]' as it is undefined.".into())
}

/// `const { <prop> } = piece`, whose failures name `piece`.
fn destructure_piece(piece: &J, prop: &str) -> R<J> {
    match piece {
        J::Undef => Err(format!(
            "TypeError: Cannot destructure property '{prop}' of 'piece' as it is undefined."
        )),
        J::Null => Err(format!(
            "TypeError: Cannot destructure property '{prop}' of 'piece' as it is null."
        )),
        other => other.get(prop),
    }
}

/// `a + b`: a string on either side concatenates, as JS `+` does.
fn js_add(a: &J, b: &J) -> J {
    if matches!(a, J::Str(_)) || matches!(b, J::Str(_)) {
        J::Str([js_string(a), js_string(b)].concat())
    } else {
        J::Num(a.num() + b.num())
    }
}

/// `String(v)` for the primitives `+` converts.
fn js_string(value: &J) -> Vec<u16> {
    match value {
        J::Undef => "undefined".encode_utf16().collect(),
        J::Null => "null".encode_utf16().collect(),
        J::Bool(b) => if *b { "true" } else { "false" }.encode_utf16().collect(),
        J::Num(n) => crate::js::number_to_string(*n).encode_utf16().collect(),
        J::Str(units) => units.clone(),
        J::Arr(items) => {
            let mut out = Vec::new();
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push(b',' as u16);
                }
                if !item.nullish() {
                    out.extend(js_string(item));
                }
            }
            out
        }
        J::Obj(_) => "[object Object]".encode_utf16().collect(),
    }
}

/// `SIDES.indexOf(side)`.
pub fn side_index(side: &J) -> i64 {
    SIDES
        .iter()
        .position(|s| side.is(s))
        .map_or(-1, |i| i as i64)
}

/// `along(point, direction, distance)` for a direction already read.
pub fn along(point: &J, (dx, dy): P, distance: f64) -> R<P> {
    Ok((point.x()? + dx * distance, point.y()? + dy * distance))
}

fn is_zero(v: &J) -> bool {
    matches!(v, J::Num(n) if *n == 0.0)
}

pub fn is_straight(piece: &J) -> R<bool> {
    let h0 = match piece {
        J::Null => {
            return Err(
                "TypeError: Cannot destructure property 'handleFrom' of 'piece' as it is null."
                    .into(),
            );
        }
        _ => piece.get("handleFrom")?,
    };
    let h1 = piece.get("handleTo")?;
    Ok(is_zero(&h0.get("x")?)
        && is_zero(&h0.get("y")?)
        && is_zero(&h1.get("x")?)
        && is_zero(&h1.get("y")?))
}

pub fn piece(from: J, to: J, handle_from: J, handle_to: J) -> J {
    obj(vec![
        ("from", from),
        ("to", to),
        ("handleFrom", handle_from),
        ("handleTo", handle_to),
    ])
}

pub fn straight_pieces(points: &[J]) -> J {
    J::Arr(
        points
            .iter()
            .skip(1)
            .enumerate()
            .map(|(index, to)| piece(points[index].clone(), to.clone(), zero(), zero()))
            .collect(),
    )
}

pub fn piece_length(piece: &J) -> R<f64> {
    let to = piece.get("to")?;
    let from = piece.get("from")?;
    Ok(hypot(to.x()? - from.x()?, to.y()? - from.y()?))
}

fn controls(piece: &J) -> R<(P, P)> {
    let a = destructure_piece(piece, "from")?;
    let b = piece.get("to")?;
    let hf = destructure_piece(piece, "handleFrom")?;
    let ht = piece.get("handleTo")?;
    Ok((
        (a.x()? + hf.x()?, a.y()? + hf.y()?),
        (b.x()? + ht.x()?, b.y()? + ht.y()?),
    ))
}

pub fn point_at(piece: &J, t: f64) -> R<P> {
    let a = destructure_piece(piece, "from")?;
    let b = piece.get("to")?;
    if is_straight(piece)? {
        let (ax, ay) = xy(&a)?;
        let (bx, by) = xy(&b)?;
        return Ok((ax + (bx - ax) * t, ay + (by - ay) * t));
    }
    let (c1, c2) = controls(piece)?;
    let (ax, ay) = xy(&a)?;
    let (bx, by) = xy(&b)?;
    let u = 1.0 - t;
    Ok((
        u * u * u * ax + 3.0 * u * u * t * c1.0 + 3.0 * u * t * t * c2.0 + t * t * t * bx,
        u * u * u * ay + 3.0 * u * u * t * c1.1 + 3.0 * u * t * t * c2.1 + t * t * t * by,
    ))
}

fn derivative_at(piece: &J, t: f64) -> R<P> {
    let (ax, ay) = xy(&piece.get("from")?)?;
    let (bx, by) = xy(&piece.get("to")?)?;
    let (c1, c2) = controls(piece)?;
    let u = 1.0 - t;
    Ok((
        3.0 * u * u * (c1.0 - ax) + 6.0 * u * t * (c2.0 - c1.0) + 3.0 * t * t * (bx - c2.0),
        3.0 * u * u * (c1.1 - ay) + 6.0 * u * t * (c2.1 - c1.1) + 3.0 * t * t * (by - c2.1),
    ))
}

pub fn sub_piece(p: &J, t0: f64, t1: f64) -> R<J> {
    let from = point_at(p, t0)?;
    let to = point_at(p, t1)?;
    if is_straight(p)? {
        return Ok(piece(jp(from), jp(to), zero(), zero()));
    }
    let span = (t1 - t0) / 3.0;
    let d0 = derivative_at(p, t0)?;
    let d1 = derivative_at(p, t1)?;
    Ok(piece(
        jp(from),
        jp(to),
        pt(d0.0 * span, d0.1 * span),
        pt(-d1.0 * span, -d1.1 * span),
    ))
}

pub fn exit_point(b: &J, from: P, toward: P) -> R<P> {
    let dx = toward.0 - from.0;
    let dy = toward.1 - from.1;
    let tx = if dx == 0.0 {
        f64::INFINITY
    } else {
        let edge = if dx > 0.0 {
            b.x()? + b.n("width")?
        } else {
            b.x()?
        };
        (edge - from.0) / dx
    };
    let ty = if dy == 0.0 {
        f64::INFINITY
    } else {
        let edge = if dy > 0.0 {
            b.y()? + b.n("height")?
        } else {
            b.y()?
        };
        (edge - from.1) / dy
    };
    let t = max(0.0, min(min(tx, ty), 1.0));
    Ok((from.0 + dx * t, from.1 + dy * t))
}

pub fn pieces_bounds(pieces: &J) -> R<J> {
    let (mut min_x, mut min_y) = (f64::INFINITY, f64::INFINITY);
    let (mut max_x, mut max_y) = (f64::NEG_INFINITY, f64::NEG_INFINITY);
    for p in pieces.iter_named("pieces")? {
        let samples = if is_straight(&p)? {
            1
        } else {
            CURVE_BOUND_SAMPLES
        };
        for step in 0..=samples {
            let (x, y) = point_at(&p, step as f64 / samples as f64)?;
            for (px, py) in [(x, y), (x + 0.0, y + 0.0)] {
                min_x = min(min_x, px);
                min_y = min(min_y, py);
                max_x = max(max_x, px);
                max_y = max(max_y, py);
            }
        }
    }
    Ok(if min_x == f64::INFINITY {
        obj(vec![
            ("x", J::Num(0.0)),
            ("y", J::Num(0.0)),
            ("width", J::Num(0.0)),
            ("height", J::Num(0.0)),
        ])
    } else {
        obj(vec![
            ("x", J::Num(min_x)),
            ("y", J::Num(min_y)),
            ("width", J::Num(max_x - min_x)),
            ("height", J::Num(max_y - min_y)),
        ])
    })
}

pub fn connector_network(pieces: &J, origin: &J, caps: &J) -> R<J> {
    let mut vertices: Vec<(f64, f64, Option<J>)> = Vec::new();
    let mut segments = Vec::new();
    let vertex_at = |vertices: &mut Vec<(f64, f64, Option<J>)>, point: &J| -> R<usize> {
        let x = point.x()? - origin.x()?;
        let y = point.y()? - origin.y()?;
        if let Some(last) = vertices.last()
            && (last.0 - x).abs() < EPSILON
            && (last.1 - y).abs() < EPSILON
        {
            return Ok(vertices.len() - 1);
        }
        vertices.push((x, y, None));
        Ok(vertices.len() - 1)
    };
    for p in pieces.iter_named("pieces")? {
        let start = vertex_at(&mut vertices, &destructure_piece(&p, "from")?)?;
        let end = vertex_at(&mut vertices, &p.get("to")?)?;
        if start == end {
            continue;
        }
        segments.push(obj(vec![
            ("start", J::Num(start as f64)),
            ("end", J::Num(end as f64)),
            (
                "tangentStart",
                J::Obj(destructure_piece(&p, "handleFrom")?.spread()),
            ),
            ("tangentEnd", J::Obj(p.get("handleTo")?.spread())),
        ]));
    }
    let count = vertices.len();
    if count > 1 {
        vertices[0].2 = Some(caps.get("start")?);
        vertices[count - 1].2 = Some(caps.get("end")?);
    }
    let vertices = vertices
        .into_iter()
        .map(|(x, y, cap)| {
            let mut v = vec![("x", J::Num(x)), ("y", J::Num(y))];
            if let Some(cap) = cap {
                v.push(("strokeCap", cap));
            }
            obj(v)
        })
        .collect();
    Ok(obj(vec![
        ("vertices", J::Arr(vertices)),
        ("segments", J::Arr(segments)),
        ("regions", J::Arr(Vec::new())),
    ]))
}

pub fn side_midpoint(b: &J, side: &J) -> R<P> {
    let (ox, oy) = outward_or_fail(side)?;
    Ok((
        b.x()? + (b.n("width")? * (ox + 1.0)) / 2.0,
        b.y()? + (b.n("height")? * (oy + 1.0)) / 2.0,
    ))
}

/// `sideMidpoint` as the bridge returns it: a string coordinate makes JS `+` concatenate.
pub fn side_midpoint_out(b: &J, side: &J) -> R<J> {
    let (x, y) = outward_or_fail(side)?;
    b.get("x")?;
    b.get("y")?;
    let half_x = (b.n("width")? * (x + 1.0)) / 2.0;
    let half_y = (b.n("height")? * (y + 1.0)) / 2.0;
    Ok(obj(vec![
        ("x", js_add(&b.get("x")?, &J::Num(half_x))),
        ("y", js_add(&b.get("y")?, &J::Num(half_y))),
    ]))
}

pub fn opposite(side: &J) -> &'static str {
    SIDES[((side_index(side) + 2) % 4) as usize]
}

pub fn sides_for(magnet: &J) -> Vec<&'static str> {
    if magnet.is("AUTO_HORIZONTAL") {
        return vec!["RIGHT", "LEFT"];
    }
    if let Some(side) = SIDES.iter().find(|side| magnet.is(side)) {
        return vec![side];
    }
    SIDES.to_vec()
}

pub fn attachment(end: &J, side: &J) -> R<J> {
    let b = end.get("box")?;
    if b.truthy() {
        side_midpoint_out(&b, side)
    } else {
        end.get("point")
    }
}

fn free_side(point: &J, from: &J) -> R<&'static str> {
    let dx = point.x()? - from.x()?;
    let dy = point.y()? - from.y()?;
    Ok(if dx.abs() >= dy.abs() {
        if dx >= 0.0 { "LEFT" } else { "RIGHT" }
    } else if dy >= 0.0 {
        "TOP"
    } else {
        "BOTTOM"
    })
}

fn anchors_of(end: &J) -> R<Vec<(&'static str, J)>> {
    let b = end.get("box")?;
    if !b.truthy() {
        let point = end.get("point")?;
        return Ok(SIDES.iter().map(|side| (*side, point.clone())).collect());
    }
    sides_for(&end.get("magnet")?)
        .into_iter()
        .map(|side| Ok((side, jp(side_midpoint(&b, &s(side))?))))
        .collect()
}

pub fn connector_sides(start: &J, end: &J) -> R<(&'static str, &'static str)> {
    if !start.get("box")?.truthy() && !end.get("box")?.truthy() {
        let side = free_side(&end.get("point")?, &start.get("point")?)?;
        return Ok((opposite(&s(side)), side));
    }
    let mut best = (f64::INFINITY, ("TOP", "TOP"));
    let mut from = start.get("point")?;
    let mut to = end.get("point")?;
    for (a_side, a_at) in anchors_of(start)? {
        for (b_side, b_at) in anchors_of(end)? {
            let distance = hypot(b_at.x()? - a_at.x()?, b_at.y()? - a_at.y()?);
            if distance >= best.0 - EPSILON {
                continue;
            }
            best = (distance, (a_side, b_side));
            from = a_at.clone();
            to = b_at;
        }
    }
    let (start_side, end_side) = best.1;
    if !start.get("box")?.truthy() {
        return Ok((free_side(&from, &to)?, end_side));
    }
    if !end.get("box")?.truthy() {
        return Ok((start_side, free_side(&to, &from)?));
    }
    Ok((start_side, end_side))
}

type Gaps = &'static [(f64, f64)];

const ROUND_GAP: Gaps = &[(1.0, 3.0), (2.0, 3.5), (4.0, 6.0), (8.0, 10.5)];
const ARROW_LINES_GAP: Gaps = &[(1.0, 3.0), (2.0, 3.5), (4.0, 6.5), (8.0, 10.5)];
const TRIANGLE_GAP: Gaps = &[(1.0, 3.0), (4.0, 4.5), (8.0, 6.5)];
const ON_EDGE: Gaps = &[(1.0, 0.0)];

fn cap_gaps(cap: &str) -> Option<(Gaps, Gaps)> {
    Some(match cap {
        "NONE" | "ROUND" | "SQUARE" => (ROUND_GAP, ROUND_GAP),
        "ARROW_LINES" => (ARROW_LINES_GAP, ARROW_LINES_GAP),
        "ARROW_EQUILATERAL" => (&[(1.0, 3.25)], &[(1.0, 2.75), (4.0, 3.34), (8.0, 3.39)]),
        "TRIANGLE_FILLED" => (TRIANGLE_GAP, TRIANGLE_GAP),
        "DIAMOND_FILLED" | "CIRCLE_FILLED" => (ON_EDGE, ON_EDGE),
        _ => return None,
    })
}

fn interpolate(table: Gaps, x: f64) -> f64 {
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

pub fn connector_end_gap(end: &J, stroke_weight: f64, at: &J) -> R<f64> {
    let cap = end.get("cap")?.key();
    if PROTOTYPE_KEYS.contains(&cap.as_str()) {
        return Err(if matches!(at.key().as_str(), "start" | "end") {
            "TypeError: Cannot read properties of undefined (reading '0')".into()
        } else {
            "TypeError: undefined is not iterable (cannot read property Symbol(Symbol.iterator))"
                .into()
        });
    }
    let (start, finish) = cap_gaps(&cap).ok_or_else(|| {
        format!(
            "TypeError: Cannot read properties of undefined (reading '{}')",
            at.key()
        )
    })?;
    let table = match at.key().as_str() {
        "start" => start,
        "end" => finish,
        _ if PROTOTYPE_KEYS.contains(&at.key().as_str()) => {
            return Err(
                "TypeError: undefined is not iterable (cannot read property Symbol(Symbol.iterator))"
                    .into(),
            );
        }
        _ => {
            return Err("TypeError: Cannot read properties of undefined (reading '0')".into());
        }
    };
    let gap = interpolate(table, stroke_weight);
    Ok(if gap > 0.0 {
        gap + end.n("outline")?
    } else {
        0.0
    })
}
