//! `componentSyncOrder` (editor/component-sync.ts) for the plugin API's pending sync. A copy of
//! E4's private `component_sync_order` (`e4/sync.rs`), kept here because that file is E4's.

use indexmap::IndexMap;
use scene_graph::scene::Graph;
use scene_graph::types::JsString;

use crate::{R, kind};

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
pub(super) fn component_sync_order(g: &Graph, seeds: &[JsString]) -> R<Vec<JsString>> {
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
    let mut visited: Vec<JsString> = Vec::new();
    fn visit(
        id: &JsString,
        dependents: &IndexMap<JsString, Vec<JsString>>,
        active: &mut Vec<JsString>,
        visited: &mut Vec<JsString>,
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
        visited.push(id.clone());
        result.push(id.clone());
        Ok(())
    }
    for id in seeds {
        visit(id, &dependents, &mut active, &mut visited, &mut result)?;
    }
    result.reverse();
    Ok(result)
}
