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
    for index in iterate(segment_indices, "segmentIndices")? {
        let segment = at_method(&get(network, "segments")?, &index, "network.segments")?;
        if !truthy(&segment) {
            continue;
        }
        points.add(get(&segment, "start")?);
        points.add(get(&segment, "end")?);
    }
    let mut out = Vec::new();
    for index in points.items() {
        if le(&num(0.0), &index)? && lt(&index, &get(&get(network, "vertices")?, "length")?)? {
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
