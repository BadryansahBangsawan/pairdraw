//! Text the two folders build for the user: UI strings from `ui-theme` ([`ui_message`],
//! [`ui_count`]), the app's `formatNumber` (`Intl.NumberFormat(locale, { maximumFractionDigits: 2 })`)
//! and JS's `trim`-free helpers.

use serde_json::Value;
use ui_theme::messages::{MessageValue, Translation, message, translation};

fn substitute(template: &str, params: &[(&str, String)]) -> String {
    let mut out = template.to_owned();
    for (name, value) in params {
        out = out.replace(&format!("{{{name}}}"), value);
    }
    out
}

/// A namespace message in `locale`, with `{param}` placeholders filled in.
pub fn ui_message(
    namespace: &str,
    key: &str,
    locale: &str,
    params: &[(&str, String)],
) -> Option<String> {
    let (template, is_count) = if locale == "en" {
        match message(namespace, key)? {
            MessageValue::Text(text) => (*text, false),
            MessageValue::Params(template) => (*template, false),
            MessageValue::Count(forms) => (
                forms
                    .iter()
                    .find(|(form, _)| *form == "many" || *form == "other")
                    .map_or("", |(_, text)| *text),
                true,
            ),
        }
    } else {
        match translation(locale, namespace, key) {
            Some(Translation::Text(text)) => (*text, false),
            Some(Translation::Plural(forms)) => (
                forms
                    .iter()
                    .find(|(form, _)| *form == "many" || *form == "other")
                    .map_or("", |(_, text)| *text),
                true,
            ),
            None => match message(namespace, key)? {
                MessageValue::Text(text) => (*text, false),
                MessageValue::Params(template) => (*template, false),
                MessageValue::Count(forms) => (
                    forms
                        .iter()
                        .find(|(form, _)| *form == "many" || *form == "other")
                        .map_or("", |(_, text)| *text),
                    true,
                ),
            },
        }
    };
    let _ = is_count;
    Some(substitute(template, params))
}

/// Whether a count picks the `one` plural form in `locale` (`Intl.PluralRules`).
fn plural_is_one(locale: &str, count: f64) -> bool {
    let n = count.abs();
    let is_one = |value: f64| value == 1.0;
    match locale {
        "fr" => n == 0.0 || n == 1.0,
        "ru" | "pl" => {
            let whole = n.trunc();
            if (n - whole).abs() > f64::EPSILON {
                return false;
            }
            let tens = whole % 100.0;
            let units = whole % 10.0;
            units == 1.0 && tens != 11.0
        }
        _ => is_one(n),
    }
}

/// A `count()` message (`notifications.designTokensImported`, ...) in `locale`.
pub fn ui_count(namespace: &str, key: &str, locale: &str, count: f64) -> Option<String> {
    let template = if locale == "en" {
        match message(namespace, key)? {
            MessageValue::Count(forms) => forms
                .iter()
                .find(|(form, _)| {
                    if plural_is_one(locale, count) {
                        *form == "one"
                    } else {
                        *form == "many" || *form == "other"
                    }
                })
                .map(|(_, text)| *text)
                .unwrap_or(""),
            MessageValue::Text(text) => *text,
            MessageValue::Params(template) => *template,
        }
    } else {
        match translation(locale, namespace, key) {
            Some(Translation::Plural(forms)) => forms
                .iter()
                .find(|(form, _)| {
                    if plural_is_one(locale, count) {
                        *form == "one"
                    } else {
                        *form == "many" || *form == "other"
                    }
                })
                .map(|(_, text)| *text)
                .unwrap_or(""),
            Some(Translation::Text(text)) => *text,
            None => match message(namespace, key)? {
                MessageValue::Count(forms) => forms
                    .iter()
                    .find(|(form, _)| {
                        if plural_is_one(locale, count) {
                            *form == "one"
                        } else {
                            *form == "many" || *form == "other"
                        }
                    })
                    .map(|(_, text)| *text)
                    .unwrap_or(""),
                MessageValue::Text(text) => *text,
                MessageValue::Params(template) => *template,
            },
        }
    };
    Some(substitute(
        template,
        &[("count", format_number(count, locale))],
    ))
}

/// The digits and separators `Intl.NumberFormat(locale, { maximumFractionDigits: 2 })` uses.
fn separators(locale: &str) -> (&'static str, &'static str, bool) {
    // (group, decimal, grouping applies from four digits)
    match locale {
        "de" | "id" => (".", ",", true),
        "es" | "it" => (".", ",", false),
        "fr" => ("\u{202f}", ",", true),
        "pl" => (".", ",", false),
        "ru" => ("\u{00a0}", ",", true),
        "ja" | "zh-CN" => (",", ".", true),
        _ => (",", ".", true),
    }
}

/// Expands a JS number string with an exponent (`1e+21`, `1.5e-7`) into plain digits.
fn expand_exponent(text: &str) -> Option<(bool, String, String)> {
    let (sign, rest) = match text.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, text),
    };
    let (mantissa, exponent) = match rest.split_once(['e', 'E']) {
        Some((mantissa, exponent)) => (mantissa, exponent.parse::<i32>().ok()?),
        None => (rest, 0),
    };
    let (int_part, frac_part) = match mantissa.split_once('.') {
        Some((int_part, frac_part)) => (int_part, frac_part),
        None => (mantissa, ""),
    };
    let digits: Vec<char> = format!("{int_part}{frac_part}").chars().collect();
    let point = int_part.len() as i32 + exponent;
    let (whole, fraction) = if point <= 0 {
        (
            "0".to_owned(),
            format!(
                "{}{}",
                "0".repeat((-point) as usize),
                digits.iter().collect::<String>()
            ),
        )
    } else if point as usize >= digits.len() {
        (
            format!(
                "{}{}",
                digits.iter().collect::<String>(),
                "0".repeat(point as usize - digits.len())
            ),
            String::new(),
        )
    } else {
        let at = point as usize;
        (digits[..at].iter().collect(), digits[at..].iter().collect())
    };
    Some((sign, whole, fraction))
}

/// Rounds a fractional digit string (no leading dot) half away from zero to `max` digits.
fn round_fraction(fraction: &str, max: usize) -> (String, bool) {
    let chars: Vec<char> = fraction.chars().collect();
    let mut kept: Vec<u32> = chars
        .iter()
        .take(max)
        .map(|c| c.to_digit(10).unwrap_or(0))
        .collect();
    let round_up = chars
        .get(max)
        .and_then(|c| c.to_digit(10))
        .is_some_and(|d| d >= 5);
    if round_up {
        let mut carry = 1;
        for digit in kept.iter_mut().rev() {
            let sum = *digit + carry;
            *digit = sum % 10;
            carry = sum / 10;
            if carry == 0 {
                break;
            }
        }
        if carry == 1 {
            return (
                kept.iter()
                    .map(|d| char::from_digit(*d, 10).unwrap_or('0'))
                    .collect(),
                true,
            );
        }
    }
    let text: String = kept
        .iter()
        .map(|d| char::from_digit(*d, 10).unwrap_or('0'))
        .collect();
    (text, false)
}

/// `Intl.NumberFormat(locale, { maximumFractionDigits: 2 }).format(value)`.
pub fn format_number(value: f64, locale: &str) -> String {
    if value.is_nan() {
        return "NaN".to_owned();
    }
    if value.is_infinite() {
        return if value < 0.0 { "-∞" } else { "∞" }.to_owned();
    }
    let negative = value.is_sign_negative();
    let shortest = js_json::number_to_string(value.abs());
    let (_, whole, fraction) =
        expand_exponent(&shortest).unwrap_or_else(|| (false, shortest.clone(), String::new()));
    let (mut rounded, carry) = round_fraction(&fraction, 2);
    let mut whole = whole;
    if carry {
        let mut chars: Vec<u32> = whole.chars().map(|c| c.to_digit(10).unwrap_or(0)).collect();
        let mut carry = 1;
        for digit in chars.iter_mut().rev() {
            let sum = *digit + carry;
            *digit = sum % 10;
            carry = sum / 10;
            if carry == 0 {
                break;
            }
        }
        if carry == 1 {
            chars.insert(0, 1);
        }
        whole = chars
            .iter()
            .map(|d| char::from_digit(*d, 10).unwrap_or('0'))
            .collect();
    }
    while rounded.ends_with('0') {
        rounded.pop();
    }
    let (group, decimal, group_from_four) = separators(locale);
    let grouped = if whole.len() >= if group_from_four { 4 } else { 5 } {
        let mut out = String::new();
        for (index, ch) in whole.chars().enumerate() {
            if index > 0 && (whole.len() - index) % 3 == 0 {
                out.push_str(group);
            }
            out.push(ch);
        }
        out
    } else {
        whole.clone()
    };
    let body = if rounded.is_empty() {
        grouped
    } else {
        format!("{grouped}{decimal}{rounded}")
    };
    if negative { format!("-{body}") } else { body }
}

/// JS `Number.parseFloat(text)`: leading whitespace skipped, longest numeric prefix parsed.
pub fn js_parse_float(text: &str) -> f64 {
    let trimmed = text.trim_start_matches(is_js_whitespace);
    if let Some(rest) = trimmed
        .strip_prefix("Infinity")
        .or_else(|| trimmed.strip_prefix("+Infinity"))
    {
        let _ = rest;
        return f64::INFINITY;
    }
    if trimmed.starts_with("-Infinity") {
        return f64::NEG_INFINITY;
    }
    let chars: Vec<char> = trimmed.chars().collect();
    let mut end = 0;
    if matches!(chars.first(), Some('+') | Some('-')) {
        end = 1;
    }
    let digits_start = end;
    while chars.get(end).is_some_and(|c| c.is_ascii_digit()) {
        end += 1;
    }
    let int_digits = end - digits_start;
    if chars.get(end) == Some(&'.') {
        let dot = end;
        end += 1;
        while chars.get(end).is_some_and(|c| c.is_ascii_digit()) {
            end += 1;
        }
        if int_digits == 0 && end == dot + 1 {
            return f64::NAN;
        }
    } else if int_digits == 0 {
        return f64::NAN;
    }
    if matches!(chars.get(end), Some('e') | Some('E')) {
        let save = end;
        end += 1;
        if matches!(chars.get(end), Some('+') | Some('-')) {
            end += 1;
        }
        let exp_start = end;
        while chars.get(end).is_some_and(|c| c.is_ascii_digit()) {
            end += 1;
        }
        if end == exp_start {
            end = save;
        }
    }
    chars[..end]
        .iter()
        .collect::<String>()
        .parse::<f64>()
        .unwrap_or(f64::NAN)
}

fn is_js_whitespace(c: char) -> bool {
    c.is_whitespace() || c == '\u{feff}'
}

/// JS `String(value)` for a member that may be missing (`undefined`).
pub fn js_string_of(value: Option<&Value>) -> String {
    match value {
        None => "undefined".to_owned(),
        Some(Value::Null) => "null".to_owned(),
        Some(Value::Bool(flag)) => flag.to_string(),
        Some(Value::Number(number)) => crate::number_to_string(number.as_f64().unwrap_or(f64::NAN)),
        Some(Value::String(text)) => text.clone(),
        Some(Value::Array(items)) => items
            .iter()
            .map(|item| match item {
                Value::Null => String::new(),
                other => js_string_of(Some(other)),
            })
            .collect::<Vec<_>>()
            .join(","),
        Some(Value::Object(_)) => "[object Object]".to_owned(),
    }
}

/// JS `Number(value)` for `Intl.NumberFormat.format(value)`.
pub fn js_number_of(value: Option<&Value>) -> f64 {
    match value {
        None => f64::NAN,
        Some(Value::Number(number)) => number.as_f64().unwrap_or(f64::NAN),
        Some(Value::String(text)) => {
            js_value::ops::string_to_number(&text.encode_utf16().collect::<Vec<u16>>())
        }
        Some(Value::Bool(flag)) => {
            if *flag {
                1.0
            } else {
                0.0
            }
        }
        Some(Value::Null) => 0.0,
        Some(Value::Array(items)) => {
            let text = js_string_of(Some(&Value::Array(items.clone())));
            js_value::ops::string_to_number(&text.encode_utf16().collect::<Vec<u16>>())
        }
        Some(Value::Object(_)) => f64::NAN,
    }
}

/// A string member of a JSON object (`issue.data[key]` when it is text).
pub fn string_at(issue: &Value, key: &str) -> Option<String> {
    issue.get("data")?.get(key)?.as_str().map(str::to_owned)
}

/// A number member of a JSON object (`issue.data[key]` when it is a number).
pub fn number_at(issue: &Value, key: &str) -> Option<f64> {
    issue.get("data")?.get(key)?.as_f64()
}
