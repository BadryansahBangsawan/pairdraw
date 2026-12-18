//! `import/text.ts`: character styles, rich text with its runs, and the paragraphs of a text layer.

use dom_css_import::{DesignElement, DesignNode, StyleMap};
use js_value::ops::is_js_space;
use scene_graph::types::{
    CharacterStyleOverride, Field, Fill, HyperlinkTarget, HyperlinkTargetType, JsString, KeyOrder,
    NodeField, OrderedLength, SceneNode, Slot, StyleRun, TextCase, TextDecoration,
    TextDecorationStyle, TextLength, TextListType, TextParagraphStyle,
};

use crate::style::{color_to_fill, merged, parse_color, pick, text_length};

/// The character styles a text layer and its runs take from CSS (`CSSCharacterStyle`).
#[derive(Clone, Debug, PartialEq)]
pub struct CharacterStyle {
    pub font_family: JsString,
    pub font_size: f64,
    pub font_weight: f64,
    pub italic: bool,
    pub letter_spacing: TextLength,
    pub line_height: Option<TextLength>,
    pub fills: Vec<Fill>,
    pub text_decoration: TextDecoration,
    pub text_decoration_style: TextDecorationStyle,
    pub text_decoration_thickness: Option<f64>,
    pub text_decoration_fills: Vec<Fill>,
    pub text_decoration_skip_ink: bool,
    pub text_underline_offset: Option<f64>,
    pub text_case: TextCase,
}

impl CharacterStyle {
    /// `pick(node, CHARACTER_FIELDS)`.
    pub fn of(node: &SceneNode) -> Self {
        let text_length_of = |field: &Field<TextLength>| {
            field.value().cloned().unwrap_or(TextLength {
                unit: scene_graph::types::TextLengthUnit::Pixels,
                value: 0.0,
            })
        };
        CharacterStyle {
            font_family: node
                .font_family
                .value()
                .cloned()
                .unwrap_or_else(|| "Inter".into()),
            font_size: node.font_size.value().copied().unwrap_or(14.0),
            font_weight: node.font_weight.value().copied().unwrap_or(400.0),
            italic: node.italic.value().copied().unwrap_or(false),
            letter_spacing: text_length_of(&node.letter_spacing),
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
            text_decoration_thickness: node.text_decoration_thickness.value().cloned().flatten(),
            text_decoration_fills: node
                .text_decoration_fills
                .value()
                .cloned()
                .unwrap_or_default(),
            text_decoration_skip_ink: node
                .text_decoration_skip_ink
                .value()
                .copied()
                .unwrap_or(true),
            text_underline_offset: node.text_underline_offset.value().cloned().flatten(),
            text_case: node
                .text_case
                .value()
                .copied()
                .unwrap_or(TextCase::Original),
        }
    }

    /// `Object.assign(node, style)` as the node fields the fourteen `CHARACTER_FIELDS` name.
    pub fn fields(&self) -> Vec<NodeField> {
        vec![
            NodeField::Fontfamily(Slot::Value(self.font_family.clone())),
            NodeField::Fontsize(Slot::Value(self.font_size)),
            NodeField::Fontweight(Slot::Value(self.font_weight)),
            NodeField::Italic(Slot::Value(self.italic)),
            NodeField::Letterspacing(Slot::Value(OrderedLength {
                length: self.letter_spacing.clone(),
                key_order: KeyOrder(vec!["value", "unit"]),
            })),
            NodeField::Lineheight(Slot::Value(self.line_height.clone().map(|length| {
                OrderedLength {
                    length,
                    key_order: KeyOrder(vec!["value", "unit"]),
                }
            }))),
            NodeField::Fills(Slot::Value(self.fills.clone())),
            NodeField::Textdecoration(Slot::Value(self.text_decoration)),
            NodeField::Textdecorationstyle(Slot::Value(self.text_decoration_style)),
            NodeField::Textdecorationthickness(Slot::Value(self.text_decoration_thickness)),
            NodeField::Textdecorationfills(Slot::Value(self.text_decoration_fills.clone())),
            NodeField::Textdecorationskipink(Slot::Value(self.text_decoration_skip_ink)),
            NodeField::Textunderlineoffset(Slot::Value(self.text_underline_offset)),
            NodeField::Textcase(Slot::Value(self.text_case)),
        ]
    }
}

/// A character's style and the link it is part of (`CharacterOfText`).
#[derive(Clone, Debug, PartialEq)]
pub struct CharacterOfText {
    pub style: CharacterStyle,
    pub hyperlink: Option<HyperlinkTarget>,
}

/// What characters take from the elements around them, in CSS order.
const CHARACTER_PROPERTIES: [&str; 15] = [
    "color",
    "font-family",
    "font-size",
    "font-style",
    "font-weight",
    "letter-spacing",
    "line-height",
    "white-space",
    "text-transform",
    "text-decoration-line",
    "text-decoration-style",
    "text-decoration-color",
    "text-decoration-thickness",
    "text-underline-offset",
    "text-decoration-skip-ink",
];

const TEXT_BLOCK_TAGS: [&str; 6] = ["p", "h1", "h2", "h3", "h4", "h5"];
const LIST_TAGS: [&str; 2] = ["ul", "ol"];

fn is_list_tag(tag: &str) -> bool {
    LIST_TAGS.contains(&tag)
}

/// Browsers' default stylesheet for inline formatting elements.
fn formatting_defaults(tag: &str) -> &'static [(&'static str, &'static str)] {
    match tag {
        "b" | "strong" => &[("font-weight", "700")],
        "i" | "em" => &[("font-style", "italic")],
        "u" | "ins" => &[("text-decoration-line", "underline")],
        "s" | "del" => &[("text-decoration-line", "line-through")],
        _ => &[],
    }
}

/// `/^-?[\d.]+(px)?$/`, then `parseCSSNumber`.
fn pixels(value: Option<String>) -> Option<f64> {
    let trimmed = js_trim(&value?).to_owned();
    if trimmed.is_empty() {
        return None;
    }
    let digits = trimmed.strip_prefix('-').unwrap_or(&trimmed);
    let digits = digits.strip_suffix("px").unwrap_or(digits);
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit() || b == b'.') {
        return None;
    }
    sg_css::parse_css_number(Some(trimmed)).ok().flatten()
}

fn decoration_line(value: Option<&str>) -> TextDecoration {
    match value {
        Some(line) if line.contains("underline") => TextDecoration::Underline,
        Some(line) if line.contains("line-through") => TextDecoration::Strikethrough,
        _ => TextDecoration::None,
    }
}

fn decoration_style(value: Option<String>) -> TextDecorationStyle {
    match value
        .as_deref()
        .map(|v| js_trim(v).to_lowercase())
        .as_deref()
    {
        Some("dotted") => TextDecorationStyle::Dotted,
        Some("wavy") => TextDecorationStyle::Wavy,
        _ => TextDecorationStyle::Solid,
    }
}

fn text_case_from_css(value: Option<&str>) -> TextCase {
    match value {
        Some("uppercase") => TextCase::Upper,
        Some("lowercase") => TextCase::Lower,
        Some("capitalize") => TextCase::Title,
        _ => TextCase::Original,
    }
}

/// `characterStyleFromCSS(style, base)`.
pub fn character_style_from_css(
    style: &StyleMap,
    base: &CharacterStyle,
) -> Result<CharacterStyle, String> {
    let fills = color_to_fill(pick(style, "color"))?;
    let family = sg_css::parse_css_font_family(pick(style, "font-family"))?;
    let decoration_color = pick(style, "text-decoration-color");
    let decorated = parse_color(decoration_color.clone())?.is_some();
    let decoration_fills = if decorated {
        color_to_fill(decoration_color.clone())?
    } else {
        Vec::new()
    };
    let line = pick(style, "text-decoration-line");
    let font_style = pick(style, "font-style");
    let parsed_line_height = sg_css::parse_css_line_height(pick(style, "line-height"))?;
    let text_transform = pick(style, "text-transform");
    Ok(CharacterStyle {
        font_family: family.map_or_else(
            || base.font_family.clone(),
            |family| JsString::from(family.as_str()),
        ),
        font_size: sg_css::parse_css_number(pick(style, "font-size"))?.unwrap_or(base.font_size),
        font_weight: sg_css::parse_css_number(pick(style, "font-weight"))?
            .unwrap_or(base.font_weight),
        italic: match font_style {
            None => base.italic,
            Some(value) => value == "italic",
        },
        letter_spacing: sg_css::parse_css_letter_spacing(pick(style, "letter-spacing"))?
            .as_ref()
            .and_then(text_length)
            .unwrap_or_else(|| base.letter_spacing.clone()),
        line_height: match parsed_line_height {
            None => base.line_height.clone(),
            Some(serde_json::Value::Null) => None,
            Some(value) => text_length(&value),
        },
        fills: if fills.is_empty() {
            base.fills.clone()
        } else {
            fills
        },
        text_decoration: match line {
            None => base.text_decoration,
            Some(line) => decoration_line(Some(&line)),
        },
        text_decoration_style: match pick(style, "text-decoration-style") {
            None => base.text_decoration_style,
            Some(style) => decoration_style(Some(style)),
        },
        text_decoration_fills: if decoration_color.is_none() {
            base.text_decoration_fills.clone()
        } else {
            decoration_fills
        },
        text_decoration_thickness: match pick(style, "text-decoration-thickness") {
            None => base.text_decoration_thickness,
            Some(value) => pixels(Some(value)),
        },
        text_underline_offset: match pick(style, "text-underline-offset") {
            None => base.text_underline_offset,
            Some(value) => pixels(Some(value)),
        },
        text_decoration_skip_ink: match pick(style, "text-decoration-skip-ink") {
            None => base.text_decoration_skip_ink,
            Some(value) => value != "none",
        },
        text_case: match text_transform {
            None => base.text_case,
            Some(value) => text_case_from_css(Some(&value)),
        },
    })
}

/// `characterDeclarations(element, around)`.
fn character_declarations(element: &DesignElement, around: &StyleMap) -> StyleMap {
    let mut own = StyleMap::new();
    for (key, value) in formatting_defaults(&element.tag_name) {
        own.insert((*key).to_owned(), (*value).to_owned());
    }
    for (key, value) in merged(element) {
        own.insert(key, value);
    }
    let mut inherited = StyleMap::new();
    for property in CHARACTER_PROPERTIES {
        let value = pick(&own, property).or_else(|| pick(around, property));
        if let Some(value) = value {
            inherited.insert(property.to_owned(), value);
        }
    }
    inherited
}

fn is_whitespace(node: &DesignNode) -> bool {
    matches!(node, DesignNode::Text(text) if js_trim(text).is_empty())
}

fn is_element(node: &DesignNode) -> Option<&DesignElement> {
    match node {
        DesignNode::Element(element) => Some(element),
        DesignNode::Text(_) => None,
    }
}

fn is_break(node: &DesignNode) -> bool {
    is_element(node).is_some_and(|element| element.tag_name == "br")
}

/// Whether the element holds only characters: text, inline elements, and line breaks.
pub fn is_inline_content(
    element: &DesignElement,
    is_inline_element: &dyn Fn(&DesignElement) -> bool,
) -> bool {
    element.children.iter().all(|child| match child {
        DesignNode::Text(_) => true,
        DesignNode::Element(inner) => {
            inner.tag_name == "br"
                || (is_inline_element(inner) && is_inline_content(inner, is_inline_element))
        }
    })
}

fn is_list(
    element: &DesignElement,
    is_list_plain: &dyn Fn(&DesignElement) -> bool,
    is_plain: &dyn Fn(&DesignElement) -> bool,
) -> bool {
    if !is_list_tag(&element.tag_name) || !is_list_plain(element) {
        return false;
    }
    element.children.iter().all(|child| {
        if is_whitespace(child) {
            return true;
        }
        let Some(item) = is_element(child) else {
            return false;
        };
        if item.tag_name != "li" {
            return false;
        }
        item.children.iter().all(|inner| {
            if matches!(inner, DesignNode::Text(_)) || is_break(inner) {
                return true;
            }
            let Some(inner) = is_element(inner) else {
                return false;
            };
            if is_list_tag(&inner.tag_name) {
                is_list(inner, is_plain, is_plain)
            } else {
                is_plain(inner)
            }
        })
    })
}

/// `holdsTextBlocks(element, isPlain, isInlineElement)`.
pub fn holds_text_blocks(
    element: &DesignElement,
    is_plain: &dyn Fn(&DesignElement) -> bool,
    is_inline_element: &dyn Fn(&DesignElement) -> bool,
) -> bool {
    if is_list_tag(&element.tag_name) {
        return is_list(element, &|_| true, is_plain);
    }
    let blocks: Vec<&DesignNode> = element
        .children
        .iter()
        .filter(|child| !is_whitespace(child))
        .collect();
    blocks.iter().all(|child| {
        let Some(block) = is_element(child) else {
            return false;
        };
        is_list(block, is_plain, is_plain)
            || (TEXT_BLOCK_TAGS.contains(&block.tag_name.as_str())
                && is_plain(block)
                && is_inline_content(block, is_inline_element))
    }) && !blocks.is_empty()
}

/// Text with its runs and paragraphs, as one text layer holds it (`RichText`).
pub struct RichText {
    pub text: String,
    pub style_runs: Vec<StyleRun>,
    pub text_paragraphs: Vec<TextParagraphStyle>,
    pub space_after: Vec<f64>,
    pub indents: Vec<f64>,
    pub hanging_list: bool,
}

struct Collector {
    base: CharacterStyle,
    text: String,
    styles: Vec<CharacterOfText>,
    link: Option<HyperlinkTarget>,
    paragraphs: Vec<TextParagraphStyle>,
    space_after: Vec<f64>,
    indents: Vec<f64>,
    pending: f64,
    hanging_list: Option<bool>,
}

fn preserves_whitespace(style: &StyleMap) -> bool {
    matches!(
        pick(style, "white-space").as_deref(),
        Some("pre" | "pre-wrap" | "pre-line")
    )
}

fn append_characters(collector: &mut Collector, text: &str, style: &CharacterStyle) {
    let styled = CharacterOfText {
        style: style.clone(),
        hyperlink: collector.link.clone(),
    };
    collector.text.push_str(text);
    for _ in 0..text.encode_utf16().count() {
        collector.styles.push(styled.clone());
    }
}

/// `text.replaceAll(/\s+/g, ' ')` for JS `\s`.
fn collapse_spaces(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut in_space = false;
    for character in text.chars() {
        if is_js_space(character) {
            if !in_space {
                out.push(' ');
            }
            in_space = true;
        } else {
            out.push(character);
            in_space = false;
        }
    }
    out
}

/// Where a link element goes, for an `<a>` with an `href`.
pub fn element_link(element: &DesignElement) -> Option<HyperlinkTarget> {
    if element.tag_name != "a" || !element.attrs.contains_key("href") {
        return None;
    }
    let href = js_trim(element.attrs.get("href")?).to_owned();
    if href.is_empty() {
        return None;
    }
    Some(HyperlinkTarget {
        type_: HyperlinkTargetType::from_units(&"URL".encode_utf16().collect::<Vec<_>>())?,
        value: JsString::from(href.as_str()),
    })
}

fn add_characters(
    collector: &mut Collector,
    text: &str,
    style: &StyleMap,
    around: &CharacterStyle,
) -> Result<(), String> {
    let value = if preserves_whitespace(style) {
        text.to_owned()
    } else {
        collapse_spaces(text)
    };
    let character_style = character_style_from_css(style, around)?;
    for (index, line) in value.split('\n').enumerate() {
        if index > 0 {
            if let Some(paragraph) = collector.paragraphs.last().cloned() {
                collector.space_after.push(0.0);
                collector.paragraphs.push(paragraph);
                collector.indents.push(0.0);
            }
            append_characters(collector, "\n", &character_style);
        }
        append_characters(collector, line, &character_style);
    }
    Ok(())
}

fn add_inline(
    collector: &mut Collector,
    nodes: &[DesignNode],
    style: &StyleMap,
) -> Result<(), String> {
    let base = collector.base.clone();
    for node in nodes {
        match node {
            DesignNode::Text(text) => add_characters(collector, text, style, &base)?,
            DesignNode::Element(element) => {
                if is_break(node) {
                    let mut pre = style.clone();
                    pre.insert("white-space".to_owned(), "pre".to_owned());
                    add_characters(collector, "\n", &pre, &base)?;
                } else if !is_list_tag(&element.tag_name) {
                    let around = collector.link.clone();
                    collector.link = element_link(element).or(around.clone());
                    let declarations = character_declarations(element, style);
                    add_inline(collector, &element.children, &declarations)?;
                    collector.link = around;
                }
            }
        }
    }
    Ok(())
}

fn margin(element: &DesignElement, side: &str) -> f64 {
    pixels(pick(&merged(element), &format!("margin-{side}")))
        .unwrap_or(0.0)
        .max(0.0)
}

fn start_paragraph(collector: &mut Collector, style: TextParagraphStyle, indent: f64) {
    if !collector.paragraphs.is_empty() {
        collector.space_after.push(collector.pending);
        let style = collector
            .styles
            .last()
            .map_or_else(|| collector.base.clone(), |last| last.style.clone());
        append_characters(collector, "\n", &style);
    }
    collector.pending = 0.0;
    collector.paragraphs.push(style);
    collector.indents.push(indent);
}

fn add_paragraph(
    collector: &mut Collector,
    nodes: &[DesignNode],
    style: &StyleMap,
    paragraph: TextParagraphStyle,
    indent: f64,
) -> Result<(), String> {
    start_paragraph(collector, paragraph, indent);
    // A line break that ends a block adds no line: it gives an empty block its height.
    let content = if nodes.last().is_some_and(is_break) {
        &nodes[..nodes.len() - 1]
    } else {
        nodes
    };
    add_trimmed(collector, content, style)
}

/// `added.trimStart()`/`trim()` with JS whitespace.
fn js_trim(text: &str) -> &str {
    text.trim_matches(is_js_space)
}

fn add_trimmed(
    collector: &mut Collector,
    nodes: &[DesignNode],
    style: &StyleMap,
) -> Result<(), String> {
    let text_start = collector.text.len();
    let style_start = collector.styles.len();
    add_inline(collector, nodes, style)?;
    if preserves_whitespace(style) {
        return Ok(());
    }
    let added = collector.text[text_start..].to_owned();
    let leading = added.len() - added.trim_start_matches(is_js_space).len();
    let leading_units = added[..leading].encode_utf16().count();
    let trimmed = js_trim(&added);
    let kept_units = trimmed.encode_utf16().count();
    collector.text.truncate(text_start);
    collector.text.push_str(trimmed);
    collector
        .styles
        .drain(style_start..style_start + leading_units);
    collector.styles.truncate(style_start + kept_units);
    Ok(())
}

fn add_list(
    collector: &mut Collector,
    list: &DesignElement,
    around: &StyleMap,
    level: f64,
) -> Result<(), String> {
    let list_style = character_declarations(list, around);
    collector.pending = collector.pending.max(margin(list, "top"));
    if level == 1.0 && collector.hanging_list.is_none() {
        collector.hanging_list =
            Some(pixels(pick(&merged(list), "padding-inline-start")) == Some(0.0));
    }
    let list_type = if list.tag_name == "ol" {
        TextListType::Ordered
    } else {
        TextListType::Unordered
    };
    for item in list.children.iter().filter_map(is_element) {
        let item_style = character_declarations(item, &list_style);
        let inline: Vec<&DesignNode> = item
            .children
            .iter()
            .filter(|child| match child {
                DesignNode::Text(_) => true,
                DesignNode::Element(element) => !is_list_tag(&element.tag_name),
            })
            .collect();
        collector.pending = collector.pending.max(margin(item, "top"));
        // An item holding only a nested list, as a skipped level is written, is no paragraph.
        let inline_owned: Vec<DesignNode> = inline.iter().map(|node| (*node).clone()).collect();
        if inline.iter().any(|child| !is_whitespace(child)) {
            add_paragraph(
                collector,
                &inline_owned,
                &item_style,
                TextParagraphStyle {
                    indentation: level,
                    list_spacing: Field::Absent,
                    list_type,
                    paragraph_indent: Field::Absent,
                    paragraph_spacing: Field::Absent,
                },
                0.0,
            )?;
        }
        for child in item.children.iter().filter_map(is_element) {
            if is_list_tag(&child.tag_name) {
                add_list(collector, child, &item_style, level + 1.0)?;
            }
        }
        collector.pending = collector.pending.max(margin(item, "bottom"));
    }
    collector.pending = collector.pending.max(margin(list, "bottom"));
    Ok(())
}

fn override_of(style: &CharacterStyle, base: &CharacterStyle) -> CharacterStyleOverride {
    let mut diff = CharacterStyleOverride::default();
    if style.font_family != base.font_family {
        diff.font_family = Field::Value(style.font_family.clone());
    }
    if style.font_size != base.font_size {
        diff.font_size = Field::Value(style.font_size);
    }
    if style.font_weight != base.font_weight {
        diff.font_weight = Field::Value(style.font_weight);
    }
    if style.italic != base.italic {
        diff.italic = Field::Value(style.italic);
    }
    if style.letter_spacing != base.letter_spacing {
        diff.letter_spacing = Field::Value(style.letter_spacing.clone());
    }
    if style.line_height != base.line_height {
        diff.line_height = Field::Value(style.line_height.clone());
    }
    if style.fills != base.fills {
        diff.fills = Field::Value(style.fills.clone());
    }
    if style.text_decoration != base.text_decoration {
        diff.text_decoration = Field::Value(style.text_decoration);
    }
    if style.text_decoration_style != base.text_decoration_style {
        diff.text_decoration_style = Field::Value(style.text_decoration_style);
    }
    if style.text_decoration_thickness != base.text_decoration_thickness {
        diff.text_decoration_thickness = Field::Value(style.text_decoration_thickness);
    }
    if style.text_decoration_fills != base.text_decoration_fills {
        diff.text_decoration_fills = Field::Value(style.text_decoration_fills.clone());
    }
    if style.text_decoration_skip_ink != base.text_decoration_skip_ink {
        diff.text_decoration_skip_ink = Field::Value(style.text_decoration_skip_ink);
    }
    if style.text_underline_offset != base.text_underline_offset {
        diff.text_underline_offset = Field::Value(style.text_underline_offset);
    }
    if style.text_case != base.text_case {
        diff.text_case = Field::Value(style.text_case);
    }
    diff
}

fn is_empty_override(style: &CharacterStyleOverride) -> bool {
    macro_rules! absent {
        ($($field:ident),* $(,)?) => {
            $(matches!(style.$field, Field::Absent)) &&*
        };
    }
    absent!(
        font_family,
        font_size,
        font_weight,
        italic,
        letter_spacing,
        line_height,
        fills,
        text_decoration,
        text_decoration_style,
        text_decoration_thickness,
        text_decoration_fills,
        text_decoration_skip_ink,
        text_underline_offset,
        text_case,
        hyperlink
    )
}

/// `styleRunsFrom(styles, base)`.
fn style_runs_from(styles: &[CharacterOfText], base: &CharacterStyle) -> Vec<StyleRun> {
    let mut runs: Vec<StyleRun> = Vec::new();
    for (index, character) in styles.iter().enumerate() {
        let mut diff = override_of(&character.style, base);
        if let Some(link) = &character.hyperlink {
            diff.hyperlink = Field::Value(Some(link.clone()));
        }
        let index = index as f64;
        if let Some(previous) = runs.last_mut()
            && previous.start + previous.length == index
            && previous.style == diff
        {
            previous.length += 1.0;
        } else if !is_empty_override(&diff) {
            runs.push(StyleRun {
                start: index,
                length: 1.0,
                style: diff,
            });
        }
    }
    runs
}

fn rich_text_from(collector: Collector) -> RichText {
    RichText {
        text: collector.text.clone(),
        style_runs: style_runs_from(&collector.styles, &collector.base),
        text_paragraphs: collector.paragraphs,
        space_after: collector.space_after,
        indents: collector.indents,
        hanging_list: collector.hanging_list.unwrap_or(false),
    }
}

fn collector(base: CharacterStyle, link: Option<HyperlinkTarget>) -> Collector {
    Collector {
        base,
        text: String::new(),
        styles: Vec::new(),
        link,
        paragraphs: Vec::new(),
        space_after: Vec::new(),
        indents: Vec::new(),
        pending: 0.0,
        hanging_list: None,
    }
}

/// `inlineRichText(element, style, base)`.
pub fn inline_rich_text(
    element: &DesignElement,
    style: &StyleMap,
    base: CharacterStyle,
) -> Result<RichText, String> {
    let declarations = character_declarations(element, style);
    let mut text = collector(base, element_link(element));
    let nodes = element.children.clone();
    add_trimmed(&mut text, &nodes, &declarations)?;
    Ok(rich_text_from(text))
}

/// `blockRichText(element, style, base)`.
pub fn block_rich_text(
    element: &DesignElement,
    style: &StyleMap,
    base: CharacterStyle,
) -> Result<RichText, String> {
    let mut text = collector(base, element_link(element));
    let around = character_declarations(element, style);
    if is_list_tag(&element.tag_name) {
        add_list(&mut text, element, &around, 1.0)?;
        return Ok(rich_text_from(text));
    }
    for block in &element.children {
        let Some(block) = is_element(block) else {
            continue;
        };
        if is_list_tag(&block.tag_name) {
            let block_owned = block.clone();
            let around_owned = around.clone();
            add_list(&mut text, &block_owned, &around_owned, 1.0)?;
            continue;
        }
        text.pending = text.pending.max(margin(block, "top"));
        let block_style = character_declarations(block, &around);
        let indent = pixels(pick(&merged(block), "text-indent"))
            .unwrap_or(0.0)
            .max(0.0);
        add_paragraph(
            &mut text,
            &block.children,
            &block_style,
            TextParagraphStyle {
                indentation: 0.0,
                list_spacing: Field::Absent,
                list_type: TextListType::None,
                paragraph_indent: Field::Absent,
                paragraph_spacing: Field::Absent,
            },
            indent,
        )?;
        text.pending = text.pending.max(margin(block, "bottom"));
    }
    Ok(rich_text_from(text))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn element(tag: &str, children: Vec<DesignNode>) -> DesignElement {
        DesignElement {
            tag_name: tag.to_owned(),
            attrs: StyleMap::new(),
            children,
            inline_style: None,
            computed_style: None,
        }
    }

    fn base() -> CharacterStyle {
        CharacterStyle {
            font_family: "Inter".into(),
            font_size: 14.0,
            font_weight: 400.0,
            italic: false,
            letter_spacing: TextLength {
                unit: scene_graph::types::TextLengthUnit::Percent,
                value: 0.0,
            },
            line_height: None,
            fills: Vec::new(),
            text_decoration: TextDecoration::None,
            text_decoration_style: TextDecorationStyle::Solid,
            text_decoration_thickness: None,
            text_decoration_fills: Vec::new(),
            text_decoration_skip_ink: true,
            text_underline_offset: None,
            text_case: TextCase::Original,
        }
    }

    #[test]
    fn inline_text_collapses_spaces_and_trims_edges() {
        let node = element(
            "span",
            vec![
                DesignNode::Text("  Hello  ".into()),
                DesignNode::Text("  world \n".into()),
            ],
        );
        let rich = inline_rich_text(&node, &StyleMap::new(), base()).expect("rich");
        assert_eq!(rich.text, "Hello  world");
        assert!(rich.style_runs.is_empty());
    }

    #[test]
    fn formatting_elements_become_runs() {
        let node = element(
            "p",
            vec![
                DesignNode::Text("a ".into()),
                DesignNode::Element(Box::new(element(
                    "strong",
                    vec![DesignNode::Text("b".into())],
                ))),
            ],
        );
        let rich = inline_rich_text(&node, &StyleMap::new(), base()).expect("rich");
        assert_eq!(rich.text, "a b");
        assert_eq!(rich.style_runs.len(), 1);
        assert_eq!(rich.style_runs[0].start, 2.0);
    }
}
