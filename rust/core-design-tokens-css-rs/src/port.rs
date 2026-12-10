//! The Rust port of the plain-value helpers of `packages/core/src/io/formats/design-tokens/css/`.
//!
//! Everything that takes a `SceneGraph` or a parsed token value stays in TypeScript.
//! `formatCSSColor` runs on the shared `culori`, `sg-color` and `svgpath` (`toFixed`) crates.

#![forbid(unsafe_code)]

use culori::{Color, Mode};
use js_value::{JsValue, ops};

/// Port of `namesFont` (`packages/core/src/io/formats/design-tokens/css/values.ts:173`).
pub fn names_font(name: String) -> Result<bool, String> {
    Ok(name == "font" || name.starts_with("font-") || name.ends_with("-font"))
}

/// `color.<key>` as a culori channel: a number, `None` for `undefined`, and other values as
/// arithmetic converts them.
fn channel(color: &JsValue, key: &str) -> Result<Option<f64>, String> {
    match ops::get(color, key)? {
        JsValue::Undefined => Ok(None),
        other => ops::to_number(&other).map(Some),
    }
}

/// `alpha < 1`, as JS compares any value with a number.
fn below_one(alpha: &JsValue) -> Result<bool, String> {
    Ok(match alpha {
        // A bigint compares with a number by value, where `Number()` would throw.
        JsValue::BigInt(digits) => digits == "0" || digits.starts_with('-'),
        other => ops::to_number(other)? < 1.0,
    })
}

/// `round(value, digits)`: `Number((value ?? 0).toFixed(digits))`, printed as `${}` prints it.
fn round(value: Option<f64>, digits: usize) -> String {
    let fixed = svgpath::to_fixed(value.unwrap_or(0.0), digits);
    let units: Vec<u16> = fixed.encode_utf16().collect();
    culori::number_to_string(ops::string_to_number(&units))
}

/// `alphaSuffix(alpha)`; `toFixed` exists only on numbers (and `null ?? 0`).
fn alpha_suffix(alpha: &JsValue) -> Result<String, String> {
    if !below_one(alpha)? {
        return Ok(String::new());
    }
    match alpha {
        JsValue::Number(n) => Ok(format!(" / {}", round(Some(*n), 3))),
        JsValue::Null => Ok(format!(" / {}", round(None, 3))),
        _ => Err("TypeError: (value ?? 0).toFixed is not a function".into()),
    }
}

/// Port of `formatCSSColor` (`packages/core/src/io/formats/design-tokens/css/values.ts:233`).
pub fn format_css_color(
    color: serde_json::Value,
    notation: serde_json::Value,
    profile: Option<String>,
) -> Result<String, String> {
    let value = js_value::from_marker_json(&color.to_string())?;
    let alpha = ops::get(&value, "a")?;
    let rgb = Color {
        mode: if profile.as_deref() == Some("display-p3") {
            Mode::P3
        } else {
            Mode::Rgb
        },
        c: [
            channel(&value, "r")?,
            channel(&value, "g")?,
            channel(&value, "b")?,
        ],
        // Only `formatHex8` reads it, and only for a number or `null` (as 0).
        alpha: match alpha {
            JsValue::Number(n) => Some(n),
            JsValue::Null => Some(0.0),
            _ => None,
        },
    };
    let a = alpha_suffix(&alpha)?;
    let notation = notation.as_str().unwrap_or_default();
    let r = |v: Option<f64>, digits: usize| round(v, digits);
    let pct = |v: Option<f64>| round(v.map(|v| v * 100.0), 1);
    Ok(match notation {
        "rgb" => sg_color::color_to_css(color)?,
        "hsl" | "hsl-channels" => {
            let [h, s, l] = culori::to_hsl(&rgb).c;
            let channels = format!("{} {}% {}%", r(h, 1), pct(s), pct(l));
            if notation == "hsl" {
                format!("hsl({channels}{a})")
            } else {
                format!("{channels}{a}")
            }
        }
        "hwb" => {
            let [h, w, b] = culori::to_hwb(&rgb).c;
            format!("hwb({} {}% {}%{a})", r(h, 1), pct(w), pct(b))
        }
        "lab" => {
            let [l, x, b] = culori::to_lab(&rgb).c;
            format!("lab({} {} {}{a})", r(l, 2), r(x, 2), r(b, 2))
        }
        "lch" => {
            let [l, c, h] = culori::to_lch(&rgb).c;
            format!("lch({} {} {}{a})", r(l, 2), r(c, 2), r(h, 2))
        }
        "oklab" => {
            let [l, x, b] = culori::to_oklab(&rgb).c;
            format!("oklab({} {} {}{a})", r(l, 4), r(x, 4), r(b, 4))
        }
        "oklch" => {
            let [l, c, h] = culori::to_oklch(&rgb).c;
            format!("oklch({} {} {}{a})", r(l, 4), r(c, 4), r(h, 2))
        }
        _ if below_one(&alpha)? => culori::format_hex8(&rgb),
        _ => culori::format_hex(&rgb),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_fonts() {
        assert_eq!(names_font("font-sans".into()), Ok(true));
        assert_eq!(names_font("heading-font".into()), Ok(true));
        assert_eq!(names_font("fonts".into()), Ok(false));
    }

    // Expected values are what the TypeScript original returns under Node 26.

    #[test]
    fn formats_colors_in_each_notation() {
        let c = serde_json::json!({"r": 1, "g": 0.36, "b": 0.18, "a": 0.5});
        let f = |n: &str| format_css_color(c.clone(), n.into(), None).unwrap_or_default();
        assert_eq!(f("hsl"), "hsl(13.2 100% 59% / 0.5)");
        assert_eq!(f("hsl-channels"), "13.2 100% 59% / 0.5");
        assert_eq!(f("hwb"), "hwb(13.2 18% 0% / 0.5)");
        assert_eq!(f("lab"), "lab(61.7 61.62 58.86 / 0.5)");
        assert_eq!(f("lch"), "lch(61.7 85.21 43.68 / 0.5)");
        assert_eq!(f("oklab"), "oklab(0.6853 0.1675 0.1214 / 0.5)");
        assert_eq!(f("oklch"), "oklch(0.6853 0.2069 35.92 / 0.5)");
        assert_eq!(f("hex"), "#ff5c2e80");
        assert_eq!(f("rgb"), "rgba(255, 92, 46, 0.5)");
    }

    #[test]
    fn formats_display_p3_and_odd_alphas() {
        let c = serde_json::json!({"r": 1, "g": 0.36, "b": 0.18, "a": 1});
        let p3 = |n: &str| {
            format_css_color(c.clone(), n.into(), Some("display-p3".into())).unwrap_or_default()
        };
        assert_eq!(p3("hsl"), "hsl(15.1 118.8% 55.4%)");
        assert_eq!(p3("lch"), "lch(63.07 104.75 45.09)");
        assert_eq!(p3("hex"), "#ff4a06");
        let gray = serde_json::json!({"r": 0.5, "g": 0.5, "b": 0.5, "a": null});
        assert_eq!(
            format_css_color(gray, "hsl".into(), None),
            Ok("hsl(0 0% 50% / 0)".into())
        );
        let text_alpha = serde_json::json!({"r": 0, "g": 0, "b": 0, "a": "0.5"});
        assert!(format_css_color(text_alpha, "hex".into(), None).is_err());
    }
}
