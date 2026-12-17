//! `text/font/harfbuzz.ts`'s `glyphCommands`/`fontHasGlyphSync` and `text/outlines.ts`'s
//! `getTextOutlineSupport`/`textNodeToOutlineLayout`: a glyph's outline in font units, whether a
//! face covers a character, whether the loaded faces can outline a text layer at all, and the
//! HarfBuzz-shaped outline layout fallback for path text and text a shaped paragraph cannot
//! outline. Everything reads the HarfBuzz bundled with the Skia build through `src/shim.cpp`, one
//! implementation for the font host, the renderer and the engine's path operations.

use scene_graph::scene::geometry::text_overflow::text_vertical_offset;
use scene_graph::scene::shared_styles::range_font_style;
use scene_graph::types::{
    Field, JsString, NodeType, SceneNode, SceneNodeTextAlignHorizontal, StyleRun, TextAutoResize,
    TextLength, TextLengthUnit,
};
use sg_font_style::{face_load_key, standard_style_name, style_spelling};

use crate::fonts::{DEFAULT_FONT_FAMILY, DEFAULT_FONT_SIZE, Faces};
use crate::paragraph::{drawn_variations, line_height_pixels, text_length_pixels, text_units};

/// One command of a glyph's outline, in font units: `kind` 0 close, 1 move, 2 line, 3
/// quadratic, 4 cubic; `count` coordinates used.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OutlineCommand {
    pub kind: u8,
    pub count: u8,
    pub coords: [f64; 6],
}

/// A glyph's outline in the text's box: its commands in font units, the scale its face draws at
/// (`fontSize / upem`, as `glyphCommands` applies it) and where its pen sits.
#[derive(Clone, Debug, PartialEq)]
pub struct TextOutlineGlyph {
    pub commands: Vec<OutlineCommand>,
    pub x: f64,
    pub y: f64,
    pub scale: f64,
}

/// `TextOutlineLayout` (`text/outlines.ts:29`): the glyphs laid out by `textNodeToOutlineLayout`
/// and the widest line and total height they span.
#[derive(Clone, Debug, PartialEq)]
pub struct TextOutlineLayout {
    pub glyphs: Vec<TextOutlineGlyph>,
    pub width: f64,
    pub height: f64,
}

#[expect(
    unsafe_code,
    reason = "HarfBuzz's outlines are what the TS reads, and the C shim is the only way to them"
)]
unsafe extern "C" {
    /// Draws `glyph` of the font at `font_data` into `out` as `[kind, count, coords...]`
    /// doubles; returns the doubles written, or -1 when `capacity` cannot hold them.
    fn pd_hb_outline(
        font_data: *const u8,
        font_size: usize,
        axis_tags: *const u32,
        axis_values: *const f32,
        axis_count: usize,
        glyph: u32,
        out: *mut f64,
        capacity: usize,
    ) -> i64;

    /// The nominal glyph of `codepoint`, or 0 when the font has none.
    fn pd_hb_glyph_index(font_data: *const u8, font_size: usize, codepoint: u32) -> u32;

    /// The units per em of the font at `font_data`.
    fn pd_hb_upem(font_data: *const u8, font_size: usize) -> u32;

    /// Shapes UTF-16 `text` into `[glyph, cluster, advance, x_offset, y_offset]` tuples in font
    /// units; returns the glyph count, or -1 when `capacity` cannot hold them.
    fn pd_hb_shape(
        font_data: *const u8,
        font_size: usize,
        axis_tags: *const u32,
        axis_values: *const f32,
        axis_count: usize,
        has_direction: i32,
        rtl: i32,
        language: *const u8,
        feature_tags: *const u32,
        feature_values: *const u32,
        feature_starts: *const u32,
        feature_ends: *const u32,
        feature_count: usize,
        text: *const u16,
        text_length: usize,
        out: *mut f64,
        capacity: usize,
    ) -> i64;
}

/// One OpenType feature set for shaping: its four-character tag, value, and the UTF-16 run-text
/// range it applies to (`None` for all of it), as `ShapingFeature` (`harfbuzz.ts:296`).
#[derive(Clone, Debug, PartialEq)]
pub struct ShapingFeature {
    pub tag: String,
    pub value: u32,
    pub start: Option<usize>,
    pub end: Option<usize>,
}

/// How a segment is shaped, apart from the font and its axes (`ShapingOptions`, `harfbuzz.ts:307`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ShapingOptions {
    pub features: Vec<ShapingFeature>,
    pub rtl: Option<bool>,
    pub language: Option<String>,
}

/// JS `/\s/.test(character)` for one character: the WhiteSpace and LineTerminator set, which
/// excludes U+0085 and includes U+FEFF.
pub fn is_js_whitespace(character: char) -> bool {
    matches!(
        u32::from(character),
        0x0009..=0x000d
            | 0x0020
            | 0x00a0
            | 0x1680
            | 0x2000..=0x200a
            | 0x2028
            | 0x2029
            | 0x202f
            | 0x205f
            | 0x3000
            | 0xfeff
    )
}

/// A four-character axis tag as harfbuzzjs's `hb_tag` reads it: `charCodeAt(i) & 255` per UTF-16
/// code unit, with missing positions 0.
fn tag_of(axis: &str) -> u32 {
    let mut units = axis.encode_utf16();
    let mut at = || u32::from(units.next().unwrap_or(0) & 0xff);
    (at() << 24) | (at() << 16) | (at() << 8) | at()
}

/// The design axes as the shim's arrays.
fn axes(variations: &[(String, f64)]) -> (Vec<u32>, Vec<f32>) {
    (
        variations.iter().map(|(axis, _)| tag_of(axis)).collect(),
        variations.iter().map(|(_, value)| *value as f32).collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::{pd_hb_outline, pd_hb_shape, tag_of};

    #[test]
    fn a_tag_follows_harfbuzzjs_utf16_units_and_zero_padding() {
        // `hb_tag` reads `charCodeAt(i) & 255`; missing positions are 0, not spaces.
        assert_eq!(tag_of("sm"), 0x736d_0000);
        assert_eq!(tag_of("liga"), 0x6c69_6761);
        // Non-ASCII is read as UTF-16 code units, not UTF-8 bytes.
        assert_eq!(tag_of("é"), 0xe900_0000);
        assert_eq!(tag_of("😀"), 0x3d00_0000);
    }

    #[test]
    #[expect(
        unsafe_code,
        reason = "calls the C shim directly with counts that force hb_malloc to fail"
    )]
    fn an_allocation_failure_returns_without_indexing_null() {
        let data: [u8; 0] = [];
        let tags = [0u32; 1];
        let values = [0.0f32; 1];
        let features = [0u32; 1];
        let mut out = [0.0f64; 8];
        // SAFETY: pointers are valid for their declared lengths; the huge counts are chosen so
        // the shim's hb_malloc fails before it reads past them.
        unsafe {
            assert_eq!(
                pd_hb_outline(
                    data.as_ptr(),
                    0,
                    tags.as_ptr(),
                    values.as_ptr(),
                    1usize << 50,
                    0,
                    out.as_mut_ptr(),
                    out.len(),
                ),
                -2
            );
            assert_eq!(
                pd_hb_shape(
                    data.as_ptr(),
                    0,
                    tags.as_ptr(),
                    values.as_ptr(),
                    0,
                    0,
                    0,
                    std::ptr::null(),
                    features.as_ptr(),
                    features.as_ptr(),
                    features.as_ptr(),
                    features.as_ptr(),
                    1usize << 50,
                    std::ptr::null(),
                    0,
                    out.as_mut_ptr(),
                    out.len(),
                ),
                -2
            );
        }
    }
}

/// `glyphCommands`' outline: `glyph_id` of the face drawn from `family`'s `style` file, at the
/// design axes `variations` set, in font units.
pub fn glyph_outline(
    faces: &Faces,
    family: &str,
    style: &str,
    variations: &[(String, f64)],
    glyph_id: u16,
) -> Option<Vec<OutlineCommand>> {
    let data = faces.loaded_bytes(family, style)?;
    glyph_outline_data(data, variations, glyph_id)
}

/// `glyphCommands`' outline from a font file's bytes, at `variations`, in font units.
#[expect(
    unsafe_code,
    reason = "the C shim draws the outline; every pointer passed lives for the call"
)]
pub fn glyph_outline_data(
    data: &[u8],
    variations: &[(String, f64)],
    glyph_id: u16,
) -> Option<Vec<OutlineCommand>> {
    let (tags, values) = axes(variations);
    let mut capacity = 2048usize;
    loop {
        let mut out = vec![0.0_f64; capacity];
        // SAFETY: `data` outlives the call, `tags` and `values` hold `tags.len()` entries, and
        // `out` holds `capacity` doubles the shim may write.
        let written = unsafe {
            pd_hb_outline(
                data.as_ptr(),
                data.len(),
                tags.as_ptr(),
                values.as_ptr(),
                tags.len(),
                u32::from(glyph_id),
                out.as_mut_ptr(),
                capacity,
            )
        };
        if written < 0 {
            if written == -2 || capacity >= 1 << 20 {
                return None;
            }
            capacity <<= 1;
            continue;
        }
        let mut commands = Vec::new();
        let mut at = 0usize;
        while at + 2 <= written as usize {
            let kind = out[at] as u8;
            let count = out[at + 1] as usize;
            at += 2;
            let mut coords = [0.0_f64; 6];
            for (index, coord) in coords.iter_mut().take(count.min(6)).enumerate() {
                *coord = *out.get(at + index)?;
            }
            at += count;
            commands.push(OutlineCommand {
                kind,
                count: count.min(6) as u8,
                coords,
            });
        }
        return Some(commands);
    }
}

/// One glyph of a shaped segment: its id, the UTF-16 index it starts at, its advance and its
/// placement offsets in font units, as `shapeText` (`harfbuzz.ts`) returns them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShapedAdvance {
    pub id: u16,
    pub cluster: usize,
    pub advance: f64,
    pub x_offset: f64,
    pub y_offset: f64,
}

/// `shapeText`'s glyphs of `text` in the face drawn from `family`'s `style` file at `variations`:
/// UTF-16 clusters, advances and offsets in font units, shaped with `shaping`.
pub fn shape_segment(
    faces: &Faces,
    family: &str,
    style: &str,
    variations: &[(String, f64)],
    text: &[u16],
    shaping: &ShapingOptions,
) -> Option<Vec<ShapedAdvance>> {
    let data = faces.loaded_bytes(family, style)?;
    shape_segment_data(data, variations, text, shaping)
}

/// `shapeText`'s glyphs of `text` from a font file's bytes, at `variations`, with `shaping`.
#[expect(
    unsafe_code,
    reason = "the C shim shapes the segment; every pointer passed lives for the call"
)]
pub fn shape_segment_data(
    data: &[u8],
    variations: &[(String, f64)],
    text: &[u16],
    shaping: &ShapingOptions,
) -> Option<Vec<ShapedAdvance>> {
    let (tags, values) = axes(variations);
    let feature_tags: Vec<u32> = shaping
        .features
        .iter()
        .map(|feature| tag_of(&feature.tag))
        .collect();
    let feature_values: Vec<u32> = shaping
        .features
        .iter()
        .map(|feature| feature.value)
        .collect();
    let feature_starts: Vec<u32> = shaping
        .features
        .iter()
        .map(|feature| feature.start.map_or(0, |start| start as u32))
        .collect();
    let feature_ends: Vec<u32> = shaping
        .features
        .iter()
        .map(|feature| feature.end.map_or(u32::MAX, |end| end as u32))
        .collect();
    let language = shaping
        .language
        .as_deref()
        .filter(|language| !language.is_empty())
        .map(|language| {
            let mut bytes = language.as_bytes().to_vec();
            bytes.push(0);
            bytes
        });
    let language_ptr = language
        .as_ref()
        .map_or(std::ptr::null(), |bytes| bytes.as_ptr());
    let has_direction = i32::from(shaping.rtl.is_some());
    let rtl = i32::from(shaping.rtl == Some(true));
    let mut capacity = text.len() + 16;
    loop {
        let mut out = vec![0.0_f64; capacity * 5];
        // SAFETY: `data`, `text`, `tags`, `values`, the feature arrays and `language` outlive the
        // call, they hold the lengths passed, and `out` holds `capacity * 5` doubles the shim may
        // write.
        let written = unsafe {
            pd_hb_shape(
                data.as_ptr(),
                data.len(),
                tags.as_ptr(),
                values.as_ptr(),
                tags.len(),
                has_direction,
                rtl,
                language_ptr,
                feature_tags.as_ptr(),
                feature_values.as_ptr(),
                feature_starts.as_ptr(),
                feature_ends.as_ptr(),
                feature_tags.len(),
                text.as_ptr(),
                text.len(),
                out.as_mut_ptr(),
                capacity * 5,
            )
        };
        if written < 0 {
            if written == -2 || capacity >= 1 << 20 {
                return None;
            }
            capacity <<= 1;
            continue;
        }
        let mut glyphs = Vec::with_capacity(written as usize);
        for index in 0..written as usize {
            glyphs.push(ShapedAdvance {
                id: out[index * 5] as u16,
                cluster: out[index * 5 + 1] as usize,
                advance: out[index * 5 + 2],
                x_offset: out[index * 5 + 3],
                y_offset: out[index * 5 + 4],
            });
        }
        return Some(glyphs);
    }
}

/// `fontHasGlyphSync(family, style, char)`: `glyphIndex(parsed, char) !== 0`.
pub fn font_has_glyph(faces: &Faces, family: &str, style: &str, character: char) -> bool {
    let Some(data) = faces.loaded_bytes(family, style) else {
        return false;
    };
    glyph_index_data(data, character) != 0
}

/// `glyphIndex(parsed, character)`: the glyph a font file maps `character` to, 0 when it has none.
#[expect(
    unsafe_code,
    reason = "the C shim reads the cmap; `data` outlives the call"
)]
pub fn glyph_index_data(data: &[u8], character: char) -> u16 {
    // SAFETY: `data` outlives the call and the shim only reads it.
    unsafe { pd_hb_glyph_index(data.as_ptr(), data.len(), u32::from(character)) as u16 }
}

/// The units per em of a font file's bytes (`parsed.face.upem`).
#[expect(
    unsafe_code,
    reason = "the C shim reads the font header; `data` outlives the call"
)]
pub fn font_units_per_em_data(data: &[u8]) -> f64 {
    // SAFETY: `data` outlives the call and the shim only reads it.
    f64::from(unsafe { pd_hb_upem(data.as_ptr(), data.len()) })
}

/// `faceStyleKey({ fontWeight, italic, fontStyle })` (`scene-graph/font-style.ts:149`): the
/// weight's load key, unless the face has a name the weight cannot pick.
fn face_style_key(weight: f64, italic: bool, font_style: Option<&JsString>) -> String {
    let key = face_load_key(weight, italic);
    let Some(name) = font_style.filter(|name| !name.0.is_empty()) else {
        return key;
    };
    let spelled = style_spelling(&String::from_utf16_lossy(&name.0));
    let picks_weight = [
        style_spelling(&key),
        style_spelling(&standard_style_name(weight, italic)),
    ]
    .contains(&spelled);
    if picks_weight {
        key
    } else {
        String::from_utf16_lossy(&name.0)
    }
}

/// `textFontFace(node, style)`: the family and load style the face at one character is read in.
fn text_face(node: &SceneNode, style: Option<&StyleRun>) -> (String, String) {
    let weight = match style.map(|run| &run.style.font_weight) {
        Some(Field::Value(weight)) => *weight,
        _ => match node.font_weight {
            Field::Value(weight) if weight != 0.0 && !weight.is_nan() => weight,
            _ => 400.0,
        },
    };
    let italic = match style.map(|run| &run.style.italic) {
        Some(Field::Value(italic)) => *italic,
        _ => node.italic.value().copied().unwrap_or(false),
    };
    let family = match style.map(|run| &run.style.font_family) {
        Some(Field::Value(family)) if !family.0.is_empty() => String::from_utf16_lossy(&family.0),
        _ => match &node.font_family {
            Field::Value(family) if !family.0.is_empty() => String::from_utf16_lossy(&family.0),
            _ => crate::fonts::DEFAULT_FONT_FAMILY.to_owned(),
        },
    };
    let named = match style {
        Some(run) => range_font_style(node, &run.style),
        None => node.font_style.clone(),
    };
    let named = named.value().and_then(Option::as_ref);
    let key = face_style_key(weight, italic, named);
    (family, key)
}

/// The run covering character `index`, as `textStyleAt` picks it: the first one holding it.
fn run_at(runs: &[StyleRun], index: usize) -> Option<&StyleRun> {
    runs.iter()
        .find(|run| index as f64 >= run.start && (index as f64) < run.start + run.length)
}

/// The complex scripts whose glyphs the outline path refuses (`COMPLEX_SCRIPT_PATTERN`).
fn is_complex_script(unit: u16) -> bool {
    matches!(unit, 0x0590..=0x08ff | 0x0900..=0x0dff | 0xfb1d..=0xfdff | 0xfe70..=0xfeff)
}

/// `getTextOutlineSupport(node).supported` (`text/outlines.ts:138`): the layer is text it can
/// draw, every face it draws with is loaded, and every character has a glyph in that face (the
/// script fallbacks are empty headlessly, as the TS font manager's are until a pack loads).
pub fn text_outline_supported(faces: &Faces, node: &SceneNode) -> bool {
    if node.type_.value() != Some(&NodeType::Text) {
        return false;
    }
    let text = text_units(node);
    if text.is_empty() {
        return false;
    }
    if text.iter().copied().any(is_complex_script) {
        return false;
    }
    let runs = node.style_runs.value().map_or(&[][..], |runs| &runs[..]);
    let faces_at: Vec<(String, String)> = (0..text.len())
        .map(|index| text_face(node, run_at(runs, index)))
        .collect();
    if faces_at
        .iter()
        .any(|(family, style)| faces.loaded_bytes(family, style).is_none())
    {
        return false;
    }
    for (index, unit) in text.iter().copied().enumerate() {
        if unit == u16::from(b'\n') {
            continue;
        }
        let Some(character) = char::from_u32(u32::from(unit)) else {
            return false;
        };
        let (family, style) = &faces_at[index];
        if !font_has_glyph(faces, family, style, character) {
            return false;
        }
    }
    true
}

/// The resolved style of one character for `textNodeToOutlineLayout` (`text/outlines.ts:36`).
#[derive(Clone, Debug)]
struct TextOutlineStyle {
    font_family: String,
    face_key: String,
    font_size: f64,
    letter_spacing_px: f64,
    variations: Vec<(String, f64)>,
}

impl TextOutlineStyle {
    /// `styleKey(style)` equality: same family, face key, font size, letter spacing in px, and
    /// variation axes in order.
    fn same_key(&self, other: &Self) -> bool {
        self.font_family == other.font_family
            && self.face_key == other.face_key
            && self.font_size == other.font_size
            && self.letter_spacing_px == other.letter_spacing_px
            && self.variations == other.variations
    }
}

/// `baseTextStyle(node)` / `textStyleAt(node, index)` (`text/outlines.ts:62,85`).
fn outline_style_at(faces: &Faces, node: &SceneNode, index: usize) -> TextOutlineStyle {
    let runs = node.style_runs.value().map_or(&[][..], |runs| &runs[..]);
    let run = run_at(runs, index);
    let font_family = match run.map(|item| &item.style.font_family) {
        Some(Field::Value(family)) if !family.0.is_empty() => String::from_utf16_lossy(&family.0),
        _ => match &node.font_family {
            Field::Value(family) if !family.0.is_empty() => String::from_utf16_lossy(&family.0),
            _ => DEFAULT_FONT_FAMILY.to_owned(),
        },
    };
    let font_size = run
        .and_then(|item| item.style.font_size.value().copied())
        .or_else(|| node.font_size.value().copied())
        .unwrap_or(DEFAULT_FONT_SIZE);
    let weight = run
        .and_then(|item| item.style.font_weight.value().copied())
        .or_else(|| node.font_weight.value().copied())
        .unwrap_or(400.0);
    let italic = run
        .and_then(|item| item.style.italic.value().copied())
        .unwrap_or_else(|| node.italic.value().copied().unwrap_or(false));
    let named = match run {
        Some(item) => range_font_style(node, &item.style),
        None => node.font_style.clone(),
    };
    let face_key = face_style_key(weight, italic, named.value().and_then(Option::as_ref));
    let letter_spacing = run
        .and_then(|item| item.style.letter_spacing.value().cloned())
        .or_else(|| node.letter_spacing.value().cloned())
        .unwrap_or(TextLength {
            unit: TextLengthUnit::Percent,
            value: 0.0,
        });
    let letter_spacing_px = text_length_pixels(&letter_spacing, font_size);
    let raw_variations = run
        .and_then(|item| item.style.font_variations.value().cloned())
        .or_else(|| node.font_variations.value().cloned())
        .unwrap_or_default();
    let optical = run
        .and_then(|item| item.style.optical_size_from_font_size.value().copied())
        .unwrap_or_else(|| {
            node.optical_size_from_font_size
                .value()
                .copied()
                .unwrap_or(false)
        });
    let variations = drawn_variations(
        faces,
        &font_family,
        weight,
        italic,
        &face_key,
        font_size,
        &raw_variations,
        optical,
    );
    TextOutlineStyle {
        font_family,
        face_key,
        font_size,
        letter_spacing_px,
        variations,
    }
}

/// `resolvedGlyphStyle(style, char)` (`text/outlines.ts:103`): checks the style's own face (the
/// script fallback families are empty headlessly, as in `text_outline_supported`).
fn resolved_glyph_style(
    faces: &Faces,
    style: TextOutlineStyle,
    unit: u16,
) -> Option<TextOutlineStyle> {
    let character = char::from_u32(u32::from(unit))?;
    if font_has_glyph(faces, &style.font_family, &style.face_key, character) {
        Some(style)
    } else {
        None
    }
}

/// `lineHeight(node)` (`text/outlines.ts:159`).
fn outline_line_height(node: &SceneNode) -> f64 {
    let font_size = node.font_size.value().copied().unwrap_or(DEFAULT_FONT_SIZE);
    line_height_pixels(node.line_height.value().and_then(Option::as_ref), font_size)
        .unwrap_or_else(|| (font_size * 1.2).ceil())
}

struct TextLine<'a> {
    text: &'a [u16],
    start: usize,
}

/// `hardTextLines(text)` (`text/outlines.ts:168`): splits UTF-16 `text` on `\n`.
fn hard_text_lines(text: &[u16]) -> Vec<TextLine<'_>> {
    let mut lines = Vec::new();
    let mut start = 0usize;
    for (index, &unit) in text.iter().enumerate() {
        if unit == u16::from(b'\n') {
            lines.push(TextLine {
                text: &text[start..index],
                start,
            });
            start = index + 1;
        }
    }
    lines.push(TextLine {
        text: &text[start..],
        start,
    });
    lines
}

struct StyleSegment {
    start: usize,
    end: usize,
    style: TextOutlineStyle,
}

/// `styleSegments(node, line)` (`text/outlines.ts:185`).
fn style_segments(
    faces: &Faces,
    node: &SceneNode,
    line: &TextLine<'_>,
) -> Option<Vec<StyleSegment>> {
    let mut segments: Vec<StyleSegment> = Vec::new();
    for (index, &unit) in line.text.iter().enumerate() {
        let style = resolved_glyph_style(
            faces,
            outline_style_at(faces, node, line.start + index),
            unit,
        )?;
        if let Some(last) = segments.last_mut()
            && last.style.same_key(&style)
        {
            last.end = index + 1;
        } else {
            segments.push(StyleSegment {
                start: index,
                end: index + 1,
                style,
            });
        }
    }
    Some(segments)
}

/// The `fontSize / upem` scale factor of a loaded face.
fn face_scale(faces: &Faces, style: &TextOutlineStyle) -> Option<f64> {
    let data = faces.loaded_bytes(&style.font_family, &style.face_key)?;
    let upem = font_units_per_em_data(data);
    (upem > 0.0).then(|| style.font_size / upem)
}

/// `characterAdvances(node, line)` (`text/outlines.ts:201`): each UTF-16 code unit's shaped
/// advance plus letter spacing, with kerning and ligatures attributed to each glyph's cluster.
fn character_advances(faces: &Faces, node: &SceneNode, line: &TextLine<'_>) -> Option<Vec<f64>> {
    let segments = style_segments(faces, node, line)?;
    let mut advances = vec![0.0_f64; line.text.len()];
    for segment in &segments {
        let scale = face_scale(faces, &segment.style)?;
        let glyphs = shape_segment(
            faces,
            &segment.style.font_family,
            &segment.style.face_key,
            &segment.style.variations,
            &line.text[segment.start..segment.end],
            &ShapingOptions::default(),
        )?;
        for glyph in glyphs {
            if let Some(slot) = advances.get_mut(segment.start + glyph.cluster) {
                *slot += glyph.advance * scale + segment.style.letter_spacing_px;
            }
        }
    }
    Some(advances)
}

/// JS `/\s/.test(char)` on a single UTF-16 code unit.
fn is_js_whitespace_unit(unit: u16) -> bool {
    char::from_u32(u32::from(unit)).is_some_and(is_js_whitespace)
}

/// `wrapLine(node, line)` (`text/outlines.ts:220`).
fn wrap_line<'a>(faces: &Faces, node: &SceneNode, line: TextLine<'a>) -> Vec<TextLine<'a>> {
    let width = node.width.value().copied().unwrap_or(0.0);
    if line.text.is_empty() || width <= 0.0 {
        return vec![line];
    }
    let Some(advances) = character_advances(faces, node, &line) else {
        return vec![line];
    };
    let mut result = Vec::new();
    let mut line_start = 0usize;
    let mut cursor = 0.0_f64;
    let mut last_break: Option<usize> = None;
    let mut index = 0usize;

    while index < line.text.len() {
        cursor += advances[index];
        if is_js_whitespace_unit(line.text[index]) {
            last_break = Some(index + 1);
        }
        if cursor <= width || index == line_start {
            index += 1;
            continue;
        }
        let break_index = match last_break {
            Some(pos) if pos > line_start => pos,
            _ => index,
        };
        result.push(TextLine {
            text: &line.text[line_start..break_index],
            start: line.start + line_start,
        });
        line_start = break_index;
        index = break_index;
        cursor = 0.0;
        last_break = None;
    }

    result.push(TextLine {
        text: &line.text[line_start..],
        start: line.start + line_start,
    });
    result
}

/// `textLines(node)` (`text/outlines.ts:248`).
fn text_lines<'a>(faces: &Faces, node: &SceneNode, text: &'a [u16]) -> Vec<TextLine<'a>> {
    let hard_lines = hard_text_lines(text);
    if matches!(
        node.text_auto_resize.value(),
        Some(TextAutoResize::WidthAndHeight)
    ) {
        return hard_lines;
    }
    hard_lines
        .into_iter()
        .flat_map(|line| wrap_line(faces, node, line))
        .collect()
}

/// `lineOffsetX(node, width)` (`text/outlines.ts:254`).
fn line_offset_x(node: &SceneNode, width: f64) -> f64 {
    let node_width = node.width.value().copied().unwrap_or(0.0);
    match node.text_align_horizontal.value() {
        Some(SceneNodeTextAlignHorizontal::Center) => ((node_width - width) / 2.0).max(0.0),
        Some(SceneNodeTextAlignHorizontal::Right) => (node_width - width).max(0.0),
        _ => 0.0,
    }
}

/// `lineGlyphs(node, line, baseline, xOffset)` (`text/outlines.ts:265`).
fn line_glyphs(
    faces: &Faces,
    node: &SceneNode,
    line: &TextLine<'_>,
    baseline: f64,
    x_offset: f64,
) -> Option<(Vec<TextOutlineGlyph>, f64)> {
    let segments = style_segments(faces, node, line)?;
    let mut glyphs = Vec::new();
    let mut cursor_x = x_offset;

    for segment in &segments {
        let scale = face_scale(faces, &segment.style)?;
        let shaped = shape_segment(
            faces,
            &segment.style.font_family,
            &segment.style.face_key,
            &segment.style.variations,
            &line.text[segment.start..segment.end],
            &ShapingOptions::default(),
        )?;
        for glyph in shaped {
            let data = faces.loaded_bytes(&segment.style.font_family, &segment.style.face_key)?;
            let commands = glyph_outline_data(data, &segment.style.variations, glyph.id)?;
            let offset_x = glyph.x_offset * scale;
            let offset_y = 0.0 - glyph.y_offset * scale;
            glyphs.push(TextOutlineGlyph {
                commands,
                x: cursor_x + offset_x,
                y: baseline + offset_y,
                scale,
            });
            cursor_x += glyph.advance * scale + segment.style.letter_spacing_px;
        }
    }

    Some((glyphs, cursor_x - x_offset))
}

/// `textNodeToOutlineLayout(node)` (`text/outlines.ts:294`): the HarfBuzz-shaped outline layout
/// fallback used when paragraph shaping cannot represent the text (path text, length-changing
/// `textCase`, or runs whose shaped paragraph cannot outline).
pub fn text_node_to_outline_layout(faces: &Faces, node: &SceneNode) -> Option<TextOutlineLayout> {
    if !text_outline_supported(faces, node) {
        return None;
    }
    let text = text_units(node);
    let lines = text_lines(faces, node, text);
    let line_h = outline_line_height(node);
    let content_height = lines.len() as f64 * line_h;
    let y_offset = text_vertical_offset(node, content_height);
    let mut glyphs = Vec::new();
    let mut max_width = 0.0_f64;

    for (line_index, line) in lines.iter().enumerate() {
        let baseline = y_offset + line_index as f64 * line_h + line_h;
        let (mut measured_glyphs, width) = line_glyphs(faces, node, line, baseline, 0.0)?;
        let x_offset = line_offset_x(node, width);
        max_width = max_width.max(width);
        if x_offset != 0.0 {
            for glyph in &mut measured_glyphs {
                glyph.x += x_offset;
            }
        }
        glyphs.extend(measured_glyphs);
    }

    Some(TextOutlineLayout {
        glyphs,
        width: max_width,
        height: content_height,
    })
}
