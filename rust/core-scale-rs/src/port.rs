//! The Rust port of `packages/core/src/editor/scale/`: the exports that take plain values.

#![forbid(unsafe_code)]

use js_value::{JsValue as V, ops};

/// Port of `scaleAroundPoint` (`packages/core/src/editor/scale/anchor.ts:51`).
pub fn scale_around_point(
    point: serde_json::Value,
    origin: serde_json::Value,
    factor: f64,
) -> Result<serde_json::Value, String> {
    let read = |v: &serde_json::Value| js_value::from_marker_json(&v.to_string());
    let (point, origin) = (read(&point)?, read(&origin)?);
    // `origin.x + (point.x - origin.x) * factor`: `+` concatenates when `origin.x` is a string.
    let axis = |key: &str| -> Result<V, String> {
        let base = ops::get(&origin, key)?;
        let moved = ops::to_number(&ops::get(&point, key)?)? - ops::to_number(&base)?;
        let offset = V::Number(moved * factor);
        Ok(match base {
            V::Undefined | V::Null | V::Bool(_) | V::Number(_) => {
                V::Number(ops::to_number(&base)? + moved * factor)
            }
            other => {
                let mut text = ops::to_js_string(&other)?;
                text.extend(ops::to_js_string(&offset)?);
                V::String(text)
            }
        })
    };
    let result: js_value::JsObject = [("x", axis("x")?), ("y", axis("y")?)].into_iter().collect();
    let text = js_value::to_marker_json(&V::Object(result));
    serde_json::from_str(&text).map_err(|e| e.to_string())
}

/// Port of `scaleFactorForSize` (`packages/core/src/editor/scale/anchor.ts:69`).
pub fn scale_factor_for_size(size: f64, target: f64) -> Result<Option<f64>, String> {
    // `!(size > 0)` is true for NaN as well.
    let positive = |n: f64| n > 0.0;
    if !positive(size) || !target.is_finite() || !positive(target) {
        return Ok(None);
    }
    Ok(Some(target / size))
}

/// `/^\s*([0-9]*[.,]?[0-9]+)\s*(%|x|×)?\s*$/i`: the number and the suffix, or `None`.
fn scale_match(text: &str) -> Option<(String, Option<char>)> {
    let rest = text.trim_start_matches(ops::is_js_space);
    let digits = |s: &str| s.len() - s.trim_start_matches(|c: char| c.is_ascii_digit()).len();
    let lead = digits(rest);
    let (number_len, after) = match rest[lead..].chars().next() {
        Some(sep @ ('.' | ',')) if digits(&rest[lead + 1..]) > 0 => {
            let tail = digits(&rest[lead + 1..]);
            (lead + sep.len_utf8() + tail, &rest[lead + 1 + tail..])
        }
        _ if lead > 0 => (lead, &rest[lead..]),
        _ => return None,
    };
    let after = after.trim_start_matches(ops::is_js_space);
    let mut chars = after.chars();
    let suffix = match chars.clone().next() {
        Some(c @ ('%' | 'x' | 'X' | '×')) => {
            chars.next();
            Some(c)
        }
        _ => None,
    };
    if !chars
        .as_str()
        .trim_start_matches(ops::is_js_space)
        .is_empty()
    {
        return None;
    }
    Some((rest[..number_len].to_owned(), suffix))
}

/// Port of `parseScaleFactor` (`packages/core/src/editor/scale/anchor.ts:79`).
pub fn parse_scale_factor(text: String) -> Result<Option<f64>, String> {
    let Some((number, suffix)) = scale_match(&text) else {
        return Ok(None);
    };
    let value: f64 = number.replacen(',', ".", 1).parse().unwrap_or(f64::NAN);
    let factor = if suffix == Some('%') {
        value / 100.0
    } else {
        value
    };
    Ok((factor.is_finite() && factor > 0.0).then_some(factor))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_typed_factors() {
        assert_eq!(parse_scale_factor("2".into()), Ok(Some(2.0)));
        assert_eq!(parse_scale_factor(" 0,5× ".into()), Ok(Some(0.5)));
        assert_eq!(parse_scale_factor("200%".into()), Ok(Some(2.0)));
        assert_eq!(parse_scale_factor(".5X".into()), Ok(Some(0.5)));
        assert_eq!(parse_scale_factor("2.".into()), Ok(None));
        assert_eq!(parse_scale_factor("0".into()), Ok(None));
        assert_eq!(parse_scale_factor("2 x x".into()), Ok(None));
    }

    #[test]
    fn factor_for_size() {
        assert_eq!(scale_factor_for_size(10.0, 20.0), Ok(Some(2.0)));
        assert_eq!(scale_factor_for_size(0.0, 20.0), Ok(None));
    }
}
