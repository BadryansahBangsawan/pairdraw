//! Undo history (slice S7): `UndoManager` of `undo.ts` as plain state. A TS entry holds two
//! closures; here a step is a [`Program`] over the caller's own actions `S`, and the manager never
//! runs one itself: each command hands back what to run, and the caller runs it and reports back.
//! So a step being replayed may read the manager (`is_replaying`) or record into it, as TS
//! listeners do, without the manager being borrowed meanwhile.
//!
//! - Source marks (`UndoSourceMarks`): with `marks` on, recording takes the graph's pending marks
//!   ([`Graph::take_source_marks`]); the caller passes them to [`UndoManager::record`].
//! - `onChange` is counted ([`UndoManager::changes`]).

use std::collections::HashSet;

use super::Graph;
use crate::types::JsString;

/// `DEFAULT_HISTORY_LIMIT` (undo.ts:44).
pub const DEFAULT_HISTORY_LIMIT: f64 = 200.0;

/// What a step runs, as the closures of a TS entry compose.
#[derive(Clone, Debug)]
pub enum Program<S> {
    /// One of the caller's actions.
    Run(S),
    /// Each in order.
    Seq(Vec<Program<S>>),
    /// `marks.add(id, fields)` for each node, in order.
    AddMarks(Vec<(JsString, Vec<String>)>),
    /// `marks.remove(id, fields)` for each node, in order.
    RemoveMarks(Vec<(JsString, Vec<String>)>),
    /// `marks.preserve(run)`: the program inside `preserveSourceMetadataDuring`.
    Preserve(Box<Program<S>>),
}

/// `UndoEntry` (undo.ts:1). `id` is the entry's identity: a wrapper or a coalesced entry is a new
/// entry, `extendLastStep` keeps it.
#[derive(Clone, Debug)]
pub struct UndoEntry<S> {
    pub id: u64,
    pub label: JsString,
    pub forward: Program<S>,
    pub inverse: Program<S>,
    pub coalesce_key: Option<JsString>,
    /// How many times `extendLastStep` added to it.
    extended: u32,
}

/// `UndoHistory` (undo.ts:12).
#[derive(Clone, Debug)]
pub struct UndoHistory<S> {
    pub undo: Vec<UndoEntry<S>>,
    pub redo: Vec<UndoEntry<S>>,
    floor: Position,
}

/// Where a document stands in its history: the same place again is the same content, as far as the
/// history holds what changed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Position(Place);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Place {
    /// Below the first step, since the history was cleared this many times.
    Start(u64),
    /// After the step of this id, as often as it was extended.
    After(u64, u32),
}

#[derive(Clone, Debug)]
struct Batch<S> {
    label: JsString,
    entries: Vec<UndoEntry<S>>,
    coalesce_key: Option<JsString>,
}

/// `entry.state` of `stateOf` (undo.ts:330).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EntryState {
    Applied,
    Undone,
}

/// `UndoManager` (undo.ts:46).
#[derive(Clone, Debug)]
pub struct UndoManager<S> {
    undo_stack: Vec<UndoEntry<S>>,
    redo_stack: Vec<UndoEntry<S>>,
    batches: Vec<Batch<S>>,
    replaying: u32,
    open_edits: Vec<bool>,
    /// The settling hooks, in registration order, by the caller's handle.
    settlers: Vec<u64>,
    limit: f64,
    marks: bool,
    changes: u64,
    next_id: u64,
    /// The entries that were undone when a new one took their way back.
    dropped: HashSet<u64>,
    /// Where undoing every step leads: a step past the limit is dropped, not undone.
    floor: Position,
    cleared: u64,
}

fn after<S>(step: &UndoEntry<S>) -> Position {
    Position(Place::After(step.id, step.extended))
}

impl<S: Clone> UndoManager<S> {
    /// `new UndoManager({ limit, marks })`; `limit` `None` is the default.
    pub fn new(limit: Option<f64>, marks: bool) -> Self {
        UndoManager {
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            batches: Vec::new(),
            replaying: 0,
            open_edits: Vec::new(),
            settlers: Vec::new(),
            limit: limit.unwrap_or(DEFAULT_HISTORY_LIMIT),
            marks,
            changes: 0,
            next_id: 0,
            dropped: HashSet::new(),
            floor: Position(Place::Start(0)),
            cleared: 0,
        }
    }

    /// Whether recording takes the graph's source marks.
    pub fn uses_marks(&self) -> bool {
        self.marks
    }

    /// How many times `onChange` ran.
    pub fn changes(&self) -> u64 {
        self.changes
    }

    /// Where the document stands: what `peekUndo()` identifies, and also after the oldest steps were
    /// dropped or the history was cleared.
    pub fn position(&self) -> Position {
        self.undo_stack.last().map_or(self.floor, after)
    }

    /// A `history:changed` reported outside the undo manager, such as a rolled-back failed edit
    /// (`history/edit.ts` `rollBack`): the count rises as `onChange` would.
    pub fn note_external_change(&mut self) {
        self.changes += 1;
    }

    /// A new entry with its own identity.
    pub fn entry(
        &mut self,
        label: JsString,
        forward: Program<S>,
        inverse: Program<S>,
        coalesce_key: Option<JsString>,
    ) -> UndoEntry<S> {
        self.next_id += 1;
        UndoEntry {
            id: self.next_id,
            label,
            forward,
            inverse,
            coalesce_key,
            extended: 0,
        }
    }

    /// `record(entry)` (undo.ts:79) after the caller ran `forward` for `execute`; `marks` are
    /// what `marks.take()` gave, when marks are on.
    pub fn record(&mut self, entry: UndoEntry<S>, marks: Option<Vec<(JsString, JsString)>>) {
        let marked = match marks {
            Some(taken) => self.with_source_marks(entry, &taken),
            None => entry,
        };
        if let Some(batch) = self.batches.last_mut() {
            batch.entries.push(marked);
            return;
        }
        self.push_undo_entry(marked);
    }

    /// `withSourceMarks(entry)` (undo.ts:94).
    fn with_source_marks(
        &mut self,
        entry: UndoEntry<S>,
        taken: &[(JsString, JsString)],
    ) -> UndoEntry<S> {
        let mut by_node: Vec<(JsString, Vec<String>)> = Vec::new();
        for (id, field) in taken {
            let field = field.to_string();
            match by_node.iter_mut().find(|(n, _)| n == id) {
                Some((_, fields)) => fields.push(field),
                None => by_node.push((id.clone(), vec![field])),
            }
        }
        let forward = Program::Seq(vec![entry.forward, Program::AddMarks(by_node.clone())]);
        let inverse = Program::Seq(vec![
            Program::Preserve(Box::new(entry.inverse)),
            Program::RemoveMarks(by_node),
        ]);
        self.entry(entry.label, forward, inverse, entry.coalesce_key)
    }

    /// `pushStep(entry)` (undo.ts:124), once the caller ran [`UndoManager::settlers`].
    pub fn push_step(&mut self, entry: UndoEntry<S>) {
        self.push_undo_entry(entry);
    }

    /// Adds a settling hook under the caller's `handle` (`onBeforeHistory`, undo.ts:133).
    pub fn on_before_history(&mut self, handle: u64) {
        self.settlers.push(handle);
    }

    /// Removes a settling hook (the function `onBeforeHistory` returns).
    pub fn off_before_history(&mut self, handle: u64) {
        self.settlers.retain(|h| *h != handle);
    }

    /// The settling hooks `undo`, `redo` and `pushStep` run first, in order (`settle`).
    pub fn settlers(&self) -> Vec<u64> {
        self.settlers.clone()
    }

    /// The start of `undo()` (undo.ts:142), after the settlers: the entry whose `inverse` the
    /// caller runs, then reports with [`UndoManager::finish_undo`]; `None` when there is none.
    pub fn begin_undo(&mut self) -> Option<UndoEntry<S>> {
        let entry = self.undo_stack.pop()?;
        self.replaying += 1;
        Some(entry)
    }

    /// The end of `undo()`: the entry goes to the redo stack when its inverse ran.
    pub fn finish_undo(&mut self, entry: UndoEntry<S>, ran: bool) {
        self.replaying = self.replaying.saturating_sub(1);
        if ran {
            self.redo_stack.push(entry);
            self.changes += 1;
        }
    }

    /// The start of `redo()` (undo.ts:152), as [`UndoManager::begin_undo`].
    pub fn begin_redo(&mut self) -> Option<UndoEntry<S>> {
        let entry = self.redo_stack.pop()?;
        self.replaying += 1;
        Some(entry)
    }

    /// The end of `redo()`.
    pub fn finish_redo(&mut self, entry: UndoEntry<S>, ran: bool) {
        self.replaying = self.replaying.saturating_sub(1);
        if ran {
            self.undo_stack.push(entry);
            self.changes += 1;
        }
    }

    /// `beginBatch(label, coalesceKey)` (undo.ts:162).
    pub fn begin_batch(&mut self, label: JsString, coalesce_key: Option<JsString>) {
        self.batches.push(Batch {
            label,
            entries: Vec::new(),
            coalesce_key,
        });
    }

    /// `commitBatch()` (undo.ts:166).
    pub fn commit_batch(&mut self) {
        let Some(batch) = self.batches.pop() else {
            return;
        };
        if batch.entries.is_empty() {
            return;
        }
        let entry = self.batch_entry(batch);
        if let Some(parent) = self.batches.last_mut() {
            parent.entries.push(entry);
        } else {
            self.push_undo_entry(entry);
        }
    }

    /// `rollbackBatch()` (undo.ts:190): the inverses the caller runs, newest first.
    pub fn rollback_batch(&mut self) -> Vec<Program<S>> {
        let Some(batch) = self.batches.pop() else {
            return Vec::new();
        };
        batch.entries.into_iter().rev().map(|e| e.inverse).collect()
    }

    /// `discardBatches()` (undo.ts:197).
    pub fn discard_batches(&mut self) {
        self.batches.clear();
    }

    /// `clear()` (undo.ts:201); the caller takes the graph's marks when marks are on.
    pub fn clear(&mut self) {
        self.undo_stack.clear();
        self.redo_stack.clear();
        self.discard_batches();
        self.start_over();
        self.changes += 1;
    }

    /// The document as it is now is what no step leads back to any more.
    fn start_over(&mut self) {
        self.cleared += 1;
        self.floor = Position(Place::Start(self.cleared));
    }

    /// `takeHistory()` (undo.ts:213).
    pub fn take_history(&mut self) -> UndoHistory<S> {
        let history = UndoHistory {
            undo: std::mem::take(&mut self.undo_stack),
            redo: std::mem::take(&mut self.redo_stack),
            floor: self.floor,
        };
        self.discard_batches();
        history
    }

    /// `pushIntoParked(history, entry)` (undo.ts:227).
    pub fn push_into_parked(
        &self,
        history: &UndoHistory<S>,
        entry: UndoEntry<S>,
    ) -> UndoHistory<S> {
        let mut undo = history.undo.clone();
        undo.push(entry);
        let overflow = if self.limit.is_finite() && self.limit > 0.0 {
            undo.len() as f64 - self.limit
        } else {
            0.0
        };
        let mut floor = history.floor;
        if overflow > 0.0 {
            let dropped = undo
                .drain(..(overflow.trunc() as usize).min(undo.len()))
                .last();
            floor = dropped.as_ref().map_or(floor, after);
        }
        UndoHistory {
            undo,
            redo: Vec::new(),
            floor,
        }
    }

    /// `adoptHistory(history)` (undo.ts:234).
    pub fn adopt_history(&mut self, history: Option<&UndoHistory<S>>) {
        self.undo_stack = history.map(|h| h.undo.clone()).unwrap_or_default();
        self.redo_stack = history.map(|h| h.redo.clone()).unwrap_or_default();
        match history {
            Some(history) => self.floor = history.floor,
            None => self.start_over(),
        }
        self.discard_batches();
    }

    /// `isReplaying` (undo.ts:241).
    pub fn is_replaying(&self) -> bool {
        self.replaying > 0
    }

    /// `extendLastStep(entry)` (undo.ts:250).
    pub fn extend_last_step(&mut self, entry: UndoEntry<S>) -> bool {
        if let Some(batch) = self.batches.last_mut() {
            batch.entries.push(entry);
            return true;
        }
        if !self.redo_stack.is_empty() {
            return false;
        }
        let Some(last) = self.undo_stack.last_mut() else {
            return false;
        };
        let forward = std::mem::replace(&mut last.forward, Program::Seq(Vec::new()));
        let inverse = std::mem::replace(&mut last.inverse, Program::Seq(Vec::new()));
        last.extended += 1;
        last.forward = Program::Seq(vec![forward, entry.forward]);
        last.inverse = Program::Seq(vec![entry.inverse, inverse]);
        true
    }

    /// `isBatching` (undo.ts:280).
    pub fn is_batching(&self) -> bool {
        !self.batches.is_empty()
    }

    /// `openEdit()` (undo.ts:288): the handle [`UndoManager::close_edit`] takes.
    pub fn open_edit(&mut self) -> usize {
        self.open_edits.push(true);
        self.open_edits.len() - 1
    }

    /// The function `openEdit` returns; a second call is a no-op.
    pub fn close_edit(&mut self, handle: usize) {
        if let Some(open) = self.open_edits.get_mut(handle) {
            *open = false;
        }
    }

    /// `isRecording` (undo.ts:302).
    pub fn is_recording(&self) -> bool {
        self.is_batching() || self.open_edits.iter().any(|open| *open)
    }

    /// `canUndo` (undo.ts:307).
    pub fn can_undo(&self) -> bool {
        !self.undo_stack.is_empty()
            || (!self.settlers.is_empty() && self.batches.iter().any(|b| !b.entries.is_empty()))
    }

    /// `canRedo` (undo.ts:312).
    pub fn can_redo(&self) -> bool {
        !self.redo_stack.is_empty()
    }

    /// `peekUndo(depth)` (undo.ts:320): `depth` as `Array.prototype.at(-1 - depth)` reads it.
    pub fn peek_undo(&self, depth: f64) -> Option<&UndoEntry<S>> {
        at_from_end(&self.undo_stack, depth)
    }

    /// `peekRedo(depth)` (undo.ts:325).
    pub fn peek_redo(&self, depth: f64) -> Option<&UndoEntry<S>> {
        at_from_end(&self.redo_stack, depth)
    }

    /// `stateOf(entry)` (undo.ts:333), by identity.
    pub fn state_of(&self, id: u64) -> Option<EntryState> {
        if self.undo_stack.iter().any(|e| e.id == id) {
            return Some(EntryState::Applied);
        }
        self.redo_stack
            .iter()
            .any(|e| e.id == id)
            .then_some(EntryState::Undone)
    }

    /// Whether the entry was undone when a newer one was pushed: what it did is out of the document for good.
    pub fn was_dropped(&self, id: u64) -> bool {
        self.dropped.contains(&id)
    }

    /// The id of the newest entry made so far; later ones have a greater one.
    pub fn last_id(&self) -> u64 {
        self.next_id
    }

    /// `undoLabel` (undo.ts:339).
    pub fn undo_label(&self) -> Option<&JsString> {
        self.undo_stack.last().map(|e| &e.label)
    }

    /// `redoLabel` (undo.ts:343).
    pub fn redo_label(&self) -> Option<&JsString> {
        self.redo_stack.last().map(|e| &e.label)
    }

    /// `createBatchEntry(batch)` (undo.ts:351).
    fn batch_entry(&mut self, batch: Batch<S>) -> UndoEntry<S> {
        let inverse = batch
            .entries
            .iter()
            .rev()
            .map(|e| e.inverse.clone())
            .collect();
        let forward = batch.entries.into_iter().map(|e| e.forward).collect();
        self.entry(
            batch.label,
            Program::Seq(forward),
            Program::Seq(inverse),
            batch.coalesce_key,
        )
    }

    /// `pushUndoEntry(entry)` (undo.ts:360).
    fn push_undo_entry(&mut self, entry: UndoEntry<S>) {
        let coalesces = entry.coalesce_key.is_some_and_nonempty()
            && self.undo_stack.last().map(|p| &p.coalesce_key) == Some(&entry.coalesce_key);
        if coalesces && let Some(previous) = self.undo_stack.pop() {
            let merged = self.entry(
                entry.label,
                entry.forward,
                previous.inverse,
                entry.coalesce_key,
            );
            self.undo_stack.push(merged);
        } else {
            self.undo_stack.push(entry);
        }
        self.dropped
            .extend(self.redo_stack.drain(..).map(|entry| entry.id));
        if self.limit.is_finite() && self.limit > 0.0 {
            let overflow = self.undo_stack.len() as f64 - self.limit;
            if overflow > 0.0 {
                let n = (overflow.trunc() as usize).min(self.undo_stack.len());
                let dropped = self.undo_stack.drain(..n).last();
                self.floor = dropped.as_ref().map_or(self.floor, after);
            }
        }
        self.changes += 1;
    }
}

trait NonEmpty {
    fn is_some_and_nonempty(&self) -> bool;
}

impl NonEmpty for Option<JsString> {
    /// A truthy coalesce key: a non-empty string.
    fn is_some_and_nonempty(&self) -> bool {
        self.as_ref().is_some_and(|k| !k.0.is_empty())
    }
}

/// `list.at(-1 - depth)`: the index made an integer as `Array.prototype.at` does (NaN is 0), a
/// negative one counting from the end.
fn at_from_end<T>(list: &[T], depth: f64) -> Option<&T> {
    let relative = -1.0 - depth;
    let relative = if relative.is_nan() {
        0.0
    } else {
        relative.trunc()
    };
    let len = list.len() as f64;
    let at = if relative < 0.0 {
        len + relative
    } else {
        relative
    };
    if at < 0.0 || at >= len {
        return None;
    }
    list.get(at as usize)
}

impl Graph {
    /// The graph's part of [`Program::AddMarks`] and [`Program::RemoveMarks`]: `marks.add` and
    /// `marks.remove` for each node, in order.
    pub fn apply_mark_program(
        &mut self,
        marks: &[(JsString, Vec<String>)],
        add: bool,
    ) -> super::GraphResult<()> {
        for (id, fields) in marks {
            if add {
                self.add_source_marks(id, fields)?;
            } else {
                self.remove_source_marks(id, fields)?;
            }
        }
        Ok(())
    }
}
