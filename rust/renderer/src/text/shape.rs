//! `canvas/text/shape.ts`'s `shapeText`: the glyphs a text node draws with at its own width, on
//! the process's font host, for the `derivedTextData` a `.fig` write stores in place of saved
//! glyphs, and the `textDecorations` Figma draws its underlines and strikethroughs from.
//!
//! The pieces are the renderer's ports of the same path: `laidOutGlyphs`
//! (`canvas/text/placed.ts`), each glyph's outline in font units (`text/font/glyphs.ts`'s
//! `glyphCommands` through the HarfBuzz shim), the emoji and keycap marks Figma saves as marks
//! of their own, and `textDecorationRects` (`canvas/text/decorations.ts`).

use core_font_host::{
    EMOJI_METRICS_FAMILY, Faces, FontHost, OutlineCommand, ParagraphOptions, TextLayout,
    drawn_face, glyph_outline, shown_text,
};
use core_text::emoji::is_emoji_presentation;
use core_text::graphemes::next_grapheme_boundary;
use fig_graph::export::text::{
    ShapeCommand, ShapedBaseline, ShapedDecoration, ShapedGlyph, ShapedText,
};
use scene_graph::scene::geometry::text_overflow::text_vertical_offset;
use scene_graph::types::SceneNode;

use crate::text::decorations::{
    DecoratedGlyph, Ink, KEYCAP_FRAME, KeycapCommand, has_decoration, text_decoration_rects,
};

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
    /// The face `runOutline` outlines the glyph from: the family chain's first face that maps its
    /// character, or else the first loaded one, so a mark no face covers (U+FE0F) still gets its
    /// fallback's outline, as an empty-character run does in TS.
    face: Option<(String, String)>,
    /// The design axes the drawn face is set at.
    variations: Vec<(String, f64)>,
    /// Whether `characterFace` resolves its character to the emoji metrics font.
    emoji: bool,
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
    let metrics: Vec<(f64, f64, f64)> = layout
        .lines()
        .iter()
        .map(|line| (line.baseline, line.left, line.width))
        .collect();
    if shaped.is_empty() || shaped.len() != metrics.len() {
        return None;
    }
    let utf16 = utf16_by_utf8(text);
    let character_at = |offset: usize| utf16.get(offset).copied().unwrap_or(utf16[text.len()]);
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
                let mapped = text[offset..].chars().next().and_then(|character| {
                    character_face(faces, character, &family, &style, weight, italic)
                });
                let emoji = mapped
                    .as_ref()
                    .is_some_and(|(face, _)| face == EMOJI_METRICS_FAMILY);
                let face = mapped.or_else(|| {
                    paragraph_source_families(faces, &family, &style)
                        .into_iter()
                        .find_map(|candidate| {
                            faces.loaded_face(&candidate, weight, italic, &style)?;
                            let loaded = faces.drawn_style_key(&candidate, weight, italic, &style);
                            Some((candidate, loaded))
                        })
                });
                glyphs.push(PlacedGlyph {
                    id: run.glyphs[index],
                    x,
                    y,
                    font_size: size,
                    first_character: Some(source),
                    advance: next_x - x,
                    line_left: left,
                    face,
                    variations,
                    emoji,
                });
            }
        }
    }
    Some(glyphs)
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
fn saved_emoji(text: &str, units: &[u16], glyph: &PlacedGlyph) -> Option<(Vec<f64>, usize)> {
    let start = glyph.first_character?;
    if !glyph.emoji {
        return None;
    }
    let end = next_grapheme_boundary(text, start);
    let emoji = String::from_utf16_lossy(&units[start..end.min(units.len())]);
    let characters: Vec<char> = emoji.chars().collect();
    let mut code_points: Vec<f64> = characters
        .iter()
        .map(|character| f64::from(u32::from(*character)))
        .collect();
    if let [only] = characters.as_slice()
        && !is_emoji_presentation(*only)
    {
        code_points.push(f64::from(u32::from(VARIATION_SELECTOR_16)));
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
        return Some(keycap_commands(glyph.font_size));
    }
    let (family, style) = glyph.face.as_ref()?;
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

/// `keycapFrame(size)`: the frame's commands at `size`, in pixels with y down.
fn keycap_commands(size: f64) -> Vec<ShapeCommand> {
    let v = |value: f64| value * size;
    KEYCAP_FRAME
        .iter()
        .map(|command| match *command {
            KeycapCommand::Move { x, y } => ShapeCommand::Move { x: v(x), y: v(y) },
            KeycapCommand::Line { x, y } => ShapeCommand::Line { x: v(x), y: v(y) },
            KeycapCommand::Quad { x1, y1, x, y } => ShapeCommand::Quad {
                x1: v(x1),
                y1: v(y1),
                x: v(x),
                y: v(y),
            },
            KeycapCommand::Close => ShapeCommand::Close,
        })
        .collect()
}

/// A shaped glyph's outline in pixels, y down, as `outlineInk` takes it: font-unit commands
/// whose y goes up from the baseline.
fn shaped_ink_command(command: &ShapeCommand) -> OutlineCommand {
    let outline = |kind: u8, count: u8, coords: [f64; 6]| OutlineCommand {
        kind,
        count,
        coords,
    };
    match command {
        ShapeCommand::Close => outline(0, 0, [0.0; 6]),
        ShapeCommand::Move { x, y } => outline(1, 2, [*x, -*y, 0.0, 0.0, 0.0, 0.0]),
        ShapeCommand::Line { x, y } => outline(2, 2, [*x, -*y, 0.0, 0.0, 0.0, 0.0]),
        ShapeCommand::Quad { x1, y1, x, y } => outline(3, 4, [*x1, -*y1, *x, -*y, 0.0, 0.0]),
        ShapeCommand::Cubic {
            x1,
            y1,
            x2,
            y2,
            x,
            y,
        } => outline(4, 6, [*x1, -*y1, *x2, -*y2, *x, -*y]),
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
            saved_emoji(&text, &units, glyph)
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
    // `textDecorations`: Figma draws a shaped text's underlines from these rects, over the
    // outlines the glyphs were just saved with.
    let decorations: Vec<ShapedDecoration> = if has_decoration(node) {
        let decorated: Vec<DecoratedGlyph> = glyphs
            .iter()
            .map(|glyph| DecoratedGlyph {
                x: glyph.x,
                y: glyph.y,
                first_character: glyph.first_character.map(|character| character as usize),
                advance: Some(glyph.advance),
                scale_x: None,
                ink: match &glyph.commands {
                    Some(commands) => {
                        Ink::Shaped(commands.iter().map(shaped_ink_command).collect())
                    }
                    None => Ink::None,
                },
            })
            .collect();
        text_decoration_rects(node, &decorated, faces)
            .into_iter()
            .map(|rect| ShapedDecoration {
                first_character: rect.first_character as f64,
                x: rect.x,
                y: rect.y,
                width: rect.width,
                height: rect.height,
            })
            .collect()
    } else {
        Vec::new()
    };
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
        decorations,
    })
}

#[cfg(test)]
mod tests {
    use super::{Faces, FontHost, shape_text};
    use scene_graph::types::{Field, JsString, NodeType, SceneNode, TextDecoration};

    fn text_node(content: &str) -> SceneNode {
        SceneNode {
            type_: Field::Value(NodeType::Text),
            text: Field::Value(JsString(content.encode_utf16().collect())),
            font_size: Field::Value(32.0),
            width: Field::Value(400.0),
            height: Field::Value(80.0),
            text_decoration: Field::Value(TextDecoration::Underline),
            ..SceneNode::default()
        }
    }

    #[test]
    fn shaped_text_saves_decorations_and_whole_emoji_clusters() {
        let faces = Faces::new().expect("faces");
        let host = FontHost::new().expect("host");
        let underlined = shape_text(&faces, &host, &text_node("Underlined")).expect("shaped");
        assert!(!underlined.glyphs.is_empty());
        assert!(!underlined.decorations.is_empty());
        assert_eq!(underlined.decorations[0].first_character, 0.0);
        // 👍🏽 is U+1F44D U+1F3FD: the modifier is a surrogate pair, so a table over single
        // UTF-16 units ends the cluster after the thumbs up alone.
        let emoji = shape_text(&faces, &host, &text_node("👍🏽")).expect("shaped");
        let points = emoji
            .glyphs
            .iter()
            .find_map(|glyph| glyph.emoji_code_points.as_ref())
            .expect("an emoji glyph");
        assert_eq!(points, &[0x1F44D as f64, 0x1F3FD as f64]);
    }
}
