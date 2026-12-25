//! Additional scene-graph exports ported in lane SG2 (`AUD-gaps2.md`, section `scene-graph`
//! group (c)): constants, pure helpers, paragraph-style helpers, and `Graph` readers.

use std::cmp::Ordering;

use icu_collator::Collator;
use indexmap::IndexSet;
use js_value::{JsObject, JsValue};

use super::Graph;
use super::icons::read_icon;
use super::variables::{Fallback, VarValue};
use crate::types::{
    DerivedTextGlyph, Field, InstanceOverrideState, JsString, NodeType, PluginDataEntry, SceneNode,
    Slot, Stroke, TextBoundVariablesEntry, TextLength, TextLengthUnit, TextListType,
    TextParagraphStyle, Vector,
};

// ---------------------------------------------------------------------------------------------
// Constants
// ---------------------------------------------------------------------------------------------

pub const DESIGN_MEMORY_ENFORCEMENTS: [&str; 3] = ["refuse", "warn", "off"];
pub const DESIGN_DECISION_AUTHORS: [&str; 2] = ["person", "agent"];
pub const CONNECTOR_LABEL_FONT_FAMILY: &str = "Inter";
pub const CONNECTOR_LABEL_FONT_WEIGHT: f64 = 500.0;
pub const VARIATION_MAX_COUNT: usize = 8;
pub const VARIATION_LABEL_MAX_LENGTH: usize = 40;
pub const VARIATION_MAX_LAYERS: usize = 10_000;
pub const SRGB_SYNTAX_MODES: [&str; 3] = ["rgb", "hsl", "hwb"];
pub const GENERIC_FONT_FAMILIES_SANS_SERIF: [&str; 1] = ["Inter"];
pub const GENERIC_FONT_FAMILIES_SERIF: [&str; 6] = [
    "Georgia",
    "Times New Roman",
    "Times",
    "DejaVu Serif",
    "Liberation Serif",
    "Noto Serif",
];
pub const GENERIC_FONT_FAMILIES_MONOSPACE: [&str; 8] = [
    "Menlo",
    "SF Mono",
    "Consolas",
    "Courier New",
    "DejaVu Sans Mono",
    "Liberation Mono",
    "Noto Sans Mono",
    "Ubuntu Mono",
];
pub const PAINT_FIELDS: [&str; 5] = ["fills", "strokes", "effects", "opacity", "blendMode"];
pub const SIZE_FIELDS: [&str; 2] = ["width", "height"];
pub const AUTO_LAYOUT_FIELDS: [&str; 19] = [
    "layoutMode",
    "layoutDirection",
    "layoutWrap",
    "primaryAxisAlign",
    "counterAxisAlign",
    "counterAxisAlignContent",
    "primaryAxisSizing",
    "counterAxisSizing",
    "itemSpacing",
    "counterAxisSpacing",
    "paddingTop",
    "paddingRight",
    "paddingBottom",
    "paddingLeft",
    "strokesIncludedInLayout",
    "gridTemplateColumns",
    "gridTemplateRows",
    "gridColumnGap",
    "gridRowGap",
];
pub const SHAPE_WITH_TEXT_LABEL_TEXT_AUTO_RESIZE: &str = "HEIGHT";
pub const SHAPE_WITH_TEXT_LABEL_ALIGN_SELF: &str = "STRETCH";
pub const FITTED_CONTAINER_TYPES: [NodeType; 2] = [NodeType::Group, NodeType::BooleanOperation];
pub const POINT_COUNT_MIN: f64 = 3.0;
pub const POINT_COUNT_MAX: f64 = 60.0;
pub const STYLE_LINK_FIELDS: [&str; 5] = [
    "fillStyleId",
    "strokeStyleId",
    "textStyleId",
    "effectStyleId",
    "gridStyleId",
];
pub const FIGMA_DEV_STATUSES: [&str; 2] = ["READY_FOR_DEV", "COMPLETED"];
pub const FIGMA_STATUS_STATE_IDS: [(&str, &str); 2] = [
    ("READY_FOR_DEV", "ready-for-dev"),
    ("COMPLETED", "completed"),
];
pub const EXPORT_FORMAT_IDS: [&str; 8] =
    ["png", "jpg", "webp", "svg", "pdf", "html", "pptx", "drawio"];
pub const DEFAULT_GRADIENT_TRANSFORM: [f64; 6] = [0.0, 1.0, 0.0, -1.0, 0.0, 1.0];
pub const TEXT_CONTENT_VARIABLE_TYPES: [&str; 2] = ["STRING", "FLOAT"];
pub const VISIBILITY_VARIABLE_TYPES: [&str; 2] = ["BOOLEAN", "STRING"];

pub const SHAPE_WITH_TEXT_TYPES: [&str; 30] = [
    "SQUARE",
    "ELLIPSE",
    "DIAMOND",
    "TRIANGLE_UP",
    "TRIANGLE_DOWN",
    "ROUNDED_RECTANGLE",
    "PARALLELOGRAM_RIGHT",
    "PARALLELOGRAM_LEFT",
    "ENG_DATABASE",
    "ENG_QUEUE",
    "ENG_FILE",
    "ENG_FOLDER",
    "TRAPEZOID",
    "PREDEFINED_PROCESS",
    "SHIELD",
    "DOCUMENT_SINGLE",
    "DOCUMENT_MULTIPLE",
    "MANUAL_INPUT",
    "HEXAGON",
    "CHEVRON",
    "PENTAGON",
    "OCTAGON",
    "STAR",
    "PLUS",
    "ARROW_LEFT",
    "ARROW_RIGHT",
    "SUMMING_JUNCTION",
    "OR",
    "SPEECH_BUBBLE",
    "INTERNAL_STORAGE",
];

/// `PAIRDRAW_PLUGIN_DATA` keys whose `role !== 'content'` (`fields.ts:297`).
const NOT_CONTENT_KEYS: [&str; 21] = [
    "textDirection",
    "layoutDirection",
    "primaryAxisAlign",
    "nodeType",
    "boundVariables",
    "exportSettings",
    "replacedLayers",
    "textPathBox",
    "librarySource",
    "clipboardOrigin",
    "documentId",
    "enabledLibraries",
    "sourceLibraryPublication",
    "penImports",
    "comments",
    "statuses",
    "tokenSources",
    "designMemory",
    "figCompression",
    "status",
    "token",
];
const NOT_CONTENT_EXTRA_KEYS: [&str; 5] = [
    "modeConditions",
    "modeAttribute",
    "meshFills",
    "variationSet",
    "variationStandIn",
];

// ---------------------------------------------------------------------------------------------
// Copy helpers (`copy.ts`)
// ---------------------------------------------------------------------------------------------

pub fn copy_stroke(stroke: &Stroke) -> Stroke {
    stroke.clone()
}

pub fn copy_strokes(strokes: &[Stroke]) -> Vec<Stroke> {
    strokes.to_vec()
}

pub fn copy_derived_glyphs(glyphs: &[DerivedTextGlyph]) -> Vec<DerivedTextGlyph> {
    glyphs.to_vec()
}

// ---------------------------------------------------------------------------------------------
// Simple predicates & lookups
// ---------------------------------------------------------------------------------------------

/// `isShapeWithTextType(value)` (`shape-with-text/kinds.ts:43`).
pub fn is_shape_with_text_type(value: &str) -> bool {
    SHAPE_WITH_TEXT_TYPES.contains(&value)
}

/// `figmaDevStatusOf(stateId)` (`statuses/workflow.ts:98`).
pub fn figma_dev_status_of(state_id: &str) -> Option<&'static str> {
    match state_id {
        "ready-for-dev" => Some("READY_FOR_DEV"),
        "completed" => Some("COMPLETED"),
        _ => None,
    }
}

/// `percentLength(value)` (`text/lengths.ts:32`).
pub fn percent_length(value: f64) -> TextLength {
    TextLength {
        unit: TextLengthUnit::Percent,
        value,
    }
}

/// `isUnsupportedVariableValue(value)` (`variables/value.ts:10`).
pub fn is_unsupported_variable_value(value: Option<&VarValue>) -> bool {
    matches!(value, Some(VarValue::Unsupported { .. }))
}

/// `isUnsupportedVariableValue(value)` on the untyped value a driver op receives
/// (`variables/value.ts:10`).
///
/// The TS check is `typeof value === 'object' && 'expression' in value && value.expression ===
/// 'UNSUPPORTED'`: a property test, so an object whose other fields are missing or renamed still
/// counts. `null` is refused before this check, because TS's `in` throws on it.
pub fn is_unsupported_js_value(value: &JsValue) -> bool {
    let JsValue::Object(object) = value else {
        return false;
    };
    matches!(
        object.get("expression"),
        Some(JsValue::String(units)) if units.iter().copied().eq("UNSUPPORTED".encode_utf16())
    )
}

// ---------------------------------------------------------------------------------------------
// Generated frames (`generated/index.ts`)
// ---------------------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GeneratedFrameKindName {
    ShapeWithText,
    Sticky,
    Connector,
}

/// `generatedFrameKind(node)` (`generated/index.ts:31`).
pub fn generated_frame_kind(node_type: NodeType) -> Option<GeneratedFrameKindName> {
    match node_type {
        NodeType::ShapeWithText => Some(GeneratedFrameKindName::ShapeWithText),
        NodeType::Sticky => Some(GeneratedFrameKindName::Sticky),
        NodeType::Connector => Some(GeneratedFrameKindName::Connector),
        _ => None,
    }
}

/// `layerResizes(node)` (`generated/index.ts:70`).
pub fn layer_resizes(node_type: NodeType) -> bool {
    !matches!(node_type, NodeType::Sticky | NodeType::Connector)
}

// ---------------------------------------------------------------------------------------------
// Behaviours (`behaviours/model.ts`)
// ---------------------------------------------------------------------------------------------

/// `partBinding(behaviour, partId)` (`behaviours/model.ts:36`).
pub fn part_binding(behaviour: &JsValue, part_id: &str) -> Option<JsValue> {
    let JsValue::Object(obj) = behaviour else {
        return None;
    };
    let Some(JsValue::Object(parts)) = obj.get("parts") else {
        return None;
    };
    parts.get(part_id).cloned()
}

/// `textBinding(behaviour, valueId)` (`behaviours/model.ts:41`).
pub fn text_binding(behaviour: &JsValue, value_id: &str) -> Option<JsValue> {
    let JsValue::Object(obj) = behaviour else {
        return None;
    };
    let Some(JsValue::Object(texts)) = obj.get("texts") else {
        return None;
    };
    let Some(JsValue::Object(binding)) = texts.get(value_id) else {
        return None;
    };
    binding.get("propertyId").cloned()
}

/// `renameBehaviourProperties(behaviour, rename)` (`behaviours/model.ts:168`).
pub fn rename_behaviour_properties(
    behaviour: &JsValue,
    mut rename: impl FnMut(&str) -> String,
) -> Option<JsValue> {
    let JsValue::Object(obj) = behaviour else {
        return None;
    };
    let mut out = obj.clone();
    if let Some(JsValue::Object(booleans)) = obj.get("booleans") {
        let mut next = JsObject::new();
        for (k, v) in booleans.iter() {
            if let JsValue::Object(b) = v {
                let mut nb = b.clone();
                if let Some(JsValue::String(pid)) = b.get("propertyId") {
                    let renamed = rename(&String::from_utf16_lossy(pid));
                    nb.insert(
                        "propertyId",
                        JsValue::String(renamed.encode_utf16().collect()),
                    );
                }
                next.insert(k, JsValue::Object(nb));
            }
        }
        out.insert("booleans", JsValue::Object(next));
    }
    if let Some(JsValue::Object(texts)) = obj.get("texts") {
        let mut next = JsObject::new();
        for (k, v) in texts.iter() {
            if let JsValue::Object(t) = v {
                let mut nt = JsObject::new();
                if let Some(JsValue::String(pid)) = t.get("propertyId") {
                    let renamed = rename(&String::from_utf16_lossy(pid));
                    nt.insert(
                        "propertyId",
                        JsValue::String(renamed.encode_utf16().collect()),
                    );
                }
                next.insert(k, JsValue::Object(nt));
            }
        }
        out.insert("texts", JsValue::Object(next));
    }
    if let Some(JsValue::Object(parts)) = obj.get("parts") {
        let mut next = JsObject::new();
        for (k, v) in parts.iter() {
            if let JsValue::String(pid) = v {
                let renamed = rename(&String::from_utf16_lossy(pid));
                next.insert(k, JsValue::String(renamed.encode_utf16().collect()));
            }
        }
        out.insert("parts", JsValue::Object(next));
    }
    if let Some(JsValue::Object(states)) = obj.get("states") {
        let mut ns = states.clone();
        if let Some(JsValue::String(pid)) = states.get("propertyId") {
            let renamed = rename(&String::from_utf16_lossy(pid));
            ns.insert(
                "propertyId",
                JsValue::String(renamed.encode_utf16().collect()),
            );
        }
        out.insert("states", JsValue::Object(ns));
    }
    Some(JsValue::Object(out))
}

// ---------------------------------------------------------------------------------------------
// Comments (`comments/threads.ts`)
// ---------------------------------------------------------------------------------------------

/// `editCommentThread(threads, id, now, edit)` (`comments/threads.ts:125`).
pub fn edit_comment_thread(
    threads: &[JsValue],
    id: &str,
    now: &str,
    mut edit: impl FnMut(&JsValue) -> JsValue,
) -> Vec<JsValue> {
    let id_u16: Vec<u16> = id.encode_utf16().collect();
    let now_val = JsValue::String(now.encode_utf16().collect());
    threads
        .iter()
        .map(|thread| {
            let matches = matches!(
                thread,
                JsValue::Object(obj)
                    if matches!(obj.get("id"), Some(JsValue::String(s)) if *s == id_u16)
            );
            if !matches {
                return thread.clone();
            }
            let edited = edit(thread);
            if let JsValue::Object(mut obj) = edited {
                obj.insert("updatedAt", now_val.clone());
                JsValue::Object(obj)
            } else {
                let mut obj = JsObject::new();
                obj.insert("updatedAt", now_val.clone());
                JsValue::Object(obj)
            }
        })
        .collect()
}

// ---------------------------------------------------------------------------------------------
// Design memory (`design-memory/model.ts`)
// ---------------------------------------------------------------------------------------------

fn is_js_space(c: char) -> bool {
    c.is_whitespace() || c == '\u{feff}'
}

fn js_trim(s: &str) -> &str {
    s.trim_matches(is_js_space)
}

/// `normalizeDesignValue(group, value)` (`design-memory/model.ts:74`).
/// `parse_hex` parses a CSS color string and formats it as `#RRGGBB` (`tryParseColor` + `colorToHex`).
pub fn normalize_design_value(
    group: &str,
    value: &JsValue,
    parse_hex: impl Fn(&str) -> Option<String>,
) -> Option<JsValue> {
    if group == "colors" {
        let JsValue::String(units) = value else {
            return None;
        };
        let text = String::from_utf16(units).ok()?;
        return parse_hex(js_trim(&text)).map(|hex| JsValue::String(hex.encode_utf16().collect()));
    }
    if group == "fonts" {
        let JsValue::String(units) = value else {
            return None;
        };
        let text = String::from_utf16(units).ok()?;
        let family = js_trim(&text);
        if family.is_empty() || family.encode_utf16().count() > 100 {
            return None;
        }
        return Some(JsValue::String(family.encode_utf16().collect()));
    }
    let number = match value {
        JsValue::Number(n) => *n,
        JsValue::Null => 0.0,
        JsValue::Bool(b) => {
            if *b {
                1.0
            } else {
                0.0
            }
        }
        JsValue::String(units) => {
            let text = String::from_utf16(units).ok()?;
            let trimmed = js_trim(&text);
            if trimmed.is_empty() {
                0.0
            } else {
                trimmed.parse::<f64>().unwrap_or(f64::NAN)
            }
        }
        _ => f64::NAN,
    };
    if !number.is_finite() {
        return None;
    }
    if number > 0.0 || (number == 0.0 && group != "fontSizes") {
        Some(JsValue::Number(if number == 0.0 { 0.0 } else { number }))
    } else {
        None
    }
}

/// `addDesignDecision(memory, text, author)` (`design-memory/model.ts:122`), taking the decision
/// id as an argument (ADR-024).
pub fn add_design_decision(memory: &JsValue, text: &str, author: &str, id: &str) -> JsValue {
    let trimmed = js_trim(text);
    let sliced: Vec<u16> = trimmed.encode_utf16().take(400).collect();
    let sliced_str = String::from_utf16_lossy(&sliced);
    let final_text = js_trim(&sliced_str);
    if final_text.is_empty() {
        return memory.clone();
    }
    let JsValue::Object(obj) = memory else {
        return memory.clone();
    };
    let Some(JsValue::Array(decisions)) = obj.get("decisions") else {
        return memory.clone();
    };
    if decisions.len() >= 40 {
        return memory.clone();
    }
    let mut next_decisions = decisions.clone();
    let mut entry = JsObject::new();
    entry.insert("id", JsValue::String(id.encode_utf16().collect()));
    entry.insert("text", JsValue::String(final_text.encode_utf16().collect()));
    entry.insert("author", JsValue::String(author.encode_utf16().collect()));
    next_decisions.push(JsValue::Object(entry));
    let mut out = obj.clone();
    out.insert("decisions", JsValue::Array(next_decisions));
    JsValue::Object(out)
}

/// `pinDesignExample(memory, nodeId)` (`design-memory/model.ts:136`).
pub fn pin_design_example(memory: &JsValue, node_id: &str) -> JsValue {
    let JsValue::Object(obj) = memory else {
        return memory.clone();
    };
    let Some(JsValue::Array(examples)) = obj.get("examples") else {
        return memory.clone();
    };
    let id_u16: Vec<u16> = node_id.encode_utf16().collect();
    let exists = examples.iter().any(|ex| {
        matches!(
            ex,
            JsValue::Object(m) if matches!(m.get("nodeId"), Some(JsValue::String(s)) if *s == id_u16)
        )
    });
    if exists || examples.len() >= 12 {
        return memory.clone();
    }
    let mut next_examples = examples.clone();
    let mut entry = JsObject::new();
    entry.insert("nodeId", JsValue::String(id_u16));
    next_examples.push(JsValue::Object(entry));
    let mut out = obj.clone();
    out.insert("examples", JsValue::Array(next_examples));
    JsValue::Object(out)
}

// ---------------------------------------------------------------------------------------------
// Plugin data (`plugin-data/fields.ts`)
// ---------------------------------------------------------------------------------------------

fn locale_cmp(a: &[u16], b: &[u16]) -> Ordering {
    let Ok(collator) = Collator::try_new(Default::default(), Default::default()) else {
        return a.cmp(b);
    };
    collator.compare_utf16(a, b)
}

/// `contentPluginData(entries)` (`plugin-data/fields.ts:304`).
pub fn content_plugin_data(entries: &[PluginDataEntry]) -> Vec<PluginDataEntry> {
    let mut kept: Vec<PluginDataEntry> = entries
        .iter()
        .filter(|entry| {
            let pid = String::from_utf16_lossy(&entry.plugin_id.0);
            if pid != "pairdraw" && pid != "open-pencil" {
                return true;
            }
            let key = String::from_utf16_lossy(&entry.key.0);
            !NOT_CONTENT_KEYS.contains(&key.as_str())
                && !NOT_CONTENT_EXTRA_KEYS.contains(&key.as_str())
        })
        .cloned()
        .collect();
    kept.sort_by(|a, b| {
        locale_cmp(&a.plugin_id.0, &b.plugin_id.0).then_with(|| locale_cmp(&a.key.0, &b.key.0))
    });
    kept
}

// ---------------------------------------------------------------------------------------------
// Shader animation (`shaders/animation.ts`)
// ---------------------------------------------------------------------------------------------

fn component_animates(component: &JsValue, motion: &impl Fn(&str) -> Option<(bool, bool)>) -> bool {
    let JsValue::Object(obj) = component else {
        return false;
    };
    if let Some(JsValue::Object(props)) = obj.get("props") {
        if props.get("animated") == Some(&JsValue::Bool(true)) {
            return true;
        }
        if let Some(JsValue::Number(speed)) = props.get("speed") {
            if *speed != 0.0 {
                return true;
            }
        } else {
            let kind = match obj.get("type") {
                Some(JsValue::String(u)) => String::from_utf16_lossy(u),
                _ => String::new(),
            };
            let moves = match motion(&kind) {
                None => true,
                Some((animates, speed)) => animates || speed,
            };
            if moves {
                return true;
            }
        }
    } else {
        let kind = match obj.get("type") {
            Some(JsValue::String(u)) => String::from_utf16_lossy(u),
            _ => String::new(),
        };
        let moves = match motion(&kind) {
            None => true,
            Some((animates, speed)) => animates || speed,
        };
        if moves {
            return true;
        }
    }
    if let Some(JsValue::Array(children)) = obj.get("children") {
        return children.iter().any(|c| component_animates(c, motion));
    }
    false
}

/// `presetAnimates(preset, motion)` (`shaders/animation.ts:37`).
pub fn preset_animates(preset: &JsValue, motion: impl Fn(&str) -> Option<(bool, bool)>) -> bool {
    let JsValue::Object(obj) = preset else {
        return false;
    };
    let Some(JsValue::Array(components)) = obj.get("components") else {
        return false;
    };
    components.iter().any(|c| component_animates(c, &motion))
}

// ---------------------------------------------------------------------------------------------
// Paragraph styles (`text/paragraphs.ts`)
// ---------------------------------------------------------------------------------------------

pub const MAX_LIST_INDENTATION: f64 = 5.0;

pub fn plain_paragraph() -> TextParagraphStyle {
    TextParagraphStyle {
        indentation: 0.0,
        list_spacing: Field::Absent,
        list_type: TextListType::None,
        paragraph_indent: Field::Absent,
        paragraph_spacing: Field::Absent,
    }
}

fn paragraph_count_u16(units: &[u16]) -> usize {
    units.iter().filter(|&&c| c == u16::from(b'\n')).count() + 1
}

/// `paragraphIndexAt(text, index)` (`text/paragraphs.ts:36`), on UTF-16 code units.
pub fn paragraph_index_at(text: &[u16], index: f64) -> usize {
    let end = if index.is_nan() || index <= 0.0 {
        0
    } else {
        (index.min(text.len() as f64).ceil()) as usize
    };
    text[..end]
        .iter()
        .filter(|&&c| c == u16::from(b'\n'))
        .count()
}

pub fn paragraph_style_at(
    paragraphs: &[TextParagraphStyle],
    paragraph: usize,
) -> TextParagraphStyle {
    paragraphs
        .get(paragraph)
        .cloned()
        .unwrap_or_else(plain_paragraph)
}

fn has_paragraph_spacing(style: &TextParagraphStyle) -> bool {
    style.list_spacing.value().is_some()
        || style.paragraph_spacing.value().is_some()
        || style.paragraph_indent.value().is_some()
}

fn trim_paragraph_styles(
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

/// `withParagraphSpacing(style, field, value)` (`text/paragraphs.ts:73`).
pub fn with_paragraph_spacing(
    style: &TextParagraphStyle,
    field: &str,
    value: Option<f64>,
) -> TextParagraphStyle {
    let mut out = style.clone();
    let v = match value {
        Some(x) => Field::Value(x),
        None => Field::Absent,
    };
    match field {
        "listSpacing" => out.list_spacing = v,
        "paragraphSpacing" => out.paragraph_spacing = v,
        "paragraphIndent" => out.paragraph_indent = v,
        _ => {}
    }
    out
}

pub fn paragraph_spacing_at(node: &SceneNode, paragraph: f64, field: &str) -> f64 {
    let paragraphs = node.text_paragraphs.value().map_or(&[][..], Vec::as_slice);
    let style = if paragraph.is_finite() && paragraph >= 0.0 && paragraph.fract() == 0.0 {
        paragraph_style_at(paragraphs, paragraph as usize)
    } else {
        plain_paragraph()
    };
    match field {
        "listSpacing" => style
            .list_spacing
            .value()
            .copied()
            .unwrap_or_else(|| node.list_spacing.value().copied().unwrap_or(0.0)),
        "paragraphSpacing" => style
            .paragraph_spacing
            .value()
            .copied()
            .unwrap_or_else(|| node.paragraph_spacing.value().copied().unwrap_or(0.0)),
        "paragraphIndent" => style
            .paragraph_indent
            .value()
            .copied()
            .unwrap_or_else(|| node.paragraph_indent.value().copied().unwrap_or(0.0)),
        _ => 0.0,
    }
}

/// `sharedParagraphSpacing(node, field, first, last)` (`text/paragraphs.ts:83`).
pub fn shared_paragraph_spacing(
    node: &SceneNode,
    field: &str,
    first: Option<f64>,
    last: Option<f64>,
) -> Option<f64> {
    let first = first.unwrap_or(0.0);
    let text_units = node.text.value().map_or(&[][..], |s| s.0.as_slice());
    let last = last.unwrap_or_else(|| (paragraph_count_u16(text_units) as f64) - 1.0);
    let value = paragraph_spacing_at(node, first, field);
    let mut idx = first + 1.0;
    while idx <= last {
        if paragraph_spacing_at(node, idx, field) != value {
            return None;
        }
        let next = idx + 1.0;
        if next == idx {
            break;
        }
        idx = next;
    }
    Some(value)
}

/// `paragraphStylesWithoutSpacing(paragraphs, field)` (`text/paragraphs.ts:97`).
pub fn paragraph_styles_without_spacing(
    paragraphs: &[TextParagraphStyle],
    field: &str,
) -> Vec<TextParagraphStyle> {
    let mapped: Vec<TextParagraphStyle> = paragraphs
        .iter()
        .map(|s| with_paragraph_spacing(s, field, None))
        .collect();
    trim_paragraph_styles(&mapped, paragraphs.len())
}

/// `paragraphStylesAfterEdit(paragraphs, text, start, end, inserted)` (`text/paragraphs.ts:141`).
pub fn paragraph_styles_after_edit(
    paragraphs: &[TextParagraphStyle],
    text: &[u16],
    start: f64,
    end: f64,
    inserted: &[u16],
) -> Vec<TextParagraphStyle> {
    if paragraphs.is_empty() {
        return Vec::new();
    }
    let first = paragraph_index_at(text, start);
    let last = paragraph_index_at(text, end);
    let style = paragraph_style_at(paragraphs, first);
    let added = paragraph_count_u16(inserted) - 1;
    let mut next =
        Vec::with_capacity(first + added + 1 + paragraphs.len().saturating_sub(last + 1));
    for idx in 0..first {
        next.push(paragraph_style_at(paragraphs, idx));
    }
    for _ in 0..=added {
        next.push(style.clone());
    }
    if last + 1 < paragraphs.len() {
        next.extend_from_slice(&paragraphs[last + 1..]);
    }
    let total = (paragraph_count_u16(text) as isize - (last as isize - first as isize)
        + added as isize)
        .max(0) as usize;
    trim_paragraph_styles(&next, total)
}

/// `paragraphStylesInRange(paragraphs, text, start, end, change)` (`text/paragraphs.ts:165`).
pub fn paragraph_styles_in_range(
    paragraphs: &[TextParagraphStyle],
    text: &[u16],
    start: f64,
    end: f64,
    mut change: impl FnMut(&TextParagraphStyle) -> TextParagraphStyle,
) -> Vec<TextParagraphStyle> {
    let count = paragraph_count_u16(text);
    let first = paragraph_index_at(text, start);
    let last = if end > start {
        paragraph_index_at(text, end - 1.0)
    } else {
        first
    };
    let next: Vec<TextParagraphStyle> = (0..count)
        .map(|idx| {
            let style = paragraph_style_at(paragraphs, idx);
            if idx >= first && idx <= last {
                change(&style)
            } else {
                style
            }
        })
        .collect();
    trim_paragraph_styles(&next, count)
}

fn js_round(v: f64) -> f64 {
    if v.is_nan() || v.is_infinite() {
        return v;
    }
    (v + 0.5).floor()
}

fn clamp_list_indentation(indentation: f64) -> f64 {
    let r = js_round(indentation);
    if r.is_nan() {
        return f64::NAN;
    }
    r.clamp(1.0, MAX_LIST_INDENTATION)
}

/// `withListType(style, listType)` (`text/paragraphs.ts:188`).
pub fn with_list_type(style: &TextParagraphStyle, list_type: TextListType) -> TextParagraphStyle {
    let mut out = style.clone();
    out.list_type = list_type;
    out.indentation = if list_type == TextListType::None {
        0.0
    } else {
        clamp_list_indentation(style.indentation)
    };
    out
}

/// `withIndentation(style, indentation)` (`text/paragraphs.ts:197`).
pub fn with_indentation(style: &TextParagraphStyle, indentation: f64) -> TextParagraphStyle {
    let mut out = style.clone();
    out.indentation = if style.list_type == TextListType::None {
        let r = js_round(indentation);
        if r.is_nan() {
            f64::NAN
        } else {
            r.clamp(0.0, MAX_LIST_INDENTATION)
        }
    } else {
        clamp_list_indentation(indentation)
    };
    out
}

/// `paragraphStylesAfterTextChange(paragraphs, before, after)` (`text/paragraphs.ts:218`).
pub fn paragraph_styles_after_text_change(
    paragraphs: &[TextParagraphStyle],
    before: &[u16],
    after: &[u16],
) -> Vec<TextParagraphStyle> {
    if paragraphs.is_empty() || before == after {
        return paragraphs.to_vec();
    }
    let shorter = before.len().min(after.len());
    let mut prefix = 0;
    while prefix < shorter && before[prefix] == after[prefix] {
        prefix += 1;
    }
    let mut suffix = 0;
    while suffix < shorter - prefix
        && before[before.len() - 1 - suffix] == after[after.len() - 1 - suffix]
    {
        suffix += 1;
    }
    paragraph_styles_after_edit(
        paragraphs,
        before,
        prefix as f64,
        (before.len() - suffix) as f64,
        &after[prefix..after.len() - suffix],
    )
}

/// `clearInstanceOverrides(state)` (`instances/overrides.ts:311`).
pub fn clear_instance_overrides(state: &mut InstanceOverrideState) {
    state.self_.clear();
    state.descendants.clear();
}

// ---------------------------------------------------------------------------------------------
// Graph methods (`connectors/sublayers.ts`, `generated/index.ts`, `variables/bindings.ts`)
// ---------------------------------------------------------------------------------------------

/// Valid icon name: `prefix:name` (`packages/scene-graph/src/icons/schema.ts`).
fn is_valid_icon_name(name: &str) -> bool {
    let Some((prefix, rest)) = name.split_once(':') else {
        return false;
    };
    if prefix.is_empty() || rest.is_empty() || rest.contains(':') {
        return false;
    }
    let ok = |s: &str| {
        s.chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
            && s.chars().next().is_some_and(|c| c.is_ascii_alphanumeric())
    };
    ok(prefix) && ok(rest)
}

impl Graph {
    /// `connectorLineEnds(graph, connector)` (`connectors/sublayers.ts:174`).
    pub fn connector_line_ends(&self, connector: &SceneNode) -> Option<(JsString, Vector, Vector)> {
        let sub = self.connector_sublayers(connector)?;
        let line = self.node(&sub.line)?;
        let vn = line.vector_network.value().and_then(Option::as_ref)?;
        let start = vn.vertices.first()?;
        let end = vn.vertices.last()?;
        Some((
            line.id.value()?.clone(),
            Vector {
                x: start.x,
                y: start.y,
            },
            Vector { x: end.x, y: end.y },
        ))
    }

    /// `generatedFrameText(graph, node)` (`generated/index.ts:47`).
    pub fn generated_frame_text(&self, node: &SceneNode) -> Option<JsString> {
        let node_type = node.type_.value().copied()?;
        match node_type {
            NodeType::Sticky => {
                let nid = node.id.value()?;
                self.sticky_sublayers(nid).map(|(body, _)| body)
            }
            NodeType::Connector => self.connector_sublayers(node).map(|s| s.label),
            NodeType::ShapeWithText => node
                .child_ids
                .value()
                .map_or(&[][..], Vec::as_slice)
                .iter()
                .find(|cid| {
                    self.node(cid)
                        .is_some_and(|n| n.type_.value().copied() == Some(NodeType::Text))
                })
                .cloned(),
            _ => None,
        }
    }

    /// `resolvedIconBinding(graph, node, fallback)` (`variables/bindings.ts:254`).
    pub fn resolved_icon_binding(&self, node: &SceneNode, fallback: Fallback) -> Option<String> {
        if node.type_.value().copied() != Some(NodeType::Frame) {
            return None;
        }
        let icon = read_icon(node)?;
        let current_name = match &icon {
            JsValue::Object(m) => match m.get("name") {
                Some(JsValue::String(u)) => String::from_utf16_lossy(u),
                _ => return None,
            },
            _ => return None,
        };
        let nid = node.id.value()?;
        let var_id = node.bound_variables.value()?.get("iconName")?;
        if self.is_overridden_in_instance(nid, "iconName") {
            return None;
        }
        let resolved = self.resolve_variable_for_node(nid, var_id, fallback)?;
        let VarValue::Str(u) = resolved else {
            return None;
        };
        let s = String::from_utf16(&u.0).ok()?;
        let name = js_trim(&s);
        if name.is_empty() || name == current_name || !is_valid_icon_name(name) {
            return None;
        }
        Some(name.to_owned())
    }

    fn is_overridden_in_instance(&self, node_id: &JsString, field: &str) -> bool {
        let mut cursor = self
            .node(node_id)
            .and_then(|n| n.parent_id.value().and_then(Option::as_ref).cloned());
        while let Some(pid) = cursor {
            let Some(anc) = self.node(&pid) else {
                break;
            };
            if anc.type_.value().copied() == Some(NodeType::Instance)
                && let Some(overrides) = anc.instance_overrides.value()
                && let Some(anc_id) = anc.id.value()
                && super::instances::has_instance_override(overrides, anc_id, node_id, field)
            {
                return true;
            }
            cursor = anc.parent_id.value().and_then(Option::as_ref).cloned();
        }
        false
    }

    /// `collectionsBoundIn(graph, roots)` (`variables/bindings.ts:350`).
    pub fn collections_bound_in(&self, roots: &[JsString]) -> IndexSet<JsString> {
        self.collections_resolving(&self.variables_bound_in(roots))
    }

    /// The variables the layers under `roots` are bound to, in the order of the layers.
    pub fn variables_bound_in(&self, roots: &[JsString]) -> Vec<JsString> {
        let nodes = self.subtree_nodes(roots);
        let mut var_ids: Vec<JsString> = Vec::new();
        for nid in &nodes {
            let Some(node) = self.node(nid) else {
                continue;
            };
            if let Some(bv) = node.bound_variables.value() {
                for (_, vid) in &bv.0 {
                    var_ids.push(vid.clone());
                }
            }
            if let Some(runs) = node.style_runs.value() {
                for run in runs {
                    if let Some(bv) = run.style.bound_variables.value() {
                        for entry in &bv.0 {
                            let slot = match entry {
                                TextBoundVariablesEntry::Fontfamily(s)
                                | TextBoundVariablesEntry::Fontsize(s)
                                | TextBoundVariablesEntry::Fontstyle(s)
                                | TextBoundVariablesEntry::Fontweight(s)
                                | TextBoundVariablesEntry::Letterspacing(s)
                                | TextBoundVariablesEntry::Lineheight(s)
                                | TextBoundVariablesEntry::Paragraphindent(s)
                                | TextBoundVariablesEntry::Paragraphspacing(s) => s,
                            };
                            if let Slot::Value(vid) = slot {
                                var_ids.push(vid.clone());
                            }
                        }
                    }
                }
            }
        }
        var_ids
    }
}
