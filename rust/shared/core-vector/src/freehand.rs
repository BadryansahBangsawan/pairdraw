//! `freehand.ts`: simplifying pencil strokes and building their networks.

use super::rt::*;

fn distance_to_line(p: &V, a: &V, b: &V) -> R<f64> {
    let dx = arith(&get(b, "x")?)? - arith(&get(a, "x")?)?;
    let dy = arith(&get(b, "y")?)? - arith(&get(a, "y")?)?;
    let length = hypot(dx, dy);
    if length == 0.0 {
        let x = arith(&get(p, "x")?)? - arith(&get(a, "x")?)?;
        return Ok(hypot(x, arith(&get(p, "y")?)? - arith(&get(a, "y")?)?));
    }
    let px = arith(&get(p, "x")?)? - arith(&get(a, "x")?)?;
    let py = arith(&get(p, "y")?)? - arith(&get(a, "y")?)?;
    Ok((px * dy - py * dx).abs() / length)
}

fn keep_farthest(
    points: &[V],
    first: usize,
    last: usize,
    tolerance: f64,
    kept: &mut Vec<usize>,
) -> R<()> {
    let mut farthest: Option<usize> = None;
    let mut distance = tolerance;
    for i in first + 1..last {
        let d = distance_to_line(&points[i], &points[first], &points[last])?;
        if d > distance {
            distance = d;
            farthest = Some(i);
        }
    }
    let Some(f) = farthest else {
        return Ok(());
    };
    keep_farthest(points, first, f, tolerance, kept)?;
    kept.push(f);
    keep_farthest(points, f, last, tolerance, kept)
}

fn copy(p: &V) -> V {
    V::Object(spread(p))
}

pub fn simplify_freehand(a: &[V]) -> R<V> {
    let points = arg(a, 0);
    let tolerance = n(&arg(a, 1))?;
    let closed = truthy(&arg_or(a, 2, V::Bool(false)));
    let all = array(&points, "filter", "points")?;
    let mut distinct = Vec::new();
    for (i, point) in all.iter().enumerate() {
        let keep = i == 0 || {
            let prev = at(&points, &num(i as f64 - 1.0))?;
            !eq(&get(point, "x")?, &get(&prev, "x")?) || {
                let prev = at(&points, &num(i as f64 - 1.0))?;
                !eq(&get(point, "y")?, &get(&prev, "y")?)
            }
        };
        if keep {
            distinct.push(point.clone());
        }
    }
    if distinct.len() <= 2 {
        return Ok(arr(distinct.iter().map(copy).collect()));
    }
    let (first, last) = (&distinct[0], &distinct[distinct.len() - 1]);
    let mut straight = true;
    for point in &distinct {
        let d = distance_to_line(point, first, last)?;
        if d > tolerance || d.is_nan() || tolerance.is_nan() {
            straight = false;
            break;
        }
    }
    if straight {
        return Ok(arr(vec![copy(first), copy(last)]));
    }
    let mut kept: Vec<usize> = if closed { vec![0] } else { vec![0, 1] };
    keep_farthest(
        &distinct,
        kept.len() - 1,
        distinct.len() - 1,
        tolerance,
        &mut kept,
    )?;
    kept.push(distinct.len() - 1);
    Ok(arr(kept.iter().map(|i| copy(&distinct[*i])).collect()))
}

fn lerp(a: &V, b: &V, scale: f64) -> R<V> {
    let x = (arith(&get(b, "x")?)? - arith(&get(a, "x")?)?) * scale;
    let y = (arith(&get(b, "y")?)? - arith(&get(a, "y")?)?) * scale;
    Ok(ptn(x, y))
}

fn knot(prev: &V, point: &V, next: &V, k: &str) -> R<f64> {
    let p = get(prev, k)?;
    let c = arith(&get(point, k)?)?;
    let sum = add(&add(&p, &num(4.0 * c))?, &get(next, k)?)?;
    Ok(arith(&sum)? / 6.0)
}

fn network(vertices: Vec<V>, segments: Vec<V>) -> V {
    obj(vec![
        ("vertices", arr(vertices)),
        ("segments", arr(segments)),
        ("regions", arr(vec![])),
    ])
}

fn segment(start: f64, end: f64, ts: V, te: V) -> V {
    obj(vec![
        ("start", num(start)),
        ("end", num(end)),
        ("tangentStart", ts),
        ("tangentEnd", te),
    ])
}

fn vertex(x: V, y: V) -> V {
    obj(vec![("x", x), ("y", y), ("handleMirroring", s("ANGLE"))])
}

fn closed_network(controls: &V) -> R<V> {
    if matches!(controls, V::String(_)) {
        return Err("TypeError: q.map is not a function".into());
    }
    let q = array(controls, "slice", "controls")?;
    let q = &q[..q.len() - 1];
    let m = q.len() as i64;
    let at_i = |i: i64| -> V { q[((i + m) % m) as usize].clone() };
    let mut vertices = Vec::new();
    for (i, point) in q.iter().enumerate() {
        let i = i as i64;
        let x = knot(&at_i(i - 1), point, &at_i(i + 1), "x")?;
        let y = knot(&at_i(i - 1), point, &at_i(i + 1), "y")?;
        vertices.push(vertex(num(x), num(y)));
    }
    let mut segments = Vec::new();
    for i in 0..m {
        let ts = lerp(&at_i(i - 1), &at_i(i + 1), 1.0 / 6.0)?;
        let te = lerp(&at_i(i + 2), &at_i(i), 1.0 / 6.0)?;
        segments.push(segment(i as f64, ((i + 1) % m) as f64, ts, te));
    }
    Ok(network(vertices, segments))
}

pub fn freehand_network(a: &[V]) -> R<V> {
    let controls = arg(a, 0);
    let closed = truthy(&arg_or(a, 1, V::Bool(false)));
    if closed && lt(&num(3.0), &get(&controls, "length")?)? {
        return closed_network(&controls);
    }
    let q = iterate(&controls, "controls")?;
    let n = q.len() as i64 - 1;
    if n < 1 {
        return Ok(network(
            q.iter().map(|p| V::Object(spread(p))).collect(),
            vec![],
        ));
    }
    let mut vertices = Vec::new();
    for (i, point) in q.iter().enumerate() {
        let i = i as i64;
        if i == 0 || i == n {
            let (x, y) = xy(point)?;
            vertices.push(vertex(x, y));
        } else {
            let (prev, next) = (&q[(i - 1) as usize], &q[(i + 1) as usize]);
            let x = knot(prev, point, next, "x")?;
            let y = knot(prev, point, next, "y")?;
            vertices.push(vertex(num(x), num(y)));
        }
    }
    let mut segments = Vec::new();
    if n == 1 {
        segments.push(segment(0.0, 1.0, ptn(0.0, 0.0), ptn(0.0, 0.0)));
    } else {
        let g = |i: i64| -> &V { &q[i as usize] };
        for i in 0..n {
            let ts = if i == 0 {
                lerp(g(0), g(1), 1.0 / 3.0)?
            } else {
                lerp(g(i - 1), g(i + 1), 1.0 / 6.0)?
            };
            let te = if i + 1 == n {
                lerp(g(n), g(n - 1), 1.0 / 3.0)?
            } else {
                lerp(g(i + 2), g(i), 1.0 / 6.0)?
            };
            segments.push(segment(i as f64, (i + 1) as f64, ts, te));
        }
    }
    Ok(network(vertices, segments))
}
