//! `regions.ts`: remapping and reindexing region loops.

use super::rt::*;

/// A `Map`'s entries as a lookup table, with the first value for each key winning as
/// `map_get` does, or the error `map.get` throws for another value.
fn map_table(map: &V, label: &str) -> R<Table<V>> {
    match map {
        V::Map(entries) => {
            let mut table = Table::new();
            for (key, value) in entries {
                if !table.has(key) {
                    table.set(key.clone(), value.clone());
                }
            }
            Ok(table)
        }
        V::Undefined | V::Null => Err(ops_readable(map, "get")),
        _ => Err(format!("TypeError: {label}.get is not a function")),
    }
}

fn loop_items(value: &V, label: &str) -> R<Vec<V>> {
    match value {
        V::Array(_) | V::String(_) | V::Set(_) | V::Map(_) | V::Bytes(_) | V::Buffer(_) => {
            iterate(value, label)
        }
        _ => Err(format!("TypeError: {label} is not iterable")),
    }
}

pub fn remap(regions: &V, index_map: &V) -> R<V> {
    let mut lookup: Option<Table<V>> = None;
    let mut result = Vec::new();
    for region in loop_items(regions, "regions")? {
        let mut new_loops = Vec::new();
        for lp in loop_items(&get(&region, "loops")?, "region.loops")? {
            let mut new_loop: Vec<V> = Vec::new();
            for idx in loop_items(&lp, "loop")? {
                let mapped = match &lookup {
                    Some(table) => table.get(&idx).cloned().unwrap_or(V::Undefined),
                    None => {
                        let table = map_table(index_map, "indexMap")?;
                        let mapped = table.get(&idx).cloned().unwrap_or(V::Undefined);
                        lookup = Some(table);
                        mapped
                    }
                };
                if nullish(&mapped) {
                    continue;
                }
                if new_loop.last().is_some_and(|last| eq(last, &mapped)) {
                    continue;
                }
                new_loop.push(mapped);
            }
            if new_loop.len() > 1 && eq(&new_loop[0], &new_loop[new_loop.len() - 1]) {
                new_loop.pop();
            }
            if new_loop.len() >= 2 {
                new_loops.push(arr(new_loop));
            }
        }
        if !new_loops.is_empty() {
            result.push(spread_with(&region, vec![("loops", arr(new_loops))]));
        }
    }
    Ok(arr(result))
}

pub fn remap_regions(a: &[V]) -> R<V> {
    remap(&arg(a, 0), &arg(a, 1))
}

pub fn reindex(regions: &V, old: &V, new_indices: &V, segments: &V) -> R<V> {
    let mut out = Vec::new();
    for region in array(regions, "map", "regions")? {
        let base = spread(&region);
        let mut loops = Vec::new();
        for lp in array(&get(&region, "loops")?, "map", "region.loops")? {
            let mut result = Vec::new();
            let mut i = 0.0;
            while i < len(&lp)? {
                let item = at(&lp, &num(i))?;
                if !eq(&item, old) {
                    result.push(item);
                    i += 1.0;
                    continue;
                }
                let indices = iterate(new_indices, "newSegIndices")?;
                if !truthy(segments) || len(new_indices)? < 2.0 {
                    result.extend(indices);
                    i += 1.0;
                    continue;
                }
                let orig = at(segments, old)?;
                let next_idx = at(&lp, &num((i + 1.0) % len(&lp)?))?;
                let next = at(segments, &next_idx)?;
                let connects = eq(&get(&orig, "end")?, &get(&next, "start")?)
                    || eq(&get(&orig, "end")?, &get(&next, "end")?);
                if connects {
                    result.extend(indices);
                } else {
                    result.extend(indices.into_iter().rev());
                }
                i += 1.0;
            }
            loops.push(arr(result));
        }
        let mut o = base;
        o.insert("loops", arr(loops));
        out.push(V::Object(o));
    }
    Ok(arr(out))
}

pub fn reindex_region_loops(a: &[V]) -> R<V> {
    reindex(&arg(a, 0), &arg(a, 1), &arg(a, 2), &arg(a, 3))
}
