//! The Rust port of `packages/dom-css/src/behaviours/states/`: the condition selectors and the
//! CSS names a generated component uses.
//!
//! `cssName` follows es-toolkit's `kebabCase`, whose word pattern
//! (`/\p{Lu}?\p{Ll}+|[0-9]+|\p{Lu}+(?!\p{Ll})|\p{Emoji_Presentation}|\p{Extended_Pictographic}|\p{L}+/gu`)
//! is matched by hand here, one code point at a time. Attribute values are quoted as `cssesc`
//! quotes them (`{ quotes: 'double', wrap: true }`), on UTF-16 code units so a lone surrogate is
//! escaped as the original escapes it.

#![forbid(unsafe_code)]

use std::sync::LazyLock;

use regex::Regex;
use serde_json::Value;

use crate::js;

static UPPER: LazyLock<Regex> = LazyLock::new(|| class(r"\p{Lu}"));
static LOWER: LazyLock<Regex> = LazyLock::new(|| class(r"\p{Ll}"));
static LETTER: LazyLock<Regex> = LazyLock::new(|| class(r"\p{L}"));
static EMOJI: LazyLock<Regex> =
    LazyLock::new(|| class(r"\p{Emoji_Presentation}|\p{Extended_Pictographic}"));

/// A single-character class, anchored on both ends.
fn class(pattern: &str) -> Regex {
    // The patterns are constants, so a typo fails every recorded case at once.
    Regex::new(&format!("^(?:{pattern})$")).unwrap_or_else(|e| panic!("bad class {pattern}: {e}"))
}

fn is(re: &Regex, c: char) -> bool {
    re.is_match(c.encode_utf8(&mut [0; 4]))
}

/// The code points of UTF-16 units; a lone surrogate stays as itself (it matches no class).
fn code_points(units: &[u16]) -> Vec<Option<char>> {
    char::decode_utf16(units.iter().copied())
        .map(Result::ok)
        .collect()
}

/// es-toolkit's `words`, lower-cased and joined with `-` as `kebabCase` does.
fn kebab_case(units: &[u16]) -> String {
    let cps = code_points(units);
    let at = |i: usize, re: &Regex| cps.get(i).copied().flatten().is_some_and(|c| is(re, c));
    let run = |mut i: usize, test: &dyn Fn(usize) -> bool| {
        while test(i) {
            i += 1;
        }
        i
    };
    let mut words: Vec<String> = Vec::new();
    let mut i = 0;
    while i < cps.len() {
        let end = if at(i, &UPPER) && at(i + 1, &LOWER) {
            Some(run(i + 1, &|j| at(j, &LOWER)))
        } else if at(i, &LOWER) {
            Some(run(i, &|j| at(j, &LOWER)))
        } else if cps[i].is_some_and(|c| c.is_ascii_digit()) {
            Some(run(i, &|j| {
                cps.get(j)
                    .copied()
                    .flatten()
                    .is_some_and(|c| c.is_ascii_digit())
            }))
        } else if at(i, &UPPER) {
            let end = run(i, &|j| at(j, &UPPER));
            // `\p{Lu}+(?!\p{Ll})` gives back its last letter when a lower-case letter follows.
            Some(if at(end, &LOWER) { end - 1 } else { end })
        } else if at(i, &EMOJI) {
            Some(i + 1)
        } else if at(i, &LETTER) {
            Some(run(i, &|j| at(j, &LETTER)))
        } else {
            None
        };
        match end {
            Some(end) => {
                let word: String = cps[i..end].iter().flatten().collect();
                words.push(word.to_lowercase());
                i = end;
            }
            None => i += 1,
        }
    }
    words.join("-")
}

fn css_name_units(text: &[u16], fallback: &str) -> String {
    let name: String = kebab_case(text)
        .chars()
        .filter(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == '-')
        .collect();
    if name.starts_with(|c: char| c.is_ascii_lowercase()) {
        name
    } else if name.is_empty() {
        fallback.to_owned()
    } else {
        format!("{fallback}-{name}")
    }
}

/// `cssesc(value, { quotes: 'double', wrap: true })`.
fn quoted(units: &[u16]) -> String {
    let mut out = String::new();
    let mut i = 0;
    while i < units.len() {
        let unit = units[i];
        i += 1;
        let mut code = u32::from(unit);
        if !(0x20..=0x7E).contains(&code) {
            if (0xD800..=0xDBFF).contains(&code)
                && let Some(&low) = units.get(i)
                && low & 0xFC00 == 0xDC00
            {
                code = ((code & 0x3FF) << 10) + (u32::from(low) & 0x3FF) + 0x10000;
                i += 1;
            }
            out.push_str(&format!("\\{code:X} "));
        } else {
            let c = char::from(unit as u8);
            if c == '\\' || c == '"' {
                out.push('\\');
            }
            out.push(c);
        }
    }
    format!("\"{}\"", strip_excessive_spaces(out.as_bytes()))
}

/// `output.replace(/(^|\\+)?(\\[A-F0-9]{1,6})\x20(?![a-fA-F0-9\x20])/g, …)`, which drops the
/// space after a hex escape unless an odd run of backslashes before it makes that unsafe. The
/// text is ASCII: `cssesc` escaped everything else.
fn strip_excessive_spaces(text: &[u8]) -> String {
    let is_hex = |b: u8| b.is_ascii_digit() || (b'A'..=b'F').contains(&b);
    // The escape `\HEX ` at `q`: where its hex digits end, when the space and lookahead hold.
    let escape_at = |q: usize| -> Option<usize> {
        if text.get(q) != Some(&b'\\') {
            return None;
        }
        let digits = text[q + 1..]
            .iter()
            .take(6)
            .take_while(|&&b| is_hex(b))
            .count();
        let end = q + 1 + digits;
        let after = text.get(end + 1).copied();
        (digits > 0
            && text.get(end) == Some(&b' ')
            && !after.is_some_and(|b| b.is_ascii_hexdigit() || b == b' '))
        .then_some(end)
    };
    let mut out = Vec::with_capacity(text.len());
    let mut p = 0;
    while p < text.len() {
        let slashes = text[p..].iter().take_while(|&&b| b == b'\\').count();
        // Group 1 tries `^`, then the backslash run longest first, then nothing.
        let found = (p == 0)
            .then(|| escape_at(p).map(|end| (0, end)))
            .flatten()
            .or_else(|| {
                (1..=slashes)
                    .rev()
                    .find_map(|n| escape_at(p + n).map(|end| (n, end)))
            })
            .or_else(|| escape_at(p).map(|end| (0, end)));
        match found {
            Some((n, end)) => {
                out.extend_from_slice(&text[p..end]);
                if n % 2 == 1 {
                    out.push(b' ');
                }
                p = end + 1;
            }
            None => {
                out.push(text[p]);
                p += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn is_marker(o: &serde_json::Map<String, Value>) -> bool {
    o.len() == 1
        && o.keys().next().is_some_and(|k| {
            matches!(
                k.as_str(),
                "$undefined"
                    | "$utf16"
                    | "$num"
                    | "$bigint"
                    | "$date"
                    | "$bytes"
                    | "$buffer"
                    | "$map"
                    | "$set"
            )
        })
}

/// `value[key]`, `None` for undefined; a TypeError for `undefined` and `null`.
fn property<'a>(value: &'a Value, key: &str) -> Result<Option<&'a Value>, String> {
    match value {
        Value::Null => Err(format!(
            "TypeError: Cannot read properties of null (reading '{key}')"
        )),
        _ if js::is_undefined(value) => Err(format!(
            "TypeError: Cannot read properties of undefined (reading '{key}')"
        )),
        Value::Object(o) if !is_marker(o) => Ok(o.get(key).filter(|v| !js::is_undefined(v))),
        _ => Ok(None),
    }
}

fn string_units(value: Option<&Value>) -> Option<Vec<u16>> {
    value.and_then(js::string_units)
}

fn is_str(value: Option<&Value>, text: &str) -> bool {
    string_units(value).is_some_and(|u| u == text.encode_utf16().collect::<Vec<_>>())
}

fn truthy(value: Option<&Value>) -> bool {
    match value {
        None | Some(Value::Null) | Some(Value::Bool(false)) => false,
        Some(Value::Number(n)) => n.as_f64() != Some(0.0),
        Some(Value::String(s)) => !s.is_empty(),
        Some(Value::Object(o)) if is_marker(o) => match o.iter().next() {
            Some((k, Value::String(s))) if k == "$num" => s != "NaN" && s != "-0",
            Some((k, Value::String(s))) if k == "$bigint" => s != "0",
            Some((k, Value::Array(a))) if k == "$utf16" => !a.is_empty(),
            Some((k, _)) => k != "$undefined",
            None => true,
        },
        Some(_) => true,
    }
}

/// The units of a string argument, or the TypeError the original's string methods throw.
fn require_string(value: Option<&Value>, method: &str, label: &str) -> Result<Vec<u16>, String> {
    match value {
        None => Err(format!(
            "TypeError: Cannot read properties of undefined (reading '{method}')"
        )),
        Some(value) => string_units(Some(value))
            .ok_or_else(|| format!("TypeError: {label}.{method} is not a function")),
    }
}

/// Port of `conditionSelector` (`packages/dom-css/src/behaviours/states/css.ts:26`).
pub fn condition_selector(condition: Value) -> Result<String, String> {
    let kind = property(&condition, "type")?;
    if is_str(kind, "state") {
        let value = require_string(property(&condition, "value")?, "charAt", "string")?;
        return Ok(format!("[data-state={}]", quoted(&value)));
    }
    if is_str(kind, "disabled") {
        return Ok("[data-disabled]".into());
    }
    if is_str(kind, "filled") {
        return Ok(":has(:is(input, textarea):not(:placeholder-shown))".into());
    }
    if is_str(kind, "prop") {
        let name = require_string(property(&condition, "name")?, "match", "str")?;
        let attribute = format!("data-{}", css_name_units(&name, "prop"));
        let value = require_string(property(&condition, "value")?, "charAt", "string")?;
        return Ok(format!("[{attribute}={}]", quoted(&value)));
    }
    let state = property(&condition, "state")?;
    if is_str(state, "focus") {
        let within = truthy(property(&condition, "within")?);
        return Ok(if within {
            ":focus-within"
        } else {
            ":focus-visible"
        }
        .into());
    }
    let pseudo = if is_str(state, "hover") {
        ":hover"
    } else {
        ":active"
    };
    Ok(format!("{pseudo}:not([data-disabled])"))
}

/// Port of `cssName` (`packages/dom-css/src/behaviours/states/names.ts:9`).
pub fn css_name(text: String, fallback: String) -> Result<String, String> {
    Ok(css_name_units(
        &text.encode_utf16().collect::<Vec<_>>(),
        &fallback,
    ))
}

/// Port of `propAttribute` (`packages/dom-css/src/behaviours/states/names.ts:37`).
pub fn prop_attribute(name: String) -> Result<String, String> {
    Ok(format!(
        "data-{}",
        css_name_units(&name.encode_utf16().collect::<Vec<_>>(), "prop")
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn names_follow_kebab_case() {
        assert_eq!(
            css_name("HTTPRequest".into(), "x".into()),
            Ok("http-request".into())
        );
        assert_eq!(
            css_name("2 Cols".into(), "layer".into()),
            Ok("layer-2-cols".into())
        );
        assert_eq!(css_name("".into(), "layer".into()), Ok("layer".into()));
        assert_eq!(prop_attribute("Is Open".into()), Ok("data-is-open".into()));
    }

    #[test]
    fn selectors_quote_as_cssesc() {
        let state = |value: &str| json!({ "type": "state", "value": value });
        assert_eq!(
            condition_selector(state("a\"b")),
            Ok(r#"[data-state="a\"b"]"#.into())
        );
        assert_eq!(
            condition_selector(state("\u{e9}x")),
            Ok(r#"[data-state="\E9x"]"#.into())
        );
        assert_eq!(
            condition_selector(state("\u{e9}g")),
            Ok(r#"[data-state="\E9g"]"#.into())
        );
        assert_eq!(
            condition_selector(state("\\\u{e9}g")),
            Ok(r#"[data-state="\\\E9g"]"#.into())
        );
        assert_eq!(
            condition_selector(json!({ "type": "interaction", "state": "focus", "within": 1 })),
            Ok(":focus-within".into())
        );
        assert!(condition_selector(Value::Null).is_err());
        assert!(condition_selector(json!({ "type": "state", "value": 1 })).is_err());
    }
}
