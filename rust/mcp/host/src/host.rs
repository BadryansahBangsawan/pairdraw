use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::mpsc;
use std::thread;

use base64::Engine as _;
use core_editor::e9::read_pen_document;
use core_editor::e10::RenderArtworkHost;
use core_editor::e10::table::tools;
use core_editor::e11::run_op;
use core_editor::layout::{State as LayoutState, compute_all_layouts};
use design_jsx::renderer::{RenderOptions, render_roots, tree_from_json};
use fig_kiwi::canvas::parse_fig_buffer;
use fig_session::{Archive, Populate, Session};
use js_value::{JsObject, JsValue};
use pairdraw_mcp_server::{ToolCallReply, ToolCallRequest, ToolHost};
use scene_graph::scene::checkpoint::{GraphCheckpoint, capture_graph_checkpoint};
use scene_graph::scene::fields::PatchExt;
use scene_graph::scene::{Delivery, Flags, Graph, NodeEvent};
use scene_graph::types::{JsString, NodeField, Slot};
use serde_json::{Map, Value};
use sg_script::{Op, Script, run_graph_script_with};
use tokio::sync::oneshot;

use crate::convert::{js_value_to_json, json_value_to_js, v_to_json};
use crate::dump::dump_graph_state;
use crate::schemas::{
    consolidated_schema, core_entries, design_memory_core_tool, find_core_tool, validate_args,
};

/// Initial document to load into the `EditorToolHost`.
#[derive(Clone, Debug)]
pub enum DocumentSource {
    Empty,
    Pen { path: String, text: String },
    Fig { path: String, bytes: Vec<u8> },
}

impl DocumentSource {
    /// Whether the oracle's `.fig` reader leaves the production id counter at its start.
    fn is_fig(&self) -> bool {
        matches!(self, Self::Fig { .. })
    }

    pub fn from_path(path: &Path) -> Result<Self, String> {
        let path_str = path.to_string_lossy().into_owned();
        if path_str.ends_with(".pen") {
            let text = std::fs::read_to_string(path)
                .map_err(|e| format!("Failed to read {path_str}: {e}"))?;
            Ok(Self::Pen {
                path: path_str,
                text,
            })
        } else if path_str.ends_with(".fig") {
            let bytes =
                std::fs::read(path).map_err(|e| format!("Failed to read {path_str}: {e}"))?;
            Ok(Self::Fig {
                path: path_str,
                bytes,
            })
        } else {
            Err(format!("Unsupported fixture extension: {path_str}"))
        }
    }
}

enum HostMsg {
    Call(ToolCallRequest, oneshot::Sender<ToolCallReply>),
    Dump(oneshot::Sender<Value>),
    Shutdown,
}

struct ActorInit {
    source: Option<DocumentSource>,
    checkpoint: Option<std::rc::Rc<GraphCheckpoint>>,
    /// A `.fig` checkpoint replaces every node, so the counter restarts after the restore.
    post_restore_reset: bool,
    /// The replay runner emulates a fresh recorder process per case, whose font manager is
    /// reset (`record.ts`'s `dropLoadedFonts`); product sessions keep the process's one host.
    reset_fonts: bool,
    rx: mpsc::Receiver<HostMsg>,
    ready_tx: mpsc::Sender<Result<(), String>>,
}

/// The host graph's node events since the last emulated layout flush, with their scopes.
type LayoutEvents = Rc<RefCell<Vec<(NodeEvent, Flags)>>>;

thread_local! {
    static PENDING_INIT: RefCell<Option<ActorInit>> = const { RefCell::new(None) };
    static LAYOUT_EVENTS: RefCell<Option<LayoutEvents>> = const { RefCell::new(None) };
    /// The oracle's seeded `crypto.randomUUID` counter (`record.ts`), one sequence per session.
    static ORACLE_UUIDS: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
    /// The QuickJS sandbox the design-JSX render step runs in (ADR-019).
    static JSX_SANDBOX: RefCell<Option<js_sandbox::Sandbox>> = const { RefCell::new(None) };
}

/// A fresh graph whose ids are the production allocator's, delivering node events here.
fn host_graph() -> Result<Graph, String> {
    let events: LayoutEvents = Rc::new(RefCell::new(Vec::new()));
    let sink_events = Rc::clone(&events);
    let ids: scene_graph::scene::IdGen =
        Rc::new(RefCell::new(|_: &Graph| pen::read::ids::generate_id()));
    let sink: scene_graph::scene::Sink = Box::new(move |delivery: &Delivery, flags: Flags| {
        if let Delivery::Node(event) = delivery {
            sink_events.borrow_mut().push((event.clone(), flags));
            // The script's own sink feeds the open edits' impacts (`recordDocumentChange`); this
            // graph has the host's sink instead, so the guard's recording needs the same feed.
            core_editor::e4::note_event(event)?;
        }
        Ok(())
    });
    let graph = Graph::with_sink(ids, sink, Rc::new(RefCell::new(Vec::new())))
        .map_err(|e| format!("{e:?}"))?;
    LAYOUT_EVENTS.with(|cell| *cell.borrow_mut() = Some(events));
    Ok(graph)
}

/// `flushPendingLayout` over the events the graph delivered: lays out the auto-layout frames the
/// edits touched. The E8 pending recorder reads the script graph's sink, which the host graph is
/// not, so the host feeds the same impact to the public E2 op.
fn flush_pending_layout_events(script: &mut Script, g: &mut Graph) {
    let events = LAYOUT_EVENTS.with(|cell| {
        cell.borrow_mut()
            .as_ref()
            .map(|events| std::mem::take(&mut *events.borrow_mut()))
            .unwrap_or_default()
    });
    if events.is_empty() {
        return;
    }
    let mut ids: Vec<scene_graph::types::JsString> = Vec::new();
    let push = |id: scene_graph::types::JsString, ids: &mut Vec<scene_graph::types::JsString>| {
        if !ids.contains(&id) {
            ids.push(id);
        }
    };
    for (event, flags) in events {
        if flags.layout || flags.derived_layout {
            continue;
        }
        match event {
            NodeEvent::Updated(id, _)
            | NodeEvent::PreviewUpdated(id, _)
            | NodeEvent::Reordered(id, ..) => push(id, &mut ids),
            NodeEvent::Created(node) => {
                if let Some(id) = node.id.value().cloned() {
                    push(id, &mut ids);
                }
            }
            NodeEvent::Deleted(id, parent) => {
                push(id, &mut ids);
                if let Some(Some(parent)) = parent.value() {
                    push(parent.clone(), &mut ids);
                }
            }
            NodeEvent::Reparented(id, old, new) => {
                push(id, &mut ids);
                if let Some(Some(parent)) = old.value() {
                    push(parent.clone(), &mut ids);
                }
                push(new, &mut ids);
            }
        }
    }
    let mut with_parents: Vec<scene_graph::types::JsString> = Vec::new();
    for id in &ids {
        if !with_parents.contains(id) {
            with_parents.push(id.clone());
        }
        if let Some(parent) = g
            .node(id)
            .and_then(|node| node.parent_id.value().cloned().flatten())
            && !with_parents.contains(&parent)
        {
            with_parents.push(parent);
        }
    }
    let op: Vec<(Vec<u16>, js_json::Json)> = vec![(
        "ids".encode_utf16().collect(),
        js_json::Json::Arr(
            with_parents
                .iter()
                .map(|id| js_json::Json::Str(id.0.clone()))
                .collect(),
        ),
    )];
    let _ = run_op(script, g, "runLayoutForParents", &op);
}

/// `syncEditedComponents(impact.changedNodeIds + previousParentIds)`: the oracle's post-tool
/// drain. The host sink schedules no component sync, so find the edited components here, sync
/// their instances and lay out the pages they sit on (layout's publish marks the fields it writes).
fn flush_component_sync_from_events(script: &mut Script, g: &mut Graph) {
    let events = LAYOUT_EVENTS.with(|cell| {
        cell.borrow_mut()
            .as_ref()
            .map(|events| events.borrow().clone())
            .unwrap_or_default()
    });
    if events.is_empty() {
        return;
    }
    let mut ids: Vec<scene_graph::types::JsString> = Vec::new();
    let push = |id: scene_graph::types::JsString, ids: &mut Vec<scene_graph::types::JsString>| {
        if !ids.contains(&id) {
            ids.push(id);
        }
    };
    for (event, flags) in &events {
        if flags.layout || flags.derived_layout || flags.imported_state {
            continue;
        }
        match event {
            NodeEvent::Updated(id, _)
            | NodeEvent::PreviewUpdated(id, _)
            | NodeEvent::Reordered(id, ..) => push(id.clone(), &mut ids),
            NodeEvent::Created(node) => {
                if let Some(id) = node.id.value().cloned() {
                    push(id, &mut ids);
                }
            }
            NodeEvent::Deleted(id, parent) => {
                push(id.clone(), &mut ids);
                if let Some(Some(parent)) = parent.value() {
                    push(parent.clone(), &mut ids);
                }
            }
            NodeEvent::Reparented(id, old, _) => {
                push(id.clone(), &mut ids);
                if let Some(Some(old)) = old.value() {
                    push(old.clone(), &mut ids);
                }
            }
        }
    }
    let mut components: Vec<scene_graph::types::JsString> = Vec::new();
    for id in &ids {
        if let Ok(Some(component)) = g.closest(id, &mut |_, node| {
            Ok(matches!(
                node.type_.value(),
                Some(scene_graph::types::NodeType::Component)
            ))
        }) && !components.contains(&component)
        {
            components.push(component);
        }
    }
    if components.is_empty() {
        return;
    }
    // Consume the events the sync is responsible for.
    LAYOUT_EVENTS.with(|cell| {
        if let Some(events) = cell.borrow().as_ref() {
            events.borrow_mut().clear();
        }
    });
    components.sort_by_key(|id| {
        let mut depth = 0;
        let mut current = g
            .node(id)
            .and_then(|n| n.parent_id.value().cloned().flatten());
        while let Some(parent) = current {
            depth += 1;
            current = g
                .node(&parent)
                .and_then(|n| n.parent_id.value().cloned().flatten());
        }
        depth
    });
    if g.sync_instances_together(&components).is_err() {
        return;
    }
    let mut seeds = components.clone();
    for component in &components {
        seeds.extend(g.get_instances(component));
    }
    let mut pages: Vec<scene_graph::types::JsString> = Vec::new();
    for seed in seeds {
        if let Ok(Some(page)) = g.closest(&seed, &mut |_, node| {
            Ok(matches!(
                node.type_.value(),
                Some(scene_graph::types::NodeType::Canvas)
            ))
        }) && !pages.contains(&page)
        {
            pages.push(page);
        }
    }
    let parents: Vec<scene_graph::types::JsString> = components
        .iter()
        .filter_map(|component| {
            let parent = g
                .node(component)
                .and_then(|node| node.parent_id.value().cloned().flatten())?;
            let auto_layout = g
                .node(&parent)
                .map(|node| node.layout_mode.value().map(|mode| mode.as_str()))
                != Some(Some("NONE"));
            auto_layout.then_some(parent)
        })
        .collect();
    let _ = core_editor::driver::with_editor(script, |editor| {
        for page in &pages {
            core_editor::layout::compute_all_layouts(&mut editor.layout, g, Some(page))?;
        }
        for parent in &parents {
            core_editor::layout::compute_all_layouts(&mut editor.layout, g, Some(parent))?;
        }
        Ok(())
    });
}

fn host_ops(
    script: &mut Script,
    _runner_graph: &mut Graph,
    name: &str,
    _op: Op<'_>,
) -> Option<Result<String, String>> {
    if name != "mcpHost" {
        return None;
    }
    let Some(init) = PENDING_INIT.with(|cell| cell.borrow_mut().take()) else {
        return Some(Err("mcpHost already consumed".to_owned()));
    };
    // Product sessions resolve web fonts with the real client unless a parity harness configured
    // a recorded responses directory (which this leaves alone). A broken configuration surfaces
    // as the session's start error, as TS's failed load does.
    if let Err(err) = core_font_host::FontHost::configure_web_fonts_from_env() {
        let _ = init.ready_tx.send(Err(err.clone()));
        return Some(Err(err));
    }
    crate::install_material_symbols_hooks();
    if init.reset_fonts {
        core_font_host::reset_process_fonts();
    }
    // The oracle resets the id session before it loads a fixture (`record.ts`), so every id the
    // read, `editorCreate` and a tool call draw is the production allocator's `2:N` (oracle ids).
    pen::read::reset_script_state(2);
    ORACLE_UUIDS.with(|counter| counter.set(0));
    core_editor::e9::reset_files();
    core_editor::e11::reset_script_state();
    fig_session::reset_generated_ids();
    // The oracle pins `new Date()` to its recording epoch (`record.ts` FIXED_EPOCH_MS), so a token
    // sync writes the recorded `syncedAt`.
    core_editor::e10::set_now(Some(1_796_947_200_000));
    // The recorder's `crypto.getRandomValues` starts from 0 (`record.ts`), so a token link's id
    // must come from the same generator.
    core_editor::e10::set_random_seed(Some(0));
    // The host graph's sink does not run the script's fresh-read layout flush; let E8's
    // component creation lay the component out at those points itself.
    core_editor::e8::set_host_layout_flush(true);
    let mut graph = match host_graph() {
        Ok(graph) => graph,
        Err(err) => {
            let _ = init.ready_tx.send(Err(err.clone()));
            return Some(Err(err));
        }
    };
    // `loadDocument` measures with CanvasKit's paragraphs before a format that lays out on read
    // (`.pen` here), as `measureTextHeadlessly` does on its first call; a `.fig` reads first.
    let lays_out_on_read = matches!(init.source, Some(DocumentSource::Pen { .. }));
    let mut measurer = if lays_out_on_read {
        match crate::font_host::Measurer::new() {
            Ok(measurer) => Some(measurer),
            Err(err) => {
                let _ = init.ready_tx.send(Err(err.clone()));
                return Some(Err(err));
            }
        }
    } else {
        None
    };
    let post_restore_reset = init.post_restore_reset;
    let init_res = if let Some(cp) = init.checkpoint {
        init_from_checkpoint(script, &mut graph, &cp).inspect(|()| {
            if post_restore_reset {
                pen::read::reset_script_state(2);
            }
        })
    } else {
        init_editor(
            script,
            &mut graph,
            init.source.unwrap_or(DocumentSource::Empty),
        )
    };
    if let Err(err) = init_res {
        let _ = init.ready_tx.send(Err(err.clone()));
        return Some(Err(err));
    }
    let measurer = match measurer.take() {
        Some(measurer) => measurer,
        None => match crate::font_host::Measurer::new() {
            Ok(measurer) => measurer,
            Err(err) => {
                let _ = init.ready_tx.send(Err(err.clone()));
                return Some(Err(err));
            }
        },
    };
    let mut measure_layout = LayoutState::default();
    if let Err(err) = measurer.measure_document_text(&mut graph, &mut measure_layout) {
        let _ = init.ready_tx.send(Err(err.clone()));
        return Some(Err(err));
    }
    if let Err(err) = sync_session_fonts(script) {
        let _ = init.ready_tx.send(Err(err.clone()));
        return Some(Err(err));
    }
    LAYOUT_EVENTS.with(|cell| {
        if let Some(events) = cell.borrow().as_ref() {
            events.borrow_mut().clear();
        }
    });
    let _ = init.ready_tx.send(Ok(()));
    let mut history = SessionHistory::default();
    while let Ok(msg) = init.rx.recv() {
        match msg {
            HostMsg::Call(req, reply_tx) => {
                if req.is_cancelled() {
                    let _ = reply_tx.send(ToolCallReply::err("Request cancelled"));
                    continue;
                }
                // App state a recording produced with real input that no RPC creates: an
                // editor-made step on top, or vector edit mode. Test-only; never sent to the app.
                if req.command == "oracle_ui_state" {
                    if matches!(
                        req.args.get("vectorEdit").and_then(Value::as_bool),
                        Some(true)
                    ) {
                        history.vector_edit = true;
                    }
                    if let Some(label) = req.args.get("editorStep").and_then(Value::as_str) {
                        let before = capture_graph_checkpoint(&graph);
                        history.undo.push((label.to_owned(), before));
                        history.redo.clear();
                    }
                    let _ = reply_tx.send(ToolCallReply::ok(Value::Null));
                    continue;
                }
                let write_label = write_call_label(&req);
                let before = write_label
                    .as_ref()
                    .map(|_| scene_graph::scene::checkpoint::capture_graph_checkpoint(&graph));
                // Fonts another session loaded since this one's last request are visible before
                // this request reads the session's font state.
                let _ = sync_session_fonts(script);
                let reply = handle_request(script, &mut graph, &mut history, &req);
                if let (Some(label), Some(before)) = (write_label, before)
                    && reply.ok
                {
                    history.undo.push((label, before));
                    history.redo.clear();
                }
                // Every path that loads fonts (export, import, render, glyph measurer, raster)
                // loaded them on the process host; keep the session's E10 font state in step.
                let _ = sync_session_fonts(script);
                let _ = reply_tx.send(reply);
            }
            HostMsg::Dump(dump_tx) => {
                let dump = dump_graph_state(script, &mut graph);
                let _ = dump_tx.send(dump);
            }
            HostMsg::Shutdown => break,
        }
    }
    Some(Ok("null".to_owned()))
}

/// `ToolHost` backed by the Rust `core-editor` (E10/E11) running on an actor thread.
pub struct EditorToolHost {
    tx: mpsc::Sender<HostMsg>,
    handle: Option<thread::JoinHandle<()>>,
}

impl EditorToolHost {
    pub fn new(source: DocumentSource) -> Result<Self, String> {
        let (tx, rx) = mpsc::channel::<HostMsg>();
        let (ready_tx, ready_rx) = mpsc::channel::<Result<(), String>>();

        let handle = thread::spawn(move || {
            let post_restore_reset = source.is_fig();
            PENDING_INIT.with(|cell| {
                *cell.borrow_mut() = Some(ActorInit {
                    source: Some(source),
                    checkpoint: None,
                    post_restore_reset,
                    reset_fonts: false,
                    rx,
                    ready_tx,
                });
            });
            let _ = run_graph_script_with(r#"[{"op":"mcpHost"}]"#, host_ops);
        });

        match ready_rx.recv() {
            Ok(Ok(())) => Ok(Self {
                tx,
                handle: Some(handle),
            }),
            Ok(Err(err)) => {
                let _ = handle.join();
                Err(err)
            }
            Err(_) => {
                let _ = handle.join();
                Err("EditorToolHost actor thread exited before ready".to_owned())
            }
        }
    }

    pub async fn dump_state(&self) -> Result<Value, String> {
        let (tx, rx) = oneshot::channel();
        self.tx
            .send(HostMsg::Dump(tx))
            .map_err(|_| "EditorToolHost disconnected".to_owned())?;
        rx.await
            .map_err(|_| "EditorToolHost disconnected".to_owned())
    }
}

impl Drop for EditorToolHost {
    fn drop(&mut self) {
        let _ = self.tx.send(HostMsg::Shutdown);
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

impl ToolHost for EditorToolHost {
    fn dispatch(&self, request: ToolCallRequest, reply: oneshot::Sender<ToolCallReply>) {
        if let Err(mpsc::SendError(HostMsg::Call(_, reply))) =
            self.tx.send(HostMsg::Call(request, reply))
        {
            let _ = reply.send(ToolCallReply::err("EditorToolHost disconnected"));
        }
    }
}

enum RunnerMsg {
    StartSession {
        file: Option<PathBuf>,
        session_tx: mpsc::Sender<Result<mpsc::Sender<HostMsg>, String>>,
    },
    Shutdown,
}

/// Reusable single-thread runner that caches parsed fixture checkpoints for fast replay.
pub struct CachedEditorRunner {
    tx: mpsc::Sender<RunnerMsg>,
    handle: Option<thread::JoinHandle<()>>,
}

impl CachedEditorRunner {
    pub fn new() -> Self {
        let (tx, rx) = mpsc::channel::<RunnerMsg>();
        let handle = thread::spawn(move || {
            let mut cache: HashMap<PathBuf, std::rc::Rc<GraphCheckpoint>> = HashMap::new();
            while let Ok(msg) = rx.recv() {
                match msg {
                    RunnerMsg::StartSession { file, session_tx } => {
                        // A `.pen` read draws ids that are later overridden by the document's own
                        // node ids; a checkpoint does not keep those gaps, so the read is repeated
                        // per session. A `.fig` graph's ids come from the archive, and restoring
                        // its checkpoint keeps them.
                        let mut source = Some(DocumentSource::Empty);
                        let mut checkpoint = None;
                        if let Some(path) = file {
                            if path.extension().and_then(|ext| ext.to_str()) == Some("fig") {
                                source = None;
                                let cached = if let Some(cached) = cache.get(&path) {
                                    std::rc::Rc::clone(cached)
                                } else {
                                    match load_checkpoint(&path) {
                                        Ok(loaded) => {
                                            let rc = std::rc::Rc::new(loaded);
                                            cache.insert(path, std::rc::Rc::clone(&rc));
                                            rc
                                        }
                                        Err(err) => {
                                            let _ = session_tx.send(Err(err));
                                            continue;
                                        }
                                    }
                                };
                                checkpoint = Some(cached);
                            } else {
                                match DocumentSource::from_path(&path) {
                                    Ok(loaded) => source = Some(loaded),
                                    Err(err) => {
                                        let _ = session_tx.send(Err(err));
                                        continue;
                                    }
                                }
                            }
                        }
                        let (host_tx, host_rx) = mpsc::channel::<HostMsg>();
                        let (ready_tx, ready_rx) = mpsc::channel::<Result<(), String>>();
                        PENDING_INIT.with(|cell| {
                            *cell.borrow_mut() = Some(ActorInit {
                                source,
                                post_restore_reset: checkpoint.is_some(),
                                reset_fonts: true,
                                checkpoint,
                                rx: host_rx,
                                ready_tx,
                            });
                        });
                        let session_tx_clone = session_tx.clone();
                        let host_tx_clone = host_tx.clone();
                        let notify = thread::spawn(move || match ready_rx.recv() {
                            Ok(Ok(())) => {
                                let _ = session_tx_clone.send(Ok(host_tx_clone));
                            }
                            Ok(Err(err)) => {
                                let _ = session_tx_clone.send(Err(err));
                            }
                            Err(_) => {
                                let _ = session_tx_clone
                                    .send(Err("session failed before ready".to_owned()));
                            }
                        });
                        let _ = run_graph_script_with(r#"[{"op":"mcpHost"}]"#, host_ops);
                        let _ = notify.join();
                    }
                    RunnerMsg::Shutdown => break,
                }
            }
        });
        Self {
            tx,
            handle: Some(handle),
        }
    }

    pub fn start_session(&self, file: Option<PathBuf>) -> Result<EditorSessionHost, String> {
        let (session_tx, session_rx) = mpsc::channel();
        self.tx
            .send(RunnerMsg::StartSession { file, session_tx })
            .map_err(|_| "CachedEditorRunner disconnected".to_owned())?;
        let host_tx = session_rx
            .recv()
            .map_err(|_| "CachedEditorRunner disconnected".to_owned())??;
        Ok(EditorSessionHost { tx: host_tx })
    }
}

impl Default for CachedEditorRunner {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for CachedEditorRunner {
    fn drop(&mut self) {
        let _ = self.tx.send(RunnerMsg::Shutdown);
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

pub struct EditorSessionHost {
    tx: mpsc::Sender<HostMsg>,
}

impl EditorSessionHost {
    pub async fn dump_state(&self) -> Result<Value, String> {
        let (tx, rx) = oneshot::channel();
        self.tx
            .send(HostMsg::Dump(tx))
            .map_err(|_| "EditorSessionHost disconnected".to_owned())?;
        rx.await
            .map_err(|_| "EditorSessionHost disconnected".to_owned())
    }
}

impl Drop for EditorSessionHost {
    fn drop(&mut self) {
        let _ = self.tx.send(HostMsg::Shutdown);
    }
}

impl ToolHost for EditorSessionHost {
    fn dispatch(&self, request: ToolCallRequest, reply: oneshot::Sender<ToolCallReply>) {
        if let Err(mpsc::SendError(HostMsg::Call(_, reply))) =
            self.tx.send(HostMsg::Call(request, reply))
        {
            let _ = reply.send(ToolCallReply::err("EditorSessionHost disconnected"));
        }
    }
}

fn load_checkpoint(path: &Path) -> Result<GraphCheckpoint, String> {
    // TS's `CachedEditorRunner` caches only `.fig` archives; a `.pen` is read per session.
    let DocumentSource::Fig { bytes, .. } = DocumentSource::from_path(path)? else {
        return Err(format!("{} is not a .fig archive", path.display()));
    };
    fig_session::reset_generated_ids();
    let archive = archive_of(&bytes)?;
    let mut session = Session::open(archive, Populate::All)?;
    let mut layout_state = LayoutState::default();
    let _ = session
        .graph
        .apply_derived_layout_during(|graph| compute_all_layouts(&mut layout_state, graph, None));
    Ok(capture_graph_checkpoint(&session.graph))
}

fn init_from_checkpoint(
    script: &mut Script,
    g: &mut Graph,
    cp: &GraphCheckpoint,
) -> Result<(), String> {
    cp.restore(g).map_err(|e| format!("{e:?}"))?;

    let empty_op: Op<'_> = &[];
    run_op(script, g, "editorCreate", empty_op)
        .ok_or_else(|| "editorCreate not handled".to_owned())??;
    run_op(script, g, "toolsCreate", empty_op)
        .ok_or_else(|| "toolsCreate not handled".to_owned())??;
    Ok(())
}

fn archive_of(bytes: &[u8]) -> Result<Archive, String> {
    let parsed = parse_fig_buffer(bytes, None)?;
    let mut records = Vec::new();
    for record in &parsed.canvas.node_changes {
        let encoded = pen::encode(&record.to_js());
        let mut reader = serde_json::Deserializer::from_str(&encoded);
        reader.disable_recursion_limit();
        let val =
            <Value as serde::Deserialize>::deserialize(&mut reader).map_err(|e| e.to_string())?;
        reader.end().map_err(|e| e.to_string())?;
        records.push(val);
    }
    let blobs = parsed
        .canvas
        .blobs
        .iter()
        .map(|blob| serde_json::json!({ "$bytes": blob }))
        .collect();
    Ok(Archive {
        records,
        blobs,
        images: parsed.images,
        fig_kiwi_version: f64::from(parsed.canvas.fig_kiwi_version),
        fig_schema_deflated: parsed.canvas.fig_schema_deflated,
        kind: parsed.canvas.kind.name().to_owned(),
    })
}

/// Gives the E10 font state the session's process font host: its loaded faces and their sources,
/// and a loader for faces a tool asks for (`fontManager` in TS is the host itself).
fn sync_session_fonts(script: &mut Script) -> Result<(), String> {
    let host = core_font_host::process_host()?;
    let families = host.borrow().list_families();
    let entries: Vec<(String, String, Option<String>, Vec<u8>)> = host
        .borrow()
        .loaded_entries()
        .into_iter()
        .map(|(family, style, source, data)| {
            (
                family,
                style,
                source.map(|source| source.as_str().to_owned()),
                data.bytes().to_vec(),
            )
        })
        .collect();
    core_editor::driver::with_editor(script, |e| {
        let host_for_loader = host.clone();
        e.e10
            .font_manager
            .borrow_mut()
            .set_host_loader(std::rc::Rc::new(move |family: &str, style: &str| {
                let mut host = host_for_loader.borrow_mut();
                if !host.load_font(family, style, "").unwrap_or(false) {
                    return None;
                }
                let source = host
                    .loaded_font_source(family, style)
                    .map(|source| source.as_str().to_owned());
                let bytes = host.loaded_data(family, style)?;
                Some((bytes, source))
            }));
        let mut manager = e.e10.font_manager.borrow_mut();
        for (family, style, source, bytes) in entries {
            manager.mark_host_face(&family, &style, bytes, source);
            let pair = (family, style);
            if !e.e10.loaded_fonts.contains(&pair) {
                e.e10.loaded_fonts.push(pair);
            }
        }
        manager.set_host_families(families);
        Ok(())
    })?;
    Ok(())
}

fn init_editor(script: &mut Script, g: &mut Graph, source: DocumentSource) -> Result<(), String> {
    match source {
        DocumentSource::Empty => {}
        DocumentSource::Pen { path, text } => {
            // The read lays the `.pen` out with `measureTextHeadlessly`'s measurer, where TS's
            // `measureTextNode` fires the un-awaited per-node `demandFace` calls.
            let _pen_read = core_font_host::begin_pen_read_demands();
            let mut read_asset = |_: &str| None;
            let mut open_import = |_: &str| None;
            read_pen_document(g, Some(path), &text, &mut read_asset, &mut open_import)?;
            let mut layout_state = LayoutState::default();
            g.apply_derived_layout_during(|graph| {
                compute_all_layouts(&mut layout_state, graph, None)
            })?;
        }
        DocumentSource::Fig { bytes, .. } => {
            let archive = archive_of(&bytes)?;
            let session = Session::open(archive, Populate::All)?;
            let checkpoint = capture_graph_checkpoint(&session.graph);
            checkpoint.restore(g).map_err(|e| format!("{e:?}"))?;
            let mut layout_state = LayoutState::default();
            g.apply_derived_layout_during(|graph| {
                compute_all_layouts(&mut layout_state, graph, None)
            })?;
        }
    }

    let empty_op: Op<'_> = &[];
    run_op(script, g, "editorCreate", empty_op)
        .ok_or_else(|| "editorCreate not handled".to_owned())??;
    run_op(script, g, "toolsCreate", empty_op)
        .ok_or_else(|| "toolsCreate not handled".to_owned())??;
    Ok(())
}

/// One automation edit's undo state: the label the app reports and the document before it.
#[derive(Default)]
struct SessionHistory {
    undo: Vec<(String, GraphCheckpoint)>,
    redo: Vec<(String, GraphCheckpoint)>,
    /// Vector edit mode is open, as the person left it: the history refuses until they finish.
    vector_edit: bool,
}

/// The label a write call records, matching `atomic-tool.ts` and the runner (`Agent: <tool>`).
fn write_call_label(req: &ToolCallRequest) -> Option<String> {
    if req.command != "tool" {
        return None;
    }
    let name = req.args.get("name").and_then(Value::as_str)?;
    // A consolidated call labels with the core tool its action dispatches to, as the app records
    // the tool that ran; `render` and `import` are the host's own write tools.
    let old = if matches!(name, "render" | "import") {
        name
    } else {
        req.args
            .get("args")
            .and_then(|args| consolidated_old_tool(name, args))
            .unwrap_or(name)
    };
    if matches!(old, "render" | "import") {
        return Some(format!("Agent: {old}"));
    }
    // The memory write is the app's `record_design_decision` tool, sent by that name or as the
    // consolidated `design_memory` record.
    let memory_record = req
        .args
        .get("args")
        .and_then(|args| args.get("action"))
        .and_then(Value::as_str)
        == Some("record");
    if name == "record_design_decision" || (name == "design_memory" && memory_record) {
        return Some("Agent: record_design_decision".to_owned());
    }
    let tool = tools().into_iter().find(|t| t.name == old)?;
    matches!(tool.execution.1, "document" | "properties").then(|| format!("Agent: {old}"))
}

/// The core tool a consolidated tool's action runs. `None` for a read, an unknown action, or a
/// tool that is already a core name; `write_call_label` then labels with the sent name.
fn consolidated_old_tool(name: &str, args: &Value) -> Option<&'static str> {
    let action = args.get("action").and_then(Value::as_str);
    match name {
        // Its fields each run one core write tool, in this order (`run_set_appearance`).
        "set_appearance" => {
            let given = |field: &str| args.get(field).is_some_and(|value| !value.is_null());
            if given("fill") {
                Some("set_fill")
            } else if given("stroke") {
                Some("set_stroke")
            } else if given("effect") {
                Some("set_effects")
            } else {
                None
            }
        }
        "get_node" => match args.get("view").and_then(Value::as_str) {
            Some("bounds") => Some("node_bounds"),
            Some("ancestors") => Some("node_ancestors"),
            Some("children") => Some("node_children"),
            Some("reactions") => Some("get_reactions"),
            Some("node") => Some("get_node"),
            _ => None,
        },
        "get_code" => match args.get("format").and_then(Value::as_str) {
            Some("css") => Some("get_css"),
            Some("jsx") => Some("get_jsx"),
            _ => None,
        },
        "selection" => match action {
            Some("get") => Some("get_selection"),
            Some("set") => Some("select_nodes"),
            _ => None,
        },
        "page" => match action {
            Some("list") => Some("list_pages"),
            Some("create") => Some("create_page"),
            Some("switch") => Some("switch_page"),
            Some("bounds") => Some("page_bounds"),
            _ => None,
        },
        "combine" => match args.get("op").and_then(Value::as_str) {
            Some("union") => Some("boolean_union"),
            Some("subtract") => Some("boolean_subtract"),
            Some("intersect") => Some("boolean_intersect"),
            Some("exclude") => Some("boolean_exclude"),
            Some("flatten") => Some("flatten_nodes"),
            _ => None,
        },
        "component" => match action {
            Some("create") => Some("node_to_component"),
            Some("instance") => Some("create_instance"),
            _ => None,
        },
        "analyze" => match args.get("kind").and_then(Value::as_str) {
            Some("colors") => Some("analyze_colors"),
            Some("typography") => Some("analyze_typography"),
            _ => None,
        },
        "lint" => Some(if matches!(args.get("fix"), Some(Value::Bool(true))) {
            "lint_fix"
        } else {
            "lint"
        }),
        "viewport" => match action {
            Some("zoom_to_fit") => Some("viewport_zoom_to_fit"),
            _ => None,
        },
        "tokens" => match action {
            Some("sync") => Some("sync_tokens"),
            _ => None,
        },
        "variables" => match action {
            Some("list") => Some("list_variables"),
            Some("create") => Some("create_variable"),
            Some("set") => Some("set_variable"),
            Some("bind") => Some("bind_variable"),
            Some("list_collections") => Some("list_collections"),
            Some("create_collection") => Some("create_collection"),
            _ => None,
        },
        "fonts" => match action {
            Some("status") => Some("get_font_status"),
            Some("list") => Some("list_fonts"),
            Some("available") => Some("list_available_fonts"),
            _ => None,
        },
        "set_text" => {
            if args.get("content").is_some_and(|value| !value.is_null()) {
                Some("update_node")
            } else {
                Some("set_text_properties")
            }
        }
        _ => None,
    }
}

/// The session the Rust host replays: one tab. Its whole identity (`documentId`, `documentName`,
/// `pageId`, `pageName`) is random or location-dependent per real run, so the recording normalises
/// all four to these constants (`app-record.ts`) and the host reports the same ones.
fn session_target() -> Value {
    let mut target = Map::new();
    target.insert("documentId".to_owned(), Value::String("doc-1".to_owned()));
    target.insert(
        "documentName".to_owned(),
        Value::String("Untitled".to_owned()),
    );
    target.insert("pageId".to_owned(), Value::String("0:1".to_owned()));
    target.insert("pageName".to_owned(), Value::String("Page 1".to_owned()));
    Value::Object(target)
}

fn history_step(g: &mut Graph, history: &mut SessionHistory, direction: &str) -> ToolCallReply {
    let target = session_target();
    // The app's history is shared with the person in the editor: automation steps only through
    // its own changes, and only while they are on top (`app-handlers.ts`).
    if history.vector_edit {
        return ToolCallReply::err(
            "The document is in vector edit mode; finish editing in the app first".to_owned(),
        );
    }
    let top = if direction == "undo" {
        history.undo.last().map(|(label, _)| label.clone())
    } else {
        history.redo.last().map(|(label, _)| label.clone())
    };
    let empty = || {
        let mut out = Map::new();
        out.insert("applied".to_owned(), Value::Bool(false));
        out.insert("label".to_owned(), Value::Null);
        out.insert("target".to_owned(), session_target());
        ToolCallReply::ok(Value::Object(out))
    };
    let Some(top) = top else { return empty() };
    if !top.starts_with("Agent: ") {
        let change = if direction == "undo" {
            "last change"
        } else {
            "last undone change"
        };
        // `label ? ` ("${label}")` : ''`: an empty label is named as no label.
        let named = if top.is_empty() {
            String::new()
        } else {
            format!(" (\"{top}\")")
        };
        return ToolCallReply::err(format!(
            "The {change}{named} was made in the editor, not through automation; {direction} it there"
        ));
    }
    let step = if direction == "undo" {
        let Some((label, before)) = history.undo.pop() else {
            return empty();
        };
        let after = capture_graph_checkpoint(g);
        if let Err(error) = before.restore(g) {
            return ToolCallReply::err(format!("{error:?}"));
        }
        history.redo.push((label.clone(), after));
        (label, true)
    } else {
        let Some((label, after)) = history.redo.pop() else {
            return empty();
        };
        let before = capture_graph_checkpoint(g);
        if let Err(error) = after.restore(g) {
            return ToolCallReply::err(format!("{error:?}"));
        }
        history.undo.push((label.clone(), before));
        (label, true)
    };
    let mut out = Map::new();
    out.insert("applied".to_owned(), Value::Bool(step.1));
    out.insert("label".to_owned(), Value::String(step.0));
    out.insert("target".to_owned(), target);
    ToolCallReply::ok(Value::Object(out))
}

fn handle_request(
    script: &mut Script,
    g: &mut Graph,
    history: &mut SessionHistory,
    req: &ToolCallRequest,
) -> ToolCallReply {
    if req.command == "undo" || req.command == "redo" {
        return history_step(g, history, &req.command);
    }
    if req.command == "list_documents" {
        return list_documents(script, g);
    }
    // A read seed: its reply is not recorded, and the replay session's graph is the state.
    if req.command == "tree" {
        return ToolCallReply::ok(Value::Null);
    }
    if req.command != "tool" {
        return ToolCallReply::err(format!("Unported: {}", req.command));
    }

    let Some(tool_name) = req.args.get("name").and_then(Value::as_str) else {
        return ToolCallReply::err("Missing tool name in RPC request");
    };

    let mut raw_args_map = req
        .args
        .get("args")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    if let Some(doc_id) = req.args.get("document_id") {
        raw_args_map.insert("document_id".to_owned(), doc_id.clone());
    }
    if let Some(page_id) = req.args.get("page_id") {
        raw_args_map.insert("page_id".to_owned(), page_id.clone());
    }

    if tool_name == "design_memory" {
        return run_design_memory(g, &raw_args_map);
    }
    if tool_name == "fonts" {
        return run_fonts(script, g, &raw_args_map);
    }
    if tool_name == "set_text" {
        return run_set_text(script, g, &raw_args_map);
    }
    if tool_name == "set_image_fill" {
        return run_set_image_fill(script, g, &raw_args_map);
    }
    if tool_name == "import" {
        return run_import(script, g, &raw_args_map);
    }
    if tool_name == "render" {
        return run_render(script, g, &raw_args_map);
    }
    // The export and diff tools the E10 table leaves to the renderer: the SVG layout and the
    // raster export run on the Rust renderer with the font host this session installed.
    if matches!(tool_name, "export" | "export_svg") {
        return run_export_svg(script, g, &raw_args_map);
    }
    if tool_name == "export_image" {
        return run_export_image(script, g, &raw_args_map);
    }
    if matches!(tool_name, "diff" | "diff_visual") {
        return run_diff_visual(script, g, &raw_args_map);
    }
    // A page-tree read seed: its reply is not recorded, and the replay session's graph holds
    // the state. A page switch runs as the core tool, since later calls read its page.
    if tool_name == "tree" {
        return ToolCallReply::ok(Value::Null);
    }

    // The app's design memory core tools, which a real-app seed sends by name: they run on the
    // host's own port, the one the consolidated `design_memory` dispatches to.
    if let Some((shape, action)) = design_memory_core_tool(tool_name) {
        let mut args = raw_args_map;
        args.remove("document_id");
        args.remove("page_id");
        if let Err(msg) = validate_args(
            tool_name,
            &shape,
            json_value_to_js(&Value::Object(args.clone())),
        ) {
            return ToolCallReply::err(msg);
        }
        args.insert("action".to_owned(), Value::String(action.to_owned()));
        return run_design_memory(g, &args);
    }

    let tools_list = tools();
    let Some(schema) = consolidated_schema(&tools_list, tool_name) else {
        // The app takes any exposed core tool name; a real-app seed may send one directly.
        let Some(idx) = find_core_tool(&tools_list, tool_name) else {
            return ToolCallReply::err(format!("Unported: {tool_name}"));
        };
        let js_args = json_value_to_js(&Value::Object(raw_args_map));
        let validated = match validate_args(tool_name, &tools_list[idx].input, js_args) {
            Ok(v) => v,
            Err(msg) => return ToolCallReply::err(msg),
        };
        return execute_core_step(script, g, tool_name, &split_automation_target(&validated));
    };

    let js_args = json_value_to_js(&Value::Object(raw_args_map));
    let validated = match validate_args(tool_name, &schema, js_args) {
        Ok(v) => v,
        Err(msg) => return ToolCallReply::err(msg),
    };

    let rest = split_automation_target(&validated);

    match tool_name {
        "get_style" | "get_page_tree" | "find_nodes" | "describe" | "batch_update"
        | "delete_node" | "reparent_node" | "set_layout" | "set_reactions" => {
            execute_core_step(script, g, tool_name, &rest)
        }
        "update_node" => run_update_node(script, g, &tools_list, &rest),
        "set_appearance" => run_set_appearance(script, g, &rest),
        "get_node" => {
            let view = get_str(&rest, "view").unwrap_or_else(|| "node".to_owned());
            let old_tool = match view.as_str() {
                "node" => "get_node",
                "bounds" => "node_bounds",
                "ancestors" => "node_ancestors",
                "children" => "node_children",
                "reactions" => "get_reactions",
                "behaviour" => return run_get_behaviour(g, &rest),
                other => return ToolCallReply::err(format!("Unknown get_node view: {other}")),
            };
            let payload = omit_keys_and_undefined(&rest, &["view"]);
            action_core_dispatch(script, g, &tools_list, "get_node", old_tool, payload)
        }
        "get_code" => {
            let format = get_str(&rest, "format").unwrap_or_default();
            let old_tool = match format.as_str() {
                "jsx" => "get_jsx",
                "css" => "get_css",
                other => return ToolCallReply::err(format!("Unknown get_code format: {other}")),
            };
            let payload = omit_keys_and_undefined(&rest, &["format"]);
            action_core_dispatch(script, g, &tools_list, "get_code", old_tool, payload)
        }
        "selection" => {
            let action = get_str(&rest, "action").unwrap_or_default();
            let old_tool = match action.as_str() {
                "get" => "get_selection",
                "set" => "select_nodes",
                other => return ToolCallReply::err(format!("Unknown selection action: {other}")),
            };
            let payload = omit_keys_and_undefined(&rest, &["action"]);
            action_core_dispatch(script, g, &tools_list, "selection", old_tool, payload)
        }
        "page" => {
            let action = get_str(&rest, "action").unwrap_or_default();
            let old_tool = match action.as_str() {
                "list" => "list_pages",
                "create" => "create_page",
                "switch" => "switch_page",
                "bounds" => "page_bounds",
                other => return ToolCallReply::err(format!("Unknown page action: {other}")),
            };
            let payload = omit_keys_and_undefined(&rest, &["action"]);
            action_core_dispatch(script, g, &tools_list, "page", old_tool, payload)
        }
        "combine" => {
            let op_name = get_str(&rest, "op").unwrap_or_default();
            let old_tool = match op_name.as_str() {
                "union" => "boolean_union",
                "subtract" => "boolean_subtract",
                "intersect" => "boolean_intersect",
                "exclude" => "boolean_exclude",
                "flatten" => "flatten_nodes",
                other => return ToolCallReply::err(format!("Unknown combine op: {other}")),
            };
            let payload = omit_keys_and_undefined(&rest, &["op"]);
            action_core_dispatch(script, g, &tools_list, "combine", old_tool, payload)
        }
        "component" => {
            let action = get_str(&rest, "action").unwrap_or_default();
            let old_tool = match action.as_str() {
                "create" => "node_to_component",
                "instance" => "create_instance",
                other => return ToolCallReply::err(format!("Unknown component action: {other}")),
            };
            let payload = omit_keys_and_undefined(&rest, &["action"]);
            action_core_dispatch(script, g, &tools_list, "component", old_tool, payload)
        }
        "analyze" => {
            let kind = get_str(&rest, "kind").unwrap_or_default();
            let old_tool = match kind.as_str() {
                "colors" => "analyze_colors",
                "typography" => "analyze_typography",
                other => return ToolCallReply::err(format!("Unknown analyze kind: {other}")),
            };
            let payload = omit_keys_and_undefined(&rest, &["kind"]);
            action_core_dispatch(script, g, &tools_list, "analyze", old_tool, payload)
        }
        "lint" => {
            let fix = matches!(get_entry(&rest, "fix"), Some(JsValue::Bool(true)));
            let old_tool = if fix { "lint_fix" } else { "lint" };
            let payload = omit_keys_and_undefined(&rest, &["fix"]);
            action_core_dispatch(script, g, &tools_list, "lint", old_tool, payload)
        }
        "viewport" => {
            let action = get_str(&rest, "action").unwrap_or_default();
            let old_tool = match action.as_str() {
                "zoom_to_fit" => "viewport_zoom_to_fit",
                other => return ToolCallReply::err(format!("Unknown viewport action: {other}")),
            };
            let payload = omit_keys_and_undefined(&rest, &["action"]);
            action_core_dispatch(script, g, &tools_list, "viewport", old_tool, payload)
        }
        "tokens" => {
            let action = get_str(&rest, "action").unwrap_or_default();
            let old_tool = match action.as_str() {
                "sync" => "sync_tokens",
                other => return ToolCallReply::err(format!("Unknown tokens action: {other}")),
            };
            let payload = omit_keys_and_undefined(&rest, &["action"]);
            action_core_dispatch(script, g, &tools_list, "tokens", old_tool, payload)
        }
        "variables" => {
            let action = get_str(&rest, "action").unwrap_or_default();
            let old_tool = match action.as_str() {
                "list" => "list_variables",
                "create" => "create_variable",
                "set" => "set_variable",
                "bind" => "bind_variable",
                "list_collections" => "list_collections",
                "create_collection" => "create_collection",
                other => return ToolCallReply::err(format!("Unknown variables action: {other}")),
            };
            let payload = omit_keys_and_undefined(&rest, &["action"]);
            action_core_dispatch(script, g, &tools_list, "variables", old_tool, payload)
        }
        _ => ToolCallReply::err(format!("Unported: {tool_name}")),
    }
}

fn split_automation_target(val: &JsValue) -> JsValue {
    omit_keys_and_undefined(val, &["document_id", "page_id"])
}

fn omit_keys_and_undefined(val: &JsValue, exclude: &[&str]) -> JsValue {
    let JsValue::Object(obj) = val else {
        return JsValue::Object(JsObject::new());
    };
    let mut out = JsObject::new();
    for (k, v) in obj.iter() {
        if matches!(v, JsValue::Undefined) {
            continue;
        }
        let key_str = String::from_utf16_lossy(k);
        if exclude.contains(&key_str.as_str()) {
            continue;
        }
        out.insert(k, v.clone());
    }
    JsValue::Object(out)
}

fn get_entry<'a>(val: &'a JsValue, key: &str) -> Option<&'a JsValue> {
    let JsValue::Object(obj) = val else {
        return None;
    };
    obj.get(key).filter(|v| !matches!(v, JsValue::Undefined))
}

fn get_str(val: &JsValue, key: &str) -> Option<String> {
    match get_entry(val, key)? {
        JsValue::String(u) => Some(String::from_utf16_lossy(u)),
        _ => None,
    }
}

fn action_core_dispatch(
    script: &mut Script,
    g: &mut Graph,
    tools_list: &[core_editor::e10::table::Tool],
    consolidated_name: &str,
    old_tool_name: &str,
    payload: JsValue,
) -> ToolCallReply {
    let Some(idx) = find_core_tool(tools_list, old_tool_name) else {
        return ToolCallReply::err(format!("Unported: {old_tool_name}"));
    };
    let validated = match validate_args(consolidated_name, &tools_list[idx].input, payload) {
        Ok(v) => v,
        Err(msg) => return ToolCallReply::err(msg),
    };
    execute_core_step(script, g, old_tool_name, &validated)
}

/// A tool result through the post-steps every `editDocument` call gets: drain the pending layout,
/// then the component sync. `error` results become tool errors as `execute_core_step` does.
fn tool_reply(
    script: &mut Script,
    g: &mut Graph,
    result: core_editor::R<core_editor::e8::value::V>,
) -> ToolCallReply {
    match result {
        Ok(v) => {
            let _ = run_op(script, g, "flushComponentSync", &[]);
            flush_component_sync_from_events(script, g);
            match v_to_json(&v) {
                Ok(json_val) => {
                    if let Some(err_str) = json_val.get("error").and_then(Value::as_str) {
                        return ToolCallReply::err(err_str.to_owned());
                    }
                    ToolCallReply::ok(json_val)
                }
                Err(message) => ToolCallReply::err(message),
            }
        }
        Err(err) => {
            if err.starts_with("Unported") {
                return ToolCallReply::err(err);
            }
            let cleaned = err.strip_prefix("Error: ").unwrap_or(&err);
            ToolCallReply::err(cleaned.to_owned())
        }
    }
}

/// `design_memory` (`tools/design-memory`): get, check or record, as the TS tools do
/// (`describeDesignMemory`, `checkDesignValues`, `recordDesignDecision`).
fn run_design_memory(g: &mut Graph, args: &serde_json::Map<String, Value>) -> ToolCallReply {
    let action = args
        .get("action")
        .and_then(Value::as_str)
        .unwrap_or_default();
    if action == "record" && args.get("text").and_then(Value::as_str).is_none() {
        return ToolCallReply::err(
            "Invalid arguments for design_memory:\n× Missing required argument \"text\"\n  → at text",
        );
    }
    match action {
        "get" => match core_editor::e7::describe_design_memory(g, 64) {
            Ok(value) => {
                let mut out = Map::new();
                out.insert("design_memory".to_owned(), js_value_to_json(&value));
                ToolCallReply::ok(Value::Object(out))
            }
            Err(error) => ToolCallReply::err(error),
        },
        "check" if g.read_design_memory().is_none() => ToolCallReply::err(
            "This document has no design memory; the person creates one in the Design panel with nothing selected.",
        ),
        "check" => {
            let mut proposal = Map::new();
            for (from, to) in [
                ("colors", "colors"),
                ("fonts", "fonts"),
                ("font_sizes", "fontSizes"),
                ("spacing", "spacing"),
                ("radius", "radius"),
            ] {
                if let Some(value @ Value::Array(_)) = args.get(from) {
                    proposal.insert(to.to_owned(), value.clone());
                }
            }
            let proposal = json_value_to_js(&Value::Object(proposal));
            match core_editor::e7::design_memory_check(g, &proposal) {
                Ok(value) => {
                    let mut out = Map::new();
                    out.insert("verdicts".to_owned(), js_value_to_json(&value));
                    ToolCallReply::ok(Value::Object(out))
                }
                Err(error) => ToolCallReply::err(error),
            }
        }
        "record" => {
            let text = args.get("text").and_then(Value::as_str).unwrap_or_default();
            let example = args.get("example_node_id").and_then(Value::as_str);
            match record_design_decision(g, text, example) {
                Ok((decisions, examples)) => {
                    let mut out = Map::new();
                    out.insert("decisions".to_owned(), Value::from(decisions));
                    out.insert("examples".to_owned(), Value::from(examples));
                    ToolCallReply::ok(Value::Object(out))
                }
                Err(error) => ToolCallReply::err(error),
            }
        }
        other => ToolCallReply::err(format!("Unported: design_memory {other} (slice E7)")),
    }
}

/// `recordDesignDecision` (`pairdraw-api/design-memory.ts`): a decision, and an optional layer
/// pinned as an example, written into the document's design memory (`addDesignDecision`,
/// `pinDesignExample`, `writeDesignMemory`; the decision id comes from `randomHex(8)`).
fn record_design_decision(
    g: &mut Graph,
    text: &str,
    example: Option<&str>,
) -> Result<(usize, usize), String> {
    let no_memory = "This document has no design memory; the person creates one in the Design panel with nothing selected.";
    let Some(memory) = g.read_design_memory() else {
        return Err(no_memory.to_owned());
    };
    let counted = |memory: &JsValue| -> (usize, usize) {
        let list = |field: &str| match memory {
            JsValue::Object(object) => match object.get(field) {
                Some(JsValue::Array(items)) => items.len(),
                _ => 0,
            },
            _ => 0,
        };
        (list("decisions"), list("examples"))
    };
    let (decisions_before, _) = counted(&memory);
    let id = decision_id();
    let mut memory = scene_graph::scene::extra::add_design_decision(&memory, text, "agent", &id);
    let (decisions, examples_before) = counted(&memory);
    if decisions == decisions_before {
        return Err(if text.trim().is_empty() {
            "A decision needs text.".to_owned()
        } else {
            "The design memory holds as many decisions as it can; ask the person to remove some."
                .to_owned()
        });
    }
    if let Some(example) = example {
        // `nodeOf(graph, example).id`: an unknown layer fails before anything is written.
        if g.node(&JsString::from(example)).is_none() {
            return Err(format!("No node {example}"));
        }
        memory = scene_graph::scene::extra::pin_design_example(&memory, example);
        let (_, examples) = counted(&memory);
        if examples == examples_before {
            return Err(
                "The design memory holds as many examples as it can; ask the person to unpin some."
                    .to_owned(),
            );
        }
    }
    let (decisions, examples) = counted(&memory);
    g.write_design_memory(Some(&memory))
        .map_err(|error| format!("{error:?}"))?;
    Ok((decisions, examples))
}

/// `randomHex(8)` (`random.ts`): eight entropy bytes, each hex.
fn decision_id() -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_nanos() as u64);
    let mut state = nanos
        ^ COUNTER
            .fetch_add(1, Ordering::Relaxed)
            .wrapping_mul(0x9E37_79B9_7F4A_7C15);
    let mut bytes = [0u8; 8];
    for slot in &mut bytes {
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        *slot = (state >> 33) as u8;
    }
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// A component property's name by id, from the owner's definitions.
fn property_name(
    owner: &scene_graph::types::SceneNode,
    property_id: Option<&JsValue>,
) -> Option<String> {
    let id = match property_id {
        Some(JsValue::String(units)) => String::from_utf16_lossy(units),
        _ => return None,
    };
    owner
        .component_property_definitions
        .value()
        .and_then(|definitions| {
            definitions.iter().find_map(|definition| {
                (String::from_utf16_lossy(&definition.id.0) == id)
                    .then(|| String::from_utf16_lossy(&definition.name.0))
            })
        })
}

fn get_entry_js<'a>(value: &'a JsValue, key: &str) -> Option<&'a JsValue> {
    match value {
        JsValue::Object(object) => object
            .iter()
            .find_map(|(k, v)| (String::from_utf16_lossy(k) == key).then_some(v)),
        _ => None,
    }
}

fn object_entries(value: Option<&JsValue>) -> Vec<(String, &JsValue)> {
    match value {
        Some(JsValue::Object(object)) => object
            .iter()
            .map(|(k, v)| (String::from_utf16_lossy(k), v))
            .collect(),
        _ => Vec::new(),
    }
}

/// `behaviourToSpec(graph, owner, behaviour)` (`scene-graph/src/behaviours/spec.ts:233`): the
/// stored behaviour with properties by name, which is what the handle's JSON carries.
fn behaviour_to_spec(owner: &scene_graph::types::SceneNode, behaviour: &JsValue) -> Value {
    let mut out = Map::new();
    if let Some(kind) = get_entry_js(behaviour, "kind") {
        out.insert("kind".to_owned(), js_value_to_json(kind));
    }
    let mut values = Map::new();
    for (value_id, binding) in object_entries(get_entry_js(behaviour, "booleans")) {
        let Some(name) = property_name(owner, get_entry_js(binding, "propertyId")) else {
            continue;
        };
        let on = get_entry_js(binding, "on");
        let off = get_entry_js(binding, "off");
        if on.is_some() || off.is_some() {
            let mut entry = Map::new();
            entry.insert("property".to_owned(), Value::String(name));
            if let Some(on) = on {
                entry.insert("on".to_owned(), js_value_to_json(on));
            }
            if let Some(off) = off {
                entry.insert("off".to_owned(), js_value_to_json(off));
            }
            values.insert(value_id, Value::Object(entry));
        } else {
            values.insert(value_id, Value::String(name));
        }
    }
    for (value_id, binding) in object_entries(get_entry_js(behaviour, "texts")) {
        if let Some(name) = property_name(owner, get_entry_js(binding, "propertyId")) {
            values.insert(value_id, Value::String(name));
        }
    }
    if !values.is_empty() {
        out.insert("values".to_owned(), Value::Object(values));
    }
    let numbers = object_entries(get_entry_js(behaviour, "numbers"));
    if !numbers.is_empty() {
        let mut entries = Map::new();
        for (id, setting) in numbers {
            entries.insert(id, js_value_to_json(setting));
        }
        out.insert("numbers".to_owned(), Value::Object(entries));
    }
    let mut parts = Map::new();
    for (part_id, property_id) in object_entries(get_entry_js(behaviour, "parts")) {
        if let Some(name) = property_name(owner, Some(property_id)) {
            parts.insert(part_id, Value::String(name));
        }
    }
    if !parts.is_empty() {
        out.insert("parts".to_owned(), Value::Object(parts));
    }
    if let Some(states) = get_entry_js(behaviour, "states")
        && let Some(name) = property_name(owner, get_entry_js(states, "propertyId"))
    {
        let mut entry = Map::new();
        for (key, value) in object_entries(Some(states)) {
            if key != "propertyId" {
                entry.insert(key, js_value_to_json(value));
            }
        }
        entry.insert("property".to_owned(), Value::String(name));
        out.insert("states".to_owned(), Value::Object(entry));
    }
    Value::Object(out)
}

/// `getBehaviour(graph, ref)` (`pairdraw-api/behaviours.ts:150`): the owner's behaviour as
/// `{id, ...spec, missing}`.
fn run_get_behaviour(g: &Graph, rest: &JsValue) -> ToolCallReply {
    let Some(id) = get_str(rest, "id") else {
        return ToolCallReply::err("Missing id");
    };
    let key = scene_graph::types::JsString(id.encode_utf16().collect());
    let Some(node) = g.node(&key) else {
        return ToolCallReply::err(format!("Node \"{id}\" not found"));
    };
    let node_type = node.type_.value().cloned();
    let owner = match node_type {
        Some(scene_graph::types::NodeType::ComponentSet) => node.clone(),
        Some(scene_graph::types::NodeType::Component) => {
            let parent = node
                .parent_id
                .value()
                .cloned()
                .flatten()
                .and_then(|parent| g.node(&parent).cloned());
            match parent {
                Some(parent)
                    if matches!(
                        parent.type_.value(),
                        Some(scene_graph::types::NodeType::ComponentSet)
                    ) =>
                {
                    parent
                }
                _ => node.clone(),
            }
        }
        _ => {
            return ToolCallReply::err(format!(
                "{} is not a main component or component set",
                node.name
                    .value()
                    .map(|name| String::from_utf16_lossy(&name.0))
                    .unwrap_or_default()
            ));
        }
    };
    let owner_id = owner.id.value().cloned().unwrap_or_default();
    let Some(behaviour) = scene_graph::scene::behaviours::read_behaviour(&owner) else {
        return ToolCallReply::ok(Value::Null);
    };
    let Value::Object(spec) = behaviour_to_spec(&owner, &behaviour) else {
        return ToolCallReply::err("InvalidOp: unreadable behaviour");
    };
    let mut out = Map::new();
    out.insert(
        "id".to_owned(),
        Value::String(String::from_utf16_lossy(&owner_id.0)),
    );
    out.extend(spec);
    let missing = g.missing_bindings(&owner, &behaviour);
    out.insert(
        "missing".to_owned(),
        Value::Array(
            missing
                .into_iter()
                .map(|id| Value::String(id.to_owned()))
                .collect(),
        ),
    );
    ToolCallReply::ok(Value::Object(out))
}

/// `listAutomationDocuments` (`src/app/automation/bridge/target.ts`) for the one tab the host
/// replays: it is the active tab, it opened from bytes so it names no file path, and its id and
/// name are the session's normalised identity (`session_target`).
fn list_documents(script: &mut Script, g: &Graph) -> ToolCallReply {
    let utf16 = |text: &JsString| String::from_utf16_lossy(&text.0);
    let page_name = |id: &JsString| {
        g.node(id)
            .and_then(|node| node.name.value().map(utf16))
            .unwrap_or_default()
    };
    let current_page_id =
        core_editor::driver::with_editor(script, |editor| Ok(editor.state.current_page_id.clone()))
            .unwrap_or_default();
    let pages: Vec<Value> = g
        .get_pages(false)
        .iter()
        .map(|id| {
            let mut page = Map::new();
            page.insert("id".to_owned(), Value::String(utf16(id)));
            page.insert("name".to_owned(), Value::String(page_name(id)));
            Value::Object(page)
        })
        .collect();
    let target = session_target();
    let mut document = Map::new();
    document.insert("id".to_owned(), target["documentId"].clone());
    document.insert("name".to_owned(), target["documentName"].clone());
    document.insert("active".to_owned(), Value::Bool(true));
    document.insert(
        "current_page_id".to_owned(),
        Value::String(utf16(&current_page_id)),
    );
    document.insert(
        "current_page_name".to_owned(),
        Value::String(page_name(&current_page_id)),
    );
    document.insert("pages".to_owned(), Value::Array(pages));
    let mut out = Map::new();
    out.insert(
        "documents".to_owned(),
        Value::Array(vec![Value::Object(document)]),
    );
    ToolCallReply::ok(Value::Object(out))
}

/// `figma.currentPage`: the editor's page, which a page switch changes.
fn current_page(script: &mut Script, g: &Graph) -> Option<JsString> {
    core_editor::driver::with_editor(script, |editor| Ok(editor.state.current_page_id.clone()))
        .ok()
        .filter(|id| !id.0.is_empty() && g.node(id).is_some())
}

/// `figma[node][prop]` through E8's getter, as a JSON value.
fn figma_node_get(script: &mut Script, g: &mut Graph, node: &str, prop: &str) -> Option<Value> {
    let op: Vec<(Vec<u16>, js_json::Json)> = vec![
        (
            "node".encode_utf16().collect(),
            js_json::Json::Str(node.encode_utf16().collect()),
        ),
        (
            "prop".encode_utf16().collect(),
            js_json::Json::Str(prop.encode_utf16().collect()),
        ),
    ];
    let raw = run_op(script, g, "figmaGet", &op)?.ok()?;
    serde_json::from_str::<Value>(&raw).ok()
}

/// `render`: `resolveRenderPlacement` -> `prepareSlotInsertion` -> the QuickJS design-JSX tree ->
/// `render_roots` with layout deferred -> `finishRenderPlacement` (order, replacement, layout).
fn run_render(script: &mut Script, g: &mut Graph, args: &Map<String, Value>) -> ToolCallReply {
    flush_pending_layout_events(script, g);
    let jsx = args.get("jsx").and_then(Value::as_str).unwrap_or_default();
    let replace_id = args
        .get("replace_id")
        .and_then(Value::as_str)
        .map(|id| JsString(id.encode_utf16().collect()));
    let replacement = match &replace_id {
        Some(id) => match g.node(id) {
            Some(node) => Some(node.clone()),
            None => return ToolCallReply::err("Render replacement target does not exist"),
        },
        None => None,
    };
    if replacement.is_some()
        && replacement
            .as_ref()
            .and_then(|node| node.parent_id.value().cloned().flatten())
            .is_none()
    {
        return ToolCallReply::err("Render replacement target does not exist");
    }
    let request_parent = args
        .get("parent_id")
        .and_then(Value::as_str)
        .map(|id| JsString(id.encode_utf16().collect()));
    let parent = replacement
        .as_ref()
        .and_then(|node| node.parent_id.value().cloned().flatten())
        .or(request_parent)
        .or_else(|| current_page(script, g));
    let Some(parent) = parent else {
        return ToolCallReply::err("Render parent does not belong to a page");
    };
    let Some(parent_node) = g.node(&parent) else {
        return ToolCallReply::err("Render parent does not belong to a page");
    };
    let is_canvas = parent_node.type_.value().map(|t| t.as_str()) == Some("CANVAS");
    if !is_canvas && find_page_id(g, &parent).is_none() {
        return ToolCallReply::err("Render parent does not belong to a page");
    }
    let insert_index = match &replacement {
        Some(node) => {
            let id = node.id.value();
            parent_node
                .child_ids
                .value()
                .and_then(|ids| ids.iter().position(|child| Some(child) == id))
                .map(|index| index as f64)
        }
        None => args.get("insert_index").and_then(args_number),
    };
    if let Some(index) = insert_index
        && (index < 0.0 || index.fract() != 0.0)
    {
        return ToolCallReply::err("Render insertion index must be a non-negative integer");
    }
    let x = match args.get("x").and_then(args_number) {
        Some(x) => Some(x),
        None => replacement
            .as_ref()
            .and_then(|node| node.x.value().copied()),
    };
    let y = match args.get("y").and_then(args_number) {
        Some(y) => Some(y),
        None => replacement
            .as_ref()
            .and_then(|node| node.y.value().copied()),
    };
    if let Err(error) = g.assert_child_placement(&parent, "render") {
        return ToolCallReply::err(strip_error(&error));
    }
    let reply: Result<String, String> = JSX_SANDBOX.with(|cell| {
        let mut slot = cell.borrow_mut();
        if slot.is_none() {
            match js_sandbox::Sandbox::new(js_sandbox::Limits::default()) {
                Ok(sandbox) => *slot = Some(sandbox),
                Err(error) => return Err(error.to_string()),
            }
        }
        match slot.as_ref() {
            Some(sandbox) => sandbox
                .render_design_jsx(jsx, None, Some(std::time::Duration::from_secs(60)))
                .map_err(|error| error.to_string()),
            None => Err("sandbox did not start".to_owned()),
        }
    });
    let reply = match reply {
        Ok(reply) => reply,
        Err(error) => return ToolCallReply::err(error),
    };
    let Some(parsed) = js_json::parse(&reply.encode_utf16().collect::<Vec<_>>()) else {
        return ToolCallReply::err("invalid engine reply");
    };
    if let Some(error) = parsed.get("error").and_then(|value| match value {
        js_json::Json::Str(units) => Some(String::from_utf16_lossy(units)),
        _ => None,
    }) {
        return ToolCallReply::err(error);
    }
    let Some(tree) = parsed
        .get("ok")
        .and_then(|ok| ok.get("tree"))
        .and_then(tree_from_json)
    else {
        return ToolCallReply::err("invalid engine reply");
    };
    let options = RenderOptions {
        parent_id: Some(parent.clone()),
        x,
        y,
        positions: Vec::new(),
        defer_layout: true,
        property_seed: None,
        property_counter: None,
    };
    let results = match render_roots(&RenderArtworkHost, g, &tree, &options) {
        Ok(results) => results,
        Err(error) => return ToolCallReply::err(strip_error(&error)),
    };
    if let Some(index) = insert_index {
        for (offset, result) in results.iter().enumerate() {
            let id = JsString(result.id.encode_utf16().collect());
            if let Err(error) = g.insert_child_at(&id, &parent, index + offset as f64) {
                return ToolCallReply::err(strip_error(&error));
            }
        }
    }
    if let Some(replace) = &replace_id {
        let _ = g.delete_node(replace);
    }
    let ids: Vec<JsString> = results
        .iter()
        .map(|result| JsString(result.id.encode_utf16().collect()))
        .collect();
    let created_ids: Vec<JsString> = {
        let mut found = ids.clone();
        for root in &ids {
            for (id, _) in g.flatten_tree(Some(root), 0.0) {
                if !found.contains(&id) {
                    found.push(id);
                }
            }
        }
        found
    };
    // `editDocument`: load the fonts the rendered text needs (web faces and icons included)
    // before layout, as TS resolves the faces before the pending layout flush.
    let text_ids = text_ids_under(g, &ids);
    if !text_ids.is_empty() {
        let font_host = match core_font_host::process_host() {
            Ok(host) => host,
            Err(error) => return ToolCallReply::err(error),
        };
        if let Err(error) = font_host
            .borrow_mut()
            .resolve_graph_fonts(g, &text_ids, "", false)
        {
            return ToolCallReply::err(error);
        }
        if let Err(error) = sync_session_fonts(script) {
            return ToolCallReply::err(error);
        }
    }
    if let Err(error) = core_editor::e9::layout_authored_nodes(g, &ids) {
        return ToolCallReply::err(strip_error(&error));
    }
    // `editDocument`'s post-step sizes auto-resizing text in the resolved faces; its writes record
    // pending layout, so lay out the ancestors and connectors the resized text moved.
    if !text_ids.is_empty() {
        for id in &text_ids {
            let _ = core_editor::e6::size_auto_resizing_text(g, id, false);
        }
        let mut changed = created_ids.clone();
        for id in &text_ids {
            if !changed.contains(id) {
                changed.push(id.clone());
            }
        }
        if let Err(error) = core_editor::e9::layout_for_impact(g, &changed, &created_ids) {
            return ToolCallReply::err(strip_error(&error));
        }
    }
    let Some(first) = results.first() else {
        return ToolCallReply::err("JSX must return a Figma element (Frame, Text, etc)");
    };
    let mut out = Map::new();
    out.insert("id".to_owned(), Value::String(first.id.clone()));
    out.insert("name".to_owned(), Value::String(first.name.clone()));
    out.insert("type".to_owned(), Value::String(first.node_type.clone()));
    out.insert(
        "children".to_owned(),
        Value::Array(
            first
                .child_ids
                .iter()
                .map(|id| Value::String(id.clone()))
                .collect(),
        ),
    );
    if !first.warnings.is_empty() {
        out.insert(
            "warnings".to_owned(),
            Value::Array(
                first
                    .warnings
                    .iter()
                    .map(|warning| Value::String(warning.clone()))
                    .collect(),
            ),
        );
    }
    if results.len() > 1 {
        out.insert(
            "siblings".to_owned(),
            Value::Array(
                results[1..]
                    .iter()
                    .map(|result| {
                        let mut sibling = Map::new();
                        sibling.insert("id".to_owned(), Value::String(result.id.clone()));
                        sibling.insert("name".to_owned(), Value::String(result.name.clone()));
                        sibling.insert("type".to_owned(), Value::String(result.node_type.clone()));
                        Value::Object(sibling)
                    })
                    .collect(),
            ),
        );
    }
    ToolCallReply::ok(Value::Object(out))
}

/// `import` with format `svg`: E9's `svgImport` creates the layers; the reply is the created
/// `import` with format `svg`: E9's `svgImport` creates the layers; the reply is the created
/// root's `{ id, name, type }`. The code format goes through `run_import_code` (HTML/JSX to
/// layers).
/// The ids an export argument names, in order.
fn export_ids(args: &Map<String, Value>, key: &str) -> Vec<JsString> {
    args.get(key)
        .and_then(Value::as_array)
        .map(|ids| {
            ids.iter()
                .filter_map(Value::as_str)
                .map(|id| JsString(id.encode_utf16().collect()))
                .collect()
        })
        .unwrap_or_default()
}

/// `figma.currentPage`: the editor's page, with the first page as the graph's own fallback.
fn export_page(script: &mut Script, g: &Graph) -> Option<JsString> {
    current_page(script, g)
}

/// The page's top-level ids, slices included (`figma.currentPage.children`).
fn page_child_ids(g: &Graph, page: &JsString) -> Vec<JsString> {
    g.node(page)
        .and_then(|node| node.child_ids.value().cloned())
        .unwrap_or_default()
}

/// `export` (`shim.ts` `export` family) with `format: "svg"`: `export_svg`'s body.
fn run_export_svg(script: &mut Script, g: &mut Graph, args: &Map<String, Value>) -> ToolCallReply {
    let format = args.get("format").and_then(Value::as_str).unwrap_or("svg");
    if format != "svg" {
        return run_export_pdf(script, g, args);
    }
    run_edit_scope(script, g, |script, g| {
        let Some(page) = export_page(script, g) else {
            return ToolCallReply::err("No visible nodes to export");
        };
        let mut ids = export_ids(args, "ids");
        if ids.is_empty() {
            ids = page_child_ids(g, &page);
        }
        if ids.is_empty() {
            return ToolCallReply::err("No visible nodes to export");
        }
        let color_space = if String::from_utf16_lossy(&g.document_color_space.0) == "display-p3" {
            core_svg_export::RenderColorSpace::DisplayP3
        } else {
            core_svg_export::RenderColorSpace::Srgb
        };
        let options = core_svg_export::SvgExportOptions {
            color_space,
            ..Default::default()
        };
        let host = match core_font_host::process_host() {
            Ok(host) => host,
            Err(error) => return ToolCallReply::err(error),
        };
        if let Err(error) = core_export::resolve_svg_fonts(&mut host.borrow_mut(), g, &page, &ids) {
            return ToolCallReply::err(error);
        }
        let _ = sync_session_fonts(script);
        let snapshot = match host.borrow_mut().snapshot_faces() {
            Ok(faces) => faces,
            Err(error) => return ToolCallReply::err(error),
        };
        let host = core_font_host::FontHost::from_faces(snapshot);
        match core_svg_layout::render_nodes_to_laid_out_svg(g, &page, &ids, &options, &host) {
            Ok(Some(svg)) => {
                let mut out = Map::new();
                out.insert("svg".to_owned(), Value::String(svg));
                ToolCallReply::ok(Value::Object(out))
            }
            Ok(None) => ToolCallReply::err("No visible nodes to export"),
            Err(error) => ToolCallReply::err(error),
        }
    })
}

/// `export` (`shim.ts` `export` family) with `format: "pdf"`: `exportPDFDocument`'s pipeline —
/// plan, page SVG, then jsPDF and svg2pdf.js in the sandbox (ADR-045). The clock, the timezone
/// offset and the random sequence are the ones `rust/parity/mcp/record.ts` pinned, so the
/// recorded PDFs replay byte for byte.
fn run_export_pdf(script: &mut Script, g: &mut Graph, args: &Map<String, Value>) -> ToolCallReply {
    let embed_fonts = args
        .get("embed_fonts")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    run_edit_scope(script, g, |script, g| {
        let Some(page) = export_page(script, g) else {
            return ToolCallReply::err("No visible nodes to export");
        };
        let mode = match args.get("mode").and_then(Value::as_str).unwrap_or("single") {
            "frames" => core_pdf_export::PdfMode::Frames,
            "pages" => core_pdf_export::PdfMode::Pages,
            _ => core_pdf_export::PdfMode::Single,
        };
        let ids = export_ids(args, "ids");
        let page_ids = export_ids(args, "page_ids");
        let input = core_pdf_export::PdfPlanInput {
            mode,
            ids: (!ids.is_empty()).then_some(ids),
            page_ids: (!page_ids.is_empty()).then_some(page_ids),
            current_page_id: page,
        };
        let specs = match core_pdf_export::plan_pdf_pages(g, &input) {
            Ok(specs) => specs,
            Err(error) => return ToolCallReply::err(error.0),
        };
        let shared_host = match core_font_host::process_host() {
            Ok(host) => host,
            Err(error) => return ToolCallReply::err(error),
        };
        let mut host_guard = shared_host.borrow_mut();
        let host = &mut *host_guard;
        let color_space = if String::from_utf16_lossy(&g.document_color_space.0) == "display-p3" {
            core_svg_export::RenderColorSpace::DisplayP3
        } else {
            core_svg_export::RenderColorSpace::Srgb
        };
        let options = core_pdf_export::PdfExportOptions {
            clock_millis: Some(1_796_947_200_000),
            utc_offset_minutes: Some(540),
            random_seed: Some(0x1234_5678),
            ..core_pdf_export::PdfExportOptions::default()
        };
        let result = match core_pdf_export::export_pdf_document(
            g,
            &specs,
            host,
            color_space,
            embed_fonts,
            None,
            &options,
        ) {
            Ok(Some(result)) => result,
            Ok(None) => return ToolCallReply::err("No visible nodes to export"),
            Err(error) => return ToolCallReply::err(error),
        };
        if result.data.is_empty() {
            return ToolCallReply::err("No visible nodes to export");
        }
        let mut out = Map::new();
        out.insert(
            "mimeType".to_owned(),
            Value::String("application/pdf".to_owned()),
        );
        out.insert(
            "base64".to_owned(),
            Value::String(base64::engine::general_purpose::STANDARD.encode(&result.data)),
        );
        out.insert(
            "byteLength".to_owned(),
            Value::Number(serde_json::Number::from(result.data.len() as u64)),
        );
        out.insert(
            "pageCount".to_owned(),
            Value::Number(serde_json::Number::from(result.pages.len() as u64)),
        );
        let pages: Vec<Value> = result
            .pages
            .iter()
            .enumerate()
            .map(|(index, page)| {
                let mut entry = Map::new();
                entry.insert(
                    "page".to_owned(),
                    Value::Number(serde_json::Number::from(index as u64 + 1)),
                );
                if let Some(label) = &page.label {
                    entry.insert("name".to_owned(), Value::String(label.clone()));
                }
                entry.insert(
                    "width".to_owned(),
                    Value::Number(serde_json::Number::from(page.width.round() as i64)),
                );
                entry.insert(
                    "height".to_owned(),
                    Value::Number(serde_json::Number::from(page.height.round() as i64)),
                );
                Value::Object(entry)
            })
            .collect();
        out.insert("pages".to_owned(), Value::Array(pages));
        if let Some(fonts) = &result.fonts {
            let mut fonts_obj = Map::new();
            fonts_obj.insert(
                "embedded".to_owned(),
                Value::Array(
                    fonts
                        .embedded
                        .iter()
                        .map(|f| Value::String(f.clone()))
                        .collect(),
                ),
            );
            fonts_obj.insert(
                "fallback".to_owned(),
                Value::Array(
                    fonts
                        .fallback
                        .iter()
                        .map(|fb| {
                            let mut item = Map::new();
                            item.insert("face".to_owned(), Value::String(fb.face.clone()));
                            item.insert("reason".to_owned(), Value::String(fb.reason.clone()));
                            Value::Object(item)
                        })
                        .collect(),
                ),
            );
            out.insert("fonts".to_owned(), Value::Object(fonts_obj));
        }
        ToolCallReply::ok(Value::Object(out))
    })
}

/// `export_image` (`tools/vector/export.ts` `exportImage`): a raster of the layers at a bounded
/// scale, the reply the server turns into an image content block.
fn run_export_image(
    script: &mut Script,
    g: &mut Graph,
    args: &Map<String, Value>,
) -> ToolCallReply {
    let _ = sync_session_fonts(script);
    run_edit_scope(script, g, |script, g| {
        let Some(page) = export_page(script, g) else {
            return ToolCallReply::err("No visible nodes to export");
        };
        let mut ids = export_ids(args, "ids");
        if ids.is_empty() {
            ids = page_child_ids(g, &page)
                .into_iter()
                .filter(|id| {
                    g.node(id).and_then(|node| node.type_.value().copied())
                        != Some(scene_graph::types::NodeType::Slice)
                })
                .collect();
        }
        let format_name = args
            .get("format")
            .and_then(Value::as_str)
            .unwrap_or("PNG")
            .to_uppercase();
        let Some(format) = core_export::raster_format(&format_name) else {
            return ToolCallReply::err(format!("Unsupported image format: {format_name}"));
        };
        let scale = args.get("scale").and_then(args_number).unwrap_or(1.0);
        let max_edge = args.get("maxEdge").and_then(args_number).unwrap_or(1280.0);
        let quality = args
            .get("quality")
            .and_then(args_number)
            .map(|quality| quality as u32);
        let exported = core_export::export_image(g, &page, &ids, format, scale, max_edge, quality);
        match exported {
            Ok(image) => {
                let mime = match format {
                    core_export::RasterFormat::Png => "image/png",
                    core_export::RasterFormat::Jpg => "image/jpeg",
                    core_export::RasterFormat::Webp => "image/webp",
                };
                let mut out = Map::new();
                out.insert("mimeType".to_owned(), Value::String(mime.to_owned()));
                out.insert(
                    "base64".to_owned(),
                    Value::String(base64::engine::general_purpose::STANDARD.encode(&image.bytes)),
                );
                out.insert("byteLength".to_owned(), Value::from(image.bytes.len()));
                out.insert("width".to_owned(), Value::from(image.width));
                out.insert("height".to_owned(), Value::from(image.height));
                out.insert("scale".to_owned(), Value::from(image.scale));
                if let Some(quality) = quality.filter(|_| format != core_export::RasterFormat::Png)
                {
                    out.insert("quality".to_owned(), Value::from(u64::from(quality)));
                }
                ToolCallReply::ok(Value::Object(out))
            }
            Err(error) => ToolCallReply::err(error),
        }
    })
}

/// `diff` (`shim.ts` `diff` family) with `mode: "visual"`: `diff_visual`'s body.
fn run_diff_visual(script: &mut Script, g: &mut Graph, args: &Map<String, Value>) -> ToolCallReply {
    let _ = sync_session_fonts(script);
    run_edit_scope(script, g, |_script, g| {
        let Some(from) = args.get("from").and_then(Value::as_str) else {
            return ToolCallReply::err(
                "Invalid arguments for diff:\n× Missing required argument \"from\"\n  → at from",
            );
        };
        let Some(to) = args.get("to").and_then(Value::as_str) else {
            return ToolCallReply::err(
                "Invalid arguments for diff:\n× Missing required argument \"to\"\n  → at to",
            );
        };
        let from = JsString(from.encode_utf16().collect());
        let to = JsString(to.encode_utf16().collect());
        let scale = args.get("scale").and_then(args_number).unwrap_or(1.0);
        let max_edge = args.get("maxEdge").and_then(args_number).unwrap_or(1280.0);
        let threshold = args.get("threshold").and_then(args_number).unwrap_or(0.1);
        let diffed = core_export::visual_diff(g, &from, &to, scale, max_edge, threshold);
        match diffed {
            Ok(diff) => {
                let mut out = Map::new();
                out.insert("mimeType".to_owned(), Value::String("image/png".to_owned()));
                out.insert(
                    "base64".to_owned(),
                    Value::String(base64::engine::general_purpose::STANDARD.encode(&diff.png)),
                );
                out.insert("byteLength".to_owned(), Value::from(diff.png.len()));
                out.insert("width".to_owned(), Value::from(f64::from(diff.width)));
                out.insert("height".to_owned(), Value::from(f64::from(diff.height)));
                out.insert("scale".to_owned(), Value::from(diff.scale));
                out.insert(
                    "changedPixels".to_owned(),
                    Value::from(u64::from(diff.changed_pixels)),
                );
                out.insert(
                    "totalPixels".to_owned(),
                    Value::from(u64::from(diff.total_pixels)),
                );
                out.insert("changedRatio".to_owned(), Value::from(diff.changed_ratio));
                out.insert(
                    "changedBounds".to_owned(),
                    match diff.changed_bounds {
                        Some(bounds) => {
                            let mut value = Map::new();
                            value.insert("x".to_owned(), Value::from(bounds.x));
                            value.insert("y".to_owned(), Value::from(bounds.y));
                            value.insert("width".to_owned(), Value::from(bounds.width));
                            value.insert("height".to_owned(), Value::from(bounds.height));
                            Value::Object(value)
                        }
                        None => Value::Null,
                    },
                );
                out.insert("sizeChanged".to_owned(), Value::Bool(diff.size_changed));
                ToolCallReply::ok(Value::Object(out))
            }
            Err(error) => ToolCallReply::err(error),
        }
    })
}

fn run_import(
    script: &mut Script,
    g: &mut Graph,
    args: &serde_json::Map<String, Value>,
) -> ToolCallReply {
    let format = args
        .get("format")
        .and_then(Value::as_str)
        .unwrap_or_default();
    if format == "code" {
        return run_import_code(script, g, args);
    }
    if format != "svg" {
        return ToolCallReply::err(format!("Unported: import {format}"));
    }
    let source = args
        .get("source")
        .and_then(Value::as_str)
        .unwrap_or_default();
    flush_pending_layout_events(script, g);
    let mut op: Vec<(Vec<u16>, js_json::Json)> = vec![(
        "source".encode_utf16().collect(),
        js_json::Json::Str(source.encode_utf16().collect()),
    )];
    for (from, to) in [
        ("name", "name"),
        ("color", "defaultColor"),
        ("parent_id", "parentId"),
    ] {
        if let Some(text) = args.get(from).and_then(Value::as_str) {
            op.push((
                to.encode_utf16().collect(),
                js_json::Json::Str(text.encode_utf16().collect()),
            ));
        }
    }
    for key in ["x", "y"] {
        if let Some(number) = args.get(key).and_then(Value::as_f64) {
            op.push((key.encode_utf16().collect(), js_json::Json::Num(number)));
        }
    }
    let fonts = svg_import_fonts(script, source, args.get("color").and_then(Value::as_str));
    let font_host = match core_font_host::process_host() {
        Ok(host) => host,
        Err(error) => return ToolCallReply::err(error),
    };
    for font in &fonts {
        match font_host
            .borrow_mut()
            .load_font(&font.family, &font.style, "")
        {
            Ok(true) => {}
            Ok(false) => {
                return ToolCallReply::err(format!(
                    "The font \"{} {}\" could not be loaded",
                    font.family, font.style
                ));
            }
            Err(error) => return ToolCallReply::err(error),
        }
    }
    // `flush_pending_layout_events` emptied the earlier events before laying them out; the
    // layout writes it emitted are part of this edit's unfiltered impact.
    let events_start = 0;
    let result = run_op(script, g, "svgImport", &op);
    let Some(result) = result else {
        return ToolCallReply::err("Unported: svgImport");
    };
    match result {
        Ok(raw) => {
            if let Err(error) = finish_edit_document(script, g, events_start) {
                return ToolCallReply::err(error);
            }
            let created = serde_json::from_str::<Value>(&raw).unwrap_or(Value::Null);
            let Value::String(id) = created else {
                return ToolCallReply::err("No supported SVG elements found in the markup");
            };
            let name = figma_node_get(script, g, &id, "name").unwrap_or(Value::Null);
            let type_ = figma_node_get(script, g, &id, "type").unwrap_or(Value::Null);
            let mut out = Map::new();
            out.insert("id".to_owned(), Value::String(id));
            out.insert("name".to_owned(), name);
            out.insert("type".to_owned(), type_);
            ToolCallReply::ok(Value::Object(out))
        }
        Err(err) => {
            let cleaned = err.strip_prefix("Error: ").unwrap_or(&err);
            ToolCallReply::err(cleaned.to_owned())
        }
    }
}

/// The oracle's seeded `crypto.randomUUID` (`record.ts:104`): the transfer namespace, then
/// `00000000-0000-4000-8000-<counter>`.
fn next_oracle_uuid() -> String {
    ORACLE_UUIDS.with(|counter| {
        let next = counter.get() + 1;
        counter.set(next);
        format!("00000000-0000-4000-8000-{next:012x}")
    })
}

/// A node id or name as the replies print it.
fn text_of(text: &JsString) -> String {
    String::from_utf16_lossy(&text.0)
}

/// The reply's message for an engine error: the TS tool reports `error.message` without its
/// `Error: ` prefix.
fn strip_error(error: &str) -> String {
    error.strip_prefix("Error: ").unwrap_or(error).to_owned()
}

/// An `x`/`y` argument: a number, or a numeric string as the tool's number input accepts one.
fn args_number(value: &Value) -> Option<f64> {
    match value {
        Value::Number(number) => number.as_f64(),
        Value::String(text) => text.trim().parse().ok(),
        _ => None,
    }
}

/// `findPageId(graph, nodeId)`: the CANVAS ancestor, or the node itself when it is one.
fn find_page_id(g: &Graph, id: &JsString) -> Option<JsString> {
    let mut current = g.node(id);
    while let Some(node) = current {
        match node.parent_id.value().cloned().flatten() {
            Some(parent) => {
                let parent_node = g.node(&parent)?;
                if parent_node.type_.value().map(|t| t.as_str()) == Some("CANVAS") {
                    return Some(parent);
                }
                current = Some(parent_node);
            }
            None => {
                return (node.type_.value().map(|t| t.as_str()) == Some("CANVAS"))
                    .then(|| id.clone());
            }
        }
    }
    None
}

/// `spaceBesideContent(graph, parentId, size)` (`space.ts:129`): `findEmptySpace` to the right of
/// the parent's content with the default 100px gap.
fn space_beside_content(g: &Graph, parent: &JsString, width: f64, height: f64) -> (f64, f64) {
    let obstacles = g
        .node(parent)
        .and_then(|node| node.child_ids.value().cloned())
        .unwrap_or_default()
        .into_iter()
        .filter_map(|id| g.node(&id))
        .map(|node| g.axis_aligned_bounds_in_parent(&[node], parent))
        .collect::<Vec<_>>();
    let Some(anchor) =
        (!obstacles.is_empty()).then(|| scene_graph::scene::geometry::compute_bounds(&obstacles))
    else {
        return (0.0, 0.0);
    };
    let gap = 100.0;
    let start = anchor.x + anchor.width + gap;
    let mut candidates = vec![start];
    for obstacle in &obstacles {
        let edge = obstacle.x + obstacle.width + gap;
        if edge > start {
            candidates.push(edge);
        }
    }
    candidates.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    for offset in candidates {
        let overlaps = obstacles.iter().any(|obstacle| {
            offset < obstacle.x + obstacle.width + gap
                && offset + width + gap > obstacle.x
                && anchor.y < obstacle.y + obstacle.height + gap
                && anchor.y + height + gap > obstacle.y
        });
        if !overlaps {
            return (offset, anchor.y);
        }
    }
    (start, anchor.y)
}

/// One face `svgImportFonts` asks the import to load before creating layers.
struct SvgImportFont {
    family: String,
    style: String,
}

/// Adds a text run's face: `svgImportFonts` keys by family and `faceLoadKey` of weight and slant.
fn remember_svg_import_font(
    fonts: &mut Vec<SvgImportFont>,
    family: &str,
    weight: f64,
    italic: bool,
) {
    let face = core_font_host::FaceUse::of_text(family, None, weight, italic);
    if !fonts
        .iter()
        .any(|font| font.family == face.family && font.style == face.style)
    {
        fonts.push(SvgImportFont {
            family: face.family,
            style: face.style,
        });
    }
}

/// `svgImportFonts(data)` (`io/formats/svg/text/import.ts`): the faces the import's text runs draw
/// in, in first-use order. The op creates layers from the markup in one step, so run it on a
/// throwaway graph whose ids never touch the session counter, leaving the real graph untouched
/// until its faces load, as TS loads them before creating.
fn svg_import_fonts(
    script: &mut Script,
    source: &str,
    default_color: Option<&str>,
) -> Vec<SvgImportFont> {
    let next = std::cell::Cell::new(0u64);
    let ids: scene_graph::scene::IdGen = Rc::new(RefCell::new(move |_: &Graph| {
        let value = next.get();
        next.set(value + 1);
        format!("scan:{value}")
    }));
    let Ok(mut temp) = Graph::new(ids) else {
        return Vec::new();
    };
    let mut scan_op: Vec<(Vec<u16>, js_json::Json)> = vec![(
        "source".encode_utf16().collect(),
        js_json::Json::Str(source.encode_utf16().collect()),
    )];
    if let Some(color) = default_color {
        scan_op.push((
            "defaultColor".encode_utf16().collect(),
            js_json::Json::Str(color.encode_utf16().collect()),
        ));
    }
    let Some(Ok(raw)) = core_editor::e9::ops(script, &mut temp, "svgImport", &scan_op) else {
        return Vec::new();
    };
    let Some(root) = serde_json::from_str::<Value>(&raw)
        .ok()
        .and_then(|value| match value {
            Value::String(id) => Some(id),
            _ => None,
        })
    else {
        return Vec::new();
    };
    let mut fonts = Vec::new();
    let mut stack = vec![JsString(root.encode_utf16().collect())];
    while let Some(id) = stack.pop() {
        let Some(node) = temp.node(&id) else {
            continue;
        };
        if let Some(children) = node.child_ids.value() {
            stack.extend(children.iter().rev().cloned());
        }
        if node.type_.value().copied() != Some(scene_graph::types::NodeType::Text) {
            continue;
        }
        let base_family = node
            .font_family
            .value()
            .map(text_of)
            .filter(|family| !family.is_empty())
            .unwrap_or_else(|| "Inter".to_owned());
        let base_weight = node
            .font_weight
            .value()
            .copied()
            .filter(|weight| *weight != 0.0)
            .unwrap_or(400.0);
        let base_italic = node.italic.value().copied().unwrap_or(false);
        remember_svg_import_font(&mut fonts, &base_family, base_weight, base_italic);
        let mut runs = node.style_runs.value().cloned().unwrap_or_default();
        runs.sort_by(|left, right| {
            left.start
                .partial_cmp(&right.start)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        for run in runs {
            let family = run
                .style
                .font_family
                .value()
                .map(text_of)
                .filter(|family| !family.is_empty())
                .unwrap_or_else(|| base_family.clone());
            let weight = run
                .style
                .font_weight
                .value()
                .copied()
                .filter(|weight| *weight != 0.0)
                .unwrap_or(base_weight);
            let italic = run.style.italic.value().copied().unwrap_or(base_italic);
            remember_svg_import_font(&mut fonts, &family, weight, italic);
        }
    }
    fonts
}

/// The x or y a transfer patch already carries.
fn patch_number(patch: &scene_graph::types::NodePatch, name: &str) -> Option<f64> {
    match patch.field(name)? {
        NodeField::X(Slot::Value(value)) if name == "x" => Some(*value),
        NodeField::Y(Slot::Value(value)) if name == "y" => Some(*value),
        _ => None,
    }
}

/// `import` with format `code`: `readCodeDocument`'s layers placed as `placeGraphLayers` does
/// (`insertionParent` -> `prepareSlotInsertion` -> transfer -> layout), with the oracle's transfer
/// namespace. Token binding reports zero: the recorded documents hold no variables.
fn run_import_code(script: &mut Script, g: &mut Graph, args: &Map<String, Value>) -> ToolCallReply {
    flush_pending_layout_events(script, g);
    let source = args
        .get("source")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let language = args
        .get("language")
        .and_then(Value::as_str)
        .unwrap_or("auto");
    let tailwind = args
        .get("tailwind")
        .and_then(Value::as_bool)
        .unwrap_or(true);
    let css = args.get("css").and_then(Value::as_str);
    let parent = match args.get("parent_id").and_then(Value::as_str) {
        Some(id) => JsString(id.encode_utf16().collect()),
        None => match current_page(script, g) {
            Some(page) => page,
            None => return ToolCallReply::err("No page"),
        },
    };
    if let Err(error) = g.assert_child_placement(&parent, "import_code") {
        return ToolCallReply::err(strip_error(&error));
    }
    let Some(parent_node) = g.node(&parent) else {
        return ToolCallReply::err(format!("Parent \"{}\" not found", text_of(&parent)));
    };
    let is_canvas = parent_node.type_.value().map(|t| t.as_str()) == Some("CANVAS");
    if !is_canvas && find_page_id(g, &parent).is_none() {
        return ToolCallReply::err(format!("Parent \"{}\" not found", text_of(&parent)));
    }
    let tokens = tailwind
        .then(|| core_token_stylesheet::token_stylesheet_for(g, "tailwind", &[]).ok())
        .flatten();
    let ids: scene_graph::scene::IdGen =
        Rc::new(RefCell::new(|_: &Graph| pen::read::ids::generate_id()));
    let read = match dom_css_code_import::read_code_document(
        source,
        &dom_css_code_import::ReadCodeOptions {
            css,
            tokens_css: tokens.as_deref(),
            kind: (language != "auto").then_some(language),
            tailwind,
            page_name: None,
        },
        ids,
    ) {
        Ok(read) => read,
        Err(error) => return ToolCallReply::err(strip_error(&error)),
    };
    let mut report = read.report;
    let source_graph = read.graph;
    report.layers = dom_css_code_import::tokens::code_layer_count(&source_graph) as usize;
    let Some(page) = source_graph.get_pages(false).first().cloned() else {
        return ToolCallReply::err("The code draws no layers");
    };
    let roots: Vec<JsString> = source_graph
        .node(&page)
        .and_then(|node| node.child_ids.value().cloned())
        .unwrap_or_default()
        .into_iter()
        .filter(|id| source_graph.node(id).is_some())
        .collect();
    if roots.is_empty() {
        return ToolCallReply::err("The code draws no layers");
    }
    let nodes: Vec<&scene_graph::types::SceneNode> = roots
        .iter()
        .filter_map(|id| source_graph.node(id))
        .collect();
    let bounds = source_graph.axis_aligned_bounds_in_parent(&nodes, &page);
    let x = args.get("x").and_then(args_number);
    let y = args.get("y").and_then(args_number);
    let (x, y) = match (x, y) {
        (Some(x), Some(y)) => (x, y),
        _ => {
            let beside = space_beside_content(g, &parent, bounds.width, bounds.height);
            (x.unwrap_or(beside.0), y.unwrap_or(beside.1))
        }
    };
    let namespace = next_oracle_uuid();
    let mut plan = match scene_graph::scene::transfer::prepare_graph_transfer(
        &scene_graph::scene::transfer::GraphTransferInput {
            source: &source_graph,
            root_ids: &roots,
            dependency_page_ids: &[],
            target: g,
            parent_id: &parent,
            namespace: &namespace,
        },
    ) {
        Ok(plan) => plan,
        Err(error) => return ToolCallReply::err(strip_error(&error)),
    };
    let root_ids: HashSet<JsString> = plan.root_ids.iter().cloned().collect();
    for node in &mut plan.nodes {
        if !root_ids.contains(&node.id) {
            continue;
        }
        let old_x = patch_number(&node.props, "x").unwrap_or(0.0);
        let old_y = patch_number(&node.props, "y").unwrap_or(0.0);
        node.props
            .put(NodeField::X(Slot::Value(old_x - bounds.x + x)));
        node.props
            .put(NodeField::Y(Slot::Value(old_y - bounds.y + y)));
    }
    if let Err(error) = scene_graph::scene::transfer::apply_graph_transfer(g, &plan) {
        return ToolCallReply::err(strip_error(&error));
    }
    // The tool runs with the session's CanvasKit-equivalent measurer installed (openHeadlessFigma
    // installed it); `editDocument` then resolves the created text's faces and sizes it with it.
    flush_pending_layout_events(script, g);
    // `bindCodeTokens(codeLayerNodes(graph, ids), graph, report)`: the layers now hold the
    // document's own variable IDs.
    let layer_ids = dom_css_code_import::tokens::code_layer_nodes(g, &plan.root_ids);
    let mut tokens_report = dom_css_code_import::tokens::TokenBindingReport::default();
    dom_css_code_import::tokens::bind_code_tokens(g, &layer_ids, &mut tokens_report);
    report.tokens_bound = tokens_report.tokens_bound;
    report.tokens_ambiguous = tokens_report.tokens_ambiguous;
    if let Err(error) = core_editor::e9::layout_authored_nodes(g, &plan.root_ids) {
        return ToolCallReply::err(strip_error(&error));
    }
    let text_ids: Vec<JsString> = layer_ids
        .into_iter()
        .filter(|id| {
            g.node(id).and_then(|node| node.type_.value().copied())
                == Some(scene_graph::types::NodeType::Text)
        })
        .collect();
    if !text_ids.is_empty() {
        let font_host = match core_font_host::process_host() {
            Ok(host) => host,
            Err(error) => return ToolCallReply::err(error),
        };
        if let Err(error) = font_host
            .borrow_mut()
            .resolve_graph_fonts(g, &text_ids, "", false)
        {
            return ToolCallReply::err(error);
        }
        if let Err(error) = sync_session_fonts(script) {
            return ToolCallReply::err(error);
        }
        for id in &text_ids {
            let _ = core_editor::e6::size_auto_resizing_text(g, id, false);
        }
    }
    let mut ids_json = Vec::new();
    let mut layers = Vec::new();
    for id in &plan.root_ids {
        let Some(node) = g.node(id) else {
            continue;
        };
        let id_text = text_of(id);
        ids_json.push(Value::String(id_text.clone()));
        let mut layer = Map::new();
        layer.insert("id".to_owned(), Value::String(id_text));
        layer.insert(
            "name".to_owned(),
            Value::String(node.name.value().map(text_of).unwrap_or_default()),
        );
        layer.insert(
            "type".to_owned(),
            Value::String(
                node.type_
                    .value()
                    .map(|t| t.as_str().to_owned())
                    .unwrap_or_default(),
            ),
        );
        layers.push(Value::Object(layer));
    }
    let mut out = Map::new();
    out.insert("ids".to_owned(), Value::Array(ids_json));
    out.insert("layers".to_owned(), Value::Array(layers));
    out.insert("x".to_owned(), Value::from(x));
    out.insert("y".to_owned(), Value::from(y));
    out.insert("width".to_owned(), Value::from(bounds.width));
    out.insert("height".to_owned(), Value::from(bounds.height));
    out.insert("report".to_owned(), report.to_json());
    ToolCallReply::ok(Value::Object(out))
}

/// `set_image_fill`: implemented in E10 (`fill.rs`) but not in the registry, so the host calls it
/// directly. The MCP layer already validated the arguments against the manifest schema.
fn run_set_image_fill(
    script: &mut Script,
    g: &mut Graph,
    args: &serde_json::Map<String, Value>,
) -> ToolCallReply {
    flush_pending_layout_events(script, g);
    let value = JsValue::Object({
        let mut obj = JsObject::new();
        for (key, value) in args {
            obj.insert(key, json_value_to_js(value));
        }
        obj
    });
    let result =
        core_editor::e10::set_image_fill(&mut core_editor::e10::Host { script, g }, &value);
    tool_reply(script, g, result)
}

/// `editDocument`'s post-step (`shim.ts:392-410`): resolve the faces of the text nodes the edit
/// changed, size them with the installed measurer, then sync components.
fn finish_edit_document(
    script: &mut Script,
    g: &mut Graph,
    events_start: usize,
) -> Result<(), String> {
    let mut impact = scene_graph::scene::mutation_impact::SceneMutationImpact::new();
    LAYOUT_EVENTS.with(|cell| {
        if let Some(events) = cell.borrow().as_ref() {
            for (event, _flags) in events.borrow().iter().skip(events_start) {
                impact.record(event);
            }
        }
    });
    let text_ids: Vec<JsString> = impact
        .changed_node_ids
        .iter()
        .filter(|id| {
            g.node(id).and_then(|node| node.type_.value().copied())
                == Some(scene_graph::types::NodeType::Text)
        })
        .cloned()
        .collect();
    if text_ids.is_empty() {
        return Ok(());
    }
    let host = core_font_host::process_host()?;
    host.borrow_mut()
        .resolve_graph_fonts(g, &text_ids, "", false)?;
    sync_session_fonts(script)?;
    for id in &text_ids {
        let _ = core_editor::e6::size_auto_resizing_text(g, id, false);
    }
    Ok(())
}

/// Runs a tool the way `editDocument` wraps every core tool: flush the edits left pending by
/// earlier steps (the tool's first geometry read), run the tool, then `finish_edit_document`
/// and the component sync.
fn run_edit_scope<F>(script: &mut Script, g: &mut Graph, body: F) -> ToolCallReply
where
    F: FnOnce(&mut Script, &mut Graph) -> ToolCallReply,
{
    flush_pending_layout_events(script, g);
    // The pre-call flush emptied the earlier events and appended the layout writes it produced;
    // those writes are part of this edit's unfiltered impact.
    let events_start = 0;
    let reply = body(script, g);
    if let Err(error) = finish_edit_document(script, g, events_start) {
        return ToolCallReply::err(error);
    }
    let _ = run_op(script, g, "flushComponentSync", &[]);
    flush_component_sync_from_events(script, g);
    reply
}

fn execute_core_step(
    script: &mut Script,
    g: &mut Graph,
    old_tool_name: &str,
    args: &JsValue,
) -> ToolCallReply {
    // Every TS tool starts with a geometry read (`figma.getNodeById`), which flushes the edits
    // the previous step left pending; do the same before this step.
    flush_pending_layout_events(script, g);
    // The pre-call flush emptied the earlier events and appended the layout writes it produced;
    // those writes are part of this edit's unfiltered impact.
    let events_start = 0;
    match core_editor::e10::execute_tool_guarded(
        script,
        g,
        old_tool_name,
        args,
        core_editor::e10::guard::Mode::Refuse,
    ) {
        Ok(v) => {
            let json_val = match v_to_json(&v) {
                Ok(json_val) => json_val,
                Err(message) => return ToolCallReply::err(message),
            };
            // A refused or failed call already rolled its edit back (`guard::run`); nothing it
            // touched is sized or synced again, as `runSingleCoreTool` returns the refusal before
            // `editDocument`'s drain.
            if let Some(err_str) = json_val.get("error").and_then(Value::as_str) {
                let _ = sync_session_fonts(script);
                return ToolCallReply::err(err_str.to_owned());
            }
            if let Err(error) = finish_edit_document(script, g, events_start) {
                return ToolCallReply::err(error);
            }
            // The oracle wraps every core tool in `editDocument` (shim.ts:392-410); its async
            // drain runs the component sync the edit queued, which `flushComponentSync` is.
            let _ = run_op(script, g, "flushComponentSync", &[]);
            flush_component_sync_from_events(script, g);
            ToolCallReply::ok(json_val)
        }
        Err(err) => {
            let _ = sync_session_fonts(script);
            if err.starts_with("Unported") {
                return ToolCallReply::err(err);
            }
            let cleaned = err.strip_prefix("Error: ").unwrap_or(&err);
            ToolCallReply::err(cleaned.to_owned())
        }
    }
}

/// Puts a composition's steps back after one failed: the graph as it was, no pending layout
/// events from the thrown-away steps, and the font state in step with the process.
fn roll_back_composition(
    script: &mut Script,
    g: &mut Graph,
    checkpoint: &scene_graph::scene::checkpoint::GraphCheckpoint,
) {
    let _ = checkpoint.restore(g);
    LAYOUT_EVENTS.with(|cell| {
        if let Some(events) = cell.borrow().as_ref() {
            events.borrow_mut().clear();
        }
    });
    let _ = sync_session_fonts(script);
}

fn run_composition(script: &mut Script, g: &mut Graph, steps: &[(&str, JsValue)]) -> ToolCallReply {
    if steps.len() == 1 {
        return execute_core_step(script, g, steps[0].0, &steps[0].1);
    }
    let checkpoint = capture_graph_checkpoint(g);
    let mut last_reply = ToolCallReply::ok(Value::Object(Map::new()));
    for (old_tool, args) in steps {
        let reply = execute_core_step(script, g, old_tool, args);
        if !reply.ok {
            roll_back_composition(script, g, &checkpoint);
            return reply;
        }
        last_reply = reply;
    }
    last_reply
}

/// Consolidated `fonts` tool (`shim.ts`): dispatches `status`, `list`, `available` to the E10
/// core tools `get_font_status`, `list_fonts`, `list_available_fonts`.
fn run_fonts(script: &mut Script, g: &mut Graph, raw_args: &Map<String, Value>) -> ToolCallReply {
    let tools_list = tools();
    let js_args = json_value_to_js(&Value::Object(raw_args.clone()));
    let rest = split_automation_target(&js_args);
    let action = get_str(&rest, "action").unwrap_or_default();
    let old_tool = match action.as_str() {
        "status" => "get_font_status",
        "list" => "list_fonts",
        "available" => "list_available_fonts",
        other => return ToolCallReply::err(format!("Unknown fonts action: {other}")),
    };
    let payload = omit_keys_and_undefined(&rest, &["action"]);
    action_core_dispatch(script, g, &tools_list, "fonts", old_tool, payload)
}

const SET_TEXT_PROP_KEYS: [&str; 7] = [
    "align_horizontal",
    "align_vertical",
    "auto_resize",
    "direction",
    "text_decoration",
    "hyperlink",
    "font_features",
];

/// Consolidated `set_text` tool (`shim.ts`): runs `update_node` (when `content` is given) and/or
/// `set_text_properties` in one atomic composition through the session's process font host,
/// resolving the edited text's fonts before sizing it again (`editDocument`).
fn run_set_text(
    script: &mut Script,
    g: &mut Graph,
    raw_args: &Map<String, Value>,
) -> ToolCallReply {
    let js_args = json_value_to_js(&Value::Object(raw_args.clone()));
    let rest = split_automation_target(&js_args);
    let Some(id_val) = get_entry(&rest, "id") else {
        return ToolCallReply::err("Missing id");
    };
    let node_id = match &id_val {
        JsValue::String(u) => JsString(u.clone()),
        _ => return ToolCallReply::err("Missing id"),
    };

    let mut prop_args = JsObject::new();
    prop_args.insert("id", id_val.clone());
    let mut has_props = false;
    for key in SET_TEXT_PROP_KEYS {
        if let Some(val) = get_entry(&rest, key) {
            prop_args.insert(key, val.clone());
            has_props = true;
        }
    }

    let mut steps: Vec<(&str, JsValue)> = Vec::new();
    let has_content = get_entry(&rest, "content");
    if let Some(content) = has_content {
        let mut update_args = JsObject::new();
        update_args.insert("id", id_val.clone());
        update_args.insert("text", content.clone());
        steps.push(("update_node", JsValue::Object(update_args)));
    }
    if has_props || has_content.is_none() {
        steps.push(("set_text_properties", JsValue::Object(prop_args)));
    }

    let node_characters = match has_content {
        Some(JsValue::String(units)) => String::from_utf16_lossy(units),
        _ => g
            .node(&node_id)
            .map(core_font_host::shown_text)
            .unwrap_or_default(),
    };
    let font_host = match core_font_host::process_host() {
        Ok(host) => host,
        Err(err) => return ToolCallReply::err(err),
    };
    if let Some(node) = g.node(&node_id) {
        for face in core_editor::e10::fonts::collect_named_node_font_faces(node) {
            let _ = font_host
                .borrow_mut()
                .load_font(&face.family, &face.style, &node_characters);
        }
    }
    let _ = sync_session_fonts(script);
    run_composition(script, g, &steps)
}

/// The TEXT ids in the subtrees rooted at `roots` (the layers `render` created).
fn text_ids_under(g: &Graph, roots: &[JsString]) -> Vec<JsString> {
    let mut ids = Vec::new();
    for root in roots {
        let Some(node) = g.node(root) else {
            continue;
        };
        if node.type_.value().copied() == Some(scene_graph::types::NodeType::Text) {
            ids.push(root.clone());
        }
        for (id, _) in g.flatten_tree(Some(root), 0.0) {
            if g.node(&id).and_then(|node| node.type_.value().copied())
                == Some(scene_graph::types::NodeType::Text)
                && !ids.contains(&id)
            {
                ids.push(id);
            }
        }
    }
    ids
}

fn run_update_node(
    script: &mut Script,
    g: &mut Graph,
    tools_list: &[core_editor::e10::table::Tool],
    rest: &JsValue,
) -> ToolCallReply {
    let Some(id_val) = get_entry(rest, "id") else {
        return ToolCallReply::err("Missing id");
    };
    let core_keys: HashSet<&str> = core_entries(tools_list, "update_node", &["id"])
        .into_iter()
        .map(|(k, _)| k)
        .collect();
    let child_keys: HashSet<&str> = core_entries(tools_list, "set_layout_child", &["id"])
        .into_iter()
        .map(|(k, _)| k)
        .collect();

    let mut core_args = JsObject::new();
    core_args.insert("id", id_val.clone());
    let mut has_core = false;

    let mut child_args = JsObject::new();
    child_args.insert("id", id_val.clone());
    let mut has_child = false;

    if let JsValue::Object(obj) = rest {
        for (k, v) in obj.iter() {
            if matches!(v, JsValue::Undefined) {
                continue;
            }
            let k_str = String::from_utf16_lossy(k);
            if core_keys.contains(k_str.as_str()) {
                core_args.insert(k, v.clone());
                has_core = true;
            }
            if child_keys.contains(k_str.as_str()) {
                child_args.insert(k, v.clone());
                has_child = true;
            }
        }
    }

    let radius_val = get_entry(rest, "radius");
    let mut steps: Vec<(&str, JsValue)> = Vec::new();
    if has_core || (!has_child && radius_val.is_none()) {
        steps.push(("update_node", JsValue::Object(core_args)));
    }
    if has_child {
        steps.push(("set_layout_child", JsValue::Object(child_args)));
    }
    if let Some(JsValue::Object(rad_obj)) = radius_val {
        let mut rad_args = JsObject::new();
        rad_args.insert("id", id_val.clone());
        for (k, v) in rad_obj.iter() {
            if !matches!(v, JsValue::Undefined) {
                rad_args.insert(k, v.clone());
            }
        }
        steps.push(("set_radius", JsValue::Object(rad_args)));
    }

    run_composition(script, g, &steps)
}

fn run_set_appearance(script: &mut Script, g: &mut Graph, rest: &JsValue) -> ToolCallReply {
    let Some(id_val) = get_entry(rest, "id") else {
        return ToolCallReply::err("Missing id");
    };
    let mut steps: Vec<(&str, JsValue)> = Vec::new();
    for (field, old_tool) in [
        ("fill", "set_fill"),
        ("stroke", "set_stroke"),
        ("effect", "set_effects"),
    ] {
        if let Some(JsValue::Object(sub_obj)) = get_entry(rest, field) {
            let mut sub_args = JsObject::new();
            sub_args.insert("id", id_val.clone());
            for (k, v) in sub_obj.iter() {
                if !matches!(v, JsValue::Undefined) {
                    sub_args.insert(k, v.clone());
                }
            }
            steps.push((old_tool, JsValue::Object(sub_args)));
        }
    }
    if steps.is_empty() {
        return ToolCallReply::err("At least one of fill, stroke, or effect must be provided");
    }
    run_composition(script, g, &steps)
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::AtomicBool;

    use super::*;

    fn request(name: &str, args: Value) -> ToolCallRequest {
        ToolCallRequest {
            command: "tool".to_owned(),
            args: serde_json::json!({ "name": name, "args": args }),
            cancelled: std::sync::Arc::new(AtomicBool::new(false)),
        }
    }

    #[test]
    fn a_consolidated_write_labels_its_core_tool() {
        let label = |name: &str, args: Value| write_call_label(&request(name, args));
        assert_eq!(
            label(
                "set_appearance",
                serde_json::json!({ "id": "0:3", "fill": { "color": "#ff0000" } })
            ),
            Some("Agent: set_fill".to_owned())
        );
        assert_eq!(
            label(
                "set_appearance",
                serde_json::json!({ "id": "0:3", "stroke": { "color": "#ff0000" } })
            ),
            Some("Agent: set_stroke".to_owned())
        );
        assert_eq!(
            label(
                "set_appearance",
                serde_json::json!({ "id": "0:3", "effect": {} })
            ),
            Some("Agent: set_effects".to_owned())
        );
        assert_eq!(
            label(
                "design_memory",
                serde_json::json!({ "action": "record", "text": "x" })
            ),
            Some("Agent: record_design_decision".to_owned())
        );
        assert_eq!(
            label("design_memory", serde_json::json!({ "action": "get" })),
            None
        );
        assert_eq!(
            label("record_design_decision", serde_json::json!({ "text": "x" })),
            Some("Agent: record_design_decision".to_owned())
        );
        assert_eq!(label("get_design_memory", serde_json::json!({})), None);
    }

    #[test]
    fn an_editor_step_without_a_label_is_named_alone() {
        let mut g = core_editor::e9::fresh_pen_graph().expect("graph");
        let mut history = SessionHistory::default();
        history
            .undo
            .push((String::new(), capture_graph_checkpoint(&g)));
        let reply = history_step(&mut g, &mut history, "undo");
        assert!(!reply.ok);
        assert_eq!(
            reply.error.as_deref(),
            Some("The last change was made in the editor, not through automation; undo it there")
        );
    }

    #[test]
    fn a_decision_is_recorded_and_pins_an_example() {
        let mut g = core_editor::e9::fresh_pen_graph().expect("graph");
        let memory = js_value::from_marker_json(r#"{"version":1,"colors":{"fromSystem":false,"values":[],"enforce":"refuse"},"fonts":{"fromSystem":false,"values":[],"enforce":"refuse"},"fontSizes":{"fromSystem":false,"values":[],"enforce":"refuse"},"spacing":{"fromSystem":false,"values":[],"enforce":"refuse"},"radius":{"fromSystem":false,"values":[],"enforce":"refuse"},"decisions":[],"examples":[]}"#).expect("memory");
        g.write_design_memory(Some(&memory)).expect("memory write");
        let recorded = record_design_decision(&mut g, "Cards use 16 px padding.", Some("0:1"))
            .expect("record");
        assert_eq!(recorded, (1, 1));
        let written = g.read_design_memory().expect("memory");
        let JsValue::Object(object) = written else {
            panic!("memory is an object")
        };
        let Some(JsValue::Array(decisions)) = object.get("decisions") else {
            panic!("decisions")
        };
        let Some(JsValue::Object(decision)) = decisions.first() else {
            panic!("a decision")
        };
        assert!(matches!(
            decision.get("text"),
            Some(JsValue::String(text))
                if String::from_utf16_lossy(text) == "Cards use 16 px padding."
        ));
        assert!(matches!(
            decision.get("author"),
            Some(JsValue::String(author)) if String::from_utf16_lossy(author) == "agent"
        ));
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn import_code_marks_layout_width_and_height() {
        let _guard = FONT_TEST_LOCK.lock().await;
        core_font_host::reset_process_fonts();
        crate::configure_recorded_web_fonts(recorded_fonts_root())
            .expect("recorded fonts configure");
        let runner = CachedEditorRunner::new();
        let host = runner.start_session(None).expect("session");
        let (tx, rx) = oneshot::channel();
        host.dispatch(
            ToolCallRequest {
                command: "tool".to_owned(),
                args: serde_json::json!({
                    "name": "import",
                    "args": {
                        "format": "code",
                        "source": "<div style=\"width:100px;height:50px;background:#00ff00\">Hi</div>",
                        "language": "html"
                    }
                }),
                cancelled: std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)),
            },
            tx,
        );
        let reply = rx.await.expect("reply");
        assert!(reply.ok, "import failed: {:?}", reply.error);

        let dump = host.dump_state().await.expect("dump");
        let nodes = dump
            .get("nodes")
            .and_then(Value::as_array)
            .expect("nodes array");
        let text_node = nodes
            .iter()
            .find(|n| {
                n.get("type").and_then(Value::as_str) == Some("TEXT")
                    && n.get("text").and_then(Value::as_str) == Some("Hi")
            })
            .expect("imported TEXT node");
        assert_eq!(text_node.get("width").and_then(Value::as_f64), Some(100.0));
        assert_eq!(text_node.get("height").and_then(Value::as_f64), Some(17.0));
        let edited: Vec<&str> = text_node
            .pointer("/source/editedFields")
            .and_then(Value::as_array)
            .expect("editedFields")
            .iter()
            .filter_map(Value::as_str)
            .collect();
        assert_eq!(edited, vec!["width", "height"]);
        core_font_host::reset_process_fonts();
        core_font_host::configure_process_fetch_offline();
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn import_svg_loads_fonts_before_creating_layers() {
        let _guard = FONT_TEST_LOCK.lock().await;
        core_font_host::reset_process_fonts();
        crate::configure_recorded_web_fonts(recorded_fonts_root())
            .expect("recorded fonts configure");
        let runner = CachedEditorRunner::new();
        let host = runner.start_session(None).expect("session");
        let before = host.dump_state().await.expect("dump");
        let (tx, rx) = oneshot::channel();
        host.dispatch(
            ToolCallRequest {
                command: "tool".to_owned(),
                args: serde_json::json!({
                    "name": "import",
                    "args": {
                        "format": "svg",
                        "source": "<svg width=\"80\" height=\"40\"><text x=\"4\" y=\"20\" font-family=\"Nope\" font-weight=\"700\">Bold</text></svg>"
                    }
                }),
                cancelled: std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)),
            },
            tx,
        );
        let reply = rx.await.expect("reply");
        assert!(!reply.ok);
        assert_eq!(
            reply.error.as_deref(),
            Some("The font \"Nope Bold\" could not be loaded")
        );
        let after = host.dump_state().await.expect("dump");
        assert_eq!(before.get("nodes"), after.get("nodes"));
        core_font_host::reset_process_fonts();
        core_font_host::configure_process_fetch_offline();
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn import_svg_measures_text_with_headless_glyph_metrics() {
        let _guard = FONT_TEST_LOCK.lock().await;
        core_font_host::reset_process_fonts();
        crate::configure_recorded_web_fonts(recorded_fonts_root())
            .expect("recorded fonts configure");
        let runner = CachedEditorRunner::new();
        let host = runner.start_session(None).expect("session");
        for (source, text, width, height) in [
            (
                "<svg width=\"120\" height=\"40\"><text x=\"2\" y=\"24\" font-family=\"Inter\" font-size=\"14\"><tspan fill=\"#ff0000\">Bold</tspan><tspan fill=\"#00ff00\" font-size=\"10\" dx=\"2\">small</tspan></text></svg>",
                "Boldsmall",
                55.0,
                17.0,
            ),
            (
                "<svg width=\"160\" height=\"60\"><text x=\"3\" y=\"30\" font-family=\"Inter, sans-serif\" font-size=\"1.5em\" letter-spacing=\"2\" text-anchor=\"middle\" fill=\"#5500aa\">Styled</text></svg>",
                "Styled",
                17.0,
                2.0,
            ),
        ] {
            let (tx, rx) = oneshot::channel();
            host.dispatch(
                ToolCallRequest {
                    command: "tool".to_owned(),
                    args: serde_json::json!({
                        "name": "import",
                        "args": { "format": "svg", "source": source }
                    }),
                    cancelled: std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)),
                },
                tx,
            );
            let reply = rx.await.expect("reply");
            assert!(reply.ok, "import failed: {:?}", reply.error);
            let dump = host.dump_state().await.expect("dump");
            let nodes = dump
                .get("nodes")
                .and_then(Value::as_array)
                .expect("nodes array");
            let text_node = nodes
                .iter()
                .find(|node| {
                    node.get("type").and_then(Value::as_str) == Some("TEXT")
                        && node.get("text").and_then(Value::as_str) == Some(text)
                })
                .expect("imported TEXT node");
            assert_eq!(
                text_node.get("width").and_then(Value::as_f64),
                Some(width),
                "{text} width"
            );
            assert_eq!(
                text_node.get("height").and_then(Value::as_f64),
                Some(height),
                "{text} height"
            );
        }
        core_font_host::reset_process_fonts();
        core_font_host::configure_process_fetch_offline();
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn render_measures_item_12_width_as_48() {
        let _guard = FONT_TEST_LOCK.lock().await;
        core_font_host::reset_process_fonts();
        crate::configure_recorded_web_fonts(recorded_fonts_root())
            .expect("recorded fonts configure");
        let runner = CachedEditorRunner::new();
        let host = runner.start_session(None).expect("session");
        let (tx, rx) = oneshot::channel();
        host.dispatch(
            ToolCallRequest {
                command: "tool".to_owned(),
                args: serde_json::json!({
                    "name": "render",
                    "args": {
                        "jsx": "<Frame name=\"Box_12\" width={294} height={136} fill=\"#111111\"><Text>Item 12</Text></Frame>",
                        "x": -97,
                        "y": -10
                    }
                }),
                cancelled: std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)),
            },
            tx,
        );
        let reply = rx.await.expect("reply");
        assert!(reply.ok, "render failed: {:?}", reply.error);

        let dump = host.dump_state().await.expect("dump");
        let nodes = dump
            .get("nodes")
            .and_then(Value::as_array)
            .expect("nodes array");
        let text_node = nodes
            .iter()
            .find(|n| {
                n.get("type").and_then(Value::as_str) == Some("TEXT")
                    && n.get("text").and_then(Value::as_str) == Some("Item 12")
            })
            .expect("rendered TEXT node");
        assert_eq!(text_node.get("width").and_then(Value::as_f64), Some(48.0));
        assert_eq!(text_node.get("height").and_then(Value::as_f64), Some(17.0));
        let edited: Vec<&str> = text_node
            .pointer("/source/editedFields")
            .and_then(Value::as_array)
            .expect("editedFields")
            .iter()
            .filter_map(Value::as_str)
            .collect();
        assert_eq!(
            edited,
            vec![
                "derivedLayout",
                "derivedTextGlyphs",
                "derivedTextHeight",
                "width",
                "height",
            ]
        );
        core_font_host::reset_process_fonts();
        core_font_host::configure_process_fetch_offline();
    }

    static FONT_TEST_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

    fn recorded_fonts_root() -> PathBuf {
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../parity/fonts/responses")
    }

    fn dispatch_tool(
        host: &impl ToolHost,
        name: &str,
        args: Value,
    ) -> impl Future<Output = ToolCallReply> {
        let (tx, rx) = oneshot::channel();
        host.dispatch(request(name, args), tx);
        async move { rx.await.expect("reply") }
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn render_resolves_web_fonts_before_layout_and_lays_out_ancestors() {
        let _guard = FONT_TEST_LOCK.lock().await;
        core_font_host::reset_process_fonts();
        crate::configure_recorded_web_fonts(recorded_fonts_root())
            .expect("recorded fonts configure");
        let runner = CachedEditorRunner::new();
        let host = runner.start_session(None).expect("session");
        let reply = dispatch_tool(
            &host,
            "render",
            serde_json::json!({
                "jsx": "<Frame layout=\"HORIZONTAL\" padding={8}><Text fontFamily=\"Geist\" fontWeight={400}>345 Slo</Text></Frame>"
            }),
        )
        .await;
        assert!(reply.ok, "render failed: {:?}", reply.error);
        let dump = host.dump_state().await.expect("dump");
        let nodes = dump.get("nodes").and_then(Value::as_array).expect("nodes");
        let frame = nodes
            .iter()
            .find(|n| n.get("name").and_then(Value::as_str) == Some("Frame"))
            .expect("rendered Frame");
        let text = nodes
            .iter()
            .find(|n| n.get("type").and_then(Value::as_str) == Some("TEXT"))
            .expect("rendered Text");
        assert_eq!(frame.get("width").and_then(Value::as_f64), Some(67.0));
        assert_eq!(frame.get("height").and_then(Value::as_f64), Some(34.0));
        assert_eq!(text.get("width").and_then(Value::as_f64), Some(51.0));
        assert_eq!(text.get("height").and_then(Value::as_f64), Some(18.0));
        assert_eq!(text.get("x").and_then(Value::as_f64), Some(8.0));
        core_font_host::reset_process_fonts();
        core_font_host::configure_process_fetch_offline();
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn set_text_composition_rolls_back_all_steps() {
        let _guard = FONT_TEST_LOCK.lock().await;
        let runner = CachedEditorRunner::new();
        let host = runner.start_session(None).expect("session");
        let reply = dispatch_tool(
            &host,
            "render",
            serde_json::json!({ "jsx": "<Text>Old</Text>" }),
        )
        .await;
        assert!(reply.ok, "render failed: {:?}", reply.error);
        let dump = host.dump_state().await.expect("dump");
        let text_id = dump
            .get("nodes")
            .and_then(Value::as_array)
            .and_then(|nodes| {
                nodes
                    .iter()
                    .find(|n| n.get("type").and_then(Value::as_str) == Some("TEXT"))
            })
            .and_then(|node| node.get("id").and_then(Value::as_str))
            .expect("rendered text id")
            .to_owned();
        // Step 1 changes the content; step 2 refuses an invalid feature tag and the whole
        // composition puts the text back as it was.
        let reply = dispatch_tool(
            &host,
            "set_text",
            serde_json::json!({
                "id": text_id,
                "content": "Hello",
                "font_features": { "BAD": true }
            }),
        )
        .await;
        assert!(!reply.ok, "the invalid feature tag fails the composition");
        let dump = host.dump_state().await.expect("dump");
        let restored = dump
            .get("nodes")
            .and_then(Value::as_array)
            .and_then(|nodes| {
                nodes
                    .iter()
                    .find(|n| n.get("id").and_then(Value::as_str) == Some(text_id.as_str()))
            })
            .and_then(|node| node.get("text").and_then(Value::as_str));
        assert_eq!(restored, Some("Old"));
        // A valid two-step composition finishes and sizes the text it resized.
        let reply = dispatch_tool(
            &host,
            "set_text",
            serde_json::json!({
                "id": text_id,
                "content": "Hello",
                "auto_resize": "WIDTH_AND_HEIGHT"
            }),
        )
        .await;
        assert!(reply.ok, "set_text failed: {:?}", reply.error);
        let dump = host.dump_state().await.expect("dump");
        let text = dump
            .get("nodes")
            .and_then(Value::as_array)
            .and_then(|nodes| {
                nodes
                    .iter()
                    .find(|n| n.get("id").and_then(Value::as_str) == Some(text_id.as_str()))
            })
            .expect("text node");
        assert_eq!(text.get("text").and_then(Value::as_str), Some("Hello"));
        assert!(
            text.get("width").and_then(Value::as_f64).unwrap_or(0.0) > 30.0,
            "the new content was measured: {text:?}"
        );
        core_font_host::reset_process_fonts();
        core_font_host::configure_process_fetch_offline();
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn session_font_state_is_process_state_before_and_after_each_request() {
        let _guard = FONT_TEST_LOCK.lock().await;
        core_font_host::reset_process_fonts();
        let empty =
            std::env::temp_dir().join(format!("pairdraw-web4-empty-fonts-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&empty);
        std::fs::create_dir_all(&empty).expect("temp font dir");
        std::fs::write(empty.join("google.json"), r#"{"familyMetadataList":[]}"#)
            .expect("google catalog");
        std::fs::write(empty.join("icons.txt"), ")]}'\n{\"families\":[]}").expect("icons catalog");
        std::fs::write(empty.join("fontsource.json"), "[]").expect("fontsource catalog");
        std::fs::write(
            empty.join("manifest.json"),
            r#"{"exact":{
  "https://fonts.google.com/metadata/fonts":{"status":200,"contentType":"application/json","file":"google.json"},
  "https://fonts.google.com/metadata/icons?key=material_symbols&incomplete=true":{"status":200,"contentType":"text/plain","file":"icons.txt"},
  "https://api.fontsource.org/v1/fonts":{"status":200,"contentType":"application/json","file":"fontsource.json"}
}}"#,
        )
        .expect("manifest");
        crate::configure_recorded_web_fonts(&empty).expect("empty recorded config");
        let circle =
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../parity/fixtures/circle-text.fig");
        let source = DocumentSource::from_path(&circle).expect("circle source");
        let session1 = EditorToolHost::new(source).expect("session 1");
        let before = dispatch_tool(
            &session1,
            "fonts",
            serde_json::json!({ "action": "status" }),
        )
        .await;
        let before = serde_json::to_string(&before.result).unwrap_or_default();
        assert!(before.contains("substituted"), "provider off: {before}");

        crate::configure_recorded_web_fonts(recorded_fonts_root())
            .expect("providers on recorded config");
        let session2 = EditorToolHost::new(DocumentSource::Empty).expect("session 2");
        let loaded = dispatch_tool(
            &session2,
            "render",
            serde_json::json!({ "jsx": "<Text font=\"Galada\" size={16}>Aa</Text>" }),
        )
        .await;
        assert!(loaded.ok, "session 2 render failed: {:?}", loaded.error);

        // Session 1's font state must see what session 2 loaded before handling its request.
        let after = dispatch_tool(
            &session1,
            "fonts",
            serde_json::json!({ "action": "status" }),
        )
        .await;
        let after = serde_json::to_string(&after.result).unwrap_or_default();
        assert!(
            after.contains("\"status\":\"available\"") && after.contains("fontsource"),
            "session 1 sees the process state before its request: {after}"
        );
        core_font_host::reset_process_fonts();
        core_font_host::configure_process_fetch_offline();
        let _ = std::fs::remove_dir_all(&empty);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn execute_core_step_early_refusal_keeps_bundled_fonts_in_step() {
        let _guard = FONT_TEST_LOCK.lock().await;
        core_font_host::reset_process_fonts();
        let runner = CachedEditorRunner::new();
        let memory_fixture = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../parity/fixtures/pencil-memory.fig");
        let host = runner.start_session(Some(memory_fixture)).expect("session");
        let dump = host.dump_state().await.expect("dump");
        let text_id = dump
            .get("nodes")
            .and_then(Value::as_array)
            .and_then(|nodes| {
                nodes
                    .iter()
                    .find(|n| n.get("type").and_then(Value::as_str) == Some("TEXT"))
            })
            .and_then(|node| node.get("id").and_then(Value::as_str))
            .expect("text id")
            .to_owned();
        let reply = dispatch_tool(
            &host,
            "set_font",
            serde_json::json!({
                "id": text_id,
                "family": "Inter",
                "style": "Bold",
                "size": 13
            }),
        )
        .await;
        assert!(!reply.ok, "the design memory refuses the size");
        let process = core_font_host::process_host().expect("process host");
        assert!(
            process.borrow().is_style_loaded("Inter", "Bold"),
            "the fonts the refused call loaded stay in the process font state"
        );
        core_font_host::reset_process_fonts();
        core_font_host::configure_process_fetch_offline();
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn pen_export_pdf_embeds_the_union_face_and_keeps_it_as_a_shard() {
        let _guard = FONT_TEST_LOCK.lock().await;
        core_font_host::reset_process_fonts();
        crate::configure_recorded_web_fonts(recorded_fonts_root())
            .expect("recorded fonts configure");
        let fixture = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../parity/fixtures/pencil_simple.pen");
        let runner = CachedEditorRunner::new();
        let host = runner.start_session(Some(fixture)).expect("session");
        let reply = dispatch_tool(
            &host,
            "export",
            serde_json::json!({ "format": "pdf", "embed_fonts": true }),
        )
        .await;
        assert!(reply.ok, "export failed: {:?}", reply.error);
        let result = reply.result.expect("export result");
        let pdf = base64::engine::general_purpose::STANDARD
            .decode(
                result
                    .get("base64")
                    .and_then(Value::as_str)
                    .expect("pdf base64"),
            )
            .expect("pdf decodes");
        let files = pdf
            .windows(b"/FontFile2".len())
            .filter(|window| *window == b"/FontFile2")
            .count();
        assert_eq!(files, 4, "TS embeds the 2 subsets and the 2 union shards");
        let embedded: Vec<&str> = result["fonts"]["embedded"]
            .as_array()
            .expect("embedded fonts")
            .iter()
            .filter_map(Value::as_str)
            .collect();
        assert_eq!(
            embedded,
            vec![
                "JetBrains Mono Regular (wght 400)",
                "JetBrains Mono Regular (file 2) (wght 400)",
                "Geist Regular (wght 400)",
                "Geist Regular (file 2) (wght 400)",
            ]
        );
        core_font_host::reset_process_fonts();
        core_font_host::configure_process_fetch_offline();
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn pen_set_text_then_pdf_settles_demands_before_the_new_face() {
        let _guard = FONT_TEST_LOCK.lock().await;
        core_font_host::reset_process_fonts();
        crate::configure_recorded_web_fonts(recorded_fonts_root())
            .expect("recorded fonts configure");
        let fixture = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../parity/fixtures/pencil_simple.pen");
        let runner = CachedEditorRunner::new();
        let session = runner.start_session(Some(fixture)).expect("session");
        let reply = dispatch_tool(
            &session,
            "set_text",
            serde_json::json!({ "id": "vyafU", "content": "Hello World" }),
        )
        .await;
        assert!(reply.ok, "set_text failed: {:?}", reply.error);
        let reply = dispatch_tool(
            &session,
            "export",
            serde_json::json!({ "format": "pdf", "ids": ["tMcTy"] }),
        )
        .await;
        assert!(reply.ok, "export failed: {:?}", reply.error);
        let dump = session.dump_state().await.expect("dump");
        let nodes = dump.get("nodes").and_then(Value::as_array).expect("nodes");
        let node_field = |id: &str, field: &str| -> Option<f64> {
            nodes
                .iter()
                .find(|node| node.get("id").and_then(Value::as_str) == Some(id))
                .and_then(|node| node.get(field))
                .and_then(Value::as_f64)
        };
        assert_eq!(node_field("vyafU", "width"), Some(93.0));
        assert_eq!(node_field("vyafU", "height"), Some(16.0));
        assert_eq!(node_field("0V1hD", "height"), Some(56.0));
        assert_eq!(node_field("tMcTy", "height"), Some(268.0));
        let process = core_font_host::process_host().expect("process host");
        let loaded = process.borrow().loaded_data("Geist", "Regular");
        let shards: Vec<usize> = process
            .borrow()
            .shard_data("Geist", "Regular")
            .iter()
            .map(|data| data.bytes().len())
            .collect();
        assert_eq!(loaded.as_ref().map(Vec::len), Some(65800));
        assert_eq!(shards, vec![19132, 5696]);
        core_font_host::reset_process_fonts();
        core_font_host::configure_process_fetch_offline();
    }

    #[test]
    fn checkpoint_cache_accepts_only_fig_archives() {
        let fixture = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../parity/fixtures/pencil_simple.pen");
        assert!(
            super::load_checkpoint(&fixture).is_err(),
            "TS's CachedEditorRunner caches only .fig archives; a .pen is read per session"
        );
    }
}
