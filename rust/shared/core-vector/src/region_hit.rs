//! `region-hit.ts`: which region a point falls in, and region helpers.

use super::rt::*;

fn bend(p0: &V, p1: &V, p2: &V, k: &str) -> R<f64> {
    let base = arith(get_ref(p0, k)?.as_v())? - 2.0 * arith(get_ref(p1, k)?.as_v())?;
    n(&add(&num(base), get_ref(p2, k)?.as_v())?)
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

fn segment_points(segments: &V, vertices: &V, index: &V, tolerance: &V) -> R<Option<Vec<V>>> {
    let segment = at_method_ref(segments, index, "network.segments")?;
    if !truthy(&segment)
        || lt(get_ref(&segment, "start")?.as_v(), &num(0.0))?
        || lt(get_ref(&segment, "end")?.as_v(), &num(0.0))?
    {
        return Ok(None);
    }
    let start = get_ref(&segment, "start")?;
    let end = get_ref(&segment, "end")?;
    let p0 = at_method_ref(vertices, &start, "network.vertices")?;
    let p3 = at_method_ref(vertices, &end, "network.vertices")?;
    if !truthy(&p0) || !truthy(&p3) {
        return Ok(None);
    }
    let a = get_ref(&segment, "tangentStart")?;
    let b = get_ref(&segment, "tangentEnd")?;
    let zero = num(0.0);
    if eq(get_ref(&a, "x")?.as_v(), &zero)
        && eq(get_ref(&a, "y")?.as_v(), &zero)
        && eq(get_ref(&b, "x")?.as_v(), &zero)
        && eq(get_ref(&b, "y")?.as_v(), &zero)
    {
        return Ok(Some(vec![p0.cloned(), p3.cloned()]));
    }
    let p1 = {
        let x = add(get_ref(&p0, "x")?.as_v(), get_ref(&a, "x")?.as_v())?;
        pt(x, add(get_ref(&p0, "y")?.as_v(), get_ref(&a, "y")?.as_v())?)
    };
    let p2 = {
        let x = add(get_ref(&p3, "x")?.as_v(), get_ref(&b, "x")?.as_v())?;
        pt(x, add(get_ref(&p3, "y")?.as_v(), get_ref(&b, "y")?.as_v())?)
    };
    let steps = curve_steps([p0.as_v(), &p1, &p2, p3.as_v()], tolerance)?;
    let c = super::curve::coords([p0.as_v(), &p1, &p2, p3.as_v()])?;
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

fn loop_points(segments: &V, vertices: &V, lp: &V, tolerance: &V) -> R<Vec<V>> {
    let first = at_method_ref(segments, &or_minus_one(get(lp, "0")?), "segments")?;
    let second = at_method_ref(segments, &or_minus_one(get(lp, "1")?), "segments")?;
    if !truthy(&first) {
        return Ok(vec![]);
    }
    let forward = !truthy(&second)
        || eq(
            get_ref(&first, "end")?.as_v(),
            get_ref(&second, "start")?.as_v(),
        )
        || eq(
            get_ref(&first, "end")?.as_v(),
            get_ref(&second, "end")?.as_v(),
        );
    let mut current = if forward {
        get_ref(&first, "start")?.cloned()
    } else {
        get_ref(&first, "end")?.cloned()
    };
    let mut points = Vec::new();
    for index in items_ref(lp, "loop")?.iter() {
        let segment = at_method_ref(segments, index, "segments")?;
        let along = segment_points(segments, vertices, index, tolerance)?;
        let Some(mut along) = along.filter(|_| truthy(&segment)) else {
            continue;
        };
        let forward = eq(get_ref(&segment, "start")?.as_v(), &current);
        if !forward {
            along.reverse();
        }
        points.extend(along);
        current = if forward {
            get_ref(&segment, "end")?.cloned()
        } else {
            get_ref(&segment, "start")?.cloned()
        };
    }
    Ok(points)
}

fn winding(
    regions: &V,
    segments: &V,
    vertices: &V,
    index: f64,
    point: &V,
    tolerance: &V,
) -> R<f64> {
    let mut w = 0.0;
    let region = at_ref(regions, &num(index))?;
    let loops = if nullish(&region) {
        V::Undefined
    } else {
        get_ref(&region, "loops")?.cloned()
    };
    let loops = if nullish(&loops) { arr(vec![]) } else { loops };
    for lp in items_ref(&loops, "(network.regions[regionIndex]?.loops ?? [])")?.iter() {
        let points = loop_points(segments, vertices, lp, tolerance)?;
        for i in 0..points.len().saturating_sub(1) {
            let (a, b) = (&points[i], &points[i + 1]);
            let g = |p: &V, k: &str| -> R<f64> { arith(get_ref(p, k)?.as_v()) };
            let dx = g(b, "x")? - g(a, "x")?;
            let left = dx * (g(point, "y")? - g(a, "y")?);
            let px = g(point, "x")? - g(a, "x")?;
            let side = left - px * (g(b, "y")? - g(a, "y")?);
            if le(get_ref(a, "y")?.as_v(), get_ref(point, "y")?.as_v())? {
                if lt(get_ref(point, "y")?.as_v(), get_ref(b, "y")?.as_v())? && side > 0.0 {
                    w += 1.0;
                }
            } else if le(get_ref(b, "y")?.as_v(), get_ref(point, "y")?.as_v())? && side < 0.0 {
                w -= 1.0;
            }
        }
    }
    Ok(w)
}

pub fn region_at_point(a: &[V]) -> R<V> {
    let (network, point) = (arg(a, 0), arg(a, 1));
    let tolerance = arg_or(a, 2, num(0.25));
    let regions = get_ref(&network, "regions")?;
    let segments = get_ref(&network, "segments")?;
    let vertices = get_ref(&network, "vertices")?;
    let mut index = len(&regions)? - 1.0;
    while index >= 0.0 {
        let w = winding(&regions, &segments, &vertices, index, &point, &tolerance)?;
        let region = at_ref(&regions, &num(index))?;
        let inside = if eq(get_ref(&region, "windingRule")?.as_v(), &s("EVENODD")) {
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
    let regions = get_ref(&network, "regions")?;
    let region = at_method_ref(&regions, &ri, "network.regions")?;
    let loops = if nullish(&region) {
        V::Undefined
    } else {
        get_ref(&region, "loops")?.cloned()
    };
    let loops = if nullish(&loops) { arr(vec![]) } else { loops };
    let segments = get_ref(&network, "segments")?;
    for lp in items_ref(&loops, "(network.regions.at(regionIndex)?.loops ?? [])")?.iter() {
        for index in items_ref(lp, "loop")?.iter() {
            let segment = at_method_ref(&segments, index, "network.segments")?;
            if !truthy(&segment) {
                continue;
            }
            indices.add(get_ref(&segment, "start")?.cloned());
            indices.add(get_ref(&segment, "end")?.cloned());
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
