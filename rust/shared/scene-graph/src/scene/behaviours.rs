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
