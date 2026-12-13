//! The Rust port of `packages/scene-graph/src/shape-with-text/`: the two size helpers that take
//! plain numbers.

#![forbid(unsafe_code)]

use serde_json::json;

#[path = "geometry.rs"]
mod geometry;

/// JS `Math.min`: NaN if any argument is NaN, and `-0` below `0`.
fn js_min(values: &[f64]) -> f64 {
    values.iter().fold(f64::INFINITY, |low, &v| {
        if low.is_nan() || v.is_nan() {
            f64::NAN
        } else if v < low || (v == low && v.is_sign_negative()) {
            v
        } else {
            low
        }
    })
}

/// Port of `databaseCap` (`packages/scene-graph/src/shape-with-text/fit.ts:4`).
pub fn database_cap(w: f64, h: f64) -> Result<f64, String> {
    Ok(js_min(&[24.0, h * 0.25, w * 0.25]))
}

/// JS `Number(value)` for a value that crossed as JSON.
fn to_number(value: &serde_json::Value) -> f64 {
    match value {
        serde_json::Value::Null => 0.0,
        serde_json::Value::Bool(b) => f64::from(u8::from(*b)),
        serde_json::Value::Number(n) => n.as_f64().unwrap_or(f64::NAN),
        serde_json::Value::String(text) => {
            let s = text.trim();
            if s.is_empty() {
                return 0.0;
            }
            for (prefix, radix) in [
                ("0x", 16),
                ("0X", 16),
                ("0o", 8),
                ("0O", 8),
                ("0b", 2),
                ("0B", 2),
            ] {
                if let Some(digits) = s.strip_prefix(prefix) {
                    return u128::from_str_radix(digits, radix).map_or(f64::NAN, |n| n as f64);
                }
            }
            s.parse::<f64>().unwrap_or(f64::NAN)
        }
        serde_json::Value::Object(o) => o
            .get("$num")
            .and_then(|v| v.as_str())
            .and_then(|text| text.parse::<f64>().ok())
            .unwrap_or(f64::NAN),
        _ => f64::NAN,
    }
}

/// `PolygonOutlineCommand` as the JS object the original builds.
fn commands(list: &[scene_graph::scene::polygon::OutlineCommand]) -> serde_json::Value {
    use scene_graph::scene::polygon::OutlineCommand;
    serde_json::Value::Array(
        list.iter()
            .map(|command| match command {
                OutlineCommand::M(x, y) => json!({ "type": "M", "x": x, "y": y }),
                OutlineCommand::L(x, y) => json!({ "type": "L", "x": x, "y": y }),
                OutlineCommand::C(p) => json!({
                    "type": "C",
                    "x1": p[0],
                    "y1": p[1],
                    "x2": p[2],
                    "y2": p[3],
                    "x": p[4],
                    "y": p[5]
                }),
                OutlineCommand::Z => json!({ "type": "Z" }),
            })
            .collect(),
    )
}

/// The BUILDERS keys, in the object literal's order, for the spread `valueOf` gives back.
const BUILDER_KEYS: [&str; 30] = [
    "SQUARE",
    "ELLIPSE",
    "DIAMOND",
    "TRIANGLE_UP",
    "TRIANGLE_DOWN",
    "ROUNDED_RECTANGLE",
    "PARALLELOGRAM_RIGHT",
    "PARALLELOGRAM_LEFT",
    "ENG_DATABASE",
    "ENG_QUEUE",
    "ENG_FILE",
    "ENG_FOLDER",
    "TRAPEZOID",
    "PREDEFINED_PROCESS",
    "SHIELD",
    "DOCUMENT_SINGLE",
    "DOCUMENT_MULTIPLE",
    "MANUAL_INPUT",
    "HEXAGON",
    "CHEVRON",
    "PENTAGON",
    "OCTAGON",
    "STAR",
    "PLUS",
    "ARROW_RIGHT",
    "ARROW_LEFT",
    "SUMMING_JUNCTION",
    "OR",
    "SPEECH_BUBBLE",
    "INTERNAL_STORAGE",
];

fn undefined_value() -> serde_json::Value {
    json!({ "$undefined": true })
}

/// `BUILDERS[type](w, h, min)` for a name the table finds on `Object.prototype`, then
/// `{ ...geometry, outline: roundCorners(geometry.outline, radius) }` as the original writes it.
fn prototype_builder(name: &str, radius: f64) -> Result<serde_json::Value, String> {
    if name == "__proto__" {
        return Err("TypeError: BUILDERS[type] is not a function".into());
    }
    if !PROTOTYPE_KEYS.contains(&name) {
        return Err("TypeError: BUILDERS[type] is not a function".into());
    }
    if matches!(name, "__defineGetter__" | "__defineSetter__") {
        return Err("TypeError: Object.prototype.__defineGetter__: Expecting function".into());
    }
    // `roundCorners(undefined, radius)` reads `.some` on the missing commands once radius > 0.
    if radius > 0.0 || radius.is_nan() {
        return Err("TypeError: Cannot read properties of undefined (reading 'some')".into());
    }
    let mut geometry = serde_json::Map::new();
    match name {
        "toString" | "toLocaleString" => {
            for (index, unit) in "[object Object]".encode_utf16().enumerate() {
                geometry.insert(index.to_string(), json!(String::from_utf16_lossy(&[unit])));
            }
        }
        "valueOf" => {
            for key in BUILDER_KEYS {
                geometry.insert(key.to_string(), json!({ "$function": key }));
            }
        }
        _ => {}
    }
    let mut out = geometry;
    out.insert("outline".into(), undefined_value());
    Ok(serde_json::Value::Object(out))
}

/// `Object.prototype` names, which `BUILDERS[type]` finds on the plain-object table.
const PROTOTYPE_KEYS: [&str; 12] = [
    "constructor", // recorded-literal: the Object constructor `BUILDERS[type]` finds
    "__proto__",   // recorded-literal: Object.prototype, not callable
    "toString",
    "valueOf",
    "hasOwnProperty",
    "isPrototypeOf",
    "propertyIsEnumerable",
    "toLocaleString",
    "__defineGetter__",
    "__defineSetter__",
    "__lookupGetter__",
    "__lookupSetter__",
];

/// Port of `shapeWithTextGeometry` (`packages/scene-graph/src/shape-with-text/geometry.ts:486`):
/// `BUILDERS[type]` on a key the table does not list throws; a prototype member is called instead
/// and yields an object without an outline, so both commands read `undefined`.
pub fn shape_with_text_geometry(
    r#type: String,
    width: f64,
    height: f64,
    corner_radius: Option<serde_json::Value>,
) -> Result<serde_json::Value, String> {
    let radius = match &corner_radius {
        None => 0.0,
        Some(serde_json::Value::Object(fields)) if fields.contains_key("$undefined") => 0.0,
        Some(value) => to_number(value),
    };
    let units: Vec<u16> = r#type.encode_utf16().collect();
    let Some(kind) = scene_graph::types::ShapeWithTextType::from_units(&units) else {
        return prototype_builder(&r#type, radius);
    };
    let geometry = geometry::shape_with_text_geometry(kind, width, height, radius);
    Ok(json!({
        "outline": commands(&geometry.outline),
        "details": commands(&geometry.details),
    }))
}

/// Port of `parallelogramSlant` (`packages/scene-graph/src/shape-with-text/geometry.ts:142`).
pub fn parallelogram_slant(w: f64, h: f64) -> Result<f64, String> {
    Ok(js_min(&[h * 0.43, w * 0.45]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn follows_math_min() {
        assert_eq!(database_cap(400.0, 400.0), Ok(24.0));
        assert_eq!(parallelogram_slant(100.0, 100.0), Ok(43.0));
        assert!(database_cap(f64::NAN, 1.0).is_ok_and(f64::is_nan));
        assert!(parallelogram_slant(0.0, -0.0).is_ok_and(|v| v == 0.0 && v.is_sign_negative()));
    }
}
