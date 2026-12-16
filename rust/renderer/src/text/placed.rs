//! `canvas/text/placed.ts`: the glyphs a laid-out paragraph draws, where it draws them.

use std::collections::{BTreeMap, BTreeSet};

use canvas_pure::text::{laid_out_text, paragraph_source_families, utf16_indices_by_utf8};
use core_font_host::{
    DEFAULT_FONT_FAMILY, Faces, ShapedRun, TextLayout, drawn_variations, shape_segment,
    text_font_face, text_length_pixels,
};
use scene_graph::types::{
    Field, FontVariation, JsString, SceneNode, StyleRun, TextLength, TextLengthUnit,
};

/// The ellipsis that ends text cut short (`text/ellipsis.ts`).
const ELLIPSIS: char = '\u{2026}';

/// One outline source: the face a glyph's outline comes from and the axes it is drawn at.
#[derive(Clone, Debug, PartialEq)]
pub struct SourceFace {
    pub family: String,
    pub style: String,
    pub variations: Vec<(String, f64)>,
}

/// A glyph of laid-out text where the renderer draws it, with the face its outline comes from.
#[derive(Clone, Debug)]
pub struct LaidOutGlyph {
    /// The glyph ID the shaper chose.
    pub id: u16,
    pub x: f64,
    /// The baseline of its line.
    pub y: f64,
    pub font_size: f64,
    /// The character it draws, left out for a list marker and for a truncation ellipsis.
    pub first_character: Option<usize>,
    pub advance: f64,
    /// Where its line starts.
    pub line_left: f64,
    /// The font the glyph's outline comes from, or `None` when no font confirmed it.
    pub source: Option<SourceFace>,
    /// The family of the face the paragraph draws the character in, and the style key that face
    /// is loaded under, as `fontAt` resolves them from the character it draws.
    pub family: String,
    pub style: String,
    /// The design axes the face is drawn at (`drawnFontVariations`).
    pub variations: Vec<(String, f64)>,
}

/// The font a character asks for, and the face the paragraph draws it in (`fontAt`).
#[derive(Clone, Debug)]
struct FontAt {
    family: String,
    variations: Vec<(String, f64)>,
    drawn_weight: f64,
    drawn_italic: bool,
    drawn_style: String,
}

fn text_of(field: &Field<JsString>) -> Option<String> {
    field
        .value()
        .map(|value| String::from_utf16_lossy(&value.0))
        .filter(|value| !value.is_empty())
}

/// The style run covering source character `index`, as `styleRunAt` picks it.
fn style_run_at(node: &SceneNode, index: usize) -> Option<&StyleRun> {
    node.style_runs.value().and_then(|runs| {
        runs.iter()
            .find(|run| index as f64 >= run.start && (index as f64) < run.start + run.length)
    })
}

fn raw_variations(node: &SceneNode, run: Option<&StyleRun>) -> (Vec<FontVariation>, bool, f64) {
    let style = run.map(|run| &run.style);
    let variations = style
        .and_then(|style| style.font_variations.value().cloned())
        .or_else(|| node.font_variations.value().cloned())
        .unwrap_or_default();
    let optical = style
        .and_then(|style| style.optical_size_from_font_size.value().copied())
        .unwrap_or_else(|| {
            node.optical_size_from_font_size
                .value()
                .copied()
                .unwrap_or(false)
        });
    let size = style
        .and_then(|style| style.font_size.value().copied())
        .filter(|size| *size != 0.0)
        .or_else(|| node.font_size.value().copied().filter(|size| *size != 0.0))
        .unwrap_or(14.0);
    (variations, optical, size)
}

fn font_at(faces: &Faces, node: &SceneNode, index: usize) -> FontAt {
    let run = style_run_at(node, index);
    let style = run.map(|run| &run.style);
    let (family, style_key) = {
        let family = style
            .and_then(|style| text_of(&style.font_family))
            .or_else(|| text_of(&node.font_family))
            .unwrap_or_else(|| DEFAULT_FONT_FAMILY.to_owned());
        // `textFontFace` reads the node with this run's overrides.
        let face = text_font_face(node, style).1;
        (family, face)
    };
    let weight = style
        .and_then(|style| style.font_weight.value().copied())
        .filter(|weight| *weight != 0.0)
        .or_else(|| {
            node.font_weight
                .value()
                .copied()
                .filter(|weight| *weight != 0.0)
        })
        .unwrap_or(400.0);
    let italic = style
        .and_then(|style| style.italic.value().copied())
        .or_else(|| node.italic.value().copied())
        .unwrap_or(false);
    let (variations_raw, optical, size) = raw_variations(node, run);
    let variations = drawn_variations(
        faces,
        &family,
        weight,
        italic,
        &style_key,
        size,
        &variations_raw,
        optical,
    );
    let loaded = faces.loaded_face(&family, weight, italic, &style_key);
    let exact = faces
        .family(&family)
        .is_some_and(|loaded| loaded.is_style_loaded(&style_key));
    let (drawn_weight, drawn_italic) = loaded
        .map(|loaded| (loaded.weight, loaded.italic))
        .unwrap_or((weight, italic));
    let drawn_style = if loaded.is_some() && !exact {
        faces.drawn_style_key(&family, weight, italic, &style_key)
    } else {
        style_key.clone()
    };
    FontAt {
        family,
        variations,
        drawn_weight,
        drawn_italic,
        drawn_style,
    }
}

/// The families a paragraph's text falls back through: its family, the default family, the
/// script fallback faces loaded on the host (none headlessly), then the emoji metrics.
fn source_families(_faces: &Faces, primary: &str) -> Vec<String> {
    paragraph_source_families(primary, &[], &[])
}

/// `loadedFace(...).style`: the style key of the face `family` draws the asked style in.
fn loaded_style(
    faces: &Faces,
    family: &str,
    weight: f64,
    italic: bool,
    style: &str,
) -> Option<String> {
    faces.loaded_face(family, weight, italic, style)?;
    let exact = faces
        .family(family)
        .is_some_and(|loaded| loaded.is_style_loaded(style));
    Some(if exact {
        style.to_owned()
    } else {
        faces.drawn_style_key(family, weight, italic, style)
    })
}

/// `sourceStyle`: the style a family of the paragraph is drawn in. Headless has no script
/// fallback families registered, so every family takes the style its own face draws.
fn source_style(faces: &Faces, family: &str, font: &FontAt) -> Option<String> {
    loaded_style(
        faces,
        family,
        font.drawn_weight,
        font.drawn_italic,
        &font.drawn_style,
    )
}

/// `candidateSources`: each file the paragraph may have drawn a character in, in its order.
fn candidate_sources(faces: &Faces, font: &FontAt) -> Vec<SourceFace> {
    let mut sources = Vec::new();
    for family in source_families(faces, &font.family) {
        let Some(style) = source_style(faces, &family, font) else {
            continue;
        };
        if faces.loaded_bytes(&family, &style).is_some() {
            sources.push(SourceFace {
                family,
                style,
                variations: font.variations.clone(),
            });
        }
    }
    sources
}

fn typeface_glyph(faces: &Faces, source: &SourceFace, character: char) -> u16 {
    faces
        .typeface(&source.family, &source.style)
        .map_or(0, |typeface| typeface.unichar_to_glyph(character as i32))
}

fn source_covers(faces: &Faces, source: &SourceFace, text: &str) -> bool {
    text.chars()
        .all(|character| typeface_glyph(faces, source, character) != 0)
}

/// `GlyphOutlineSource.shape`: HarfBuzz's glyphs of `text` in this font, in em units.
fn source_shape(faces: &Faces, source: &SourceFace, text: &str) -> Option<Vec<ShapedGlyphOut>> {
    let upem = faces
        .typeface(&source.family, &source.style)?
        .units_per_em()
        .map(f64::from)?;
    let units: Vec<u16> = text.encode_utf16().collect();
    let glyphs = shape_segment(
        faces,
        &source.family,
        &source.style,
        &source.variations,
        &units,
    )?;
    Some(
        glyphs
            .into_iter()
            .map(|glyph| ShapedGlyphOut {
                id: glyph.id,
                cluster: glyph.cluster,
                advance: glyph.advance / upem,
                x_offset: glyph.x_offset / upem,
                y_offset: glyph.y_offset / upem,
            })
            .collect(),
    )
}

/// A glyph HarfBuzz shaped: its ID, UTF-16 cluster, and advance and offsets in em.
#[derive(Clone, Debug)]
struct ShapedGlyphOut {
    id: u16,
    cluster: usize,
    advance: f64,
    x_offset: f64,
    y_offset: f64,
}

/// The UTF-16 code point at `index`, and how many UTF-16 units it takes.
fn code_point_at(units: &[u16], index: usize) -> Option<(char, usize)> {
    let tail = units.get(index..)?;
    let mut iter = char::decode_utf16(tail.iter().copied());
    match iter.next()? {
        Ok(character) => Some((character, character.len_utf16())),
        Err(_) => Some((char::REPLACEMENT_CHARACTER, 1)),
    }
}

fn is_drawn_as_nothing(character: char) -> bool {
    if character.is_whitespace() || character == '\u{feff}' {
        return true;
    }
    let value = u32::from(character);
    matches!(
        value,
        0x034f
            | 0x115f
            | 0x1160
            | 0x17b4
            | 0x17b5
            | 0x180b..=0x180f
            | 0x200b..=0x200f
            | 0x202a..=0x202e
            | 0x2060..=0x206f
            | 0x3164
            | 0xfe00..=0xfe0f
            | 0xffa0
            | 0x1bca0..=0x1bca3
            | 0x1d173..=0x1d17a
            | 0xe0000..=0xe0fff
    )
}

/// `RunShape`: the run's characters as the paragraph laid them out.
struct RunShape<'a> {
    text: &'a [u16],
    run_text: String,
    offsets: Vec<usize>,
    next_boundary: BTreeMap<usize, usize>,
    start: usize,
    end: usize,
}

impl RunShape<'_> {
    fn boundary_after(&self, from: usize) -> usize {
        self.next_boundary.get(&from).copied().unwrap_or(self.end)
    }

    fn character_at_glyph(&self, index: usize) -> String {
        let Some(&from) = self.offsets.get(index) else {
            return String::new();
        };
        let to = self.boundary_after(from);
        let slice = self.text.get(from..to).unwrap_or(&[]);
        String::from_utf16_lossy(slice)
    }
}

/// The characters a run draws with glyphs of its font, leaving out whitespace and characters the
/// shaper draws as nothing.
fn drawn_characters(run: &ShapedRun, shape: &RunShape<'_>) -> String {
    let mut missing = BTreeSet::new();
    for (index, glyph) in run.glyphs.iter().enumerate() {
        if *glyph != 0 {
            continue;
        }
        let from = shape.offsets.get(index).copied().unwrap_or(shape.end);
        let to = shape.boundary_after(from);
        for character in from..to {
            missing.insert(character);
        }
    }
    let mut characters = String::new();
    let mut index = shape.start;
    while index < shape.end {
        let Some((character, length)) = code_point_at(shape.text, index) else {
            break;
        };
        if !missing.contains(&index) && !is_drawn_as_nothing(character) {
            characters.push(character);
        }
        index += length;
    }
    characters
}

/// Whether the font drew the run (`drewRun`).
fn drew_run(faces: &Faces, source: &SourceFace, run: &ShapedRun, shape: &RunShape<'_>) -> bool {
    let mapped = run.glyphs.iter().enumerate().all(|(index, glyph)| {
        let character = shape.character_at_glyph(index);
        let mut chars = character.chars();
        let Some(first) = chars.next() else {
            return false;
        };
        if chars.next().is_some() {
            return false;
        }
        *glyph == 0 || first.is_whitespace() || typeface_glyph(faces, source, first) == *glyph
    });
    if mapped {
        return true;
    }
    let Some(glyphs) = source_shape(faces, source, &shape.run_text) else {
        return false;
    };
    glyphs.len() == run.glyphs.len()
        && glyphs
            .iter()
            .zip(run.glyphs.iter())
            .all(|(glyph, id)| glyph.id == *id)
}

/// The font a run's outlines come from, and the glyphs to save when it shaped them itself.
#[derive(Clone, Debug)]
struct OutlineGlyphs {
    source: SourceFace,
    glyphs: Vec<ShapedGlyphOut>,
    start: usize,
    letter_spacing: Vec<f64>,
}

#[derive(Clone, Debug)]
enum RunOutline {
    Source(SourceFace),
    Reshaped(OutlineGlyphs),
}

impl RunOutline {
    fn source(&self) -> &SourceFace {
        match self {
            RunOutline::Source(source) => source,
            RunOutline::Reshaped(outline) => &outline.source,
        }
    }
}

fn letter_spacing_of(node: &SceneNode, run: Option<&StyleRun>) -> f64 {
    let spacing = run
        .and_then(|run| run.style.letter_spacing.value().cloned())
        .or_else(|| node.letter_spacing.value().cloned())
        .unwrap_or(TextLength {
            unit: TextLengthUnit::Percent,
            value: 0.0,
        });
    let size = run
        .and_then(|run| run.style.font_size.value().copied())
        .filter(|size| *size != 0.0)
        .or_else(|| node.font_size.value().copied().filter(|size| *size != 0.0))
        .unwrap_or(14.0);
    text_length_pixels(&spacing, size)
}

fn style_runs_over(node: &SceneNode, start: usize, end: usize) -> Vec<Option<&StyleRun>> {
    let mut runs = Vec::with_capacity(end.saturating_sub(start));
    for index in start..end {
        runs.push(style_run_at(node, index));
    }
    runs
}

/// `runOutline`: the font a run was shaped with, or the glyphs to reshape it to.
fn run_outline(
    faces: &Faces,
    node: &SceneNode,
    shaped_units: &[u16],
    run: &ShapedRun,
    character_at: &impl Fn(usize) -> usize,
) -> Option<RunOutline> {
    if run.glyphs.is_empty() {
        return None;
    }
    let offsets: Vec<usize> = run
        .utf8_starts
        .iter()
        .map(|offset| character_at(*offset))
        .collect();
    let start = offsets.iter().copied().min()?;
    let end = offsets.iter().copied().max()?;
    let mut boundaries: Vec<usize> = offsets.clone();
    boundaries.push(end);
    boundaries.sort_unstable();
    boundaries.dedup();
    let mut next_boundary = BTreeMap::new();
    for (index, boundary) in boundaries.iter().enumerate() {
        next_boundary.insert(*boundary, boundaries.get(index + 1).copied().unwrap_or(end));
    }
    let run_text = String::from_utf16_lossy(shaped_units.get(start..end).unwrap_or(&[]));
    let shape = RunShape {
        text: shaped_units,
        run_text,
        offsets: offsets.clone(),
        next_boundary,
        start,
        end,
    };
    let font = font_at(faces, node, start);
    let styles = style_runs_over(node, start, end);
    let characters = drawn_characters(run, &shape);
    let mut primary: Option<SourceFace> = None;
    for source in candidate_sources(faces, &font) {
        if !source_covers(faces, &source, &characters) {
            continue;
        }
        if characters.is_empty() || drew_run(faces, &source, run, &shape) {
            return Some(RunOutline::Source(source));
        }
        if primary.is_none() {
            primary = Some(source);
        }
    }
    let primary = primary?;
    let glyphs = source_shape(faces, &primary, &shape.run_text)?;
    let letter_spacing = styles
        .iter()
        .map(|style| letter_spacing_of(node, *style))
        .collect();
    Some(RunOutline::Reshaped(OutlineGlyphs {
        source: primary,
        glyphs,
        start,
        letter_spacing,
    }))
}

/// The font of the ellipsis that ends truncated text (`ellipsisSource`).
fn ellipsis_source(
    faces: &Faces,
    node: &SceneNode,
    run: &ShapedRun,
    character_at: &impl Fn(usize) -> usize,
) -> Option<SourceFace> {
    if run.glyphs.len() != 1 {
        return None;
    }
    let offset = character_at(*run.utf8_starts.first()?);
    let font = font_at(faces, node, offset);
    candidate_sources(faces, &font)
        .into_iter()
        .find(|source| typeface_glyph(faces, source, ELLIPSIS) == run.glyphs[0])
}

struct LineOutline {
    outline: Option<RunOutline>,
    ellipsis: bool,
}

fn line_run_outline(
    faces: &Faces,
    node: &SceneNode,
    shaped_units: &[u16],
    run: &ShapedRun,
    ends_truncated: bool,
    character_at: &impl Fn(usize) -> usize,
) -> LineOutline {
    if ends_truncated && let Some(source) = ellipsis_source(faces, node, run, character_at) {
        return LineOutline {
            outline: Some(RunOutline::Source(source)),
            ellipsis: true,
        };
    }
    let outline = run_outline(faces, node, shaped_units, run, character_at);
    let drop = ends_truncated && matches!(outline, Some(RunOutline::Reshaped(_)));
    LineOutline {
        outline: if drop { None } else { outline },
        ellipsis: false,
    }
}

fn same_clusters(
    run: &ShapedRun,
    outline: &OutlineGlyphs,
    character_at: &impl Fn(usize) -> usize,
) -> bool {
    outline.glyphs.len() == run.glyphs.len()
        && outline.glyphs.iter().enumerate().all(|(index, glyph)| {
            let Some(offset) = run.utf8_starts.get(index) else {
                return false;
            };
            outline.start + glyph.cluster == character_at(*offset)
        })
}

/// The glyphs HarfBuzz shaped for a run, placed one after another from where the run starts.
fn reshaped_glyphs(
    run: &ShapedRun,
    outline: &OutlineGlyphs,
    line_left: f64,
    y: f64,
) -> Vec<LaidOutGlyph> {
    let mut x = run.positions.first().copied().unwrap_or(0.0);
    let mut placed = Vec::with_capacity(outline.glyphs.len());
    for (index, glyph) in outline.glyphs.iter().enumerate() {
        let ends_character = outline
            .glyphs
            .get(index + 1)
            .is_none_or(|next| next.cluster != glyph.cluster);
        let spacing = if ends_character {
            outline
                .letter_spacing
                .get(glyph.cluster)
                .copied()
                .unwrap_or(0.0)
        } else {
            0.0
        };
        let advance = glyph.advance * run.size + spacing;
        let first_character = Some(outline.start + glyph.cluster);
        let (family, style, variations) = (
            outline.source.family.clone(),
            outline.source.style.clone(),
            outline.source.variations.clone(),
        );
        placed.push(LaidOutGlyph {
            id: glyph.id,
            x: x + glyph.x_offset * run.size,
            y: y - glyph.y_offset * run.size,
            font_size: run.size,
            first_character,
            advance,
            line_left,
            source: Some(outline.source.clone()),
            family,
            style,
            variations,
        });
        x += advance;
    }
    placed
}

/// The face info a glyph draws its outline in, as the renderer's decorations and outlines read it.
fn drawn_face_for(
    faces: &Faces,
    node: &SceneNode,
    source_index: usize,
    size: f64,
    source: Option<&SourceFace>,
) -> (String, String, Vec<(String, f64)>) {
    if let Some(source) = source {
        return (
            source.family.clone(),
            source.style.clone(),
            source.variations.clone(),
        );
    }
    let run = style_run_at(node, source_index);
    core_font_host::drawn_face(faces, node, run.map(|run| &run.style), size)
}

/// A list marker's glyphs as Figma saves them (`markerGlyphs`).
fn marker_glyphs(
    faces: &Faces,
    marker: &mut core_font_host::TextLayoutMarker,
    offset_y: f64,
) -> Vec<LaidOutGlyph> {
    let source = faces
        .loaded_bytes(&marker.face_family, &marker.face_style)
        .map(|_| SourceFace {
            family: marker.face_family.clone(),
            style: marker.face_style.clone(),
            variations: Vec::new(),
        });
    let baseline = marker.baseline();
    let lines = marker.shaped_lines();
    let marker_x = marker.x;
    let marker_y = marker.y;
    let mut glyphs = Vec::new();
    for line in lines {
        for run in line.runs {
            for index in 0..run.glyphs.len() {
                let x = run.positions.get(index * 2).copied().unwrap_or(0.0);
                let next_x = run.positions.get((index + 1) * 2).copied().unwrap_or(x);
                glyphs.push(LaidOutGlyph {
                    id: run.glyphs[index],
                    x: marker_x + x,
                    y: marker_y + baseline + offset_y,
                    font_size: run.size,
                    first_character: None,
                    advance: next_x - x,
                    line_left: marker_x,
                    source: source.clone(),
                    family: source
                        .as_ref()
                        .map_or_else(String::new, |face| face.family.clone()),
                    style: source
                        .as_ref()
                        .map_or_else(String::new, |face| face.style.clone()),
                    variations: source
                        .as_ref()
                        .map_or_else(Vec::new, |face| face.variations.clone()),
                });
            }
        }
    }
    glyphs
}

/// `characterFace(node, text, index)`: the loaded face the paragraph draws the character at
/// `index` in, of the families it lists in order, the first that maps the character.
fn character_face_at(
    faces: &Faces,
    node: &SceneNode,
    text: &str,
    index: usize,
) -> Option<(String, String)> {
    let units: Vec<u16> = text.encode_utf16().collect();
    let (character, _) = code_point_at(&units, index)?;
    let font = font_at(faces, node, index);
    for family in source_families(faces, &font.family) {
        let Some(style) = source_style(faces, &family, &font) else {
            continue;
        };
        let source = SourceFace {
            family: family.clone(),
            style,
            variations: font.variations.clone(),
        };
        if typeface_glyph(faces, &source, character) != 0 {
            return Some((source.family, source.style));
        }
    }
    None
}

/// `characterFamily(node, text, index)`: the family the paragraph draws the character in.
pub fn character_family(
    faces: &Faces,
    node: &SceneNode,
    text: &str,
    index: usize,
) -> Option<String> {
    character_face_at(faces, node, text, index).map(|(family, _)| family)
}

/// `laidOutGlyphs(node, layout, text, offsetY)`: every glyph of laid-out `text`, `offsetY` below
/// the layout's top, in drawing order, a list item's marker before its first line. Returns `None`
/// when the layout's lines do not match its shaped lines.
pub fn laid_out_glyphs(
    node: &SceneNode,
    faces: &Faces,
    layout: &mut TextLayout,
    text: &str,
    offset_y: f64,
) -> Option<Vec<LaidOutGlyph>> {
    let shaped = layout.shaped_lines();
    let metrics: Vec<(f64, f64)> = layout
        .lines()
        .iter()
        .map(|line| (line.baseline, line.left))
        .collect();
    if shaped.is_empty() || shaped.len() != metrics.len() {
        return None;
    }
    let truncated = layout.did_exceed_max_lines();
    let shaped_units: Vec<u16> = laid_out_text(text).encode_utf16().collect();
    let mut markers: BTreeMap<usize, Vec<LaidOutGlyph>> = BTreeMap::new();
    for (line_number, block_index) in layout.marker_indices() {
        if let Some(marker) = layout.marker_mut(block_index) {
            markers
                .entry(line_number)
                .or_default()
                .extend(marker_glyphs(faces, marker, offset_y));
        }
    }
    let utf16 = utf16_indices_by_utf8(text);
    let utf16_len = text.encode_utf16().count();
    let character_at = |offset: usize| utf16.get(offset).copied().unwrap_or(utf16_len);
    // `sourceIndices`: case changes that keep the length map one to one.
    let source_at = |index: usize| index;
    let mut glyphs = Vec::new();
    let last_line_index = shaped.len().saturating_sub(1);
    for (line_index, line) in shaped.iter().enumerate() {
        if let Some(marker_glyphs) = markers.remove(&line_index) {
            glyphs.extend(marker_glyphs);
        }
        let (baseline, left) = metrics[line_index];
        let y = baseline + offset_y;
        let last_line = line_index == last_line_index;
        let last_run_index = line.runs.len().saturating_sub(1);
        for (run_index, run) in line.runs.iter().enumerate() {
            let ends_truncated = last_line && run_index == last_run_index && truncated;
            let LineOutline { outline, ellipsis } = line_run_outline(
                faces,
                node,
                &shaped_units,
                run,
                ends_truncated,
                &character_at,
            );
            if let Some(RunOutline::Reshaped(reshaper)) = &outline
                && !same_clusters(run, reshaper, &character_at)
            {
                glyphs.extend(reshaped_glyphs(run, reshaper, left, y));
                continue;
            }
            let outline_glyphs = match &outline {
                Some(RunOutline::Reshaped(reshaper)) => Some(reshaper),
                _ => None,
            };
            let outline_source = outline.as_ref().map(RunOutline::source);
            for index in 0..run.glyphs.len() {
                let x = run.positions.get(index * 2).copied().unwrap_or(0.0);
                let next_x = run.positions.get((index + 1) * 2).copied().unwrap_or(x);
                let offset = run.utf8_starts.get(index).copied().unwrap_or(0);
                let source = character_at(offset);
                let first_character = if ellipsis { None } else { Some(source) };
                let id = outline_glyphs
                    .and_then(|reshaper| reshaper.glyphs.get(index))
                    .map_or(run.glyphs[index], |glyph| glyph.id);
                let size = run.size;
                let (family, style, variations) = drawn_face_for(
                    faces,
                    node,
                    source_at(source),
                    if size == 0.0 { 14.0 } else { size },
                    outline_source,
                );
                glyphs.push(LaidOutGlyph {
                    id,
                    x,
                    y,
                    font_size: size,
                    first_character,
                    advance: next_x - x,
                    line_left: left,
                    source: outline_source.cloned(),
                    family,
                    style,
                    variations,
                });
            }
        }
    }
    Some(glyphs)
}

#[cfg(test)]
mod tests {
    use super::code_point_at;

    #[test]
    fn utf8_offsets_past_the_text_map_to_its_utf16_length() {
        // `🎨` is 4 UTF-8 bytes and 2 UTF-16 units: an out-of-range byte offset must map to the
        // UTF-16 length (3), not the UTF-8 byte length (5), so slices stay in UTF-16 units.
        let text = "🎨a";
        let utf16 = canvas_pure::text::utf16_indices_by_utf8(text);
        let len = text.encode_utf16().count();
        assert_eq!(len, 3);
        assert_eq!(utf16.get(4).copied().unwrap_or(len), 2);
        assert_eq!(utf16.get(5).copied().unwrap_or(len), 3);
        assert_eq!(utf16.get(99).copied().unwrap_or(len), 3);
        let units: Vec<u16> = text.encode_utf16().collect();
        let (character, width) = code_point_at(&units, 0).expect("the emoji");
        assert_eq!(character, '🎨');
        assert_eq!(width, 2);
    }
}
