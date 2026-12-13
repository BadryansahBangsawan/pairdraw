//! `components/fields.ts`: the range and text a field binds, its input layers, and the place a
//! number control's moving parts give way to.

use crate::repeats::element_at_mut;
use dom_css_states::layers::StateElement;
use indexmap::IndexMap;
use js_value::JsValue;
use serde_json::Value;

/// `DEFAULT_NUMBER_SETTINGS` (scene-graph behaviours model).
pub const DEFAULT_NUMBER_SETTINGS: RangeModel = RangeModel {
    min: 0.0,
    max: 100.0,
    step: 1.0,
    default: 50.0,
};

/// `INPUT_RESET` (`behaviours/reset.ts`).
const INPUT_RESET: [(&str, &str); 7] = [
    ("border", "none"),
    ("outline", "none"),
    ("padding", "0"),
    ("margin", "0"),
    ("background", "transparent"),
    ("resize", "none"),
    ("box-sizing", "border-box"),
];

/// `TEXT_LOOK` (`fields.ts`): what a text layer's look is, as opposed to where it sits.
const TEXT_LOOK: [&str; 10] = [
    "color",
    "opacity",
    "font-family",
    "font-size",
    "font-style",
    "font-weight",
    "letter-spacing",
    "line-height",
    "text-decoration",
    "text-transform",
];

#[derive(Clone, Debug, PartialEq)]
pub struct RangeModel {
    pub min: f64,
    pub max: f64,
    pub step: f64,
    pub default: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TextModel {
    pub default: String,
    pub placeholder: Option<String>,
}

/// A field's text layer drawn as its input, and the same layer in other words, which it replaces.
#[derive(Clone, Debug, PartialEq)]
pub struct InputLayers {
    pub element: String,
    pub replaced: Vec<String>,
}

fn member<'a>(value: &'a JsValue, key: &str) -> Option<&'a JsValue> {
    match value {
        JsValue::Object(object) => object.get(key),
        _ => None,
    }
}

/// `numberSettings(behaviour, valueId)`: the design's range for the value, if it sets one.
pub fn number_settings(behaviour: &JsValue, value_id: &str) -> Option<RangeModel> {
    let numbers = member(behaviour, "numbers")?;
    let value = member(numbers, value_id)?;
    let number = |key: &str| match member(value, key) {
        Some(JsValue::Number(number)) if number.is_finite() => Some(*number),
        _ => None,
    };
    Some(RangeModel {
        min: number("min")?,
        max: number("max")?,
        step: number("step")?,
        default: number("default")?,
    })
}

/// `rangeModel(kind, behaviour)`: the range a slider, progress bar or number field binds.
pub fn range_model(kind: &str, behaviour: &JsValue) -> Option<RangeModel> {
    if !matches!(kind, "slider" | "progress" | "numberField") {
        return None;
    }
    number_settings(behaviour, "value").or(Some(DEFAULT_NUMBER_SETTINGS.clone()))
}

/// `textModel(kind, definition, args)`: the words a text field or textarea binds.
pub fn text_model(kind: &str, default_value: Option<&str>, filled: bool) -> Option<TextModel> {
    if kind != "textField" && kind != "textarea" {
        return None;
    }
    let words = default_value.unwrap_or_default().to_owned();
    Some(if filled {
        TextModel {
            default: String::new(),
            placeholder: Some(words),
        }
    } else {
        TextModel {
            default: words,
            placeholder: None,
        }
    })
}

fn is_filled(rule: &dom_css_states::model::StateRule) -> bool {
    let JsValue::Array(conditions) = &rule.conditions else {
        return false;
    };
    conditions.iter().any(|condition| {
        matches!(member(condition, "type"), Some(JsValue::String(kind))
            if String::from_utf16_lossy(kind) == "filled")
    })
}

fn pick(style: &IndexMap<String, String>) -> IndexMap<String, String> {
    TEXT_LOOK
        .iter()
        .filter_map(|key| {
            style
                .get(*key)
                .map(|value| ((*key).to_owned(), value.clone()))
        })
        .collect()
}

fn omit(style: &IndexMap<String, String>, keys: &[&str]) -> IndexMap<String, String> {
    style
        .iter()
        .filter(|(key, _)| !keys.contains(&key.as_str()))
        .map(|(key, value)| (key.clone(), value.clone()))
        .collect()
}

/// The input among a field's bound text layers: the one shown at rest.
pub fn input_layers(root: &mut StateElement, bound: &[String]) -> Option<InputLayers> {
    let at_rest = bound
        .iter()
        .find(|key| {
            element_at_mut(root, key)
                .map(|element| element.base.get("display").map(String::as_str) != Some("none"))
                .unwrap_or(false)
        })
        .cloned()
        .or_else(|| {
            bound
                .iter()
                .find(|key| element_at_mut(root, key).is_some())
                .cloned()
        })?;
    let replaced: Vec<String> = bound
        .iter()
        .filter(|key| **key != at_rest)
        .filter(|key| element_at_mut(root, key).is_some())
        .cloned()
        .collect();
    let filled = replaced
        .iter()
        .find(|key| {
            element_at_mut(root, key)
                .map(|element| element.rules.iter().any(is_filled))
                .unwrap_or(false)
        })
        .cloned();
    let typed = filled
        .as_ref()
        .and_then(|filled_key| element_at_mut(root, filled_key))
        .map(|filled| pick(&omit(&filled.base, &["display"])))
        .unwrap_or_default();
    let element = element_at_mut(root, &at_rest)?;
    if filled.is_some() {
        let placeholder = pick(&element.base);
        element.rules.push(dom_css_states::model::StateRule {
            conditions: JsValue::Array(Vec::new()),
            on_key: None,
            pseudo: Some("placeholder".into()),
            style: placeholder,
        });
        for (key, value) in typed {
            element.base.insert(key, value);
        }
        element
            .rules
            .retain(|rule| !rule.style.contains_key("display"));
    }
    let mut base: IndexMap<String, String> = INPUT_RESET
        .iter()
        .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
        .collect();
    for (key, value) in omit(&element.base, &["display", "white-space"]) {
        base.insert(key, value);
    }
    element.base = base;
    Some(InputLayers {
        element: at_rest,
        replaced,
    })
}

/// What the library sets on a part it places itself, which the design's drawn place gives way to.
fn placed(kind: &str, part: &str) -> Option<&'static [&'static str]> {
    match (kind, part) {
        ("slider", "range") => Some(&["left", "right", "width"]),
        ("slider", "thumb") => Some(&["left", "right", "transform"]),
        ("progress", "indicator") => Some(&["width"]),
        _ => None,
    }
}

/// Gives a number field's input room for its longest value rather than an input's default width.
pub fn number_input(
    root: &mut StateElement,
    input: Option<&InputLayers>,
    range: Option<&RangeModel>,
) {
    let (Some(input), Some(range)) = (input, range) else {
        return;
    };
    let Some(element) = element_at_mut(root, &input.element) else {
        return;
    };
    element.base.insert("appearance".into(), "textfield".into());
    let mut style = IndexMap::new();
    style.insert("appearance".into(), "none".into());
    style.insert("margin".into(), "0".into());
    element.rules.push(dom_css_states::model::StateRule {
        conditions: JsValue::Array(Vec::new()),
        on_key: None,
        pseudo: Some("-webkit-inner-spin-button".into()),
        style,
    });
    if element.base.contains_key("width") {
        return;
    }
    let digits = js_number_length(range.min).max(js_number_length(range.max));
    element
        .base
        .insert("width".into(), format!("{}ch", digits + 1));
}

/// `String(number).length` for the digits a range endpoint takes.
fn js_number_length(value: f64) -> usize {
    js_json::number_to_string(value).chars().count()
}

/// Lays a span root out as the block the design draws, unless the design says otherwise.
pub fn block_root(kind: &str, root: &mut StateElement) {
    if kind == "slider" && !root.base.contains_key("display") {
        root.base.insert("display".into(), "block".into());
    }
}

/// Drops the place a slider or progress bar draws its moving parts at.
pub fn free_placed_parts(kind: &str, root: &mut StateElement, parts: &[(String, String)]) {
    for (key, part) in parts {
        let Some(keys) = placed(kind, part) else {
            continue;
        };
        let Some(element) = element_at_mut(root, key) else {
            continue;
        };
        element.base = omit(&element.base, keys);
        for rule in &mut element.rules {
            rule.style = omit(&rule.style, keys);
        }
        element.rules.retain(|rule| !rule.style.is_empty());
    }
}

/// `es.parseExpression`: the expression the source parses to.
fn parse_expression(source: &str) -> Result<Value, String> {
    let program = acorn::parser::parse_module(&format!("({source})"))?;
    let expression = program
        .get("body")
        .and_then(Value::as_array)
        .and_then(|body| body.first())
        .and_then(|statement| statement.get("expression"))
        .cloned();
    match expression {
        Some(expression) if emit::estree::is_node(&expression) => Ok(expression),
        _ => Err(format!("Expected an expression: {source}")),
    }
}

/// `es.fill` with a plain object of holes.
fn fill(template: &Value, holes: &[(&str, Value)]) -> Result<Value, String> {
    let mut filled = serde_json::Map::new();
    for (key, value) in holes {
        filled.insert((*key).to_owned(), value.clone());
    }
    emit::estree::fill(template, &Value::Object(filled))
}

/// A progress bar's indicator style, reaching the value's share of its range, the value held
/// within it: the value itself for a range of 0 to 100. `None` for an empty range.
pub fn progress_width(range: &RangeModel, value: Value) -> Result<Option<Value>, String> {
    let span = range.max - range.min;
    if span <= 0.0 {
        return Ok(None);
    }
    // A value outside the range fills the indicator no further than its ends.
    let clamped = fill(
        &parse_expression("Math.min($max, Math.max($min, $value))")?,
        &[
            ("$value", value),
            ("$min", emit::estree::number(range.min)?),
            ("$max", emit::estree::number(range.max)?),
        ],
    )?;
    let offset = if range.min == 0.0 {
        clamped
    } else {
        fill(
            &parse_expression("$value - $min")?,
            &[
                ("$value", clamped),
                ("$min", emit::estree::number(range.min)?),
            ],
        )?
    };
    let share = if span == 100.0 {
        offset
    } else {
        fill(
            &parse_expression("(($offset) / $span) * 100")?,
            &[("$offset", offset), ("$span", emit::estree::number(span)?)],
        )?
    };
    Ok(Some(fill(
        &parse_expression("({ width: `${$share}%` })")?,
        &[("$share", share)],
    )?))
}
