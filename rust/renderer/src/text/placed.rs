//! `canvas/text/placed.ts`: the glyphs a laid-out paragraph draws, where it draws them.

use canvas_pure::text::{laid_out_text, utf16_indices_by_utf8};
use core_font_host::{Faces, TextLayout, drawn_face, shown_text};
use scene_graph::types::SceneNode;

/// A glyph of laid-out text where the renderer draws it, with the face its outline comes from.
#[derive(Clone, Debug)]
pub struct LaidOutGlyph {
    /// The glyph ID the shaper chose.
    pub id: u16,
    pub x: f64,
    /// The baseline of its line.
    pub y: f64,
    pub font_size: f64,
    /// The character it draws, left out for a list marker.
    pub first_character: Option<usize>,
    pub advance: f64,
    /// Where its line starts.
    pub line_left: f64,
    /// The family of the face the paragraph draws it in, and the style key that face is loaded
    /// under, as `fontAt` resolves them from the character it draws.
    pub family: String,
    pub style: String,
    /// The design axes the face is drawn at (`drawnFontVariations`).
    pub variations: Vec<(String, f64)>,
}

/// `laidOutGlyphs(node, layout, text, offsetY)`: every glyph of laid-out `text`, `offsetY` below
/// the layout's top, in drawing order. Returns `None` when the layout's lines do not match its
/// shaped lines.
pub fn laid_out_glyphs(
    node: &SceneNode,
    faces: &Faces,
    layout: &mut TextLayout,
    text: &str,
    offset_y: f64,
) -> Option<Vec<LaidOutGlyph>> {
    let shaped = layout.shaped_lines();
    let metrics: Vec<(f64, f64, f64)> = layout
        .lines()
        .iter()
        .map(|line| (line.baseline, line.left, line.width))
        .collect();
    if shaped.is_empty() || shaped.len() != metrics.len() {
        return None;
    }
    let _ = laid_out_text(text);
    let utf16 = utf16_indices_by_utf8(text);
    let character_at = |offset: usize| utf16.get(offset).copied().unwrap_or(text.len());
    let mut glyphs = Vec::new();
    for (line_index, line) in shaped.iter().enumerate() {
        let (baseline, left, width) = metrics[line_index];
        let y = baseline + offset_y;
        for (run_index, run) in line.runs.iter().enumerate() {
            // CanvasKit's positions carry one more entry than glyphs: the run's end pen, the
            // next run's first position, or the line's right edge for the line's last run.
            let run_end = line.runs.get(run_index + 1).map_or(run.advance_x, |next| {
                next.positions.first().copied().unwrap_or(left + width)
            });
            for index in 0..run.glyphs.len() {
                let x = run.positions.get(index * 2).copied().unwrap_or(0.0);
                let next_x = run
                    .positions
                    .get((index + 1) * 2)
                    .copied()
                    .unwrap_or(run_end);
                let offset = run.utf8_starts.get(index).copied().unwrap_or(0);
                let source = character_at(offset);
                let run_style = node.style_runs.value().and_then(|runs| {
                    runs.iter()
                        .find(|run| {
                            source as f64 >= run.start && (source as f64) < run.start + run.length
                        })
                        .map(|run| &run.style)
                });
                let size = node
                    .style_runs
                    .value()
                    .and_then(|runs| {
                        runs.iter()
                            .find(|run| {
                                source as f64 >= run.start
                                    && (source as f64) < run.start + run.length
                            })
                            .and_then(|run| run.style.font_size.value().copied())
                    })
                    .filter(|size| *size != 0.0)
                    .unwrap_or_else(|| node.font_size.value().copied().unwrap_or(14.0));
                // The face the paragraph draws the character in, as `fontAt` picks it.
                let (family, style, variations) = drawn_face(faces, node, run_style, size);
                glyphs.push(LaidOutGlyph {
                    id: run.glyphs[index],
                    x,
                    y,
                    font_size: size,
                    first_character: Some(source),
                    advance: next_x - x,
                    line_left: left,
                    family,
                    style,
                    variations,
                });
            }
        }
    }
    let _ = shown_text(node);
    Some(glyphs)
}
