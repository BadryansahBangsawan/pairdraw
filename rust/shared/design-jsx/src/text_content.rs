//! `packages/design-jsx/src/text-content.ts`: the text a `<Text>`'s children and text props give,
//! with `<Span>` style runs and `<Paragraph>` styles.
//!
//! Characters are counted in UTF-16 code units, as a JS string's `.length` counts them, so run
//! offsets match the editor's.

#![forbid(unsafe_code)]

use js_value::{JsObject, JsValue};
use scene_graph::scene::defaults::create_default_node;
use scene_graph::text_paragraphs::{
    MAX_LIST_INDENTATION, PLAIN_PARAGRAPH, paragraph_count, trim_paragraph_styles,
};
use scene_graph::types::{JsString, TextListType, TextParagraphStyle, decode_node_patch};

use crate::renderer::{TreeChild, TreeNode, js_trim};
use crate::schema::parse_script_input;
use valibot as vb;
use valibot::Schema;

/// The names `<Span>` and `<Paragraph>` are written under.
const SPAN: &str = "text-span";
const PARAGRAPH: &str = "text-paragraph";

/// The character styles a `<Span>` sets, as the fields `<Text>`'s props set on a text.
pub const SPAN_STYLE_FIELDS: [&str; 18] = [
    "fontFamily",
    "fontSize",
    "fontWeight",
    "italic",
    "fills",
    "letterSpacing",
    "lineHeight",
    "textDecoration",
    "textDecorationStyle",
    "textDecorationFills",
    "textDecorationThickness",
    "textUnderlineOffset",
    "textDecorationSkipInk",
    "fontFeatures",
    "fontVariations",
    "textLanguage",
    "textCase",
    "hyperlink",
];

/// A span's character styles and the URL it links to.
type SpanStyle = Vec<(String, JsValue)>;

/// Characters appended so far, each stretch with the style its spans give it.
struct Segment {
    length: usize,
    style: SpanStyle,
}

fn units(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

fn text_of(value: &str) -> JsValue {
    JsValue::String(units(value))
}

fn object_of(value: &JsValue) -> Option<&JsObject> {
    match value {
        JsValue::Object(object) => Some(object),
        _ => None,
    }
}

/// Whether a child is `<Span>` or `<Paragraph>`, which are part of their text, not layers.
#[must_use]
pub fn is_text_content(tree: &TreeNode) -> bool {
    tree.kind == SPAN || tree.kind == PARAGRAPH
}

/// `isEqual`: deep equality, with objects compared regardless of their key order.
fn value_equal(left: &JsValue, right: &JsValue) -> bool {
    match (left, right) {
        (JsValue::Undefined, JsValue::Undefined) | (JsValue::Null, JsValue::Null) => true,
        (JsValue::Bool(a), JsValue::Bool(b)) => a == b,
        (JsValue::Number(a), JsValue::Number(b)) => a == b || (a.is_nan() && b.is_nan()),
        (JsValue::String(a), JsValue::String(b)) => a == b,
        (JsValue::Array(a), JsValue::Array(b)) => {
            a.len() == b.len() && a.iter().zip(b).all(|(a, b)| value_equal(a, b))
        }
        (JsValue::Object(a), JsValue::Object(b)) => {
            a.iter().count() == b.iter().count()
                && a.iter()
                    .all(|(key, value)| b.get(key).is_some_and(|other| value_equal(value, other)))
        }
        _ => false,
    }
}

/// `{...inherited, ...style}`: keys the inherited style has keep their place, new ones follow.
fn merged_style(inherited: &SpanStyle, style: &SpanStyle) -> SpanStyle {
    let mut merged = inherited.clone();
    for (key, value) in style {
        match merged.iter_mut().find(|(known, _)| known == key) {
            Some((_, existing)) => *existing = value.clone(),
            None => merged.push((key.clone(), value.clone())),
        }
    }
    merged
}

/// `omitBy(style, (value, key) => isEqual(value, textStyle[key]))`.
fn diff_style(style: &SpanStyle, text_style: &SpanStyle) -> SpanStyle {
    style
        .iter()
        .filter(|(key, value)| {
            !text_style
                .iter()
                .find(|(known, _)| known == key)
                .is_some_and(|(_, other)| value_equal(value, other))
        })
        .cloned()
        .collect()
}

fn style_json(style: &SpanStyle) -> JsValue {
    let mut object = JsObject::new();
    for (key, value) in style {
        object.insert(key.as_str(), value.clone());
    }
    JsValue::Object(object)
}

fn span_link_schema() -> Schema {
    vb::object([(
        "href",
        vb::optional(vb::pipe(vb::string(), vec![vb::min_length(1.0).into()])),
    )])
}

fn span_style(
    props: &JsValue,
    span_overrides: &mut dyn FnMut(&JsValue) -> Result<JsObject, String>,
) -> Result<SpanStyle, String> {
    let overrides = span_overrides(props)?;
    let mut style = SpanStyle::new();
    for field in SPAN_STYLE_FIELDS {
        if field == "hyperlink" {
            continue;
        }
        if let Some(value) = overrides.get(field)
            && !matches!(value, JsValue::Undefined)
        {
            style.push((field.to_owned(), value.clone()));
        }
    }
    let parsed = parse_script_input("Invalid <Span> props", &span_link_schema(), props.clone())?;
    if let Some(JsValue::String(href)) = object_of(&parsed).and_then(|object| object.get("href")) {
        let href = js_trim(&String::from_utf16_lossy(href)).to_owned();
        if !href.is_empty() {
            let mut hyperlink = JsObject::new();
            hyperlink.insert("type", text_of("URL"));
            hyperlink.insert("value", text_of(&href));
            style.push(("hyperlink".to_owned(), JsValue::Object(hyperlink)));
        }
    }
    Ok(style)
}

fn append_content(
    segments: &mut Vec<Segment>,
    children: &[TreeChild],
    inherited: &SpanStyle,
    owner: &str,
    span_overrides: &mut dyn FnMut(&JsValue) -> Result<JsObject, String>,
) -> Result<(), String> {
    for child in children {
        match child {
            TreeChild::Text(text) => segments.push(Segment {
                length: text.encode_utf16().count(),
                style: inherited.clone(),
            }),
            TreeChild::Node(node) if node.kind == SPAN => {
                let style = merged_style(inherited, &span_style(&node.props, span_overrides)?);
                append_content(segments, &node.children, &style, "<Span>", span_overrides)?;
            }
            TreeChild::Node(node) if node.kind == PARAGRAPH => {
                return Err(format!(
                    "<Paragraph> must be a direct child of <Text>, not of {owner}"
                ));
            }
            TreeChild::Node(node) => {
                return Err(format!(
                    "{owner} can hold only text and <Span>, not <{}>",
                    node.kind
                ));
            }
        }
    }
    Ok(())
}

fn text_of_children(children: &[TreeChild]) -> String {
    let mut text = String::new();
    for child in children {
        match child {
            TreeChild::Text(part) => text.push_str(part),
            TreeChild::Node(node) => text.push_str(&text_of_children(&node.children)),
        }
    }
    text
}

fn finite_number() -> Schema {
    vb::pipe(vb::number(), [vb::finite().into()])
}

fn paragraph_schema() -> Schema {
    vb::pipe(
        vb::object([
            (
                "list",
                vb::optional(vb::picklist_str(["ordered", "unordered"])),
            ),
            (
                "level",
                vb::optional(vb::pipe(
                    vb::number(),
                    vec![
                        vb::integer().into(),
                        vb::min_value(1.0).into(),
                        vb::max_value(MAX_LIST_INDENTATION).into(),
                    ],
                )),
            ),
            ("spacing", vb::optional(finite_number())),
            ("listSpacing", vb::optional(finite_number())),
            ("indent", vb::optional(finite_number())),
        ]),
        [vb::check(|value| match object_of(value) {
            Some(object) => {
                object.get("level").is_none()
                    || object.get("level") == Some(&JsValue::Undefined)
                    || object
                        .get("list")
                        .is_some_and(|list| !matches!(list, JsValue::Undefined))
            }
            None => true,
        })
        .message("`level` nests list items; set `list` too")
        .into()],
    )
}

fn paragraph_style(props: &JsValue) -> Result<JsValue, String> {
    let parsed = parse_script_input(
        "Invalid <Paragraph> props",
        &paragraph_schema(),
        props.clone(),
    )?;
    let Some(object) = object_of(&parsed) else {
        return Ok(JsValue::Object(JsObject::new()));
    };
    let mut style = JsObject::new();
    let list = object.get("list").and_then(|value| match value {
        JsValue::String(text) => String::from_utf16(text).ok(),
        _ => None,
    });
    match list.as_deref() {
        Some("ordered") | Some("unordered") => {
            style.insert(
                "listType",
                text_of(if list.as_deref() == Some("ordered") {
                    "ORDERED"
                } else {
                    "UNORDERED"
                }),
            );
            let level = object
                .get("level")
                .and_then(|value| match value {
                    JsValue::Number(number) => Some(*number),
                    _ => None,
                })
                .unwrap_or(1.0);
            style.insert("indentation", JsValue::Number(level));
        }
        _ => {
            style.insert("listType", text_of("NONE"));
            style.insert("indentation", JsValue::Number(0.0));
        }
    }
    for (key, field) in [
        ("spacing", "paragraphSpacing"),
        ("listSpacing", "listSpacing"),
        ("indent", "paragraphIndent"),
    ] {
        if let Some(JsValue::Number(number)) = object.get(key) {
            style.insert(field, JsValue::Number(*number));
        }
    }
    Ok(JsValue::Object(style))
}

/// The `<Paragraph>` children of a text, or none without any; other content beside them errors.
fn paragraph_elements(tree: &TreeNode) -> Result<Option<Vec<&TreeNode>>, String> {
    let paragraphs: Vec<&TreeNode> = tree
        .children
        .iter()
        .filter_map(|child| match child {
            TreeChild::Node(node) if node.kind == PARAGRAPH => Some(node.as_ref()),
            _ => None,
        })
        .collect();
    if paragraphs.is_empty() {
        return Ok(None);
    }
    let mixed = tree.children.iter().any(|child| match child {
        TreeChild::Text(text) => !js_trim(text).is_empty(),
        TreeChild::Node(node) => node.kind != PARAGRAPH,
    });
    if mixed {
        return Err(
            "<Text> mixes <Paragraph> with other content: put all of its text in <Paragraph> elements, or use none"
                .to_owned(),
        );
    }
    Ok(Some(paragraphs))
}

fn style_runs(segments: &[Segment], text_style: &SpanStyle) -> JsValue {
    let mut runs: Vec<(usize, usize, SpanStyle)> = Vec::new();
    let mut start = 0;
    for segment in segments {
        let style = diff_style(&segment.style, text_style);
        if segment.length > 0 && !style.is_empty() {
            let adjoins = runs
                .last()
                .is_some_and(|(previous_start, length, _)| previous_start + length == start);
            match runs.last_mut() {
                Some((_, length, previous)) if adjoins && *previous == style => {
                    *length += segment.length;
                }
                _ => runs.push((start, segment.length, style)),
            }
        }
        start += segment.length;
    }
    let mut output = Vec::with_capacity(runs.len());
    for (start, length, style) in runs {
        let mut run = JsObject::new();
        run.insert("start", JsValue::Number(start as f64));
        run.insert("length", JsValue::Number(length as f64));
        run.insert("style", style_json(&style));
        output.push(JsValue::Object(run));
    }
    JsValue::Array(output)
}

fn last_style(segments: &[Segment]) -> SpanStyle {
    segments
        .iter()
        .rev()
        .find(|segment| segment.length > 0)
        .map_or_else(SpanStyle::new, |segment| segment.style.clone())
}

/// `pick(createDefaultNode(() => '', 'TEXT', overrides), SPAN_STYLE_FIELDS)`.
fn default_text_style(overrides: &JsObject) -> Result<SpanStyle, String> {
    let value = JsValue::Object(overrides.clone());
    let patch = decode_node_patch(&String::from_utf16_lossy(&js_json::stringify(
        &js_value::to_json(&value),
    )))?;
    let node = create_default_node(JsString::from(""), "TEXT", &patch)?;
    let encoded = scene_graph::types::encode_node(&node);
    let Ok(parsed) = js_value::from_marker_json(&encoded) else {
        return Ok(SpanStyle::new());
    };
    let Some(object) = object_of(&parsed) else {
        return Ok(SpanStyle::new());
    };
    let mut style = SpanStyle::new();
    for field in SPAN_STYLE_FIELDS {
        if field == "hyperlink" {
            continue;
        }
        if let Some(item) = object.get(field)
            && !matches!(item, JsValue::Undefined)
        {
            style.push((field.to_owned(), item.clone()));
        }
    }
    Ok(style)
}

fn paragraph_style_fields(style: &JsValue) -> TextParagraphStyle {
    let object = object_of(style);
    let number = |key: &str| {
        object
            .and_then(|object| object.get(key))
            .and_then(|value| match value {
                JsValue::Number(number) => Some(*number),
                _ => None,
            })
    };
    let list_type = object
        .and_then(|object| object.get("listType"))
        .and_then(|value| match value {
            JsValue::String(units) => match String::from_utf16_lossy(units).as_str() {
                "ORDERED" => Some(TextListType::Ordered),
                "UNORDERED" => Some(TextListType::Unordered),
                _ => None,
            },
            _ => None,
        })
        .unwrap_or(PLAIN_PARAGRAPH.list_type);
    let mut style = TextParagraphStyle {
        indentation: number("indentation").unwrap_or(PLAIN_PARAGRAPH.indentation),
        list_type,
        ..PLAIN_PARAGRAPH.clone()
    };
    if let Some(value) = number("paragraphSpacing") {
        style.paragraph_spacing = scene_graph::types::Field::Value(value);
    }
    if let Some(value) = number("listSpacing") {
        style.list_spacing = scene_graph::types::Field::Value(value);
    }
    if let Some(value) = number("paragraphIndent") {
        style.paragraph_indent = scene_graph::types::Field::Value(value);
    }
    style
}

/// The text a `<Text>` element's children and text props give (`textContentFields`).
///
/// # Errors
/// A `<Span>` or `<Paragraph>` used outside its text, a layer or mixed content inside `<Text>`,
/// and the prop schema errors.
pub fn text_content_fields(
    tree: &TreeNode,
    props: &JsObject,
    overrides: &JsObject,
    span_overrides: &mut dyn FnMut(&JsValue) -> Result<JsObject, String>,
) -> Result<JsObject, String> {
    let mut fields = JsObject::new();
    if !tree.children.iter().any(|child| match child {
        TreeChild::Node(node) => is_text_content(node),
        TreeChild::Text(_) => false,
    }) {
        let child_text: String = tree
            .children
            .iter()
            .filter_map(|child| match child {
                TreeChild::Text(text) => Some(text.as_str()),
                TreeChild::Node(_) => None,
            })
            .collect();
        if !child_text.is_empty() {
            fields.insert("text", text_of(&child_text));
            return Ok(fields);
        }
        for key in ["text", "characters", "content", "label", "value", "title"] {
            if let Some(JsValue::String(text)) = props.get(key)
                && let Ok(text) = String::from_utf16(text)
                && !text.is_empty()
            {
                fields.insert("text", text_of(&text));
                return Ok(fields);
            }
        }
        return Ok(fields);
    }

    let text_style = default_text_style(overrides)?;
    let mut segments: Vec<Segment> = Vec::new();
    let Some(paragraphs) = paragraph_elements(tree)? else {
        append_content(
            &mut segments,
            &tree.children,
            &SpanStyle::new(),
            "<Text>",
            span_overrides,
        )?;
        let text = text_of_children(&tree.children);
        fields.insert("text", text_of(&text));
        fields.insert("styleRuns", style_runs(&segments, &text_style));
        return Ok(fields);
    };

    let mut styles: Vec<TextParagraphStyle> = Vec::new();
    let mut lines: Vec<String> = Vec::new();
    for paragraph in paragraphs {
        if !lines.is_empty() {
            segments.push(Segment {
                length: 1,
                style: last_style(&segments),
            });
        }
        append_content(
            &mut segments,
            &paragraph.children,
            &SpanStyle::new(),
            "<Paragraph>",
            span_overrides,
        )?;
        let content = text_of_children(&paragraph.children);
        let style = paragraph_style(&paragraph.props)?;
        for _ in 0..paragraph_count(&content) {
            styles.push(paragraph_style_fields(&style));
        }
        lines.push(content);
    }
    let trimmed = trim_paragraph_styles(&styles, styles.len());
    fields.insert("text", text_of(&lines.join("\n")));
    fields.insert("styleRuns", style_runs(&segments, &text_style));
    fields.insert("textParagraphs", paragraphs_json(&trimmed));
    Ok(fields)
}

fn paragraphs_json(styles: &[TextParagraphStyle]) -> JsValue {
    let mut output = Vec::with_capacity(styles.len());
    for style in styles {
        let mut object = JsObject::new();
        object.insert(
            "listType",
            text_of(match style.list_type {
                TextListType::Ordered => "ORDERED",
                TextListType::Unordered => "UNORDERED",
                TextListType::None => "NONE",
            }),
        );
        object.insert("indentation", JsValue::Number(style.indentation));
        if let scene_graph::types::Field::Value(value) = style.paragraph_spacing {
            object.insert("paragraphSpacing", JsValue::Number(value));
        }
        if let scene_graph::types::Field::Value(value) = style.list_spacing {
            object.insert("listSpacing", JsValue::Number(value));
        }
        if let scene_graph::types::Field::Value(value) = style.paragraph_indent {
            object.insert("paragraphIndent", JsValue::Number(value));
        }
        output.push(JsValue::Object(object));
    }
    JsValue::Array(output)
}
