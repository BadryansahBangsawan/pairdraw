//! `prepare.ts`'s readiness pass for one text: load every face it draws in, the default face a
//! substituted one is drawn with, and Noto Color Emoji for emoji no loaded face draws; then report
//! what the loaded state can draw.

use sg_font_style::{face_load_key, parse, standard_style_name};

use crate::emoji::{may_hold_emoji, may_hold_emoji_char};
use crate::fonts::DEFAULT_FONT_FAMILY;
use crate::web::{NOTO_COLOR_EMOJI_FAMILY, WebFontManager};

/// One face a text draws in: its family, the style key it loads as, and the name its text gives
/// it (`collectNamedNodeFontFaces`).
#[derive(Clone, Debug, PartialEq)]
pub struct FaceUse {
    pub family: String,
    pub style: String,
    pub name: String,
}

impl FaceUse {
    /// The face a text with `family`, `style` (a name) or its weight and slant draws in.
    pub fn of_text(family: &str, style: Option<&str>, weight: f64, italic: bool) -> Self {
        let load = style.map_or_else(|| face_load_key(weight, italic), str::to_owned);
        let name = style.map_or_else(|| standard_style_name(weight, italic), str::to_owned);
        Self {
            family: family.to_owned(),
            style: load,
            name,
        }
    }
}

/// `FontReadinessStatus`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReadinessStatus {
    Available,
    Substituted,
    Unresolved,
}

impl ReadinessStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            ReadinessStatus::Available => "available",
            ReadinessStatus::Substituted => "substituted",
            ReadinessStatus::Unresolved => "unresolved",
        }
    }
}

/// `FontFaceReadiness`.
#[derive(Clone, Debug, PartialEq)]
pub struct FaceReadiness {
    pub family: String,
    pub style: String,
    pub name: String,
    pub status: ReadinessStatus,
    pub source: Option<&'static str>,
    pub substitute_family: Option<String>,
}

/// `FontReadiness`.
#[derive(Clone, Debug, PartialEq)]
pub struct FontReadiness {
    pub faithful: bool,
    pub faces: Vec<FaceReadiness>,
}

/// `canDrawPlatformEmoji`: a browser draws emoji with its 2D canvas; the headless host has none.
pub fn can_draw_platform_emoji() -> bool {
    false
}

/// `readFontReadiness`: what the loaded fonts can draw now.
pub fn read_font_readiness(manager: &WebFontManager, faces: &[FaceUse]) -> FontReadiness {
    let mut readiness: Vec<FaceReadiness> = faces
        .iter()
        .map(|face| {
            let source = manager.loaded_font_source(&face.family, &face.style);
            if let Some(source) = source {
                return FaceReadiness {
                    family: face.family.clone(),
                    style: face.style.clone(),
                    name: face.name.clone(),
                    status: ReadinessStatus::Available,
                    source: Some(source.as_str()),
                    substitute_family: None,
                };
            }
            if manager.is_loaded(&face.family) {
                return FaceReadiness {
                    family: face.family.clone(),
                    style: face.style.clone(),
                    name: face.name.clone(),
                    status: ReadinessStatus::Substituted,
                    source: None,
                    substitute_family: Some(face.family.clone()),
                };
            }
            let default_source = manager.loaded_font_source(DEFAULT_FONT_FAMILY, "Regular");
            FaceReadiness {
                family: face.family.clone(),
                style: face.style.clone(),
                name: face.name.clone(),
                status: if default_source.is_some() {
                    ReadinessStatus::Substituted
                } else {
                    ReadinessStatus::Unresolved
                },
                source: None,
                substitute_family: default_source.map(|_| DEFAULT_FONT_FAMILY.to_owned()),
            }
        })
        .collect();
    readiness.sort_by(|left, right| {
        left.family
            .cmp(&right.family)
            .then_with(|| left.name.cmp(&right.name))
    });
    let faithful = readiness
        .iter()
        .all(|face| face.status == ReadinessStatus::Available);
    FontReadiness {
        faithful,
        faces: readiness,
    }
}

/// The characters of a text, each once, in its order.
fn text_characters(text: &str) -> String {
    let mut characters = String::new();
    for character in text.chars() {
        if !characters.contains(character) {
            characters.push(character);
        }
    }
    characters
}

/// `laidOutEmojiCharacters`: the emoji no face the text draws in has, which the layout leaves to
/// the emoji metrics font.
fn laid_out_emoji_characters(manager: &WebFontManager, faces: &[FaceUse], text: &str) -> String {
    if !may_hold_emoji(text) {
        return String::new();
    }
    let mut drawn: Vec<(&str, &str)> = faces
        .iter()
        .map(|face| (face.family.as_str(), face.style.as_str()))
        .collect();
    drawn.push((DEFAULT_FONT_FAMILY, "Regular"));
    let mut characters = String::new();
    for character in text.chars() {
        if !may_hold_emoji_char(character) {
            continue;
        }
        let covered = drawn
            .iter()
            .any(|(family, style)| manager.has_glyph(family, style, character));
        if !covered {
            characters.push(character);
        }
    }
    characters
}

/// `resolveFontReadiness` for one text: the faces loaded, the default face a substitution draws
/// in, and Noto Color Emoji for the emoji none of them has, then the readiness read.
///
/// The script fallback pack (`ensureFallbackPack`) is not installed in this host: headless has no
/// installed or fallback faces to load, so the chain it would build is empty.
pub fn resolve_font_readiness(
    manager: &mut WebFontManager,
    faces: &[FaceUse],
    text: &str,
) -> FontReadiness {
    let characters = text_characters(text);
    for face in faces {
        manager.load_font(&face.family, &face.style, &characters);
    }
    for face in faces {
        if face.family == DEFAULT_FONT_FAMILY || manager.is_loaded(&face.family) {
            continue;
        }
        let (weight, italic) = parse(&face.style);
        manager.load_font(
            DEFAULT_FONT_FAMILY,
            &face_load_key(weight, italic),
            &characters,
        );
    }
    let emoji = laid_out_emoji_characters(manager, faces, text);
    if !emoji.is_empty() && !can_draw_platform_emoji() {
        manager.load_remote_font(NOTO_COLOR_EMOJI_FAMILY, "Regular", &emoji);
    }
    read_font_readiness(manager, faces)
}
