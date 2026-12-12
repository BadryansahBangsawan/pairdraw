//! Component export helpers from `packages/dom-css/src/behaviours/reset.ts` and
//! `packages/dom-css/src/export/components/{fields,groups,properties}.ts`.

use std::collections::{HashMap, HashSet};

use js_value::{JsObject, JsValue};
use scene_graph::scene::Graph;
use scene_graph::types::{
    ComponentPropertyReferenceField, ComponentPropertyType, JsString, SceneNode,
};
use unicode_ident::{is_xid_continue, is_xid_start};

use crate::behaviour::owner_variants;

/// `BUTTON_RESET` (`behaviours/reset.ts:5`).
pub const BUTTON_RESET: [(&str, &str); 8] = [
    ("border", "none"),
    ("padding", "0"),
    ("margin", "0"),
    ("background", "none"),
    ("font", "inherit"),
    ("color", "inherit"),
    ("text-align", "inherit"),
    ("cursor", "pointer"),
];

/// `INPUT_RESET` (`behaviours/reset.ts:29`).
pub const INPUT_RESET: [(&str, &str); 7] = [
    ("border", "none"),
    ("outline", "none"),
    ("padding", "0"),
    ("margin", "0"),
    ("background", "transparent"),
    ("resize", "none"),
    ("box-sizing", "border-box"),
];

pub fn reset_object(entries: &[(&str, &str)]) -> JsObject {
    let mut obj = JsObject::new();
    for &(k, v) in entries {
        obj.insert(k, JsValue::string(v));
    }
    obj
}

/// `inputValue(kind)` (`export/components/fields.ts:28`).
pub fn input_value(kind: &str) -> Option<&'static str> {
    match kind {
        "textField" | "textarea" => Some("value"),
        "numberField" => Some("text"),
        _ => None,
    }
}

/// `isGroup(kind)` (`export/components/groups.ts:21`).
pub fn is_group(kind: &str) -> bool {
    matches!(kind, "radioGroup" | "toggleGroup" | "accordion")
}

/// `claimName(base, taken)` (`export/storybook/names.ts:7`).
pub fn claim_name(base: &str, taken: &mut HashSet<String>) -> String {
    let mut name = base.to_owned();
    let mut n = 2usize;
    while taken.contains(&name) {
        name = format!("{base}{n}");
        n += 1;
    }
    taken.insert(name.clone());
    name
}

fn pascal_case(text: &str) -> String {
    let units: Vec<u16> = text.encode_utf16().collect();
    let mut out = Vec::new();
    for word in es_toolkit::words(&units) {
        out.extend(es_toolkit::capitalize(&word));
    }
    String::from_utf16_lossy(&out)
}

fn camel_case(text: &str) -> String {
    let units: Vec<u16> = text.encode_utf16().collect();
    String::from_utf16_lossy(&es_toolkit::camel_case(&units))
}

/// `identifierName(text, fallback)` (`export/storybook/names.ts:22`).
pub fn identifier_name(text: &str, fallback: &str) -> String {
    let name: String = pascal_case(text)
        .chars()
        .filter(|&c| is_xid_continue(c))
        .collect();
    if name.chars().next().is_some_and(is_xid_start) {
        name
    } else {
        format!("{fallback}{name}")
    }
}

/// A slot prop returned by `slotProps` (`export/components/properties.ts:36`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SlotProp {
    pub name: String,
    pub id: String,
    pub property: String,
}

/// Result of `slotProps` (`export/components/properties.ts:100`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SlotPropsResult {
    pub slots: Vec<SlotProp>,
    pub slot_of: Vec<(String, String)>,
}

/// `slotProps(graph, set, elements, taken, parts)` (`export/components/properties.ts:100`).
pub fn slot_props(
    g: &Graph,
    set: &SceneNode,
    elements: &[String],
    taken: &mut HashSet<String>,
    parts: &HashSet<String>,
) -> SlotPropsResult {
    let definitions: Vec<_> = g
        .behaviour_properties(set)
        .into_iter()
        .filter(|def| def.type_ == ComponentPropertyType::Slot)
        .collect();
    let mut slots: Vec<SlotProp> = Vec::with_capacity(definitions.len());
    let mut by_id: HashMap<JsString, String> = HashMap::with_capacity(definitions.len());
    for def in definitions {
        let property = def.name.to_string();
        let ident = identifier_name(&property, "Content");
        let name = claim_name(&camel_case(&ident), taken);
        by_id.insert(def.id.clone(), name.clone());
        slots.push(SlotProp {
            name,
            id: def.id.to_string(),
            property,
        });
    }
    let variants = owner_variants(g, set);
    let mut slot_of: Vec<(String, String)> = Vec::new();
    let mut drawn: HashSet<String> = HashSet::new();
    for element_key in elements {
        if parts.contains(element_key) {
            continue;
        }
        let path = element_key.split('\0').next().unwrap_or("");
        let path_js = JsString::from(path);
        for variant_id in &variants {
            let Ok(Some(layer_id)) = g.find_layer_by_path(variant_id, &path_js) else {
                continue;
            };
            let Some(layer) = g.node(&layer_id) else {
                continue;
            };
            let Some(refs) = layer.component_property_references.value() else {
                continue;
            };
            let matched = refs
                .iter()
                .find(|r| r.field == ComponentPropertyReferenceField::SlotContent)
                .and_then(|r| by_id.get(&r.property_id));
            if let Some(prop) = matched {
                drawn.insert(prop.clone());
                slot_of.push((element_key.clone(), prop.clone()));
                break;
            }
        }
    }
    slots.retain(|slot| drawn.contains(&slot.name));
    SlotPropsResult { slots, slot_of }
}

impl SlotPropsResult {
    pub fn to_js(&self) -> JsValue {
        let slots = JsValue::Array(
            self.slots
                .iter()
                .map(|s| {
                    let mut obj = JsObject::new();
                    obj.insert("name", JsValue::string(&s.name));
                    obj.insert("id", JsValue::string(&s.id));
                    obj.insert("property", JsValue::string(&s.property));
                    JsValue::Object(obj)
                })
                .collect(),
        );
        let slot_of = JsValue::Array(
            self.slot_of
                .iter()
                .map(|(k, v)| JsValue::Array(vec![JsValue::string(k), JsValue::string(v)]))
                .collect(),
        );
        let mut out = JsObject::new();
        out.insert("slots", slots);
        out.insert("slotOf", slot_of);
        JsValue::Object(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resets_and_predicates() {
        assert_eq!(BUTTON_RESET.len(), 8);
        assert_eq!(INPUT_RESET.len(), 7);
        assert_eq!(input_value("textField"), Some("value"));
        assert_eq!(input_value("textarea"), Some("value"));
        assert_eq!(input_value("numberField"), Some("text"));
        assert_eq!(input_value("button"), None);
        assert!(is_group("radioGroup"));
        assert!(is_group("toggleGroup"));
        assert!(is_group("accordion"));
        assert!(!is_group("tabs"));
    }

    #[test]
    fn identifier_and_claim() {
        assert_eq!(identifier_name("Header Slot", "Content"), "HeaderSlot");
        assert_eq!(identifier_name("123", "Content"), "Content123");
        let mut taken = HashSet::new();
        assert_eq!(claim_name("slot", &mut taken), "slot");
        assert_eq!(claim_name("slot", &mut taken), "slot2");
        assert_eq!(claim_name("slot", &mut taken), "slot3");
    }
}
