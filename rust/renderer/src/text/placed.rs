//! `canvas/text/placed.ts`: the glyphs a laid-out paragraph draws, where it draws them.

use std::collections::{BTreeMap, BTreeSet};

use canvas_pure::text::{laid_out_text, paragraph_source_families, utf16_indices_by_utf8};
use core_font_host::{
    DEFAULT_FONT_FAMILY, Faces, ShapedRun, ShapingFeature, ShapingOptions, TextLayout,
    drawn_variations, font_units_per_em_data, glyph_index_data, glyph_outline_data,
    is_js_whitespace, resolve_node_text_direction, shape_segment_data, shown_characters,
    text_font_face, text_length_pixels,
};
use scene_graph::types::{
    Field, FontFeature, FontVariation, JsString, SceneNode, StyleRun, TextLength, TextLengthUnit,
};

/// The ellipsis that ends text cut short (`text/ellipsis.ts`).
const ELLIPSIS: char = '\u{2026}';

/// One outline source: the face a glyph's outline comes from, which of its files (0 for its own,
/// then its shards) and the axes it is drawn at.
#[derive(Clone, Debug, PartialEq)]
pub struct SourceFace {
    pub family: String,
    pub style: String,
    pub variations: Vec<(String, f64)>,
    pub file: usize,
}

/// The file bytes of a source: the style's own file, or one of its shards by index.
pub fn source_data<'a>(faces: &'a Faces, source: &SourceFace) -> Option<&'a [u8]> {
    if source.file == 0 {
        return faces.loaded_bytes(&source.family, &source.style);
    }
    let names = faces.render_shard_families(&source.family, &source.style);
    let name = names.get(source.file - 1)?;
    faces
        .named_files()
        .iter()
        .find(|(held, _)| held == name)
        .map(|(_, data)| data.bytes())
}

/// The 1-based file indices of a style's shards, in `FontManager.shardData` order, that the host
/// has registered under their render names.
fn shard_indices(faces: &Faces, family: &str, style: &str) -> Vec<usize> {
    faces
        .render_shard_families(family, style)
        .iter()
        .enumerate()
        .filter(|(_, name)| faces.named_files().iter().any(|(held, _)| held == *name))
        .map(|(index, _)| index + 1)
        .collect()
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
/// loaded script fallback faces, then the emoji metrics.
fn source_families(faces: &Faces, primary: &str) -> Vec<String> {
    let (letter, cjk) = faces.fallback_families();
    paragraph_source_families(primary, letter, cjk)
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

/// `sourceStyle`: the style a family of the paragraph is drawn in: the face its own family draws
/// the asked style in, and Regular for the script fallbacks.
fn source_style(faces: &Faces, family: &str, font: &FontAt) -> Option<String> {
    let (letter, cjk) = faces.fallback_families();
    let script_fallback = family != font.family
        && (letter.iter().any(|name| name == family) || cjk.iter().any(|name| name == family));
    if script_fallback {
        return faces
            .family(family)
            .is_some_and(|loaded| loaded.is_style_loaded("Regular"))
            .then(|| "Regular".to_owned());
    }
    loaded_style(
        faces,
        family,
        font.drawn_weight,
        font.drawn_italic,
        &font.drawn_style,
    )
}

/// `candidateSources`: each file the paragraph may have drawn a character in, in its order: each
/// family's own file, then its shards.
fn candidate_sources(faces: &Faces, font: &FontAt) -> Vec<SourceFace> {
    let mut sources = Vec::new();
    for family in source_families(faces, &font.family) {
        let Some(style) = source_style(faces, &family, font) else {
            continue;
        };
        if faces.loaded_bytes(&family, &style).is_some() {
            sources.push(SourceFace {
                family: family.clone(),
                style: style.clone(),
                variations: font.variations.clone(),
                file: 0,
            });
        }
        for file in shard_indices(faces, &family, &style) {
            sources.push(SourceFace {
                family: family.clone(),
                style: style.clone(),
                variations: font.variations.clone(),
                file,
            });
        }
    }
    sources
}

fn source_glyph(faces: &Faces, source: &SourceFace, character: char) -> u16 {
    source_data(faces, source).map_or(0, |data| glyph_index_data(data, character))
}

fn source_covers(faces: &Faces, source: &SourceFace, text: &str) -> bool {
    text.chars()
        .all(|character| source_glyph(faces, source, character) != 0)
}

/// `GlyphOutlineSource.outline`: glyph `glyph_id`'s outline in font units at `font_size`.
pub fn source_outline(
    faces: &Faces,
    source: &SourceFace,
    glyph_id: u16,
) -> Option<Vec<core_font_host::OutlineCommand>> {
    let data = source_data(faces, source)?;
    glyph_outline_data(data, &source.variations, glyph_id)
}

/// The units per em of a source's file.
pub fn source_units_per_em(faces: &Faces, source: &SourceFace) -> Option<f64> {
    let data = source_data(faces, source)?;
    let upem = font_units_per_em_data(data);
    (upem > 0.0).then_some(upem)
}

/// `GlyphOutlineSource.shape`: HarfBuzz's glyphs of `text` in this font, in em units.
fn source_shape(
    faces: &Faces,
    source: &SourceFace,
    text: &str,
    shaping: &ShapingOptions,
) -> Option<Vec<ShapedGlyphOut>> {
    let data = source_data(faces, source)?;
    let upem = font_units_per_em_data(data);
    if upem <= 0.0 {
        return None;
    }
    let units: Vec<u16> = text.encode_utf16().collect();
    let glyphs = shape_segment_data(data, &source.variations, &units, shaping)?;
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

/// `DRAWN_AS_NOTHING`: whitespace and `Default_Ignorable_Code_Point`, as Bun 1.4.2 defines them.
fn is_drawn_as_nothing(character: char) -> bool {
    is_js_whitespace(character) || crate::text::unicode_data::is_default_ignorable(character)
}

/// `RunShape`: the run's characters as the paragraph laid them out.
struct RunShape<'a> {
    text: &'a [u16],
    run_text: String,
    offsets: Vec<usize>,
    next_boundary: BTreeMap<usize, usize>,
    start: usize,
    end: usize,
    shaping: ShapingOptions,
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
        *glyph == 0 || is_js_whitespace(first) || source_glyph(faces, source, first) == *glyph
    });
    if mapped {
        return true;
    }
    let Some(glyphs) = source_shape(faces, source, &shape.run_text, &shape.shaping) else {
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

fn style_runs_over<'a>(
    node: &'a SceneNode,
    start: usize,
    end: usize,
    source_at: &impl Fn(usize) -> usize,
) -> Vec<Option<&'a StyleRun>> {
    let mut runs = Vec::with_capacity(end.saturating_sub(start));
    let mut current: Option<&StyleRun> = None;
    for index in start..end {
        let source = source_at(index) as f64;
        let inside =
            current.is_some_and(|run| source >= run.start && source < run.start + run.length);
        if !inside {
            current = style_run_at(node, source as usize);
        }
        runs.push(current);
    }
    runs
}

/// The features a style run shapes its characters with (`featuresOf`).
fn features_of(node: &SceneNode, run: Option<&StyleRun>) -> Vec<ShapingFeature> {
    let features: Vec<FontFeature> = run
        .and_then(|run| run.style.font_features.value().cloned())
        .or_else(|| node.font_features.value().cloned())
        .unwrap_or_default();
    features
        .into_iter()
        .map(|feature| ShapingFeature {
            tag: String::from_utf16_lossy(&feature.tag.0).to_lowercase(),
            value: u32::from(feature.enabled),
            start: None,
            end: None,
        })
        .collect()
}

fn same_style(left: Option<&StyleRun>, right: Option<&StyleRun>) -> bool {
    match (left, right) {
        (Some(left), Some(right)) => std::ptr::eq(left, right),
        (None, None) => true,
        _ => false,
    }
}

/// The text a paragraph laid out, read once for all of its runs.
struct LaidOutUnits {
    /// Its UTF-16 units.
    units: Vec<u16>,
    /// Whether the text as a whole reads right to left.
    rtl: bool,
}

/// `runShaping`: how the paragraph shaped a run: the features of each style run in it, its
/// direction, the whole text's `text_rtl` where its glyphs do not tell, and its style's language.
fn run_shaping(
    node: &SceneNode,
    run: &ShapedRun,
    offsets: &[usize],
    styles: &[Option<&StyleRun>],
    text_rtl: bool,
) -> ShapingOptions {
    let glyph_count = run.glyphs.len();
    let mut ranges: Vec<(usize, Vec<ShapingFeature>)> = Vec::new();
    for (index, style) in styles.iter().enumerate() {
        if index > 0 && same_style(*style, styles[index - 1]) {
            continue;
        }
        let features = features_of(node, *style);
        if ranges.last().is_none_or(|(_, last)| last != &features) {
            ranges.push((index, features));
        }
    }
    let features = if ranges.len() == 1 {
        ranges[0].1.clone()
    } else {
        let mut out = Vec::new();
        for (index, (start, features)) in ranges.iter().enumerate() {
            let end = ranges
                .get(index + 1)
                .map_or(styles.len(), |(start, _)| *start);
            for feature in features {
                out.push(ShapingFeature {
                    start: Some(*start),
                    end: Some(end),
                    ..feature.clone()
                });
            }
        }
        out
    };
    let first = offsets.first().copied().unwrap_or(0);
    let last = if glyph_count == 0 {
        first
    } else {
        offsets.get(glyph_count - 1).copied().unwrap_or(first)
    };
    let rtl = if glyph_count > 1 && first != last {
        first > last
    } else {
        text_rtl
    };
    let style = styles.first().copied().flatten().map(|run| &run.style);
    let language = match style.map(|style| &style.text_language) {
        Some(Field::Value(value)) => value.clone(),
        _ => node.text_language.value().cloned().flatten(),
    }
    .map(|language| String::from_utf16_lossy(&language.0))
    .filter(|language| !language.is_empty());
    ShapingOptions {
        features,
        rtl: Some(rtl),
        language,
    }
}

/// `runOutline`: the font a run was shaped with, or the glyphs to reshape it to.
fn run_outline(
    faces: &Faces,
    node: &SceneNode,
    shaped: &LaidOutUnits,
    run: &ShapedRun,
    character_at: &impl Fn(usize) -> usize,
    source_at: &impl Fn(usize) -> usize,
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
    let run_text = String::from_utf16_lossy(shaped.units.get(start..end).unwrap_or(&[]));
    let styles = style_runs_over(node, start, end, source_at);
    let shaping = run_shaping(node, run, &offsets, &styles, shaped.rtl);
    let shape = RunShape {
        text: &shaped.units,
        run_text,
        offsets: offsets.clone(),
        next_boundary,
        start,
        end,
        shaping,
    };
    let font = font_at(faces, node, source_at(start));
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
    let glyphs = source_shape(faces, &primary, &shape.run_text, &shape.shaping)?;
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
    source_at: &impl Fn(usize) -> usize,
) -> Option<SourceFace> {
    if run.glyphs.len() != 1 {
        return None;
    }
    let offset = source_at(character_at(*run.utf8_starts.first()?));
    let font = font_at(faces, node, offset);
    candidate_sources(faces, &font)
        .into_iter()
        .find(|source| source_glyph(faces, source, ELLIPSIS) == run.glyphs[0])
}

struct LineOutline {
    outline: Option<RunOutline>,
    ellipsis: bool,
}

fn line_run_outline(
    faces: &Faces,
    node: &SceneNode,
    shaped: &LaidOutUnits,
    run: &ShapedRun,
    ends_truncated: bool,
    character_at: &impl Fn(usize) -> usize,
    source_at: &impl Fn(usize) -> usize,
) -> LineOutline {
    if ends_truncated
        && let Some(source) = ellipsis_source(faces, node, run, character_at, source_at)
    {
        return LineOutline {
            outline: Some(RunOutline::Source(source)),
            ellipsis: true,
        };
    }
    let outline = run_outline(faces, node, shaped, run, character_at, source_at);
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
        placed.push(LaidOutGlyph {
            id: glyph.id,
            x: x + glyph.x_offset * run.size,
            y: y - glyph.y_offset * run.size,
            font_size: run.size,
            first_character,
            advance,
            line_left,
            source: Some(outline.source.clone()),
        });
        x += advance;
    }
    placed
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
            file: 0,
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
                });
            }
        }
    }
    glyphs
}

/// `characterFace(node, text, index)`: the loaded face the paragraph draws the character at
/// `index` of the text's UTF-16 `units` in, of the families it lists in order, the first that
/// maps the character.
fn character_face_at(
    faces: &Faces,
    node: &SceneNode,
    units: &[u16],
    index: usize,
) -> Option<(String, String)> {
    let (character, _) = code_point_at(units, index)?;
    let font = font_at(faces, node, index);
    for family in source_families(faces, &font.family) {
        let Some(style) = source_style(faces, &family, &font) else {
            continue;
        };
        let own = SourceFace {
            family: family.clone(),
            style: style.clone(),
            variations: font.variations.clone(),
            file: 0,
        };
        if source_glyph(faces, &own, character) != 0 {
            return Some((own.family, own.style));
        }
        for file in shard_indices(faces, &family, &style) {
            let shard = SourceFace {
                family: family.clone(),
                style: style.clone(),
                variations: font.variations.clone(),
                file,
            };
            if source_glyph(faces, &shard, character) != 0 {
                return Some((family, style));
            }
        }
    }
    None
}

/// `characterFamily(node, text, index)`: the family the paragraph draws the character in. Callers
/// ask for each glyph of a text, so they hand over its UTF-16 `units`, which are made once.
pub fn character_family(
    faces: &Faces,
    node: &SceneNode,
    units: &[u16],
    index: usize,
) -> Option<String> {
    character_face_at(faces, node, units, index).map(|(family, _)| family)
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
    let laid_out = LaidOutUnits {
        units: laid_out_text(text).encode_utf16().collect(),
        rtl: resolve_node_text_direction(node) == "RTL",
    };
    let mut markers: BTreeMap<usize, Vec<LaidOutGlyph>> = BTreeMap::new();
    for (line_number, block_index) in layout.marker_indices() {
        if let Some(marker) = layout.marker_mut(block_index) {
            markers
                .entry(line_number)
                .or_default()
                .extend(marker_glyphs(faces, marker, offset_y));
        }
    }
    let character_at = utf16_relative(text);
    let source_at = source_indices(node, text);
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
                &laid_out,
                run,
                ends_truncated,
                &character_at,
                &source_at,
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
                glyphs.push(LaidOutGlyph {
                    id,
                    x,
                    y,
                    font_size: size,
                    first_character,
                    advance: next_x - x,
                    line_left: left,
                    source: outline_source.cloned(),
                });
            }
        }
    }
    Some(glyphs)
}

/// `utf16IndicesByUtf8`, with an offset past the text mapping to its UTF-16 length (`text.length`).
fn utf16_relative(text: &str) -> impl Fn(usize) -> usize {
    let utf16 = utf16_indices_by_utf8(text);
    let utf16_len = text.encode_utf16().count();
    move |offset: usize| utf16.get(offset).copied().unwrap_or(utf16_len)
}

/// `sourceIndices`: the character of the node's own text each character of the shown `text`
/// comes from, which its style run is found by.
fn source_indices(node: &SceneNode, text: &str) -> impl Fn(usize) -> usize {
    let units: Vec<u16> = text.encode_utf16().collect();
    let raw = node
        .text
        .value()
        .map_or_else(Vec::new, |value| value.0.clone());
    let indices = if units == raw {
        None
    } else {
        let mut indices = Vec::new();
        for (character, source_index) in shown_characters(node) {
            indices.extend(std::iter::repeat_n(
                source_index,
                character.encode_utf16().count().max(1),
            ));
        }
        Some(indices)
    };
    move |index| {
        indices
            .as_ref()
            .map_or(index, |list| list.get(index).copied().unwrap_or(index))
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::{
        character_family, code_point_at, is_drawn_as_nothing, source_indices, utf16_relative,
    };
    use core_font_host::{FontHost, ParagraphOptions, ShapedRun, bundled_faces};
    use scene_graph::types::{
        CharacterStyleOverride, Field, FontFeature, JsString, NodeType, SceneNode, StyleRun,
        TextCase, TextDirection,
    };

    fn text_node(text: &str, family: &str) -> SceneNode {
        SceneNode {
            type_: Field::Value(NodeType::Text),
            text: Field::Value(JsString(text.encode_utf16().collect())),
            font_family: Field::Value(JsString(family.encode_utf16().collect())),
            font_size: Field::Value(32.0),
            width: Field::Value(400.0),
            height: Field::Value(80.0),
            ..SceneNode::default()
        }
    }

    #[test]
    fn utf8_offsets_past_the_text_map_to_its_utf16_length() {
        // `🎨` is 4 UTF-8 bytes and 2 UTF-16 units: an out-of-range byte offset must map to the
        // UTF-16 length (3), not the UTF-8 byte length (5), so slices stay in UTF-16 units.
        let text = "🎨a";
        let character_at = utf16_relative(text);
        assert_eq!(character_at(0), 0);
        assert_eq!(character_at(4), 2);
        assert_eq!(character_at(5), 3);
        assert_eq!(character_at(99), 3);
        let units: Vec<u16> = text.encode_utf16().collect();
        let (character, width) = code_point_at(&units, 0).expect("the emoji");
        assert_eq!(character, '🎨');
        assert_eq!(width, 2);
    }

    #[test]
    fn source_indices_follow_a_length_changing_case() {
        let mut node = text_node("ßa", "Inter");
        node.text_case = Field::Value(TextCase::Upper);
        let source_at = source_indices(&node, "SSA");
        assert_eq!(source_at(0), 0);
        assert_eq!(source_at(1), 0);
        assert_eq!(source_at(2), 1);
        // The identity path keeps the index that is past the source text.
        let unchanged = source_indices(&node, "ßa");
        assert_eq!(unchanged(1), 1);
    }

    #[test]
    fn drawn_as_nothing_matches_the_ts_regexes() {
        // `DRAWN_AS_NOTHING = /[\s\p{Default_Ignorable_Code_Point}]/u` as Bun 1.4.2 matches it.
        for character in [
            '\u{00ad}', '\u{061c}', '\u{fff0}', '\u{fff8}', '\u{feff}', '\u{200b}', ' ',
        ] {
            assert!(
                is_drawn_as_nothing(character),
                "U+{:04X} draws nothing",
                u32::from(character)
            );
        }
        for character in ['\u{0085}', 'a', '1'] {
            assert!(
                !is_drawn_as_nothing(character),
                "U+{:04X} draws",
                u32::from(character)
            );
        }
        // `/\s/.test`: U+0085 is not whitespace, U+FEFF is.
        assert!(core_font_host::is_js_whitespace('\u{feff}'));
        assert!(!core_font_host::is_js_whitespace('\u{0085}'));
    }

    #[test]
    fn run_shaping_carries_style_features_direction_and_language() {
        let mut node = text_node("abc", "Inter");
        node.text_direction = Field::Value(TextDirection::Rtl);
        node.text_language = Field::Value(Some(JsString::from("tr")));
        node.style_runs = Field::Value(vec![
            StyleRun {
                start: 0.0,
                length: 1.0,
                style: CharacterStyleOverride {
                    font_features: Field::Value(vec![FontFeature {
                        enabled: true,
                        tag: JsString::from("zero"),
                        key_order: scene_graph::types::KeyOrder::default(),
                    }]),
                    ..CharacterStyleOverride::default()
                },
            },
            StyleRun {
                start: 1.0,
                length: 2.0,
                style: CharacterStyleOverride {
                    font_features: Field::Value(vec![FontFeature {
                        enabled: false,
                        tag: JsString::from("LIGA"),
                        key_order: scene_graph::types::KeyOrder::default(),
                    }]),
                    text_language: Field::Value(Some(JsString::from("en"))),
                    ..CharacterStyleOverride::default()
                },
            },
        ]);
        let run = ShapedRun {
            glyphs: vec![1, 2, 3],
            positions: Vec::new(),
            advance_x: 0.0,
            advance_y: 0.0,
            size: 32.0,
            font_family: "Inter".to_owned(),
            utf8_starts: vec![0, 1, 2],
        };
        let offsets = vec![2, 1, 0];
        let run_styles = super::style_runs_over(&node, 0, 3, &|index| index);
        let shaping = super::run_shaping(&node, &run, &offsets, &run_styles, true);
        assert_eq!(shaping.rtl, Some(true));
        // The first style run's language and the first range's features apply.
        assert_eq!(shaping.language.as_deref(), Some("tr"));
        assert_eq!(shaping.features.len(), 2);
        assert_eq!(shaping.features[0].tag, "zero");
        assert_eq!(shaping.features[0].start, Some(0));
        assert_eq!(shaping.features[0].end, Some(1));
        assert_eq!(shaping.features[1].tag, "liga");
        assert_eq!(shaping.features[1].value, 0);
        assert_eq!(shaping.features[1].start, Some(1));
        assert_eq!(shaping.features[1].end, Some(3));
        // A single style's features shape the whole run globally.
        let mut single = text_node("abc", "Inter");
        single.text_direction = Field::Value(TextDirection::Rtl);
        let run_styles = super::style_runs_over(&single, 0, 3, &|index| index);
        let shaping = super::run_shaping(&single, &run, &[0, 0, 0], &run_styles, true);
        assert!(shaping.features.is_empty());
        assert_eq!(shaping.rtl, Some(true));
    }

    #[test]
    fn a_fallback_family_is_a_source_and_draws() {
        let mut faces = core_font_host::Faces::new().expect("faces");
        faces
            .register("Noto Naskh Arabic", "Regular")
            .expect("the bundled face");
        faces.set_fallback_families(vec!["Noto Naskh Arabic".to_owned()], Vec::new());
        let host = FontHost::from_faces(faces);
        let node = text_node("مرحبا", "Inter");
        let units: Vec<u16> = "مرحبا".encode_utf16().collect();
        assert_eq!(
            character_family(host.faces(), &node, &units, 0).as_deref(),
            Some("Noto Naskh Arabic")
        );
        let options = ParagraphOptions {
            half_leading: true,
            ..ParagraphOptions::default()
        };
        let mut layout = host.layout(&node, &options).expect("lays out");
        let glyphs = super::laid_out_glyphs(&node, host.faces(), &mut layout, "مرحبا", 0.0)
            .expect("placed glyphs");
        assert!(!glyphs.is_empty());
        assert!(
            glyphs.iter().all(
                |glyph| glyph.source.as_ref().is_some_and(|source| source.family
                    == "Noto Naskh Arabic"
                    && source.style == "Regular")
            ),
            "every glyph comes from the fallback face"
        );
    }

    #[test]
    fn a_style_run_after_a_length_changing_case_draws_its_character() {
        let mut node = text_node("ßa", "Inter");
        node.text_case = Field::Value(TextCase::Upper);
        node.text_decoration = Field::Value(scene_graph::types::TextDecoration::Underline);
        node.style_runs = Field::Value(vec![StyleRun {
            start: 1.0,
            length: 1.0,
            style: CharacterStyleOverride {
                font_family: Field::Value(JsString::from("Pairdraw Section Title")),
                font_style: Field::Value(Some(JsString::from("SemiBold"))),
                ..CharacterStyleOverride::default()
            },
        }]);
        let host = FontHost::new().expect("host");
        let options = ParagraphOptions {
            half_leading: true,
            ..ParagraphOptions::default()
        };
        let text = core_font_host::shown_text(&node);
        assert_eq!(text, "SSA");
        let mut layout = host.layout(&node, &options).expect("lays out");
        let glyphs = super::laid_out_glyphs(&node, host.faces(), &mut layout, &text, 0.0)
            .expect("placed glyphs");
        let last = glyphs
            .iter()
            .find(|glyph| glyph.first_character == Some(2))
            .expect("the A glyph");
        assert_eq!(
            last.source.as_ref().map(|source| source.family.as_str()),
            Some("Pairdraw Section Title")
        );
        let first = glyphs
            .iter()
            .find(|glyph| glyph.first_character == Some(0))
            .expect("the first S glyph");
        assert_eq!(
            first.source.as_ref().map(|source| source.family.as_str()),
            Some("Inter")
        );
        let decorated = crate::text::derived::laid_out_decorated_glyphs(&glyphs);
        let rects =
            crate::text::decorations::text_decoration_rects(&node, &decorated, host.faces());
        assert!(
            !rects.is_empty(),
            "the underlined text has a decoration rect"
        );
    }

    #[test]
    fn a_shard_file_is_a_candidate_source() {
        let inter = bundled_faces()
            .iter()
            .find(|face| face.family == "Inter" && face.style == "Regular")
            .map(|face| face.data)
            .expect("the bundled Inter file");
        let arabic = bundled_faces()
            .iter()
            .find(|face| face.family == "Noto Naskh Arabic")
            .map(|face| face.data)
            .expect("the bundled Arabic file");
        let mut faces = core_font_host::Faces::new().expect("faces");
        faces
            .register_font_data("Shard Family", "Regular", inter)
            .expect("own file registers");
        faces.set_shard_families(
            "Shard Family",
            "Regular",
            vec!["Shard Family file 1".to_owned()],
        );
        faces.register_named(
            "Shard Family file 1",
            &core_font_host::FontData::Static(arabic),
        );
        let host = FontHost::from_faces(faces);
        let node = text_node("مرحبا", "Shard Family");
        let units: Vec<u16> = "مرحبا".encode_utf16().collect();
        assert_eq!(
            character_family(host.faces(), &node, &units, 0).as_deref(),
            Some("Shard Family")
        );
        let options = ParagraphOptions {
            half_leading: true,
            ..ParagraphOptions::default()
        };
        let mut layout = host.layout(&node, &options).expect("lays out");
        let glyphs = super::laid_out_glyphs(&node, host.faces(), &mut layout, "مرحبا", 0.0)
            .expect("placed glyphs");
        assert!(!glyphs.is_empty());
        assert!(
            glyphs.iter().all(|glyph| glyph
                .source
                .as_ref()
                .is_some_and(|source| source.family == "Shard Family" && source.file == 1)),
            "every glyph comes from the shard file"
        );
        let shaped = crate::text::shape::shape_text(host.faces(), &host, &node)
            .expect("shaped saved glyphs");
        assert!(
            shaped.glyphs.iter().all(|glyph| glyph.commands.is_some()),
            "the shard outlines every glyph"
        );
    }

    #[test]
    fn an_owned_face_draws_and_outlines() {
        let data = bundled_faces()
            .iter()
            .find(|face| face.family == "Inter" && face.style == "Regular")
            .map(|face| face.data)
            .expect("the bundled Inter file");
        let mut faces = core_font_host::Faces::new().expect("faces");
        faces
            .register_owned("Owned Face", "Regular", Arc::from(data))
            .expect("owned face registers");
        let host = FontHost::from_faces(faces);
        let node = text_node("Hello", "Owned Face");
        let options = ParagraphOptions {
            half_leading: true,
            ..ParagraphOptions::default()
        };
        let mut layout = host.layout(&node, &options).expect("lays out");
        let glyphs = super::laid_out_glyphs(&node, host.faces(), &mut layout, "Hello", 0.0)
            .expect("placed glyphs");
        assert!(
            glyphs.iter().all(|glyph| glyph
                .source
                .as_ref()
                .is_some_and(|source| source.family == "Owned Face" && source.file == 0)),
            "every glyph comes from the owned face"
        );
        let shaped = crate::text::shape::shape_text(host.faces(), &host, &node)
            .expect("shaped saved glyphs");
        assert!(!shaped.glyphs.is_empty());
        assert!(
            shaped.glyphs.iter().all(|glyph| glyph.commands.is_some()),
            "owned face outlines every glyph"
        );
    }
}
