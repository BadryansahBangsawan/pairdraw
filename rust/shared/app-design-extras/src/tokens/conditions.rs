//! `src/app/editor/tokens/conditions.ts`: plain-language presets for a mode's condition, so a
//! designer picks "System is in dark mode" and the stylesheet still gets the exact CSS a
//! developer expects. Presets only write the condition string a mode already stores; anything
//! they do not recognize stays custom CSS.
//!
//! `ModeCondition` is shaped like the TS object (`kind`, optional `width`, optional `css`), and
//! the functions read it with JavaScript's runtime rules for values outside the TS union.

use dom_css_tokens::{
    FeatureCondition, FeatureValue, feature_condition_css, parse_feature_condition,
};
use serde_json::{Map, Value, json};

use crate::number_to_string;

pub const CONDITION_KINDS: [&str; 10] = [
    "manual",
    "dark",
    "light",
    "contrast",
    "reduced-motion",
    "screen-narrower",
    "screen-wider",
    "container-narrower",
    "container-wider",
    "custom",
];

/// The width a new width preset starts at.
const DEFAULT_CONDITION_WIDTH: f64 = 640.0;

/// `ModeCondition`: the preset kind, its width (when a width preset) or its CSS (when custom).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ModeCondition {
    pub kind: Option<String>,
    /// The `width` member when the object has one.
    pub width: Option<Value>,
    /// The `css` member when the object has one.
    pub css: Option<Value>,
}

const FIXED: [(&str, &str, &str); 4] = [
    ("dark", "prefers-color-scheme", "dark"),
    ("light", "prefers-color-scheme", "light"),
    ("contrast", "prefers-contrast", "more"),
    ("reduced-motion", "prefers-reduced-motion", "reduce"),
];

const WIDTH: [(&str, &str, &str); 4] = [
    ("screen-narrower", "media", "max-width"),
    ("screen-wider", "media", "min-width"),
    ("container-narrower", "container", "max-width"),
    ("container-wider", "container", "min-width"),
];

fn wide_kind(kind: &str) -> Option<(&'static str, &'static str)> {
    WIDTH
        .iter()
        .find(|(candidate, _, _)| *candidate == kind)
        .map(|(_, rule, feature)| (*rule, *feature))
}

fn is_fixed_kind(kind: &str) -> bool {
    FIXED.iter().any(|(candidate, _, _)| *candidate == kind)
}

fn keyword(feature: &str, name: &str) -> FeatureCondition {
    FeatureCondition {
        rule: "media".to_owned(),
        feature: feature.to_owned(),
        value: FeatureValue::Keyword {
            name: name.to_owned(),
        },
    }
}

fn same_keyword(query: &FeatureCondition, feature: &str, name: &str) -> bool {
    query.rule == "media"
        && query.feature == feature
        && matches!(&query.value, FeatureValue::Keyword { name: value } if value == name)
}

fn preset_of(query: &FeatureCondition) -> Option<ModeCondition> {
    for (kind, feature, name) in FIXED {
        if same_keyword(query, feature, name) {
            return Some(ModeCondition {
                kind: Some(kind.to_owned()),
                width: None,
                css: None,
            });
        }
    }
    let FeatureValue::Dimension { value, unit } = &query.value else {
        return None;
    };
    if unit != "px" {
        return None;
    }
    let (kind, _, _) = WIDTH
        .iter()
        .find(|(_, rule, feature)| *rule == query.rule && *feature == query.feature)?;
    Some(ModeCondition {
        kind: Some((*kind).to_owned()),
        width: Some(json!(value)),
        css: None,
    })
}

/// JS `String(value)` for the width value in a template string.
fn js_string(value: Option<&Value>) -> String {
    match value {
        None => "undefined".to_owned(),
        Some(Value::Null) => "null".to_owned(),
        Some(Value::Bool(flag)) => flag.to_string(),
        Some(Value::Number(number)) => number_to_string(number.as_f64().unwrap_or(f64::NAN)),
        Some(Value::String(text)) => text.clone(),
        Some(Value::Array(items)) => items
            .iter()
            .map(|item| match item {
                Value::Null => String::new(),
                other => js_string(Some(other)),
            })
            .collect::<Vec<_>>()
            .join(","),
        Some(Value::Object(_)) => "[object Object]".to_owned(),
    }
}

fn css_string_read(self_css: &Option<Value>, method: &str) -> Result<String, String> {
    match self_css.as_ref() {
        Some(Value::String(text)) => Ok(text.clone()),
        Some(Value::Null) => Err(format!(
            "Cannot read properties of null (reading '{method}')"
        )),
        None => Err(format!(
            "Cannot read properties of undefined (reading '{method}')"
        )),
        Some(_) => Err(format!("condition.css.{method} is not a function")),
    }
}

fn is_js_space(character: char) -> bool {
    character.is_whitespace() || character == '\u{feff}'
}

fn js_trim(text: &str) -> &str {
    text.trim_matches(is_js_space)
}

fn js_trim_start(text: &str) -> &str {
    text.trim_start_matches(is_js_space)
}

impl ModeCondition {
    pub fn from_kind(kind: &str) -> Self {
        ModeCondition {
            kind: Some(kind.to_owned()),
            width: None,
            css: None,
        }
    }

    pub fn from_width(kind: &str, width: f64) -> Self {
        ModeCondition {
            kind: Some(kind.to_owned()),
            width: Some(json!(width)),
            css: None,
        }
    }

    pub fn custom(css: &str) -> Self {
        ModeCondition {
            kind: Some("custom".to_owned()),
            width: None,
            css: Some(Value::String(css.to_owned())),
        }
    }

    /// The `{ kind, width?, css? }` JSON form, in the TS object's member order.
    pub fn to_json(&self) -> Value {
        let mut out = Map::new();
        if let Some(kind) = &self.kind {
            out.insert("kind".into(), Value::String(kind.clone()));
        }
        if let Some(width) = &self.width {
            out.insert("width".into(), width.clone());
        }
        if let Some(css) = &self.css {
            out.insert("css".into(), css.clone());
        }
        Value::Object(out)
    }

    /// Reads the script's condition object the way the TS functions read it.
    pub fn from_json(value: &Value) -> ModeCondition {
        let Value::Object(map) = value else {
            return ModeCondition::default();
        };
        ModeCondition {
            kind: map.get("kind").and_then(Value::as_str).map(str::to_owned),
            width: map.get("width").cloned(),
            css: map.get("css").cloned(),
        }
    }
}

/// Reads a stored condition back into the preset that writes it, or custom CSS.
pub fn parse_mode_condition(condition: Option<&str>) -> ModeCondition {
    let css = condition.map(js_trim).unwrap_or("").to_owned();
    if css.is_empty() {
        return ModeCondition::from_kind("manual");
    }
    match parse_feature_condition(&css).and_then(|query| preset_of(&query)) {
        Some(condition) => condition,
        None => ModeCondition::custom(&css),
    }
}

/// The condition to store; `None` keeps the mode switched manually by its attribute.
pub fn mode_condition_css(condition: &ModeCondition) -> Result<Option<String>, String> {
    match condition.kind.as_deref() {
        Some("manual") => Ok(None),
        Some("custom") => {
            let css = css_string_read(&condition.css, "trim")?;
            let css = js_trim(&css);
            Ok((!css.is_empty()).then(|| css.to_owned()))
        }
        Some(kind) if is_fixed_kind(kind) => {
            let (_, feature, name) = FIXED
                .iter()
                .find(|(candidate, _, _)| *candidate == kind)
                .copied()
                .unwrap_or(("", "", ""));
            Ok(Some(feature_condition_css(&keyword(feature, name))))
        }
        Some(kind) if wide_kind(kind).is_some() => {
            let (rule, feature) = wide_kind(kind).unwrap_or(("", ""));
            Ok(Some(format!(
                "@{rule} ({feature}: {}px)",
                js_string(condition.width.as_ref())
            )))
        }
        _ => Ok(Some(format!(
            "@undefined (undefined: {}px)",
            js_string(condition.width.as_ref())
        ))),
    }
}

/// Switching presets keeps what still applies: a width carries over between width presets.
pub fn change_condition_kind(current: &ModeCondition, kind: &str) -> Result<ModeCondition, String> {
    if kind == "custom" {
        let css = mode_condition_css(current)?.unwrap_or_default();
        return Ok(ModeCondition::custom(&css));
    }
    if wide_kind(kind).is_some() {
        let width = current
            .width
            .clone()
            .unwrap_or_else(|| json!(DEFAULT_CONDITION_WIDTH));
        return Ok(ModeCondition {
            kind: Some(kind.to_owned()),
            width: Some(width),
            css: None,
        });
    }
    Ok(ModeCondition::from_kind(kind))
}

/// Whether the browser turns the mode on by itself, rather than an attribute in the page.
pub fn is_automatic_condition(condition: &ModeCondition) -> Result<bool, String> {
    match condition.kind.as_deref() {
        Some("manual") => Ok(false),
        Some("custom") => {
            let css = css_string_read(&condition.css, "trimStart")?;
            Ok(js_trim_start(&css).starts_with('@'))
        }
        _ => Ok(true),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unknown_kinds_follow_js_runtime() {
        let condition = ModeCondition::from_json(&json!({"kind": "other", "width": 42}));
        assert_eq!(
            mode_condition_css(&condition).unwrap().as_deref(),
            Some("@undefined (undefined: 42px)")
        );
        let changed = change_condition_kind(&condition, "aba").unwrap();
        assert_eq!(changed.to_json(), json!({"kind": "aba"}));
        assert!(is_automatic_condition(&condition).unwrap());
    }
}
