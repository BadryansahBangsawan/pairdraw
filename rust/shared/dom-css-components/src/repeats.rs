//! `components/repeats.ts`: the words a layer reads, the values a set chooses among, and the
//! layers drawn once per value.

use dom_css_graph::components::claim_name;
use dom_css_states::layers::{StateElement, StateNode};
use dom_css_states::model::difference;
use dom_css_states::names::kebab_case;
use indexmap::IndexMap;
use js_value::{JsObject, JsValue};
use std::collections::{HashMap, HashSet};

/// A layer drawn once per value, such as a tab's trigger or its panel, and the value it is.
#[derive(Clone, Debug, PartialEq)]
pub struct RepeatedPart {
    pub part: String,
    pub value: String,
}

/// The string a component chooses among, and the one it starts on, or none.
#[derive(Clone, Debug, PartialEq)]
pub struct ChoiceModel {
    pub options: Vec<String>,
    pub default: Option<String>,
}

/// The words a layer reads, joined across its text.
pub fn text_of(node: &StateNode) -> String {
    match node {
        StateNode::Text(text) => text.clone(),
        StateNode::Element(element) => element
            .children
            .iter()
            .map(text_of)
            .collect::<Vec<_>>()
            .join(" "),
    }
}

fn elements_of(element: Option<&StateElement>) -> Vec<&StateElement> {
    element
        .map(|element| {
            element
                .children
                .iter()
                .filter_map(|child| match child {
                    StateNode::Element(child) => Some(child.as_ref()),
                    StateNode::Text(_) => None,
                })
                .collect()
        })
        .unwrap_or_default()
}

/// The value each label stands for: the label as a slug apart from the others, or its position.
pub fn slug_values(labels: &[String]) -> Vec<String> {
    let mut taken = HashSet::new();
    labels
        .iter()
        .enumerate()
        .map(|(index, label)| {
            let base = kebab_case(label);
            let fallback = if base.is_empty() {
                index.to_string()
            } else {
                base
            };
            claim_name(&fallback, &mut taken)
        })
        .collect()
}

/// The element with `key` below `element`.
pub fn element_at<'a>(element: &'a StateElement, key: &str) -> Option<&'a StateElement> {
    if element.key == key {
        return Some(element);
    }
    element.children.iter().find_map(|child| match child {
        StateNode::Element(child) => element_at(child, key),
        StateNode::Text(_) => None,
    })
}

/// The element with `key` below `element`, for changes.
pub fn element_at_mut<'a>(
    element: &'a mut StateElement,
    key: &str,
) -> Option<&'a mut StateElement> {
    if element.key == key {
        return Some(element);
    }
    element.children.iter_mut().find_map(|child| match child {
        StateNode::Element(child) => element_at_mut(child, key),
        StateNode::Text(_) => None,
    })
}

/// Tabs' triggers and panels, each with the value of the tab it belongs to.
pub fn tab_parts(
    root: &StateElement,
    parts: &HashMap<String, String>,
    variant_options: &[String],
) -> (Vec<(String, RepeatedPart)>, Option<ChoiceModel>) {
    let part_element = |id: &str| {
        parts
            .iter()
            .find(|(_, part)| part.as_str() == id)
            .map(|(key, _)| key.as_str())
    };
    let list = part_element("list").and_then(|key| element_at(root, key));
    let triggers = elements_of(list);
    let drawn = slug_values(&triggers.iter().map(|t| text_of_node(t)).collect::<Vec<_>>());
    let values = if variant_options.len() == triggers.len() {
        variant_options.to_vec()
    } else {
        drawn
    };
    let mut repeated = Vec::new();
    for (index, trigger) in triggers.iter().enumerate() {
        repeated.push((
            trigger.key.clone(),
            RepeatedPart {
                part: "trigger".into(),
                value: values
                    .get(index)
                    .cloned()
                    .unwrap_or_else(|| index.to_string()),
            },
        ));
    }
    let panels = part_element("panels").and_then(|key| element_at(root, key));
    for (index, panel) in elements_of(panels).iter().enumerate() {
        if let Some(value) = values.get(index) {
            repeated.push((
                panel.key.clone(),
                RepeatedPart {
                    part: "content".into(),
                    value: value.clone(),
                },
            ));
        }
    }
    let first = values.first().cloned();
    (
        repeated,
        first.map(|default| ChoiceModel {
            options: values,
            default: Some(default),
        }),
    )
}

fn text_of_node(element: &StateElement) -> String {
    text_of(&StateNode::Element(Box::new(element.clone())))
}

/// `base` with `change` applied, where `unset` drops a declaration.
fn applied(
    base: &IndexMap<String, String>,
    change: &IndexMap<String, String>,
) -> IndexMap<String, String> {
    let mut out: IndexMap<String, String> = base
        .iter()
        .filter(|(property, _)| change.get(*property).map(String::as_str) != Some("unset"))
        .map(|(property, value)| (property.clone(), value.clone()))
        .collect();
    for (property, value) in change {
        if value != "unset" {
            out.insert(property.clone(), value.clone());
        }
    }
    out
}

/// How `drawn` looks different from `base`, leaving out where each is placed.
fn look_change(
    base: &IndexMap<String, String>,
    drawn: &IndexMap<String, String>,
) -> IndexMap<String, String> {
    difference(base, drawn)
        .into_iter()
        .filter(|(property, _)| !crate::references::is_placement(property))
        .collect()
}

fn named<'a>(element: &'a StateElement, name: &str) -> Vec<&'a StateElement> {
    element
        .children
        .iter()
        .filter_map(|child| match child {
            StateNode::Element(child) if child.name == name => Some(child.as_ref()),
            _ => None,
        })
        .collect()
}

/// The layer of `into` where `from` has `child`: the same name, and the same one of that name.
fn counterpart_index(
    child: &StateElement,
    from: &StateElement,
    into: &StateElement,
) -> Option<usize> {
    let from_named = named(from, &child.name);
    let position = from_named
        .iter()
        .position(|item| std::ptr::eq(*item, child))?;
    let into_named = named(into, &child.name);
    let target = into_named.get(position)?;
    into.children.iter().position(
        |node| matches!(node, StateNode::Element(item) if std::ptr::eq(item.as_ref(), *target)),
    )
}

/// Tabs draw the first trigger chosen and the others not; every trigger takes the first one's
/// look, layer by layer, while it is marked active, keeping its own place.
pub fn active_triggers(root: &mut StateElement, repeated: &[(String, RepeatedPart)]) {
    let triggers: Vec<&(String, RepeatedPart)> = repeated
        .iter()
        .filter(|(_, item)| item.part == "trigger")
        .collect();
    let Some(first_key) = triggers.first().map(|(key, _)| (*key).clone()) else {
        return;
    };
    let Some(second_key) = triggers.get(1).map(|(key, _)| (*key).clone()) else {
        return;
    };
    let active = element_at(root, &first_key).cloned();
    let inactive = element_at(root, &second_key).cloned();
    let (Some(active), Some(inactive)) = (active, inactive) else {
        return;
    };
    let keys: Vec<String> = triggers.iter().map(|(key, _)| (*key).clone()).collect();
    for key in keys {
        let Some(trigger) = element_at_mut(root, &key) else {
            continue;
        };
        visit(trigger, &active, &inactive, &key, key == first_key);
    }
}

fn visit(
    layer: &mut StateElement,
    drawn: &StateElement,
    other: &StateElement,
    trigger_key: &str,
    is_first: bool,
) {
    if is_first {
        layer.base = applied(&layer.base, &look_change(&drawn.base, &other.base));
    }
    let look = look_change(&layer.base, &drawn.base);
    if !look.is_empty() {
        let mut condition = JsObject::new();
        condition.insert("type", JsValue::string("state"));
        condition.insert("value", JsValue::string("active"));
        layer.rules.push(dom_css_states::model::StateRule {
            conditions: JsValue::Array(vec![JsValue::Object(condition)]),
            on_key: Some(trigger_key.to_owned()),
            pseudo: None,
            style: look,
        });
    }
    let indices: Vec<usize> = layer
        .children
        .iter()
        .enumerate()
        .filter(|(_, node)| matches!(node, StateNode::Element(_)))
        .map(|(index, _)| index)
        .collect();
    for index in indices {
        let child = match &layer.children[index] {
            StateNode::Element(child) => child.clone(),
            StateNode::Text(_) => continue,
        };
        let from_index = counterpart_index(&child, layer, drawn);
        let into_index = counterpart_index(&child, layer, other);
        if let (Some(from_index), Some(into_index)) = (from_index, into_index) {
            let drawn_child = match &drawn.children[from_index] {
                StateNode::Element(item) => item.clone(),
                StateNode::Text(_) => continue,
            };
            let other_child = match &other.children[into_index] {
                StateNode::Element(item) => item.clone(),
                StateNode::Text(_) => continue,
            };
            let StateNode::Element(layer_child) = &mut layer.children[index] else {
                continue;
            };
            visit(
                layer_child,
                &drawn_child,
                &other_child,
                trigger_key,
                is_first,
            );
        }
    }
}
