//! `figma-api/accessors/text/ranges.ts`, `references.ts`, and `figma-api/text/{style,index,bindings}.ts`
//! range methods: `getRange*`, `getStyledTextSegments`, `getRangeAllFontNames`, the paragraph
//! style methods, the range setters and the range bindings. Style setters check the editor's
//! font manager (paints and links need no font), write through `editNode` as TS `updateNode` does,
//! and paragraph setters edit the graph directly as `updateParagraphs` does.

use scene_graph::scene::Graph;
use scene_graph::scene::extra::{
    MAX_LIST_INDENTATION, paragraph_index_at, paragraph_spacing_at, paragraph_styles_in_range,
    plain_paragraph, shared_paragraph_spacing, with_indentation, with_list_type,
    with_paragraph_spacing,
};
use scene_graph::types::{
    CharacterStyleOverride, Field, JsString, NodeField, NodePatch, SceneNode, Slot, StyleRun,
    TextCase, TextDecoration, TextLength, TextLengthUnit, TextListType, TextParagraphStyle,
};

use super::text::{
    assert_font_loaded, assert_text_fonts_loaded, font_name_style, hyperlink_target, invalid,
    range_number_problem, received, text_style_value, unloaded_text_font,
};
use super::value::{self, OtherKind, V, obj, s, units};
use crate::e10::font_state::FontManager;
use crate::{Editor, R};

fn object_like(value: &V) -> bool {
    matches!(
        value,
        V::Obj(_)
            | V::Arr(_)
            | V::Node(_)
            | V::Bytes(_)
            | V::Other(
                OtherKind::Set(_) | OtherKind::Map(_) | OtherKind::Date(_) | OtherKind::Other
            )
    )
}

fn string_of(value: &V) -> String {
    match value {
        V::Undef => "undefined".to_owned(),
        V::Null => "null".to_owned(),
        V::Str(units) => String::from_utf16_lossy(units),
        other => other.js_string(),
    }
}

/// TS `invalid(method, problem)` (`accessors/text/messages.ts`), default property `value`.
fn invalid_value(method: &str, problem: &str) -> String {
    invalid(method, problem, "value")
}

/// `numberProblem(value, at)` (`accessors/text/ranges.ts`).
fn number_problem(value: &V, at: &str) -> Option<String> {
    range_number_problem(value, at)
}

/// `letterSpacingLength(method, value)` (`accessors/text/ranges.ts:88`).
fn letter_spacing_length(method: &str, value: &V) -> R<TextLength> {
    if !object_like(value) {
        return Err(invalid_value(
            method,
            &format!("Expected object, received {}", received(value)),
        ));
    }
    let unit = value.get("unit");
    if !unit.same(&s("PIXELS")) && !unit.same(&s("PERCENT")) {
        return Err(invalid_value(
            method,
            &format!(
                "Invalid enum value. Expected 'PIXELS' | 'PERCENT', received '{}' at .unit",
                string_of(&unit)
            ),
        ));
    }
    let amount = value.get("value");
    if let Some(problem) = number_problem(&amount, " at .value") {
        return Err(invalid_value(method, &problem));
    }
    let amount = match amount {
        V::Num(number) => number,
        _ => 0.0,
    };
    Ok(TextLength {
        unit: if unit.same(&s("PIXELS")) {
            TextLengthUnit::Pixels
        } else {
            TextLengthUnit::Percent
        },
        value: amount,
    })
}

/// `lengthOrAuto(method, value)` (`accessors/text/ranges.ts:108`).
fn length_or_auto(method: &str, value: &V) -> R<Option<TextLength>> {
    if !object_like(value) {
        return Err(invalid_value(
            method,
            &format!("Expected object, received {}", received(value)),
        ));
    }
    let unit = value.get("unit");
    if unit.same(&s("AUTO")) {
        return Ok(None);
    }
    if !unit.same(&s("PIXELS")) && !unit.same(&s("PERCENT")) {
        return Err(invalid_value(
            method,
            "Invalid discriminator value. Expected 'PIXELS' | 'PERCENT' | 'AUTO' at .unit",
        ));
    }
    let amount = value.get("value");
    if let Some(problem) = number_problem(&amount, " at .value") {
        return Err(invalid_value(method, &problem));
    }
    let amount = match amount {
        V::Num(number) => number,
        _ => 0.0,
    };
    Ok(Some(TextLength {
        unit: if unit.same(&s("PIXELS")) {
            TextLengthUnit::Pixels
        } else {
            TextLengthUnit::Percent
        },
        value: amount,
    }))
}

/// `enumValue(method, value, allowed)` (`accessors/text/ranges.ts:281`).
fn enum_value(method: &str, value: &V, allowed: &[&str]) -> R<String> {
    if let V::Str(units) = value {
        let text = String::from_utf16_lossy(units);
        if allowed.contains(&text.as_str()) {
            return Ok(text);
        }
    }
    let expected = allowed
        .iter()
        .map(|name| format!("'{name}'"))
        .collect::<Vec<_>>()
        .join(" | ");
    Err(invalid_value(
        method,
        &format!(
            "Invalid enum value. Expected {expected}, received '{}'",
            string_of(value)
        ),
    ))
}

fn text_length_pixels(length: &TextLength, font_size: f64) -> f64 {
    match length.unit {
        TextLengthUnit::Pixels => length.value,
        TextLengthUnit::Percent => (length.value / 100.0) * font_size,
    }
}

fn apply_range_style(
    e: &mut Editor,
    g: &mut Graph,
    id: &JsString,
    start: f64,
    end: f64,
    patch: &CharacterStyleOverride,
) -> R<()> {
    let node = e.raw(g, id)?;
    let runs = crate::e6::style_runs_with_patch(&node, start, end, patch);
    let fields = value::from_patch(&NodePatch(vec![NodeField::Styleruns(Slot::Value(runs))]));
    let V::Obj(entries) = fields else {
        return Ok(());
    };
    e.edit_node(g, id, entries)?;
    e.request_render();
    Ok(())
}

fn apply_range_sized_style(
    e: &mut Editor,
    g: &mut Graph,
    id: &JsString,
    start: f64,
    end: f64,
    patch_for: impl FnMut(f64) -> CharacterStyleOverride,
) -> R<()> {
    let node = e.raw(g, id)?;
    let runs = crate::e6::style_runs_with_sized_patch(&node, start, end, patch_for);
    let fields = value::from_patch(&NodePatch(vec![NodeField::Styleruns(Slot::Value(runs))]));
    let V::Obj(entries) = fields else {
        return Ok(());
    };
    e.edit_node(g, id, entries)?;
    e.request_render();
    Ok(())
}

fn update_paragraphs(
    e: &mut Editor,
    g: &mut Graph,
    id: &JsString,
    node: &SceneNode,
    start: f64,
    end: f64,
    change: impl FnMut(&TextParagraphStyle) -> TextParagraphStyle,
) -> R<()> {
    let paragraphs = node.text_paragraphs.value().map_or(&[][..], Vec::as_slice);
    let text = node.text.value().map_or(&[][..], |text| text.0.as_slice());
    let next = paragraph_styles_in_range(paragraphs, text, start, end, change);
    g.update_node(
        id,
        NodePatch(vec![NodeField::Textparagraphs(Slot::Value(next))]),
    )?;
    g.record_instance_override(id, &[JsString(units("textParagraphs"))])?;
    e.request_render();
    Ok(())
}

fn range_has_underline(node: &SceneNode, start: f64, end: f64) -> bool {
    crate::e6::character_styles(node, start, end)
        .iter()
        .any(underlined)
}

/// The `setRange*` character and paragraph setters of `accessors/text/ranges.ts`.
#[expect(
    clippy::too_many_arguments,
    reason = "the range setter takes the editor, graph, node, method, range and arguments"
)]
fn character_setter(
    e: &mut Editor,
    g: &mut Graph,
    id: &JsString,
    node: &SceneNode,
    method: &str,
    start: f64,
    end: f64,
    args: &[V],
) -> Option<R<V>> {
    let value = args.get(2).cloned().unwrap_or(V::Undef);
    let result = match method {
        "setRangeFontSize" => (|| -> R<()> {
            assert_text_range(method, node, start, end)?;
            if let Some(problem) = number_problem(&value, "") {
                return Err(invalid_value(method, &problem));
            }
            let V::Num(size) = value else {
                return Err(invalid_value(method, "Expected number"));
            };
            if size < 1.0 {
                return Err(invalid_value(
                    method,
                    "Number must be greater than or equal to 1",
                ));
            }
            {
                let fonts = e.e10.font_manager.borrow();
                assert_text_fonts_loaded(&fonts, method, node)?;
            }
            let patch = crate::e6::with_order(
                CharacterStyleOverride {
                    font_size: Field::Value(size),
                    ..Default::default()
                },
                &["fontSize"],
            );
            apply_range_style(e, g, id, start, end, &patch)
        })(),
        "setRangeFontName" => (|| -> R<()> {
            assert_text_range(method, node, start, end)?;
            let style = {
                let fonts = e.e10.font_manager.borrow();
                let style = font_name_style(&fonts, method, node, start, &value)?;
                assert_font_loaded(&fonts, method, node, &style)?;
                assert_text_fonts_loaded(&fonts, method, node)?;
                style
            };
            apply_range_style(e, g, id, start, end, &style)
        })(),
        "setRangeLetterSpacing" => (|| -> R<()> {
            assert_text_range(method, node, start, end)?;
            let length = letter_spacing_length(method, &value)?;
            {
                let fonts = e.e10.font_manager.borrow();
                assert_text_fonts_loaded(&fonts, method, node)?;
            }
            let patch = crate::e6::with_order(
                CharacterStyleOverride {
                    letter_spacing: Field::Value(length),
                    text_length_orders: scene_graph::types::TextLengthOrders {
                        letter_spacing: scene_graph::types::KeyOrder(vec!["unit", "value"]),
                        ..Default::default()
                    },
                    ..Default::default()
                },
                &["letterSpacing"],
            );
            apply_range_style(e, g, id, start, end, &patch)
        })(),
        "setRangeLineHeight" => (|| -> R<()> {
            assert_text_range(method, node, start, end)?;
            let length = length_or_auto(method, &value)?;
            {
                let fonts = e.e10.font_manager.borrow();
                assert_text_fonts_loaded(&fonts, method, node)?;
            }
            let patch = crate::e6::with_order(
                CharacterStyleOverride {
                    line_height: Field::Value(length),
                    text_length_orders: scene_graph::types::TextLengthOrders {
                        line_height: scene_graph::types::KeyOrder(vec!["unit", "value"]),
                        ..Default::default()
                    },
                    ..Default::default()
                },
                &["lineHeight"],
            );
            apply_range_style(e, g, id, start, end, &patch)
        })(),
        "setRangeTextDecoration" => (|| -> R<()> {
            assert_text_range(method, node, start, end)?;
            let name = enum_value(method, &value, &["NONE", "UNDERLINE", "STRIKETHROUGH"])?;
            let decoration = TextDecoration::from_units(&units(&name))
                .ok_or_else(|| invalid_value(method, "Invalid enum value"))?;
            {
                let fonts = e.e10.font_manager.borrow();
                assert_text_fonts_loaded(&fonts, method, node)?;
            }
            let patch = crate::e6::with_order(
                CharacterStyleOverride {
                    text_decoration: Field::Value(decoration),
                    ..Default::default()
                },
                &["textDecoration"],
            );
            apply_range_style(e, g, id, start, end, &patch)
        })(),
        "setRangeTextDecorationStyle" => (|| -> R<()> {
            assert_text_range(method, node, start, end)?;
            let name = enum_value(method, &value, &["SOLID", "DOTTED", "WAVY"])?;
            if !range_has_underline(node, start, end) {
                return Err(super::error(format!(
                    "in {method}: Cannot set text decoration style on a non-underlined text range"
                )));
            }
            let decoration = scene_graph::types::TextDecorationStyle::from_units(&units(&name))
                .ok_or_else(|| invalid_value(method, "Invalid enum value"))?;
            {
                let fonts = e.e10.font_manager.borrow();
                assert_text_fonts_loaded(&fonts, method, node)?;
            }
            let patch = crate::e6::with_order(
                CharacterStyleOverride {
                    text_decoration_style: Field::Value(decoration),
                    ..Default::default()
                },
                &["textDecorationStyle"],
            );
            apply_range_style(e, g, id, start, end, &patch)
        })(),
        "setRangeTextDecorationOffset" | "setRangeTextDecorationThickness" => (|| -> R<()> {
            assert_text_range(method, node, start, end)?;
            let length = length_or_auto(method, &value)?;
            let label = if method == "setRangeTextDecorationOffset" {
                "offset"
            } else {
                "thickness"
            };
            if !range_has_underline(node, start, end) {
                return Err(super::error(format!(
                    "in {method}: Cannot set text decoration {label} on a non-underlined text range"
                )));
            }
            {
                let fonts = e.e10.font_manager.borrow();
                assert_text_fonts_loaded(&fonts, method, node)?;
            }
            if method == "setRangeTextDecorationOffset" {
                apply_range_sized_style(e, g, id, start, end, |font_size| {
                    crate::e6::with_order(
                        CharacterStyleOverride {
                            text_underline_offset: Field::Value(
                                length
                                    .as_ref()
                                    .map(|length| text_length_pixels(length, font_size)),
                            ),
                            ..Default::default()
                        },
                        &["textUnderlineOffset"],
                    )
                })
            } else {
                apply_range_sized_style(e, g, id, start, end, |font_size| {
                    crate::e6::with_order(
                        CharacterStyleOverride {
                            text_decoration_thickness: Field::Value(
                                length
                                    .as_ref()
                                    .map(|length| text_length_pixels(length, font_size)),
                            ),
                            ..Default::default()
                        },
                        &["textDecorationThickness"],
                    )
                })
            }
        })(),
        "setRangeTextDecorationSkipInk" => (|| -> R<()> {
            assert_text_range(method, node, start, end)?;
            let V::Bool(skip) = value else {
                return Err(invalid_value(
                    method,
                    &format!("Expected boolean, received {}", received(&value)),
                ));
            };
            if !range_has_underline(node, start, end) {
                return Err(super::error(format!(
                    "in {method}: Cannot set text decoration skip ink on a non-underlined text range"
                )));
            }
            {
                let fonts = e.e10.font_manager.borrow();
                assert_text_fonts_loaded(&fonts, method, node)?;
            }
            let patch = crate::e6::with_order(
                CharacterStyleOverride {
                    text_decoration_skip_ink: Field::Value(skip),
                    ..Default::default()
                },
                &["textDecorationSkipInk"],
            );
            apply_range_style(e, g, id, start, end, &patch)
        })(),
        "setRangeTextCase" => (|| -> R<()> {
            assert_text_range(method, node, start, end)?;
            if let V::Str(units) = &value {
                let name = String::from_utf16_lossy(units);
                if name == "SMALL_CAPS" || name == "SMALL_CAPS_FORCED" {
                    return Err(super::error(format!(
                        "in {method}: Pairdraw does not support the {name} text case"
                    )));
                }
            }
            let name = enum_value(
                method,
                &value,
                &[
                    "ORIGINAL",
                    "UPPER",
                    "LOWER",
                    "TITLE",
                    "SMALL_CAPS",
                    "SMALL_CAPS_FORCED",
                ],
            )?;
            let case = TextCase::from_units(&units(&name))
                .ok_or_else(|| invalid_value(method, "Invalid enum value"))?;
            {
                let fonts = e.e10.font_manager.borrow();
                assert_text_fonts_loaded(&fonts, method, node)?;
            }
            let patch = crate::e6::with_order(
                CharacterStyleOverride {
                    text_case: Field::Value(case),
                    ..Default::default()
                },
                &["textCase"],
            );
            apply_range_style(e, g, id, start, end, &patch)
        })(),
        _ => return None,
    };
    Some(result.map(|()| V::Undef))
}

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

/// `FIELD_READERS[field]` for one character, whose paragraph style is `paragraph`.
fn field_value(
    node: &SceneNode,
    style: &CharacterStyleOverride,
    paragraph: usize,
    field: &str,
    fonts: &FontManager,
) -> R<V> {
    let text = |prop: &str| text_style_value(fonts, style, prop);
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
    fonts: &FontManager,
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
    let mut value_fields: Vec<(&'static str, V)> = Vec::new();
    if let (Some(variable), Some(value)) = (bound, &resolved) {
        let _ = variable;
        match (string_field, value) {
            (true, VarValue::Str(text)) if field == "fontFamily" => {
                value_fields.push(("fontFamily", V::Str(text.0.clone())));
            }
            (true, VarValue::Str(text)) => {
                // A style variable names a face of the text's family (`faceForStyle`).
                let family = node
                    .font_family
                    .value()
                    .map(|family| String::from_utf16_lossy(&family.0))
                    .unwrap_or_default();
                let face = fonts.face_for_style(&family, &String::from_utf16_lossy(&text.0), None);
                value_fields.push(("fontWeight", V::Num(face.weight)));
                value_fields.push(("italic", V::Bool(face.italic)));
                value_fields.push(("fontStyle", V::Str(face.style.encode_utf16().collect())));
            }
            (false, VarValue::Num(n)) if n.is_finite() && !paragraph_field => match field {
                "fontSize" => value_fields.push(("fontSize", V::Num(n * scale))),
                "fontWeight" => value_fields.push(("fontWeight", V::Num(n * scale))),
                "letterSpacing" => value_fields.push((
                    "letterSpacing",
                    obj(vec![("value", V::Num(n * scale)), ("unit", s("PIXELS"))]),
                )),
                "lineHeight" => value_fields.push((
                    "lineHeight",
                    obj(vec![("value", V::Num(n * scale)), ("unit", s("PIXELS"))]),
                )),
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
        let mut ids: Vec<(String, JsString)> = Vec::new();
        if let V::Obj(entries) = bindings {
            for (key, alias) in entries {
                if let V::Str(id) = alias.get("id") {
                    ids.push((String::from_utf16_lossy(&key), JsString(id)));
                }
            }
        }
        match bound {
            Some(variable) => {
                if let Some(slot) = ids.iter_mut().find(|(name, _)| name == field) {
                    slot.1 = variable.clone();
                } else {
                    ids.push((field.to_owned(), variable.clone()));
                }
            }
            None => {
                ids.retain(|(name, _)| name != field);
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
        let mut value_keys: Vec<&'static str> = Vec::new();
        if bound.is_some() {
            for (name, value) in &value_fields {
                match (*name, value) {
                    ("fontFamily", V::Str(units)) => {
                        style.font_family = Field::Value(JsString(units.clone()));
                        value_keys.push("fontFamily");
                    }
                    ("fontSize", V::Num(n)) => {
                        style.font_size = Field::Value(*n);
                        value_keys.push("fontSize");
                    }
                    ("fontWeight", V::Num(n)) => {
                        style.font_weight = Field::Value(*n);
                        value_keys.push("fontWeight");
                    }
                    ("italic", V::Bool(italic)) => {
                        style.italic = Field::Value(*italic);
                        value_keys.push("italic");
                    }
                    ("fontStyle", V::Str(units)) => {
                        style.font_style = Field::Value(Some(JsString(units.clone())));
                        value_keys.push("fontStyle");
                    }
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
                            style.text_length_orders.letter_spacing =
                                scene_graph::types::KeyOrder(vec!["value", "unit"]);
                            value_keys.push("letterSpacing");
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
                            style.text_length_orders.line_height =
                                scene_graph::types::KeyOrder(vec!["value", "unit"]);
                            value_keys.push("lineHeight");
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
                // `{ ...getStyleAt(node.styleRuns, segment.start).variableBindingScales, [field]: scale }`:
                // a field already scaled keeps its place, a new one appends.
                let existing = node
                    .style_runs
                    .value()
                    .and_then(|runs| {
                        runs.iter()
                            .find(|run| {
                                segment_start >= run.start && segment_start < run.start + run.length
                            })
                            .map(|run| &run.style)
                    })
                    .and_then(|run_style| run_style.variable_binding_scales.value())
                    .map_or_else(Vec::new, |scales| scales.0.clone());
                let mut entries = existing;
                if let Some(slot_entry) = entries.iter_mut().find(|item| item.key() == field) {
                    *slot_entry = entry;
                } else {
                    entries.push(entry);
                }
                style.variable_binding_scales = Field::Value(Scales(entries));
            }
        }
        let mut order: Vec<&'static str> = value_keys;
        order.push("boundVariables");
        if matches!(style.variable_binding_scales, Field::Value(_)) {
            order.push("variableBindingScales");
        }
        let style = crate::e6::with_order(style, &order);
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
pub(super) fn field_values(
    fonts: &FontManager,
    node: &SceneNode,
    field: &str,
    start: f64,
    end: f64,
) -> R<Vec<V>> {
    let styles = crate::e6::character_styles(node, start, end);
    let text: Vec<u16> = node
        .text
        .value()
        .map_or_else(Vec::new, |text| text.0.clone());
    let from = start.max(0.0) as usize;
    let mut paragraph = paragraph_index_at(&text, start);
    let mut values = Vec::with_capacity(styles.len());
    for (offset, style) in styles.iter().enumerate() {
        values.push(field_value(node, style, paragraph, field, fonts)?);
        if text.get(from + offset).copied() == Some(u16::from(b'\n')) {
            paragraph += 1;
        }
    }
    Ok(values)
}

/// `getRangeTextStyle(...)`: the value every character shares, or `mixed`.
pub(super) fn get_range(
    method: &str,
    node: &SceneNode,
    field: &str,
    start: f64,
    end: f64,
    fonts: &FontManager,
) -> R<V> {
    assert_text_range(method, node, start, end)?;
    let values = field_values(fonts, node, field, start, end)?;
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
fn styled_segments(fonts: &FontManager, node: &SceneNode, args: &[V]) -> R<V> {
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
                "in {method}: Property \"{method}\" failed validation: Invalid enum value. Expected {}, received '{name}' at index {index}",
                ORDERED
                    .iter()
                    .map(|name| format!("'{name}'"))
                    .collect::<Vec<_>>()
                    .join(" | ")
            )));
        }
    }
    let provided = |index: usize| !matches!(args.get(index), None | Some(V::Undef));
    let start = provided(1);
    let end = provided(2);
    if start != end {
        return Err(super::error(format!(
            "in {method}: Invalid range. Must provide both 'start' and 'end'"
        )));
    }
    let length = node.text.value().map_or(0, |text| text.0.len()) as f64;
    // `start ?? 0` and `end ?? node.text.length`: `null` is provided and nullish.
    let from = match args.get(1) {
        Some(V::Null) => 0.0,
        Some(value) => js_number(Some(value)),
        None => 0.0,
    };
    let to = match args.get(2) {
        Some(V::Null) => length,
        Some(value) => js_number(Some(value)),
        None => length,
    };
    if start {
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
        .map(|field| field_values(fonts, node, field, from, to))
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
fn all_font_names(fonts: &FontManager, node: &SceneNode, args: &[V]) -> R<V> {
    assert_text_range(
        "getRangeAllFontNames",
        node,
        js_number(args.first()),
        js_number(args.get(1)),
    )?;
    // `getStyledTextSegments(node, ['fontName'], start, end)` defaults an undefined bound.
    let provided = |index: usize| !matches!(args.get(index), None | Some(V::Undef));
    let (has_start, has_end) = (provided(0), provided(1));
    if has_start != has_end {
        return Err(super::error(
            "in getStyledTextSegments: Invalid range. Must provide both 'start' and 'end'",
        ));
    }
    let length = node.text.value().map_or(0, |text| text.0.len()) as f64;
    let from = match args.first() {
        Some(V::Null) => 0.0,
        Some(value) => js_number(Some(value)),
        None => 0.0,
    };
    let to = match args.get(1) {
        Some(V::Null) => length,
        Some(value) => js_number(Some(value)),
        None => length,
    };
    let mut names: Vec<V> = Vec::new();
    for value in field_values(fonts, node, "fontName", from, to)? {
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

/// JS `ToNumber` of a raw range argument, as arithmetic and relational checks coerce it.
fn js_number(value: Option<&V>) -> f64 {
    let Some(value) = value else {
        return f64::NAN;
    };
    js_value::from_marker_json(&value::marker_json(value))
        .ok()
        .and_then(|js| js_value::ops::to_number(&js).ok())
        .unwrap_or(f64::NAN)
}

/// The paragraph range methods and their setter checks.
fn paragraph_call(
    e: &mut Editor,
    g: &mut Graph,
    id: &JsString,
    node: &SceneNode,
    method: &str,
    args: &[V],
) -> R<V> {
    let start = js_number(args.first());
    let end = js_number(args.get(1));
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
            crate::assert_node_editable(g, id)?;
            let options = args.get(2).cloned().unwrap_or(V::Undef);
            let list = match &options {
                // `options.type`: a member read of null or undefined throws in TS.
                V::Undef | V::Null => {
                    return Err(super::type_error(format!(
                        "Cannot read properties of {} (reading 'type')",
                        options.js_string()
                    )));
                }
                V::Obj(fields) => fields
                    .iter()
                    .find(|(k, _)| *k == units("type"))
                    .map(|(_, v)| v.clone())
                    .unwrap_or(V::Undef),
                other => other.get("type"),
            };
            let name = string_of(&list);
            if !matches!(name.as_str(), "NONE" | "ORDERED" | "UNORDERED") {
                return Err(super::error(format!(
                    "in setRangeListOptions: Property \"options\" failed validation: Invalid enum value. Expected 'NONE' | 'ORDERED' | 'UNORDERED', received '{name}' at .type"
                )));
            }
            assert_text_range(method, node, start, end)?;
            {
                let fonts = e.e10.font_manager.borrow();
                assert_text_fonts_loaded(&fonts, method, node)?;
            }
            let list_type = match name.as_str() {
                "ORDERED" => TextListType::Ordered,
                "UNORDERED" => TextListType::Unordered,
                _ => TextListType::None,
            };
            update_paragraphs(e, g, id, node, start, end, |style| {
                with_list_type(style, list_type)
            })?;
            Ok(V::Undef)
        }
        "setRangeIndentation" => {
            crate::assert_node_editable(g, id)?;
            let level = number_arg(args, 2).unwrap_or(f64::NAN);
            if !(level.is_finite() && level.fract() == 0.0) {
                return Err(super::error(
                    "in setRangeIndentation: Property \"indentation\" failed validation: Expected integer, received float",
                ));
            }
            if level < 0.0 {
                return Err(super::error(
                    "in setRangeIndentation: Property \"indentation\" failed validation: Number must be greater than or equal to 0",
                ));
            }
            if level > MAX_LIST_INDENTATION {
                return Err(super::error(format!(
                    "in setRangeIndentation: Property \"indentation\" failed validation: Number must be less than or equal to {}",
                    MAX_LIST_INDENTATION as i64
                )));
            }
            assert_text_range(method, node, start, end)?;
            {
                let fonts = e.e10.font_manager.borrow();
                assert_text_fonts_loaded(&fonts, method, node)?;
            }
            update_paragraphs(e, g, id, node, start, end, |style| {
                with_indentation(style, level)
            })?;
            Ok(V::Undef)
        }
        "setRangeParagraphSpacing" | "setRangeListSpacing" | "setRangeParagraphIndent" => {
            crate::assert_node_editable(g, id)?;
            let value = number_arg(args, 2).unwrap_or(f64::NAN);
            if value.is_nan() || value < 0.0 {
                return Err(super::error(format!(
                    "in {method}: Property \"value\" failed validation: Number must be greater than or equal to 0"
                )));
            }
            assert_text_range(method, node, start, end)?;
            {
                let fonts = e.e10.font_manager.borrow();
                assert_text_fonts_loaded(&fonts, method, node)?;
            }
            let field = match method {
                "setRangeParagraphSpacing" => "paragraphSpacing",
                "setRangeListSpacing" => "listSpacing",
                _ => "paragraphIndent",
            };
            update_paragraphs(e, g, id, node, start, end + 1.0, |style| {
                with_paragraph_spacing(style, field, Some(value))
            })?;
            Ok(V::Undef)
        }
        _ => Err(super::unported(method)),
    }
}

/// The character range methods: getters read through E6's styles, setters take the unloaded-font
/// error after their checks, and paints and links are written without fonts.
fn character_call(e: &mut Editor, g: &mut Graph, id: &JsString, method: &str, args: &[V]) -> R<V> {
    let node = e.raw(g, id)?;
    let start = js_number(args.first());
    let end = js_number(args.get(1));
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
        let fonts_rc = e.e10.font_manager.clone();
        let fonts = fonts_rc.borrow();
        return get_range(method, &node, field, start, end, &fonts);
    }
    if let Some(result) = character_setter(e, g, id, &node, method, start, end, args) {
        return result;
    }
    match method {
        "getRangeAllFontNames" => {
            let fonts_rc = e.e10.font_manager.clone();
            let fonts = fonts_rc.borrow();
            all_font_names(&fonts, &node, args)
        }
        "getStyledTextSegments" => {
            let fonts_rc = e.e10.font_manager.clone();
            let fonts = fonts_rc.borrow();
            styled_segments(&fonts, &node, args)
        }
        "getRangeBoundVariable" => range_bound_variable(&node, args),
        "setRangeBoundVariable" => set_range_bound_variable(e, g, id, &node, args),
        "setRangeTextStyleId"
        | "setRangeTextStyleIdAsync"
        | "setRangeFillStyleId"
        | "setRangeFillStyleIdAsync" => shared_style_range_setter(e, g, id, &node, method, args),
        "getRangeListOptions"
        | "getRangeIndentation"
        | "getRangeParagraphSpacing"
        | "getRangeListSpacing"
        | "getRangeParagraphIndent"
        | "setRangeListOptions"
        | "setRangeIndentation"
        | "setRangeParagraphSpacing"
        | "setRangeListSpacing"
        | "setRangeParagraphIndent" => paragraph_call(e, g, id, &node, method, args),
        "setRangeHyperlink" => {
            assert_text_range(method, &node, start, end)?;
            let value = args.get(2).cloned().unwrap_or(V::Undef);
            let link = hyperlink_target(method, g, &value)?;
            let patch = crate::e6::with_order(
                CharacterStyleOverride {
                    hyperlink: Field::Value(link),
                    ..Default::default()
                },
                &["hyperlink"],
            );
            apply_range_style(e, g, id, start, end, &patch).map(|()| V::Undef)
        }
        "setRangeFills" => {
            assert_text_range(method, &node, start, end)?;
            let fills = args.get(2).cloned().unwrap_or(V::Undef);
            let fills = fills_from_paints(method, &fills)?;
            let style = crate::e6::with_order(
                CharacterStyleOverride {
                    fills: Field::Value(fills),
                    ..Default::default()
                },
                &["fills"],
            );
            apply_range_style(e, g, id, start, end, &style).map(|()| V::Undef)
        }
        "setRangeTextDecorationColor" => {
            assert_text_range(method, &node, start, end)?;
            let value = args.get(2).cloned().unwrap_or(V::Undef);
            let fills = decoration_color_fills(method, &value)?;
            if !range_has_underline(&node, start, end) {
                return Err(super::error(format!(
                    "in {method}: Cannot set text decoration color on a non-underlined text range"
                )));
            }
            let style = crate::e6::with_order(
                CharacterStyleOverride {
                    text_decoration_fills: Field::Value(fills),
                    ..Default::default()
                },
                &["textDecorationFills"],
            );
            apply_range_style(e, g, id, start, end, &style).map(|()| V::Undef)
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

/// `PAINT_TYPES` and `SOLID_PAINT_KEYS` (`accessors/text/ranges.ts`).
const PAINT_TYPES: [&str; 8] = [
    "SOLID",
    "SHADER",
    "GRADIENT_LINEAR",
    "GRADIENT_RADIAL",
    "GRADIENT_ANGULAR",
    "GRADIENT_DIAMOND",
    "IMAGE",
    "VIDEO",
];
const SOLID_PAINT_KEYS: [&str; 6] = [
    "type",
    "color",
    "opacity",
    "visible",
    "blendMode",
    "boundVariables",
];

/// `unitProblem(value, at)`: a number from 0 to 1.
fn unit_problem(value: &V, at: &str) -> Option<String> {
    if let Some(problem) = range_number_problem(value, &format!(" at {at}")) {
        return Some(problem);
    }
    if let V::Num(number) = value {
        if *number < 0.0 {
            return Some(format!("Number must be greater than or equal to 0 at {at}"));
        }
        if *number > 1.0 {
            return Some(format!("Number must be less than or equal to 1 at {at}"));
        }
    }
    None
}

/// `solidPaintProblem(paint, at)`.
fn solid_paint_problem(paint: &V, at: &str) -> Option<String> {
    let color = paint.get("color");
    if matches!(color, V::Undef) {
        return Some(format!("Required value missing at {at}.color"));
    }
    if !object_like(&color) {
        return Some(format!(
            "Expected object, received {} at {at}.color",
            received(&color)
        ));
    }
    for channel in ["r", "g", "b", "a"] {
        let value = color.get(channel);
        if channel == "a" && matches!(value, V::Undef) {
            continue;
        }
        if let Some(problem) = unit_problem(&value, &format!("{at}.color.{channel}")) {
            return Some(problem);
        }
    }
    let opacity = paint.get("opacity");
    if matches!(opacity, V::Undef) {
        return None;
    }
    unit_problem(&opacity, &format!("{at}.opacity"))
}

/// `paintProblem(paint, index)`.
fn paint_problem(paint: &V, index: usize) -> Option<String> {
    if !object_like(paint) {
        return Some(format!(
            "Expected object, received {} at index {index}",
            received(paint)
        ));
    }
    let kind = paint.get("type");
    if !PAINT_TYPES.iter().any(|name| kind.same(&s(name))) {
        let expected = PAINT_TYPES
            .iter()
            .map(|name| format!("'{name}'"))
            .collect::<Vec<_>>()
            .join(" | ");
        return Some(format!(
            "Invalid discriminator value. Expected {expected} at [{index}].type"
        ));
    }
    if kind.same(&s("SOLID")) {
        return solid_paint_problem(paint, &format!("[{index}]"));
    }
    None
}

/// The parsed paints as typed `Fill`s.
fn fills_from_parsed(parsed: Vec<V>) -> R<Vec<scene_graph::types::Fill>> {
    let patch = value::to_patch(&V::Obj(vec![(units("fills"), V::Arr(parsed))]))?;
    for field in patch.0 {
        if let NodeField::Fills(Slot::Value(list)) = field {
            return Ok(list);
        }
    }
    Ok(Vec::new())
}

/// `fillsFromPaints(method, value)` (`accessors/text/ranges.ts:213`).
fn fills_from_paints(method: &str, value: &V) -> R<Vec<scene_graph::types::Fill>> {
    let V::Arr(items) = value else {
        return Err(invalid(
            method,
            &format!("Expected array, received {}", received(value)),
            "value",
        ));
    };
    for (index, paint) in items.iter().enumerate() {
        if let Some(problem) = paint_problem(paint, index) {
            return Err(invalid(method, &problem, "value"));
        }
    }
    let parsed = super::paints::parse_paints(value, method, "value")?;
    fills_from_parsed(parsed)
}

/// `decorationColorFills(method, value)` (`accessors/text/ranges.ts:236`).
fn decoration_color_fills(method: &str, value: &V) -> R<Vec<scene_graph::types::Fill>> {
    let color = match value {
        V::Undef | V::Null => V::Undef,
        other => other.get("value"),
    };
    if color.same(&s("AUTO")) {
        return Ok(Vec::new());
    }
    let mut issues: Vec<String> = Vec::new();
    if !object_like(&color) {
        issues.push(format!(
            "Expected object, received {} at .value",
            received(&color)
        ));
    } else {
        if !color.get("type").same(&s("SOLID")) {
            issues.push("Invalid literal value, expected \"SOLID\" at .value.type".to_owned());
        }
        let paint_color = color.get("color");
        if matches!(paint_color, V::Undef) {
            issues.push("Required value missing at .value.color".to_owned());
        } else if !object_like(&paint_color) {
            issues.push(format!(
                "Expected object, received {} at .value.color",
                received(&paint_color)
            ));
        }
        // `Object.keys(paint).filter(key => !SOLID_PAINT_KEYS.has(key))`.
        if let V::Obj(fields) = &color {
            let unknown: Vec<String> = fields
                .iter()
                .map(|(key, _)| String::from_utf16_lossy(key))
                .filter(|key| !SOLID_PAINT_KEYS.contains(&key.as_str()))
                .map(|key| format!("'{key}'"))
                .collect();
            if !unknown.is_empty() {
                let keys = unknown.join(", ");
                let message = format!("Unrecognized key(s) in object: {keys} at .value");
                if issues.is_empty() {
                    return Err(invalid(method, &message, "textDecorationColor"));
                }
                issues.push(message);
            }
        }
    }
    if issues.is_empty() {
        if let Some(problem) = solid_paint_problem(&color, ".value") {
            return Err(invalid(method, &problem, "textDecorationColor"));
        }
        let parsed =
            super::paints::parse_paints(&V::Arr(vec![color]), method, "textDecorationColor")?;
        return fills_from_parsed(parsed);
    }
    let paint_issues = if issues.len() == 1 {
        format!("  {}", issues[0])
    } else {
        format!(
            "  Multiple issues:\n{}",
            issues
                .iter()
                .map(|issue| format!("    {issue}"))
                .collect::<Vec<_>>()
                .join("\n")
        )
    };
    Err(invalid(
        method,
        &format!(
            "Expected one of the following, but none matched:\n{paint_issues}\n  Invalid literal value, expected \"AUTO\" at .value"
        ),
        "textDecorationColor",
    ))
}

/// `assertTextBindableField(method, field)` (text/bindings.ts): a text field a variable binds.
fn text_bindable_field(method: &str, field: &V) -> R<String> {
    const FIELDS: [&str; 8] = [
        "fontFamily",
        "fontSize",
        "fontStyle",
        "fontWeight",
        "letterSpacing",
        "lineHeight",
        "paragraphSpacing",
        "paragraphIndent",
    ];
    if let V::Str(units) = field {
        let name = String::from_utf16_lossy(units);
        if FIELDS.contains(&name.as_str()) {
            return Ok(name);
        }
    }
    let expected = FIELDS
        .iter()
        .map(|name| format!("'{name}'"))
        .collect::<Vec<_>>()
        .join(" | ");
    Err(super::error(format!(
        "in {method}: Property \"field\" failed validation: Invalid enum value. Expected {expected}, received '{}'",
        string_of(field)
    )))
}

/// The variable id a character's `field` is bound to, or `None`.
fn bound_variable_id(style: &CharacterStyleOverride, field: &str) -> Option<JsString> {
    let bindings = style.bound_variables.value()?;
    for entry in &bindings.0 {
        let (name, slot) = match entry {
            scene_graph::types::TextBoundVariablesEntry::Fontfamily(slot) => ("fontFamily", slot),
            scene_graph::types::TextBoundVariablesEntry::Fontsize(slot) => ("fontSize", slot),
            scene_graph::types::TextBoundVariablesEntry::Fontstyle(slot) => ("fontStyle", slot),
            scene_graph::types::TextBoundVariablesEntry::Fontweight(slot) => ("fontWeight", slot),
            scene_graph::types::TextBoundVariablesEntry::Letterspacing(slot) => {
                ("letterSpacing", slot)
            }
            scene_graph::types::TextBoundVariablesEntry::Lineheight(slot) => ("lineHeight", slot),
            scene_graph::types::TextBoundVariablesEntry::Paragraphindent(slot) => {
                ("paragraphIndent", slot)
            }
            scene_graph::types::TextBoundVariablesEntry::Paragraphspacing(slot) => {
                ("paragraphSpacing", slot)
            }
        };
        if name == field
            && let Slot::Value(id) = slot
            && !id.0.is_empty()
        {
            return Some(id.clone());
        }
    }
    None
}

/// `getRangeBoundVariable(start, end, field)`: the variable every character's field is bound to,
/// `null`, or `mixed`.
fn range_bound_variable(node: &SceneNode, args: &[V]) -> R<V> {
    let method = "getRangeBoundVariable";
    let start = js_number(args.first());
    let end = js_number(args.get(1));
    assert_text_range(method, node, start, end)?;
    let field = text_bindable_field(method, args.get(2).unwrap_or(&V::Undef))?;
    let styles = crate::e6::character_styles(node, start, end);
    let mut ids: Vec<Option<JsString>> = Vec::new();
    for style in &styles {
        let id = bound_variable_id(style, &field);
        let seen = ids.iter().any(|seen| match (seen, &id) {
            (Some(a), Some(b)) => a == b,
            (None, None) => true,
            _ => false,
        });
        if !seen {
            ids.push(id);
        }
    }
    if ids.len() > 1 {
        return Ok(V::Mixed);
    }
    Ok(match ids.first() {
        Some(Some(id)) => obj(vec![
            ("type", s("VARIABLE_ALIAS")),
            ("id", V::Str(id.0.clone())),
        ]),
        _ => V::Null,
    })
}

/// `setRangeBoundVariable(start, end, field, variable)` (`references.ts`).
fn set_range_bound_variable(
    e: &mut Editor,
    g: &mut Graph,
    id: &JsString,
    node: &SceneNode,
    args: &[V],
) -> R<V> {
    let method = "setRangeBoundVariable";
    let field = text_bindable_field(method, args.get(2).unwrap_or(&V::Undef))?;
    let start = js_number(args.first());
    let end = js_number(args.get(1));
    assert_text_range(method, node, start, end)?;
    let variable = args.get(3).cloned().unwrap_or(V::Undef);
    let bound: Option<JsString> = match &variable {
        V::Null => None,
        other => {
            let wanted = match other {
                V::Undef => V::Undef,
                value => value.get("id"),
            };
            let found = wanted
                .as_str()
                .and_then(|id| g.vars().variables().get(&id).cloned());
            let Some(found) = found else {
                return Err(super::error("in setRangeBoundVariable: Variable not found"));
            };
            let expected = if matches!(field.as_str(), "fontFamily" | "fontStyle") {
                "STRING"
            } else {
                "FLOAT"
            };
            let found_type = found.type_.as_str();
            if found_type != expected {
                return Err(super::error(format!(
                    "in setRangeBoundVariable: Cannot bind a {found_type} variable to \"{field}\", which takes {expected}"
                )));
            }
            Some(found.id)
        }
    };
    let (runs, paragraph_value) = {
        let fonts_rc = e.e10.font_manager.clone();
        let fonts = fonts_rc.borrow();
        bind_text_range(&fonts, g, node, start, end, &field, bound.as_ref())?
    };
    apply_text_binding(e, g, id, runs, paragraph_value, &field, start, end)?;
    Ok(V::Undef)
}

/// Writes bound runs through `updateNode` (`editNode`), then the paragraph spacing a bound
/// paragraph field gives the range's paragraphs (`setRangeParagraphSpacing`).
#[expect(
    clippy::too_many_arguments,
    reason = "the range binding carries the editor, graph, runs, paragraph value and range"
)]
pub(super) fn apply_text_binding(
    e: &mut Editor,
    g: &mut Graph,
    id: &JsString,
    runs: Vec<StyleRun>,
    paragraph_value: Option<f64>,
    field: &str,
    start: f64,
    end: f64,
) -> R<()> {
    let patch = NodePatch(vec![NodeField::Styleruns(Slot::Value(runs))]);
    let V::Obj(fields) = value::from_patch(&patch) else {
        return Ok(());
    };
    e.edit_node(g, id, fields)?;
    if let Some(value) = paragraph_value
        && matches!(field, "paragraphSpacing" | "paragraphIndent")
    {
        let fresh = e.raw(g, id)?;
        let method = if field == "paragraphSpacing" {
            "setRangeParagraphSpacing"
        } else {
            "setRangeParagraphIndent"
        };
        assert_text_range(method, &fresh, start, end)?;
        {
            let fonts = e.e10.font_manager.borrow();
            assert_text_fonts_loaded(&fonts, method, &fresh)?;
        }
        update_paragraphs(e, g, id, &fresh, start, end + 1.0, |style| {
            with_paragraph_spacing(style, field, Some(value))
        })?;
    }
    Ok(())
}

/// `rangeSharedStylePatch(graph, kind, styleId)` (`text/bindings.ts`).
pub(crate) fn range_shared_style_patch(
    g: &Graph,
    kind: &str,
    style_id: &JsString,
) -> CharacterStyleOverride {
    let mut style = CharacterStyleOverride::default();
    let key = if kind == "text" {
        style.text_style_id = Field::Value(None);
        "textStyleId"
    } else {
        style.fill_style_id = Field::Value(None);
        "fillStyleId"
    };
    if style_id.0.is_empty() {
        return crate::e6::with_order(style, &[key]);
    }
    let styles = g.get_shared_styles(kind, &mut |_, _| std::cmp::Ordering::Equal);
    let found = styles.into_iter().find(|found| found.id == *style_id);
    let style_node = found.and_then(|found| g.node(&found.node_id).cloned());
    let Some(style_node) = style_node else {
        if kind == "text" {
            style.text_style_id = Field::Value(Some(style_id.clone()));
        } else {
            style.fill_style_id = Field::Value(Some(style_id.clone()));
        }
        return crate::e6::with_order(style, &[key]);
    };
    crate::e6::shared_style_patch(&style_node, kind, style_id)
}

/// `setRangeTextStyleId` / `setRangeFillStyleId` (and their `Async` forms) (`references.ts`).
fn shared_style_range_setter(
    e: &mut Editor,
    g: &mut Graph,
    id: &JsString,
    node: &SceneNode,
    method: &str,
    args: &[V],
) -> R<V> {
    let style_id = args.get(2).cloned().unwrap_or(V::Undef);
    let V::Str(units) = &style_id else {
        return Err(invalid(
            method,
            &format!("Expected string, received {}", received(&style_id)),
            "styleId",
        ));
    };
    let style_id = JsString(units.clone());
    let start = js_number(args.first());
    let end = js_number(args.get(1));
    assert_text_range(method, node, start, end)?;
    let kind = if method.contains("TextStyle") {
        "text"
    } else {
        "fill"
    };
    let patch = range_shared_style_patch(g, kind, &style_id);
    apply_range_style(e, g, id, start, end, &patch)?;
    Ok(V::Undef)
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
