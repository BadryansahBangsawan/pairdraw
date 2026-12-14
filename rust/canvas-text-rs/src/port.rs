//! The Rust port of `packages/core/src/canvas/text/`.

#![forbid(unsafe_code)]

/// Port of `snapDerivedGlyphBaseline` (`packages/core/src/canvas/text/derived.ts:46`).
pub fn snap_derived_glyph_baseline(y: f64) -> Result<f64, String> {
    Ok(canvas_pure::text::snap_derived_glyph_baseline(y))
}

/// Port of `drawnFontVariations` (`packages/core/src/canvas/text/font-families.ts:34`).
pub fn drawn_font_variations(font: serde_json::Value) -> Result<Vec<serde_json::Value>, String> {
    canvas_pure::text::drawn_font_variations_value(&font)
}

/// Port of `paragraphSourceFamilies` (`packages/core/src/canvas/text/font-families.ts:110`).
pub fn paragraph_source_families(
    primary: String,
    letter_fallbacks: Option<Vec<String>>,
    cjk_fallbacks: Option<Vec<String>>,
) -> Result<Vec<String>, String> {
    Ok(canvas_pure::text::paragraph_source_families(
        &primary,
        letter_fallbacks.as_deref().unwrap_or(&[]),
        cjk_fallbacks.as_deref().unwrap_or(&[]),
    ))
}

/// Port of `resolveParagraphFontFamilies` (`packages/core/src/canvas/text/font-families.ts:136`).
pub fn resolve_paragraph_font_families(
    primary: String,
    face: serde_json::Value,
    letter_fallbacks: Option<Vec<String>>,
    cjk_fallbacks: Option<Vec<String>>,
) -> Result<Vec<String>, String> {
    canvas_pure::text::resolve_paragraph_font_families_value(
        &primary,
        &face,
        letter_fallbacks.as_deref(),
        cjk_fallbacks.as_deref(),
    )
}

/// Port of `savedGlyphInk` (`packages/core/src/canvas/text/ink.ts:116`).
pub fn saved_glyph_ink(
    blob: serde_json::Value,
    glyph: serde_json::Value,
    top: f64,
    bottom: f64,
) -> Result<Option<serde_json::Value>, String> {
    canvas_pure::text::saved_glyph_ink_value(&blob, &glyph, top, bottom)
}

/// Port of `laidOutText` (`packages/core/src/canvas/text/keycap.ts:19`).
pub fn laid_out_text(text: String) -> Result<String, String> {
    Ok(canvas_pure::text::laid_out_text(&text))
}

/// Port of `utf8Length` (`packages/core/src/canvas/text/utf8.ts:10`).
pub fn utf8_length(text: String) -> Result<f64, String> {
    Ok(canvas_pure::text::utf8_length(&text) as f64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn basic_text() {
        assert_eq!(snap_derived_glyph_baseline(12.5).ok(), Some(13.0));
        assert_eq!(
            laid_out_text("hello".to_owned()).ok(),
            Some("hello".to_owned())
        );
        assert_eq!(utf8_length("hello".to_owned()).ok(), Some(5.0));
    }
}
