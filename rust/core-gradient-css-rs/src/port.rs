//! The Rust port of `gradient.ts` (`gradientFillFromCSS` in `packages/core/src/tools/css/gradient.ts:86`,
//! wired with `parseToolColor` from `packages/core/src/tools/schema.ts:331`).
//!
//! Uses `shared/core-tool-color` for stop color parsing and `shared/sg-gradient` for gradient
//! transforms, with `ferrigura_jsmath::node::{sin, cos}` for V8-exact trig.

#![forbid(unsafe_code)]

use std::f64::consts::PI;

use ferrigura_jsmath::node::{cos, sin};
use serde_json::{Value, json};
use sg_gradient::{GradientTransform, elliptical_gradient_transform, linear_gradient_transform};

fn is_js_space(c: char) -> bool {
    matches!(
        c,
        '\t' | '\n' | '\u{000B}' | '\u{000C}' | '\r' | ' ' | '\u{00A0}' | '\u{1680}' | '\u{2000}'
            ..='\u{200A}'
                | '\u{2028}'
                | '\u{2029}'
                | '\u{202F}'
                | '\u{205F}'
                | '\u{3000}'
                | '\u{FEFF}'
    )
}

fn trim_js(s: &str) -> &str {
    s.trim_matches(is_js_space)
}

/// Parses `-?\d+(?:\.\d+)?` without leading/trailing whitespace.
fn parse_css_number(s: &str) -> Option<f64> {
    let digits = s.strip_prefix('-').unwrap_or(s);
    let (whole, frac) = match digits.split_once('.') {
        Some((w, f)) => (w, Some(f)),
        None => (digits, None),
    };
    let all_digits = |t: &str| !t.is_empty() && t.bytes().all(|b| b.is_ascii_digit());
    if !all_digits(whole) || frac.is_some_and(|f| !all_digits(f)) {
        return None;
    }
    s.parse::<f64>().ok()
}

/// Splits top-level comma-separated stops outside parentheses and quotes.
fn split_stops(text: &str) -> Vec<String> {
    let mut parts = Vec::new();
    let mut current = String::new();
    let mut depth: usize = 0;
    let mut quote: Option<char> = None;

    for ch in text.chars() {
        if let Some(q) = quote {
            if ch == q {
                quote = None;
            }
        } else if ch == '"' || ch == '\'' {
            quote = Some(ch);
        } else if ch == '(' {
            depth += 1;
        } else if ch == ')' {
            depth = depth.saturating_sub(1);
        } else if ch == ',' && depth == 0 {
            parts.push(trim_js(&current).to_owned());
            current.clear();
            continue;
        }
        current.push(ch);
    }
    let tail = trim_js(&current);
    if !tail.is_empty() {
        parts.push(tail.to_owned());
    }
    parts
}

/// Matches `/^\s*(-?\d+(?:\.\d+)?)deg\s*$/i`.
fn parse_deg_angle(part: &str) -> Option<f64> {
    let trimmed = trim_js(part);
    let len = trimmed.len();
    if len < 3 || !trimmed.get(len - 3..)?.eq_ignore_ascii_case("deg") {
        return None;
    }
    parse_css_number(&trimmed[..len - 3])
}

/// Matches `/^(.*?)\s+(-?\d+(?:\.\d+)?)%$/`.
fn split_stop_position(text: &str) -> Option<(&str, f64)> {
    let without_pct = text.strip_suffix('%')?;
    let mut last_ws: Option<(usize, char)> = None;
    for (idx, ch) in without_pct.char_indices() {
        if is_js_space(ch) {
            last_ws = Some((idx, ch));
        }
    }
    let (ws_idx, ws_ch) = last_ws?;
    let num_str = &without_pct[ws_idx + ws_ch.len_utf8()..];
    let pct = parse_css_number(num_str)?;
    let color_part = trim_js(&without_pct[..ws_idx]);
    Some((color_part, pct / 100.0))
}

struct ParsedStop {
    color: Value,
    position: Option<f64>,
}

fn parse_stop(text: &str, profile: &str) -> Result<Result<ParsedStop, Value>, String> {
    let (colour_text, position) = match split_stop_position(text) {
        Some((c, pos)) => (c, Some(pos)),
        None => (trim_js(text), None),
    };
    if colour_text
        .as_bytes()
        .get(..4)
        .is_some_and(|b| b.eq_ignore_ascii_case(b"var("))
    {
        return Ok(Err(json!({
            "error": format!(
                "A gradient cannot take the token \"{colour_text}\": gradient stops have no variable binding. Pass colours for a gradient, or a token only for a solid fill."
            )
        })));
    }
    let parsed = core_tool_color::parse_tool_color(
        Value::String(colour_text.to_owned()),
        Some(profile.into()),
    )?;
    if parsed.get("error").is_some() {
        return Ok(Err(parsed));
    }
    Ok(Ok(ParsedStop {
        color: parsed,
        position,
    }))
}

fn stops_with_positions(stops: Vec<ParsedStop>) -> Vec<Value> {
    let mut known: Vec<Option<f64>> = stops.iter().map(|s| s.position).collect();
    if let Some(first) = known.first_mut()
        && first.is_none()
    {
        *first = Some(0.0);
    }
    if let Some(last) = known.last_mut()
        && last.is_none()
    {
        *last = Some(1.0);
    }
    for index in 0..known.len() {
        if known[index].is_some() {
            continue;
        }
        let mut after = index + 1;
        while after < known.len() && known[after].is_none() {
            after += 1;
        }
        let before = index - 1;
        let from = known[before].unwrap_or(0.0);
        let to = known.get(after).copied().flatten().unwrap_or(1.0);
        known[index] =
            Some(from + ((to - from) * (index - before) as f64) / (after - before) as f64);
    }
    stops
        .into_iter()
        .zip(known)
        .map(|(stop, pos)| {
            json!({
                "position": crate::js::number(pos.unwrap_or(0.0)),
                "color": stop.color,
            })
        })
        .collect()
}

fn transform_rows(t: GradientTransform) -> Value {
    let n = crate::js::number;
    json!([[n(t[0]), n(t[1]), n(t[2])], [n(t[3]), n(t[4]), n(t[5])]])
}

enum GradientKind {
    Linear,
    Diamond,
}

/// Matches `/^\s*(linear-gradient|diamond-gradient)\(([\s\S]*)\)\s*$/i`.
fn match_gradient(text: &str) -> Option<(GradientKind, &str)> {
    let trimmed = trim_js(text);
    let inner_end = trimmed.strip_suffix(')')?;
    if inner_end
        .as_bytes()
        .get(..16)
        .is_some_and(|b| b.eq_ignore_ascii_case(b"linear-gradient("))
    {
        return Some((GradientKind::Linear, &inner_end[16..]));
    }
    if inner_end
        .as_bytes()
        .get(..17)
        .is_some_and(|b| b.eq_ignore_ascii_case(b"diamond-gradient("))
    {
        return Some((GradientKind::Diamond, &inner_end[17..]));
    }
    None
}

/// Port of `parseCSSGradientFill` (`gradient.ts:29`).
pub fn parse_css_gradient_fill(
    text: String,
    width: f64,
    height: f64,
    profile: String,
) -> Result<serde_json::Value, String> {
    let Some((kind, body)) = match_gradient(&text) else {
        return Ok(json!({
            "error": "A gradient takes linear-gradient(<angle>deg, <stop>, …) or diamond-gradient(<stop>, …); radial-gradient and conic-gradient are read-only, written with the JSX helpers radialGradient/angularGradient."
        }));
    };

    let parts = split_stops(body);
    let (angle, stop_texts) = match kind {
        GradientKind::Linear => {
            let Some(angle) = parts.first().and_then(|p| parse_deg_angle(p)) else {
                return Ok(json!({
                    "error": "A linear-gradient starts with an angle in degrees, as get_css writes it."
                }));
            };
            (angle, &parts[1..])
        }
        GradientKind::Diamond => (180.0, parts.as_slice()),
    };

    if stop_texts.len() < 2 {
        return Ok(json!({ "error": "A gradient needs at least two stops." }));
    }

    let mut parsed = Vec::with_capacity(stop_texts.len());
    for stop_text in stop_texts {
        match parse_stop(stop_text, &profile)? {
            Ok(stop) => parsed.push(stop),
            Err(err_val) => return Ok(err_val),
        }
    }

    let gradient_stops = stops_with_positions(parsed);
    match kind {
        GradientKind::Diamond => {
            let transform = elliptical_gradient_transform((0.5, 0.5), (1.0, 0.5), (0.5, 1.0));
            Ok(json!({
                "fill": {
                    "type": "GRADIENT_DIAMOND",
                    "visible": true,
                    "gradientStops": gradient_stops,
                    "gradientTransform": transform_rows(transform),
                }
            }))
        }
        GradientKind::Linear => {
            let radians = (angle * PI) / 180.0;
            let s = sin(radians);
            let c = cos(radians);
            let length = (width * s).abs() + (height * c).abs();
            let u = (s / width, -c / height);
            let start = (0.5 - (u.0 * length) / 2.0, 0.5 - (u.1 * length) / 2.0);
            let end = (0.5 + (u.0 * length) / 2.0, 0.5 + (u.1 * length) / 2.0);
            let transform = linear_gradient_transform(start, end, width, height, None);
            Ok(json!({
                "fill": {
                    "type": "GRADIENT_LINEAR",
                    "visible": true,
                    "gradientStops": gradient_stops,
                    "gradientTransform": transform_rows(transform),
                }
            }))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_linear_and_diamond_gradients() {
        let linear = parse_css_gradient_fill(
            "linear-gradient(180deg, #FF0000 0%, #00FF00, #0000FF 100%)".into(),
            100.0,
            50.0,
            "srgb".into(),
        )
        .unwrap_or_default();
        assert_eq!(linear["fill"]["type"], json!("GRADIENT_LINEAR"));
        assert_eq!(linear["fill"]["gradientStops"][1]["position"], json!(0.5));

        let diamond = parse_css_gradient_fill(
            "diamond-gradient(rgba(255, 0, 0, 0.5), color(display-p3 0 1 0))".into(),
            100.0,
            100.0,
            "display-p3".into(),
        )
        .unwrap_or_default();
        assert_eq!(diamond["fill"]["type"], json!("GRADIENT_DIAMOND"));
        assert_eq!(diamond["fill"]["gradientStops"][1]["color"]["g"], json!(1));
    }

    #[test]
    fn refuses_tokens_radial_and_invalid_stops() {
        let radial = parse_css_gradient_fill(
            "radial-gradient(#f00, #00f)".into(),
            100.0,
            100.0,
            "srgb".into(),
        )
        .unwrap_or_default();
        assert!(
            radial["error"]
                .as_str()
                .is_some_and(|s| s.contains("angularGradient"))
        );

        let token = parse_css_gradient_fill(
            "linear-gradient(90deg, var(--color/brand), #00f)".into(),
            100.0,
            100.0,
            "srgb".into(),
        )
        .unwrap_or_default();
        assert!(token["error"].as_str().is_some_and(|s| s.contains("token")));

        let bad_color = parse_css_gradient_fill(
            "linear-gradient(90deg, #GGG, #00f)".into(),
            100.0,
            100.0,
            "srgb".into(),
        )
        .unwrap_or_default();
        assert!(
            bad_color["error"]
                .as_str()
                .is_some_and(|s| s.contains("#GGG"))
        );
    }
}
