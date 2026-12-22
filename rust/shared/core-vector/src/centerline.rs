//! `centerline.ts`: circle fitting and thin-crescent detection.

use super::rt::*;

fn deg(y: f64, x: f64) -> f64 {
    (ferrigura_jsmath::node::atan2(y, x) * 180.0) / std::f64::consts::PI
}

pub fn fit_circle_arc(a: &[V]) -> R<V> {
    let pts = arg(a, 0);
    if lt(&get(&pts, "length")?, &num(3.0))? {
        return Ok(V::Null);
    }
    let length = len(&pts)?;
    let p1 = ati(&pts, 0)?;
    let p2 = at(&pts, &num((length / 2.0).floor()))?;
    let p3 = at(&pts, &num(length - 1.0))?;
    let g = |p: &V, k: &str| -> R<f64> { arith(&get(p, k)?) };
    let ax = g(&p2, "x")? - g(&p1, "x")?;
    let ay = g(&p2, "y")? - g(&p1, "y")?;
    let bx = g(&p3, "x")? - g(&p1, "x")?;
    let by = g(&p3, "y")? - g(&p1, "y")?;
    let d = 2.0 * (ax * by - ay * bx);
    if d.abs() < 1e-6 {
        return Ok(V::Null);
    }
    let sq_a = ax * ax + ay * ay;
    let sq_b = bx * bx + by * by;
    let ux = (by * sq_a - ay * sq_b) / d;
    let uy = (ax * sq_b - bx * sq_a) / d;
    let cx_v = add(&get(&p1, "x")?, &num(ux))?;
    let cy_v = add(&get(&p1, "y")?, &num(uy))?;
    let (cx, cy) = (arith(&cx_v)?, arith(&cy_v)?);
    let r = hypot(ux, uy);
    if !r.is_finite() || r <= 0.0 {
        return Ok(V::Null);
    }
    let tol = max(0.5, r * 0.01);
    for p in iterate(&pts, "pts")? {
        let dx = g(&p, "x")? - cx;
        if (hypot(dx, g(&p, "y")? - cy) - r).abs() > tol {
            return Ok(V::Null);
        }
    }
    let start = deg(g(&p1, "y")? - cy, g(&p1, "x")? - cx);
    let end = deg(g(&p3, "y")? - cy, g(&p3, "x")? - cx);
    let mid = deg(g(&p2, "y")? - cy, g(&p2, "x")? - cx);
    let norm = |a: f64| ((a % 360.0) + 360.0) % 360.0;
    let cw = norm(end - start);
    let ccw = -norm(start - end);
    let sweep = if norm(mid - start) <= cw { cw } else { ccw };
    Ok(obj(vec![
        ("cx", cx_v),
        ("cy", cy_v),
        ("r", num(r)),
        ("startAngleDeg", num(start)),
        ("sweepDeg", num(sweep)),
    ]))
}

pub fn is_closed_thin_crescent(a: &[V]) -> R<V> {
    let network = arg(a, 0);
    let vertices = super::curve::destructure_ref(&network, "vertices", "network")?;
    let segments = get_ref(&network, "segments")?;
    let count = get_ref(&vertices, "length")?.cloned();
    let cn = n(&count)?;
    if lt(&count, &num(6.0))?
        || cn % 2.0 != 0.0
        || !eq(get_ref(&segments, "length")?.as_v(), &count)
    {
        return Ok(V::Null);
    }
    let mut adj: Table<Vec<f64>> = Table::new();
    let mut i = 0.0;
    let count_segments = len(&segments)?;
    while i < count_segments {
        let s = at_ref(&segments, &num(i))?;
        for k in ["start", "end"] {
            let key = get_ref(&s, k)?.cloned();
            match adj.get_mut(&key) {
                Some(list) => list.push(i),
                None => adj.set(key, vec![i]),
            }
        }
        i += 1.0;
    }
    if !eq(&num(adj.len() as f64), &count) {
        return Ok(V::Null);
    }
    if adj.entries.iter().any(|(_, segs)| segs.len() != 2) {
        return Ok(V::Null);
    }
    let mut ordered = vec![num(0.0)];
    let mut visited = VSet::new();
    let mut current = num(0.0);
    while (ordered.len() as f64) < cn {
        let Some(segs) = adj.get(&current) else {
            return Ok(V::Null);
        };
        let Some(next_seg) = segs.iter().copied().find(|s| !visited.has(&num(*s))) else {
            return Ok(V::Null);
        };
        visited.add(num(next_seg));
        let seg = at_ref(&segments, &num(next_seg))?;
        let next = if eq(get_ref(&seg, "start")?.as_v(), &current) {
            get_ref(&seg, "end")?.cloned()
        } else {
            get_ref(&seg, "start")?.cloned()
        };
        ordered.push(next.clone());
        current = next;
    }
    let half = cn / 2.0;
    let total = cn as usize;
    let dist = |p: &V, q: &V| -> R<f64> {
        let a = at_ref(&vertices, p)?;
        let b = at_ref(&vertices, q)?;
        let dx = arith(get_ref(&a, "x")?.as_v())? - arith(get_ref(&b, "x")?.as_v())?;
        Ok(hypot(
            dx,
            arith(get_ref(&a, "y")?.as_v())? - arith(get_ref(&b, "y")?.as_v())?,
        ))
    };
    let mut paired = Vec::new();
    for i in 0..half as usize {
        paired.push(dist(&ordered[i], &ordered[total - 1 - i])?);
    }
    let mut along = 0.0;
    for i in 0..(half as usize).saturating_sub(1) {
        along += dist(&ordered[i], &ordered[i + 1])?;
    }
    if along <= 0.0 {
        return Ok(V::Null);
    }
    let avg = paired.iter().fold(0.0, |s, v| s + v) / half;
    if avg > along * 0.5 {
        return Ok(V::Null);
    }
    let variance = paired
        .iter()
        .fold(0.0, |s, v| s + ferrigura_jsmath::node::pow(v - avg, 2.0))
        / half;
    let std_dev = variance.sqrt();
    if avg > 0.0 && std_dev / avg > 0.5 {
        return Ok(V::Null);
    }
    Ok(obj(vec![("ordered", arr(ordered))]))
}
