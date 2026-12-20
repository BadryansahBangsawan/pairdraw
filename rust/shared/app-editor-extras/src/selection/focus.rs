//! `src/app/editor/selection/focus.ts`: finding and focusing layers by id or by name across pages.

use scene_graph::scene::Graph;
use scene_graph::types::JsString;

/// What focusing needs from the editor (`FocusStore`), so a caller can drive it without a whole
/// store: the graph, the page shown, selection, zoom and page switching.
pub trait FocusStore {
    fn graph(&self) -> &Graph;
    fn current_page_id(&self) -> &JsString;
    fn select(&mut self, ids: &[JsString]);
    fn zoom_to_selection(&mut self);
    /// Loads a page's layers without showing it; imported pages load them on first visit.
    fn load_page_nodes(&mut self, page_id: &JsString) -> Result<(), String>;
    fn switch_page(&mut self, page_id: &JsString) -> Result<(), String>;
    fn page_switch_count(&self) -> f64;
}

/// Ids of the nodes named exactly `name` on the page `root_id`, in document order.
///
/// Exact and case-sensitive on purpose: a link names one layer, where the `find_nodes` tool
/// offers the forgiving search a person does by hand.
pub fn find_nodes_by_name(graph: &Graph, root_id: &JsString, name: &str) -> Vec<JsString> {
    let mut matches = Vec::new();
    fn walk(graph: &Graph, parent_id: &JsString, name: &str, matches: &mut Vec<JsString>) {
        for child_id in graph.get_children(parent_id) {
            let Some(child) = graph.node(&child_id) else {
                continue;
            };
            if child.name.value().is_some_and(|n| n == name) {
                matches.push(child_id.clone());
            }
            walk(graph, &child_id, name, matches);
        }
    }
    walk(graph, root_id, name, &mut matches);
    matches
}

/// Selects the nodes and zooms to them. False when none of the ids is in the document, so a
/// caller holding a stale id can tell that nothing was brought into view.
pub fn focus_nodes(store: &mut dyn FocusStore, ids: &[JsString]) -> bool {
    let present: Vec<JsString> = ids
        .iter()
        .filter(|id| {
            let graph = store.graph();
            graph.node(id).is_some()
        })
        .cloned()
        .collect();
    if present.is_empty() {
        return false;
    }
    store.select(&present);
    store.zoom_to_selection();
    true
}

fn page_id_of(graph: &Graph, id: &JsString) -> Option<JsString> {
    let mut node = graph.node(id);
    while let Some(current) = node {
        use scene_graph::types::NodeType;
        if current.type_.value() == Some(&NodeType::Canvas) {
            return current.id.value().cloned();
        }
        node = current
            .parent_id
            .value()
            .and_then(Option::as_ref)
            .and_then(|parent| graph.node(parent));
    }
    None
}

/// Focuses the nodes that share the first present node's page, switching to that page.
pub fn focus_nodes_on_their_page(
    store: &mut dyn FocusStore,
    ids: &[JsString],
) -> Result<bool, String> {
    let page_ids: Vec<Option<JsString>> =
        ids.iter().map(|id| page_id_of(store.graph(), id)).collect();
    let Some(Some(page_id)) = page_ids.iter().find(|id| id.is_some()).cloned() else {
        return Ok(false);
    };
    if page_id != *store.current_page_id() {
        let switches = store.page_switch_count();
        store.switch_page(&page_id)?;
        if store.page_switch_count() != switches + 1.0 || store.current_page_id() != &page_id {
            return Ok(false);
        }
    }
    let keep: Vec<JsString> = ids
        .iter()
        .zip(page_ids.iter())
        .filter(|(_, page)| page.as_ref() == Some(&page_id))
        .map(|(id, _)| id.clone())
        .collect();
    Ok(focus_nodes(store, &keep))
}

/// `FocusByNameResult`: `Superseded` when the user switched pages while others were searched.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FocusByNameResult {
    Found,
    Missing,
    Superseded,
}

/// Focuses every node with that exact name on the current page, or else on the first other page
/// that carries it, switching to that page. Other pages are loaded without being shown, so a
/// miss leaves the view where it was, and a page switch the user starts meanwhile wins.
pub fn focus_nodes_by_name(
    store: &mut dyn FocusStore,
    name: &str,
) -> Result<FocusByNameResult, String> {
    let start_page_id = store.current_page_id().clone();
    let here = find_nodes_by_name(store.graph(), &start_page_id, name);
    if !here.is_empty() {
        return Ok(if focus_nodes(store, &here) {
            FocusByNameResult::Found
        } else {
            FocusByNameResult::Missing
        });
    }
    let switches = store.page_switch_count();
    let pages: Vec<JsString> = store.graph().get_pages(false);
    for page in pages {
        if page == start_page_id {
            continue;
        }
        store.load_page_nodes(&page)?;
        if store.page_switch_count() != switches {
            return Ok(FocusByNameResult::Superseded);
        }
        let ids = find_nodes_by_name(store.graph(), &page, name);
        if ids.is_empty() {
            continue;
        }
        store.switch_page(&page)?;
        // A switch the user started meanwhile can keep this one from committing.
        if store.page_switch_count() != switches + 1.0 || store.current_page_id() != &page {
            return Ok(FocusByNameResult::Superseded);
        }
        return Ok(if focus_nodes(store, &ids) {
            FocusByNameResult::Found
        } else {
            FocusByNameResult::Missing
        });
    }
    Ok(FocusByNameResult::Missing)
}
