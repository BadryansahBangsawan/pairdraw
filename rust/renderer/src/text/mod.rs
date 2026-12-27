//! `canvas/text/index.ts`, `scene.ts`'s `renderText`, and `decorations.ts`'s `drawTextLayout`:
//! a text's paragraphs, its saved glyphs, its path text, and its decorations, on
//! `core-font-host`.

pub mod decorations;
pub mod derived;
pub mod emoji;
pub mod ink;
pub mod outlines;
pub mod placed;
pub mod prepared;
pub mod shape;
mod unicode_data;

use std::collections::HashMap;

use core_font_host::{
    DEFAULT_FONT_FAMILY, Faces, ParagraphOptions, TextLayout, shown_text, text_font_face,
};
use scene_graph::scene::geometry::text_overflow::text_vertical_offset;
use scene_graph::types::{Fill, SceneNode};
use skia_safe::{Canvas, Color4f, Paint};

use crate::SkiaState;
use crate::colors::to_extended_srgb;
use crate::text::decorations::{
    COMBINING_KEYCAP, draw_keycap_frame, draw_text_decorations, has_decoration,
    text_decoration_rects,
};
use crate::text::derived::{can_draw_saved_text, draw_derived_text, laid_out_decorated_glyphs};
use crate::text::placed::laid_out_glyphs;
use crate::text::prepared::PreparedTexts;

/// `NodeFontReadiness`: whether the faces a text asks for are loaded.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Readiness {
    Ready,
    Substituted,
    Pending,
    Exhausted,
}

/// `requiredFacesReadiness`: the base face and each style run's, as the host has them.
fn required_faces_readiness(node: &SceneNode, faces: &Faces) -> Readiness {
    let mut pending = false;
    let mut substituted = false;
    let mut check = |family: &str, weight: f64, italic: bool, style: &str| {
        if faces.loaded_face(family, weight, italic, style).is_some() {
            return;
        }
        if faces.family(family).is_some() {
            substituted = true;
        } else {
            pending = true;
        }
    };
    let (family, style) = text_font_face(node, None);
    check(
        &family,
        node.font_weight.value().copied().unwrap_or(400.0),
        node.italic.value().copied().unwrap_or(false),
        &style,
    );
    if let Some(runs) = node.style_runs.value() {
        for run in runs {
            let (family, style) = text_font_face(node, Some(&run.style));
            check(
                &family,
                run.style
                    .font_weight
                    .value()
                    .copied()
                    .unwrap_or(node.font_weight.value().copied().unwrap_or(400.0)),
                run.style
                    .italic
                    .value()
                    .copied()
                    .unwrap_or(node.italic.value().copied().unwrap_or(false)),
                &style,
            );
        }
    }
    if pending {
        Readiness::Pending
    } else if substituted {
        Readiness::Substituted
    } else {
        Readiness::Ready
    }
}

fn base_color(fill: Option<&Fill>, state: &SkiaState) -> Color4f {
    match fill {
        Some(fill) => {
            let color = to_extended_srgb(&fill.color, state.document_color_space);
            // `fillPaint.getColor()` after `setAlphaf(fill.opacity)` carries the fill's opacity
            // in the colour's alpha, which a paragraph draws its base style with.
            Color4f::new(
                color.r as f32,
                color.g as f32,
                color.b as f32,
                (color.a * fill.opacity) as f32,
            )
        }
        None => Color4f::new(0.0, 0.0, 0.0, 1.0),
    }
}

fn paint_with_color(color: Color4f) -> Paint {
    let mut paint = Paint::default();
    paint.set_anti_alias(true);
    paint.set_color4f(color, None);
    paint
}

/// `drawKeycapFrames`: the frames of the text's keycaps, in their text's colour.
fn draw_keycap_frames(
    canvas: &Canvas,
    node: &SceneNode,
    faces: &Faces,
    layout: &mut TextLayout,
    y: f64,
    text_paint: &Paint,
    base: Color4f,
) {
    let text = shown_text(node);
    if !text.contains(char::from_u32(u32::from(COMBINING_KEYCAP)).unwrap_or('\u{20e3}')) {
        return;
    }
    let units: Vec<u16> = text.encode_utf16().collect();
    // Style runs index the source text, which a case such as `ß` to `SS` makes shorter.
    let mut source_index_at: HashMap<usize, usize> = HashMap::new();
    let mut shown_index = 0usize;
    for (character, source_index) in core_font_host::shown_characters(node) {
        source_index_at.insert(shown_index, source_index);
        shown_index += character.encode_utf16().count().max(1);
    }
    let Some(glyphs) = laid_out_glyphs(node, faces, layout, &text, y) else {
        return;
    };
    for glyph in glyphs {
        let Some(character) = glyph.first_character else {
            continue;
        };
        if units.get(character) != Some(&COMBINING_KEYCAP) {
            continue;
        }
        let source = source_index_at
            .get(&character)
            .copied()
            .unwrap_or(character);
        let run = node
            .style_runs
            .value()
            .and_then(|runs| {
                runs.iter().find(|item| {
                    source as f64 >= item.start && (source as f64) < item.start + item.length
                })
            })
            .map(|item| &item.style);
        let color = run
            .and_then(|style| style.fills.value())
            .and_then(|fills| {
                fills
                    .iter()
                    .find(|fill| fill.visible && fill.type_.as_str() == "SOLID")
            })
            .map(|fill| {
                Color4f::new(
                    fill.color.r as f32,
                    fill.color.g as f32,
                    fill.color.b as f32,
                    (fill.color.a * fill.opacity) as f32,
                )
            })
            .unwrap_or(base);
        let _ = text_paint;
        let paint = paint_with_color(color);
        draw_keycap_frame(canvas, glyph.x, glyph.y, glyph.font_size, &paint);
    }
}

/// `drawTextLayout(ck, canvas, node, prepared, y, textPaint, space)`.
fn draw_text_layout(
    state: &mut SkiaState,
    canvas: &Canvas,
    node: &SceneNode,
    layout: &mut TextLayout,
    y: f64,
    base: Color4f,
    faces: &Faces,
) {
    layout.draw(canvas, 0.0, y);
    draw_keycap_frames(
        canvas,
        node,
        faces,
        layout,
        y,
        &state.paints.fill.clone(),
        base,
    );
    if !has_decoration(node) {
        return;
    }
    let text = shown_text(node);
    let Some(glyphs) = laid_out_glyphs(node, faces, layout, &text, y) else {
        return;
    };
    let decorated = laid_out_decorated_glyphs(&glyphs);
    let rects = text_decoration_rects(node, &decorated, faces);
    draw_text_decorations(
        canvas,
        &rects,
        &state.paints.fill,
        state.document_color_space,
    );
}

/// `renderText(r, canvas, node, fill)` (`scene.ts:1282`): a text's glyphs, saved or laid out.
pub fn render_text(state: &mut SkiaState, canvas: &Canvas, node: &SceneNode, fill: Option<&Fill>) {
    if node.text.value().is_none_or(|text| text.0.is_empty()) {
        return;
    }
    let Some(host) = state.font_host.clone() else {
        return;
    };
    let faces = host.faces();
    canvas.save();

    if can_draw_saved_text(node, fill) && draw_derived_text(state, canvas, node, fill, faces) {
        canvas.restore();
        return;
    }
    // An export draws once: a face that has not arrived by then is not coming, and the characters
    // it would have covered keep the text's own fonts rather than leaving the layer blank.
    let readiness = match required_faces_readiness(node, faces) {
        Readiness::Pending if state.export_fonts_settled => Readiness::Substituted,
        readiness => readiness,
    };
    if readiness == Readiness::Pending {
        canvas.restore();
        return;
    }
    let has_path = node.text_path_data.value().is_some_and(Option::is_some);
    if readiness != Readiness::Exhausted
        && has_path
        && draw_derived_text(state, canvas, node, fill, faces)
    {
        canvas.restore();
        return;
    }
    if readiness == Readiness::Exhausted {
        if draw_derived_text(state, canvas, node, fill, faces) {
            canvas.restore();
            return;
        }
        canvas.restore();
        return;
    }

    let base = base_color(fill, state);
    let complex = fill.is_some_and(|fill| fill.type_.as_str() != "SOLID");
    let options = ParagraphOptions {
        half_leading: true,
        color: Some(if complex {
            Color4f::new(0.0, 0.0, 0.0, 1.0)
        } else {
            base
        }),
        foreground: if complex {
            Some(state.paints.fill.clone())
        } else {
            None
        },
        ..ParagraphOptions::default()
    };
    // The paint of a complex fill lies in the paragraph, so such a text is laid out for each draw.
    let key = (!complex).then(|| PreparedTexts::key(node, base)).flatten();
    let kept = key
        .as_ref()
        .and_then(|key| state.prepared_texts.take(key, node, &host));
    let prepared = kept.map_or_else(
        || Ok(PreparedTexts::made(node, host.layout(node, &options)?)),
        Ok::<_, String>,
    );
    match prepared {
        Ok(mut text) => {
            let y = text_vertical_offset(node, text.layout.height());
            draw_text_layout(state, canvas, node, &mut text.layout, y, base, faces);
            if let Some(key) = key {
                state.prepared_texts.put(key, text);
            }
        }
        Err(message) => {
            let id = node.id.value().cloned().unwrap_or_default();
            state.report_draw_failure(&id, &message);
        }
    }
    canvas.restore();
}

/// The families a node's text asks for, for callers that only report readiness.
pub fn node_faces(node: &SceneNode) -> Vec<(String, String)> {
    let mut faces = Vec::new();
    let (family, style) = text_font_face(node, None);
    faces.push((family, style));
    if let Some(runs) = node.style_runs.value() {
        for run in runs {
            faces.push(text_font_face(node, Some(&run.style)));
        }
    }
    let _ = DEFAULT_FONT_FAMILY;
    faces
}
