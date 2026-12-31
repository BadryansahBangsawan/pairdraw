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

/// Every component that is `id` or holds it, innermost first. A component moved into another is
/// part of that one too, which `closest` alone would not say.
fn components_holding(g: &Graph, id: &JsString) -> R<Vec<JsString>> {
    let mut found: Vec<JsString> = Vec::new();
    let mut from = Some(id.clone());
    while let Some(start) = from {
        let Some(component) = closest_component(g, &start)? else {
            break;
        };
        if found.contains(&component) {
            break;
        }
        from = g.node(&component).and_then(crate::truthy_parent).cloned();
        found.push(component);
    }
    Ok(found)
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
/// components in discovery order. Unlike the TS, an outer component counts too.
fn sync_components_holding_ids(g: &mut Graph, ids: &[JsString]) -> R<Vec<JsString>> {
    let mut components: Vec<JsString> = Vec::new();
    for id in ids {
        for component in components_holding(g, id)? {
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

#[cfg(test)]
mod tests {
    use std::cell::{Cell, RefCell};
    use std::rc::Rc;

    use scene_graph::scene::{Delivery, Graph, IdGen, Sink};
    use scene_graph::types::{JsString, decode_node_patch};

    use crate::follow::EditLog;
    use crate::{Editor, child_ids};

    /// A graph whose events reach the editor, as an open document's do.
    fn heard_graph() -> (Graph, Editor) {
        let counter = Cell::new(0_u64);
        let ids: IdGen = Rc::new(RefCell::new(move |_: &Graph| {
            counter.set(counter.get() + 1);
            format!("0:{}", counter.get())
        }));
        let edits = EditLog::default();
        let heard = edits.clone();
        let sink: Sink = Box::new(move |delivery: &Delivery, flags| {
            if let Delivery::Node(event) = delivery {
                heard.note(event, flags);
                crate::e4::note_event(event)?;
            }
            Ok(())
        });
        let g = Graph::with_sink(ids, sink, Rc::default()).expect("graph");
        let mut editor = Editor::new(&g).expect("editor");
        editor.observe_edits(edits);
        (g, editor)
    }

    fn layer(g: &mut Graph, kind: &str, parent: &JsString, name: &str) -> JsString {
        let props = decode_node_patch(&format!(r#"{{"name":"{name}","width":40,"height":40}}"#))
            .expect("props");
        let id = g.create_node(kind, parent, &props).expect("layer");
        g.insert_child_at(&id, parent, f64::MAX).expect("insert");
        id
    }

    /// The names under `id`, nested layers in brackets.
    fn tree(g: &Graph, id: &JsString) -> String {
        let node = g.node(id).expect("node");
        let children: Vec<String> = child_ids(node)
            .iter()
            .map(|child| {
                let name = g.node(child).and_then(|n| n.name.value()).expect("name");
                format!("{}{}", name, tree(g, child))
            })
            .collect();
        if children.is_empty() {
            String::new()
        } else {
            format!("[{}]", children.join(" "))
        }
    }

    #[test]
    fn instances_follow_a_component_moved_into_their_main_component() {
        let (mut g, mut editor) = heard_graph();
        let page = g.get_pages(false).into_iter().next().expect("page");
        let main = layer(&mut g, "COMPONENT", &page, "Main");
        layer(&mut g, "RECTANGLE", &main, "a");
        let moved = layer(&mut g, "COMPONENT", &page, "Moved");
        let dot = layer(&mut g, "RECTANGLE", &moved, "dot");
        layer(&mut g, "RECTANGLE", &moved, "edge");
        let instance = editor
            .create_instance_from_component(&mut g, &main, Some(100.0), Some(0.0), None)
            .expect("instance")
            .expect("made");
        editor.follow_edits(&mut g).expect("follow");
        assert_eq!(tree(&g, &instance), "[a]");

        editor
            .reorder_child_with_undo(&mut g, &moved, &main, 1.0)
            .expect("move");
        editor.follow_edits(&mut g).expect("follow");
        assert_eq!(tree(&g, &instance), "[a Moved[dot edge]]");

        for round in 0..2 {
            editor.undo_or_redo(&mut g, false).expect("undo");
            editor.follow_edits(&mut g).expect("follow");
            assert_eq!(tree(&g, &instance), "[a]", "round {round}");
            editor.undo_or_redo(&mut g, true).expect("redo");
            editor.follow_edits(&mut g).expect("follow");
            assert_eq!(tree(&g, &instance), "[a Moved[dot edge]]", "round {round}");
        }

        // A later edit inside the moved component is an edit of the main component too.
        editor.delete_nodes(&mut g, &[dot], None).expect("delete");
        editor.follow_edits(&mut g).expect("follow");
        assert_eq!(tree(&g, &instance), "[a Moved[edge]]");
        editor.undo_or_redo(&mut g, false).expect("undo");
        editor.follow_edits(&mut g).expect("follow");
        assert_eq!(tree(&g, &instance), "[a Moved[dot edge]]");
    }
}
