//! `curve-math.ts`: cubic evaluation, splitting, extrema, bounds and nearest points.

use super::rt::*;

pub fn eval(p: [f64; 8], t: f64) -> (f64, f64) {
    let [p0x, p0y, p1x, p1y, p2x, p2y, p3x, p3y] = p;
    let mt = 1.0 - t;
    let mt2 = mt * mt;
    let t2 = t * t;
    let a = mt2 * mt;
    let b = 3.0 * mt2 * t;
    let c = 3.0 * mt * t2;
    let d = t2 * t;
    (
        a * p0x + b * p1x + c * p2x + d * p3x,
        a * p0y + b * p1y + c * p2y + d * p3y,
    )
}

pub fn eval_cubic(a: &[V]) -> R<V> {
    let mut p = [0.0; 8];
    for (i, slot) in p.iter_mut().enumerate() {
        *slot = n(&arg(a, i))?;
    }
    let (x, y) = eval(p, n(&arg(a, 8))?);
    Ok(ptn(x, y))
}

/// The eight coordinates of four control points, read as `evalCubic(p0.x, p0.y, ...)` reads them.
pub fn coords(points: [&V; 4]) -> R<[f64; 8]> {
    let mut out = [0.0; 8];
    for (i, p) in points.iter().enumerate() {
        let (x, y) = nxy(p)?;
        out[2 * i] = x;
        out[2 * i + 1] = y;
    }
    Ok(out)
}

pub fn split_cubic_at(a: &[V]) -> R<V> {
    split(
        &arg(a, 0),
        &arg(a, 1),
        &arg(a, 2),
        &arg(a, 3),
        n(&arg(a, 4))?,
    )
}

pub fn split(p0: &V, cp1: &V, cp2: &V, p3: &V, t: f64) -> R<V> {
    let (p0, cp1, cp2, p3) = (p0.clone(), cp1.clone(), cp2.clone(), p3.clone());
    let mt = 1.0 - t;
    let g = |p: &V, k: &str| -> R<f64> { n(&get(p, k)?) };
    let m01x = mt * g(&p0, "x")? + t * g(&cp1, "x")?;
    let m01y = mt * g(&p0, "y")? + t * g(&cp1, "y")?;
    let m12x = mt * g(&cp1, "x")? + t * g(&cp2, "x")?;
    let m12y = mt * g(&cp1, "y")? + t * g(&cp2, "y")?;
    let m23x = mt * g(&cp2, "x")? + t * g(&p3, "x")?;
    let m23y = mt * g(&cp2, "y")? + t * g(&p3, "y")?;
    let m012x = mt * m01x + t * m12x;
    let m012y = mt * m01y + t * m12y;
    let m123x = mt * m12x + t * m23x;
    let m123y = mt * m12y + t * m23y;
    let mx = mt * m012x + t * m123x;
    let my = mt * m012y + t * m123y;
    let (p0x, p0y) = xy(&p0)?;
    let left = obj(vec![
        ("p0", pt(p0x, p0y)),
        ("cp1", ptn(m01x, m01y)),
        ("cp2", ptn(m012x, m012y)),
        ("p3", ptn(mx, my)),
    ]);
    let (p3x, p3y) = xy(&p3)?;
    let right = obj(vec![
        ("p0", ptn(mx, my)),
        ("cp1", ptn(m123x, m123y)),
        ("cp2", ptn(m23x, m23y)),
        ("p3", pt(p3x, p3y)),
    ]);
    Ok(obj(vec![("left", left), ("right", right)]))
}

/// `segmentToAbsolute` as its four points.
pub fn absolute(network: &V, index: &V) -> R<[V; 4]> {
    let segments = get_ref(network, "segments")?;
    let seg = at_ref(&segments, index)?;
    let vertices = get_ref(network, "vertices")?;
    let v0 = at_ref(&vertices, get_ref(&seg, "start")?.as_v())?;
    let v1 = at_ref(&vertices, get_ref(&seg, "end")?.as_v())?;
    let p0 = pt(get_ref(&v0, "x")?.cloned(), get_ref(&v0, "y")?.cloned());
    let ts = get_ref(&seg, "tangentStart")?;
    let cp1x = add(get_ref(&v0, "x")?.as_v(), get_ref(&ts, "x")?.as_v())?;
    let cp1y = add(get_ref(&v0, "y")?.as_v(), get_ref(&ts, "y")?.as_v())?;
    let te = get_ref(&seg, "tangentEnd")?;
    let cp2x = add(get_ref(&v1, "x")?.as_v(), get_ref(&te, "x")?.as_v())?;
    let cp2y = add(get_ref(&v1, "y")?.as_v(), get_ref(&te, "y")?.as_v())?;
    let p3 = pt(get_ref(&v1, "x")?.cloned(), get_ref(&v1, "y")?.cloned());
    Ok([p0, pt(cp1x, cp1y), pt(cp2x, cp2y), p3])
}

fn cubic_points(p: [V; 4]) -> V {
    let [p0, cp1, cp2, p3] = p;
    obj(vec![("p0", p0), ("cp1", cp1), ("cp2", cp2), ("p3", p3)])
}

pub fn segment_to_absolute(a: &[V]) -> R<V> {
    Ok(cubic_points(absolute(&arg(a, 0), &arg(a, 1))?))
}

/// `isLineSegment(seg)`.
pub fn is_line(seg: &V) -> R<bool> {
    let ts = get_ref(seg, "tangentStart")?;
    if !eq(get_ref(&ts, "x")?.as_v(), &num(0.0)) {
        return Ok(false);
    }
    if !eq(get_ref(&ts, "y")?.as_v(), &num(0.0)) {
        return Ok(false);
    }
    let te = get_ref(seg, "tangentEnd")?;
    if !eq(get_ref(&te, "x")?.as_v(), &num(0.0)) {
        return Ok(false);
    }
    Ok(eq(get_ref(&te, "y")?.as_v(), &num(0.0)))
}

pub fn is_line_segment(a: &[V]) -> R<V> {
    Ok(V::Bool(is_line(&arg(a, 0))?))
}

pub fn extrema(p0: f64, p1: f64, p2: f64, p3: f64) -> Vec<f64> {
    let a = -p0 + 3.0 * p1 - 3.0 * p2 + p3;
    let b = 2.0 * (p0 - 2.0 * p1 + p2);
    let c = -p0 + p1;
    let mut results = Vec::new();
    const EPS: f64 = 1e-12;
    if a.abs() < EPS {
        if b.abs() > EPS {
            let t = -c / b;
            if t > 0.0 && t < 1.0 {
                results.push(t);
            }
        }
    } else {
        let disc = b * b - 4.0 * a * c;
        if disc >= 0.0 {
            let sq = disc.sqrt();
            let t1 = (-b + sq) / (2.0 * a);
            let t2 = (-b - sq) / (2.0 * a);
            if t1 > 0.0 && t1 < 1.0 {
                results.push(t1);
            }
            if t2 > 0.0 && t2 < 1.0 && (t2 - t1).abs() > EPS {
                results.push(t2);
            }
        }
    }
    results
}

pub fn cubic_extrema(a: &[V]) -> R<V> {
    let p = [
        n(&arg(a, 0))?,
        n(&arg(a, 1))?,
        n(&arg(a, 2))?,
        n(&arg(a, 3))?,
    ];
    Ok(nums(&extrema(p[0], p[1], p[2], p[3])))
}

/// `const { name } = value`, reading the property by reference when possible.
pub fn destructure_ref<'a>(value: &'a V, name: &str, label: &str) -> R<Ref<'a>> {
    match value {
        V::Undefined | V::Null => destructure(value, name, label).map(Ref::Owned),
        _ => get_ref(value, name),
    }
}

/// `const { a, b } = value` for the first property, named `label`.
pub fn destructure(value: &V, name: &str, label: &str) -> R<V> {
    match value {
        V::Undefined | V::Null => {
            let what = if matches!(value, V::Null) {
                "null"
            } else {
                "undefined"
            };
            Err(format!(
                "TypeError: Cannot destructure property '{name}' of '{label}' as it is {what}."
            ))
        }
        _ => get(value, name),
    }
}

/// `computeAccurateBounds(network)` as `[x, y, width, height]` values.
pub fn bounds(network: &V) -> R<[V; 4]> {
    let vertices = destructure_ref(network, "vertices", "network")?;
    let segments = get_ref(network, "segments")?;
    if len(&vertices)? == 0.0 {
        return Ok([num(0.0), num(0.0), num(0.0), num(0.0)]);
    }
    let mut min_x = num(f64::INFINITY);
    let mut min_y = num(f64::INFINITY);
    let mut max_x = num(f64::NEG_INFINITY);
    let mut max_y = num(f64::NEG_INFINITY);
    let mut update = |x: &V, y: &V| -> R<()> {
        if lt(x, &min_x)? {
            min_x = x.clone();
        }
        if lt(y, &min_y)? {
            min_y = y.clone();
        }
        if lt(&max_x, x)? {
            max_x = x.clone();
        }
        if lt(&max_y, y)? {
            max_y = y.clone();
        }
        Ok(())
    };
    for v in items_ref(&vertices, "vertices")?.iter() {
        let (x, y) = xy(v)?;
        update(&x, &y)?;
    }
    let count = len(&segments)?;
    let mut i = 0.0;
    while i < count {
        let [p0, cp1, cp2, p3] = absolute(network, &num(i))?;
        let c = coords([&p0, &cp1, &cp2, &p3])?;
        for t in extrema(c[0], c[2], c[4], c[6]) {
            let (x, y) = eval(c, t);
            update(&num(x), &num(y))?;
        }
        for t in extrema(c[1], c[3], c[5], c[7]) {
            let (x, y) = eval(c, t);
            update(&num(x), &num(y))?;
        }
        i += 1.0;
    }
    let width = num(arith(&max_x)? - arith(&min_x)?);
    let height = num(arith(&max_y)? - arith(&min_y)?);
    Ok([min_x, min_y, width, height])
}

pub fn rect(b: [V; 4]) -> V {
    let [x, y, w, h] = b;
    obj(vec![("x", x), ("y", y), ("width", w), ("height", h)])
}

pub fn compute_accurate_bounds(a: &[V]) -> R<V> {
    Ok(rect(bounds(&arg(a, 0))?))
}

/// `{ t, x, y, distance }`.
type Nearest = (f64, V, V, f64);

fn nearest_cubic(px: f64, py: f64, points: [&V; 4], samples: f64) -> R<Nearest> {
    let c = coords(points)?;
    let mut best_t = 0.0;
    let mut best = f64::INFINITY;
    let mut i = 0.0;
    while i <= samples {
        let t = i / samples;
        let (x, y) = eval(c, t);
        let (dx, dy) = (x - px, y - py);
        let d = dx * dx + dy * dy;
        if d < best {
            best = d;
            best_t = t;
        }
        i += 1.0;
    }
    let mut lo = max(0.0, best_t - 1.0 / samples);
    let mut hi = min(1.0, best_t + 1.0 / samples);
    for _ in 0..5 {
        let step = (hi - lo) / 4.0;
        let mut local_t = lo;
        let mut local = f64::INFINITY;
        for i in 0..=4 {
            let t = lo + step * f64::from(i);
            let (x, y) = eval(c, t);
            let (dx, dy) = (x - px, y - py);
            let d = dx * dx + dy * dy;
            if d < local {
                local = d;
                local_t = t;
            }
        }
        best_t = local_t;
        best = local;
        lo = max(0.0, best_t - step);
        hi = min(1.0, best_t + step);
    }
    let (x, y) = eval(c, best_t);
    Ok((best_t, num(x), num(y), best.sqrt()))
}

fn nearest_obj(r: Nearest) -> Vec<(&'static str, V)> {
    vec![
        ("t", num(r.0)),
        ("x", r.1),
        ("y", r.2),
        ("distance", num(r.3)),
    ]
}

pub fn nearest_point_on_cubic(a: &[V]) -> R<V> {
    let samples = n(&arg_or(a, 6, num(64.0)))?;
    let (p0, cp1, cp2, p3) = (arg(a, 2), arg(a, 3), arg(a, 4), arg(a, 5));
    let r = nearest_cubic(
        n(&arg(a, 0))?,
        n(&arg(a, 1))?,
        [&p0, &cp1, &cp2, &p3],
        samples,
    )?;
    Ok(obj(nearest_obj(r)))
}

fn nearest_line(px: f64, py: f64, p0: &V, p1: &V) -> R<Nearest> {
    let dx = n(get_ref(p1, "x")?.as_v())? - n(get_ref(p0, "x")?.as_v())?;
    let dy = n(get_ref(p1, "y")?.as_v())? - n(get_ref(p0, "y")?.as_v())?;
    let len_sq = dx * dx + dy * dy;
    let t = if len_sq < 1e-12 {
        0.0
    } else {
        let along = ((px - n(get_ref(p0, "x")?.as_v())?) * dx
            + (py - n(get_ref(p0, "y")?.as_v())?) * dy)
            / len_sq;
        max(0.0, min(1.0, along))
    };
    let x_v = add(get_ref(p0, "x")?.as_v(), &num(t * dx))?;
    let y_v = add(get_ref(p0, "y")?.as_v(), &num(t * dy))?;
    let ddx = arith(&x_v)? - px;
    let ddy = arith(&y_v)? - py;
    Ok((t, x_v, y_v, hypot(ddx, ddy)))
}

pub fn nearest_point_on_network(a: &[V]) -> R<V> {
    let (px, py) = (n(&arg(a, 0))?, n(&arg(a, 1))?);
    let network = arg(a, 2);
    let threshold = n(&arg(a, 3))?;
    let segments = get_ref(&network, "segments")?;
    let vertices = get_ref(&network, "vertices")?;
    let count = len(&segments)?;
    let mut best: Option<(Nearest, f64)> = None;
    let mut i = 0.0;
    while i < count {
        let seg = at_ref(&segments, &num(i))?;
        let r = if is_line(&seg)? {
            let v0 = at_ref(&vertices, get_ref(&seg, "start")?.as_v())?;
            let v1 = at_ref(&vertices, get_ref(&seg, "end")?.as_v())?;
            nearest_line(px, py, &v0, &v1)?
        } else {
            let [p0, cp1, cp2, p3] = absolute(&network, &num(i))?;
            nearest_cubic(px, py, [&p0, &cp1, &cp2, &p3], 64.0)?
        };
        if r.3 <= threshold && best.as_ref().is_none_or(|(b, _)| r.3 < b.3) {
            best = Some((r, i));
        }
        i += 1.0;
    }
    Ok(match best {
        None => V::Null,
        Some((r, i)) => {
            let mut fields = nearest_obj(r);
            fields.push(("segmentIndex", num(i)));
            obj(fields)
        }
    })
}
