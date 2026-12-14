//! `canvas/text/decorations.ts`: underlines and strikethroughs over a text's glyphs, and the
//! keycap frames of the text's layout.

use canvas_pure::text::{SavedGlyph, saved_glyph_ink};
use core_font_host::{Faces, text_font_face};
use scene_graph::types::{Color, Fill, SceneNode, StyleRun};
use skia_safe::paint::Style;
use skia_safe::{Canvas, Font, Paint, Path, PathBuilder, Point};

use crate::text::ink::{InkSpan, outline_ink};
use core_font_host::glyph_outline;

/// Figma's Inter metrics for text drawn without its font (`UNLOADED_FONT_METRICS`).
const UNLOADED_FONT_METRICS: FontDecorationMetrics = FontDecorationMetrics {
    underline_top: 0.198_87,
    underline_thickness: 0.068_18,
    strikethrough_top: -0.327_42,
    strikethrough_thickness: 0.068_18,
};

#[derive(Clone, Copy, Debug)]
struct FontDecorationMetrics {
    underline_top: f64,
    underline_thickness: f64,
    strikethrough_top: f64,
    strikethrough_thickness: f64,
}

/// A glyph where it stands, as saved and freshly laid-out glyphs both give it.
#[derive(Clone, Debug)]
pub struct DecoratedGlyph {
    pub x: f64,
    pub y: f64,
    pub first_character: Option<usize>,
    pub advance: Option<f64>,
    pub scale_x: Option<f64>,
    pub ink: Ink,
}

/// Where a decorated glyph's ink comes from: its saved outline, or its font's.
#[derive(Clone, Debug)]
pub enum Ink {
    Saved(usize),
    LaidOut {
        id: u16,
        font_size: f64,
        family: String,
        style: String,
        /// The design axes the face is drawn at, as the paragraph draws it.
        variations: Vec<(String, f64)>,
    },
    /// A shaped outline in pixels with y down, as `outlineInk` takes it: font-unit commands
    /// whose y goes up from the baseline.
    Shaped(Vec<core_font_host::OutlineCommand>),
    None,
}

impl DecoratedGlyph {
    fn ink_span(&self, node: &SceneNode, faces: &Faces, top: f64, bottom: f64) -> Option<InkSpan> {
        match &self.ink {
            Ink::Saved(index) => {
                let glyph = node
                    .derived_text_glyphs
                    .value()
                    .and_then(|glyphs| glyphs.as_deref())?
                    .get(*index)?;
                saved_glyph_ink(
                    &glyph.commands_blob,
                    SavedGlyph {
                        x: glyph.x,
                        y: glyph.y,
                        font_size: glyph.font_size,
                        scale_x: glyph.scale_x.value().copied().unwrap_or(1.0),
                        scale_y: glyph.scale_y.value().copied().unwrap_or(1.0),
                    },
                    top,
                    bottom,
                )
            }
            Ink::LaidOut {
                id,
                font_size,
                family,
                style,
                variations,
            } => {
                let upem = f64::from(faces.typeface(family, style)?.units_per_em()?);
                let commands = glyph_outline(faces, family, style, variations, *id)?;
                outline_ink(&commands, *font_size / upem, self.x, self.y, top, bottom)
            }
            Ink::Shaped(commands) => outline_ink(commands, 1.0, self.x, self.y, top, bottom),
            Ink::None => None,
        }
    }
}

/// Decorated characters on one line: its baseline, their extent, and the glyphs drawing them.
struct LineSpan<'a> {
    baseline: f64,
    x1: f64,
    x2: f64,
    glyphs: Vec<(&'a DecoratedGlyph, f64)>,
}

/// One underline or strikethrough on one line, as Figma saves it.
#[derive(Clone, Debug)]
pub struct TextDecorationRect {
    /// The first character the rect decorates, whose style a `.fig` write records it under.
    pub first_character: usize,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub style: String,
    pub fills: Vec<Fill>,
}

/// A character's style, the text's own with its run's overrides over it.
#[derive(Clone, Debug)]
struct CharacterStyle {
    family: String,
    style_key: String,
    weight: f64,
    italic: bool,
    size: f64,
    decoration: String,
    decoration_style: String,
    thickness: Option<f64>,
    underline_offset: Option<f64>,
    skip_ink: bool,
    decoration_fills: Vec<Fill>,
    fills: Vec<Fill>,
}

fn fills_of(field: &scene_graph::types::Field<Vec<Fill>>) -> Vec<Fill> {
    field.value().cloned().unwrap_or_default()
}

fn node_text_units(node: &SceneNode) -> &[u16] {
    node.text.value().map_or(&[], |text| text.0.as_slice())
}

fn text_color(units: &[u16], index: usize) -> Option<u16> {
    units.get(index).copied()
}

fn strings(units: &[u16]) -> String {
    String::from_utf16_lossy(units)
}

fn base_style(node: &SceneNode) -> CharacterStyle {
    let (family, style_key) = text_font_face(node, None);
    CharacterStyle {
        family,
        style_key,
        weight: node.font_weight.value().copied().unwrap_or(400.0),
        italic: node.italic.value().copied().unwrap_or(false),
        size: node
            .font_size
            .value()
            .copied()
            .filter(|size| *size != 0.0)
            .unwrap_or(14.0),
        decoration: node
            .text_decoration
            .value()
            .map_or_else(|| "NONE".to_owned(), |value| value.as_str().to_owned()),
        decoration_style: node
            .text_decoration_style
            .value()
            .map_or_else(|| "SOLID".to_owned(), |value| value.as_str().to_owned()),
        thickness: node.text_decoration_thickness.value().copied().flatten(),
        underline_offset: node.text_underline_offset.value().copied().flatten(),
        skip_ink: node
            .text_decoration_skip_ink
            .value()
            .copied()
            .unwrap_or(false),
        decoration_fills: fills_of(&node.text_decoration_fills),
        fills: fills_of(&node.fills),
    }
}

fn apply_run(style: &mut CharacterStyle, node: &SceneNode, run: &StyleRun) {
    let (family, style_key) = text_font_face(node, Some(&run.style));
    style.family = family;
    style.style_key = style_key;
    if let Some(weight) = run.style.font_weight.value().copied().filter(|w| *w != 0.0) {
        style.weight = weight;
    }
    if let Some(italic) = run.style.italic.value().copied() {
        style.italic = italic;
    }
    if let Some(size) = run.style.font_size.value().copied().filter(|s| *s != 0.0) {
        style.size = size;
    }
    if let Some(decoration) = run.style.text_decoration.value() {
        style.decoration = decoration.as_str().to_owned();
    }
    if let Some(decoration_style) = run.style.text_decoration_style.value() {
        style.decoration_style = decoration_style.as_str().to_owned();
    }
    if let Some(thickness) = run.style.text_decoration_thickness.value().copied() {
        style.thickness = thickness;
    }
    if let Some(offset) = run.style.text_underline_offset.value().copied() {
        style.underline_offset = offset;
    }
    if let Some(skip) = run.style.text_decoration_skip_ink.value().copied() {
        style.skip_ink = skip;
    }
    if let Some(fills) = run.style.text_decoration_fills.value() {
        style.decoration_fills = fills.clone();
    }
    if let Some(fills) = run.style.fills.value() {
        style.fills = fills.clone();
    }
}

/// `characterStyles(node, start, end)`: every character's style, the text's own with its runs
/// over it.
fn character_styles(node: &SceneNode, start: usize, end: usize) -> Vec<CharacterStyle> {
    let base = base_style(node);
    let mut styles = vec![base; end.saturating_sub(start)];
    if let Some(runs) = node.style_runs.value() {
        for run in runs {
            let from = start.max(run.start.max(0.0) as usize);
            let to = end.min((run.start + run.length).max(0.0) as usize);
            for index in from..to {
                if let Some(style) = styles.get_mut(index - start) {
                    apply_run(style, node, run);
                }
            }
        }
    }
    styles
}

/// `hasDecoration(node)`: whether any character is underlined or struck through.
pub fn has_decoration(node: &SceneNode) -> bool {
    node.text_decoration
        .value()
        .is_some_and(|value| value.as_str() != "NONE")
        || node.style_runs.value().is_some_and(|runs| {
            runs.iter().any(|run| {
                run.style
                    .text_decoration
                    .value()
                    .is_some_and(|value| value.as_str() != "NONE")
            })
        })
}

fn color_eq(a: &Color, b: &Color) -> bool {
    a.r == b.r && a.g == b.g && a.b == b.b && a.a == b.a
}

fn fill_eq(a: &Fill, b: &Fill) -> bool {
    a.type_.as_str() == b.type_.as_str()
        && a.visible == b.visible
        && a.opacity == b.opacity
        && color_eq(&a.color, &b.color)
}

fn fills_eq(a: &[Fill], b: &[Fill]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(a, b)| fill_eq(a, b))
}

fn same_decoration(a: &CharacterStyle, b: &CharacterStyle) -> bool {
    a.decoration == b.decoration
        && a.decoration_style == b.decoration_style
        && a.thickness == b.thickness
        && a.underline_offset == b.underline_offset
        && a.family == b.family
        && a.weight == b.weight
        && a.italic == b.italic
        && a.size == b.size
        && fills_eq(&a.decoration_fills, &b.decoration_fills)
        && fills_eq(&a.fills, &b.fills)
}

/// A glyph's advance; one saved without it reaches the next glyph on its line.
fn glyph_advance(glyph: &DecoratedGlyph, next: Option<&DecoratedGlyph>) -> f64 {
    if let Some(advance) = glyph.advance {
        return advance * glyph.scale_x.unwrap_or(1.0);
    }
    match next {
        Some(next) if next.y == glyph.y => next.x - glyph.x,
        _ => 0.0,
    }
}

/// Where the glyphs drawing `text[start, end)` sit, one span per line.
fn line_spans<'a>(
    glyphs: &'a [DecoratedGlyph],
    by_character: &std::collections::HashMap<usize, Vec<usize>>,
    start: usize,
    end: usize,
) -> Vec<LineSpan<'a>> {
    let mut lines: Vec<LineSpan<'a>> = Vec::new();
    for character in start..end {
        let Some(indices) = by_character.get(&character) else {
            continue;
        };
        for &index in indices {
            let glyph = &glyphs[index];
            let advance = glyph_advance(glyph, glyphs.get(index + 1));
            match lines.iter_mut().find(|line| line.baseline == glyph.y) {
                Some(line) => {
                    line.x1 = line.x1.min(glyph.x);
                    line.x2 = line.x2.max(glyph.x + advance);
                    line.glyphs.push((glyph, advance));
                }
                None => lines.push(LineSpan {
                    baseline: glyph.y,
                    x1: glyph.x,
                    x2: glyph.x + advance,
                    glyphs: vec![(glyph, advance)],
                }),
            }
        }
    }
    lines
}

/// Where an underline breaks for descenders, as Figma skips ink.
fn ink_gaps(
    line: &LineSpan<'_>,
    node: &SceneNode,
    faces: &Faces,
    top: f64,
    height: f64,
    pad: f64,
) -> Vec<InkSpan> {
    let band_top = line.baseline + top;
    let mut gaps: Vec<InkSpan> = Vec::new();
    for (glyph, advance) in &line.glyphs {
        let Some((left, right)) = glyph.ink_span(node, faces, band_top, band_top + height) else {
            continue;
        };
        let left = left.max(glyph.x);
        let right = right.min(glyph.x + advance);
        if right >= left {
            gaps.push((left - pad, right + pad));
        }
    }
    gaps.sort_by(|a, b| a.0.total_cmp(&b.0));
    gaps
}

/// The parts of `[x1, x2]` outside every gap, but for pieces narrower than `min_width`.
fn without_gaps(x1: f64, x2: f64, gaps: &[InkSpan], min_width: f64) -> Vec<InkSpan> {
    let mut parts: Vec<InkSpan> = Vec::new();
    let mut from = x1;
    for &(left, right) in gaps {
        if left > from {
            parts.push((from, left.min(x2)));
        }
        from = from.max(right);
        if from >= x2 {
            break;
        }
    }
    if from < x2 {
        parts.push((from, x2));
    }
    if gaps.is_empty() {
        return parts;
    }
    parts
        .into_iter()
        .filter(|(left, right)| right - left >= min_width)
        .collect()
}

fn decoration_metrics(faces: &Faces, family: &str, style_key: &str) -> FontDecorationMetrics {
    let Some(typeface) = faces.typeface(family, style_key) else {
        return UNLOADED_FONT_METRICS;
    };
    let Some(upem) = typeface.units_per_em() else {
        return UNLOADED_FONT_METRICS;
    };
    let upem = f64::from(upem);
    let font = Font::new(typeface, Some(upem as f32));
    let (_, metrics) = font.metrics();
    let underline_position = metrics.underline_position();
    let underline_thickness = metrics.underline_thickness();
    let strikeout_position = metrics.strikeout_position();
    let strikeout_thickness = metrics.strikeout_thickness();
    let (
        Some(underline_position),
        Some(underline_thickness),
        Some(strikeout_position),
        Some(strikeout_thickness),
    ) = (
        underline_position,
        underline_thickness,
        strikeout_position,
        strikeout_thickness,
    )
    else {
        return UNLOADED_FONT_METRICS;
    };
    if underline_thickness == 0.0 || strikeout_thickness == 0.0 {
        return UNLOADED_FONT_METRICS;
    }
    // Skia's metrics measure the line's position with the sign HarfBuzz's offsets invert: its
    // underline sits above the baseline and its strikeout below, where HarfBuzz gives
    // `underlineTop = thickness / 2 - offset` and `strikethroughTop = -offset` downward.
    FontDecorationMetrics {
        underline_top: (f64::from(underline_thickness) / 2.0 + f64::from(underline_position))
            / upem,
        underline_thickness: f64::from(underline_thickness) / upem,
        strikethrough_top: f64::from(strikeout_position) / upem,
        strikethrough_thickness: f64::from(strikeout_thickness) / upem,
    }
}

fn decoration_rects(
    style: &CharacterStyle,
    first_character: usize,
    faces: &Faces,
    node: &SceneNode,
    lines: &[LineSpan<'_>],
) -> Vec<TextDecorationRect> {
    let metrics = decoration_metrics(faces, &style.family, &style.style_key);
    let size = style.size;
    let underline = style.decoration == "UNDERLINE";
    let top = if underline {
        style
            .underline_offset
            .unwrap_or(metrics.underline_top * size)
    } else {
        metrics.strikethrough_top * size
    };
    let height = if underline {
        style
            .thickness
            .unwrap_or(metrics.underline_thickness * size)
    } else {
        metrics.strikethrough_thickness * size
    };
    let fills = if style.decoration_fills.is_empty() {
        style.fills.clone()
    } else {
        style.decoration_fills.clone()
    };
    let skip_ink = underline && style.skip_ink;
    let solid = !underline || style.decoration_style == "SOLID";
    let pad = if solid { height } else { height * 0.6 };
    let min_width = if solid { height } else { 0.0 };
    let mut rects = Vec::new();
    for line in lines {
        let gaps = if skip_ink {
            ink_gaps(line, node, faces, top, height, pad)
        } else {
            Vec::new()
        };
        for (x1, x2) in without_gaps(line.x1, line.x2, &gaps, min_width) {
            rects.push(TextDecorationRect {
                first_character,
                x: x1,
                y: core_font_host::js_round(line.baseline) + top,
                width: x2 - x1,
                height,
                style: if underline {
                    style.decoration_style.clone()
                } else {
                    "SOLID".to_owned()
                },
                fills: fills.clone(),
            });
        }
    }
    rects
}

/// `textDecorationRects(node, glyphs)`: the underlines and strikethroughs of a text over its
/// glyphs, one per line for each run of characters decorated alike.
pub fn text_decoration_rects(
    node: &SceneNode,
    glyphs: &[DecoratedGlyph],
    faces: &Faces,
) -> Vec<TextDecorationRect> {
    if !has_decoration(node) {
        return Vec::new();
    }
    let units = node_text_units(node);
    if units.is_empty() {
        return Vec::new();
    }
    let styles = character_styles(node, 0, units.len());
    let mut by_character: std::collections::HashMap<usize, Vec<usize>> =
        std::collections::HashMap::new();
    for (index, glyph) in glyphs.iter().enumerate() {
        let Some(character) = glyph.first_character else {
            continue;
        };
        by_character.entry(character).or_default().push(index);
    }
    let mut rects = Vec::new();
    let mut start = 0usize;
    while start < units.len() {
        let style = &styles[start];
        if style.decoration == "NONE" || text_color(units, start) == Some(b'\n' as u16) {
            start += 1;
            continue;
        }
        let mut end = start + 1;
        while end < units.len()
            && text_color(units, end) != Some(b'\n' as u16)
            && same_decoration(&styles[end], style)
        {
            end += 1;
        }
        let lines = line_spans(glyphs, &by_character, start, end);
        rects.extend(decoration_rects(style, start, faces, node, &lines));
        start = end;
    }
    let _ = strings(units);
    rects
}

fn solid_color(fills: &[Fill]) -> Option<&Fill> {
    fills
        .iter()
        .find(|fill| fill.visible && fill.type_.as_str() == "SOLID")
}

fn draw_dots(canvas: &Canvas, rect: &TextDecorationRect, paint: &Paint) {
    let radius = rect.height / 2.0;
    let y = rect.y + radius;
    let mut x = rect.x + radius;
    while x <= rect.x + rect.width - radius {
        canvas.draw_circle(Point::new(x as f32, y as f32), radius as f32, paint);
        x += rect.height * 2.0;
    }
}

fn draw_wave(canvas: &Canvas, rect: &TextDecorationRect, paint: &mut Paint) {
    let amplitude = rect.height / 2.0;
    let period = rect.height * 3.5;
    let y = rect.y + rect.height / 2.0;
    let step = (period / 32.0).max(0.25);
    let mut path = PathBuilder::new();
    path.move_to(Point::new(rect.x as f32, (y + amplitude) as f32));
    let mut x = rect.x + step;
    while x < rect.x + rect.width {
        path.line_to(Point::new(
            x as f32,
            (y + amplitude * (((x - rect.x) / period) * std::f64::consts::PI * 2.0).cos()) as f32,
        ));
        x += step;
    }
    let end = rect.x + rect.width;
    path.line_to(Point::new(
        end as f32,
        (y + amplitude * (((end - rect.x) / period) * std::f64::consts::PI * 2.0).cos()) as f32,
    ));
    let wave = path.detach();
    paint.set_style(Style::Stroke);
    paint.set_stroke_width((rect.height * 2.0 / 3.0) as f32);
    canvas.draw_path(&wave, paint);
}

/// `drawTextDecorations(ck, canvas, rects, textPaint)`: decorations in their own paints, or in
/// `text_paint` where the text's has no colour.
pub fn draw_text_decorations(
    canvas: &Canvas,
    rects: &[TextDecorationRect],
    text_paint: &Paint,
    document_color_space: crate::colors::ColorProfile,
) {
    for rect in rects {
        let fill = solid_color(&rect.fills);
        let mut paint = text_paint.clone();
        paint.set_anti_alias(true);
        paint.set_style(Style::Fill);
        if let Some(fill) = fill {
            let color = crate::colors::to_extended_srgb(&fill.color, document_color_space);
            paint.set_shader(None);
            paint.set_color4f(
                skia_safe::Color4f::new(
                    color.r as f32,
                    color.g as f32,
                    color.b as f32,
                    (color.a * fill.opacity) as f32,
                ),
                None,
            );
        }
        if rect.style == "DOTTED" {
            draw_dots(canvas, rect, &paint);
        } else if rect.style == "WAVY" {
            draw_wave(canvas, rect, &mut paint);
        } else {
            canvas.draw_rect(
                skia_safe::Rect::new(
                    rect.x as f32,
                    rect.y as f32,
                    (rect.x + rect.width) as f32,
                    (rect.y + rect.height) as f32,
                ),
                &paint,
            );
        }
    }
}

/// The keycap frame in pixels at `size`, y down from the baseline, centred on the pen.
pub fn keycap_frame(size: f64) -> Path {
    let mut path = PathBuilder::new();
    for command in KEYCAP_FRAME {
        let x = |value: f64| (value * size) as f32;
        match command {
            KeycapCommand::Move { x: cx, y: cy } => {
                path.move_to(Point::new(x(*cx), x(*cy)));
            }
            KeycapCommand::Line { x: cx, y: cy } => {
                path.line_to(Point::new(x(*cx), x(*cy)));
            }
            KeycapCommand::Quad {
                x1,
                y1,
                x: cx,
                y: cy,
            } => {
                path.quad_to(Point::new(x(*x1), x(*y1)), Point::new(x(*cx), x(*cy)));
            }
            KeycapCommand::Close => {
                path.close();
            }
        }
    }
    path.detach()
}

/// `drawKeycapFrame(ck, canvas, x, y, size, paint)`.
pub fn draw_keycap_frame(canvas: &Canvas, x: f64, y: f64, size: f64, paint: &Paint) {
    let frame = keycap_frame(size);
    let placed = frame.make_transform(&skia_safe::Matrix::translate((x as f32, y as f32)));
    canvas.draw_path(&placed, paint);
}

/// The combining enclosing keycap, which draws a frame around the character before it.
pub const COMBINING_KEYCAP: u16 = 0x20e3;

pub enum KeycapCommand {
    Move { x: f64, y: f64 },
    Line { x: f64, y: f64 },
    Quad { x1: f64, y1: f64, x: f64, y: f64 },
    Close,
}

pub const KEYCAP_FRAME: &[KeycapCommand] = &[
    KeycapCommand::Move { x: -0.335, y: 0.01 },
    KeycapCommand::Quad {
        x1: -0.374,
        y1: 0.01,
        x: -0.398,
        y: -0.0135,
    },
    KeycapCommand::Quad {
        x1: -0.422,
        y1: -0.037,
        x: -0.422,
        y: -0.076,
    },
    KeycapCommand::Line {
        x: -0.422,
        y: -0.746,
    },
    KeycapCommand::Quad {
        x1: -0.422,
        y1: -0.785,
        x: -0.398,
        y: -0.8085,
    },
    KeycapCommand::Quad {
        x1: -0.374,
        y1: -0.832,
        x: -0.335,
        y: -0.832,
    },
    KeycapCommand::Line {
        x: 0.336,
        y: -0.832,
    },
    KeycapCommand::Quad {
        x1: 0.375,
        y1: -0.832,
        x: 0.3985,
        y: -0.8085,
    },
    KeycapCommand::Quad {
        x1: 0.422,
        y1: -0.785,
        x: 0.422,
        y: -0.746,
    },
    KeycapCommand::Line {
        x: 0.422,
        y: -0.076,
    },
    KeycapCommand::Quad {
        x1: 0.422,
        y1: -0.037,
        x: 0.3985,
        y: -0.0135,
    },
    KeycapCommand::Quad {
        x1: 0.375,
        y1: 0.01,
        x: 0.336,
        y: 0.01,
    },
    KeycapCommand::Line { x: -0.335, y: 0.01 },
    KeycapCommand::Close,
    KeycapCommand::Move {
        x: -0.197,
        y: -0.122,
    },
    KeycapCommand::Line {
        x: 0.198,
        y: -0.122,
    },
    KeycapCommand::Quad {
        x1: 0.236,
        y1: -0.122,
        x: 0.251,
        y: -0.137,
    },
    KeycapCommand::Quad {
        x1: 0.266,
        y1: -0.152,
        x: 0.266,
        y: -0.19,
    },
    KeycapCommand::Line {
        x: 0.266,
        y: -0.631,
    },
    KeycapCommand::Quad {
        x1: 0.266,
        y1: -0.669,
        x: 0.251,
        y: -0.6845,
    },
    KeycapCommand::Quad {
        x1: 0.236,
        y1: -0.7,
        x: 0.198,
        y: -0.7,
    },
    KeycapCommand::Line { x: -0.197, y: -0.7 },
    KeycapCommand::Quad {
        x1: -0.234,
        y1: -0.7,
        x: -0.2495,
        y: -0.684,
    },
    KeycapCommand::Quad {
        x1: -0.265,
        y1: -0.668,
        x: -0.265,
        y: -0.631,
    },
    KeycapCommand::Line {
        x: -0.265,
        y: -0.19,
    },
    KeycapCommand::Quad {
        x1: -0.265,
        y1: -0.153,
        x: -0.2495,
        y: -0.1375,
    },
    KeycapCommand::Quad {
        x1: -0.234,
        y1: -0.122,
        x: -0.197,
        y: -0.122,
    },
    KeycapCommand::Close,
    KeycapCommand::Move {
        x: 0.398,
        y: -0.052,
    },
    KeycapCommand::Line {
        x: 0.398,
        y: -0.733,
    },
    KeycapCommand::Quad {
        x1: 0.398,
        y1: -0.765,
        x: 0.3785,
        y: -0.7865,
    },
    KeycapCommand::Quad {
        x1: 0.359,
        y1: -0.808,
        x: 0.327,
        y: -0.808,
    },
    KeycapCommand::Line {
        x: -0.355,
        y: -0.808,
    },
    KeycapCommand::Line {
        x: -0.282,
        y: -0.748,
    },
    KeycapCommand::Line {
        x: 0.247,
        y: -0.748,
    },
    KeycapCommand::Quad {
        x1: 0.27,
        y1: -0.748,
        x: 0.2845,
        y: -0.7405,
    },
    KeycapCommand::Quad {
        x1: 0.299,
        y1: -0.733,
        x: 0.3065,
        y: -0.7175,
    },
    KeycapCommand::Quad {
        x1: 0.314,
        y1: -0.702,
        x: 0.314,
        y: -0.678,
    },
    KeycapCommand::Line {
        x: 0.314,
        y: -0.093,
    },
    KeycapCommand::Line {
        x: 0.398,
        y: -0.052,
    },
    KeycapCommand::Close,
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_keycap_frame_spans_its_quarter_em_box() {
        let frame = keycap_frame(20.0);
        let bounds = frame.bounds();
        assert!((f64::from(bounds.left) + 8.44).abs() < 1e-3, "{bounds:?}");
        assert!((f64::from(bounds.right) - 8.44).abs() < 1e-3, "{bounds:?}");
        assert!((f64::from(bounds.top) + 16.64).abs() < 1e-3, "{bounds:?}");
        assert!((f64::from(bounds.bottom) - 0.2).abs() < 1e-3, "{bounds:?}");
    }

    #[test]
    fn gaps_leave_the_parts_outside_them() {
        assert_eq!(
            without_gaps(0.0, 10.0, &[(2.0, 4.0)], 0.0),
            vec![(0.0, 2.0), (4.0, 10.0)]
        );
        // Overlapping gaps run on from the furthest end.
        assert_eq!(
            without_gaps(0.0, 10.0, &[(2.0, 5.0), (4.0, 7.0)], 0.0),
            vec![(0.0, 2.0), (7.0, 10.0)]
        );
    }

    #[test]
    fn a_solid_underline_drops_slivers_narrower_than_its_height() {
        assert_eq!(
            without_gaps(0.0, 10.0, &[(1.2, 3.5)], 2.0),
            vec![(3.5, 10.0)],
            "a 1.2-unit sliver before the gap is narrower than the height"
        );
        assert_eq!(
            without_gaps(0.0, 10.0, &[(1.2, 3.5)], 0.0),
            vec![(0.0, 1.2), (3.5, 10.0)]
        );
    }

    #[test]
    fn inter_decorations_sit_where_the_font_puts_them() {
        let host = core_font_host::FontHost::new().expect("the bundled fonts read");
        let metrics = decoration_metrics(host.faces(), "Inter", "Regular");
        assert!(
            metrics.underline_top > 0.0 && metrics.underline_top < 0.3,
            "an underline sits below the baseline: {metrics:?}"
        );
        assert!(
            metrics.strikethrough_top < 0.0,
            "a strikethrough crosses above it: {metrics:?}"
        );
    }
}
