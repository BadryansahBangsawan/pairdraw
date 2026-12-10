//! The Rust port of the plain-value helpers of `packages/core/src/icons/svg/`.
//!
//! Everything that reads an xmldom `Element` or `Node` stays in TypeScript.

#![forbid(unsafe_code)]

use js_value::{JsValue as V, ops};

type R<T> = Result<T, String>;

const CURRENT_COLOR: &str = "currentColor";

fn arg(value: &serde_json::Value) -> R<V> {
    js_value::from_marker_json(&value.to_string())
}

/// `String.prototype.trim`.
fn trim(s: &str) -> &str {
    s.trim_matches(ops::is_js_space)
}

/// `Number.parseFloat(text)`: the longest decimal prefix after leading whitespace.
fn parse_float(text: &str) -> f64 {
    let s = text.trim_start_matches(ops::is_js_space);
    let bytes = s.as_bytes();
    let mut end = usize::from(matches!(bytes.first(), Some(b'+' | b'-')));
    if s[end..].starts_with("Infinity") {
        return if s.starts_with('-') {
            f64::NEG_INFINITY
        } else {
            f64::INFINITY
        };
    }
    let digits = |from: usize| {
        bytes[from..]
            .iter()
            .take_while(|b| b.is_ascii_digit())
            .count()
    };
    let whole = digits(end);
    end += whole;
    let mut fraction = 0;
    if bytes.get(end) == Some(&b'.') {
        fraction = digits(end + 1);
        if whole + fraction > 0 {
            end += 1 + fraction;
        }
    }
    if whole + fraction == 0 {
        return f64::NAN;
    }
    if matches!(bytes.get(end), Some(b'e' | b'E')) {
        let sign = usize::from(matches!(bytes.get(end + 1), Some(b'+' | b'-')));
        let exponent = digits(end + 1 + sign);
        if exponent > 0 {
            end += 1 + sign + exponent;
        }
    }
    s[..end].parse().unwrap_or(f64::NAN)
}

/// `Math.min(1, Math.max(0, x))`, with `Math.max(0, -0)` giving `0`.
fn unit_clamp(x: f64) -> f64 {
    if x.is_nan() {
        return f64::NAN;
    }
    if x > 1.0 {
        1.0
    } else if x > 0.0 {
        x
    } else {
        0.0
    }
}

/// Port of `presentationVisible` (`packages/core/src/icons/svg/presentation.ts:111`).
pub fn presentation_visible(presentation: serde_json::Value) -> Result<bool, String> {
    let presentation = arg(&presentation)?;
    let visibility = ops::get(&presentation, "visibility")?;
    Ok(ops::strict_equals(&visibility, &V::string("visible"))
        && !ops::strict_equals(&ops::get(&presentation, "display")?, &V::string("none")))
}

/// Port of `opacityValue` (`packages/core/src/icons/svg/presentation.ts:116`).
pub fn opacity_value(value: Option<String>) -> Result<f64, String> {
    let Some(value) = value.filter(|v| !v.is_empty()) else {
        return Ok(1.0);
    };
    let parsed = parse_float(&value);
    if !parsed.is_finite() {
        return Ok(1.0);
    }
    let opacity = if trim(&value).ends_with('%') {
        parsed / 100.0
    } else {
        parsed
    };
    Ok(unit_clamp(opacity))
}

/// Port of `normalizeSVGPaint` (`packages/core/src/icons/svg/presentation.ts:143`).
pub fn normalize_svg_paint(
    value: serde_json::Value,
    color: Option<String>,
) -> Result<Option<String>, String> {
    let value = match arg(&value)? {
        V::Null => return Ok(None),
        V::String(units) => String::from_utf16_lossy(&units),
        other => {
            ops::check_readable(&other, "trim")?;
            return Err("TypeError: value.trim is not a function".into());
        }
    };
    let paint = trim(&value);
    if paint.is_empty() {
        return Ok(Some(CURRENT_COLOR.into()));
    }
    if paint.to_lowercase() == "none" {
        return Ok(None);
    }
    // `isCurrentColor`: CSS keywords match in any case.
    if paint.to_lowercase() != CURRENT_COLOR.to_lowercase() {
        return Ok(Some(value));
    }
    Ok(Some(
        color
            .filter(|c| !c.is_empty())
            .unwrap_or_else(|| CURRENT_COLOR.into()),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_float_reads_the_longest_prefix() {
        // Node: parseFloat(" 12px") 12, parseFloat(".5e") 0.5, parseFloat("-Infinityx") -Infinity,
        // parseFloat("1e+3") 1000, parseFloat(".") NaN.
        assert_eq!(parse_float(" 12px"), 12.0);
        assert_eq!(parse_float(".5e"), 0.5);
        assert_eq!(parse_float("-Infinityx"), f64::NEG_INFINITY);
        assert_eq!(parse_float("1e+3"), 1000.0);
        assert!(parse_float(".").is_nan());
    }

    #[test]
    fn opacity_clamps_and_reads_percent() {
        assert_eq!(opacity_value(Some("50%".into())), Ok(0.5));
        assert_eq!(opacity_value(Some("2".into())), Ok(1.0));
        assert_eq!(opacity_value(None), Ok(1.0));
    }
}
