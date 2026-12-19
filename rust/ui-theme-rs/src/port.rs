//! The Rust port of `script.ts`: the accent palette derivation, the stored theme setting and
//! the browser locale match, on the `ui-theme` shared crate.

#![forbid(unsafe_code)]

use serde_json::{Map, Value, json};
use ui_theme::accent::{self, AccentPreference, AccentTheme, Color};
use ui_theme::locale::resolve_browser_locale;
use ui_theme::theme::resolve_app_theme;

fn color_from_json(value: &Value) -> Result<Color, String> {
    let object = value
        .as_object()
        .ok_or_else(|| "invalid input".to_string())?;
    let channel = |key: &str| -> Result<f64, String> {
        object
            .get(key)
            .and_then(Value::as_f64)
            .ok_or_else(|| "invalid input".to_string())
    };
    Ok(Color::new(
        channel("r")?,
        channel("g")?,
        channel("b")?,
        channel("a")?,
    ))
}

fn theme_from_json(value: Option<&Value>) -> Result<AccentTheme, String> {
    value
        .and_then(Value::as_str)
        .and_then(AccentTheme::from_name)
        .ok_or_else(|| "invalid input".to_string())
}

fn preference_from_json(value: Option<&Value>) -> Result<AccentPreference, String> {
    let object = value
        .and_then(Value::as_object)
        .ok_or_else(|| "invalid input".to_string())?;
    let kind = object
        .get("kind")
        .and_then(Value::as_str)
        .ok_or_else(|| "invalid input".to_string())?;
    match kind {
        "preset" => {
            let preset = object
                .get("preset")
                .and_then(Value::as_str)
                .and_then(accent::AccentPreset::from_name)
                .ok_or_else(|| "invalid input".to_string())?;
            Ok(AccentPreference::Preset(preset))
        }
        "custom" => {
            let color = object
                .get("color")
                .and_then(Value::as_str)
                .ok_or_else(|| "invalid input".to_string())?;
            Ok(AccentPreference::Custom(color.to_string()))
        }
        _ => Err("invalid input".to_string()),
    }
}

fn run_op(op: &Map<String, Value>) -> Result<Value, String> {
    let name = op
        .get("op")
        .and_then(Value::as_str)
        .ok_or_else(|| "unknown op".to_string())?;
    match name {
        "accentBaseColor" => {
            let preference = preference_from_json(op.get("preference"))?;
            let color = accent::accent_base_color(&preference).map_err(|_| "invalid input")?;
            Ok(accent::color_value(color))
        }
        "deriveAccentPalette" => {
            let base = color_from_json(op.get("base").ok_or_else(|| "invalid input".to_string())?)?;
            let theme = theme_from_json(op.get("theme"))?;
            let selection = match op.get("selection") {
                None => None,
                Some(value) => Some(color_from_json(value)?),
            };
            let palette = accent::derive_accent_palette(base, theme, selection)
                .map_err(|_| "invalid input")?;
            Ok(palette.to_value())
        }
        "resolveAccentPalette" => {
            let preference = preference_from_json(op.get("preference"))?;
            let theme = theme_from_json(op.get("theme"))?;
            let palette =
                accent::resolve_accent_palette(&preference, theme).map_err(|_| "invalid input")?;
            Ok(palette.to_value())
        }
        "resolveAppTheme" => {
            let prefers_dark = op
                .get("prefersDark")
                .and_then(Value::as_bool)
                .ok_or_else(|| "invalid input".to_string())?;
            let setting = op.get("setting").cloned().unwrap_or(Value::Null);
            Ok(Value::String(
                resolve_app_theme(&setting, prefers_dark)
                    .as_str()
                    .to_string(),
            ))
        }
        "resolveBrowserLocale" => {
            let languages = op
                .get("languages")
                .and_then(Value::as_array)
                .ok_or_else(|| "invalid input".to_string())?;
            let mut tags = Vec::with_capacity(languages.len());
            for language in languages {
                tags.push(
                    language
                        .as_str()
                        .ok_or_else(|| "invalid input".to_string())?
                        .to_string(),
                );
            }
            Ok(Value::String(resolve_browser_locale(&tags).to_string()))
        }
        "tokensDocument" => Ok(ui_theme::tokens::tokens_document()),
        "stringsDocument" => Ok(ui_theme::messages::strings_document()),
        _ => Err("unknown op".to_string()),
    }
}

/// Port of `runUiThemeScript` (`script.ts:84`).
pub fn run_ui_theme_script(script: String) -> Result<String, String> {
    let Ok(parsed) = serde_json::from_str::<Value>(&script) else {
        return Ok(json!({ "error": "invalid script" }).to_string());
    };
    let Some(items) = parsed.as_array() else {
        return Ok(json!({ "error": "invalid script" }).to_string());
    };
    let mut results = Vec::with_capacity(items.len());
    for item in items {
        let Some(op) = item.as_object() else {
            return Ok(json!({ "error": "invalid script" }).to_string());
        };
        match run_op(op) {
            Ok(value) => results.push(value),
            Err(kind) => return Ok(json!({ "error": kind }).to_string()),
        }
    }
    Ok(Value::Array(results).to_string())
}
