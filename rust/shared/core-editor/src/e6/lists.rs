//! `textListItems` and `topLevelNumberDigits` (scene-graph `text/lists.ts`) for the driver.
//!
//! The TS counts each level's items in a JavaScript array indexed by `level - 1`. The array's
//! quirks reach the result for an indent that is not a whole number: setting its length to a
//! fraction or NaN throws `RangeError`, and a fractional level counts under a property that no
//! length change clears. [`Counts`] keeps both.

use std::collections::BTreeMap;

use core_text::lists::{format_list_number, list_number_format};
use scene_graph::types::{Field, SceneNode, TextListType, TextParagraphStyle};
use sg_script::encode::{enc_num, enc_str};

use crate::R;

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
    /// `counts.length = value`.
    fn set_length(&mut self, value: f64) -> R<()> {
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
                .map(|(_, c)| *c)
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

/// `textParagraphRanges(text)`: each paragraph's `[start, end)`, its newline left out.
fn paragraph_ranges(text: &[u16]) -> Vec<(usize, usize)> {
    let mut ranges = Vec::new();
    let mut start = 0;
    for (at, &unit) in text.iter().enumerate() {
        if unit == u16::from(b'\n') {
            ranges.push((start, at));
            start = at + 1;
        }
    }
    ranges.push((start, text.len()));
    ranges
}

fn list_type_name(list_type: TextListType) -> &'static str {
    match list_type {
        TextListType::None => "NONE",
        TextListType::Ordered => "ORDERED",
        TextListType::Unordered => "UNORDERED",
    }
}

/// One `TextListItem`, written as the TS object spreads it.
struct Item {
    range: (usize, usize),
    paragraph: usize,
    list_type: TextListType,
    level: f64,
    ordinal: f64,
    marker: String,
    starts_list: bool,
    group_start: f64,
}

/// `textListItems(text, paragraphs)` (lists.ts:87).
fn text_list_items(text: &[u16], paragraphs: &[TextParagraphStyle]) -> R<Vec<Item>> {
    if paragraphs.iter().all(|p| p.list_type == TextListType::None) {
        return Ok(Vec::new());
    }
    let mut items = Vec::new();
    let mut counts = Counts::default();
    let mut group_start = -1.0;
    for (paragraph, range) in paragraph_ranges(text).into_iter().enumerate() {
        let (list_type, indentation) = paragraphs
            .get(paragraph)
            .map_or((TextListType::None, 0.0), |p| (p.list_type, p.indentation));
        if list_type == TextListType::None {
            counts.set_length(0.0)?;
            group_start = -1.0;
            continue;
        }
        let level = js_max(1.0, indentation);
        counts.set_length(js_min(counts.length as f64, level))?;
        let key = level - 1.0;
        let current = counts.get(key);
        let continues = current.is_some_and(|c| c.list_type == list_type);
        let count = match current {
            Some(c) if continues => c.count + 1.0,
            _ => 1.0,
        };
        counts.set(key, LevelCount { list_type, count });
        let shallower = counts.any_before(key);
        if group_start == -1.0 || (!continues && !shallower) {
            group_start = paragraph as f64;
        }
        let marker = if list_type == TextListType::Unordered {
            "\u{2022}".to_owned()
        } else {
            format!("{}.", format_list_number(count, list_number_format(level)))
        };
        items.push(Item {
            range,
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

/// `topLevelNumberDigits(items)` (lists.ts:132).
fn top_level_number_digits(items: &[Item]) -> usize {
    let largest = items
        .iter()
        .filter(|item| item.list_type == TextListType::Ordered && item.level == 1.0)
        .fold(0.0_f64, |largest, item| largest.max(item.ordinal));
    if largest == 0.0 {
        0
    } else {
        js_json::number_to_string(largest).len()
    }
}

/// The driver's `textListItems` result for a text layer: `{items, topLevelNumberDigits}`.
pub(super) fn list_items_out(node: &SceneNode) -> R<String> {
    let Field::Value(paragraphs) = &node.text_paragraphs else {
        return Err(crate::undefined_read("some"));
    };
    let has_list = paragraphs.iter().any(|p| p.list_type != TextListType::None);
    let text = match &node.text {
        Field::Value(text) => &text.0[..],
        _ if has_list => return Err(crate::undefined_read("indexOf")),
        _ => &[],
    };
    let items = text_list_items(text, paragraphs)?;
    let digits = top_level_number_digits(&items);
    let written: Vec<String> = items
        .iter()
        .map(|item| {
            format!(
                "{{\"start\":{},\"end\":{},\"paragraph\":{},\"listType\":\"{}\",\"level\":{},\"ordinal\":{},\"marker\":{},\"startsList\":{},\"groupStart\":{}}}",
                item.range.0,
                item.range.1,
                item.paragraph,
                list_type_name(item.list_type),
                enc_num(item.level),
                enc_num(item.ordinal),
                enc_str(&item.marker),
                item.starts_list,
                enc_num(item.group_start),
            )
        })
        .collect();
    Ok(format!(
        "{{\"items\":[{}],\"topLevelNumberDigits\":{digits}}}",
        written.join(",")
    ))
}
