//! The Rust port of the plain-value helpers of `packages/core/src/figma-api/`.
//!
//! Exports that take a `SceneGraph`, a `SceneNode` or proxy internals stay in TypeScript.
//! `parseFigmaEffects`, `tryParseFigmaEffects` and `parseFigmaPaints` check their schemas on the
//! shared Valibot mirror (`port/effects.rs`, `port/paints.rs`).

#![forbid(unsafe_code)]

use ferrigura_jsmath::node;
use js_value::{JsObject, JsValue as V, ops};

fn arg(value: &serde_json::Value) -> Result<V, String> {
    js_value::from_marker_json(&value.to_string())
}

fn out(value: &V) -> Result<serde_json::Value, String> {
    serde_json::from_str(&js_value::to_marker_json(value)).map_err(|e| format!("Error: {e}"))
}

fn text(value: &V) -> Result<String, String> {
    Ok(String::from_utf16_lossy(&ops::to_js_string(value)?))
}

// ---- effects.ts ----

/// Port of `firstTextureOnly` (`effects.ts:160`).
pub fn first_texture_only(effects: serde_json::Value) -> Result<serde_json::Value, String> {
    let effects = arg(&effects)?;
    ops::check_readable(&effects, "findIndex")?;
    let V::Array(items) = effects else {
        return Err("TypeError: effects.findIndex is not a function".into());
    };
    let mut first = None;
    let mut textures = Vec::with_capacity(items.len());
    for (index, effect) in items.iter().enumerate() {
        let texture = ops::get(effect, "type")? == V::string("TEXTURE");
        if texture && first.is_none() {
            first = Some(index);
        }
        textures.push(texture);
    }
    let kept = items
        .into_iter()
        .zip(textures)
        .enumerate()
        .filter(|(index, (_, texture))| !texture || first == Some(*index))
        .map(|(_, (effect, _))| effect)
        .collect();
    out(&V::Array(kept))
}

mod effects;
mod paints;

fn outs(values: Vec<V>) -> Result<Vec<serde_json::Value>, String> {
    values.iter().map(out).collect()
}

/// Port of `parseFigmaEffects` (`effects.ts:169`).
pub fn parse_figma_effects(value: serde_json::Value) -> Result<Vec<serde_json::Value>, String> {
    outs(effects::parse(&arg(&value)?)?)
}

/// Port of `tryParseFigmaEffects` (`effects.ts:185`).
pub fn try_parse_figma_effects(
    value: serde_json::Value,
) -> Result<Option<Vec<serde_json::Value>>, String> {
    effects::try_parse(&arg(&value)?).map(outs).transpose()
}

/// Port of `parseFigmaPaints` (`paints.ts:362`).
pub fn parse_figma_paints(
    value: serde_json::Value,
    method: Option<String>,
    property: Option<String>,
) -> Result<Vec<serde_json::Value>, String> {
    let method = method.unwrap_or_else(|| "set_fills".into());
    let property = property.unwrap_or_else(|| "fills".into());
    outs(paints::parse(&arg(&value)?, &method, &property)?)
}

// ---- finite.ts ----

fn setter_message(method: &str, property: &str, problem: &str) -> String {
    format!("in {method}: Property \"{property}\" failed validation: {problem}")
}

/// A plain `Error`: the bindings throw an unprefixed message as `Error`.
fn setter_error(method: &str, property: &str, problem: &str) -> String {
    setter_message(method, property, problem)
}

/// Port of `invalidSetterValue` (`finite.ts:2`): the returned `Error`, as the recording writes it.
pub fn invalid_setter_value(
    method: String,
    property: String,
    problem: String,
) -> Result<serde_json::Value, String> {
    Ok(serde_json::json!({ "$error": setter_message(&method, &property, &problem) }))
}

fn finite(value: &V) -> Option<f64> {
    match value {
        V::Number(n) if n.is_finite() => Some(*n),
        _ => None,
    }
}

fn finite_value(value: &V, property: &str, method: Option<String>) -> Result<f64, String> {
    let method = method.unwrap_or_else(|| format!("set_{property}"));
    finite(value).ok_or_else(|| {
        let problem = text(value).map(|v| format!("Expected number, received {v}"));
        problem.map_or_else(|e| e, |p| setter_error(&method, property, &p))
    })
}

/// Port of `finiteNumber` (`finite.ts:10`).
pub fn finite_number(
    value: serde_json::Value,
    property: String,
    method: Option<String>,
) -> Result<serde_json::Value, String> {
    out(&V::Number(finite_value(&arg(&value)?, &property, method)?))
}

/// Port of `finiteOrNull` (`finite.ts:17`).
pub fn finite_or_null(
    value: serde_json::Value,
    property: String,
    method: Option<String>,
) -> Result<serde_json::Value, String> {
    match arg(&value)? {
        V::Null => out(&V::Null),
        value => out(&V::Number(finite_value(&value, &property, method)?)),
    }
}

/// Port of `layoutGrowChoice` (`finite.ts:26`).
pub fn layout_grow_choice(value: serde_json::Value) -> Result<serde_json::Value, String> {
    match arg(&value)? {
        V::Number(n) if n == 0.0 || n == 1.0 => out(&V::Number(n)),
        _ => Err(setter_error(
            "set_layoutGrow",
            "layoutGrow",
            "Expected one of the following, but none matched:\n  Invalid input: expected 0\n  Invalid input: expected 1",
        )),
    }
}

/// Port of `dashPatternValues` (`finite.ts:37`).
pub fn dash_pattern_values(
    value: serde_json::Value,
    method: Option<String>,
    property: Option<String>,
) -> Result<serde_json::Value, String> {
    let method = method.unwrap_or_else(|| "set_dashPattern".into());
    let property = property.unwrap_or_else(|| "dashPattern".into());
    let value = arg(&value)?;
    let V::Array(dashes) = value else {
        let kind = if value == V::Null {
            "null"
        } else {
            ops::type_of(&value)
        };
        return Err(setter_error(
            &method,
            &property,
            &format!("Expected array, received {kind}"),
        ));
    };
    dashes
        .iter()
        .enumerate()
        .map(|(index, dash)| match finite(dash) {
            Some(n) => Ok(V::Number(n)),
            None => Err(setter_error(
                &method,
                &property,
                &format!("Expected number, received {} at index {index}", text(dash)?),
            )),
        })
        .collect::<Result<_, String>>()
        .and_then(|numbers| out(&V::Array(numbers)))
}

/// `indexedValues` (`finite.ts:69`): a row or the pair of rows, as an array or an indexed object.
fn indexed_values(value: &V, length: usize) -> Result<Option<Vec<V>>, String> {
    Ok(match value {
        V::Array(items) => Some(items.clone()),
        _ if ops::type_of(value) == "object" && *value != V::Null => Some(
            (0..length)
                .map(|index| ops::get(value, &index.to_string()))
                .collect::<Result<_, _>>()?,
        ),
        _ => None,
    })
}

/// Port of `finiteTransform` (`finite.ts:80`).
pub fn finite_transform(
    value: serde_json::Value,
    method: Option<String>,
    property: Option<String>,
) -> Result<serde_json::Value, String> {
    let method = method.unwrap_or_else(|| "set_relativeTransform".into());
    let property = property.unwrap_or_else(|| "relativeTransform".into());
    let Some(rows) = indexed_values(&arg(&value)?, 2)? else {
        return Err(setter_error(
            &method,
            &property,
            "Expected an array of 2 rows",
        ));
    };
    let read = |index: usize| -> Result<V, String> {
        let row = rows.get(index).cloned().unwrap_or(V::Undefined);
        let Some(cells) = indexed_values(&row, 3)? else {
            let problem = format!("Expected an array of 3 at [{index}]");
            return Err(setter_error(&method, &property, &problem));
        };
        let mut numbers = Vec::with_capacity(cells.len());
        for (cell_index, cell) in cells.iter().enumerate() {
            let Some(n) = finite(cell) else {
                let problem = format!(
                    "Expected number, received {} at [{index}][{cell_index}]",
                    text(cell)?
                );
                return Err(setter_error(&method, &property, &problem));
            };
            numbers.push(V::Number(n));
        }
        numbers.resize(3.max(numbers.len()), V::Undefined);
        numbers.truncate(3);
        Ok(V::Array(numbers))
    };
    let first = read(0)?;
    let second = read(1)?;
    out(&V::Object(
        [("first", first), ("second", second)].into_iter().collect(),
    ))
}

// ---- overrides.ts ----

/// `Object.keys(OVERRIDE_FIELD_GROUPS)` (`overrides.ts:101`).
const OVERRIDE_GROUPS: &[&str] = &[
    "fills",
    "strokes",
    "effects",
    "text",
    "size",
    "corners",
    "autoLayout",
    "layoutGrids",
    "clip",
    "appearance",
    "opacity",
];

/// `INSTANCE_SYNC_FIELD_OWNERS` and `INSTANCE_OVERRIDE_FIELDS`, spelled once in the shared graph.
use scene_graph::instance_fields::{
    INSTANCE_OVERRIDE_FIELDS as OVERRIDE_FIELDS, INSTANCE_SYNC_FIELD_OWNERS as SYNC_FIELD_OWNERS,
};

/// Port of `overrideRecordedKeys` (`overrides.ts:625`).
pub fn override_recorded_keys(fields: Vec<String>) -> Result<Vec<String>, String> {
    let mut keys: Vec<String> = Vec::with_capacity(fields.len());
    for field in &fields {
        if !keys.contains(field) {
            keys.push(field.clone());
        }
    }
    for (recorded, owner) in SYNC_FIELD_OWNERS {
        if fields.iter().any(|f| f == owner) && !keys.iter().any(|k| k == recorded) {
            keys.push((*recorded).into());
        }
    }
    Ok(keys)
}

/// Port of `isOverrideMarkerField` (`overrides.ts:634`).
pub fn is_override_marker_field(field: String) -> Result<bool, String> {
    let field = field.as_str();
    Ok(OVERRIDE_GROUPS.contains(&field)
        || OVERRIDE_FIELDS.contains(&field)
        || SYNC_FIELD_OWNERS.iter().any(|(_, owner)| *owner == field))
}

// ---- slots.ts ----

/// The own enumerable properties `{ ...value }` copies.
fn spread(value: &V) -> JsObject {
    let indexed = |items: Vec<V>| {
        items
            .into_iter()
            .enumerate()
            .map(|(i, v)| (i.to_string(), v))
    };
    let entries: Vec<(String, V)> = match value {
        V::Object(object) => {
            return object.clone();
        }
        V::Array(items) => indexed(items.clone()).collect(),
        V::String(units) => indexed(units.iter().map(|u| V::String(vec![*u])).collect()).collect(),
        V::Bytes(bytes) | V::Buffer(bytes) => {
            indexed(bytes.iter().map(|b| V::Number(f64::from(*b))).collect()).collect()
        }
        _ => Vec::new(),
    };
    let mut object = JsObject::new();
    for (key, value) in entries {
        object.insert(&key, value);
    }
    object
}

const SLOT_FLAGS: [&str; 3] = [
    "stretchChildOnInsert",
    "displayEmptyByDefault",
    "allowPreferredValuesOnly",
];

/// Port of `mergeSlotSettings` (`slots.ts:38`).
pub fn merge_slot_settings(
    current: Option<serde_json::Value>,
    changes: serde_json::Value,
) -> Result<serde_json::Value, String> {
    // `DEFAULT_SLOT_SETTINGS` (`scene-graph/src/slots/authoring.ts:8`) under `current`.
    let mut base: JsObject = SLOT_FLAGS
        .iter()
        .map(|flag| (*flag, V::Bool(false)))
        .collect();
    if let Some(current) = current {
        for (key, value) in spread(&arg(&current)?).iter() {
            base.insert(key, value.clone());
        }
    }
    let base_of = |key: &str| base.get(key).cloned().unwrap_or(V::Undefined);
    let changes = arg(&changes)?;
    let mut next = JsObject::new();
    for flag in [
        "stretchChildOnInsert",
        "displayEmptyByDefault",
        "allowPreferredValuesOnly",
    ] {
        let change = ops::get(&changes, flag)?;
        next.insert(
            flag,
            if ops::nullish(&change) {
                base_of(flag)
            } else {
                change
            },
        );
    }
    for key in ["minChildren", "maxChildren"] {
        let count = match ops::get(&changes, key)? {
            V::Null => V::Undefined,
            V::Undefined => base_of(key),
            change => change,
        };
        if count != V::Undefined {
            next.insert(key, count);
        }
    }
    out(&V::Object(next))
}

/// Port of `figmaSlotSettings` (`slots.ts:55`).
pub fn figma_slot_settings(settings: serde_json::Value) -> Result<serde_json::Value, String> {
    let settings = arg(&settings)?;
    let mut result = spread(&settings);
    for key in ["minChildren", "maxChildren"] {
        let count = ops::get(&settings, key)?;
        result.insert(key, if ops::nullish(&count) { V::Null } else { count });
    }
    out(&V::Object(result))
}

// ---- transform.ts ----

/// `matrix[index]` as arithmetic reads it: a missing entry is `undefined`, so NaN.
fn at(matrix: &[f64], index: usize) -> f64 {
    matrix.get(index).copied().unwrap_or(f64::NAN)
}

/// `matrix[index]` as a value: a missing entry stays `undefined`.
fn entry(matrix: &[f64], index: usize) -> V {
    matrix.get(index).map_or(V::Undefined, |n| V::Number(*n))
}

/// `Math.round`.
fn js_round(x: f64) -> f64 {
    if !x.is_finite() || x == 0.0 {
        return x;
    }
    let floor = x.floor();
    let rounded = if x - floor >= 0.5 { floor + 1.0 } else { floor };
    if rounded == 0.0 && x < 0.0 {
        -0.0
    } else {
        rounded
    }
}

/// `figmaRotation` (`geometry/figma.ts:20`).
fn figma_rotation(matrix: &[f64]) -> f64 {
    let degrees = (node::atan2(-at(matrix, 3), at(matrix, 0)) * 180.0) / std::f64::consts::PI;
    let rounded = js_round(degrees * 1e6) / 1e6;
    if (degrees - rounded).abs() < 1e-9 {
        rounded + 0.0
    } else {
        degrees
    }
}

/// `multiply2` (`scene-graph/src/matrix.ts:7`), row-major.
fn multiply(m1: &[f64; 9], m2: &[f64; 9]) -> [f64; 9] {
    let mut product = [0.0; 9];
    for row in 0..3 {
        for col in 0..3 {
            product[row * 3 + col] = m1[row * 3] * m2[col]
                + m1[row * 3 + 1] * m2[3 + col]
                + m1[row * 3 + 2] * m2[6 + col];
        }
    }
    product
}

/// Port of `withFigmaRotation` (`transform.ts:31`).
pub fn with_figma_rotation(matrix: Vec<f64>, degrees: f64) -> Result<serde_json::Value, String> {
    let radians = ((figma_rotation(&matrix) - degrees) * std::f64::consts::PI) / 180.0;
    // `Matrix.rotated(radians)` about the origin.
    let (s, c) = (node::sin(radians), node::cos(radians));
    let turn = [
        c,
        -s,
        s * 0.0 + (1.0 - c) * 0.0,
        s,
        c,
        -s * 0.0 + (1.0 - c) * 0.0,
        0.0,
        0.0,
        1.0,
    ];
    let m = |i| at(&matrix, i);
    let linear = multiply(&turn, &[m(0), m(1), 0.0, m(3), m(4), 0.0, 0.0, 0.0, 1.0]);
    let n = V::Number;
    out(&V::Array(vec![
        n(linear[0]),
        n(linear[1]),
        entry(&matrix, 2),
        n(linear[3]),
        n(linear[4]),
        entry(&matrix, 5),
        n(0.0),
        n(0.0),
        n(1.0),
    ]))
}

/// Port of `withOrigin` (`transform.ts:38`).
pub fn with_origin(matrix: Vec<f64>, x: f64, y: f64) -> Result<serde_json::Value, String> {
    let n = V::Number;
    out(&V::Array(vec![
        entry(&matrix, 0),
        entry(&matrix, 1),
        n(x),
        entry(&matrix, 3),
        entry(&matrix, 4),
        n(y),
        n(0.0),
        n(0.0),
        n(1.0),
    ]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_keeps_negative_zero() {
        assert!(js_round(-0.3).is_sign_negative());
        assert_eq!(js_round(2.5), 3.0);
        assert_eq!(js_round(-2.5), -2.0);
        assert_eq!(js_round(0.49999999999999994), 0.0);
    }

    #[test]
    fn owners_add_their_recorded_keys() {
        let keys = override_recorded_keys(vec!["text".into(), "text".into()]);
        assert_eq!(
            keys,
            Ok(vec![
                "text".into(),
                "textStyleId".into(),
                "styleRuns".into(),
                "textParagraphs".into()
            ])
        );
        assert_eq!(is_override_marker_field("layoutGrids".into()), Ok(true));
        assert_eq!(is_override_marker_field("constructor".into()), Ok(false));
    }

    #[test]
    fn short_rows_read_undefined() {
        let rows = finite_transform(serde_json::json!([[1, 0], [0, 1, 2]]), None, None);
        assert_eq!(
            rows.map(|v| v.to_string()),
            Ok(r#"{"first":[1,0,{"$undefined":true}],"second":[0,1,2]}"#.to_string())
        );
    }
}
