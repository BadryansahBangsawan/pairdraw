//! The Rust port of `packages/drawio/src/inflate.ts`.
//!
//! Arguments arrive as the JavaScript values the original sees, so `boundedInflate` reads
//! `data.length`, calls `data.subarray` and writes `budget.remaining` the way JavaScript does for
//! any shape, strict mode included.

#![forbid(unsafe_code)]

use std::sync::LazyLock;

use percent_encoding::percent_decode_str;
use regex::{Captures, Regex};
use serde_json::{Map, Value, json};

use crate::js;

const MAX_INFLATED_BYTES: f64 = 32.0 * 1024.0 * 1024.0;
const STEP_BYTES: usize = 4096;
const BIGINT_MIX: &str = "TypeError: Cannot mix BigInt and other types, use explicit conversions";
/// The characters JavaScript's `Number(string)` trims: `WhiteSpace` and `LineTerminator`.
const JS_SPACES: &str = "\t\n\u{b}\u{c}\r \u{a0}\u{1680}\u{2000}\u{2001}\u{2002}\u{2003}\u{2004}\u{2005}\u{2006}\u{2007}\u{2008}\u{2009}\u{200a}\u{2028}\u{2029}\u{202f}\u{205f}\u{3000}\u{feff}";
/// `ESCAPE_RUN`: a run of escapes, decoded together.
static ESCAPE_RUN: LazyLock<Regex> =
    LazyLock::new(|| Regex::new("(?:%[0-9A-Fa-f]{2})+").unwrap_or_else(|e| unreachable!("{e}")));
/// A `%` and the escape it starts, if any: `STRAY_PERCENT` without its lookahead.
static PERCENT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new("%([0-9A-Fa-f]{2})?").unwrap_or_else(|e| unreachable!("{e}")));

/// Port of `inflateBudget` (`packages/drawio/src/inflate.ts:16`).
pub fn inflate_budget(bytes: Value) -> Result<Value, String> {
    let default = js::is_undefined(&bytes).then(|| js::number(MAX_INFLATED_BYTES));
    Ok(json!({ "remaining": default.unwrap_or(bytes) }))
}

/// The value inside a `{"$object": ...}` escape, or the object itself; `None` for markers that
/// stand for other values (`$bytes`, `$undefined`, ...).
fn plain_object(v: &mut Value) -> Option<&mut Map<String, Value>> {
    let escaped = v
        .as_object()
        .is_some_and(|o| o.len() == 1 && o.keys().all(|k| k.starts_with('$')));
    if !escaped {
        return v.as_object_mut();
    }
    v.as_object_mut()?.get_mut("$object")?.as_object_mut()
}

/// `Number(string)`.
fn string_to_number(text: &str) -> f64 {
    let s = text.trim_matches(|c| JS_SPACES.contains(c));
    let radix = match s.get(..2) {
        Some("0x" | "0X") => 16,
        Some("0o" | "0O") => 8,
        Some("0b" | "0B") => 2,
        _ => 10,
    };
    let digits = s.get(2..).unwrap_or_default();
    let unsigned = s.strip_prefix(['+', '-']).unwrap_or(s);
    match s {
        "" => 0.0,
        "Infinity" | "+Infinity" => f64::INFINITY,
        "-Infinity" => f64::NEG_INFINITY,
        _ if radix != 10 && !digits.is_empty() && digits.chars().all(|c| c.is_digit(radix)) => {
            let digit =
                |n: f64, c: char| n * f64::from(radix) + f64::from(c.to_digit(radix).unwrap_or(0));
            u128::from_str_radix(digits, radix)
                .map_or_else(|_| digits.chars().fold(0.0, digit), |n| n as f64)
        }
        _ if radix != 10 || !unsigned.starts_with(|c: char| c.is_ascii_digit() || c == '.') => {
            f64::NAN
        }
        _ => s.parse().unwrap_or(f64::NAN),
    }
}

/// `Number(v)` for the values a budget's `remaining` holds.
fn to_number(v: Option<&Value>) -> Result<f64, String> {
    let Some(v) = v else { return Ok(f64::NAN) };
    if let Some(n) = js::as_number(v) {
        return Ok(n);
    }
    Ok(match v {
        Value::Null => 0.0,
        Value::Bool(b) => f64::from(u8::from(*b)),
        Value::String(s) => string_to_number(s),
        Value::Array(items) => match items.as_slice() {
            [] | [Value::Null] => 0.0,
            [one] if one.is_string() || js::as_number(one).is_some() => to_number(Some(one))?,
            _ => f64::NAN,
        },
        Value::Object(o) if o.contains_key("$bigint") => return Err(BIGINT_MIX.into()),
        _ => f64::NAN,
    })
}

/// The `TypeError` reading `property` of `null` or `undefined` throws.
fn read_nullish(v: &Value, prop: &str) -> Result<(), String> {
    let kind = match v {
        Value::Null => "null",
        v if js::is_undefined(v) => "undefined",
        _ => return Ok(()),
    };
    Err(format!(
        "TypeError: Cannot read properties of {kind} (reading '{prop}')"
    ))
}

/// `budget.remaining -= length`, then the original's check.
fn charge(budget: &mut Value, length: usize) -> Result<(), String> {
    read_nullish(budget, "remaining")?;
    let primitive = match &*budget {
        Value::Bool(b) => Some(format!("boolean '{b}'")),
        Value::String(s) => Some(format!("string '{s}'")),
        v => js::as_number(v).map(|n| format!("number '{}'", js::number_to_string(n))),
    };
    if let Some(p) = primitive {
        return Err(format!(
            "TypeError: Cannot create property 'remaining' on {p}"
        ));
    }
    let Some(object) = plain_object(budget) else {
        return Ok(());
    };
    let remaining = to_number(object.get("remaining"))? - length as f64;
    object.insert("remaining".into(), js::number(remaining));
    if remaining < 0.0 {
        return Err("RangeError: The draw.io file unpacks to too much data".into());
    }
    Ok(())
}

/// `data.length` as `start < data.length` compares it: whether a first step runs.
fn has_first_step(data: &Value) -> Result<bool, String> {
    read_nullish(data, "length")?;
    let length = match data {
        Value::String(s) => s.encode_utf16().count() as f64,
        Value::Array(items) => items.len() as f64,
        Value::Object(o) => match o.get("$utf16").and_then(Value::as_array) {
            Some(units) if o.len() == 1 => units.len() as f64,
            _ => plain_object(&mut data.clone())
                .map_or(Ok(f64::NAN), |o| to_number(o.get("length")))?,
        },
        _ => f64::NAN,
    };
    Ok(0.0 < length)
}

/// Port of `boundedInflate` (`packages/drawio/src/inflate.ts:21`).
pub fn bounded_inflate(data: Value, budget: &mut Value) -> Result<Value, String> {
    let bytes = match data.as_object().filter(|o| o.len() == 1) {
        Some(o) => o.get("$bytes").or_else(|| o.get("$buffer")),
        None => None,
    };
    let Some(bytes) = bytes else {
        if has_first_step(&data)? {
            return Err("TypeError: data.subarray is not a function".into());
        }
        return Ok(json!({ "$bytes": [] }));
    };
    let data: Vec<u8> = bytes
        .as_array()
        .map(|a| a.iter().map(|b| b.as_u64().unwrap_or(0) as u8).collect())
        .unwrap_or_default();
    let mut output = Vec::new();
    let mut inflater = fflate::Inflate::new();
    for start in (0..data.len()).step_by(STEP_BYTES) {
        let end = start + STEP_BYTES;
        let chunk = &data[start..end.min(data.len())];
        inflater.push(chunk, end >= data.len(), &mut |piece| {
            charge(budget, piece.len())?;
            output.extend_from_slice(piece);
            Ok(())
        })?;
    }
    Ok(json!({ "$bytes": output }))
}

/// Port of `percentDecoded` (`packages/drawio/src/inflate.ts:52`).
pub fn percent_decoded(text: String) -> Result<String, String> {
    // `decodeURIComponent` over text whose every `%` starts an escape; `None` where it throws.
    let decode = |t: &str| Some(percent_decode_str(t).decode_utf8().ok()?.into_owned());
    let stray = |c: &Captures| format!("%{}", c.get(1).map_or("25", |m| m.as_str()));
    let escaped = PERCENT.replace_all(&text, stray);
    if let Some(decoded) = decode(&escaped) {
        return Ok(decoded);
    }
    let decode_run = |run: &Captures| decode(&run[0]).unwrap_or_else(|| run[0].to_string());
    Ok(ESCAPE_RUN.replace_all(&escaped, decode_run).into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_and_keeps_stray_percents() {
        assert_eq!(
            percent_decoded("50% done%20%E2%82%AC".into()),
            Ok("50% done €".to_string())
        );
        assert_eq!(percent_decoded("%FF%41".into()), Ok("%FF%41".to_string()));
        assert_eq!(percent_decoded("%41 %FF".into()), Ok("A %FF".to_string()));
    }

    #[test]
    fn charges_the_budget() {
        let mut budget = json!({ "remaining": 2 });
        // A stored block holding "abc".
        let data = json!({ "$bytes": [1, 3, 0, 252, 255, 97, 98, 99] });
        let error = bounded_inflate(data, &mut budget).unwrap_err();
        assert!(error.starts_with("RangeError"));
        assert_eq!(budget, json!({ "remaining": -1 }));
    }

    #[test]
    fn converts_strings_as_number_does() {
        for (t, n) in [(" 12 ", 12.0), ("", 0.0), ("0x1f", 31.0), ("1e3", 1e3)] {
            assert_eq!(string_to_number(t), n);
        }
        assert_eq!(string_to_number("-Infinity"), f64::NEG_INFINITY);
        for text in ["-0x1", "inf", "1e", ".", "0b2"] {
            assert!(string_to_number(text).is_nan());
        }
    }
}
