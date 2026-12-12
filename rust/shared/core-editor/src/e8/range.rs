//! `figma-api/accessors/text/ranges.ts` and `figma-api/text/{style,index}.ts` range methods:
//! `getRange*`, `getStyledTextSegments`, `getRangeAllFontNames`, the paragraph style methods, and
//! the range setters. A headless editor has no loaded fonts, so every style setter throws the
//! unloaded-font error after its checks; paints and links, which need no font, are written.

use scene_graph::scene::Graph;
use scene_graph::scene::extra::{
    paragraph_index_at, paragraph_spacing_at, plain_paragraph, shared_paragraph_spacing,
};
use scene_graph::types::{
    CharacterStyleOverride, Field, JsString, NodeField, NodePatch, SceneNode, Slot, StyleRun,
    TextDecoration, TextLength, TextLengthUnit,
};

use super::text::{hyperlink_target, text_style_value, unloaded_text_font};
use super::value::{self, V, obj, s, units};
use crate::{Editor, R};

/// `assertTextRange(method, node, start, end)`.
pub(super) fn assert_text_range(method: &str, node: &SceneNode, start: f64, end: f64) -> R<()> {
    if start < 0.0 {
        return Err(super::error(format!(
            "in {method}: Property \"start\" failed validation: Number must be greater than or equal to 0"
        )));
    }
    if end <= start {
        return Err(super::error(format!(
            "in {method}: Empty range selected. 'end' must be greater than 'start'"
        )));
    }
    let length = node.text.value().map_or(0, |text| text.0.len()) as f64;
    if start >= length || end > length {
        return Err(super::error(format!(
            "in {method}: Range outside of available characters. 'start' must be less than node.characters.length and 'end' must be less than or equal to node.characters.length"
        )));
    }
    Ok(())
}

fn pixels(value: Option<f64>) -> V {
    match value {
        Some(value) => obj(vec![("unit", s("PIXELS")), ("value", V::Num(value))]),
        None => obj(vec![("unit", s("AUTO"))]),
    }
}

fn underlined(style: &CharacterStyleOverride) -> bool {
    style.text_decoration.value().copied() == Some(TextDecoration::Underline)
}

/// A scene fill as its object, for the paint converters.
fn fill_object(fill: &scene_graph::types::Fill) -> V {
    let patch = NodePatch(vec![NodeField::Fills(Slot::Value(vec![fill.clone()]))]);
    match value::from_patch(&patch) {
        V::Obj(fields) => fields
            .iter()
            .find(|(key, _)| *key == units("fills"))
            .map(|(_, fills)| match fills {
                V::Arr(items) => items.first().cloned().unwrap_or(V::Undef),
                _ => V::Undef,
            })
            .unwrap_or(V::Undef),
        _ => V::Undef,
    }
}

/// `rangeFills(node, style)`: a character's own fills, whose solid alpha folds into opacity.
fn range_fills(node: &SceneNode, style: &CharacterStyleOverride) -> R<V> {
    let own = style.fills.value().cloned();
    let node_fills = node.fills.value().cloned().unwrap_or_default();
    let shared = own.as_ref() == node.fills.value();
    let paints = own.unwrap_or(node_fills);
    let mut out = Vec::with_capacity(paints.len());
    for paint in paints {
        let mut paint = paint;
        if !shared && paint.type_ == scene_graph::types::FillType::Solid {
            let alpha = paint.color.a;
            paint.opacity *= alpha;
            paint.color.a = 1.0;
        }
        out.push(super::visual::to_figma_paint(&fill_object(&paint), None)?);
    }
    Ok(V::Arr(out))
}

/// `decorationColorFills`'s read side: the first decoration paint, or `AUTO`.
fn decoration_color(style: &CharacterStyleOverride) -> R<V> {
    let paint = style
        .text_decoration_fills
        .value()
        .and_then(|fills| fills.first());
    Ok(match paint {
        Some(paint) => obj(vec![(
            "value",
            super::visual::to_figma_paint(&fill_object(paint), None)?,
        )]),
        None => obj(vec![("value", s("AUTO"))]),
    })
}

/// `boundVariables` for one character: each bound field as a variable alias.
fn bound_variables(style: &CharacterStyleOverride) -> V {
    let mut out: Vec<(Vec<u16>, V)> = Vec::new();
    if let Some(bindings) = style.bound_variables.value() {
        for entry in &bindings.0 {
            let (key, slot) = match entry {
                scene_graph::types::TextBoundVariablesEntry::Fontfamily(slot) => {
                    ("fontFamily", slot)
                }
                scene_graph::types::TextBoundVariablesEntry::Fontsize(slot) => ("fontSize", slot),
                scene_graph::types::TextBoundVariablesEntry::Fontstyle(slot) => ("fontStyle", slot),
                scene_graph::types::TextBoundVariablesEntry::Fontweight(slot) => {
                    ("fontWeight", slot)
                }
                scene_graph::types::TextBoundVariablesEntry::Letterspacing(slot) => {
                    ("letterSpacing", slot)
                }
                scene_graph::types::TextBoundVariablesEntry::Lineheight(slot) => {
                    ("lineHeight", slot)
                }
                scene_graph::types::TextBoundVariablesEntry::Paragraphindent(slot) => {
                    ("paragraphIndent", slot)
                }
                scene_graph::types::TextBoundVariablesEntry::Paragraphspacing(slot) => {
                    ("paragraphSpacing", slot)
                }
            };
            if let Slot::Value(id) = slot
                && !id.0.is_empty()
            {
                out.push((
                    units(key),
                    obj(vec![
                        ("type", s("VARIABLE_ALIAS")),
                        ("id", V::Str(id.0.clone())),
                    ]),
                ));
            }
        }
    }
    V::Obj(out)
}

/// `rangeHasUnderline(node, start, end)`.
fn range_has_underline(node: &SceneNode, start: f64, end: f64) -> bool {
    crate::e6::character_styles(node, start, end)
        .iter()
        .any(underlined)
}

/// `FIELD_READERS[field]` for one character, whose paragraph style is `paragraph`.
fn field_value(
    node: &SceneNode,
    style: &CharacterStyleOverride,
    paragraph: usize,
    field: &str,
) -> R<V> {
    let text = |prop: &str| text_style_value(style, prop);
    Ok(match field {
        "fontSize" | "fontWeight" | "fontName" | "textCase" | "lineHeight" | "letterSpacing"
        | "textDecoration" | "openTypeFeatures" | "hyperlink" => text(field)?,
        "fontStyle" => {
            let italic = style.italic.value().copied().unwrap_or(false);
            s(if italic { "ITALIC" } else { "REGULAR" })
        }
        "textStyleId" => text("textStyleId")?,
        "fillStyleId" => match style.fill_style_id.value().and_then(|id| id.as_ref()) {
            Some(id) => V::Str(id.0.clone()),
            None => s(""),
        },
        "textDecorationStyle" => {
            if underlined(style) {
                text("textDecorationStyle")?
            } else {
                V::Null
            }
        }
        "textDecorationSkipInk" => {
            if underlined(style) {
                V::Bool(
                    style
                        .text_decoration_skip_ink
                        .value()
                        .copied()
                        .unwrap_or(true),
                )
            } else {
                V::Null
            }
        }
        "textDecorationOffset" => {
            if underlined(style) {
                pixels(style.text_underline_offset.value().copied().flatten())
            } else {
                V::Null
            }
        }
        "textDecorationThickness" => {
            if underlined(style) {
                pixels(style.text_decoration_thickness.value().copied().flatten())
            } else {
                V::Null
            }
        }
        "listOptions" => {
            let style = paragraph_style(node, paragraph);
            obj(vec![(
                "type",
                s(match style.list_type {
                    scene_graph::types::TextListType::Ordered => "ORDERED",
                    scene_graph::types::TextListType::Unordered => "UNORDERED",
                    scene_graph::types::TextListType::None => "NONE",
                }),
            )])
        }
        "indentation" => V::Num(paragraph_style(node, paragraph).indentation),
        "textStyleOverrides" => V::Arr(Vec::new()),
        "textWrapStyle" => s("AUTO"),
        "paragraphSpacing" | "listSpacing" | "paragraphIndent" => {
            V::Num(paragraph_spacing_at(node, paragraph as f64, field))
        }
        "fills" => range_fills(node, style)?,
        "textDecorationColor" => {
            if underlined(style) {
                decoration_color(style)?
            } else {
                V::Null
            }
        }
        "boundVariables" => bound_variables(style),
        other => return Err(super::unported(other)),
    })
}

/// `rangeBindingChanges` (text/bindings.ts): the runs that bind `field` of `text[start, end)` to a
/// variable, showing its value there, and the value a bound paragraph field gives the range's
/// paragraphs.
pub(super) fn bind_text_range(
    g: &Graph,
    node: &SceneNode,
    start: f64,
    end: f64,
    field: &str,
    bound: Option<&JsString>,
) -> R<(Vec<StyleRun>, Option<f64>)> {
    use scene_graph::scene::variables::{Fallback, VarValue};
    let id = node.id.value().cloned().unwrap_or_default();
    let string_field = matches!(field, "fontFamily" | "fontStyle");
    let paragraph_field = matches!(field, "paragraphSpacing" | "paragraphIndent");
    let scaled = ["fontSize", "letterSpacing", "lineHeight"].contains(&field);
    let scale = if scaled {
        g.variable_binding_owner(&id)
            .and_then(|owner| g.node(&owner))
            .and_then(|owner| owner.variable_assignment_scales.value())
            .and_then(|scales| scales.get(field))
            .map_or(1.0, |slot| match slot {
                scene_graph::types::Slot::Value(n) => *n,
                scene_graph::types::Slot::Undefined => 1.0,
            })
    } else {
        1.0
    };
    // `boundValue`: what the characters show for the bound field.
    let resolved =
        bound.and_then(|variable| g.resolve_variable_for_node(&id, variable, Fallback::Active));
    let mut value_field: Option<(&'static str, V)> = None;
    if let (Some(variable), Some(value)) = (bound, &resolved) {
        let _ = variable;
        match (string_field, value) {
            (true, VarValue::Str(text)) if field == "fontFamily" => {
                value_field = Some(("fontFamily", V::Str(text.0.clone())));
            }
            (true, VarValue::Str(_)) => {
                return Err(super::unported(
                    "faceForStyle: a fontStyle variable needs the font host",
                ));
            }
            (false, VarValue::Num(n)) if n.is_finite() && !paragraph_field => match field {
                "fontSize" => value_field = Some(("fontSize", V::Num(n * scale))),
                "fontWeight" => value_field = Some(("fontWeight", V::Num(n * scale))),
                "letterSpacing" => {
                    value_field = Some((
                        "letterSpacing",
                        obj(vec![("unit", s("PIXELS")), ("value", V::Num(n * scale))]),
                    ))
                }
                "lineHeight" => {
                    value_field = Some((
                        "lineHeight",
                        obj(vec![("unit", s("PIXELS")), ("value", V::Num(n * scale))]),
                    ))
                }
                _ => {}
            },
            _ => {}
        }
    }
    // `getStyledTextSegments(node, ['boundVariables'], start, end)`: equal bindings stay together.
    let styles = crate::e6::character_styles(node, start, end);
    let mut segments: Vec<(f64, f64, V)> = Vec::new();
    for (offset, style) in styles.iter().enumerate() {
        let at = start.max(0.0) + offset as f64;
        let bindings = bound_variables(style);
        match segments.last_mut() {
            Some(last) if last.2.same(&bindings) => last.1 = at + 1.0,
            _ => segments.push((at, at + 1.0, bindings)),
        }
    }
    let mut runs = node.style_runs.value().cloned().unwrap_or_default();
    for (segment_start, segment_end, bindings) in segments {
        let mut ids: std::collections::BTreeMap<String, JsString> =
            std::collections::BTreeMap::new();
        if let V::Obj(entries) = bindings {
            for (key, alias) in entries {
                if let V::Str(id) = alias.get("id") {
                    ids.insert(String::from_utf16_lossy(&key), JsString(id));
                }
            }
        }
        match bound {
            Some(variable) => {
                ids.insert(field.to_owned(), variable.clone());
            }
            None => {
                ids.remove(field);
            }
        }
        let mut style = CharacterStyleOverride::default();
        let mut bound_vars: Vec<scene_graph::types::TextBoundVariablesEntry> = Vec::new();
        for (name, id) in &ids {
            let slot = Slot::Value(id.clone());
            let entry = match name.as_str() {
                "fontFamily" => scene_graph::types::TextBoundVariablesEntry::Fontfamily(slot),
                "fontSize" => scene_graph::types::TextBoundVariablesEntry::Fontsize(slot),
                "fontStyle" => scene_graph::types::TextBoundVariablesEntry::Fontstyle(slot),
                "fontWeight" => scene_graph::types::TextBoundVariablesEntry::Fontweight(slot),
                "letterSpacing" => scene_graph::types::TextBoundVariablesEntry::Letterspacing(slot),
                "lineHeight" => scene_graph::types::TextBoundVariablesEntry::Lineheight(slot),
                "paragraphIndent" => {
                    scene_graph::types::TextBoundVariablesEntry::Paragraphindent(slot)
                }
                "paragraphSpacing" => {
                    scene_graph::types::TextBoundVariablesEntry::Paragraphspacing(slot)
                }
                _ => continue,
            };
            bound_vars.push(entry);
        }
        style.bound_variables = Field::Value(scene_graph::types::TextBoundVariables(bound_vars));
        if bound.is_some() {
            if let Some((name, value)) = &value_field {
                match (*name, value) {
                    ("fontFamily", V::Str(units)) => {
                        style.font_family = Field::Value(JsString(units.clone()));
                    }
                    ("fontSize", V::Num(n)) => style.font_size = Field::Value(*n),
                    ("fontWeight", V::Num(n)) => style.font_weight = Field::Value(*n),
                    ("letterSpacing", V::Obj(pair)) => {
                        let value = pair
                            .iter()
                            .find(|(k, _)| "value".encode_utf16().eq(k.iter().copied()))
                            .map(|(_, v)| v)
                            .cloned();
                        if let Some(V::Num(n)) = value {
                            style.letter_spacing = Field::Value(TextLength {
                                unit: TextLengthUnit::Pixels,
                                value: n,
                            });
                        }
                    }
                    ("lineHeight", V::Obj(pair)) => {
                        let value = pair
                            .iter()
                            .find(|(k, _)| "value".encode_utf16().eq(k.iter().copied()))
                            .map(|(_, v)| v)
                            .cloned();
                        if let Some(V::Num(n)) = value {
                            style.line_height = Field::Value(Some(TextLength {
                                unit: TextLengthUnit::Pixels,
                                value: n,
                            }));
                        }
                    }
                    _ => {}
                }
            }
            if scaled {
                use scene_graph::types::CharacterStyleOverrideVariableBindingScales as Scales;
                use scene_graph::types::CharacterStyleOverrideVariableBindingScalesEntry as Entry;
                let slot = Slot::Value(scale);
                let entry = match field {
                    "fontSize" => Entry::Fontsize(slot),
                    "letterSpacing" => Entry::Letterspacing(slot),
                    _ => Entry::Lineheight(slot),
                };
                style.variable_binding_scales = Field::Value(Scales(vec![entry]));
            }
        }
        let with_runs = SceneNode {
            style_runs: Field::Value(runs),
            ..node.clone()
        };
        runs = crate::e6::style_runs_with_patch(&with_runs, segment_start, segment_end, &style);
    }
    let paragraph_value = match (&resolved, paragraph_field) {
        (Some(VarValue::Num(n)), true) if n.is_finite() => Some(n.max(0.0)),
        _ => None,
    };
    Ok((runs, paragraph_value))
}

/// `paragraphStyleAt(node.textParagraphs, paragraph)`.
fn paragraph_style(node: &SceneNode, paragraph: usize) -> scene_graph::types::TextParagraphStyle {
    node.text_paragraphs
        .value()
        .and_then(|styles| styles.get(paragraph))
        .cloned()
        .unwrap_or_else(plain_paragraph)
}

/// `fieldValues(node, field, start, end)`: one value per character of the range.
pub(super) fn field_values(node: &SceneNode, field: &str, start: f64, end: f64) -> R<Vec<V>> {
    let styles = crate::e6::character_styles(node, start, end);
    let text: Vec<u16> = node
        .text
        .value()
        .map_or_else(Vec::new, |text| text.0.clone());
    let from = start.max(0.0) as usize;
    let mut paragraph = paragraph_index_at(&text, start);
    let mut values = Vec::with_capacity(styles.len());
    for (offset, style) in styles.iter().enumerate() {
        values.push(field_value(node, style, paragraph, field)?);
        if text.get(from + offset).copied() == Some(u16::from(b'\n')) {
            paragraph += 1;
        }
    }
    Ok(values)
}

/// `getRangeTextStyle(...)`: the value every character shares, or `mixed`.
pub(super) fn get_range(method: &str, node: &SceneNode, field: &str, start: f64, end: f64) -> R<V> {
    assert_text_range(method, node, start, end)?;
    let values = field_values(node, field, start, end)?;
    let Some(first) = values.first() else {
        return Ok(V::Undef);
    };
    Ok(if values.iter().all(|value| value.same(first)) {
        first.clone()
    } else {
        V::Mixed
    })
}

/// `getStyledTextSegments(node, fields, start?, end?)`.
fn styled_segments(node: &SceneNode, args: &[V]) -> R<V> {
    let method = "getStyledTextSegments";
    let fields = match args.first() {
        Some(V::Arr(fields)) => fields.clone(),
        _ => {
            return Err(super::error(format!(
                "in {method}: Property \"fields\" failed validation: Expected array"
            )));
        }
    };
    let names: Vec<String> = fields
        .iter()
        .map(|field| match field {
            V::Str(name) => Ok(String::from_utf16_lossy(name)),
            _ => Err(super::error(format!(
                "in {method}: Property \"fields\" failed validation: Expected string"
            ))),
        })
        .collect::<R<_>>()?;
    const ORDERED: [&str; 26] = [
        "fontSize",
        "fontName",
        "fontWeight",
        "fontStyle",
        "textDecoration",
        "textDecorationStyle",
        "textDecorationSkipInk",
        "textDecorationOffset",
        "textDecorationThickness",
        "textDecorationColor",
        "textCase",
        "lineHeight",
        "letterSpacing",
        "fills",
        "textStyleId",
        "fillStyleId",
        "listOptions",
        "indentation",
        "hyperlink",
        "openTypeFeatures",
        "boundVariables",
        "textStyleOverrides",
        "paragraphSpacing",
        "listSpacing",
        "paragraphIndent",
        "textWrapStyle",
    ];
    for (index, name) in names.iter().enumerate() {
        if !ORDERED.contains(&name.as_str()) {
            return Err(super::error(format!(
                "in {method}: Property \"{method}\" failed validation: Invalid enum value. Expected {} , received '{name}' at index {index}",
                ORDERED
                    .iter()
                    .map(|name| format!("'{name}'"))
                    .collect::<Vec<_>>()
                    .join(" | ")
            )));
        }
    }
    let start = match args.get(1) {
        Some(V::Num(n)) => Some(*n),
        _ => None,
    };
    let end = match args.get(2) {
        Some(V::Num(n)) => Some(*n),
        _ => None,
    };
    if start.is_some() != end.is_some() {
        return Err(super::error(format!(
            "in {method}: Invalid range. Must provide both 'start' and 'end'"
        )));
    }
    let length = node.text.value().map_or(0, |text| text.0.len()) as f64;
    let from = start.unwrap_or(0.0);
    let to = end.unwrap_or(length);
    if start.is_some() {
        assert_text_range(method, node, from, to)?;
    }
    if to == from {
        return Ok(V::Arr(Vec::new()));
    }
    let ordered: Vec<&str> = ORDERED
        .iter()
        .copied()
        .filter(|name| names.iter().any(|wanted| wanted == name))
        .collect();
    let columns: Vec<Vec<V>> = ordered
        .iter()
        .map(|field| field_values(node, field, from, to))
        .collect::<R<_>>()?;
    let text = node
        .text
        .value()
        .map_or_else(Vec::new, |text| text.0.clone());
    let mut segments = Vec::new();
    let mut first = 0usize;
    let mut ends = Vec::new();
    for offset in 1..(to - from) as usize {
        if columns
            .iter()
            .any(|values| !values[offset].same(&values[first]))
        {
            ends.push(offset);
            first = offset;
        }
    }
    ends.push((to - from) as usize);
    first = 0;
    for last in ends {
        let slice = &text[(from as usize + first)..(from as usize + last)];
        let mut segment = vec![
            ("characters", V::Str(slice.to_vec())),
            ("start", V::Num((from as usize + first) as f64)),
            ("end", V::Num((from as usize + last) as f64)),
        ];
        for (column, field) in ordered.iter().enumerate() {
            segment.push((field, columns[column][first].clone()));
        }
        let fields: Vec<(Vec<u16>, V)> = segment
            .into_iter()
            .map(|(key, value)| (units(key), value))
            .collect();
        segments.push(V::Obj(fields));
        first = last;
    }
    Ok(V::Arr(segments))
}

/// `getRangeAllFontNames(start, end)`: each named face once, in range order.
fn all_font_names(node: &SceneNode, args: &[V]) -> R<V> {
    let (V::Num(start), V::Num(end)) = (
        args.first().cloned().unwrap_or(V::Undef),
        args.get(1).cloned().unwrap_or(V::Undef),
    ) else {
        return Err(super::error(
            "in getRangeAllFontNames: Property \"start\" failed validation: Expected number",
        ));
    };
    assert_text_range("getRangeAllFontNames", node, start, end)?;
    let mut names: Vec<V> = Vec::new();
    for value in field_values(node, "fontName", start, end)? {
        let family = value.get("family").js_string();
        let style = value.get("style").js_string();
        let key = format!("{family}\u{0}{style}");
        let present = names.iter().any(|name| {
            format!(
                "{}\u{0}{}",
                name.get("family").js_string(),
                name.get("style").js_string()
            ) == key
        });
        if !present {
            names.push(value);
        }
    }
    Ok(V::Arr(names))
}

fn range_paragraph_styles(
    node: &SceneNode,
    start: f64,
    end: f64,
) -> Vec<scene_graph::types::TextParagraphStyle> {
    let text: Vec<u16> = node
        .text
        .value()
        .map_or_else(Vec::new, |text| text.0.clone());
    let first = paragraph_index_at(&text, start);
    let last = paragraph_index_at(&text, end - 1.0);
    (first..=last)
        .map(|index| paragraph_style(node, index))
        .collect()
}

fn shared_list_type(
    styles: &[scene_graph::types::TextParagraphStyle],
) -> Option<scene_graph::types::TextListType> {
    let first = styles.first().map(|style| style.list_type)?;
    styles
        .iter()
        .all(|style| style.list_type == first)
        .then_some(first)
}

fn list_name(list: scene_graph::types::TextListType) -> &'static str {
    match list {
        scene_graph::types::TextListType::Ordered => "ORDERED",
        scene_graph::types::TextListType::Unordered => "UNORDERED",
        scene_graph::types::TextListType::None => "NONE",
    }
}

fn number_arg(args: &[V], index: usize) -> Option<f64> {
    match args.get(index) {
        Some(V::Num(value)) => Some(*value),
        _ => None,
    }
}

/// The paragraph range methods and their setter checks.
fn paragraph_call(node: &SceneNode, method: &str, args: &[V]) -> R<V> {
    let start = number_arg(args, 0).unwrap_or(f64::NAN);
    let end = number_arg(args, 1).unwrap_or(f64::NAN);
    match method {
        "getRangeListOptions" => {
            assert_text_range(method, node, start, end)?;
            Ok(
                match shared_list_type(&range_paragraph_styles(node, start, end)) {
                    Some(list) => obj(vec![("type", s(list_name(list)))]),
                    None => V::Mixed,
                },
            )
        }
        "getRangeIndentation" => {
            assert_text_range(method, node, start, end)?;
            let styles = range_paragraph_styles(node, start, end);
            let first = styles.first().map(|style| style.indentation);
            Ok(match first {
                Some(level) if styles.iter().all(|style| style.indentation == level) => {
                    V::Num(level)
                }
                _ => V::Mixed,
            })
        }
        "getRangeParagraphSpacing" | "getRangeListSpacing" | "getRangeParagraphIndent" => {
            let field = match method {
                "getRangeParagraphSpacing" => "paragraphSpacing",
                "getRangeListSpacing" => "listSpacing",
                _ => "paragraphIndent",
            };
            assert_text_range(method, node, start, end)?;
            let first = paragraph_index_at(
                node.text.value().map_or(&[][..], |text| text.0.as_slice()),
                start,
            ) as f64;
            let last = paragraph_index_at(
                node.text.value().map_or(&[][..], |text| text.0.as_slice()),
                end,
            ) as f64;
            Ok(
                match shared_paragraph_spacing(node, field, Some(first), Some(last)) {
                    Some(value) => V::Num(value),
                    None => V::Mixed,
                },
            )
        }
        "setRangeListOptions" => {
            let list = match args.get(2) {
                Some(V::Obj(fields)) => fields
                    .iter()
                    .find(|(k, _)| *k == units("type"))
                    .map(|(_, v)| v.clone()),
                _ => None,
            };
            let name = list.map(|value| value.js_string());
            if !matches!(name.as_deref(), Some("NONE" | "ORDERED" | "UNORDERED")) {
                return Err(super::error(format!(
                    "in setRangeListOptions: Property \"options\" failed validation: Invalid enum value. Expected 'NONE' | 'ORDERED' | 'UNORDERED', received '{}' at .type",
                    name.unwrap_or_default()
                )));
            }
            assert_text_range(method, node, start, end)?;
            Err(super::error(unloaded_text_font(
                method,
                &value::node_object(node),
            )))
        }
        "setRangeIndentation" => {
            let level = number_arg(args, 2).unwrap_or(f64::NAN);
            if level.fract() != 0.0 {
                return Err(super::error(
                    "in setRangeIndentation: Property \"indentation\" failed validation: Expected integer, received float",
                ));
            }
            if level < 0.0 || level > 5.0 {
                return Err(super::error(
                    "in setRangeIndentation: Property \"indentation\" failed validation: Number must be greater than or equal to 0",
                ));
            }
            assert_text_range(method, node, start, end)?;
            Err(super::error(unloaded_text_font(
                method,
                &value::node_object(node),
            )))
        }
        "setRangeParagraphSpacing" | "setRangeListSpacing" | "setRangeParagraphIndent" => {
            let value = number_arg(args, 2).unwrap_or(f64::NAN);
            if value < 0.0 {
                return Err(super::error(format!(
                    "in {method}: Property \"value\" failed validation: Number must be greater than or equal to 0"
                )));
            }
            assert_text_range(method, node, start, end)?;
            Err(super::error(unloaded_text_font(
                method,
                &value::node_object(node),
            )))
        }
        _ => Err(super::unported(method)),
    }
}

/// The character range methods: getters read through E6's styles, setters take the unloaded-font
/// error after their checks, and paints and links are written without fonts.
fn character_call(e: &mut Editor, g: &mut Graph, id: &JsString, method: &str, args: &[V]) -> R<V> {
    let node = e.raw(g, id)?;
    let start = number_arg(args, 0).unwrap_or(f64::NAN);
    let end = number_arg(args, 1).unwrap_or(f64::NAN);
    let getter = match method {
        "getRangeFontSize" => Some("fontSize"),
        "getRangeFontName" => Some("fontName"),
        "getRangeFontWeight" => Some("fontWeight"),
        "getRangeLetterSpacing" => Some("letterSpacing"),
        "getRangeLineHeight" => Some("lineHeight"),
        "getRangeTextDecoration" => Some("textDecoration"),
        "getRangeTextDecorationStyle" => Some("textDecorationStyle"),
        "getRangeTextDecorationOffset" => Some("textDecorationOffset"),
        "getRangeTextDecorationThickness" => Some("textDecorationThickness"),
        "getRangeTextDecorationSkipInk" => Some("textDecorationSkipInk"),
        "getRangeOpenTypeFeatures" => Some("openTypeFeatures"),
        "getRangeTextCase" => Some("textCase"),
        "getRangeHyperlink" => Some("hyperlink"),
        "getRangeTextStyleId" => Some("textStyleId"),
        "getRangeFillStyleId" => Some("fillStyleId"),
        "getRangeTextDecorationColor" => Some("textDecorationColor"),
        "getRangeFills" => Some("fills"),
        _ => None,
    };
    if let Some(field) = getter {
        return get_range(method, &node, field, start, end);
    }
    match method {
        "getRangeAllFontNames" => all_font_names(&node, args),
        "getStyledTextSegments" => styled_segments(&node, args),
        "getRangeListOptions"
        | "getRangeIndentation"
        | "getRangeParagraphSpacing"
        | "getRangeListSpacing"
        | "getRangeParagraphIndent"
        | "setRangeListOptions"
        | "setRangeIndentation"
        | "setRangeParagraphSpacing"
        | "setRangeListSpacing"
        | "setRangeParagraphIndent" => paragraph_call(&node, method, args),
        "setRangeHyperlink" => {
            assert_text_range(method, &node, start, end)?;
            let value = args.get(2).cloned().unwrap_or(V::Undef);
            let link = hyperlink_target(g, &value)?;
            let patch = CharacterStyleOverride {
                hyperlink: Field::Value(link),
                ..Default::default()
            };
            let runs = crate::e6::style_runs_with_patch(&node, start, end, &patch);
            g.update_node(id, NodePatch(vec![NodeField::Styleruns(Slot::Value(runs))]))?;
            e.request_render();
            Ok(V::Undef)
        }
        "setRangeFills" => {
            assert_text_range(method, &node, start, end)?;
            let fills = args.get(2).cloned().unwrap_or(V::Undef);
            let patch = value::to_patch(&V::Obj(vec![(units("fills"), fills)]))?;
            let mut style = CharacterStyleOverride::default();
            for field in patch.0 {
                if let NodeField::Fills(Slot::Value(list)) = field {
                    style.fills = Field::Value(list);
                }
            }
            let runs = crate::e6::style_runs_with_patch(&node, start, end, &style);
            g.update_node(id, NodePatch(vec![NodeField::Styleruns(Slot::Value(runs))]))?;
            e.request_render();
            Ok(V::Undef)
        }
        "setRangeTextDecorationColor" => {
            assert_text_range(method, &node, start, end)?;
            let value = args.get(2).cloned().unwrap_or(V::Undef);
            let fills: Vec<scene_graph::types::Fill> = match &value {
                V::Obj(fields) => {
                    let inner = fields
                        .iter()
                        .find(|(key, _)| *key == units("value"))
                        .map(|(_, value)| value.clone())
                        .unwrap_or(V::Undef);
                    match inner {
                        V::Str(name) if String::from_utf16_lossy(&name) == "AUTO" => Vec::new(),
                        paint @ V::Obj(_) => {
                            if !paint.get("type").same(&s("SOLID")) {
                                return Err(super::error(format!(
                                    "in {method}: Property \"textDecorationColor\" failed validation: Expected one of the following, but none matched"
                                )));
                            }
                            let parsed =
                                super::paints::parse_paints(&paint, method, "textDecorationColor")?;
                            let patch =
                                value::to_patch(&V::Obj(vec![(units("fills"), V::Arr(parsed))]))?;
                            let mut fills = Vec::new();
                            for field in patch.0 {
                                if let NodeField::Fills(Slot::Value(list)) = field {
                                    fills = list;
                                }
                            }
                            fills
                        }
                        _ => {
                            return Err(super::error(format!(
                                "in {method}: Property \"textDecorationColor\" failed validation: Expected one of the following, but none matched"
                            )));
                        }
                    }
                }
                _ => {
                    return Err(super::error(format!(
                        "in {method}: Property \"textDecorationColor\" failed validation: Expected object"
                    )));
                }
            };
            if !range_has_underline(&node, start, end) {
                return Err(super::error(format!(
                    "in {method}: Cannot set text decoration color on a non-underlined text range"
                )));
            }
            let style = CharacterStyleOverride {
                text_decoration_fills: Field::Value(fills),
                ..Default::default()
            };
            let runs = crate::e6::style_runs_with_patch(&node, start, end, &style);
            g.update_node(id, NodePatch(vec![NodeField::Styleruns(Slot::Value(runs))]))?;
            e.request_render();
            Ok(V::Undef)
        }
        _ if method.starts_with("setRange") => {
            assert_text_range(method, &node, start, end)?;
            Err(super::error(unloaded_text_font(
                method,
                &value::node_object(&node),
            )))
        }
        _ => Err(super::unported(method)),
    }
}

/// The range operations; `None` for a method of another family.
pub(super) fn range_call(
    e: &mut Editor,
    g: &mut Graph,
    id: &JsString,
    method: &str,
    args: &[V],
) -> Option<R<V>> {
    if !(method.starts_with("getRange")
        || method.starts_with("setRange")
        || method == "getStyledTextSegments")
    {
        return None;
    }
    Some(character_call(e, g, id, method, args))
}
