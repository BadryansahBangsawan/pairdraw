//! `point-transform.ts`: point boxes, corners and rotation for selected vector points.

use super::rt::*;

/// `new Set(value)` items.
fn set_items(value: &V) -> R<Vec<V>> {
    match value {
        V::Undefined | V::Null => Ok(vec![]),
        V::Object(_) => Err(
            "TypeError: object is not iterable (cannot read property Symbol(Symbol.iterator))"
                .into(),
        ),
        other => iterate(other, "value"),
    }
}

fn selected(network: &V, vertex_indices: &V, segment_indices: &V) -> R<V> {
    let mut points = VSet::from_items(set_items(vertex_indices)?);
    for index in items_ref(segment_indices, "segmentIndices")?.iter() {
        let segments = get_ref(network, "segments")?;
        let segment = at_method_ref(&segments, index, "network.segments")?;
        if !truthy(&segment) {
            continue;
        }
        points.add(get_ref(&segment, "start")?.cloned());
        points.add(get_ref(&segment, "end")?.cloned());
    }
    let mut out = Vec::new();
    for index in points.items() {
        let vertices = get_ref(network, "vertices")?;
        if le(&num(0.0), &index)? && lt(&index, get_ref(&vertices, "length")?.as_v())? {
            out.push(index);
        }
    }
    Ok(arr(out))
}

pub fn transform_box_points(a: &[V]) -> R<V> {
    let (network, vi, si) = (arg(a, 0), arg(a, 1), arg(a, 2));
    let total = add(&get(&vi, "size")?, &get(&si, "size")?)?;
    if lt(&total, &num(2.0))? {
        return Ok(arr(vec![]));
    }
    selected(&network, &vi, &si)
}

pub fn vector_points_box(a: &[V]) -> R<V> {
    let (vertices, points) = (arg(a, 0), arg(a, 1));
    if lt(&get(&points, "length")?, &num(2.0))? {
        return Ok(V::Null);
    }
    let (mut min_x, mut min_y) = (f64::INFINITY, f64::INFINITY);
    let (mut max_x, mut max_y) = (f64::NEG_INFINITY, f64::NEG_INFINITY);
    for index in iterate(&points, "points")? {
        let vertex = at(&vertices, &index)?;
        let xv = super::curve::destructure(&vertex, "x", "vertices[index]")?;
        let (x, y) = (n(&xv)?, n(&get(&vertex, "y")?)?);
        min_x = min(min_x, x);
        min_y = min(min_y, y);
        max_x = max(max_x, x);
        max_y = max(max_y, y);
    }
    Ok(obj(vec![
        ("x", num(min_x)),
        ("y", num(min_y)),
        ("width", num(max_x - min_x)),
        ("height", num(max_y - min_y)),
    ]))
}

/// `Matrix.mapPoints(matrix, points)`.
fn map_points(matrix: &V, points: &[V]) -> R<Vec<f64>> {
    let m = |i: usize| -> R<V> { ati(matrix, i) };
    let mut out = Vec::new();
    for pair in points.chunks(2) {
        let (x, y) = (n(&pair[0])?, n(&pair[1])?);
        let row = |a: usize| -> R<f64> {
            let first = arith(&m(a)?)? * x;
            let base = first + arith(&m(a + 1)?)? * y;
            n(&add(&num(base), &m(a + 2)?)?)
        };
        let denom = row(6)?;
        let xt = row(0)?;
        let yt = row(3)?;
        out.push(xt / denom);
        out.push(yt / denom);
    }
    Ok(out)
}

pub fn box_corners(a: &[V]) -> R<V> {
    let rect = arg(a, 0);
    let matrix = arg_or(a, 1, nums(&[1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0]));
    let x = super::curve::destructure(&rect, "x", "box")?;
    let y = get(&rect, "y")?;
    let width = get(&rect, "width")?;
    let height = get(&rect, "height")?;
    let right = add(&x, &width)?;
    let bottom = add(&y, &height)?;
    let corners = map_points(
        &matrix,
        &[
            x.clone(),
            y.clone(),
            right.clone(),
            y,
            right,
            bottom.clone(),
            x,
            bottom,
        ],
    )?;
    Ok(arr((0..4)
        .map(|i| ptn(corners[2 * i], corners[2 * i + 1]))
        .collect()))
}

pub fn rotation_about(a: &[V]) -> R<V> {
    let (center, from, to) = (arg(a, 0), arg(a, 1), arg(a, 2));
    let snap = n(&arg_or(a, 3, num(0.0)))?;
    let d = |p: &V, k: &str| -> R<f64> { Ok(arith(&get(p, k)?)? - arith(&get(&center, k)?)?) };
    let ty = d(&to, "y")?;
    let first = ferrigura_jsmath::node::atan2(ty, d(&to, "x")?);
    let fy = d(&from, "y")?;
    let angle = first - ferrigura_jsmath::node::atan2(fy, d(&from, "x")?);
    if snap <= 0.0 {
        return Ok(num(angle));
    }
    let step = (snap * std::f64::consts::PI) / 180.0;
    Ok(num(crate::js::math_round(angle / step) * step))
}

/// `Matrix.rotated(radians, px, py)`.
pub fn rotated(radians: f64, px: f64, py: f64) -> V {
    let s = ferrigura_jsmath::node::sin(radians);
    let c = ferrigura_jsmath::node::cos(radians);
    nums(&[
        c,
        -s,
        s * py + (1.0 - c) * px,
        s,
        c,
        -s * px + (1.0 - c) * py,
        0.0,
        0.0,
        1.0,
    ])
}

pub fn rotate_box_matrix(a: &[V]) -> R<V> {
    let center = arg(a, 0);
    let angle = n(&arg(a, 1))?;
    let coord = |k: &str| -> R<f64> {
        let v = get(&center, k)?;
        if matches!(v, V::Undefined) {
            Ok(0.0)
        } else {
            n(&v)
        }
    };
    let px = coord("x")?;
    Ok(rotated(angle, px, coord("y")?))
}

/// `matrix[i]` as a number.
fn matrix_at(matrix: &V, i: usize) -> R<f64> {
    n(&ati(matrix, i)?)
}

/// `new Set(value)`: its items, or the `TypeError` the constructor throws for a value without an
/// iterator (a null or undefined value makes an empty set).
pub(super) fn set_of(value: &V) -> R<VSet> {
    let message = |kind: &str| {
        format!("TypeError: {kind} is not iterable (cannot read property Symbol(Symbol.iterator))")
    };
    match value {
        V::Undefined | V::Null => Ok(VSet::new()),
        V::Object(_) | V::Date(_) => Err(message("object")),
        V::Number(_) | V::Bool(_) | V::BigInt(_) => {
            let text = js_value::ops::to_js_string(value)
                .map(|units| String::from_utf16_lossy(&units))
                .unwrap_or_default();
            let kind = match value {
                V::Bool(_) => "boolean",
                V::BigInt(_) => return Err(message("bigint")),
                _ => "number",
            };
            Err(message(&format!("{kind} {text}")))
        }
        other => Ok(VSet::from_items(iterate(other, "value")?)),
    }
}

/// The linear part of `matrix`, applied to a vector: `{x: m0*x + m1*y, y: m3*x + m4*y}`.
fn linear(matrix: &V, v: &V) -> R<V> {
    let x = n(&get(v, "x")?)?;
    let y = n(&get(v, "y")?)?;
    let (m0, m1, m3, m4) = (
        matrix_at(matrix, 0)?,
        matrix_at(matrix, 1)?,
        matrix_at(matrix, 3)?,
        matrix_at(matrix, 4)?,
    );
    Ok(ptn(m0 * x + m1 * y, m3 * x + m4 * y))
}

/// `transformVectorPoints(network, points, matrix)` (`point-transform.ts:86`).
pub fn transform_vector_points(a: &[V]) -> R<V> {
    let (network, points, matrix) = (arg(a, 0), arg(a, 1), arg(a, 2));
    let moved = set_of(&points)?;
    let mut next = super::edit::clone_network(&network)?;
    let mut vertices = get(&next, "vertices")?;
    for index in moved.items() {
        let vertex = at_method(&vertices, &index, "next.vertices")?;
        if !truthy(&vertex) {
            continue;
        }
        let mapped = map_points(&matrix, &[get(&vertex, "x")?, get(&vertex, "y")?])?;
        set(
            &mut vertices,
            &index,
            spread_with(&vertex, vec![("x", num(mapped[0])), ("y", num(mapped[1]))]),
        )?;
    }
    super::rt::set_key(&mut next, "vertices", vertices)?;
    let mut segments = get(&next, "segments")?;
    if let V::Array(items) = &mut segments {
        for segment in items.iter_mut() {
            if moved.has(get_ref(segment, "start")?.as_v()) {
                let tangent = linear(&matrix, get_ref(segment, "tangentStart")?.as_v())?;
                super::rt::set_key(segment, "tangentStart", tangent)?;
            }
            if moved.has(get_ref(segment, "end")?.as_v()) {
                let tangent = linear(&matrix, get_ref(segment, "tangentEnd")?.as_v())?;
                super::rt::set_key(segment, "tangentEnd", tangent)?;
            }
        }
    } else {
        let entries = array(&segments, "entries", "next.segments")?;
        for (position, segment) in entries.into_iter().enumerate() {
            let mut updated = segment;
            if moved.has(get_ref(&updated, "start")?.as_v()) {
                let tangent = linear(&matrix, get_ref(&updated, "tangentStart")?.as_v())?;
                super::rt::set_key(&mut updated, "tangentStart", tangent)?;
            }
            if moved.has(get_ref(&updated, "end")?.as_v()) {
                let tangent = linear(&matrix, get_ref(&updated, "tangentEnd")?.as_v())?;
                super::rt::set_key(&mut updated, "tangentEnd", tangent)?;
            }
            set(&mut segments, &num(position as f64), updated)?;
        }
    }
    super::rt::set_key(&mut next, "segments", segments)?;
    Ok(next)
}

/// `handle.includes(letter)`; a handle that is not a string fails as `.includes` on it does.
fn handle_has(handle: &V, letter: char) -> R<bool> {
    match handle {
        V::String(text) => Ok(text.contains(&(letter as u16))),
        V::Array(items) => {
            let needle = s(&letter.to_string());
            Ok(items.iter().any(|item| same(item, &needle)))
        }
        V::Undefined => {
            Err("TypeError: Cannot read properties of undefined (reading 'includes')".to_owned())
        }
        V::Null => Err("TypeError: Cannot read properties of null (reading 'includes')".to_owned()),
        _ => Err("TypeError: handle.includes is not a function".to_owned()),
    }
}

/// `handleSides(handle)` (`point-transform.ts:112`): which way a handle moves its sides.
fn handle_sides(handle: &V) -> R<(f64, f64)> {
    let side = |forward: char, back: char| -> R<f64> {
        if handle_has(handle, forward)? {
            Ok(1.0)
        } else if handle_has(handle, back)? {
            Ok(-1.0)
        } else {
            Ok(0.0)
        }
    };
    Ok((side('e', 'w')?, side('s', 'n')?))
}

/// `FLAT_SIDE` (`point-transform.ts:9`).
const FLAT_SIDE: f64 = 1e-6;

/// `scalesBox(box, handle)` (`point-transform.ts:131`).
pub fn scales_box(a: &[V]) -> R<V> {
    let (r#box, handle) = (arg(a, 0), arg(a, 1));
    let (x, y) = handle_sides(&handle)?;
    Ok(V::Bool(
        (x != 0.0 && n(&get(&r#box, "width")?)? >= FLAT_SIDE)
            || (y != 0.0 && n(&get(&r#box, "height")?)? >= FLAT_SIDE),
    ))
}

/// `axisScale(side, length, offset, fromCenter)` (`point-transform.ts:121`).
fn axis_scale(side: f64, length: f64, offset: f64, from_center: bool) -> Option<f64> {
    if side == 0.0 || length < FLAT_SIDE {
        return None;
    }
    Some((length + side * offset * if from_center { 2.0 } else { 1.0 }) / length)
}

/// `Matrix.scaled(sx, sy, px, py)`.
fn scaled(sx: f64, sy: f64, px: f64, py: f64) -> V {
    nums(&[sx, 0.0, px - sx * px, 0.0, sy, py - sy * py, 0.0, 0.0, 1.0])
}

/// `scaleBoxMatrix(box, handle, offset, options)` (`point-transform.ts:142`).
pub fn scale_box_matrix(a: &[V]) -> R<V> {
    let (r#box, handle, offset) = (arg(a, 0), arg(a, 1), arg(a, 2));
    let options = arg_or(a, 3, obj(vec![]));
    let nullish = |value: V, fallback: V| match value {
        V::Undefined | V::Null => fallback,
        other => other,
    };
    let from_center = truthy(&nullish(get(&options, "fromCenter")?, V::Bool(false)));
    let uniform = truthy(&get(&options, "uniform")?);
    let (sides_x, sides_y) = handle_sides(&handle)?;
    let width = n(&get(&r#box, "width")?)?;
    let height = n(&get(&r#box, "height")?)?;
    let offset_x = n(&get(&offset, "x")?)?;
    let offset_y = n(&get(&offset, "y")?)?;
    let mut sx = axis_scale(sides_x, width, offset_x, from_center);
    let mut sy = axis_scale(sides_y, height, offset_y, from_center);
    if uniform {
        let scale = match (sx, sy) {
            (Some(x), Some(y)) => {
                if (x - 1.0).abs() >= (y - 1.0).abs() {
                    Some(x)
                } else {
                    Some(y)
                }
            }
            (x, y) => x.or(y),
        };
        sx = scale;
        sy = scale;
    }
    let x = n(&get(&r#box, "x")?)?;
    let y = n(&get(&r#box, "y")?)?;
    let center = (x + width / 2.0, y + height / 2.0);
    let anchor = |side: f64, start: f64, length: f64, middle: f64| {
        if from_center || side == 0.0 {
            middle
        } else if side > 0.0 {
            start
        } else {
            start + length
        }
    };
    Ok(scaled(
        sx.unwrap_or(1.0),
        sy.unwrap_or(1.0),
        anchor(sides_x, x, width, center.0),
        anchor(sides_y, y, height, center.1),
    ))
}
