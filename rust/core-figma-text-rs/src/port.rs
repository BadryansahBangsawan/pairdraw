//! The Rust port of the plain-value helpers of `packages/core/src/figma-api/text/`.
//!
//! The length setters take whatever a script passes (`unknown`), so the value is read as a
//! [`JsValue`]. Every export that takes a `SceneGraph` or a `SceneNode` stays in TypeScript.

#![forbid(unsafe_code)]

use js_value::{JsObject, JsValue as V, ops};

type R<T> = Result<T, String>;

const PIXELS: &str = "PIXELS";
const PERCENT: &str = "PERCENT";

fn arg(value: &serde_json::Value) -> R<V> {
    js_value::from_marker_json(&value.to_string())
}

fn out(value: &V) -> R<serde_json::Value> {
    serde_json::from_str(&js_value::to_marker_json(value)).map_err(|e| format!("Error: {e}"))
}

/// `invalid` (`figma-api/accessors/text/messages.ts`): a plain `Error`.
fn invalid(method: &str, problem: &str, property: &str) -> String {
    format!("in {method}: Property \"{property}\" failed validation: {problem}")
}

/// `received` (`figma-api/accessors/text/messages.ts`).
fn received(value: &V) -> &'static str {
    match value {
        V::Number(n) if n.is_nan() => "nan",
        V::Array(_) => "array",
        V::Null => "null",
        _ => ops::type_of(value),
    }
}

fn amount_problem(amount: &V) -> Option<String> {
    match amount {
        V::Undefined => Some("Required value missing at .value".into()),
        V::Number(n) if !n.is_nan() => None,
        _ => Some(format!(
            "Expected number, received {} at .value",
            received(amount)
        )),
    }
}

/// The `unit` and `value` of a length object, or Figma's complaint when it is not an object.
fn length_object(method: &str, property: &str, value: &V) -> R<(V, V)> {
    if ops::type_of(value) != "object" || matches!(value, V::Null) {
        return Err(invalid(
            method,
            &format!("Expected object, received {}", received(value)),
            property,
        ));
    }
    Ok((ops::get(value, "unit")?, ops::get(value, "value")?))
}

fn is_unit(unit: &V, name: &str) -> bool {
    ops::strict_equals(unit, &V::string(name))
}

fn length(first: (&str, V), second: (&str, V)) -> V {
    V::Object([first, second].into_iter().collect::<JsObject>())
}

/// `pixelLength` (`scene-graph/src/text/lengths.ts`).
fn pixel_length(value: V) -> V {
    length(("value", value), ("unit", V::string(PIXELS)))
}

/// Port of `lineHeightValue` (`packages/core/src/figma-api/text/index.ts:69`).
pub fn line_height_value(value: serde_json::Value) -> Result<Option<serde_json::Value>, String> {
    let value = arg(&value)?;
    match value {
        V::Null => return Ok(None),
        V::Number(_) => return out(&pixel_length(value)).map(Some),
        _ => {}
    }
    let (unit, amount) = length_object("set_lineHeight", "lineHeight", &value)?;
    if is_unit(&unit, "AUTO") {
        return Ok(None);
    }
    if !is_unit(&unit, PIXELS) && !is_unit(&unit, PERCENT) {
        return Err(invalid(
            "set_lineHeight",
            "Expected .unit to be one of the following: PIXELS, PERCENT, AUTO",
            "lineHeight",
        ));
    }
    if let Some(problem) = amount_problem(&amount) {
        return Err(invalid("set_lineHeight", &problem, "lineHeight"));
    }
    out(&length(("unit", unit), ("value", amount))).map(Some)
}

/// Port of `letterSpacingValue` (`packages/core/src/figma-api/text/index.ts:87`).
pub fn letter_spacing_value(value: serde_json::Value) -> Result<serde_json::Value, String> {
    let value = arg(&value)?;
    if let V::Number(_) = value {
        return out(&pixel_length(value));
    }
    let (unit, amount) = length_object("set_letterSpacing", "letterSpacing", &value)?;
    let unit_known = is_unit(&unit, PIXELS) || is_unit(&unit, PERCENT);
    // Figma lists every problem, the value's before the unit's.
    let problems: Vec<String> = [
        amount_problem(&amount),
        (!unit_known)
            .then(|| "Invalid option: expected one of \"PIXELS\"|\"PERCENT\" at .unit".into()),
    ]
    .into_iter()
    .flatten()
    .collect();
    if !problems.is_empty() {
        return Err(invalid(
            "set_letterSpacing",
            &problems.join("\n"),
            "letterSpacing",
        ));
    }
    out(&length(("unit", unit), ("value", amount)))
}

/// Port of `spacingProblem` (`packages/core/src/figma-api/text/index.ts:290`).
pub fn spacing_problem(value: f64) -> Result<Option<String>, String> {
    Ok((value.is_nan() || value < 0.0).then(|| "Number must be greater than or equal to 0".into()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn received_names_values_as_figma_does() {
        assert_eq!(received(&V::Number(f64::NAN)), "nan");
        assert_eq!(received(&V::Array(Vec::new())), "array");
        assert_eq!(received(&V::Null), "null");
        assert_eq!(received(&V::Undefined), "undefined");
    }

    #[test]
    fn spacing_refuses_negative_and_nan() {
        assert_eq!(spacing_problem(0.0), Ok(None));
        assert!(spacing_problem(-1.0).unwrap_or_default().is_some());
        assert!(spacing_problem(f64::NAN).unwrap_or_default().is_some());
    }
}
