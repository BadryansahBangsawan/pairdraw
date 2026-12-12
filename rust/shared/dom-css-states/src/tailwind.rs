//! `packages/dom-css/src/behaviours/states/tailwind.ts`: each element's Tailwind utilities for
//! the state styles — rest utilities, and each variant's changes behind the variants that show
//! it.

use indexmap::IndexMap;
use js_value::JsValue;
use serde_json::{Value, json};

use crate::layers::{StateElement, StateNode};
use crate::model::StateStyles;
use crate::names::{css_name, prop_attribute};

fn is_word(value: &str) -> bool {
    !value.is_empty()
        && value
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

/// The font size a declaration block sets, in pixels.
fn font_size_px(css: &str) -> Option<f64> {
    let mut search = css;
    while let Some(at) = search.find("font-size:") {
        let before_ok = search[..at].trim_end_matches([' ', '\t']).is_empty()
            || search[..at].trim_end_matches([' ', '\t']).ends_with(';');
        let rest = search[at + "font-size:".len()..].trim_start();
        let number: String = rest
            .chars()
            .take_while(|c| c.is_ascii_digit() || *c == '.')
            .collect();
        let suffix = &rest[number.len()..];
        if before_ok && !number.is_empty() && suffix.starts_with("px") {
            return number.parse().ok();
        }
        search = &search[at + "font-size:".len()..];
    }
    None
}

/// The `text-<digits>` token of a class list, and the token itself.
fn numeric_text_token(class_name: &str) -> Option<(&str, &str)> {
    for token in class_name.split_whitespace() {
        if let Some(digits) = token.strip_prefix("text-")
            && !digits.is_empty()
            && digits.chars().all(|c| c.is_ascii_digit())
        {
            return Some((token, digits));
        }
    }
    None
}

/// `validFontSizeClass`: a literal `text-<px/4>` that Tailwind never generates becomes the
/// arbitrary value.
fn valid_font_size_class(class_name: &str, css: &str) -> String {
    let Some(pixels) = font_size_px(css) else {
        return class_name.to_owned();
    };
    let Some((token, digits)) = numeric_text_token(class_name) else {
        return class_name.to_owned();
    };
    let scaled = digits.parse::<f64>().unwrap_or(f64::NAN) * 4.0;
    if !(scaled == pixels) {
        return class_name.to_owned();
    }
    let replacement = format!("text-[{}px]", trim_number(pixels));
    class_name.replacen(token, &replacement, 1)
}

/// `String(Number(value.toFixed(6)))` for the pixel size.
fn trim_number(value: f64) -> String {
    let fixed = format!("{value:.6}");
    js_json::number_to_string(fixed.parse::<f64>().unwrap_or(f64::NAN))
}

/// A value inside a variant: bare when it is a plain word, else quoted with spaces as `_`.
fn variant_value(value: &str) -> String {
    if is_word(value) {
        value.to_owned()
    } else {
        format!("\"{}\"", value.replace(' ', "_").replace('"', "\\\""))
    }
}

fn member<'a>(value: &'a JsValue, key: &str) -> Option<&'a JsValue> {
    let JsValue::Object(object) = value else {
        return None;
    };
    object.get(key)
}

fn text(value: Option<&JsValue>) -> String {
    match value {
        Some(JsValue::String(units)) => String::from_utf16_lossy(units),
        _ => String::new(),
    }
}

fn truthy(value: Option<&JsValue>) -> bool {
    match value {
        Some(JsValue::Bool(flag)) => *flag,
        Some(JsValue::Null | JsValue::Undefined) | None => false,
        Some(JsValue::String(units)) => !units.is_empty(),
        Some(JsValue::Number(number)) => *number != 0.0 && !number.is_nan(),
        Some(_) => true,
    }
}

/// The variant a condition adds.
fn variant(condition: &JsValue, group: Option<&str>) -> String {
    let on = |name: &str| match group {
        Some(group) => format!("group-{name}/{group}:"),
        None => format!("{name}:"),
    };
    let kind = text(member(condition, "type"));
    match kind.as_str() {
        "state" => on(&format!(
            "data-[state={}]",
            variant_value(&text(member(condition, "value")))
        )),
        "disabled" => on("data-disabled"),
        "filled" => on("has-[:is(input,textarea):not(:placeholder-shown)]"),
        "prop" => {
            let attribute = prop_attribute(&text(member(condition, "name")))
                .trim_start_matches("data-")
                .to_owned();
            on(&format!(
                "data-[{attribute}={}]",
                variant_value(&text(member(condition, "value")))
            ))
        }
        _ => {
            let state = text(member(condition, "state"));
            if state == "focus" {
                return on(if truthy(member(condition, "within")) {
                    "focus-within"
                } else {
                    "focus-visible"
                });
            }
            let enabled = match group {
                Some(group) => format!("group-not-data-disabled/{group}:"),
                None => "not-data-disabled:".to_owned(),
            };
            format!(
                "{enabled}{}",
                on(if state == "hover" { "hover" } else { "active" })
            )
        }
    }
}

/// `utilities`: the class list twirlwind writes for a declaration block.
fn utilities(style: &IndexMap<String, String>, theme_variables: &[String]) -> Vec<String> {
    let css = style
        .iter()
        .map(|(property, value)| format!("{property}: {value}"))
        .collect::<Vec<_>>()
        .join("; ");
    if css.is_empty() {
        return Vec::new();
    }
    let options = twirlwind::Options {
        theme_variables: theme_variables.to_vec(),
        ..twirlwind::Options::default()
    };
    let classes = twirlwind::twirl(&css, &options);
    dom_css_html::split_whitespace(&valid_font_size_class(&classes, &css))
}

struct Groups {
    root: String,
}

/// The utilities a layer takes: its group name, its rest style, and each rule behind its
/// variants.
fn element_utilities(
    node: &StateElement,
    groups: &Groups,
    is_root: bool,
    theme_variables: &[String],
) -> Vec<String> {
    let mut classes = Vec::new();
    if is_root {
        classes.push(format!("group/{}", groups.root));
    }
    classes.extend(utilities(&node.base, theme_variables));
    for rule in &node.rules {
        let group = if is_root {
            None
        } else {
            Some(groups.root.as_str())
        };
        let mut prefix = String::new();
        let none = Vec::new();
        let conditions = match &rule.conditions {
            JsValue::Array(items) => items,
            _ => &none,
        };
        for condition in conditions {
            prefix.push_str(&variant(condition, group));
        }
        for utility in utilities(&rule.style, theme_variables) {
            classes.push(format!("{prefix}{utility}"));
        }
    }
    classes
}

fn design_node(node: &StateNode, classes: &IndexMap<String, String>) -> Value {
    match node {
        StateNode::Text(text) => json!({ "type": "text", "text": text }),
        StateNode::Element(element) => {
            let mut attrs = element.attrs.clone();
            let existing = attrs.get("class").cloned().unwrap_or_default();
            let mut parts = Vec::new();
            if !existing.is_empty() {
                parts.extend(dom_css_html::split_whitespace(&existing));
            }
            if let Some(class) = classes.get(&element.key) {
                parts.push(class.clone());
            }
            let merged = parts.join(" ");
            if !merged.is_empty() {
                attrs.insert("class".into(), merged);
            }
            let children: Vec<Value> = element
                .children
                .iter()
                .map(|child| design_node(child, classes))
                .collect();
            let mut object = serde_json::Map::new();
            object.insert("type".into(), json!("element"));
            object.insert("tagName".into(), json!(element.tag_name));
            object.insert(
                "attrs".into(),
                Value::Object(
                    attrs
                        .iter()
                        .map(|(name, value)| (name.clone(), json!(value)))
                        .collect(),
                ),
            );
            object.insert("children".into(), Value::Array(children));
            Value::Object(object)
        }
    }
}

/// `stateTailwindClasses`: each element's utilities, in tree order.
pub fn state_tailwind_classes(
    styles: &StateStyles,
    theme_variables: &[String],
) -> Vec<(String, String)> {
    let root = css_name(&styles.name, "component");
    let groups = Groups { root };
    fn visit(
        node: &StateNode,
        is_root: bool,
        groups: &Groups,
        theme_variables: &[String],
        out: &mut Vec<(String, String)>,
    ) {
        let StateNode::Element(element) = node else {
            return;
        };
        let class = element_utilities(element, groups, is_root, theme_variables).join(" ");
        out.push((element.key.clone(), class));
        for child in &element.children {
            visit(child, false, groups, theme_variables, out);
        }
    }
    let mut out = Vec::new();
    visit(
        &StateNode::Element(Box::new(styles.root.clone())),
        true,
        &groups,
        theme_variables,
        &mut out,
    );
    out
}

/// `stateStylesToTailwind`: the merged markup with each element's class.
pub fn state_styles_to_tailwind(styles: &StateStyles, theme_variables: &[String]) -> Value {
    let classes: IndexMap<String, String> = state_tailwind_classes(styles, theme_variables)
        .into_iter()
        .collect();
    json!({
        "type": "document",
        "children": [design_node(&StateNode::Element(Box::new(styles.root.clone())), &classes)],
    })
}
