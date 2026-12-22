//! `packages/vue/src/canvas/text-edit/paragraphs.ts`: the list and paragraph decisions of the
//! text editor over the scene-graph paragraph styles (`packages/scene-graph/src/text/paragraphs.ts`,
//! ported in `scene-graph` `scene::extra`).

use scene_graph::scene::extra::{
    paragraph_index_at, paragraph_style_at, paragraph_styles_in_range,
    paragraph_styles_without_spacing, shared_paragraph_spacing, with_indentation, with_list_type,
    with_paragraph_spacing,
};
use scene_graph::types::{Field, TextListType, TextParagraphStyle};
use serde_json::{Map, Value, json};

/// One paragraph style as the driver script writes it: `{listType, indentation, ...spacing}`.
#[derive(Debug, Clone)]
pub struct ParagraphStyle {
    pub style: TextParagraphStyle,
}

impl ParagraphStyle {
    pub fn from_json(value: Option<&Value>) -> Self {
        let map = value.and_then(Value::as_object);
        let list_type = match map.and_then(|m| m.get("listType")).and_then(Value::as_str) {
            Some("UNORDERED") => TextListType::Unordered,
            Some("ORDERED") => TextListType::Ordered,
            _ => TextListType::None,
        };
        let indentation = map
            .and_then(|m| m.get("indentation"))
            .and_then(Value::as_f64)
            .unwrap_or(0.0);
        let field = |key: &str| match map.and_then(|m| m.get(key)).and_then(Value::as_f64) {
            Some(number) => Field::Value(number),
            None => Field::Absent,
        };
        Self {
            style: TextParagraphStyle {
                indentation,
                list_spacing: field("listSpacing"),
                list_type,
                paragraph_indent: field("paragraphIndent"),
                paragraph_spacing: field("paragraphSpacing"),
            },
        }
    }

    pub fn to_json(&self) -> Value {
        let style = &self.style;
        let mut out = Map::new();
        out.insert("listType".into(), json!(style.list_type.as_str()));
        out.insert("indentation".into(), json!(style.indentation));
        if let Some(value) = style.list_spacing.value() {
            out.insert("listSpacing".into(), json!(value));
        }
        if let Some(value) = style.paragraph_spacing.value() {
            out.insert("paragraphSpacing".into(), json!(value));
        }
        if let Some(value) = style.paragraph_indent.value() {
            out.insert("paragraphIndent".into(), json!(value));
        }
        Value::Object(out)
    }
}

pub fn styles_json(styles: &[TextParagraphStyle]) -> Value {
    Value::Array(
        styles
            .iter()
            .map(|style| {
                ParagraphStyle {
                    style: style.clone(),
                }
                .to_json()
            })
            .collect(),
    )
}

/// The text node fields these functions read (`SceneNode`'s text, paragraphs and spacing).
#[derive(Debug, Clone)]
pub struct TextNode {
    pub id: String,
    pub text: String,
    pub paragraphs: Vec<TextParagraphStyle>,
    pub list_spacing: f64,
    pub paragraph_spacing: f64,
    pub paragraph_indent: f64,
}

impl TextNode {
    pub fn from_json(value: Option<&Value>) -> Self {
        let map = value.and_then(Value::as_object);
        let paragraphs = map
            .and_then(|m| m.get("textParagraphs"))
            .and_then(Value::as_array)
            .map(|items| {
                items
                    .iter()
                    .map(|item| ParagraphStyle::from_json(Some(item)).style)
                    .collect()
            })
            .unwrap_or_default();
        let number = |key: &str| {
            map.and_then(|m| m.get(key))
                .and_then(Value::as_f64)
                .unwrap_or(0.0)
        };
        Self {
            id: map
                .and_then(|m| m.get("id"))
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned(),
            text: map
                .and_then(|m| m.get("text"))
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned(),
            paragraphs,
            list_spacing: number("listSpacing"),
            paragraph_spacing: number("paragraphSpacing"),
            paragraph_indent: number("paragraphIndent"),
        }
    }

    fn units(&self) -> Vec<u16> {
        self.text.encode_utf16().collect()
    }

    fn top_field(&self, field: &str) -> f64 {
        match field {
            "listSpacing" => self.list_spacing,
            "paragraphSpacing" => self.paragraph_spacing,
            "paragraphIndent" => self.paragraph_indent,
            _ => 0.0,
        }
    }

    fn spacing_at(&self, paragraph: f64, field: &str) -> f64 {
        let style = if paragraph.is_finite() && paragraph >= 0.0 && paragraph.fract() == 0.0 {
            paragraph_style_at(&self.paragraphs, paragraph as usize)
        } else {
            scene_graph::scene::extra::plain_paragraph()
        };
        let own = match field {
            "listSpacing" => style.list_spacing.value(),
            "paragraphSpacing" => style.paragraph_spacing.value(),
            "paragraphIndent" => style.paragraph_indent.value(),
            _ => None,
        };
        own.copied().unwrap_or_else(|| self.top_field(field))
    }
}

/// The range `listRange` reads: the selection or caret of the text editor while this node is
/// edited, and the whole text otherwise (`paragraphs.ts:23`).
pub fn list_range(
    editing: bool,
    selection: Option<(f64, f64)>,
    cursor: f64,
    node: &TextNode,
) -> (f64, f64) {
    if !editing {
        return (0.0, node.text.encode_utf16().count() as f64);
    }
    match selection {
        Some(range) => range,
        None => (cursor, cursor),
    }
}

fn range_paragraphs(text: &[u16], start: f64, end: f64) -> (usize, usize) {
    let first = paragraph_index_at(text, start);
    let last = if end > start {
        paragraph_index_at(text, end - 1.0)
    } else {
        first
    };
    (first, last)
}

fn range_styles(node: &TextNode, start: f64, end: f64) -> Vec<TextParagraphStyle> {
    let text = node.units();
    let (first, last) = range_paragraphs(&text, start, end);
    (first..=last)
        .map(|index| paragraph_style_at(&node.paragraphs, index))
        .collect()
}

/// `listTypeOf(store, node)` (`paragraphs.ts:53`).
pub fn list_type_of(
    editing: bool,
    selection: Option<(f64, f64)>,
    cursor: f64,
    node: &TextNode,
) -> Option<TextListType> {
    let (start, end) = list_range(editing, selection, cursor, node);
    let styles = range_styles(node, start, end);
    let mut types = Vec::new();
    for style in &styles {
        if !types.contains(&style.list_type) {
            types.push(style.list_type);
        }
    }
    if types.len() == 1 {
        types.first().copied()
    } else {
        None
    }
}

/// `paragraphSpacingOf(store, node, field)` (`paragraphs.ts:61`).
pub fn paragraph_spacing_of(
    editing: bool,
    selection: Option<(f64, f64)>,
    cursor: f64,
    node: &TextNode,
    field: &str,
) -> Option<f64> {
    let (start, end) = list_range(editing, selection, cursor, node);
    let text = node.units();
    let (first, last) = range_paragraphs(&text, start, end);
    let value = node.spacing_at(first as f64, field);
    for index in (first + 1)..=last {
        if node.spacing_at(index as f64, field) != value {
            return None;
        }
    }
    Some(value)
}

/// `paragraphSpacingChanges(store, node, field, value)` (`paragraphs.ts:75`): the field write and
/// the new `textParagraphs`.
pub fn paragraph_spacing_changes(
    editing: bool,
    selection: Option<(f64, f64)>,
    cursor: f64,
    node: &TextNode,
    field: &str,
    value: Option<f64>,
) -> (Option<f64>, Vec<TextParagraphStyle>) {
    if !editing {
        return (
            value,
            paragraph_styles_without_spacing(&node.paragraphs, field),
        );
    }
    let (start, end) = list_range(editing, selection, cursor, node);
    let text = node.units();
    let paragraphs = paragraph_styles_in_range(&node.paragraphs, &text, start, end, |style| {
        with_paragraph_spacing(style, field, value)
    });
    (None, paragraphs)
}

/// The `createTextListActions` mutations (`paragraphs.ts:81`): `toggleListType` and
/// `changeIndentation`. Returns `(changed, label, paragraphs)`.
pub fn toggle_list_type(
    editing: bool,
    selection: Option<(f64, f64)>,
    cursor: f64,
    node: &TextNode,
    list_type: TextListType,
) -> (bool, &'static str, Vec<TextParagraphStyle>) {
    let current = list_type_of(editing, selection, cursor, node);
    let next = if current == Some(list_type) {
        TextListType::None
    } else {
        list_type
    };
    let (start, end) = list_range(editing, selection, cursor, node);
    let text = node.units();
    let paragraphs = paragraph_styles_in_range(&node.paragraphs, &text, start, end, |style| {
        with_list_type(style, next)
    });
    (true, "Change list style", paragraphs)
}

pub fn change_indentation(
    editing: bool,
    selection: Option<(f64, f64)>,
    cursor: f64,
    node: &TextNode,
    delta: f64,
) -> (bool, &'static str, Vec<TextParagraphStyle>) {
    let (start, end) = list_range(editing, selection, cursor, node);
    let styles = range_styles(node, start, end);
    if !styles
        .iter()
        .any(|style| style.list_type != TextListType::None)
    {
        return (false, "", node.paragraphs.clone());
    }
    let text = node.units();
    let paragraphs = paragraph_styles_in_range(&node.paragraphs, &text, start, end, |style| {
        if style.list_type == TextListType::None {
            style.clone()
        } else {
            with_indentation(style, style.indentation + delta)
        }
    });
    let label = if delta > 0.0 {
        "Indent list item"
    } else {
        "Outdent list item"
    };
    (true, label, paragraphs)
}

/// `sharedParagraphSpacing` for the whole node, used by tests and callers.
pub fn shared_spacing(node: &TextNode, field: &str) -> Option<f64> {
    let text = node.units();
    // Reuse the scene-graph implementation through a tiny node view: the same loop as TS.
    let count = 1 + text.iter().filter(|&&c| c == u16::from(b'\n')).count();
    let _ = count;
    let first = 0;
    let last = text.iter().filter(|&&c| c == u16::from(b'\n')).count();
    let value = node.spacing_at(first as f64, field);
    for index in (first + 1)..=last {
        if node.spacing_at(index as f64, field) != value {
            return None;
        }
    }
    Some(value)
}

// Keep the scene-graph shared helper in the link path for parity callers that pass a SceneNode.
#[expect(
    dead_code,
    reason = "the shared scene-graph helper is the canonical port of the loop"
)]
fn shared_paragraph_spacing_from_graph(
    node: &scene_graph::types::SceneNode,
    field: &str,
) -> Option<f64> {
    shared_paragraph_spacing(node, field, None, None)
}
