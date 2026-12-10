//! `connectivity.ts`: connected components, sub-networks, open networks.

use super::rt::*;

pub fn find_connected_components(a: &[V]) -> R<V> {
    let network = arg(a, 0);
    let count = get(&get(&network, "vertices")?, "length")?;
    if eq(&count, &num(0.0)) {
        return Ok(arr(vec![]));
    }
    let mut adj: Table<VSet> = Table::new();
    for seg in iterate(&get(&network, "segments")?, "network.segments")? {
        let start = get(&seg, "start")?;
        if !adj.has(&start) {
            adj.set(start.clone(), VSet::new());
        }
        let end = get(&seg, "end")?;
        if !adj.has(&end) {
            adj.set(end.clone(), VSet::new());
        }
        let (start, end) = (get(&seg, "start")?, get(&seg, "end")?);
        if let Some(from) = adj.get_mut(&start) {
            from.add(get(&seg, "end")?);
        }
        if let Some(to) = adj.get_mut(&end) {
            to.add(get(&seg, "start")?);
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
        new_vertices.push(V::Object(spread(&at(&get(&network, "vertices")?, &idx)?)));
    }
    let mut new_segments = Vec::new();
    let mut seg_old_to_new: Table<f64> = Table::new();
    let mut i = 0.0;
    while i < len(&get(&network, "segments")?)? {
        let s = at(&get(&network, "segments")?, &num(i))?;
        if index_set.has(&get(&s, "start")?) && index_set.has(&get(&s, "end")?) {
            seg_old_to_new.set(num(i), new_segments.len() as f64);
            let start = old_to_new.get(&get(&s, "start")?).copied();
            let end = old_to_new.get(&get(&s, "end")?).copied();
            if let (Some(start), Some(end)) = (start, end) {
                new_segments.push(obj(vec![
                    ("start", num(start)),
                    ("end", num(end)),
                    ("tangentStart", V::Object(spread(&get(&s, "tangentStart")?))),
                    ("tangentEnd", V::Object(spread(&get(&s, "tangentEnd")?))),
                ]));
            }
        }
        i += 1.0;
    }
    let mut new_regions = Vec::new();
    for region in iterate(&get(&network, "regions")?, "network.regions")? {
        let mut new_loops = Vec::new();
        for lp in iterate(&get(&region, "loops")?, "region.loops")? {
            let new_loop: Vec<V> = array(&lp, "map", "loop")?
                .iter()
                .filter_map(|i| seg_old_to_new.get(i).map(|x| num(*x)))
                .collect();
            if new_loop.len() >= 2 {
                new_loops.push(arr(new_loop));
            }
        }
        if !new_loops.is_empty() {
            new_regions.push(spread_with(&region, vec![("loops", arr(new_loops))]));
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
    if lt(&num(0.0), &get(&get(&network, "regions")?, "length")?)? {
        return Ok(V::Bool(false));
    }
    let length = n(&get(&get(&network, "vertices")?, "length")?)?;
    let length = if length.is_nan() { 0.0 } else { length.trunc() };
    if length < 0.0 || length > 4_294_967_295.0 {
        return Err(format!(
            "RangeError: Invalid typed array length: {}",
            js_json::number_to_string(length)
        ));
    }
    let mut ends = vec![0u16; length as usize];
    for segment in iterate(&get(&network, "segments")?, "network.segments")? {
        for k in ["start", "end"] {
            let key = key_of(&get(&segment, k)?)?;
            if let Some(slot) =
                js_json::array_index(&js_value::units(&key)).and_then(|i| ends.get_mut(i as usize))
            {
                *slot = slot.wrapping_add(1);
            }
        }
    }
    Ok(V::Bool(ends.contains(&1)))
}
