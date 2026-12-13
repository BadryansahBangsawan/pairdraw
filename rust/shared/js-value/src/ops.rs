//! What V8 does with a [`JsValue`]: `typeof`, truthiness, `String(x)`, `ToNumber`, `===`,
//! SameValueZero, property reads, and the number and bigint parsers behind them.

use crate::{JsValue, units};

/// `typeof value`.
pub fn type_of(value: &JsValue) -> &'static str {
    match value {
        JsValue::Undefined => "undefined",
        JsValue::Bool(_) => "boolean",
        JsValue::Number(_) => "number",
        JsValue::String(_) => "string",
        JsValue::BigInt(_) => "bigint",
        _ => "object",
    }
}

/// `Boolean(value)`.
pub fn truthy(value: &JsValue) -> bool {
    match value {
        JsValue::Undefined | JsValue::Null => false,
        JsValue::Bool(b) => *b,
        JsValue::Number(n) => *n != 0.0 && !n.is_nan(),
        JsValue::String(s) => !s.is_empty(),
        JsValue::BigInt(digits) => digits != "0",
        _ => true,
    }
}

/// `value == null`.
pub fn nullish(value: &JsValue) -> bool {
    matches!(value, JsValue::Undefined | JsValue::Null)
}

/// `a === b`. Objects are never equal: values carry no identity.
pub fn strict_equals(a: &JsValue, b: &JsValue) -> bool {
    match (a, b) {
        (JsValue::Undefined, JsValue::Undefined) | (JsValue::Null, JsValue::Null) => true,
        (JsValue::Bool(x), JsValue::Bool(y)) => x == y,
        (JsValue::Number(x), JsValue::Number(y)) => x == y,
        (JsValue::String(x), JsValue::String(y)) => x == y,
        (JsValue::BigInt(x), JsValue::BigInt(y)) => x == y,
        _ => false,
    }
}

/// SameValueZero, as `Map` keys, `Set` items and `includes` compare: `===` with NaN equal to
/// itself.
pub fn same_value_zero(a: &JsValue, b: &JsValue) -> bool {
    match (a, b) {
        (JsValue::Number(x), JsValue::Number(y)) => x == y || (x.is_nan() && y.is_nan()),
        _ => strict_equals(a, b),
    }
}

/// The `TypeError` reading `key` from `null` or `undefined` throws; `Ok` for other values.
pub fn check_readable(value: &JsValue, key: &str) -> Result<(), String> {
    let what = match value {
        JsValue::Undefined => "undefined",
        JsValue::Null => "null",
        _ => return Ok(()),
    };
    Err(format!(
        "TypeError: Cannot read properties of {what} (reading '{key}')"
    ))
}

fn index_of(key: &str) -> Option<usize> {
    js_json::array_index(&units(key)).and_then(|i| usize::try_from(i).ok())
}

fn sequence<T>(items: &[T], key: &str, item: impl Fn(&T) -> JsValue) -> JsValue {
    if key == "length" {
        return JsValue::Number(items.len() as f64);
    }
    index_of(key)
        .and_then(|i| items.get(i))
        .map_or(JsValue::Undefined, item)
}

/// `value[key]`: own data properties, a string's or array's `length` and indexes, a typed
/// array's `length`, `byteLength` and indexes, and a `Map`'s or `Set`'s `size`. Inherited
/// properties (methods, `constructor`) read as `undefined`.
pub fn get(value: &JsValue, key: &str) -> Result<JsValue, String> {
    check_readable(value, key)?;
    Ok(match value {
        JsValue::String(s) => sequence(s, key, |u| JsValue::String(vec![*u])),
        JsValue::Array(items) => sequence(items, key, Clone::clone),
        JsValue::Bytes(bytes) | JsValue::Buffer(bytes) if key == "byteLength" => {
            JsValue::Number(bytes.len() as f64)
        }
        JsValue::Bytes(bytes) | JsValue::Buffer(bytes) => {
            sequence(bytes, key, |b| JsValue::Number(f64::from(*b)))
        }
        JsValue::Object(object) => object.get(key).cloned().unwrap_or(JsValue::Undefined),
        JsValue::Map(entries) if key == "size" => JsValue::Number(entries.len() as f64),
        JsValue::Set(items) if key == "size" => JsValue::Number(items.len() as f64),
        _ => JsValue::Undefined,
    })
}

/// `value[n]` for a number `n`.
pub fn get_at(value: &JsValue, n: f64) -> Result<JsValue, String> {
    get(value, &js_json::number_to_string(n))
}

/// `String(value)`, as template literals and `+` convert it. `String(date)` of a valid date
/// depends on the local time zone and is refused.
pub fn to_js_string(value: &JsValue) -> Result<Vec<u16>, String> {
    Ok(match value {
        JsValue::Undefined => units("undefined"),
        JsValue::Null => units("null"),
        JsValue::Bool(b) => units(if *b { "true" } else { "false" }),
        JsValue::Number(n) => units(&js_json::number_to_string(*n)),
        JsValue::String(s) => s.clone(),
        JsValue::BigInt(digits) => units(digits),
        JsValue::Object(_) => units("[object Object]"),
        JsValue::Map(_) => units("[object Map]"),
        JsValue::Set(_) => units("[object Set]"),
        JsValue::Bytes(bytes) => units(
            &bytes
                .iter()
                .map(u8::to_string)
                .collect::<Vec<_>>()
                .join(","),
        ),
        JsValue::Buffer(bytes) => units(&String::from_utf8_lossy(bytes)),
        JsValue::Date(text) => units(&crate::date_text::date_text(text)),
        JsValue::Array(items) => {
            let mut out = Vec::new();
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push(u16::from(b','));
                }
                if !nullish(item) {
                    out.extend(to_js_string(item)?);
                }
            }
            out
        }
    })
}

/// `Number(value)` as arithmetic converts it: a bigint throws.
pub fn to_number(value: &JsValue) -> Result<f64, String> {
    Ok(match value {
        JsValue::Undefined | JsValue::Object(_) | JsValue::Map(_) | JsValue::Set(_) => f64::NAN,
        JsValue::Null => 0.0,
        JsValue::Bool(b) => f64::from(u8::from(*b)),
        JsValue::Number(n) => *n,
        JsValue::BigInt(_) => {
            return Err("TypeError: Cannot convert a BigInt value to a number".into());
        }
        JsValue::String(s) => string_to_number(s),
        JsValue::Date(text) => date_time(text),
        JsValue::Array(_) | JsValue::Bytes(_) | JsValue::Buffer(_) => {
            string_to_number(&to_js_string(value)?)
        }
    })
}

/// The time value of a `Date` marker: milliseconds since 1970 for the `toISOString()` forms
/// (`2024-01-02T03:04:05.006Z`, `+275760-09-13T00:00:00.000Z`), NaN for `Invalid`.
pub(crate) fn date_time(text: &str) -> f64 {
    let (sign, rest, year_len) = match text.as_bytes().first() {
        Some(b'+') => (1, &text[1..], 6),
        Some(b'-') => (-1, &text[1..], 6),
        _ => (1, text, 4),
    };
    let num = |s: Option<&str>| s.and_then(|s| s.parse::<i64>().ok());
    let field = |from: usize, len: usize| num(rest.get(from..from + len));
    let shape = rest.len() == year_len + 20
        && rest.as_bytes().get(year_len) == Some(&b'-')
        && rest.ends_with('Z');
    let parts = (
        field(0, year_len),
        field(year_len + 1, 2),
        field(year_len + 4, 2),
        field(year_len + 7, 2),
        field(year_len + 10, 2),
        field(year_len + 13, 2),
        field(year_len + 16, 3),
    );
    let (Some(y), Some(m), Some(d), Some(h), Some(min), Some(s), Some(ms)) = parts else {
        return f64::NAN;
    };
    if !shape {
        return f64::NAN;
    }
    // Days from 1970-01-01 to the civil date (Howard Hinnant's algorithm).
    let y = sign * y - i64::from(m <= 2);
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    (((days * 24 + h) * 60 + min) * 60 + s) as f64 * 1000.0 + ms as f64
}

/// The characters `String.prototype.trim` and `Number(string)` skip.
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

const RADIX_PREFIXES: [(&str, u32); 6] = [
    ("0x", 16),
    ("0X", 16),
    ("0o", 8),
    ("0O", 8),
    ("0b", 2),
    ("0B", 2),
];

fn radix_number(digits: &str, radix: u32) -> f64 {
    if digits.is_empty() || !digits.chars().all(|c| c.is_digit(radix)) {
        return f64::NAN;
    }
    if let Ok(n) = u64::from_str_radix(digits, radix)
        && n < 1 << 53
    {
        return n as f64;
    }
    // Exact digits, then one rounding: the binary radixes are exact in a decimal bigint.
    decimal_digits(digits, radix).map_or(f64::NAN, |d| d.parse().unwrap_or(f64::NAN))
}

/// `Number(string)`.
pub fn string_to_number(s: &[u16]) -> f64 {
    let text = String::from_utf16_lossy(s);
    let s = text.trim_matches(is_js_space);
    if s.is_empty() {
        return 0.0;
    }
    for (prefix, radix) in RADIX_PREFIXES {
        if let Some(rest) = s.strip_prefix(prefix) {
            return radix_number(rest, radix);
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

/// JavaScript's `StrWhiteSpaceChar`, which `parseInt` and `Number` trim.
pub fn is_js_space_unit(u: u16) -> bool {
    matches!(
        u,
        0x09 | 0x0A | 0x0B | 0x0C | 0x0D | 0x20 | 0xA0 | 0x1680 | 0x2000
            ..=0x200A | 0x2028 | 0x2029 | 0x202F | 0x205F | 0x3000 | 0xFEFF
    )
}

/// `Number.parseInt(s, radix)` for radix 10 or 16 over UTF-16 code units: leading white space,
/// an optional sign, `0x` for 16, then digits up to the first character that is not one.
pub fn parse_int(s: &[u16], radix: u32) -> f64 {
    let mut i = s.iter().take_while(|&&u| is_js_space_unit(u)).count();
    let mut sign = 1.0;
    if let Some(&u) = s.get(i)
        && (u == u16::from(b'+') || u == u16::from(b'-'))
    {
        if u == u16::from(b'-') {
            sign = -1.0;
        }
        i += 1;
    }
    if radix == 16
        && s.get(i) == Some(&u16::from(b'0'))
        && matches!(s.get(i + 1), Some(&u) if u == u16::from(b'x') || u == u16::from(b'X'))
    {
        i += 2;
    }
    let digits: String = s[i.min(s.len())..]
        .iter()
        .map_while(|&u| char::from_u32(u32::from(u)).filter(|c| c.is_digit(radix)))
        .collect();
    if digits.is_empty() {
        return f64::NAN;
    }
    let n = if radix == 10 {
        digits.parse::<f64>().unwrap_or(f64::NAN)
    } else {
        digits.chars().fold(0.0, |acc, c| {
            acc * f64::from(radix) + f64::from(c.to_digit(radix).unwrap_or(0))
        })
    };
    sign * n
}

/// The canonical decimal of `digits` in `radix` (no sign, no leading zeros), any length.
fn decimal_digits(digits: &str, radix: u32) -> Option<String> {
    if digits.is_empty() {
        return None;
    }
    // Little-endian limbs of nine decimal digits.
    let mut limbs: Vec<u64> = vec![0];
    for c in digits.chars() {
        let mut carry = u64::from(c.to_digit(radix)?);
        for limb in &mut limbs {
            let v = *limb * u64::from(radix) + carry;
            *limb = v % 1_000_000_000;
            carry = v / 1_000_000_000;
        }
        if carry > 0 {
            limbs.push(carry);
        }
    }
    let mut out = String::new();
    for (i, limb) in limbs.iter().rev().enumerate() {
        if i == 0 {
            out.push_str(&limb.to_string());
        } else {
            out.push_str(&format!("{limb:09}"));
        }
    }
    Some(out)
}

/// `BigInt(string)` as canonical decimal, or its `SyntaxError` for text that is no integer.
pub fn string_to_bigint(s: &[u16]) -> Result<String, String> {
    let text = String::from_utf16_lossy(s);
    let trimmed = text.trim_matches(is_js_space);
    let fail = || format!("SyntaxError: Cannot convert {text} to a BigInt");
    if trimmed.is_empty() {
        return Ok("0".into());
    }
    for (prefix, radix) in RADIX_PREFIXES {
        if let Some(rest) = trimmed.strip_prefix(prefix) {
            return decimal_digits(rest, radix).ok_or_else(fail);
        }
    }
    let (negative, body) = match trimmed.as_bytes()[0] {
        b'-' => (true, &trimmed[1..]),
        b'+' => (false, &trimmed[1..]),
        _ => (false, trimmed),
    };
    let digits = decimal_digits(body, 10).ok_or_else(fail)?;
    Ok(if negative && digits != "0" {
        format!("-{digits}")
    } else {
        digits
    })
}

/// `ToUint32(n)`.
pub fn to_uint32(n: f64) -> u32 {
    if !n.is_finite() {
        return 0;
    }
    n.trunc().rem_euclid(f64::from(u32::MAX) + 1.0) as u32
}

/// `ToInt32(n)`.
pub fn to_int32(n: f64) -> i32 {
    to_uint32(n).cast_signed()
}

/// `ToUint8(n)`, as a `Uint8Array` store converts a number.
pub fn to_uint8(n: f64) -> u8 {
    if n.is_finite() {
        n.trunc().rem_euclid(256.0) as u8
    } else {
        0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_read_as_time_values() {
        assert_eq!(date_time("1970-01-01T00:00:00.000Z"), 0.0);
        assert_eq!(date_time("2024-03-01T00:00:00.001Z"), 1_709_251_200_001.0);
        assert_eq!(
            date_time("-000001-01-01T00:00:00.000Z"),
            -62_198_755_200_000.0
        );
        assert!(date_time("Invalid").is_nan());
    }

    #[test]
    fn bigints_of_any_size() {
        assert_eq!(
            string_to_bigint(&units("0xffffffffffffffffffffffffffffffffff")),
            Ok("87112285931760246646623899502532662132735".into())
        );
        assert_eq!(string_to_bigint(&units(" -0 ")), Ok("0".into()));
        assert!(string_to_bigint(&units("1.5")).is_err());
    }
}
