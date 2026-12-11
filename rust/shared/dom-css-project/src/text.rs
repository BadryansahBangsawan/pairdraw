//! `styleFromTextNode` and the plain form of `textElementContent`
//! (`packages/dom-css/src/export/text.ts`).

use indexmap::IndexMap;
use scene_graph::types::{
    Effect, SceneNode, SceneNodeTextAlignHorizontal, TextCase, TextDecoration, TextDecorationStyle,
    TextDirection, TextLength, TextLengthUnit,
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

fn set(style: &mut Style, key: &str, value: impl Into<String>) {
    style.insert(key.to_owned(), value.into());
}

fn length_value(length: &TextLength) -> f64 {
    length.value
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
            let text = node
                .text
                .value()
                .map(|text| String::from_utf16_lossy(&text.0))
                .unwrap_or_default();
            for c in text.chars() {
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
        unit: TextLengthUnit::Pixels,
        value: 0.0,
    });
    let spacing_css = letter_spacing_to_css(&spacing);
    if length_value(&spacing) != 0.0 {
        set(
            &mut style,
            "letter-spacing",
            css("letterSpacing", spacing_css.clone()),
        );
        let text = node
            .text
            .value()
            .map(|text| text.0.is_empty())
            .unwrap_or(true);
        if !text {
            letter_spacing_room_css(&mut style, &spacing, &spacing_css);
        }
    }
    if node.text_align_horizontal.value() != Some(&SceneNodeTextAlignHorizontal::Left) {
        let align = match node.text_align_horizontal.value() {
            Some(SceneNodeTextAlignHorizontal::Center) => "center",
            Some(SceneNodeTextAlignHorizontal::Right) => "right",
            Some(SceneNodeTextAlignHorizontal::Justified) => "justify",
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

/// `decorationCSS` of the layer's own style.
fn decoration_css(node: &SceneNode) -> Result<Vec<(String, String)>, String> {
    let Some(decoration) = node.text_decoration.value() else {
        return Ok(Vec::new());
    };
    if decoration == &TextDecoration::None {
        return Ok(Vec::new());
    }
    let underline = decoration == &TextDecoration::Underline;
    let mut style = vec![(
        "text-decoration-line".to_owned(),
        if underline {
            "underline"
        } else {
            "line-through"
        }
        .to_owned(),
    )];
    if node.text_decoration_style.value() != Some(&TextDecorationStyle::Solid) {
        let name = match node.text_decoration_style.value() {
            Some(TextDecorationStyle::Dotted) => "dotted",
            Some(TextDecorationStyle::Wavy) => "wavy",
            _ => "",
        };
        if !name.is_empty() {
            style.push(("text-decoration-style".to_owned(), name.to_owned()));
        }
    }
    let fills = node
        .text_decoration_fills
        .value()
        .map(Vec::as_slice)
        .unwrap_or_default();
    if let Some(color) = fill_to_css(fills.iter().find(|fill| fill.visible))? {
        style.push(("text-decoration-color".to_owned(), color));
    }
    if let Some(thickness) = node.text_decoration_thickness.value().copied().flatten() {
        style.push(("text-decoration-thickness".to_owned(), px(thickness)));
    }
    if underline && let Some(offset) = node.text_underline_offset.value().copied().flatten() {
        style.push(("text-underline-offset".to_owned(), px(offset)));
    }
    if underline && node.text_decoration_skip_ink.value() != Some(&true) {
        style.push(("text-decoration-skip-ink".to_owned(), "none".to_owned()));
    }
    Ok(style)
}

pub struct TextContent {
    pub tag_name: String,
    pub style: Style,
    pub children: Vec<DesignNode>,
}

/// Whether the text holds a list or paragraph spacing, which CSS lays out as blocks.
fn needs_blocks(node: &SceneNode) -> bool {
    let paragraphs = node
        .text_paragraphs
        .value()
        .map(Vec::as_slice)
        .unwrap_or_default();
    paragraphs.iter().enumerate().any(|(index, paragraph)| {
        paragraph.list_type != scene_graph::types::TextListType::None
            || paragraph
                .paragraph_indent
                .value()
                .is_some_and(|indent| *indent > 0.0)
            || (index + 1 < paragraphs.len()
                && paragraph
                    .paragraph_spacing
                    .value()
                    .is_some_and(|spacing| *spacing > 0.0))
    })
}

/// `textElementContent` for text without styled runs, lists or paragraph spacing.
pub fn text_element_content(node: &SceneNode, layer_style: Style) -> Result<TextContent, String> {
    if node.style_runs.value().is_some_and(|runs| !runs.is_empty()) {
        return Err("Unported: text style runs and links".to_owned());
    }
    if needs_blocks(node) {
        return Err("Unported: text lists and paragraph spacing".to_owned());
    }
    let mut style: Style = layer_style
        .into_iter()
        .filter(|(property, _)| !DECORATION_PROPERTIES.contains(&property.as_str()))
        .collect();
    for (property, value) in decoration_css(node)? {
        style.insert(property, value);
    }
    let text = node
        .text
        .value()
        .map(|text| String::from_utf16_lossy(&text.0))
        .unwrap_or_default();
    let children = if text.is_empty() {
        Vec::new()
    } else {
        vec![DesignNode::Text(text)]
    };
    Ok(TextContent {
        tag_name: "span".to_owned(),
        style,
        children,
    })
}

/// Effects the text layer draws, for the CSS the caller writes from a plain map.
pub fn effects_map(effects: &[Effect]) -> IndexMap<String, String> {
    effects
        .iter()
        .filter_map(|effect| match effect {
            Effect::ShadowEffect(shadow) if shadow.visible => {
                Some(("box-shadow".to_owned(), String::new()))
            }
            _ => None,
        })
        .collect()
}

/// `TextLengthUnit` conversion kept for callers that read a unit.
pub fn unit_name(unit: &TextLengthUnit) -> &'static str {
    match unit {
        TextLengthUnit::Pixels => "px",
        TextLengthUnit::Percent => "%",
    }
}
