//! Variables, collections, modes and bound paints (`variables/`, slice S3): the graph's variable
//! tables (ADR-028), the commands that change them, the readers that resolve them, and the
//! bound-paint cache the core paths refresh (`variables/paints.ts`).
//!
//! - `variables`, `collections` and `active_mode` are the TS graph's `variables`,
//!   `variableCollections` and `activeMode` maps, in map order.
//! - `applied` is `paints.ts`'s `appliedColors` `WeakMap`, keyed by node id: a node created,
//!   replaced or deleted under an id drops its entry, as a new TS node object starts without one.

mod bindings;
mod commands;
pub mod formula;
pub mod model;
mod order;
mod paints;
mod resolve;
pub mod text;
mod uniforms;

use std::collections::HashMap;

use indexmap::IndexMap;

pub(crate) use self::commands::{
    effect_binding_target, effect_color_binding_target, is_numeric_field,
    layout_grid_binding_target,
};
pub use self::commands::{is_uniform_binding, modes_default_first, modes_in_listed_order};
pub use self::model::{Collection, Literal, Mode, VarType, VarValue, Variable};
pub use self::paints::{AppliedBoundPaints, PaintList, has_bound_paints, paint_binding_target};
pub use self::resolve::{Fallback, Strict};
use crate::types::{Color, JsString};

/// `AppliedColor` (paints.ts:21): what a binding last gave its paint.
#[derive(Clone, Debug, PartialEq)]
pub struct Applied {
    pub variable_id: JsString,
    pub color: Color,
    /// The mode set for the layer, or null, per collection the variable resolves through.
    pub modes: Vec<(JsString, Option<JsString>)>,
}

/// The variable state a `Graph` owns.
#[derive(Default, Clone)]
pub struct Tables {
    pub(super) variables: IndexMap<JsString, Variable>,
    pub(super) collections: IndexMap<JsString, Collection>,
    pub(super) active_mode: IndexMap<JsString, JsString>,
    pub(super) applied: HashMap<JsString, Vec<(JsString, Applied)>>,
}

impl Tables {
    pub fn variables(&self) -> &IndexMap<JsString, Variable> {
        &self.variables
    }
    pub fn collections(&self) -> &IndexMap<JsString, Collection> {
        &self.collections
    }
    pub fn active_mode(&self) -> &IndexMap<JsString, JsString> {
        &self.active_mode
    }

    /// These tables with one earlier change (`before` to `after`) taken back and everything done
    /// since left as it is. The answer also names the variables and collections of the change that
    /// stay because somebody changed them since: a variable on its own, and the whole change when
    /// the collections or a variable it made or removed are not as it left them.
    pub fn without_change(&self, before: &Tables, after: &Tables) -> (Tables, Vec<JsString>) {
        let changed: Vec<&JsString> = before
            .variables
            .keys()
            .chain(
                after
                    .variables
                    .keys()
                    .filter(|id| !before.variables.contains_key(*id)),
            )
            .filter(|id| before.variables.get(*id) != after.variables.get(*id))
            .collect();
        let whole = self.collections == after.collections
            && changed.iter().all(|id| {
                (before.variables.contains_key(*id) && after.variables.contains_key(*id))
                    || self.variables.get(*id) == after.variables.get(*id)
            });
        if !whole {
            let collections = after
                .collections
                .iter()
                .filter(|(id, one)| before.collections.get(*id) != Some(*one))
                .map(|(id, _)| id.clone());
            let kept = changed.into_iter().cloned().chain(collections).collect();
            return (self.clone(), kept);
        }
        let mut tables = self.clone();
        let mut kept = Vec::new();
        for id in changed {
            match before.variables.get(id) {
                None => {
                    tables.variables.shift_remove(id);
                }
                Some(was) if self.variables.get(id) == after.variables.get(id) => {
                    tables.variables.insert(id.clone(), was.clone());
                }
                Some(_) => kept.push(id.clone()),
            }
        }
        tables.collections = before.collections.clone();
        let collections = &tables.collections;
        tables
            .active_mode
            .retain(|collection, _| collections.contains_key(collection));
        (tables, kept)
    }

    /// `entityIdCount()` beyond the nodes (graph.ts:481).
    pub(super) fn entity_count(&self) -> usize {
        self.variables.len()
            + self.collections.len()
            + self
                .collections
                .values()
                .map(|c| c.modes.len())
                .sum::<usize>()
    }

    /// `isEntityIdTaken(id)` beyond the nodes (graph.ts:487).
    pub(super) fn holds_id(&self, id: &JsString) -> bool {
        self.variables.contains_key(id)
            || self.collections.contains_key(id)
            || self
                .collections
                .values()
                .any(|c| c.modes.iter().any(|m| &m.mode_id == id))
    }

    /// A node object under `id` is gone or new: it has no applied colors.
    pub(super) fn forget(&mut self, id: &JsString) {
        self.applied.remove(id);
    }

    pub(super) fn forget_all(&mut self) {
        self.applied.clear();
    }
}
