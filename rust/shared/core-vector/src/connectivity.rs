//! `connectivity.ts`: connected components, sub-networks, open networks.

use super::rt::*;

pub fn find_connected_components(a: &[V]) -> R<V> {
    let network = arg(a, 0);
    let count = get(&get(&network, "vertices")?, "length")?;
    if eq(&count, &num(0.0)) {
        return Ok(arr(vec![]));
    }
    let mut adj: Table<VSet> = Table::new();
    let segments = get_ref(&network, "segments")?;
    for seg in items_ref(&segments, "network.segments")?.iter() {
        let start = get_ref(seg, "start")?;
        if !adj.has(&start) {
            adj.set(start.cloned(), VSet::new());
        }
        let end = get_ref(seg, "end")?;
        if !adj.has(&end) {
            adj.set(end.cloned(), VSet::new());
        }
        let (start, end) = (get_ref(seg, "start")?, get_ref(seg, "end")?);
        if let Some(from) = adj.get_mut(&start) {
            from.add(get_ref(seg, "end")?.cloned());
        }
        if let Some(to) = adj.get_mut(&end) {
            to.add(get_ref(seg, "start")?.cloned());
        }
    }
    let mut visited = VSet::new();
    let mut components = Vec::new();
    let mut i = 0.0;
    while lt(&num(i), &count)? {
        if visited.has(&num(i)) {
            i += 1.0;
            continue;
        }
        let mut component = Vec::new();
        let mut stack = vec![num(i)];
        while let Some(v) = stack.pop() {
            if matches!(v, V::Undefined) || visited.has(&v) {
                continue;
            }
            visited.add(v.clone());
            component.push(v.clone());
            if let Some(neighbors) = adj.get(&v) {
                for nb in neighbors.items() {
                    if !visited.has(&nb) {
                        stack.push(nb);
                    }
                }
            }
        }
        components.push(arr(component));
        i += 1.0;
    }
    Ok(arr(components))
}

pub fn extract_sub_network(a: &[V]) -> R<V> {
    let (network, vertex_indices) = (arg(a, 0), arg(a, 1));
    let index_set = VSet::from_items(iterate(&vertex_indices, "vertexIndices")?);
    let mut old_to_new: Table<f64> = Table::new();
    let mut new_vertices = Vec::new();
    for idx in iterate(&vertex_indices, "vertexIndices")? {
        old_to_new.set(idx.clone(), new_vertices.len() as f64);
        let vertices = get_ref(&network, "vertices")?;
        let vertex = at_ref(&vertices, &idx)?;
        new_vertices.push(V::Object(spread(&vertex)));
    }
    let mut new_segments = Vec::new();
    let mut seg_old_to_new: Table<f64> = Table::new();
    let segments = get_ref(&network, "segments")?;
    let count = len(&segments)?;
    let mut i = 0.0;
    while i < count {
        let s = at_ref(&segments, &num(i))?;
        let start = get_ref(&s, "start")?;
        let end = get_ref(&s, "end")?;
        if index_set.has(&start) && index_set.has(&end) {
            seg_old_to_new.set(num(i), new_segments.len() as f64);
            let start_new = old_to_new.get(&start).copied();
            let end_new = old_to_new.get(&end).copied();
            if let (Some(start_new), Some(end_new)) = (start_new, end_new) {
                new_segments.push(obj(vec![
                    ("start", num(start_new)),
                    ("end", num(end_new)),
                    (
                        "tangentStart",
                        V::Object(spread(get_ref(&s, "tangentStart")?.as_v())),
                    ),
                    (
                        "tangentEnd",
                        V::Object(spread(get_ref(&s, "tangentEnd")?.as_v())),
                    ),
                ]));
            }
        }
        i += 1.0;
    }
    let regions = get_ref(&network, "regions")?;
    let mut new_regions = Vec::new();
    for region in items_ref(&regions, "network.regions")?.iter() {
        let loops = get_ref(region, "loops")?;
        let mut new_loops = Vec::new();
        for lp in items_ref(&loops, "region.loops")?.iter() {
            let new_loop: Vec<V> = array_items(lp, "map", "loop")?
                .iter()
                .filter_map(|i| seg_old_to_new.get(i).map(|x| num(*x)))
                .collect();
            if new_loop.len() >= 2 {
                new_loops.push(arr(new_loop));
            }
        }
        if !new_loops.is_empty() {
            new_regions.push(spread_with(region, vec![("loops", arr(new_loops))]));
        }
    }
    Ok(obj(vec![
        ("vertices", arr(new_vertices)),
        ("segments", arr(new_segments)),
        ("regions", arr(new_regions)),
    ]))
}

pub fn is_open_vector_network(a: &[V]) -> R<V> {
    let network = arg(a, 0);
    let regions = get_ref(&network, "regions")?;
    if lt(&num(0.0), get_ref(&regions, "length")?.as_v())? {
        return Ok(V::Bool(false));
    }
    let vertices = get_ref(&network, "vertices")?;
    let length = n(get_ref(&vertices, "length")?.as_v())?;
    let length = if length.is_nan() { 0.0 } else { length.trunc() };
    if length < 0.0 || length > 4_294_967_295.0 {
        return Err(format!(
            "RangeError: Invalid typed array length: {}",
            js_json::number_to_string(length)
        ));
    }
    let mut ends = vec![0u16; length as usize];
    let segments = get_ref(&network, "segments")?;
    for segment in items_ref(&segments, "network.segments")?.iter() {
        for k in ["start", "end"] {
            let key = key_of(get_ref(segment, k)?.as_v())?;
            if let Some(slot) =
                js_json::array_index(&js_value::units(&key)).and_then(|i| ends.get_mut(i as usize))
            {
                *slot = slot.wrapping_add(1);
            }
        }
    }
    Ok(V::Bool(ends.contains(&1)))
}
