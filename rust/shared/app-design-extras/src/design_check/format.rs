//! `src/app/editor/design-check/format.ts`: rule titles and help, per-rule detail text, the
//! colour preview of a finding, the design-memory value a finding offers to allow, and the
//! one-step fix a row offers.

use serde::Serialize;
use serde_json::Value;

use crate::number_to_string;
use crate::text::{format_number, js_number_of, js_string_of, number_at, string_at, ui_message};

const RULE_COPY: [(&str, &str, &str); 23] = [
    (
        "color-contrast",
        "ruleColorContrast",
        "ruleColorContrastHelp",
    ),
    (
        "touch-target-size",
        "ruleTouchTargetSize",
        "ruleTouchTargetSizeHelp",
    ),
    ("min-text-size", "ruleMinTextSize", "ruleMinTextSizeHelp"),
    (
        "consistent-spacing",
        "ruleConsistentSpacing",
        "ruleConsistentSpacingHelp",
    ),
    (
        "consistent-radius",
        "ruleConsistentRadius",
        "ruleConsistentRadiusHelp",
    ),
    (
        "no-hardcoded-colors",
        "ruleNoHardcodedColors",
        "ruleNoHardcodedColorsHelp",
    ),
    (
        "no-unbound-token-values",
        "ruleNoUnboundTokenValues",
        "ruleNoUnboundTokenValuesHelp",
    ),
    (
        "no-default-names",
        "ruleNoDefaultNames",
        "ruleNoDefaultNamesHelp",
    ),
    (
        "prefer-auto-layout",
        "rulePreferAutoLayout",
        "rulePreferAutoLayoutHelp",
    ),
    (
        "text-style-required",
        "ruleTextStyleRequired",
        "ruleTextStyleRequiredHelp",
    ),
    (
        "no-hidden-layers",
        "ruleNoHiddenLayers",
        "ruleNoHiddenLayersHelp",
    ),
    (
        "no-deeply-nested",
        "ruleNoDeeplyNested",
        "ruleNoDeeplyNestedHelp",
    ),
    (
        "no-empty-frames",
        "ruleNoEmptyFrames",
        "ruleNoEmptyFramesHelp",
    ),
    ("pixel-perfect", "rulePixelPerfect", "rulePixelPerfectHelp"),
    ("no-groups", "ruleNoGroups", "ruleNoGroupsHelp"),
    (
        "effect-style-required",
        "ruleEffectStyleRequired",
        "ruleEffectStyleRequiredHelp",
    ),
    (
        "no-mixed-styles",
        "ruleNoMixedStyles",
        "ruleNoMixedStylesHelp",
    ),
    (
        "no-detached-instances",
        "ruleNoDetachedInstances",
        "ruleNoDetachedInstancesHelp",
    ),
    (
        "design-memory-colors",
        "ruleDesignMemoryColors",
        "ruleDesignMemoryColorsHelp",
    ),
    (
        "design-memory-fonts",
        "ruleDesignMemoryFonts",
        "ruleDesignMemoryFontsHelp",
    ),
    (
        "design-memory-font-sizes",
        "ruleDesignMemoryFontSizes",
        "ruleDesignMemoryFontSizesHelp",
    ),
    (
        "design-memory-spacing",
        "ruleDesignMemorySpacing",
        "ruleDesignMemorySpacingHelp",
    ),
    (
        "design-memory-radius",
        "ruleDesignMemoryRadius",
        "ruleDesignMemoryRadiusHelp",
    ),
];

const SPACING_DETAIL: [(&str, &str); 5] = [
    ("itemSpacing", "detailSpacingGap"),
    ("paddingTop", "detailSpacingTop"),
    ("paddingRight", "detailSpacingRight"),
    ("paddingBottom", "detailSpacingBottom"),
    ("paddingLeft", "detailSpacingLeft"),
];

/// Figma's geometry field labels, which stay untranslated across its locales.
const GEOMETRY_LABELS: [(&str, &str); 4] =
    [("x", "X"), ("y", "Y"), ("width", "W"), ("height", "H")];

/// Full radius, the pill shape Figma writes for a corner radius larger than the layer.
pub const FULL_RADIUS: f64 = 9999.0;

/// The design memory groups (`DESIGN_MEMORY_GROUPS`, `scene-graph/design-memory`).
const DESIGN_MEMORY_GROUPS: [&str; 5] = ["colors", "fonts", "fontSizes", "spacing", "radius"];

/// The `designCheck` messages object (`useDesignCheckMessages`), by the interface language.
#[derive(Clone, Debug)]
pub struct DesignCheckMessages {
    pub locale: String,
}

impl DesignCheckMessages {
    pub fn new(locale: &str) -> Self {
        DesignCheckMessages {
            locale: locale.to_owned(),
        }
    }

    fn text(&self, key: &str) -> String {
        ui_message("designCheck", key, &self.locale, &[]).unwrap_or_default()
    }

    fn param(&self, key: &str, name: &str, value: String) -> String {
        ui_message("designCheck", key, &self.locale, &[(name, value)]).unwrap_or_default()
    }

    fn number(&self, value: f64) -> String {
        format_number(value, &self.locale)
    }
}

fn rule_copy(rule_id: &str) -> Option<(&'static str, &'static str)> {
    RULE_COPY
        .iter()
        .find(|(id, _, _)| *id == rule_id)
        .map(|(_, title, help)| (*title, *help))
}

/// The last two segments of a grouped variable name: `Colors/Blue/600` reads as `Blue/600`.
fn short_variable_name(name: &str) -> String {
    let segments: Vec<&str> = name.split('/').collect();
    if segments.len() > 2 {
        segments[segments.len() - 2..].join("/")
    } else {
        name.to_owned()
    }
}

fn rule_id(issue: &Value) -> &str {
    issue.get("ruleId").and_then(Value::as_str).unwrap_or("")
}

/// Rules without copy, such as custom rules, fall back to their id and raw message.
pub fn rule_title(rule_id: &str, messages: &DesignCheckMessages) -> String {
    match rule_copy(rule_id) {
        Some((title, _)) => messages.text(title),
        None => rule_id.to_owned(),
    }
}

pub fn rule_help(rule_id: &str, messages: &DesignCheckMessages) -> Option<String> {
    rule_copy(rule_id).map(|(_, help)| messages.text(help))
}

/// The value that makes this finding different from others of the same rule.
pub fn issue_detail(issue: &Value, messages: &DesignCheckMessages) -> Option<String> {
    let px = |value: Option<f64>| {
        value.map_or_else(String::new, |value| {
            format!("{} px", messages.number(value))
        })
    };
    match rule_id(issue) {
        "color-contrast" => {
            let ratio = number_at(issue, "ratio")?;
            Some(format!("{}:1", messages.number(ratio)))
        }
        "touch-target-size" => {
            let width = number_at(issue, "width")?;
            let height = number_at(issue, "height")?;
            Some(format!(
                "{} × {}",
                messages.number(width),
                messages.number(height)
            ))
        }
        "min-text-size" => {
            let text = px(number_at(issue, "fontSize"));
            (!text.is_empty()).then_some(text)
        }
        "consistent-radius" => {
            let text = px(number_at(issue, "radius"));
            (!text.is_empty()).then_some(text)
        }
        "consistent-spacing" => {
            let property = string_at(issue, "property").unwrap_or_default();
            let key = SPACING_DETAIL
                .iter()
                .find(|(name, _)| *name == property)
                .map(|(_, key)| *key);
            let value = number_at(issue, "value")?;
            let key = key?;
            Some(messages.param(key, "value", messages.number(value)))
        }
        "no-hardcoded-colors" => {
            let name = string_at(issue, "variableName")?;
            if name.is_empty() {
                return None;
            }
            let variable = short_variable_name(&name);
            if string_at(issue, "paint").as_deref() == Some("stroke") {
                Some(messages.param("detailStrokeColor", "variable", variable))
            } else {
                Some(variable)
            }
        }
        "no-unbound-token-values" => {
            let name = string_at(issue, "variableName")?;
            (!name.is_empty()).then(|| short_variable_name(&name))
        }
        "prefer-auto-layout" => {
            let children = number_at(issue, "children")?;
            Some(messages.param("detailChildren", "children", number_to_string(children)))
        }
        "no-deeply-nested" => {
            let depth = number_at(issue, "depth")?;
            Some(messages.param("detailDepth", "depth", number_to_string(depth)))
        }
        "design-memory-colors" | "design-memory-fonts" => string_at(issue, "value"),
        "design-memory-font-sizes" | "design-memory-spacing" | "design-memory-radius" => {
            let text = px(number_at(issue, "value"));
            (!text.is_empty()).then_some(text)
        }
        "pixel-perfect" => {
            let parts: Vec<String> = GEOMETRY_LABELS
                .iter()
                .filter_map(|(key, label)| {
                    number_at(issue, key).map(|value| format!("{label} {}", messages.number(value)))
                })
                .collect();
            (!parts.is_empty()).then(|| parts.join(", "))
        }
        _ => {
            if rule_copy(rule_id(issue)).is_some() {
                None
            } else {
                issue
                    .get("message")
                    .and_then(Value::as_str)
                    .map(str::to_owned)
            }
        }
    }
}

/// A preview of the colors a finding is about: the paint, or text on its background.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum IssueSwatch {
    Color {
        color: String,
    },
    Contrast {
        foreground: String,
        background: String,
    },
}

pub fn issue_swatch(issue: &Value) -> Option<IssueSwatch> {
    match rule_id(issue) {
        "no-hardcoded-colors" => {
            let color = string_at(issue, "color")?;
            (!color.is_empty()).then_some(IssueSwatch::Color { color })
        }
        "design-memory-colors" => {
            let color = string_at(issue, "value")?;
            (!color.is_empty()).then_some(IssueSwatch::Color { color })
        }
        "color-contrast" => {
            let foreground = string_at(issue, "foreground")?;
            let background = string_at(issue, "background")?;
            (!foreground.is_empty() && !background.is_empty()).then_some(IssueSwatch::Contrast {
                foreground,
                background,
            })
        }
        _ => None,
    }
}

/// The design memory value a finding offers to allow, for the memory's own rules.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Allowance {
    pub group: String,
    pub value: Value,
}

pub fn issue_allowance(issue: &Value) -> Option<Allowance> {
    let id = rule_id(issue);
    if !id.starts_with("design-memory-") {
        return None;
    }
    let group = string_at(issue, "group")?;
    if group.is_empty() || !DESIGN_MEMORY_GROUPS.contains(&group.as_str()) {
        return None;
    }
    let data = issue.get("data")?.as_object()?;
    let value = data.get("value")?;
    Some(Allowance {
        group,
        value: value.clone(),
    })
}

/// The one-step fix a row offers: the rule's safe fix, or else its first suggestion.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct LintFixRequest {
    #[serde(rename = "nodeId", skip_serializing_if = "Option::is_none")]
    pub node_id: Option<Value>,
    pub fix: Value,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct IssueAction {
    pub request: LintFixRequest,
    pub label: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kind: Option<Value>,
}

/// `Object.entries(value)`: `Err` for null/undefined, strings split by code point, arrays by index.
fn object_entries(value: Option<&Value>) -> Result<Vec<(String, Value)>, String> {
    match value {
        None | Some(Value::Null) => Err("Cannot convert undefined or null to object".to_owned()),
        Some(Value::Object(map)) => Ok(map
            .iter()
            .map(|(key, item)| (key.clone(), item.clone()))
            .collect()),
        Some(Value::Array(items)) => Ok(items
            .iter()
            .enumerate()
            .map(|(index, item)| (index.to_string(), item.clone()))
            .collect()),
        Some(Value::String(text)) => Ok(text
            .chars()
            .enumerate()
            .map(|(index, c)| (index.to_string(), Value::String(c.to_string())))
            .collect()),
        Some(_) => Ok(Vec::new()),
    }
}

fn fix_label(fix: &Value, messages: &DesignCheckMessages) -> Result<String, String> {
    let kind = fix.as_object().and_then(|map| map.get("kind"));
    if kind.and_then(Value::as_str) == Some("bind-variable") {
        let variable = fix.as_object().and_then(|map| map.get("variableName"));
        return Ok(messages.param("bindVariable", "variable", js_string_of(variable)));
    }
    if kind.and_then(Value::as_str) == Some("convert-to-frame") {
        return Ok(messages.text("fixConvertToFrame"));
    }
    if kind.and_then(Value::as_str) == Some("delete") {
        return Ok(messages.text("fixDeleteLayer"));
    }
    let changes = object_entries(fix.as_object().and_then(|map| map.get("changes")))?;
    // Geometry changes only come from rounding to whole pixels.
    if changes.len() != 1
        || changes
            .iter()
            .any(|(property, _)| GEOMETRY_LABELS.iter().any(|(key, _)| key == property))
    {
        return Ok(messages.text("fixRoundPixels"));
    }
    let Some((property, value)) = changes.first() else {
        return Ok(messages.text("fixRoundPixels"));
    };
    if property == "cornerRadius" && value.as_f64() == Some(FULL_RADIUS) {
        return Ok(messages.text("fixFullRadius"));
    }
    let number = js_number_of(Some(value));
    Ok(messages.param(
        "fixUseValue",
        "value",
        format!("{} px", messages.number(number)),
    ))
}

pub fn issue_action(
    issue: &Value,
    messages: &DesignCheckMessages,
) -> Result<Option<IssueAction>, String> {
    let fix = match issue.as_object().and_then(|map| map.get("fix")) {
        Some(value) if !value.is_null() => value.clone(),
        _ => match issue
            .as_object()
            .and_then(|map| map.get("suggestions"))
            .and_then(Value::as_array)
            .and_then(|items| items.first())
        {
            Some(value) => value.clone(),
            None => return Ok(None),
        },
    };
    let kind = fix.as_object().and_then(|map| map.get("kind")).cloned();
    let node_id = issue.as_object().and_then(|map| map.get("nodeId")).cloned();
    let label = fix_label(&fix, messages)?;
    Ok(Some(IssueAction {
        request: LintFixRequest {
            node_id,
            fix: fix.clone(),
        },
        label,
        kind,
    }))
}
