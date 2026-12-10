//! The Rust port of `history.ts` (slice S7): the shared S1 interpreter of `rust/shared/sg-script`
//! and the S3 variable operations, with an `UndoManager` (`scene::undo`) and the mutation-impact
//! recorders (`scene::mutation_impact`). The manager hands back the programs a step runs; this
//! file runs them through the script, so a replayed step may use these operations itself.

#![forbid(unsafe_code)]

mod s7b;

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use js_json::Json;
use scene_graph::scene::mutation_impact::SceneMutationImpact;
use scene_graph::scene::undo::{EntryState, Program, UndoEntry, UndoHistory, UndoManager};
use scene_graph::scene::{Graph, NodeEvent};
use scene_graph::types::JsString;
use sg_script::encode::{UNDEFINED, enc_ids, enc_js, enc_str};
use sg_script::read::{field, invalid, num, op_list, optional_bool, optional_text, text};
use sg_script::{Op, Script};

type R<T> = Result<T, String>;
type Ops = Vec<Json>;
type Entry = UndoEntry<Ops>;

struct Recorder {
    handle: usize,
    impact: SceneMutationImpact,
    paused: bool,
    stopped: bool,
}

/// The script's history state (`HistoryState` in `history.ts`).
#[derive(Default)]
struct State {
    manager: Option<UndoManager<Ops>>,
    names: HashMap<JsString, u64>,
    entry_names: HashMap<u64, JsString>,
    parked: HashMap<JsString, UndoHistory<Ops>>,
    edits: HashMap<JsString, usize>,
    /// Settling hooks by name: their handle and nested operations.
    hooks: HashMap<JsString, u64>,
    hook_ops: HashMap<u64, Ops>,
    next_hook: u64,
    recorders: Vec<(JsString, Recorder)>,
    s7b: s7b::S7bState,
}

#[derive(Default)]
struct Shared(Rc<RefCell<State>>);

fn shared(script: &mut Script) -> Rc<RefCell<State>> {
    script.with_slice_state(|_, s: &mut Shared| s.0.clone())
}

fn undefined() -> R<String> {
    Ok(UNDEFINED.to_owned())
}

fn bool_text(b: bool) -> String {
    if b { "true" } else { "false" }.to_owned()
}

fn label_text(label: Option<&JsString>) -> String {
    label.map_or_else(|| "null".to_owned(), enc_js)
}

fn no_manager() -> String {
    invalid("no undo manager")
}

/// Runs `f` on the manager, which must exist.
fn with_manager<T>(st: &Rc<RefCell<State>>, f: impl FnOnce(&mut UndoManager<Ops>) -> T) -> R<T> {
    let mut state = st.borrow_mut();
    state.manager.as_mut().map(f).ok_or_else(no_manager)
}

fn check_manager(st: &Rc<RefCell<State>>) -> R<()> {
    with_manager(st, |_| ())
}

/// `objectField(op, key)`: an object, required.
fn object_field<'a>(op: Op<'a>, key: &str) -> R<Op<'a>> {
    match field(op, key) {
        Some(Json::Obj(given)) => Ok(given),
        _ => Err(invalid(format!("\"{key}\" must be an object"))),
    }
}

/// `opList({ ops: value })`.
fn list_of(value: Option<&Json>) -> R<Ops> {
    match value {
        None | Some(Json::Null) => Ok(Vec::new()),
        Some(Json::Arr(items)) => Ok(items.clone()),
        Some(_) => Err(invalid("\"ops\" must be a list")),
    }
}

/// `entryOf(state, op, run)`: the entry in `entry`, its name registered.
fn entry_of(st: &Rc<RefCell<State>>, op: Op<'_>) -> R<Entry> {
    let given = object_field(op, "entry")?;
    let label = text(given, "label")?;
    let forward = list_of(field(given, "forward"))?;
    let inverse = list_of(field(given, "inverse"))?;
    let coalesce_key = optional_text(given, "coalesceKey")?;
    let name = optional_text(given, "name")?;
    let mut state = st.borrow_mut();
    let manager = state.manager.as_mut().ok_or_else(no_manager)?;
    let entry = manager.entry(
        label,
        Program::Run(forward),
        Program::Run(inverse),
        coalesce_key,
    );
    if let Some(name) = name {
        state.names.insert(name.clone(), entry.id);
        state.entry_names.insert(entry.id, name);
    }
    Ok(entry)
}

/// Runs a step's program through the script.
fn exec(script: &mut Script, g: &mut Graph, program: &Program<Ops>) -> R<()> {
    match program {
        Program::Run(ops) => script.nested(g, ops),
        Program::Seq(list) => list.iter().try_for_each(|p| exec(script, g, p)),
        Program::AddMarks(marks) => g.apply_mark_program(marks, true),
        Program::RemoveMarks(marks) => g.apply_mark_program(marks, false),
        Program::Preserve(inner) => g.preserve_source_metadata_during(|g| exec(script, g, inner)),
    }
}

/// `settle()`: every settling hook, in order.
fn settle(script: &mut Script, g: &mut Graph, st: &Rc<RefCell<State>>) -> R<()> {
    let hooks = with_manager(st, |m| m.settlers())?;
    for handle in hooks {
        let ops = st
            .borrow()
            .hook_ops
            .get(&handle)
            .cloned()
            .unwrap_or_default();
        script.nested(g, &ops)?;
    }
    Ok(())
}

/// `record(entry)`, taking the graph's marks when the manager uses them.
fn record(g: &mut Graph, st: &Rc<RefCell<State>>, entry: Entry) -> R<()> {
    let marks = with_manager(st, |m| m.uses_marks())?.then(|| g.take_source_marks());
    with_manager(st, |m| m.record(entry, marks))
}

fn named<T: Clone>(map: &HashMap<JsString, T>, op: Op<'_>, what: &str) -> R<T> {
    map.get(&text(op, "name")?)
        .cloned()
        .ok_or_else(|| invalid(format!("no such {what}")))
}

/// `undo()` or `redo()`.
fn step(script: &mut Script, g: &mut Graph, st: &Rc<RefCell<State>>, redo: bool) -> R<String> {
    check_manager(st)?;
    settle(script, g, st)?;
    let entry = with_manager(st, |m| if redo { m.begin_redo() } else { m.begin_undo() })?;
    let Some(entry) = entry else {
        return Ok("null".to_owned());
    };
    let program = if redo { &entry.forward } else { &entry.inverse };
    let ran = exec(script, g, program);
    let label = enc_js(&entry.label);
    let ok = ran.is_ok();
    with_manager(st, |m| {
        if redo {
            m.finish_redo(entry, ok);
        } else {
            m.finish_undo(entry, ok);
        }
    })?;
    ran.map(|()| label)
}

/// Folds what each live recorder received since the last call.
fn fold_impacts(script: &mut Script, st: &Rc<RefCell<State>>) {
    let handles: Vec<usize> = st
        .borrow()
        .recorders
        .iter()
        .map(|(_, r)| r.handle)
        .collect();
    for handle in handles {
        let events = script.take_recorded(handle);
        let mut state = st.borrow_mut();
        let Some((_, recorder)) = state.recorders.iter_mut().find(|(_, r)| r.handle == handle)
        else {
            continue;
        };
        if recorder.stopped || recorder.paused {
            continue;
        }
        for recorded in &events {
            recorder.impact.record(&recorded.event);
        }
    }
}

fn recorder_index(st: &Rc<RefCell<State>>, op: Op<'_>) -> R<usize> {
    let name = text(op, "name")?;
    st.borrow()
        .recorders
        .iter()
        .position(|(n, _)| *n == name)
        .ok_or_else(|| invalid("no such recorder"))
}

fn accept_event(_: &NodeEvent) -> R<()> {
    Ok(())
}

pub(crate) fn history_ops(
    script: &mut Script,
    g: &mut Graph,
    name: &str,
    op: Op<'_>,
) -> Option<R<String>> {
    let st = shared(script);
    if name.starts_with("impact") {
        fold_impacts(script, &st);
    }
    match run(script, g, &st, name, op) {
        Err(e) if e.is_empty() => {
            if let Some(res) = s7b::run_s7b(g, &mut st.borrow_mut().s7b, name, op) {
                return Some(res);
            }
            sg_variable_ops::variable_ops(script, g, name, op)
        }
        result => Some(result),
    }
}

fn run(
    script: &mut Script,
    g: &mut Graph,
    st: &Rc<RefCell<State>>,
    name: &str,
    op: Op<'_>,
) -> R<String> {
    match name {
        "undoCreate" => {
            let limit = match field(op, "limit") {
                None => None,
                Some(_) => Some(num(op, "limit")?),
            };
            let marks = optional_bool(op, "marks")?.unwrap_or(false);
            if st.borrow().manager.is_some() {
                return Err(invalid("undo manager already exists"));
            }
            st.borrow_mut().manager = Some(UndoManager::new(limit, marks));
            undefined()
        }
        "undoExecute" | "undoApply" => {
            check_manager(st)?;
            let entry = entry_of(st, op)?;
            exec(script, g, &entry.forward)?;
            record(g, st, entry)?;
            undefined()
        }
        "undoPush" | "undoRecord" => {
            check_manager(st)?;
            let entry = entry_of(st, op)?;
            record(g, st, entry)?;
            undefined()
        }
        "undoPushStep" => {
            check_manager(st)?;
            let entry = entry_of(st, op)?;
            settle(script, g, st)?;
            with_manager(st, |m| m.push_step(entry))?;
            undefined()
        }
        "undoUndo" => step(script, g, st, false),
        "undoRedo" => step(script, g, st, true),
        "undoBeginBatch" => {
            check_manager(st)?;
            let label = text(op, "label")?;
            let key = optional_text(op, "coalesceKey")?;
            with_manager(st, |m| m.begin_batch(label, key))?;
            undefined()
        }
        "undoCommitBatch" => {
            with_manager(st, UndoManager::commit_batch)?;
            undefined()
        }
        "undoRollbackBatch" => {
            let inverses = with_manager(st, UndoManager::rollback_batch)?;
            for program in &inverses {
                exec(script, g, program)?;
            }
            undefined()
        }
        "undoDiscardBatches" => {
            with_manager(st, UndoManager::discard_batches)?;
            undefined()
        }
        "undoRunBatch" => {
            check_manager(st)?;
            let label = text(op, "label")?;
            let ops = op_list(op)?.to_vec();
            let key = optional_text(op, "coalesceKey")?;
            with_manager(st, |m| m.begin_batch(label, key))?;
            match script.nested(g, &ops) {
                Ok(()) => with_manager(st, UndoManager::commit_batch)?,
                Err(error) => {
                    let inverses = with_manager(st, UndoManager::rollback_batch)?;
                    for program in &inverses {
                        exec(script, g, program)?;
                    }
                    return Err(error);
                }
            }
            undefined()
        }
        "undoClear" => {
            let marks = with_manager(st, |m| {
                m.clear();
                m.uses_marks()
            })?;
            if marks {
                g.take_source_marks();
            }
            undefined()
        }
        "undoTakeHistory" => {
            check_manager(st)?;
            let key = text(op, "name")?;
            let history = with_manager(st, UndoManager::take_history)?;
            st.borrow_mut().parked.insert(key, history);
            undefined()
        }
        "undoAdoptHistory" => {
            check_manager(st)?;
            let parked = match field(op, "name") {
                None => None,
                Some(_) => Some(named(&st.borrow().parked, op, "history")?),
            };
            with_manager(st, |m| m.adopt_history(parked.as_ref()))?;
            undefined()
        }
        "undoPushIntoParked" => {
            check_manager(st)?;
            let parked = named(&st.borrow().parked, op, "history")?;
            let key = text(op, "name")?;
            let entry = entry_of(st, op)?;
            let next = with_manager(st, |m| m.push_into_parked(&parked, entry))?;
            st.borrow_mut().parked.insert(key, next);
            undefined()
        }
        "undoParked" => {
            let parked = named(&st.borrow().parked, op, "history")?;
            let labels = |list: &[Entry]| enc_ids(list.iter().map(|e| &e.label));
            Ok(format!(
                "[{},{}]",
                labels(&parked.undo),
                labels(&parked.redo)
            ))
        }
        "undoExtendLastStep" => {
            check_manager(st)?;
            let entry = entry_of(st, op)?;
            Ok(bool_text(with_manager(st, |m| m.extend_last_step(entry))?))
        }
        "undoOpenEdit" => {
            check_manager(st)?;
            let key = text(op, "name")?;
            if st.borrow().edits.contains_key(&key) {
                return Err(invalid(format!("edit \"{key}\" already exists")));
            }
            let handle = with_manager(st, UndoManager::open_edit)?;
            st.borrow_mut().edits.insert(key, handle);
            undefined()
        }
        "undoCloseEdit" => {
            let handle = named(&st.borrow().edits, op, "edit")?;
            with_manager(st, |m| m.close_edit(handle))?;
            undefined()
        }
        "undoOnBeforeHistory" => {
            check_manager(st)?;
            let key = text(op, "name")?;
            let ops = op_list(op)?.to_vec();
            if st.borrow().hooks.contains_key(&key) {
                return Err(invalid(format!("hook \"{key}\" already exists")));
            }
            let mut state = st.borrow_mut();
            state.next_hook += 1;
            let handle = state.next_hook;
            state.hooks.insert(key, handle);
            state.hook_ops.insert(handle, ops);
            drop(state);
            with_manager(st, |m| m.on_before_history(handle))?;
            undefined()
        }
        "undoOffBeforeHistory" => {
            let handle = named(&st.borrow().hooks, op, "hook")?;
            st.borrow_mut().hooks.remove(&text(op, "name")?);
            with_manager(st, |m| m.off_before_history(handle))?;
            undefined()
        }
        "undoState" => with_manager(st, |m| {
            format!(
                "{{\"canRedo\":{},\"canUndo\":{},\"changes\":{},\"isBatching\":{},\"isRecording\":{},\"isReplaying\":{},\"redoLabel\":{},\"undoLabel\":{}}}",
                bool_text(m.can_redo()),
                bool_text(m.can_undo()),
                m.changes(),
                bool_text(m.is_batching()),
                bool_text(m.is_recording()),
                bool_text(m.is_replaying()),
                label_text(m.redo_label()),
                label_text(m.undo_label())
            )
        }),
        "undoPeek" => {
            check_manager(st)?;
            let depth = match field(op, "depth") {
                None => 0.0,
                Some(_) => num(op, "depth")?,
            };
            let redo = optional_bool(op, "redo")?.unwrap_or(false);
            let state = st.borrow();
            let manager = state.manager.as_ref().ok_or_else(no_manager)?;
            let entry = if redo {
                manager.peek_redo(depth)
            } else {
                manager.peek_undo(depth)
            };
            Ok(entry.map_or_else(
                || "null".to_owned(),
                |e| {
                    format!(
                        "[{},{},{}]",
                        enc_js(&e.label),
                        label_text(state.entry_names.get(&e.id)),
                        label_text(e.coalesce_key.as_ref())
                    )
                },
            ))
        }
        "undoStateOf" => {
            check_manager(st)?;
            let id = named(&st.borrow().names, op, "entry")?;
            Ok(match with_manager(st, |m| m.state_of(id))? {
                Some(EntryState::Applied) => enc_str("applied"),
                Some(EntryState::Undone) => enc_str("undone"),
                None => "null".to_owned(),
            })
        }
        // mutation-impact.ts
        "impactStart" => {
            let key = text(op, "name")?;
            if st.borrow().recorders.iter().any(|(n, _)| *n == key) {
                return Err(invalid(format!("recorder \"{key}\" already exists")));
            }
            let handle = script.record_node_events(
                &["created", "updated", "deleted", "reparented", "reordered"],
                accept_event,
            );
            st.borrow_mut().recorders.push((
                key,
                Recorder {
                    handle,
                    impact: SceneMutationImpact::new(),
                    paused: false,
                    stopped: false,
                },
            ));
            undefined()
        }
        "impactPause" => {
            let at = recorder_index(st, op)?;
            let paused = optional_bool(op, "paused")?.unwrap_or(true);
            st.borrow_mut().recorders[at].1.paused = paused;
            undefined()
        }
        "impactStop" => {
            let at = recorder_index(st, op)?;
            st.borrow_mut().recorders[at].1.stopped = true;
            undefined()
        }
        "impactRead" => {
            let at = recorder_index(st, op)?;
            let state = st.borrow();
            let impact = &state.recorders[at].1.impact;
            Ok(format!(
                "[{},{},{},{},{}]",
                enc_ids(&impact.changed_node_ids),
                enc_ids(&impact.previous_parent_ids),
                enc_ids(&impact.current_parent_ids),
                enc_ids(&impact.created_node_ids),
                enc_ids(&impact.deleted_node_ids)
            ))
        }
        "impactLayoutScope" => {
            let at = recorder_index(st, op)?;
            Ok(enc_ids(
                &st.borrow().recorders[at].1.impact.layout_scope_ids(),
            ))
        }
        _ => Err(String::new()),
    }
}

/// Port of `runHistoryScript` (`history.ts:788`).
pub fn run_history_script(script: String) -> Result<String, String> {
    sg_script::run_graph_script_with(&script, history_ops)
}

/// Port of `runCollectSceneMutation` (`history.ts:802`).
pub async fn run_collect_scene_mutation(script: String) -> Result<String, String> {
    s7b::run_collect_scene_mutation_sync(&script)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn undoes_and_redoes_a_step() {
        let script = r#"[{"op":"undoCreate"},{"op":"undoExecute","entry":{"label":"make","forward":[{"op":"createNode","type":"FRAME","parent":"0:2"}],"inverse":[{"op":"deleteNode","id":"0:3"}]}},{"op":"undoUndo"},{"op":"undoRedo"}]"#;
        let out = run_history_script(script.into()).unwrap_or_default();
        assert!(
            out.starts_with(r#"{"results":[{"ok":{"$undefined":true}},{"ok":"0:3"},{"ok":{"$undefined":true}},{"ok":{"$undefined":true}},{"ok":"make"},{"ok":"0:4"},{"ok":"make"}]"#),
            "{out}"
        );
    }
}
