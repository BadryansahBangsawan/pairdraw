//! `export/text.ts`: a text's content as JSX children.

use emit::jsx;
use js_value::{JsObject, JsValue, ops};
use scene_graph::types::{SceneNode, spell_units};
use serde_json::Value;

use super::bindings::is_equal;
use super::decoration::collect_decoration_props;
use super::font::collect_font_setting_props;
use super::paint::collect_fill_props_of;
use super::props::font_weight_value;
use super::value::prop_attribute;
use crate::enums::{TEXT_CASE, TEXT_DECORATION, print_lowercase};
use crate::values::{eq, get, is_undefined, n, ne, node_value, prop, s};

/// `SPAN_STYLE_FIELDS`.
const SPAN_STYLE_FIELDS: [&str; 17] = [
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
];

/// Figma nests list items at most this deep (`MAX_LIST_INDENTATION`).
const MAX_LIST_INDENTATION: f64 = 5.0;

/// `<Paragraph>`'s prop for each spacing a paragraph can set, in the order they are written.
const PARAGRAPH_SPACING_PROPS: [(&str, &str); 3] = [
    ("paragraphSpacing", "spacing"),
    ("listSpacing", "listSpacing"),
    ("paragraphIndent", "indent"),
];

fn field(node: &JsValue, key: &str) -> JsValue {
    get(node, key).unwrap_or(JsValue::Undefined)
}

fn syntax(value: Value) -> Result<JsValue, String> {
    js_value::from_marker_json(&value.to_string())
}

fn text_units(node: &JsValue) -> Vec<u16> {
    match field(node, "text") {
        JsValue::String(units) => units,
        _ => Vec::new(),
    }
}

fn object_of(value: &JsValue) -> JsObject {
    match value {
        JsValue::Object(object) => object.clone(),
        _ => JsObject::new(),
    }
}

/// `characterStyles(node)`: each character's style where it differs from the text's own.
fn character_styles(node: &JsValue) -> Vec<JsObject> {
    let length = text_units(node).len();
    let mut styles = vec![JsObject::new(); length];
    if let JsValue::Array(runs) = field(node, "styleRuns") {
        for run in &runs {
            let run_style = field(run, "style");
            let mut style = JsObject::new();
            if let JsValue::Object(own) = &run_style {
                for key in SPAN_STYLE_FIELDS {
                    if let Some(value) = own.get(key) {
                        style.insert(key, value.clone());
                    }
                }
            }
            let link = field(&run_style, "hyperlink");
            if eq(&field(&link, "type"), &s("URL")) {
                style.insert("hyperlink", link);
            }
            let start = match field(run, "start") {
                JsValue::Number(x) => x,
                _ => f64::NAN,
            };
            let span = match field(run, "length") {
                JsValue::Number(x) => x,
                _ => f64::NAN,
            };
            let end = (start + span).min(length as f64);
            let mut index = start;
            while index < end {
                if index >= 0.0 && index.fract() == 0.0 && (index as usize) < length {
                    let target = &mut styles[index as usize];
                    for (key, value) in style.iter() {
                        target.insert(key, value.clone());
                    }
                }
                index += 1.0;
            }
        }
    }
    styles
        .into_iter()
        .map(|style| {
            let mut kept = JsObject::new();
            for (key, value) in style.iter() {
                let name = String::from_utf16_lossy(key);
                let drop = is_undefined(value)
                    || (name != "hyperlink" && is_equal(value, &field(node, &name)));
                if !drop {
                    kept.insert(key, value.clone());
                }
            }
            kept
        })
        .collect()
}

/// `textLengthJSX(length)`.
fn text_length_jsx(length: &JsValue) -> Result<JsValue, String> {
    let value = get(length, "value")?;
    if eq(&get(length, "unit")?, &s("PIXELS")) {
        return Ok(value);
    }
    let mut text = ops::to_js_string(&value)?;
    text.push(u16::from(b'%'));
    Ok(JsValue::String(text))
}

/// `spanProps(style, node, profile)`.
fn span_props(
    style: &JsObject,
    value: &JsValue,
    node: &SceneNode,
    profile: &str,
) -> Result<Vec<JsValue>, String> {
    let style_value = JsValue::Object(style.clone());
    let mut props = Vec::new();
    let has = |key: &str| style.get(key).cloned();
    if let Some(size) = has("fontSize") {
        props.push(prop("size", size));
    }
    if let Some(family) = has("fontFamily") {
        props.push(prop("font", family));
    }
    if let Some(weight) = has("fontWeight") {
        props.push(prop("weight", font_weight_value(&weight)));
    }
    if let Some(italic) = has("italic") {
        props.push(prop("italic", italic));
    }
    if let Some(fills) = has("fills").filter(ops::truthy) {
        // `{ ...node, fills: style.fills }`: the node's own shader paints and type, other fills.
        let mut spread = object_of(value);
        spread.insert("fills", fills);
        collect_fill_props_of(&JsValue::Object(spread), node, &mut props, profile)?;
    }
    if let Some(height) = has("lineHeight") {
        let written = if ops::truthy(&height) {
            text_length_jsx(&height)?
        } else {
            s("auto")
        };
        props.push(prop("lineHeight", written));
    }
    if let Some(spacing) = has("letterSpacing") {
        props.push(prop("letterSpacing", text_length_jsx(&spacing)?));
    }
    if let Some(decoration) = has("textDecoration") {
        props.push(prop(
            "textDecoration",
            print_lowercase(TEXT_DECORATION, &decoration),
        ));
    }
    collect_decoration_props(&style_value, node, &mut props, profile)?;
    collect_font_setting_props(&style_value, &mut props)?;
    if let Some(case) = has("textCase") {
        props.push(prop("textCase", print_lowercase(TEXT_CASE, &case)));
    }
    if let Some(link) = has("hyperlink").filter(ops::truthy) {
        props.push(prop("href", get(&link, "value")?));
    }
    Ok(props)
}

/// `text[from, to)` as the text the printer takes; a lone surrogate is spelled (`spell_units`)
/// and unspelled where the source leaves the crate.
fn slice_text(units: &[u16], from: usize, to: usize) -> String {
    spell_units(&units[from..to])
}

/// `inlineContent(node, styles, start, end, profile)`: `text[start, end)` as text and a `<Span>`
/// for every stretch styled apart from the text.
fn inline_content(
    value: &JsValue,
    node: &SceneNode,
    styles: &[JsObject],
    start: usize,
    end: usize,
    profile: &str,
) -> Result<Vec<Value>, String> {
    let units = text_units(value);
    let mut content = Vec::new();
    let mut from = start;
    let mut index = start + 1;
    while index <= end {
        if index < end && same_style(&styles[index], &styles[from]) {
            index += 1;
            continue;
        }
        let text = jsx::inline_text(slice_text(&units, from, index));
        let style = &styles[from];
        if style.is_empty() {
            content.push(text);
        } else {
            let attributes = span_props(style, value, node, profile)?
                .iter()
                .map(prop_attribute)
                .collect::<Result<Vec<_>, _>>()?;
            content.push(jsx::element(
                "Span",
                Value::Array(attributes),
                Value::Array(vec![text]),
                0.0,
                Some(true),
            )?);
        }
        from = index;
        index += 1;
    }
    Ok(content)
}

/// `isEqual(a, b)` of two styles.
fn same_style(a: &JsObject, b: &JsObject) -> bool {
    is_equal(&JsValue::Object(a.clone()), &JsValue::Object(b.clone()))
}

/// `textParagraphRanges(text)`: one range per line, and one after the last newline.
fn paragraph_ranges(units: &[u16]) -> Vec<(usize, usize)> {
    let mut ranges = Vec::new();
    let mut start = 0;
    for (at, unit) in units.iter().enumerate() {
        if *unit == u16::from(b'\n') {
            ranges.push((start, at));
            start = at + 1;
        }
    }
    ranges.push((start, units.len()));
    ranges
}

/// `ownParagraphStyle(node, paragraph)`: the paragraph's style with only the spacing that
/// differs from the text's own.
fn own_paragraph_style(node: &JsValue, paragraph: usize) -> JsObject {
    let listed = field(node, "textParagraphs");
    let found = get(&listed, &paragraph.to_string()).unwrap_or(JsValue::Undefined);
    let mut style = if ops::nullish(&found) {
        let mut plain = JsObject::new();
        plain.insert("listType", s("NONE"));
        plain.insert("indentation", n(0.0));
        plain
    } else {
        object_of(&found)
    };
    for (key, _) in PARAGRAPH_SPACING_PROPS {
        let own = style.get(key).cloned().unwrap_or(JsValue::Undefined);
        if eq(&own, &field(node, key)) {
            style.remove(key);
        }
    }
    style
}

fn has_paragraph_spacing(style: &JsObject) -> bool {
    ["listSpacing", "paragraphSpacing", "paragraphIndent"]
        .iter()
        .any(|key| style.get(*key).is_some_and(|value| !is_undefined(value)))
}

/// `paragraphProps(style)`.
fn paragraph_props(style: &JsObject) -> Vec<JsValue> {
    let mut props = Vec::new();
    let kind = style.get("listType").cloned().unwrap_or(JsValue::Undefined);
    if ne(&kind, &s("NONE")) {
        let ordered = eq(&kind, &s("ORDERED"));
        props.push(prop(
            "list",
            s(if ordered { "ordered" } else { "unordered" }),
        ));
        let indentation = match style.get("indentation") {
            Some(JsValue::Number(x)) => *x,
            _ => f64::NAN,
        };
        // `Math.min` is NaN for a NaN.
        let level = if indentation.is_nan() {
            f64::NAN
        } else {
            indentation.min(MAX_LIST_INDENTATION)
        };
        if level > 1.0 {
            props.push(prop("level", n(level)));
        }
    }
    for (key, name) in PARAGRAPH_SPACING_PROPS {
        if let Some(value) = style.get(key).filter(|value| !is_undefined(value)) {
            props.push(prop(name, value.clone()));
        }
    }
    props
}

/// `textChildren(node, depth, profile)`: the children as syntax nodes, and whether they print on
/// the element's own line.
///
/// # Errors
/// A helper's error, or a string no printer builder here can spell.
pub fn text_children(
    node: &SceneNode,
    depth: f64,
    profile: &str,
) -> Result<(Vec<JsValue>, bool), String> {
    let value = node_value(node)?;
    let units = text_units(&value);
    let styles = character_styles(&value);
    let ranges = paragraph_ranges(&units);
    let paragraphs: Vec<JsObject> = (0..ranges.len())
        .map(|index| own_paragraph_style(&value, index))
        .collect();
    let styled = paragraphs.iter().any(|style| {
        ne(
            &style.get("listType").cloned().unwrap_or(JsValue::Undefined),
            &s("NONE"),
        ) || has_paragraph_spacing(style)
    });
    if !styled {
        if styles.iter().all(JsObject::is_empty) {
            let children = if units.is_empty() {
                Vec::new()
            } else {
                vec![syntax(jsx::text(slice_text(&units, 0, units.len())))?]
            };
            return Ok((children, true));
        }
        let content = inline_content(&value, node, &styles, 0, units.len(), profile)?;
        let children = content.into_iter().map(syntax).collect::<Result<_, _>>()?;
        return Ok((children, true));
    }
    let mut children = Vec::new();
    for (index, (start, end)) in ranges.iter().enumerate() {
        let attributes = paragraph_props(&paragraphs[index])
            .iter()
            .map(prop_attribute)
            .collect::<Result<Vec<_>, _>>()?;
        let content = inline_content(&value, node, &styles, *start, *end, profile)?;
        children.push(syntax(jsx::element(
            "Paragraph",
            Value::Array(attributes),
            Value::Array(content),
            depth + 1.0,
            Some(true),
        )?)?);
    }
    Ok((children, false))
}
