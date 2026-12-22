//! `bend.ts`: bending a segment through a dragged point.

use super::bezier::{mirror, opposite};
use super::edit::{clone_network, is_zero};
use super::rt::*;

fn smooth_cosine() -> f64 {
    ferrigura_jsmath::node::cos((179.0 * std::f64::consts::PI) / 180.0)
}

fn hyp(v: &V) -> R<f64> {
    let x = n(get_ref(v, "x")?.as_v())?;
    Ok(hypot(x, n(get_ref(v, "y")?.as_v())?))
}

fn bend_mirroring(network: &V, vi: &V, si: &V, own: &V) -> R<V> {
    let vertices = get_ref(network, "vertices")?;
    let vertex = at_ref(&vertices, vi)?;
    let mode = get_ref(&vertex, "handleMirroring")?.cloned();
    let mode = if nullish(&mode) { s("NONE") } else { mode };
    if !eq(&mode, &s("NONE")) {
        return Ok(mode);
    }
    let Some((oi, field)) = opposite(network, vi, si)? else {
        return Ok(s("NONE"));
    };
    let segments = get_ref(network, "segments")?;
    let segment = at_ref(&segments, &num(oi))?;
    let other = get_ref(&segment, field)?.cloned();
    let lengths = hyp(own)? * hyp(&other)?;
    if lengths < 1e-9 {
        return Ok(s("NONE"));
    }
    let ox = arith(get_ref(own, "x")?.as_v())? * arith(get_ref(&other, "x")?.as_v())?;
    let oy = arith(get_ref(own, "y")?.as_v())? * arith(get_ref(&other, "y")?.as_v())?;
    Ok(s(if (ox + oy) / lengths <= smooth_cosine() {
        "ANGLE"
    } else {
        "NONE"
    }))
}

pub fn bend_segment(a: &[V]) -> R<V> {
    let network = arg(a, 0);
    let si = arg(a, 1);
    let t = n(&arg(a, 2))?;
    let delta = arg(a, 3);
    let options = arg_or(a, 4, V::Object(JsObject::new()));
    let segment = at_method(&get(&network, "segments")?, &si, "network.segments")?;
    if !truthy(&segment) {
        return Ok(network);
    }
    let at_t = min(max(t, 0.15), 1.0 - 0.15);
    let sw = 3.0 * (1.0 - at_t) * (1.0 - at_t) * at_t;
    let ew = 3.0 * (1.0 - at_t) * at_t * at_t;
    let norm = sw * sw + ew * ew;
    let mut next = clone_network(&network)?;
    let segs = s("segments");
    let moved = |field: &str, k: &str, w: f64| -> R<V> {
        let base = get(&get(&segment, field)?, k)?;
        let d = arith(&get(&delta, k)?)?;
        add(&base, &num((d * w) / norm))
    };
    let ts = {
        let x = moved("tangentStart", "x", sw)?;
        pt(x, moved("tangentStart", "y", sw)?)
    };
    set_in(&mut next, &[&segs, &si, &s("tangentStart")], ts)?;
    let te = {
        let x = moved("tangentEnd", "x", ew)?;
        pt(x, moved("tangentEnd", "y", ew)?)
    };
    set_in(&mut next, &[&segs, &si, &s("tangentEnd")], te)?;
    let ends = [
        (get(&segment, "start")?, "tangentStart"),
        (get(&segment, "end")?, "tangentEnd"),
    ];
    for (vi, field) in ends {
        let mode = bend_mirroring(&network, &vi, &si, &get(&segment, field)?)?;
        if eq(&mode, &s("NONE")) {
            continue;
        }
        let Some((oi, of)) = opposite(&network, &vi, &si)? else {
            continue;
        };
        if truthy(&get(&options, "keepNeighbours")?) {
            let vertex = at(&get(&next, "vertices")?, &vi)?;
            let updated = spread_with(&vertex, vec![("handleMirroring", s("NONE"))]);
            set_in(&mut next, &[&s("vertices"), &vi], updated)?;
            continue;
        }
        let applied = get(&at(&get(&next, "segments")?, &si)?, field)?;
        if is_zero(&applied)? {
            continue;
        }
        let current = get(&at(&get(&network, "segments")?, &num(oi))?, of)?;
        let length = if eq(&mode, &s("ANGLE")) {
            num(hyp(&current)?)
        } else {
            V::Undefined
        };
        let mirrored = mirror(&applied, &mode, &length)?;
        if truthy(&mirrored) {
            set_in(&mut next, &[&segs, &num(oi), &s(of)], mirrored)?;
        }
    }
    Ok(next)
}
