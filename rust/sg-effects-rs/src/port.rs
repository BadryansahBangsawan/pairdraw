//! The Rust port of `packages/scene-graph/src/effects.ts`.

#![forbid(unsafe_code)]

mod jsv;

use jsv::J;
use serde_json::{Value, json};

fn fallback_offset(t: &J) -> (f64, f64) {
    if t.is_str("DROP_SHADOW") || t.is_str("INNER_SHADOW") {
        (0.0, 4.0)
    } else {
        (0.0, 0.0)
    }
}

fn has_key(offset: &J, key: &str) -> bool {
    matches!(offset, J::Obj(Value::Object(o)) if o.contains_key(key))
}

/// `component(offset, key, fallback)`.
fn component(offset: &J, key: &str, fallback: f64) -> Result<f64, String> {
    if !has_key(offset, key) {
        return Ok(fallback);
    }
    Ok(match offset.get(key)? {
        J::Num(n) if n.is_finite() => n,
        _ => fallback,
    })
}

/// `finiteOffset(effect)`: a new offset, or `None` when the effect's can stay.
fn finite_offset(effect: &J) -> Result<Option<(f64, f64)>, String> {
    let fallback = fallback_offset(&effect.get("type")?);
    let offset = effect.get("offset")?;
    if !matches!(offset, J::Obj(_)) {
        return Ok(Some(fallback));
    }
    let x = component(&offset, "x", fallback.0)?;
    let y = component(&offset, "y", fallback.1)?;
    if offset.get("x")?.is_num(x) && offset.get("y")?.is_num(y) {
        return Ok(None);
    }
    Ok(Some((x, y)))
}

fn is_offset_effect(effect: &J) -> Result<bool, String> {
    let t = effect.get("type")?;
    Ok(!t.is_str("SHADER") && !t.is_str("NOISE") && !t.is_str("TEXTURE"))
}

/// The effect as `normalizeEffects` keeps it. Every effect `finiteOffset` leaves alone is a
/// stored shadow (its offset is two finite numbers), so the TS filters drop nothing.
fn normalize(effect: &Value) -> Result<Value, String> {
    let j = J::from(effect);
    if !is_offset_effect(&j)? {
        return Ok(effect.clone());
    }
    let Some((x, y)) = finite_offset(&j)? else {
        return Ok(effect.clone());
    };
    let mut copy = j.spread();
    copy.insert(
        "offset".into(),
        json!({ "x": crate::js::number(x), "y": crate::js::number(y) }),
    );
    Ok(Value::Object(copy))
}

/// Port of `isShadowEffect` (`packages/scene-graph/src/effects.ts:82`).
pub fn is_shadow_effect(effect: serde_json::Value) -> Result<bool, String> {
    let t = J::from(&effect).get("type")?;
    Ok(t.is_str("DROP_SHADOW") || t.is_str("INNER_SHADOW"))
}

/// Port of `effectSupportsBinding` (`packages/scene-graph/src/effects.ts:87`).
pub fn effect_supports_binding(effect: serde_json::Value, field: String) -> Result<bool, String> {
    if field == "radius" {
        let t = J::from(&effect).get("type")?;
        return Ok([
            "DROP_SHADOW",
            "INNER_SHADOW",
            "LAYER_BLUR",
            "BACKGROUND_BLUR",
            "FOREGROUND_BLUR",
        ]
        .iter()
        .any(|k| t.is_str(k)));
    }
    is_shadow_effect(effect)
}

/// Port of `normalizeEffects` (`packages/scene-graph/src/effects.ts:102`).
pub fn normalize_effects(
    effects: Vec<serde_json::Value>,
) -> Result<Vec<serde_json::Value>, String> {
    effects.iter().map(normalize).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fills_missing_offsets() {
        let out = normalize_effects(vec![
            json!({ "type": "DROP_SHADOW" }),
            json!({ "type": "LAYER_BLUR", "offset": { "x": 1, "y": 2 } }),
            json!({ "type": "SHADER" }),
        ]);
        assert_eq!(
            out,
            Ok(vec![
                json!({ "type": "DROP_SHADOW", "offset": { "x": 0, "y": 4 } }),
                json!({ "type": "LAYER_BLUR", "offset": { "x": 1, "y": 2 } }),
                json!({ "type": "SHADER" }),
            ])
        );
        assert!(normalize_effects(vec![Value::Null]).is_err());
    }

    #[test]
    fn binding_fields() {
        assert_eq!(
            effect_supports_binding(json!({ "type": "LAYER_BLUR" }), "radius".into()),
            Ok(true)
        );
        assert_eq!(
            effect_supports_binding(json!({ "type": "LAYER_BLUR" }), "color".into()),
            Ok(false)
        );
    }
}
