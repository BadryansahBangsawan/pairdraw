//! `canvas/text/outlines.ts`: the glyphs a text layer draws as paths in its own box, through the
//! font host's shaped lines and HarfBuzz's outlines (`core_font_host::glyph_outline`), falling
//! back to `text_node_to_outline_layout` for path text and text a shaped paragraph cannot outline.

pub use core_font_host::TextOutlineGlyph;
use core_font_host::{
    FontHost, OutlineCommand, ParagraphOptions, shown_text, text_node_to_outline_layout,
    text_outline_supported,
};
use scene_graph::scene::geometry::text_overflow::text_vertical_offset;
use scene_graph::types::SceneNode;
use skia_safe::{Path, PathBuilder, Point};

use crate::text::placed::{laid_out_glyphs, source_outline, source_units_per_em};

/// `canShape(node, text)` (`canvas/text/shape.ts:31`): case changes that alter UTF-16 length move
/// glyphs off the characters they came from, and path text is placed along its path, so both skip
/// paragraph shaping and take the `textNodeToOutlineLayout` fallback.
fn can_shape(node: &SceneNode, text: &str) -> bool {
    let raw_len = node.text.value().map_or(0, |value| value.0.len());
    let has_text_path = node
        .text_path_data
        .value()
        .and_then(Option::as_ref)
        .is_some();
    raw_len > 0 && text.encode_utf16().count() == raw_len && !has_text_path
}

/// The glyphs the canvas draws, list markers included, when every one has an outline:
/// `shapedOutlines` (`canvas/text/outlines.ts:14`). A text set in a face the host cannot outline,
/// path text, or text whose case transform changes its length has none, and the caller falls back
/// to `text_node_to_outline_layout` as the TS does.
fn shaped_outlines(host: &FontHost, node: &SceneNode) -> Option<Vec<TextOutlineGlyph>> {
    let faces = host.faces();
    if !text_outline_supported(faces, node) {
        return None;
    }
    let text = shown_text(node);
    if !can_shape(node, &text) {
        return None;
    }
    let options = ParagraphOptions {
        half_leading: true,
        ..ParagraphOptions::default()
    };
    let mut layout = host.layout(node, &options).ok()?;
    let offset_y = text_vertical_offset(node, layout.height());
    let glyphs = laid_out_glyphs(node, faces, &mut layout, &text, offset_y)?;
    let mut outlines = Vec::with_capacity(glyphs.len());
    for glyph in glyphs {
        outlines.push(outlined_glyph(faces, &glyph)?);
    }
    Some(outlines)
}

/// One laid-out glyph's outline, when a font confirmed its source.
fn outlined_glyph(
    faces: &core_font_host::Faces,
    glyph: &crate::text::placed::LaidOutGlyph,
) -> Option<TextOutlineGlyph> {
    let source = glyph.source.as_ref()?;
    let commands = source_outline(faces, source, glyph.id)?;
    let upem = source_units_per_em(faces, source)?;
    Some(TextOutlineGlyph {
        commands,
        x: glyph.x,
        y: glyph.y,
        scale: glyph.font_size / upem,
    })
}

/// `appendOutlineCommand` (`canvas/text/outline-path.ts:4`): one command of a glyph, in font
/// units, offset into the text's box.
fn append_outline_command(
    path: &mut PathBuilder,
    glyph: &TextOutlineGlyph,
    command: &OutlineCommand,
) {
    let coord = |index: usize| command.coords.get(index).copied().unwrap_or(0.0);
    // `glyphCommands` scales each font unit by `fontSize / upem` and flips y, then the pen's
    // place offsets the glyph into the text's box.
    let at = |index: usize| {
        Point::new(
            (glyph.x + coord(index) * glyph.scale) as f32,
            (glyph.y - coord(index + 1) * glyph.scale) as f32,
        )
    };
    match command.kind {
        0 => {
            path.close();
        }
        1 => {
            path.move_to(at(0));
        }
        2 => {
            path.line_to(at(0));
        }
        3 => {
            path.quad_to(at(0), at(2));
        }
        4 => {
            path.cubic_to(at(0), at(2), at(4));
        }
        _ => {}
    }
}

/// `textNodeToOutlinePath(r, node)` (`canvas/text/outlines.ts:47`): every glyph's outline as one
/// path in the text's box, or `None` when neither paragraph shaping nor the layout fallback can
/// outline it.
pub fn text_outline_path(host: &FontHost, node: &SceneNode) -> Option<Path> {
    let glyphs = shaped_outlines(host, node)
        .or_else(|| text_node_to_outline_layout(host.faces(), node).map(|layout| layout.glyphs))?;
    let mut path = PathBuilder::default();
    for glyph in &glyphs {
        for command in &glyph.commands {
            append_outline_command(&mut path, glyph, command);
        }
    }
    Some(path.detach())
}

/// `textGlyphPaths(r, node)` (`canvas/text/outlines.ts:34`): each glyph the text draws as a path
/// of its own, in the text's box; empty paths are left out.
pub fn text_glyph_paths(host: &FontHost, node: &SceneNode) -> Option<Vec<Path>> {
    let glyphs = shaped_outlines(host, node)
        .or_else(|| text_node_to_outline_layout(host.faces(), node).map(|layout| layout.glyphs))?;
    let mut paths = Vec::new();
    for glyph in &glyphs {
        let mut builder = PathBuilder::default();
        for command in &glyph.commands {
            append_outline_command(&mut builder, glyph, command);
        }
        let path = builder.detach();
        if !path.is_empty() {
            paths.push(path);
        }
    }
    Some(paths)
}

#[cfg(test)]
mod tests {
    use super::outlined_glyph;
    use crate::text::placed::LaidOutGlyph;
    use core_font_host::Faces;

    #[test]
    fn a_glyph_without_a_source_has_no_outline() {
        let faces = Faces::new().expect("faces");
        let glyph = LaidOutGlyph {
            id: 1,
            x: 0.0,
            y: 0.0,
            font_size: 12.0,
            first_character: Some(0),
            advance: 5.0,
            line_left: 0.0,
            source: None,
        };
        assert!(outlined_glyph(&faces, &glyph).is_none());
    }
}
