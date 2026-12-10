//! The Rust port of `packages/design-jsx/src/effects.ts`: shadow, blur, noise and texture
//! builders, with CSS colour parsing from `rust/shared/sg-color`.
//!
//! Arguments cross as JavaScript values (`js_value::JsValue`): property reads on `null` or
//! `undefined` throw, object spreads keep V8 key order, and unparsed values pass through as given.

#![forbid(unsafe_code)]

use serde_json::Value;

use crate::js;
use js_value::{JsObject, JsValue as Js, ops};

/// Radius of a shadow or blur that does not set one.
const DEFAULT_EFFECT_RADIUS: f64 = 8.0;
/// Radius of a new texture effect, as Figma's effects panel starts one.
const DEFAULT_TEXTURE_RADIUS: f64 = 4.0;

const BLEND_MODES: [&str; 19] = [
    "NORMAL",
    "DARKEN",
    "MULTIPLY",
    "LINEAR_BURN",
    "COLOR_BURN",
    "LIGHTEN",
    "SCREEN",
    "LINEAR_DODGE",
    "COLOR_DODGE",
    "OVERLAY",
    "SOFT_LIGHT",
    "HARD_LIGHT",
    "DIFFERENCE",
    "EXCLUSION",
    "HUE",
    "SATURATION",
    "COLOR",
    "LUMINOSITY",
    "PASS_THROUGH",
];

fn to_js(value: &Value) -> Result<Js, String> {
    js_value::from_marker_json(&value.to_string())
}

fn from_js(value: &Js) -> Result<Value, String> {
    js::from_json(&js_value::to_marker_json(value))
}

fn options_or_empty(options: &Value) -> Result<Js, String> {
    Ok(match to_js(options)? {
        Js::Undefined => Js::Object(JsObject::new()),
        other => other,
    })
}

fn or_nullish(value: Js, fallback: Js) -> Js {
    if ops::nullish(&value) {
        fallback
    } else {
        value
    }
}

fn color_obj_js(r: f64, g: f64, b: f64, a: Js) -> Js {
    let mut obj = JsObject::new();
    obj.insert("r", Js::Number(r));
    obj.insert("g", Js::Number(g));
    obj.insert("b", Js::Number(b));
    obj.insert("a", a);
    Js::Object(obj)
}

fn color_obj(r: f64, g: f64, b: f64, a: f64) -> Js {
    color_obj_js(r, g, b, Js::Number(a))
}

fn to_color(color: Js) -> Result<Js, String> {
    match color {
        Js::Undefined => Ok(color_obj(0.0, 0.0, 0.0, 0.0)),
        Js::String(units) => {
            let parsed = sg_color::parse_color(String::from_utf16_lossy(&units), None)?;
            to_js(&parsed)
        }
        other => Ok(other),
    }
}

fn parsed_blend_mode(value: &Js) -> Js {
    let Js::String(units) = value else {
        return Js::Undefined;
    };
    let lower = String::from_utf16_lossy(units).to_lowercase();
    BLEND_MODES
        .iter()
        .find(|mode| mode.to_lowercase() == lower)
        .map_or(Js::Undefined, |mode| Js::string(mode))
}

fn spread_js(value: &Js) -> JsObject {
    let mut out = JsObject::new();
    match value {
        Js::Object(o) => {
            for (k, v) in o.iter() {
                out.insert(k, v.clone());
            }
        }
        Js::Array(items) => {
            for (i, item) in items.iter().enumerate() {
                out.insert(&i.to_string(), item.clone());
            }
        }
        Js::String(units) => {
            for (i, &unit) in units.iter().enumerate() {
                out.insert(&i.to_string(), Js::String(vec![unit]));
            }
        }
        Js::Bytes(bytes) | Js::Buffer(bytes) => {
            for (i, &b) in bytes.iter().enumerate() {
                out.insert(&i.to_string(), Js::Number(f64::from(b)));
            }
        }
        _ => {}
    }
    out
}

fn noise_size(size: Js, fallback: f64) -> Js {
    match size {
        Js::Undefined => {
            let mut o = JsObject::new();
            o.insert("x", Js::Number(fallback));
            o.insert("y", Js::Number(fallback));
            Js::Object(o)
        }
        Js::Number(n) => {
            let mut o = JsObject::new();
            o.insert("x", Js::Number(n));
            o.insert("y", Js::Number(n));
            Js::Object(o)
        }
        other => Js::Object(spread_js(&other)),
    }
}

fn shadow_effect(kind: &str, options: Value) -> Result<Value, String> {
    let options = options_or_empty(&options)?;
    let color = to_color(or_nullish(
        ops::get(&options, "color")?,
        Js::string("rgba(0, 0, 0, 0.25)"),
    ))?;
    let offset = match ops::get(&options, "offset")? {
        v if !ops::nullish(&v) => v,
        _ => {
            let mut o = JsObject::new();
            o.insert("x", or_nullish(ops::get(&options, "x")?, Js::Number(0.0)));
            o.insert("y", or_nullish(ops::get(&options, "y")?, Js::Number(4.0)));
            Js::Object(o)
        }
    };
    let mut out = JsObject::new();
    out.insert("type", Js::string(kind));
    out.insert("color", color);
    out.insert("offset", offset);
    out.insert(
        "radius",
        or_nullish(
            ops::get(&options, "radius")?,
            Js::Number(DEFAULT_EFFECT_RADIUS),
        ),
    );
    out.insert(
        "spread",
        or_nullish(ops::get(&options, "spread")?, Js::Number(0.0)),
    );
    out.insert(
        "visible",
        or_nullish(ops::get(&options, "visible")?, Js::Bool(true)),
    );
    out.insert(
        "blendMode",
        parsed_blend_mode(&ops::get(&options, "blendMode")?),
    );
    out.insert(
        "showShadowBehindNode",
        ops::get(&options, "showShadowBehindNode")?,
    );
    from_js(&Js::Object(out))
}

fn blur_effect(kind: &str, radius_or_options: Value) -> Result<Value, String> {
    let given = options_or_empty(&radius_or_options)?;
    let (radius, visible) = if let Js::Number(_) = given {
        (given, Js::Bool(true))
    } else {
        (
            or_nullish(
                ops::get(&given, "radius")?,
                Js::Number(DEFAULT_EFFECT_RADIUS),
            ),
            or_nullish(ops::get(&given, "visible")?, Js::Bool(true)),
        )
    };
    let mut offset = JsObject::new();
    offset.insert("x", Js::Number(0.0));
    offset.insert("y", Js::Number(0.0));
    let mut out = JsObject::new();
    out.insert("type", Js::string(kind));
    out.insert("color", color_obj(0.0, 0.0, 0.0, 0.0));
    out.insert("offset", Js::Object(offset));
    out.insert("radius", radius);
    out.insert("spread", Js::Number(0.0));
    out.insert("visible", visible);
    from_js(&Js::Object(out))
}

/// Port of `dropShadow` (`packages/design-jsx/src/effects.ts:81`).
pub fn drop_shadow(options: serde_json::Value) -> Result<serde_json::Value, String> {
    shadow_effect("DROP_SHADOW", options)
}

/// Port of `innerShadow` (`packages/design-jsx/src/effects.ts:85`).
pub fn inner_shadow(options: serde_json::Value) -> Result<serde_json::Value, String> {
    shadow_effect("INNER_SHADOW", options)
}

/// Port of `layerBlur` (`packages/design-jsx/src/effects.ts:89`).
pub fn layer_blur(radius_or_options: serde_json::Value) -> Result<serde_json::Value, String> {
    blur_effect("LAYER_BLUR", radius_or_options)
}

/// Port of `backgroundBlur` (`packages/design-jsx/src/effects.ts:93`).
pub fn background_blur(radius_or_options: serde_json::Value) -> Result<serde_json::Value, String> {
    blur_effect("BACKGROUND_BLUR", radius_or_options)
}

/// Port of `foregroundBlur` (`packages/design-jsx/src/effects.ts:97`).
pub fn foreground_blur(radius_or_options: serde_json::Value) -> Result<serde_json::Value, String> {
    blur_effect("FOREGROUND_BLUR", radius_or_options)
}

/// Port of `noise` (`packages/design-jsx/src/effects.ts:136`).
pub fn noise(options: serde_json::Value) -> Result<serde_json::Value, String> {
    let options = options_or_empty(&options)?;
    let color = match ops::get(&options, "color")? {
        Js::Undefined => color_obj(0.0, 0.0, 0.0, 0.25),
        other => to_color(other)?,
    };
    let noise_type = or_nullish(ops::get(&options, "noiseType")?, Js::string("MONOTONE"));
    let mut params = JsObject::new();
    params.insert("noiseType", noise_type.clone());
    params.insert(
        "noiseSize",
        noise_size(ops::get(&options, "noiseSize")?, 0.5),
    );
    params.insert(
        "density",
        or_nullish(ops::get(&options, "density")?, Js::Number(1.0)),
    );
    let sec = ops::get(&options, "secondaryColor")?;
    if sec != Js::Undefined {
        params.insert("secondaryColor", to_color(sec)?);
    } else if matches!(&noise_type, Js::String(u) if *u == js_value::units("DUOTONE")) {
        let alpha = ops::get(&color, "a")?;
        params.insert("secondaryColor", color_obj_js(1.0, 1.0, 1.0, alpha));
    }
    let opacity = ops::get(&options, "opacity")?;
    if opacity != Js::Undefined {
        params.insert("opacity", opacity);
    } else if matches!(&noise_type, Js::String(u) if *u == js_value::units("MULTITONE")) {
        params.insert("opacity", ops::get(&color, "a")?);
    }
    let seed = ops::get(&options, "seed")?;
    if seed != Js::Undefined {
        params.insert("seed", seed);
    }
    let mut out = JsObject::new();
    out.insert("type", Js::string("NOISE"));
    out.insert("color", color);
    out.insert(
        "visible",
        or_nullish(ops::get(&options, "visible")?, Js::Bool(true)),
    );
    out.insert("noise", Js::Object(params));
    from_js(&Js::Object(out))
}

/// Port of `texture` (`packages/design-jsx/src/effects.ts:154`).
pub fn texture(options: serde_json::Value) -> Result<serde_json::Value, String> {
    let options = options_or_empty(&options)?;
    let mut params = JsObject::new();
    params.insert(
        "noiseSize",
        noise_size(ops::get(&options, "noiseSize")?, 4.0),
    );
    params.insert(
        "clipToShape",
        or_nullish(ops::get(&options, "clipToShape")?, Js::Bool(false)),
    );
    let seed = ops::get(&options, "seed")?;
    if seed != Js::Undefined {
        params.insert("seed", seed);
    }
    let mut out = JsObject::new();
    out.insert("type", Js::string("TEXTURE"));
    out.insert("color", color_obj(0.0, 0.0, 0.0, 1.0));
    out.insert(
        "radius",
        or_nullish(
            ops::get(&options, "radius")?,
            Js::Number(DEFAULT_TEXTURE_RADIUS),
        ),
    );
    out.insert(
        "visible",
        or_nullish(ops::get(&options, "visible")?, Js::Bool(true)),
    );
    out.insert("texture", Js::Object(params));
    from_js(&Js::Object(out))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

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

    #[test]
    fn shadows_parse_colors_and_blend_modes() {
        let shadow = drop_shadow(json!({ "color": "#ff0000", "blendMode": "multiply" })).unwrap();
        assert_eq!(shadow["type"], "DROP_SHADOW");
        assert_eq!(shadow["color"], json!({ "r": 1, "g": 0, "b": 0, "a": 1 }));
        assert_eq!(shadow["blendMode"], "MULTIPLY");
        assert_eq!(shadow["offset"], json!({ "x": 0, "y": 4 }));
        assert!(inner_shadow(Value::Null).is_err());
    }

    #[test]
    fn noise_defaults_duotone_and_multitone() {
        let duo = noise(json!({ "noiseType": "DUOTONE", "color": "rgba(0, 0, 0, 0.5)" })).unwrap();
        assert_eq!(
            duo["noise"]["secondaryColor"],
            json!({ "r": 1, "g": 1, "b": 1, "a": 0.5 })
        );
        let multi = noise(json!({ "noiseType": "MULTITONE" })).unwrap();
        assert_eq!(multi["noise"]["opacity"], 0.25);
        assert!(noise(json!({ "noiseType": "DUOTONE", "color": null })).is_err());
    }
}
