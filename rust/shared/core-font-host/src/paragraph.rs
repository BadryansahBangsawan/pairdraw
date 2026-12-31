//! Paragraph building and text cases (`canvas/text/paragraph/index.ts`, `text/case.ts`,
//! `canvas/text/keycap.ts`): every style field the TS sets, style runs, truncation, a first-line
//! indent, and the text in the case it is shown.

use scene_graph::scene::shared_styles::range_font_style;
use scene_graph::types::{
    CharacterStyleOverride, Field, FontFeature, FontVariation, SceneNode, StyleRun, TextLength,
    TextLengthUnit,
};
use skia_safe::font_arguments::VariationPosition;
use skia_safe::font_arguments::variation_position::Coordinate;
use skia_safe::font_style::{Slant, Weight, Width};
use skia_safe::textlayout::{
    Paragraph, ParagraphBuilder, ParagraphStyle, PlaceholderAlignment, PlaceholderStyle, TextAlign,
    TextBaseline, TextDirection, TextHeightBehavior, TextStyle,
};
use skia_safe::{Color, Color4f, FontStyle, Paint};

use crate::fonts::{
    DEFAULT_FONT_FAMILY, DEFAULT_FONT_SIZE, Faces, resolve_paragraph_font_families,
};
use crate::layout::LineHeightRun;

/// `ELLIPSIS` (text/ellipsis.ts:5).
pub const ELLIPSIS: &str = "\u{2026}";

/// `COMBINING_KEYCAP` (canvas/text/keycap.ts:10).
const COMBINING_KEYCAP: char = '\u{20e3}';

/// `ZERO_WIDTH_SPACE`, what a keycap mark is laid out as (:13).
const ZERO_WIDTH_SPACE: char = '\u{200b}';

/// `ParagraphBuildOptions` and `ParagraphBlockOptions` together: what a paragraph needs beyond
/// its node's own style.
#[derive(Clone, Debug, Default)]
pub struct ParagraphOptions {
    /// `halfLeading`, which gets its own collection (`makeParagraphBuilder`).
    pub half_leading: bool,
    /// The paragraph's base colour, `ck.BLACK` when absent (`buildSkParagraph`'s `color`).
    pub color: Option<Color4f>,
    /// The paint complex fills draw the text with (`foregroundPaint`), pushed over both the
    /// text's own style and its runs.
    pub foreground: Option<Paint>,
    /// `block.firstLineIndent`: room before the first line, as a placeholder.
    pub first_line_indent: Option<f64>,
    /// `block.truncation`, in place of the node's own.
    pub truncation: Option<Truncation>,
    /// `block.edges`: which edges of the text this paragraph is, for leading trim.
    pub edges: Option<ParagraphEdges>,
}

/// `{ maxLines?, ellipsis? }`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Truncation {
    pub max_lines: Option<usize>,
    pub ellipsis: Option<&'static str>,
}

/// `ParagraphEdges`: leading trim only trims the text's own edges.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ParagraphEdges {
    pub first: bool,
    pub last: bool,
}

/// One shaped line, as CanvasKit's `ShapedLine` gives it.
#[derive(Clone, Debug, Default)]
pub struct ShapedLine {
    pub text_range_first: usize,
    pub text_range_last: usize,
    pub top: f64,
    pub bottom: f64,
    pub baseline: f64,
    pub runs: Vec<ShapedRun>,
}

/// One run of glyphs on a shaped line, as CanvasKit's `ShapedRun` gives it: the glyphs and their
/// pen positions in x/y pairs, and each glyph's UTF-8 offset into the shaped text.
#[derive(Clone, Debug, Default)]
pub struct ShapedRun {
    pub glyphs: Vec<u16>,
    pub positions: Vec<f64>,
    pub advance_x: f64,
    pub advance_y: f64,
    pub size: f64,
    pub font_family: String,
    pub utf8_starts: Vec<usize>,
}

/// `node.text` as a JavaScript string reads it, empty when absent.
pub fn text_units(node: &SceneNode) -> &[u16] {
    node.text.value().map_or(&[], |text| text.0.as_slice())
}

pub fn text_string(units: &[u16]) -> String {
    String::from_utf16_lossy(units)
}

/// `node.fontSize || DEFAULT_FONT_SIZE`.
pub fn base_font_size(node: &SceneNode) -> f64 {
    let size = node.font_size.value().copied().unwrap_or(0.0);
    if size == 0.0 { DEFAULT_FONT_SIZE } else { size }
}

/// `node.fontFamily || DEFAULT_FONT_FAMILY`.
pub fn base_family(node: &SceneNode) -> String {
    node.font_family
        .value()
        .map(|family| text_string(&family.0))
        .filter(|family| !family.is_empty())
        .unwrap_or_else(|| DEFAULT_FONT_FAMILY.to_owned())
}

/// `textLengthPixels` (scene-graph text/lengths.ts:7).
pub fn text_length_pixels(length: &TextLength, font_size: f64) -> f64 {
    if length.unit == TextLengthUnit::Pixels {
        length.value
    } else {
        (length.value / 100.0) * font_size
    }
}

/// `lineHeightPixels`: a line height in pixels, or `None` when automatic.
pub fn line_height_pixels(line_height: Option<&TextLength>, font_size: f64) -> Option<f64> {
    line_height.map(|height| text_length_pixels(height, font_size))
}

/// `glyphAdvanceSync(family, style, glyphId, fontSize)` (`text/font/glyphs.ts`): a glyph's
/// advance at `font_size`, read from the font's static metrics, or `None` when the family is not
/// loaded or has no such glyph.
pub fn glyph_advance(
    faces: &Faces,
    family: &str,
    style: &str,
    glyph_id: u16,
    font_size: f64,
) -> Option<f64> {
    let typeface = faces.typeface(family, style)?;
    if usize::from(glyph_id) >= typeface.count_glyphs() {
        return None;
    }
    let mut font = skia_safe::Font::from_typeface(typeface, font_size as f32);
    font.set_hinting(skia_safe::FontHinting::None);
    let mut width = [0.0_f32];
    font.get_widths(&[glyph_id], &mut width);
    Some(f64::from(width[0]))
}

/// `lineStepPixels`: a percent line height steps lines by whole pixels.
pub fn line_step_pixels(line_height: Option<&TextLength>, font_size: f64) -> Option<f64> {
    let height = line_height?;
    let pixels = text_length_pixels(height, font_size);
    Some(if height.unit == TextLengthUnit::Pixels {
        pixels
    } else {
        js_round(pixels)
    })
}

/// `Math.round(x)`.
pub fn js_round(x: f64) -> f64 {
    let floor = x.floor();
    if x - floor >= 0.5 { floor + 1.0 } else { floor }
}

/// `rangeFontStyle(node, style)` for a run, `None` when the run sets no face name of its own.
fn run_font_style(node: &SceneNode, run: Option<&CharacterStyleOverride>) -> Option<String> {
    match run {
        None => node
            .font_style
            .value()
            .cloned()
            .flatten()
            .map(|style| text_string(&style.0)),
        Some(style) => match range_font_style(node, style) {
            Field::Value(Some(style)) => Some(text_string(&style.0)),
            _ => None,
        },
    }
}

/// `faceStyleKey({ fontWeight, italic, fontStyle })` (scene-graph font-style.ts:149).
fn face_style_key(weight: f64, italic: bool, font_style: Option<&str>) -> String {
    let key = sg_font_style::face_load_key(weight, italic);
    let Some(font_style) = font_style else {
        return key;
    };
    let spelling = sg_font_style::style_spelling(font_style);
    let named = [
        sg_font_style::style_spelling(&key),
        sg_font_style::style_spelling(&sg_font_style::standard_style_name(weight, italic)),
    ];
    if named.contains(&spelling) {
        key
    } else {
        font_style.to_owned()
    }
}

/// `resolveTextDirection`/`resolveNodeTextDirection` (scene-graph text/direction.ts).
pub fn resolve_node_text_direction(node: &SceneNode) -> &'static str {
    let direction = node.text_direction.value().map(|value| value.as_str());
    match direction {
        Some("LTR") => return "LTR",
        Some("RTL") => return "RTL",
        _ => {}
    }
    detect_text_direction(text_units(node))
}

/// Scripts written right to left, then left to right, as `direction.ts` tests them character by
/// character.
fn detect_text_direction(units: &[u16]) -> &'static str {
    // Read only as far as the first character that decides, not the whole text.
    for character in char::decode_utf16(units.iter().copied()) {
        let code = u32::from(character.unwrap_or(char::REPLACEMENT_CHARACTER));
        if is_rtl_script(code) {
            return "RTL";
        }
        if is_ltr_script(code) {
            return "LTR";
        }
    }
    "LTR"
}

fn in_range(code: u32, start: u32, end: u32) -> bool {
    (start..=end).contains(&code)
}

fn is_rtl_script(code: u32) -> bool {
    in_range(code, 0x0590, 0x05ff) // Hebrew
        || in_range(code, 0x0600, 0x06ff) // Arabic
        || in_range(code, 0x0700, 0x074f) // Syriac
        || in_range(code, 0x0750, 0x077f) // Arabic Supplement
        || in_range(code, 0x0780, 0x07bf) // Thaana
        || in_range(code, 0x07c0, 0x07ff) // NKo
        || in_range(code, 0x08a0, 0x08ff) // Arabic Extended-A
        || in_range(code, 0xfb1d, 0xfb4f) // Hebrew presentation forms
        || in_range(code, 0xfb50, 0xfdff) // Arabic presentation forms A
        || in_range(code, 0xfe70, 0xfeff) // Arabic presentation forms B
        || in_range(code, 0x1e900, 0x1e95f) // Adlam
}

fn is_ltr_script(code: u32) -> bool {
    in_range(code, 0x0041, 0x005a) // Latin capitals
        || in_range(code, 0x0061, 0x007a) // Latin small
        || in_range(code, 0x00c0, 0x024f) // Latin-1 Supplement, Extended-A/B
        || in_range(code, 0x0370, 0x03ff) // Greek
        || in_range(code, 0x0400, 0x04ff) // Cyrillic
        || in_range(code, 0x1e00, 0x1eff) // Latin Extended Additional
        || in_range(code, 0x2c60, 0x2c7f) // Latin Extended-C
        || in_range(code, 0xa720, 0xa7ff) // Latin Extended-D
}

/// `transformTextCase` (text/case.ts:22) for the cases a node can set, with `continuesWord`.
fn transform_text_case(units: &[u16], case: &str, continues_word: bool) -> String {
    let text = text_string(units);
    match case {
        "UPPER" => text.to_uppercase(),
        "LOWER" => text.to_lowercase(),
        "TITLE" => {
            let rest_len = if continues_word {
                text.char_indices()
                    .take_while(|(_, character)| is_word_character(*character))
                    .map(|(index, character)| index + character.len_utf8())
                    .last()
                    .unwrap_or(0)
            } else {
                0
            };
            let rest = &text[..rest_len];
            rest.to_lowercase() + &capitalize_words(&text[rest_len..])
        }
        _ => text,
    }
}

/// A character the word regexes treat as a letter, mark or number.
fn is_word_character(character: char) -> bool {
    character.is_alphanumeric() || is_word_mark(character)
}

/// `capitalized`: each word's first character upper, the rest lower.
fn capitalize_words(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut at_word_start = true;
    for character in text.chars() {
        let word = character.is_alphanumeric();
        if word && at_word_start {
            out.extend(character.to_uppercase());
        } else if word {
            out.extend(character.to_lowercase());
        } else {
            out.push(character);
        }
        at_word_start = !word && !is_word_mark(character);
    }
    out
}

/// A combining mark goes on with its word.
fn is_word_mark(character: char) -> bool {
    matches!(u32::from(character), 0x0300..=0x036f | 0x1ab0..=0x1aff | 0x20d0..=0x20ff)
}

/// `continuesWord(text, index)` (`text/case.ts:48`): whether the character before `index` goes
/// on with a word.
fn continues_word(units: &[u16], index: usize) -> bool {
    if index == 0 {
        return false;
    }
    let start = index.saturating_sub(2);
    let slice = String::from_utf16_lossy(units.get(start..index.min(units.len())).unwrap_or(&[]));
    slice.chars().last().is_some_and(is_word_character)
}

/// `laidOutText` (canvas/text/keycap.ts:22): a keycap mark as a zero-width space, offsets kept.
pub fn laid_out_text(text: String) -> String {
    if text.contains(COMBINING_KEYCAP) {
        text.replace(COMBINING_KEYCAP, &ZERO_WIDTH_SPACE.to_string())
    } else {
        text
    }
}

/// `textCaseSegments`: the text in stretches of one case each, its runs' own and the node's
/// between them, as `(start, end, case)` in UTF-16 units.
fn text_case_segments(node: &SceneNode) -> Vec<(usize, usize, String)> {
    let length = text_units(node).len();
    let node_case = node
        .text_case
        .value()
        .map(|case| case.as_str().to_owned())
        .unwrap_or_else(|| "ORIGINAL".to_owned());
    let mut runs: Vec<&StyleRun> = node
        .style_runs
        .value()
        .map_or(Vec::new(), |runs| runs.iter().collect());
    runs.sort_by(|a, b| a.start.total_cmp(&b.start));
    let mut segments: Vec<(usize, usize, String)> = Vec::new();
    let mut add = |start: usize, end: usize, case: &str| {
        if end <= start {
            return;
        }
        match segments.last_mut() {
            Some(previous) if previous.1 == start && previous.2 == case => previous.1 = end,
            _ => segments.push((start, end, case.to_owned())),
        }
    };
    let mut at = 0;
    for run in runs {
        let start = at.max(run.start as usize);
        let end = length.min((run.start + run.length) as usize);
        add(at, start, &node_case);
        let run_case = run
            .style
            .text_case
            .value()
            .map(|case| case.as_str().to_owned())
            .unwrap_or_else(|| node_case.clone());
        add(start, end, &run_case);
        at = at.max(end);
    }
    add(at, length, &node_case);
    segments
}

/// `shownTextSlice(node, start, end)` (text/case.ts:100): the text as it is shown.
pub fn shown_text_slice(node: &SceneNode, start: usize, end: usize) -> String {
    shown_slice_of(text_units(node), &text_case_segments(node), start, end)
}

/// `shown_text_slice` with the text's case `segments` at hand, for a caller that cuts a text into
/// its runs: reading every run again for each run took the square of their number.
fn shown_slice_of(
    units: &[u16],
    segments: &[(usize, usize, String)],
    start: usize,
    end: usize,
) -> String {
    let mut shown = String::new();
    // The segments follow one another, so the ones before `start` are passed over in one step.
    let first = segments.partition_point(|segment| segment.1 <= start);
    for (from_segment, to_segment, case) in &segments[first..] {
        if *from_segment >= end {
            break;
        }
        let from = start.max(*from_segment);
        let to = end.min(*to_segment);
        if to <= from {
            continue;
        }
        shown.push_str(&transform_text_case(
            &units[from..to],
            case,
            continues_word(units, from),
        ));
    }
    shown
}

/// `shownText(node)`: the whole text as it is shown.
pub fn shown_text(node: &SceneNode) -> String {
    let runs = node
        .style_runs
        .value()
        .map_or(Vec::new(), |runs| runs.clone());
    let node_case = node
        .text_case
        .value()
        .map(|case| case.as_str())
        .unwrap_or("ORIGINAL");
    if runs.iter().all(|run| run.style.text_case.value().is_none()) {
        return transform_text_case(text_units(node), node_case, false);
    }
    shown_text_slice(node, 0, text_units(node).len())
}

/// `shownCharacters(node)` (`text/case.ts:111`): each character of the shown text with the
/// UTF-16 index of the source character it comes from.
pub fn shown_characters(node: &SceneNode) -> Vec<(String, usize)> {
    let units = text_units(node);
    let mut result: Vec<(String, usize)> = Vec::new();
    for (segment_start, segment_end, case) in text_case_segments(node) {
        let slice = units.get(segment_start..segment_end).unwrap_or(&[]);
        let whole: Vec<char> =
            transform_text_case(slice, &case, continues_word(units, segment_start))
                .chars()
                .collect();
        let slice_text = String::from_utf16_lossy(slice);
        let mut sources: Vec<(Vec<char>, usize)> = Vec::new();
        let mut source_index = segment_start;
        for source_character in slice_text.chars() {
            let source_units: Vec<u16> = source_character.encode_utf16(&mut [0; 2]).to_vec();
            let shown =
                transform_text_case(&source_units, &case, continues_word(units, source_index));
            sources.push((shown.chars().collect(), source_index));
            source_index += source_character.len_utf16();
        }
        let aligned = sources.iter().map(|(shown, _)| shown.len()).sum::<usize>() == whole.len();
        let mut at = 0usize;
        for (shown, source_index) in sources {
            for character in shown {
                let character = if aligned {
                    whole.get(at).copied().unwrap_or(character)
                } else {
                    character
                };
                result.push((character.to_string(), source_index));
                at += 1;
            }
        }
    }
    result
}

/// `buildTruncateOpts(node)` (paragraph/index.ts:57).
pub fn truncate_opts(node: &SceneNode) -> Truncation {
    let truncation = node
        .text_truncation
        .value()
        .map(|value| value.as_str())
        .unwrap_or("DISABLED");
    let auto_resize = node.text_auto_resize.value().map(|value| value.as_str());
    if truncation != "ENDING" && auto_resize != Some("TRUNCATE") {
        return Truncation::default();
    }
    let max_lines = node.max_lines.value().copied().flatten();
    match max_lines {
        Some(lines) if lines > 0.0 => Truncation {
            max_lines: Some(lines as usize),
            ellipsis: Some(ELLIPSIS),
        },
        _ if auto_resize == Some("TRUNCATE") => Truncation::default(),
        _ => Truncation {
            max_lines: None,
            ellipsis: Some(ELLIPSIS),
        },
    }
}

/// `getParagraphTextAlign`: the alignment, resolved against a right-to-left text.
fn text_align(node: &SceneNode, direction: &str) -> TextAlign {
    match node
        .text_align_horizontal
        .value()
        .map(|value| value.as_str())
    {
        Some("CENTER") => TextAlign::Center,
        Some("RIGHT") => {
            if direction == "RTL" {
                TextAlign::Left
            } else {
                TextAlign::Right
            }
        }
        Some("JUSTIFIED") => TextAlign::Justify,
        _ => {
            if direction == "RTL" {
                TextAlign::Right
            } else {
                TextAlign::Left
            }
        }
    }
}

/// `blockHeightBehavior(ck, leadingTrim, edges)`: which edges a leading trim trims.
fn text_height_behavior(
    leading_trim: &str,
    edges: Option<ParagraphEdges>,
) -> Option<TextHeightBehavior> {
    let Some(edges) = edges else {
        return (leading_trim == "CAP_HEIGHT").then_some(TextHeightBehavior::DisableAll);
    };
    if leading_trim != "CAP_HEIGHT" {
        return None;
    }
    Some(if edges.first && edges.last {
        TextHeightBehavior::DisableAll
    } else if edges.first {
        TextHeightBehavior::DisableFirstAscent
    } else if edges.last {
        TextHeightBehavior::DisableLastDescent
    } else {
        TextHeightBehavior::All
    })
}

/// The style a run is set in, resolved from the node and the run's overrides.
#[derive(Clone, Debug)]
struct RunFace {
    family: String,
    weight: f64,
    italic: bool,
    style_key: String,
    size: f64,
    line_height: Option<TextLength>,
    letter_spacing: TextLength,
    language: Option<String>,
    variations: Vec<(String, f64)>,
    features: Vec<(String, i32)>,
}

/// `style.fontFeatures ?? node.fontFeatures`, as `textFontFeatures` gives them.
fn font_features(run: Option<&CharacterStyleOverride>, node: &SceneNode) -> Vec<(String, i32)> {
    let features: Vec<FontFeature> = run
        .and_then(|style| style.font_features.value().cloned())
        .or_else(|| node.font_features.value().cloned())
        .unwrap_or_default();
    features
        .iter()
        .map(|feature| {
            (
                text_string(&feature.tag.0).to_lowercase(),
                i32::from(feature.enabled),
            )
        })
        .collect()
}

/// `style.fontVariations ?? node.fontVariations`.
fn set_variations(run: Option<&CharacterStyleOverride>, node: &SceneNode) -> Vec<FontVariation> {
    run.and_then(|style| style.font_variations.value().cloned())
        .or_else(|| node.font_variations.value().cloned())
        .unwrap_or_default()
}

/// `drawnFontVariations` (canvas/text/font-families.ts:44): the named instance's axes, then the
/// text's own, `opsz` following the font size while the optical size does; a family with no face
/// loaded takes the text's weight on its variable fallback.
#[expect(
    clippy::too_many_arguments,
    reason = "the TS call site passes the same fields"
)]
pub fn drawn_variations(
    faces: &Faces,
    family: &str,
    weight: f64,
    italic: bool,
    style_key: &str,
    font_size: f64,
    variations: &[FontVariation],
    optical_size_from_font_size: bool,
) -> Vec<(String, f64)> {
    let weight_key = sg_font_style::face_load_key(weight, italic);
    let named = faces
        .named_instance_variations(family, style_key)
        .or_else(|| faces.named_instance_variations(family, &weight_key))
        .unwrap_or_default();
    let set: Vec<(String, f64)> = if optical_size_from_font_size {
        let mut set: Vec<(String, f64)> = variations
            .iter()
            .filter(|variation| text_string(&variation.axis.0) != "opsz")
            .map(|variation| (text_string(&variation.axis.0), variation.value))
            .collect();
        set.push(("opsz".to_owned(), font_size));
        set
    } else {
        variations
            .iter()
            .map(|variation| (text_string(&variation.axis.0), variation.value))
            .collect()
    };
    let mut axes: Vec<(String, f64)> = named;
    for (axis, value) in set {
        match axes.iter_mut().find(|(loaded, _)| *loaded == axis) {
            Some(entry) => entry.1 = value,
            None => axes.push((axis, value)),
        }
    }
    if !axes.iter().any(|(axis, _)| axis == "wght")
        && faces
            .loaded_face(family, weight, italic, style_key)
            .is_none()
    {
        axes.push(("wght".to_owned(), weight));
    }
    axes
}

fn face_of(
    faces: &Faces,
    node: &SceneNode,
    run: Option<&CharacterStyleOverride>,
    size: f64,
) -> RunFace {
    let family = run
        .and_then(|style| style.font_family.value())
        .map(|family| text_string(&family.0))
        .filter(|family| !family.is_empty())
        .unwrap_or_else(|| base_family(node));
    let weight = run
        .and_then(|style| style.font_weight.value().copied())
        .filter(|weight| *weight != 0.0)
        .or_else(|| node.font_weight.value().copied())
        .unwrap_or(400.0);
    let italic = run
        .and_then(|style| style.italic.value().copied())
        .unwrap_or_else(|| node.italic.value().copied().unwrap_or(false));
    let font_style = run_font_style(node, run);
    let style_key = face_style_key(weight, italic, font_style.as_deref());
    let letter_spacing = run
        .and_then(|style| style.letter_spacing.value().cloned())
        .or_else(|| node.letter_spacing.value().cloned())
        .unwrap_or(TextLength {
            unit: TextLengthUnit::Percent,
            value: 0.0,
        });
    let line_height = run
        .and_then(|style| style.line_height.value().cloned().flatten())
        .or_else(|| node.line_height.value().cloned().flatten());
    let language = run
        .and_then(|style| style.text_language.value().cloned().flatten())
        .or_else(|| node.text_language.value().cloned().flatten())
        .map(|language| text_string(&language.0))
        .filter(|language| !language.is_empty());
    let variations = set_variations(run, node);
    let optical = run
        .and_then(|style| style.optical_size_from_font_size.value().copied())
        .unwrap_or_else(|| {
            node.optical_size_from_font_size
                .value()
                .copied()
                .unwrap_or(false)
        });
    let drawn = drawn_variations(
        faces,
        &family,
        weight,
        italic,
        &style_key,
        size,
        &variations,
        optical,
    );
    RunFace {
        family,
        weight,
        italic,
        style_key,
        size,
        line_height,
        letter_spacing,
        language,
        variations: drawn,
        features: font_features(run, node),
    }
}

/// `styleRunColor`: the colour a style run's text is drawn in, its first visible solid fill, or
/// `baseColor` when it has none.
fn run_color(style: &CharacterStyleOverride, base: Color4f) -> Color4f {
    let fill = style.fills.value().and_then(|fills| {
        fills
            .iter()
            .find(|fill| fill.visible && fill.type_.as_str() == "SOLID")
    });
    match fill {
        Some(fill) => Color4f::new(
            fill.color.r as f32,
            fill.color.g as f32,
            fill.color.b as f32,
            (fill.color.a * fill.opacity) as f32,
        ),
        None => base,
    }
}

/// A `TextStyle` with its colour: the paragraph draws a colour through the style's foreground,
/// which keeps the float components `TextStyle.color` would clip to 8-bit sRGB.
fn drawn_style(
    faces: &Faces,
    face: &RunFace,
    half_leading: bool,
    color: Color4f,
    foreground: Option<&Paint>,
) -> TextStyle {
    let mut style = text_style_for(faces, face, half_leading);
    let mut paint = Paint::default();
    paint.set_anti_alias(true);
    paint.set_color4f(color, None);
    style.set_foreground_paint(foreground.unwrap_or(&paint));
    style
}

/// The face text draws one character's run in, as `fontAt` reads it: the family, the loaded
/// style key the paragraph asks it for, and the axes it draws it at (`drawnFontVariations`).
pub fn drawn_face(
    faces: &Faces,
    node: &SceneNode,
    run: Option<&CharacterStyleOverride>,
    size: f64,
) -> (String, String, Vec<(String, f64)>) {
    let face = face_of(faces, node, run, size);
    let style = faces.drawn_style_key(&face.family, face.weight, face.italic, &face.style_key);
    (face.family, style, face.variations)
}

/// `textFontFace(node, style)`: the face a node or one of its runs asks for.
pub fn text_font_face(node: &SceneNode, run: Option<&CharacterStyleOverride>) -> (String, String) {
    let family = run
        .and_then(|style| style.font_family.value())
        .map(|family| text_string(&family.0))
        .filter(|family| !family.is_empty())
        .unwrap_or_else(|| base_family(node));
    let weight = run
        .and_then(|style| style.font_weight.value().copied())
        .filter(|weight| *weight != 0.0)
        .or_else(|| node.font_weight.value().copied())
        .filter(|weight| *weight != 0.0)
        .unwrap_or(400.0);
    let italic = run
        .and_then(|style| style.italic.value().copied())
        .unwrap_or_else(|| node.italic.value().copied().unwrap_or(false));
    let font_style = run_font_style(node, run);
    (
        family,
        face_style_key(weight, italic, font_style.as_deref()),
    )
}

/// `textFontVariations`: `{ axis, value }` pairs, `None` when empty.
fn apply_variations(style: &mut TextStyle, variations: &[(String, f64)]) {
    if variations.is_empty() {
        return;
    }
    let coordinates: Vec<Coordinate> = variations
        .iter()
        .map(|(axis, value)| Coordinate {
            axis: four_byte_tag(axis),
            value: *value as f32,
        })
        .collect();
    let position = VariationPosition {
        coordinates: &coordinates,
    };
    let args = skia_safe::FontArguments::new().set_variation_design_position(position);
    style.set_font_arguments(Some(&args));
}

/// A four-character axis tag as Skia reads it.
fn four_byte_tag(axis: &str) -> skia_safe::FourByteTag {
    let bytes = axis.as_bytes();
    let at = |index: usize| char::from(*bytes.get(index).unwrap_or(&b' '));
    skia_safe::FourByteTag::from_chars(at(0), at(1), at(2), at(3))
}

/// `drawnFontStyle`: the face of the family that is loaded, asked for as it is loaded.
fn drawn_font_style(face: &RunFace, faces: &Faces) -> FontStyle {
    let Some(drawn) = faces.loaded_face(&face.family, face.weight, face.italic, &face.style_key)
    else {
        return FontStyle::new(
            Weight::from(face.weight as i32),
            Width::NORMAL,
            if face.italic {
                Slant::Italic
            } else {
                Slant::Upright
            },
        );
    };
    FontStyle::new(
        Weight::from(drawn.weight as i32),
        Width::NORMAL,
        if drawn.italic {
            Slant::Italic
        } else {
            Slant::Upright
        },
    )
}

/// A `TextStyle` for one run (`pushStyleRun` and the base style).
fn text_style_for(faces: &Faces, face: &RunFace, half_leading: bool) -> TextStyle {
    let mut style = TextStyle::new();
    style.set_color(Color::BLACK);
    style.set_font_families(&resolve_paragraph_font_families(
        faces,
        &face.family,
        &face.style_key,
    ));
    style.set_font_size(face.size as f32);
    style.set_font_style(drawn_font_style(face, faces));
    if let Some(language) = &face.language {
        style.set_locale(language);
    }
    style.set_letter_spacing(text_length_pixels(&face.letter_spacing, face.size) as f32);
    if let Some(line_height) = line_height_pixels(face.line_height.as_ref(), face.size) {
        // `heightMultiplier`: CanvasKit sets the style's height override with it.
        if line_height != 0.0 && face.size != 0.0 {
            style.set_height((line_height / face.size) as f32);
            style.set_height_override(true);
        }
    }
    style.set_half_leading(half_leading);
    for (name, value) in &face.features {
        style.add_font_feature(name.as_str(), *value);
    }
    apply_variations(&mut style, &face.variations);
    style
}

/// `resolveParagraphLayoutWidth` (paragraph/index.ts:41).
pub fn layout_width(node: &SceneNode, max_width: Option<f64>) -> f64 {
    if let Some(width) = max_width {
        return width;
    }
    if node
        .text_auto_resize
        .value()
        .is_some_and(|value| value.as_str() == "WIDTH_AND_HEIGHT")
    {
        // Auto-width text wraps at its max width, raised to its min width; without one its box
        // takes its longest line.
        return auto_width_wrap_width(node).unwrap_or(1e6);
    }
    let width = node.width.value().copied().unwrap_or(0.0);
    if width == 0.0 { 1e6 } else { width }
}

/// `autoWidthWrapWidth(node)` (layout/text-measurement.ts:43).
pub fn auto_width_wrap_width(node: &SceneNode) -> Option<f64> {
    let max_width = node.max_width.value().copied().flatten()?;
    let min_width = node.min_width.value().copied().flatten().unwrap_or(0.0);
    Some(max_width.max(min_width))
}

/// `numbered_line_heights` (`lineHeightRuns` in layout/build.ts): line heights by paragraph
/// index, `lead` places before the text: each run's, the text's elsewhere.
pub fn line_height_runs(node: &SceneNode, lead: usize) -> Vec<LineHeightRun> {
    // A line height of zero lays lines out as auto; a percent one under half a pixel steps them
    // by none, as Figma does.
    let step = |line_height: Option<&TextLength>, font_size: f64| -> Option<f64> {
        line_step_pixels(line_height, font_size).filter(|pixels| *pixels != 0.0)
    };
    let node_size = node.font_size.value().copied().unwrap_or(0.0);
    let own = |size: f64| step(node.line_height.value().cloned().flatten().as_ref(), size);
    let mut runs: Vec<LineHeightRun> = Vec::new();
    let mut add = |start: usize, end: usize, line_height: Option<f64>| {
        if let Some(last) = runs.last_mut()
            && last.end == start
            && last.line_height == line_height
        {
            last.end = end;
            return;
        }
        runs.push(LineHeightRun {
            start,
            end,
            line_height,
        });
    };
    let text_length = text_units(node).len();
    let mut position = 0usize;
    for run in node
        .style_runs
        .value()
        .map_or(&[][..], |runs| runs.as_slice())
    {
        let start = run.start.max(0.0) as usize;
        let end = (run.start + run.length).max(0.0) as usize;
        if position < start {
            add(position + lead, start + lead, own(node_size));
        }
        let run_size = run
            .style
            .font_size
            .value()
            .copied()
            .filter(|size| *size != 0.0)
            .unwrap_or(node_size);
        let line_height = match run.style.line_height.value().cloned().flatten() {
            Some(own_height) => step(Some(&own_height), run_size),
            None => own(run_size),
        };
        add(start + lead, end + lead, line_height);
        position = end;
    }
    if position < text_length {
        add(position + lead, text_length + lead, own(node_size));
    }
    runs
}

/// `sliceStyleRuns(runs, start, end)`: style runs of `text[start, end)` in the slice's indices.
pub fn slice_style_runs(runs: &[StyleRun], start: usize, end: usize) -> Vec<StyleRun> {
    let mut sliced = Vec::new();
    for run in runs {
        let from = (run.start.max(start as f64)) as usize;
        let to = ((run.start + run.length).min(end as f64)) as usize;
        if to > from {
            sliced.push(StyleRun {
                start: (from - start) as f64,
                length: (to - from) as f64,
                style: run.style.clone(),
            });
        }
    }
    sliced
}

/// `buildSkParagraph` (paragraph/index.ts:295): the node's text in its style runs, not yet laid
/// out.
pub fn build(
    faces: &Faces,
    node: &SceneNode,
    options: &ParagraphOptions,
) -> Result<Paragraph, String> {
    let units = text_units(node);
    let base_size = base_font_size(node);
    let direction = resolve_node_text_direction(node);
    let truncation = options.truncation.unwrap_or_else(|| truncate_opts(node));
    let base_face = face_of(faces, node, None, base_size);
    let base_style = text_style_for(faces, &base_face, options.half_leading);

    let leading_trim = node
        .leading_trim
        .value()
        .map(|value| value.as_str())
        .unwrap_or("NONE");
    let mut paragraph_style = ParagraphStyle::new();
    paragraph_style.set_text_align(text_align(node, direction));
    paragraph_style.set_text_direction(if direction == "RTL" {
        TextDirection::RTL
    } else {
        TextDirection::LTR
    });
    if let Some(behavior) = text_height_behavior(leading_trim, options.edges) {
        paragraph_style.set_text_height_behavior(behavior);
    }
    if let Some(max_lines) = truncation.max_lines {
        paragraph_style.set_max_lines(max_lines);
    }
    if let Some(ellipsis) = truncation.ellipsis {
        paragraph_style.set_ellipsis(ellipsis);
    }
    paragraph_style.set_text_style(&base_style);

    let mut builder =
        ParagraphBuilder::new(&paragraph_style, faces.collection(options.half_leading));
    if let Some(indent) = options.first_line_indent {
        let placeholder = PlaceholderStyle::new(
            indent as f32,
            0.0,
            PlaceholderAlignment::Baseline,
            TextBaseline::Alphabetic,
            0.0,
        );
        builder.add_placeholder(&placeholder);
    }

    let base_color = options.color.unwrap_or(Color4f::new(0.0, 0.0, 0.0, 1.0));
    let runs = node
        .style_runs
        .value()
        .map_or(Vec::new(), |runs| runs.clone());
    let segments = text_case_segments(node);
    let add = |builder: &mut ParagraphBuilder,
               start: usize,
               end: usize,
               face: &RunFace,
               color: Color4f| {
        let style = drawn_style(
            faces,
            face,
            options.half_leading,
            color,
            options.foreground.as_ref(),
        );
        builder.push_style(&style);
        builder.add_text(laid_out_text(shown_slice_of(units, &segments, start, end)));
    };
    let mut pos = 0usize;
    for run in &runs {
        let start = run.start.max(0.0) as usize;
        let end = (run.start + run.length).max(0.0) as usize;
        if pos < start {
            let face = face_of(faces, node, None, base_size);
            add(&mut builder, pos, start, &face, base_color);
            builder.pop();
        }
        let run_size = run
            .style
            .font_size
            .value()
            .copied()
            .filter(|size| *size != 0.0)
            .unwrap_or(base_size);
        let run_face = face_of(faces, node, Some(&run.style), run_size);
        let run_color = run_color(&run.style, base_color);
        add(&mut builder, start, end, &run_face, run_color);
        builder.pop();
        pos = pos.max(end);
    }
    if pos < units.len() {
        let face = face_of(faces, node, None, base_size);
        add(&mut builder, pos, units.len(), &face, base_color);
        builder.pop();
    }
    Ok(builder.build())
}
