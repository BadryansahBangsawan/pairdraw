//! The Rust port of `packages/drawio/src/style.ts`.
//!
//! Arguments arrive as the JavaScript values the original sees, so property reads, `String()`,
//! spreading and `Object.entries` follow JavaScript for any shape.

#![forbid(unsafe_code)]

use std::sync::LazyLock;

use regex::Regex;
use serde_json::{Map, Value, json};

use crate::js;

/// The longest prefix `parseFloat` reads, after leading white space.
static FLOAT: LazyLock<Option<Regex>> = LazyLock::new(|| {
    Regex::new(r"^[+-]?(Infinity|([0-9]+\.?[0-9]*|\.[0-9]+)([eE][+-]?[0-9]+)?)").ok()
});

/// JavaScript's `WhiteSpace` and `LineTerminator`, what `trim` and `parseFloat` skip.
fn is_js_space(c: char) -> bool {
    matches!(c, '\t'..='\r' | '\u{2000}'..='\u{200a}')
        || " \u{a0}\u{1680}\u{2028}\u{2029}\u{202f}\u{205f}\u{3000}\u{feff}".contains(c)
}

/// The array index a key names, which V8 orders before the other keys.
fn index_key(key: &str) -> Option<u32> {
    let n = key.parse::<u32>().ok()?;
    (n != u32::MAX && n.to_string() == key).then_some(n)
}

/// Port of `parseStyle` (`packages/drawio/src/style.ts:4`).
pub fn parse_style(style: String) -> Result<Value, String> {
    let (mut names, mut values) = (Vec::new(), Vec::<(String, Value)>::new());
    for text in style.split(';').map(|p| p.trim_matches(is_js_space)) {
        match text.split_once('=') {
            // Assigning a string to `__proto__` changes nothing.
            _ if text.is_empty() || text.starts_with("__proto__=") => {}
            None => names.push(json!(text)),
            Some((key, value)) => match values.iter_mut().find(|(k, _)| k == key) {
                Some(slot) => slot.1 = json!(value),
                None => values.push((key.to_string(), json!(value))),
            },
        }
    }
    values.sort_by_key(|(k, _)| index_key(k).map_or(u64::MAX, u64::from));
    Ok(json!({ "names": names, "values": values.into_iter().collect::<Map<_, _>>() }))
}

fn marker(v: &Value) -> Option<(&str, &Value)> {
    let (k, inner) = v.as_object().filter(|o| o.len() == 1)?.iter().next()?;
    k.starts_with('$').then_some((k.as_str(), inner))
}

/// The array or object a value holds: byte arrays and escaped objects unwrapped, while the other
/// markers (numbers, `undefined`, ...) hold neither.
fn inner(v: &Value) -> &Value {
    match marker(v) {
        Some(("$bytes" | "$buffer" | "$object", inner)) => inner,
        Some(_) => &Value::Null,
        None => v,
    }
}

/// What indexing reads: a string's UTF-16 units, or an array's elements.
fn elements(v: &Value) -> Option<Vec<Value>> {
    match v {
        Value::String(s) => Some(s.encode_utf16().map(|u| js::utf16_string(&[u])).collect()),
        _ => inner(v).as_array().cloned(),
    }
}

fn nullish(v: &Value) -> bool {
    v.is_null() || js::is_undefined(v)
}

/// `String(v)`; inside an array, `null` and `undefined` print as nothing.
fn to_js_string(v: &Value, in_array: bool) -> String {
    if let Some(n) = js::as_number(v) {
        return js::number_to_string(n);
    }
    if let Some(items) = inner(v).as_array() {
        let parts: Vec<String> = items.iter().map(|i| to_js_string(i, true)).collect();
        return parts.join(",");
    }
    match (v, marker(v)) {
        _ if in_array && nullish(v) => String::new(),
        (Value::Null, _) => "null".into(),
        (_, Some(("$undefined", _))) => "undefined".into(),
        (Value::Bool(b), _) => b.to_string(),
        _ => js::string_units(v).map_or("[object Object]".into(), |u| String::from_utf16_lossy(&u)),
    }
}

/// `v[key]`, `undefined` when it has no such property.
fn get(v: &Value, key: &str) -> Result<Value, String> {
    if nullish(v) {
        let what = if v.is_null() { "null" } else { "undefined" };
        return Err(format!(
            "TypeError: Cannot read properties of {what} (reading '{key}')"
        ));
    }
    let found = match (elements(v), key) {
        (Some(list), "length") => Some(js::number(list.len() as f64)),
        // `Array.prototype.values`, a function; strings have none.
        (Some(_), "values") if !v.is_string() => Some(json!({ "length": 0, "name": "values" })),
        (Some(list), _) => index_key(key).and_then(|i| list.get(i as usize).cloned()),
        (None, _) => inner(v).as_object().and_then(|o| o.get(key)).cloned(),
    };
    Ok(found.unwrap_or_else(js::undefined))
}

/// Port of `formatStyle` (`packages/drawio/src/style.ts:17`).
pub fn format_style(arg0: Value) -> Result<String, String> {
    if nullish(&arg0) {
        let (shown, what) = if arg0.is_null() {
            ("object null", "null")
        } else {
            ("undefined", "undefined")
        };
        return Err(format!(
            "TypeError: Cannot destructure property 'names' of '{shown}' as it is {what}."
        ));
    }
    let (names, values) = (get(&arg0, "names")?, get(&arg0, "values")?);
    if nullish(&values) {
        return Err("TypeError: Cannot convert undefined or null to object".into());
    }
    let object = inner(&values).as_object().cloned().unwrap_or_default();
    let entries: Vec<(String, Value)> = match elements(&values) {
        Some(list) => (0..).map(|i: usize| i.to_string()).zip(list).collect(),
        None => object.into_iter().collect(),
    };
    let pairs = (entries.iter().filter(|(_, v)| !js::is_undefined(v)))
        .map(|(k, v)| format!("{k}={}", to_js_string(v, false)));
    let parts: Vec<String> = match (&names, inner(&names).as_array()) {
        (Value::String(s), _) => s.chars().map(String::from).collect(),
        (_, Some(items)) => items.iter().map(|v| to_js_string(v, false)).collect(),
        _ => return Err("TypeError: names is not iterable".into()),
    };
    Ok(parts.into_iter().chain(pairs).map(|p| p + ";").collect())
}

/// Port of `styleNumber` (`packages/drawio/src/style.ts:25`).
pub fn style_number(style: Value, key: String, fallback: f64) -> Result<f64, String> {
    // `?? ''`, then `String()`: an array element prints the same way.
    let text = to_js_string(&get(&get(&style, "values")?, &key)?, true);
    let trimmed = text.trim_start_matches(is_js_space);
    let found = FLOAT.as_ref().and_then(|re| re.find(trimmed));
    let value = found.map_or(f64::NAN, |m| m.as_str().parse().unwrap_or(f64::NAN));
    Ok(if value.is_finite() { value } else { fallback })
}

/// Port of `styleFlag` (`packages/drawio/src/style.ts:31`).
pub fn style_flag(style: Value, key: String) -> Result<bool, String> {
    Ok(get(&get(&style, "values")?, &key)? == json!("1"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn orders_index_keys_first_and_reads_number_prefixes() {
        let parsed = parse_style("b=1;2=x;__proto__=y;n;0=z;b=2".into()).unwrap();
        assert_eq!(
            parsed.to_string(),
            r#"{"names":["n"],"values":{"0":"z","2":"x","b":"2"}}"#
        );
        let style = json!({ "values": { "w": " .5e1px" } });
        assert_eq!(style_number(style, "w".into(), 1.0).unwrap(), 5.0);
    }
}
