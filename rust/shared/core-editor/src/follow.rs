//! What the editor does after a graph event (`graph-events.ts`, `component-sync.ts` and
//! `connectors/routing.ts`): instances take what changed in their component, and connectors stay
//! routed as the layers they attach to move. TS hears each event as it is written and does the
//! work in a microtask once the edit is over; here a log keeps the events until the editor reads
//! them, and [`Editor::follow_edits`] is that microtask.

use std::cell::RefCell;
use std::rc::Rc;

use indexmap::IndexSet;
use scene_graph::scene::fields::PatchExt as _;
use scene_graph::scene::undo::Program;
use scene_graph::scene::{Flags, Graph, NodeEvent, ParentArg};
use scene_graph::types::{JsString, NodeField, NodePatch, SceneNode};
use sg_script::RecorderLog;

use crate::{Act, Editor, R, kind, slot};

/// `PLACEMENT_FIELDS` (routing.ts:20) without `x` and `y`, which [`Fields::moved`] holds.
const PLACEMENT_FIELDS: [&str; 6] = ["width", "height", "rotation", "flipX", "flipY", "parentId"];
/// `CONNECTOR_FIELDS` (routing.ts:27).
const CONNECTOR_FIELDS: [&str; 8] = [
    "connectorStart",
    "connectorEnd",
    "connectorLineType",
    "connectorStartCap",
    "connectorEndCap",
    "connectorControlPoints",
    "connectorCurveHandles",
    "connectorLabelPosition",
];
/// `SUBLAYER_FIELDS` (routing.ts:44).
const SUBLAYER_FIELDS: [&str; 5] = ["width", "height", "text", "strokes", "strokeWeight"];

/// Which of the fields routing looks at an update changed.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Fields {
    moved: bool,
    placed: bool,
    route: bool,
    sublayer: bool,
}

impl Fields {
    fn of(changes: &NodePatch) -> Fields {
        let mut fields = Fields::default();
        for name in changes.keys() {
            fields.moved |= matches!(name, "x" | "y");
            fields.placed |= PLACEMENT_FIELDS.contains(&name);
            fields.route |= CONNECTOR_FIELDS.contains(&name);
            fields.sublayer |= SUBLAYER_FIELDS.contains(&name);
        }
        fields
    }
}

/// A graph event as far as the editor follows it.
#[derive(Clone, Debug)]
struct Edit {
    id: JsString,
    /// The parent a layer left, whose component changed too.
    left: Option<JsString>,
    fields: Fields,
    /// The layer moved to another parent.
    reparented: bool,
    /// Not a preview.
    committed: bool,
    flags: Flags,
}

impl Edit {
    fn of(event: &NodeEvent, flags: Flags) -> Option<Edit> {
        // Reading a page is no edit.
        if flags.imported_state {
            return None;
        }
        let parent = |p: &ParentArg| p.value().cloned().flatten().filter(|p| !p.0.is_empty());
        let mut edit = Edit {
            id: JsString::default(),
            left: None,
            fields: Fields::default(),
            reparented: false,
            committed: true,
            flags,
        };
        match event {
            NodeEvent::Updated(id, changes) | NodeEvent::PreviewUpdated(id, changes) => {
                edit.id = id.clone();
                edit.fields = Fields::of(changes);
                edit.committed = matches!(event, NodeEvent::Updated(..));
            }
            NodeEvent::Created(node) => edit.id = node.id.value()?.clone(),
            NodeEvent::Deleted(id, from) => {
                edit.id = id.clone();
                edit.left = parent(from);
            }
            NodeEvent::Reparented(id, from, _) => {
                edit.id = id.clone();
                edit.left = parent(from);
                edit.reparented = true;
            }
            NodeEvent::Reordered(id, to, _, from) => {
                edit.id = id.clone();
                edit.reparented = from.value().and_then(Option::as_ref) != Some(to);
                edit.left = parent(from).filter(|from| from != to);
            }
        }
        // What layout writes, and a preview, is followed by the routes alone.
        let routes = edit.reparented || edit.fields != Fields::default();
        (routes || edit.syncs()).then_some(edit)
    }

    /// Whether `scheduleComponentSync` takes it.
    fn syncs(&self) -> bool {
        self.committed && !self.flags.layout
    }
}

#[derive(Debug, Default)]
struct Noted {
    edits: Vec<Edit>,
    /// The parents `markFlowChanged` marks, which a layout inside the edit already needs.
    flows: IndexSet<JsString>,
}

/// The events of a graph its editor has not followed yet, fed by the graph's sink.
#[derive(Clone, Debug, Default)]
pub struct EditLog(Rc<RefCell<Noted>>);

impl EditLog {
    /// Keeps what `event` asks of the editor.
    pub fn note(&self, event: &NodeEvent, flags: Flags) {
        let mut noted = self.0.borrow_mut();
        noted.edits.extend(Edit::of(event, flags));
        let flows = crate::layout::changed_flows(event, flags);
        noted.flows.extend(flows);
    }

    pub(crate) fn take_flows(&self) -> IndexSet<JsString> {
        std::mem::take(&mut self.0.borrow_mut().flows)
    }

    /// Forgets the events so far: opening a document is no edit of it.
    pub fn clear(&self) {
        *self.0.borrow_mut() = Noted::default();
    }
}

/// Where the editor hears of its graph's events.
#[derive(Clone, Debug)]
enum Source {
    Log(EditLog),
    Recorder(RecorderLog),
}

/// `pending` (routing.ts:91): the layers changed since the last pass.
#[derive(Debug, Default)]
struct Routes {
    ids: IndexSet<JsString>,
    /// Whether any change was more than a preview.
    committed: bool,
    /// Whether undo or redo made any.
    replayed: bool,
}

/// The state of `createConnectorRouting` and of the component sync's scheduler.
#[derive(Debug, Default)]
pub struct State {
    source: Option<Source>,
    routes: Option<Routes>,
    /// The newest step seen at the top of the history (`seenSteps`).
    seen_step: u64,
    /// `freshStep`: the step an edit just recorded, which the pass after the edit may join.
    fresh_step: Option<u64>,
    /// Whether something was scheduled since the last [`Editor::follow_edits`].
    waiting: bool,
}

/// `CAPTURED_FIELDS` of a connector (routing.ts:39).
fn captured_fields(node: &SceneNode) -> NodePatch {
    NodePatch(vec![
        NodeField::X(slot(&node.x)),
        NodeField::Y(slot(&node.y)),
        NodeField::Connectorcontrolpoints(slot(&node.connector_control_points)),
    ])
}

impl Editor {
    /// Follows the edits `log` hears of from now on.
    pub fn observe_edits(&mut self, log: EditLog) {
        log.clear();
        self.follow.source = Some(Source::Log(log));
    }

    /// [`Editor::observe_edits`] for the events of a script's recorder.
    pub(crate) fn observe_recorded_edits(&mut self, log: RecorderLog) {
        self.follow.source = Some(Source::Recorder(log));
    }

    fn take_edits(&self) -> Vec<Edit> {
        match &self.follow.source {
            Some(Source::Log(log)) => std::mem::take(&mut log.0.borrow_mut().edits),
            Some(Source::Recorder(log)) => {
                let recorded = log.take();
                let edits = recorded.iter().map(|r| Edit::of(&r.event, r.flags));
                edits.flatten().collect()
            }
            None => Vec::new(),
        }
    }

    /// What TS does as each event is delivered: schedules the component sync and the routes, and
    /// carries the free ends of connectors that moved.
    pub(crate) fn read_edits(&mut self, g: &mut Graph) -> R<()> {
        for edit in self.take_edits() {
            self.follow.waiting = true;
            if edit.syncs() {
                self.schedule_component_sync(&edit.id);
                if let Some(left) = &edit.left {
                    self.schedule_component_sync(left);
                }
            }
            self.route_changed(g, &edit)?;
        }
        Ok(())
    }

    /// Whether [`Editor::follow_edits`] has anything to do.
    pub fn has_edits(&self) -> bool {
        self.follow.waiting
            || match &self.follow.source {
                Some(Source::Log(log)) => !log.0.borrow().edits.is_empty(),
                Some(Source::Recorder(_)) => true,
                None => false,
            }
    }

    /// `schedule(id, committed)` (routing.ts:104).
    fn schedule_route(&mut self, id: &JsString, committed: bool) {
        let replayed = self.undo.is_replaying();
        let routes = self.follow.routes.get_or_insert_with(Routes::default);
        routes.ids.insert(id.clone());
        routes.committed |= committed;
        routes.replayed |= replayed;
    }

    /// `changed(id, changes, committed)` (routing.ts:115), and the subscriptions beside it.
    fn route_changed(&mut self, g: &mut Graph, edit: &Edit) -> R<()> {
        let (id, committed, fields) = (&edit.id, edit.committed, edit.fields);
        if edit.reparented {
            self.schedule_route(id, true);
            return Ok(());
        }
        if fields == Fields::default() {
            return Ok(());
        }
        let Some(node) = g.node(id) else {
            return Ok(());
        };
        if kind(node) == "CONNECTOR" && (fields.route || fields.moved) {
            if !fields.route && !edit.flags.layout {
                self.carry_free_ends(g, id, committed)?;
            }
            self.schedule_route(id, committed);
            return Ok(());
        }
        let owner = crate::generated_frame_owner(g, node)?;
        if let Some(owner) = owner.filter(|id| g.node(id).is_some_and(|n| kind(n) == "CONNECTOR")) {
            if fields.sublayer {
                self.schedule_route(&owner, committed);
            }
            return Ok(());
        }
        // Laying out a page as it loads moves nothing a saved route depends on.
        if !edit.flags.derived_layout && (fields.moved || fields.placed) {
            self.schedule_route(id, committed);
        }
        Ok(())
    }

    /// `recordCarriedEnds` on `history:changed` (routing.ts:177): a new step takes the ends carried
    /// since the last one along.
    pub(crate) fn note_step(&mut self, g: &Graph) {
        let Some(top) = self.undo.peek_undo(0.0).map(|entry| entry.id) else {
            return;
        };
        if self.undo.is_batching() || top <= self.follow.seen_step {
            return;
        }
        self.follow.seen_step = top;
        self.follow.fresh_step = Some(top);
        self.record_carried_ends(g, true);
    }

    /// `flush()` (routing.ts:255).
    fn flush_routes(&mut self, g: &mut Graph) -> R<bool> {
        let Some(routes) = self.follow.routes.take() else {
            return Ok(false);
        };
        let ids: Vec<JsString> = routes.ids.into_iter().collect();
        let affected = g.connectors_affected_by(&ids);
        // `capturesEdit(batch)` (routing.ts:232).
        let fresh = self.follow.fresh_step;
        let capture = routes.committed
            && !routes.replayed
            && !self.undo.is_replaying()
            && (self.undo.is_batching()
                || fresh.is_some() && self.undo.peek_undo(0.0).map(|entry| entry.id) == fresh);
        let mut moved = false;
        let mut captured = Vec::new();
        for id in &affected {
            let before = g.node(id).map(captured_fields);
            moved |= if routes.committed {
                g.layout_connector(id, false, capture)?
            } else {
                g.run_preview_updates(false, |g| g.layout_connector(id, true, false))?
            };
            let after = g.node(id).map(captured_fields);
            if let (true, Some(before), Some(after)) = (capture, before, after)
                && before.0[2] != after.0[2]
                && g.node(id)
                    .and_then(|n| n.connector_control_points.value())
                    .is_some_and(|points| !points.is_empty())
            {
                captured.push((id.clone(), before, after));
            }
        }
        // The routes' own writes are results.
        self.take_edits();
        if !captured.is_empty() {
            self.record_captured(captured);
        }
        Ok(moved)
    }

    /// `recordCaptured(captured)` (routing.ts:238).
    fn record_captured(&mut self, captured: Vec<(JsString, NodePatch, NodePatch)>) {
        let write = |id: &JsString, patch| Program::Run(Act::Update(id.clone(), patch));
        let (back, forward) = captured
            .into_iter()
            .map(|(id, before, after)| (write(&id, before), write(&id, after)))
            .unzip();
        let label = JsString::from("Route connector");
        let entry = self
            .undo
            .entry(label, Program::Seq(forward), Program::Seq(back), None);
        self.undo.extend_last_step(entry);
    }

    /// Follows the edits made since the last call, once an edit is over. Whether a layer changed.
    pub fn follow_edits(&mut self, g: &mut Graph) -> R<bool> {
        let read = self.read_edits(g);
        self.follow.waiting = false;
        self.note_step(g);
        let mut changed = self.flush_routes(g)?;
        if !self.e4.pending.is_empty() {
            changed = true;
            let synced = self.flush_component_sync(g);
            self.flush_routes(g)?;
            synced?;
        }
        self.follow.fresh_step = None;
        read.map(|()| changed)
    }

    /// The edits a component sync wrote: they are results, which the routes alone follow.
    pub(crate) fn read_synced(&mut self, g: &mut Graph) -> R<()> {
        for edit in self.take_edits() {
            self.route_changed(g, &edit)?;
        }
        Ok(())
    }
}
