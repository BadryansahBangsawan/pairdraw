//! `rebase.ts`, with the scene graph's `transformVectorNetwork` it calls.

use super::curve::bounds;
use super::rt::*;

/// `transformVectorNetwork(m, vn)` from `packages/scene-graph/src/vector-network.ts`.
pub fn transform_network(m: [f64; 9], vn: &V) -> R<V> {
    let map_vector = |v: &V| -> R<V> {
        let (x, y) = nxy(v)?;
        let (x2, y2) = nxy(v)?;
        Ok(ptn(m[0] * x + m[1] * y, m[3] * x2 + m[4] * y2))
    };
    let mut vertices = Vec::new();
    for v in array(&get(vn, "vertices")?, "map", "vn.vertices")? {
        let (x, y) = nxy(&v)?;
        let nx = m[0] * x + m[1] * y + m[2];
        let (x, y) = nxy(&v)?;
        let ny = m[3] * x + m[4] * y + m[5];
        vertices.push(spread_with(&v, vec![("x", num(nx)), ("y", num(ny))]));
    }
    let mut segments = Vec::new();
    for sg in array(&get(vn, "segments")?, "map", "vn.segments")? {
        let ts = map_vector(&get(&sg, "tangentStart")?)?;
        let te = map_vector(&get(&sg, "tangentEnd")?)?;
        segments.push(spread_with(
            &sg,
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

pub fn rebase_vector_network(a: &[V]) -> R<V> {
    let network = arg(a, 0);
    let empty = arg_or(a, 1, network.clone());
    let [x, y, w, h] = bounds(&network)?;
    let has = lt(&num(0.0), &get(&get(&network, "vertices")?, "length")?)?;
    let pick = |v: V| if has { v } else { num(0.0) };
    let shifted = if has {
        let bx = neg(&x)?;
        let by = neg(&y)?;
        transform_network([1.0, 0.0, bx, 0.0, 1.0, by, 0.0, 0.0, 1.0], &network)?
    } else {
        empty
    };
    Ok(obj(vec![
        ("x", pick(x)),
        ("y", pick(y)),
        ("width", pick(w)),
        ("height", pick(h)),
        ("vectorNetwork", shifted),
    ]))
}
