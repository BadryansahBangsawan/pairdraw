//! `applyParagraphs` (`import/text.ts`) and `uniformLetterSpacing` (`export/text.ts`).

use js_value::{JsObject, JsValue};
use scene_graph::scene::Graph;
use scene_graph::types::{
    JsString, NodeField, NodePatch, SceneNode, Slot, StyleRun, TextLength, TextLengthUnit,
    TextListType, TextParagraphStyle,
};

use crate::read::{R, number};

/// `sharedValue(values)`: the value most gaps of a kind share (`countBy` then the first of the
/// entries sorted by count; the entries follow a JS object's key order).
fn shared_value(values: &[f64]) -> f64 {
    let mut counts = JsObject::new();
    for value in values {
        let key = js_json::number_to_string(*value);
        let seen = match counts.get(key.as_str()) {
            Some(JsValue::Number(n)) => *n,
            _ => 0.0,
        };
        counts.insert(key.as_str(), JsValue::Number(seen + 1.0));
    }
    let mut entries: Vec<(String, f64)> = counts
        .iter()
        .map(|(key, count)| {
            let count = match count {
                JsValue::Number(n) => *n,
                _ => 0.0,
            };
            (String::from_utf16_lossy(key), count)
        })
        .collect();
    // `toSorted((a, b) => b[1] - a[1])` is stable.
    entries.sort_by(|a, b| b.1.total_cmp(&a.1));
    entries
        .first()
        .map_or(0.0, |(key, _)| crate::js::number(key))
}

/// The paragraphs of an `applyParagraphs` call, the way `RichText` holds them.
pub struct Rich {
    pub paragraphs: Vec<TextParagraphStyle>,
    pub space_after: Vec<f64>,
    pub indents: Vec<f64>,
    pub hanging_list: bool,
}

/// `applyParagraphs(node, rich)`: paragraph styles with the spacing and indents of the text's
/// blocks, by Figma's rules.
pub fn apply_paragraphs(g: &mut Graph, id: &JsString, rich: Rich) -> R<()> {
    g.node(id)
        .ok_or_else(|| format!("TypeError: no node {id} to write"))?;
    let paragraphs = &rich.paragraphs;
    let listed = |index: usize| {
        paragraphs
            .get(index)
            .is_none_or(|p| p.list_type != TextListType::None)
    };
    // `{ space, list }` per gap.
    let gaps: Vec<(f64, bool)> = rich
        .space_after
        .iter()
        .enumerate()
        .map(|(index, space)| (*space, listed(index) && listed(index + 1)))
        .collect();
    let spacing: Vec<f64> = gaps.iter().filter(|g| !g.1).map(|g| g.0).collect();
    let list_spacing: Vec<f64> = gaps.iter().filter(|g| g.1).map(|g| g.0).collect();
    let paragraph_spacing = shared_value(&spacing);
    let list_spacing = shared_value(&list_spacing);
    let plain_indents: Vec<f64> = rich
        .indents
        .iter()
        .enumerate()
        .filter(|(index, _)| {
            paragraphs
                .get(*index)
                .is_some_and(|p| p.list_type == TextListType::None)
        })
        .map(|(_, indent)| *indent)
        .collect();
    let paragraph_indent = shared_value(&plain_indents);

    let styles: Vec<TextParagraphStyle> = paragraphs
        .iter()
        .enumerate()
        .map(|(index, paragraph)| {
            let mut style = paragraph.clone();
            if let Some((space, list)) = gaps.get(index) {
                let (field, shared) = if *list {
                    (&mut style.list_spacing, list_spacing)
                } else {
                    (&mut style.paragraph_spacing, paragraph_spacing)
                };
                if *space != shared {
                    *field = scene_graph::types::Field::Value(*space);
                }
            }
            if paragraph.list_type == TextListType::None
                && rich
                    .indents
                    .get(index)
                    .is_some_and(|i| *i != paragraph_indent)
                && let Some(indent) = rich.indents.get(index)
            {
                style.paragraph_indent = scene_graph::types::Field::Value(*indent);
            }
            style
        })
        .collect();
    let keys = |style: &TextParagraphStyle| {
        2 + [
            &style.list_spacing,
            &style.paragraph_indent,
            &style.paragraph_spacing,
        ]
        .iter()
        .filter(|f| !matches!(f, scene_graph::types::Field::Absent))
        .count()
    };
    let plain = styles
        .iter()
        .all(|style| style.list_type == TextListType::None && keys(style) == 2);
    g.assign_in_place(
        id,
        &NodePatch(vec![
            NodeField::Paragraphspacing(Slot::Value(paragraph_spacing)),
            NodeField::Listspacing(Slot::Value(list_spacing)),
            NodeField::Paragraphindent(Slot::Value(paragraph_indent)),
            NodeField::Hanginglist(Slot::Value(rich.hanging_list)),
            NodeField::Textparagraphs(Slot::Value(if plain { Vec::new() } else { styles })),
        ]),
    )
}

/// `Math.max` and `Math.min` propagate NaN.
fn js_max(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else {
        a.max(b)
    }
}
fn js_min(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else {
        a.min(b)
    }
}

/// One range's letter spacing and font size: the layer's, or what its run overrides.
type Spacing = (TextLength, f64);

/// `styledRanges(node)`, reduced to what `uniformLetterSpacing` reads of each range's style.
fn styled_ranges(node: &SceneNode) -> Vec<Spacing> {
    let base_spacing = node.letter_spacing.value().cloned().unwrap_or(TextLength {
        unit: TextLengthUnit::Pixels,
        value: f64::NAN,
    });
    let base_size = number(&node.font_size);
    let base = (base_spacing, base_size);
    let len = node.text.value().map_or(0.0, |t| t.0.len() as f64);
    let mut runs: Vec<&StyleRun> = node.style_runs.value().into_iter().flatten().collect();
    runs.sort_by(|a, b| {
        (a.start - b.start)
            .partial_cmp(&0.0)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let mut ranges: Vec<Spacing> = Vec::new();
    let mut at = 0.0_f64;
    for run in runs {
        let start = js_max(at, run.start);
        let end = js_min(len, run.start + run.length);
        if start > at {
            ranges.push(base.clone());
        }
        if end > start {
            ranges.push((
                run.style
                    .letter_spacing
                    .value()
                    .cloned()
                    .unwrap_or_else(|| base.0.clone()),
                run.style.font_size.value().copied().unwrap_or(base.1),
            ));
        }
        at = js_max(at, end);
    }
    if at < len {
        ranges.push(base);
    }
    ranges
}

/// `textLengthPixels(length, fontSize)`.
fn length_pixels(length: &TextLength, font_size: f64) -> f64 {
    if length.unit == TextLengthUnit::Pixels {
        length.value
    } else {
        (length.value / 100.0) * font_size
    }
}

/// `isEqual` of two `TextLength`s (equal numbers, NaN equal to NaN).
fn same_number(a: f64, b: f64) -> bool {
    a == b || (a.is_nan() && b.is_nan())
}

/// `uniformLetterSpacing(node)`: the one letter spacing every character has, or `None`.
pub fn uniform_letter_spacing(node: &SceneNode) -> Option<TextLength> {
    let spacings = styled_ranges(node);
    if spacings.is_empty() {
        return None;
    }
    let layer = node.letter_spacing.value();
    let layer_size = number(&node.font_size);
    let as_layer = spacings.iter().all(|(length, size)| {
        layer.is_some_and(|l| l.unit == length.unit && same_number(l.value, length.value))
            && (length.unit == TextLengthUnit::Pixels || *size == layer_size)
    });
    if as_layer {
        return layer.cloned();
    }
    let mut pixels: Vec<f64> = Vec::new();
    for (length, size) in &spacings {
        let value = length_pixels(length, *size);
        if !pixels.iter().any(|p| same_number(*p, value)) {
            pixels.push(value);
        }
    }
    (pixels.len() == 1).then(|| TextLength {
        unit: TextLengthUnit::Pixels,
        value: pixels[0],
    })
}
