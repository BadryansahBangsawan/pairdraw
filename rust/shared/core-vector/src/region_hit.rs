//! `region-hit.ts`: which region a point falls in, and region helpers.

use super::rt::*;

fn bend(p0: &V, p1: &V, p2: &V, k: &str) -> R<f64> {
    let base = arith(&get(p0, k)?)? - 2.0 * arith(&get(p1, k)?)?;
    n(&add(&num(base), &get(p2, k)?)?)
}

fn curve_steps(p: [&V; 4], tolerance: &V) -> R<f64> {
    let [p0, p1, p2, p3] = p;
    let ax = bend(p0, p1, p2, "x")?;
    let first = hypot(ax, bend(p0, p1, p2, "y")?);
    let bx = bend(p1, p2, p3, "x")?;
    let by = bend(p1, p2, p3, "y")?;
    let bend = max(first, hypot(bx, by));
    let steps = ((6.0 * bend) / (8.0 * arith(tolerance)?)).sqrt().ceil();
    Ok(min(1024.0, max(1.0, steps)))
}

fn segment_points(network: &V, index: &V, tolerance: &V) -> R<Option<Vec<V>>> {
    let segment = at_method(&get(network, "segments")?, index, "network.segments")?;
    if !truthy(&segment)
        || lt(&get(&segment, "start")?, &num(0.0))?
        || lt(&get(&segment, "end")?, &num(0.0))?
    {
        return Ok(None);
    }
    let p0 = at_method(
        &get(network, "vertices")?,
        &get(&segment, "start")?,
        "network.vertices",
    )?;
    let p3 = at_method(
        &get(network, "vertices")?,
        &get(&segment, "end")?,
        "network.vertices",
    )?;
    if !truthy(&p0) || !truthy(&p3) {
        return Ok(None);
    }
    let a = get(&segment, "tangentStart")?;
    let b = get(&segment, "tangentEnd")?;
    let zero = num(0.0);
    if eq(&get(&a, "x")?, &zero)
        && eq(&get(&a, "y")?, &zero)
        && eq(&get(&b, "x")?, &zero)
        && eq(&get(&b, "y")?, &zero)
    {
        return Ok(Some(vec![p0, p3]));
    }
    let p1 = {
        let x = add(&get(&p0, "x")?, &get(&a, "x")?)?;
        pt(x, add(&get(&p0, "y")?, &get(&a, "y")?)?)
    };
    let p2 = {
        let x = add(&get(&p3, "x")?, &get(&b, "x")?)?;
        pt(x, add(&get(&p3, "y")?, &get(&b, "y")?)?)
    };
    let steps = curve_steps([&p0, &p1, &p2, &p3], tolerance)?;
    let c = super::curve::coords([&p0, &p1, &p2, &p3])?;
    let mut points = Vec::new();
    let mut step = 0.0;
    while step <= steps {
        let t = step / steps;
        let u = 1.0 - t;
        let f = |o: usize| {
            u * u * u * c[o]
                + 3.0 * u * u * t * c[o + 2]
                + 3.0 * u * t * t * c[o + 4]
                + t * t * t * c[o + 6]
        };
        points.push(ptn(f(0), f(1)));
        step += 1.0;
    }
    Ok(Some(points))
}

fn or_minus_one(v: V) -> V {
    if nullish(&v) { num(-1.0) } else { v }
}

fn loop_points(network: &V, lp: &V, tolerance: &V) -> R<Vec<V>> {
    let segments = super::curve::destructure(network, "segments", "network")?;
    let first = at_method(&segments, &or_minus_one(get(lp, "0")?), "segments")?;
    let second = at_method(&segments, &or_minus_one(get(lp, "1")?), "segments")?;
    if !truthy(&first) {
        return Ok(vec![]);
    }
    let forward = !truthy(&second)
        || eq(&get(&first, "end")?, &get(&second, "start")?)
        || eq(&get(&first, "end")?, &get(&second, "end")?);
    let mut current = if forward {
        get(&first, "start")?
    } else {
        get(&first, "end")?
    };
    let mut points = Vec::new();
    for index in iterate(lp, "loop")? {
        let segment = at_method(&segments, &index, "segments")?;
        let along = segment_points(network, &index, tolerance)?;
        let Some(mut along) = along.filter(|_| truthy(&segment)) else {
            continue;
        };
        let forward = eq(&get(&segment, "start")?, &current);
        if !forward {
            along.reverse();
        }
        points.extend(along);
        current = if forward {
            get(&segment, "end")?
        } else {
            get(&segment, "start")?
        };
    }
    Ok(points)
}

fn winding(network: &V, index: f64, point: &V, tolerance: &V) -> R<f64> {
    let mut w = 0.0;
    let region = at(&get(network, "regions")?, &num(index))?;
    let loops = if nullish(&region) {
        V::Undefined
    } else {
        get(&region, "loops")?
    };
    let loops = if nullish(&loops) { arr(vec![]) } else { loops };
    for lp in iterate(&loops, "(network.regions[regionIndex]?.loops ?? [])")? {
        let points = loop_points(network, &lp, tolerance)?;
        for i in 0..points.len().saturating_sub(1) {
            let (a, b) = (&points[i], &points[i + 1]);
            let g = |p: &V, k: &str| -> R<f64> { arith(&get(p, k)?) };
            let dx = g(b, "x")? - g(a, "x")?;
            let left = dx * (g(point, "y")? - g(a, "y")?);
            let px = g(point, "x")? - g(a, "x")?;
            let side = left - px * (g(b, "y")? - g(a, "y")?);
            if le(&get(a, "y")?, &get(point, "y")?)? {
                if lt(&get(point, "y")?, &get(b, "y")?)? && side > 0.0 {
                    w += 1.0;
                }
            } else if le(&get(b, "y")?, &get(point, "y")?)? && side < 0.0 {
                w -= 1.0;
            }
        }
    }
    Ok(w)
}

pub fn region_at_point(a: &[V]) -> R<V> {
    let (network, point) = (arg(a, 0), arg(a, 1));
    let tolerance = arg_or(a, 2, num(0.25));
    let mut index = len(&get(&network, "regions")?)? - 1.0;
    while index >= 0.0 {
        let w = winding(&network, index, &point, &tolerance)?;
        let region = at(&get(&network, "regions")?, &num(index))?;
        let inside = if eq(&get(&region, "windingRule")?, &s("EVENODD")) {
            w % 2.0 != 0.0
        } else {
            w != 0.0
        };
        if inside {
            return Ok(num(index));
        }
        index -= 1.0;
    }
    Ok(V::Null)
}

pub fn region_vertex_indices(a: &[V]) -> R<V> {
    let (network, ri) = (arg(a, 0), arg(a, 1));
    let mut indices = VSet::new();
    let region = at_method(&get(&network, "regions")?, &ri, "network.regions")?;
    let loops = if nullish(&region) {
        V::Undefined
    } else {
        get(&region, "loops")?
    };
    let loops = if nullish(&loops) { arr(vec![]) } else { loops };
    for lp in iterate(&loops, "(network.regions.at(regionIndex)?.loops ?? [])")? {
        for index in iterate(&lp, "loop")? {
            let segment = at_method(&get(&network, "segments")?, &index, "network.segments")?;
            if !truthy(&segment) {
                continue;
            }
            indices.add(get(&segment, "start")?);
            indices.add(get(&segment, "end")?);
        }
    }
    Ok(arr(indices.items()))
}

pub fn region_hatch_period(a: &[V]) -> R<V> {
    let zoom = n(&arg(a, 0))?;
    if zoom.is_nan() || zoom <= 0.0 {
        return Ok(num(8.0));
    }
    let k = crate::js::math_round(zoom.log2());
    Ok(num((8.0 * zoom) / ferrigura_jsmath::node::pow(2.0, k)))
}
