//! The plain-value helpers of `packages/core/src/icons/svg/presentation.ts`, shared by
//! `core-icons-svg-rs` (their bindings) and the icon ports that normalize SVG paints. Everything
//! there that reads an xmldom `Element` stays in TypeScript.

use js_value::ops;

/// `CURRENT_COLOR`.
pub const CURRENT_COLOR: &str = "currentColor";

/// `String.prototype.trim`.
fn trim(s: &str) -> &str {
    s.trim_matches(ops::is_js_space)
}

/// `Number.parseFloat(text)`: the longest decimal prefix after leading whitespace.
pub fn parse_float(text: &str) -> f64 {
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

/// `opacityValue(value)` (`presentation.ts:116`): `None` is `undefined` or `null`.
pub fn opacity_value(value: Option<&str>) -> f64 {
    let Some(value) = value.filter(|v| !v.is_empty()) else {
        return 1.0;
    };
    let parsed = parse_float(value);
    if !parsed.is_finite() {
        return 1.0;
    }
    let opacity = if trim(value).ends_with('%') {
        parsed / 100.0
    } else {
        parsed
    };
    unit_clamp(opacity)
}

/// `normalizeSVGPaint(value, color)` (`presentation.ts:143`) for a string or null `value`
/// (`None`); `color` is `None` when absent.
pub fn normalize_svg_paint(value: Option<&str>, color: Option<&str>) -> Option<String> {
    let value = value?;
    let paint = trim(value);
    if paint.is_empty() {
        return Some(CURRENT_COLOR.into());
    }
    if paint.to_lowercase() == "none" {
        return None;
    }
    // `isCurrentColor`: CSS keywords match in any case.
    if paint.to_lowercase() != CURRENT_COLOR.to_lowercase() {
        return Some(value.into());
    }
    Some(
        color
            .filter(|c| !c.is_empty())
            .unwrap_or(CURRENT_COLOR)
            .into(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paints_normalize() {
        assert_eq!(normalize_svg_paint(None, None), None);
        assert_eq!(normalize_svg_paint(Some(" NONE "), None), None);
        assert_eq!(
            normalize_svg_paint(Some(""), None),
            Some(CURRENT_COLOR.into())
        );
        assert_eq!(
            normalize_svg_paint(Some("CurrentColor"), Some("#f00")),
            Some("#f00".into())
        );
        assert_eq!(
            normalize_svg_paint(Some(" red "), None),
            Some(" red ".into())
        );
    }

    #[test]
    fn opacity_reads_percent() {
        assert_eq!(opacity_value(Some("50%")), 0.5);
        assert_eq!(opacity_value(Some("-1")), 0.0);
        assert_eq!(opacity_value(Some("x")), 1.0);
    }
}
