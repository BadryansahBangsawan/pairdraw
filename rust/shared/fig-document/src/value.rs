//! Mutable reads of marker JSON records, as `a?.b?.c` and `a.b = x` do them.

use fig_graph::interpret::val::is_undef;
use serde_json::Value;

/// `v.key` for writing: `None` when `v` is no object, or the key is absent or `undefined`.
pub fn get_mut<'a>(v: &'a mut Value, key: &str) -> Option<&'a mut Value> {
    match v {
        Value::Object(o) => o.get_mut(key).filter(|x| !is_undef(x)),
        _ => None,
    }
}

/// `v?.a?.b`: `None` at the first nullish step.
pub fn chain_mut<'a>(v: Option<&'a mut Value>, keys: &[&str]) -> Option<&'a mut Value> {
    let mut cur = v.filter(|x| !x.is_null() && !is_undef(x))?;
    for key in keys {
        cur = get_mut(cur, key).filter(|x| !x.is_null())?;
    }
    Some(cur)
}

/// `Array.isArray(v) ? v : []`, for writing.
pub fn list_mut(v: Option<&mut Value>) -> &mut [Value] {
    match v {
        Some(Value::Array(items)) => items.as_mut_slice(),
        _ => &mut [],
    }
}

/// `record[key] = value`: an existing key keeps its place.
pub fn set(v: &mut Value, key: &str, value: Value) {
    if let Value::Object(o) = v {
        o.insert(key.to_owned(), value);
    }
}
