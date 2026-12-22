//! `canvas/text/emoji/raster.ts`: the square image a colour emoji is drawn from, rasterized with
//! Noto Color Emoji, or by the platform's own emoji font through the browser's 2D canvas.

use core_font_host::{Faces, NOTO_COLOR_EMOJI_FAMILY};
use skia_safe::font::Edging;
use skia_safe::textlayout::{FontCollection, ParagraphBuilder, ParagraphStyle, TextStyle};
use skia_safe::{
    AlphaType, Color, ColorSpace, ColorType, Data, Font, FontHinting, FontMgr, FontStyle, Image,
    ImageInfo, Paint, Point,
};

/// Emoji are drawn from square images this many pixels wide, as Figma draws its own.
pub const EMOJI_IMAGE_SIZE: i32 = 160;

/// Where the platform's emoji font puts its pen in an image `EMOJI_IMAGE_SIZE` wide at that font
/// size: the baseline this far down. Measured against Figma's Apple images, which Apple Color
/// Emoji draws to within a pixel at this offset.
pub const PLATFORM_BASELINE: f64 = 0.8775;

/// `imageFromPixels`: a `EMOJI_IMAGE_SIZE` square image of unpremultiplied sRGB pixels.
pub fn image_from_pixels(pixels: &[u8]) -> Option<Image> {
    let row_bytes = (EMOJI_IMAGE_SIZE * 4) as usize;
    let length = row_bytes * EMOJI_IMAGE_SIZE as usize;
    if pixels.len() < length {
        return None;
    }
    let info = ImageInfo::new(
        (EMOJI_IMAGE_SIZE, EMOJI_IMAGE_SIZE),
        ColorType::RGBA8888,
        AlphaType::Unpremul,
        Some(ColorSpace::new_srgb()),
    );
    skia_safe::images::raster_from_data(&info, Data::new_copy(&pixels[..length]), row_bytes)
}

/// The CSS font stack `rasterizePlatformEmoji` fills text with, in order.
const PLATFORM_EMOJI_FAMILIES: [&str; 3] =
    ["Apple Color Emoji", "Segoe UI Emoji", "Noto Color Emoji"];

/// Chromium's text faces for an emoji shown as text (U+FE0E), on macOS.
const TEXT_PRESENTATION_FAMILIES: [&str; 4] =
    ["Times", "Zapf Dingbats", "Apple Symbols", "STIX Two Math"];

/// The first emoji family the platform's font manager has, as CSS picks the first of the stack.
fn platform_emoji_family() -> Option<&'static str> {
    let manager = FontMgr::new();
    PLATFORM_EMOJI_FAMILIES.into_iter().find(|family| {
        manager
            .match_family_style(family, FontStyle::normal())
            .is_some()
    })
}

/// `rasterizePlatformEmoji`: the browser draws the emoji with the OS emoji font through a 2D
/// canvas (`"Apple Color Emoji", "Segoe UI Emoji", "Noto Color Emoji"`, baseline at
/// [`PLATFORM_BASELINE`]). The native app has no 2D canvas; Skia's system font manager draws that
/// font into a `EMOJI_IMAGE_SIZE` surface at the same baseline and pixels.
pub fn rasterize_platform_emoji(text: &str) -> Result<Image, String> {
    let family =
        platform_emoji_family().ok_or_else(|| "no platform emoji font is installed".to_owned())?;
    let text_presentation = text.contains('\u{FE0E}');
    let stripped: String = text
        .chars()
        .filter(|character| *character != '\u{FE0E}')
        .collect();
    // Chromium falls back to its default text faces for U+FE0E and after the CSS emoji stack;
    // these are the faces it picks on macOS.
    let emoji_with_times: Vec<&str> = PLATFORM_EMOJI_FAMILIES
        .iter()
        .copied()
        .chain(std::iter::once("Times"))
        .collect();
    let families: &[&str] = if text_presentation {
        &TEXT_PRESENTATION_FAMILIES
    } else {
        &emoji_with_times
    };
    let mut collection = FontCollection::new();
    collection.set_default_font_manager(FontMgr::new(), None);
    let mut text_style = TextStyle::new();
    text_style.set_font_families(families);
    text_style.set_font_size(EMOJI_IMAGE_SIZE as f32);
    text_style.set_color(Color::BLACK);
    let mut style = ParagraphStyle::new();
    style.set_text_style(&text_style);
    let mut builder = ParagraphBuilder::new(&style, &collection);
    builder.add_text(if text_presentation { &stripped } else { text });
    let mut paragraph = builder.build();
    paragraph.layout((EMOJI_IMAGE_SIZE * 4) as f32);
    if paragraph.max_intrinsic_width() <= 0.0 {
        return Err("the platform emoji font draws nothing".to_owned());
    }
    // Chromium composites in premultiplied pixels and `getImageData` unpremultiplies, so draw
    // premultiplied and read back unpremultiplied.
    let surface_info = ImageInfo::new(
        (EMOJI_IMAGE_SIZE, EMOJI_IMAGE_SIZE),
        ColorType::RGBA8888,
        AlphaType::Premul,
        Some(ColorSpace::new_srgb()),
    );
    let read_info = ImageInfo::new(
        (EMOJI_IMAGE_SIZE, EMOJI_IMAGE_SIZE),
        ColorType::RGBA8888,
        AlphaType::Unpremul,
        Some(ColorSpace::new_srgb()),
    );
    let mut surface = skia_safe::surfaces::raster(&surface_info, None, None)
        .ok_or_else(|| "could not allocate the platform emoji surface".to_owned())?;
    let mut painted = None;
    let mut last_resort = false;
    paragraph.visit(|_, run| {
        if let Some(run) = run {
            let positions = run.positions();
            if let Some(first) = positions.first() {
                painted.get_or_insert(run.origin().y + first.y);
            }
            last_resort |= run.font().typeface().family_name().ends_with("LastResort");
        }
    });
    let baseline = f64::from(EMOJI_IMAGE_SIZE) * PLATFORM_BASELINE;
    let canvas = surface.canvas();
    canvas.clear(Color::TRANSPARENT);
    if last_resort || paragraph.unresolved_glyphs().unwrap_or(0) > 0 {
        // No face has the character: Chromium draws the emoji font's missing glyph (0).
        if let Some(face) = FontMgr::new().match_family_style(family, FontStyle::normal()) {
            let mut font = Font::from_typeface(face, EMOJI_IMAGE_SIZE as f32);
            font.set_edging(Edging::AntiAlias);
            font.set_hinting(FontHinting::None);
            let mut paint = Paint::default();
            paint.set_anti_alias(true);
            canvas.draw_glyphs_at(
                &[0u16],
                &[Point::new(0.0, 0.0)][..],
                Point::new(0.0, baseline as f32),
                &font,
                &paint,
            );
        }
    } else {
        // `fillText(text, 0, 160 * 0.8775)` paints at a rounded baseline; the paragraph reports
        // the unrounded one, so move it by the origin the run actually paints at.
        let painted = painted.unwrap_or_else(|| paragraph.alphabetic_baseline());
        canvas.translate((0.0, (baseline - f64::from(painted)) as f32));
        paragraph.paint(canvas, Point::new(0.0, 0.0));
    }
    let snapshot = surface.image_snapshot();
    let mut pixels = vec![0u8; (EMOJI_IMAGE_SIZE * EMOJI_IMAGE_SIZE * 4) as usize];
    if !snapshot.read_pixels(
        &read_info,
        &mut pixels,
        (EMOJI_IMAGE_SIZE * 4) as usize,
        (0, 0),
        skia_safe::image::CachingHint::Allow,
    ) {
        return Err("could not read the platform emoji pixels".to_owned());
    }
    image_from_pixels(&pixels).ok_or_else(|| "could not make the platform emoji image".to_owned())
}

/// The emoji drawn with Noto Color Emoji, once loaded into the host's provider. Noto's glyphs are
/// wider than they are tall; the glyph's advance fills the image's width, centred on its height.
pub fn rasterize_noto_emoji(faces: &Faces, text: &str) -> Option<Image> {
    // CanvasKit's `TypefaceFontProvider` leaves character fallback to the named families, so a
    // paragraph asking for a face the provider does not load has no typeface and no advance. The
    // font host's collection names a default face, so the family is checked here instead.
    faces.family(NOTO_COLOR_EMOJI_FAMILY)?;
    let mut text_style = TextStyle::new();
    text_style.set_font_families(&[NOTO_COLOR_EMOJI_FAMILY]);
    text_style.set_font_size(EMOJI_IMAGE_SIZE as f32);
    text_style.set_color(Color::BLACK);
    let mut style = ParagraphStyle::new();
    style.set_text_style(&text_style);
    let mut builder = ParagraphBuilder::new(&style, faces.collection(false));
    builder.add_text(text);
    let mut paragraph = builder.build();
    paragraph.layout((EMOJI_IMAGE_SIZE * 4) as f32);
    let advance = paragraph.max_intrinsic_width();
    if advance <= 0.0 {
        return None;
    }
    let scale = EMOJI_IMAGE_SIZE as f64 / advance as f64;
    // CanvasKit's `MakeSurface(160, 160)` is RGBA8888, unpremultiplied, sRGB (REVG 7); drawing on
    // that surface makes the raster match the TS picture replayed on Skia m158 byte for byte.
    let info = ImageInfo::new(
        (EMOJI_IMAGE_SIZE, EMOJI_IMAGE_SIZE),
        ColorType::RGBA8888,
        AlphaType::Unpremul,
        Some(ColorSpace::new_srgb()),
    );
    let mut surface = skia_safe::surfaces::raster(&info, None, None)?;
    let canvas = surface.canvas();
    canvas.clear(Color::TRANSPARENT);
    canvas.translate((
        0.0,
        ((EMOJI_IMAGE_SIZE as f64 - paragraph.height() as f64 * scale) / 2.0) as f32,
    ));
    canvas.scale((scale as f32, scale as f32));
    paragraph.paint(canvas, skia_safe::Point::new(0.0, 0.0));
    let snapshot = surface.image_snapshot();
    let mut pixels = vec![0u8; (EMOJI_IMAGE_SIZE * EMOJI_IMAGE_SIZE * 4) as usize];
    if !snapshot.read_pixels(
        &info,
        &mut pixels,
        (EMOJI_IMAGE_SIZE * 4) as usize,
        (0, 0),
        skia_safe::image::CachingHint::Allow,
    ) {
        return None;
    }
    image_from_pixels(&pixels)
}

#[cfg(test)]
mod tests {
    use super::*;
    use core_font_host::{FontHost, bundled_faces};
    use skia_safe::canvas::SrcRectConstraint;
    use skia_safe::{ColorType, FilterMode, MipmapMode, Paint, Pixmap, SamplingOptions, surfaces};

    /// Reads a raster surface back as unpremultiplied RGBA.
    fn read_surface(surface: &mut skia_safe::Surface) -> Vec<u8> {
        let (width, height) = (surface.width() as usize, surface.height() as usize);
        let info = ImageInfo::new(
            (width as i32, height as i32),
            ColorType::RGBA8888,
            AlphaType::Unpremul,
            Some(ColorSpace::new_srgb()),
        );
        let mut pixels = vec![0u8; width * height * 4];
        let pixmap = Pixmap::new(&info, &mut pixels, width * 4).expect("pixmap");
        assert!(surface.read_pixels_to_pixmap(&pixmap, (0, 0)));
        drop(pixmap);
        pixels
    }

    #[test]
    fn image_from_pixels_is_a_160_pixel_square() {
        let mut pixels = vec![0u8; (EMOJI_IMAGE_SIZE * EMOJI_IMAGE_SIZE * 4) as usize];
        for [red, green, blue, alpha] in pixels.as_chunks_mut::<4>().0 {
            (*red, *green, *blue, *alpha) = (255, 0, 0, 255);
        }
        let image = image_from_pixels(&pixels).expect("an image");
        assert_eq!((image.width(), image.height()), (160, 160));
        assert!(image_from_pixels(&pixels[..3]).is_none(), "short pixels");
    }

    #[test]
    fn draw_emoji_square_places_one_em_from_seven_percent_below_the_baseline() {
        let mut pixels = vec![0u8; (EMOJI_IMAGE_SIZE * EMOJI_IMAGE_SIZE * 4) as usize];
        for [red, green, blue, alpha] in pixels.as_chunks_mut::<4>().0 {
            (*red, *green, *blue, *alpha) = (255, 0, 0, 255);
        }
        let image = image_from_pixels(&pixels).expect("an image");
        let mut surface = surfaces::raster_n32_premul((200, 200)).expect("a surface");
        surface.canvas().clear(Color::TRANSPARENT);
        let mut paint = Paint::default();
        paint.set_anti_alias(true);
        super::super::draw_emoji_square(surface.canvas(), &image, 100.0, &paint);
        let drawn = read_surface(&mut surface);
        let at = |x: usize, y: usize| {
            let index = (y * 200 + x) * 4;
            (
                drawn[index],
                drawn[index + 1],
                drawn[index + 2],
                drawn[index + 3],
            )
        };
        assert_eq!(at(50, 3), (255, 0, 0, 255), "inside the square");
        assert_eq!(at(50, 10).3, 0, "below 0.07 em");
        assert_eq!(at(110, 3).3, 0, "right of 1 em");
    }

    #[test]
    fn draw_emoji_square_uses_ts_strict_linear_sampling_not_mipmaps() {
        // A white field with a 1-px black line every 4 source pixels, downscaled to a quarter:
        // linear mipmaps average the lines into the field, while Strict strips MipmapMode::Linear
        // in `SkCanvas::onDrawImageRect2` and samples only the 2x2 neighborhood.
        let mut pixels = vec![0u8; (EMOJI_IMAGE_SIZE * EMOJI_IMAGE_SIZE * 4) as usize];
        for (index, pixel) in pixels.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let x = index % EMOJI_IMAGE_SIZE as usize;
            let value = if x.is_multiple_of(4) { 0 } else { 255 };
            pixel[0] = value;
            pixel[1] = value;
            pixel[2] = value;
            pixel[3] = 255;
        }
        let image = image_from_pixels(&pixels).expect("an image");
        let draw_with = |sampling: SamplingOptions, constraint: SrcRectConstraint| {
            let mut surface = surfaces::raster_n32_premul((200, 200)).expect("a surface");
            surface.canvas().clear(Color::TRANSPARENT);
            surface.canvas().translate((50.0, 100.0));
            let mut paint = Paint::default();
            paint.set_anti_alias(true);
            let src = skia_safe::Rect::from_ltrb(0.0, 0.0, 160.0, 160.0);
            let dst = skia_safe::Rect::from_ltrb(0.0, -37.2, 40.0, 2.8);
            surface.canvas().draw_image_rect_with_sampling_options(
                &image,
                Some((&src, constraint)),
                dst,
                sampling,
                &paint,
            );
            read_surface(&mut surface)
        };
        let current = draw_with(
            SamplingOptions::new(FilterMode::Linear, MipmapMode::Linear),
            SrcRectConstraint::Strict,
        );
        let fast_mipmap = draw_with(
            SamplingOptions::new(FilterMode::Linear, MipmapMode::Linear),
            SrcRectConstraint::Fast,
        );
        let row =
            |pixels: &[u8]| -> Vec<u8> { (55..85).map(|x| pixels[(80 * 200 + x) * 4]).collect() };
        let current_row = row(&current);
        let mipmap_row = row(&fast_mipmap);
        assert_ne!(
            current_row, mipmap_row,
            "Fast + MipmapMode::Linear averages the lines (the old sampling): {current_row:?} vs {mipmap_row:?}"
        );
        assert_eq!(
            current[(80 * 200 + 60) * 4],
            255,
            "the pixel at (60, 80) is the exact Strict-sampled value"
        );
    }

    #[test]
    fn rasterize_noto_emoji_fills_the_width_with_the_advance_and_centres_it() {
        let mut host = FontHost::new().expect("a host");
        let face = bundled_faces()
            .iter()
            .find(|face| face.family == "Inter" && face.style == "Regular")
            .expect("the bundled Inter face");
        host.register_font_file("Noto Color Emoji", "Regular", face.data)
            .expect("registered");
        assert!(
            rasterize_noto_emoji(host.faces(), "").is_none(),
            "empty text has no advance"
        );
        let image = rasterize_noto_emoji(host.faces(), "AAAA").expect("an image");
        assert_eq!((image.width(), image.height()), (160, 160));
        let mut surface = surfaces::raster_n32_premul((160, 160)).expect("a surface");
        surface.canvas().clear(Color::TRANSPARENT);
        surface.canvas().draw_image(&image, (0, 0), None);
        let drawn = read_surface(&mut surface);
        let mut left = 160usize;
        let mut right = 0usize;
        for y in 0..160usize {
            for x in 0..160usize {
                if drawn[(y * 160 + x) * 4 + 3] > 0 {
                    left = left.min(x);
                    right = right.max(x);
                }
            }
        }
        assert!(right > left, "the glyphs are drawn");
        assert!(
            right - left > 100,
            "the advance fills the image's width (ink {left}..{right})"
        );
        let centre = (left + right) as f64 / 2.0;
        assert!(
            (centre - 80.0).abs() < 20.0,
            "the glyphs are centred on the image's height (centre {centre})"
        );
    }

    #[test]
    fn the_default_host_has_no_noto_face() {
        let host = FontHost::new().expect("a host");
        assert!(
            rasterize_noto_emoji(host.faces(), "🎨").is_none(),
            "Noto Color Emoji is not loaded, so the paragraph has no advance"
        );
    }

    #[test]
    fn platform_emoji_draws_with_the_system_emoji_font() {
        let manager = skia_safe::FontMgr::new();
        let has_emoji_font = manager.family_names().any(|name| {
            matches!(
                name.as_str(),
                "Apple Color Emoji" | "Segoe UI Emoji" | "Noto Color Emoji"
            )
        });
        if !has_emoji_font {
            return;
        }
        let image = rasterize_platform_emoji("⭐").expect("the system emoji font draws");
        assert_eq!(
            (image.width(), image.height()),
            (EMOJI_IMAGE_SIZE, EMOJI_IMAGE_SIZE)
        );
        let info = ImageInfo::new(
            (EMOJI_IMAGE_SIZE, EMOJI_IMAGE_SIZE),
            ColorType::RGBA8888,
            AlphaType::Unpremul,
            Some(ColorSpace::new_srgb()),
        );
        let mut pixels = vec![0u8; (EMOJI_IMAGE_SIZE * EMOJI_IMAGE_SIZE * 4) as usize];
        assert!(image.read_pixels(
            &info,
            &mut pixels,
            (EMOJI_IMAGE_SIZE * 4) as usize,
            (0, 0),
            skia_safe::image::CachingHint::Allow,
        ));
        let colored = pixels
            .as_chunks::<4>()
            .0
            .iter()
            .filter(|pixel| pixel[3] > 0 && (pixel[0] != pixel[1] || pixel[1] != pixel[2]))
            .count();
        assert!(colored > 0, "the platform emoji draws in colour");
    }
}
