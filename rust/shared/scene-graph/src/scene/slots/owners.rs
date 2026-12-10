//! A file-reader repair (`slots/owners.ts`): one owner per slot content frame.

use super::super::instances::id_of;
use super::super::{Graph, GraphResult, kind_of};
use crate::types::{JsString, NodeField, NodePatch, Record, Slot};

/// `DuplicateSlotContentAssignment` (owners.ts:4): an assignment the repair dropped.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DuplicateSlotContentAssignment {
    pub instance_id: JsString,
    pub property_id: JsString,
    pub frame_id: JsString,
}

impl Graph {
    /// `dropDuplicateSlotContentAssignments(graph)` (owners.ts:16): keeps the first owner of each
    /// slot content frame in document order and clears later assignments, as imported state.
    pub fn drop_duplicate_slot_content_assignments(
        &mut self,
    ) -> GraphResult<Vec<DuplicateSlotContentAssignment>> {
        let instances: Vec<JsString> = self
            .nodes
            .values()
            .filter(|node| kind_of(node) == "INSTANCE")
            .map(id_of)
            .collect();
        let mut owners: Vec<(JsString, JsString)> = Vec::new();
        let mut dropped = Vec::new();
        for instance in instances {
            let Some(node) = self.nodes.get(&instance) else {
                continue;
            };
            let Some(assignments) = node.component_property_assignments.value().cloned() else {
                return Err("TypeError: Cannot convert undefined or null to object".into());
            };
            let mut dropped_here: Vec<JsString> = Vec::new();
            for (property_id, frame_id) in &assignments.0 {
                let is_frame = self.nodes.get(frame_id).map(kind_of) == Some("FRAME");
                if frame_id.0.is_empty() || !is_frame {
                    continue;
                }
                match owners.iter().find(|(frame, _)| frame == frame_id) {
                    None => owners.push((frame_id.clone(), instance.clone())),
                    Some((_, owner)) if *owner == instance => {}
                    Some(_) => {
                        dropped_here.push(property_id.clone());
                        dropped.push(DuplicateSlotContentAssignment {
                            instance_id: instance.clone(),
                            property_id: property_id.clone(),
                            frame_id: frame_id.clone(),
                        });
                    }
                }
            }
            if dropped_here.is_empty() {
                continue;
            }
            let kept = Record(
                assignments
                    .0
                    .into_iter()
                    .filter(|(property_id, _)| !dropped_here.contains(property_id))
                    .collect(),
            );
            self.apply_imported_state_during(None, |g| {
                g.update_node(
                    &instance,
                    NodePatch(vec![NodeField::Componentpropertyassignments(Slot::Value(
                        kept,
                    ))]),
                )
            })?;
        }
        Ok(dropped)
    }
}
