//! The JavaScript value an argument arrives as, and what property reads, `ToNumber`, `String()`
//! and typed-array stores do to it. The originals are typed, but run as plain JavaScript, so an
//! argument of any shape reaches them.

use serde_json::{Map, Value, json};

use crate::js;

#[derive(Clone, Debug)]
pub enum Js {
    Undefined,
    Null,
    Bool(bool),
    Num(f64),
    BigInt(i128),
    Str(Vec<u16>),
    Arr(Vec<Js>),
    /// A `Uint8Array`; `buffer` marks a Node `Buffer`.
    Bytes {
        data: Vec<u8>,
        buffer: bool,
    },
    Obj(Vec<(String, Js)>),
    /// A value with none of the properties these functions read (a `Map`, a `Date`, ...),
    /// kept as it arrived so it can be returned unchanged.
    Opaque(Value),
}

pub fn units(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

fn marker(o: &Map<String, Value>) -> Option<(&str, &Value)> {
    if o.len() != 1 {
        return None;
    }
    let (key, value) = o.iter().next()?;
    key.starts_with('$').then_some((key.as_str(), value))
}

fn object_of(o: &Map<String, Value>) -> Js {
    Js::Obj(o.iter().map(|(k, v)| (k.clone(), from_value(v))).collect())
}

fn byte_list(b: &Value) -> Vec<u8> {
    b.as_array()
        .map(|a| {
            a.iter()
                .map(|x| u8::try_from(x.as_u64().unwrap_or(0)).unwrap_or(0))
                .collect()
        })
        .unwrap_or_default()
}

/// The JavaScript value a structured argument stands for, markers decoded.
pub fn from_value(v: &Value) -> Js {
    match v {
        Value::Null => Js::Null,
        Value::Bool(b) => Js::Bool(*b),
        Value::Number(n) => Js::Num(n.as_f64().unwrap_or(f64::NAN)),
        Value::String(s) => Js::Str(units(s)),
        Value::Array(items) => Js::Arr(items.iter().map(from_value).collect()),
        Value::Object(o) => match marker(o) {
            None => object_of(o),
            Some(("$undefined", _)) => Js::Undefined,
            Some(("$num", n)) => Js::Num(
                n.as_str()
                    .and_then(|t| t.parse::<f64>().ok())
                    .unwrap_or(f64::NAN),
            ),
            Some(("$utf16", _)) => Js::Str(js::string_units(v).unwrap_or_default()),
            Some(("$bytes", b)) => Js::Bytes {
                data: byte_list(b),
                buffer: false,
            },
            Some(("$buffer", b)) => Js::Bytes {
                data: byte_list(b),
                buffer: true,
            },
            Some(("$bigint", b)) => b
                .as_str()
                .and_then(|s| s.parse::<i128>().ok())
                .map_or(Js::Opaque(v.clone()), Js::BigInt),
            Some(("$object", inner)) => inner.as_object().map_or(Js::Obj(Vec::new()), object_of),
            Some(_) => Js::Opaque(v.clone()),
        },
    }
}

pub fn bytes_value(data: &[u8]) -> Value {
    json!({ "$bytes": data })
}

/// The structured value the bindings turn back into this JavaScript value.
pub fn to_value(v: &Js) -> Value {
    match v {
        Js::Undefined => js::undefined(),
        Js::Null => Value::Null,
        Js::Bool(b) => Value::Bool(*b),
        Js::Num(n) => js::number(*n),
        Js::BigInt(b) => json!({ "$bigint": b.to_string() }),
        Js::Str(u) => match String::from_utf16(u) {
            Ok(s) => Value::String(s),
            Err(_) => js::utf16_string(u),
        },
        Js::Arr(items) => Value::Array(items.iter().map(to_value).collect()),
        Js::Bytes { data, buffer } => {
            if *buffer {
                json!({ "$buffer": data })
            } else {
                bytes_value(data)
            }
        }
        Js::Obj(entries) => {
            let map: Map<String, Value> = entries
                .iter()
                .map(|(k, v)| (k.clone(), to_value(v)))
                .collect();
            let escaped = map.len() == 1 && map.keys().all(|k| k.starts_with('$'));
            if escaped {
                json!({ "$object": map })
            } else {
                Value::Object(map)
            }
        }
        Js::Opaque(v) => v.clone(),
    }
}

pub fn type_error_reading(v: &Js, key: &str) -> Result<(), String> {
    let what = match v {
        Js::Undefined => "undefined",
        Js::Null => "null",
        _ => return Ok(()),
    };
    Err(format!(
        "TypeError: Cannot read properties of {what} (reading '{key}')"
    ))
}

/// The canonical array index a property key names, as `"0"` or `"12"` (not `"01"`).
pub fn array_index(key: &str) -> Option<usize> {
    if key.is_empty() || (key.len() > 1 && key.starts_with('0')) {
        return None;
    }
    if !key.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    key.parse().ok()
}

/// `v[key]`.
pub fn get(v: &Js, key: &str) -> Result<Js, String> {
    type_error_reading(v, key)?;
    Ok(match v {
        Js::Str(u) => {
            if key == "length" {
                Js::Num(u.len() as f64)
            } else {
                array_index(key)
                    .and_then(|i| u.get(i))
                    .map_or(Js::Undefined, |c| Js::Str(vec![*c]))
            }
        }
        Js::Arr(items) => {
            if key == "length" {
                Js::Num(items.len() as f64)
            } else {
                array_index(key)
                    .and_then(|i| items.get(i))
                    .cloned()
                    .unwrap_or(Js::Undefined)
            }
        }
        Js::Bytes { data, .. } => {
            if key == "length" || key == "byteLength" {
                Js::Num(data.len() as f64)
            } else {
                array_index(key)
                    .and_then(|i| data.get(i))
                    .map_or(Js::Undefined, |b| Js::Num(f64::from(*b)))
            }
        }
        Js::Obj(entries) => entries
            .iter()
            .find(|(k, _)| k == key)
            .map_or(Js::Undefined, |(_, v)| v.clone()),
        _ => Js::Undefined,
    })
}

/// `v[n]` for a number `n`.
pub fn get_at(v: &Js, n: f64) -> Result<Js, String> {
    get(v, &js::number_to_string(n))
}

pub fn is_js_space(c: char) -> bool {
    matches!(
        c,
        '\u{9}'..='\u{d}'
            | ' '
            | '\u{a0}'
            | '\u{1680}'
            | '\u{2000}'..='\u{200a}'
            | '\u{2028}'
            | '\u{2029}'
            | '\u{202f}'
            | '\u{205f}'
            | '\u{3000}'
            | '\u{feff}'
    )
}

fn radix_digits(digits: &str, radix: u32) -> Option<u128> {
    if digits.is_empty() || !digits.chars().all(|c| c.is_digit(radix)) {
        return None;
    }
    u128::from_str_radix(digits, radix).ok()
}

fn radix_number(digits: &str, radix: u32) -> f64 {
    if digits.is_empty() || !digits.chars().all(|c| c.is_digit(radix)) {
        return f64::NAN;
    }
    digits.chars().fold(0.0, |acc, c| {
        acc * f64::from(radix) + f64::from(c.to_digit(radix).unwrap_or(0))
    })
}

/// `Number(string)`.
pub fn string_to_number(u: &[u16]) -> f64 {
    let text = String::from_utf16_lossy(u);
    let s = text.trim_matches(is_js_space);
    if s.is_empty() {
        return 0.0;
    }
    for (prefix, radix) in [
        ("0x", 16),
        ("0X", 16),
        ("0o", 8),
        ("0O", 8),
        ("0b", 2),
        ("0B", 2),
    ] {
        if let Some(rest) = s.strip_prefix(prefix) {
            return radix_digits(rest, radix)
                .map_or_else(|| radix_number(rest, radix), |n| n as f64);
        }
    }
    let (sign, body) = match s.as_bytes()[0] {
        b'-' => (-1.0, &s[1..]),
        b'+' => (1.0, &s[1..]),
        _ => (1.0, s),
    };
    if body == "Infinity" {
        return sign * f64::INFINITY;
    }
    let (mantissa, exponent) = match body.find(['e', 'E']) {
        Some(at) => (&body[..at], Some(&body[at + 1..])),
        None => (body, None),
    };
    let (int, frac) = mantissa.split_once('.').unwrap_or((mantissa, ""));
    let digits = |t: &str| t.bytes().all(|b| b.is_ascii_digit());
    if (int.is_empty() && frac.is_empty()) || !digits(int) || !digits(frac) {
        return f64::NAN;
    }
    let exponent = match exponent {
        None => "0",
        Some(e) => {
            let unsigned = e.strip_prefix(['+', '-']).unwrap_or(e);
            if unsigned.is_empty() || !digits(unsigned) {
                return f64::NAN;
            }
            e
        }
    };
    let int = if int.is_empty() { "0" } else { int };
    let frac = if frac.is_empty() { "0" } else { frac };
    format!("{int}.{frac}e{exponent}")
        .parse::<f64>()
        .map_or(f64::NAN, |n| sign * n)
}

/// `BigInt(string)`, a `SyntaxError` for text that is no integer.
pub fn string_to_bigint(u: &[u16]) -> Result<i128, String> {
    let text = String::from_utf16_lossy(u);
    let s = text.trim_matches(is_js_space);
    let fail = || format!("SyntaxError: Cannot convert {text} to a BigInt");
    if s.is_empty() {
        return Ok(0);
    }
    for (prefix, radix) in [
        ("0x", 16),
        ("0X", 16),
        ("0o", 8),
        ("0O", 8),
        ("0b", 2),
        ("0B", 2),
    ] {
        if let Some(rest) = s.strip_prefix(prefix) {
            return radix_digits(rest, radix)
                .and_then(|n| i128::try_from(n).ok())
                .ok_or_else(fail);
        }
    }
    let (negative, body) = match s.as_bytes()[0] {
        b'-' => (true, &s[1..]),
        b'+' => (false, &s[1..]),
        _ => (false, s),
    };
    let n = radix_digits(body, 10)
        .and_then(|n| i128::try_from(n).ok())
        .ok_or_else(fail)?;
    Ok(if negative { -n } else { n })
}

/// `String(v)`, as template literals and `+` convert a value.
pub fn to_string16(v: &Js) -> Vec<u16> {
    match v {
        Js::Undefined => units("undefined"),
        Js::Null => units("null"),
        Js::Bool(b) => units(if *b { "true" } else { "false" }),
        Js::Num(n) => units(&js::number_to_string(*n)),
        Js::BigInt(b) => units(&b.to_string()),
        Js::Str(u) => u.clone(),
        Js::Obj(_) | Js::Opaque(_) => units("[object Object]"),
        Js::Bytes { data, .. } => {
            units(&data.iter().map(u8::to_string).collect::<Vec<_>>().join(","))
        }
        Js::Arr(items) => {
            let mut out = Vec::new();
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push(u16::from(b','));
                }
                if !matches!(item, Js::Undefined | Js::Null) {
                    out.extend(to_string16(item));
                }
            }
            out
        }
    }
}

pub fn to_string(v: &Js) -> String {
    String::from_utf16_lossy(&to_string16(v))
}

/// `Number(v)`; a bigint throws, as it does in arithmetic with numbers.
pub fn to_number(v: &Js) -> Result<f64, String> {
    Ok(match v {
        Js::Undefined | Js::Obj(_) | Js::Opaque(_) => f64::NAN,
        Js::Null => 0.0,
        Js::Bool(b) => f64::from(u8::from(*b)),
        Js::Num(n) => *n,
        Js::BigInt(_) => {
            return Err("TypeError: Cannot convert a BigInt value to a number".into());
        }
        Js::Str(u) => string_to_number(u),
        Js::Arr(_) | Js::Bytes { .. } => string_to_number(&to_string16(v)),
    })
}

/// The number `v` compares as against a number (`v < 0`), bigints exactly.
pub fn compare_number(v: &Js) -> f64 {
    match v {
        Js::BigInt(b) => *b as f64,
        _ => to_number(v).unwrap_or(f64::NAN),
    }
}

pub fn truthy(v: &Js) -> bool {
    match v {
        Js::Undefined | Js::Null => false,
        Js::Bool(b) => *b,
        Js::Num(n) => *n != 0.0 && !n.is_nan(),
        Js::BigInt(b) => *b != 0,
        Js::Str(u) => !u.is_empty(),
        _ => true,
    }
}

pub fn nullish(v: &Js) -> bool {
    matches!(v, Js::Undefined | Js::Null)
}

pub fn to_uint32(n: f64) -> u32 {
    if !n.is_finite() {
        return 0;
    }
    n.trunc().rem_euclid(f64::from(u32::MAX) + 1.0) as u32
}

pub fn to_int32(n: f64) -> i32 {
    to_uint32(n).cast_signed()
}

/// `uint8Array[i] = v`.
pub fn to_uint8(v: &Js) -> Result<u8, String> {
    let n = to_number(v)?;
    Ok(if n.is_finite() {
        n.trunc().rem_euclid(256.0) as u8
    } else {
        0
    })
}

/// `a === b` for a value and a number.
pub fn is_number(v: &Js, n: f64) -> bool {
    matches!(v, Js::Num(x) if *x == n)
}

/// `parseInt(text, 10)`.
pub fn parse_int10(text: &[u16]) -> f64 {
    let s = String::from_utf16_lossy(text);
    let s = s.trim_start_matches(is_js_space);
    let (sign, body) = match s.as_bytes().first() {
        Some(b'-') => (-1.0, &s[1..]),
        Some(b'+') => (1.0, &s[1..]),
        _ => (1.0, s),
    };
    let end = body
        .bytes()
        .position(|b| !b.is_ascii_digit())
        .unwrap_or(body.len());
    if end == 0 {
        return f64::NAN;
    }
    sign * body[..end].parse::<f64>().unwrap_or(f64::NAN)
}

/// The bytes `TextDecoder.decode(v)` reads, or its `TypeError` for anything else.
pub fn buffer_source(v: &Js) -> Result<&[u8], String> {
    match v {
        Js::Bytes { data, .. } => Ok(data),
        _ => Err(
            "TypeError: The \"input\" argument must be an instance of ArrayBuffer or ArrayBufferView"
                .into(),
        ),
    }
}

/// `TextDecoder` (UTF-8, replacement characters, a leading BOM dropped).
pub fn utf8_decode(bytes: &[u8]) -> String {
    let bytes = bytes.strip_prefix(&[0xef, 0xbb, 0xbf]).unwrap_or(bytes);
    String::from_utf8_lossy(bytes).into_owned()
}

/// `v.slice(start, end)` on a byte array, string or array; `end` past the length clamps.
pub fn slice(v: &Js, start: usize, end: Option<usize>) -> Result<Js, String> {
    type_error_reading(v, "slice")?;
    fn cut<T: Clone>(items: &[T], start: usize, end: Option<usize>) -> Vec<T> {
        let end = end.unwrap_or(items.len()).min(items.len());
        items.get(start.min(end)..end).unwrap_or_default().to_vec()
    }
    Ok(match v {
        Js::Bytes { data, buffer } => Js::Bytes {
            data: cut(data, start, end),
            buffer: *buffer,
        },
        Js::Str(u) => Js::Str(cut(u, start, end)),
        Js::Arr(items) => Js::Arr(cut(items, start, end)),
        _ => return Err("TypeError: data.slice is not a function".into()),
    })
}
