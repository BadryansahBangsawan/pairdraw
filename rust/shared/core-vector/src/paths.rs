//! `path-helpers.ts`: chains, stroke runs, and drawing loops and chains into path commands.

use super::rt::*;

pub fn chain_start(chain: &V, segments: &V) -> R<V> {
    if lt(&get(chain, "length")?, &num(2.0))? {
        return get(&at(segments, &get(chain, "0")?)?, "start");
    }
    let first = at(segments, &get(chain, "0")?)?;
    let second = at(segments, &get(chain, "1")?)?;
    if eq(&get(&first, "start")?, &get(&second, "start")?)
        || eq(&get(&first, "start")?, &get(&second, "end")?)
    {
        return get(&first, "end");
    }
    get(&first, "start")
}

pub fn find_chain_start(a: &[V]) -> R<V> {
    chain_start(&arg(a, 0), &arg(a, 1))
}

pub fn chains(segments: &V) -> R<Vec<Vec<f64>>> {
    if eq(&get(segments, "length")?, &num(0.0)) {
        return Ok(vec![]);
    }
    let mut adj: Table<Vec<f64>> = Table::new();
    let mut i = 0.0;
    while i < len(segments)? {
        let s = at(segments, &num(i))?;
        for k in ["start", "end"] {
            let key = get(&s, k)?;
            let mut list = adj.get(&key).cloned().unwrap_or_default();
            list.push(i);
            adj.set(key, list);
        }
        i += 1.0;
    }
    let mut visited: Vec<f64> = Vec::new();
    let mut out = Vec::new();
    let mut starts: Vec<V> = adj
        .entries
        .iter()
        .filter(|(_, segs)| segs.len() == 1)
        .map(|(v, _)| v.clone())
        .collect();
    let segments_list = array(segments, "map", "segments").map_err(|error| {
        if error.ends_with("is not a function") {
            format!("{error} or its return value is not iterable")
        } else {
            error
        }
    })?;
    for segment in segments_list {
        starts.push(get(&segment, "start")?);
    }
    for start in starts {
        let mut current = start;
        let mut chain = Vec::new();
        while let Some(segs) = adj.get(&current) {
            let Some(next) = segs.iter().copied().find(|s| !visited.contains(s)) else {
                break;
            };
            visited.push(next);
            chain.push(next);
            let seg = at(segments, &num(next))?;
            current = if eq(&get(&seg, "start")?, &current) {
                get(&seg, "end")?
            } else {
                get(&seg, "start")?
            };
        }
        if !chain.is_empty() {
            out.push(chain);
        }
    }
    Ok(out)
}

pub fn build_chains(a: &[V]) -> R<V> {
    Ok(arr(chains(&arg(a, 0))?.iter().map(|c| nums(c)).collect()))
}

pub fn stroke_runs(a: &[V]) -> R<V> {
    let segments = arg(a, 0);
    let list =
        match &segments {
            V::Array(items) => items.clone(),
            V::Undefined | V::Null => return Err(ops_readable(&segments, "entries")),
            _ => return Err(
                "TypeError: segments.entries is not a function or its return value is not iterable"
                    .into(),
            ),
        };
    let mut incident: Table<Vec<f64>> = Table::new();
    let meet =
        |incident: &mut Table<Vec<f64>>, vertex: V, index: f64| match incident.get_mut(&vertex) {
            Some(l) => l.push(index),
            None => incident.set(vertex, vec![index]),
        };
    for (index, segment) in list.iter().enumerate() {
        let start = get(segment, "start")?;
        meet(&mut incident, start, index as f64);
        let end = get(segment, "end")?;
        if !eq(&end, &get(segment, "start")?) {
            meet(&mut incident, get(segment, "end")?, index as f64);
        }
    }
    let mut used: Vec<f64> = Vec::new();
    let across = |index: f64, vertex: &V| -> R<V> {
        let s = at(&segments, &num(index))?;
        if eq(&get(&s, "start")?, vertex) {
            get(&at(&segments, &num(index))?, "end")
        } else {
            get(&at(&segments, &num(index))?, "start")
        }
    };
    let extend = |used: &mut Vec<f64>,
                  mut vertex: V,
                  mut from: f64,
                  run: &mut Vec<f64>,
                  front: bool|
     -> R<V> {
        loop {
            let Some(meeting) = incident.get(&vertex).filter(|m| m.len() == 2) else {
                return Ok(vertex);
            };
            let next = if meeting[0] == from {
                meeting[1]
            } else {
                meeting[0]
            };
            if used.contains(&next) {
                return Ok(vertex);
            }
            used.push(next);
            if front {
                run.insert(0, next);
            } else {
                run.push(next);
            }
            vertex = across(next, &vertex)?;
            from = next;
        }
    };
    let mut runs = Vec::new();
    for (first, segment) in list.iter().enumerate() {
        let first = first as f64;
        if used.contains(&first) {
            continue;
        }
        used.push(first);
        let mut run = vec![first];
        let end = extend(&mut used, get(segment, "end")?, first, &mut run, false)?;
        if eq(&end, &get(segment, "start")?) {
            runs.push(obj(vec![
                ("start", get(segment, "start")?),
                ("segments", nums(&run)),
                ("closed", V::Bool(true)),
            ]));
            continue;
        }
        let start = extend(&mut used, get(segment, "start")?, first, &mut run, true)?;
        let closed = eq(&start, &end);
        runs.push(obj(vec![
            ("start", start),
            ("segments", nums(&run)),
            ("closed", V::Bool(closed)),
        ]));
    }
    Ok(arr(runs))
}
