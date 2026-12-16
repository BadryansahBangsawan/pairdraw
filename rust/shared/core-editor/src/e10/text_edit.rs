//! The text tool bodies added for milestone 3 (`tools/modify/text.ts`): `set_text`,
//! `set_text_resize`, and the shared helpers (`editNode`, `textRangeError`, `textNodeFor`).

use js_value::JsValue;
use scene_graph::scene::Graph;
use scene_graph::types::{
    CharacterStyleOverride, JsString, NodeField, NodePatch, SceneNode, Slot, StyleRun,
    TextParagraphStyle,
};

use super::args;
use super::host::Host;
use super::json::not_found;
use super::text::{edit_text_node, text_str};
use crate::e8::value::{self, V, obj, s, units};
use crate::{R, assert_node_editable, kind};

/// `PairdrawAPI`'s `editNode` (`pairdraw-api/nodes.ts:20`): `updateNode` + `recordInstanceOverride`
/// of the fields that changed, with no auto-resize or style detachment.
pub(super) fn pairdraw_edit(host: &mut Host<'_>, node_id: &JsString, patch: NodePatch) -> R<()> {
    assert_node_editable(host.g, node_id)?;
    let before = host.g.node(node_id).cloned();
    let mut changed: Vec<JsString> = Vec::new();
    for field in &patch.0 {
        let name = field.name();
        let single = value::from_patch(&NodePatch(vec![field.clone()]));
        let after = single.get(name);
        let same = before
            .as_ref()
            .is_some_and(|node| value::node_field(node, name).same(&after));
        if !same {
            changed.push(JsString::from(name));
        }
    }
    host.g.update_node(node_id, patch)?;
    host.g.record_instance_override(node_id, &changed)?;
    Ok(())
}

/// `edit_text_patch`: a typed patch through `edit_text_node`.
pub(super) fn edit_text_patch(g: &mut Graph, id: &JsString, patch: NodePatch) -> R<()> {
    let fields = value::from_patch(&patch);
    let V::Obj(entries) = fields else {
        return Ok(());
    };
    edit_text_node(g, id, entries)
}

/// `textNodeFor(figma, id)` (`tools/modify/text.ts:306`).
pub(super) fn text_node_for(host: &mut Host<'_>, id: &JsString) -> R<Result<JsString, V>> {
    let Some(node_id) = host.node_by_id(id)? else {
        return Ok(Err(not_found(id)));
    };
    let node_type = host.g.node(&node_id).map(kind);
    if node_type != Some("TEXT") {
        return Ok(Err(obj(vec![(
            "error",
            s(&format!("Node \"{}\" is not a TEXT node", text_str(&id.0))),
        )])));
    }
    Ok(Ok(node_id))
}

/// `textRangeError(text, start, end)` (`tools/text-range.ts`).
pub(super) fn text_range_error(text: &[u16], start: f64, end: f64) -> Option<String> {
    let number = |n: f64| js_json::number_to_string(n);
    if !(start.is_finite() && start.fract() == 0.0) || !(end.is_finite() && end.fract() == 0.0) {
        return Some(format!(
            "start and end must be whole UTF-16 indices (got {} and {})",
            number(start),
            number(end)
        ));
    }
    if start < 0.0 {
        return Some("start must not be negative".to_owned());
    }
    if start >= end {
        return Some("start must be before end".to_owned());
    }
    if end > text.len() as f64 {
        return Some(format!(
            "end {} is past the text's {} characters",
            number(end),
            text.len()
        ));
    }
    let lossy = String::from_utf16_lossy(text);
    let length = text.len();
    for (label, index) in [("start", start as usize), ("end", end as usize)] {
        if index == 0 || index == length {
            continue;
        }
        if core_text::graphemes::next_grapheme_boundary(&lossy, index - 1) == index {
            continue;
        }
        let before = core_text::graphemes::previous_grapheme_boundary(&lossy, index);
        let after = core_text::graphemes::next_grapheme_boundary(&lossy, index - 1);
        return Some(format!(
            "{label} {index} is inside the character from {before} to {after}; use {before} or {after}"
        ));
    }
    None
}

/// `assertTextRange(method, node, start, end)` (`figma-api/text/style.ts:157`), as the message
/// its `Error` carries.
pub(super) fn assert_text_range(
    method: &str,
    node: &SceneNode,
    start: f64,
    end: f64,
) -> Result<(), String> {
    if start < 0.0 {
        return Err(format!(
            "in {method}: Property \"start\" failed validation: Number must be greater than or equal to 0"
        ));
    }
    let length = node.text.value().map_or(0, |text| text.0.len()) as f64;
    if end <= start {
        return Err(format!(
            "in {method}: Empty range selected. 'end' must be greater than 'start'"
        ));
    }
    if start >= length || end > length {
        return Err(format!(
            "in {method}: Range outside of available characters. 'start' must be less than node.characters.length and 'end' must be less than or equal to node.characters.length"
        ));
    }
    Ok(())
}

fn get_style_at(runs: &[StyleRun], index: f64) -> CharacterStyleOverride {
    for run in runs {
        if index >= run.start && index < run.start + run.length {
            return run.style.clone();
        }
    }
    CharacterStyleOverride::default()
}

/// `styleRunsForCharacters(node, characters)` (`figma-api/text/index.ts:110`).
pub(super) fn style_runs_for_characters(node: &SceneNode, characters_len: f64) -> Vec<StyleRun> {
    let own_length = node.text.value().map_or(0.0, |t| t.0.len() as f64);
    let runs = node.style_runs.value().map_or(&[][..], Vec::as_slice);
    let first = if own_length > 0.0 {
        get_style_at(runs, 0.0)
    } else {
        CharacterStyleOverride::default()
    };
    if characters_len == 0.0 || first == CharacterStyleOverride::default() {
        return Vec::new();
    }
    vec![StyleRun {
        start: 0.0,
        length: characters_len,
        style: first,
    }]
}

/// `paragraphStylesForCharacters(node, text)` (`figma-api/text/index.ts:334`).
pub(super) fn paragraph_styles_for_characters(
    node: &SceneNode,
    text: &[u16],
) -> Vec<TextParagraphStyle> {
    let paragraphs = node.text_paragraphs.value().map_or(&[][..], Vec::as_slice);
    if paragraphs.is_empty() {
        return Vec::new();
    }
    let first = scene_graph::scene::extra::paragraph_style_at(paragraphs, 0).clone();
    let count = 1 + text
        .iter()
        .filter(|unit| **unit == u16::from(b'\n'))
        .count();
    let styled = vec![first; count];
    scene_graph::text_paragraphs::trim_paragraph_styles(&styled, count)
}

/// `String.prototype.trim` (`generatedFrameKind(...).namedByText` checks the type).
fn js_trim(text: &str) -> &str {
    text.trim_matches(|c: char| {
        c.is_whitespace()
            || matches!(
                c,
                '\u{0009}'
                    | '\u{000A}'
                    | '\u{000B}'
                    | '\u{000C}'
                    | '\u{000D}'
                    | '\u{0020}'
                    | '\u{00A0}'
                    | '\u{1680}'
                    | '\u{2000}'
                    ..='\u{200A}'
                        | '\u{2028}'
                        | '\u{2029}'
                        | '\u{202F}'
                        | '\u{205F}'
                        | '\u{3000}'
                        | '\u{FEFF}'
            )
    })
}

/// `textLayerName(type, text)` (`scene-graph/src/node-defaults.ts:71`).
fn text_layer_name(node_type: &str, text: &str) -> String {
    let normalized = text.replace("\r\n", "\n").replace('\r', "\n");
    let lines: Vec<&str> = normalized
        .split('\n')
        .map(js_trim)
        .filter(|line| !line.is_empty())
        .collect();
    if !lines.is_empty() {
        return lines.join(" ");
    }
    let words = node_type.to_lowercase().replace('_', " ");
    let mut chars = words.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => "Text".to_owned(),
    }
}

fn is_generated_frame(node: &SceneNode) -> bool {
    matches!(kind(node), "SHAPE_WITH_TEXT" | "STICKY" | "CONNECTOR")
}

fn named_by_text(frame: &SceneNode) -> bool {
    matches!(kind(frame), "SHAPE_WITH_TEXT" | "STICKY")
}

/// `renameTextLayer(graph, nodeId, text)` (`editor/text/name.ts:63`).
pub(super) fn rename_text_layer(g: &mut Graph, id: &JsString, text: &str) {
    let Some(node) = g.node(id).cloned() else {
        return;
    };
    let layer = if let Some(Some(parent)) = node.parent_id.value() {
        let owner = g
            .closest(parent, &mut |_, candidate| {
                Ok(is_generated_frame(candidate))
            })
            .ok()
            .flatten()
            .and_then(|owner_id| g.node(&owner_id).cloned());
        match owner {
            Some(frame) => {
                if !named_by_text(&frame) {
                    return;
                }
                if g.generated_frame_text(&frame).as_ref() != node.id.value() {
                    return;
                }
                frame
            }
            None => {
                if kind(&node) == "TEXT" {
                    node
                } else {
                    return;
                }
            }
        }
    } else if kind(&node) == "TEXT" {
        node
    } else {
        return;
    };
    if layer.auto_rename.value() != Some(&true) {
        return;
    }
    let name = text_layer_name(kind(&layer), text);
    if layer
        .name
        .value()
        .is_some_and(|current| current.0 == units(&name))
    {
        return;
    }
    let Some(layer_id) = layer.id.value().cloned() else {
        return;
    };
    let patch = NodePatch(vec![NodeField::Name(Slot::Value(JsString(units(&name))))]);
    let _ = g.update_node(&layer_id, patch);
}

/// `updateNode(this, internals, { styleRuns: styleRunsWithPatch(node, start, end, patch) })`:
/// the range setters' edit through the proxy's `editNode`.
pub(super) fn apply_range_style(
    host: &mut Host<'_>,
    node_id: &JsString,
    start: f64,
    end: f64,
    patch: &CharacterStyleOverride,
) -> R<()> {
    let Some(node) = host.g.node(node_id).cloned() else {
        return Err(format!(
            "Error: Node {} has been removed",
            text_str(&node_id.0)
        ));
    };
    let runs = crate::e6::style_runs_with_patch(&node, start, end, patch);
    edit_text_patch(
        host.g,
        node_id,
        NodePatch(vec![NodeField::Styleruns(Slot::Value(runs))]),
    )
}

/// `set_text` (`tools/modify/text.ts:77`).
pub fn set_text(host: &mut Host<'_>, input: &JsValue) -> R<V> {
    let id = JsString(args::text(input, "id").unwrap_or_default());
    let Some(node_id) = host.node_by_id(&id)? else {
        return Ok(not_found(&id));
    };
    host.fresh()?;
    let Some(node) = host.g.node(&node_id).cloned() else {
        return Ok(not_found(&id));
    };
    super::font_tools::assert_node_text_fonts(host.script, "set_characters", &node)
        .map_err(|message| format!("Error: {message}"))?;
    let text = args::text(input, "text").unwrap_or_default();
    let length = text.len() as f64;
    let paragraphs = paragraph_styles_for_characters(&node, &text);
    let runs = style_runs_for_characters(&node, length);
    let patch = NodePatch(vec![
        NodeField::Text(Slot::Value(JsString(text.clone()))),
        NodeField::Textparagraphs(Slot::Value(paragraphs)),
        NodeField::Styleruns(Slot::Value(runs)),
    ]);
    edit_text_patch(host.g, &node_id, patch)?;
    rename_text_layer(host.g, &node_id, &text_str(&text));
    Ok(obj(vec![("id", V::Str(id.0)), ("text", V::Str(text))]))
}

/// `set_text_resize` (`tools/modify/text.ts:404`).
pub fn set_text_resize(host: &mut Host<'_>, input: &JsValue) -> R<V> {
    let id = JsString(args::text(input, "id").unwrap_or_default());
    let Some(node_id) = host.node_by_id(&id)? else {
        return Ok(not_found(&id));
    };
    host.fresh()?;
    let Some(node) = host.g.node(&node_id).cloned() else {
        return Ok(not_found(&id));
    };
    super::font_tools::assert_node_text_fonts(host.script, "set_textAutoResize", &node)
        .map_err(|message| format!("Error: {message}"))?;
    let mode = args::text(input, "mode").unwrap_or_default();
    edit_text_node(
        host.g,
        &node_id,
        vec![(units("textAutoResize"), V::Str(mode.clone()))],
    )?;
    Ok(obj(vec![
        ("id", V::Str(id.0)),
        ("textAutoResize", V::Str(mode)),
    ]))
}
