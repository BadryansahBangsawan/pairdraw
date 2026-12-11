//! `packages/scene-graph/src/text/paragraphs.ts`'s paragraph helpers a renderer reads: the plain
//! paragraph, its line count, and the styles it keeps. The rest of that file is editor text
//! editing, which has its own port.

use crate::types::{Field, TextListType, TextParagraphStyle};

/// The style of a paragraph with no entry: not in a list.
pub const PLAIN_PARAGRAPH: TextParagraphStyle = TextParagraphStyle {
    indentation: 0.0,
    list_spacing: Field::Absent,
    list_type: TextListType::None,
    paragraph_indent: Field::Absent,
    paragraph_spacing: Field::Absent,
};

/// Figma nests list items at most this deep.
pub const MAX_LIST_INDENTATION: f64 = 5.0;

/// `hasParagraphSpacing(style)`: whether the paragraph sets any spacing of its own.
#[must_use]
pub fn has_paragraph_spacing(style: &TextParagraphStyle) -> bool {
    [
        &style.list_spacing,
        &style.paragraph_spacing,
        &style.paragraph_indent,
    ]
    .into_iter()
    .any(|field| matches!(field, Field::Value(_)))
}

/// Paragraph styles for `count` paragraphs, without the plain paragraphs at the end, so text
/// without lists, indentation, or paragraph spacing of its own keeps none.
#[must_use]
pub fn trim_paragraph_styles(
    paragraphs: &[TextParagraphStyle],
    count: usize,
) -> Vec<TextParagraphStyle> {
    let mut styles: Vec<TextParagraphStyle> = paragraphs.iter().take(count).cloned().collect();
    while let Some(last) = styles.last() {
        if last.list_type != TextListType::None
            || last.indentation != 0.0
            || has_paragraph_spacing(last)
        {
            break;
        }
        styles.pop();
    }
    styles
}

/// How many paragraphs `text` has: one more than its newlines.
#[must_use]
pub fn paragraph_count(text: &str) -> usize {
    1 + text.bytes().filter(|byte| *byte == b'\n').count()
}
