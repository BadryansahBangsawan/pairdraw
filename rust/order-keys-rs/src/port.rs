//! The Rust port of `packages/scene-graph/src/order-keys.ts`.
//!
//! Keys are handled as UTF-16 code units, as JavaScript compares and slices them. The bounds
//! arrive as JavaScript values so `undefined` stays apart from `null`: an `undefined` upper bound
//! reaches `hi.length` and throws there, as the original does.

#![forbid(unsafe_code)]

use serde_json::Value;

use crate::js;

const ORDER_KEY_MIN: u32 = 33; // '!'
const ORDER_KEY_MAX: u32 = 126; // '~'
const ORDER_KEY_MID: u16 = b'O' as u16;
const INDEX_KEY_BASE: f64 = (ORDER_KEY_MAX - ORDER_KEY_MIN + 1) as f64;
/// V8's `String::kMaxLength` on 64-bit hosts.
const MAX_STRING_LENGTH: f64 = 536_870_888.0;
const UNDEFINED_LENGTH: &str = "TypeError: Cannot read properties of undefined (reading 'length')";

/// A bound as the original receives it.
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

/// A pair of optional `lo` and `hi` keys as UTF-16 code units.
type Bounds = (Option<Vec<u16>>, Option<Vec<u16>>);

/// The bounds `keyBetween` sees: `lo ?? ''` treats `undefined` like `null`, and an `undefined`
/// `hi` throws at `hi.length`.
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

/// `${suffix}` and `!suffix`, for the values a caller can pass (`undefined` is the default `''`).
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

/// `keyWithSuffix`: a key above `lo` with room for `suffix` below `hi`.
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

/// JS `ToUint16`, as `String.fromCharCode` applies it.
fn to_uint16(x: f64) -> u16 {
    if !x.is_finite() {
        return 0;
    }
    u16::try_from(x.trunc().rem_euclid(65_536.0) as u32).unwrap_or(0)
}

/// Port of `fractionalPosition` (`packages/scene-graph/src/order-keys.ts:19`).
pub fn fractional_position(index: f64) -> Result<String, String> {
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
    // `count` is a whole number below the maximum string length here.
    let mut units = vec![ORDER_KEY_MAX as u16; count as usize];
    units.push(last_char);
    Ok(String::from_utf16_lossy(&units))
}

/// Port of `orderKeyBetween` (`packages/scene-graph/src/order-keys.ts:71`).
pub fn order_key_between(lo: Value, hi: Value, suffix: Value) -> Result<Value, String> {
    let (lo, hi) = bounds(&lo, &hi)?;
    let (suffix, falsy) = suffix_text(&suffix)?;
    let (lo, hi) = (lo.as_deref(), hi.as_deref());
    let key = match key_between(lo, hi) {
        None => {
            let base = key_between(lo, None).unwrap_or_else(|| vec![ORDER_KEY_MID]);
            concat(&base, &suffix)
        }
        Some(key) if falsy => key,
        Some(key) => match hi {
            None => concat(&key, &suffix),
            Some(hi) => key_with_suffix(lo, hi, &suffix).unwrap_or(key),
        },
    };
    Ok(js::utf16_string(&key))
}

/// Port of `hasOrderKeyBetween` (`packages/scene-graph/src/order-keys.ts:80`).
pub fn has_order_key_between(lo: Value, hi: Value) -> Result<bool, String> {
    let (lo, hi) = bounds(&lo, &hi)?;
    Ok(key_between(lo.as_deref(), hi.as_deref()).is_some())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(text: &str) -> Value {
        Value::String(text.into())
    }

    #[test]
    fn keys_fall_between_their_bounds() {
        assert_eq!(
            order_key_between(s("a"), s("c"), js::undefined()),
            Ok(s("b"))
        );
        assert_eq!(
            order_key_between(Value::Null, Value::Null, s("")),
            Ok(s("O"))
        );
        assert_eq!(has_order_key_between(s("a"), s("a!")), Ok(false));
    }

    #[test]
    fn an_undefined_upper_bound_throws() {
        assert!(has_order_key_between(s("a"), js::undefined()).is_err());
    }

    #[test]
    fn fractional_positions_count_tildes() {
        assert_eq!(fractional_position(0.0), Ok("!".into()));
        assert_eq!(fractional_position(94.0), Ok("~!".into()));
        assert!(fractional_position(-1.0).is_err());
    }
}
