//! `handle-selection.ts`: handle ids.

use super::rt::*;

/// `Number.MAX_SAFE_INTEGER`.
const MAX_SAFE_INTEGER: f64 = (1u64 << 53) as f64 - 1.0;

pub fn vector_handle_id(a: &[V]) -> R<V> {
    let index = arith(&arg(a, 0))?;
    let end = eq(&arg(a, 1), &s("tangentEnd"));
    Ok(num(index * 2.0 + if end { 1.0 } else { 0.0 }))
}

pub fn vector_handle_parts(a: &[V]) -> R<V> {
    let id = arg(a, 0);
    let V::Number(h) = id else {
        return Ok(V::Null);
    };
    if h.fract() != 0.0 || h.abs() > MAX_SAFE_INTEGER || h < 0.0 {
        return Ok(V::Null);
    }
    let field = if h % 2.0 == 0.0 {
        "tangentStart"
    } else {
        "tangentEnd"
    };
    Ok(obj(vec![
        ("segmentIndex", num((h / 2.0).floor())),
        ("tangentField", s(field)),
    ]))
}
