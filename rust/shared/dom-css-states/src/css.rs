//! `packages/dom-css/src/behaviours/states/css.ts`: the state styles as a stylesheet with a
//! readable class per layer, and the merged markup carrying those classes.
//!
//! The TS builds the sheet with the CSS object model (`@acemir/cssom` headlessly) and prints
//! `sheet.toString()`: each rule as `selector { declarations }` and a newline after each rule,
//! declarations as `name: value;` joined by a space.

use indexmap::IndexMap;
use js_value::JsValue;
use serde_json::{Value, json};

use crate::layers::{StateElement, StateNode};
use crate::model::StateStyles;
use crate::names::{css_name, layer_class_names, prop_attribute};

/// `cssesc(value, { quotes: 'double', wrap: true })` (v3.0.0, not an identifier).
pub fn quoted(value: &str) -> String {
    let chars: Vec<char> = value.chars().collect();
    let mut output = String::new();
    let mut index = 0;
    while index < chars.len() {
        let character = chars[index];
        index += 1;
        let mut code_point = character as u32;
        let escaped = if !(0x20..=0x7e).contains(&code_point) {
            if (0xd800..=0xdbff).contains(&code_point) && index < chars.len() {
                let extra = chars[index] as u32;
                if (extra & 0xfc00) == 0xdc00 {
                    index += 1;
                    code_point = ((code_point & 0x3ff) << 10) + (extra & 0x3ff) + 0x10000;
                }
            }
            Some(format!("\\{:X} ", code_point))
        } else if matches!(character, '\t' | '\n' | '\u{c}' | '\r' | '\u{b}') {
            Some(format!("\\{:X} ", code_point))
        } else if character == '\\' || character == '"' {
            Some(format!("\\{character}"))
        } else {
            None
        };
        match escaped {
            Some(value) => output.push_str(&value),
            None => output.push(character),
        }
    }
    format!("\"{}\"", drop_redundant_escape_spaces(&output))
}

/// `regexExcessiveSpaces`: the space after a `\\HEX` escape that no hex digit follows is
/// redundant unless an odd number of backslashes precedes the escape.
fn drop_redundant_escape_spaces(output: &str) -> String {
    let chars: Vec<char> = output.chars().collect();
    let mut out = String::new();
    let mut index = 0;
    while index < chars.len() {
        out.push(chars[index]);
        if chars[index] == '\\' {
            index += 1;
            let mut hex_len = 0;
            while index < chars.len() && chars[index].is_ascii_hexdigit() && hex_len < 6 {
                out.push(chars[index]);
                hex_len += 1;
                index += 1;
            }
            if hex_len > 0 && index < chars.len() && chars[index] == ' ' {
                let next = chars.get(index + 1).copied();
                if !next.is_some_and(|c| c.is_ascii_hexdigit() || c == ' ') {
                    // Count the backslashes right before this escape.
                    let before: Vec<char> = out.chars().rev().skip(1 + hex_len).collect();
                    let slashes = before.iter().take_while(|c| **c == '\\').count();
                    if slashes % 2 == 0 {
                        index += 1;
                    }
                }
            }
            continue;
        }
        index += 1;
    }
    out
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

/// The selector part a condition adds to the control's root.
pub fn condition_selector(condition: &JsValue) -> String {
    match text(member(condition, "type")).as_str() {
        "state" => format!("[data-state={}]", quoted(&text(member(condition, "value")))),
        "disabled" => "[data-disabled]".into(),
        "filled" => ":has(:is(input, textarea):not(:placeholder-shown))".into(),
        "prop" => format!(
            "[{}={}]",
            prop_attribute(&text(member(condition, "name"))),
            quoted(&text(member(condition, "value")))
        ),
        _ => {
            let state = text(member(condition, "state"));
            if state == "focus" {
                return if truthy(member(condition, "within")) {
                    ":focus-within".into()
                } else {
                    ":focus-visible".into()
                };
            }
            format!(
                "{}:not([data-disabled])",
                if state == "hover" {
                    ":hover"
                } else {
                    ":active"
                }
            )
        }
    }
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

fn element_paths(root: &StateElement) -> Vec<Vec<usize>> {
    crate::layers::all_element_paths(root)
}

fn element_at<'a>(root: &'a StateElement, path: &[usize]) -> Option<&'a StateElement> {
    let mut element = root;
    for index in path {
        let StateNode::Element(child) = element.children.get(*index)? else {
            return None;
        };
        element = child;
    }
    Some(element)
}

/// `stateStylesToCSS`: the merged markup and the stylesheet for it.
pub struct StateStylesheet {
    pub document: Value,
    pub css: String,
}

pub fn state_styles_to_css(styles: &StateStyles) -> StateStylesheet {
    let root_class = css_name(&styles.name, "component");
    let classes: IndexMap<String, String> = layer_class_names(styles).into_iter().collect();
    let mut rules: Vec<(usize, String, IndexMap<String, String>)> = Vec::new();
    for path in element_paths(&styles.root) {
        let Some(element) = element_at(&styles.root, &path) else {
            continue;
        };
        let own = if path.is_empty() {
            String::new()
        } else {
            format!(
                " .{}",
                classes.get(&element.key).cloned().unwrap_or_default()
            )
        };
        if !element.base.is_empty() {
            rules.push((0, format!(".{root_class}{own}"), element.base.clone()));
        }
        for rule in &element.rules {
            let conditions = match &rule.conditions {
                JsValue::Array(items) => items,
                _ => &Vec::new(),
            };
            let when: String = conditions.iter().map(condition_selector).collect();
            let pseudo = rule
                .pseudo
                .as_ref()
                .map(|pseudo| format!("::{pseudo}"))
                .unwrap_or_default();
            let on = rule
                .on_key
                .as_ref()
                .and_then(|key| classes.get(key))
                .cloned();
            let tested = match on {
                Some(on) => format!(
                    " .{on}{when}{}{pseudo}",
                    if rule.on_key.as_deref() == Some(element.key.as_str()) {
                        String::new()
                    } else {
                        own.clone()
                    }
                ),
                None => format!("{when}{own}{pseudo}"),
            };
            rules.push((
                conditions.len(),
                format!(".{root_class}{tested}"),
                rule.style.clone(),
            ));
        }
    }
    rules.sort_by_key(|(order, _, _)| *order);
    let css = rules
        .iter()
        .map(|(_, selector, style)| {
            let declarations = style
                .iter()
                .map(|(property, value)| format!("{property}: {value};"))
                .collect::<Vec<_>>()
                .join(" ");
            format!("{selector} {{ {declarations} }}")
        })
        .map(|text| text + "\n")
        .collect::<String>();
    StateStylesheet {
        document: json!({
            "type": "document",
            "children": [design_node(&StateNode::Element(Box::new(styles.root.clone())), &classes)],
        }),
        css,
    }
}
