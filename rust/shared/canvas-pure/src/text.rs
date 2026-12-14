//! Port of `packages/core/src/canvas/text/{derived,font-families,ink,keycap,utf8}.ts`
//! and `packages/core/src/canvas/text/paragraph/inputs.ts`.

use std::collections::HashSet;

use serde_json::{Map, Value};

use crate::js_helpers::{
    is_js_truthy, is_nullish, js_math_round, js_max, js_min, js_num_value, js_undefined, prop,
    prop_f64,
};

/// `DEFAULT_FONT_FAMILY` (`packages/core/src/constants.ts:61`).
pub const DEFAULT_FONT_FAMILY: &str = "Inter";

/// `EMOJI_METRICS_FAMILY` (`packages/core/src/text/emoji.ts:8`).
pub const EMOJI_METRICS_FAMILY: &str = "Pairdraw Emoji Metrics";

/// `COMBINING_KEYCAP` (`text/keycap.ts:9`).
pub const COMBINING_KEYCAP: char = '\u{20E3}';

/// `ZERO_WIDTH_SPACE` (`text/keycap.ts:12`).
const ZERO_WIDTH_SPACE: char = '\u{200B}';

/// `PARAGRAPH_INPUT_KEYS` (`text/paragraph/inputs.ts:7`).
pub const PARAGRAPH_INPUT_KEYS: &[&str] = &[
    "text",
    "fontFamily",
    "fontSize",
    "fontWeight",
    "italic",
    "fontStyle",
    "styleRuns",
    "fontVariations",
    "opticalSizeFromFontSize",
    "fontFeatures",
    "textLanguage",
    "textDirection",
    "textCase",
    "letterSpacing",
    "lineHeight",
    "textAlignHorizontal",
    "leadingTrim",
    "textDecoration",
    "textDecorationStyle",
    "textDecorationThickness",
    "textDecorationFills",
    "textDecorationSkipInk",
    "textUnderlineOffset",
    "textTruncation",
    "maxLines",
    "textParagraphs",
    "listSpacing",
    "paragraphSpacing",
    "paragraphIndent",
    "hangingList",
    "textAutoResize",
    "width",
    "height",
    "minWidth",
    "maxWidth",
];

const BOX_SIZE_KEYS: &[&str] = &["width", "height", "minWidth", "maxWidth"];

/// `changesShaping` (`text/paragraph/inputs.ts:62`).
pub fn changes_shaping(keys: &[&str]) -> bool {
    keys.iter()
        .any(|k| !BOX_SIZE_KEYS.contains(k) && PARAGRAPH_INPUT_KEYS.contains(k))
}

/// `snapDerivedGlyphBaseline` (`text/derived.ts:46`).
pub fn snap_derived_glyph_baseline(y: f64) -> f64 {
    js_math_round(y)
}

/// `laidOutText` (`text/keycap.ts:19`).
pub fn laid_out_text(text: &str) -> String {
    if text.contains(COMBINING_KEYCAP) {
        text.replace(COMBINING_KEYCAP, &ZERO_WIDTH_SPACE.to_string())
    } else {
        text.to_owned()
    }
}

/// `utf8Length` (`text/utf8.ts:10`).
pub fn utf8_length(text: &str) -> usize {
    text.len()
}

/// `utf16IndicesByUtf8` (`text/utf8.ts:20`) as a lookup table from UTF-8 byte offset to UTF-16 index.
pub fn utf16_indices_by_utf8(text: &str) -> Vec<usize> {
    let mut indices = Vec::with_capacity(text.len());
    let mut utf16 = 0usize;
    for ch in text.chars() {
        for _ in 0..ch.len_utf8() {
            indices.push(utf16);
        }
        utf16 += ch.len_utf16();
    }
    indices
}

fn uniq_strings(items: Vec<String>) -> Vec<String> {
    let mut seen = HashSet::with_capacity(items.len());
    let mut out = Vec::with_capacity(items.len());
    for item in items {
        if seen.insert(item.clone()) {
            out.push(item);
        }
    }
    out
}

/// `paragraphSourceFamilies` (`text/font-families.ts:110`).
pub fn paragraph_source_families(
    primary: &str,
    letter_fallbacks: &[String],
    cjk_fallbacks: &[String],
) -> Vec<String> {
    let mut all = Vec::with_capacity(3 + letter_fallbacks.len() + cjk_fallbacks.len());
    all.push(primary.to_owned());
    if primary != DEFAULT_FONT_FAMILY {
        all.push(DEFAULT_FONT_FAMILY.to_owned());
    }
    all.extend(letter_fallbacks.iter().cloned());
    all.extend(cjk_fallbacks.iter().cloned());
    all.push(EMOJI_METRICS_FAMILY.to_owned());
    uniq_strings(all)
}

/// `resolveParagraphFontFamilies` (`text/font-families.ts:136`) with unloaded `fontManager`.
pub fn resolve_paragraph_font_families_value(
    primary: &str,
    face: &Value,
    letter_fallbacks: Option<&[String]>,
    cjk_fallbacks: Option<&[String]>,
) -> Result<Vec<String>, String> {
    // Access face.weight, face.italic, face.style so nullish `face` throws TypeError like TS.
    let _ = prop(face, "weight")?;
    let _ = prop(face, "italic")?;
    let _ = prop(face, "style")?;
    let letters = letter_fallbacks.unwrap_or(&[]);
    let cjk = cjk_fallbacks.unwrap_or(&[]);
    Ok(paragraph_source_families(primary, letters, cjk))
}

/// `drawnFontVariations` (`text/font-families.ts:34`) with unloaded `fontManager`.
pub fn drawn_font_variations_value(font: &Value) -> Result<Vec<Value>, String> {
    let weight = prop(font, "weight")?.cloned().unwrap_or_else(js_undefined);
    let _ = prop(font, "italic")?;
    let _ = prop(font, "family")?;
    let _ = prop(font, "style")?;
    let optical = prop(font, "opticalSizeFromFontSize")?.is_some_and(is_js_truthy);
    let variations_val = prop(font, "variations")?.ok_or_else(|| {
        "TypeError: Cannot read properties of undefined (reading 'filter')".to_owned()
    })?;
    let variations = variations_val
        .as_array()
        .ok_or_else(|| "TypeError: font.variations is not iterable".to_owned())?;

    let mut axes: Vec<(Value, Value)> = Vec::new();
    let mut set_axis = |axis: Value, value: Value| {
        if let Some(entry) = axes.iter_mut().find(|(k, _)| *k == axis) {
            entry.1 = value;
        } else {
            axes.push((axis, value));
        }
    };

    for item in variations {
        let axis = prop(item, "axis")?.cloned().unwrap_or_else(js_undefined);
        let value = prop(item, "value")?.cloned().unwrap_or_else(js_undefined);
        if optical && axis.as_str() == Some("opsz") {
            continue;
        }
        set_axis(axis, value);
    }

    if optical {
        let font_size = prop(font, "fontSize")?
            .cloned()
            .unwrap_or_else(js_undefined);
        set_axis(Value::String("opsz".to_owned()), font_size);
    }

    drop(set_axis);
    if !axes.iter().any(|(k, _)| k.as_str() == Some("wght")) {
        axes.push((Value::String("wght".to_owned()), weight));
    }

    let mut out = Vec::with_capacity(axes.len());
    for (axis, value) in axes {
        let mut obj = Map::new();
        obj.insert("axis".to_owned(), axis);
        obj.insert("value".to_owned(), value);
        out.push(Value::Object(obj));
    }
    Ok(out)
}

const CURVE_STEPS: usize = 24;

struct BandInk {
    left: f64,
    right: f64,
    x: f64,
    y: f64,
    top: f64,
    bottom: f64,
}

impl BandInk {
    fn new(top: f64, bottom: f64) -> Self {
        Self {
            left: f64::INFINITY,
            right: f64::NEG_INFINITY,
            x: 0.0,
            y: 0.0,
            top,
            bottom,
        }
    }

    fn include(&mut self, x: f64) {
        self.left = js_min(self.left, x);
        self.right = js_max(self.right, x);
    }

    fn move_to(&mut self, x: f64, y: f64) {
        self.x = x;
        self.y = y;
    }

    fn line_to(&mut self, x: f64, y: f64) {
        let x0 = self.x;
        let y0 = self.y;
        let top = self.top;
        let bottom = self.bottom;
        if y0 >= top && y0 <= bottom {
            self.include(x0);
        }
        if y >= top && y <= bottom {
            self.include(x);
        }
        for edge in [top, bottom] {
            if (y0 - edge) * (y - edge) < 0.0 {
                self.include(x0 + ((edge - y0) / (y - y0)) * (x - x0));
            }
        }
        self.x = x;
        self.y = y;
    }

    fn quad_to(&mut self, x1: f64, y1: f64, x: f64, y: f64) {
        let x0 = self.x;
        let y0 = self.y;
        self.cubic_to(
            x0 + (2.0 / 3.0) * (x1 - x0),
            y0 + (2.0 / 3.0) * (y1 - y0),
            x + (2.0 / 3.0) * (x1 - x),
            y + (2.0 / 3.0) * (y1 - y),
            x,
            y,
        );
    }

    fn cubic_to(&mut self, x1: f64, y1: f64, x2: f64, y2: f64, x: f64, y: f64) {
        let x0 = self.x;
        let y0 = self.y;
        for step in 1..=CURVE_STEPS {
            let t = (step as f64) / (CURVE_STEPS as f64);
            let u = 1.0 - t;
            let a = u * u * u;
            let b = 3.0 * u * u * t;
            let c = 3.0 * u * t * t;
            let d = t * t * t;
            self.line_to(
                a * x0 + b * x1 + c * x2 + d * x,
                a * y0 + b * y1 + c * y2 + d * y,
            );
        }
    }

    fn span(&self) -> Option<(f64, f64)> {
        if self.left <= self.right {
            Some((self.left, self.right))
        } else {
            None
        }
    }
}

fn geometry_command_coord_count(command: u8) -> Option<usize> {
    match command {
        0 => Some(0),
        1 | 2 => Some(1),
        3 => Some(2),
        4 => Some(3),
        _ => None,
    }
}

/// Placement and scaling of a saved glyph (`savedGlyphInk`).
#[derive(Debug, Clone, Copy)]
pub struct SavedGlyph {
    pub x: f64,
    pub y: f64,
    pub font_size: f64,
    pub scale_x: f64,
    pub scale_y: f64,
}

/// `savedGlyphInk` (`text/ink.ts:116`).
pub fn saved_glyph_ink(
    blob: &[u8],
    glyph: SavedGlyph,
    top: f64,
    bottom: f64,
) -> Option<(f64, f64)> {
    let mut ink = BandInk::new(top, bottom);
    let sx = glyph.font_size * glyph.scale_x;
    let sy = glyph.font_size * glyph.scale_y;
    let mut points = [0.0_f64; 6];
    let mut start_x = 0.0;
    let mut start_y = 0.0;
    let mut offset = 0usize;
    while offset < blob.len() {
        let command = blob[offset];
        offset += 1;
        let Some(count) = geometry_command_coord_count(command) else {
            break;
        };
        if offset + count * 8 > blob.len() {
            break;
        }
        for index in 0..count {
            let bx = [
                blob[offset],
                blob[offset + 1],
                blob[offset + 2],
                blob[offset + 3],
            ];
            let by = [
                blob[offset + 4],
                blob[offset + 5],
                blob[offset + 6],
                blob[offset + 7],
            ];
            points[index * 2] = glyph.x + f64::from(f32::from_le_bytes(bx)) * sx;
            points[index * 2 + 1] = glyph.y - f64::from(f32::from_le_bytes(by)) * sy;
            offset += 8;
        }
        match command {
            0 => ink.line_to(start_x, start_y),
            1 => {
                ink.move_to(points[0], points[1]);
                start_x = points[0];
                start_y = points[1];
            }
            2 => ink.line_to(points[0], points[1]),
            3 => ink.quad_to(points[0], points[1], points[2], points[3]),
            _ => ink.cubic_to(
                points[0], points[1], points[2], points[3], points[4], points[5],
            ),
        }
    }
    ink.span()
}

fn decode_base64(input: &str) -> Option<Vec<u8>> {
    fn val(b: u8) -> Option<u8> {
        match b {
            b'A'..=b'Z' => Some(b - b'A'),
            b'a'..=b'z' => Some(b - b'a' + 26),
            b'0'..=b'9' => Some(b - b'0' + 52),
            b'+' => Some(62),
            b'/' => Some(63),
            _ => None,
        }
    }
    let bytes: Vec<u8> = input.bytes().filter(|b| !b.is_ascii_whitespace()).collect();
    let mut out = Vec::with_capacity((bytes.len() / 4) * 3);
    let mut i = 0;
    while i + 3 < bytes.len() {
        let a = val(bytes[i])?;
        let b = val(bytes[i + 1])?;
        out.push((a << 2) | (b >> 4));
        if bytes[i + 2] != b'=' {
            let c = val(bytes[i + 2])?;
            out.push((b << 4) | (c >> 2));
            if bytes[i + 3] != b'=' {
                let d = val(bytes[i + 3])?;
                out.push((c << 6) | d);
            }
        }
        i += 4;
    }
    Some(out)
}

fn extract_bytes(blob: &Value) -> Result<Vec<u8>, String> {
    if is_nullish(blob) {
        return Err("TypeError: Cannot read properties of null (reading 'buffer')".to_owned());
    }
    if let Some(m) = blob.as_object()
        && let Some(raw) = m.get("$bytes").or_else(|| m.get("$buffer"))
    {
        if let Some(arr) = raw.as_array() {
            return Ok(arr.iter().map(|v| v.as_u64().unwrap_or(0) as u8).collect());
        }
        if let Some(b64) = raw.as_str() {
            return decode_base64(b64)
                .ok_or_else(|| "TypeError: invalid base64 bytes marker".to_owned());
        }
    }
    Err("TypeError: First argument to DataView constructor must be an ArrayBuffer".to_owned())
}

pub fn saved_glyph_ink_value(
    blob: &Value,
    glyph: &Value,
    top: f64,
    bottom: f64,
) -> Result<Option<Value>, String> {
    let bytes = extract_bytes(blob)?;
    let font_size = prop_f64(glyph, "fontSize")?;
    let scale_x = match prop(glyph, "scaleX")? {
        Some(v) if !is_nullish(v) => crate::js_helpers::value_to_f64(v),
        _ => 1.0,
    };
    let scale_y = match prop(glyph, "scaleY")? {
        Some(v) if !is_nullish(v) => crate::js_helpers::value_to_f64(v),
        _ => 1.0,
    };
    let gx = prop_f64(glyph, "x")?;
    let gy = prop_f64(glyph, "y")?;
    let glyph_data = SavedGlyph {
        x: gx,
        y: gy,
        font_size,
        scale_x,
        scale_y,
    };
    Ok(saved_glyph_ink(&bytes, glyph_data, top, bottom)
        .map(|(l, r)| Value::Array(vec![js_num_value(l), js_num_value(r)])))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_helpers() {
        assert_eq!(snap_derived_glyph_baseline(12.5), 13.0);
        assert_eq!(laid_out_text("1\u{20E3}"), "1\u{200B}");
        assert_eq!(utf8_length("aé中😀"), 10);
        assert_eq!(utf16_indices_by_utf8("a😀"), vec![0, 1, 1, 1, 1]);
        assert!(changes_shaping(&["fontSize"]));
        assert!(!changes_shaping(&["width"]));
    }
}
