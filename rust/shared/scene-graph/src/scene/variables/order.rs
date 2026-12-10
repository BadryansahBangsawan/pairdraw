//! `siblingOrderKeys` without a suffix (order-keys.ts:122), for `setDefaultMode`: the same
//! `keyBetween` as `rust/order-keys-rs`, over UTF-16 code units.

use std::collections::{HashMap, HashSet};

const ORDER_KEY_MIN: u32 = 33;
const ORDER_KEY_MAX: u32 = 126;
const ORDER_KEY_MID: u16 = b'O' as u16;
const INDEX_KEY_BASE: usize = (ORDER_KEY_MAX - ORDER_KEY_MIN + 1) as usize;

fn concat(a: &[u16], b: &[u16]) -> Vec<u16> {
    let mut out = Vec::with_capacity(a.len() + b.len());
    out.extend_from_slice(a);
    out.extend_from_slice(b);
    out
}

/// `keyBetween(lo, hi)` (order-keys.ts:33).
fn key_between(lo: Option<&[u16]>, hi: Option<&[u16]>) -> Option<Vec<u16>> {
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
        let mid = u16::try_from(u32::midpoint(a, b)).unwrap_or(u16::MAX);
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

/// `fractionalPosition(index)` (order-keys.ts:19) for an array index.
fn fractional_position(index: usize) -> Vec<u16> {
    let mut units = vec![ORDER_KEY_MAX as u16; index / INDEX_KEY_BASE];
    units.push(u16::try_from(ORDER_KEY_MIN as usize + index % INDEX_KEY_BASE).unwrap_or(0));
    units
}

/// `increasingKeyIndices(sourceKeys)` (order-keys.ts:96).
fn increasing_key_indices(keys: &[Option<Vec<u16>>]) -> HashSet<usize> {
    let mut tails: Vec<usize> = Vec::new();
    let mut previous: HashMap<usize, usize> = HashMap::new();
    for (index, key) in keys.iter().enumerate() {
        let Some(key) = key.as_deref().filter(|k| !k.is_empty()) else {
            continue;
        };
        let (mut low, mut high) = (0, tails.len());
        while low < high {
            let mid = (low + high) >> 1;
            let at = keys[tails[mid]].as_deref().unwrap_or(&[]);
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

/// `siblingOrderKeys(sourceKeys)` (order-keys.ts:122) with no suffix.
pub fn sibling_order_keys(source: &[Option<Vec<u16>>]) -> Vec<Vec<u16>> {
    let mut keys: Vec<Vec<u16>> = vec![Vec::new(); source.len()];
    let mut prev: Option<Vec<u16>> = None;
    let mut pending: Vec<usize> = Vec::new();
    let fill = |prev: &Option<Vec<u16>>, pending: &[usize], upper: Option<&[u16]>| {
        let mut filled = Vec::new();
        let mut lo = prev.clone();
        for &index in pending {
            let candidate = fractional_position(index);
            let fits = lo.as_ref().is_none_or(|l| candidate > *l)
                && upper.is_none_or(|u| candidate.as_slice() < u);
            let key = if fits {
                candidate
            } else {
                key_between(lo.as_deref(), upper)?
            };
            filled.push(key.clone());
            lo = Some(key);
        }
        Some(filled)
    };
    let kept = increasing_key_indices(source);
    for (index, key) in source.iter().enumerate() {
        let key = key.as_ref().filter(|k| !k.is_empty());
        let filled = match key {
            Some(k) if kept.contains(&index) => fill(&prev, &pending, Some(k)),
            _ => None,
        };
        if let (Some(k), Some(filled)) = (key, filled) {
            for (i, &p) in pending.iter().enumerate() {
                keys[p] = filled[i].clone();
            }
            keys[index] = k.clone();
            prev = Some(k.clone());
            pending.clear();
        } else {
            pending.push(index);
        }
    }
    let rest = fill(&prev, &pending, None).unwrap_or_default();
    for (i, &p) in pending.iter().enumerate() {
        if let Some(key) = rest.get(i) {
            keys[p] = key.clone();
        }
    }
    keys
}
