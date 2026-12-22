//! `bezier.ts`: splitting segments, removing vertices, handle mirroring and lookup.

use super::curve::{absolute, eval, is_line, split};
use super::regions::{reindex, remap};
use super::rt::*;

fn finish(
    network: &V,
    vertices: Vec<V>,
    mut segments: Vec<V>,
    index: &V,
    seg1: V,
    seg2: V,
    new_index: V,
) -> R<V> {
    let second = segments.len() as f64;
    let mut list = arr(std::mem::take(&mut segments));
    set(&mut list, index, seg1)?;
    if let V::Array(items) = &mut list {
        items.push(seg2);
    }
    let regions = reindex(
        &get(network, "regions")?,
        index,
        &arr(vec![index.clone(), num(second)]),
        &get(network, "segments")?,
    )?;
    Ok(obj(vec![
        (
            "network",
            obj(vec![
                ("vertices", arr(vertices)),
                ("segments", list),
                ("regions", regions),
            ]),
        ),
        ("newVertexIndex", new_index),
    ]))
}

fn zero() -> V {
    ptn(0.0, 0.0)
}

fn seg(start: V, end: V, ts: V, te: V) -> V {
    obj(vec![
        ("start", start),
        ("end", end),
        ("tangentStart", ts),
        ("tangentEnd", te),
    ])
}

pub fn split_at(network: &V, index: &V, t: f64) -> R<V> {
    let segment = at(&get(network, "segments")?, index)?;
    let v0 = at(&get(network, "vertices")?, &get(&segment, "start")?)?;
    let v1 = at(&get(network, "vertices")?, &get(&segment, "end")?)?;
    let new_index = get(&get(network, "vertices")?, "length")?;
    let mut vertices = iterate(&get(network, "vertices")?, "network.vertices")?;
    let segments = iterate(&get(network, "segments")?, "network.segments")?;
    let g = |p: &V, k: &str| -> R<V> { get(p, k) };
    if is_line(&segment)? {
        let mx = add(
            &g(&v0, "x")?,
            &num(t * (arith(&g(&v1, "x")?)? - arith(&g(&v0, "x")?)?)),
        )?;
        let my = add(
            &g(&v0, "y")?,
            &num(t * (arith(&g(&v1, "y")?)? - arith(&g(&v0, "y")?)?)),
        )?;
        vertices.push(obj(vec![
            ("x", mx),
            ("y", my),
            ("handleMirroring", s("NONE")),
        ]));
        let seg1 = seg(get(&segment, "start")?, new_index.clone(), zero(), zero());
        let seg2 = seg(new_index.clone(), get(&segment, "end")?, zero(), zero());
        return finish(network, vertices, segments, index, seg1, seg2, new_index);
    }
    let [p0, cp1, cp2, p3] = absolute(network, index)?;
    let halves = split(&p0, &cp1, &cp2, &p3, t)?;
    let (left, right) = (get(&halves, "left")?, get(&halves, "right")?);
    let c = |half: &V, p: &str, k: &str| -> R<f64> { n(&get(&get(half, p)?, k)?) };
    let (mx, my) = (c(&left, "p3", "x")?, c(&left, "p3", "y")?);
    vertices.push(obj(vec![
        ("x", num(mx)),
        ("y", num(my)),
        ("handleMirroring", s("ANGLE_AND_LENGTH")),
    ]));
    let seg1 = seg(
        get(&segment, "start")?,
        new_index.clone(),
        ptn(
            c(&left, "cp1", "x")? - arith(&g(&v0, "x")?)?,
            c(&left, "cp1", "y")? - arith(&g(&v0, "y")?)?,
        ),
        ptn(c(&left, "cp2", "x")? - mx, c(&left, "cp2", "y")? - my),
    );
    let seg2 = seg(
        new_index.clone(),
        get(&segment, "end")?,
        ptn(c(&right, "cp1", "x")? - mx, c(&right, "cp1", "y")? - my),
        ptn(
            c(&right, "cp2", "x")? - arith(&g(&v1, "x")?)?,
            c(&right, "cp2", "y")? - arith(&g(&v1, "y")?)?,
        ),
    );
    finish(network, vertices, segments, index, seg1, seg2, new_index)
}

pub fn split_segment_at(a: &[V]) -> R<V> {
    split_at(&arg(a, 0), &arg(a, 1), n(&arg(a, 2))?)
}

fn reindex_after(idx: &V, removed: &V) -> R<V> {
    Ok(if lt(removed, idx)? {
        num(arith(idx)? - 1.0)
    } else {
        idx.clone()
    })
}

fn nx(v: &V, k: &str) -> R<f64> {
    arith(&get(v, k)?)
}

fn merged_segment(vertices: &V, segments: &V, connected: &[f64], vi: &V) -> R<V> {
    let seg_a = at(segments, &num(connected[0]))?;
    let seg_b = at(segments, &num(connected[1]))?;
    let other = |s: &V| -> R<V> {
        Ok(if eq(&get(s, "start")?, vi) {
            get(s, "end")?
        } else {
            get(s, "start")?
        })
    };
    let neighbor_a = other(&seg_a)?;
    let neighbor_b = other(&seg_b)?;
    let dir = |s: &V| -> R<(f64, f64)> {
        let field = if eq(&get(s, "start")?, vi) {
            "tangentEnd"
        } else {
            "tangentStart"
        };
        let x = nx(&get(s, field)?, "x")?;
        Ok((x, nx(&get(s, field)?, "y")?))
    };
    let dir_a = dir(&seg_a)?;
    let dir_b = dir(&seg_b)?;
    let va = at(vertices, &neighbor_a)?;
    let vr = at(vertices, vi)?;
    let vb = at(vertices, &neighbor_b)?;
    let d_a = {
        let dx = nx(&vr, "x")? - nx(&va, "x")?;
        hypot(dx, nx(&vr, "y")? - nx(&va, "y")?)
    };
    let d_b = {
        let dx = nx(&vb, "x")? - nx(&vr, "x")?;
        hypot(dx, nx(&vb, "y")? - nx(&vr, "y")?)
    };
    let total = d_a + d_b;
    let t = if total > 1e-6 { d_a / total } else { 0.5 };
    let mt = 1.0 - t;
    let scale_a = if mt > 1e-6 { 1.0 / mt } else { 1.0 };
    let scale_b = if t > 1e-6 { 1.0 / t } else { 1.0 };
    let ts = (dir_a.0 * scale_a, dir_a.1 * scale_a);
    let te = (dir_b.0 * scale_b, dir_b.1 * scale_b);
    let sum = |v: &V, k: &str, d: f64| -> R<f64> { n(&add(&get(v, k)?, &num(d))?) };
    let p = [
        nx(&va, "x")?,
        nx(&va, "y")?,
        sum(&va, "x", ts.0)?,
        sum(&va, "y", ts.1)?,
        sum(&vb, "x", te.0)?,
        sum(&vb, "y", te.1)?,
        nx(&vb, "x")?,
        nx(&vb, "y")?,
    ];
    let (px, py) = eval(p, t);
    let dev = {
        let dx = px - nx(&vr, "x")?;
        hypot(dx, py - nx(&vr, "y")?)
    };
    let (tan_s, tan_e) = if dev < total * 0.05 {
        (ts, te)
    } else {
        solve(&va, &vr, &vb, dir_a, dir_b, mt, t)?
    };
    Ok(seg(
        reindex_after(&neighbor_a, vi)?,
        reindex_after(&neighbor_b, vi)?,
        ptn(tan_s.0, tan_s.1),
        ptn(tan_e.0, tan_e.1),
    ))
}

type P = (f64, f64);

fn solve(va: &V, vr: &V, vb: &V, dir_a: P, dir_b: P, mt: f64, t: f64) -> R<(P, P)> {
    let b1 = 3.0 * mt * mt * t;
    let b2 = 3.0 * mt * t * t;
    let rx = nx(vr, "x")? - (mt * mt * mt + b1) * nx(va, "x")? - (t * t * t + b2) * nx(vb, "x")?;
    let ry = nx(vr, "y")? - (mt * mt * mt + b1) * nx(va, "y")? - (t * t * t + b2) * nx(vb, "y")?;
    let det = b1 * dir_a.0 * b2 * dir_b.1 - b1 * dir_a.1 * b2 * dir_b.0;
    if det.abs() > 1e-9 {
        let alpha = (rx * b2 * dir_b.1 - ry * b2 * dir_b.0) / det;
        let beta = (b1 * dir_a.0 * ry - b1 * dir_a.1 * rx) / det;
        return Ok((
            (alpha * dir_a.0, alpha * dir_a.1),
            (beta * dir_b.0, beta * dir_b.1),
        ));
    }
    let to_ra = (nx(vr, "x")? - nx(va, "x")?, nx(vr, "y")? - nx(va, "y")?);
    let to_rb = (nx(vr, "x")? - nx(vb, "x")?, nx(vr, "y")? - nx(vb, "y")?);
    let inner = (b1 * to_ra.0 + b2 * to_rb.0, b1 * to_ra.1 + b2 * to_rb.1);
    let mut c = 1.0;
    if inner.0.abs() > inner.1.abs() {
        if inner.0 != 0.0 {
            c = rx / inner.0;
        }
    } else if inner.1 != 0.0 {
        c = ry / inner.1;
    }
    Ok(((c * to_ra.0, c * to_ra.1), (c * to_rb.0, c * to_rb.1)))
}

fn segments_after(segments: &V, vi: &V, removed: &[f64], merged: Option<V>) -> R<(V, V)> {
    let mut out = Vec::new();
    let mut map = Vec::new();
    let mut merged_idx = -1.0;
    let removed_set = VSet::from_items(removed.iter().map(|index| num(*index)).collect());
    let mut i = 0.0;
    while i < len(segments)? {
        if !removed_set.has(&num(i)) {
            let s = at(segments, &num(i))?;
            map.push((num(i), num(out.len() as f64)));
            let start = reindex_after(&get(&s, "start")?, vi)?;
            let end = reindex_after(&get(&s, "end")?, vi)?;
            let ts = V::Object(spread(&get(&s, "tangentStart")?));
            let te = V::Object(spread(&get(&s, "tangentEnd")?));
            out.push(seg(start, end, ts, te));
        } else if let Some(m) = &merged {
            if merged_idx == -1.0 {
                merged_idx = out.len() as f64;
                out.push(m.clone());
            }
            map.push((num(i), num(merged_idx)));
        } else {
            map.push((num(i), V::Null));
        }
        i += 1.0;
    }
    Ok((arr(out), V::Map(map)))
}

fn incident(segments: &V, vi: &V) -> R<Vec<f64>> {
    let mut out = Vec::new();
    let mut i = 0.0;
    let count = len(segments)?;
    while i < count {
        let segment = at_ref(segments, &num(i))?;
        let hit =
            eq(get_ref(&segment, "start")?.as_v(), vi) || eq(get_ref(&segment, "end")?.as_v(), vi);
        if hit {
            out.push(i);
        }
        i += 1.0;
    }
    Ok(out)
}

fn without(vertices: &V, vi: &V) -> R<Vec<V>> {
    Ok(array(vertices, "filter", "vertices")?
        .into_iter()
        .enumerate()
        .filter(|(i, _)| !eq(&num(*i as f64), vi))
        .map(|(_, v)| v)
        .collect())
}

pub fn remove_vertex(a: &[V]) -> R<V> {
    let (network, vi) = (arg(a, 0), arg(a, 1));
    let vertices = super::curve::destructure(&network, "vertices", "network")?;
    let segments = get(&network, "segments")?;
    let regions = get(&network, "regions")?;
    let connected = incident(&segments, &vi)?;
    if le(&get(&vertices, "length")?, &num(1.0))? {
        return Ok(V::Null);
    }
    let new_vertices = without(&vertices, &vi)?;
    let merged = if connected.len() == 2 {
        Some(merged_segment(&vertices, &segments, &connected, &vi)?)
    } else {
        None
    };
    let (new_segments, map) = segments_after(&segments, &vi, &connected, merged)?;
    let new_regions = remap(&regions, &map)?;
    Ok(obj(vec![
        ("vertices", arr(new_vertices)),
        ("segments", new_segments),
        ("regions", new_regions),
    ]))
}

pub fn delete_vertex(a: &[V]) -> R<V> {
    let (network, vi) = (arg(a, 0), arg(a, 1));
    let vertices = super::curve::destructure(&network, "vertices", "network")?;
    let segments = get(&network, "segments")?;
    if le(&get(&vertices, "length")?, &num(1.0))? {
        return Ok(V::Null);
    }
    let connected = incident(&segments, &vi)?;
    let connected_set = VSet::from_items(connected.iter().map(|index| num(*index)).collect());
    let new_vertices = without(&vertices, &vi)?;
    let mut new_segments = Vec::new();
    let mut i = 0.0;
    while i < len(&segments)? {
        if !connected_set.has(&num(i)) {
            let s = at(&segments, &num(i))?;
            let start = reindex_after(&get(&s, "start")?, &vi)?;
            let end = reindex_after(&get(&s, "end")?, &vi)?;
            new_segments.push(spread_with(&s, vec![("start", start), ("end", end)]));
        }
        i += 1.0;
    }
    Ok(obj(vec![
        ("vertices", arr(new_vertices)),
        ("segments", arr(new_segments)),
        ("regions", arr(vec![])),
    ]))
}

/// `mirrorHandle(handle, mode, oppositeLength)`.
pub fn mirror(handle: &V, mode: &V, opposite: &V) -> R<V> {
    if eq(mode, &s("NONE")) {
        return Ok(V::Null);
    }
    if eq(mode, &s("ANGLE_AND_LENGTH")) {
        let x = neg(&get(handle, "x")?)?;
        return Ok(ptn(x, neg(&get(handle, "y")?)?));
    }
    if eq(mode, &s("ANGLE")) {
        let length = |h: &V| -> R<f64> {
            let x = n(&get(h, "x")?)?;
            Ok(hypot(x, n(&get(h, "y")?)?))
        };
        let len = if nullish(opposite) {
            num(length(handle)?)
        } else {
            opposite.clone()
        };
        let h_len = length(handle)?;
        if h_len < 1e-9 {
            return Ok(ptn(0.0, 0.0));
        }
        let scale = arith(&len)? / h_len;
        let x = neg(&get(handle, "x")?)? * scale;
        return Ok(ptn(x, neg(&get(handle, "y")?)? * scale));
    }
    Ok(V::Null)
}

pub fn mirror_handle(a: &[V]) -> R<V> {
    mirror(&arg(a, 0), &arg(a, 1), &arg(a, 2))
}

/// `findOppositeHandle` as `(segmentIndex, tangentField)`.
pub fn opposite(network: &V, vi: &V, si: &V) -> R<Option<(f64, &'static str)>> {
    let segments = get_ref(network, "segments")?;
    let count = len(&segments)?;
    let mut i = 0.0;
    while i < count {
        if !eq(&num(i), si) {
            let s = at_ref(&segments, &num(i))?;
            if eq(get_ref(&s, "start")?.as_v(), vi) {
                return Ok(Some((i, "tangentStart")));
            }
            if eq(get_ref(&s, "end")?.as_v(), vi) {
                return Ok(Some((i, "tangentEnd")));
            }
        }
        i += 1.0;
    }
    Ok(None)
}

pub fn find_opposite_handle(a: &[V]) -> R<V> {
    Ok(match opposite(&arg(a, 0), &arg(a, 1), &arg(a, 2))? {
        None => V::Null,
        Some((i, f)) => obj(vec![("segmentIndex", num(i)), ("tangentField", s(f))]),
    })
}

pub fn find_all_handles(a: &[V]) -> R<V> {
    let (network, vi) = (arg(a, 0), arg(a, 1));
    let mut out = Vec::new();
    let segments = get_ref(&network, "segments")?;
    let count = len(&segments)?;
    let mut i = 0.0;
    while i < count {
        let seg = at_ref(&segments, &num(i))?;
        if eq(get_ref(&seg, "start")?.as_v(), &vi) {
            out.push(obj(vec![
                ("segmentIndex", num(i)),
                ("tangentField", s("tangentStart")),
                ("neighborIndex", get_ref(&seg, "end")?.cloned()),
            ]));
        }
        if eq(get_ref(&seg, "end")?.as_v(), &vi) {
            out.push(obj(vec![
                ("segmentIndex", num(i)),
                ("tangentField", s("tangentEnd")),
                ("neighborIndex", get_ref(&seg, "start")?.cloned()),
            ]));
        }
        i += 1.0;
    }
    Ok(arr(out))
}

/// `deleteVectorParts(network, segmentIndices, vertexIndices)` (`bezier.ts:364`): segments and
/// vertices deleted in one step, with the vertices the deleted segments leave unconnected and the
/// region loops that lose a segment dropped.
pub fn delete_vector_parts(a: &[V]) -> R<V> {
    let (network, segment_indices, vertex_indices) = (arg(a, 0), arg(a, 1), arg(a, 2));
    match &network {
        V::Null => {
            return Err(
                "TypeError: Cannot destructure property 'vertices' of 'network' as it is null."
                    .to_owned(),
            );
        }
        V::Undefined => {
            return Err(
                "TypeError: Cannot destructure property 'vertices' of 'network' as it is undefined."
                    .to_owned(),
            );
        }
        _ => {}
    }
    let vertices = get(&network, "vertices")?;
    let segments = get(&network, "segments")?;
    let regions = get(&network, "regions")?;
    let mut deleted_vertices = super::transform::set_of(&vertex_indices)?;
    let mut deleted_segments = super::transform::set_of(&segment_indices)?;
    let mut entries: Vec<(usize, V)> = Vec::new();
    for (index, segment) in array(&segments, "entries", "segments")?
        .into_iter()
        .enumerate()
    {
        if deleted_vertices.has(&get(&segment, "start")?)
            || deleted_vertices.has(&get(&segment, "end")?)
        {
            deleted_segments.add(num(index as f64));
        }
        entries.push((index, segment));
    }
    let mut connected = VSet::new();
    for (index, segment) in &entries {
        if deleted_segments.has(&num(*index as f64)) {
            continue;
        }
        connected.add(get(segment, "start")?);
        connected.add(get(segment, "end")?);
    }
    for index in deleted_segments.items() {
        let segment = at_method(&segments, &index, "segments")?;
        if !truthy(&segment) {
            continue;
        }
        for end in ["start", "end"] {
            let vertex = get(&segment, end)?;
            if !connected.has(&vertex) {
                deleted_vertices.add(vertex);
            }
        }
    }
    let mut vertex_map = Table::<f64>::new();
    let mut next_vertices = Vec::new();
    for (index, vertex) in array(&vertices, "entries", "vertices")?
        .into_iter()
        .enumerate()
    {
        if deleted_vertices.has(&num(index as f64)) {
            continue;
        }
        vertex_map.set(num(index as f64), next_vertices.len() as f64);
        next_vertices.push(V::Object(spread(&vertex)));
    }
    let mut segment_map = Table::<f64>::new();
    let mut next_segments = Vec::new();
    for (index, segment) in &entries {
        let start = vertex_map.get(&get(segment, "start")?);
        let end = vertex_map.get(&get(segment, "end")?);
        let (Some(start), Some(end)) = (start, end) else {
            continue;
        };
        if deleted_segments.has(&num(*index as f64)) {
            continue;
        }
        segment_map.set(num(*index as f64), next_segments.len() as f64);
        next_segments.push(spread_with(
            segment,
            vec![("start", num(*start)), ("end", num(*end))],
        ));
    }
    let mut next_regions = Vec::new();
    for region in iterate(&regions, "regions")? {
        let mut loops = Vec::new();
        for lp in array(&get(&region, "loops")?, "flatMap", "region.loops")? {
            let mapped: Vec<Option<f64>> = array(&lp, "map", "loop")?
                .iter()
                .map(|index| segment_map.get(index).copied())
                .collect();
            if mapped.iter().all(Option::is_some) {
                loops.push(arr(mapped.into_iter().flatten().map(num).collect()));
            }
        }
        if !loops.is_empty() {
            next_regions.push(spread_with(&region, vec![("loops", arr(loops))]));
        }
    }
    Ok(obj(vec![
        ("vertices", arr(next_vertices)),
        ("segments", arr(next_segments)),
        ("regions", arr(next_regions)),
    ]))
}
