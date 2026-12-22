//! `edit.ts`: cutting, joining, straightening and smoothing points, plus the scene graph's
//! `cloneVectorNetwork` these edits start from.

use super::bezier::split_at;
use super::rt::*;

/// `cloneVectorNetwork(vn)` from `packages/scene-graph/src/vector-network.ts`.
pub fn clone_network(vn: &V) -> R<V> {
    let vertices: Vec<V> = array(&get(vn, "vertices")?, "map", "vn.vertices")?
        .iter()
        .map(|v| V::Object(spread(v)))
        .collect();
    let mut segments = Vec::new();
    for s in array(&get(vn, "segments")?, "map", "vn.segments")? {
        let ts = V::Object(spread(&get(&s, "tangentStart")?));
        let te = V::Object(spread(&get(&s, "tangentEnd")?));
        segments.push(spread_with(
            &s,
            vec![("tangentStart", ts), ("tangentEnd", te)],
        ));
    }
    let mut regions = Vec::new();
    for r in array(&get(vn, "regions")?, "map", "vn.regions")? {
        let rule = get(&r, "windingRule")?;
        let mut loops = Vec::new();
        for l in array(&get(&r, "loops")?, "map", "r.loops")? {
            loops.push(arr(iterate(&l, "l")?));
        }
        regions.push(obj(vec![("windingRule", rule), ("loops", arr(loops))]));
    }
    Ok(obj(vec![
        ("vertices", arr(vertices)),
        ("segments", arr(segments)),
        ("regions", arr(regions)),
    ]))
}

fn zero() -> V {
    ptn(0.0, 0.0)
}

pub fn is_zero(v: &V) -> R<bool> {
    Ok(n(&get(v, "x")?)?.abs() < 1e-9 && n(&get(v, "y")?)?.abs() < 1e-9)
}

pub fn incident(network: &V, vi: &V) -> R<Vec<f64>> {
    let segments = get_ref(network, "segments")?;
    let mut out = Vec::new();
    for (index, segment) in array_items(&segments, "flatMap", "network.segments")?
        .iter()
        .enumerate()
    {
        if eq(get_ref(segment, "start")?.as_v(), vi) || eq(get_ref(segment, "end")?.as_v(), vi) {
            out.push(index as f64);
        }
    }
    Ok(out)
}

fn other_end(segment: &V, vi: &V) -> R<V> {
    if eq(&get(segment, "start")?, vi) {
        get(segment, "end")
    } else {
        get(segment, "start")
    }
}

fn field_at(segment: &V, vi: &V) -> R<&'static str> {
    Ok(if eq(&get(segment, "start")?, vi) {
        "tangentStart"
    } else {
        "tangentEnd"
    })
}

fn drop_loops_through(regions: &V, through: &[f64]) -> R<V> {
    let mut out = Vec::new();
    for region in array(regions, "flatMap", "regions")? {
        let mut loops = Vec::new();
        for lp in array(&get(&region, "loops")?, "filter", "region.loops")? {
            let mut hit = false;
            for index in array(&lp, "some", "loop")? {
                if through.iter().any(|t| same(&num(*t), &index)) {
                    hit = true;
                    break;
                }
            }
            if !hit {
                loops.push(lp);
            }
        }
        if !loops.is_empty() {
            out.push(spread_with(&region, vec![("loops", arr(loops))]));
        }
    }
    Ok(arr(out))
}

fn result(network: V, indices: Vec<V>) -> V {
    obj(vec![("network", network), ("vertexIndices", arr(indices))])
}

fn field_mut<'a>(v: &'a mut V, k: &str) -> R<&'a mut V> {
    slot(v, k)
        .ok_or_else(|| format!("TypeError: Cannot read properties of undefined (reading '{k}')"))
}

fn push(list: &mut V, item: V) -> f64 {
    match list {
        V::Array(items) => {
            items.push(item);
            items.len() as f64
        }
        _ => f64::NAN,
    }
}

pub fn cut_at(network: &V, vi: &V) -> R<V> {
    let inc = incident(network, vi)?;
    if inc.len() < 2 {
        return Ok(result(network.clone(), vec![vi.clone()]));
    }
    let mut next = clone_network(network)?;
    let mut indices = vec![vi.clone()];
    let vertex = at(&get(&next, "vertices")?, vi)?;
    let updated = spread_with(&vertex, vec![("handleMirroring", s("NONE"))]);
    set(field_mut(&mut next, "vertices")?, vi, updated)?;
    for segment_index in &inc[1..] {
        let copy = V::Object(spread(&at(&get(&next, "vertices")?, vi)?));
        let copy = num(push(field_mut(&mut next, "vertices")?, copy) - 1.0);
        indices.push(copy.clone());
        let segments = field_mut(&mut next, "segments")?;
        let key = num(*segment_index);
        let segment = at(segments, &key)?;
        let k = if eq(&get(&segment, "start")?, vi) {
            "start"
        } else {
            "end"
        };
        let target = slot(segments, &key_of(&key)?)
            .ok_or("TypeError: Cannot set properties of undefined")?;
        set_key(target, k, copy)?;
    }
    let regions = drop_loops_through(&get(&next, "regions")?, &inc)?;
    set_key(&mut next, "regions", regions)?;
    Ok(result(next, indices))
}

pub fn cut_at_vertex(a: &[V]) -> R<V> {
    cut_at(&arg(a, 0), &arg(a, 1))
}

pub fn break_at_vertex(a: &[V]) -> R<V> {
    get(&cut_at(&arg(a, 0), &arg(a, 1))?, "network")
}

pub fn cut_segment_at(a: &[V]) -> R<V> {
    let (network, si) = (arg(a, 0), arg(a, 1));
    let t = n(&arg(a, 2))?;
    let segment = at_method(&get(&network, "segments")?, &si, "network.segments")?;
    if !truthy(&segment) {
        return Ok(result(network, vec![]));
    }
    if t <= 1e-4 {
        return cut_at(&network, &get(&segment, "start")?);
    }
    if t >= 1.0 - 1e-4 {
        return cut_at(&network, &get(&segment, "end")?);
    }
    let split = split_at(&network, &si, t)?;
    cut_at(&get(&split, "network")?, &get(&split, "newVertexIndex")?)
}

fn chain_between(network: &V, from: &V, to: &V) -> R<Option<Vec<V>>> {
    let mut walked: Vec<V> = Vec::new();
    let mut vertex = from.clone();
    let mut previous = num(-1.0);
    let mut step = 0.0;
    let segments = get_ref(network, "segments")?;
    let count = len(&segments)?;
    while step <= count {
        if eq(&vertex, to) && !walked.is_empty() {
            return Ok(Some(walked));
        }
        let inc = incident(network, &vertex)?;
        let want = if eq(&vertex, from) { 1 } else { 2 };
        if inc.len() != want {
            return Ok(None);
        }
        let pick = |i: usize| inc.get(i).map_or(V::Undefined, |x| num(*x));
        let index = if eq(&pick(0), &previous) {
            pick(1)
        } else {
            pick(0)
        };
        walked.push(index.clone());
        previous = index.clone();
        vertex = other_end(at_ref(&segments, &index)?.as_v(), &vertex)?;
        step += 1.0;
    }
    Ok(None)
}

pub fn join_endpoints(args: &[V]) -> R<V> {
    let network = arg(args, 0);
    let (a, b) = (arg(args, 1), arg(args, 2));
    let tolerance = arg_or(args, 3, num(0.0));
    if eq(&a, &b) || lt(&a, &num(0.0))? || lt(&b, &num(0.0))? {
        return Ok(V::Null);
    }
    let va = at_method(&get(&network, "vertices")?, &a, "network.vertices")?;
    let vb = at_method(&get(&network, "vertices")?, &b, "network.vertices")?;
    if !truthy(&va) || !truthy(&vb) {
        return Ok(V::Null);
    }
    if incident(&network, &a)?.len() > 1 || incident(&network, &b)?.len() > 1 {
        return Ok(V::Null);
    }
    let chain = chain_between(&network, &b, &a)?;
    let mut next = clone_network(&network)?;
    let dx = arith(&get(&va, "x")?)? - arith(&get(&vb, "x")?)?;
    let dy = arith(&get(&va, "y")?)? - arith(&get(&vb, "y")?)?;
    if lt(&tolerance, &num(hypot(dx, dy)))? {
        let segment = obj(vec![
            ("start", a.clone()),
            ("end", b.clone()),
            ("tangentStart", zero()),
            ("tangentEnd", zero()),
        ]);
        let joined = push(field_mut(&mut next, "segments")?, segment) - 1.0;
        if let Some(chain) = chain {
            let mut lp: Vec<V> = chain.clone();
            lp.push(num(joined));
            let region = obj(vec![
                ("windingRule", s("NONZERO")),
                ("loops", arr(vec![arr(lp)])),
            ]);
            push(field_mut(&mut next, "regions")?, region);
        }
        return Ok(result(next, vec![a, b]));
    }
    if chain.as_ref().is_some_and(|c| c.len() == 1) {
        return Ok(V::Null);
    }
    let merged = spread_with(&vb, vec![("handleMirroring", s("NONE"))]);
    let remap = |index: &V| -> R<V> {
        let target = if eq(index, &a) {
            b.clone()
        } else {
            index.clone()
        };
        Ok(if lt(&a, &target)? {
            num(arith(&target)? - 1.0)
        } else {
            target
        })
    };
    let vertices: Vec<V> = array(&get(&next, "vertices")?, "flatMap", "next.vertices")?
        .into_iter()
        .enumerate()
        .filter(|(i, _)| !eq(&num(*i as f64), &a))
        .map(|(i, v)| {
            if eq(&num(i as f64), &b) {
                merged.clone()
            } else {
                v
            }
        })
        .collect();
    set_key(&mut next, "vertices", arr(vertices))?;
    let segments = iterate(&get(&next, "segments")?, "next.segments")?;
    let mut moved = Vec::new();
    for mut segment in segments {
        let start = remap(&get(&segment, "start")?)?;
        set_key(&mut segment, "start", start)?;
        let end = remap(&get(&segment, "end")?)?;
        set_key(&mut segment, "end", end)?;
        moved.push(segment);
    }
    set_key(&mut next, "segments", arr(moved))?;
    if let Some(chain) = chain {
        let region = obj(vec![
            ("windingRule", s("NONZERO")),
            ("loops", arr(vec![arr(chain)])),
        ]);
        push(field_mut(&mut next, "regions")?, region);
    }
    let kept = remap(&b)?;
    Ok(result(next, vec![kept]))
}

pub fn straighten_segment(a: &[V]) -> R<V> {
    let (network, si) = (arg(a, 0), arg(a, 1));
    let segment = at_method(&get(&network, "segments")?, &si, "network.segments")?;
    if !truthy(&segment)
        || (is_zero(&get(&segment, "tangentStart")?)? && is_zero(&get(&segment, "tangentEnd")?)?)
    {
        return Ok(network);
    }
    let mut next = clone_network(&network)?;
    let straight = spread_with(
        &segment,
        vec![("tangentStart", zero()), ("tangentEnd", zero())],
    );
    set(field_mut(&mut next, "segments")?, &si, straight)?;
    for k in ["start", "end"] {
        let index = get(&segment, k)?;
        let vertex = at(&get(&next, "vertices")?, &index)?;
        let updated = spread_with(&vertex, vec![("handleMirroring", s("NONE"))]);
        set(field_mut(&mut next, "vertices")?, &index, updated)?;
    }
    Ok(next)
}

fn is_smooth(network: &V, vi: &V) -> R<bool> {
    let segments = get_ref(network, "segments")?;
    for index in incident(network, vi)? {
        let segment = at_ref(&segments, &num(index))?;
        let field = field_at(&segment, vi)?;
        let segment = at_ref(&segments, &num(index))?;
        if !is_zero(get_ref(&segment, field)?.as_v())? {
            return Ok(true);
        }
    }
    Ok(false)
}

pub fn is_smooth_vertex(a: &[V]) -> R<V> {
    Ok(V::Bool(is_smooth(&arg(a, 0), &arg(a, 1))?))
}

/// `next.segments[index][tangentFieldAt(next.segments[index], vi)] = value`.
fn set_handle(next: &mut V, index: f64, vi: &V, value: V) -> R<()> {
    let segment = at(&get(next, "segments")?, &num(index))?;
    let field = field_at(&segment, vi)?;
    let segments = field_mut(next, "segments")?;
    match slot(segments, &key_of(&num(index))?) {
        Some(target) => set_key(target, field, value),
        None => Err(format!(
            "TypeError: Cannot set properties of undefined (setting '{field}')"
        )),
    }
}

pub fn toggle_vertex_smooth(a: &[V]) -> R<V> {
    let (network, vi) = (arg(a, 0), arg(a, 1));
    let vertices = get_ref(&network, "vertices")?;
    let vertex = at_method_ref(&vertices, &vi, "network.vertices")?;
    if !truthy(&vertex) {
        return Ok(network);
    }
    let inc = incident(&network, &vi)?;
    let mut next = clone_network(&network)?;
    if is_smooth(&network, &vi)? {
        for index in &inc {
            set_handle(&mut next, *index, &vi, zero())?;
        }
        let updated = spread_with(&vertex, vec![("handleMirroring", s("NONE"))]);
        set(field_mut(&mut next, "vertices")?, &vi, updated)?;
        return Ok(next);
    }
    let segments = get_ref(&network, "segments")?;
    let mut neighbours = Vec::new();
    for index in &inc {
        let segment = at_ref(&segments, &num(*index))?;
        let neighbour = at_ref(&vertices, &other_end(&segment, &vi)?)?;
        let dx = arith(get_ref(&neighbour, "x")?.as_v())? - arith(get_ref(&vertex, "x")?.as_v())?;
        let dy = arith(get_ref(&neighbour, "y")?.as_v())? - arith(get_ref(&vertex, "y")?.as_v())?;
        neighbours.push((*index, neighbour.cloned(), hypot(dx, dy)));
    }
    if neighbours.len() == 1 {
        let (index, neighbour, _) = &neighbours[0];
        let x = (arith(&get(neighbour, "x")?)? - arith(&get(&vertex, "x")?)?) / 3.0;
        let y = (arith(&get(neighbour, "y")?)? - arith(&get(&vertex, "y")?)?) / 3.0;
        set_handle(&mut next, *index, &vi, ptn(x, y))?;
        return Ok(next);
    }
    if neighbours.len() != 2 {
        return Ok(network);
    }
    let (before, after) = (&neighbours[0], &neighbours[1]);
    let sx = arith(&get(&after.1, "x")?)? - arith(&get(&before.1, "x")?)?;
    let sy = arith(&get(&after.1, "y")?)? - arith(&get(&before.1, "y")?)?;
    let span = hypot(sx, sy);
    if span < 1e-9 {
        return Ok(network);
    }
    let (dx, dy) = (sx / span, sy / span);
    for (side, (index, _, length)) in [(-1.0, before), (1.0, after)] {
        let handle = ptn(side * dx * length / 3.0, side * dy * length / 3.0);
        set_handle(&mut next, *index, &vi, handle)?;
    }
    let updated = spread_with(&vertex, vec![("handleMirroring", s("ANGLE"))]);
    set(field_mut(&mut next, "vertices")?, &vi, updated)?;
    Ok(next)
}

/// `duplicateVectorParts(network, vertexIndices, segmentIndices)` (`edit.ts:181`): copies points
/// with the segments between them, plus the named segments and their points, and the regions whose
/// loops are all copied.
pub fn duplicate_vector_parts(a: &[V]) -> R<V> {
    let (network, vertex_indices, segment_indices) =
        (arg(a, 0), arg(a, 1), arg_or(a, 2, arr(vec![])));
    let mut next = clone_network(&network)?;
    let picked_segments = super::transform::set_of(&segment_indices)?;
    let mut points = super::transform::set_of(&vertex_indices)?;
    for index in picked_segments.items() {
        let source_segments = get_ref(&network, "segments")?;
        let segment = at_method_ref(&source_segments, &index, "network.segments")?;
        if !truthy(&segment) {
            continue;
        }
        points.add(get_ref(&segment, "start")?.cloned());
        points.add(get_ref(&segment, "end")?.cloned());
    }
    let mut sorted = points.items();
    sorted.sort_by(|a, b| {
        n(a).unwrap_or(f64::NAN)
            .partial_cmp(&n(b).unwrap_or(f64::NAN))
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let mut vertices = Table::<f64>::new();
    let mut next_vertices = get(&next, "vertices")?;
    for index in sorted {
        let source_vertices = get_ref(&network, "vertices")?;
        let vertex = at_method_ref(&source_vertices, &index, "network.vertices")?;
        if !truthy(&vertex) {
            continue;
        }
        vertices.set(
            index,
            push(&mut next_vertices, V::Object(spread(&vertex))) - 1.0,
        );
    }
    super::rt::set_key(&mut next, "vertices", next_vertices)?;
    let source_segments = get_ref(&network, "segments")?;
    let mut segments = Table::<f64>::new();
    let mut next_segments = get(&next, "segments")?;
    for (index, segment) in array_items(&source_segments, "entries", "network.segments")?
        .iter()
        .enumerate()
    {
        let start = vertices.get(get_ref(segment, "start")?.as_v());
        let end = vertices.get(get_ref(segment, "end")?.as_v());
        let (Some(start), Some(end)) = (start, end) else {
            continue;
        };
        let copied = spread_with(
            segment,
            vec![
                ("start", num(*start)),
                ("end", num(*end)),
                (
                    "tangentStart",
                    V::Object(spread(get_ref(segment, "tangentStart")?.as_v())),
                ),
                (
                    "tangentEnd",
                    V::Object(spread(get_ref(segment, "tangentEnd")?.as_v())),
                ),
            ],
        );
        segments.set(num(index as f64), push(&mut next_segments, copied) - 1.0);
    }
    let mut copied_points = VSet::new();
    for (index, _) in &segments.entries {
        let segment = at_method_ref(&source_segments, index, "network.segments")?;
        copied_points.add(get_ref(&segment, "start")?.cloned());
        copied_points.add(get_ref(&segment, "end")?.cloned());
    }
    for (original, copy) in &vertices.entries {
        if copied_points.has(original) {
            continue;
        }
        let joined = obj(vec![
            ("start", original.clone()),
            ("end", num(*copy)),
            ("tangentStart", zero()),
            ("tangentEnd", zero()),
        ]);
        push(&mut next_segments, joined);
    }
    super::rt::set_key(&mut next, "segments", next_segments)?;
    let mut regions = Table::<f64>::new();
    let source_regions = get_ref(&network, "regions")?;
    let mut next_regions = get(&next, "regions")?;
    for (index, region) in array_items(&source_regions, "entries", "network.regions")?
        .iter()
        .enumerate()
    {
        let mut loops = Vec::new();
        let mut kept = true;
        let region_loops = get_ref(region, "loops")?;
        for lp in array_items(&region_loops, "map", "region.loops")?.iter() {
            let mapped: Vec<Option<f64>> = array_items(lp, "map", "loop")?
                .iter()
                .map(|segment| segments.get(segment).copied())
                .collect();
            if mapped.iter().any(Option::is_none) {
                kept = false;
                break;
            }
            loops.push(arr(mapped.into_iter().flatten().map(num).collect()));
        }
        if !kept {
            continue;
        }
        let copied = spread_with(region, vec![("loops", arr(loops))]);
        regions.set(num(index as f64), push(&mut next_regions, copied) - 1.0);
    }
    super::rt::set_key(&mut next, "regions", next_regions)?;
    let map_of = |table: Table<f64>| {
        V::Map(
            table
                .entries
                .into_iter()
                .map(|(key, value)| (key, num(value)))
                .collect(),
        )
    };
    Ok(obj(vec![
        ("network", next),
        ("vertices", map_of(vertices)),
        ("segments", map_of(segments)),
        ("regions", map_of(regions)),
    ]))
}
