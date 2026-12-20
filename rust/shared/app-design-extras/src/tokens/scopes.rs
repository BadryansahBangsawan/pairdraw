//! `src/app/editor/tokens/scopes.ts`: the scopes Figma offers for each variable type; scopes
//! also pick a token's Tailwind namespace.

use scene_graph::scene::variables::model::VarType;

/// The scopes for each variable type, in Figma's order.
pub const SCOPES_BY_TYPE: [(VarType, &[&str]); 4] = [
    (
        VarType::Color,
        &[
            "ALL_FILLS",
            "FRAME_FILL",
            "SHAPE_FILL",
            "TEXT_FILL",
            "STROKE",
            "EFFECT_COLOR",
        ],
    ),
    (
        VarType::Float,
        &[
            "CORNER_RADIUS",
            "WIDTH_HEIGHT",
            "GAP",
            "STROKE_FLOAT",
            "OPACITY",
            "EFFECT_FLOAT",
            "FONT_STYLE",
            "FONT_SIZE",
            "LINE_HEIGHT",
            "LETTER_SPACING",
            "PARAGRAPH_SPACING",
            "PARAGRAPH_INDENT",
        ],
    ),
    (
        VarType::String,
        &["TEXT_CONTENT", "FONT_FAMILY", "FONT_STYLE"],
    ),
    (VarType::Boolean, &[]),
];

/// `SCOPES_BY_TYPE[type]`.
pub fn scopes_for(type_: VarType) -> &'static [&'static str] {
    SCOPES_BY_TYPE
        .iter()
        .find(|(candidate, _)| *candidate == type_)
        .map(|(_, scopes)| *scopes)
        .unwrap_or(&[])
}
