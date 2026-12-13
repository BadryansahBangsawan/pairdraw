//! The Rust port of `packages/scene-graph/src/css/`: a thin layer over `rust/shared/sg-css`,
//! where postcss-value-parser 4.2.0 and the CSS helpers live (culori 4.0.2 from
//! `rust/shared/culori`).

#![forbid(unsafe_code)]

use serde_json::Value;

/// Port of `parseCSSNumber` (`packages/scene-graph/src/css/values.ts`).
pub fn parse_css_number(value: Option<String>) -> Result<Option<f64>, String> {
    sg_css::parse_css_number(value)
}

/// Port of `parseCSSColor` (`packages/scene-graph/src/css/values.ts:36`).
pub fn parse_css_color(
    value: Option<String>,
    profile: Option<String>,
) -> Result<Option<Value>, String> {
    sg_css::parse_css_color(value, profile)
}

/// Port of `splitCSSValue`.
pub fn split_css_value(value: String) -> Result<Vec<String>, String> {
    sg_css::split_css_value(value)
}

/// Port of `parseCSSFlexDirection`.
pub fn parse_css_flex_direction(value: Option<String>) -> Result<Option<String>, String> {
    sg_css::parse_css_flex_direction(value)
}

/// Port of `parseCSSJustifyContent`.
pub fn parse_css_justify_content(value: Option<String>) -> Result<Option<String>, String> {
    sg_css::parse_css_justify_content(value)
}

/// Port of `parseCSSAlignItems`.
pub fn parse_css_align_items(value: Option<String>) -> Result<Option<String>, String> {
    sg_css::parse_css_align_items(value)
}

/// Port of `parseCSSAlignSelf`.
pub fn parse_css_align_self(value: Option<String>) -> Result<Option<String>, String> {
    sg_css::parse_css_align_self(value)
}

/// Port of `parseCSSGridTracks`.
pub fn parse_css_grid_tracks(value: String) -> Result<Vec<Value>, String> {
    sg_css::parse_css_grid_tracks(value)
}

/// Port of `parseCSSFontFamily`.
pub fn parse_css_font_family(value: Option<String>) -> Result<Option<String>, String> {
    sg_css::parse_css_font_family(value)
}

/// Port of `formatCSSFontFamily`.
pub fn format_css_font_family(family: String) -> Result<String, String> {
    sg_css::format_css_font_family(family)
}

/// Port of `parseCSSFontFamilies`.
pub fn parse_css_font_families(value: Option<String>) -> Result<Vec<String>, String> {
    sg_css::parse_css_font_families(value)
}

/// Port of `isGenericFontFamily`.
pub fn is_generic_font_family(family: String) -> Result<bool, String> {
    sg_css::is_generic_font_family(family)
}

/// Port of `genericFontFamilyClass`: the map is a plain object, so a lowercased name every object
/// inherits reads the inherited member: `constructor` is the `Object` function and `__proto__`
/// the prototype object (the driver encodes a function by name).
pub fn generic_font_family_class(family: String) -> Result<Value, String> {
    let key = sg_css::js_trim(&family).to_lowercase();
    Ok(match key.as_str() {
        "constructor" => serde_json::json!({ "$function": "Object" }),
        "__proto__" => serde_json::json!({}),
        _ => match sg_css::generic_font_family_class(family)? {
            Some(class) => Value::String(class),
            None => Value::Null,
        },
    })
}

/// Port of `parseCSSLineHeight`.
pub fn parse_css_line_height(value: Option<String>) -> Result<Option<Value>, String> {
    sg_css::parse_css_line_height(value)
}

/// Port of `parseCSSLetterSpacing`.
pub fn parse_css_letter_spacing(value: Option<String>) -> Result<Option<Value>, String> {
    sg_css::parse_css_letter_spacing(value)
}

/// Port of `parseCSSBackgroundImages`.
pub fn parse_css_background_images(
    value: Option<String>,
    width: f64,
    height: f64,
) -> Result<Vec<Value>, String> {
    sg_css::parse_css_background_images(value, width, height)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn some(text: &str) -> Option<String> {
        Some(text.into())
    }

    // Expected values below are recorded results of the TS original under Node (`cases.jsonl`).

    #[test]
    fn numbers_read_as_css_does() {
        assert_eq!(parse_css_number(some("1.5rem")), Ok(Some(24.0)));
        assert_eq!(parse_css_number(some(" -2PX ")), Ok(Some(-2.0)));
        assert_eq!(parse_css_number(some("24px")), Ok(Some(24.0)));
        assert_eq!(parse_css_number(some("HELLO")), Ok(None));
        assert_eq!(parse_css_number(some("tab\tseparated")), Ok(None));
    }

    #[test]
    fn escapes_decode() {
        assert_eq!(
            parse_css_font_family(some("\\31 23 Font, serif")),
            Ok(some("123 Font"))
        );
        assert_eq!(parse_css_font_family(some("\"A\\26 B\"")), Ok(some("A&B")));
        assert_eq!(parse_css_font_family(some("'a\\'b' , c")), Ok(some("a'b")));
    }

    #[test]
    fn hex_colors_parse() {
        assert_eq!(
            parse_css_color(some("abc"), some("srgb")),
            Ok(Some(
                json!({"r": 0.6666666666666666, "g": 0.7333333333333333, "b": 0.8, "a": 1})
            ))
        );
    }

    #[test]
    fn font_families_quote_and_split() {
        assert_eq!(
            format_css_font_family("trailing.".into()),
            Ok("'trailing.'".into())
        );
        assert_eq!(
            parse_css_font_families(some("line1\nline2")),
            Ok(vec!["line1 line2".to_string()])
        );
        assert_eq!(
            split_css_value("Hello World".into()),
            Ok(vec!["Hello".to_string(), "World".to_string()])
        );
    }

    #[test]
    fn line_heights_become_percents() {
        assert_eq!(
            parse_css_line_height(some("1.5")),
            Ok(Some(json!({"value": 150, "unit": "PERCENT"})))
        );
        assert_eq!(parse_css_line_height(some("")), Ok(None));
    }
}
