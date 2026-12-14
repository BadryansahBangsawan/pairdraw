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
pub fn measure_label_text(font: &Font, text: &[u16]) -> f64 {
    let glyphs = font.text_to_glyphs_vec(text);
    let mut widths = vec![0.0f32; glyphs.len()];
    font.get_widths(&glyphs, &mut widths);
    widths.iter().map(|width| f64::from(*width)).sum()
}

/// `canvas.drawText(text, x, y, paint, font)`.
pub fn draw_text(
    canvas: &Canvas,
    text: &[u16],
    x: f64,
    y: f64,
    paint: &skia_safe::Paint,
    font: &Font,
) {
    let text = String::from_utf16_lossy(text);
    canvas.draw_str(&text, (x as f32, y as f32), font, paint);
}

/// `r.sizeFont`, made once.
pub fn size_font(state: &SkiaState) -> Option<Font> {
    chrome_font(state, SIZE_FONT_SIZE)
}

/// A white text paint, as the size pills draw with.
pub fn white_text_paint() -> skia_safe::Paint {
    let mut paint = skia_safe::Paint::default();
    paint.set_anti_alias(true);
    paint.set_color4f(Color4f::new(1.0, 1.0, 1.0, 1.0), None);
    paint
}
