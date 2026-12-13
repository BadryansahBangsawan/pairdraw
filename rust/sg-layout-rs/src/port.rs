//! The Rust port of `packages/scene-graph/src/layout/`: the pure helpers of `aspect-ratio.ts`,
//! `guides.ts`, `keywords.ts` and `sizing.ts`.

#![forbid(unsafe_code)]

use crate::js;
use serde_json::{Value, json};

/// Figma's Auto count, as its archive stores it: as many sections as fit.
const AUTO_LAYOUT_GRID_COUNT: f64 = 2_147_483_647.0;

/// JavaScript's `String.prototype.trim` whitespace and line terminators.
fn js_ws(c: char) -> bool {
    matches!(
        c,
        '\t' | '\n' | '\u{0B}' | '\u{0C}' | '\r' | ' ' | '\u{A0}' | '\u{1680}' | '\u{2000}'
            ..='\u{200A}'
                | '\u{2028}'
                | '\u{2029}'
                | '\u{202F}'
                | '\u{205F}'
                | '\u{3000}'
                | '\u{FEFF}'
    )
}

/// `value?.trim().toLowerCase()`.
fn keyword(value: Option<&str>) -> Option<String> {
    value.map(|v| v.trim_matches(js_ws).to_lowercase())
}

fn position(name: &str) -> Option<String> {
    match name {
        "start" | "flex-start" => Some("MIN".into()),
        "center" => Some("CENTER".into()),
        "end" | "flex-end" => Some("MAX".into()),
        _ => None,
    }
}

/// Port of `lockedAspectRatioTarget` (`packages/scene-graph/src/layout/aspect-ratio.ts:8`).
pub fn locked_aspect_ratio_target(width: f64, height: f64) -> Result<Value, String> {
    Ok(json!({ "x": js::number(width), "y": js::number(height) }))
}

/// Port of `sizeKeepingAspectRatio` (`packages/scene-graph/src/layout/aspect-ratio.ts:43`).
pub fn size_keeping_aspect_ratio(ratio: f64, axis: String, value: f64) -> Result<Value, String> {
    let (width, height) = if axis == "width" {
        (value, value / ratio)
    } else {
        (value * ratio, value)
    };
    Ok(json!({ "width": js::number(width), "height": js::number(height) }))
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

/// `Number(string)`: the conversion `>=`, `+` and arithmetic apply to a string.
fn string_to_number(s: &str) -> f64 {
    let s = s.trim_matches(js_ws);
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

/// `String(value)` for the primitive elements `Array.prototype.join` prints.
fn joined(items: &[Value]) -> String {
    let mut out = String::new();
    for (i, item) in items.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        match item {
            Value::Null => {}
            Value::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
            Value::Number(n) => out.push_str(&js::number_to_string(n.as_f64().unwrap_or(f64::NAN))),
            Value::String(s) => out.push_str(s),
            Value::Array(inner) => out.push_str(&joined(inner)),
            Value::Object(_) => {
                if !js::is_undefined(item) {
                    out.push_str("[object Object]");
                }
            }
        }
    }
    out
}

/// `Number(value)` for a structured value received from JS, plain or marked.
fn to_number(value: &Value) -> f64 {
    match value {
        Value::Null => 0.0,
        Value::Bool(b) => f64::from(u8::from(*b)),
        Value::Number(n) => n.as_f64().unwrap_or(f64::NAN),
        Value::String(s) => string_to_number(s),
        Value::Array(items) => string_to_number(&joined(items)),
        Value::Object(_) => {
            if js::is_undefined(value) {
                f64::NAN
            } else {
                js::as_number(value).unwrap_or(f64::NAN)
            }
        }
    }
}

/// `count === null || count === Infinity || (count ?? 0) >= AUTO_LAYOUT_GRID_COUNT`.
fn is_auto(count: &Value) -> bool {
    if count.is_null() {
        return true;
    }
    // `(count ?? 0) >= AUTO_LAYOUT_GRID_COUNT`: JS compares any value as a number.
    to_number(count) >= AUTO_LAYOUT_GRID_COUNT
}

/// Port of `isAutoGridCount` (`packages/scene-graph/src/layout/guides.ts:14`).
pub fn is_auto_grid_count(count: Value) -> Result<bool, String> {
    Ok(is_auto(&count))
}

/// Port of `layoutGridCount` (`packages/scene-graph/src/layout/guides.ts:22`).
pub fn layout_grid_count(grid: Value) -> Result<Value, String> {
    if grid.is_null() || js::is_undefined(&grid) {
        let what = if grid.is_null() { "null" } else { "undefined" };
        return Err(format!(
            "TypeError: Cannot read properties of {what} (reading 'count')"
        ));
    }
    let field = |name: &str| match &grid {
        Value::Object(o) => o.get(name).cloned().unwrap_or_else(js::undefined),
        _ => js::undefined(),
    };
    let count = field("count");
    let count = if js::is_undefined(&count) {
        field("numSections")
    } else {
        count
    };
    if is_auto(&count) {
        return Ok(js::number(AUTO_LAYOUT_GRID_COUNT));
    }
    Ok(if js::is_undefined(&count) {
        js::number(1.0)
    } else {
        count
    })
}

/// Port of `parseAutoLayoutDirection` (`packages/scene-graph/src/layout/keywords.ts:32`).
pub fn parse_auto_layout_direction(value: Option<String>) -> Result<Option<String>, String> {
    Ok(match keyword(value.as_deref()).as_deref() {
        Some("row" | "horizontal") => Some("HORIZONTAL".into()),
        Some("column" | "col" | "vertical") => Some("VERTICAL".into()),
        _ => None,
    })
}

/// Port of `parsePrimaryAxisAlign` (`packages/scene-graph/src/layout/keywords.ts:43`).
pub fn parse_primary_axis_align(value: Option<String>) -> Result<Option<String>, String> {
    Ok(match keyword(value.as_deref()).as_deref() {
        None => None,
        Some("space-between" | "between") => Some("SPACE_BETWEEN".into()),
        Some("space-around" | "around") => Some("SPACE_AROUND".into()),
        Some(name) => position(name),
    })
}

/// Port of `parseCounterAxisAlign` (`packages/scene-graph/src/layout/keywords.ts:52`).
pub fn parse_counter_axis_align(value: Option<String>) -> Result<Option<String>, String> {
    Ok(match keyword(value.as_deref()).as_deref() {
        None => None,
        Some("stretch") => Some("STRETCH".into()),
        Some("baseline") => Some("BASELINE".into()),
        Some(name) => position(name),
    })
}

/// Port of `parseLayoutAlignSelf` (`packages/scene-graph/src/layout/keywords.ts:61`).
pub fn parse_layout_align_self(value: Option<String>) -> Result<Option<String>, String> {
    if keyword(value.as_deref()).as_deref() == Some("auto") {
        return Ok(Some("AUTO".into()));
    }
    parse_counter_axis_align(value)
}

/// Port of `textAutoResizeFor` (`packages/scene-graph/src/layout/sizing.ts:114`).
pub fn text_auto_resize_for(hugs_width: bool, hugs_height: bool) -> Result<String, String> {
    Ok(if hugs_width && hugs_height {
        "WIDTH_AND_HEIGHT"
    } else if hugs_height {
        "HEIGHT"
    } else {
        "NONE"
    }
    .into())
}

/// Port of `autoLayoutSizingFields` (`packages/scene-graph/src/layout/sizing.ts:186`): the
/// primary axis is vertical only for `'VERTICAL'`, as in TS.
pub fn auto_layout_sizing_fields(
    direction: String,
    width: String,
    height: String,
) -> Result<Value, String> {
    if direction == "VERTICAL" {
        Ok(json!({ "primaryAxisSizing": height, "counterAxisSizing": width }))
    } else {
        Ok(json!({ "primaryAxisSizing": width, "counterAxisSizing": height }))
    }
}

/// Port of `paddingFromShorthand` (`layout/keywords.ts:71`): `[top = 0, right = top,
/// bottom = top, left = right]`.
pub fn padding_from_shorthand(values: Value) -> Result<Value, String> {
    let Value::Array(items) = values else {
        return Err("TypeError: values is not iterable".into());
    };
    let item = |index: usize| items.get(index).cloned();
    let pick = |index: usize, fallback: Option<Value>| -> Value {
        match item(index).filter(|value| !js::is_undefined(value)) {
            Some(value) => match js::as_number(&value) {
                Some(n) => js::number(n),
                None => value,
            },
            None => fallback.unwrap_or_else(js::undefined),
        }
    };
    let top = pick(0, Some(js::number(0.0)));
    let right = pick(1, Some(top.clone()));
    let bottom = pick(2, Some(top.clone()));
    let left = pick(3, Some(right.clone()));
    Ok(serde_json::json!({
        "paddingTop": top,
        "paddingRight": right,
        "paddingBottom": bottom,
        "paddingLeft": left,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn auto_counts() {
        assert!(is_auto(&Value::Null));
        assert!(!is_auto(&js::undefined()));
        assert!(is_auto(&json!(2_147_483_648.0)));
        assert_eq!(layout_grid_count(json!({})), Ok(json!(1)));
    }

    #[test]
    fn keywords_trim_and_lowercase() {
        assert_eq!(
            parse_primary_axis_align(Some(" Between ".into())),
            Ok(Some("SPACE_BETWEEN".into()))
        );
        assert_eq!(
            parse_layout_align_self(Some("AUTO".into())),
            Ok(Some("AUTO".into()))
        );
    }
}
