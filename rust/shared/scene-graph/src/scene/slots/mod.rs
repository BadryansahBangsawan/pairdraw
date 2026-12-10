//! Slots (`slots/`): which frames are slots, whose content they hold, which main component
//! defines them, which limits their content breaks (frames.ts, limits.ts), authoring them
//! (`authoring`) and the content writers and instance guard (`content`). Parking slot content
//! while an instance is rebuilt lives with sync (`instances::sync`).
//!
//! Not ported: `snapshotSlotClaim`/`restoreSlotClaim` (undo snapshots) and `owners.ts`
//! (`dropDuplicateSlotContentAssignments`, a file-reader repair).

mod authoring;
mod content;

pub use self::authoring::{SlotPropertyPatch, SlotSettingsPatch};
pub use self::content::SlotScope;
use super::instances::id_of;
use super::{Graph, kind_of, truthy_id};
use crate::types::{
    ComponentPropertyDefinition, ComponentPropertyReferenceField, JsString, SceneNode,
};

/// A limit a slot's content breaks (`SlotLimitViolation`, limits.ts:5).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SlotLimitViolation {
    BelowMin,
    AboveMax,
    HasNonPreferred,
}

impl SlotLimitViolation {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::BelowMin => "BELOW_MIN",
            Self::AboveMax => "ABOVE_MAX",
            Self::HasNonPreferred => "HAS_NON_PREFERRED",
        }
    }
}

/// `slotPropertyId(node)` (frames.ts:6): the slot property a frame holds the content of.
pub fn slot_property_id(node: &SceneNode) -> Option<JsString> {
    node.component_property_references
        .value()?
        .iter()
        .find(|reference| reference.field == ComponentPropertyReferenceField::SlotContent)
        .map(|reference| reference.property_id.clone())
}

/// Whether a layer is a slot frame: `!!slotPropertyId(node)`.
fn is_slot(node: &SceneNode) -> bool {
    slot_property_id(node).is_some_and(|id| !id.0.is_empty())
}

/// `isPreferredComponent(component, preferredValues)` (limits.ts:8): by id, key or library key.
pub fn is_preferred_component(component: Option<&SceneNode>, preferred: &[JsString]) -> bool {
    let Some(component) = component else {
        return false;
    };
    let keyed = |field: &crate::types::Field<Option<JsString>>| field.value().cloned().flatten();
    [
        component.id.value().cloned(),
        keyed(&component.component_key),
        keyed(&component.source_library_key),
    ]
    .into_iter()
    .flatten()
    .any(|value| !value.0.is_empty() && preferred.contains(&value))
}

impl Graph {
    /// `ownsSlotContent(graph, node, propertyId)` (frames.ts:15): whether the nearest enclosing
    /// instance assigns the slot, so the content is the instance's own.
    pub fn owns_slot_content(&self, node: &SceneNode, property_id: Option<&JsString>) -> bool {
        let property_id = match property_id {
            Some(id) => Some(id.clone()),
            None => slot_property_id(node),
        };
        let Some(property_id) = property_id.filter(|id| !id.0.is_empty()) else {
            return false;
        };
        truthy_id(&node.parent_id)
            .and_then(|parent| self.closest_node(parent, |n| kind_of(n) == "INSTANCE"))
            .is_some_and(|owner| {
                owner
                    .component_property_assignments
                    .value()
                    .is_some_and(|assigned| assigned.0.iter().any(|(k, _)| *k == property_id))
            })
    }

    /// `instanceSlotFrames(graph, instance)` (frames.ts:37): without entering nested instances.
    pub fn instance_slot_frames(&self, instance: &SceneNode) -> Vec<JsString> {
        let mut frames = Vec::new();
        self.collect_slot_frames(instance, &mut frames, 0);
        frames
    }

    fn collect_slot_frames(&self, node: &SceneNode, frames: &mut Vec<JsString>, depth: usize) {
        if depth > self.nodes.len() {
            return;
        }
        for child in node.child_ids.value().into_iter().flatten() {
            let Some(child) = self.nodes.get(child) else {
                continue;
            };
            if is_slot(child) {
                frames.push(id_of(child));
            } else if kind_of(child) != "INSTANCE" {
                self.collect_slot_frames(child, frames, depth + 1);
            }
        }
    }

    /// `nonPreferredLayers(graph, definition, content)` (limits.ts:19): what a preferred-only slot
    /// does not allow.
    pub fn non_preferred_layers(
        &self,
        definition: &ComponentPropertyDefinition,
        content: &[&SceneNode],
    ) -> Vec<JsString> {
        let only_preferred = definition
            .slot_settings
            .value()
            .is_some_and(|settings| settings.allow_preferred_values_only);
        if !only_preferred {
            return Vec::new();
        }
        let preferred = definition
            .preferred_values
            .value()
            .map_or(&[][..], Vec::as_slice);
        content
            .iter()
            .filter(|node| {
                kind_of(node) != "INSTANCE"
                    || !is_preferred_component(
                        truthy_id(&node.component_id).and_then(|id| self.nodes.get(id)),
                        preferred,
                    )
            })
            .map(|node| id_of(node))
            .collect()
    }

    /// `slotLimitViolations(graph, definition, content)` (limits.ts:36).
    pub fn slot_limit_violations(
        &self,
        definition: &ComponentPropertyDefinition,
        content: &[&SceneNode],
    ) -> Vec<SlotLimitViolation> {
        let mut violations = Vec::new();
        #[expect(clippy::cast_precision_loss, reason = "a layer count")]
        let count = content.len() as f64;
        if let Some(settings) = definition.slot_settings.value() {
            if let Some(min) = settings.min_children.value()
                && count < *min
            {
                violations.push(SlotLimitViolation::BelowMin);
            } else if let Some(max) = settings.max_children.value()
                && count > *max
            {
                violations.push(SlotLimitViolation::AboveMax);
            }
        }
        if !self.non_preferred_layers(definition, content).is_empty() {
            violations.push(SlotLimitViolation::HasNonPreferred);
        }
        violations
    }

    /// `slotOwner(graph, node)` (authoring.ts:19): the main component, or its set, that defines
    /// the slots inside a layer.
    pub fn slot_owner(&self, node: &SceneNode) -> Option<JsString> {
        let parent = truthy_id(&node.parent_id)?;
        let owner = self.closest_node(parent, |n| {
            matches!(kind_of(n), "COMPONENT" | "INSTANCE" | "CANVAS")
        })?;
        (kind_of(owner) == "COMPONENT").then(|| self.property_owner(owner))
    }

    /// `canCreateSlot(graph, node)` (authoring.ts:30).
    pub fn can_create_slot(&self, node: &SceneNode) -> bool {
        kind_of(node) == "FRAME" && !is_slot(node) && self.slot_owner(node).is_some()
    }
}
