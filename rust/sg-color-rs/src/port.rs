//! The Rust port of `packages/scene-graph/src/color/`: a thin layer over `rust/shared/sg-color`,
//! which holds the port itself.

#![forbid(unsafe_code)]

use serde_json::Value;

/// Port of `compositeOver` (`packages/scene-graph/src/color/contrast.ts:7`).
pub fn composite_over(foreground: Value, background: Value, alpha: Value) -> Result<Value, String> {
    sg_color::composite_over(foreground, background, alpha)
}

/// Port of `contrastRatio` (`packages/scene-graph/src/color/contrast.ts:18`).
pub fn contrast_ratio(a: Value, b: Value) -> Result<f64, String> {
    sg_color::contrast_ratio(a, b)
}

/// Port of `darkenForContrast` (`packages/scene-graph/src/color/contrast.ts:36`).
pub fn darken_for_contrast(
    background: Value,
    text: Value,
    ratio: Option<f64>,
) -> Result<Value, String> {
    sg_color::darken_for_contrast(background, text, ratio)
}

/// Port of `readableForeground` (`packages/scene-graph/src/color/contrast.ts:69`).
pub fn readable_foreground(background: Value) -> Result<Value, String> {
    sg_color::readable_foreground(background)
}

/// Port of `tryParseColor` (`packages/scene-graph/src/color/index.ts:26`).
pub fn try_parse_color(input: String, profile: Option<String>) -> Result<Option<Value>, String> {
    sg_color::try_parse_color(input, profile)
}

/// Port of `parseColor` (`packages/scene-graph/src/color/index.ts:39`).
pub fn parse_color(input: String, profile: Option<String>) -> Result<Value, String> {
    sg_color::parse_color(input, profile)
}

/// Port of `colorToHex` (`packages/scene-graph/src/color/index.ts:43`).
pub fn color_to_hex(color: Value) -> Result<String, String> {
    sg_color::color_to_hex(color)
}

/// Port of `colorToHex8` (`packages/scene-graph/src/color/index.ts:47`).
pub fn color_to_hex8(color: Value, alpha: Option<f64>) -> Result<String, String> {
    sg_color::color_to_hex8(color, alpha)
}

/// Port of `colorToHexRaw` (`packages/scene-graph/src/color/index.ts:53`).
pub fn color_to_hex_raw(color: Value) -> Result<String, String> {
    sg_color::color_to_hex_raw(color)
}

/// Port of `colorToRgba255` (`packages/scene-graph/src/color/index.ts:57`).
pub fn color_to_rgba255(color: Value) -> Result<Value, String> {
    sg_color::color_to_rgba255(color)
}

/// Port of `colorToCSS` (`packages/scene-graph/src/color/index.ts:66`).
pub fn color_to_css(color: Value) -> Result<String, String> {
    sg_color::color_to_css(color)
}

/// Port of `colorToCSSCompact` (`packages/scene-graph/src/color/index.ts:70`).
pub fn color_to_css_compact(color: Value) -> Result<String, String> {
    sg_color::color_to_css_compact(color)
}

/// Port of `colorToDocumentCSS` (`packages/scene-graph/src/color/index.ts:83`).
pub fn color_to_document_css(color: Value, profile: Option<String>) -> Result<String, String> {
    sg_color::color_to_document_css(color, profile)
}

/// Port of `colorToPreviewCSS` (`packages/scene-graph/src/color/index.ts:92`).
pub fn color_to_preview_css(color: Value, profile: Option<String>) -> Result<String, String> {
    sg_color::color_to_preview_css(color, profile)
}

/// Port of `rgba255ToColor` (`packages/scene-graph/src/color/index.ts:96`).
pub fn rgba255_to_color(r: f64, g: f64, b: f64, a: Option<f64>) -> Result<Value, String> {
    sg_color::rgba255_to_color(r, g, b, a)
}

/// Port of `colorToFill` (`packages/scene-graph/src/color/index.ts:101`).
pub fn color_to_fill(color: Value, profile: Option<String>) -> Result<Value, String> {
    sg_color::color_to_fill(color, profile)
}

/// Port of `colorDistance` (`packages/scene-graph/src/color/index.ts:113`).
pub fn color_distance(c1: Value, c2: Value) -> Result<f64, String> {
    sg_color::color_distance(c1, c2)
}

/// Port of `resolveOkHCLForPreview` (`packages/scene-graph/src/color/management.ts:107`).
pub fn resolve_ok_hcl_for_preview(color: Value, options: Option<Value>) -> Result<Value, String> {
    sg_color::resolve_ok_hcl_for_preview(color, options)
}

/// Port of `parseDisplayableColor` (`packages/scene-graph/src/color/management.ts:211`).
pub fn parse_displayable_color(input: String) -> Result<Option<Value>, String> {
    sg_color::parse_displayable_color(input)
}

/// Port of `resolveRGBAForPreview` (`packages/scene-graph/src/color/management.ts:225`).
pub fn resolve_rgba_for_preview(color: Value, options: Option<Value>) -> Result<Value, String> {
    sg_color::resolve_rgba_for_preview(color, options)
}

/// Port of `colorToDisplayCSS` (`packages/scene-graph/src/color/management.ts:263`).
pub fn color_to_display_css(color: Value, options: Option<Value>) -> Result<String, String> {
    sg_color::color_to_display_css(color, options)
}

/// Port of `getDefaultRenderColorSpace` (`packages/scene-graph/src/color/management.ts:267`).
pub fn get_default_render_color_space() -> Result<String, String> {
    sg_color::get_default_render_color_space()
}

/// Port of `normalizeColor` (`packages/scene-graph/src/color/normalize.ts:4`).
pub fn normalize_color(color: Option<Value>) -> Result<Value, String> {
    sg_color::normalize_color(color)
}

/// Port of `okhclToRGBA` (`packages/scene-graph/src/color/okhcl.ts:54`).
pub fn okhcl_to_rgba(color: Value, color_space: Option<String>) -> Result<Value, String> {
    sg_color::okhcl_to_rgba(color, color_space)
}

/// Port of `rgbaToOkHCL` (`packages/scene-graph/src/color/okhcl.ts:82`).
pub fn rgba_to_ok_hcl(color: Value, color_space: Option<String>) -> Result<Value, String> {
    sg_color::rgba_to_ok_hcl(color, color_space)
}

/// Port of `serializeOkHCLPayload` (`packages/scene-graph/src/color/okhcl.ts:96`).
pub fn serialize_ok_hcl_payload(payload: Value) -> Result<String, String> {
    sg_color::serialize_ok_hcl_payload(payload)
}

/// Port of `parseOkHCLPayload` (`packages/scene-graph/src/color/okhcl.ts:100`).
pub fn parse_ok_hcl_payload(value: String) -> Result<Option<Value>, String> {
    sg_color::parse_ok_hcl_payload(value)
}

/// Port of `fitsGamut` (`packages/scene-graph/src/color/profile.ts:34`).
pub fn fits_gamut(color: Value) -> Result<bool, String> {
    sg_color::fits_gamut(color)
}

/// Port of `convertColor` (`packages/scene-graph/src/color/profile.ts:53`).
pub fn convert_color(
    color: Value,
    from: String,
    to: String,
    gamut: Option<String>,
) -> Result<Value, String> {
    sg_color::convert_color(color, from, to, gamut)
}

/// Port of `colorToProfileCSS` (`packages/scene-graph/src/color/profile.ts:73`).
pub fn color_to_profile_css(color: Value, from: String, to: String) -> Result<String, String> {
    sg_color::color_to_profile_css(color, from, to)
}

/// Port of `linearSRGBMatrix` (`packages/scene-graph/src/color/profile.ts:85`).
pub fn linear_srgb_matrix(profile: String) -> Result<Vec<f64>, String> {
    sg_color::linear_srgb_matrix(profile)
}

/// Port of `toExtendedSRGB` (`packages/scene-graph/src/color/profile.ts:103`).
pub fn to_extended_srgb(color: Value, profile: String) -> Result<Value, String> {
    sg_color::to_extended_srgb(color, profile)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use sg_color::to_fixed3;

    #[test]
    fn to_fixed_rounds_halves_up() {
        assert_eq!(to_fixed3(0.0625), "0.063");
        assert_eq!(to_fixed3(-0.0005), "-0.001");
        assert_eq!(to_fixed3(0.9996), "1.000");
        assert_eq!(to_fixed3(-0.0), "0.000");
    }

    #[test]
    fn hex_and_css() {
        let red = json!({ "r": 1, "g": 0, "b": 0, "a": 0.5 });
        assert_eq!(color_to_hex(red.clone()), Ok("#FF0000".into()));
        assert_eq!(color_to_hex8(red.clone(), None), Ok("#FF000080".into()));
        assert_eq!(color_to_css(red.clone()), Ok("rgba(255, 0, 0, 0.5)".into()));
        assert_eq!(color_to_css_compact(red), Ok("rgba(255,0,0,0.5)".into()));
    }

    #[test]
    fn payload_round_trip() {
        let text = r#"{"version":1,"kind":"fill","index":0,"color":{"h":1,"c":2,"l":0.5}}"#;
        let parsed = parse_ok_hcl_payload(text.into());
        assert!(parsed.as_ref().is_ok_and(Option::is_some));
        let back = parsed.ok().flatten().map(serialize_ok_hcl_payload);
        assert_eq!(back, Some(Ok(text.into())));
        assert_eq!(parse_ok_hcl_payload("[]".into()), Ok(None));
    }

    #[test]
    fn null_reads_throw() {
        assert!(contrast_ratio(Value::Null, json!({})).is_err_and(|e| e.starts_with("TypeError")));
    }
}
