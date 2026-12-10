//! The part of `InstanceOccurrence` (`instance-overrides/occurrence/types.ts`) that the
//! checkpoint and the structure reconcile read, as an owned tree.
//!
//! TS tells occurrences apart by object identity; here each one carries the `index` it had when
//! the tree was read (pre-order, the root first), and maps from occurrences to layers are keyed
//! by it.

use std::collections::HashMap;

use scene_graph::types::JsString;

#[derive(Clone, Debug, PartialEq)]
pub struct Occurrence {
    pub index: usize,
    pub source_id: JsString,
    pub main_component_id: Option<JsString>,
    /// `slotContentId`: set on a slot frame whose instance assigned it content.
    pub slot_content_id: Option<JsString>,
    pub children: Vec<Occurrence>,
}

impl Occurrence {
    /// `Boolean(occurrence.slotContentId)`.
    pub fn has_slot_content(&self) -> bool {
        self.slot_content_id
            .as_ref()
            .is_some_and(|s| !s.0.is_empty())
    }
}

/// `MaterializedComponentOccurrence`: a component's occurrence tree and the layers it was
/// materialized as, by occurrence.
#[derive(Clone, Debug)]
pub struct ComponentOccurrence {
    pub occurrence: Occurrence,
    /// The id of `materialized.root`.
    pub root_id: Option<JsString>,
    pub nodes: HashMap<usize, JsString>,
}
