//! `component-sync.ts`: the editor's scheduler that brings instances in line with the component
//! edits scheduled by graph events. The TS scheduler flushes in a microtask after the script, so
//! a script sees a sync only where it calls `flushComponentSync`.

use std::collections::HashSet;

use indexmap::IndexMap;
use scene_graph::scene::Graph;
use scene_graph::types::JsString;

use crate::{Editor, R, kind};

fn push_unique(list: &mut Vec<JsString>, id: &JsString) {
    if !list.contains(id) {
        list.push(id.clone());
    }
}

/// `graph.closest(id, isComponent)`.
fn closest_component(g: &Graph, id: &JsString) -> R<Option<JsString>> {
    g.closest(id, &mut |_, n| Ok(kind(n) == "COMPONENT"))
}

/// `componentSyncOrder(graph, seeds)`.
fn component_sync_order(g: &Graph, seeds: &[JsString]) -> R<Vec<JsString>> {
    let mut dependents: IndexMap<JsString, Vec<JsString>> = IndexMap::new();
    fn discover(
        g: &Graph,
        id: &JsString,
        dependents: &mut IndexMap<JsString, Vec<JsString>>,
    ) -> R<()> {
        if dependents.contains_key(id) {
            return Ok(());
        }
        dependents.insert(id.clone(), Vec::new());
        let mut parents: Vec<JsString> = Vec::new();
        for instance in g.get_instances(id) {
            let parent = g
                .node(&instance)
                .and_then(crate::truthy_parent)
                .map(|p| closest_component(g, p))
                .transpose()?
                .flatten();
            if let Some(parent) = parent {
                push_unique(&mut parents, &parent);
            }
        }
        dependents.insert(id.clone(), parents.clone());
        for parent in &parents {
            discover(g, parent, dependents)?;
        }
        Ok(())
    }
    for id in seeds {
        discover(g, id, &mut dependents)?;
    }
    let mut result: Vec<JsString> = Vec::new();
    let mut active: Vec<JsString> = Vec::new();
    let mut visited: HashSet<JsString> = HashSet::new();
    fn visit(
        id: &JsString,
        dependents: &IndexMap<JsString, Vec<JsString>>,
        active: &mut Vec<JsString>,
        visited: &mut HashSet<JsString>,
        result: &mut Vec<JsString>,
    ) -> R<()> {
        if active.contains(id) {
            return Err("Error: Cyclic component synchronization dependency".to_owned());
        }
        if visited.contains(id) {
            return Ok(());
        }
        active.push(id.clone());
        for parent in dependents.get(id).into_iter().flatten() {
            visit(parent, dependents, active, visited, result)?;
        }
        active.retain(|a| a != id);
        visited.insert(id.clone());
        result.push(id.clone());
        Ok(())
    }
    for id in seeds {
        visit(id, &dependents, &mut active, &mut visited, &mut result)?;
    }
    result.reverse();
    Ok(result)
}

/// `syncComponentsHolding(graph, ids)` (`component-sync.ts:53`): brings the instances of every
/// component holding one of `ids` in line with it, without laying out, and returns those
/// components in discovery order.
fn sync_components_holding_ids(g: &mut Graph, ids: &[JsString]) -> R<Vec<JsString>> {
    let mut components: Vec<JsString> = Vec::new();
    for id in ids {
        if let Some(component) = closest_component(g, id)? {
            push_unique(&mut components, &component);
        }
    }
    let order = component_sync_order(g, &components)?;
    g.sync_instances_together(&order)?;
    Ok(components)
}

/// `syncComponentsHolding(graph, ids)` (`component-sync.ts:53`).
pub(crate) fn sync_components_holding(g: &mut Graph, ids: &[JsString]) -> R<()> {
    sync_components_holding_ids(g, ids).map(|_| ())
}

/// `syncEditedComponents(graph, ids, computeAllLayouts)` (`component-sync.ts:82`): syncs the
/// instances of the components holding `ids`, then lays out the pages that changed. Shared with
/// the tool edit scope, which runs it after each tool call.
pub(crate) fn sync_edited_components(
    g: &mut Graph,
    state: &mut crate::layout::State,
    ids: &[JsString],
) -> R<bool> {
    let components = sync_components_holding_ids(g, ids)?;
    if components.is_empty() {
        return Ok(false);
    }
    let mut pages: Vec<JsString> = Vec::new();
    let mut add_page_of = |g: &Graph, id: &JsString| {
        if let Some(page) = g.page_of(id) {
            push_unique(&mut pages, &page);
        }
    };
    for id in ids {
        add_page_of(g, id);
    }
    for component in &components {
        add_page_of(g, component);
        for instance in g.get_instances(component) {
            add_page_of(g, &instance);
        }
    }
    if pages.is_empty() {
        crate::layout::compute_all_layouts(state, g, None)?;
    } else {
        for page in &pages {
            crate::layout::compute_all_layouts(state, g, Some(page))?;
        }
    }
    Ok(true)
}

impl Editor {
    /// `scheduleComponentSync(nodeId)`.
    pub(crate) fn schedule_component_sync(&mut self, id: &JsString) {
        self.e4.pending.insert(id.clone());
    }

    /// `syncEditedComponents(graph, editedIds)`: whether any component was synced.
    fn sync_edited_components(&mut self, g: &mut Graph, ids: &[JsString]) -> R<bool> {
        sync_edited_components(g, &mut self.layout, ids)
    }

    /// `flushComponentSync()`: brings the instances in line with the component edits scheduled so
    /// far. A sync that throws leaves its edits scheduled.
    pub fn flush_component_sync(&mut self, g: &mut Graph) -> R<()> {
        self.read_edits(g)?;
        if self.e4.pending.is_empty() {
            return Ok(());
        }
        let ids: Vec<JsString> = std::mem::take(&mut self.e4.pending).into_iter().collect();
        let synced = self.sync_edited_components(g, &ids);
        // What the sync writes is its result, not an edit, so it schedules no sync.
        self.read_synced(g)?;
        match synced {
            Ok(true) => {
                self.request_render();
                Ok(())
            }
            Ok(false) => Ok(()),
            Err(error) => {
                self.e4.pending = ids.into_iter().collect();
                Err(error)
            }
        }
    }
}
