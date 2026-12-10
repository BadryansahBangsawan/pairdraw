//! The Rust port of the plain-value helpers of `packages/core/src/icons/svg/`.
//!
//! `opacityValue` and `normalizeSVGPaint` live in `rust/shared/core-svg-paint`. Everything that
//! reads an xmldom `Element` or `Node` stays in TypeScript.

#![forbid(unsafe_code)]

use js_value::{JsValue as V, ops};

type R<T> = Result<T, String>;

fn arg(value: &serde_json::Value) -> R<V> {
    js_value::from_marker_json(&value.to_string())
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
    Ok(core_svg_paint::opacity_value(value.as_deref()))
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
    Ok(core_svg_paint::normalize_svg_paint(
        Some(&value),
        color.as_deref(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use core_svg_paint::parse_float;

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
