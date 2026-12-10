//! FigJam text and line presets read from a layer: the node-taking readers of `figjam/`
//! (slice S5).

use crate::types::SceneNode;

/// `FIGJAM_TEXT_SIZES` (text.ts:8) by font size.
const TEXT_SIZES: [(&str, f64); 5] = [
    ("small", 16.0),
    ("medium", 24.0),
    ("large", 40.0),
    ("extraLarge", 64.0),
    ("huge", 96.0),
];

/// `FIGJAM_TYPEFACES` (text.ts:22) by font family.
const TYPEFACES: [(&str, &str); 4] = [
    ("simple", "Inter"),
    ("bookish", "Merriweather"),
    ("technical", "Roboto Mono"),
    ("scribbled", "Figma Hand"),
];

/// `figJamTextSize(text)` (text.ts:51): the nearest preset, the first on a tie.
pub fn fig_jam_text_size(node: &SceneNode) -> &'static str {
    let size = node.font_size.value().copied().unwrap_or(f64::NAN);
    let mut best = TEXT_SIZES[0];
    for entry in TEXT_SIZES {
        if (entry.1 - size).abs() < (best.1 - size).abs() {
            best = entry;
        }
    }
    best.0
}

/// `figJamTypeface(text)` (text.ts:61).
pub fn fig_jam_typeface(node: &SceneNode) -> Option<&'static str> {
    let family = node.font_family.value()?;
    TYPEFACES
        .iter()
        .find(|(_, face)| *family == **face)
        .map(|(name, _)| *name)
}

/// `figJamLineStyle(shape)` (palette.ts:279).
pub fn fig_jam_line_style(node: &SceneNode) -> Result<&'static str, String> {
    let strokes = node
        .strokes
        .value()
        .ok_or("TypeError: Cannot read properties of undefined (reading 'at')")?;
    let Some(stroke) = strokes.first() else {
        return Ok("none");
    };
    if !stroke.visible || stroke.opacity == 0.0 {
        return Ok("none");
    }
    let dashes = stroke.dash_pattern.value().map_or(0, Vec::len);
    Ok(if dashes > 0 { "dashed" } else { "solid" })
}
