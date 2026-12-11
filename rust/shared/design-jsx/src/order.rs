//! `packages/design-jsx/src/order.ts`: renders roots that define a component before roots that
//! name it, so an `<Instance of={card}>` written before its `<Component ref={card}>` still finds
//! the component.
//!
//! The component-use tables are read once per render. They cover names, `ref()` handles (the
//! `$ref` marker id) and the text values property props may hold, since a swap takes one as a
//! component's name. When nothing is ready, text values give way first; only components that name
//! each other keep the written order.

use std::collections::HashMap;

use js_value::{JsObject, JsValue};

use crate::component_properties::{is_component_property, is_supported_property};
use crate::export::reka::is_reka_root;
use crate::refs::layer_ref_of;
use crate::renderer::kind_of;

/// A component as an element names it: by name, or by the `ref()` that marks it.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
enum ComponentKey {
    Name(String),
    Ref(String),
}

/// The components an element and its descendants define and name (`ComponentUse`).
#[derive(Clone, Debug, Default)]
struct ComponentUse {
    defines: Vec<ComponentKey>,
    names: Vec<ComponentKey>,
    may_name: Vec<String>,
}

fn object_of(value: &JsValue) -> Option<&JsObject> {
    match value {
        JsValue::Object(object) => Some(object),
        _ => None,
    }
}

fn string_field(object: &JsObject, key: &str) -> Option<String> {
    match object.get(key) {
        Some(JsValue::String(units)) => Some(String::from_utf16_lossy(units)),
        _ => None,
    }
}

/// `namesComponent(props)`: whether props name an existing component.
fn names_component(props: &JsValue) -> bool {
    let Some(props) = object_of(props) else {
        return false;
    };
    ["of", "component", "componentId"]
        .iter()
        .any(|key| props.get(*key).is_some_and(|value| !is_nullish(value)))
}

fn is_nullish(value: &JsValue) -> bool {
    matches!(value, JsValue::Undefined | JsValue::Null)
}

/// `props.component ?? props.componentId ?? props.of`, as a reference value.
fn component_ref(props: &JsObject) -> Option<&JsValue> {
    ["component", "componentId", "of"]
        .iter()
        .filter_map(|key| props.get(*key))
        .find(|value| !is_nullish(value))
}

/// Whether an element defines a component: a component, a set, or a Reka root naming none.
fn defines_component(tree: &crate::renderer::TreeNode) -> bool {
    if let Some(node_type) = kind_of(&tree.kind) {
        if node_type == "COMPONENT" || node_type == "COMPONENT_SET" {
            return true;
        }
        return false;
    }
    is_reka_root(&tree.kind) && !names_component(&tree.props)
}

fn uniq_push<T: PartialEq>(list: &mut Vec<T>, value: T) {
    if !list.contains(&value) {
        list.push(value);
    }
}

fn uniq<T: PartialEq>(values: impl IntoIterator<Item = T>) -> Vec<T> {
    let mut list = Vec::new();
    for value in values {
        uniq_push(&mut list, value);
    }
    list
}

/// What the element itself defines or names, without its descendants (`ownUse`).
fn own_use(tree: &crate::renderer::TreeNode) -> ComponentUse {
    let props = object_of(&tree.props);
    if defines_component(tree) {
        let name = props
            .and_then(|props| string_field(props, "name"))
            .unwrap_or_default();
        let mut defines = Vec::new();
        if !name.is_empty() {
            defines.push(ComponentKey::Name(name));
        }
        if let Some(ref_value) = props.and_then(|props| props.get("ref"))
            && let Some(id) = layer_ref_of(ref_value)
        {
            defines.push(ComponentKey::Ref(id));
        }
        return ComponentUse {
            defines,
            ..ComponentUse::default()
        };
    }
    let Some(props) = props else {
        return ComponentUse::default();
    };
    let of = component_ref(props);
    let component = match of {
        Some(value) if is_component_property(value) => {
            crate::component_properties::component_property_default(value)
        }
        Some(value) => Some(value.clone()),
        None => None,
    };
    let mut assigned: Vec<JsValue> = props
        .iter()
        .filter(|(key, _)| {
            let key = String::from_utf16_lossy(key);
            !is_supported_property(&key)
        })
        .map(|(_, value)| value.clone())
        .collect();
    if let Some(JsValue::Object(properties)) = props.get("properties") {
        assigned.extend(properties.iter().map(|(_, value)| value.clone()));
    }
    let mut nested: Vec<String> = Vec::new();
    for value in &assigned {
        if let JsValue::Object(object) = value {
            nested.extend(object.iter().filter_map(|(_, item)| match item {
                JsValue::String(units) => Some(String::from_utf16_lossy(units)),
                _ => None,
            }));
        }
    }
    let mut names = Vec::new();
    if let Some(value) = component {
        match value {
            JsValue::String(units) => {
                names.push(ComponentKey::Name(String::from_utf16_lossy(&units)))
            }
            other => {
                if let Some(id) = layer_ref_of(&other) {
                    names.push(ComponentKey::Ref(id));
                }
            }
        }
    }
    for value in &assigned {
        if let Some(id) = layer_ref_of(value) {
            names.push(ComponentKey::Ref(id));
        }
    }
    let mut may_name: Vec<String> = Vec::new();
    for value in &assigned {
        if let JsValue::String(units) = value {
            may_name.push(String::from_utf16_lossy(units));
        }
    }
    may_name.extend(nested);
    ComponentUse {
        defines: Vec::new(),
        names: uniq(names),
        may_name: uniq(may_name),
    }
}

fn use_of(tree: &crate::renderer::TreeNode) -> ComponentUse {
    let mut parts = vec![own_use(tree)];
    for child in &tree.children {
        if let crate::renderer::TreeChild::Node(child) = child {
            parts.push(use_of(child));
        }
    }
    let mut defines = Vec::new();
    let mut names = Vec::new();
    let mut may_name = Vec::new();
    for part in parts {
        for key in part.defines {
            uniq_push(&mut defines, key);
        }
        for key in part.names {
            uniq_push(&mut names, key);
        }
        for value in part.may_name {
            uniq_push(&mut may_name, value);
        }
    }
    ComponentUse {
        defines,
        names,
        may_name,
    }
}

/// `RenderOrder`: the indices of `siblings` in render order.
pub struct RenderOrder;

impl RenderOrder {
    /// `of(siblings)`: components before the siblings that name them, otherwise as written.
    #[must_use]
    pub fn of(siblings: &[&crate::renderer::TreeNode]) -> Vec<usize> {
        let uses: Vec<ComponentUse> = siblings.iter().map(|sibling| use_of(sibling)).collect();
        if uses.iter().all(|use_| use_.defines.is_empty()) {
            return (0..siblings.len()).collect();
        }
        let mut owners: HashMap<ComponentKey, Vec<usize>> = HashMap::new();
        for (index, use_) in uses.iter().enumerate() {
            for key in &use_.defines {
                let entry = owners.entry(key.clone()).or_default();
                if !entry.contains(&index) {
                    entry.push(index);
                }
            }
        }
        let siblings_defining = |keys: &[ComponentKey], index: usize| -> Vec<usize> {
            let mut found: Vec<usize> = Vec::new();
            for key in keys {
                if let Some(list) = owners.get(key) {
                    for owner in list {
                        if *owner != index && !found.contains(owner) {
                            found.push(*owner);
                        }
                    }
                }
            }
            found
        };
        let needs: Vec<Vec<usize>> = uses
            .iter()
            .enumerate()
            .map(|(index, use_)| siblings_defining(&use_.names, index))
            .collect();
        let may_need: Vec<Vec<usize>> = uses
            .iter()
            .enumerate()
            .map(|(index, use_)| {
                siblings_defining(
                    &use_
                        .may_name
                        .iter()
                        .map(|name| ComponentKey::Name(name.clone()))
                        .collect::<Vec<_>>(),
                    index,
                )
            })
            .collect();
        let mut order: Vec<usize> = Vec::with_capacity(siblings.len());
        let mut pending: Vec<usize> = (0..siblings.len()).collect();
        while !pending.is_empty() {
            let rendered = |indices: &[usize]| indices.iter().all(|index| order.contains(index));
            let next = pending
                .iter()
                .copied()
                .find(|index| rendered(&needs[*index]) && rendered(&may_need[*index]))
                .or_else(|| {
                    pending
                        .iter()
                        .copied()
                        .find(|index| rendered(&needs[*index]))
                })
                .unwrap_or(pending[0]);
            order.push(next);
            pending.retain(|index| *index != next);
        }
        order
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::renderer::{TreeChild, TreeNode};

    fn node(kind: &str, props: &[(&str, JsValue)], children: Vec<TreeChild>) -> TreeNode {
        let mut object = JsObject::new();
        for (key, value) in props {
            object.insert(*key, value.clone());
        }
        TreeNode {
            kind: kind.to_owned(),
            props: JsValue::Object(object),
            children,
        }
    }

    fn text(value: &str) -> JsValue {
        JsValue::String(value.encode_utf16().collect())
    }

    fn ref_handle(id: &str) -> JsValue {
        let mut object = JsObject::new();
        object.insert("$ref", text(id));
        JsValue::Object(object)
    }

    #[test]
    fn defines_before_names() {
        let instance = node("instance", &[("of", text("Card"))], Vec::new());
        let component = node("component", &[("name", text("Card"))], Vec::new());
        let siblings = [&instance, &component];
        assert_eq!(RenderOrder::of(&siblings), vec![1, 0]);
    }

    #[test]
    fn refs_order_like_names() {
        let component = node("component", &[("ref", ref_handle("card"))], Vec::new());
        let instance = node("instance", &[("of", ref_handle("card"))], Vec::new());
        let siblings = [&instance, &component];
        assert_eq!(RenderOrder::of(&siblings), vec![1, 0]);
    }

    #[test]
    fn written_order_without_components() {
        let a = node("frame", &[], Vec::new());
        let b = node("frame", &[], Vec::new());
        let siblings = [&a, &b];
        assert_eq!(RenderOrder::of(&siblings), vec![0, 1]);
    }

    #[test]
    fn text_values_give_way() {
        // A text value that matches a sibling component's name must not hold back a real
        // reference: the component that names the text-free instance renders first.
        let first = node("instance", &[("of", text("Other"))], Vec::new());
        let component = node("component", &[("name", text("Other"))], Vec::new());
        let siblings = [&first, &component];
        assert_eq!(RenderOrder::of(&siblings), vec![1, 0]);
    }

    #[test]
    fn mutual_names_keep_written_order() {
        let a = node(
            "component",
            &[("name", text("A")), ("of", text("B"))],
            Vec::new(),
        );
        let b = node(
            "component",
            &[("name", text("B")), ("of", text("A"))],
            Vec::new(),
        );
        let siblings = [&a, &b];
        assert_eq!(RenderOrder::of(&siblings), vec![0, 1]);
    }
}
