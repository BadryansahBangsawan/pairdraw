//! `components/behaviours/complete.ts`: actions that create what a behaviour is missing and bind
//! it in the same undo step.

use std::rc::Rc;

use js_value::{JsObject, JsValue};
use scene_graph::scene::Graph;
use scene_graph::scene::behaviours::read_behaviour;
use scene_graph::scene::undo::Program;
use scene_graph::types::{
    ComponentPropertyDefinition, ComponentPropertyReference, ComponentPropertyReferenceField,
    ComponentPropertyType, Field, JsString, NodeField, NodePatch, SceneNode, Slot, TextAutoResize,
};

use super::Act;
use super::variants::VariantEdit;
use crate::{Act as RootAct, Editor, R, kind, node_id, patch, truthy_parent};

const PADDING: f64 = 20.0;
const SET_GAP: f64 = 20.0;
/// The variant value a new states property draws each interaction state with.
const STATE_VALUES: [(&str, &str); 5] = [
    ("rest", "Default"),
    ("hover", "Hover"),
    ("pressed", "Pressed"),
    ("focus", "Focus"),
    ("disabled", "Disabled"),
];
const STATE_PROPERTY_NAMES: [&str; 3] = ["State", "Interaction", "Interaction state"];

fn units(text: &str) -> JsValue {
    JsValue::String(text.encode_utf16().collect())
}

/// `{...behaviour, [key]: {...behaviour[key], [entry_key]: entry}}`.
fn with_entry(behaviour: &JsValue, key: &str, entry_key: &JsString, entry: JsValue) -> JsValue {
    let mut out = behaviour.clone();
    let mut inner = match behaviour {
        JsValue::Object(object) => match object.get(key) {
            Some(JsValue::Object(existing)) => existing.clone(),
            _ => JsObject::new(),
        },
        _ => JsObject::new(),
    };
    inner.insert(&entry_key.0, entry);
    if let JsValue::Object(object) = &mut out {
        object.insert(key, JsValue::Object(inner));
    }
    out
}

fn variants_of(g: &Graph, owner: &JsString) -> Vec<SceneNode> {
    let Some(node) = g.node(owner) else {
        return Vec::new();
    };
    if kind(node) == "COMPONENT_SET" {
        g.get_children(owner)
            .iter()
            .filter_map(|id| g.node(id))
            .filter(|n| kind(n) == "COMPONENT")
            .cloned()
            .collect()
    } else {
        vec![node.clone()]
    }
}

fn num(field: &Field<f64>) -> f64 {
    field.value().copied().unwrap_or(f64::NAN)
}

fn text_property(
    id: &JsString,
    name: &JsString,
    default_value: JsString,
) -> ComponentPropertyDefinition {
    ComponentPropertyDefinition {
        default_value,
        description: Field::Absent,
        id: id.clone(),
        name: name.clone(),
        preferred_values: Field::Absent,
        slot_settings: Field::Absent,
        type_: ComponentPropertyType::Text,
        variant_options: Field::Absent,
    }
}

/// The first text layer of a component that no text property shows yet (complete.ts:79).
fn free_text_layer(g: &Graph, root: &JsString) -> Option<JsString> {
    for child in g.get_children(root) {
        let node = g.node(&child)?;
        if kind(node) == "INSTANCE" {
            continue;
        }
        let bound = node
            .component_property_references
            .value()
            .is_some_and(|refs| {
                refs.iter()
                    .any(|r| r.field == ComponentPropertyReferenceField::Text)
            });
        if kind(node) == "TEXT" && !bound {
            return Some(child);
        }
        if let Some(nested) = free_text_layer(g, &child) {
            return Some(nested);
        }
    }
    None
}

impl Editor {
    fn owned_behaviour(&self, g: &Graph, owner: &JsString) -> Option<(SceneNode, JsValue)> {
        let node = g.node(owner)?.clone();
        let behaviour = read_behaviour(&node)?;
        Some((node, behaviour))
    }

    /// `layOutRows(ctx, setId, rows)` (complete.ts:41).
    fn lay_out_rows(&mut self, g: &mut Graph, set: &JsString, rows: &[Vec<JsString>]) -> R<()> {
        let nodes: Vec<Vec<SceneNode>> = rows
            .iter()
            .map(|row| row.iter().filter_map(|id| g.node(id).cloned()).collect())
            .collect();
        let width = nodes
            .iter()
            .flatten()
            .map(|n| num(&n.width))
            .fold(f64::NEG_INFINITY, f64::max);
        let mut ids = vec![set.clone()];
        ids.extend(nodes.iter().flatten().map(node_id));
        let capture = |g: &Graph| -> Vec<(JsString, Vec<NodeField>)> {
            ids.iter()
                .filter_map(|id| g.node(id))
                .map(|n| {
                    (
                        node_id(n),
                        vec![
                            NodeField::X(Slot::Value(num(&n.x))),
                            NodeField::Y(Slot::Value(num(&n.y))),
                            NodeField::Width(Slot::Value(num(&n.width))),
                            NodeField::Height(Slot::Value(num(&n.height))),
                        ],
                    )
                })
                .collect()
        };
        let before = capture(g);
        let mut y = PADDING;
        for row in &nodes {
            for (column, node) in row.iter().enumerate() {
                g.update_node(
                    &node_id(node),
                    patch(vec![
                        NodeField::X(Slot::Value(PADDING + column as f64 * (width + SET_GAP))),
                        NodeField::Y(Slot::Value(y)),
                    ]),
                )?;
            }
            y += row
                .iter()
                .map(|n| num(&n.height))
                .fold(f64::NEG_INFINITY, f64::max)
                + SET_GAP;
        }
        let columns = nodes.iter().map(Vec::len).max().unwrap_or(0) as f64;
        g.update_node(
            set,
            patch(vec![
                NodeField::Width(Slot::Value(
                    PADDING * 2.0 + columns * width + (columns - 1.0) * SET_GAP,
                )),
                NodeField::Height(Slot::Value(y - SET_GAP + PADDING)),
            ]),
        )?;
        let after = capture(g);
        self.push(
            g,
            &JsString::from("Arrange variants"),
            Program::Run(RootAct::E4(Act::VariantEdit(Rc::new(VariantEdit::writes(
                after, None,
            ))))),
            Program::Run(RootAct::E4(Act::VariantEdit(Rc::new(VariantEdit::writes(
                before, None,
            ))))),
        );
        Ok(())
    }

    /// `ownSet(owner, behaviour)` (complete.ts:219).
    fn own_set(
        &mut self,
        g: &mut Graph,
        owner: &SceneNode,
        behaviour: &JsValue,
    ) -> R<Option<SceneNode>> {
        if kind(owner) == "COMPONENT_SET" {
            return Ok(Some(owner.clone()));
        }
        let parent = truthy_parent(owner)
            .cloned()
            .unwrap_or_else(|| self.state.current_page_id.clone());
        let props = self.variant_set_props(g, std::slice::from_ref(owner), &parent)?;
        let Some(set) = self.wrap_nodes_with(
            g,
            crate::ContainerType::ComponentSet,
            vec![owner.clone()],
            &props,
        )?
        else {
            return Ok(None);
        };
        self.set_behaviour(g, &node_id(owner), None)?;
        self.set_behaviour(g, &set, Some(behaviour.clone()))?;
        Ok(g.node(&set).cloned())
    }

    /// `createAndBind(ownerId, label, create, bind)` (complete.ts:104).
    fn create_and_bind(
        &mut self,
        g: &mut Graph,
        owner_id: &JsString,
        label: &str,
        create: impl FnOnce(&mut Self, &mut Graph, &SceneNode, &JsString) -> R<()>,
        bind: impl FnOnce(&JsValue, &JsString) -> JsValue,
    ) -> R<Option<JsString>> {
        let Some((owner, behaviour)) = self.owned_behaviour(g, owner_id) else {
            return Ok(None);
        };
        let id = self.mint_property_id();
        self.run_batch(g, &JsString::from(label), |e, g| {
            e.record_subtree_edit(g, label, std::slice::from_ref(&node_id(&owner)), |e, g| {
                create(e, g, &owner, &id)
            })?;
            e.set_behaviour(g, &node_id(&owner), Some(bind(&behaviour, &id)))
        })?;
        Ok(Some(id))
    }

    /// `addBehaviourText(ownerId, valueId, name)` (complete.ts:121).
    pub fn add_behaviour_text(
        &mut self,
        g: &mut Graph,
        owner_id: &JsString,
        value_id: &JsString,
        name: &JsString,
    ) -> R<Option<JsString>> {
        let label = format!("Add {} text", name.spelled());
        self.create_and_bind(
            g,
            owner_id,
            &label,
            |_, g, owner, id| {
                let mut default_value = name.clone();
                for variant in variants_of(g, &node_id(owner)) {
                    let layer = match free_text_layer(g, &node_id(&variant)) {
                        Some(layer) => layer,
                        None => g.create_node(
                            "TEXT",
                            &node_id(&variant),
                            &NodePatch(vec![
                                NodeField::Name(Slot::Value(name.clone())),
                                NodeField::Text(Slot::Value(name.clone())),
                                NodeField::X(Slot::Value(12.0)),
                                NodeField::Y(Slot::Value(12.0)),
                                NodeField::Width(Slot::Value(f64::max(
                                    1.0,
                                    num(&variant.width) - 24.0,
                                ))),
                                NodeField::Height(Slot::Value(16.0)),
                                NodeField::Fontsize(Slot::Value(14.0)),
                                NodeField::Textautoresize(Slot::Value(TextAutoResize::Height)),
                            ]),
                        )?,
                    };
                    let live = g.node(&layer).cloned().ok_or("Error: layer gone")?;
                    if let Some(text) = live.text.value().filter(|t| !t.0.is_empty()) {
                        default_value = text.clone();
                    }
                    let mut references = live
                        .component_property_references
                        .value()
                        .cloned()
                        .unwrap_or_default();
                    references.push(ComponentPropertyReference {
                        field: ComponentPropertyReferenceField::Text,
                        property_id: id.clone(),
                    });
                    g.update_node(
                        &layer,
                        patch(vec![NodeField::Componentpropertyreferences(Slot::Value(
                            references,
                        ))]),
                    )?;
                }
                let current = g.node(&node_id(owner)).unwrap_or(owner).clone();
                let mut definitions = current
                    .component_property_definitions
                    .value()
                    .cloned()
                    .unwrap_or_default();
                definitions.push(text_property(id, name, default_value));
                g.update_node(
                    &node_id(owner),
                    patch(vec![NodeField::Componentpropertydefinitions(Slot::Value(
                        definitions,
                    ))]),
                )?;
                Ok(())
            },
            |behaviour, id| {
                let mut entry = JsObject::new();
                entry.insert("propertyId", JsValue::String(id.0.clone()));
                with_entry(behaviour, "texts", value_id, JsValue::Object(entry))
            },
        )
    }

    /// `addBehaviourVariant(ownerId, valueId, name)` (complete.ts:166).
    pub fn add_behaviour_variant(
        &mut self,
        g: &mut Graph,
        owner_id: &JsString,
        value_id: &JsString,
        name: &JsString,
    ) -> R<Option<JsString>> {
        let Some((owner, behaviour)) = self.owned_behaviour(g, owner_id) else {
            return Ok(None);
        };
        let label = format!("Add {} variants", name.spelled());
        self.run_batch(g, &JsString::from(label.as_str()), |e, g| {
            let Some(set) = e.own_set(g, &owner, &behaviour)? else {
                return Ok(None);
            };
            let set_id = node_id(&set);
            let Some(id) = e.add_property_definition(
                g,
                &set_id,
                name,
                ComponentPropertyType::Variant,
                &JsString::from("Off"),
            )?
            else {
                return Ok(None);
            };
            let mut rows = Vec::new();
            for variant in variants_of(g, &set_id) {
                let variant_id = node_id(&variant);
                let copy = e.duplicate_variant(g, &variant_id)?;
                if let Some(copy) = &copy {
                    e.set_variant_property_value(g, copy, &id, &JsString::from("On"))?;
                }
                rows.push(match copy {
                    Some(copy) => vec![variant_id, copy],
                    None => vec![variant_id],
                });
            }
            e.lay_out_rows(g, &set_id, &rows)?;
            let live = g.node(&set_id).cloned().unwrap_or(set);
            let current = read_behaviour(&live).unwrap_or_else(|| behaviour.clone());
            let mut entry = JsObject::new();
            entry.insert("propertyId", JsValue::String(id.0.clone()));
            entry.insert("on", units("On"));
            entry.insert("off", units("Off"));
            e.set_behaviour(
                g,
                &set_id,
                Some(with_entry(
                    &current,
                    "booleans",
                    value_id,
                    JsValue::Object(entry),
                )),
            )?;
            e.set_selected_ids(vec![set_id]);
            Ok(Some(id))
        })
    }

    /// `addBehaviourPart(ownerId, partId, name)` (complete.ts:196).
    pub fn add_behaviour_part(
        &mut self,
        g: &mut Graph,
        owner_id: &JsString,
        part_id: &JsString,
        name: &JsString,
    ) -> R<Option<JsString>> {
        let label = format!("Add {} slot", name.spelled());
        self.create_and_bind(
            g,
            owner_id,
            &label,
            |_, g, owner, id| {
                for variant in variants_of(g, &node_id(owner)) {
                    let frame = g.create_node(
                        "FRAME",
                        &node_id(&variant),
                        &NodePatch(vec![
                            NodeField::Name(Slot::Value(name.clone())),
                            NodeField::X(Slot::Value(12.0)),
                            NodeField::Y(Slot::Value(12.0)),
                            NodeField::Width(Slot::Value(
                                (num(&variant.width) - 24.0).clamp(1.0, 48.0),
                            )),
                            NodeField::Height(Slot::Value(
                                (num(&variant.height) - 24.0).clamp(1.0, 24.0),
                            )),
                            NodeField::Fills(Slot::Value(Vec::new())),
                        ]),
                    )?;
                    g.create_slot_property(&frame, id)?;
                }
                Ok(())
            },
            |behaviour, id| {
                let mut out = behaviour.clone();
                let mut parts = match behaviour {
                    JsValue::Object(object) => match object.get("parts") {
                        Some(JsValue::Object(existing)) => existing.clone(),
                        _ => JsObject::new(),
                    },
                    _ => JsObject::new(),
                };
                parts.insert(&part_id.0, JsValue::String(id.0.clone()));
                if let JsValue::Object(object) = &mut out {
                    object.insert("parts", JsValue::Object(parts));
                }
                out
            },
        )
    }

    /// `addBehaviourStates(ownerId)` (complete.ts:240).
    pub fn add_behaviour_states(
        &mut self,
        g: &mut Graph,
        owner_id: &JsString,
    ) -> R<Option<JsString>> {
        let Some((owner, behaviour)) = self.owned_behaviour(g, owner_id) else {
            return Ok(None);
        };
        self.run_batch(g, &JsString::from("Add states"), |e, g| {
            let Some(set) = e.own_set(g, &owner, &behaviour)? else {
                return Ok(None);
            };
            let set_id = node_id(&set);
            let taken: Vec<JsString> = set
                .component_property_definitions
                .value()
                .map(|d| d.iter().map(|d| d.name.clone()).collect())
                .unwrap_or_default();
            let Some(name) = STATE_PROPERTY_NAMES
                .iter()
                .find(|n| !taken.contains(&JsString::from(**n)))
            else {
                return Ok(None);
            };
            let Some(id) = e.add_property_definition(
                g,
                &set_id,
                &JsString::from(*name),
                ComponentPropertyType::Variant,
                &JsString::from("Default"),
            )?
            else {
                return Ok(None);
            };
            let mut rows = Vec::new();
            for variant in variants_of(g, &set_id) {
                let variant_id = node_id(&variant);
                let mut row = vec![variant_id.clone()];
                for (_, value) in STATE_VALUES.iter().skip(1) {
                    if let Some(copy) = e.duplicate_variant(g, &variant_id)? {
                        e.set_variant_property_value(g, &copy, &id, &JsString::from(*value))?;
                        row.push(copy);
                    }
                }
                rows.push(row);
            }
            e.lay_out_rows(g, &set_id, &rows)?;
            let live = g.node(&set_id).cloned().unwrap_or(set);
            let current = read_behaviour(&live).unwrap_or_else(|| behaviour.clone());
            let mut states = JsObject::new();
            states.insert("propertyId", JsValue::String(id.0.clone()));
            for (state, value) in STATE_VALUES {
                states.insert(state, units(value));
            }
            let mut next = current.clone();
            if let JsValue::Object(object) = &mut next {
                object.insert("states", JsValue::Object(states));
            }
            e.set_behaviour(g, &set_id, Some(next))?;
            e.set_selected_ids(vec![set_id]);
            Ok(Some(id))
        })
    }
}
