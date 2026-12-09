//! The Rust port of the blur and texture builders in `packages/design-jsx/src/effects.ts`.
//!
//! `dropShadow`, `innerShadow` and `noise` stay in TypeScript: they parse colours with
//! `parseColor` from `@pairdraw/scene-graph/color`. The builders run as plain JavaScript, so
//! any value can reach them; the helpers here read it as JavaScript's property access does.

#![forbid(unsafe_code)]

use serde_json::{Map, Value, json};

use crate::js;

/// Radius of a blur that does not set one.
const DEFAULT_EFFECT_RADIUS: i64 = 8;
/// Radius of a new texture effect, as Figma's effects panel starts one.
const DEFAULT_TEXTURE_RADIUS: i64 = 4;

fn is_index(key: &str) -> bool {
    key == "0"
        || (!key.starts_with('0') && !key.is_empty() && key.bytes().all(|b| b.is_ascii_digit()))
}

/// `value[key]`; `None` is `undefined`. Reading from `null` or `undefined` throws.
fn read(value: &Value, key: &str) -> Result<Option<Value>, String> {
    match value {
        Value::Null => Err(format!(
            "TypeError: Cannot read properties of null (reading '{key}')"
        )),
        _ if js::is_undefined(value) => Err(format!(
            "TypeError: Cannot read properties of undefined (reading '{key}')"
        )),
        Value::Object(o) if !is_marker(o) => Ok(o.get(key).cloned()),
        _ => Ok(None),
    }
}

fn is_marker(o: &Map<String, Value>) -> bool {
    o.len() == 1 && o.keys().all(|k| k.starts_with('$'))
}

/// `value ?? fallback` on a property read.
fn or(value: Option<Value>, fallback: Value) -> Value {
    match value {
        Some(v) if !v.is_null() && !js::is_undefined(&v) => v,
        _ => fallback,
    }
}

/// `{ ...value }`: own enumerable properties, integer keys first as V8 orders them.
fn spread(value: &Value) -> Value {
    let mut out = Map::new();
    match value {
        Value::Object(o) if !is_marker(o) => {
            let (mut ints, rest): (Vec<&String>, Vec<&String>) =
                o.keys().partition(|k| is_index(k));
            ints.sort_by(|a, b| a.len().cmp(&b.len()).then_with(|| a.cmp(b)));
            for key in ints.into_iter().chain(rest) {
                out.insert(key.clone(), o[key].clone());
            }
        }
        Value::Array(items) => {
            for (i, item) in items.iter().enumerate() {
                out.insert(i.to_string(), item.clone());
            }
        }
        Value::String(s) => {
            for (i, unit) in s.encode_utf16().enumerate() {
                out.insert(i.to_string(), js::utf16_string(&[unit]));
            }
        }
        _ => {}
    }
    Value::Object(out)
}

fn is_number(value: &Value) -> bool {
    value.is_number() || js::as_number(value).is_some()
}

fn blur_effect(kind: &str, radius_or_options: Value) -> Result<Value, String> {
    let given = if js::is_undefined(&radius_or_options) {
        json!({})
    } else {
        radius_or_options
    };
    let (radius, visible) = if is_number(&given) {
        (Some(given), None)
    } else {
        (read(&given, "radius")?, read(&given, "visible")?)
    };
    Ok(json!({
        "type": kind,
        "color": { "r": 0, "g": 0, "b": 0, "a": 0 },
        "offset": { "x": 0, "y": 0 },
        "radius": or(radius, json!(DEFAULT_EFFECT_RADIUS)),
        "spread": 0,
        "visible": or(visible, json!(true))
    }))
}

fn noise_size(size: Option<Value>) -> Value {
    match size {
        None => json!({ "x": 4, "y": 4 }),
        Some(v) if js::is_undefined(&v) => json!({ "x": 4, "y": 4 }),
        Some(v) if is_number(&v) => json!({ "x": v, "y": v }),
        Some(v) => spread(&v),
    }
}

/// Port of `layerBlur` (`packages/design-jsx/src/effects.ts:93`).
pub fn layer_blur(radius_or_options: serde_json::Value) -> Result<serde_json::Value, String> {
    blur_effect("LAYER_BLUR", radius_or_options)
}

/// Port of `backgroundBlur` (`packages/design-jsx/src/effects.ts:97`).
pub fn background_blur(radius_or_options: serde_json::Value) -> Result<serde_json::Value, String> {
    blur_effect("BACKGROUND_BLUR", radius_or_options)
}

/// Port of `foregroundBlur` (`packages/design-jsx/src/effects.ts:101`).
pub fn foreground_blur(radius_or_options: serde_json::Value) -> Result<serde_json::Value, String> {
    blur_effect("FOREGROUND_BLUR", radius_or_options)
}

/// Port of `texture` (`packages/design-jsx/src/effects.ts:153`).
pub fn texture(options: serde_json::Value) -> Result<serde_json::Value, String> {
    let options = if js::is_undefined(&options) {
        json!({})
    } else {
        options
    };
    let mut params = Map::new();
    params.insert("noiseSize".into(), noise_size(read(&options, "noiseSize")?));
    params.insert(
        "clipToShape".into(),
        or(read(&options, "clipToShape")?, json!(false)),
    );
    if let Some(seed) = read(&options, "seed")?.filter(|s| !js::is_undefined(s)) {
        params.insert("seed".into(), seed);
    }
    Ok(json!({
        "type": "TEXTURE",
        "color": { "r": 0, "g": 0, "b": 0, "a": 1 },
        "radius": or(read(&options, "radius")?, json!(DEFAULT_TEXTURE_RADIUS)),
        "visible": or(read(&options, "visible")?, json!(true)),
        "texture": params
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_number_is_the_blur_radius() {
        assert_eq!(layer_blur(json!(3)).unwrap()["radius"], 3);
        assert_eq!(layer_blur(js::undefined()).unwrap()["radius"], 8);
        assert!(layer_blur(Value::Null).is_err());
    }

    #[test]
    fn texture_keeps_a_seed_and_spreads_sizes() {
        let effect = texture(json!({ "noiseSize": "ab", "seed": 1 })).unwrap();
        assert_eq!(
            effect["texture"]["noiseSize"],
            json!({ "0": "a", "1": "b" })
        );
        assert_eq!(effect["texture"]["seed"], 1);
        assert_eq!(effect["radius"], 4);
    }
}
