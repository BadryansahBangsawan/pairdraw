//! Slot authoring writers (`slots/authoring.ts`): making a main component's frame a slot and
//! changing a slot property's settings.

use super::super::plugin_data::schema::trim;
use super::super::{Graph, GraphResult};
use crate::types::{
    ComponentPropertyDefinition, ComponentPropertyReference, ComponentPropertyReferenceField,
    ComponentPropertyType, Field, JsString, NodeField, NodePatch, Slot, SlotSettings,
};

/// `DEFAULT_SLOT_SETTINGS` (authoring.ts:8).
fn default_slot_settings() -> SlotSettings {
    SlotSettings {
        allow_preferred_values_only: false,
        display_empty_by_default: false,
        max_children: Field::Absent,
        min_children: Field::Absent,
        stretch_child_on_insert: false,
    }
}

/// `numberedName(name, taken)` (naming.ts:5).
fn numbered_name(name: &JsString, taken: &[JsString]) -> JsString {
    if !taken.contains(name) {
        return name.clone();
    }
    let mut index = 2_u64;
    loop {
        let mut candidate = name.0.clone();
        candidate.extend(format!(" {index}").encode_utf16());
        let candidate = JsString(candidate);
        if !taken.contains(&candidate) {
            return candidate;
        }
        index += 1;
    }
}

/// What `updateSlotProperty` may change (`SlotPropertyPatch`, authoring.ts:76): each field is
/// `None` when the patch leaves it out.
#[derive(Clone, Debug, Default)]
pub struct SlotPropertyPatch {
    pub name: Option<JsString>,
    pub description: Option<JsString>,
    pub preferred_values: Option<Vec<JsString>>,
    pub slot_settings: Option<SlotSettingsPatch>,
}

/// A partial `SlotSettings`.
#[derive(Clone, Debug, Default)]
pub struct SlotSettingsPatch {
    pub allow_preferred_values_only: Option<bool>,
    pub display_empty_by_default: Option<bool>,
    pub stretch_child_on_insert: Option<bool>,
    /// `Slot::Undefined` takes the limit away.
    pub min_children: Option<Slot<f64>>,
    pub max_children: Option<Slot<f64>>,
}

impl Graph {
    fn definitions_of(&self, id: &JsString) -> Vec<ComponentPropertyDefinition> {
        self.nodes
            .get(id)
            .and_then(|n| n.component_property_definitions.value().cloned())
            .unwrap_or_default()
    }

    /// `createSlotProperty(graph, frameId, id)` (authoring.ts:46). The property id comes from the
    /// caller, as in the TS, so a deterministic id source can supply it (ADR-024).
    pub fn create_slot_property(
        &mut self,
        frame_id: &JsString,
        id: &JsString,
    ) -> GraphResult<Option<ComponentPropertyDefinition>> {
        let Some(frame) = self.nodes.get(frame_id) else {
            return Ok(None);
        };
        let owner = if self.can_create_slot(frame) {
            self.slot_owner(frame)
        } else {
            None
        };
        let Some(owner) = owner else {
            return Ok(None);
        };
        let frame_name = frame.name.value().cloned().unwrap_or_default();
        let trimmed = JsString(trim(&frame_name.0).to_vec());
        let base = if trimmed.0.is_empty() {
            JsString::from("Slot")
        } else {
            trimmed
        };
        let mut references = frame
            .component_property_references
            .value()
            .cloned()
            .unwrap_or_default();
        let mut definitions = self.definitions_of(&owner);
        let taken: Vec<JsString> = definitions.iter().map(|d| d.name.clone()).collect();
        let definition = ComponentPropertyDefinition {
            default_value: JsString::default(),
            description: Field::Absent,
            id: id.clone(),
            name: numbered_name(&base, &taken),
            preferred_values: Field::Value(Vec::new()),
            slot_settings: Field::Value(default_slot_settings()),
            type_: ComponentPropertyType::Slot,
            variant_options: Field::Absent,
        };
        definitions.push(definition.clone());
        self.update_node(
            &owner,
            NodePatch(vec![NodeField::Componentpropertydefinitions(Slot::Value(
                definitions,
            ))]),
        )?;
        references.push(ComponentPropertyReference {
            field: ComponentPropertyReferenceField::SlotContent,
            property_id: id.clone(),
        });
        self.update_node(
            frame_id,
            NodePatch(vec![NodeField::Componentpropertyreferences(Slot::Value(
                references,
            ))]),
        )?;
        Ok(Some(definition))
    }

    /// `updateSlotProperty(graph, ownerId, propertyId, patch)` (authoring.ts:80).
    pub fn update_slot_property(
        &mut self,
        owner: &JsString,
        property_id: &JsString,
        patch: &SlotPropertyPatch,
    ) -> GraphResult<bool> {
        if !self.nodes.contains_key(owner) {
            return Ok(false);
        }
        let definitions = self.definitions_of(owner);
        let Some(current) = definitions
            .iter()
            .find(|d| d.id == *property_id && d.type_ == ComponentPropertyType::Slot)
            .cloned()
        else {
            return Ok(false);
        };
        let mut next = current.clone();
        if let Some(name) = &patch.name {
            next.name = name.clone();
        }
        if let Some(description) = &patch.description {
            next.description = Field::Value(description.clone());
        }
        if let Some(preferred) = &patch.preferred_values {
            next.preferred_values = Field::Value(preferred.clone());
        }
        let mut settings = default_slot_settings();
        if let Field::Value(given) = &current.slot_settings {
            settings = given.clone();
        }
        if let Some(given) = &patch.slot_settings {
            if let Some(b) = given.allow_preferred_values_only {
                settings.allow_preferred_values_only = b;
            }
            if let Some(b) = given.display_empty_by_default {
                settings.display_empty_by_default = b;
            }
            if let Some(b) = given.stretch_child_on_insert {
                settings.stretch_child_on_insert = b;
            }
            let limit = |given: &Slot<f64>| match given {
                Slot::Undefined => Field::Undefined,
                Slot::Value(n) => Field::Value(*n),
            };
            if let Some(given) = &given.min_children {
                settings.min_children = limit(given);
            }
            if let Some(given) = &given.max_children {
                settings.max_children = limit(given);
            }
        }
        next.slot_settings = Field::Value(settings);
        let definitions = definitions
            .into_iter()
            .map(|d| {
                if d.id == *property_id {
                    next.clone()
                } else {
                    d
                }
            })
            .collect();
        self.update_node(
            owner,
            NodePatch(vec![NodeField::Componentpropertydefinitions(Slot::Value(
                definitions,
            ))]),
        )?;
        Ok(true)
    }
}
