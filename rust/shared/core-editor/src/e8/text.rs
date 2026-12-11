//! Text accessors of a node proxy (`figma-api/accessors/text/index.ts`) as far as the driver
//! reaches them: it never loads a font, so a setter that lays the text out again stops at Figma's
//! unloaded-font error once its own arguments pass (`fonts/loaded.ts`), and the font manager knows
//! no family, so a face's name is its standard one (`faceStyleName`, `text/font/names.ts`).

use scene_graph::scene::Graph;
use scene_graph::types::JsString;

use super::value::{self, V, obj, s};
use super::{error, unported};
use crate::{Editor, R};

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
        V::Obj(_) | V::Arr(_) => Ok((value.get("unit"), value.get("value"))),
        V::Node(_) => Err(unported("a text length read from a node proxy")),
        V::Undef | V::Null | V::Num(_) | V::Str(_) | V::Bool(_) => Err(invalid(
            method,
            &format!("Expected object, received {}", received(value)),
            property,
        )),
        _ => Err(unported("a text length of a host value")),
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

/// `spacingProblem(value)`: `value >= 0`, for the values whose number JS reads plainly.
fn spacing_problem(value: &V) -> R<Option<&'static str>> {
    let n = match value {
        V::Num(n) => *n,
        V::Null => 0.0,
        V::Bool(b) => f64::from(u8::from(*b)),
        V::Undef => f64::NAN,
        _ => return Err(unported("a paragraph spacing that is not a number")),
    };
    Ok(if n >= 0.0 {
        None
    } else {
        Some("Number must be greater than or equal to 0")
    })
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
fn unloaded_text_font(method: &str, node: &V) -> String {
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

/// Whether the text has no style runs, so a whole-text style change keeps none.
pub(super) fn has_no_runs(node: &scene_graph::types::SceneNode) -> bool {
    matches!(value::node_field(node, "styleRuns"), V::Arr(runs) if runs.is_empty())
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

/// Whether every character reads the text's own style (`nodeStyle`): no text or no style runs.
pub(super) fn reads_own_style(node: &scene_graph::types::SceneNode) -> bool {
    let empty = |v: V| match v {
        V::Arr(items) => items.is_empty(),
        V::Str(t) => t.is_empty(),
        _ => true,
    };
    empty(value::node_field(node, "text")) || empty(value::node_field(node, "styleRuns"))
}

impl Editor {
    /// Text getters (accessors/text/index.ts) of a text whose characters share its own style.
    pub(super) fn text_get(&mut self, g: &mut Graph, id: &JsString, prop: &str) -> R<V> {
        let node = self.raw(g, id)?;
        let fields = value::node_object(&node);
        let read = |k: &str| fields.get(k);
        let own_style = || -> R<()> {
            if reads_own_style(&node) {
                Ok(())
            } else {
                Err(unported("text styles of a text with style runs"))
            }
        };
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
                        return Err(unported(
                            "paragraph spacing of a text with paragraph styles",
                        ));
                    }
                }
            }
            "fontSize" | "textCase" | "textDecoration" | "letterSpacing" => {
                own_style()?;
                read(prop)
            }
            "fontName" => {
                own_style()?;
                let weight = match read("fontWeight") {
                    V::Num(n) => n,
                    _ => return Err(unported("fontName of a text without a numeric weight")),
                };
                let style = face_name(&read("fontStyle"), weight, italic_of(&fields));
                obj(vec![("family", read("fontFamily")), ("style", s(&style))])
            }
            "fontWeight" => {
                own_style()?;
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
            "lineHeight" => {
                own_style()?;
                match read("lineHeight") {
                    line @ V::Obj(_) => line,
                    _ => obj(vec![("unit", s("AUTO"))]),
                }
            }
            "hyperlink" => {
                own_style()?;
                V::Null
            }
            "textStyleId" => {
                own_style()?;
                match read("textStyleId") {
                    V::Undef | V::Null => s(""),
                    other => other,
                }
            }
            "openTypeFeatures" => {
                own_style()?;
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

    /// Text setters (accessors/text/index.ts): their own checks, then the unloaded-font error.
    pub(super) fn text_set(&mut self, g: &mut Graph, id: &JsString, prop: &str, value: V) -> R<()> {
        match prop {
            "autoRename" => {
                return Self::edit_node(g, id, vec![(value::units("autoRename"), value)]);
            }
            "textStyleId" => {
                // `textStyleChanges(node, { textStyleId })` of a text no range styles.
                let node = self.raw(g, id)?;
                if !has_no_runs(&node) {
                    return Err(unported("textStyleId of a styled text"));
                }
                let stored = if value.truthy() { value } else { V::Null };
                return Self::edit_node(
                    g,
                    id,
                    vec![
                        (value::units("textStyleId"), stored),
                        (value::units("styleRuns"), V::Arr(Vec::new())),
                    ],
                );
            }
            "fontName" | "hyperlink" => {
                return Err(unported(&format!("setting {prop} of a text")));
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
                let V::Num(weight) = value else {
                    return Err(unported("a font weight that is not a number"));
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
