//! Text accessors of a node proxy (`figma-api/accessors/text/index.ts`) as far as the driver
//! reaches them: it never loads a font, so a setter that lays the text out again stops at Figma's
//! unloaded-font error once its own arguments pass (`fonts/loaded.ts`), and the font manager knows
//! no family, so a face's name is its standard one (`faceStyleName`, `text/font/names.ts`).

use scene_graph::scene::Graph;
use scene_graph::types::{
    CharacterStyleOverride, Field, HyperlinkTarget, HyperlinkTargetType, JsString, NodeField,
    NodePatch, SceneNode, Slot,
};

use super::value::{self, OtherKind, V, obj, s};
use super::{error, unported};
use crate::{Editor, R};
use scene_graph::scene::fields::PatchExt;

/// `getTextStyle(node, field, mixed)` (text/style.ts:151) for the style fields the driver reads:
/// each character's value, or `mixed` when they differ. A run's overrides reach the node-field
/// shapes through `e6/style.rs`'s `picked`.
pub(super) fn get_text_style(node: &SceneNode, prop: &str) -> R<V> {
    let length = node.text.value().map_or(0, |text| text.0.len());
    let styles = if length == 0 {
        vec![crate::e6::node_style(node)]
    } else {
        crate::e6::character_styles(node, 0.0, length as f64)
    };
    let mut first: Option<V> = None;
    for style in &styles {
        let value = text_style_value(style, prop)?;
        match &first {
            None => first = Some(value),
            Some(found) if !found.same(&value) => return Ok(V::Mixed),
            _ => {}
        }
    }
    Ok(first.unwrap_or(V::Undef))
}

/// `FIELD_READERS[field]` for one character's style.
pub(super) fn text_style_value(style: &CharacterStyleOverride, prop: &str) -> R<V> {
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
            let name = face_name(&read("fontStyle"), weight, italic_of(&fields));
            obj(vec![("family", read("fontFamily")), ("style", s(&name))])
        }
        "fontWeight" => {
            let axis = match read("fontVariations") {
                V::Arr(items) => items
                    .into_iter()
                    .find(|variation| variation.get("axis").same(&s("wght")))
                    .map(|variation| variation.get("value")),
                _ => None,
            };
            match axis {
                Some(weight) if !matches!(weight, V::Undef | V::Null) => weight,
                _ => read("fontWeight"),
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

/// `hyperlinkTarget('set_hyperlink', value, graph)` (accessors/text/hyperlink.ts:25).
pub(super) fn hyperlink_target(g: &Graph, value: &V) -> R<Option<HyperlinkTarget>> {
    if matches!(value, V::Null) {
        return Ok(None);
    }
    let V::Obj(_) = value else {
        return Err(invalid(
            "set_hyperlink",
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
            "set_hyperlink",
            &format!("Invalid enum value. Expected 'URL' | 'NODE', received '{shown}' at .type"),
            "value",
        ));
    }
    let link = value.get("value");
    let V::Str(units) = &link else {
        return Err(invalid(
            "set_hyperlink",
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
            return Err(error(
                "in set_hyperlink: Unsupported or invalid hyperlink url",
            ));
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
        return Err(error(
            "in set_hyperlink: Invalid hyperlink target node specified",
        ));
    }
    Ok(Some(HyperlinkTarget {
        type_: HyperlinkTargetType::Node,
        value: JsString(units.clone()),
    }))
}

/// `received(value)` (accessors/text/messages.ts).
fn received(v: &V) -> &'static str {
    match v {
        V::Num(n) if n.is_nan() => "nan",
        V::Arr(_) => "array",
        V::Null => "null",
        other => other.type_name(),
    }
}

/// `invalid(method, problem, property)` (accessors/text/messages.ts).
fn invalid(method: &str, problem: &str, property: &str) -> String {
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

/// `letterSpacingValue(value)`, for its errors.
fn check_letter_spacing(value: &V) -> R<()> {
    if matches!(value, V::Num(_)) {
        return Ok(());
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
    if problems.is_empty() {
        Ok(())
    } else {
        Err(invalid(
            "set_letterSpacing",
            &problems.join("\n"),
            "letterSpacing",
        ))
    }
}

/// `lineHeightValue(value)`, for its errors.
fn check_line_height(value: &V) -> R<()> {
    if matches!(value, V::Null | V::Num(_)) {
        return Ok(());
    }
    let (unit, amount) = length_object("set_lineHeight", "lineHeight", value)?;
    if unit.same(&s("AUTO")) {
        return Ok(());
    }
    if !unit.same(&s("PIXELS")) && !unit.same(&s("PERCENT")) {
        return Err(invalid(
            "set_lineHeight",
            "Expected .unit to be one of the following: PIXELS, PERCENT, AUTO",
            "lineHeight",
        ));
    }
    match amount_problem(&amount) {
        Some(problem) => Err(invalid("set_lineHeight", &problem, "lineHeight")),
        None => Ok(()),
    }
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
                            let values = super::range::field_values(&node, prop, 0.0, length)?;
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
            "fontSize" | "textCase" | "textDecoration" | "letterSpacing" | "fontName"
            | "fontWeight" | "lineHeight" | "hyperlink" | "textStyleId" | "openTypeFeatures" => {
                return get_text_style(&node, prop);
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
                let sized = crate::e6::text_auto_resize_changes(
                    &node,
                    &changes,
                    Some(&self.e10.font_manager),
                );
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
                // `fontNameStyle` then `assertFontLoaded`: the face the input names is not loaded.
                let V::Obj(fields) = &value else {
                    return Err(invalid("set_fontName", "Expected object", "fontName"));
                };
                let field = |key: &str| {
                    fields
                        .iter()
                        .find(|(k, _)| *k == value::units(key))
                        .map(|(_, v)| v.clone())
                };
                let family_value = field("family").unwrap_or(V::Undef);
                let V::Str(family) = family_value.clone() else {
                    return Err(error(format!(
                        "in set_fontName: Property \"value\" failed validation: Expected string, received {} at .family",
                        family_value.type_name()
                    )));
                };
                let family = String::from_utf16_lossy(&family);
                let style = match field("style") {
                    Some(V::Str(name)) => String::from_utf16_lossy(&name),
                    _ => {
                        let weight = match value::node_field(&node, "fontWeight") {
                            V::Num(weight) => weight,
                            _ => 400.0,
                        };
                        face_name(
                            &value::node_field(&node, "fontStyle"),
                            weight,
                            italic_of(&value::node_object(&node)),
                        )
                    }
                };
                return Err(error(format!(
                    "in set_fontName: Cannot use unloaded font \"{family} {style}\". {}",
                    load_hint(&family, &style)
                )));
            }
            "hyperlink" => {
                let node = self.raw(g, id)?;
                let link = hyperlink_target(g, &value)?;
                let end = node.text.value().map_or(0.0, |text| text.0.len() as f64);
                let patch = CharacterStyleOverride {
                    hyperlink: Field::Value(link),
                    ..Default::default()
                };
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
        let node = value::node_object(&self.raw(g, id)?);
        match prop {
            "characters"
            | "textAlignHorizontal"
            | "textAlignVertical"
            | "textAutoResize"
            | "maxLines"
            | "hangingList"
            | "textTruncation"
            | "fontSize"
            | "textCase"
            | "textDecoration" => {}
            "letterSpacing" => check_letter_spacing(&value)?,
            "lineHeight" => check_line_height(&value)?,
            "listSpacing" | "paragraphSpacing" | "paragraphIndent" => {}
            "fontWeight" => {
                // `assertFontLoaded` with `{ fontWeight, fontStyle: null }`: the new weight's face.
                let weight = match value {
                    V::Num(weight) => weight,
                    _ => 400.0,
                };
                let family = face_family(&node);
                let style = sg_font_style::standard_style_name(weight, italic_of(&node));
                return Err(error(format!(
                    "in set_fontWeight: Cannot use unloaded font \"{family} {style}\". {}",
                    load_hint(&family, &style)
                )));
            }
            _ => return Err(unported(prop)),
        }
        Err(unloaded_text_font(&format!("set_{prop}"), &node))
    }

    /// `insertCharacters` and `deleteCharacters` (figma-api/text/index.ts): their position checks,
    /// then the unloaded-font error.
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
            let node = value::node_object(&e.raw(g, id)?);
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
            } else {
                let (start, end) = (arg(0), arg(1));
                assert_edit_position(method, &node, "start", &start)?;
                assert_edit_position(method, &node, "end", &end)?;
                if let (V::Num(start), V::Num(end)) = (start, end)
                    && end < start
                {
                    return Err(error(
                        "in deleteCharacters: deleteCharacters must have (start <= end)",
                    ));
                }
            }
            Err(unloaded_text_font(method, &node))
        };
        Some(run(self, g))
    }
}
