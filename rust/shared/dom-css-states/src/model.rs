//! `packages/dom-css/src/behaviours/states/model.ts`: a component set's variants as one markup
//! tree with a rest style per layer and a rule per variant holding only what that variant
//! changes, under the conditions that show it.

use std::collections::{HashMap, HashSet};

use dom_css_graph::behaviour::variant_conditions;
use indexmap::IndexMap;
use js_value::JsValue;
use scene_graph::scene::Graph;
use scene_graph::types::{JsString, NodeType, SceneNode};

use crate::layers::{
    StateElement, StateNode, VariantLayer, all_element_paths, layers_by_key, merge_variant,
    project_variant, state_element,
};

#[derive(Clone, Debug)]
pub struct StateRule {
    pub conditions: JsValue,
    /// The element key the conditions test, when it is not the control's root.
    pub on_key: Option<String>,
    /// The part of the layer the rule styles.
    pub pseudo: Option<String>,
    pub style: IndexMap<String, String>,
}

#[derive(Clone, Debug)]
pub struct StateStyles {
    pub name: String,
    pub rest_id: String,
    pub root: StateElement,
}

#[derive(Clone, Debug)]
pub struct VariantDrawn {
    pub conditions: JsValue,
    pub layers: HashMap<String, VariantLayer>,
}

fn empty(style: &IndexMap<String, String>) -> bool {
    style.is_empty()
}

/// `difference`: what `drawn` sets differently, `unset` for what it drops.
pub fn difference(
    base: &IndexMap<String, String>,
    drawn: &IndexMap<String, String>,
) -> IndexMap<String, String> {
    let mut changed = IndexMap::new();
    for (property, value) in drawn {
        if base.get(property) != Some(value) {
            changed.insert(property.clone(), value.clone());
        }
    }
    for property in base.keys() {
        if !drawn.contains_key(property) {
            changed.insert(property.clone(), "unset".into());
        }
    }
    changed
}

/// What a variant changes on a layer: what it draws differently, showing a layer hidden at rest
/// again, or hiding a layer it does not draw.
fn variant_style(
    element: &StateElement,
    layer: Option<&VariantLayer>,
    hidden_at_rest: bool,
) -> IndexMap<String, String> {
    let Some(layer) = layer else {
        return if hidden_at_rest {
            IndexMap::new()
        } else {
            IndexMap::from([("display".to_owned(), "none".to_owned())])
        };
    };
    let drawn = layer.element.inline_style.clone().unwrap_or_default();
    if !hidden_at_rest {
        return difference(&element.base, &drawn);
    }
    let display = drawn
        .get("display")
        .cloned()
        .unwrap_or_else(|| "revert".into());
    let mut with_display = drawn;
    with_display.insert("display".into(), display);
    difference(&element.base, &with_display)
}

/// The value a variant draws a property with on a layer: its own, or none where it lacks it.
fn drawn_value(
    element: &StateElement,
    layer: Option<&VariantLayer>,
    property: &str,
    hidden_at_rest: bool,
) -> String {
    let Some(layer) = layer else {
        return if property == "display" {
            "none".into()
        } else {
            element
                .base
                .get(property)
                .cloned()
                .unwrap_or_else(|| "unset".into())
        };
    };
    let drawn = layer.element.inline_style.clone().unwrap_or_default();
    if let Some(value) = drawn.get(property) {
        return value.clone();
    }
    if property == "display" && hidden_at_rest {
        return "revert".into();
    }
    "unset".into()
}

fn is_part_of(part: &JsValue, whole: &JsValue) -> bool {
    let (JsValue::Array(part), JsValue::Array(whole)) = (part, whole) else {
        return false;
    };
    part.len() < whole.len() && part.iter().all(|condition| whole.contains(condition))
}

/// Makes each variant draw a layer as its own design does where a rule for fewer conditions also
/// matches it.
fn settle_combined(element: &mut StateElement, variants: &[VariantDrawn], hidden_at_rest: bool) {
    for variant in variants {
        let own = element
            .rules
            .iter()
            .position(|rule| rule.conditions == variant.conditions);
        let mut fix = IndexMap::new();
        for rule in &element.rules {
            if !is_part_of(&rule.conditions, &variant.conditions) {
                continue;
            }
            for property in rule.style.keys() {
                if own.is_some_and(|own| element.rules[own].style.contains_key(property)) {
                    continue;
                }
                fix.insert(
                    property.clone(),
                    drawn_value(
                        element,
                        variant.layers.get(&element.key),
                        property,
                        hidden_at_rest,
                    ),
                );
            }
        }
        if empty(&fix) {
            continue;
        }
        if let Some(own) = own {
            for (property, value) in fix {
                element.rules[own].style.insert(property, value);
            }
        } else {
            element.rules.push(StateRule {
                on_key: None,
                pseudo: None,
                conditions: variant.conditions.clone(),
                style: fix,
            });
        }
    }
}

/// Drops what a combined variant repeats; rules left empty go.
fn prune_combined(rules: Vec<StateRule>) -> Vec<StateRule> {
    let mut out = Vec::new();
    for rule in &rules {
        let parts: Vec<&StateRule> = rules
            .iter()
            .filter(|other| is_part_of(&other.conditions, &rule.conditions))
            .collect();
        let repeated = |property: &str, value: &str| {
            let given: Vec<&&StateRule> = parts
                .iter()
                .filter(|part| part.style.contains_key(property))
                .collect();
            !given.is_empty()
                && given
                    .iter()
                    .all(|part| part.style.get(property).is_some_and(|v| v == value))
        };
        let style: IndexMap<String, String> = rule
            .style
            .iter()
            .filter(|(property, value)| !repeated(property, value))
            .map(|(property, value)| (property.clone(), value.clone()))
            .collect();
        if !style.is_empty() {
            out.push(StateRule {
                on_key: None,
                pseudo: None,
                conditions: rule.conditions.clone(),
                style,
            });
        }
    }
    out
}

/// The variants a layer draws: a set's components, or any other layer as its own only variant.
pub fn owner_variants<'g>(graph: &'g Graph, owner: &'g SceneNode) -> Vec<&'g SceneNode> {
    if owner.type_.value() != Some(&NodeType::ComponentSet) {
        return vec![owner];
    }
    let Some(id) = owner.id.value() else {
        return Vec::new();
    };
    graph
        .get_children(id)
        .into_iter()
        .filter_map(|child| graph.node(&child))
        .filter(|child| child.type_.value() == Some(&NodeType::Component))
        .collect()
}

/// A component set's variants as one markup tree; `None` when no variant shows the rest state.
pub fn state_styles(graph: &Graph, set: &SceneNode) -> Result<Option<StateStyles>, String> {
    let owners = owner_variants(graph, set);
    let conditions = variant_conditions(graph, set, &owners);
    let JsValue::Array(conditions) = conditions else {
        return Ok(None);
    };
    let mut variants: Vec<(JsString, JsValue, VariantLayer)> = Vec::new();
    for (variant, conditions) in owners.into_iter().zip(conditions) {
        let JsValue::Array(_) = &conditions else {
            continue;
        };
        if variant.visible.value() != Some(&true) {
            continue;
        }
        let Some(root) = project_variant(graph, variant)? else {
            continue;
        };
        let Some(id) = variant.id.value().cloned() else {
            continue;
        };
        variants.push((id, conditions, root));
    }
    let Some(rest_index) = variants.iter().position(
        |(_, conditions, _)| matches!(conditions, JsValue::Array(items) if items.is_empty()),
    ) else {
        return Ok(None);
    };
    let rest = &variants[rest_index];
    let mut root = state_element(&rest.2);
    let mut hidden: HashSet<String> = HashSet::new();
    for (index, (_, _, layer)) in variants.iter().enumerate() {
        if index == rest_index {
            continue;
        }
        merge_variant(&mut root, layer, &mut hidden);
    }
    let paths = all_element_paths(&root);
    let drawn: Vec<VariantDrawn> = variants
        .iter()
        .enumerate()
        .filter(|(index, _)| *index != rest_index)
        .map(|(_, (_, conditions, layer))| VariantDrawn {
            conditions: conditions.clone(),
            layers: layers_by_key(layer),
        })
        .collect();
    for variant in &drawn {
        for path in &paths {
            let Some(element) = element_at_mut(&mut root, path) else {
                continue;
            };
            let style = variant_style(
                element,
                variant.layers.get(&element.key),
                hidden.contains(&element.key),
            );
            if !style.is_empty() {
                element.rules.push(StateRule {
                    on_key: None,
                    pseudo: None,
                    conditions: variant.conditions.clone(),
                    style,
                });
            }
        }
    }
    for path in &paths {
        let Some(element) = element_at_mut(&mut root, path) else {
            continue;
        };
        let hidden_here = hidden.contains(&element.key);
        settle_combined(element, &drawn, hidden_here);
        let rules = standardize_rules(&element.rules);
        element.rules = prune_combined(rules);
    }
    Ok(Some(StateStyles {
        name: set
            .name
            .value()
            .map(|name| String::from_utf16_lossy(&name.0))
            .unwrap_or_default(),
        rest_id: String::from_utf16_lossy(&rest.0.0),
        root,
    }))
}

fn element_at_mut<'a>(root: &'a mut StateElement, path: &[usize]) -> Option<&'a mut StateElement> {
    let mut element = root;
    for index in path {
        let StateNode::Element(child) = element.children.get_mut(*index)? else {
            return None;
        };
        element = child;
    }
    Some(element)
}

fn standardize_rules(rules: &[StateRule]) -> Vec<StateRule> {
    rules.to_vec()
}

/// The layer of the rest variant an element of the merged markup draws, if it has one.
pub fn rest_layer_of(graph: &Graph, rest_id: &str, element: &StateElement) -> Option<String> {
    let path = element.key.split('\u{0}').next().unwrap_or_default();
    graph
        .find_layer_by_path(
            &JsString(rest_id.encode_utf16().collect()),
            &JsString(path.encode_utf16().collect()),
        )
        .ok()
        .flatten()
        .map(|id| String::from_utf16_lossy(&id.0))
}
