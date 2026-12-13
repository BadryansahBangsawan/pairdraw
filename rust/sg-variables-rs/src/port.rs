//! The Rust port of the pure helpers in `packages/scene-graph/src/variables/`: binding-path
//! parsing, bound number values, binding moves after a list edit, and mode ordering. Every
//! export that takes a `SceneGraph`, a `SceneNode`, a formula or a function stays in TypeScript.
//!
//! The originals run as plain JavaScript, so arguments arrive as JavaScript values
//! ([`jsv::J`]) and fail where the originals do.

#![forbid(unsafe_code)]

mod jsv;

use serde_json::Value;

use crate::js;
use jsv::{J, R, obj, s};

const NUMERIC_FIELDS: [&str; 34] = [
    "opacity",
    "width",
    "height",
    "minWidth",
    "maxWidth",
    "minHeight",
    "maxHeight",
    "x",
    "y",
    "rotation",
    "cornerRadius",
    "topLeftRadius",
    "topRightRadius",
    "bottomLeftRadius",
    "bottomRightRadius",
    "strokeWeight",
    "borderTopWeight",
    "borderBottomWeight",
    "borderLeftWeight",
    "borderRightWeight",
    "fontSize",
    "fontWeight",
    "letterSpacing",
    "lineHeight",
    "paddingLeft",
    "paddingRight",
    "paddingTop",
    "paddingBottom",
    "itemSpacing",
    "counterAxisSpacing",
    "gridRowGap",
    "gridColumnGap",
    "paragraphSpacing",
    "paragraphIndent",
];

fn is_numeric_field(field: &str) -> bool {
    NUMERIC_FIELDS.contains(&field)
}

fn text(value: &Value) -> Option<String> {
    match J::from(value) {
        J::Str(u) => Some(String::from_utf16_lossy(&u)),
        _ => None,
    }
}

/// `^(\d+)$` with JavaScript's ASCII `\d`, read as a number.
fn index_of_digits(part: &str) -> Option<f64> {
    (!part.is_empty() && part.bytes().all(|b| b.is_ascii_digit()))
        .then(|| part.parse::<f64>().ok())
        .flatten()
}

/// The parts of a binding path `<head>/<digits>/<tail...>` whose head is one of `heads`.
fn path<'a>(field: &'a str, heads: &[&str], len: usize) -> Option<(&'a str, f64, Vec<&'a str>)> {
    let parts: Vec<&str> = field.split('/').collect();
    if parts.len() != len || !heads.contains(&parts[0]) {
        return None;
    }
    Some((parts[0], index_of_digits(parts[1])?, parts[2..].to_vec()))
}

fn effect_color(field: &str) -> Option<f64> {
    let (_, index, rest) = path(field, &["effects"], 3)?;
    (rest[0] == "color").then_some(index)
}

fn effect_target(field: &str) -> Option<(f64, &str)> {
    let (_, index, rest) = path(field, &["effects"], 3)?;
    ["radius", "spread", "offsetX", "offsetY"]
        .contains(&rest[0])
        .then_some((index, rest[0]))
}

fn layout_grid_target(field: &str) -> Option<(f64, &str)> {
    let (_, index, rest) = path(field, &["layoutGrids"], 3)?;
    ["count", "gutterSize", "offset", "sectionSize"]
        .contains(&rest[0])
        .then_some((index, rest[0]))
}

fn indexed(index: f64, key: &str, value: &str) -> Value {
    obj(vec![("index", J::Num(index)), (key, s(value))]).to_value()
}

/// Port of `boundNumberValue` (`packages/scene-graph/src/variables/bindings.ts:69`).
pub fn bound_number_value(field: Value, value: Value) -> Result<Value, String> {
    let field = text(&field);
    if matches!(field.as_deref(), Some("lineHeight" | "letterSpacing")) {
        return Ok(obj(vec![("value", J::from(&value)), ("unit", s("PIXELS"))]).to_value());
    }
    Ok(value)
}

/// `list.indexOf(n)` on an array (strict equality) or a string (its text).
fn index_in(list: &J, n: f64) -> R<f64> {
    match list {
        J::Arr(items) => Ok(items
            .iter()
            .position(|item| matches!(item, J::Num(m) if *m == n))
            .map_or(-1.0, |i| i as f64)),
        J::Str(u) => {
            let hay = String::from_utf16_lossy(u);
            let needle = crate::js::number_to_string(n);
            Ok(hay
                .find(&needle)
                .map_or(-1.0, |at| hay[..at].encode_utf16().count() as f64))
        }
        _ => Err(jsv::type_error()),
    }
}

/// Port of `listBindingsAfterEdit` (`packages/scene-graph/src/variables/bindings.ts:413`).
pub fn list_bindings_after_edit(
    bound_variables: Value,
    list: Value,
    sources: Value,
) -> Result<Value, String> {
    let bound = J::from(&bound_variables);
    let sources = J::from(&sources);
    let prefix = format!("{}/", J::from(&list).key());
    if bound.nullish() {
        return Err("TypeError: Cannot convert undefined or null to object".into());
    }
    let mut moved: Vec<(String, J)> = Vec::new();
    let mut set = |key: String, value: J| match moved.iter_mut().find(|(k, _)| *k == key) {
        Some(slot) => slot.1 = value,
        None => moved.push((key, value)),
    };
    for (field, variable_id) in bound.entries() {
        let Some(rest) = field.strip_prefix(&prefix) else {
            set(field, variable_id);
            continue;
        };
        let mut parts = rest.split('/');
        let index = parts.next().unwrap_or("");
        let property: Vec<&str> = parts.collect();
        let next = index_in(&sources, s(index).num())?;
        if next != -1.0 && !property.is_empty() {
            let key = format!(
                "{prefix}{}/{}",
                crate::js::number_to_string(next),
                property.join("/")
            );
            set(key, variable_id);
        }
    }
    Ok(J::Obj(moved).to_value())
}

fn target(found: Option<Value>) -> Result<Value, String> {
    Ok(found.unwrap_or(Value::Null))
}

/// Port of `effectColorBindingTarget` (`packages/scene-graph/src/variables/fields.ts:41`).
pub fn effect_color_binding_target(field: Value) -> Result<Value, String> {
    target(
        text(&field)
            .as_deref()
            .and_then(effect_color)
            .map(|index| obj(vec![("index", J::Num(index))]).to_value()),
    )
}

/// Port of `effectBindingTarget` (`packages/scene-graph/src/variables/fields.ts:52`).
pub fn effect_binding_target(field: Value) -> Result<Value, String> {
    let field = text(&field);
    target(
        field
            .as_deref()
            .and_then(effect_target)
            .map(|(index, part)| indexed(index, "field", part)),
    )
}

/// Port of `layoutGridBindingTarget` (`packages/scene-graph/src/variables/fields.ts:65`).
pub fn layout_grid_binding_target(field: Value) -> Result<Value, String> {
    let field = text(&field);
    target(
        field
            .as_deref()
            .and_then(layout_grid_target)
            .map(|(index, part)| indexed(index, "field", part)),
    )
}

/// Port of `isNumericVariableBindingField` (`packages/scene-graph/src/variables/fields.ts:73`).
pub fn is_numeric_variable_binding_field(field: Value) -> Result<bool, String> {
    Ok(text(&field).is_some_and(|f| {
        is_numeric_field(&f) || effect_target(&f).is_some() || layout_grid_target(&f).is_some()
    }))
}

fn list_target(list: &str, index: f64) -> Vec<(&'static str, J)> {
    vec![
        ("list", s(if list == "fills" { "fills" } else { "strokes" })),
        ("index", J::Num(index)),
    ]
}

/// Port of `paintBindingTarget` (`packages/scene-graph/src/variables/fields.ts:120`).
pub fn paint_binding_target(field: Value) -> Result<Value, String> {
    let found = text(&field).and_then(|f| {
        let (list, index, rest) = path(&f, &["fills", "strokes"], 3)?;
        (rest[0] == "color").then(|| obj(list_target(list, index)).to_value())
    });
    target(found)
}

fn is_identifier(name: &str) -> bool {
    let mut chars = name.bytes();
    chars
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic() || c == b'_')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == b'_')
}

/// Port of `uniformBindingTarget` (`packages/scene-graph/src/variables/fields.ts:138`).
pub fn uniform_binding_target(field: Value) -> Result<Value, String> {
    let found = text(&field).and_then(|f| {
        let (list, index, rest) = path(&f, &["fills", "strokes"], 4)?;
        (rest[0] == "uniforms" && is_identifier(rest[1])).then(|| {
            let mut entries = list_target(list, index);
            entries.push(("name", s(rest[1])));
            obj(entries).to_value()
        })
    });
    target(found)
}

/// es-toolkit 1.52's `compareAscending`: `null`, then `undefined`, after every other value.
fn compare_ascending(a: &J, b: &J) -> f64 {
    let rank = |v: &J| match v {
        J::Null => 1,
        J::Undef => 2,
        _ => 0,
    };
    let (ra, rb) = (rank(a), rank(b));
    if ra != rb {
        return if ra < rb { -1.0 } else { 1.0 };
    }
    if ra != 0 {
        return 0.0;
    }
    if jsv::less_than(a, b) {
        -1.0
    } else if jsv::less_than(b, a) {
        1.0
    } else {
        0.0
    }
}

fn listed_order(collection: &J) -> R<Vec<J>> {
    let modes = collection.get("modes")?;
    let mut items = match &modes {
        J::Arr(items) => items.clone(),
        J::Undef => {
            return Err("TypeError: Cannot read properties of undefined (reading 'slice')".into());
        }
        J::Null => {
            return Err("TypeError: Cannot read properties of null (reading 'slice')".into());
        }
        _ => return Err("TypeError: modes.slice is not a function".into()),
    };
    let mut failed = None;
    let key = |mode: &J| -> R<(J, J)> {
        let position = mode.get("sortPosition")?;
        Ok((J::Bool(!position.truthy()), position.or(s(""))))
    };
    crate::js::sort(&mut items, |a, b| {
        if failed.is_some() {
            return 0.0;
        }
        match (key(a), key(b)) {
            (Ok((a1, a2)), Ok((b1, b2))) => {
                let first = compare_ascending(&a1, &b1);
                if first != 0.0 {
                    first
                } else {
                    compare_ascending(&a2, &b2)
                }
            }
            (Err(e), _) | (_, Err(e)) => {
                failed = Some(e);
                0.0
            }
        }
    });
    match failed {
        Some(e) => Err(e),
        None => Ok(items),
    }
}

/// Port of `tokenNumberFromUnit` (`packages/scene-graph/src/variables/token.ts:10`).
pub fn token_number_from_unit(value: f64, unit: String) -> Result<f64, String> {
    Ok(if unit == "rem" { value * 16.0 } else { value })
}

/// Port of `tokenNumberInUnit` (`packages/scene-graph/src/variables/token.ts:18`).
pub fn token_number_in_unit(value: f64, unit: String) -> Result<f64, String> {
    Ok(if unit == "rem" { value / 16.0 } else { value })
}

/// Port of `runBindingScale` (`packages/scene-graph/src/variables/units.ts:22`): the run's own
/// scale, else the layer's for a size or spacing field, else 1.
pub fn run_binding_scale(node: Value, style: Value, field: Value) -> Result<Value, String> {
    let field = text(&field).unwrap_or_default();
    let style = J::from(&style);
    // `style.variableBindingScales?.[field]`: only the second access is optional.
    let scales = style.get("variableBindingScales")?;
    let own = if scales.nullish() {
        J::Undef
    } else {
        scales.get(&field)?
    };
    if !matches!(own, J::Undef) {
        return Ok(own.to_value());
    }
    if !matches!(field.as_str(), "fontSize" | "letterSpacing" | "lineHeight") {
        return Ok(js::number(1.0));
    }
    let scale = J::from(&node).get("variableBindingScales")?.get(&field)?;
    Ok(if scale.nullish() {
        js::number(1.0)
    } else {
        scale.to_value()
    })
}

/// Port of `modesDefaultFirst` (`packages/scene-graph/src/variables/index.ts:329`).
pub fn modes_default_first(collection: Value) -> Result<Value, String> {
    let collection = J::from(&collection);
    let listed = listed_order(&collection)?;
    let mut defaults = Vec::new();
    let mut rest = Vec::new();
    for mode in listed {
        if jsv::strict_eq(&mode.get("modeId")?, &collection.get("defaultModeId")?) {
            defaults.push(mode);
        } else {
            rest.push(mode);
        }
    }
    defaults.extend(rest);
    Ok(J::Arr(defaults).to_value())
}

/// Port of `modesInListedOrder` (`packages/scene-graph/src/variables/index.ts:341`).
pub fn modes_in_listed_order(collection: Value) -> Result<Value, String> {
    Ok(J::Arr(listed_order(&J::from(&collection))?).to_value())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_binding_paths() {
        assert_eq!(effect_color("effects/12/color"), Some(12.0));
        assert_eq!(effect_color("effects/1a/color"), None);
        assert_eq!(effect_target("effects/0/spread"), Some((0.0, "spread")));
        assert!(is_identifier("_a1") && !is_identifier("1a"));
        assert!(!is_numeric_field("") && is_numeric_field("x"));
    }

    #[test]
    fn nullish_values_sort_last() {
        assert_eq!(compare_ascending(&J::Undef, &J::Num(1.0)), 1.0);
        assert_eq!(compare_ascending(&s("a"), &s("b")), -1.0);
    }
}
