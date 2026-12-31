//! `canvas/text/layout/build.ts`'s `buildBlocks` and `scene-graph`'s `text/lists.ts`: text with
//! lists, paragraph spacing, or a first-line indent, laid out one paragraph per native
//! paragraph. Skia has no hanging indent, so each list item lays out at the width its indent
//! leaves, beside a marker of its own.

use std::collections::BTreeMap;

use core_text::lists::{format_list_number, list_number_format};
use scene_graph::scene::extra::{paragraph_spacing_at, paragraph_style_at};
use scene_graph::scene::shared_styles::range_font_style;
use scene_graph::types::{
    CharacterStyleOverride, Field, FontFeature, JsString, SceneNode, SceneNodeTextAlignHorizontal,
    SceneNodeTextTruncation, StyleRun, TextAutoResize, TextCase, TextDecoration, TextDirection,
    TextListType, TextParagraphStyle,
};

use crate::fonts::{DEFAULT_FONT_SIZE, Faces};
use crate::layout::{BlockRebuild, TextLayout, TextLayoutBlock, TextLayoutMarker};
use crate::measure::paragraph_lines;
use crate::paragraph::{
    ParagraphEdges, ParagraphOptions, Truncation, base_family, build, glyph_advance,
    resolve_node_text_direction, shown_text, slice_style_runs, text_font_face, text_units,
    truncate_opts,
};

/// A list item's indent per level, in ems of the list's first character.
const LIST_INDENT_EMS: f64 = 1.5;
/// Figma widens ordered lists by the advance of glyph 48 per extra digit: the character code of
/// "0" read as a glyph ID. Measured in live Figma for Inter, Roboto, DM Sans, and others.
const LIST_DIGIT_GLYPH_ID: u16 = 48;
/// A digit's width, in ems, for a font whose glyphs cannot be read.
const FALLBACK_DIGIT_EMS: f64 = 0.6;
/// The placeholder a first-line indent puts before the text takes one UTF-16 unit, three bytes.
const PLACEHOLDER_UTF8_LENGTH: usize = 3;

/// The marker of an unordered item, at every level (`LIST_BULLET`).
const LIST_BULLET: char = '\u{2022}';

/// A paragraph's characters: `start` to `end`, not counting the newline that ends it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TextParagraphRange {
    pub start: usize,
    pub end: usize,
}

/// `textParagraphRanges(text)`: one range per line ending at a newline, and one after the last.
pub fn text_paragraph_ranges(units: &[u16]) -> Vec<TextParagraphRange> {
    let mut ranges = Vec::new();
    let mut start = 0usize;
    for (at, &unit) in units.iter().enumerate() {
        if unit == u16::from(b'\n') {
            ranges.push(TextParagraphRange { start, end: at });
            start = at + 1;
        }
    }
    ranges.push(TextParagraphRange {
        start,
        end: units.len(),
    });
    ranges
}

/// A list item paragraph and what marks it (`TextListItem`).
#[derive(Clone, Debug)]
#[expect(
    dead_code,
    reason = "the layout reads a marker and its indent; an item's range and count start are the rest of the TS type"
)]
pub struct TextListItem {
    pub start: usize,
    pub end: usize,
    pub paragraph: usize,
    pub list_type: TextListType,
    /// Nesting level, from 1.
    pub level: f64,
    /// The item's number among the items of its list at its level, from 1.
    pub ordinal: f64,
    /// The marker drawn before the item: a bullet, or its number and a period.
    pub marker: String,
    /// Whether the item starts a new count at its level.
    pub starts_list: bool,
    /// The paragraph that starts the group of list items this item belongs to.
    pub group_start: f64,
}

/// A level's running count: its list type and items so far.
#[derive(Clone, Copy)]
struct LevelCount {
    list_type: TextListType,
    count: f64,
}

/// The TS `counts` array: its length, its elements, and the counts kept under fractional keys.
#[derive(Default)]
struct Counts {
    length: usize,
    elements: BTreeMap<usize, LevelCount>,
    /// Fractional `level - 1` keys, by their bits.
    properties: Vec<(u64, LevelCount)>,
}

impl Counts {
    /// `counts.length = value`: a length that is not a whole number throws `RangeError`.
    fn set_length(&mut self, value: f64) -> Result<(), String> {
        if value.is_nan() || value.fract() != 0.0 || value < 0.0 {
            return Err("RangeError: Invalid array length".to_owned());
        }
        let length = value as usize;
        self.elements.retain(|&at, _| at < length);
        self.length = length;
        Ok(())
    }

    /// `counts[key]`: `key` is `level - 1`, a whole number or a fraction.
    fn get(&self, key: f64) -> Option<LevelCount> {
        if key.fract() == 0.0 {
            self.elements.get(&(key as usize)).copied()
        } else {
            let bits = key.to_bits();
            self.properties
                .iter()
                .find(|(k, _)| *k == bits)
                .map(|(_, count)| *count)
        }
    }

    /// `counts[key] = count`.
    fn set(&mut self, key: f64, count: LevelCount) {
        if key.fract() == 0.0 {
            let at = key as usize;
            self.elements.insert(at, count);
            self.length = self.length.max(at + 1);
        } else {
            let bits = key.to_bits();
            match self.properties.iter_mut().find(|(k, _)| *k == bits) {
                Some(entry) => entry.1 = count,
                None => self.properties.push((bits, count)),
            }
        }
    }

    /// `counts.slice(0, end).some((entry) => entry !== undefined)`.
    fn any_before(&self, end: f64) -> bool {
        let end = end.trunc().clamp(0.0, self.length as f64) as usize;
        self.elements.range(..end).next().is_some()
    }
}

/// `Math.min(a, b)`: NaN when either is.
fn js_min(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else {
        a.min(b)
    }
}

/// `Math.max(a, b)`: NaN when either is.
fn js_max(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else {
        a.max(b)
    }
}

/// `textListItems(text, paragraphs)` (`text/lists.ts:87`): the list items of a text, numbered as
/// Figma numbers them.
pub fn text_list_items(
    text: &[u16],
    paragraphs: &[TextParagraphStyle],
) -> Result<Vec<TextListItem>, String> {
    if paragraphs
        .iter()
        .all(|paragraph| paragraph.list_type == TextListType::None)
    {
        return Ok(Vec::new());
    }
    let mut items = Vec::new();
    let mut counts = Counts::default();
    let mut group_start = -1.0;
    for (paragraph, range) in text_paragraph_ranges(text).into_iter().enumerate() {
        let (list_type, indentation) = paragraphs
            .get(paragraph)
            .map_or((TextListType::None, 0.0), |style| {
                (style.list_type, style.indentation)
            });
        if list_type == TextListType::None {
            counts.set_length(0.0)?;
            group_start = -1.0;
            continue;
        }
        let level = js_max(1.0, indentation);
        counts.set_length(js_min(counts.length as f64, level))?;
        let key = level - 1.0;
        let current = counts.get(key);
        let continues = current.is_some_and(|count| count.list_type == list_type);
        let count = match current {
            Some(count) if continues => count.count + 1.0,
            _ => 1.0,
        };
        counts.set(key, LevelCount { list_type, count });
        let shallower = counts.any_before(key);
        if group_start == -1.0 || (!continues && !shallower) {
            group_start = paragraph as f64;
        }
        let marker = if list_type == TextListType::Unordered {
            LIST_BULLET.to_string()
        } else {
            format_list_number(count, list_number_format(level)) + "."
        };
        items.push(TextListItem {
            start: range.start,
            end: range.end,
            paragraph,
            list_type,
            level,
            ordinal: count,
            marker,
            starts_list: !continues,
            group_start,
        });
    }
    Ok(items)
}

/// `topLevelNumberDigits(items)`: digits in the largest number of a top-level ordered item.
pub fn top_level_number_digits(items: &[TextListItem]) -> usize {
    let largest = items
        .iter()
        .filter(|item| item.list_type == TextListType::Ordered && item.level == 1.0)
        .fold(0.0_f64, |largest, item| largest.max(item.ordinal));
    if largest == 0.0 {
        0
    } else {
        // `String(largest).length`: the number in its shortest form.
        format!("{largest}").len()
    }
}

/// The list's first character's style, which its markers take (`ListStyle`).
struct ListStyle {
    em: f64,
    family: String,
    style: String,
    /// The name of the first character's face, which its markers are drawn in.
    face_name: Field<Option<JsString>>,
    /// The list's first character's style, which its markers take.
    override_style: Option<CharacterStyleOverride>,
}

fn style_at(runs: &[StyleRun], index: usize) -> Option<&CharacterStyleOverride> {
    runs.iter()
        .find(|run| index as f64 >= run.start && (index as f64) < run.start + run.length)
        .map(|run| &run.style)
}

fn list_style(node: &SceneNode, first_character: usize, runs: &[StyleRun]) -> ListStyle {
    let override_style = style_at(runs, first_character).cloned();
    let style = override_style.as_ref();
    ListStyle {
        em: style
            .and_then(|style| style.font_size.value().copied())
            .unwrap_or_else(|| {
                let size = node.font_size.value().copied().unwrap_or(0.0);
                if size == 0.0 { DEFAULT_FONT_SIZE } else { size }
            }),
        family: style
            .and_then(|style| style.font_family.value())
            .map(|family| String::from_utf16_lossy(&family.0))
            .unwrap_or_else(|| base_family(node)),
        style: text_font_face(node, style).1,
        face_name: range_font_style(node, style.unwrap_or(&CharacterStyleOverride::default())),
        override_style,
    }
}

/// The features a marker is set with: the list's own, and figures of one width when ordered.
fn marker_features(
    override_style: Option<&CharacterStyleOverride>,
    node: &SceneNode,
    ordered: bool,
) -> Vec<FontFeature> {
    let features = override_style
        .and_then(|style| style.font_features.value())
        .or_else(|| node.font_features.value())
        .cloned()
        .unwrap_or_default();
    if !ordered {
        return features;
    }
    let mut features = features;
    features.push(FontFeature {
        enabled: true,
        tag: JsString("TNUM".encode_utf16().collect()),
        key_order: scene_graph::types::KeyOrder(vec!["tag", "enabled"]),
    });
    features
}

/// A marker in its list's style, without the text's decoration and with figures of one width.
fn marker_node(node: &SceneNode, item: &TextListItem, list: &ListStyle) -> SceneNode {
    let style = list.override_style.as_ref();
    let mut marker = node.clone();
    marker.text = Field::Value(JsString(item.marker.encode_utf16().collect()));
    marker.font_size = Field::Value(list.em);
    marker.font_family = Field::Value(JsString(list.family.encode_utf16().collect()));
    if let Some(weight) = style.and_then(|style| style.font_weight.value().copied()) {
        marker.font_weight = Field::Value(weight);
    }
    if let Some(italic) = style.and_then(|style| style.italic.value().copied()) {
        marker.italic = Field::Value(italic);
    }
    marker.font_style = list.face_name.clone();
    if let Some(spacing) = style.and_then(|style| style.letter_spacing.value().cloned()) {
        marker.letter_spacing = Field::Value(spacing);
    }
    if let Some(style_node) = style
        && !matches!(style_node.line_height, Field::Absent | Field::Undefined)
    {
        marker.line_height = style_node.line_height.clone();
    }
    if let Some(variations) = style.and_then(|style| style.font_variations.value().cloned()) {
        marker.font_variations = Field::Value(variations);
    }
    if let Some(optical) =
        style.and_then(|style| style.optical_size_from_font_size.value().copied())
    {
        marker.optical_size_from_font_size = Field::Value(optical);
    }
    marker.font_features = Field::Value(marker_features(
        style,
        node,
        item.list_type == TextListType::Ordered,
    ));
    if let Some(style_node) = style
        && !matches!(style_node.text_language, Field::Absent | Field::Undefined)
    {
        marker.text_language = style_node.text_language.clone();
    }
    marker.style_runs = Field::Value(match style.and_then(|style| style.fills.value()) {
        Some(fills) => vec![StyleRun {
            start: 0.0,
            length: item.marker.encode_utf16().count() as f64,
            style: CharacterStyleOverride {
                fills: Field::Value(fills.clone()),
                ..CharacterStyleOverride::default()
            },
        }],
        None => Vec::new(),
    });
    marker.text_case = Field::Value(TextCase::Original);
    marker.text_decoration = Field::Value(TextDecoration::None);
    marker.text_direction = Field::Value(TextDirection::Ltr);
    marker.text_align_horizontal = Field::Value(SceneNodeTextAlignHorizontal::Left);
    marker.text_auto_resize = Field::Value(TextAutoResize::WidthAndHeight);
    marker.text_truncation = Field::Value(SceneNodeTextTruncation::Disabled);
    marker.max_lines = Field::Value(None);
    marker
}

/// `buildMarker`: the item's marker laid out on its own, at no width.
fn build_marker(
    faces: &Faces,
    node: &SceneNode,
    item: &TextListItem,
    list: &ListStyle,
    options: &ParagraphOptions,
) -> Result<TextLayoutMarker, String> {
    let mut paragraph = build(faces, &marker_node(node, item, list), options)?;
    paragraph.layout(1e6);
    Ok(TextLayoutMarker {
        paragraph,
        number: item.list_type == TextListType::Ordered,
        em: list.em,
        face_family: list.family.clone(),
        face_style: list.style.clone(),
        x: 0.0,
        y: 0.0,
        line_number: 0,
    })
}

/// `listInset`: how far a list item's text stands from the start edge: its level's indent,
/// widened for ordered items by the digits past the first of the largest top-level number. A
/// hanging list moves the items back by one level, so markers stand outside the text box.
fn list_inset(
    faces: &Faces,
    node: &SceneNode,
    item: &TextListItem,
    list: &ListStyle,
    digits: usize,
) -> f64 {
    let unit = list.em * LIST_INDENT_EMS;
    let mut inset = item.level * unit;
    if item.list_type == TextListType::Ordered && digits > 1 {
        let digit = glyph_advance(
            faces,
            &list.family,
            &list.style,
            LIST_DIGIT_GLYPH_ID,
            list.em,
        );
        inset += (digits - 1) as f64 * digit.unwrap_or(list.em * FALLBACK_DIGIT_EMS);
    }
    if node.hanging_list.value().copied().unwrap_or(false) {
        inset - unit
    } else {
        inset
    }
}

/// `utf8Length(text)`: the bytes a string takes in UTF-8.
fn utf8_length(units: &[u16]) -> usize {
    String::from_utf16_lossy(units).len()
}

/// `buildBlocks`: text with lists, paragraph spacing, or a first-line indent, laid out one
/// paragraph per native paragraph.
pub fn build_blocks(
    faces: &Faces,
    node: &SceneNode,
    options: &ParagraphOptions,
) -> Result<TextLayout, String> {
    let units = text_units(node);
    let shown: Vec<u16> = shown_text(node).encode_utf16().collect();
    let sources = text_paragraph_ranges(units);
    let shown_ranges = text_paragraph_ranges(&shown);
    let paragraphs = node
        .text_paragraphs
        .value()
        .map_or(&[][..], |paragraphs| paragraphs.as_slice());
    let items = text_list_items(units, paragraphs)?;
    let digits = top_level_number_digits(&items);
    let rtl = resolve_node_text_direction(node) == "RTL";
    let truncation = truncate_opts(node);
    let max_lines = truncation.max_lines;
    let runs = node
        .style_runs
        .value()
        .map_or(&[][..], |runs| runs.as_slice());
    // Each paragraph starts one byte, its newline, after the one before it ends.
    let mut utf8_starts: Vec<usize> = Vec::with_capacity(shown_ranges.len());
    let mut utf8_offset = 0usize;
    for range in &shown_ranges {
        utf8_starts.push(utf8_offset);
        let slice = shown.get(range.start..range.end).unwrap_or(&[]);
        utf8_offset += utf8_length(slice) + 1;
    }

    // Each block is the node with its own part of the text; the whole text, its runs and its saved
    // glyphs, which a layout never reads, are not copied for every one of them.
    let bare_node = SceneNode {
        text: Field::Absent,
        style_runs: Field::Absent,
        derived_text_glyphs: Field::Absent,
        ..node.clone()
    };
    let mut blocks: Vec<TextLayoutBlock> = Vec::with_capacity(sources.len());
    for (index, range) in sources.iter().enumerate() {
        let shown_range = shown_ranges.get(index).copied().ok_or_else(|| {
            "The shown text has fewer paragraphs than the text it shows".to_owned()
        })?;
        let item = items.iter().find(|item| item.paragraph == index);
        let paragraph_style = paragraph_style_at(paragraphs, index);
        let empty = range.end == range.start;
        let mut block_node = bare_node.clone();
        block_node.text = Field::Value(JsString(if empty {
            vec![u16::from(b' ')]
        } else {
            units.get(range.start..range.end).unwrap_or(&[]).to_vec()
        }));
        block_node.style_runs = Field::Value(if empty {
            slice_style_runs(runs, range.start, range.start + 1)
        } else {
            slice_style_runs(runs, range.start, range.end)
        });
        let paragraph_indent = paragraph_spacing_at(node, index as f64, "paragraphIndent");
        let first_line_indent =
            if paragraph_style.list_type == TextListType::None && paragraph_indent > 0.0 {
                paragraph_indent
            } else {
                0.0
            };
        let edges = ParagraphEdges {
            first: index == 0,
            last: index + 1 == sources.len(),
        };
        let block_options = |lines: Option<usize>| ParagraphOptions {
            first_line_indent: (first_line_indent > 0.0).then_some(first_line_indent),
            truncation: Some(match lines {
                Some(lines) => Truncation {
                    max_lines: Some(lines),
                    ellipsis: truncation.ellipsis,
                },
                None => Truncation::default(),
            }),
            edges: Some(edges),
            ..options.clone()
        };
        let between_items = index > 0
            && paragraph_style_at(paragraphs, index - 1).list_type != TextListType::None
            && paragraph_style.list_type != TextListType::None;
        let list = item.and_then(|item| {
            sources
                .get(item.group_start.max(0.0) as usize)
                .map(|range| list_style(node, range.start, runs))
        });
        let marker = match (item, list.as_ref()) {
            (Some(item), Some(list)) => Some(build_marker(faces, node, item, list, options)?),
            _ => None,
        };
        let paragraph = build(faces, &block_node, &block_options(max_lines))?;
        let rebuild = max_lines.map(|_| BlockRebuild {
            node: block_node.clone(),
            options: options.clone(),
            first_line_indent,
            ellipsis: truncation.ellipsis,
            edges,
        });
        blocks.push(TextLayoutBlock {
            paragraph,
            start: shown_range.start,
            utf8_start: utf8_starts.get(index).copied().unwrap_or(0),
            length: shown_range.end.saturating_sub(shown_range.start),
            lead: usize::from(first_line_indent > 0.0),
            utf8_lead: if first_line_indent > 0.0 {
                PLACEHOLDER_UTF8_LENGTH
            } else {
                0
            },
            lead_width: first_line_indent,
            empty,
            inset: match (item, list.as_ref()) {
                (Some(item), Some(list)) => list_inset(faces, node, item, list, digits),
                _ => 0.0,
            },
            rtl,
            space_before: if index == 0 {
                0.0
            } else {
                paragraph_spacing_at(
                    node,
                    (index - 1) as f64,
                    if between_items {
                        "listSpacing"
                    } else {
                        "paragraphSpacing"
                    },
                )
            },
            lines: paragraph_lines(&block_node, options, first_line_indent),
            rebuild,
            marker,
            x: 0.0,
            y: 0.0,
            visible: true,
        });
    }
    Ok(TextLayout::new(blocks, max_lines))
}
