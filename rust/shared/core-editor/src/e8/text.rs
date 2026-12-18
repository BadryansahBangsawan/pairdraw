//! Text accessors of a node proxy (`figma-api/accessors/text/index.ts`): their own checks, the
//! font checks of `fonts/loaded.ts` against the editor's font manager, and the writes through
//! `updateNode` / `editNode`. Faces are named by the font manager (`textStyleName`,
//! `text/font/names.ts`), which falls back to the standard name for an unknown family.

use scene_graph::scene::Graph;
use scene_graph::types::{
    CharacterStyleOverride, Field, HyperlinkTarget, HyperlinkTargetType, JsString, NodeField,
    NodePatch, SceneNode, Slot, TextLength, TextLengthUnit,
};

use super::value::{self, OtherKind, V, obj, s};
use super::{error, unported};
use crate::e10::{font_state::FontManager, font_tools, text_edit};
use crate::{Editor, R};
use scene_graph::scene::fields::PatchExt;

/// `assertTextFontsLoaded(method, node)` against the editor's font manager (`fonts/loaded.ts`).
pub(super) fn assert_text_fonts_loaded(
    fonts: &FontManager,
    method: &str,
    node: &SceneNode,
) -> R<()> {
    font_tools::assert_text_fonts_loaded(fonts, method, node).map_err(error)
}

/// `assertFontLoaded(method, node, style)` against the editor's font manager.
pub(super) fn assert_font_loaded(
    fonts: &FontManager,
    method: &str,
    node: &SceneNode,
    style: &CharacterStyleOverride,
) -> R<()> {
    font_tools::assert_font_loaded(fonts, method, node, style).map_err(error)
}

/// A style change through `textStyleChanges` then `updateNode` (`editNode`).
fn apply_style_patch(
    editor: &mut Editor,
    g: &mut Graph,
    id: &JsString,
    node: &SceneNode,
    patch: &CharacterStyleOverride,
) -> R<()> {
    let changes = crate::e6::style_fields(patch);
    let styled = crate::e6::text_style_changes(node, &changes);
    let V::Obj(fields) = value::from_patch(&styled) else {
        return Ok(());
    };
    editor.edit_node(g, id, fields)
}

/// `fontNameStyle(method, node, start, value)` (`figma-api/accessors/text/ranges.ts:163`).
pub(super) fn font_name_style(
    fonts: &FontManager,
    method: &str,
    node: &SceneNode,
    start: f64,
    value: &V,
) -> R<CharacterStyleOverride> {
    let fields: &[(Vec<u16>, V)] = match value {
        V::Obj(fields) => fields,
        V::Arr(_) => &[],
        other => {
            return Err(invalid(
                method,
                &format!("Expected object, received {}", received(other)),
                "value",
            ));
        }
    };
    let field = |key: &str| -> V {
        fields
            .iter()
            .find(|(k, _)| *k == value::units(key))
            .map_or(V::Undef, |(_, v)| v.clone())
    };
    let family_value = field("family");
    let V::Str(family) = &family_value else {
        return Err(invalid(
            method,
            &format!(
                "Expected string, received {} at .family",
                received(&family_value)
            ),
            "value",
        ));
    };
    let style_value = field("style");
    let style = if matches!(style_value, V::Undef) {
        None
    } else {
        match &style_value {
            V::Str(text) => Some(String::from_utf16_lossy(text)),
            other => {
                return Err(invalid(
                    method,
                    &format!("Expected string, received {} at .style", received(other)),
                    "value",
                ));
            }
        }
    };
    let settings_value = field("variationSettings");
    let variations = if matches!(settings_value, V::Undef) {
        None
    } else {
        let V::Obj(entries) = &settings_value else {
            return Err(invalid(
                method,
                &format!(
                    "Expected object, received {} at .variationSettings",
                    received(&settings_value)
                ),
                "value",
            ));
        };
        let mut settings = Vec::new();
        for (tag, amount) in entries {
            let tag_text = String::from_utf16_lossy(tag);
            if let Some(problem) =
                range_number_problem(amount, &format!(" at .variationSettings.{tag_text}"))
            {
                return Err(invalid(method, &problem, "value"));
            }
            if let V::Num(number) = amount {
                settings.push((tag_text, *number));
            }
        }
        Some(settings)
    };
    let input = font_tools::FontNameInput {
        family: String::from_utf16_lossy(family),
        style,
        variations,
    };
    let current = font_tools::current_font(fonts, node, start);
    font_tools::font_name_input_style(fonts, method, &input, &current).map_err(error)
}

/// `numberProblem(value, at)` (`accessors/text/messages.ts`): null when `value` is a number.
pub(super) fn range_number_problem(value: &V, at: &str) -> Option<String> {
    match value {
        V::Num(number) if !number.is_nan() => None,
        V::Undef => Some(format!("Required value missing{at}")),
        other => Some(format!(
            "Expected number, received {}{at}",
            range_number_received(other)
        )),
    }
}

/// `received(value)` (`accessors/text/messages.ts`).
pub(super) fn range_number_received(value: &V) -> &'static str {
    match value {
        V::Num(n) if n.is_nan() => "nan",
        V::Arr(_) => "array",
        V::Null => "null",
        other => other.type_name(),
    }
}

/// `getTextStyle(node, field, mixed)` (text/style.ts:151) for the style fields the driver reads:
/// each character's value, or `mixed` when they differ. A run's overrides reach the node-field
/// shapes through `e6/style.rs`'s `picked`.
pub(super) fn get_text_style(fonts: &FontManager, node: &SceneNode, prop: &str) -> R<V> {
    let length = node.text.value().map_or(0, |text| text.0.len());
    let styles = if length == 0 {
        vec![crate::e6::node_style(node)]
    } else {
        crate::e6::character_styles(node, 0.0, length as f64)
    };
    let mut first: Option<V> = None;
    for style in &styles {
        let value = text_style_value(fonts, style, prop)?;
        match &first {
            None => first = Some(value),
            Some(found) if !found.same(&value) => return Ok(V::Mixed),
            _ => {}
        }
    }
    Ok(first.unwrap_or(V::Undef))
}

/// `FIELD_READERS[field]` for one character's style.
pub(super) fn text_style_value(
    fonts: &FontManager,
    style: &CharacterStyleOverride,
    prop: &str,
) -> R<V> {
    if prop == "hyperlink" {
        return Ok(match style.hyperlink.value() {
            Some(Some(link)) => obj(vec![
                (
                    "type",
                    s(match link.type_ {
                        HyperlinkTargetType::Url => "URL",
                        HyperlinkTargetType::Node => "NODE",
                    }),
                ),
                ("value", V::Str(link.value.0.clone())),
            ]),
            _ => V::Null,
        });
    }
    let mut node = SceneNode::default();
    scene_graph::scene::fields::assign(&mut node, &crate::e6::style_fields(style));
    let fields = value::node_object(&node);
    let read = |key: &str| fields.get(key);
    Ok(match prop {
        "fontSize" | "textCase" | "textDecoration" | "letterSpacing" => read(prop),
        "fontName" => {
            let weight = match read("fontWeight") {
                V::Num(n) => n,
                _ => 400.0,
            };
            let family = read("fontFamily");
            let font_style = style
                .font_style
                .value()
                .and_then(|value| value.as_ref())
                .map(|id| String::from_utf16_lossy(&id.0));
            let name = fonts.text_style_name(
                &family.js_string(),
                weight,
                italic_of(&fields),
                font_style.as_deref(),
            );
            let variations = style.font_variations.value().cloned().unwrap_or_default();
            let optical = style
                .optical_size_from_font_size
                .value()
                .copied()
                .unwrap_or(false);
            let settings =
                fonts.read_variation_settings(&family.js_string(), &name, &variations, optical);
            let mut out = vec![
                (value::units("family"), family),
                (value::units("style"), s(&name)),
            ];
            if let Some(settings) = settings {
                out.push((
                    value::units("variationSettings"),
                    V::Obj(
                        settings
                            .into_iter()
                            .map(|(tag, value)| (value::units(&tag), V::Num(value)))
                            .collect(),
                    ),
                ));
            }
            V::Obj(out)
        }
        "fontWeight" => {
            // `style.fontVariations.find(...)`: an absent or undefined list has no `.find`.
            let Field::Value(variations) = &style.font_variations else {
                return Err(super::type_error(
                    "Cannot read properties of undefined (reading 'find')",
                ));
            };
            let wght: Vec<u16> = "wght".encode_utf16().collect();
            let axis = variations
                .iter()
                .find(|variation| variation.axis.0 == wght)
                .map(|variation| V::Num(variation.value));
            match axis {
                Some(weight) => weight,
                None => read("fontWeight"),
            }
        }
        "lineHeight" => match read("lineHeight") {
            line @ V::Obj(_) => line,
            _ => obj(vec![("unit", s("AUTO"))]),
        },
        "textStyleId" => match style.text_style_id.value() {
            Some(Some(id)) => match scene_graph::types::raw_field_value(id) {
                Some(raw) => js_json::parse(
                    &js_value::to_marker_json(&raw)
                        .encode_utf16()
                        .collect::<Vec<_>>(),
                )
                .map_or(V::Undef, |json| value::decode(&json, false)),
                None => V::Str(id.0.clone()),
            },
            _ => s(""),
        },
        "fillStyleId" => match style.fill_style_id.value() {
            Some(Some(id)) => V::Str(id.0.clone()),
            _ => s(""),
        },
        "openTypeFeatures" => {
            let mut out: Vec<(Vec<u16>, V)> = Vec::new();
            if let V::Arr(features) = read("fontFeatures") {
                for feature in features {
                    let tag = value::units(&feature.get("tag").js_string());
                    value::assign(&mut out, &V::Obj(vec![(tag, feature.get("enabled"))]));
                }
            }
            V::Obj(out)
        }
        _ => return Err(unported(prop)),
    })
}

/// `hyperlinkTarget(method, value, graph)` (accessors/text/hyperlink.ts:25).
pub(super) fn hyperlink_target(method: &str, g: &Graph, value: &V) -> R<Option<HyperlinkTarget>> {
    if matches!(value, V::Null) {
        return Ok(None);
    }
    let V::Obj(_) = value else {
        return Err(invalid(
            method,
            &format!("Expected object, received {}", received(value)),
            "value",
        ));
    };
    let kind = value.get("type");
    if !kind.same(&s("URL")) && !kind.same(&s("NODE")) {
        let shown = match &kind {
            V::Str(units) => String::from_utf16_lossy(units),
            other => other.js_string(),
        };
        return Err(invalid(
            method,
            &format!("Invalid enum value. Expected 'URL' | 'NODE', received '{shown}' at .type"),
            "value",
        ));
    }
    let link = value.get("value");
    let V::Str(units) = &link else {
        return Err(invalid(
            method,
            &format!("Expected string, received {} at .value", received(&link)),
            "value",
        ));
    };
    let text = String::from_utf16_lossy(units);
    if kind.same(&s("URL")) {
        if text.is_empty() {
            return Ok(None);
        }
        let url = regex::Regex::new(r"^(?:https?:\/\/[^\s/?#]+\S*|mailto:\S+|tel:\S+)$")
            .map_err(|error| error.to_string())?;
        if !url.is_match(&text) {
            return Err(error(format!(
                "in {method}: Unsupported or invalid hyperlink url"
            )));
        }
        return Ok(Some(HyperlinkTarget {
            type_: HyperlinkTargetType::Url,
            value: JsString(units.clone()),
        }));
    }
    let layer = g.node(&JsString(units.clone()));
    if !layer.is_some_and(|layer| {
        matches!(
            crate::kind(layer),
            "CANVAS" | "FRAME" | "SECTION" | "GROUP" | "COMPONENT" | "COMPONENT_SET" | "INSTANCE"
        )
    }) {
        return Err(error(format!(
            "in {method}: Invalid hyperlink target node specified"
        )));
    }
    Ok(Some(HyperlinkTarget {
        type_: HyperlinkTargetType::Node,
        value: JsString(units.clone()),
    }))
}

/// `received(value)` (accessors/text/messages.ts).
pub(super) fn received(v: &V) -> &'static str {
    match v {
        V::Num(n) if n.is_nan() => "nan",
        V::Arr(_) => "array",
        V::Null => "null",
        other => other.type_name(),
    }
}

/// `invalid(method, problem, property)` (accessors/text/messages.ts).
pub(super) fn invalid(method: &str, problem: &str, property: &str) -> String {
    error(format!(
        "in {method}: Property \"{property}\" failed validation: {problem}"
    ))
}

/// `amountProblem(amount)` (figma-api/text/index.ts).
fn amount_problem(amount: &V) -> Option<String> {
    match amount {
        V::Undef => Some("Required value missing at .value".to_string()),
        V::Num(n) if !n.is_nan() => None,
        other => Some(format!(
            "Expected number, received {} at .value",
            received(other)
        )),
    }
}

/// `lengthObject(method, property, value)`: the value's `unit` and `value`.
fn length_object(method: &str, property: &str, value: &V) -> R<(V, V)> {
    match value {
        // `typeof value === 'object' && value !== null`: a host object holds neither member.
        V::Obj(_)
        | V::Arr(_)
        | V::Node(_)
        | V::Bytes(_)
        | V::Other(OtherKind::Set(_) | OtherKind::Map(_) | OtherKind::Date(_) | OtherKind::Other) => {
            Ok((value.get("unit"), value.get("value")))
        }
        _ => Err(invalid(
            method,
            &format!("Expected object, received {}", received(value)),
            property,
        )),
    }
}

/// `letterSpacingValue(value)` (`figma-api/text/index.ts:57`), with the key order the TS object
/// has: a bare number is `pixelLength`'s `{ value, unit }`, an object keeps `{ unit, value }`.
pub(super) fn letter_spacing_value(value: &V) -> R<(TextLength, &'static [&'static str])> {
    if let V::Num(number) = value {
        return Ok((
            TextLength {
                unit: TextLengthUnit::Pixels,
                value: *number,
            },
            &["value", "unit"],
        ));
    }
    let (unit, amount) = length_object("set_letterSpacing", "letterSpacing", value)?;
    let unit_known = unit.same(&s("PIXELS")) || unit.same(&s("PERCENT"));
    let mut problems = Vec::new();
    if let Some(problem) = amount_problem(&amount) {
        problems.push(problem);
    }
    if !unit_known {
        problems
            .push("Invalid option: expected one of \"PIXELS\"|\"PERCENT\" at .unit".to_string());
    }
    if !problems.is_empty() {
        return Err(invalid(
            "set_letterSpacing",
            &problems.join("\n"),
            "letterSpacing",
        ));
    }
    let value = match amount {
        V::Num(number) => number,
        _ => {
            return Err(invalid(
                "set_letterSpacing",
                "Expected number",
                "letterSpacing",
            ));
        }
    };
    let unit = if unit.same(&s("PIXELS")) {
        TextLengthUnit::Pixels
    } else {
        TextLengthUnit::Percent
    };
    Ok((TextLength { unit, value }, &["unit", "value"]))
}

/// `lineHeightValue(value)` (`figma-api/text/index.ts:69`), with its TS key order: a bare number
/// and `null` are `pixelLength`'s `{ value, unit }` / null, an object keeps `{ unit, value }`.
pub(super) fn line_height_value(value: &V) -> R<(Option<TextLength>, &'static [&'static str])> {
    match value {
        V::Null => return Ok((None, &["value", "unit"])),
        V::Num(number) => {
            return Ok((
                Some(TextLength {
                    unit: TextLengthUnit::Pixels,
                    value: *number,
                }),
                &["value", "unit"],
            ));
        }
        _ => {}
    }
    let (unit, amount) = length_object("set_lineHeight", "lineHeight", value)?;
    if unit.same(&s("AUTO")) {
        return Ok((None, &["unit", "value"]));
    }
    if !unit.same(&s("PIXELS")) && !unit.same(&s("PERCENT")) {
        return Err(invalid(
            "set_lineHeight",
            "Expected .unit to be one of the following: PIXELS, PERCENT, AUTO",
            "lineHeight",
        ));
    }
    if let Some(problem) = amount_problem(&amount) {
        return Err(invalid("set_lineHeight", &problem, "lineHeight"));
    }
    let amount = match amount {
        V::Num(number) => number,
        _ => return Err(invalid("set_lineHeight", "Expected number", "lineHeight")),
    };
    let unit = if unit.same(&s("PIXELS")) {
        TextLengthUnit::Pixels
    } else {
        TextLengthUnit::Percent
    };
    Ok((
        Some(TextLength {
            unit,
            value: amount,
        }),
        &["unit", "value"],
    ))
}

/// `spacingProblem(value)`: `value >= 0`, with the `ToNumber` a relational comparison applies.
fn spacing_problem(value: &V) -> R<Option<&'static str>> {
    // A BigInt compares with a number directly, as `1n >= 0` does.
    if let V::Other(OtherKind::BigInt(digits)) = value {
        return Ok(digits
            .starts_with('-')
            .then_some("Number must be greater than or equal to 0"));
    }
    let n = js_value::from_marker_json(&value::marker_json(value))
        .ok()
        .and_then(|js| js_value::ops::to_number(&js).ok())
        .unwrap_or(f64::NAN);
    Ok((n.is_nan() || n < 0.0).then_some("Number must be greater than or equal to 0"))
}

/// The name of the face at `weight` with `font_style` given: `fontStyle ?? faceStyleName(...)`.
fn face_name(font_style: &V, weight: f64, italic: bool) -> String {
    match font_style {
        V::Str(name) => String::from_utf16_lossy(name),
        _ => sg_font_style::standard_style_name(weight, italic),
    }
}

/// `node.italic` as the face reads it.
fn italic_of(node: &V) -> bool {
    node.get("italic").truthy()
}

/// The family `textFontFace` falls back from: `node.fontFamily || 'Inter'`.
fn face_family(node: &V) -> String {
    let family = node.get("fontFamily");
    if family.truthy() {
        family.js_string()
    } else {
        "Inter".to_string()
    }
}

/// `loadHint(face)` (fonts/loaded.ts).
fn load_hint(family: &str, style: &str) -> String {
    format!(
        "Please call figma.loadFontAsync({{ family: \"{family}\", style: \"{style}\" }}) and await the returned promise first."
    )
}

/// `assertTextFontsLoaded(method, node)`: no face is loaded, so the text's own fails first.
pub(super) fn unloaded_text_font(method: &str, node: &V) -> String {
    let weight = match node.get("fontWeight") {
        V::Num(n) if n != 0.0 && !n.is_nan() => n,
        _ => 400.0,
    };
    let family = face_family(node);
    let style = face_name(&node.get("fontStyle"), weight, italic_of(node));
    error(format!(
        "in {method}: Cannot write to node with unloaded font \"{family} {style}\". {}",
        load_hint(&family, &style)
    ))
}

/// `assertEditPosition(method, node, name, value)` (figma-api/text/index.ts).
fn assert_edit_position(method: &str, node: &V, name: &str, position: &V) -> R<()> {
    let n = match position {
        V::Num(n) if n.is_finite() && n.fract() == 0.0 => *n,
        _ => return Err(invalid(method, "Expected int, received number", name)),
    };
    if n < 0.0 {
        return Err(invalid(
            method,
            "Too small: expected number to be >=0",
            name,
        ));
    }
    let length = match node.get("text") {
        V::Str(text) => text.len() as f64,
        _ => 0.0,
    };
    if n > length {
        let verb = if method == "insertCharacters" {
            "insert"
        } else {
            "delete"
        };
        return Err(error(format!(
            "in {method}: Cannot {verb} characters at index greater than the length of the text"
        )));
    }
    Ok(())
}

impl Editor {
    /// Text getters (accessors/text/index.ts) of a text whose characters share its own style.
    pub(super) fn text_get(&mut self, g: &mut Graph, id: &JsString, prop: &str) -> R<V> {
        let node = self.raw(g, id)?;
        let fields = value::node_object(&node);
        let read = |k: &str| fields.get(k);
        Ok(match prop {
            "characters" => read("text"),
            "textAlignHorizontal"
            | "textAlignVertical"
            | "textAutoResize"
            | "maxLines"
            | "hangingList"
            | "textTruncation"
            | "autoRename" => read(prop),
            "listSpacing" | "paragraphSpacing" | "paragraphIndent" => {
                match read("textParagraphs") {
                    V::Arr(items) if items.is_empty() => read(prop),
                    _ => {
                        let length = node.text.value().map_or(0, |text| text.0.len()) as f64;
                        if length == 0.0 {
                            read(prop)
                        } else {
                            let fonts = self.e10.font_manager.borrow();
                            let values =
                                super::range::field_values(&fonts, &node, prop, 0.0, length)?;
                            match values.split_first() {
                                Some((first, rest)) if rest.iter().all(|v| v.same(first)) => {
                                    first.clone()
                                }
                                _ => V::Mixed,
                            }
                        }
                    }
                }
            }
            "hasMissingFont" => {
                let fonts = self.e10.font_manager.borrow();
                let runs = node.style_runs.value().map_or(&[][..], Vec::as_slice);
                let default_style = CharacterStyleOverride::default();
                let mut seen: Vec<(String, String)> = Vec::new();
                let mut missing = false;
                for style in std::iter::once(&default_style).chain(runs.iter().map(|r| &r.style)) {
                    let (family, load_style) = crate::e10::font_state::text_font_face(&node, style);
                    let key = (family.clone(), load_style.clone());
                    if seen.contains(&key) {
                        continue;
                    }
                    seen.push(key);
                    if fonts.is_style_loaded(&family, &load_style) {
                        continue;
                    }
                    let known = fonts.family_faces(&family).unwrap_or_default();
                    if !known.iter().any(|face| face.style == load_style) {
                        missing = true;
                        break;
                    }
                }
                V::Bool(missing)
            }
            "fontSize" | "textCase" | "textDecoration" | "letterSpacing" | "fontName"
            | "fontWeight" | "lineHeight" | "hyperlink" | "textStyleId" | "openTypeFeatures" => {
                let fonts = self.e10.font_manager.borrow();
                return get_text_style(&fonts, &node, prop);
            }
            _ => return Err(unported(prop)),
        })
    }

    /// Text setters (accessors/text/index.ts): their own checks, then the unloaded-font error.
    pub(super) fn text_set(&mut self, g: &mut Graph, id: &JsString, prop: &str, value: V) -> R<()> {
        match prop {
            "autoRename" => {
                return self.edit_node(g, id, vec![(value::units("autoRename"), value)]);
            }
            "textStyleId" => {
                // `textStyleChanges(node, { textStyleId })`: ranges stop keeping their own.
                let node = self.raw(g, id)?;
                let stored = if value.truthy() { value } else { V::Null };
                // A real string that starts with the raw-field prefix is escaped as a raw value,
                // so reading it back returns the same string.
                let plain = match &stored {
                    V::Str(text) => !String::from_utf16_lossy(text)
                        .starts_with(scene_graph::types::RAW_FIELD_PREFIX),
                    _ => true,
                };
                let patch = if plain && matches!(stored, V::Str(_) | V::Null | V::Undef) {
                    let change = V::Obj(vec![(value::units("textStyleId"), stored)]);
                    value::to_patch(&change)?
                } else {
                    // The accessor keeps `value || null` as given; a string|null field holds it
                    // as a raw-field string.
                    let raw = js_value::from_marker_json(&value::marker_json(&stored))
                        .map_err(|error| error.to_string())?;
                    NodePatch(vec![NodeField::Textstyleid(Slot::Value(Some(
                        scene_graph::types::raw_field_string(&raw),
                    )))])
                };
                let changes = crate::e6::text_style_changes(&node, &patch);
                // A raw value survives only as the typed patch; the plain-value round trip would
                // read it back as the value itself and fail the field check. The auto-sized
                // text's size follows as `editNode` makes it.
                let sized = crate::e6::text_auto_resize_changes(&node, &changes);
                let changes = changes.spread(&sized);
                let changed: Vec<JsString> = changes
                    .0
                    .iter()
                    .map(|field| JsString::from(field.name()))
                    .collect();
                g.update_node(id, changes)?;
                g.record_instance_override(id, &changed)?;
                self.request_render();
                return Ok(());
            }
            "fontName" => {
                // `characterStyle`'s setter reads the node before it validates the input.
                let node = self.raw(g, id)?;
                let style = {
                    let fonts = self.e10.font_manager.borrow();
                    font_name_style(&fonts, "set_fontName", &node, 0.0, &value)?
                };
                {
                    let fonts = self.e10.font_manager.borrow();
                    assert_font_loaded(&fonts, "set_fontName", &node, &style)?;
                }
                return apply_style_patch(self, g, id, &node, &style);
            }
            "fontWeight" => {
                // `assertFontLoaded` with `{ fontWeight, fontStyle: null }`: the new weight's face.
                let node = self.raw(g, id)?;
                // TS passes the raw weight; a value the TS type forbids is refused by the
                // driver's field check (ADR-029), never turned into an invented weight.
                let weight = match value {
                    V::Num(weight) => weight,
                    other => {
                        let patch = V::Obj(vec![(value::units("fontWeight"), other)]);
                        value::to_patch(&patch)?;
                        return Err(unported(
                            "set_fontWeight: a non-number weight cannot be stored in the typed text field",
                        ));
                    }
                };
                let style = crate::e6::with_order(
                    CharacterStyleOverride {
                        font_weight: Field::Value(weight),
                        font_style: Field::Value(None),
                        ..Default::default()
                    },
                    &["fontWeight", "fontStyle"],
                );
                {
                    let fonts = self.e10.font_manager.borrow();
                    assert_font_loaded(&fonts, "set_fontWeight", &node, &style)?;
                    assert_text_fonts_loaded(&fonts, "set_fontWeight", &node)?;
                }
                return apply_style_patch(self, g, id, &node, &style);
            }
            "hyperlink" => {
                let node = self.raw(g, id)?;
                let link = hyperlink_target("set_hyperlink", g, &value)?;
                let end = node.text.value().map_or(0.0, |text| text.0.len() as f64);
                let patch = crate::e6::with_order(
                    CharacterStyleOverride {
                        hyperlink: Field::Value(link),
                        ..Default::default()
                    },
                    &["hyperlink"],
                );
                let runs = crate::e6::style_runs_with_patch(&node, 0.0, end, &patch);
                let fields =
                    value::from_patch(&NodePatch(vec![NodeField::Styleruns(Slot::Value(runs))]));
                let V::Obj(fields) = fields else {
                    return Ok(());
                };
                return self.edit_node(g, id, fields);
            }
            _ => {}
        }
        // The spacing setters check their value before they read the node.
        if let "listSpacing" | "paragraphSpacing" | "paragraphIndent" = prop
            && let Some(problem) = spacing_problem(&value)?
        {
            return Err(invalid(&format!("set_{prop}"), problem, prop));
        }
        let node = self.raw(g, id)?;
        let method = format!("set_{prop}");
        match prop {
            "characters" => {
                {
                    let fonts = self.e10.font_manager.borrow();
                    assert_text_fonts_loaded(&fonts, "set_characters", &node)?;
                }
                let has_paragraphs = node
                    .text_paragraphs
                    .value()
                    .is_some_and(|paragraphs| !paragraphs.is_empty());
                let text: Vec<u16> = match &value {
                    V::Str(units) => units.clone(),
                    other => {
                        // `paragraphStylesForCharacters` reads `text.indexOf` on the value
                        // when the node keeps paragraph styles.
                        if has_paragraphs {
                            if matches!(other, V::Undef | V::Null) {
                                return Err(super::type_error(format!(
                                    "Cannot read properties of {} (reading 'indexOf')",
                                    other.js_string()
                                )));
                            }
                            return Err(super::type_error("text.indexOf is not a function"));
                        }
                        // `styleRunsForCharacters` reads `characters.length`.
                        if matches!(other, V::Undef | V::Null) {
                            return Err(super::type_error(format!(
                                "Cannot read properties of {} (reading 'length')",
                                other.js_string()
                            )));
                        }
                        // An array or bytes value is iterable and would be stored raw on the
                        // node in TS, which the typed text field cannot hold (BLOCKED input).
                        if matches!(other, V::Arr(_) | V::Bytes(_)) {
                            return Err(unported(
                                "set_characters: a raw array cannot be stored in the typed text field",
                            ));
                        }
                        // The auto-resize measure of the raw value throws before any write.
                        return Err(super::type_error("text is not iterable"));
                    }
                };
                let paragraphs = text_edit::paragraph_styles_for_characters(&node, &text);
                let runs = text_edit::style_runs_for_characters(&node, text.len() as f64);
                let patch = NodePatch(vec![
                    NodeField::Text(Slot::Value(JsString(text.clone()))),
                    NodeField::Textparagraphs(Slot::Value(paragraphs)),
                    NodeField::Styleruns(Slot::Value(runs)),
                ]);
                let V::Obj(fields) = value::from_patch(&patch) else {
                    return Ok(());
                };
                self.edit_node(g, id, fields)?;
                text_edit::rename_text_layer(g, id, &String::from_utf16_lossy(&text));
                Ok(())
            }
            "textAlignHorizontal"
            | "textAlignVertical"
            | "textAutoResize"
            | "maxLines"
            | "hangingList"
            | "textTruncation"
            | "listSpacing"
            | "paragraphSpacing"
            | "paragraphIndent" => {
                {
                    let fonts = self.e10.font_manager.borrow();
                    assert_text_fonts_loaded(&fonts, &method, &node)?;
                }
                self.edit_node(g, id, vec![(value::units(prop), value)])
            }
            "fontSize" | "textCase" | "textDecoration" => {
                {
                    let fonts = self.e10.font_manager.borrow();
                    assert_text_fonts_loaded(&fonts, &method, &node)?;
                }
                let patch = value::to_patch(&V::Obj(vec![(value::units(prop), value)]))?;
                let styled = crate::e6::text_style_changes(&node, &patch);
                let V::Obj(fields) = value::from_patch(&styled) else {
                    return Ok(());
                };
                self.edit_node(g, id, fields)
            }
            "letterSpacing" => {
                let (length, order) = letter_spacing_value(&value)?;
                {
                    let fonts = self.e10.font_manager.borrow();
                    assert_text_fonts_loaded(&fonts, "set_letterSpacing", &node)?;
                }
                let style = crate::e6::with_order(
                    CharacterStyleOverride {
                        letter_spacing: Field::Value(length),
                        text_length_orders: scene_graph::types::TextLengthOrders {
                            letter_spacing: scene_graph::types::KeyOrder(order.to_vec()),
                            ..Default::default()
                        },
                        ..Default::default()
                    },
                    &["letterSpacing"],
                );
                apply_style_patch(self, g, id, &node, &style)
            }
            "lineHeight" => {
                let (length, order) = line_height_value(&value)?;
                {
                    let fonts = self.e10.font_manager.borrow();
                    assert_text_fonts_loaded(&fonts, "set_lineHeight", &node)?;
                }
                let style = crate::e6::with_order(
                    CharacterStyleOverride {
                        line_height: Field::Value(length),
                        text_length_orders: scene_graph::types::TextLengthOrders {
                            line_height: scene_graph::types::KeyOrder(order.to_vec()),
                            ..Default::default()
                        },
                        ..Default::default()
                    },
                    &["lineHeight"],
                );
                apply_style_patch(self, g, id, &node, &style)
            }
            _ => Err(unported(prop)),
        }
    }

    /// `insertCharacters` and `deleteCharacters` (figma-api/text/index.ts).
    pub(super) fn text_calls(
        &mut self,
        g: &mut Graph,
        id: &JsString,
        method: &str,
        args: &[V],
    ) -> Option<R<V>> {
        if let Some(result) = super::range::range_call(self, g, id, method, args) {
            return Some(result);
        }
        if !matches!(method, "insertCharacters" | "deleteCharacters") {
            return None;
        }
        let arg = |i: usize| args.get(i).cloned().unwrap_or(V::Undef);
        let run = |e: &mut Editor, g: &mut Graph| -> R<V> {
            let node_scene = e.raw(g, id)?;
            let node = value::node_object(&node_scene);
            if method == "insertCharacters" {
                let source = arg(2);
                if !matches!(source, V::Undef)
                    && !source.same(&s("BEFORE"))
                    && !source.same(&s("AFTER"))
                {
                    return Err(invalid(
                        method,
                        "Invalid option: expected one of \"BEFORE\"|\"AFTER\"",
                        "useStyle",
                    ));
                }
                assert_edit_position(method, &node, "start", &arg(0))?;
                {
                    let fonts = e.e10.font_manager.borrow();
                    assert_text_fonts_loaded(&fonts, method, &node_scene)?;
                }
                let start = match arg(0) {
                    V::Num(start) => start,
                    _ => 0.0,
                };
                let characters = arg(1);
                let inserted: Vec<u16> = match &characters {
                    V::Str(units) => units.clone(),
                    other => value::units(&other.js_string()),
                };
                let text = node_scene
                    .text
                    .value()
                    .map_or_else(Vec::new, |text| text.0.clone());
                let at = start as usize;
                let mut next_text = Vec::with_capacity(text.len() + inserted.len());
                next_text.extend_from_slice(&text[..at.min(text.len())]);
                next_text.extend_from_slice(&inserted);
                next_text.extend_from_slice(&text[at.min(text.len())..]);
                let paragraphs_ref = node_scene
                    .text_paragraphs
                    .value()
                    .map_or(&[][..], Vec::as_slice);
                let paragraphs = if paragraphs_ref.is_empty() {
                    Vec::new()
                } else {
                    // `paragraphCount(characters)` reads `characters.indexOf`.
                    match &characters {
                        V::Str(units) => scene_graph::scene::extra::paragraph_styles_after_edit(
                            paragraphs_ref,
                            &text,
                            start,
                            start,
                            units,
                        ),
                        other if matches!(other, V::Undef | V::Null) => {
                            return Err(super::type_error(format!(
                                "Cannot read properties of {} (reading 'indexOf')",
                                other.js_string()
                            )));
                        }
                        _ => {
                            return Err(super::type_error("text.indexOf is not a function"));
                        }
                    }
                };
                let runs = node_scene.style_runs.value().map_or(&[][..], Vec::as_slice);
                let use_style = match arg(2) {
                    V::Str(units) if String::from_utf16_lossy(&units) == "AFTER" => "AFTER",
                    _ => "BEFORE",
                };
                // `insertRunsWithStyle(..., characters.length, insertedStyleAt(...))`.
                // JS `characters.length`: a string's UTF-16 length, an array's count, an object's
                // `length` member if it has a number there, and `undefined` (NaN in arithmetic)
                // for a primitive without one.
                let length = match &characters {
                    V::Str(units) => units.len() as f64,
                    V::Arr(items) => items.len() as f64,
                    V::Undef => {
                        return Err(super::type_error(
                            "Cannot read properties of undefined (reading 'length')",
                        ));
                    }
                    V::Null => {
                        return Err(super::type_error(
                            "Cannot read properties of null (reading 'length')",
                        ));
                    }
                    V::Obj(fields) => match fields
                        .iter()
                        .find(|(key, _)| *key == value::units("length"))
                        .map(|(_, item)| item)
                    {
                        Some(V::Num(number)) => *number,
                        _ => f64::NAN,
                    },
                    _ => f64::NAN,
                };
                let style = inserted_style_at(runs, text.len() as f64, start, use_style);
                let style_runs = insert_runs_with_style(runs, start, length, &style);
                g.update_node(
                    id,
                    NodePatch(vec![
                        NodeField::Text(Slot::Value(JsString(next_text))),
                        NodeField::Textparagraphs(Slot::Value(paragraphs)),
                        NodeField::Styleruns(Slot::Value(style_runs)),
                    ]),
                )?;
                g.record_instance_override(
                    id,
                    &[
                        JsString(value::units("text")),
                        JsString(value::units("textParagraphs")),
                        JsString(value::units("styleRuns")),
                    ],
                )?;
                e.request_render();
                Ok(V::Undef)
            } else {
                let start_v = arg(0);
                let end_v = arg(1);
                assert_edit_position(method, &node, "start", &start_v)?;
                assert_edit_position(method, &node, "end", &end_v)?;
                let (start, end) = match (&start_v, &end_v) {
                    (V::Num(start), V::Num(end)) => (*start, *end),
                    _ => (0.0, 0.0),
                };
                if end < start {
                    return Err(error(
                        "in deleteCharacters: deleteCharacters must have (start <= end)",
                    ));
                }
                {
                    let fonts = e.e10.font_manager.borrow();
                    assert_text_fonts_loaded(&fonts, method, &node_scene)?;
                }
                let text = node_scene
                    .text
                    .value()
                    .map_or_else(Vec::new, |text| text.0.clone());
                let from = start as usize;
                let to = end as usize;
                let mut next_text = Vec::new();
                next_text.extend_from_slice(&text[..from.min(text.len())]);
                next_text.extend_from_slice(&text[to.min(text.len())..]);
                let paragraphs = scene_graph::scene::extra::paragraph_styles_after_edit(
                    node_scene
                        .text_paragraphs
                        .value()
                        .map_or(&[][..], Vec::as_slice),
                    &text,
                    start,
                    end,
                    &[],
                );
                let runs = node_scene.style_runs.value().map_or(&[][..], Vec::as_slice);
                let style_runs = adjust_runs_for_delete(runs, start, end - start);
                g.update_node(
                    id,
                    NodePatch(vec![
                        NodeField::Text(Slot::Value(JsString(next_text))),
                        NodeField::Textparagraphs(Slot::Value(paragraphs)),
                        NodeField::Styleruns(Slot::Value(style_runs)),
                    ]),
                )?;
                g.record_instance_override(
                    id,
                    &[
                        JsString(value::units("text")),
                        JsString(value::units("textParagraphs")),
                        JsString(value::units("styleRuns")),
                    ],
                )?;
                e.request_render();
                Ok(V::Undef)
            }
        };
        Some(run(self, g))
    }
}

/// `getStyleAt(runs, index)` (`text/style-runs.ts:6`).
fn get_style_at(runs: &[scene_graph::types::StyleRun], index: f64) -> CharacterStyleOverride {
    for run in runs {
        if index >= run.start && index < run.start + run.length {
            return run.style.clone();
        }
    }
    CharacterStyleOverride::default()
}

fn style_is_empty(style: &CharacterStyleOverride) -> bool {
    crate::e6::style_eq(style, &CharacterStyleOverride::default())
}

/// `insertedStyleAt(runs, textLength, start, useStyle)` (`text/style-runs.ts:110`).
fn inserted_style_at(
    runs: &[scene_graph::types::StyleRun],
    text_length: f64,
    start: f64,
    use_style: &str,
) -> CharacterStyleOverride {
    if text_length == 0.0 {
        return CharacterStyleOverride::default();
    }
    let preferred = if use_style == "BEFORE" {
        start - 1.0
    } else {
        start
    };
    let index = if preferred.is_nan() {
        f64::NAN
    } else {
        preferred.max(0.0).min(text_length - 1.0)
    };
    get_style_at(runs, index)
}

/// `insertRunsWithStyle(runs, pos, length, style)` (`text/style-runs.ts:127`).
fn insert_runs_with_style(
    runs: &[scene_graph::types::StyleRun],
    pos: f64,
    length: f64,
    style: &CharacterStyleOverride,
) -> Vec<scene_graph::types::StyleRun> {
    let mut moved: Vec<scene_graph::types::StyleRun> = Vec::new();
    for run in runs {
        let end = run.start + run.length;
        if end <= pos {
            moved.push(run.clone());
        } else if run.start >= pos {
            moved.push(scene_graph::types::StyleRun {
                start: run.start + length,
                length: run.length,
                style: run.style.clone(),
            });
        } else {
            moved.push(scene_graph::types::StyleRun {
                start: run.start,
                length: pos - run.start,
                style: run.style.clone(),
            });
            moved.push(scene_graph::types::StyleRun {
                start: pos + length,
                length: end - pos,
                style: run.style.clone(),
            });
        }
    }
    if length > 0.0 && !style_is_empty(style) {
        moved.push(scene_graph::types::StyleRun {
            start: pos,
            length,
            style: style.clone(),
        });
    }
    // JS `moved.sort((first, second) => first.start - second.start)`: a NaN difference sorts as 0.
    moved.sort_by(|a, b| {
        let diff = a.start - b.start;
        if diff.is_nan() || diff == 0.0 {
            std::cmp::Ordering::Equal
        } else if diff < 0.0 {
            std::cmp::Ordering::Less
        } else {
            std::cmp::Ordering::Greater
        }
    });
    let edges = [pos, pos + length];
    let has_edge = |at: f64| {
        edges
            .iter()
            .any(|edge| *edge == at || (edge.is_nan() && at.is_nan()))
    };
    let mut merged: Vec<scene_graph::types::StyleRun> = Vec::new();
    for run in moved {
        let meets = merged.last().is_some_and(|last| {
            last.start + last.length == run.start
                && has_edge(run.start)
                && crate::e6::style_eq(&last.style, &run.style)
        });
        if meets {
            if let Some(last) = merged.last_mut() {
                last.length += run.length;
            }
        } else {
            merged.push(run);
        }
    }
    merged
}

/// `adjustRunsForDelete(runs, start, deleteLength)` (`text/style-runs.ts:163`).
fn adjust_runs_for_delete(
    runs: &[scene_graph::types::StyleRun],
    start: f64,
    delete_length: f64,
) -> Vec<scene_graph::types::StyleRun> {
    let end = start + delete_length;
    let mut result = Vec::new();
    for run in runs {
        let run_end = run.start + run.length;
        if run_end <= start {
            result.push(run.clone());
        } else if run.start >= end {
            result.push(scene_graph::types::StyleRun {
                start: run.start - delete_length,
                length: run.length,
                style: run.style.clone(),
            });
        } else {
            let new_start = run.start.max(start);
            let new_end = run_end.min(end);
            let removed = new_end - new_start;
            let new_length = run.length - removed;
            if new_length > 0.0 {
                result.push(scene_graph::types::StyleRun {
                    start: run.start.min(start),
                    length: new_length,
                    style: run.style.clone(),
                });
            }
        }
    }
    result
}
