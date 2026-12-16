//! `canvas/text/emoji/index.ts`: the colour emoji drawn over a text's square, and the cache of
//! the images they are drawn from.

pub mod raster;

use std::collections::HashMap;

use canvas_pure::text::snap_derived_glyph_baseline;
use core_font_host::{
    DEFAULT_FONT_FAMILY, EMOJI_METRICS_FAMILY, Faces, ParagraphOptions, font_has_glyph,
    may_hold_emoji, shown_text, text_font_face,
};
use core_text::graphemes::next_grapheme_boundary;
use scene_graph::scene::geometry::text_overflow::text_vertical_offset;
use scene_graph::types::{DerivedTextGlyph, SceneNode};
use skia_safe::canvas::SrcRectConstraint;
use skia_safe::{Canvas, Color4f, FilterMode, Image, MipmapMode, Paint, Rect, SamplingOptions};

use crate::SkiaState;
use crate::text::derived::{apply_glyph_transform, draws_saved_text, has_rotated_derived_glyphs};
use crate::text::placed::laid_out_glyphs;
use crate::text::{Readiness, required_faces_readiness};

/// Distinct emoji a renderer keeps drawn: one image each, at most a few hundred on a page.
const MAX_EMOJI_IMAGES: usize = 512;

/// `createEmojiImageCache`: emoji images by what draws them and the emoji they show. An emoji the
/// source cannot draw is kept as `None`, so it is not rasterized again each frame.
#[derive(Default)]
pub struct EmojiImageCache {
    images: HashMap<String, Option<Image>>,
    order: Vec<String>,
}

impl EmojiImageCache {
    fn get(&mut self, key: &str) -> Option<Option<Image>> {
        let image = self.images.get(key)?.clone();
        // `ResourceCache.get` marks the entry used, so an old one is evicted last.
        if let Some(index) = self.order.iter().position(|item| item == key) {
            let key = self.order.remove(index);
            self.order.push(key);
        }
        Some(image)
    }

    fn set(&mut self, key: String, image: Option<Image>) {
        if !self.images.contains_key(&key) {
            if self.images.len() >= MAX_EMOJI_IMAGES
                && let Some(oldest) = self.order.first().cloned()
            {
                self.order.remove(0);
                self.images.remove(&oldest);
            }
            self.order.push(key.clone());
        }
        self.images.insert(key, image);
    }
}

/// `emojiText`: the characters a saved emoji glyph stands for.
fn emoji_text(glyph: &DerivedTextGlyph) -> String {
    glyph
        .emoji_code_points
        .value()
        .map(|points| {
            points
                .iter()
                .filter_map(|point| char::from_u32(*point as u32))
                .collect()
        })
        .unwrap_or_default()
}

fn rasterize_emoji(state: &mut SkiaState, platform: bool, text: &str) -> Option<Image> {
    if platform {
        // The browser's 2D canvas draws it; see `rasterize_platform_emoji` for milestone 4.
        return raster::rasterize_platform_emoji(text).ok();
    }
    if state.emoji_faces.is_none() {
        state.emoji_faces = crate::render_emoji_faces();
    }
    raster::rasterize_noto_emoji(state.emoji_faces.as_ref()?, text)
}

fn emoji_image(state: &mut SkiaState, text: &str) -> Option<Image> {
    let platform = core_font_host::can_draw_platform_emoji();
    // Noto draws only once its font is loaded, so a later font generation tries again.
    let key = if platform {
        format!("platform:{text}")
    } else {
        format!("noto:{}:{text}", state.font_generation)
    };
    if let Some(cached) = state.emoji_image_cache.get(&key) {
        return cached;
    }
    let image = rasterize_emoji(state, platform, text);
    state.emoji_image_cache.set(key, image.clone());
    image
}

/// `withEmojiPaint`: runs `draw` with an anti-aliased paint, as the emoji images are sampled.
fn with_emoji_paint(draw: impl FnOnce(&Paint)) {
    let mut paint = Paint::default();
    paint.set_anti_alias(true);
    draw(&paint);
}

/// `drawEmojiSquare`: draws `image` over an emoji's square, 1 em wide from 0.07 em below the
/// baseline at the canvas origin, as Figma places it.
fn draw_emoji_square(canvas: &Canvas, image: &Image, size: f64, paint: &Paint) {
    let src = Rect::from_ltrb(0.0, 0.0, image.width() as f32, image.height() as f32);
    let dst = Rect::from_ltrb(
        0.0,
        (-0.93 * size) as f32,
        size as f32,
        (0.07 * size) as f32,
    );
    // `drawImageRectOptions` asks for linear mipmaps, but CanvasKit 0.41.1 builds none for the
    // images it rasterizes, so the recorded oracle draws them unfiltered by mipmaps; Skia m158
    // would generate them, which moves the emoji's edge pixels (gap1, 2754 -> 568 pixels).
    canvas.draw_image_rect_with_sampling_options(
        image,
        Some((&src, SrcRectConstraint::Fast)),
        dst,
        SamplingOptions::new(FilterMode::Linear, MipmapMode::None),
        paint,
    );
}

/// `drawSavedEmoji`: Figma saves an emoji as a placeholder square 1 em wide, from 0.07 em below
/// the baseline, and draws the emoji's image over that square in its own colours: the text's
/// fills never reach it, while the layer's opacity does.
pub fn draw_saved_emoji(state: &mut SkiaState, canvas: &Canvas, node: &SceneNode) {
    let Some(glyphs) = node
        .derived_text_glyphs
        .value()
        .and_then(|glyphs| glyphs.as_ref())
    else {
        return;
    };
    if !glyphs
        .iter()
        .any(|glyph| glyph.emoji_code_points.value().is_some())
    {
        return;
    }
    // Baselines snap as the saved glyphs around the emoji do.
    let snap_baselines = !has_rotated_derived_glyphs(node);
    with_emoji_paint(|paint| {
        for glyph in glyphs {
            if glyph.emoji_code_points.value().is_none() || glyph.font_size <= 0.0 {
                continue;
            }
            let text = emoji_text(glyph);
            let Some(image) = emoji_image(state, &text) else {
                continue;
            };
            canvas.save();
            let glyph_y = if snap_baselines {
                snap_derived_glyph_baseline(glyph.y)
            } else {
                glyph.y
            };
            apply_glyph_transform(canvas, glyph, glyph_y);
            draw_emoji_square(canvas, &image, glyph.font_size, paint);
            canvas.restore();
        }
    });
}

/// `characterFamily` for one character of `text`: the family the paragraph draws it in, falling
/// back through the node's own family, the default family and the emoji metrics.
fn character_family(faces: &Faces, node: &SceneNode, text: &str, index: usize) -> Option<String> {
    let units: Vec<u16> = text.encode_utf16().collect();
    let character = char::decode_utf16(units.get(index..)?.iter().copied())
        .next()?
        .ok()?;
    let run = node.style_runs.value().and_then(|runs| {
        runs.iter()
            .find(|run| index as f64 >= run.start && (index as f64) < run.start + run.length)
    });
    let (primary, style) = text_font_face(node, run.map(|run| &run.style));
    let weight = run
        .and_then(|run| run.style.font_weight.value().copied())
        .filter(|weight| *weight != 0.0)
        .or_else(|| node.font_weight.value().copied())
        .unwrap_or(400.0);
    let italic = run
        .and_then(|run| run.style.italic.value().copied())
        .unwrap_or_else(|| node.italic.value().copied().unwrap_or(false));
    let mut families = vec![primary];
    if families[0] != DEFAULT_FONT_FAMILY {
        families.push(DEFAULT_FONT_FAMILY.to_owned());
    }
    // Headless has no installed letter or CJK fallback faces, as `resolveFontReadiness` notes.
    families.push(EMOJI_METRICS_FAMILY.to_owned());
    for family in families {
        let drawn = faces.drawn_style_key(&family, weight, italic, &style);
        if font_has_glyph(faces, &family, &drawn, character) {
            return Some(family);
        }
    }
    None
}

/// `drawsLaidOutText`: whether the text is drawn from the editor's own layout, which leaves its
/// emoji to be drawn.
fn draws_laid_out_text(state: &SkiaState, node: &SceneNode) -> bool {
    let Some(host) = state.font_host.as_ref() else {
        return false;
    };
    if node.text_path_data.value().is_some_and(Option::is_some) {
        return false;
    }
    let readiness = match required_faces_readiness(node, host.faces()) {
        Readiness::Pending if state.export_fonts_settled => Readiness::Substituted,
        readiness => readiness,
    };
    readiness != Readiness::Pending
        && readiness != Readiness::Exhausted
        && may_hold_emoji(&shown_text(node))
}

/// `drawLaidOutEmoji`: draws the emoji of text the editor laid out, `offset_y` below its top. The
/// layout falls back to the emoji metrics font for a character no text font has, which gives it
/// Figma's 1 em square and draws nothing in it; its image is drawn there as a saved emoji's is.
fn draw_laid_out_emoji(
    state: &mut SkiaState,
    canvas: &Canvas,
    node: &SceneNode,
    layout: &mut core_font_host::TextLayout,
    offset_y: f64,
    faces: &Faces,
) {
    let text = shown_text(node);
    if !may_hold_emoji(&text) {
        return;
    }
    let Some(glyphs) = laid_out_glyphs(node, faces, layout, &text, offset_y) else {
        return;
    };
    with_emoji_paint(|paint| {
        // A sequence the font does not join is several glyphs; its image is drawn once, at its
        // first.
        let units: Vec<u16> = text.encode_utf16().collect();
        let mut drawn_until = 0usize;
        for glyph in &glyphs {
            let Some(start) = glyph.first_character else {
                continue;
            };
            if start < drawn_until || glyph.font_size <= 0.0 {
                continue;
            }
            if character_family(faces, node, &text, start).as_deref() != Some(EMOJI_METRICS_FAMILY)
            {
                continue;
            }
            drawn_until = next_grapheme_boundary(&text, start);
            let sequence = String::from_utf16_lossy(&units[start..drawn_until]);
            let Some(image) = emoji_image(state, &sequence) else {
                continue;
            };
            canvas.save();
            canvas.translate((glyph.x as f32, glyph.y as f32));
            draw_emoji_square(canvas, &image, glyph.font_size, paint);
            canvas.restore();
        }
    });
}

/// `drawTextEmoji`: the emoji of a text, once whatever fills it has: over its saved glyphs'
/// placeholder squares, or over the blank squares the editor's layout gives them.
pub fn draw_text_emoji(state: &mut SkiaState, canvas: &Canvas, node: &SceneNode) {
    let saved = draws_saved_text(node);
    if !saved && !draws_laid_out_text(state, node) {
        return;
    }
    canvas.save();
    if saved {
        draw_saved_emoji(state, canvas, node);
    } else if let Some(host) = state.font_host.clone() {
        let options = ParagraphOptions {
            half_leading: true,
            color: Some(Color4f::new(0.0, 0.0, 0.0, 1.0)),
            ..ParagraphOptions::default()
        };
        match host.layout(node, &options) {
            Ok(mut layout) => {
                let y = text_vertical_offset(node, layout.height());
                draw_laid_out_emoji(state, canvas, node, &mut layout, y, host.faces());
            }
            Err(message) => {
                let id = node.id.value().cloned().unwrap_or_default();
                state.report_draw_failure(&id, &message);
            }
        }
    }
    canvas.restore();
}

#[cfg(test)]
mod tests {
    use super::*;
    use scene_graph::types::{DerivedTextGlyph, Field, JsString, NodeType};

    fn text_node(content: &str) -> SceneNode {
        SceneNode {
            type_: Field::Value(NodeType::Text),
            text: Field::Value(JsString(content.encode_utf16().collect())),
            font_size: Field::Value(32.0),
            ..SceneNode::default()
        }
    }

    /// `characterFamily`: the metrics face draws the emoji, Inter the Latin, and nothing a
    /// character no loaded face covers.
    #[test]
    fn character_family_falls_back_through_default_then_emoji_metrics() {
        let host = core_font_host::FontHost::new().expect("a host");
        let node = text_node("A🎨\u{10fffd}");
        assert_eq!(
            character_family(host.faces(), &node, "A🎨\u{10fffd}", 0).as_deref(),
            Some(DEFAULT_FONT_FAMILY)
        );
        assert_eq!(
            character_family(host.faces(), &node, "A🎨\u{10fffd}", 1).as_deref(),
            Some(EMOJI_METRICS_FAMILY)
        );
        assert_eq!(
            character_family(host.faces(), &node, "A🎨\u{10fffd}", 3),
            None
        );
    }

    /// `emojiText`: the characters a saved emoji glyph stands for.
    #[test]
    fn emoji_text_reads_the_glyphs_code_points() {
        let mut glyph = DerivedTextGlyph {
            advance: Field::Absent,
            commands_blob: Vec::new(),
            emoji_code_points: Field::Value(vec![0x1f44d as f64, 0x1f3fd as f64]),
            emoji_image_set: Field::Absent,
            first_character: Field::Absent,
            font_size: 40.0,
            rotation: Field::Absent,
            scale_x: Field::Absent,
            scale_y: Field::Absent,
            x: 0.0,
            y: 0.0,
        };
        assert_eq!(emoji_text(&glyph), "👍🏽");
        glyph.emoji_code_points = Field::Absent;
        assert_eq!(emoji_text(&glyph), "");
    }

    /// `emojiImage` caches what it rasterized, keyed by the font generation as Noto draws it.
    #[test]
    fn emoji_image_caches_by_font_generation() {
        let mut state = SkiaState {
            emoji_faces: Some(
                crate::recorded_emoji_faces().expect("the recorded Noto Color Emoji file loads"),
            ),
            ..SkiaState::default()
        };
        let image =
            emoji_image(&mut state, "⭐").expect("the recorded Noto Color Emoji file draws");
        let info = skia_safe::ImageInfo::new(
            (image.width(), image.height()),
            skia_safe::ColorType::RGBA8888,
            skia_safe::AlphaType::Premul,
            Some(skia_safe::ColorSpace::new_srgb()),
        );
        let mut pixels = vec![0u8; (image.width() * image.height() * 4) as usize];
        assert!(image.read_pixels(
            &info,
            &mut pixels,
            (image.width() * 4) as usize,
            (0, 0),
            skia_safe::image::CachingHint::Allow,
        ));
        let colored = pixels
            .as_chunks::<4>()
            .0
            .iter()
            .filter(|pixel| {
                let (r, g, b) = (pixel[0], pixel[1], pixel[2]);
                pixel[3] > 128 && u8::max(r, u8::max(g, b)) - u8::min(r, u8::min(g, b)) > 24
            })
            .count();
        assert!(colored > 0, "the emoji draws in colour");
        assert!(
            state.emoji_image_cache.get("noto:0:⭐").is_some(),
            "the null image is cached under the Noto key"
        );
        state.font_generation = 7;
        assert!(
            state.emoji_image_cache.get("noto:7:⭐").is_none(),
            "a later font generation reads another key"
        );
    }

    #[test]
    fn nodes_without_text_are_not_cached() {
        let mut cache = EmojiImageCache::default();
        assert!(cache.get("noto:0:⭐").is_none());
        cache.set("noto:0:⭐".to_owned(), None);
        assert!(cache.get("noto:0:⭐").is_some(), "a null image is cached");
    }
}
