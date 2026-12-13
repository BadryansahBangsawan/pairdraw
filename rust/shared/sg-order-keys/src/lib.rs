//! Shared Rust port of `packages/scene-graph/src/order-keys.ts`.
//!
//! Keys are handled as UTF-16 code units, as JavaScript compares and slices them.

#![forbid(unsafe_code)]

use std::collections::{HashMap, HashSet};

use emit::js;
use serde_json::Value;

const ORDER_KEY_MIN: u32 = 33; // '!'
const ORDER_KEY_MAX: u32 = 126; // '~'
const ORDER_KEY_MID: u16 = b'O' as u16;
const INDEX_KEY_BASE: f64 = (ORDER_KEY_MAX - ORDER_KEY_MIN + 1) as f64;
/// V8's `String::kMaxLength` on 64-bit hosts.
const MAX_STRING_LENGTH: f64 = 536_870_888.0;
const UNDEFINED_LENGTH: &str = "TypeError: Cannot read properties of undefined (reading 'length')";

enum Bound {
    Undefined,
    Null,
    Str(Vec<u16>),
}

fn bound(value: &Value) -> Result<Bound, String> {
    if js::is_undefined(value) {
        return Ok(Bound::Undefined);
    }
    if value.is_null() {
        return Ok(Bound::Null);
    }
    js::string_units(value)
        .map(Bound::Str)
        .ok_or_else(|| "TypeError: order key bound is not a string".to_string())
}

type Bounds = (Option<Vec<u16>>, Option<Vec<u16>>);

fn bounds(lo: &Value, hi: &Value) -> Result<Bounds, String> {
    let lo = match bound(lo)? {
        Bound::Str(s) => Some(s),
        Bound::Null | Bound::Undefined => None,
    };
    let hi = match bound(hi)? {
        Bound::Str(s) => Some(s),
        Bound::Null => None,
        Bound::Undefined => return Err(UNDEFINED_LENGTH.into()),
    };
    Ok((lo, hi))
}

fn suffix_text(value: &Value) -> Result<(Vec<u16>, bool), String> {
    if js::is_undefined(value) {
        return Ok((Vec::new(), true));
    }
    if let Some(units) = js::string_units(value) {
        let empty = units.is_empty();
        return Ok((units, empty));
    }
    let (text, falsy) = match value {
        Value::Null => ("null".to_string(), true),
        Value::Bool(b) => (b.to_string(), !b),
        other => match js::as_number(other) {
            Some(n) => (js::number_to_string(n), n == 0.0 || n.is_nan()),
            None => return Err("TypeError: order key suffix is not a string".into()),
        },
    };
    Ok((text.encode_utf16().collect(), falsy))
}

fn concat(a: &[u16], b: &[u16]) -> Vec<u16> {
    let mut out = Vec::with_capacity(a.len() + b.len());
    out.extend_from_slice(a);
    out.extend_from_slice(b);
    out
}

/// `keyBetween`: the shortest key strictly between `lo` and `hi`, or `None`.
pub fn key_between(lo: Option<&[u16]>, hi: Option<&[u16]>) -> Option<Vec<u16>> {
    if let (Some(l), Some(h)) = (lo, hi)
        && l >= h
    {
        return None;
    }
    let low = lo.unwrap_or(&[]);
    let high = hi.unwrap_or(&[]);
    let mut i = 0;
    while i < low.len() && i < high.len() && low[i] == high[i] {
        i += 1;
    }
    let a = low.get(i).map_or(ORDER_KEY_MIN - 1, |&c| u32::from(c));
    let b = hi
        .and_then(|h| h.get(i))
        .map_or(ORDER_KEY_MAX + 1, |&c| u32::from(c));
    if b > a + 1 {
        let mid = u16::try_from((a + b) / 2).unwrap_or(u16::MAX);
        return Some(concat(&low[..i], &[mid]));
    }
    if i < low.len() {
        let rest = key_between(Some(&low[i + 1..]), None).unwrap_or_else(|| vec![ORDER_KEY_MID]);
        return Some(concat(&low[..=i], &rest));
    }
    let h = hi.filter(|h| !h.is_empty())?;
    let rest = h.get(i + 1..).unwrap_or(&[]);
    if rest.is_empty() {
        return None;
    }
    let below = key_between(None, Some(rest)).unwrap_or_default();
    Some(concat(&h[..=i], &below))
}

fn key_with_suffix(lo: Option<&[u16]>, hi: &[u16], suffix: &[u16]) -> Option<Vec<u16>> {
    let mut key = key_between(lo, Some(hi));
    while let Some(k) = key {
        let with = concat(&k, suffix);
        if with.as_slice() < hi {
            return Some(with);
        }
        if !hi.starts_with(&k) {
            return None;
        }
        key = key_between(Some(&k), Some(hi));
    }
    None
}

fn order_key_between_units(
    lo: Option<&[u16]>,
    hi: Option<&[u16]>,
    suffix: &[u16],
    falsy: bool,
) -> Vec<u16> {
    match key_between(lo, hi) {
        None => {
            let base = key_between(lo, None).unwrap_or_else(|| vec![ORDER_KEY_MID]);
            concat(&base, suffix)
        }
        Some(key) if falsy => key,
        Some(key) => match hi {
            None => concat(&key, suffix),
            Some(hi) => key_with_suffix(lo, hi, suffix).unwrap_or(key),
        },
    }
}

/// Port of `compareOrderKeys` (`packages/scene-graph/src/order-keys.ts:13`).
pub fn compare_order_keys(a: String, b: String) -> Result<f64, String> {
    if a == b {
        return Ok(0.0);
    }
    Ok(if a.encode_utf16().lt(b.encode_utf16()) {
        -1.0
    } else {
        1.0
    })
}

fn to_uint16(x: f64) -> u16 {
    if !x.is_finite() {
        return 0;
    }
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "rem_euclid(65536.0) is in [0, 65536)"
    )]
    {
        u16::try_from(x.trunc().rem_euclid(65_536.0) as u32).unwrap_or(0)
    }
}

fn fractional_position_units(index: f64) -> Result<Vec<u16>, String> {
    let num_tildes = (index / INDEX_KEY_BASE).floor();
    let last_char = to_uint16(f64::from(ORDER_KEY_MIN) + index % INDEX_KEY_BASE);
    if num_tildes < 0.0 || num_tildes == f64::INFINITY {
        return Err(format!(
            "RangeError: Invalid count value: {}",
            js::number_to_string(num_tildes)
        ));
    }
    let count = if num_tildes.is_nan() { 0.0 } else { num_tildes };
    if count >= MAX_STRING_LENGTH {
        return Err("RangeError: Invalid string length".into());
    }
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "count is checked finite, non-negative, and below MAX_STRING_LENGTH"
    )]
    let mut units = vec![ORDER_KEY_MAX as u16; count as usize];
    units.push(last_char);
    Ok(units)
}

/// Port of `fractionalPosition` (`packages/scene-graph/src/order-keys.ts:19`).
pub fn fractional_position(index: f64) -> Result<String, String> {
    Ok(String::from_utf16_lossy(&fractional_position_units(index)?))
}

/// Port of `orderKeyBetween` (`packages/scene-graph/src/order-keys.ts:71`).
pub fn order_key_between(lo: Value, hi: Value, suffix: Value) -> Result<Value, String> {
    let (lo, hi) = bounds(&lo, &hi)?;
    let (suffix, falsy) = suffix_text(&suffix)?;
    let key = order_key_between_units(lo.as_deref(), hi.as_deref(), &suffix, falsy);
    Ok(js::utf16_string(&key))
}

/// Port of `hasOrderKeyBetween` (`packages/scene-graph/src/order-keys.ts:80`).
pub fn has_order_key_between(lo: Value, hi: Value) -> Result<bool, String> {
    let (lo, hi) = bounds(&lo, &hi)?;
    Ok(key_between(lo.as_deref(), hi.as_deref()).is_some())
}

fn increasing_key_indices(source_keys: &[Option<Vec<u16>>]) -> HashSet<usize> {
    let mut tails: Vec<usize> = Vec::new();
    let mut previous: HashMap<usize, usize> = HashMap::new();
    for (index, key) in source_keys.iter().enumerate() {
        let Some(key) = key.as_deref().filter(|k| !k.is_empty()) else {
            continue;
        };
        let (mut low, mut high) = (0, tails.len());
        while low < high {
            let mid = (low + high) >> 1;
            let at = source_keys[tails[mid]].as_deref().unwrap_or(&[]);
            if at < key {
                low = mid + 1;
            } else {
                high = mid;
            }
        }
        if low == 0 && index > 0 && key_between(None, Some(key)).is_none() {
            continue;
        }
        if low > 0 {
            previous.insert(index, tails[low - 1]);
        }
        if low < tails.len() {
            tails[low] = index;
        } else {
            tails.push(index);
        }
    }
    let mut kept = HashSet::new();
    let mut at = tails.last().copied();
    while let Some(index) = at {
        kept.insert(index);
        at = previous.get(&index).copied();
    }
    kept
}

/// A suffix source: the app's `randomKeySuffix` draws a new suffix for every generated key.
type SuffixSource<'a> = Option<&'a mut dyn FnMut() -> Vec<u16>>;

fn next_sibling_key(
    index: usize,
    lo: Option<&[u16]>,
    upper: Option<&[u16]>,
    suffix: &mut SuffixSource,
) -> Result<Option<Vec<u16>>, String> {
    if let Some(source) = suffix {
        let suf = source();
        let key = order_key_between_units(lo, upper, &suf, suf.is_empty());
        return Ok((upper.is_none_or(|u| key.as_slice() < u)).then_some(key));
    }
    let candidate = fractional_position_units(index as f64)?;
    if lo.is_none_or(|l| candidate.as_slice() > l) && upper.is_none_or(|u| candidate.as_slice() < u)
    {
        return Ok(Some(candidate));
    }
    Ok(key_between(lo, upper))
}

fn fill_pending(
    prev: Option<&[u16]>,
    pending: &[usize],
    upper: Option<&[u16]>,
    suffix: &mut SuffixSource,
) -> Result<Option<Vec<Vec<u16>>>, String> {
    let mut filled = Vec::with_capacity(pending.len());
    let mut lo: Option<Vec<u16>> = prev.map(<[u16]>::to_vec);
    for &index in pending {
        let Some(key) = next_sibling_key(index, lo.as_deref(), upper, &mut *suffix)? else {
            return Ok(None);
        };
        filled.push(key.clone());
        lo = Some(key);
    }
    Ok(Some(filled))
}

/// Port of `siblingOrderKeys` (`packages/scene-graph/src/order-keys.ts:122`) with an optional
/// constant suffix (`{ suffix: () => suffix }` when `suffix` is not `undefined`).
pub fn sibling_order_keys(source_keys: Value, suffix: Value) -> Result<Vec<Value>, String> {
    let fixed = if js::is_undefined(&suffix) {
        None
    } else {
        Some(suffix_text(&suffix)?.0)
    };
    match fixed {
        None => sibling_order_keys_with_source(source_keys, None),
        Some(text) => {
            let mut source = move || text.clone();
            sibling_order_keys_with_source(source_keys, Some(&mut source))
        }
    }
}

/// `siblingOrderKeys(sourceKeys, { suffix })` for a source that runs once per generated key, as
/// the app's `randomKeySuffix` draws a new suffix each time.
pub fn sibling_order_keys_with_source(
    source_keys: Value,
    mut suffix: SuffixSource,
) -> Result<Vec<Value>, String> {
    let items = match source_keys {
        Value::Null => {
            return Err("TypeError: Cannot read properties of null (reading 'length')".into());
        }
        v if js::is_undefined(&v) => return Err(UNDEFINED_LENGTH.into()),
        Value::Array(items) => items,
        _ => return Ok(Vec::new()),
    };
    let parsed: Vec<Option<Vec<u16>>> = items
        .into_iter()
        .map(|item| {
            if js::is_undefined(&item) || item.is_null() {
                None
            } else {
                js::string_units(&item).filter(|u| !u.is_empty())
            }
        })
        .collect();

    let mut keys: Vec<Vec<u16>> = vec![Vec::new(); parsed.len()];
    let mut prev: Option<Vec<u16>> = None;
    let mut pending: Vec<usize> = Vec::new();
    let kept = increasing_key_indices(&parsed);

    for (index, key) in parsed.iter().enumerate() {
        let key = key.as_deref().filter(|k| !k.is_empty());
        let filled = match key {
            Some(k) if kept.contains(&index) => {
                fill_pending(prev.as_deref(), &pending, Some(k), &mut suffix)?
            }
            _ => None,
        };
        if let (Some(k), Some(filled)) = (key, filled) {
            for (i, &p) in pending.iter().enumerate() {
                keys[p] = filled[i].clone();
            }
            keys[index] = k.to_vec();
            prev = Some(k.to_vec());
            pending.clear();
        } else {
            pending.push(index);
        }
    }
    let rest = fill_pending(prev.as_deref(), &pending, None, &mut suffix)?.unwrap_or_default();
    for (i, &p) in pending.iter().enumerate() {
        if let Some(key) = rest.get(i) {
            keys[p] = key.clone();
        }
    }
    Ok(keys.iter().map(|u| js::utf16_string(u)).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn sibling_keys_preserve_order_and_support_suffix() {
        assert_eq!(
            sibling_order_keys(json!([null, null, null]), js::undefined()),
            Ok(vec![json!("!"), json!("\""), json!("#")])
        );
        let with_suffix = sibling_order_keys(
            json!(["!", { "$undefined": true }, { "$undefined": true }, "%"]),
            json!("Q"),
        )
        .unwrap_or_default();
        assert_eq!(with_suffix[0], json!("!"));
        assert_eq!(with_suffix[3], json!("%"));
        assert!(with_suffix[1].as_str().is_some_and(|s| s.ends_with('Q')));
    }
}
