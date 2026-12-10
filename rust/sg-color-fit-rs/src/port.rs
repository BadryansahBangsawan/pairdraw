//! The Rust port of `color-fit.ts` (`fitIntoProfile` in `packages/scene-graph/src/color/management.ts:182`).
//!
//! Uses `shared/culori` for color-space conversions and OKLCH gamut mapping, and `shared/js-value`
//! for JavaScript property access, `ToNumber`, and marker JSON values.

#![forbid(unsafe_code)]

use culori::{Color as Cc, Mode, js_max, js_min};
use js_value::{JsObject, JsValue, ops};

const DISPLAY_P3: &str = "display-p3";

fn to_js(value: &serde_json::Value) -> Result<JsValue, String> {
    js_value::from_marker_json(&value.to_string())
}

fn from_js(value: &JsValue) -> Result<serde_json::Value, String> {
    serde_json::from_str(&js_value::to_marker_json(value)).map_err(|e| e.to_string())
}

fn mode_spec(name: &str) -> Option<(Mode, [&'static str; 3])> {
    Some(match name {
        "rgb" => (Mode::Rgb, ["r", "g", "b"]),
        "p3" => (Mode::P3, ["r", "g", "b"]),
        "oklch" => (Mode::Oklch, ["l", "c", "h"]),
        "oklab" => (Mode::Oklab, ["l", "a", "b"]),
        "lab" => (Mode::Lab, ["l", "a", "b"]),
        "lch" => (Mode::Lch, ["l", "c", "h"]),
        "hsl" => (Mode::Hsl, ["h", "s", "l"]),
        "hwb" => (Mode::Hwb, ["h", "w", "b"]),
        "lrgb" => (Mode::Lrgb, ["r", "g", "b"]),
        "a98" => (Mode::A98, ["r", "g", "b"]),
        "prophoto" => (Mode::Prophoto, ["r", "g", "b"]),
        "rec2020" => (Mode::Rec2020, ["r", "g", "b"]),
        "xyz50" => (Mode::Xyz50, ["x", "y", "z"]),
        "xyz65" => (Mode::Xyz65, ["x", "y", "z"]),
        "jab" => (Mode::Jab, ["j", "a", "b"]),
        "jch" => (Mode::Jch, ["j", "c", "h"]),
        _ => return None,
    })
}

fn read_channel(obj: &JsValue, key: &str) -> Result<Option<f64>, String> {
    match ops::get(obj, key)? {
        JsValue::Undefined => Ok(None),
        other => Ok(Some(ops::to_number(&other)?)),
    }
}

fn exactly_in_profile(c: &Cc, p3: bool) -> [f64; 3] {
    let converted = if p3 {
        culori::to_p3(c)
    } else {
        culori::to_rgb(c)
    };
    [
        converted.c[0].unwrap_or(0.0),
        converted.c[1].unwrap_or(0.0),
        converted.c[2].unwrap_or(0.0),
    ]
}

fn is_inside_profile([r, g, b]: [f64; 3]) -> bool {
    [r, g, b].into_iter().all(|v| (0.0..=1.0).contains(&v))
}

/// Port of `fitColorIntoProfile` (`color-fit.ts:30`), calling `fitIntoProfile`
/// (`packages/scene-graph/src/color/management.ts:182`).
pub fn fit_color_into_profile(
    color: serde_json::Value,
    profile: String,
) -> Result<serde_json::Value, String> {
    let val = to_js(&color)?;
    let p3 = profile == DISPLAY_P3;
    let target_mode = if p3 { Mode::P3 } else { Mode::Rgb };
    let target_name = if p3 { "p3" } else { "rgb" };

    let (cc, alpha_out) = match &val {
        JsValue::Null => {
            return Err("TypeError: Cannot read properties of null (reading 'mode')".into());
        }
        JsValue::Undefined | JsValue::Bool(_) | JsValue::Number(_) | JsValue::BigInt(_) => {
            return Err("TypeError: Cannot read properties of undefined (reading 'r')".into());
        }
        JsValue::String(units) => {
            let s = String::from_utf16_lossy(units);
            let Some(parsed) = culori::parse(&s)? else {
                return Err("TypeError: Cannot read properties of undefined (reading 'r')".into());
            };
            (parsed, JsValue::Number(1.0))
        }
        _ => {
            let mode_val = ops::get(&val, "mode")?;
            let mode_name = match &mode_val {
                JsValue::Undefined => target_name.to_owned(),
                JsValue::String(u) => String::from_utf16_lossy(u),
                _ => {
                    return Err(format!(
                        "TypeError: Cannot read properties of undefined (reading '{target_name}')"
                    ));
                }
            };
            let Some((mode, keys)) = mode_spec(&mode_name) else {
                return Err(format!(
                    "TypeError: Cannot read properties of undefined (reading '{target_name}')"
                ));
            };
            let c0 = read_channel(&val, keys[0])?;
            let c1 = read_channel(&val, keys[1])?;
            let c2 = read_channel(&val, keys[2])?;
            let alpha_raw = ops::get(&val, "alpha")?;
            let alpha_out = match alpha_raw {
                JsValue::Undefined | JsValue::Null => JsValue::Number(1.0),
                other => other,
            };
            let alpha_num = match &alpha_out {
                JsValue::Undefined => None,
                other => Some(ops::to_number(other)?),
            };
            (
                Cc {
                    mode,
                    c: [c0, c1, c2],
                    alpha: alpha_num,
                },
                alpha_out,
            )
        }
    };

    let exact = exactly_in_profile(&cc, p3);
    let clipped = !is_inside_profile(exact);
    let inside = if clipped {
        let mapped = culori::to_gamut(&cc, target_mode);
        exactly_in_profile(&mapped, p3)
    } else {
        exact
    };
    let clamp = |v: f64| js_min(1.0, js_max(0.0, v));
    let [r, g, b] = inside.map(clamp);

    let color_obj: JsObject = [
        ("r", JsValue::Number(r)),
        ("g", JsValue::Number(g)),
        ("b", JsValue::Number(b)),
        ("a", alpha_out),
    ]
    .into_iter()
    .collect();
    let out: JsObject = [
        ("color", JsValue::Object(color_obj)),
        ("clipped", JsValue::Bool(clipped)),
    ]
    .into_iter()
    .collect();
    from_js(&JsValue::Object(out))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn fits_in_gamut_srgb_and_p3() {
        let res = fit_color_into_profile(
            json!({ "mode": "rgb", "r": 0.25, "g": 0.5, "b": 0.75 }),
            "srgb".into(),
        )
        .unwrap_or_default();
        assert_eq!(res["clipped"], json!(false));
        assert_eq!(
            res["color"],
            json!({ "r": 0.25, "g": 0.5, "b": 0.75, "a": 1 })
        );

        let p3 = fit_color_into_profile(
            json!({ "mode": "p3", "r": 1, "g": 0, "b": 0, "alpha": 0.5 }),
            "display-p3".into(),
        )
        .unwrap_or_default();
        assert_eq!(p3["clipped"], json!(false));
        assert_eq!(p3["color"], json!({ "r": 1, "g": 0, "b": 0, "a": 0.5 }));
    }

    #[test]
    fn maps_out_of_gamut_p3_into_srgb() {
        let res = fit_color_into_profile(
            json!({ "mode": "p3", "r": 1, "g": 0, "b": 0 }),
            "srgb".into(),
        )
        .unwrap_or_default();
        assert_eq!(res["clipped"], json!(true));
        let r = res["color"]["r"].as_f64().unwrap_or(0.0);
        let g = res["color"]["g"].as_f64().unwrap_or(1.0);
        let b = res["color"]["b"].as_f64().unwrap_or(1.0);
        assert!((0.0..=1.0).contains(&r));
        assert!((0.0..=1.0).contains(&g));
        assert!((0.0..=1.0).contains(&b));
    }

    #[test]
    fn rejects_null_and_unknown_mode() {
        assert!(
            fit_color_into_profile(serde_json::Value::Null, "srgb".into())
                .is_err_and(|e| e.starts_with("TypeError:"))
        );
        assert!(
            fit_color_into_profile(json!({ "mode": "unknown" }), "display-p3".into())
                .is_err_and(|e| e.contains("reading 'p3'"))
        );
    }
}
