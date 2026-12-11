//! The Rust port of the plain-value helpers of `packages/core/src/io/formats/design-tokens/css/`.
//!
//! `namesFont` and `formatCSSColor` moved to `shared/core-design-tokens-css`, which the CSS
//! design-token reader uses too; this crate keeps the bridged signatures.

#![forbid(unsafe_code)]

use serde_json::Value;

/// Port of `namesFont` (`packages/core/src/io/formats/design-tokens/css/values.ts:173`).
pub fn names_font(name: String) -> Result<bool, String> {
    Ok(core_design_tokens_css::names_font(&name))
}

/// Port of `formatCSSColor` (`packages/core/src/io/formats/design-tokens/css/values.ts:233`).
pub fn format_css_color(
    color: Value,
    notation: Value,
    profile: Option<String>,
) -> Result<String, String> {
    core_design_tokens_css::format_css_color(
        color,
        notation.as_str().unwrap_or_default(),
        profile.as_deref(),
    )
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
