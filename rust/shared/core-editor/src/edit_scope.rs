//! `editDocument(graph, () => tool.execute(...))` (`packages/cli/src/headless.ts:302`,
//! `packages/core/src/figma-api/fresh-read.ts`, `pending-layout.ts`, `pending-sync.ts`), shared by
//! the MCP host and the CLI tool path.
//!
//! One scope wraps each core tool call: the graph's events are recorded into the call's
//! unfiltered impact (text sizing) and its authored impact (component sync), a fresh read lays
//! out the edits left pending by earlier calls, and after the tool the post-steps resolve the
//! touched faces, size auto-resizing text and sync edited components. Writes the post-steps make
//! stay pending for the next read; a rollback clears everything so nothing stays pending.

use std::cell::RefCell;

use scene_graph::scene::mutation_impact::SceneMutationImpact;
use scene_graph::scene::{Delivery, Flags, Graph, NodeEvent};
use scene_graph::types::JsString;

use crate::{Editor, R};

#[derive(Default)]
struct State {
    /// Pending-layout edits (`pending-layout.ts`): non-layout writes since the last fresh read.
    pending: SceneMutationImpact,
    /// `collectSceneMutation`'s unfiltered impact of the call now running.
    all: SceneMutationImpact,
    /// The call's authored impact (`recordSceneMutations` with the layout/imported filter).
    authored: SceneMutationImpact,
    /// `pending-sync.ts`'s lifetime recorder: edits not synced to instances yet.
    sync_pending: SceneMutationImpact,
    /// While set, component sync's own writes are results, not pending sync edits.
    syncing: bool,
    /// Events drained out of a graph journal, for the CLI's archive tracker.
    spill: Vec<(Delivery, Flags)>,
    /// An edit-scope session owns this thread: only the MCP host and CLI tool paths engage it,
    /// so drivers and plain editor scripts keep their own recorder untouched.
    engaged: bool,
    active: bool,
}

thread_local! {
    static STATE: RefCell<State> = RefCell::new(State::default());
    /// While set, proxy reads do not flush pending layout (the MCP dump reads stored state).
    static SUSPENDED: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

/// Runs `f` without fresh reads flushing pending layout, as TS's `dumpGraphState` reads stored
/// values without a fresh read.
pub fn suspend<R>(f: impl FnOnce() -> R) -> R {
    SUSPENDED.with(|depth| depth.set(depth.get() + 1));
    let result = f();
    SUSPENDED.with(|depth| depth.set(depth.get() - 1));
    result
}

thread_local! {
    /// What a graph that keeps no journal told since the last look, while a call on it runs.
    static HEARD: RefCell<Option<Vec<(Delivery, Flags)>>> = const { RefCell::new(None) };
}

/// A call on the document of an open app, whose graph tells its canvases and its editor of an edit and keeps no journal
/// for this scope. Its sink says what happened with [`hear`]; what the call leaves pending ends with it.
pub struct Listening(());

/// Hears the document's edits until the guard drops.
pub fn listen() -> Listening {
    reset();
    HEARD.with(|heard| *heard.borrow_mut() = Some(Vec::new()));
    Listening(())
}

impl Drop for Listening {
    fn drop(&mut self) {
        HEARD.with(|heard| *heard.borrow_mut() = None);
        reset();
    }
}

/// The sink of an open document's graph: one more event of the call that runs, if one does.
pub fn hear(delivery: &Delivery, flags: Flags) {
    HEARD.with(|heard| {
        if let Some(heard) = heard.borrow_mut().as_mut() {
            heard.push((delivery.clone(), flags));
        }
    });
}

/// The events since the last look. The journal of an open document is its save's, not this scope's.
fn events(g: &mut Graph) -> Vec<(Delivery, Flags)> {
    let heard = HEARD.with(|heard| heard.borrow_mut().as_mut().map(std::mem::take));
    heard.unwrap_or_else(|| g.drain())
}

/// A fresh session: nothing pending and no call open.
pub fn reset() {
    STATE.with(|cell| {
        let mut state = cell.borrow_mut();
        *state = State::default();
    });
}

/// Starts a call's scope: its impacts begin empty.
pub fn begin_call() {
    STATE.with(|cell| {
        let mut state = cell.borrow_mut();
        state.engaged = true;
        state.all = SceneMutationImpact::new();
        state.authored = SceneMutationImpact::new();
        state.active = true;
    });
}

fn engaged() -> bool {
    STATE.with(|cell| cell.borrow().engaged)
}

/// The raw events drained from graph journals, for the CLI's archive tracker.
pub fn take_spill() -> Vec<(Delivery, Flags)> {
    STATE.with(|cell| std::mem::take(&mut cell.borrow_mut().spill))
}

/// Drops the spill the MCP host does not need.
pub fn clear_spill() {
    STATE.with(|cell| cell.borrow_mut().spill.clear());
}

fn record(impact: &mut SceneMutationImpact, event: &NodeEvent) {
    impact.record(event);
}

fn record_events(g: &Graph, state: &mut State, events: Vec<(Delivery, Flags)>, into_call: bool) {
    for (delivery, flags) in events {
        if let Delivery::Node(event) = &delivery {
            // `markFlowChanged` on created/deleted/reparented/reordered (`graph-events.ts`).
            crate::layout::note_flow_event(g, event, flags);
        }
        if !state.engaged {
            continue;
        }
        state.spill.push((delivery.clone(), flags));
        if let Delivery::Node(event) = &delivery {
            if into_call && state.active {
                record(&mut state.all, event);
                // `authored` skips layout and imported-state writes (mutation-impact.ts filter).
                if !flags.layout && !flags.imported_state {
                    record(&mut state.authored, event);
                }
            }
            // Pending layout is every edit while layout is not being applied (pending-layout.ts).
            if !flags.layout {
                record(&mut state.pending, event);
            }
            // Pending component sync is every edit while syncing, loading or layout is not
            // applying (pending-sync.ts).
            if !state.syncing && !flags.imported_state && !flags.layout {
                record(&mut state.sync_pending, event);
            }
        }
    }
}

/// Drains the graph's journal into the call's impacts and the pending-layout impact.
pub fn pump(g: &mut Graph) {
    if !engaged() {
        return;
    }
    let events = events(g);
    if events.is_empty() {
        return;
    }
    STATE.with(|cell| record_events(g, &mut cell.borrow_mut(), events, true));
}

fn set_syncing(on: bool) {
    STATE.with(|cell| cell.borrow_mut().syncing = on);
}

/// `flushPendingComponentSync(graph)` (`pending-sync.ts`): brings the instances of the components
/// edited since the last read in line with them, before anything is laid out.
pub(crate) fn flush_pending_sync(g: &mut Graph) -> R<()> {
    if !engaged() {
        return Ok(());
    }
    let pending = STATE.with(|cell| {
        let mut state = cell.borrow_mut();
        if state.syncing {
            return SceneMutationImpact::new();
        }
        std::mem::take(&mut state.sync_pending)
    });
    let changed: Vec<JsString> = pending.changed_node_ids.iter().cloned().collect();
    let left: Vec<JsString> = pending.previous_parent_ids.iter().cloned().collect();
    if changed.is_empty() && left.is_empty() {
        return Ok(());
    }
    let ids: Vec<JsString> = changed.iter().chain(&left).cloned().collect();
    set_syncing(true);
    let synced = crate::e4::sync::sync_components_holding(g, &ids);
    // The sync's own writes are results, not pending sync edits (pending-sync.ts `syncing`).
    pump(g);
    set_syncing(false);
    if let Err(error) = synced {
        // The edits are still unsynced, so the next read tries again.
        STATE.with(|cell| {
            let rest = &mut cell.borrow_mut().sync_pending;
            for id in changed {
                rest.changed_node_ids.insert(id);
            }
            for id in left {
                rest.previous_parent_ids.insert(id);
            }
        });
        return Err(error);
    }
    Ok(())
}

/// `freshRead`: lays out the edits left pending before a graph read runs
/// (`flushPendingLayout` -> `flushPendingComponentSync` then `runLayoutForImpact`).
pub fn fresh_read(editor: &mut Editor, g: &mut Graph) -> R<()> {
    if SUSPENDED.with(std::cell::Cell::get) > 0 || !engaged() {
        return Ok(());
    }
    pump(g);
    flush_pending_sync(g)?;
    pump(g);
    let pending = STATE.with(|cell| {
        let mut state = cell.borrow_mut();
        std::mem::take(&mut state.pending)
    });
    if pending.changed_node_ids.is_empty() {
        return Ok(());
    }
    let laid = editor.run_layout_for_impact(g, &pending);
    if let Err(error) = laid {
        // The edits are still unlaid out, so the next read tries again.
        STATE.with(|cell| {
            let mut state = cell.borrow_mut();
            let rest = &mut state.pending;
            for id in pending.changed_node_ids {
                rest.changed_node_ids.insert(id);
            }
            for id in pending.previous_parent_ids {
                rest.previous_parent_ids.insert(id);
            }
            for id in pending.current_parent_ids {
                rest.current_parent_ids.insert(id);
            }
            for id in pending.created_node_ids {
                rest.created_node_ids.insert(id);
            }
            for id in pending.deleted_node_ids {
                rest.deleted_node_ids.insert(id);
            }
        });
        return Err(error);
    }
    // The layout writes the flush produced sit in the graph's journal; they belong to the call's
    // unfiltered impact, so drain them now.
    pump(g);
    Ok(())
}

/// `freshRead` on a graph without an editor at hand (the CLI's save/preview flush): lays out the
/// pending edits through E9's graph-only `runLayoutForImpact`.
pub fn fresh_read_graph(g: &mut Graph) -> R<()> {
    if !engaged() {
        return Ok(());
    }
    pump(g);
    flush_pending_sync(g)?;
    pump(g);
    let pending = STATE.with(|cell| {
        let mut state = cell.borrow_mut();
        std::mem::take(&mut state.pending)
    });
    if pending.changed_node_ids.is_empty() {
        return Ok(());
    }
    let changed: Vec<JsString> = pending.changed_node_ids.iter().cloned().collect();
    let previous: Vec<JsString> = pending.previous_parent_ids.iter().cloned().collect();
    let current: Vec<JsString> = pending.current_parent_ids.iter().cloned().collect();
    let created: Vec<JsString> = pending.created_node_ids.iter().cloned().collect();
    if let Err(error) =
        crate::e9::layout_for_impact_parts(g, &changed, &previous, &current, &created)
    {
        STATE.with(|cell| {
            let mut state = cell.borrow_mut();
            let rest = &mut state.pending;
            for id in pending.changed_node_ids {
                rest.changed_node_ids.insert(id);
            }
            for id in pending.previous_parent_ids {
                rest.previous_parent_ids.insert(id);
            }
            for id in pending.current_parent_ids {
                rest.current_parent_ids.insert(id);
            }
            for id in pending.created_node_ids {
                rest.created_node_ids.insert(id);
            }
            for id in pending.deleted_node_ids {
                rest.deleted_node_ids.insert(id);
            }
        });
        return Err(error);
    }
    pump(g);
    Ok(())
}

/// The call's touched `TEXT` nodes, from the unfiltered impact.
pub fn text_ids(g: &Graph) -> Vec<JsString> {
    STATE.with(|cell| {
        let state = cell.borrow();
        state
            .all
            .changed_node_ids
            .iter()
            .filter(|id| {
                g.node(id).and_then(|node| node.type_.value().copied())
                    == Some(scene_graph::types::NodeType::Text)
            })
            .cloned()
            .collect()
    })
}

/// `sizeAutoResizingText` for each touched text node, with the faces resolved first.
pub fn size_text(g: &mut Graph, ids: &[JsString]) {
    for id in ids {
        let _ = crate::e6::size_auto_resizing_text(g, id, false);
    }
}

/// `syncEditedComponents(graph, authored.changedNodeIds + authored.previousParentIds)`.
pub fn sync_components(g: &mut Graph, state: &mut crate::layout::State) -> R<()> {
    let ids: Vec<JsString> = STATE.with(|cell| {
        let state = cell.borrow();
        state
            .authored
            .changed_node_ids
            .iter()
            .chain(&state.authored.previous_parent_ids)
            .cloned()
            .collect()
    });
    if ids.is_empty() {
        return Ok(());
    }
    set_syncing(true);
    let synced = crate::e4::sync::sync_edited_components(g, state, &ids);
    // The sync's own writes are results, not pending sync edits (pending-sync.ts `syncing`).
    pump(g);
    set_syncing(false);
    synced.map(|_| ())
}

/// Ends the call: the writes its post-steps made become pending for the next read, and the call's
/// impacts close.
pub fn end_call(g: &mut Graph) {
    let events = events(g);
    let graph: &Graph = g;
    STATE.with(|cell| {
        let mut state = cell.borrow_mut();
        if !events.is_empty() {
            record_events(graph, &mut state, events, false);
        }
        state.all = SceneMutationImpact::new();
        state.authored = SceneMutationImpact::new();
        state.active = false;
    });
}

/// A rolled-back call (design guard refusal or failed edit): the restore writes are edits the
/// next read lays out, as TS's pending-layout recorder records them after `editDocument`, while
/// nothing from the rolled-back call is sized or synced.
pub fn after_rollback(g: &mut Graph) {
    if !engaged() {
        return;
    }
    let events = events(g);
    let graph: &Graph = g;
    STATE.with(|cell| {
        let mut state = cell.borrow_mut();
        state.active = false;
        if !events.is_empty() {
            record_events(graph, &mut state, events, false);
        }
        state.all = SceneMutationImpact::new();
        state.authored = SceneMutationImpact::new();
    });
}

/// A history restore (undo/redo): its announced events are layout and flow edits, not part of
/// any call's impacts, as TS's graph listeners record them.
pub fn after_restore(g: &mut Graph) {
    let events = events(g);
    if events.is_empty() {
        return;
    }
    let graph: &Graph = g;
    STATE.with(|cell| {
        let mut state = cell.borrow_mut();
        record_events(graph, &mut state, events, false);
        state.all = SceneMutationImpact::new();
        state.authored = SceneMutationImpact::new();
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use scene_graph::types::{LayoutMode, NodeField, NodePatch, Slot};

    fn graph() -> Graph {
        let mut next = 0u64;
        let ids: scene_graph::scene::IdGen =
            std::rc::Rc::new(std::cell::RefCell::new(move |_: &Graph| {
                next += 1;
                format!("0:{next}")
            }));
        Graph::new(ids).expect("graph")
    }

    #[test]
    fn fresh_read_syncs_instances_before_laying_out() {
        let mut g = graph();
        let page = g.get_pages(false).into_iter().next().expect("page");
        let component = g
            .create_node(
                "COMPONENT",
                &page,
                &NodePatch(vec![
                    NodeField::Width(Slot::Value(100.0)),
                    NodeField::Height(Slot::Value(40.0)),
                    NodeField::Layoutmode(Slot::Value(LayoutMode::Horizontal)),
                ]),
            )
            .expect("component");
        g.create_node(
            "RECTANGLE",
            &component,
            &NodePatch(vec![
                NodeField::Width(Slot::Value(10.0)),
                NodeField::Height(Slot::Value(10.0)),
                NodeField::X(Slot::Value(100.0)),
                NodeField::Y(Slot::Value(100.0)),
            ]),
        )
        .expect("first");
        let instance = g
            .create_node(
                "INSTANCE",
                &page,
                &NodePatch(vec![
                    NodeField::Componentid(Slot::Value(Some(component.clone()))),
                    NodeField::Width(Slot::Value(100.0)),
                    NodeField::Height(Slot::Value(40.0)),
                ]),
            )
            .expect("instance");
        g.sync_instances_together(std::slice::from_ref(&component))
            .expect("initial sync");
        let before: Vec<JsString> = g
            .node(&instance)
            .and_then(|node| node.child_ids.value().cloned())
            .unwrap_or_default();
        reset();
        let _ = g.drain();
        begin_call();
        g.create_node(
            "RECTANGLE",
            &component,
            &NodePatch(vec![
                NodeField::Width(Slot::Value(10.0)),
                NodeField::Height(Slot::Value(10.0)),
                NodeField::X(Slot::Value(200.0)),
                NodeField::Y(Slot::Value(200.0)),
            ]),
        )
        .expect("second");
        let mut editor = Editor::new(&g).expect("editor");
        fresh_read(&mut editor, &mut g).expect("fresh read");
        let children = g
            .node(&instance)
            .and_then(|node| node.child_ids.value().cloned())
            .unwrap_or_default();
        assert_eq!(children.len(), 2, "pending component sync ran");
        let copy = children
            .iter()
            .find(|id| !before.contains(id))
            .cloned()
            .expect("new copy");
        let node = g.node(&copy).cloned().expect("copy node");
        let edited: Vec<String> = node
            .source
            .value()
            .map(|source| {
                source
                    .edited_fields
                    .iter()
                    .map(|field| String::from_utf16_lossy(&field.0))
                    .collect()
            })
            .unwrap_or_default();
        assert!(
            edited.iter().any(|field| field == "x"),
            "the layout after the sync marks the copy: {edited:?}"
        );
        end_call(&mut g);
        reset();
    }
}
