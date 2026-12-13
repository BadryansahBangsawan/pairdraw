//! The Rust port of `packages/core/src/geometry/handles/`: the exports that take plain values.
//! Arguments that cross as JSON are read with JS semantics (`port/v.rs`).

#![forbid(unsafe_code)]

mod v;

use ferrigura_jsmath::hypot;
use js_value::ops;

use crate::js;
use v::{R, V, add, arg, clamp, get, num, out, spread};

const FULL_TURN: f64 = 2.0 * std::f64::consts::PI;
const WHOLE_TOLERANCE: f64 = (0.01 * std::f64::consts::PI) / 180.0;

/// Port of `isWholeArc` (`packages/core/src/geometry/handles/arc.ts:32`).
pub fn is_whole_arc(arc: serde_json::Value) -> Result<bool, String> {
    let arc = arg(&arc)?;
    let sweep = num(&arc, "endingAngle")? - num(&arc, "startingAngle")?;
    Ok(sweep.abs() >= FULL_TURN - WHOLE_TOLERANCE)
}

/// `const { startingAngle, endingAngle, innerRadius } = arc`.
fn arc_parts(arc: &V) -> R<[V; 3]> {
    if let js_value::JsValue::Undefined | js_value::JsValue::Null = arc {
        let kind = if matches!(arc, js_value::JsValue::Undefined) {
            "undefined"
        } else {
            "null"
        };
        return Err(format!(
            "TypeError: Cannot destructure property 'startingAngle' of 'arc' as it is {kind}."
        ));
    }
    ops::check_readable(arc, "startingAngle")?;
    Ok([
        get(arc, "startingAngle")?,
        get(arc, "endingAngle")?,
        get(arc, "innerRadius")?,
    ])
}

/// Port of `arcFieldValue` (`packages/core/src/geometry/handles/arc.ts:164`).
pub fn arc_field_value(arc: serde_json::Value, field: String) -> Result<f64, String> {
    let [start, end, inner] = arc_parts(&arg(&arc)?)?;
    let number = ops::to_number;
    let mut value = number(&inner)? * 100.0;
    if field == "start" {
        value = (number(&start)? * 180.0) / std::f64::consts::PI;
    } else if field == "sweep" {
        value = ((number(&end)? - number(&start)?) / FULL_TURN) * 100.0;
    }
    let rounded = js::math_round(value * 10.0) / 10.0;
    Ok(if rounded == 0.0 || rounded.is_nan() {
        0.0
    } else {
        rounded
    })
}

/// Port of `arcWithField` (`packages/core/src/geometry/handles/arc.ts:177`).
pub fn arc_with_field(
    arc: serde_json::Value,
    field: String,
    value: f64,
) -> Result<serde_json::Value, String> {
    if !value.is_finite() {
        return Ok(arc);
    }
    let arc = arg(&arc)?;
    let [start, end, _] = arc_parts(&arc)?;
    let mut next = spread(&arc);
    if field == "ratio" {
        next.insert("innerRadius", V::Number(clamp(value / 100.0, 0.0, 1.0)));
    } else if field == "start" {
        let radians = (value * std::f64::consts::PI) / 180.0;
        let turned = ((radians % FULL_TURN) + FULL_TURN) % FULL_TURN;
        let sum = add(&V::Number(turned), &end)?;
        let ending = ops::to_number(&sum)? - ops::to_number(&start)?;
        next.insert("startingAngle", V::Number(turned));
        next.insert("endingAngle", V::Number(ending));
    } else {
        let sweep = V::Number((clamp(value, -100.0, 100.0) / 100.0) * FULL_TURN);
        next.insert("endingAngle", add(&start, &sweep)?);
    }
    out(&V::Object(next))
}

/// Port of `hitTestShapeHandles` (`packages/core/src/geometry/handles/shape.ts:200`).
pub fn hit_test_shape_handles(
    handles: serde_json::Value,
    screen: serde_json::Value,
) -> Result<Option<serde_json::Value>, String> {
    let handles = arg(&handles)?;
    let handles = match &handles {
        js_value::JsValue::Array(items) => items,
        js_value::JsValue::Undefined | js_value::JsValue::Null => {
            let kind = if matches!(handles, js_value::JsValue::Undefined) {
                "undefined"
            } else {
                "null"
            };
            return Err(format!(
                "TypeError: Cannot read properties of {kind} (reading 'find')"
            ));
        }
        _ => return Err("TypeError: handles.find is not a function".into()),
    };
    let screen = arg(&screen)?;
    for handle in handles {
        let sx = num(&screen, "x")?;
        let point = get(handle, "point")?;
        let px = num(&point, "x")?;
        let sy = num(&screen, "y")?;
        if hypot(sx - px, sy - num(&point, "y")?) <= 7.0 {
            let hit = get(handle, "handle")?;
            return if ops::nullish(&hit) {
                Ok(None)
            } else {
                out(&hit).map(Some)
            };
        }
    }
    Ok(None)
}

fn is_one_of(handle: &serde_json::Value, names: &[&str]) -> bool {
    handle.as_str().is_some_and(|h| names.contains(&h))
}

const ARC_HANDLES: [&str; 3] = ["arcStart", "arcEnd", "arcRatio"];

/// Port of `isArcHandle` (`packages/core/src/geometry/handles/shape.ts:211`).
pub fn is_arc_handle(handle: serde_json::Value) -> Result<bool, String> {
    Ok(is_one_of(&handle, &ARC_HANDLES))
}

/// Port of `isRadiusHandle` (`packages/core/src/geometry/handles/shape.ts:215`).
pub fn is_radius_handle(handle: serde_json::Value) -> Result<bool, String> {
    Ok(!is_one_of(&handle, &["count", "ratio"]) && !is_one_of(&handle, &ARC_HANDLES))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_full_turn_is_whole() {
        let arc = json!({ "startingAngle": 0, "endingAngle": FULL_TURN, "innerRadius": 0 });
        assert_eq!(is_whole_arc(arc.clone()), Ok(true));
        assert_eq!(arc_field_value(arc, "sweep".into()), Ok(100.0));
    }

    #[test]
    fn handle_kinds() {
        assert_eq!(is_arc_handle(json!("arcEnd")), Ok(true));
        assert_eq!(is_radius_handle(json!("count")), Ok(false));
        assert_eq!(is_radius_handle(json!("topLeft")), Ok(true));
    }
}
