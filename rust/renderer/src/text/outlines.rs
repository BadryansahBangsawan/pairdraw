//! `canvas/text/outlines.ts`: the glyphs a text layer draws as paths in its own box, through the
//! font host's shaped lines and HarfBuzz's outlines (`core_font_host::glyph_outline`).

use core_font_host::{
    FontHost, OutlineCommand, ParagraphOptions, glyph_outline, shown_text, text_outline_supported,
};
use scene_graph::scene::geometry::text_overflow::text_vertical_offset;
use scene_graph::types::SceneNode;
use skia_safe::{Path, PathBuilder, Point};

use crate::text::placed::laid_out_glyphs;

/// A glyph's outline in the text's box: its commands in font units, the scale its face draws at
/// (`fontSize / upem`, as `glyphCommands` applies it) and where its pen sits.
#[derive(Clone, Debug)]
pub struct TextOutlineGlyph {
    pub commands: Vec<OutlineCommand>,
    pub x: f64,
    pub y: f64,
    pub scale: f64,
}

/// The glyphs the canvas draws, list markers included, when every one has an outline:
/// `shapedOutlines` (`canvas/text/outlines.ts:14`). A text set in a face the host cannot outline
/// has none, and the caller answers `null` as the TS does.
fn shaped_outlines(host: &FontHost, node: &SceneNode) -> Option<Vec<TextOutlineGlyph>> {
    let faces = host.faces();
    if !text_outline_supported(faces, node) {
        return None;
    }
    let options = ParagraphOptions {
        half_leading: true,
        ..ParagraphOptions::default()
    };
    let mut layout = host.layout(node, &options).ok()?;
    let offset_y = text_vertical_offset(node, layout.height());
    let text = shown_text(node);
    let glyphs = laid_out_glyphs(node, faces, &mut layout, &text, offset_y)?;
    let mut outlines = Vec::with_capacity(glyphs.len());
    for glyph in glyphs {
        let commands = glyph_outline(
            faces,
            &glyph.family,
            &glyph.style,
            &glyph.variations,
            glyph.id,
        )?;
        let upem = faces
            .typeface(&glyph.family, &glyph.style)?
            .units_per_em()
            .map(f64::from)?;
        outlines.push(TextOutlineGlyph {
            commands,
            x: glyph.x,
            y: glyph.y,
            scale: glyph.font_size / upem,
        });
    }
    Some(outlines)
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
/// path in the text's box, or `None` when the host cannot outline one.
pub fn text_outline_path(host: &FontHost, node: &SceneNode) -> Option<Path> {
    let glyphs = shaped_outlines(host, node)?;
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
    let glyphs = shaped_outlines(host, node)?;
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
