//! The chrome's text: the size and value type at a fixed size, measured and drawn the way
//! CanvasKit's `Font` does (`getGlyphIDs`/`getGlyphWidths`/`drawText`).

use skia_safe::{Canvas, Color4f, Font, Typeface};

use crate::SkiaState;

/// `SIZE_FONT_SIZE` (`core/src/constants.ts:66`).
pub const SIZE_FONT_SIZE: f64 = 10.0;
/// `VALUE_FONT_SIZE` (:68).
pub const VALUE_FONT_SIZE: f64 = 11.0;

/// `new ck.Font(typeface, size)` for the bundled Inter face.
pub fn chrome_font(state: &SkiaState, size: f64) -> Option<Font> {
    let host = state.font_host.as_ref()?;
    let typeface: Typeface = host.faces().typeface("Inter", "Regular")?;
    Some(Font::from_typeface(typeface, size as f32))
}

/// `measureLabelText(font, text)` (`labels/text.ts:5`): the sum of the glyph advances.
///
/// `text` is UTF-8. A `&[u16]` reaching `Font::text_to_glyphs_vec` would be read as glyph ids, not
/// as text (skia-safe's `EncodedText`), so measured widths would not match the drawn ones.
/// CanvasKit's `Font` keeps linear metrics off, so each glyph's advance is a whole pixel, as here.
pub fn measure_label_text(font: &Font, text: &str) -> f64 {
    let glyphs = font.text_to_glyphs_vec(text);
    let mut widths = vec![0.0f32; glyphs.len()];
    font.get_widths(&glyphs, &mut widths);
    widths.iter().map(|width| f64::from(*width)).sum()
}

/// `canvas.drawText(text, x, y, paint, font)`.
pub fn draw_text(
    canvas: &Canvas,
    text: &str,
    x: f64,
    y: f64,
    paint: &skia_safe::Paint,
    font: &Font,
) {
    canvas.draw_str(text, (x as f32, y as f32), font, paint);
}

/// `r.sizeFont`, made once.
pub fn size_font(state: &SkiaState) -> Option<Font> {
    chrome_font(state, SIZE_FONT_SIZE)
}

/// `r.valueFont` (`fonts.ts:124`): the section-title SemiBold face at `VALUE_FONT_SIZE`, falling
/// back to Inter Regular (`labelFont`) as `auto-layout-hover.ts:121` does.
pub fn value_font(state: &SkiaState) -> Option<Font> {
    let host = state.font_host.as_ref()?;
    if let Some(typeface) = host
        .faces()
        .typeface(core_font_host::SECTION_TITLE_FONT_FAMILY, "SemiBold")
    {
        return Some(Font::from_typeface(typeface, VALUE_FONT_SIZE as f32));
    }
    chrome_font(state, VALUE_FONT_SIZE)
}

/// A white text paint, as the size pills draw with.
pub fn white_text_paint() -> skia_safe::Paint {
    let mut paint = skia_safe::Paint::default();
    paint.set_anti_alias(true);
    paint.set_color4f(Color4f::new(1.0, 1.0, 1.0, 1.0), None);
    paint
}

#[cfg(test)]
mod tests {
    use super::*;

    /// CanvasKit's `Font.getGlyphWidths(font.getGlyphIDs('140'))` for the bundled Inter at
    /// `SIZE_FONT_SIZE`: `[4, 7, 7]`, the measured widths the spacing pill subtracts from 32.
    #[test]
    fn size_font_measuring_matches_canvaskit() {
        let state = SkiaState::new();
        let font = size_font(&state).expect("the bundled Inter face");
        assert_eq!(font.text_to_glyphs_vec("140"), vec![1342, 1346, 1341]);
        assert!(!font.is_linear_metrics());
        assert_eq!(measure_label_text(&font, "140"), 18.0);
        assert_eq!(measure_label_text(&font, ""), 0.0);
    }
}
