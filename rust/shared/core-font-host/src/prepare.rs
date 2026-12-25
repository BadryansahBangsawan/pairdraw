//! `prepare.ts`'s readiness pass: load every face the text draws in, the default face a substituted
//! one is drawn with, the script fallbacks, and Noto Color Emoji for emoji no loaded face draws;
//! then report what the loaded state can draw.

use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, Ordering};

use scene_graph::scene::Graph;
use scene_graph::scene::components::locale_compare;
use scene_graph::types::{JsString, NodeType, SceneNode};
use sg_font_style::{face_load_key, parse, standard_style_name};

use crate::emoji::{may_hold_emoji, may_hold_emoji_char};
use crate::fonts::DEFAULT_FONT_FAMILY;
use crate::paragraph::{shown_text, text_font_face};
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
    /// `reason: FontUnavailableReason | null`: `manager.ts:975-978` records
    /// `"unsupported-format"` only when the host font loader throws `UnsupportedFontFormatError`;
    /// the headless host has no such loader, so every face here reads `None`.
    pub reason: Option<&'static str>,
}

/// `FontReadiness`.
#[derive(Clone, Debug, PartialEq)]
pub struct FontReadiness {
    pub faithful: bool,
    pub faces: Vec<FaceReadiness>,
}

/// Whether the platform draws emoji itself: the browser's 2D canvas, or the native app's system
/// emoji font through Skia. Headless hosts leave it off and draw with Noto Color Emoji.
static PLATFORM_EMOJI_ENABLED: AtomicBool = AtomicBool::new(false);

/// `canDrawPlatformEmoji`.
pub fn can_draw_platform_emoji() -> bool {
    PLATFORM_EMOJI_ENABLED.load(Ordering::Relaxed)
}

/// Lets the native app draw emoji from the platform's own emoji font (ADR-049).
pub fn set_platform_emoji_enabled(enabled: bool) {
    PLATFORM_EMOJI_ENABLED.store(enabled, Ordering::Relaxed);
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
                    reason: None,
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
                    reason: None,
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
                reason: None,
            }
        })
        .collect();
    readiness.sort_by(|left, right| {
        locale_order(&left.family, &right.family)
            .then_with(|| locale_order(&left.name, &right.name))
    });
    let faithful = readiness
        .iter()
        .all(|face| face.status == ReadinessStatus::Available);
    FontReadiness {
        faithful,
        faces: readiness,
    }
}

/// `String.prototype.localeCompare` on UTF-16 code units, as the PDF path sorts (`readiness.ts:131`).
fn locale_order(left: &str, right: &str) -> std::cmp::Ordering {
    let left_units: Vec<u16> = left.encode_utf16().collect();
    let right_units: Vec<u16> = right.encode_utf16().collect();
    let order = locale_compare(&left_units, &right_units);
    if order < 0.0 {
        std::cmp::Ordering::Less
    } else if order > 0.0 {
        std::cmp::Ordering::Greater
    } else {
        std::cmp::Ordering::Equal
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

fn collect_nodes<'a>(graph: &'a Graph, node_ids: &[JsString]) -> Vec<&'a SceneNode> {
    fn visit<'a>(graph: &'a Graph, id: &JsString, out: &mut Vec<&'a SceneNode>) {
        let Some(node) = graph.node(id) else {
            return;
        };
        out.push(node);
        if let Some(children) = node.child_ids.value() {
            for child in children {
                visit(graph, child, out);
            }
        }
    }
    let mut nodes = Vec::new();
    for id in node_ids {
        visit(graph, id, &mut nodes);
    }
    nodes
}

fn explicit_font_style(
    node: &SceneNode,
    run: Option<&scene_graph::types::CharacterStyleOverride>,
) -> Option<String> {
    run.and_then(|style| style.font_style.value())
        .and_then(Option::as_ref)
        .or_else(|| node.font_style.value().and_then(Option::as_ref))
        .map(|style| String::from_utf16_lossy(&style.0))
}

/// `collectNodeFontFaces` with the display names `readFontReadiness` reports.
fn collect_node_faces_for(node: &SceneNode) -> Vec<FaceUse> {
    if node.type_.value() != Some(&NodeType::Text) {
        return Vec::new();
    }
    let mut faces = Vec::new();
    let mut seen: HashSet<(String, String, String)> = HashSet::new();
    let base_weight = node
        .font_weight
        .value()
        .copied()
        .filter(|weight| *weight != 0.0)
        .unwrap_or(400.0);
    let base_italic = node.italic.value().copied().unwrap_or(false);
    let mut push =
        |family: String, style: String, weight: f64, italic: bool, explicit: Option<String>| {
            let name = explicit.unwrap_or_else(|| standard_style_name(weight, italic));
            if seen.insert((family.clone(), style.clone(), name.clone())) {
                faces.push(FaceUse {
                    family,
                    style,
                    name,
                });
            }
        };
    let (family, style) = text_font_face(node, None);
    push(
        family,
        style,
        base_weight,
        base_italic,
        explicit_font_style(node, None),
    );
    if let Some(runs) = node.style_runs.value() {
        for run in runs {
            let weight = run
                .style
                .font_weight
                .value()
                .copied()
                .filter(|weight| *weight != 0.0)
                .unwrap_or(base_weight);
            let italic = run.style.italic.value().copied().unwrap_or(base_italic);
            let (family, style) = text_font_face(node, Some(&run.style));
            push(
                family,
                style,
                weight,
                italic,
                explicit_font_style(node, Some(&run.style)),
            );
        }
    }
    faces
}

fn collect_graph_faces(nodes: &[&SceneNode]) -> Vec<FaceUse> {
    let mut faces = Vec::new();
    let mut seen: HashSet<(String, String, String)> = HashSet::new();
    for node in nodes {
        for face in collect_node_faces_for(node) {
            if seen.insert((face.family.clone(), face.style.clone(), face.name.clone())) {
                faces.push(face);
            }
        }
    }
    faces
}

fn collect_graph_characters(nodes: &[&SceneNode], extra_characters: &str) -> String {
    let mut seen: HashSet<char> = HashSet::new();
    let mut characters = String::new();
    for node in nodes {
        if node.type_.value() != Some(&NodeType::Text) {
            continue;
        }
        for character in shown_text(node).chars() {
            if seen.insert(character) {
                characters.push(character);
            }
        }
    }
    for character in extra_characters.chars() {
        if seen.insert(character) {
            characters.push(character);
        }
    }
    characters
}

fn saved_emoji_characters(nodes: &[&SceneNode]) -> String {
    let mut characters = String::new();
    for node in nodes {
        if let Some(glyphs) = node
            .derived_text_glyphs
            .value()
            .and_then(|glyphs| glyphs.as_ref())
        {
            for glyph in glyphs {
                if let Some(points) = glyph.emoji_code_points.value() {
                    for point in points {
                        if let Some(character) = char::from_u32(*point as u32) {
                            characters.push(character);
                        }
                    }
                }
            }
        }
    }
    characters
}

/// `styleForCharacter(node, index)`: the face a character at UTF-16 `index` draws in, and the
/// language the node or its style run names.
fn style_for_character(node: &SceneNode, index: usize) -> (String, String, Option<String>) {
    let run = node.style_runs.value().and_then(|runs| {
        runs.iter()
            .find(|run| index as f64 >= run.start && (index as f64) < run.start + run.length)
    });
    let (family, style) = text_font_face(node, run.map(|run| &run.style));
    let language = match run.and_then(|run| run.style.text_language.value()) {
        Some(Some(language)) => Some(String::from_utf16_lossy(&language.0)),
        Some(None) => None,
        None => node
            .text_language
            .value()
            .and_then(|language| language.as_ref())
            .map(|language| String::from_utf16_lossy(&language.0)),
    };
    (family, style, language)
}

/// TS `fontGlyphCoverageSync(family, style, character) === 'missing'`: only a loaded face that
/// maps no glyph is missing; an unloaded face is `'unknown'`.
fn coverage_is_missing(
    manager: &WebFontManager,
    family: &str,
    style: &str,
    character: char,
) -> bool {
    manager.is_style_loaded(family, style) && !manager.has_glyph(family, style, character)
}

fn laid_out_emoji_characters_of_nodes(manager: &WebFontManager, nodes: &[&SceneNode]) -> String {
    let (letter, cjk) = manager.fallback_families();
    let mut characters = String::new();
    for node in nodes {
        if node.type_.value() != Some(&NodeType::Text) {
            continue;
        }
        let text = node
            .text
            .value()
            .map(|text| String::from_utf16_lossy(&text.0))
            .unwrap_or_default();
        if !may_hold_emoji(&text) {
            continue;
        }
        let mut drawn: Vec<(String, String)> = collect_node_faces_for(node)
            .into_iter()
            .map(|face| (face.family, face.style))
            .collect();
        drawn.push((DEFAULT_FONT_FAMILY.to_owned(), "Regular".to_owned()));
        for family in letter.iter().chain(cjk.iter()) {
            drawn.push((family.clone(), "Regular".to_owned()));
        }
        for character in text.chars() {
            if may_hold_emoji_char(character) {
                // A face not loaded cannot tell (`'unknown'`) and counts as drawing the character.
                let drawn_by_text = drawn.iter().any(|(family, style)| {
                    !manager.is_style_loaded(family, style)
                        || manager.has_glyph(family, style, character)
                });
                if !drawn_by_text {
                    characters.push(character);
                }
            }
        }
    }
    characters
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum FallbackScript {
    Arabic,
    Hebrew,
    Thai,
    Devanagari,
    CjkSc,
    CjkTc,
    CjkJp,
    CjkKr,
}

impl FallbackScript {
    fn remote_families(self) -> &'static [&'static str] {
        match self {
            FallbackScript::Arabic => &["Noto Naskh Arabic", "Noto Sans Arabic"],
            FallbackScript::Hebrew => &["Noto Sans Hebrew"],
            FallbackScript::Thai => &["Noto Sans Thai"],
            FallbackScript::Devanagari => &["Noto Sans Devanagari"],
            FallbackScript::CjkSc => &["Noto Sans SC"],
            FallbackScript::CjkTc => &["Noto Sans TC", "Noto Sans SC"],
            FallbackScript::CjkJp => &["Noto Sans JP", "Noto Sans SC"],
            FallbackScript::CjkKr => &["Noto Sans KR", "Noto Sans SC"],
        }
    }

    fn is_letter(self) -> bool {
        matches!(
            self,
            FallbackScript::Arabic
                | FallbackScript::Hebrew
                | FallbackScript::Thai
                | FallbackScript::Devanagari
        )
    }
}

fn is_arabic(character: char) -> bool {
    let cp = character as u32;
    matches!(
        cp,
        0x0600..=0x0604
            | 0x0606..=0x060B
            | 0x060D..=0x061A
            | 0x061C..=0x061E
            | 0x0620..=0x063F
            | 0x0641..=0x064A
            | 0x0656..=0x066F
            | 0x0671..=0x06DC
            | 0x06DE..=0x06FF
            | 0x0750..=0x077F
            | 0x0870..=0x089F
            | 0x08A0..=0x08FF
            | 0xFB50..=0xFD3D
            | 0xFD40..=0xFDCF
            | 0xFDF0..=0xFDFF
            | 0xFE70..=0xFEFC
            | 0x10EC0..=0x10EFF
            | 0x1EE00..=0x1EEFF
    )
}

/// `LETTER_FALLBACK_SCRIPTS` order (`fallbacks.ts:24`): Arabic, Hebrew, Thai, Devanagari.
const LETTER_FALLBACK_SCRIPTS: [FallbackScript; 4] = [
    FallbackScript::Arabic,
    FallbackScript::Hebrew,
    FallbackScript::Thai,
    FallbackScript::Devanagari,
];

/// `/\p{Script=Han}/u` (`fallbacks.ts:40`): the exact Unicode Script=Han ranges (CJK Symbols and
/// Punctuation U+3000..=U+303F is Script=Common and is not Han).
fn is_han(character: char) -> bool {
    let cp = character as u32;
    matches!(
        cp,
        0x2E80..=0x2E99
            | 0x2E9B..=0x2EF3
            | 0x2F00..=0x2FD5
            | 0x3005
            | 0x3007
            | 0x3021..=0x3029
            | 0x3038..=0x303B
            | 0x3400..=0x4DBF
            | 0x4E00..=0x9FFF
            | 0xF900..=0xFA6D
            | 0xFA70..=0xFAD9
            | 0x16FE2..=0x16FE3
            | 0x16FF0..=0x16FF6
            | 0x20000..=0x2A6DF
            | 0x2A700..=0x2B81D
            | 0x2B820..=0x2CEAD
            | 0x2CEB0..=0x2EBE0
            | 0x2EBF0..=0x2EE5D
            | 0x2F800..=0x2FA1D
            | 0x30000..=0x3134A
            | 0x31350..=0x323AF
    )
}

fn is_hangul(character: char) -> bool {
    let cp = character as u32;
    (0xAC00..=0xD7AF).contains(&cp)
        || (0x1100..=0x11FF).contains(&cp)
        || (0x3130..=0x318F).contains(&cp)
        || (0xA960..=0xA97F).contains(&cp)
        || (0xD7B0..=0xD7FF).contains(&cp)
}

/// `\p{Script=Hiragana}` or `\p{Script=Katakana}`. The marks both scripts share (`・`, `ー`, the
/// voicing marks) are `Script=Common`, so they ask for no font of their own.
fn is_kana(character: char) -> bool {
    matches!(
        character as u32,
        0x3041..=0x3096
            | 0x309D..=0x309F
            | 0x30A1..=0x30FA
            | 0x30FD..=0x30FF
            | 0x31F0..=0x31FF
            | 0x32D0..=0x32FE
            | 0x3300..=0x3357
            | 0xFF66..=0xFF6F
            | 0xFF71..=0xFF9D
            | 0x1AFF0..=0x1AFF3
            | 0x1AFF5..=0x1AFFB
            | 0x1AFFD..=0x1AFFE
            | 0x1B000..=0x1B122
            | 0x1B132
            | 0x1B150..=0x1B152
            | 0x1B155
            | 0x1B164..=0x1B167
            | 0x1F200
    )
}

fn is_cjk(character: char) -> bool {
    is_han(character) || is_hangul(character) || is_kana(character)
}

/// `cjkFallbackScriptForLanguage`: Unicode likely subtags for the four CJK scripts.
fn cjk_fallback_script_for_language(language: &str) -> Option<FallbackScript> {
    let normalized = language.replace('_', "-");
    let parts: Vec<&str> = normalized.split('-').collect();
    let lang = parts.first()?.to_lowercase();
    let mut script: Option<String> = None;
    let mut region: Option<String> = None;
    for part in parts.iter().skip(1) {
        if part.len() == 4
            && part.chars().next().is_some_and(|c| c.is_ascii_alphabetic())
            && part.chars().all(|c| c.is_ascii_alphabetic())
        {
            let mut chars = part.chars();
            let mut script_text = String::new();
            if let Some(first) = chars.next() {
                script_text.extend(first.to_uppercase());
                script_text.push_str(&chars.as_str().to_lowercase());
            }
            if script.is_none() {
                script = Some(script_text);
            }
        } else if ((part.len() == 2 && part.chars().all(|c| c.is_ascii_alphabetic()))
            || (part.len() == 3 && part.chars().all(|c| c.is_ascii_digit())))
            && region.is_none()
        {
            region = Some(part.to_uppercase());
        }
    }
    match script.as_deref() {
        // `Hani` names Han without telling Simplified from Traditional, so the region does.
        Some("Hani") => {}
        Some("Hans") => return Some(FallbackScript::CjkSc),
        Some("Hant") => return Some(FallbackScript::CjkTc),
        Some("Jpan") => return Some(FallbackScript::CjkJp),
        Some("Kore") => return Some(FallbackScript::CjkKr),
        Some(_) => return None,
        None => {}
    }
    let traditional_region = matches!(region.as_deref(), Some("TW" | "HK" | "MO"));
    match lang.as_str() {
        "ja" => Some(FallbackScript::CjkJp),
        "ko" => Some(FallbackScript::CjkKr),
        "yue" => Some(FallbackScript::CjkTc),
        "zh" | "cmn" | "wuu" | "gan" | "hsn" | "cjy" | "cpx" | "czh" | "czo" | "lzh" => {
            Some(if traditional_region {
                FallbackScript::CjkTc
            } else {
                FallbackScript::CjkSc
            })
        }
        "und" => {
            if traditional_region {
                Some(FallbackScript::CjkTc)
            } else {
                matches!(region.as_deref(), Some("CN" | "SG")).then_some(FallbackScript::CjkSc)
            }
        }
        _ => None,
    }
}

fn fallback_script_for_character(
    character: char,
    language: Option<&str>,
) -> Option<FallbackScript> {
    if is_arabic(character) {
        return Some(FallbackScript::Arabic);
    }
    if (0x0590..=0x05FF).contains(&(character as u32)) {
        return Some(FallbackScript::Hebrew);
    }
    if (0x0E00..=0x0E7F).contains(&(character as u32)) {
        return Some(FallbackScript::Thai);
    }
    let cp = character as u32;
    if (0x0900..=0x097F).contains(&cp)
        || (0xA8E0..=0xA8FF).contains(&cp)
        || (0x1CD0..=0x1CFF).contains(&cp)
    {
        return Some(FallbackScript::Devanagari);
    }
    if is_hangul(character) {
        return Some(FallbackScript::CjkKr);
    }
    if is_kana(character) {
        return Some(FallbackScript::CjkJp);
    }
    if is_han(character) {
        if let Some(language) = language
            && let Some(script) = cjk_fallback_script_for_language(language)
        {
            return Some(script);
        }
        if crate::traditional_han::is_traditional_only_han(character) {
            return Some(FallbackScript::CjkTc);
        }
        return Some(FallbackScript::CjkSc);
    }
    None
}

/// `textNeededFallbackScripts`: the scripts a node's text needs, letters in TS order then the
/// node's CJK scripts in `Set` insertion order.
fn node_fallback_scripts(manager: &WebFontManager, node: &SceneNode) -> Vec<FallbackScript> {
    if node.type_.value() != Some(&NodeType::Text) {
        return Vec::new();
    }
    let text = node
        .text
        .value()
        .map(|text| String::from_utf16_lossy(&text.0))
        .unwrap_or_default();
    let mut scripts: Vec<FallbackScript> = Vec::new();
    let push = |script: FallbackScript, scripts: &mut Vec<FallbackScript>| {
        if !scripts.contains(&script) {
            scripts.push(script);
        }
    };
    let mut chars: Vec<(char, usize)> = Vec::new();
    let mut index = 0usize;
    for character in text.chars() {
        chars.push((character, index));
        index += character.len_utf16();
    }
    for script in LETTER_FALLBACK_SCRIPTS {
        let needed = chars.iter().any(|(character, at)| {
            let in_script = match script {
                FallbackScript::Arabic => is_arabic(*character),
                FallbackScript::Hebrew => (0x0590..=0x05FF).contains(&(*character as u32)),
                FallbackScript::Thai => (0x0E00..=0x0E7F).contains(&(*character as u32)),
                FallbackScript::Devanagari => {
                    let cp = *character as u32;
                    (0x0900..=0x097F).contains(&cp)
                        || (0xA8E0..=0xA8FF).contains(&cp)
                        || (0x1CD0..=0x1CFF).contains(&cp)
                }
                _ => false,
            };
            if !in_script {
                return false;
            }
            let (family, style, _) = style_for_character(node, *at);
            coverage_is_missing(manager, &family, &style, *character)
        });
        if needed {
            push(script, &mut scripts);
        }
    }
    let mut missing_ideograph = false;
    let mut missing_traditional = false;
    for (character, at) in chars {
        if !is_cjk(character) {
            continue;
        }
        let (family, style, language) = style_for_character(node, at);
        if !coverage_is_missing(manager, &family, &style, character) {
            continue;
        }
        if is_han(character) {
            if let Some(language) = language.as_deref()
                && let Some(script) = cjk_fallback_script_for_language(language)
            {
                push(script, &mut scripts);
            } else {
                missing_ideograph = true;
                if crate::traditional_han::is_traditional_only_han(character) {
                    missing_traditional = true;
                }
            }
        } else if let Some(script) = fallback_script_for_character(character, language.as_deref()) {
            push(script, &mut scripts);
        }
    }
    if missing_ideograph {
        push(
            if missing_traditional {
                FallbackScript::CjkTc
            } else {
                FallbackScript::CjkSc
            },
            &mut scripts,
        );
    }
    scripts
}

fn needed_fallback_scripts(manager: &WebFontManager, nodes: &[&SceneNode]) -> Vec<FallbackScript> {
    let mut scripts: Vec<FallbackScript> = Vec::new();
    for node in nodes {
        for script in node_fallback_scripts(manager, node) {
            if !scripts.contains(&script) {
                scripts.push(script);
            }
        }
    }
    scripts
}

fn ensure_fallback_pack(manager: &mut WebFontManager, nodes: &[&SceneNode], characters: &str) {
    for script in needed_fallback_scripts(manager, nodes) {
        for family in script.remote_families() {
            if manager
                .load_remote_font(family, "Regular", characters)
                .is_some()
            {
                if script.is_letter() {
                    manager.push_letter_fallback(family);
                } else {
                    manager.push_cjk_fallback(family);
                }
            }
        }
    }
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
    let (letter, cjk) = manager.fallback_families();
    for family in letter.iter().chain(cjk.iter()) {
        drawn.push((family, "Regular"));
    }
    let mut characters = String::new();
    for character in text.chars() {
        if !may_hold_emoji_char(character) {
            continue;
        }
        let covered = drawn.iter().any(|(family, style)| {
            !manager.is_style_loaded(family, style) || manager.has_glyph(family, style, character)
        });
        if !covered {
            characters.push(character);
        }
    }
    characters
}

/// `resolveFontReadiness` for one text: the faces loaded, the default face a substitution draws
/// in, the script fallbacks, and Noto Color Emoji for the emoji none of them has, then the
/// readiness read.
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
    if faces
        .iter()
        .any(|face| !manager.is_style_loaded(&face.family, &face.style))
    {
        manager.load_font(DEFAULT_FONT_FAMILY, "Regular", &characters);
        for face in faces {
            if !manager.is_style_loaded(&face.family, &face.style) {
                manager.mark_face_exhausted(&face.family, &face.style);
            }
        }
        manager.refresh_faces_metadata();
    }
    let emoji = laid_out_emoji_characters(manager, faces, text);
    if !emoji.is_empty() && !can_draw_platform_emoji() {
        manager.load_remote_font(NOTO_COLOR_EMOJI_FAMILY, "Regular", &emoji);
    }
    read_font_readiness(manager, faces)
}

impl WebFontManager {
    /// `resolveFontReadiness(graph, nodeIds, extraCharacters, { settleUnavailable })`: the TS
    /// headless pass, over the graph's text nodes and their style runs.
    pub fn resolve_graph_fonts(
        &mut self,
        graph: &Graph,
        node_ids: &[JsString],
        extra_characters: &str,
        settle_unavailable: bool,
    ) -> Result<FontReadiness, String> {
        let nodes = collect_nodes(graph, node_ids);
        let characters = collect_graph_characters(&nodes, extra_characters);
        let faces = collect_graph_faces(&nodes);
        for face in &faces {
            let _ = self.load_font(&face.family, &face.style, &characters);
        }
        let mut default_styles: Vec<String> = Vec::new();
        for face in &faces {
            if face.family == DEFAULT_FONT_FAMILY || self.is_loaded(&face.family) {
                continue;
            }
            let (weight, italic) = parse(&face.style);
            let style = face_load_key(weight, italic);
            if !default_styles.contains(&style) {
                default_styles.push(style);
            }
        }
        for style in &default_styles {
            let _ = self.load_font(DEFAULT_FONT_FAMILY, style, &characters);
        }
        ensure_fallback_pack(self, &nodes, &characters);
        let unavailable = faces
            .iter()
            .any(|face| !self.is_style_loaded(&face.family, &face.style));
        if settle_unavailable && unavailable {
            let _ = self.load_font(DEFAULT_FONT_FAMILY, "Regular", &characters);
        }
        if unavailable {
            let _ = self.load_font(DEFAULT_FONT_FAMILY, "Regular", &characters);
            for face in &faces {
                if !self.is_style_loaded(&face.family, &face.style) {
                    self.mark_face_exhausted(&face.family, &face.style);
                }
            }
            self.refresh_faces_metadata();
        }
        let emoji = format!(
            "{}{}",
            saved_emoji_characters(&nodes),
            laid_out_emoji_characters_of_nodes(self, &nodes)
        );
        if !emoji.is_empty() && !can_draw_platform_emoji() {
            self.load_remote_font(NOTO_COLOR_EMOJI_FAMILY, "Regular", &emoji);
        }
        self.arm_pen_demands();
        Ok(read_font_readiness(self, &faces))
    }

    /// `ensureFallbackPack(missingGraphFontScripts(requirements), characters)`.
    pub fn ensure_fallback_pack_for(
        &mut self,
        graph: &Graph,
        node_ids: &[JsString],
        characters: &str,
    ) {
        let nodes = collect_nodes(graph, node_ids);
        ensure_fallback_pack(self, &nodes, characters);
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use scene_graph::scene::Graph;
    use scene_graph::types::{
        Field, JsString, NodeField, NodePatch, SceneNode, Slot, TextAutoResize,
    };

    use super::{
        FaceUse, laid_out_emoji_characters_of_nodes, needed_fallback_scripts, read_font_readiness,
    };
    use crate::web::WebFontManager;

    fn text_node(family: &str, text: &str) -> SceneNode {
        let mut node = scene_graph::scene::fields::empty_node();
        scene_graph::scene::fields::set(
            &mut node,
            NodeField::Type(Slot::Value(scene_graph::types::NodeType::Text)),
        );
        node.text = Field::Value(JsString::from(text));
        node.font_family = Field::Value(JsString::from(family));
        node.font_size = Field::Value(16.0);
        node.font_weight = Field::Value(400.0);
        node.text_auto_resize = Field::Value(TextAutoResize::WidthAndHeight);
        node
    }

    fn graph_with_text(family: &str, text: &str) -> (Graph, JsString) {
        let next_id = RefCell::new(0u32);
        let id_gen: scene_graph::scene::IdGen = Rc::new(RefCell::new(move |_: &_| {
            let mut n = next_id.borrow_mut();
            let id = format!("0:{}", *n);
            *n += 1;
            id
        }));
        let mut graph = Graph::new(id_gen).expect("graph");
        let page = graph.get_pages(false)[0].clone();
        graph
            .create_node(
                "TEXT",
                &page,
                &NodePatch(vec![
                    NodeField::Text(Slot::Value(JsString::from(text))),
                    NodeField::Fontfamily(Slot::Value(JsString::from(family))),
                    NodeField::Fontsize(Slot::Value(16.0)),
                    NodeField::Fontweight(Slot::Value(400.0)),
                    NodeField::Textautoresize(Slot::Value(TextAutoResize::WidthAndHeight)),
                ]),
            )
            .expect("text");
        (graph, page)
    }

    #[test]
    fn read_font_readiness_sorts_by_locale_compare() {
        let manager = WebFontManager::new().expect("the bundled faces read");
        let faces = vec![
            FaceUse {
                family: "Inter".to_owned(),
                style: "Regular".to_owned(),
                name: "Regular".to_owned(),
            },
            FaceUse {
                family: "arial".to_owned(),
                style: "Regular".to_owned(),
                name: "Regular".to_owned(),
            },
        ];
        let readiness = read_font_readiness(&manager, &faces);
        let order: Vec<&str> = readiness
            .faces
            .iter()
            .map(|face| face.family.as_str())
            .collect();
        assert_eq!(order, vec!["arial", "Inter"]);
    }

    #[test]
    fn an_unloaded_face_is_unknown_not_missing_for_fallback_and_emoji_fetches() {
        let manager = WebFontManager::new().expect("the bundled faces read");
        let node = text_node("MissingFont", "مرحبا 😀");
        assert!(
            needed_fallback_scripts(&manager, &[&node]).is_empty(),
            "unknown coverage (unloaded face) does not request a script fallback pack"
        );
        assert!(
            laid_out_emoji_characters_of_nodes(&manager, &[&node]).is_empty(),
            "unknown coverage does not request Noto Color Emoji"
        );
        // A loaded face with no glyph is `missing` and does request both.
        let loaded = text_node("Inter", "नमस्ते 😀");
        assert!(!needed_fallback_scripts(&manager, &[&loaded]).is_empty());
        assert_eq!(
            laid_out_emoji_characters_of_nodes(&manager, &[&loaded]),
            "😀"
        );

        let (graph, page) = graph_with_text("MissingFont", "مرحبا 😀");
        let mut manager = WebFontManager::new().expect("the bundled faces read");
        manager
            .resolve_graph_fonts(&graph, std::slice::from_ref(&page), "", false)
            .expect("resolves");
        assert!(
            !manager.is_loaded("Noto Naskh Arabic") && !manager.is_loaded("Noto Sans Arabic"),
            "no script fallback is fetched for an unloaded primary face"
        );
        assert!(
            !manager.is_loaded(crate::web::NOTO_COLOR_EMOJI_FAMILY),
            "no colour emoji font is fetched for an unloaded primary face"
        );
    }

    #[test]
    fn fallback_scripts_follow_the_ts_request_order() {
        let manager = WebFontManager::new().expect("the bundled faces read");
        let node = text_node("Inter", "नमस्ते مرحبا");
        let scripts = needed_fallback_scripts(&manager, &[&node]);
        assert_eq!(
            scripts,
            vec![
                super::FallbackScript::Arabic,
                super::FallbackScript::Devanagari,
            ],
            "letter scripts come in LETTER_FALLBACK_SCRIPTS order, not encounter order"
        );
    }

    #[test]
    fn traditional_han_and_text_language_select_cjk_tc() {
        let manager = WebFontManager::new().expect("the bundled faces read");
        let traditional = crate::traditional_han::TRADITIONAL_ONLY_HAN
            .chars()
            .next()
            .expect("the table has traditional-only characters");
        let text = traditional.to_string();
        let node = text_node("Inter", &text);
        assert_eq!(
            needed_fallback_scripts(&manager, &[&node]),
            vec![super::FallbackScript::CjkTc],
            "a Traditional-only Han character asks for Noto Sans TC before SC"
        );
        assert_eq!(
            super::FallbackScript::CjkTc.remote_families(),
            &["Noto Sans TC", "Noto Sans SC"]
        );

        let language_node = |language: &str| {
            let mut node = text_node("Inter", "漢");
            node.text_language = Field::Value(Some(JsString::from(language)));
            needed_fallback_scripts(&manager, &[&node])
        };
        assert_eq!(language_node("zh-TW"), vec![super::FallbackScript::CjkTc]);
        assert_eq!(language_node("zh-CN"), vec![super::FallbackScript::CjkSc]);
        assert_eq!(language_node("ja"), vec![super::FallbackScript::CjkJp]);
        assert_eq!(language_node("ko"), vec![super::FallbackScript::CjkKr]);
    }
}

#[cfg(test)]
mod kana_script_tests {
    #[test]
    fn is_kana_matches_hiragana_and_katakana_without_their_shared_marks() {
        for character in ['・', 'ー', '゛', '゜', '゠', '\u{FF70}', '\u{FF9E}', '。'] {
            assert!(
                !super::is_kana(character),
                "{character:?} is Script=Common, not kana"
            );
        }
        for character in [
            'ぁ', 'ん', 'ゝ', 'ァ', 'ヺ', 'ヽ', '㋐', '㌀', '\u{FF66}', '\u{FF9D}',
        ] {
            assert!(super::is_kana(character), "{character:?} is kana");
        }
    }
}

#[cfg(test)]
mod han_script_tests {
    #[test]
    fn is_han_matches_script_han_without_cjk_punctuation() {
        for character in ['。', '「', '」', '\u{3000}', '、', '〃'] {
            assert!(
                !super::is_han(character),
                "{character:?} is Script=Common, not Han"
            );
        }
        for character in ['漢', '字', '㐀', '〇', '〻', '\u{20000}'] {
            assert!(super::is_han(character), "{character:?} is Script=Han");
        }
    }
}
