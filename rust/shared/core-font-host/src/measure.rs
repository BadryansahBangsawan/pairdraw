//! `measureTextNode` and the text layout it measures (`canvas/text/index.ts`,
//! `canvas/text/layout/build.ts`): the text laid out as the renderer draws it, at its own width,
//! then capped to the lines a truncating box's height holds.

use scene_graph::types::{Field, NodeType, SceneNode};

use crate::fonts::Faces;
use crate::layout::{BlockLines, LineSource, TextLayout, lines_within_height};
use crate::paragraph::{
    ParagraphOptions, build, layout_width, shown_text, text_font_face, truncate_opts,
};

use core_text::measure::TextSize;

/// `hasTextList` (scene-graph text/paragraphs.ts): whether any paragraph is a list item.
fn has_text_list(node: &SceneNode) -> bool {
    node.text_paragraphs.value().is_some_and(|paragraphs| {
        paragraphs
            .iter()
            .any(|paragraph| paragraph.list_type != scene_graph::types::TextListType::None)
    })
}

/// `needsParagraphLayout`: text laid out one paragraph per native paragraph.
fn needs_paragraph_layout(node: &SceneNode) -> bool {
    has_text_list(node)
        || node.paragraph_spacing.value().copied().unwrap_or(0.0) != 0.0
        || node.paragraph_indent.value().copied().unwrap_or(0.0) != 0.0
        || node.text_paragraphs.value().is_some_and(|paragraphs| {
            paragraphs
                .iter()
                .any(scene_graph::text_paragraphs::has_paragraph_spacing)
        })
}

/// `paragraphLines`: the line heights, and the builder that lays a line out on its own.
pub(crate) fn paragraph_lines(
    node: &SceneNode,
    options: &ParagraphOptions,
    first_line_indent: f64,
) -> Option<BlockLines> {
    // Lines are cut by character index, which the text's case must keep.
    let text_length = node.text.value().map_or(0, |text| text.0.len());
    if shown_text(node).encode_utf16().count() != text_length {
        return None;
    }
    let lead = usize::from(first_line_indent > 0.0);
    let ellipsis = truncate_opts(node).ellipsis;
    let justified = node
        .text_align_horizontal
        .value()
        .is_some_and(|align| align.as_str() == "JUSTIFIED");
    let heights = crate::paragraph::line_height_runs(node, lead);
    let source = if node
        .leading_trim
        .value()
        .is_some_and(|trim| trim.as_str() == "CAP_HEIGHT")
    {
        None
    } else {
        Some(LineSource {
            node: node.clone(),
            options: options.clone(),
            justified,
            ellipsis,
            lead,
            first_line_indent: (first_line_indent > 0.0).then_some(first_line_indent),
        })
    };
    Some(BlockLines { heights, source })
}

/// `createTextLayout`: the text as its blocks when it has lists, paragraph spacing, or a
/// first-line indent, and as one native paragraph otherwise.
fn create_text_layout(
    faces: &Faces,
    node: &SceneNode,
    options: &ParagraphOptions,
) -> Result<TextLayout, String> {
    if needs_paragraph_layout(node) {
        return crate::blocks::build_blocks(faces, node, options);
    }
    let truncation = truncate_opts(node);
    let mut build_options = options.clone();
    if truncation.ellipsis.is_some() {
        build_options.truncation = Some(truncation);
    }
    let paragraph = build(faces, node, &build_options)?;
    let length = shown_text(node).encode_utf16().count();
    Ok(TextLayout::of_paragraph(
        paragraph,
        length,
        paragraph_lines(node, options, 0.0),
    ))
}

/// `truncatesAtMaxWidth`: a one-line-width box that truncates at its max width.
fn truncates_at_max_width(node: &SceneNode) -> bool {
    node.text_truncation
        .value()
        .is_some_and(|truncation| truncation.as_str() == "ENDING")
        && node.max_width.value().copied().flatten().is_some()
}

/// `layoutForNode`: lays the text out at the width it is drawn at.
fn layout_for_node(layout: &mut TextLayout, faces: &Faces, node: &SceneNode) -> Result<(), String> {
    let auto_width = node
        .text_auto_resize
        .value()
        .is_some_and(|mode| mode.as_str() == "WIDTH_AND_HEIGHT");
    if !auto_width {
        return layout.layout(faces, layout_width(node, None));
    }
    let wrap_width = layout_width(node, None);
    if truncates_at_max_width(node) {
        let width = node.width.value().copied().unwrap_or(0.0);
        let width = if width == 0.0 { wrap_width } else { width };
        return layout.layout(faces, width.min(wrap_width));
    }
    layout.layout(faces, wrap_width)?;
    let widest_line = layout.longest_line().ceil();
    let width =
        wrap_width.min((node.width.value().copied().unwrap_or(0.0).max(1.0)).max(widest_line));
    if width != wrap_width {
        layout.layout(faces, width)?;
    }
    Ok(())
}

/// `buildParagraph`: lay a text node out as the renderer draws it, at its own width, capped to
/// the lines its fixed height holds when the box truncates.
pub fn build_paragraph(
    faces: &Faces,
    node: &SceneNode,
    options: &ParagraphOptions,
) -> Result<TextLayout, String> {
    let mut layout = create_text_layout(faces, node, options)?;
    // A box set to truncate clips to the lines its height holds, which is the auto-resize mode a
    // panel offers; an imported text may instead truncate only where `textTruncation` says so.
    let truncating = node
        .text_truncation
        .value()
        .is_some_and(|truncation| truncation.as_str() == "ENDING")
        || node
            .text_auto_resize
            .value()
            .is_some_and(|mode| mode.as_str() == "TRUNCATE");
    let height = node.height.value().copied().unwrap_or(0.0);
    let max_lines = node.max_lines.value().copied().flatten();
    let height_truncation =
        truncating && height > 0.0 && max_lines.is_none_or(|lines| lines <= 0.0);
    layout_for_node(&mut layout, faces, node)?;
    let fitting_lines = height_truncation.then(|| lines_within_height(&layout, height));
    if let Some(fitting_lines) = fitting_lines
        && fitting_lines < layout.lines().len()
    {
        layout.delete();
        let mut truncated = node.clone();
        truncated.max_lines = Field::Value(Some(fitting_lines as f64));
        return build_paragraph(faces, &truncated, options);
    }
    Ok(layout)
}

/// `isNodeFontLoaded` (`packages/core/src/canvas/text/index.ts:65-88`): every face the text asks
/// for is loaded, or was exhausted by font resolution and falls back to another loaded face of the
/// family or to the loaded default regular face (`'substituted'`).
fn faces_ready(faces: &Faces, node: &SceneNode) -> bool {
    let mut families: Vec<(String, String)> = Vec::new();
    let base = text_font_face(node, None);
    families.push(base);
    if let Some(runs) = node.style_runs.value() {
        for run in runs {
            families.push(text_font_face(node, Some(&run.style)));
        }
    }
    let mut exhausted = false;
    for (family, style) in &families {
        if faces
            .family(family)
            .is_some_and(|loaded| loaded.styles.iter().any(|(key, _)| key == style))
        {
            continue;
        }
        if faces.is_face_exhausted(family, style) {
            if faces.family(family).is_some() {
                continue;
            }
            exhausted = true;
            continue;
        }
        return false;
    }
    !exhausted || faces.has_default_regular()
}

/// Whether a laid-out text still waits for the font of a script (`observedGlyphReadiness`): it has
/// a character of one that no loaded face draws. Any other character without a glyph keeps the
/// missing-glyph box, for no font is asked for it.
fn waits_for_script(layout: &mut TextLayout, node: &SceneNode) -> bool {
    let missing: Vec<usize> = layout
        .shaped_lines()
        .iter()
        .flat_map(|line| &line.runs)
        .flat_map(|run| run.glyphs.iter().zip(&run.utf8_starts))
        .filter(|(glyph, _)| **glyph == 0)
        .map(|(_, start)| *start)
        .collect();
    if missing.is_empty() {
        return false;
    }
    let text = shown_text(node);
    missing.iter().any(|start| {
        text.get(*start..)
            .and_then(|rest| rest.chars().next())
            .is_some_and(crate::prepare::awaits_script)
    })
}

/// The text's size as `measureTextNode` gives it, or `None` where the TS keeps the estimate.
pub fn measure_text(
    faces: &Faces,
    node: &SceneNode,
    max_width: Option<f64>,
) -> Result<Option<TextSize>, String> {
    if !matches!(node.type_.value(), Some(NodeType::Text)) {
        return Ok(None);
    }
    if node.text.value().is_none_or(|text| text.0.is_empty()) {
        return Ok(None);
    }
    if !faces_ready(faces, node) {
        return Ok(None);
    }
    let width = layout_width(node, max_width);
    let mut layout = build_paragraph(faces, node, &ParagraphOptions::default())?;
    layout.layout(faces, width)?;
    if waits_for_script(&mut layout, node) {
        return Ok(None);
    }
    Ok(Some(TextSize {
        width: layout.longest_line().ceil(),
        height: layout.height().ceil(),
    }))
}

fn be_u16(bytes: &[u8], offset: usize) -> Option<u16> {
    let slice = bytes.get(offset..offset.checked_add(2)?)?;
    Some(u16::from_be_bytes([slice[0], slice[1]]))
}

fn be_i16(bytes: &[u8], offset: usize) -> Option<i16> {
    let slice = bytes.get(offset..offset.checked_add(2)?)?;
    Some(i16::from_be_bytes([slice[0], slice[1]]))
}

/// `estimateTextSize` -> `measureTextWithFont` (`layout/text-measurement.ts:16-28`,
/// `text/font/glyphs.ts:113-152`): sums unshaped default-instance `hmtx` glyph advances in font
/// units, scales in `f64`, and takes `Math.ceil`. Returns `None` when the requested face is not
/// loaded or its sfnt tables lack metrics.
pub fn measure_text_with_font(
    faces: &Faces,
    node: &SceneNode,
    max_width: Option<f64>,
) -> Option<TextSize> {
    let raw_size = node.font_size.value().copied().unwrap_or(0.0);
    let font_size = if raw_size == 0.0 || raw_size.is_nan() {
        crate::fonts::DEFAULT_FONT_SIZE
    } else {
        raw_size
    };
    let (family, style) = text_font_face(node, None);
    let loaded = faces.family(&family)?;
    let bytes = loaded
        .styles
        .iter()
        .find(|(key, _)| key == &style)
        .map(|(_, data)| data.bytes())?;
    let typeface = loaded
        .typefaces
        .iter()
        .find(|(key, _)| key == &style)
        .map(|(_, face)| face)?;

    let head = crate::variation::table_bytes(bytes, "head")?;
    let upem = be_u16(head, 18)?;
    if upem == 0 {
        return None;
    }
    let hhea = crate::variation::table_bytes(bytes, "hhea")?;
    let (ascender, descender) = if hhea.len() >= 8 {
        (be_i16(hhea, 4)?, be_i16(hhea, 6)?)
    } else {
        (0, 0)
    };
    let num_h_metrics = usize::from(be_u16(hhea, 34)?);
    if num_h_metrics == 0 {
        return None;
    }
    let os2 = crate::variation::table_bytes(bytes, "OS/2");
    let line_gap = os2
        .and_then(|table| (table.len() >= 74).then(|| be_i16(table, 72)).flatten())
        .unwrap_or(0);
    let hmtx = crate::variation::table_bytes(bytes, "hmtx")?;

    let scale = font_size / f64::from(upem);
    let own_line_h = match node.line_height.value() {
        Some(Some(length)) if length.unit.as_str() == "PIXELS" => length.value,
        Some(Some(length)) => crate::paragraph::js_round(length.value / 100.0 * font_size),
        _ => 0.0,
    };
    let line_h = if own_line_h > 0.0 {
        own_line_h
    } else {
        (f64::from(i32::from(ascender) - i32::from(descender) + i32::from(line_gap)) * scale).ceil()
    };

    let text = node
        .text
        .value()
        .map(|s| String::from_utf16_lossy(&s.0))
        .unwrap_or_default();
    let mut units = 0.0_f64;
    for ch in text.chars() {
        let gid = usize::from(typeface.unichar_to_glyph(ch as i32));
        let idx = if gid < num_h_metrics {
            gid
        } else {
            num_h_metrics - 1
        };
        let adv = be_u16(hmtx, idx.checked_mul(4)?)?;
        units += f64::from(adv);
    }
    let single_line_width = units * scale;

    if let Some(max) = max_width
        && max > 0.0
        && single_line_width > max
    {
        let lines = (single_line_width / max).ceil();
        return Some(TextSize {
            width: max,
            height: (lines * line_h).ceil(),
        });
    }
    Some(TextSize {
        width: single_line_width.ceil(),
        height: line_h,
    })
}
