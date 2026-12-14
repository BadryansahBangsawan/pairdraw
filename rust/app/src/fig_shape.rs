//! `canvas/text/shape.ts`'s `shapeText` as the CLI's `.fig` write runs it: the glyphs a text
//! node draws with at its own width, on the process's font host, for the `derivedTextData` a
//! write stores in place of saved glyphs.
//!
//! The pieces are the engine's ports of the same path: `laidOutGlyphs` (`canvas/text/placed.ts`,
//! copied from `rust/renderer/src/text/placed.rs`), each glyph's outline in font units
//! (`text/font/glyphs.ts`'s `glyphCommands` through the HarfBuzz shim), and the emoji and keycap
//! marks Figma saves as marks of their own.

use core_editor::e9::{ShapeCommand, ShapedBaseline, ShapedGlyph, ShapedText};
use core_font_host::{
    EMOJI_METRICS_FAMILY, Faces, FontHost, ParagraphOptions, TextLayout, drawn_face, glyph_outline,
    shown_text,
};
use scene_graph::scene::geometry::text_overflow::text_vertical_offset;
use scene_graph::types::SceneNode;

/// The combining enclosing keycap, which draws a frame around the character before it
/// (`canvas/text/keycap.ts`).
const COMBINING_KEYCAP: u16 = 0x20e3;
const VARIATION_SELECTOR_16: char = '\u{fe0f}';

/// One glyph where the renderer draws it, with the face its outline comes from.
struct PlacedGlyph {
    id: u16,
    x: f64,
    y: f64,
    font_size: f64,
    first_character: Option<usize>,
    advance: f64,
    line_left: f64,
    /// The design axes the drawn face is set at.
    variations: Vec<(String, f64)>,
    /// The loaded face whose glyphs the paragraph draws it with, from the family chain.
    drawn: Option<(String, String)>,
}

/// `resolveParagraphFontFamilies`: the family in the face it draws the face in, the default
/// family, the script fallbacks (none headlessly), then the emoji metrics.
fn paragraph_source_families(faces: &Faces, primary: &str, style: &str) -> Vec<String> {
    let mut resolved = vec![
        faces.render_family(primary, style),
        core_font_host::DEFAULT_FONT_FAMILY.to_owned(),
        core_font_host::EMOJI_METRICS_FAMILY.to_owned(),
    ];
    resolved.dedup();
    resolved
}

/// `characterFace(node, text, index)`: the loaded face the paragraph draws the character at
/// `index` in, of the families it lists in order, the first that maps the character.
fn character_face(
    faces: &Faces,
    character: char,
    family: &str,
    style: &str,
    weight: f64,
    italic: bool,
) -> Option<(String, String)> {
    for candidate in paragraph_source_families(faces, family, style) {
        if faces
            .loaded_face(&candidate, weight, italic, style)
            .is_none()
        {
            continue;
        }
        let loaded = faces.drawn_style_key(&candidate, weight, italic, style);
        if core_font_host::font_has_glyph(faces, &candidate, &loaded, character) {
            return Some((candidate, loaded));
        }
    }
    None
}

/// The UTF-16 index of each UTF-8 byte offset of `text`, and the text's length past the last
/// boundary.
fn utf16_by_utf8(text: &str) -> Vec<usize> {
    let mut map = vec![0usize; text.len() + 1];
    let mut utf16 = 0usize;
    for (byte, character) in text.char_indices() {
        for slot in &mut map[byte..byte + character.len_utf8()] {
            *slot = utf16;
        }
        utf16 += character.len_utf16();
    }
    map[text.len()] = utf16;
    map
}

/// `laidOutGlyphs(node, layout, text, offsetY)` (`canvas/text/placed.ts`): every glyph of the
/// laid-out `text`, `offsetY` below the layout's top, in drawing order. `None` when the layout's
/// lines do not match its shaped lines.
fn laid_out_glyphs(
    node: &SceneNode,
    faces: &Faces,
    layout: &mut TextLayout,
    text: &str,
    offset_y: f64,
) -> Option<Vec<PlacedGlyph>> {
    let shaped = layout.shaped_lines();
    let metrics: Vec<(f64, f64)> = layout
        .lines()
        .iter()
        .map(|line| (line.baseline, line.left))
        .collect();
    if shaped.is_empty() || shaped.len() != metrics.len() {
        return None;
    }
    let utf16 = utf16_by_utf8(text);
    let character_at = |offset: usize| utf16.get(offset).copied().unwrap_or(utf16[text.len()]);
    let mut glyphs = Vec::new();
    for (line_index, line) in shaped.iter().enumerate() {
        let (baseline, left) = metrics[line_index];
        let y = baseline + offset_y;
        for run in &line.runs {
            for index in 0..run.glyphs.len() {
                let x = run.positions.get(index * 2).copied().unwrap_or(0.0);
                // Skia's shaped run gives a position per glyph, so its total advance ends the
                // last one.
                let next_x = run
                    .positions
                    .get((index + 1) * 2)
                    .copied()
                    .unwrap_or_else(|| run.positions.first().copied().unwrap_or(x) + run.advance_x);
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
                let (family, style, variations) = drawn_face(faces, node, run_style, size);
                let weight = run_style
                    .and_then(|style| style.font_weight.value().copied())
                    .filter(|weight| *weight != 0.0)
                    .or_else(|| {
                        node.font_weight
                            .value()
                            .copied()
                            .filter(|weight| *weight != 0.0)
                    })
                    .unwrap_or(400.0);
                let italic = run_style
                    .and_then(|style| style.italic.value().copied())
                    .or_else(|| node.italic.value().copied())
                    .unwrap_or(false);
                let drawn = text[offset..].chars().next().and_then(|character| {
                    character_face(faces, character, &family, &style, weight, italic)
                });
                glyphs.push(PlacedGlyph {
                    id: run.glyphs[index],
                    x,
                    y,
                    font_size: size,
                    first_character: Some(source),
                    advance: next_x - x,
                    line_left: left,
                    variations,
                    drawn,
                });
            }
        }
    }
    Some(glyphs)
}

/// `nextGraphemeBoundary(text, start)`: where the character cluster starting at `start` ends.
/// Variation selectors, emoji modifiers and a zero-width-joiner sequence belong to it.
fn next_grapheme_boundary(units: &[u16], start: usize) -> usize {
    let mut at = start.saturating_add(
        if (0xd800..0xdc00).contains(&units[start.min(units.len() - 1)]) {
            2
        } else {
            1
        },
    );
    while at < units.len() {
        let unit = u32::from(units[at]);
        let extends = matches!(unit, 0xfe0e | 0xfe0f | 0x20e3 | 0x200d)
            || (0x1f3fb..=0x1f3ff).contains(&unit)
            || (0xe0020..=0xe007f).contains(&unit);
        if !extends {
            break;
        }
        at += 1;
        if unit == 0x200d && at < units.len() {
            at += if (0xd800..0xdc00).contains(&units[at]) {
                2
            } else {
                1
            };
        }
    }
    at.min(units.len())
}

/// Whether the code point shows as an emoji without a variation selector
/// (`/\p{Emoji_Presentation}/u`), over the blocks Unicode gives that property.
fn is_emoji_presentation(code: u32) -> bool {
    matches!(code,
        0x231a | 0x231b | 0x23e9..=0x23ec | 0x23f0 | 0x23f3 | 0x25fd | 0x25fe | 0x2614 | 0x2615
        | 0x2648..=0x2653 | 0x267f | 0x2693 | 0x26a1 | 0x26aa | 0x26ab | 0x26bd | 0x26be
        | 0x26c4 | 0x26c5 | 0x26ce | 0x26d4 | 0x26ea | 0x26f2 | 0x26f3 | 0x26f5 | 0x26fa
        | 0x26fd | 0x2705 | 0x270a | 0x270b | 0x2728 | 0x274c | 0x274e | 0x2753..=0x2755
        | 0x2757 | 0x2795..=0x2797 | 0x27b0 | 0x27bf | 0x2b1b | 0x2b1c | 0x2b50 | 0x2b55
        | 0x1f004 | 0x1f0cf | 0x1f18e | 0x1f191..=0x1f19a | 0x1f201 | 0x1f21a | 0x1f22f
        | 0x1f232..=0x1f236 | 0x1f238..=0x1f23a | 0x1f250 | 0x1f251 | 0x1f300..=0x1f320
        | 0x1f32d..=0x1f335 | 0x1f337..=0x1f37c | 0x1f37e..=0x1f393 | 0x1f3a0..=0x1f3ca
        | 0x1f3cf..=0x1f3d3 | 0x1f3e0..=0x1f3f0 | 0x1f3f4 | 0x1f3f8..=0x1f43e | 0x1f440
        | 0x1f442..=0x1f4fc | 0x1f4ff..=0x1f53d | 0x1f54b..=0x1f54e | 0x1f550..=0x1f567
        | 0x1f57a | 0x1f595 | 0x1f596 | 0x1f5a4 | 0x1f5fb..=0x1f64f | 0x1f680..=0x1f6c5
        | 0x1f6cc | 0x1f6d0..=0x1f6d2 | 0x1f6d5..=0x1f6d7 | 0x1f6eb | 0x1f6ec
        | 0x1f6f4..=0x1f6fc | 0x1f7e0..=0x1f7eb | 0x1f90c..=0x1f93a | 0x1f93c..=0x1f945
        | 0x1f947..=0x1f978 | 0x1f97a..=0x1f9cb | 0x1f9cd..=0x1f9ff | 0x1fa70..=0x1fa74
        | 0x1fa78..=0x1fa7a | 0x1fa80..=0x1fa86 | 0x1fa90..=0x1faa8 | 0x1fab0..=0x1fab6
        | 0x1fac0..=0x1fac2 | 0x1fad0..=0x1fad6
    )
}

/// The square Figma saves for an emoji, in pixels at `size` with y down: 1 em wide, from 0.07 em
/// below the baseline, closed with a line back to its start as Figma writes it.
fn emoji_placeholder(size: f64) -> Vec<ShapeCommand> {
    let bottom = 0.07 * size;
    let top = -0.93 * size;
    vec![
        ShapeCommand::Move { x: 0.0, y: bottom },
        ShapeCommand::Line { x: size, y: bottom },
        ShapeCommand::Line { x: size, y: top },
        ShapeCommand::Line { x: 0.0, y: top },
        ShapeCommand::Line { x: 0.0, y: bottom },
        ShapeCommand::Close,
    ]
}

/// The emoji a glyph starts, when the layout gave it to the emoji metrics font: its code points,
/// with the selector that asks for an emoji's emoji form as Figma saves such a character.
fn saved_emoji(units: &[u16], glyph: &PlacedGlyph) -> Option<(Vec<f64>, usize)> {
    let start = glyph.first_character?;
    if glyph.drawn.as_ref().map(|(family, _)| family.as_str()) != Some(EMOJI_METRICS_FAMILY) {
        return None;
    }
    let end = next_grapheme_boundary(units, start);
    let emoji = String::from_utf16_lossy(&units[start..end.min(units.len())]);
    let mut code_points: Vec<f64> = emoji.chars().map(|c| f64::from(c as u32)).collect();
    if code_points.len() == 1 {
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "an emoji code point is a scalar value"
        )]
        let code = code_points[0] as u32;
        if !is_emoji_presentation(code) {
            code_points.push(f64::from(u32::from(VARIATION_SELECTOR_16)));
        }
    }
    Some((code_points, end))
}

/// One glyph's saved outline: an emoji's placeholder, nothing inside one, a keycap's frame, or
/// its face's outline in pixels at the glyph's size.
fn saved_outline(
    faces: &Faces,
    glyph: &PlacedGlyph,
    emoji: Option<&(Vec<f64>, usize)>,
    inside_emoji: bool,
    keycap: bool,
) -> Option<Vec<ShapeCommand>> {
    if inside_emoji {
        return Some(Vec::new());
    }
    if emoji.is_some() {
        return Some(emoji_placeholder(glyph.font_size));
    }
    if keycap {
        return Some(
            KEYCAP_FRAME
                .iter()
                .map(|command| scaled_command(*command, glyph.font_size))
                .collect(),
        );
    }
    let (family, style) = glyph.drawn.as_ref()?;
    let upem = faces
        .typeface(family, style)?
        .units_per_em()
        .map(f64::from)?;
    let scale = glyph.font_size / upem;
    let commands = glyph_outline(faces, family, style, &glyph.variations, glyph.id)?;
    Some(
        commands
            .iter()
            .filter_map(|command| outline_command(command, scale))
            .collect(),
    )
}

/// One `glyphCommands` command in font units as the blob's command, scaled to pixels with y down:
/// `x = originX + value * scale` and `y = baseline - value * scale`, at their zero origin and
/// baseline, so a zero coordinate keeps the sign the blob's own y flip gives it.
fn outline_command(command: &core_font_host::OutlineCommand, scale: f64) -> Option<ShapeCommand> {
    let at = |x: usize| command.coords.get(x).copied().unwrap_or(0.0);
    let x = |value: f64| 0.0 + value * scale;
    let y = |value: f64| 0.0 - value * scale;
    match command.kind {
        0 => Some(ShapeCommand::Close),
        1 => Some(ShapeCommand::Move {
            x: x(at(0)),
            y: y(at(1)),
        }),
        2 => Some(ShapeCommand::Line {
            x: x(at(0)),
            y: y(at(1)),
        }),
        3 => Some(ShapeCommand::Quad {
            x1: x(at(0)),
            y1: y(at(1)),
            x: x(at(2)),
            y: y(at(3)),
        }),
        4 => Some(ShapeCommand::Cubic {
            x1: x(at(0)),
            y1: y(at(1)),
            x2: x(at(2)),
            y2: y(at(3)),
            x: x(at(4)),
            y: y(at(5)),
        }),
        _ => None,
    }
}

/// `keycapFrame(size)`: the frame's commands at `size`.
fn scaled_command(command: ShapeCommand, size: f64) -> ShapeCommand {
    let v = |value: f64| value * size;
    match command {
        ShapeCommand::Move { x, y } => ShapeCommand::Move { x: v(x), y: v(y) },
        ShapeCommand::Line { x, y } => ShapeCommand::Line { x: v(x), y: v(y) },
        ShapeCommand::Quad { x1, y1, x, y } => ShapeCommand::Quad {
            x1: v(x1),
            y1: v(y1),
            x: v(x),
            y: v(y),
        },
        ShapeCommand::Cubic {
            x1,
            y1,
            x2,
            y2,
            x,
            y,
        } => ShapeCommand::Cubic {
            x1: v(x1),
            y1: v(y1),
            x2: v(x2),
            y2: v(y2),
            x: v(x),
            y: v(y),
        },
        ShapeCommand::Close => ShapeCommand::Close,
    }
}

/// `shapeText(ck, fontProvider, node)`: the text laid out as the renderer draws it, each glyph
/// paired with its face's outline. `None` for text saved glyphs cannot represent: no text, a case
/// change that alters its length, or text laid along a path.
pub fn shape_text(faces: &Faces, host: &FontHost, node: &SceneNode) -> Option<ShapedText> {
    let units: Vec<u16> = node.text.value()?.0.clone();
    if units.is_empty() || node.text_path_data.value().is_some_and(Option::is_some) {
        return None;
    }
    let text = shown_text(node);
    if text.encode_utf16().count() != units.len() {
        return None;
    }
    let options = ParagraphOptions {
        half_leading: true,
        ..ParagraphOptions::default()
    };
    let mut layout = host.layout(node, &options).ok()?;
    let offset_y = text_vertical_offset(node, layout.height());
    let placed = laid_out_glyphs(node, faces, &mut layout, &text, offset_y)?;
    let mut character_offsets: Vec<Option<f64>> = vec![None; units.len()];
    let mut emoji_range = (0usize, 0usize);
    let mut glyphs: Vec<ShapedGlyph> = Vec::with_capacity(placed.len());
    for glyph in &placed {
        let start = glyph.first_character;
        if let Some(start) = start
            && let Some(slot) = character_offsets.get_mut(start)
            && slot.is_none()
        {
            *slot = Some(glyph.x - glyph.line_left);
        }
        let inside_emoji = start.is_some_and(|s| s > emoji_range.0 && s < emoji_range.1);
        let emoji = if inside_emoji {
            None
        } else {
            saved_emoji(&units, glyph)
        };
        if let Some((_, end)) = &emoji
            && let Some(start) = start
        {
            emoji_range = (start, *end);
        }
        let keycap = start.is_some_and(|s| units.get(s).copied() == Some(COMBINING_KEYCAP));
        glyphs.push(ShapedGlyph {
            commands: saved_outline(faces, glyph, emoji.as_ref(), inside_emoji, keycap),
            x: glyph.x,
            y: glyph.y,
            font_size: glyph.font_size,
            first_character: start.map(|s| s as f64),
            advance: glyph.advance,
            emoji_code_points: emoji.map(|(code_points, _)| code_points),
        });
    }
    // Outlines from some runs only would draw the text with characters missing.
    if glyphs.iter().any(|glyph| glyph.commands.is_none()) {
        for glyph in &mut glyphs {
            glyph.commands = None;
        }
    }
    let baselines: Vec<ShapedBaseline> = layout
        .lines()
        .iter()
        .enumerate()
        // Figma saves no baseline for the empty line after a closing line break.
        .filter(|(index, line)| *index == 0 || line.start_index < units.len())
        .map(|(_, line)| ShapedBaseline {
            first_character: line.start_index as f64,
            end_character: line.end_including_newline.min(units.len()) as f64,
            x: line.left,
            y: line.baseline + offset_y,
            width: line.width,
            line_y: line.baseline - line.ascent + offset_y,
            line_height: line.height,
            line_ascent: line.ascent,
        })
        .collect();
    // Characters inside a glyph cluster or without a glyph take the offset of the one before.
    let mut previous = 0.0;
    let logical_index_to_character_offset_map: Vec<f64> = character_offsets
        .into_iter()
        .map(|offset| {
            previous = offset.unwrap_or(previous);
            previous
        })
        .collect();
    Some(ShapedText {
        glyphs,
        baselines,
        logical_index_to_character_offset_map,
    })
}

/// The frame Figma draws a keycap with: Noto Sans Symbols' combining enclosing keycap (U+20E3),
/// in em with y down from the baseline (`text/keycap.ts`, generated from the font there).
const KEYCAP_FRAME: [ShapeCommand; 41] = [
    ShapeCommand::Move { x: -0.335, y: 0.01 },
    ShapeCommand::Quad {
        x1: -0.374,
        y1: 0.01,
        x: -0.398,
        y: -0.0135,
    },
    ShapeCommand::Quad {
        x1: -0.422,
        y1: -0.037,
        x: -0.422,
        y: -0.076,
    },
    ShapeCommand::Line {
        x: -0.422,
        y: -0.746,
    },
    ShapeCommand::Quad {
        x1: -0.422,
        y1: -0.785,
        x: -0.398,
        y: -0.8085,
    },
    ShapeCommand::Quad {
        x1: -0.374,
        y1: -0.832,
        x: -0.335,
        y: -0.832,
    },
    ShapeCommand::Line {
        x: 0.336,
        y: -0.832,
    },
    ShapeCommand::Quad {
        x1: 0.375,
        y1: -0.832,
        x: 0.3985,
        y: -0.8085,
    },
    ShapeCommand::Quad {
        x1: 0.422,
        y1: -0.785,
        x: 0.422,
        y: -0.746,
    },
    ShapeCommand::Line {
        x: 0.422,
        y: -0.076,
    },
    ShapeCommand::Quad {
        x1: 0.422,
        y1: -0.037,
        x: 0.3985,
        y: -0.0135,
    },
    ShapeCommand::Quad {
        x1: 0.375,
        y1: 0.01,
        x: 0.336,
        y: 0.01,
    },
    ShapeCommand::Line { x: -0.335, y: 0.01 },
    ShapeCommand::Close,
    ShapeCommand::Move {
        x: -0.197,
        y: -0.122,
    },
    ShapeCommand::Line {
        x: 0.198,
        y: -0.122,
    },
    ShapeCommand::Quad {
        x1: 0.236,
        y1: -0.122,
        x: 0.251,
        y: -0.137,
    },
    ShapeCommand::Quad {
        x1: 0.266,
        y1: -0.152,
        x: 0.266,
        y: -0.19,
    },
    ShapeCommand::Line {
        x: 0.266,
        y: -0.631,
    },
    ShapeCommand::Quad {
        x1: 0.266,
        y1: -0.669,
        x: 0.251,
        y: -0.6845,
    },
    ShapeCommand::Quad {
        x1: 0.236,
        y1: -0.7,
        x: 0.198,
        y: -0.7,
    },
    ShapeCommand::Line { x: -0.197, y: -0.7 },
    ShapeCommand::Quad {
        x1: -0.234,
        y1: -0.7,
        x: -0.2495,
        y: -0.684,
    },
    ShapeCommand::Quad {
        x1: -0.265,
        y1: -0.668,
        x: -0.265,
        y: -0.631,
    },
    ShapeCommand::Line {
        x: -0.265,
        y: -0.19,
    },
    ShapeCommand::Quad {
        x1: -0.265,
        y1: -0.153,
        x: -0.2495,
        y: -0.1375,
    },
    ShapeCommand::Quad {
        x1: -0.234,
        y1: -0.122,
        x: -0.197,
        y: -0.122,
    },
    ShapeCommand::Close,
    ShapeCommand::Move {
        x: 0.398,
        y: -0.052,
    },
    ShapeCommand::Line {
        x: 0.398,
        y: -0.733,
    },
    ShapeCommand::Quad {
        x1: 0.398,
        y1: -0.765,
        x: 0.3785,
        y: -0.7865,
    },
    ShapeCommand::Quad {
        x1: 0.359,
        y1: -0.808,
        x: 0.327,
        y: -0.808,
    },
    ShapeCommand::Line {
        x: -0.355,
        y: -0.808,
    },
    ShapeCommand::Line {
        x: -0.282,
        y: -0.748,
    },
    ShapeCommand::Line {
        x: 0.247,
        y: -0.748,
    },
    ShapeCommand::Quad {
        x1: 0.27,
        y1: -0.748,
        x: 0.2845,
        y: -0.7405,
    },
    ShapeCommand::Quad {
        x1: 0.299,
        y1: -0.733,
        x: 0.3065,
        y: -0.7175,
    },
    ShapeCommand::Quad {
        x1: 0.314,
        y1: -0.702,
        x: 0.314,
        y: -0.678,
    },
    ShapeCommand::Line {
        x: 0.314,
        y: -0.093,
    },
    ShapeCommand::Line {
        x: 0.398,
        y: -0.052,
    },
    ShapeCommand::Close,
];
