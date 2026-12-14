//! `text/font/harfbuzz.ts`'s `glyphCommands`/`fontHasGlyphSync` and `text/outlines.ts`'s
//! `getTextOutlineSupport`: a glyph's outline in font units, whether a face covers a character,
//! and whether the loaded faces can outline a text layer at all. Everything reads the HarfBuzz
//! bundled with the Skia build through `src/shim.cpp`, one implementation for the font host, the
//! renderer and the engine's path operations.

use scene_graph::scene::shared_styles::range_font_style;
use scene_graph::types::{Field, JsString, NodeType, SceneNode, StyleRun};
use sg_font_style::{face_load_key, standard_style_name, style_spelling};

use crate::fonts::Faces;
use crate::paragraph::text_units;

/// One command of a glyph's outline, in font units: `kind` 0 close, 1 move, 2 line, 3
/// quadratic, 4 cubic; `count` coordinates used.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OutlineCommand {
    pub kind: u8,
    pub count: u8,
    pub coords: [f64; 6],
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

    /// Shapes UTF-16 `text` into `[glyph, cluster, advance]` triples in font units; returns the
    /// glyph count, or -1 when `capacity` cannot hold them.
    fn pd_hb_shape(
        font_data: *const u8,
        font_size: usize,
        axis_tags: *const u32,
        axis_values: *const f32,
        axis_count: usize,
        text: *const u16,
        text_length: usize,
        out: *mut f64,
        capacity: usize,
    ) -> i64;
}

/// A four-character axis tag as HarfBuzz reads it.
fn tag_of(axis: &str) -> u32 {
    let bytes = axis.as_bytes();
    let at = |index: usize| u32::from(*bytes.get(index).unwrap_or(&b' '));
    (at(0) << 24) | (at(1) << 16) | (at(2) << 8) | at(3)
}

/// The design axes as the shim's arrays.
fn axes(variations: &[(String, f64)]) -> (Vec<u32>, Vec<f32>) {
    (
        variations.iter().map(|(axis, _)| tag_of(axis)).collect(),
        variations.iter().map(|(_, value)| *value as f32).collect(),
    )
}

/// `glyphCommands`' outline: `glyph_id` of the face drawn from `family`'s `style` file, at the
/// design axes `variations` set, in font units.
#[expect(
    unsafe_code,
    reason = "the C shim draws the outline; every pointer passed lives for the call"
)]
pub fn glyph_outline(
    faces: &Faces,
    family: &str,
    style: &str,
    variations: &[(String, f64)],
    glyph_id: u16,
) -> Option<Vec<OutlineCommand>> {
    let data = faces.loaded_data(family, style)?;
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
            if capacity >= 1 << 20 {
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

/// One glyph of a shaped segment: its id, the UTF-16 index it starts at and its advance in font
/// units, as `shapedAdvancesSync` reads them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShapedAdvance {
    pub id: u16,
    pub cluster: usize,
    pub advance: f64,
}

/// `shapeText`'s glyphs of `text` in the face drawn from `family`'s `style` file at `variations`:
/// HarfBuzz's default features, UTF-16 clusters, advances in font units.
#[expect(
    unsafe_code,
    reason = "the C shim shapes the segment; every pointer passed lives for the call"
)]
pub fn shape_segment(
    faces: &Faces,
    family: &str,
    style: &str,
    variations: &[(String, f64)],
    text: &[u16],
) -> Option<Vec<ShapedAdvance>> {
    let data = faces.loaded_data(family, style)?;
    let (tags, values) = axes(variations);
    let mut capacity = text.len() + 16;
    loop {
        let mut out = vec![0.0_f64; capacity * 3];
        // SAFETY: `data` and `text` outlive the call, `tags` and `values` hold `tags.len()`
        // entries, and `out` holds `capacity * 3` doubles the shim may write.
        let written = unsafe {
            pd_hb_shape(
                data.as_ptr(),
                data.len(),
                tags.as_ptr(),
                values.as_ptr(),
                tags.len(),
                text.as_ptr(),
                text.len(),
                out.as_mut_ptr(),
                capacity * 3,
            )
        };
        if written < 0 {
            if capacity >= 1 << 20 {
                return None;
            }
            capacity <<= 1;
            continue;
        }
        let mut glyphs = Vec::with_capacity(written as usize);
        for index in 0..written as usize {
            glyphs.push(ShapedAdvance {
                id: out[index * 3] as u16,
                cluster: out[index * 3 + 1] as usize,
                advance: out[index * 3 + 2],
            });
        }
        return Some(glyphs);
    }
}

/// `fontHasGlyphSync(family, style, char)`: `glyphIndex(parsed, char) !== 0`.
#[expect(
    unsafe_code,
    reason = "the C shim reads the cmap; `data` outlives the call"
)]
pub fn font_has_glyph(faces: &Faces, family: &str, style: &str, character: char) -> bool {
    let Some(data) = faces.loaded_data(family, style) else {
        return false;
    };
    // SAFETY: `data` outlives the call and the shim only reads it.
    unsafe { pd_hb_glyph_index(data.as_ptr(), data.len(), u32::from(character)) != 0 }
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
        .any(|(family, style)| faces.loaded_data(family, style).is_none())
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
