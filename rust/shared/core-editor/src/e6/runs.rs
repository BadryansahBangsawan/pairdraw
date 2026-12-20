//! Character style changes over a range of a text layer's style runs (`text/style-runs.ts`):
//! `applyStyleToRange`, `removeStyleFromRange` and the bold, italic and decoration toggles the
//! text editor's ⌘B, ⌘I and ⌘U run on a selected range.

use scene_graph::types::{CharacterStyleOverride, Field, StyleRun, TextDecoration};

use super::style::{element_indexes, js_min, overlay, remove_key, style_eq, with_order};

/// `getStyleAt(runs, index)` (style-runs.ts:6).
fn style_at(runs: &[StyleRun], index: f64) -> CharacterStyleOverride {
    runs.iter()
        .find(|run| index >= run.start && index < run.start + run.length)
        .map(|run| run.style.clone())
        .unwrap_or_default()
}

/// `{...a, ...b}` where `a` may be `null`.
fn spread(
    a: Option<&CharacterStyleOverride>,
    b: &CharacterStyleOverride,
) -> CharacterStyleOverride {
    let mut out = a.cloned().unwrap_or_default();
    overlay(&mut out, b);
    out
}

/// `expandRuns(runs, textLength)` (style-runs.ts:15): each character's merged overrides, or
/// `null`. Indexes that name no element (fractions, negatives) set properties a compaction
/// never reads, so they are skipped.
fn expand_runs(runs: &[StyleRun], length: usize) -> Vec<Option<CharacterStyleOverride>> {
    let mut chars: Vec<Option<CharacterStyleOverride>> = vec![None; length];
    for run in runs {
        let to = js_min(run.start + run.length, length as f64);
        for index in element_indexes(run.start, to, length) {
            chars[index] = Some(spread(chars[index].as_ref(), &run.style));
        }
    }
    chars
}

/// `!style || Object.keys(style).length === 0`.
fn is_empty_style(style: Option<&CharacterStyleOverride>) -> bool {
    style.is_none_or(|style| *style == CharacterStyleOverride::default())
}

/// `compactRuns(chars)` (style-runs.ts:83).
fn compact_runs(chars: &[Option<CharacterStyleOverride>]) -> Vec<StyleRun> {
    let mut result = Vec::new();
    let mut index = 0;
    while index < chars.len() {
        let Some(style) = chars[index].as_ref().filter(|s| !is_empty_style(Some(s))) else {
            index += 1;
            continue;
        };
        let start = index;
        while index < chars.len() && chars[index].as_ref().is_some_and(|c| style_eq(c, style)) {
            index += 1;
        }
        result.push(StyleRun {
            start: start as f64,
            length: (index - start) as f64,
            style: style.clone(),
        });
    }
    result
}

/// `applyStyleToRange(runs, start, end, patch, textLength)` (style-runs.ts:28).
pub fn apply_style_to_range(
    runs: &[StyleRun],
    start: f64,
    end: f64,
    patch: &CharacterStyleOverride,
    length: usize,
) -> Vec<StyleRun> {
    let mut chars = expand_runs(runs, length);
    for index in element_indexes(start, js_min(end, length as f64), length) {
        chars[index] = Some(spread(chars[index].as_ref(), patch));
    }
    compact_runs(&chars)
}

/// `removeStyleFromRange(runs, start, end, keys, textLength)` (style-runs.ts:44).
pub fn remove_style_from_range(
    runs: &[StyleRun],
    start: f64,
    end: f64,
    keys: &[&str],
    length: usize,
) -> Vec<StyleRun> {
    let mut chars = expand_runs(runs, length);
    for index in element_indexes(start, js_min(end, length as f64), length) {
        if let Some(current) = &chars[index] {
            let mut copy = current.clone();
            for key in keys {
                remove_key(&mut copy, key);
            }
            chars[index] = (!is_empty_style(Some(&copy))).then_some(copy);
        }
    }
    compact_runs(&chars)
}

/// Whether every character of `for (let i = start; i < end; i++)` passes `test`.
fn every_index(
    runs: &[StyleRun],
    start: f64,
    end: f64,
    mut test: impl FnMut(&CharacterStyleOverride) -> bool,
) -> bool {
    let mut index = start;
    while index < end {
        if !test(&style_at(runs, index)) {
            return false;
        }
        index += 1.0;
    }
    true
}

/// A one-key override, as the object literal `{ [key]: value }`.
fn one_key(
    key: &'static str,
    set: impl FnOnce(&mut CharacterStyleOverride),
) -> CharacterStyleOverride {
    let mut style = CharacterStyleOverride::default();
    set(&mut style);
    with_order(style, &[key])
}

fn weight_patch(weight: f64) -> CharacterStyleOverride {
    one_key("fontWeight", |s| s.font_weight = Field::Value(weight))
}

/// `toggleBoldInRange(runs, start, end, nodeWeight, textLength).runs` (style-runs.ts:211);
/// a node without a weight reads as `undefined`, which compares as NaN does.
pub fn toggle_bold_in_range(
    runs: &[StyleRun],
    start: f64,
    end: f64,
    node_weight: f64,
    length: usize,
) -> Vec<StyleRun> {
    let all_bold = every_index(runs, start, end, |style| {
        // `weight < 700` is false for NaN, as for `undefined`.
        style
            .font_weight
            .value()
            .copied()
            .unwrap_or(node_weight)
            .partial_cmp(&700.0)
            != Some(std::cmp::Ordering::Less)
    });
    if !all_bold {
        apply_style_to_range(runs, start, end, &weight_patch(700.0), length)
    } else if node_weight >= 700.0 {
        apply_style_to_range(runs, start, end, &weight_patch(400.0), length)
    } else {
        remove_style_from_range(runs, start, end, &["fontWeight"], length)
    }
}

/// `toggleItalicInRange(runs, start, end, nodeItalic, textLength).runs` (style-runs.ts:243).
pub fn toggle_italic_in_range(
    runs: &[StyleRun],
    start: f64,
    end: f64,
    node_italic: bool,
    length: usize,
) -> Vec<StyleRun> {
    let all_italic = every_index(runs, start, end, |style| {
        style.italic.value().copied().unwrap_or(node_italic)
    });
    let italic = |value: bool| one_key("italic", |s| s.italic = Field::Value(value));
    if !all_italic {
        apply_style_to_range(runs, start, end, &italic(true), length)
    } else if node_italic {
        apply_style_to_range(runs, start, end, &italic(false), length)
    } else {
        remove_style_from_range(runs, start, end, &["italic"], length)
    }
}

/// `toggleDecorationInRange(runs, start, end, deco, nodeDeco, textLength).runs`
/// (style-runs.ts:271); `None` is a node without a decoration (`undefined`).
pub fn toggle_decoration_in_range(
    runs: &[StyleRun],
    start: f64,
    end: f64,
    deco: TextDecoration,
    node_deco: Option<TextDecoration>,
    length: usize,
) -> Vec<StyleRun> {
    let all_have = every_index(runs, start, end, |style| {
        style.text_decoration.value().copied().or(node_deco) == Some(deco)
    });
    let decoration = |value: TextDecoration| {
        one_key("textDecoration", |s| {
            s.text_decoration = Field::Value(value)
        })
    };
    if !all_have {
        apply_style_to_range(runs, start, end, &decoration(deco), length)
    } else if node_deco != Some(TextDecoration::None) {
        apply_style_to_range(runs, start, end, &decoration(TextDecoration::None), length)
    } else {
        remove_style_from_range(runs, start, end, &["textDecoration"], length)
    }
}

/// The weights and slants every character of `[start, end)` takes with these runs, for
/// `rangeOffersFaces` (formatting.ts:20).
pub fn range_faces(
    runs: &[StyleRun],
    start: f64,
    end: f64,
    node_weight: f64,
    node_italic: bool,
) -> Vec<(f64, bool)> {
    let mut faces = Vec::new();
    let mut index = start;
    while index < end {
        let style = style_at(runs, index);
        faces.push((
            style.font_weight.value().copied().unwrap_or(node_weight),
            style.italic.value().copied().unwrap_or(node_italic),
        ));
        index += 1.0;
    }
    faces
}

/// Which neighbour inserted characters copy their style from (`InsertStyleSource`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InsertStyleSource {
    Before,
    After,
}

/// `insertedStyleAt(runs, textLength, start, useStyle)` (style-runs.ts:109): the preceding
/// character's style for `Before`, the following one's for `After`, clamped to the text.
pub fn inserted_style_at(
    runs: &[StyleRun],
    length: f64,
    start: f64,
    source: InsertStyleSource,
) -> CharacterStyleOverride {
    if length == 0.0 {
        return CharacterStyleOverride::default();
    }
    let preferred = match source {
        InsertStyleSource::Before => start - 1.0,
        InsertStyleSource::After => start,
    };
    let index = scene_graph::scene::coordinate::js_max(preferred, 0.0);
    style_at(runs, js_min(index, length - 1.0))
}

/// `insertRunsWithStyle(runs, pos, length, style)` (style-runs.ts:125): the runs after `length`
/// characters in `style` are inserted at `pos`.
pub fn insert_runs_with_style(
    runs: &[StyleRun],
    pos: f64,
    length: f64,
    style: &CharacterStyleOverride,
) -> Vec<StyleRun> {
    let mut moved: Vec<StyleRun> = Vec::new();
    for run in runs {
        let end = run.start + run.length;
        if end <= pos {
            moved.push(run.clone());
        } else if run.start >= pos {
            moved.push(StyleRun {
                start: run.start + length,
                ..run.clone()
            });
        } else {
            // The insert splits this run in two around the new characters.
            moved.push(StyleRun {
                length: pos - run.start,
                ..run.clone()
            });
            moved.push(StyleRun {
                start: pos + length,
                length: end - pos,
                ..run.clone()
            });
        }
    }
    if length > 0.0 && !is_empty_style(Some(style)) {
        moved.push(StyleRun {
            start: pos,
            length,
            style: style.clone(),
        });
    }
    // `Array.prototype.sort` is stable; a NaN comparison counts as equal.
    moved.sort_by(|a, b| {
        let d = a.start - b.start;
        if d < 0.0 {
            std::cmp::Ordering::Less
        } else if d > 0.0 {
            std::cmp::Ordering::Greater
        } else {
            std::cmp::Ordering::Equal
        }
    });
    let edges = [pos, pos + length];
    let mut merged: Vec<StyleRun> = Vec::new();
    for run in moved {
        if let Some(last) = merged.last_mut()
            && last.start + last.length == run.start
            && edges.contains(&run.start)
            && style_eq(&last.style, &run.style)
        {
            last.length += run.length;
        } else {
            merged.push(run);
        }
    }
    merged
}

/// `adjustRunsForDelete(runs, start, deleteLength)` (style-runs.ts:163).
pub fn adjust_runs_for_delete(runs: &[StyleRun], start: f64, delete_length: f64) -> Vec<StyleRun> {
    let end = start + delete_length;
    let mut result = Vec::new();
    for run in runs {
        let run_end = run.start + run.length;
        if run_end <= start {
            result.push(run.clone());
        } else if run.start >= end {
            result.push(StyleRun {
                start: run.start - delete_length,
                ..run.clone()
            });
        } else {
            let from = scene_graph::scene::coordinate::js_max(run.start, start);
            let to = js_min(run_end, end);
            let length = run.length - (to - from);
            if length > 0.0 {
                result.push(StyleRun {
                    start: js_min(run.start, start),
                    length,
                    ..run.clone()
                });
            }
        }
    }
    result
}

/// `runsAfterTyping(runs, textLength, start, end, typedLength)` (style-runs.ts:198): a typed
/// character takes the style of the character before the caret (the first character's at the
/// start), and the first selected character's over a selection.
pub fn runs_after_typing(
    runs: &[StyleRun],
    length: f64,
    start: f64,
    end: f64,
    typed: f64,
) -> Vec<StyleRun> {
    let replaces = end > start;
    let source = if replaces {
        InsertStyleSource::After
    } else {
        InsertStyleSource::Before
    };
    let style = inserted_style_at(runs, length, start, source);
    let remaining = if replaces {
        adjust_runs_for_delete(runs, start, end - start)
    } else {
        runs.to_vec()
    };
    insert_runs_with_style(&remaining, start, typed, &style)
}
