//! `variables/text.ts`, the parts formulas use: how a value reads as text and as true or false.

use super::formula::tree::Literal;
use crate::types::JsString;

/// JavaScript's `\s` and `String.prototype.trim` set: WhiteSpace and LineTerminator.
pub fn js_space(unit: u16) -> bool {
    matches!(
        unit,
        0x09..=0x0d
            | 0x20
            | 0xa0
            | 0x1680
            | 0x2000..=0x200a
            | 0x2028
            | 0x2029
            | 0x202f
            | 0x205f
            | 0x3000
            | 0xfeff
    )
}

/// `variableText(value)`.
pub fn variable_text(value: &Literal) -> Option<JsString> {
    match value {
        Literal::Str(s) => Some(s.clone()),
        Literal::Bool(b) => Some(JsString::from(if *b { "true" } else { "false" })),
        Literal::Num(n) if n.is_finite() => Some(JsString::from(number_text(*n).as_str())),
        _ => None,
    }
}

const INT32_MIN: f64 = -2_147_483_648.0;
const INT32_MAX: f64 = 2_147_483_647.0;
const ZERO_TOLERANCE: f64 = 1e-6;

/// `Math.round` for the non-negative values `numberText` rounds.
fn js_round(x: f64) -> f64 {
    let floor = x.floor();
    if x - floor >= 0.5 { floor + 1.0 } else { floor }
}

/// `numberText(input)`: a finite number as Figma writes it as text.
fn number_text(input: f64) -> String {
    #[expect(
        clippy::cast_possible_truncation,
        reason = "Math.fround: rounding to the nearest f32 is the point"
    )]
    let value = f64::from(input as f32);
    if value.abs() < ZERO_TOLERANCE {
        return "0".to_owned();
    }
    if value.fract() == 0.0 {
        return js_json::number_to_string(value.clamp(INT32_MIN, INT32_MAX));
    }
    let scaled = value.abs() * 100.0;
    let floor = scaled.floor();
    let tie = scaled - floor == 0.5;
    let cents = if tie {
        floor + floor % 2.0
    } else {
        js_round(scaled)
    };
    let sign = if value < 0.0 { "-" } else { "" };
    let whole = (cents / 100.0).floor();
    let rest = cents % 100.0;
    format!(
        "{sign}{}.{:0>2}",
        js_json::number_to_string(whole),
        js_json::number_to_string(rest)
    )
}

/// The trimmed text, lowercased where it is ASCII; non-ASCII letters never spell a false word.
fn false_word(text: &JsString) -> bool {
    let units = &text.0;
    let start = units.iter().position(|u| !js_space(*u));
    let Some(start) = start else {
        return false;
    };
    let end = units
        .iter()
        .rposition(|u| !js_space(*u))
        .map_or(start, |e| e + 1);
    let word: Option<String> = units[start..end]
        .iter()
        .map(|u| {
            char::from_u32(u32::from(*u))
                .filter(char::is_ascii)
                .map(|c| c.to_ascii_lowercase())
        })
        .collect();
    matches!(word.as_deref(), Some("false" | "no" | "off"))
}

/// `variableTruthy(value)`.
pub fn variable_truthy(value: &Literal) -> Option<bool> {
    match value {
        Literal::Bool(b) => Some(*b),
        Literal::Num(n) => Some(*n != 0.0),
        Literal::Str(s) => Some(!s.0.is_empty() && !false_word(s)),
        Literal::Color(_) => None,
    }
}
