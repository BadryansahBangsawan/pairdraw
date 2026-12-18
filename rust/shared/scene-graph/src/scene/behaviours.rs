//! Component behaviours and layer paths: `behaviours/` (slice S5).

use js_value::{JsObject, JsValue, ops};

use super::plugin_data::schema::{self, Obj, member};
use super::plugin_data::{fields, read_plugin_data, with_plugin_data};
use super::{Graph, GraphResult, kind_of};
use crate::types::{JsString, PluginDataEntry, SceneNode};

/// `BEHAVIOUR_KINDS` (kinds.ts:2).
const BEHAVIOUR_KINDS: &[&str] = &[
    "button",
    "textField",
    "textarea",
    "numberField",
    "toggle",
    "switch",
    "checkbox",
    "radio",
    "radioGroup",
    "toggleGroup",
    "slider",
    "progress",
    "tabs",
    "collapsible",
    "accordion",
];

/// `pairdraw.behaviourKinds` (`pairdraw-api/index.ts:129`): every behaviour kind with its
/// contract's values and parts, in the TS object-key order.
pub fn behaviour_kinds() -> JsValue {
    let value = |id: &str, type_: &str, required: bool| -> JsValue {
        let mut entry = JsObject::new();
        entry.insert("id", JsValue::string(id));
        entry.insert("type", JsValue::string(type_));
        entry.insert("required", JsValue::Bool(required));
        JsValue::Object(entry)
    };
    let part = |id: &str, required: bool, items: Option<bool>, children: Option<&str>| -> JsValue {
        let mut entry = JsObject::new();
        entry.insert("id", JsValue::string(id));
        entry.insert("required", JsValue::Bool(required));
        if let Some(items) = items {
            entry.insert("items", JsValue::Bool(items));
        }
        if let Some(children) = children {
            entry.insert("children", JsValue::string(children));
        }
        JsValue::Object(entry)
    };
    let contract = |kind: &str, values: Vec<JsValue>, parts: Vec<JsValue>| -> JsValue {
        let mut entry = JsObject::new();
        entry.insert("kind", JsValue::string(kind));
        entry.insert("values", JsValue::Array(values));
        entry.insert("parts", JsValue::Array(parts));
        JsValue::Object(entry)
    };
    let text_input = || {
        vec![
            value("value", "text", true),
            value("filled", "boolean", false),
            value("disabled", "boolean", false),
        ]
    };
    let kinds = vec![
        contract(
            "button",
            vec![value("disabled", "boolean", false)],
            Vec::new(),
        ),
        contract("textField", text_input(), Vec::new()),
        contract("textarea", text_input(), Vec::new()),
        contract(
            "numberField",
            vec![
                value("value", "number", false),
                value("text", "text", true),
                value("disabled", "boolean", false),
            ],
            vec![
                part("increment", false, None, None),
                part("decrement", false, None, None),
            ],
        ),
        contract(
            "toggle",
            vec![
                value("value", "boolean", true),
                value("disabled", "boolean", false),
            ],
            Vec::new(),
        ),
        contract(
            "switch",
            vec![
                value("value", "boolean", true),
                value("disabled", "boolean", false),
            ],
            vec![part("thumb", false, None, None)],
        ),
        contract(
            "checkbox",
            vec![
                value("value", "boolean", true),
                value("disabled", "boolean", false),
            ],
            vec![part("indicator", false, None, None)],
        ),
        contract(
            "radio",
            vec![
                value("value", "boolean", true),
                value("disabled", "boolean", false),
            ],
            vec![part("indicator", false, None, None)],
        ),
        contract(
            "radioGroup",
            vec![value("disabled", "boolean", false)],
            vec![part("items", true, Some(true), Some("item"))],
        ),
        contract(
            "toggleGroup",
            vec![value("disabled", "boolean", false)],
            vec![part("items", true, Some(true), Some("item"))],
        ),
        contract(
            "slider",
            vec![
                value("value", "number", false),
                value("disabled", "boolean", false),
            ],
            vec![
                part("track", true, None, None),
                part("range", false, None, None),
                part("thumb", true, None, None),
            ],
        ),
        contract(
            "progress",
            vec![value("value", "number", false)],
            vec![
                part("track", true, None, None),
                part("indicator", true, None, None),
            ],
        ),
        contract(
            "tabs",
            vec![value("value", "choice", false)],
            vec![
                part("list", true, None, Some("trigger")),
                part("panels", false, None, Some("content")),
            ],
        ),
        contract(
            "collapsible",
            vec![
                value("open", "boolean", false),
                value("disabled", "boolean", false),
            ],
            vec![
                part("trigger", true, None, None),
                part("content", true, None, None),
            ],
        ),
        contract(
            "accordion",
            vec![value("disabled", "boolean", false)],
            vec![part("items", true, Some(true), Some("item"))],
        ),
    ];
    JsValue::Array(kinds)
}

fn boolean_binding(value: &JsValue) -> Option<JsValue> {
    Obj::new(value)?
        .req("propertyId", schema::any_string)?
        .opt("on", schema::any_string)?
        .opt("off", schema::any_string)?
        .end()
}

fn finite_number(value: &JsValue) -> Option<JsValue> {
    schema::finite(value).map(|_| value.clone())
}

/// `numberSettingsSchema` (schema.ts:17): `isNumberRange` holds.
fn number_settings(value: &JsValue) -> Option<JsValue> {
    let out = Obj::new(value)?
        .req("min", finite_number)?
        .req("max", finite_number)?
        .req("step", finite_number)?
        .req("default", finite_number)?
        .end()?;
    let n = |key| {
        member(&out, key)
            .and_then(schema::number)
            .unwrap_or(f64::NAN)
    };
    (n("max") > n("min") && n("step") > 0.0).then_some(out)
}

fn property(value: &JsValue) -> Option<JsValue> {
    Obj::new(value)?
        .req("propertyId", schema::any_string)?
        .end()
}

fn interaction_states(value: &JsValue) -> Option<JsValue> {
    let mut out = Obj::new(value)?.req("propertyId", schema::any_string)?;
    for state in ["rest", "hover", "pressed", "focus", "disabled"] {
        out = out.opt(state, schema::any_string)?;
    }
    out.end()
}

/// `behaviourSchema` (schema.ts:41).
pub fn behaviour_schema(value: &JsValue) -> Option<JsValue> {
    Obj::new(value)?
        .req("kind", |v| schema::picklist(v, BEHAVIOUR_KINDS))?
        .req("booleans", |v| schema::record(v, boolean_binding))?
        .opt_or("texts", JsValue::Object(JsObject::new()), |v| {
            schema::record(v, property)
        })?
        .req("numbers", |v| schema::record(v, number_settings))?
        .req("parts", |v| schema::record(v, schema::any_string))?
        .opt("states", interaction_states)?
        .end()
}

/// `pathName(name)` (layers.ts:14): `%`, `/` and `#` percent-encoded.
fn path_name(name: Option<&JsString>) -> GraphResult<Vec<u16>> {
    let name = name.ok_or("TypeError: Cannot read properties of undefined (reading 'replace')")?;
    let mut out = Vec::with_capacity(name.0.len());
    for unit in &name.0 {
        match *unit {
            0x25 => out.extend("%25".encode_utf16()),
            0x2f => out.extend("%2F".encode_utf16()),
            0x23 => out.extend("%23".encode_utf16()),
            other => out.push(other),
        }
    }
    Ok(out)
}

/// `array.at(Number(text))`.
fn at_number(len: usize, text: &[u16]) -> Option<usize> {
    let n = ops::string_to_number(text);
    let k = if n.is_nan() { 0.0 } else { n.trunc() };
    let k = if k < 0.0 { k + len as f64 } else { k };
    (k >= 0.0 && k < len as f64).then_some(k as usize)
}

impl Graph {
    /// `behaviourOwner(graph, node)` (model.ts:68).
    pub fn behaviour_owner<'g>(&'g self, node: &'g SceneNode) -> Option<&'g SceneNode> {
        match kind_of(node) {
            "COMPONENT_SET" => Some(node),
            "COMPONENT" => {
                let parent = node
                    .parent_id
                    .value()
                    .and_then(Option::as_ref)
                    .filter(|p| !p.0.is_empty())
                    .and_then(|p| self.nodes.get(p));
                match parent {
                    Some(p) if kind_of(p) == "COMPONENT_SET" => Some(p),
                    _ => Some(node),
                }
            }
            _ => None,
        }
    }

    /// `hasBehaviour(graph, node)` (layers.ts:6).
    pub fn has_behaviour(&self, node: &SceneNode) -> bool {
        if kind_of(node) != "INSTANCE" {
            return false;
        }
        let Some(component) = node
            .component_id
            .value()
            .and_then(Option::as_ref)
            .filter(|c| !c.0.is_empty())
            .and_then(|c| self.nodes.get(c))
        else {
            return false;
        };
        self.behaviour_owner(component)
            .is_some_and(|owner| read_behaviour(owner).is_some())
    }

    /// `layerPath(graph, rootId, nodeId)` (layers.ts:21).
    pub fn layer_path(&self, root_id: &JsString, id: &JsString) -> GraphResult<JsString> {
        let mut segments: Vec<Vec<u16>> = Vec::new();
        self.closest(id, &mut |graph, node| {
            if node.id.value() == Some(root_id) {
                return Ok(true);
            }
            let parent = node.parent_id.value().and_then(Option::as_ref);
            let twins: Vec<&SceneNode> = match parent.filter(|p| !p.0.is_empty()) {
                Some(p) => graph
                    .get_children(p)
                    .iter()
                    .filter_map(|c| graph.nodes.get(c))
                    .filter(|child| child.name.value() == node.name.value())
                    .collect(),
                None => Vec::new(),
            };
            let index = twins
                .iter()
                .position(|child| child.id.value() == node.id.value())
                .map_or(-1.0, |at| at as f64);
            let mut segment = path_name(node.name.value())?;
            if twins.len() > 1 {
                segment.push(u16::from(b'#'));
                segment.extend(js_json::number_to_string(index).encode_utf16());
            }
            segments.insert(0, segment);
            Ok(false)
        })?;
        Ok(JsString(segments.join(&u16::from(b'/'))))
    }

    /// `findLayerByPath(graph, rootId, path)` (layers.ts:37): the layer's id.
    pub fn find_layer_by_path(
        &self,
        root_id: &JsString,
        path: &JsString,
    ) -> GraphResult<Option<JsString>> {
        let mut current = self.nodes.get(root_id);
        let segments: Vec<&[u16]> = if path.0.is_empty() {
            Vec::new()
        } else {
            path.0.split(|u| *u == u16::from(b'/')).collect()
        };
        for segment in segments {
            let Some(node) = current else {
                return Ok(None);
            };
            let hash = segment.iter().rposition(|u| *u == u16::from(b'#'));
            let name = hash.map_or(segment, |h| &segment[..h]);
            let mut twins = Vec::new();
            for child in self.get_children(node.id.value().unwrap_or(&JsString::default())) {
                if let Some(child) = self.nodes.get(&child)
                    && path_name(child.name.value())? == name
                {
                    twins.push(child);
                }
            }
            let at = match hash {
                None => (!twins.is_empty()).then_some(0),
                Some(h) => at_number(twins.len(), &segment[h + 1..]),
            };
            current = at.and_then(|at| twins.get(at).copied());
        }
        Ok(current.and_then(|n| n.id.value().cloned()))
    }
}

/// `readBehaviour(owner)` (model.ts:76).
pub fn read_behaviour(owner: &SceneNode) -> Option<JsValue> {
    read_plugin_data(
        owner.plugin_data.value().map(Vec::as_slice),
        &fields::BEHAVIOUR,
    )
}

/// `withBehaviour(owner, behaviour)` (model.ts:81); `None` or `null` removes it.
pub fn with_behaviour(
    owner: &SceneNode,
    behaviour: Option<&JsValue>,
) -> GraphResult<Vec<PluginDataEntry>> {
    let behaviour = behaviour.filter(|b| !matches!(b, JsValue::Null | JsValue::Undefined));
    with_plugin_data(
        owner.plugin_data.value().map(Vec::as_slice),
        &fields::BEHAVIOUR,
        behaviour,
    )
}

/// The required values (id, type) and required parts of each kind (`BEHAVIOUR_CONTRACTS`,
/// kinds.ts:88).
fn required(
    kind: &str,
) -> (
    &'static [(&'static str, &'static str)],
    &'static [&'static str],
) {
    match kind {
        "textField" | "textarea" => (&[("value", "text")], &[]),
        "numberField" => (&[("text", "text")], &[]),
        "toggle" | "switch" | "checkbox" | "radio" => (&[("value", "boolean")], &[]),
        "radioGroup" | "toggleGroup" | "accordion" => (&[], &["items"]),
        "slider" => (&[], &["track", "thumb"]),
        "tabs" => (&[], &["list"]),
        "progress" => (&[], &["track", "indicator"]),
        "collapsible" => (&[], &["trigger", "content"]),
        _ => (&[], &[]),
    }
}

/// `record[key]` when `record` owns `key`, as `Object.hasOwn` reads it.
fn own<'v>(behaviour: &'v JsValue, record: &str, key: &str) -> Option<&'v JsValue> {
    member(behaviour, record).and_then(|r| member(r, key))
}

fn text_of(value: Option<&JsValue>) -> Option<&[u16]> {
    match value {
        Some(JsValue::String(s)) if !s.is_empty() => Some(s),
        _ => None,
    }
}

impl Graph {
    /// `behaviourProperties(graph, owner)` (model.ts:89): the owner's properties, then a set's
    /// variants' own, the first of each id kept.
    pub fn behaviour_properties<'g>(
        &'g self,
        owner: &'g SceneNode,
    ) -> Vec<&'g crate::types::ComponentPropertyDefinition> {
        let own = owner
            .component_property_definitions
            .value()
            .into_iter()
            .flatten();
        let variants: Vec<&crate::types::ComponentPropertyDefinition> =
            if kind_of(owner) == "COMPONENT_SET" {
                owner
                    .child_ids
                    .value()
                    .into_iter()
                    .flatten()
                    .filter_map(|id| self.nodes.get(id))
                    .flat_map(|n| {
                        n.component_property_definitions
                            .value()
                            .into_iter()
                            .flatten()
                    })
                    .collect()
            } else {
                Vec::new()
            };
        let mut seen: Vec<&JsString> = Vec::new();
        own.chain(variants)
            .filter(|definition| {
                if seen.contains(&&definition.id) {
                    return false;
                }
                seen.push(&definition.id);
                true
            })
            .collect()
    }

    /// `behaviourToSpec(graph, owner, behaviour)` (behaviours/spec.ts:233): the stored behaviour
    /// with ids back to names; a binding whose property is gone is left out.
    pub fn behaviour_to_spec(
        &self,
        owner: &SceneNode,
        behaviour: &JsValue,
    ) -> Result<JsValue, String> {
        const NOT_OBJECT: &str = "Cannot convert undefined or null to object";
        let properties = self.behaviour_properties(owner);
        let name_of = |id: Option<&JsValue>| -> Option<JsString> {
            let JsValue::String(units) = id? else {
                return None;
            };
            properties
                .iter()
                .find(|definition| definition.id.0 == *units)
                .map(|definition| definition.name.clone())
        };
        let JsValue::Object(record) = behaviour else {
            return Ok(JsValue::Object(JsObject::new()));
        };
        // `Object.entries(behaviour.booleans)` and the others throw on undefined and null.
        for key in ["booleans", "texts", "parts", "numbers"] {
            if matches!(
                record.get(key),
                None | Some(JsValue::Undefined) | Some(JsValue::Null)
            ) {
                return Err(NOT_OBJECT.into());
            }
        }
        let mut spec = JsObject::new();
        spec.insert(
            "kind",
            record.get("kind").cloned().unwrap_or(JsValue::Undefined),
        );

        let mut values = JsObject::new();
        if let Some(JsValue::Object(booleans)) = record.get("booleans") {
            for (value_id, binding) in booleans.iter() {
                let JsValue::Object(binding) = binding else {
                    continue;
                };
                let Some(name) = name_of(binding.get("propertyId")) else {
                    continue;
                };
                let on = binding.get("on").cloned().unwrap_or(JsValue::Undefined);
                let off = binding.get("off").cloned().unwrap_or(JsValue::Undefined);
                let value = if ops::truthy(&on) || ops::truthy(&off) {
                    let mut entry = JsObject::new();
                    entry.insert("property", JsValue::String(name.0.clone()));
                    if !matches!(on, JsValue::Undefined) {
                        entry.insert("on", on);
                    }
                    if !matches!(off, JsValue::Undefined) {
                        entry.insert("off", off);
                    }
                    JsValue::Object(entry)
                } else {
                    JsValue::String(name.0.clone())
                };
                values.insert(value_id, value);
            }
        }
        if let Some(JsValue::Object(texts)) = record.get("texts") {
            for (value_id, _) in texts.iter() {
                let value_name = String::from_utf16_lossy(value_id);
                let name = name_of(super::extra::text_binding(behaviour, &value_name).as_ref());
                if let Some(name) = name {
                    values.insert(value_id, JsValue::String(name.0.clone()));
                }
            }
        }
        if values.iter().next().is_some() {
            spec.insert("values", JsValue::Object(values));
        }

        match record.get("numbers") {
            Some(JsValue::String(units)) => {
                spec.insert("numbers", JsValue::String(units.clone()));
            }
            Some(JsValue::Array(items)) if !items.is_empty() => {
                spec.insert("numbers", JsValue::Array(items.clone()));
            }
            Some(JsValue::Object(numbers)) if numbers.iter().next().is_some() => {
                spec.insert("numbers", JsValue::Object(numbers.clone()));
            }
            _ => {}
        }

        let mut parts = JsObject::new();
        if let Some(JsValue::Object(given)) = record.get("parts") {
            for (part_id, id) in given.iter() {
                if let Some(name) = name_of(Some(id)) {
                    parts.insert(part_id, JsValue::String(name.0.clone()));
                }
            }
        }
        if parts.iter().next().is_some() {
            spec.insert("parts", JsValue::Object(parts));
        }

        if let Some(JsValue::Object(states)) = record.get("states")
            && let Some(name) = name_of(states.get("propertyId"))
        {
            let mut entry = JsObject::new();
            for (key, value) in states.iter() {
                if String::from_utf16_lossy(key) != "propertyId"
                    && !matches!(value, JsValue::Undefined)
                {
                    entry.insert(key, value.clone());
                }
            }
            entry.insert("property", JsValue::String(name.0.clone()));
            spec.insert("states", JsValue::Object(entry));
        }
        Ok(JsValue::Object(spec))
    }

    /// `missingBindings(graph, owner, behaviour)` (model.ts:109), for a behaviour the schema
    /// read.
    pub fn missing_bindings(&self, owner: &SceneNode, behaviour: &JsValue) -> Vec<&'static str> {
        let properties = self.behaviour_properties(owner);
        let bound = |property: Option<&[u16]>, types: &[&str]| {
            property.is_some_and(|id| {
                properties
                    .iter()
                    .find(|d| d.id.0 == id)
                    .is_some_and(|d| types.contains(&d.type_.as_str()))
            })
        };
        let kind = match member(behaviour, "kind") {
            Some(JsValue::String(k)) => String::from_utf16_lossy(k),
            _ => String::new(),
        };
        let (values, parts) = required(&kind);
        let mut missing = Vec::new();
        for (id, type_) in values {
            let unbound = if *type_ == "text" {
                let property = own(behaviour, "texts", id).and_then(|b| member(b, "propertyId"));
                !bound(text_of(property), &["TEXT"])
            } else {
                let property = own(behaviour, "booleans", id).and_then(|b| member(b, "propertyId"));
                !bound(text_of(property), &["VARIANT", "BOOLEAN"])
            };
            if unbound {
                missing.push(*id);
            }
        }
        for id in parts {
            if !bound(text_of(own(behaviour, "parts", id)), &["SLOT"]) {
                missing.push(*id);
            }
        }
        if let Some(states) = member(behaviour, "states")
            && ops::truthy(states)
            && !bound(text_of(member(states, "propertyId")), &["VARIANT"])
        {
            missing.push("states");
        }
        missing
    }
}

// ---------------------------------------------------------------------------------------------
// `behaviours/spec.ts` and the contract tables (`kinds.ts`): the behaviour a component or set
// builds from a spec whose properties are named, and the tabs check. Additive; readers above
// keep their behavior.

use crate::types::{ComponentPropertyDefinition, ComponentPropertyType};

/// `DEFAULT_NUMBER_SETTINGS` (model.ts:19).
pub const DEFAULT_NUMBER_SETTINGS: (f64, f64, f64, f64) = (0.0, 100.0, 1.0, 50.0);

/// A value of a control (`BehaviourValueContract`, kinds.ts:38).
#[derive(Clone, Copy, Debug)]
pub struct BehaviourValueContract {
    pub id: &'static str,
    /// `boolean`, `text`, `number` or `choice`.
    pub type_: &'static str,
    pub required: bool,
}

/// A Reka subcomponent bound to a slot (`BehaviourPartContract`, kinds.ts:49).
#[derive(Clone, Copy, Debug)]
pub struct BehaviourPartContract {
    pub id: &'static str,
    pub required: bool,
    pub items: bool,
    pub children: &'static str,
}

/// The values and parts a kind has (`BehaviourContract`, kinds.ts:61).
#[derive(Clone, Copy, Debug)]
pub struct BehaviourContract {
    pub values: &'static [BehaviourValueContract],
    pub parts: &'static [BehaviourPartContract],
}

const TEXT_INPUT_VALUES: &[BehaviourValueContract] = &[
    BehaviourValueContract {
        id: "value",
        type_: "text",
        required: true,
    },
    BehaviourValueContract {
        id: "filled",
        type_: "boolean",
        required: false,
    },
    BehaviourValueContract {
        id: "disabled",
        type_: "boolean",
        required: false,
    },
];
const BOOLEAN_VALUE: &[BehaviourValueContract] = &[
    BehaviourValueContract {
        id: "value",
        type_: "boolean",
        required: true,
    },
    BehaviourValueContract {
        id: "disabled",
        type_: "boolean",
        required: false,
    },
];
const DISABLED_ONLY: &[BehaviourValueContract] = &[BehaviourValueContract {
    id: "disabled",
    type_: "boolean",
    required: false,
}];
const ITEMS_PART: BehaviourPartContract = BehaviourPartContract {
    id: "items",
    required: true,
    items: true,
    children: "item",
};

/// `BEHAVIOUR_CONTRACTS` (kinds.ts:88).
#[must_use]
pub fn behaviour_contract(kind: &str) -> Option<BehaviourContract> {
    Some(match kind {
        "button" => BehaviourContract {
            values: DISABLED_ONLY,
            parts: &[],
        },
        "textField" | "textarea" => BehaviourContract {
            values: TEXT_INPUT_VALUES,
            parts: &[],
        },
        "numberField" => BehaviourContract {
            values: &[
                BehaviourValueContract {
                    id: "value",
                    type_: "number",
                    required: false,
                },
                BehaviourValueContract {
                    id: "text",
                    type_: "text",
                    required: true,
                },
                BehaviourValueContract {
                    id: "disabled",
                    type_: "boolean",
                    required: false,
                },
            ],
            parts: &[
                BehaviourPartContract {
                    id: "increment",
                    required: false,
                    items: false,
                    children: "",
                },
                BehaviourPartContract {
                    id: "decrement",
                    required: false,
                    items: false,
                    children: "",
                },
            ],
        },
        "toggle" => BehaviourContract {
            values: BOOLEAN_VALUE,
            parts: &[],
        },
        "radio" => BehaviourContract {
            values: BOOLEAN_VALUE,
            parts: &[BehaviourPartContract {
                id: "indicator",
                required: false,
                items: false,
                children: "",
            }],
        },
        "switch" => BehaviourContract {
            values: BOOLEAN_VALUE,
            parts: &[BehaviourPartContract {
                id: "thumb",
                required: false,
                items: false,
                children: "",
            }],
        },
        "checkbox" => BehaviourContract {
            values: BOOLEAN_VALUE,
            parts: &[BehaviourPartContract {
                id: "indicator",
                required: false,
                items: false,
                children: "",
            }],
        },
        "radioGroup" | "toggleGroup" | "accordion" => BehaviourContract {
            values: DISABLED_ONLY,
            parts: &[ITEMS_PART],
        },
        "slider" => BehaviourContract {
            values: &[
                BehaviourValueContract {
                    id: "value",
                    type_: "number",
                    required: false,
                },
                BehaviourValueContract {
                    id: "disabled",
                    type_: "boolean",
                    required: false,
                },
            ],
            parts: &[
                BehaviourPartContract {
                    id: "track",
                    required: true,
                    items: false,
                    children: "",
                },
                BehaviourPartContract {
                    id: "range",
                    required: false,
                    items: false,
                    children: "",
                },
                BehaviourPartContract {
                    id: "thumb",
                    required: true,
                    items: false,
                    children: "",
                },
            ],
        },
        "tabs" => BehaviourContract {
            values: &[BehaviourValueContract {
                id: "value",
                type_: "choice",
                required: false,
            }],
            parts: &[
                BehaviourPartContract {
                    id: "list",
                    required: true,
                    items: false,
                    children: "trigger",
                },
                BehaviourPartContract {
                    id: "panels",
                    required: false,
                    items: false,
                    children: "content",
                },
            ],
        },
        "progress" => BehaviourContract {
            values: &[BehaviourValueContract {
                id: "value",
                type_: "number",
                required: false,
            }],
            parts: &[
                BehaviourPartContract {
                    id: "track",
                    required: true,
                    items: false,
                    children: "",
                },
                BehaviourPartContract {
                    id: "indicator",
                    required: true,
                    items: false,
                    children: "",
                },
            ],
        },
        "collapsible" => BehaviourContract {
            values: &[
                BehaviourValueContract {
                    id: "open",
                    type_: "boolean",
                    required: false,
                },
                BehaviourValueContract {
                    id: "disabled",
                    type_: "boolean",
                    required: false,
                },
            ],
            parts: &[
                BehaviourPartContract {
                    id: "trigger",
                    required: true,
                    items: false,
                    children: "",
                },
                BehaviourPartContract {
                    id: "content",
                    required: true,
                    items: false,
                    children: "",
                },
            ],
        },
        _ => return None,
    })
}

/// `isNumberRange(settings)` (schema.ts:12).
#[must_use]
pub fn is_number_range(min: f64, max: f64, step: f64) -> bool {
    max > min && step > 0.0
}

fn object(entries: Vec<(&str, JsValue)>) -> JsValue {
    let mut out = JsObject::new();
    for (key, value) in entries {
        out.insert(key, value);
    }
    JsValue::Object(out)
}

fn string(text: &str) -> JsValue {
    JsValue::String(text.encode_utf16().collect())
}

fn number(value: f64) -> JsValue {
    JsValue::Number(value)
}

/// `emptyBehaviour(kind)` (model.ts:51): number values at their defaults, nothing bound.
#[must_use]
pub fn empty_behaviour(kind: &str) -> JsValue {
    let mut numbers = JsObject::new();
    if let Some(contract) = behaviour_contract(kind) {
        for value in contract
            .values
            .iter()
            .filter(|value| value.type_ == "number")
        {
            numbers.insert(
                value.id,
                object(vec![
                    ("min", number(DEFAULT_NUMBER_SETTINGS.0)),
                    ("max", number(DEFAULT_NUMBER_SETTINGS.1)),
                    ("step", number(DEFAULT_NUMBER_SETTINGS.2)),
                    ("default", number(DEFAULT_NUMBER_SETTINGS.3)),
                ]),
            );
        }
    }
    object(vec![
        ("kind", string(kind)),
        ("booleans", JsValue::Object(JsObject::new())),
        ("texts", JsValue::Object(JsObject::new())),
        ("numbers", JsValue::Object(numbers)),
        ("parts", JsValue::Object(JsObject::new())),
    ])
}

const ON_NAMES: [&str; 8] = [
    "on", "true", "yes", "checked", "pressed", "open", "selected", "active",
];
const OFF_NAMES: [&str; 7] = [
    "off",
    "false",
    "no",
    "unchecked",
    "closed",
    "default",
    "inactive",
];

fn named(names: &[&str], options: &[String]) -> Option<String> {
    options
        .iter()
        .find(|option| names.contains(&option.trim().to_lowercase().as_str()))
        .cloned()
}

/// `guessOnOff(options, explicit)` (spec.ts:24): the values that likely mean on and off.
#[must_use]
pub fn guess_on_off(
    options: &[String],
    on: Option<&str>,
    off: Option<&str>,
) -> (Option<String>, Option<String>) {
    let guessed_on = on
        .map(str::to_owned)
        .or_else(|| named(&ON_NAMES, options))
        .or_else(|| options.first().cloned());
    let guessed_off = off
        .map(str::to_owned)
        .or_else(|| named(&OFF_NAMES, options))
        .or_else(|| {
            options
                .iter()
                .find(|option| Some(*option) != guessed_on.as_ref())
                .cloned()
        });
    (guessed_on, guessed_off)
}

const STATE_NAMES: [(&str, &[&str]); 5] = [
    ("rest", &["default", "rest", "idle", "normal", "enabled"]),
    ("hover", &["hover", "hovered", "hovering"]),
    ("pressed", &["pressed", "active", "down", "pressing"]),
    (
        "focus",
        &["focus", "focused", "focus visible", "focus-visible"],
    ),
    ("disabled", &["disabled", "inactive"]),
];

/// `guessInteractionStates(propertyId, values)` (model.ts:140).
#[must_use]
pub fn guess_interaction_states(property_id: &str, values: &[String]) -> JsValue {
    let mut entries = vec![("propertyId", string(property_id))];
    for (state, names) in STATE_NAMES {
        let found = values
            .iter()
            .find(|value| names.contains(&value.trim().to_lowercase().as_str()));
        if let Some(found) = found {
            entries.push((state, string(found)));
        }
    }
    object(entries)
}

fn listed(items: &[&str]) -> String {
    items
        .iter()
        .map(|id| format!("\"{id}\""))
        .collect::<Vec<String>>()
        .join(", ")
}

fn display(value: &JsValue) -> String {
    let text = ops::to_js_string(value).unwrap_or_default();
    String::from_utf16_lossy(&text)
}

fn find_property<'g>(
    properties: &[&'g ComponentPropertyDefinition],
    name: &JsValue,
    types: &[ComponentPropertyType],
    what: &str,
) -> Result<&'g ComponentPropertyDefinition, String> {
    if let JsValue::String(units) = name
        && let Some(found) = properties
            .iter()
            .find(|item| item.name.0 == *units && types.contains(&item.type_))
    {
        return Ok(found);
    }
    let name = display(name);
    let available: Vec<String> = properties
        .iter()
        .filter(|item| types.contains(&item.type_))
        .map(|item| item.name.to_rust().unwrap_or_default())
        .collect();
    let type_names: Vec<&str> = types.iter().map(|t| t.as_str()).collect();
    Err(format!(
        "{what} needs a {} property named \"{name}\"; the component has {}",
        type_names.join(" or "),
        if available.is_empty() {
            "none".to_owned()
        } else {
            available
                .iter()
                .map(|name| format!("\"{name}\""))
                .collect::<Vec<String>>()
                .join(", ")
        }
    ))
}

fn member_text(value: &JsValue, key: &str) -> Option<String> {
    match member(value, key) {
        Some(JsValue::String(units)) => Some(String::from_utf16_lossy(units)),
        _ => None,
    }
}

/// `Object.entries(value)`: an object's own keys in order, or an array's indexes.
fn entries_like(value: &JsValue) -> Vec<(String, JsValue)> {
    match value {
        JsValue::Object(object) => object
            .iter()
            .map(|(key, item)| (String::from_utf16_lossy(key), item.clone()))
            .collect(),
        JsValue::Array(items) => items
            .iter()
            .enumerate()
            .map(|(index, item)| (index.to_string(), item.clone()))
            .collect(),
        _ => Vec::new(),
    }
}

/// `binding.property`, the name a value binding gives; `null` throws as TS reads `.property`.
fn binding_property(binding: &JsValue) -> Result<JsValue, String> {
    match binding {
        JsValue::String(_) => Ok(binding.clone()),
        JsValue::Object(object) => Ok(object
            .get("property")
            .cloned()
            .unwrap_or(JsValue::Undefined)),
        JsValue::Null => Err("Cannot read properties of null (reading 'property')".to_owned()),
        _ => Ok(JsValue::Undefined),
    }
}

fn options_of(definition: &ComponentPropertyDefinition) -> Vec<String> {
    definition
        .variant_options
        .value()
        .map(|options| {
            options
                .iter()
                .map(|option| String::from_utf16_lossy(&option.0))
                .collect()
        })
        .unwrap_or_default()
}

fn resolve_value(
    kind: &str,
    contract: &BehaviourContract,
    properties: &[&ComponentPropertyDefinition],
    behaviour: &mut JsObject,
    value_id: &str,
    binding: &JsValue,
) -> Result<(), String> {
    let Some(value) = contract.values.iter().find(|value| value.id == value_id) else {
        let ids: Vec<&str> = contract.values.iter().map(|value| value.id).collect();
        return Err(format!(
            "A {kind} has no value \"{value_id}\"; it has {}",
            listed(&ids)
        ));
    };
    let name = binding_property(binding)?;
    let binding_object = |entries: Vec<(&str, JsValue)>| object(entries);
    if value.type_ == "choice" {
        let definition = find_property(
            properties,
            &name,
            &[ComponentPropertyType::Variant],
            value_id,
        )?;
        put(
            behaviour,
            "booleans",
            value_id,
            binding_object(vec![(
                "propertyId",
                string(&definition.id.to_rust().unwrap_or_default()),
            )]),
        );
        return Ok(());
    }
    if value.type_ == "text" {
        let definition =
            find_property(properties, &name, &[ComponentPropertyType::Text], value_id)?;
        put(
            behaviour,
            "texts",
            value_id,
            binding_object(vec![(
                "propertyId",
                string(&definition.id.to_rust().unwrap_or_default()),
            )]),
        );
        return Ok(());
    }
    let definition = find_property(
        properties,
        &name,
        &[
            ComponentPropertyType::Variant,
            ComponentPropertyType::Boolean,
        ],
        value_id,
    )?;
    let property_id = definition.id.to_rust().unwrap_or_default();
    if definition.type_ == ComponentPropertyType::Boolean {
        put(
            behaviour,
            "booleans",
            value_id,
            binding_object(vec![("propertyId", string(&property_id))]),
        );
        return Ok(());
    }
    let options = options_of(definition);
    let explicit_on = binding_object_field(binding, "on");
    let explicit_off = binding_object_field(binding, "off");
    let (on, off) = guess_on_off(&options, explicit_on.as_deref(), explicit_off.as_deref());
    for choice in [&on, &off] {
        if let Some(choice) = choice
            && !options.contains(choice)
        {
            return Err(format!(
                "\"{}\" has no value \"{choice}\"; it has {}",
                definition.name.to_rust().unwrap_or_default(),
                options.join(", ")
            ));
        }
    }
    let mut entries = vec![("propertyId", string(&property_id))];
    if let Some(on) = on {
        entries.push(("on", string(&on)));
    }
    if let Some(off) = off {
        entries.push(("off", string(&off)));
    }
    put(behaviour, "booleans", value_id, binding_object(entries));
    Ok(())
}

fn as_string_field(value: &JsValue, key: &str) -> Option<String> {
    member_text(value, key)
}

fn binding_object_field(binding: &JsValue, key: &str) -> Option<String> {
    as_string_field(binding, key)
}

fn put(target: &mut JsObject, record: &str, key: &str, value: JsValue) {
    let mut entries = Vec::new();
    if let Some(JsValue::Object(existing)) = target.get(record) {
        for (name, item) in existing.iter() {
            entries.push((JsString(name.to_vec()), item.clone()));
        }
    }
    match entries
        .iter_mut()
        .find(|(name, _)| name.0 == key.encode_utf16().collect::<Vec<u16>>())
    {
        Some((_, item)) => *item = value,
        None => entries.push((JsString(key.encode_utf16().collect()), value)),
    }
    let mut record_entries = JsObject::new();
    for (name, item) in entries {
        record_entries.insert(&name.0, item);
    }
    target.insert(record, JsValue::Object(record_entries));
}

fn resolve_states(
    kind: &str,
    properties: &[&ComponentPropertyDefinition],
    behaviour: &mut JsObject,
    states: &JsValue,
) -> Result<(), String> {
    let (name, explicit) = match states {
        JsValue::String(_) => (states.clone(), None),
        JsValue::Object(object) => (
            object
                .get("property")
                .cloned()
                .unwrap_or(JsValue::Undefined),
            Some(states),
        ),
        JsValue::Null => {
            return Err("Cannot read properties of null (reading 'property')".to_owned());
        }
        _ => (JsValue::Undefined, None),
    };
    let _ = kind;
    let definition = find_property(
        properties,
        &name,
        &[ComponentPropertyType::Variant],
        "states",
    )?;
    let property_id = definition.id.to_rust().unwrap_or_default();
    let options = options_of(definition);
    let guessed = guess_interaction_states(&property_id, &options);
    let JsValue::Object(mut guessed) = guessed else {
        return Ok(());
    };
    if let Some(JsValue::Object(explicit)) = explicit {
        for key in ["rest", "hover", "pressed", "focus", "disabled"] {
            if let Some(JsValue::String(units)) = explicit.get(key) {
                guessed.insert(key, JsValue::String(units.clone()));
            }
        }
    }
    behaviour.insert("states", JsValue::Object(guessed));
    Ok(())
}

impl Graph {
    /// `behaviourFromSpec(graph, owner, spec)` (spec.ts:119).
    ///
    /// # Errors
    /// The message a name, value, range, part or tabs check fails with.
    pub fn behaviour_from_spec(
        &self,
        owner: &SceneNode,
        spec: &JsValue,
    ) -> Result<JsValue, String> {
        let kind = member_text(spec, "kind").unwrap_or_default();
        let contract = behaviour_contract(&kind)
            .ok_or_else(|| "Cannot read properties of undefined (reading 'values')".to_owned())?;
        let properties = self.behaviour_properties(owner);
        let empty = empty_behaviour(&kind);
        let JsValue::Object(mut behaviour) = empty else {
            return Ok(empty);
        };
        if let Some(values) = member(spec, "values") {
            for (value_id, binding) in entries_like(values) {
                resolve_value(
                    &kind,
                    &contract,
                    &properties,
                    &mut behaviour,
                    &value_id,
                    &binding,
                )?;
            }
        }
        if let Some(numbers) = member(spec, "numbers") {
            let number_values: Vec<&str> = contract
                .values
                .iter()
                .filter(|value| value.type_ == "number")
                .map(|value| value.id)
                .collect();
            for (value_id, settings) in entries_like(numbers) {
                if !number_values.contains(&value_id.as_str()) {
                    return Err(format!(
                        "A {kind} has no number value \"{value_id}\"; it has {}",
                        listed(&number_values)
                    ));
                }
                // `{ ...behaviour.numbers[valueId], ...stripUndefined(settings) }`: the raw
                // settings spread over the defaults keep every key they carry.
                let mut range = match object(vec![
                    ("min", number(DEFAULT_NUMBER_SETTINGS.0)),
                    ("max", number(DEFAULT_NUMBER_SETTINGS.1)),
                    ("step", number(DEFAULT_NUMBER_SETTINGS.2)),
                    ("default", number(DEFAULT_NUMBER_SETTINGS.3)),
                ]) {
                    JsValue::Object(object) => object,
                    _ => JsObject::new(),
                };
                match &settings {
                    JsValue::Object(object) => {
                        for (key, value) in object.iter() {
                            if !matches!(value, JsValue::Undefined) {
                                range.insert(key, value.clone());
                            }
                        }
                    }
                    // A string spreads its indices, as `{...'ab'}` does.
                    JsValue::String(units) => {
                        for (index, unit) in units.iter().enumerate() {
                            let key: Vec<u16> = index.to_string().encode_utf16().collect();
                            range.insert(&key, JsValue::String(vec![*unit]));
                        }
                    }
                    _ => {}
                }
                // `settings.max > settings.min && settings.step > 0`: two strings compare by
                // UTF-16 code unit, anything else by its number, as JS's `>` does.
                let compare = |left: Option<&JsValue>, right: Option<&JsValue>| {
                    let number_of = |value: Option<&JsValue>| {
                        value
                            .and_then(|value| ops::to_number(value).ok())
                            .unwrap_or(f64::NAN)
                    };
                    match (left, right) {
                        (Some(JsValue::String(a)), Some(JsValue::String(b))) => a > b,
                        _ => number_of(left) > number_of(right),
                    }
                };
                let zero = JsValue::Number(0.0);
                let step_above_zero = compare(range.get("step"), Some(&zero));
                if !(compare(range.get("max"), range.get("min")) && step_above_zero) {
                    return Err(format!(
                        "\"{value_id}\" needs max above min and a positive step"
                    ));
                }
                put(&mut behaviour, "numbers", &value_id, JsValue::Object(range));
            }
        }
        if let Some(parts) = member(spec, "parts") {
            for (part_id, slot_name) in entries_like(parts) {
                if !contract.parts.iter().any(|part| part.id == part_id) {
                    let ids: Vec<&str> = contract.parts.iter().map(|part| part.id).collect();
                    return Err(format!(
                        "A {kind} has no part \"{part_id}\"; it has {}",
                        listed(&ids)
                    ));
                }
                let definition = find_property(
                    &properties,
                    &slot_name,
                    &[ComponentPropertyType::Slot],
                    &part_id,
                )?;
                let id = definition.id.to_rust().unwrap_or_default();
                let taken = parts_taken(&behaviour)
                    .into_iter()
                    .find(|(_, slot)| *slot == id);
                if let Some((taken, _)) = taken {
                    return Err(format!(
                        "\"{}\" is already the {taken}; a slot draws one part",
                        display(&slot_name)
                    ));
                }
                put(&mut behaviour, "parts", &part_id, string(&id));
            }
        }
        if let Some(states) = member(spec, "states") {
            resolve_states(&kind, &properties, &mut behaviour, states)?;
        }
        let behaviour_value = JsValue::Object(behaviour);
        self.validate_choice_values(owner, &behaviour_value)?;
        Ok(behaviour_value)
    }

    /// `validateChoiceValues(graph, owner, behaviour)` (spec.ts:236).
    ///
    /// # Errors
    /// The message for trigger words that differ from the choice property's values.
    pub fn validate_choice_values(
        &self,
        owner: &SceneNode,
        behaviour: &JsValue,
    ) -> Result<(), String> {
        if member_text(behaviour, "kind").as_deref() != Some("tabs") {
            return Ok(());
        }
        let Some(binding) = own(behaviour, "booleans", "value") else {
            return Ok(());
        };
        let Some(list_property_id) = own(behaviour, "parts", "list").and_then(|v| match v {
            JsValue::String(units) => Some(JsString(units.clone())),
            _ => None,
        }) else {
            return Ok(());
        };
        let Some(binding_property) = member_text(binding, "propertyId") else {
            return Ok(());
        };
        let properties = self.behaviour_properties(owner);
        let Some(definition) = properties.iter().find(|item| {
            item.id.to_rust().as_deref() == Some(&binding_property)
                && item.type_ == ComponentPropertyType::Variant
        }) else {
            return Ok(());
        };
        let labels = self.trigger_labels(owner, &list_property_id)?;
        let options = options_of(definition);
        if labels.is_empty() {
            return Ok(());
        }
        if labels.len() != options.len() || labels.iter().zip(options.iter()).any(|(a, b)| a != b) {
            return Err(format!(
                "\"{}\" offers {}; the tabs' triggers are {}",
                definition.name.to_rust().unwrap_or_default(),
                options.join(", "),
                labels.join(", ")
            ));
        }
        Ok(())
    }

    fn trigger_labels(
        &self,
        owner: &SceneNode,
        list_property_id: &JsString,
    ) -> Result<Vec<String>, String> {
        let variants: Vec<JsString> = if kind_of(owner) == "COMPONENT_SET" {
            self.get_children(owner.id.value().unwrap_or(&JsString::default()))
                .into_iter()
                .filter(|id| {
                    self.nodes
                        .get(id)
                        .is_some_and(|n| kind_of(n) == "COMPONENT")
                })
                .collect()
        } else {
            owner.id.value().cloned().into_iter().collect()
        };
        let mut frames: Vec<JsString> = Vec::new();
        for variant in &variants {
            let Some(variant_node) = self.nodes.get(variant) else {
                continue;
            };
            let found = self.list_frames(variant_node, list_property_id);
            if found.is_empty() {
                return Err(format!(
                    "The variant \"{}\" has no frame bound to the tabs' list slot",
                    variant_node
                        .name
                        .value()
                        .map_or_else(String::new, |name| String::from_utf16_lossy(&name.0))
                ));
            }
            frames.extend(found);
        }
        let labels = frames
            .first()
            .map(|frame| self.child_labels(frame))
            .unwrap_or_default();
        for frame in frames.iter().skip(1) {
            let others = self.child_labels(frame);
            if others.len() != labels.len() || others.iter().zip(labels.iter()).any(|(a, b)| a != b)
            {
                return Err(format!(
                    "The tabs' triggers differ between variants; {}",
                    if frames.is_empty() {
                        "they have none".to_owned()
                    } else {
                        format!("the first has {}", labels.join(", "))
                    }
                ));
            }
        }
        Ok(labels)
    }

    fn child_labels(&self, frame: &JsString) -> Vec<String> {
        self.get_children(frame)
            .into_iter()
            .filter_map(|child| self.nodes.get(&child))
            .map(|child| self.text_of(child))
            .collect()
    }

    fn list_frames(&self, variant: &SceneNode, list_property_id: &JsString) -> Vec<JsString> {
        let mut frames = Vec::new();
        let mut stack: Vec<JsString> =
            self.get_children(variant.id.value().unwrap_or(&JsString::default()));
        while let Some(id) = stack.pop() {
            let Some(node) = self.nodes.get(&id) else {
                continue;
            };
            match crate::scene::slots::slot_property_id(node) {
                Some(found) if found == *list_property_id => frames.push(id),
                _ if kind_of(node) != "INSTANCE" => {
                    let mut children = self.get_children(&id);
                    stack.append(&mut children);
                }
                _ => {}
            }
        }
        frames.reverse();
        frames
    }

    fn text_of(&self, node: &SceneNode) -> String {
        if kind_of(node) == "TEXT" {
            return node
                .text
                .value()
                .map_or_else(String::new, |text| String::from_utf16_lossy(&text.0));
        }
        self.get_children(node.id.value().unwrap_or(&JsString::default()))
            .into_iter()
            .filter_map(|child| self.nodes.get(&child))
            .map(|child| self.text_of(child))
            .collect::<Vec<String>>()
            .join(" ")
    }
}

fn parts_taken(behaviour: &JsObject) -> Vec<(String, String)> {
    match behaviour.get("parts") {
        Some(JsValue::Object(parts)) => parts
            .iter()
            .filter_map(|(key, value)| match value {
                JsValue::String(units) => Some((
                    String::from_utf16_lossy(key),
                    String::from_utf16_lossy(units),
                )),
                _ => None,
            })
            .collect(),
        _ => Vec::new(),
    }
}
