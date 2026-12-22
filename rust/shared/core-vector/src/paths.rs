//! `path-helpers.ts`: chains, stroke runs, and drawing loops and chains into path commands.

use super::rt::*;
use std::collections::VecDeque;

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
        let s = at_ref(segments, &num(i))?;
        for k in ["start", "end"] {
            let key = get_ref(&s, k)?.cloned();
            match adj.get_mut(&key) {
                Some(list) => list.push(i),
                None => adj.set(key, vec![i]),
            }
        }
        i += 1.0;
    }
    let mut visited = VSet::new();
    let mut out = Vec::new();
    let mut starts: Vec<V> = adj
        .entries
        .iter()
        .filter(|(_, segs)| segs.len() == 1)
        .map(|(v, _)| v.clone())
        .collect();
    let segments_list = array_items(segments, "map", "segments").map_err(|error| {
        if error.ends_with("is not a function") {
            format!("{error} or its return value is not iterable")
        } else {
            error
        }
    })?;
    for segment in segments_list.iter() {
        starts.push(get_ref(segment, "start")?.cloned());
    }
    for start in starts {
        let mut current = start;
        let mut chain = Vec::new();
        while let Some(segs) = adj.get(&current) {
            let Some(next) = segs.iter().copied().find(|s| !visited.has(&num(*s))) else {
                break;
            };
            visited.add(num(next));
            chain.push(next);
            let seg = at_ref(segments, &num(next))?;
            current = if eq(get_ref(&seg, "start")?.as_v(), &current) {
                get_ref(&seg, "end")?.cloned()
            } else {
                get_ref(&seg, "start")?.cloned()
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
    let list = match &segments {
        V::Array(items) => items.as_slice(),
        V::Undefined | V::Null => return Err(ops_readable(&segments, "entries")),
        _ => {
            return Err(
                "TypeError: segments.entries is not a function or its return value is not iterable"
                    .into(),
            );
        }
    };
    let mut incident: Table<Vec<f64>> = Table::new();
    let meet =
        |incident: &mut Table<Vec<f64>>, vertex: V, index: f64| match incident.get_mut(&vertex) {
            Some(l) => l.push(index),
            None => incident.set(vertex, vec![index]),
        };
    for (index, segment) in list.iter().enumerate() {
        let start = get_ref(segment, "start")?;
        meet(&mut incident, start.cloned(), index as f64);
        let end = get_ref(segment, "end")?;
        if !eq(&end, get_ref(segment, "start")?.as_v()) {
            meet(&mut incident, end.cloned(), index as f64);
        }
    }
    let mut used = VSet::new();
    let across = |index: f64, vertex: &V| -> R<V> {
        let s = at_ref(&segments, &num(index))?;
        if eq(get_ref(&s, "start")?.as_v(), vertex) {
            Ok(get_ref(&s, "end")?.cloned())
        } else {
            Ok(get_ref(&s, "start")?.cloned())
        }
    };
    let extend = |used: &mut VSet,
                  mut vertex: V,
                  mut from: f64,
                  run: &mut VecDeque<f64>,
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
            if used.has(&num(next)) {
                return Ok(vertex);
            }
            used.add(num(next));
            if front {
                run.push_front(next);
            } else {
                run.push_back(next);
            }
            vertex = across(next, &vertex)?;
            from = next;
        }
    };
    let mut runs = Vec::new();
    for (first, segment) in list.iter().enumerate() {
        let first = first as f64;
        if used.has(&num(first)) {
            continue;
        }
        used.add(num(first));
        let mut run = VecDeque::from([first]);
        let end = extend(
            &mut used,
            get_ref(segment, "end")?.cloned(),
            first,
            &mut run,
            false,
        )?;
        if eq(&end, get_ref(segment, "start")?.as_v()) {
            let run: Vec<f64> = run.into_iter().collect();
            runs.push(obj(vec![
                ("start", get_ref(segment, "start")?.cloned()),
                ("segments", nums(&run)),
                ("closed", V::Bool(true)),
            ]));
            continue;
        }
        let start = extend(
            &mut used,
            get_ref(segment, "start")?.cloned(),
            first,
            &mut run,
            true,
        )?;
        let closed = eq(&start, &end);
        let run: Vec<f64> = run.into_iter().collect();
        runs.push(obj(vec![
            ("start", start),
            ("segments", nums(&run)),
            ("closed", V::Bool(closed)),
        ]));
    }
    Ok(arr(runs))
}
