//! The driver operations on the text engine's own functions (`text/character-style.ts`,
//! `text/hyperlink.ts`) for a text layer of the graph, which later slices (Figma API, IO) call.

use core_text::lists::{ListNumberFormat, format_list_number};
use js_json::Json;
use scene_graph::scene::Graph;
use scene_graph::scene::fields::PatchExt;
use scene_graph::types::{
    CharacterStyleOverride, Field, HyperlinkTarget, NodeField, NodePatch, SceneNode, Slot, StyleRun,
};
use sg_script::Op;
use sg_script::encode::{enc_js, enc_num, enc_patch, enc_str};
use sg_script::read::{field, invalid, node_fields, num, optional_num, text, text_list};

use super::fonts::{graph_font_keys_out, node_font_faces_out};
use super::lists::list_items_out;
use super::style::{
    RangeLink, Span, TEXT_STYLE_KEYS, character_styles, hyperlink_in_range, hyperlink_span_at,
    hyperlink_spans, mixed_text_style_keys, style_runs_with_hyperlink, style_runs_with_patch,
    text_style_changes,
};
use crate::R;

/// The operations this module answers.
pub(super) const OPS: [&str; 21] = [
    "characterStyles",
    "insertedStyleAt",
    "insertRunsWithStyle",
    "adjustRunsForDelete",
    "runsAfterTyping",
    "applyStyleToRange",
    "removeStyleFromRange",
    "toggleBoldInRange",
    "toggleItalicInRange",
    "toggleUnderlineInRange",
    "mixedTextStyleKeys",
    "textStyleChanges",
    "styleRunsWithPatch",
    "styleRunsWithHyperlink",
    "hyperlinkSpans",
    "hyperlinkSpanAt",
    "hyperlinkInRange",
    "textListItems",
    "formatListNumber",
    "collectNodeFontFaces",
    "collectGraphFontKeys",
];

/// Above this, the TS list numbering takes seconds: the driver reads a deeper indent as this,
/// and refuses a larger ordinal.
const LIST_LIMIT: f64 = 100000.0;

/// The largest inserted or deleted length the typing ops take.
const COUNT_LIMIT: f64 = 1_000_000.0;

/// The text layer `id` names.
fn node_of(g: &Graph, op: Op<'_>) -> R<SceneNode> {
    let id = text(op, "id")?;
    g.node(&id).cloned().ok_or_else(|| invalid("no node"))
}

fn text_len(node: &SceneNode) -> f64 {
    node.text.value().map_or(0.0, |t| t.0.len() as f64)
}

/// A whole number `op[key]` in `[0, max]`.
fn index(op: Op<'_>, key: &str, max: f64) -> R<f64> {
    let value = num(op, key)?;
    if value.fract() != 0.0 || value.is_nan() || value < 0.0 || value > max {
        return Err(invalid(format!(
            "\"{key}\" must be a whole number from 0 to {}",
            enc_num(max)
        )));
    }
    Ok(value)
}

const UTF16: fn(&str) -> Vec<u16> = |s| s.encode_utf16().collect();

/// `op[key]` written as the style of one style run and checked as a partial node.
fn as_run_style(key: &str, style: Json) -> R<CharacterStyleOverride> {
    let run = Json::Obj(vec![
        (UTF16("start"), Json::Num(0.0)),
        (UTF16("length"), Json::Num(0.0)),
        (UTF16("style"), style),
    ]);
    let wrapper = [(
        UTF16("w"),
        Json::Obj(vec![(UTF16("styleRuns"), Json::Arr(vec![run]))]),
    )];
    let patch = node_fields(&wrapper, "w").map_err(|e| invalid(format!("\"{key}\" {e}")))?;
    match patch.0.into_iter().next() {
        Some(NodeField::Styleruns(Slot::Value(mut runs))) if !runs.is_empty() => {
            Ok(runs.swap_remove(0).style)
        }
        _ => Ok(CharacterStyleOverride::default()),
    }
}

/// `op[key]` as a style patch; missing or null is `{}`.
fn style_patch(op: Op<'_>, key: &str) -> R<CharacterStyleOverride> {
    let style = match field(op, key) {
        None | Some(Json::Null) => Json::Obj(Vec::new()),
        Some(value) => value.clone(),
    };
    as_run_style(key, style)
}

/// `op[key]` as a link target or null.
fn link_arg(op: Op<'_>, key: &str) -> R<Option<HyperlinkTarget>> {
    let link = match field(op, key) {
        None | Some(Json::Null) => return Ok(None),
        Some(value) => value.clone(),
    };
    let style = as_run_style(key, Json::Obj(vec![(UTF16("hyperlink"), link)]))?;
    Ok(style.hyperlink.value().cloned().flatten())
}

fn runs_out(runs: Vec<StyleRun>) -> String {
    enc_patch(&NodePatch(vec![NodeField::Styleruns(Slot::Value(runs))]))
}

fn link_out(link: &HyperlinkTarget) -> String {
    format!(
        "{{\"type\":\"{}\",\"value\":{}}}",
        link.type_.as_str(),
        enc_js(&link.value)
    )
}

fn span_out(span: &Span) -> String {
    format!(
        "{{\"start\":{},\"end\":{},\"link\":{}}}",
        enc_num(span.start),
        enc_num(span.end),
        link_out(&span.link)
    )
}

/// `link` of `getTextHyperlink` and `hyperlinkInRange`.
pub(super) fn range_link_out(link: &RangeLink) -> String {
    match link {
        RangeLink::None => "null".to_owned(),
        RangeLink::Mixed => "\"mixed\"".to_owned(),
        RangeLink::Link(link) => link_out(link),
    }
}

/// One operation of [`OPS`]; it needs no editor.
pub(super) fn op(g: &Graph, name: &str, op: Op<'_>) -> R<String> {
    if name == "collectGraphFontKeys" {
        return Ok(graph_font_keys_out(g, &text_list(op, "ids")?));
    }
    if name == "formatListNumber" {
        let ordinal = num(op, "ordinal")?;
        let format = text(op, "format")?;
        if ordinal > LIST_LIMIT {
            return Err(invalid("\"ordinal\" is above 100000"));
        }
        let format = ListNumberFormat::from_name(&String::from_utf16_lossy(&format.0));
        return Ok(enc_str(&format_list_number(ordinal, format)));
    }
    let node = node_of(g, op)?;
    let length = text_len(&node);
    let out = match name {
        "characterStyles" => {
            let start = index(op, "start", length)?;
            let end = index(op, "end", length)?;
            if end < start {
                return Err(invalid("\"end\" must not be before \"start\""));
            }
            let styles = character_styles(&node, start, end);
            runs_out(
                styles
                    .into_iter()
                    .map(|style| StyleRun {
                        start: 0.0,
                        length: 0.0,
                        style,
                    })
                    .collect(),
            )
        }
        "insertedStyleAt" => {
            let start = index(op, "start", length)?;
            let source = match String::from_utf16_lossy(&text(op, "useStyle")?.0).as_str() {
                "BEFORE" => super::InsertStyleSource::Before,
                "AFTER" => super::InsertStyleSource::After,
                _ => return Err(invalid("\"useStyle\" must be BEFORE or AFTER")),
            };
            let runs: &[StyleRun] = node.style_runs.value().map_or(&[], Vec::as_slice);
            let style = super::inserted_style_at(runs, length, start, source);
            runs_out(vec![StyleRun {
                start: 0.0,
                length: 0.0,
                style,
            }])
        }
        "insertRunsWithStyle" => {
            let pos = index(op, "pos", length)?;
            let count = index(op, "length", COUNT_LIMIT)?;
            let style = style_patch(op, "style")?;
            let runs: &[StyleRun] = node.style_runs.value().map_or(&[], Vec::as_slice);
            runs_out(super::insert_runs_with_style(runs, pos, count, &style))
        }
        "adjustRunsForDelete" => {
            let start = index(op, "start", length)?;
            let count = index(op, "length", COUNT_LIMIT)?;
            let runs: &[StyleRun] = node.style_runs.value().map_or(&[], Vec::as_slice);
            runs_out(super::adjust_runs_for_delete(runs, start, count))
        }
        "runsAfterTyping" => {
            let start = index(op, "start", length)?;
            let end = index(op, "end", length)?;
            let typed = index(op, "typedLength", COUNT_LIMIT)?;
            let runs: &[StyleRun] = node.style_runs.value().map_or(&[], Vec::as_slice);
            runs_out(super::runs_after_typing(runs, length, start, end, typed))
        }
        "applyStyleToRange"
        | "removeStyleFromRange"
        | "toggleBoldInRange"
        | "toggleItalicInRange"
        | "toggleUnderlineInRange" => {
            use super::runs;
            let start = index(op, "start", length)?;
            let end = index(op, "end", length)?;
            let runs_now: &[StyleRun] = node.style_runs.value().map_or(&[], Vec::as_slice);
            let units = length as usize;
            let weight = node.font_weight.value().copied().unwrap_or(f64::NAN);
            let italic = node.italic.value().copied().unwrap_or(false);
            runs_out(match name {
                "applyStyleToRange" => {
                    let patch = style_patch(op, "patch")?;
                    runs::apply_style_to_range(runs_now, start, end, &patch, units)
                }
                "removeStyleFromRange" => {
                    let keys: Vec<String> =
                        text_list(op, "keys")?.iter().map(String::clone).collect();
                    let keys: Vec<&str> = keys.iter().map(String::as_str).collect();
                    runs::remove_style_from_range(runs_now, start, end, &keys, units)
                }
                "toggleBoldInRange" => {
                    runs::toggle_bold_in_range(runs_now, start, end, weight, units)
                }
                "toggleItalicInRange" => {
                    runs::toggle_italic_in_range(runs_now, start, end, italic, units)
                }
                _ => runs::toggle_decoration_in_range(
                    runs_now,
                    start,
                    end,
                    scene_graph::types::TextDecoration::Underline,
                    node.text_decoration.value().copied(),
                    units,
                ),
            })
        }
        "mixedTextStyleKeys" => {
            let start = optional_num(op, "start")?.unwrap_or(0.0);
            let end = optional_num(op, "end")?.unwrap_or(length);
            let keys = mixed_text_style_keys(&node, start, end);
            let quoted: Vec<String> = keys.iter().map(|k| format!("\"{k}\"")).collect();
            format!("[{}]", quoted.join(","))
        }
        "textStyleChanges" => {
            let changes = node_fields(op, "changes")?;
            for key in changes.keys() {
                if !TEXT_STYLE_KEYS.contains(&key) && key != "textStyleId" && key != "fillStyleId" {
                    return Err(invalid(format!(
                        "\"changes\" may hold text styles only, not {key}"
                    )));
                }
            }
            enc_patch(&text_style_changes(&node, &changes))
        }
        "styleRunsWithPatch" => {
            let start = num(op, "start")?;
            let end = index(op, "end", length)?;
            let patch = style_patch(op, "patch")?;
            if start.fract() != 0.0 || start.is_nan() || start < 0.0 || start > end {
                return Err(invalid(
                    "\"start\" must be a whole number from 0 to \"end\"",
                ));
            }
            runs_out(style_runs_with_patch(&node, start, end, &patch))
        }
        "styleRunsWithHyperlink" => {
            let start = num(op, "start")?;
            let end = num(op, "end")?;
            let link = link_arg(op, "link")?;
            let underline = matches!(field(op, "underline"), Some(Json::Bool(true)));
            runs_out(style_runs_with_hyperlink(
                &node, start, end, link, underline,
            ))
        }
        "collectNodeFontFaces" => node_font_faces_out(&node),
        "textListItems" => {
            let mut node = node;
            if let Field::Value(paragraphs) = &mut node.text_paragraphs {
                for paragraph in paragraphs.iter_mut() {
                    if paragraph.indentation > LIST_LIMIT {
                        paragraph.indentation = LIST_LIMIT;
                    }
                }
            }
            list_items_out(&node)?
        }
        "hyperlinkSpans" => {
            let spans: Vec<String> = hyperlink_spans(&node).iter().map(span_out).collect();
            format!("[{}]", spans.join(","))
        }
        "hyperlinkSpanAt" => {
            let at = num(op, "index")?;
            hyperlink_span_at(&node, at).map_or_else(|| "null".to_owned(), |s| span_out(&s))
        }
        _ => {
            let start = num(op, "start")?;
            let end = num(op, "end")?;
            range_link_out(&hyperlink_in_range(&node, start, end))
        }
    };
    Ok(out)
}
