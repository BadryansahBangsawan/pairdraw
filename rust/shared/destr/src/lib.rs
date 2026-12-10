// destr 2.0.5 (https://github.com/unjs/destr, `src/index.ts`, published as `dist/index.mjs`),
// mirrored in Rust. Its license:
//
// MIT License
//
// Copyright (c) Pooya Parsa <pooya@pi0.io>
//
// Permission is hereby granted, free of charge, to any person obtaining a copy
// of this software and associated documentation files (the "Software"), to deal
// in the Software without restriction, including without limitation the rights
// to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
// copies of the Software, and to permit persons to whom the Software is
// furnished to do so, subject to the following conditions:
//
// The above copyright notice and this permission notice shall be included in all
// copies or substantial portions of the Software.
//
// THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
// IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
// FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
// AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
// LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
// OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
// SOFTWARE.

//! destr 2.0.5: `destr(value, { strict })` and `safeDestr(value)` for string input, over UTF-16
//! code units as JavaScript holds them. The three regular expressions are hand-written matchers
//! of the upstream patterns; `JSON.parse` is `js-json`'s V8 mirror. A non-string input is returned
//! as is by destr, so callers handle it before calling in.

use js_value::{JsValue, ops};

/// What strict mode throws.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DestrError {
    /// `SyntaxError("[destr] Invalid JSON")`.
    InvalidJson,
    /// `Error("[destr] Possible prototype pollution")`.
    PrototypePollution,
    /// The `SyntaxError` `JSON.parse` throws.
    JsonParse,
}

fn is_space(u: u16) -> bool {
    char::from_u32(u32::from(u)).is_some_and(ops::is_js_space)
}

fn is_digit(u: u16) -> bool {
    (0x30..=0x39).contains(&u)
}

fn digits(text: &[u16]) -> usize {
    text.iter().take_while(|&&u| is_digit(u)).count()
}

fn unit(c: u8) -> u16 {
    u16::from(c)
}

/// `JsonSigRx = /^\s*["[{]|^\s*-?\d{1,16}(\.\d{1,17})?([Ee][+-]?\d+)?\s*$/`.
fn json_sig_rx_test(value: &[u16]) -> bool {
    let start = value.iter().take_while(|&&u| is_space(u)).count();
    let rest = &value[start..];
    if rest
        .first()
        .is_some_and(|&u| u == unit(b'"') || u == unit(b'[') || u == unit(b'{'))
    {
        return true;
    }
    let mut at = usize::from(rest.first() == Some(&unit(b'-')));
    let whole = digits(&rest[at..]);
    if whole == 0 || whole > 16 {
        return false;
    }
    at += whole;
    if rest.get(at) == Some(&unit(b'.')) {
        let fraction = digits(&rest[at + 1..]);
        if (1..=17).contains(&fraction) {
            at += 1 + fraction;
        }
    }
    if rest
        .get(at)
        .is_some_and(|&u| u == unit(b'E') || u == unit(b'e'))
    {
        let mut exp = at + 1;
        if rest
            .get(exp)
            .is_some_and(|&u| u == unit(b'+') || u == unit(b'-'))
        {
            exp += 1;
        }
        let power = digits(&rest[exp..]);
        if power > 0 {
            at = exp + power;
        }
    }
    rest[at..].iter().all(|&u| is_space(u))
}

/// One alternative of the suspect patterns: `(?:c|\\u00XX)`, where the escape's hex digits are
/// lowercase as written and a final hex letter is matched in either case (`\\u006[Ff]`).
fn letter_at(value: &[u16], at: usize, c: u8) -> Option<usize> {
    if value.get(at) == Some(&unit(c)) {
        return Some(at + 1);
    }
    let hex = format!("{c:04x}");
    let escape = value.get(at..at + 6)?;
    let same = escape[0] == unit(b'\\')
        && escape[1] == unit(b'u')
        && escape[2..]
            .iter()
            .zip(hex.bytes())
            .all(|(&u, h)| u8::try_from(u).is_ok_and(|u| u.eq_ignore_ascii_case(&h)));
    same.then_some(at + 6)
}

/// `"<name>"\s*:` at `at`, each letter of `name` as itself or as its escape.
fn suspect_key_at(value: &[u16], at: usize, name: &str) -> bool {
    if value.get(at) != Some(&unit(b'"')) {
        return false;
    }
    let mut at = at + 1;
    for c in name.bytes() {
        match letter_at(value, at, c) {
            Some(next) => at = next,
            None => return false,
        }
    }
    if value.get(at) != Some(&unit(b'"')) {
        return false;
    }
    at += 1;
    while value.get(at).is_some_and(|&u| is_space(u)) {
        at += 1;
    }
    value.get(at) == Some(&unit(b':'))
}

/// `suspectProtoRx`.
fn suspect_proto_rx_test(value: &[u16]) -> bool {
    (0..value.len()).any(|at| suspect_key_at(value, at, "__proto__"))
}

/// `suspectConstructorRx`.
fn suspect_constructor_rx_test(value: &[u16]) -> bool {
    (0..value.len()).any(|at| suspect_key_at(value, at, "constructor"))
}

/// `"prototype" in value` for a parsed JSON object (own keys only: JSON objects inherit
/// `Object.prototype`, which has no `prototype` member).
fn has_prototype(value: &JsValue) -> bool {
    match value {
        JsValue::Object(object) => object.contains_key("prototype"),
        _ => false,
    }
}

/// `JSON.parse(value, jsonParseTransform)`: the reviver runs bottom-up and a key it returns
/// `undefined` for is deleted.
fn json_parse_transform(value: &mut JsValue) {
    match value {
        JsValue::Array(items) => items.iter_mut().for_each(json_parse_transform),
        JsValue::Object(object) => {
            object.values_mut().for_each(json_parse_transform);
            if object.remove("__proto__").is_some() {
                warn_key_dropped("__proto__");
            }
            if object.get("constructor").is_some_and(has_prototype) {
                object.remove("constructor");
                warn_key_dropped("constructor");
            }
        }
        _ => {}
    }
}

/// `console.warn`, which writes to standard error.
fn warn_key_dropped(key: &str) {
    eprintln!("[destr] Dropping \"{key}\" key to prevent prototype pollution.");
}

fn json_parse(value: &[u16]) -> Option<JsValue> {
    js_json::parse(value).and_then(|json| js_value::from_json(&json).ok())
}

/// `destr(value, { strict })` for a string `value`.
pub fn destr(value: &[u16], strict: bool) -> Result<JsValue, DestrError> {
    let quote = unit(b'"');
    if value.first() == Some(&quote)
        && value.last() == Some(&quote)
        && !value.contains(&unit(b'\\'))
    {
        let inner = value.get(1..value.len().saturating_sub(1)).unwrap_or(&[]);
        return Ok(JsValue::String(inner.to_vec()));
    }
    let start = value
        .iter()
        .position(|&u| !is_space(u))
        .unwrap_or(value.len());
    let end = value
        .iter()
        .rposition(|&u| !is_space(u))
        .map_or(start, |i| i + 1);
    let trimmed = &value[start..end];
    if trimmed.len() <= 9 {
        match String::from_utf16_lossy(trimmed).to_lowercase().as_str() {
            "true" => return Ok(JsValue::Bool(true)),
            "false" => return Ok(JsValue::Bool(false)),
            "undefined" => return Ok(JsValue::Undefined),
            "null" => return Ok(JsValue::Null),
            "nan" => return Ok(JsValue::Number(f64::NAN)),
            "infinity" => return Ok(JsValue::Number(f64::INFINITY)),
            "-infinity" => return Ok(JsValue::Number(f64::NEG_INFINITY)),
            _ => {}
        }
    }
    if !json_sig_rx_test(value) {
        if strict {
            return Err(DestrError::InvalidJson);
        }
        return Ok(JsValue::String(value.to_vec()));
    }
    let parsed = if suspect_proto_rx_test(value) || suspect_constructor_rx_test(value) {
        if strict {
            return Err(DestrError::PrototypePollution);
        }
        json_parse(value).map(|mut parsed| {
            json_parse_transform(&mut parsed);
            parsed
        })
    } else {
        json_parse(value)
    };
    match parsed {
        Some(parsed) => Ok(parsed),
        None if strict => Err(DestrError::JsonParse),
        None => Ok(JsValue::String(value.to_vec())),
    }
}

/// `safeDestr(value)`: `destr` in strict mode.
pub fn safe_destr(value: &[u16]) -> Result<JsValue, DestrError> {
    destr(value, true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use js_value::units;

    #[test]
    fn keywords_and_strings() {
        assert_eq!(safe_destr(&units(" TRUE ")), Ok(JsValue::Bool(true)));
        assert_eq!(
            safe_destr(&units("-Infinity")),
            Ok(JsValue::Number(f64::NEG_INFINITY))
        );
        assert_eq!(safe_destr(&units("\"a\"")), Ok(JsValue::string("a")));
        assert_eq!(safe_destr(&units("abc")), Err(DestrError::InvalidJson));
        assert_eq!(destr(&units("abc"), false), Ok(JsValue::string("abc")));
    }

    #[test]
    fn prototype_pollution() {
        let text = units("{\"\\u005f_proto__\" : 1}");
        assert_eq!(safe_destr(&text), Err(DestrError::PrototypePollution));
        let JsValue::Object(object) =
            destr(&units("{\"__proto__\":1,\"a\":2}"), false).unwrap_or(JsValue::Null)
        else {
            unreachable!("an object");
        };
        assert_eq!(object.len(), 1);
        assert_eq!(safe_destr(&units("{bad}")), Err(DestrError::JsonParse));
        assert_eq!(destr(&units("{bad}"), false), Ok(JsValue::string("{bad}")));
    }

    #[test]
    fn numbers() {
        assert_eq!(safe_destr(&units(" -1.5e3 ")), Ok(JsValue::Number(-1500.0)));
        assert_eq!(
            safe_destr(&units("12345678901234567")),
            Err(DestrError::InvalidJson)
        );
    }
}
