//! `styleFromTextNode` and `textElementContent` (`packages/dom-css/src/export/text.ts`):
//! styled runs as spans and links, lists and paragraph spacing as blocks, decoration, and the
//! letter-spacing room a line's last letter needs.

use std::cmp::Ordering;

use core_text::lists::{ListNumberFormat, list_number_format};
use indexmap::IndexMap;
use scene_graph::types::{
    CharacterStyleOverride, Fill, HyperlinkTarget, HyperlinkTargetType, JsString, SceneNode,
    SceneNodeTextAlignHorizontal, StyleRun, TextCase, TextDecoration, TextDecorationStyle,
    TextDirection, TextLength, TextLengthUnit, TextListType, TextParagraphStyle,
};

use crate::DesignNode;
use crate::css::{
    css_color, fill_to_css, letter_spacing_to_css, line_height_to_css, plain_px as px,
    text_effects_to_css,
};
use crate::layout::{self, Style};

const DECORATION_PROPERTIES: [&str; 6] = [
    "text-decoration-line",
    "text-decoration-style",
    "text-decoration-color",
    "text-decoration-thickness",
    "text-underline-offset",
    "text-decoration-skip-ink",
];

/// A list's indent per level, in ems of its first character, as the canvas lays lists out.
const LIST_INDENT_EMS: f64 = 1.5;

fn set(style: &mut Style, key: &str, value: impl Into<String>) {
    style.insert(key.to_owned(), value.into());
}

fn units(value: Option<&JsString>) -> Vec<u16> {
    value.map(|value| value.0.clone()).unwrap_or_default()
}

fn text_units(node: &SceneNode) -> Vec<u16> {
    units(node.text.value())
}

pub fn text_case_to_css(value: Option<&TextCase>) -> Option<&'static str> {
    Some(match value? {
        TextCase::Upper => "uppercase",
        TextCase::Lower => "lowercase",
        TextCase::Title => "capitalize",
        _ => return None,
    })
}

/// `resolveTextDirection`'s Unicode scripts, by the blocks JavaScript's `\p{Script=…}` uses.
fn is_rtl_char(c: char) -> bool {
    matches!(c as u32, 0x0590..=0x05ff | 0x0600..=0x06ff | 0x0700..=0x074f | 0x0750..=0x077f
        | 0x0780..=0x07bf | 0x07c0..=0x07ff | 0x08a0..=0x08ff | 0x1e900..=0x1e95f)
}

fn is_ltr_char(c: char) -> bool {
    matches!(c as u32, 0x0041..=0x005a | 0x0061..=0x007a | 0x00c0..=0x024f | 0x0370..=0x03ff
        | 0x0400..=0x04ff | 0x1e00..=0x1eff)
}

/// `resolveNodeTextDirection`: `AUTO` reads the first RTL or LTR script character.
fn is_rtl(node: &SceneNode) -> bool {
    match node.text_direction.value() {
        Some(TextDirection::Rtl) => true,
        Some(TextDirection::Ltr) => false,
        _ => {
            for c in String::from_utf16_lossy(&text_units(node)).chars() {
                if is_rtl_char(c) {
                    return true;
                }
                if is_ltr_char(c) {
                    return false;
                }
            }
            false
        }
    }
}

/// `letterSpacingRoomCSS`: room for the spacing after a line's last letter.
fn letter_spacing_room_css(style: &mut Style, length: &TextLength, spacing: &str) {
    let width = style.get("width").cloned();
    let literal = spacing == letter_spacing_to_css(length);
    if let Some(width) = width {
        set(style, "width", format!("calc({width} + {spacing})"));
    }
    let margin = if literal {
        letter_spacing_to_css(&TextLength {
            unit: length.unit,
            value: -length.value,
        })
    } else {
        format!("calc(-1 * {spacing})")
    };
    set(style, "margin-right", margin);
}

/// The text at `[start, end)` in UTF-16 code units.
fn slice_text(units: &[u16], start: usize, end: usize) -> String {
    let from = start.min(units.len());
    let to = end.min(units.len()).max(from);
    String::from_utf16_lossy(&units[from..to])
}

/// `styleFromTextNode`.
pub fn style_from_text_node(
    node: &SceneNode,
    parent: Option<&SceneNode>,
    css: &dyn Fn(&str, String) -> String,
) -> Result<Style, String> {
    let mut style = Style::new();
    layout::style_from_text_node(&mut style, node, parent, css)?;
    if is_rtl(node) {
        set(&mut style, "direction", "rtl");
    }
    let fills = node.fills.value().map(Vec::as_slice).unwrap_or_default();
    let color = fill_to_css(fills.first())?;
    let black = scene_graph::types::Color {
        r: 0.0,
        g: 0.0,
        b: 0.0,
        a: 1.0,
    };
    let color = match color {
        Some(color) => css("fills/0/color", color),
        None => css_color(&black)?,
    };
    set(&mut style, "color", color);
    set(
        &mut style,
        "font-family",
        sg_css::format_css_font_family(
            node.font_family
                .value()
                .map(|family| String::from_utf16_lossy(&family.0))
                .unwrap_or_default(),
        )?,
    );
    set(
        &mut style,
        "font-size",
        css(
            "fontSize",
            px(node.font_size.value().copied().unwrap_or(0.0)),
        ),
    );
    set(
        &mut style,
        "font-weight",
        js_json::number_to_string(node.font_weight.value().copied().unwrap_or(0.0)),
    );
    if node.italic.value() == Some(&true) {
        set(&mut style, "font-style", "italic");
    }
    if let Some(line_height) = node.line_height.value().and_then(Option::as_ref) {
        set(
            &mut style,
            "line-height",
            css("lineHeight", line_height_to_css(line_height)),
        );
    }
    let spacing = node.letter_spacing.value().cloned().unwrap_or(TextLength {
        unit: TextLengthUnit::Percent,
        value: 0.0,
    });
    let spacing_css = letter_spacing_to_css(&spacing);
    if spacing.value != 0.0 {
        set(
            &mut style,
            "letter-spacing",
            css("letterSpacing", spacing_css.clone()),
        );
    }
    // The spacing after a line's last letter needs room only when one spacing ends every line.
    if let Some(ending) = uniform_letter_spacing(node)
        && ending.value != 0.0
    {
        let written = if ending == spacing {
            spacing_css.clone()
        } else {
            letter_spacing_to_css(&ending)
        };
        letter_spacing_room_css(&mut style, &ending, &written);
    }
    if node.text_align_horizontal.value() != Some(&SceneNodeTextAlignHorizontal::Left) {
        let align = match node.text_align_horizontal.value() {
            Some(SceneNodeTextAlignHorizontal::Center) => "center",
            Some(SceneNodeTextAlignHorizontal::Right) => "right",
            Some(SceneNodeTextAlignHorizontal::Justified) => "justified",
            _ => "",
        };
        if !align.is_empty() {
            set(&mut style, "text-align", align);
        }
    }
    let opacity = node.opacity.value().copied().unwrap_or(1.0);
    if opacity < 1.0 {
        set(
            &mut style,
            "opacity",
            css("opacity", js_json::number_to_string(opacity)),
        );
    }
    for (property, value) in
        text_effects_to_css(node.effects.value().map(Vec::as_slice).unwrap_or_default())?
    {
        set(&mut style, &property, value);
    }
    if node.text_decoration.value() != Some(&TextDecoration::None) {
        set(
            &mut style,
            "text-decoration-line",
            if node.text_decoration.value() == Some(&TextDecoration::Underline) {
                "underline"
            } else {
                "line-through"
            },
        );
    }
    if let Some(transform) = text_case_to_css(node.text_case.value()) {
        set(&mut style, "text-transform", transform);
    }
    set(
        &mut style,
        "white-space",
        if node.max_lines.value() == Some(&Some(1.0)) {
            "nowrap"
        } else {
            "pre-wrap"
        },
    );
    Ok(style)
}

// ---------------------------------------------------------------------------------------------
// Character styles

/// The character styles CSS writes, as a text layer and its runs hold them.
#[derive(Clone, Debug)]
struct CharacterStyle {
    font_family: String,
    font_size: f64,
    font_weight: f64,
    italic: bool,
    letter_spacing: TextLength,
    line_height: Option<TextLength>,
    fills: Vec<Fill>,
    text_decoration: TextDecoration,
    text_decoration_style: TextDecorationStyle,
    text_decoration_thickness: Option<f64>,
    text_decoration_fills: Vec<Fill>,
    text_decoration_skip_ink: bool,
    text_underline_offset: Option<f64>,
    text_case: TextCase,
}

fn character_style(node: &SceneNode) -> CharacterStyle {
    let letter_spacing = node.letter_spacing.value().cloned().unwrap_or(TextLength {
        unit: TextLengthUnit::Percent,
        value: 0.0,
    });
    CharacterStyle {
        font_family: String::from_utf16_lossy(&units(node.font_family.value())),
        font_size: node.font_size.value().copied().unwrap_or(0.0),
        font_weight: node.font_weight.value().copied().unwrap_or(0.0),
        italic: node.italic.value().copied().unwrap_or(false),
        letter_spacing,
        line_height: node.line_height.value().cloned().flatten(),
        fills: node.fills.value().cloned().unwrap_or_default(),
        text_decoration: node
            .text_decoration
            .value()
            .copied()
            .unwrap_or(TextDecoration::None),
        text_decoration_style: node
            .text_decoration_style
            .value()
            .copied()
            .unwrap_or(TextDecorationStyle::Solid),
        text_decoration_thickness: node.text_decoration_thickness.value().copied().flatten(),
        text_decoration_fills: node
            .text_decoration_fills
            .value()
            .cloned()
            .unwrap_or_default(),
        text_decoration_skip_ink: node
            .text_decoration_skip_ink
            .value()
            .copied()
            .unwrap_or(false),
        text_underline_offset: node.text_underline_offset.value().copied().flatten(),
        text_case: node
            .text_case
            .value()
            .copied()
            .unwrap_or(TextCase::Original),
    }
}

/// `characterStyle(node, override)`: the layer's style with every key the run sets.
fn character_style_with(node: &SceneNode, style: &CharacterStyleOverride) -> CharacterStyle {
    let mut own = character_style(node);
    if let Some(value) = style.font_family.value() {
        own.font_family = String::from_utf16_lossy(&value.0);
    }
    if let Some(value) = style.font_size.value() {
        own.font_size = *value;
    }
    if let Some(value) = style.font_weight.value() {
        own.font_weight = *value;
    }
    if let Some(value) = style.italic.value() {
        own.italic = *value;
    }
    if let Some(value) = style.letter_spacing.value() {
        own.letter_spacing = value.clone();
    }
    if let Some(value) = style.line_height.value() {
        own.line_height = value.clone();
    }
    if let Some(value) = style.fills.value() {
        own.fills = value.clone();
    }
    if let Some(value) = style.text_decoration.value() {
        own.text_decoration = *value;
    }
    if let Some(value) = style.text_decoration_style.value() {
        own.text_decoration_style = *value;
    }
    if let Some(value) = style.text_decoration_thickness.value() {
        own.text_decoration_thickness = *value;
    }
    if let Some(value) = style.text_decoration_fills.value() {
        own.text_decoration_fills = value.clone();
    }
    if let Some(value) = style.text_decoration_skip_ink.value() {
        own.text_decoration_skip_ink = *value;
    }
    if let Some(value) = style.text_underline_offset.value() {
        own.text_underline_offset = *value;
    }
    if let Some(value) = style.text_case.value() {
        own.text_case = *value;
    }
    own
}

/// A link as an `href`, for a link to a URL a page can follow.
fn link_href(link: Option<&HyperlinkTarget>) -> Option<String> {
    let link = link?;
    if link.type_ != HyperlinkTargetType::Url {
        return None;
    }
    let value = String::from_utf16_lossy(&link.value.0);
    let parsed = url::Url::parse(&value).ok()?;
    matches!(parsed.scheme(), "http" | "https" | "mailto" | "tel").then_some(value)
}

/// Characters `[start, end)`, the run style over them, and where they link to.
#[derive(Clone)]
struct StyledRange {
    start: usize,
    end: usize,
    style: CharacterStyle,
    href: Option<String>,
}

fn js_index(value: f64) -> usize {
    if value.is_nan() || value <= 0.0 {
        0
    } else {
        value.trunc() as usize
    }
}

/// The text in ranges of one style each: the runs, and the layer's own style between them.
fn styled_ranges(node: &SceneNode) -> Vec<StyledRange> {
    let text = text_units(node);
    let length = text.len() as f64;
    let base = character_style(node);
    let mut ranges: Vec<StyledRange> = Vec::new();
    let mut at: f64 = 0.0;
    let mut runs: Vec<&StyleRun> = node
        .style_runs
        .value()
        .map(Vec::as_slice)
        .unwrap_or_default()
        .iter()
        .collect();
    runs.sort_by(|a, b| a.start.partial_cmp(&b.start).unwrap_or(Ordering::Equal));
    for run in runs {
        let start = js_index(at.max(run.start));
        let end = js_index(length.min(run.start + run.length));
        if start > js_index(at) {
            ranges.push(StyledRange {
                start: js_index(at),
                end: start,
                style: base.clone(),
                href: None,
            });
        }
        if end > start {
            let href = link_href(run.style.hyperlink.value().and_then(Option::as_ref));
            ranges.push(StyledRange {
                start,
                end,
                style: character_style_with(node, &run.style),
                href,
            });
        }
        at = at.max(end as f64);
    }
    if js_index(at) < text.len() {
        ranges.push(StyledRange {
            start: js_index(at),
            end: text.len(),
            style: base,
            href: None,
        });
    }
    ranges
}

/// `textLengthPixels`: a length at `fontSize`.
fn text_length_pixels(length: &TextLength, font_size: f64) -> f64 {
    match length.unit {
        TextLengthUnit::Pixels => length.value,
        TextLengthUnit::Percent => (length.value / 100.0) * font_size,
    }
}

fn pixel_length(value: f64) -> TextLength {
    TextLength {
        unit: TextLengthUnit::Pixels,
        value,
    }
}

/// `uniformLetterSpacing`: one spacing over every character, or none when they differ.
pub fn uniform_letter_spacing(node: &SceneNode) -> Option<TextLength> {
    let ranges = styled_ranges(node);
    if ranges.is_empty() {
        return None;
    }
    let layer_spacing = node.letter_spacing.value().cloned().unwrap_or(TextLength {
        unit: TextLengthUnit::Percent,
        value: 0.0,
    });
    let layer_size = node.font_size.value().copied().unwrap_or(0.0);
    let as_layer = ranges.iter().all(|range| {
        range.style.letter_spacing == layer_spacing
            && (range.style.letter_spacing.unit == TextLengthUnit::Pixels
                || range.style.font_size == layer_size)
    });
    if as_layer {
        return Some(layer_spacing);
    }
    let mut pixels: Vec<f64> = Vec::new();
    for range in &ranges {
        let at = text_length_pixels(&range.style.letter_spacing, range.style.font_size);
        if !pixels.contains(&at) {
            pixels.push(at);
        }
    }
    (pixels.len() == 1).then(|| pixel_length(pixels[0]))
}

// ---------------------------------------------------------------------------------------------
// Decoration and character CSS

/// `decorationCSS`: underline or strikethrough as CSS writes it.
fn decoration_css(style: &CharacterStyle) -> Result<Vec<(String, String)>, String> {
    if style.text_decoration == TextDecoration::None {
        return Ok(Vec::new());
    }
    let underline = style.text_decoration == TextDecoration::Underline;
    let mut css = vec![(
        "text-decoration-line".to_owned(),
        if underline {
            "underline"
        } else {
            "line-through"
        }
        .to_owned(),
    )];
    if style.text_decoration_style != TextDecorationStyle::Solid {
        let name = match style.text_decoration_style {
            TextDecorationStyle::Dotted => "dotted",
            TextDecorationStyle::Wavy => "wavy",
            TextDecorationStyle::Solid => "solid",
        };
        css.push(("text-decoration-style".to_owned(), name.to_owned()));
    }
    if let Some(color) = fill_to_css(style.text_decoration_fills.iter().find(|fill| fill.visible))?
    {
        css.push(("text-decoration-color".to_owned(), color));
    }
    if let Some(thickness) = style.text_decoration_thickness {
        css.push(("text-decoration-thickness".to_owned(), px(thickness)));
    }
    if underline && let Some(offset) = style.text_underline_offset {
        css.push(("text-underline-offset".to_owned(), px(offset)));
    }
    if underline && !style.text_decoration_skip_ink {
        css.push(("text-decoration-skip-ink".to_owned(), "none".to_owned()));
    }
    Ok(css)
}

fn character_css(style: &CharacterStyle, decorated: bool) -> Result<Vec<(String, String)>, String> {
    let mut css = vec![
        (
            "color".to_owned(),
            fill_to_css(style.fills.first())?.unwrap_or_default(),
        ),
        (
            "font-family".to_owned(),
            sg_css::format_css_font_family(style.font_family.clone())?,
        ),
        ("font-size".to_owned(), px(style.font_size)),
        (
            "font-weight".to_owned(),
            js_json::number_to_string(style.font_weight),
        ),
        (
            "font-style".to_owned(),
            if style.italic { "italic" } else { "normal" }.to_owned(),
        ),
        (
            "letter-spacing".to_owned(),
            letter_spacing_to_css(&style.letter_spacing),
        ),
        (
            "line-height".to_owned(),
            match &style.line_height {
                Some(length) => line_height_to_css(length),
                None => "normal".to_owned(),
            },
        ),
        (
            "text-transform".to_owned(),
            text_case_to_css(Some(&style.text_case))
                .unwrap_or("none")
                .to_owned(),
        ),
    ];
    if decorated {
        css.extend(decoration_css(style)?);
    }
    Ok(css)
}

/// What `css` sets differently from `base`, as `differing` keeps it.
fn differing(css: &[(String, String)], base: &[(String, String)]) -> Vec<(String, String)> {
    css.iter()
        .filter(|(property, value)| {
            !value.is_empty()
                && !base
                    .iter()
                    .any(|(key, other)| key == property && other == value)
        })
        .cloned()
        .collect()
}

/// `spanCSS`: what a run's span sets beyond the text's own style.
fn span_css(
    style: &CharacterStyle,
    decorated: bool,
    base: &[(String, String)],
) -> Result<Vec<(String, String)>, String> {
    let own = character_css(style, decorated)?;
    let mut css = differing(&own, base);
    let spacing = &style.letter_spacing;
    if spacing.unit == TextLengthUnit::Percent
        && spacing.value != 0.0
        && css.iter().any(|(property, _)| property == "font-size")
        && let Some((_, value)) = own
            .iter()
            .find(|(property, _)| property == "letter-spacing")
    {
        if let Some((_, target)) = css
            .iter_mut()
            .find(|(property, _)| property == "letter-spacing")
        {
            *target = value.clone();
        } else {
            css.push(("letter-spacing".to_owned(), value.clone()));
        }
    }
    Ok(css)
}

/// Whether the text decorates every character alike.
fn uniform_decoration(node: &SceneNode, ranges: &[StyledRange]) -> Result<bool, String> {
    let units = text_units(node);
    let decorations: Vec<Vec<(String, String)>> = ranges
        .iter()
        .filter(|range| {
            !slice_text(&units, range.start, range.end)
                .replace('\n', "")
                .is_empty()
        })
        .map(|range| decoration_css(&range.style))
        .collect::<Result<_, _>>()?;
    match decorations.first() {
        None => Ok(true),
        Some(first) => Ok(decorations.iter().all(|decoration| decoration == first)),
    }
}

// ---------------------------------------------------------------------------------------------
// Content

fn text_node(text: String) -> DesignNode {
    DesignNode::Text(text)
}

fn empty_element(
    tag_name: &str,
    attrs: IndexMap<String, String>,
    inline_style: Option<Style>,
    children: Vec<DesignNode>,
) -> DesignNode {
    DesignNode::Element(Box::new(crate::Element {
        tag_name: tag_name.to_owned(),
        attrs,
        inline_style,
        children,
        source_id: String::new(),
        source_type: String::new(),
        source_name: None,
        source: None,
    }))
}

fn element(tag_name: &str, inline_style: Style, children: Vec<DesignNode>) -> DesignNode {
    empty_element(tag_name, IndexMap::new(), Some(inline_style), children)
}

/// A link styled as the text around it: a link draws in the text's colour and with only the
/// decoration its characters have, as in Figma, not in a browser's link style.
fn link_element(href: String, css: Vec<(String, String)>, text: String) -> DesignNode {
    let mut style: Style = Style::new();
    style.insert("color".to_owned(), "inherit".to_owned());
    style.insert("text-decoration-line".to_owned(), "none".to_owned());
    for (property, value) in css {
        style.insert(property, value);
    }
    let mut attrs = IndexMap::new();
    attrs.insert("href".to_owned(), href);
    empty_element("a", attrs, Some(style), vec![text_node(text)])
}

struct TextProjection<'a> {
    node: &'a SceneNode,
    ranges: Vec<StyledRange>,
    base: Vec<(String, String)>,
    decorated: bool,
}

/// `text[start, end)` as text and spans, each span setting only what differs from the layer;
/// linked characters are a link instead.
fn inline_content(
    projection: &TextProjection<'_>,
    start: usize,
    end: usize,
) -> Result<Vec<DesignNode>, String> {
    struct Piece {
        css: Vec<(String, String)>,
        text: String,
        href: Option<String>,
    }
    let units = text_units(projection.node);
    let mut pieces: Vec<Piece> = Vec::new();
    for range in &projection.ranges {
        let from = start.max(range.start);
        let to = end.min(range.end);
        if to <= from {
            continue;
        }
        let css = span_css(&range.style, !projection.decorated, &projection.base)?;
        let text = slice_text(&units, from, to);
        if let Some(previous) = pieces.last_mut()
            && previous.href == range.href
            && previous.css == css
        {
            previous.text.push_str(&text);
            continue;
        }
        pieces.push(Piece {
            css,
            text,
            href: range.href.clone(),
        });
    }
    Ok(pieces
        .into_iter()
        .map(|Piece { css, text, href }| {
            if let Some(href) = href {
                link_element(href, css, text)
            } else if css.is_empty() {
                text_node(text)
            } else {
                let mut style = Style::new();
                for (property, value) in css {
                    style.insert(property, value);
                }
                element("span", style, vec![text_node(text)])
            }
        })
        .collect())
}

/// A paragraph's content; an empty one holds a line break, which gives it a line's height.
fn paragraph_content(
    projection: &TextProjection<'_>,
    start: usize,
    end: usize,
) -> Result<Vec<DesignNode>, String> {
    if end == start {
        return Ok(vec![element("br", Style::new(), Vec::new())]);
    }
    inline_content(projection, start, end)
}

/// The paragraphs of `text`: one per line ending at a newline, and one after the last.
fn text_paragraph_ranges(text: &[u16]) -> Vec<(usize, usize)> {
    let newline = u16::from(b'\n');
    let mut ranges = Vec::new();
    let mut start = 0;
    while let Some(offset) = text[start..].iter().position(|unit| *unit == newline) {
        let end = start + offset;
        ranges.push((start, end));
        start = end + 1;
    }
    ranges.push((start, text.len()));
    ranges
}

fn plain_paragraph_style() -> TextParagraphStyle {
    TextParagraphStyle {
        indentation: 0.0,
        list_spacing: scene_graph::types::Field::Absent,
        list_type: TextListType::None,
        paragraph_indent: scene_graph::types::Field::Absent,
        paragraph_spacing: scene_graph::types::Field::Absent,
    }
}

fn paragraph_style_at(paragraphs: &[TextParagraphStyle], paragraph: usize) -> TextParagraphStyle {
    paragraphs
        .get(paragraph)
        .cloned()
        .unwrap_or_else(plain_paragraph_style)
}

/// A paragraph-spacing field, as `TextParagraphSpacingField` names it.
#[derive(Clone, Copy, PartialEq, Eq)]
enum SpacingField {
    ListSpacing,
    ParagraphSpacing,
    ParagraphIndent,
}

fn paragraph_styles(node: &SceneNode) -> Vec<TextParagraphStyle> {
    node.text_paragraphs.value().cloned().unwrap_or_default()
}

/// A paragraph's spacing: its own value, or the text's when it sets none.
fn paragraph_spacing_at(node: &SceneNode, paragraph: usize, field: SpacingField) -> f64 {
    let paragraphs = paragraph_styles(node);
    let style = paragraph_style_at(&paragraphs, paragraph);
    let own = match field {
        SpacingField::ListSpacing => style.list_spacing.value().copied(),
        SpacingField::ParagraphSpacing => style.paragraph_spacing.value().copied(),
        SpacingField::ParagraphIndent => style.paragraph_indent.value().copied(),
    };
    own.unwrap_or_else(|| {
        let text = match field {
            SpacingField::ListSpacing => node.list_spacing.value().copied(),
            SpacingField::ParagraphSpacing => node.paragraph_spacing.value().copied(),
            SpacingField::ParagraphIndent => node.paragraph_indent.value().copied(),
        };
        text.unwrap_or(0.0)
    })
}

/// Whether any paragraph of the text is a list item.
fn has_text_list(node: &SceneNode) -> bool {
    paragraph_styles(node)
        .iter()
        .any(|paragraph| paragraph.list_type != TextListType::None)
}

/// Whether the text holds a list, paragraph spacing or a first-line indent: CSS lays it as blocks.
fn needs_blocks(node: &SceneNode) -> bool {
    if has_text_list(node) {
        return true;
    }
    let count = text_paragraph_ranges(&text_units(node)).len();
    (0..count).any(|index| {
        paragraph_spacing_at(node, index, SpacingField::ParagraphIndent) > 0.0
            || (index + 1 < count
                && paragraph_spacing_at(node, index, SpacingField::ParagraphSpacing) > 0.0)
    })
}

fn js_max(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else {
        a.max(b)
    }
}

/// A list item paragraph and what marks it.
struct TextListItem {
    start: usize,
    end: usize,
    paragraph: usize,
    list_type: TextListType,
    level: usize,
    starts_list: bool,
    group_start: usize,
}

#[derive(Clone)]
struct LevelCount {
    list_type: TextListType,
    count: f64,
}

/// The list items of a text, numbered as Figma numbers them.
fn text_list_items(text: &[u16], paragraphs: &[TextParagraphStyle]) -> Vec<TextListItem> {
    if !paragraphs
        .iter()
        .any(|paragraph| paragraph.list_type != TextListType::None)
    {
        return Vec::new();
    }
    let mut items = Vec::new();
    let mut counts: Vec<Option<LevelCount>> = Vec::new();
    let mut group_start: Option<usize> = None;
    for (paragraph, (start, end)) in text_paragraph_ranges(text).into_iter().enumerate() {
        let style = paragraph_style_at(paragraphs, paragraph);
        if style.list_type == TextListType::None {
            counts.clear();
            group_start = None;
            continue;
        }
        let level = js_index(js_max(1.0, style.indentation)).max(1);
        counts.truncate(level.min(counts.len()));
        let continues = counts
            .get(level - 1)
            .and_then(|count| count.as_ref())
            .is_some_and(|count| count.list_type == style.list_type);
        let count = if continues {
            counts
                .get(level - 1)
                .and_then(|count| count.as_ref())
                .map(|count| count.count)
                .unwrap_or(0.0)
                + 1.0
        } else {
            1.0
        };
        if counts.len() < level {
            counts.resize(level, None);
        }
        counts[level - 1] = Some(LevelCount {
            list_type: style.list_type,
            count,
        });
        let shallower = counts[..level - 1].iter().any(Option::is_some);
        if group_start.is_none() || (!continues && !shallower) {
            group_start = Some(paragraph);
        }
        items.push(TextListItem {
            start,
            end,
            paragraph,
            list_type: style.list_type,
            level,
            starts_list: !continues,
            group_start: group_start.unwrap_or(paragraph),
        });
    }
    items
}

/// The space after paragraph `index`: list spacing between two items, paragraph spacing else.
fn space_after(node: &SceneNode, index: usize, count: usize) -> f64 {
    if index >= count - 1 {
        return 0.0;
    }
    let paragraphs = paragraph_styles(node);
    let between_items = paragraph_style_at(&paragraphs, index).list_type != TextListType::None
        && paragraph_style_at(&paragraphs, index + 1).list_type != TextListType::None;
    paragraph_spacing_at(
        node,
        index,
        if between_items {
            SpacingField::ListSpacing
        } else {
            SpacingField::ParagraphSpacing
        },
    )
}

fn list_style_type(item: &TextListItem) -> &'static str {
    if item.list_type == TextListType::Unordered {
        return "disc";
    }
    match list_number_format(item.level as f64) {
        ListNumberFormat::LowerAlpha => "lower-alpha",
        ListNumberFormat::LowerRoman => "lower-roman",
        ListNumberFormat::Decimal => "decimal",
    }
}

/// A block element under construction, addressed by index so open lists can keep a reference.
struct ArenaElement {
    tag_name: String,
    style: Vec<(String, String)>,
    children: Vec<BlockItem>,
}

enum BlockItem {
    Element(usize),
    Node(DesignNode),
}

/// A list in the text, open at one level, with the item that nested lists go into.
struct OpenList {
    level: usize,
    list_type: TextListType,
    element: usize,
    item: Option<usize>,
}

fn push_element(
    arena: &mut Vec<ArenaElement>,
    tag_name: &str,
    style: Vec<(String, String)>,
) -> usize {
    arena.push(ArenaElement {
        tag_name: tag_name.to_owned(),
        style,
        children: Vec::new(),
    });
    arena.len() - 1
}

fn append_child(arena: &mut [ArenaElement], parent: usize, child: usize) {
    if let Some(element) = arena.get_mut(parent) {
        element.children.push(BlockItem::Element(child));
    }
}

fn append_nodes(arena: &mut [ArenaElement], parent: usize, nodes: Vec<DesignNode>) {
    if let Some(element) = arena.get_mut(parent) {
        element
            .children
            .extend(nodes.into_iter().map(BlockItem::Node));
    }
}

/// Where the next list item goes: closes lists deeper than it, or of another kind at its level.
fn close_lists_for(open: &mut Vec<OpenList>, item: &TextListItem) {
    while open.last().is_some_and(|list| list.level > item.level) {
        open.pop();
    }
    if let Some(top) = open.last()
        && top.level == item.level
        && (top.list_type != item.list_type || item.starts_list)
    {
        open.pop();
    }
}

/// Opens a list one level below the innermost open one, inside its last item; a level an item
/// skips gets an item without a marker to hold it.
fn open_list(
    open: &mut Vec<OpenList>,
    roots: &mut Vec<BlockItem>,
    arena: &mut Vec<ArenaElement>,
    item: &TextListItem,
    indent: f64,
) {
    let level = open.last().map(|list| list.level + 1).unwrap_or(1);
    let tag_name = if item.list_type == TextListType::Ordered {
        "ol"
    } else {
        "ul"
    };
    let style = vec![
        ("margin-top".to_owned(), px(0.0)),
        ("margin-bottom".to_owned(), px(0.0)),
        ("padding-inline-start".to_owned(), px(indent)),
        (
            "list-style-type".to_owned(),
            if level == item.level {
                list_style_type(item).to_owned()
            } else {
                "none".to_owned()
            },
        ),
    ];
    let element = push_element(arena, tag_name, style);
    match open.len().checked_sub(1) {
        None => roots.push(BlockItem::Element(element)),
        Some(parent_index) => {
            let parent_element = open[parent_index].element;
            let parent_item = match open[parent_index].item {
                Some(item) => Some(item),
                None => {
                    let placeholder = push_element(
                        arena,
                        "li",
                        vec![("list-style-type".to_owned(), "none".to_owned())],
                    );
                    open[parent_index].item = Some(placeholder);
                    append_child(arena, parent_element, placeholder);
                    Some(placeholder)
                }
            };
            if let Some(parent_item) = parent_item {
                // The space after the item the list nests in stands above the list.
                let spacing = arena.get(parent_item).and_then(|element| {
                    element
                        .style
                        .iter()
                        .find(|(property, _)| property == "margin-bottom")
                        .map(|(_, value)| value.clone())
                });
                if let Some(spacing) = spacing {
                    if let Some(element) = arena.get_mut(parent_item) {
                        element
                            .style
                            .retain(|(property, _)| property != "margin-bottom");
                    }
                    if let Some(element) = arena.get_mut(element)
                        && let Some((_, value)) = element
                            .style
                            .iter_mut()
                            .find(|(property, _)| property == "margin-top")
                    {
                        *value = spacing;
                    }
                }
                append_child(arena, parent_item, element);
            }
        }
    }
    open.push(OpenList {
        level,
        list_type: item.list_type,
        element,
        item: None,
    });
}

/// The size of a list's first character, which its indents are measured in.
fn group_em(
    projection: &TextProjection<'_>,
    paragraphs: &[(usize, usize)],
    item: &TextListItem,
) -> f64 {
    let at = paragraphs
        .get(item.group_start)
        .map(|(start, _)| *start)
        .unwrap_or(item.start);
    projection
        .ranges
        .iter()
        .find(|range| at >= range.start && at < range.end)
        .map(|range| range.style.font_size)
        .unwrap_or_else(|| projection.node.font_size.value().copied().unwrap_or(0.0))
}

fn block_margins(top: f64, bottom: f64) -> Vec<(String, String)> {
    vec![
        ("margin-top".to_owned(), px(top)),
        ("margin-bottom".to_owned(), px(bottom)),
    ]
}

/// The text as blocks, as Figma lays it out: a paragraph per plain one, lists nested by level
/// with Figma's markers, and the space after each paragraph as a margin on what ends it.
fn block_content(projection: &TextProjection<'_>) -> Result<Vec<DesignNode>, String> {
    let node = projection.node;
    let units = text_units(node);
    let paragraphs = text_paragraph_ranges(&units);
    let styles = paragraph_styles(node);
    let items = text_list_items(&units, &styles);
    let mut by_paragraph: Vec<Option<usize>> = vec![None; paragraphs.len()];
    for (index, item) in items.iter().enumerate() {
        if item.paragraph < by_paragraph.len() {
            by_paragraph[item.paragraph] = Some(index);
        }
    }
    let mut roots: Vec<BlockItem> = Vec::new();
    let mut arena: Vec<ArenaElement> = Vec::new();
    let mut open: Vec<OpenList> = Vec::new();
    for (index, (start, end)) in paragraphs.iter().enumerate() {
        let after = space_after(node, index, paragraphs.len());
        let Some(item_index) = by_paragraph[index] else {
            open.clear();
            let mut style: Style = block_margins(0.0, after).into_iter().collect();
            let indent = paragraph_spacing_at(node, index, SpacingField::ParagraphIndent);
            if indent > 0.0 {
                style.insert("text-indent".to_owned(), px(indent));
            }
            let children = paragraph_content(projection, *start, *end)?;
            let element = push_element(&mut arena, "p", style.into_iter().collect());
            append_nodes(&mut arena, element, children);
            roots.push(BlockItem::Element(element));
            continue;
        };
        let item = &items[item_index];
        let unit = group_em(projection, &paragraphs, item) * LIST_INDENT_EMS;
        close_lists_for(&mut open, item);
        while open.last().map(|list| list.level).unwrap_or(0) < item.level {
            // A hanging list's markers stand outside the text, so its first level has no indent.
            let first = open.is_empty();
            let indent = if first && node.hanging_list.value() == Some(&true) {
                0.0
            } else {
                unit
            };
            open_list(&mut open, &mut roots, &mut arena, item, indent);
        }
        if let Some(list) = open.last_mut() {
            let style = if after > 0.0 {
                vec![("margin-bottom".to_owned(), px(after))]
            } else {
                Vec::new()
            };
            let children = paragraph_content(projection, item.start, item.end)?;
            let li = push_element(&mut arena, "li", style);
            append_nodes(&mut arena, li, children);
            list.item = Some(li);
            let list_element = list.element;
            append_child(&mut arena, list_element, li);
        }
    }
    Ok(convert_blocks(&arena, &roots))
}

fn convert_blocks(arena: &[ArenaElement], roots: &[BlockItem]) -> Vec<DesignNode> {
    roots
        .iter()
        .map(|item| convert_block(arena, item))
        .collect()
}

fn convert_block(arena: &[ArenaElement], item: &BlockItem) -> DesignNode {
    match item {
        BlockItem::Node(node) => node.clone(),
        BlockItem::Element(index) => match arena.get(*index) {
            Some(element) => {
                let mut style: Style = Style::new();
                for (property, value) in &element.style {
                    style.insert(property.clone(), value.clone());
                }
                let children = element
                    .children
                    .iter()
                    .map(|child| convert_block(arena, child))
                    .collect();
                empty_element(&element.tag_name, IndexMap::new(), Some(style), children)
            }
            None => text_node(String::new()),
        },
    }
}

// ---------------------------------------------------------------------------------------------
// The element

pub struct TextContent {
    pub tag_name: String,
    pub style: Style,
    pub children: Vec<DesignNode>,
}

/// `textElementContent`: a `<span>` of inline runs, or a `<div>` of blocks where the text has
/// lists, paragraph spacing or a first-line indent.
pub fn text_element_content(node: &SceneNode, layer_style: Style) -> Result<TextContent, String> {
    let ranges = styled_ranges(node);
    let decorated = uniform_decoration(node, &ranges)?;
    let mut style: Style = layer_style
        .into_iter()
        .filter(|(property, _)| !DECORATION_PROPERTIES.contains(&property.as_str()))
        .collect();
    if decorated {
        for (property, value) in decoration_css(&character_style(node))? {
            style.insert(property, value);
        }
    }
    let base = character_css(&character_style(node), decorated)?;
    let projection = TextProjection {
        node,
        ranges,
        base,
        decorated,
    };
    if !needs_blocks(node) {
        let children = inline_content(&projection, 0, text_units(node).len())?;
        return Ok(TextContent {
            tag_name: "span".to_owned(),
            style,
            children,
        });
    }
    Ok(TextContent {
        tag_name: "div".to_owned(),
        style,
        children: block_content(&projection)?,
    })
}
