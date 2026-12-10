//! `enums.ts`: how the export spells the Figma enums it writes (`JSXEnum.print`).

use js_value::JsValue;

use crate::values::{as_text, s};

/// `BLEND_MODE`: every blend mode, as the table lists them.
pub const BLEND_MODE: &[&str] = &[
    "NORMAL",
    "DARKEN",
    "MULTIPLY",
    "LINEAR_BURN",
    "COLOR_BURN",
    "LIGHTEN",
    "SCREEN",
    "LINEAR_DODGE",
    "COLOR_DODGE",
    "OVERLAY",
    "SOFT_LIGHT",
    "HARD_LIGHT",
    "DIFFERENCE",
    "EXCLUSION",
    "HUE",
    "SATURATION",
    "COLOR",
    "LUMINOSITY",
    "PASS_THROUGH",
];
pub const TEXT_ALIGN: &[&str] = &["LEFT", "CENTER", "RIGHT", "JUSTIFIED"];
pub const TEXT_ALIGN_VERTICAL: &[&str] = &["TOP", "CENTER", "BOTTOM"];
pub const TEXT_DECORATION: &[&str] = &["NONE", "UNDERLINE", "STRIKETHROUGH"];
pub const TEXT_DECORATION_STYLE: &[&str] = &["SOLID", "DOTTED", "WAVY"];
pub const TEXT_CASE: &[&str] = &["ORIGINAL", "UPPER", "LOWER", "TITLE"];
pub const CONSTRAINT: &[&str] = &["MIN", "CENTER", "MAX", "STRETCH", "SCALE"];
pub const MASK_TYPE: &[&str] = &["ALPHA", "LUMINANCE", "VECTOR"];

/// `print(value)` of a lowercase-spelled enum: the lowercase name of a value in `table`, and
/// `undefined` for any other value, as the table lookup gives.
#[must_use]
pub fn print_lowercase(table: &[&str], value: &JsValue) -> JsValue {
    match as_text(value) {
        Some(name) if table.contains(&name.as_str()) => s(&name.to_lowercase()),
        _ => JsValue::Undefined,
    }
}

pub const STROKE_CAP: &[&str] = &[
    "NONE",
    "ROUND",
    "SQUARE",
    "ARROW_LINES",
    "ARROW_EQUILATERAL",
    "TRIANGLE_FILLED",
    "DIAMOND_FILLED",
    "CIRCLE_FILLED",
];
pub const STROKE_JOIN: &[&str] = &["MITER", "BEVEL", "ROUND"];
pub const STROKE_ALIGN: &[&str] = &["INSIDE", "CENTER", "OUTSIDE"];

/// `parse(value)` of a lowercase-spelled enum: the value whose lowercase name `value` spells in
/// any case, or `None`.
#[must_use]
pub fn parse_lowercase(table: &[&'static str], value: &JsValue) -> Option<&'static str> {
    let JsValue::String(units) = value else {
        return None;
    };
    let lowered = String::from_utf16(units).ok()?.to_lowercase();
    table
        .iter()
        .find(|name| name.to_lowercase() == lowered)
        .copied()
}
