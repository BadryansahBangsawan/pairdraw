//! `convertEffects` (`packages/fig/src/node-change/paint.ts:285`).

use serde_json::{Map, Value, json};

use crate::rec::{Res, clamp, finite, get, gn, n, num};

/// `finiteWithin(value, fallback, min, max)`.
fn finite_within(value: Option<&Value>, fallback: f64, min: f64, max: f64) -> Value {
    match value.and_then(num) {
        Some(v) if v.is_finite() => n(clamp(v, min, max)),
        _ => n(fallback),
    }
}

fn grain_size(size: Option<&Value>, fallback: (f64, f64)) -> Value {
    let axis = |k: &str, fb: f64| finite_within(size.and_then(|s| gn(s, k)), fb, 0.0, 100.0);
    json!({ "x": axis("x", fallback.0), "y": axis("y", fallback.1) })
}

fn color(value: Option<&Value>) -> Res<Value> {
    fig_paint::convert_color(value)
}

fn seed(e: &Value, params: &mut Map<String, Value>) {
    if let Some(s) = get(e, "seed")
        && finite(Some(s))
    {
        params.insert("seed".into(), s.clone());
    }
}

fn noise(e: &Value) -> Res<Value> {
    let kind = gn(e, "noiseType")
        .cloned()
        .unwrap_or_else(|| json!("MONOTONE"));
    let mut params = Map::new();
    params.insert("noiseType".into(), kind.clone());
    params.insert(
        "noiseSize".into(),
        grain_size(get(e, "noiseSize"), (1.0, 1.0)),
    );
    params.insert(
        "density".into(),
        finite_within(get(e, "density"), 0.0, 0.0, 1.0),
    );
    if kind.as_str() == Some("DUOTONE") {
        params.insert(
            "secondaryColor".into(),
            color(gn(e, "secondaryColor").or_else(|| gn(e, "color")))?,
        );
    }
    if kind.as_str() == Some("MULTITONE") {
        params.insert(
            "opacity".into(),
            finite_within(get(e, "opacity"), 1.0, 0.0, 1.0),
        );
    }
    seed(e, &mut params);
    Ok(Value::Object(params))
}

fn texture(e: &Value) -> Value {
    let mut params = Map::new();
    params.insert(
        "noiseSize".into(),
        grain_size(get(e, "noiseSize"), (1.0, 1.0)),
    );
    params.insert(
        "clipToShape".into(),
        gn(e, "clipToShape").cloned().unwrap_or(json!(true)),
    );
    seed(e, &mut params);
    Value::Object(params)
}

/// `convertEffects(effects)`.
pub fn convert_effects(effects: Option<&Value>) -> Res<Vec<Value>> {
    let Some(effects) = effects.filter(|e| crate::rec::truthy(e)) else {
        return Ok(Vec::new());
    };
    let Some(items) = effects.as_array() else {
        return Err("TypeError: effects.flatMap is not a function".to_owned());
    };
    let mut out = Vec::new();
    for e in items {
        if e.is_null() {
            return Err("TypeError: Cannot read properties of null (reading 'type')".to_owned());
        }
        let Some(kind) = get(e, "type")
            .and_then(Value::as_str)
            .map(|t| fig_paint::modeled_effect_type(t.to_owned()))
            .transpose()?
            .flatten()
        else {
            continue;
        };
        let kind = kind.as_str().unwrap_or_default();
        let blend = gn(e, "blendMode").cloned().unwrap_or(json!("NORMAL"));
        let visible = gn(e, "visible").cloned().unwrap_or(json!(true));
        let mut effect = Map::new();
        effect.insert("type".into(), json!(kind));
        effect.insert("color".into(), color(get(e, "color"))?);
        match kind {
            "NOISE" => {
                effect.insert("visible".into(), visible);
                effect.insert("blendMode".into(), blend);
                effect.insert("noise".into(), noise(e)?);
            }
            "TEXTURE" => {
                effect.insert(
                    "radius".into(),
                    gn(e, "radius").cloned().unwrap_or(json!(0)),
                );
                effect.insert("visible".into(), visible);
                effect.insert("blendMode".into(), blend);
                effect.insert("texture".into(), texture(e));
            }
            _ => {
                effect.insert(
                    "offset".into(),
                    gn(e, "offset")
                        .cloned()
                        .unwrap_or(json!({ "x": 0, "y": 0 })),
                );
                effect.insert(
                    "radius".into(),
                    gn(e, "radius").cloned().unwrap_or(json!(0)),
                );
                effect.insert(
                    "spread".into(),
                    gn(e, "spread").cloned().unwrap_or(json!(0)),
                );
                effect.insert("visible".into(), visible);
                effect.insert("blendMode".into(), blend);
                effect.insert(
                    "showShadowBehindNode".into(),
                    gn(e, "showShadowBehindNode")
                        .cloned()
                        .unwrap_or(json!(true)),
                );
            }
        }
        out.push(Value::Object(effect));
    }
    Ok(out)
}
