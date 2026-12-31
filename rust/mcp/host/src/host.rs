use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::mpsc;
use std::thread;

use app_documents::agents::read_agent_session;
use app_documents::files::{
    assert_automation_save_destination, assert_automation_source_save_destination,
    document_name_from_fig_path, unsaved_close_error, unsaved_document_error,
};
use app_documents::preferences::PreferencesState;
use app_documents::recent::RecentDocument;
use app_documents::registry::{
    DocumentCommand, DocumentRegistry, PageRef, ResolveOptions, SessionDocumentState,
};
use base64::Engine as _;
use core_editor::e9::{ConfinedFiles, read_pen_document_with};
use core_editor::e10::RenderArtworkHost;
use core_editor::e10::table::tools;
use core_editor::e11::run_op;
use core_editor::layout::{State as LayoutState, compute_all_layouts};
use design_jsx::renderer::{RenderOptions, render_roots_fresh, tree_from_json};
use fig_session::{Populate, Session};
use js_value::{JsObject, JsValue};
use pairdraw_mcp_server::{ToolCallReply, ToolCallRequest, ToolHost};
use scene_graph::scene::checkpoint::{GraphCheckpoint, capture_graph_checkpoint};
use scene_graph::scene::fields::PatchExt;
use scene_graph::scene::{Delivery, Flags, Graph};
use scene_graph::types::{JsString, NodeField, Slot};
use serde_json::{Map, Value, json};
use sg_script::{Op, Script, run_graph_script_with};
use tokio::sync::oneshot;

use crate::convert::{js_value_to_json, json_value_to_js, v_to_json};
use crate::dump::dump_graph_state;
use crate::schemas::{
    consolidated_schema, core_entries, design_memory_core_tool, find_core_tool, validate_args,
};
use crate::selection_scope::{limit_to_selection, shares_only_selection};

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

#[derive(Clone, Debug, Default)]
struct DocumentMeta {
    pages: Vec<PageRef>,
    current_page_id: String,
    current_page_name: String,
    dirty: bool,
}

/// One app-side browser backend shared by every document actor of a session (the browser
/// window is one window; a browser call routed to any open document reaches the same seam).
type SharedBrowserApp = std::sync::Arc<std::sync::Mutex<Box<dyn crate::browser::BrowserApp>>>;

/// One app-side image AI runtime shared by every document actor of a session.
type SharedImageAiApp = std::sync::Arc<std::sync::Mutex<Box<dyn crate::image_ai::ImageAiApp>>>;

enum HostMsg {
    Call(
        ToolCallRequest,
        Option<String>,
        oneshot::Sender<ToolCallReply>,
    ),
    Dump(oneshot::Sender<Value>),
    Describe(oneshot::Sender<DocumentMeta>),
    Export {
        format: String,
        name: String,
        reply: oneshot::Sender<Result<Vec<u8>, String>>,
    },
    SwitchPage {
        page_id: String,
        reply: oneshot::Sender<Result<(), String>>,
    },
    Shutdown,
}

/// What a document's file holds besides its graph.
#[derive(Clone, Default)]
struct FileExtras {
    /// What the `.fig` reader could not use of the file (`readerDiagnostics(graph)`).
    diagnostics: Vec<Value>,
    /// The fonts the file carries (`documentFontsOf(graph)`), which a save writes again.
    fonts: Vec<core_editor::e9::FontInput>,
}

/// A `.fig` archive as read.
struct LoadedArchive {
    checkpoint: GraphCheckpoint,
    extras: FileExtras,
}

struct ActorInit {
    source: Option<DocumentSource>,
    checkpoint: Option<std::sync::Arc<LoadedArchive>>,
    /// A `.fig` checkpoint replaces every node, so the counter restarts after the restore.
    post_restore_reset: bool,
    /// The replay runner emulates a fresh recorder process per case, whose font manager is
    /// reset (`record.ts`'s `dropLoadedFonts`); product sessions keep the process's one host.
    reset_fonts: bool,
    /// The app-side browser commands (desktop's webview + editor, or the transcript replay).
    browser: Option<SharedBrowserApp>,
    /// The app-side image AI runtime (desktop's services, or the recording replay).
    image_ai: Option<SharedImageAiApp>,
    rx: mpsc::Receiver<HostMsg>,
    ready_tx: mpsc::Sender<Result<(), String>>,
}

struct DocActor {
    tx: mpsc::Sender<HostMsg>,
    handle: Option<thread::JoinHandle<()>>,
}

impl DocActor {
    fn ask_meta(&self) -> Result<DocumentMeta, String> {
        let (reply, rx) = oneshot::channel();
        self.tx
            .send(HostMsg::Describe(reply))
            .map_err(|_| "document actor disconnected".to_owned())?;
        rx.blocking_recv()
            .map_err(|_| "document actor disconnected".to_owned())
    }

    /// The document's `info`.
    fn ask_info(&self) -> Option<Value> {
        let request = ToolCallRequest {
            command: "info".to_owned(),
            args: Value::Object(Map::new()),
            cancelled: std::sync::Arc::default(),
        };
        let (reply, rx) = oneshot::channel();
        self.tx.send(HostMsg::Call(request, None, reply)).ok()?;
        rx.blocking_recv().ok()?.result
    }

    fn ask_export(&self, format: &str, name: &str) -> Result<Vec<u8>, String> {
        let (reply, rx) = oneshot::channel();
        self.tx
            .send(HostMsg::Export {
                format: format.to_owned(),
                name: name.to_owned(),
                reply,
            })
            .map_err(|_| "document actor disconnected".to_owned())?;
        rx.blocking_recv()
            .map_err(|_| "document actor disconnected".to_owned())?
    }

    fn ask_switch_page(&self, page_id: &str) -> Result<(), String> {
        let (reply, rx) = oneshot::channel();
        self.tx
            .send(HostMsg::SwitchPage {
                page_id: page_id.to_owned(),
                reply,
            })
            .map_err(|_| "document actor disconnected".to_owned())?;
        rx.blocking_recv()
            .map_err(|_| "document actor disconnected".to_owned())?
    }
}

impl Drop for DocActor {
    fn drop(&mut self) {
        let _ = self.tx.send(HostMsg::Shutdown);
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

/// Spawns one document's editor session: its own script, graph and history on its own thread.
fn spawn_doc_actor(
    source: Option<DocumentSource>,
    checkpoint: Option<std::sync::Arc<LoadedArchive>>,
    post_restore_reset: bool,
    reset_fonts: bool,
    browser: Option<SharedBrowserApp>,
    image_ai: Option<SharedImageAiApp>,
) -> Result<DocActor, String> {
    let (tx, rx) = mpsc::channel::<HostMsg>();
    let (ready_tx, ready_rx) = mpsc::channel::<Result<(), String>>();
    let handle = thread::spawn(move || {
        PENDING_INIT.with(|cell| {
            *cell.borrow_mut() = Some(ActorInit {
                source,
                checkpoint,
                post_restore_reset,
                reset_fonts,
                browser,
                image_ai,
                rx,
                ready_tx,
            });
        });
        let _ = run_graph_script_with(r#"[{"op":"mcpHost"}]"#, host_ops);
    });
    match ready_rx.recv() {
        Ok(Ok(())) => Ok(DocActor {
            tx,
            handle: Some(handle),
        }),
        Ok(Err(err)) => {
            let _ = handle.join();
            Err(err)
        }
        Err(_) => {
            let _ = handle.join();
            Err("document actor exited before ready".to_owned())
        }
    }
}

thread_local! {
    static PENDING_INIT: RefCell<Option<ActorInit>> = const { RefCell::new(None) };
    /// The oracle's seeded `crypto.randomUUID` counter (`record.ts`), one sequence per session.
    static ORACLE_UUIDS: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
    /// The QuickJS sandbox the design-JSX render step runs in (ADR-019).
    static JSX_SANDBOX: RefCell<Option<js_sandbox::Sandbox>> = const { RefCell::new(None) };
}

/// A fresh graph whose ids are the production allocator's, delivering node events to its journal
/// (as the CLI's graph does, so the shared edit scope drains both the same way).
fn host_graph() -> Result<Graph, String> {
    let journal: Rc<RefCell<Vec<(Delivery, Flags)>>> = Rc::new(RefCell::new(Vec::new()));
    let sink_journal = Rc::clone(&journal);
    let ids: scene_graph::scene::IdGen =
        Rc::new(RefCell::new(|_: &Graph| pen::read::ids::generate_id()));
    let sink: scene_graph::scene::Sink = Box::new(move |delivery: &Delivery, flags: Flags| {
        sink_journal.borrow_mut().push((delivery.clone(), flags));
        if let Delivery::Node(event) = delivery {
            // The script's own sink feeds the open edits' impacts (`recordDocumentChange`); this
            // graph has the host's sink instead, so the guard's recording needs the same feed.
            core_editor::e4::note_event(event)?;
        }
        Ok(())
    });
    Graph::with_sink(ids, sink, journal).map_err(|e| format!("{e:?}"))
}

/// A fresh read of the host graph: lays out the edits left pending by earlier calls, through the
/// shared edit scope (the same flush the CLI tool path runs).
fn fresh_read(script: &mut Script, g: &mut Graph) -> Result<(), String> {
    core_editor::driver::with_editor(script, |editor| {
        core_editor::edit_scope::fresh_read(editor, g)
    })
}

/// `editDocument`'s post-steps: resolve the touched text's faces, size auto-resizing text, then
/// sync the edited components. Runs also when the tool returned an `{ error }` result.
fn finish_call(script: &mut Script, g: &mut Graph) -> Result<(), String> {
    core_editor::edit_scope::pump(g);
    let text_ids = core_editor::edit_scope::text_ids(g);
    if !text_ids.is_empty() {
        let host = core_font_host::process_host()?;
        host.borrow_mut()
            .resolve_graph_fonts(g, &text_ids, "", false)?;
        sync_session_fonts(script)?;
        core_editor::edit_scope::size_text(g, &text_ids);
    }
    let synced = core_editor::driver::with_editor(script, |editor| {
        core_editor::edit_scope::sync_components(g, &mut editor.layout)
    });
    core_editor::edit_scope::end_call(g);
    core_editor::edit_scope::clear_spill();
    let _ = sync_session_fonts(script);
    synced
}

/// A thrown call: its writes stay pending for the next read, and no post-step runs.
fn fail_call(script: &mut Script, g: &mut Graph) {
    core_editor::edit_scope::end_call(g);
    core_editor::edit_scope::clear_spill();
    let _ = sync_session_fonts(script);
}

/// Runs one core tool inside the shared edit scope: a returned value (also an `{ error }`) gets
/// `editDocument`'s post-steps; a thrown error skips them and leaves its writes pending.
fn run_scoped<F>(script: &mut Script, g: &mut Graph, body: F) -> Result<Value, String>
where
    F: FnOnce(&mut Script, &mut Graph) -> Result<Value, String>,
{
    core_editor::edit_scope::begin_call();
    match body(script, g) {
        Ok(value) => {
            finish_call(script, g)?;
            Ok(value)
        }
        Err(error) => {
            fail_call(script, g);
            Err(error)
        }
    }
}

/// A tool whose every failure throws (render): a failed reply runs no post-steps.
fn scoped_tool_reply_throw<F>(script: &mut Script, g: &mut Graph, body: F) -> ToolCallReply
where
    F: FnOnce(&mut Script, &mut Graph) -> ToolCallReply,
{
    core_editor::edit_scope::begin_call();
    let reply = body(script, g);
    if !reply.ok {
        fail_call(script, g);
        return reply;
    }
    match finish_call(script, g) {
        Ok(()) => reply,
        Err(error) => ToolCallReply::err(strip_error(&error)),
    }
}

/// A tool that tells its thrown errors (`Err`) from returned `{ error }` replies (`Ok`).
fn scoped_tool_reply_result<F>(script: &mut Script, g: &mut Graph, body: F) -> ToolCallReply
where
    F: FnOnce(&mut Script, &mut Graph) -> Result<ToolCallReply, String>,
{
    core_editor::edit_scope::begin_call();
    match body(script, g) {
        Ok(reply) => match finish_call(script, g) {
            Ok(()) => reply,
            Err(error) => ToolCallReply::err(strip_error(&error)),
        },
        Err(error) => {
            fail_call(script, g);
            ToolCallReply::err(strip_error(&error))
        }
    }
}

/// Switches the editor's current page through E3's `switchPage`, which updates the editor state
/// (current page, selection, layout), not just the E10 API's `figma.currentPage`.
fn switch_editor_page(script: &mut Script, graph: &mut Graph, page_id: &str) -> Result<(), String> {
    let op: Vec<(Vec<u16>, js_json::Json)> = vec![(
        "pageId".encode_utf16().collect(),
        js_json::Json::Str(page_id.encode_utf16().collect()),
    )];
    match run_op(script, graph, "switchPage", &op) {
        Some(Ok(result)) if result == "true" => Ok(()),
        Some(Ok(_)) => Err(format!("Page \"{page_id}\" not found")),
        Some(Err(error)) => Err(strip_error(&error)),
        None => Err("switchPage not handled".to_owned()),
    }
}

fn configure_web_fonts_once() -> Result<(), String> {
    static FONT_CONFIG: std::sync::OnceLock<Result<(), String>> = std::sync::OnceLock::new();
    FONT_CONFIG
        .get_or_init(core_font_host::FontHost::configure_web_fonts_from_env)
        .clone()
}

/// Configures the process font host and icon hooks for a live desktop session without resetting
/// loaded fonts or pinning the transcript oracle's clock, random seed, or id session.
pub fn configure_product_fonts() -> Result<(), String> {
    configure_web_fonts_once()?;
    crate::install_material_symbols_hooks();
    crate::install_process_font_source();
    Ok(())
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
    let Some(mut init) = PENDING_INIT.with(|cell| cell.borrow_mut().take()) else {
        return Some(Err("mcpHost already consumed".to_owned()));
    };
    // Product sessions resolve web fonts with the real client unless a parity harness configured
    // a recorded responses directory (which this leaves alone). A broken configuration surfaces
    // as the session's start error, as TS's failed load does. The process host is shared by every
    // session, so configure it once; concurrent sessions must not reset each other's provider
    // state.
    if let Err(err) = configure_web_fonts_once() {
        let _ = init.ready_tx.send(Err(err.clone()));
        return Some(Err(err));
    }
    crate::install_material_symbols_hooks();
    crate::install_process_font_source();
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
    let init_res = if let Some(archive) = init.checkpoint {
        init_from_checkpoint(script, &mut graph, &archive.checkpoint).map(|()| {
            if post_restore_reset {
                pen::read::reset_script_state(2);
            }
            archive.extras.clone()
        })
    } else {
        init_editor(
            script,
            &mut graph,
            init.source.unwrap_or(DocumentSource::Empty),
        )
    };
    let extras = match init_res {
        Ok(extras) => extras,
        Err(err) => {
            let _ = init.ready_tx.send(Err(err.clone()));
            return Some(Err(err));
        }
    };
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
    let fonts = extras.fonts.iter().cloned();
    let fonts = fonts.map(|font| (font.family, font.style, font.data));
    if let Err(err) = core_font_host::register_document_fonts(fonts) {
        let _ = init.ready_tx.send(Err(err.clone()));
        return Some(Err(err));
    }
    let mut measure_layout = LayoutState::default();
    if let Err(err) = measurer.measure_document_text(&mut graph, &mut measure_layout) {
        let _ = init.ready_tx.send(Err(err.clone()));
        return Some(Err(err));
    }
    if let Err(err) = sync_session_fonts(script) {
        let _ = init.ready_tx.send(Err(err.clone()));
        return Some(Err(err));
    }
    core_editor::edit_scope::reset();
    let _ = graph.drain();
    let _ = init.ready_tx.send(Ok(()));
    let mut history = SessionHistory {
        browser: init.browser.take(),
        image_ai: init.image_ai.take(),
        extras,
        ..SessionHistory::default()
    };
    while let Ok(msg) = init.rx.recv() {
        match msg {
            HostMsg::Call(req, target_page, reply_tx) => {
                let reply = run_actor_request(
                    script,
                    &mut graph,
                    &mut history,
                    &req,
                    target_page.as_deref(),
                );
                let _ = reply_tx.send(reply);
            }
            HostMsg::Dump(dump_tx) => {
                // TS's `dumpGraphState` reads stored state, not a fresh read: the dump does not
                // flush pending layout.
                let dump =
                    core_editor::edit_scope::suspend(|| dump_graph_state(script, &mut graph));
                let _ = dump_tx.send(dump);
            }
            HostMsg::Describe(meta_tx) => {
                let utf16 = |text: &JsString| String::from_utf16_lossy(&text.0);
                let current = current_page(script, &graph)
                    .map(|id| utf16(&id))
                    .unwrap_or_default();
                let pages: Vec<PageRef> = graph
                    .get_pages(false)
                    .iter()
                    .map(|id| {
                        let name = graph
                            .node(id)
                            .and_then(|node| node.name.value().map(utf16))
                            .unwrap_or_default();
                        PageRef {
                            id: utf16(id),
                            name,
                        }
                    })
                    .collect();
                let current_page_name = pages
                    .iter()
                    .find(|page| page.id == current)
                    .map(|page| page.name.clone())
                    .unwrap_or_default();
                let meta = DocumentMeta {
                    pages,
                    current_page_id: current,
                    current_page_name,
                    dirty: !history.undo.is_empty(),
                };
                let _ = meta_tx.send(meta);
            }
            HostMsg::Export {
                format,
                name,
                reply,
            } => {
                let result = fresh_read(script, &mut graph).and_then(|()| {
                    let (shape_text, digests) =
                        core_export::fig_write_runtime(Some(core_font_host::process_host()?));
                    let digests = digests(&graph);
                    if format == "fig" {
                        return core_editor::e9::write_fig_bytes_with_fonts(
                            &graph,
                            &name,
                            None,
                            &history.extras.fonts,
                            &*shape_text,
                            digests,
                        );
                    }
                    core_editor::e9::write_document_bytes_with_preview(
                        &mut graph,
                        &format,
                        Some(&name),
                        None,
                        Some(&*shape_text),
                        None,
                        Some(digests),
                    )
                    .map(|(bytes, _warnings)| bytes)
                });
                let _ = reply.send(result);
            }
            HostMsg::SwitchPage { page_id, reply } => {
                let outcome = switch_editor_page(script, &mut graph, &page_id);
                let _ = reply.send(outcome);
            }
            HostMsg::Shutdown => break,
        }
    }
    Some(Ok("null".to_owned()))
}

fn figma_current_page_id(script: &mut Script, graph: &mut Graph) -> Option<String> {
    let op: Vec<(Vec<u16>, js_json::Json)> = vec![(
        "prop".encode_utf16().collect(),
        js_json::Json::Str("currentPageId".encode_utf16().collect()),
    )];
    let raw = run_op(script, graph, "figmaGet", &op)?.ok()?;
    serde_json::from_str::<String>(&raw).ok()
}

fn set_figma_current_page(
    script: &mut Script,
    graph: &mut Graph,
    page_id: &str,
) -> Result<(), String> {
    let op: Vec<(Vec<u16>, js_json::Json)> = vec![
        (
            "prop".encode_utf16().collect(),
            js_json::Json::Str("currentPage".encode_utf16().collect()),
        ),
        (
            "value".encode_utf16().collect(),
            js_json::Json::Obj(vec![(
                "$node".encode_utf16().collect(),
                js_json::Json::Str(page_id.encode_utf16().collect()),
            )]),
        ),
    ];
    match run_op(script, graph, "figmaSet", &op) {
        Some(Ok(_)) => Ok(()),
        Some(Err(error)) => Err(strip_error(&error)),
        None => Err("figmaSet not handled".to_owned()),
    }
}

fn editor_current_page_id(script: &mut Script) -> Option<String> {
    core_editor::driver::with_editor(script, |editor| Ok(editor.state.current_page_id.clone()))
        .ok()
        .map(|id| String::from_utf16_lossy(&id.0))
}

fn set_editor_current_page(script: &mut Script, page_id: &str) -> Result<(), String> {
    core_editor::driver::with_editor(script, |editor| {
        editor.state.current_page_id = JsString(page_id.encode_utf16().collect());
        Ok::<(), String>(())
    })
    .map_err(|error| strip_error(&error))
}

/// The selection on screen, which `makeFigmaFromStore` hands each call; it belongs to the page on
/// screen, so a call on another page starts with none.
fn seed_selection(script: &mut Script, graph: &mut Graph, other_page: bool) -> Vec<JsString> {
    core_editor::driver::with_editor(script, |editor| {
        let page = &editor.state.current_page_id;
        let mut shown = editor.state.selected_ids.clone();
        shown.retain(|id| !other_page && graph.is_descendant(id, page));
        editor.seed_figma_selection(graph, &shown)?;
        Ok(shown)
    })
    .unwrap_or_default()
}

/// `onSelectionChange`: layers a tool selected are selected on screen.
fn show_selection(script: &mut Script, graph: &Graph, seeded: &[JsString]) {
    let _ = core_editor::driver::with_editor(script, |editor| {
        let selected = editor.figma_selection()?;
        if selected != seeded {
            editor.select(graph, &selected, false)?;
        }
        Ok(())
    });
}

fn is_page_switch_request(req: &ToolCallRequest) -> bool {
    if req.command != "tool" {
        return false;
    }
    match req.args.get("name").and_then(Value::as_str) {
        Some("page") => {
            req.args
                .get("args")
                .and_then(|args| args.get("action"))
                .and_then(Value::as_str)
                == Some("switch")
        }
        Some("switch_page") => true,
        _ => false,
    }
}

/// Runs one tool request against a document actor, temporarily setting the editor and Figma API
/// current page to `target_page` when the resolved automation target names a different page.
fn run_actor_request(
    script: &mut Script,
    graph: &mut Graph,
    history: &mut SessionHistory,
    req: &ToolCallRequest,
    target_page: Option<&str>,
) -> ToolCallReply {
    if req.is_cancelled() {
        return ToolCallReply::err("Request cancelled");
    }
    let limited;
    let req = if req.args.as_object().is_some_and(shares_only_selection) {
        let selected = core_editor::driver::with_editor(script, |editor| {
            Ok(editor.state.selected_ids.clone())
        });
        let page = editor_current_page_id(script);
        match selected
            .map_err(|error| strip_error(&error))
            .and_then(|ids| limit_to_selection(graph, &ids, page.as_deref(), req))
        {
            Ok(call) => limited = call,
            Err(message) => return ToolCallReply::err(message),
        }
        &limited
    } else {
        req
    };
    let previous_editor_page = editor_current_page_id(script);
    let previous_figma_page = figma_current_page_id(script, graph);
    let mut switched = false;
    if let Some(page_id) = target_page.filter(|page| !page.is_empty()) {
        let page = JsString(page_id.encode_utf16().collect());
        let differs = previous_editor_page.as_deref() != Some(page_id)
            || previous_figma_page.as_deref() != Some(page_id);
        if differs {
            if graph.node(&page).is_none() {
                return ToolCallReply::err(format!("Page \"{page_id}\" not found"));
            }
            if let Err(error) = set_editor_current_page(script, page_id) {
                return ToolCallReply::err(error);
            }
            if let Err(error) = set_figma_current_page(script, graph, page_id) {
                if let Some(previous) = previous_editor_page.as_deref() {
                    let _ = set_editor_current_page(script, previous);
                }
                return ToolCallReply::err(error);
            }
            switched = true;
        }
    }
    let page_before_call = editor_current_page_id(script);
    let seeded = seed_selection(script, graph, switched);
    let reply = if req.command == "oracle_ui_state" {
        // App state a recording produced with real input that no RPC creates: an editor-made
        // step on top, or vector edit mode. Test-only; never sent to the app.
        if matches!(
            req.args.get("vectorEdit").and_then(Value::as_bool),
            Some(true)
        ) {
            history.vector_edit = true;
        }
        if let Some(label) = req.args.get("editorStep").and_then(Value::as_str) {
            let before = capture_graph_checkpoint(graph);
            history.record(label.to_owned(), before);
        }
        ToolCallReply::ok(Value::Null)
    } else {
        let write_label = write_call_label(req);
        let before = write_label
            .as_ref()
            .map(|_| scene_graph::scene::checkpoint::capture_graph_checkpoint(graph));
        // Fonts another session loaded since this one's last request are visible before this
        // request reads the session's font state.
        let _ = sync_session_fonts(script);
        let reply = handle_request(script, graph, history, req);
        if let (Some(label), Some(before)) = (write_label, before)
            && reply.ok
        {
            history.record(label, before);
        }
        // Every path that loads fonts (export, import, render, glyph measurer, raster) loaded
        // them on the process host; keep the session's E10 font state in step.
        let _ = sync_session_fonts(script);
        reply
    };
    if is_page_switch_request(req) && reply.ok {
        // `onPageChange` (`figma-factory.ts`): the editor goes to the page the tool went to.
        if let Some(page) = figma_current_page_id(script, graph) {
            let _ = set_editor_current_page(script, &page);
        }
    }
    let page_after_call = editor_current_page_id(script);
    let changed_page = page_after_call != page_before_call;
    if !switched && !changed_page {
        show_selection(script, graph, &seeded);
    }
    if is_page_switch_request(req) || changed_page {
        // The call intentionally changed the current page (or is a page switch targeting the
        // page we temporarily set): keep that page and keep the Figma API in step with it.
        if let Some(after) = page_after_call.as_deref() {
            let figma_after = figma_current_page_id(script, graph);
            if figma_after.as_deref() != Some(after) {
                let _ = set_figma_current_page(script, graph, after);
            }
        }
    } else if switched {
        if let Some(previous) = previous_figma_page.as_deref() {
            let _ = set_figma_current_page(script, graph, previous);
        }
        if let Some(previous) = previous_editor_page.as_deref() {
            let _ = set_editor_current_page(script, previous);
        }
    }
    reply
}

/// `ToolHost` backed by the Rust `core-editor` (E10/E11) running on an actor thread.
pub struct EditorToolHost {
    tx: mpsc::Sender<HostMsg>,
    handle: Option<thread::JoinHandle<()>>,
}

impl EditorToolHost {
    pub fn new(source: DocumentSource) -> Result<Self, String> {
        let post_restore_reset = source.is_fig();
        let (tx, handle) =
            spawn_session(Some(source), None, post_restore_reset, false, None, None)?;
        Ok(Self {
            tx,
            handle: Some(handle),
        })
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
        if let Err(mpsc::SendError(HostMsg::Call(_, _, reply))) =
            self.tx.send(HostMsg::Call(request, None, reply))
        {
            let _ = reply.send(ToolCallReply::err("EditorToolHost disconnected"));
        }
    }
}

enum RunnerMsg {
    StartSession {
        file: Option<PathBuf>,
        browser: Option<SharedBrowserApp>,
        image_ai: Option<SharedImageAiApp>,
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
            let mut cache: HashMap<PathBuf, std::sync::Arc<LoadedArchive>> = HashMap::new();
            while let Ok(msg) = rx.recv() {
                match msg {
                    RunnerMsg::StartSession {
                        file,
                        mut browser,
                        mut image_ai,
                        session_tx,
                    } => {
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
                                    std::sync::Arc::clone(cached)
                                } else {
                                    match load_checkpoint(&path) {
                                        Ok(loaded) => {
                                            let rc = std::sync::Arc::new(loaded);
                                            cache.insert(path, std::sync::Arc::clone(&rc));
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
                        let post_restore_reset = checkpoint.is_some();
                        match spawn_session(
                            source,
                            checkpoint,
                            post_restore_reset,
                            true,
                            browser.take(),
                            image_ai.take(),
                        ) {
                            Ok((host_tx, _handle)) => {
                                let _ = session_tx.send(Ok(host_tx));
                            }
                            Err(err) => {
                                let _ = session_tx.send(Err(err));
                            }
                        }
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
        self.start_session_with_apps(file, None, None)
    }

    /// Starts a replay session with the given app-side browser backend.
    pub fn start_session_with_browser(
        &self,
        file: Option<PathBuf>,
        browser: Option<Box<dyn crate::browser::BrowserApp>>,
    ) -> Result<EditorSessionHost, String> {
        self.start_session_with_apps(file, browser, None)
    }

    /// Starts a replay session with the given app-side browser and image AI backends.
    pub fn start_session_with_apps(
        &self,
        file: Option<PathBuf>,
        browser: Option<Box<dyn crate::browser::BrowserApp>>,
        image_ai: Option<Box<dyn crate::image_ai::ImageAiApp>>,
    ) -> Result<EditorSessionHost, String> {
        let (session_tx, session_rx) = mpsc::channel();
        self.tx
            .send(RunnerMsg::StartSession {
                file,
                browser: browser.map(|app| std::sync::Arc::new(std::sync::Mutex::new(app))),
                image_ai: image_ai.map(|app| std::sync::Arc::new(std::sync::Mutex::new(app))),
                session_tx,
            })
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
        if let Err(mpsc::SendError(HostMsg::Call(_, _, reply))) =
            self.tx.send(HostMsg::Call(request, None, reply))
        {
            let _ = reply.send(ToolCallReply::err("EditorSessionHost disconnected"));
        }
    }
}

fn load_checkpoint(path: &Path) -> Result<LoadedArchive, String> {
    // TS's `CachedEditorRunner` caches only `.fig` archives; a `.pen` is read per session.
    let DocumentSource::Fig { bytes, .. } = DocumentSource::from_path(path)? else {
        return Err(format!("{} is not a .fig archive", path.display()));
    };
    fig_session::reset_generated_ids();
    let (mut session, extras) = open_archive(&bytes)?;
    let mut layout_state = LayoutState::default();
    let _ = session
        .graph
        .apply_derived_layout_during(|graph| compute_all_layouts(&mut layout_state, graph, None));
    Ok(LoadedArchive {
        checkpoint: capture_graph_checkpoint(&session.graph),
        extras,
    })
}

fn init_from_checkpoint(
    script: &mut Script,
    g: &mut Graph,
    cp: &GraphCheckpoint,
) -> Result<(), String> {
    cp.restore(g).map_err(|e| format!("{e:?}"))?;
    // The cached checkpoint's graph is laid out as `loadDocument` lays out a file: this seeds the
    // session's flow memory from the graph as it was read.
    let mut layout_state = LayoutState::default();
    g.apply_derived_layout_during(|graph| compute_all_layouts(&mut layout_state, graph, None))?;

    let empty_op: Op<'_> = &[];
    run_op(script, g, "editorCreate", empty_op)
        .ok_or_else(|| "editorCreate not handled".to_owned())??;
    run_op(script, g, "toolsCreate", empty_op)
        .ok_or_else(|| "toolsCreate not handled".to_owned())??;
    Ok(())
}

/// A `.fig` with every page read.
fn open_archive(bytes: &[u8]) -> Result<(Session, FileExtras), String> {
    let opened = fig_session::records::read_archive(bytes, |_| ())?;
    let manifest = opened.fonts_json.as_deref();
    let fonts =
        manifest.map(|manifest| core_editor::e9::resolve_fig_fonts(manifest, &opened.fonts));
    let session = Session::open(opened.archive, Populate::All)?;
    let extras = FileExtras {
        diagnostics: session.diagnostics().to_vec(),
        fonts: fonts.unwrap_or_default(),
    };
    Ok((session, extras))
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

/// Reads the document into the editor's graph and answers what the reader could not use of it.
fn init_editor(
    script: &mut Script,
    g: &mut Graph,
    source: DocumentSource,
) -> Result<FileExtras, String> {
    let mut extras = FileExtras::default();
    match source {
        DocumentSource::Empty => {}
        DocumentSource::Pen { path, text } => {
            // The read lays the `.pen` out with `measureTextHeadlessly`'s measurer, where TS's
            // `measureTextNode` fires the un-awaited per-node `demandFace` calls.
            let _pen_read = core_font_host::begin_pen_read_demands();
            let absolute = std::path::absolute(&path).map_err(|error| error.to_string())?;
            let mut files = ConfinedFiles::new(&absolute);
            let name = absolute.to_string_lossy().into_owned();
            read_pen_document_with(g, Some(name), &text, &mut files)?;
            let mut layout_state = LayoutState::default();
            g.apply_derived_layout_during(|graph| {
                compute_all_layouts(&mut layout_state, graph, None)
            })?;
        }
        DocumentSource::Fig { bytes, .. } => {
            let (session, read) = open_archive(&bytes)?;
            extras = read;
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
    Ok(extras)
}

/// One automation edit's undo state: the label the app reports and the document before it.
#[derive(Default)]
struct SessionHistory {
    undo: Vec<(String, GraphCheckpoint)>,
    redo: Vec<(String, GraphCheckpoint)>,
    /// How many steps were ever recorded: `undo` stops growing at its limit.
    recorded: u64,
    /// Vector edit mode is open, as the person left it: the history refuses until they finish.
    vector_edit: bool,
    /// The app-side browser commands, when a webview backend is attached to this session.
    browser: Option<SharedBrowserApp>,
    /// The app-side image AI services, when attached to this session.
    image_ai: Option<SharedImageAiApp>,
    extras: FileExtras,
}

/// How many edits undo keeps (`DEFAULT_HISTORY_LIMIT`, `packages/scene-graph/src/undo.ts:45`).
const HISTORY_LIMIT: usize = 200;

impl SessionHistory {
    /// `pushUndoEntry(entry)` (`undo.ts:354`): the step on top, no redo, the oldest steps over the
    /// limit gone.
    fn record(&mut self, label: String, before: GraphCheckpoint) {
        self.undo.push((label, before));
        self.redo.clear();
        self.recorded += 1;
        let over = self.undo.len().saturating_sub(HISTORY_LIMIT);
        self.undo.drain(..over);
    }
}

/// Outcome of running one tool or history call through [`HostCallSession`].
#[derive(Debug, Clone)]
pub struct LiveCallResult {
    pub reply: ToolCallReply,
    /// True when the call changed the document (a succeeding write tool or an applied undo/redo).
    pub edited: bool,
    /// Automation undo label pushed by this call (`"Agent: <tool>"`), if any.
    pub undo_label: Option<String>,
    /// True when the editor's current page changed during the call.
    pub page_changed: bool,
    /// The editor's current page id after the call.
    pub current_page_id: Option<String>,
}

/// Page and dirty summary read from a live document session.
#[derive(Debug, Clone, Default)]
pub struct LiveDocumentMeta {
    pub pages: Vec<PageRef>,
    pub current_page_id: String,
    pub current_page_name: String,
    pub dirty: bool,
}

struct LiveCallInput {
    editor: Option<core_editor::Editor>,
    graph: Option<Graph>,
    history: SessionHistory,
    req: ToolCallRequest,
    target_page: Option<String>,
}

struct LiveCallOutput {
    editor: Option<core_editor::Editor>,
    graph: Option<Graph>,
    history: SessionHistory,
    result: LiveCallResult,
}

thread_local! {
    static LIVE_CALL_INPUT: RefCell<Option<LiveCallInput>> = const { RefCell::new(None) };
    static LIVE_CALL_OUTPUT: RefCell<Option<LiveCallOutput>> = const { RefCell::new(None) };
}

fn run_live_call_on_script(
    history: &mut SessionHistory,
    script: &mut Script,
    graph: &mut Graph,
    req: &ToolCallRequest,
    target_page: Option<&str>,
) -> LiveCallResult {
    if let Err(err) = configure_product_fonts() {
        return LiveCallResult {
            reply: ToolCallReply::err(err),
            edited: false,
            undo_label: None,
            page_changed: false,
            current_page_id: editor_current_page_id(script),
        };
    }
    let needs_tools =
        core_editor::driver::with_editor(script, |e| Ok(e.e8.api.is_none())).unwrap_or(false);
    if needs_tools {
        let empty_op: Op<'_> = &[];
        if let Some(Err(err)) = run_op(script, graph, "toolsCreate", empty_op) {
            return LiveCallResult {
                reply: ToolCallReply::err(strip_error(&err)),
                edited: false,
                undo_label: None,
                page_changed: false,
                current_page_id: editor_current_page_id(script),
            };
        }
    }
    let recorded_before = history.recorded;
    let before_page = editor_current_page_id(script);
    let measurer = crate::font_host::Measurer::new();
    let listening = core_editor::edit_scope::listen();
    let reply = run_actor_request(script, graph, history, req, target_page);
    // `runMutationWithLayout`: the app lays an edit out once the fonts of its text are here. What cannot be laid out
    // waits for the next read, as it does without this.
    if reply.ok && measurer.is_ok() {
        let _ = fresh_read(script, graph);
    }
    drop((listening, measurer));
    let after_page = editor_current_page_id(script);
    let page_changed = after_page != before_page;
    let is_history = req.command == "undo" || req.command == "redo";
    let history_applied = is_history
        && reply.ok
        && reply
            .result
            .as_ref()
            .and_then(|v| v.get("applied"))
            .and_then(Value::as_bool)
            .unwrap_or(false);
    let pushed = if !is_history && history.recorded > recorded_before && reply.ok {
        history.undo.last().map(|(label, _)| label.clone())
    } else {
        None
    };
    let edited = history_applied || pushed.is_some();
    LiveCallResult {
        reply,
        edited,
        undo_label: pushed,
        page_changed,
        current_page_id: after_page,
    }
}

fn live_ops(
    script: &mut Script,
    _runner_graph: &mut Graph,
    name: &str,
    _op: Op<'_>,
) -> Option<Result<String, String>> {
    if name != "mcpLive" {
        return None;
    }
    let Some(mut input) = LIVE_CALL_INPUT.with(|cell| cell.borrow_mut().take()) else {
        return Some(Err("mcpLive already consumed".to_owned()));
    };
    let Some(mut graph) = input.graph.take() else {
        return Some(Err("mcpLive missing graph".to_owned()));
    };
    core_editor::driver::swap_editor(script, &mut input.editor);
    let result = run_live_call_on_script(
        &mut input.history,
        script,
        &mut graph,
        &input.req,
        input.target_page.as_deref(),
    );
    core_editor::driver::swap_editor(script, &mut input.editor);
    LIVE_CALL_OUTPUT.with(|cell| {
        *cell.borrow_mut() = Some(LiveCallOutput {
            editor: input.editor,
            graph: Some(graph),
            history: input.history,
            result,
        });
    });
    Some(Ok("null".to_owned()))
}

/// Per-document automation session that reuses the exact `run_actor_request` -> `handle_request`
/// path exercised by the MCP transcript suite without pinning oracle clock, random seed, or ids.
#[derive(Default)]
pub struct HostCallSession {
    history: SessionHistory,
    last_editor_changes: Option<u64>,
}

impl HostCallSession {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn is_dirty(&self) -> bool {
        !self.history.undo.is_empty()
    }

    pub fn set_vector_edit(&mut self, active: bool) {
        self.history.vector_edit = active;
    }

    /// Attaches the app-side browser commands (the desktop webview + editor).
    pub fn set_browser_app(&mut self, app: Option<Box<dyn crate::browser::BrowserApp>>) {
        self.history.browser = app.map(|app| std::sync::Arc::new(std::sync::Mutex::new(app)));
    }

    /// Attaches the app-side image AI services (HTTP, keys, preferences, prepare engine).
    pub fn set_image_ai_app(&mut self, app: Option<Box<dyn crate::image_ai::ImageAiApp>>) {
        self.history.image_ai = app.map(|app| std::sync::Arc::new(std::sync::Mutex::new(app)));
    }

    /// Records a human editor edit so a subsequent MCP `history` undo refuses with TS's message.
    pub fn note_editor_change(&mut self, label: impl Into<String>, before: GraphCheckpoint) {
        self.history.record(label.into(), before);
    }

    /// Executes one RPC/tool request directly against an owned `Editor` and `Graph` via
    /// `core_editor::driver::swap_editor` (zero editor or graph cloning).
    pub fn execute_owned(
        &mut self,
        editor: core_editor::Editor,
        graph: Graph,
        req: &ToolCallRequest,
        target_page: Option<&str>,
    ) -> (core_editor::Editor, Graph, LiveCallResult) {
        let current_changes = editor.undo.changes();
        if let Some(prev) = self.last_editor_changes
            && current_changes > prev
        {
            self.history
                .record("Edit".to_owned(), capture_graph_checkpoint(&graph));
        }
        let history = std::mem::take(&mut self.history);
        LIVE_CALL_INPUT.with(|cell| {
            *cell.borrow_mut() = Some(LiveCallInput {
                editor: Some(editor),
                graph: Some(graph),
                history,
                req: req.clone(),
                target_page: target_page.map(str::to_owned),
            });
        });
        let script_res = run_graph_script_with(r#"[{"op":"mcpLive"}]"#, live_ops);
        let output = LIVE_CALL_OUTPUT.with(|cell| cell.borrow_mut().take());
        let Some(output) = output else {
            // Reclaim owned editor and graph if `live_ops` exited early.
            let recovered = LIVE_CALL_INPUT.with(|cell| cell.borrow_mut().take());
            let err = script_res
                .err()
                .unwrap_or_else(|| "mcpLive produced no output".to_owned());
            if let Some(mut rec) = recovered {
                self.history = rec.history;
                let editor = rec.editor.take().expect("mcpLive editor missing");
                let graph = rec.graph.take().expect("mcpLive graph missing");
                self.last_editor_changes = Some(editor.undo.changes());
                return (
                    editor,
                    graph,
                    LiveCallResult {
                        reply: ToolCallReply::err(strip_error(&err)),
                        edited: false,
                        undo_label: None,
                        page_changed: false,
                        current_page_id: None,
                    },
                );
            }
            unreachable!("mcpLive lost owned editor and graph: {err}");
        };
        self.history = output.history;
        let editor = output.editor.expect("mcpLive editor missing");
        let graph = output.graph.expect("mcpLive graph missing");
        self.last_editor_changes = Some(editor.undo.changes());
        (editor, graph, output.result)
    }

    /// Executes one RPC/tool request against `script` and `graph` through the transcript host's
    /// exact `run_actor_request` -> `handle_request` pipeline.
    pub fn execute_with_script(
        &mut self,
        script: &mut Script,
        graph: &mut Graph,
        req: &ToolCallRequest,
        target_page: Option<&str>,
    ) -> LiveCallResult {
        run_live_call_on_script(&mut self.history, script, graph, req, target_page)
    }

    pub fn switch_page_with_script(
        &self,
        script: &mut Script,
        graph: &mut Graph,
        page_id: &str,
    ) -> Result<(), String> {
        switch_editor_page(script, graph, page_id)
    }

    pub fn describe_with_script(&self, script: &mut Script, graph: &Graph) -> LiveDocumentMeta {
        let utf16 = |text: &JsString| String::from_utf16_lossy(&text.0);
        let current = current_page(script, graph)
            .map(|id| utf16(&id))
            .unwrap_or_default();
        let pages: Vec<PageRef> = graph
            .get_pages(false)
            .iter()
            .map(|id| {
                let name = graph
                    .node(id)
                    .and_then(|node| node.name.value().map(utf16))
                    .unwrap_or_default();
                PageRef {
                    id: utf16(id),
                    name,
                }
            })
            .collect();
        let current_page_name = pages
            .iter()
            .find(|page| page.id == current)
            .map(|page| page.name.clone())
            .unwrap_or_default();
        LiveDocumentMeta {
            pages,
            current_page_id: current,
            current_page_name,
            dirty: !self.history.undo.is_empty(),
        }
    }
}

pub fn host_app_command_name(name: &str) -> bool {
    matches!(
        name,
        "document"
            | "save_file"
            | "open_file"
            | "new_document"
            | "close_file"
            | "activate_document"
            | "list_recent_files"
            | "get_settings"
            | "update_settings"
            | "agent_session_opened"
            | "agent_session_closed"
    )
}

struct RoutedCall {
    tab_id: String,
    target_page_id: String,
    target_page_name: String,
    actor_tx: mpsc::Sender<HostMsg>,
    request: ToolCallRequest,
    reply_tx: oneshot::Sender<ToolCallReply>,
    opened_for_call: bool,
    session_id: Option<String>,
    edits_document: bool,
}

struct SavedDocument {
    tab_id: String,
    page_id: String,
    page_name: String,
}

/// A refusal of the registry with the document named as the caller named it.
pub fn name_as_asked(message: String, args: &Map<String, Value>, local: Option<&str>) -> String {
    match (args.get("document_id").and_then(Value::as_str), local) {
        (Some(asked), Some(local)) => {
            message.replace(&format!("\"{local}\""), &format!("\"{asked}\""))
        }
        _ => message,
    }
}

/// `options.edit` for a forwarded call: only tools that change the document (or eval/script
/// provisionally) may open a document or remember the agent session (`handlers.ts`).
pub fn request_edits_document(req: &ToolCallRequest) -> bool {
    if req.command != "tool" {
        return false;
    }
    if matches!(
        req.args.get("name").and_then(Value::as_str),
        Some("eval" | "script")
    ) {
        return true;
    }
    write_call_label(req).is_some()
}

/// `callNamesNode` (`session-document.ts`): the call names an existing layer by id argument.
pub fn call_names_node(req: &ToolCallRequest) -> bool {
    const NODE_ID_FIELDS: [&str; 7] = [
        "id",
        "ids",
        "node_id",
        "node_ids",
        "parent_id",
        "root_id",
        "target_id",
    ];
    let record = if req.command == "tool"
        && let Some(nested) = req.args.get("args").and_then(Value::as_object)
    {
        Some(nested)
    } else {
        req.args.as_object()
    };
    let Some(record) = record else {
        return false;
    };
    NODE_ID_FIELDS.iter().any(|field| match record.get(*field) {
        Some(Value::String(id)) => !id.is_empty(),
        Some(Value::Array(ids)) => ids
            .iter()
            .any(|id| id.as_str().is_some_and(|id| !id.is_empty())),
        _ => false,
    })
}

/// `callFailed(result)`: a thrown error or an `{ error }` result means the edit did not land.
pub fn reply_call_failed(reply: &ToolCallReply) -> bool {
    !reply.ok
        || reply
            .result
            .as_ref()
            .and_then(|result| result.get("error"))
            .is_some_and(|error| !error.is_null())
}

/// Registry metadata for a document tab created by an untargeted edit while Home/New file is in
/// front. The actor replaces this pending page with the graph's real page as soon as it starts.
fn pending_blank_document_page(tab_id: &str) -> PageRef {
    PageRef {
        id: format!("pending:{tab_id}"),
        name: "Page 1".to_owned(),
    }
}

/// One multi-document tool session: the registry of tabs, preferences and recent files, plus one
/// editor actor (its own script, graph and history) per open document.
struct SessionManager {
    registry: DocumentRegistry,
    preferences: PreferencesState,
    recent: Vec<RecentDocument>,
    actors: HashMap<String, DocActor>,
    /// The app-side browser commands every document actor shares.
    browser: Option<SharedBrowserApp>,
    /// The app-side image AI runtime every document actor shares.
    image_ai: Option<SharedImageAiApp>,
    /// Registry tab id -> the automation-visible `doc-N`.
    display_ids: HashMap<String, String>,
    display_reverse: HashMap<String, String>,
    next_display: usize,
}

impl SessionManager {
    fn new(
        initial: DocActor,
        initial_blank: bool,
        initial_format: Option<String>,
        browser: Option<SharedBrowserApp>,
        image_ai: Option<SharedImageAiApp>,
    ) -> Result<Self, String> {
        let mut registry = DocumentRegistry::new();
        registry.blank_document_page = Some(pending_blank_document_page);
        let initial_tab = registry.create_tab(true);
        let mut actors = HashMap::new();
        let mut display_ids = HashMap::new();
        let mut display_reverse = HashMap::new();
        display_ids.insert(initial_tab.clone(), "doc-1".to_owned());
        display_reverse.insert("doc-1".to_owned(), initial_tab.clone());
        if let Ok(meta) = initial.ask_meta() {
            registry.set_tab_pages(&initial_tab, meta.pages.clone(), &meta.current_page_id);
            if let Some(tab) = registry.get_tab_mut(&initial_tab) {
                tab.dirty = meta.dirty;
                tab.blank = initial_blank && !meta.dirty;
                tab.source_format = initial_format;
            }
        }
        actors.insert(initial_tab, initial);
        Ok(Self {
            registry,
            preferences: PreferencesState::default(),
            recent: Vec::new(),
            actors,
            browser,
            image_ai,
            display_ids,
            display_reverse,
            next_display: 2,
        })
    }

    fn display_of(&self, tab_id: &str) -> String {
        self.display_ids
            .get(tab_id)
            .cloned()
            .unwrap_or_else(|| tab_id.to_owned())
    }

    fn assign_display(&mut self, tab_id: &str) -> String {
        let display = format!("doc-{}", self.next_display);
        self.next_display += 1;
        self.display_ids.insert(tab_id.to_owned(), display.clone());
        self.display_reverse
            .insert(display.clone(), tab_id.to_owned());
        display
    }

    fn tab_for_display(&self, id: &str) -> Option<String> {
        let stripped = id.strip_prefix("main:").unwrap_or(id);
        if let Some(tab) = self.display_reverse.get(stripped) {
            return Some(tab.clone());
        }
        if self.actors.contains_key(id) {
            return Some(id.to_owned());
        }
        None
    }

    fn active_meta(&mut self) -> Result<DocumentMeta, String> {
        let active = self.registry.active_tab_id().to_owned();
        let actor = self
            .actors
            .get(&active)
            .ok_or_else(|| "No active Pairdraw document".to_owned())?;
        let meta = actor.ask_meta()?;
        self.registry
            .set_tab_pages(&active, meta.pages.clone(), &meta.current_page_id);
        if let Some(tab) = self.registry.get_tab_mut(&active) {
            tab.dirty = meta.dirty;
        }
        Ok(meta)
    }

    fn sync_tab(&mut self, tab_id: &str) -> Result<DocumentMeta, String> {
        let meta = self
            .actors
            .get(tab_id)
            .ok_or_else(|| format!("Document \"{}\" not found", tab_id))?
            .ask_meta()?;
        self.registry
            .set_tab_pages(tab_id, meta.pages.clone(), &meta.current_page_id);
        if let Some(tab) = self.registry.get_tab_mut(tab_id) {
            tab.dirty = meta.dirty;
            tab.blank = tab.name == "Untitled"
                && tab.path.is_none()
                && tab.source_format.is_none()
                && !meta.dirty;
        }
        Ok(meta)
    }

    fn map_document_id(&self, id: Option<&str>) -> Option<String> {
        let id = id.filter(|value| !value.is_empty())?;
        let stripped = id.strip_prefix("main:").unwrap_or(id);
        if let Some(tab) = self.display_reverse.get(stripped) {
            return Some(tab.clone());
        }
        if self.actors.contains_key(id) {
            return Some(id.to_owned());
        }
        if let Some(local) = self.registry.local_document_id(id)
            && self.registry.get_tab(&local).is_some()
        {
            return Some(local);
        }
        Some(id.to_owned())
    }

    fn session_of(&self, args: &Map<String, Value>) -> (Option<String>, bool) {
        match args.get("agent").and_then(read_agent_session) {
            Some(agent) => (Some(agent.session), agent.client.as_deref() == Some("CLI")),
            None => (None, false),
        }
    }

    fn attach_caller(&mut self, args: &mut Map<String, Value>) {
        let (updated, _) = self
            .registry
            .attach_caller_value(&Value::Object(args.clone()));
        if let Value::Object(map) = updated {
            *args = map;
        }
    }

    fn recent_files_json(&self) -> Vec<Value> {
        self.recent
            .iter()
            .take(10)
            .filter_map(|document| match document {
                RecentDocument::Local {
                    path,
                    name,
                    updated_at,
                    ..
                } => Some(json!({"path": path, "name": name, "updated_at": updated_at})),
                RecentDocument::Storage { .. } => None,
            })
            .collect()
    }

    fn target_json(&self, tab_id: &str) -> Value {
        let tab = self.registry.get_tab(tab_id);
        let mut target = Map::new();
        target.insert(
            "documentId".to_owned(),
            Value::String(self.display_of(tab_id)),
        );
        target.insert(
            "documentName".to_owned(),
            Value::String(
                tab.map(|tab| tab.name.clone())
                    .unwrap_or_else(|| "Untitled".to_owned()),
            ),
        );
        if let Some(path) = tab
            .and_then(|tab| tab.path.as_deref())
            .filter(|path| !path.is_empty())
        {
            target.insert("path".to_owned(), Value::String(path.to_owned()));
        }
        let page_id = tab
            .map(|tab| tab.current_page_id.clone())
            .filter(|id| !id.is_empty())
            .unwrap_or_default();
        let page_name = tab
            .map(|tab| tab.current_page_name().to_owned())
            .unwrap_or_default();
        target.insert("pageId".to_owned(), Value::String(page_id));
        target.insert("pageName".to_owned(), Value::String(page_name));
        Value::Object(target)
    }

    /// The resolved automation target for a call, with the page it targeted rather than the
    /// tab's current page (a call can target another page explicitly, even one a later undo
    /// deletes).
    fn target_json_for_page(&self, tab_id: &str, page_id: &str, page_name: &str) -> Value {
        let mut target = self.target_json(tab_id);
        if !page_id.is_empty() {
            target["pageId"] = Value::String(page_id.to_owned());
            target["pageName"] = Value::String(page_name.to_owned());
        }
        target
    }

    fn target_reply(&self, tab_id: &str, entries: Vec<(&str, Value)>) -> ToolCallReply {
        self.target_reply_for_page(tab_id, None, entries)
    }

    fn target_reply_for_page(
        &self,
        tab_id: &str,
        page: Option<(&str, &str)>,
        entries: Vec<(&str, Value)>,
    ) -> ToolCallReply {
        let mut map = Map::new();
        for (key, value) in entries {
            map.insert(key.to_owned(), value);
        }
        let target = match page {
            Some((page_id, page_name)) => self.target_json_for_page(tab_id, page_id, page_name),
            None => self.target_json(tab_id),
        };
        map.insert("target".to_owned(), target);
        ToolCallReply::ok(Value::Object(map))
    }

    fn resolve_target(
        &mut self,
        args: &Map<String, Value>,
        options: ResolveOptions,
    ) -> Result<app_documents::registry::ResolvedTarget, String> {
        let document_id = self.map_document_id(args.get("document_id").and_then(Value::as_str));
        let page_id = args.get("page_id").and_then(Value::as_str);
        let session_tab = if document_id.is_none() {
            options.session_id.as_deref().and_then(|session| {
                match self.registry.session_document(session) {
                    SessionDocumentState::Open { tab_id, .. } => Some(tab_id),
                    _ => None,
                }
            })
        } else {
            None
        };
        let target_hint = document_id
            .as_deref()
            .and_then(|id| self.tab_for_display(id))
            .or(session_tab)
            .unwrap_or_else(|| self.registry.active_tab_id().to_owned());
        if self.actors.contains_key(&target_hint) {
            let _ = self.sync_tab(&target_hint);
        }
        self.registry
            .resolve_automation_target(document_id.as_deref(), page_id, &options)
    }

    fn open_actor_for(&self, path: &str) -> Result<DocActor, String> {
        let file = Path::new(path);
        if file.extension().and_then(|ext| ext.to_str()) == Some("fig") {
            let checkpoint = load_checkpoint(file)?;
            spawn_doc_actor(
                None,
                Some(std::sync::Arc::new(checkpoint)),
                true,
                false,
                self.browser.clone(),
                self.image_ai.clone(),
            )
        } else {
            let source = DocumentSource::from_path(file)?;
            spawn_doc_actor(
                Some(source),
                None,
                false,
                false,
                self.browser.clone(),
                self.image_ai.clone(),
            )
        }
    }

    /// `readerDiagnosticCounts` and `readerDiagnosticComponents` of an open document.
    fn reader_notes(&self, tab_id: &str) -> [Value; 2] {
        let info = self.actors.get(tab_id).and_then(|actor| actor.ask_info());
        let list = |name: &str| {
            let list = info.as_ref().and_then(|info| info.get(name));
            list.cloned().unwrap_or_else(|| Value::Array(Vec::new()))
        };
        [list("diagnostics"), list("diagnosticComponents")]
    }

    fn remember_opened(&mut self, tab_id: &str, session_id: Option<&str>, owns: bool) {
        if let Some(session) = session_id {
            self.registry
                .remember_session_document(session, tab_id, owns);
        }
    }

    fn open_document(&mut self, path: &str, session_id: Option<&str>) -> Result<String, String> {
        if let Some(existing) = self
            .registry
            .tabs()
            .iter()
            .find(|tab| tab.is_document() && tab.path.as_deref() == Some(path))
            .map(|tab| tab.id.clone())
        {
            self.registry.switch_tab(&existing);
            self.remember_opened(&existing, session_id, false);
            return Ok(existing);
        }
        let actor = self.open_actor_for(path)?;
        let active_tab = self
            .registry
            .active_tab()
            .filter(|tab| tab.is_document())
            .map(|tab| tab.id.clone());
        if let Some(active_id) = &active_tab {
            let _ = self.sync_tab(active_id);
        }
        let active_blank = active_tab.filter(|tab_id| {
            self.registry
                .get_tab(tab_id)
                .is_some_and(|tab| tab.blank && tab.path.is_none())
        });
        let tab_id = if let Some(tab_id) = active_blank {
            // Reuse the untouched blank tab, replacing its editor with the opened document.
            let old = self.actors.remove(&tab_id);
            drop(old);
            let meta = actor.ask_meta()?;
            self.actors.insert(tab_id.clone(), actor);
            self.registry
                .set_tab_pages(&tab_id, meta.pages, &meta.current_page_id);
            if let Some(tab) = self.registry.get_tab_mut(&tab_id) {
                tab.name = document_name_from_fig_path(path);
                tab.path = Some(path.to_owned());
                tab.blank = false;
                tab.source_format = Some(source_format_for_path(path));
                tab.dirty = meta.dirty;
            }
            self.registry.switch_tab(&tab_id);
            self.remember_opened(&tab_id, session_id, false);
            tab_id
        } else {
            let meta = actor.ask_meta()?;
            let tab_id = self.registry.create_tab(true);
            self.assign_display(&tab_id);
            self.actors.insert(tab_id.clone(), actor);
            self.registry
                .set_tab_pages(&tab_id, meta.pages, &meta.current_page_id);
            if let Some(tab) = self.registry.get_tab_mut(&tab_id) {
                tab.name = document_name_from_fig_path(path);
                tab.path = Some(path.to_owned());
                tab.blank = false;
                tab.source_format = Some(source_format_for_path(path));
                tab.dirty = meta.dirty;
            }
            self.remember_opened(&tab_id, session_id, false);
            tab_id
        };
        Ok(tab_id)
    }

    fn new_document(
        &mut self,
        path: Option<&str>,
        session_id: Option<&str>,
    ) -> Result<String, String> {
        let actor = spawn_doc_actor(
            Some(DocumentSource::Empty),
            None,
            false,
            false,
            self.browser.clone(),
            self.image_ai.clone(),
        )?;
        let meta = actor.ask_meta()?;
        let tab_id = self.registry.create_tab(true);
        self.assign_display(&tab_id);
        self.actors.insert(tab_id.clone(), actor);
        self.registry
            .set_tab_pages(&tab_id, meta.pages, &meta.current_page_id);
        if let Some(tab) = self.registry.get_tab_mut(&tab_id) {
            tab.name = "Untitled".to_owned();
            tab.path = None;
            tab.blank = true;
            tab.dirty = meta.dirty;
        }
        if let Some(path) = path {
            let name = document_name_from_fig_path(path);
            let format = if path.to_ascii_lowercase().ends_with(".pen") {
                "pen"
            } else {
                "fig"
            };
            let bytes = self
                .actors
                .get(&tab_id)
                .ok_or_else(|| "New document actor missing".to_owned())?
                .ask_export(format, &name)?;
            if let Some(parent) = Path::new(path).parent()
                && !parent.as_os_str().is_empty()
            {
                std::fs::create_dir_all(parent)
                    .map_err(|error| format!("Could not save \"{name}\": {error}"))?;
            }
            desktop_services::write_document_bytes(Path::new(path), &bytes)
                .map_err(|error| error.message)?;
            if let Some(tab) = self.registry.get_tab_mut(&tab_id) {
                tab.name = name;
                tab.path = Some(path.to_owned());
                tab.blank = false;
                tab.source_format = Some(source_format_for_path(path));
                tab.dirty = false;
            }
        }
        self.remember_opened(&tab_id, session_id, true);
        Ok(tab_id)
    }

    fn save_document(
        &mut self,
        args: &Map<String, Value>,
        session_id: Option<&str>,
        cli_facing: bool,
    ) -> Result<SavedDocument, String> {
        let options = ResolveOptions {
            edit: false,
            front_tab_id: None,
            session_id: session_id.map(str::to_owned),
            document_command: Some(DocumentCommand::Save),
            names_node: false,
            cli_facing,
            selection_only: false,
        };
        let target = self.resolve_target(args, options)?;
        self.sync_tab(&target.tab_id)?;
        let tab = self
            .registry
            .get_tab(&target.tab_id)
            .cloned()
            .ok_or_else(|| format!("Document \"{}\" not found", target.tab_id))?;
        let kind = tab.document_kind.clone();
        let requested = args
            .get("path")
            .and_then(Value::as_str)
            .filter(|path| !path.is_empty())
            .map(str::to_owned);
        let path = match requested.clone() {
            Some(path) => {
                assert_automation_save_destination(&path, &kind, tab.path.as_deref())?;
                path
            }
            None => {
                let Some(current) = tab.path.clone().filter(|path| !path.is_empty()) else {
                    return Err(unsaved_document_error(
                        &tab.name,
                        &kind,
                        tab.path.as_deref(),
                    ));
                };
                assert_automation_source_save_destination(&tab.name, &current, &kind)?;
                current
            }
        };
        let format = if path.to_ascii_lowercase().ends_with(".pen") {
            "pen"
        } else {
            "fig"
        };
        let name = document_name_from_fig_path(&path);
        let bytes = self
            .actors
            .get(&target.tab_id)
            .ok_or_else(|| format!("Document \"{}\" not found", target.tab_id))?
            .ask_export(format, &name)?;
        if let Some(parent) = Path::new(&path).parent()
            && !parent.as_os_str().is_empty()
        {
            std::fs::create_dir_all(parent)
                .map_err(|error| format!("Could not save \"{}\": {error}", tab.name))?;
        }
        desktop_services::write_document_bytes(Path::new(&path), &bytes)
            .map_err(|error| error.message)?;
        Ok(SavedDocument {
            tab_id: target.tab_id,
            page_id: target.page_id,
            page_name: target.page_name,
        })
    }

    fn close_document(
        &mut self,
        args: &Map<String, Value>,
        session_id: Option<&str>,
        cli_facing: bool,
    ) -> Result<(), String> {
        let options = ResolveOptions {
            edit: false,
            front_tab_id: None,
            session_id: session_id.map(str::to_owned),
            document_command: Some(DocumentCommand::Close),
            names_node: false,
            cli_facing,
            selection_only: false,
        };
        let target = self.resolve_target(args, options)?;
        let meta = self.sync_tab(&target.tab_id)?;
        let tab = self
            .registry
            .get_tab(&target.tab_id)
            .cloned()
            .ok_or_else(|| format!("Document \"{}\" not found", target.tab_id))?;
        let unsaved = args
            .get("unsaved")
            .and_then(Value::as_str)
            .unwrap_or("error");
        if meta.dirty {
            if unsaved == "error" {
                return Err(unsaved_close_error(&tab.name));
            }
            if unsaved == "save" {
                self.save_document(args, session_id, cli_facing)?;
            }
        }
        let known = session_id.map(|session| self.registry.session_document(session));
        self.registry.close_tab(&target.tab_id);
        self.actors.remove(&target.tab_id);
        if let (Some(session), Some(SessionDocumentState::Open { tab_id, .. })) =
            (session_id, known)
            && tab_id == target.tab_id
        {
            self.registry.mark_session_document_closed(session);
        }
        Ok(())
    }

    fn activate_document(&mut self, args: &Map<String, Value>) -> Result<String, String> {
        let document_id = args
            .get("document_id")
            .and_then(Value::as_str)
            .filter(|id| !id.is_empty())
            .ok_or_else(|| {
                "Invalid arguments for document:\n× Missing required argument \"document_id\"\n  → at document_id".to_owned()
            })?;
        let tab_id = self
            .tab_for_display(document_id)
            .ok_or_else(|| format!("Document \"{document_id}\" not found"))?;
        self.sync_tab(&tab_id)?;
        let tab = self
            .registry
            .get_tab(&tab_id)
            .cloned()
            .ok_or_else(|| format!("Document \"{document_id}\" not found"))?;
        if let Some(page_id) = args.get("page_id").and_then(Value::as_str) {
            if !tab.pages.iter().any(|page| page.id == page_id) {
                return Err(format!(
                    "Page \"{page_id}\" not found in document \"{}\"",
                    tab.id
                ));
            }
            let resolved = page_id.to_owned();
            if resolved != tab.current_page_id {
                let actor = self
                    .actors
                    .get(&tab_id)
                    .ok_or_else(|| format!("Document \"{document_id}\" not found"))?;
                actor.ask_switch_page(&resolved)?;
                self.sync_tab(&tab_id)?;
            }
        }
        self.registry.switch_tab(&tab_id);
        Ok(tab_id)
    }

    fn list_documents_reply(&mut self) -> ToolCallReply {
        let active = self.registry.active_tab_id().to_owned();
        let tabs: Vec<String> = self
            .registry
            .tabs()
            .iter()
            .filter(|tab| tab.is_document())
            .map(|tab| tab.id.clone())
            .collect();
        let mut documents = Vec::new();
        for tab_id in tabs {
            let meta = self.sync_tab(&tab_id).unwrap_or_default();
            let Some(tab) = self.registry.get_tab(&tab_id).cloned() else {
                continue;
            };
            let pages: Vec<Value> = meta
                .pages
                .iter()
                .map(|page| json!({"id": page.id, "name": page.name}))
                .collect();
            let mut document = Map::new();
            document.insert("id".to_owned(), Value::String(self.display_of(&tab_id)));
            document.insert("name".to_owned(), Value::String(tab.name));
            if let Some(path) = tab.path.filter(|path| !path.is_empty()) {
                document.insert("path".to_owned(), Value::String(path));
            }
            document.insert("active".to_owned(), Value::Bool(tab_id == active));
            document.insert(
                "current_page_id".to_owned(),
                Value::String(meta.current_page_id),
            );
            document.insert(
                "current_page_name".to_owned(),
                Value::String(meta.current_page_name),
            );
            document.insert("pages".to_owned(), Value::Array(pages));
            documents.push(Value::Object(document));
        }
        let mut out = Map::new();
        out.insert("documents".to_owned(), Value::Array(documents));
        ToolCallReply::ok(Value::Object(out))
    }

    fn handle_app_command(&mut self, name: &str, raw_args: &Map<String, Value>) -> ToolCallReply {
        let mut args = raw_args.clone();
        self.attach_caller(&mut args);
        let (session_id, cli_facing) = self.session_of(&args);
        let session_ref = session_id.as_deref();
        match name {
            "document" => {
                let action = args
                    .get("action")
                    .and_then(Value::as_str)
                    .unwrap_or_default();
                match action {
                    "open" => {
                        let Some(path) = args
                            .get("path")
                            .and_then(Value::as_str)
                            .filter(|path| !path.is_empty())
                        else {
                            return ToolCallReply::err(
                                "Invalid arguments for document:\n× Missing required argument \"path\"\n  → at path",
                            );
                        };
                        match self.open_document(path, session_ref) {
                            Ok(tab_id) => {
                                let mut out = Map::new();
                                out.insert("opened".to_owned(), Value::Bool(true));
                                out.insert("target".to_owned(), self.target_json(&tab_id));
                                let [counts, _] = self.reader_notes(&tab_id);
                                out.insert("diagnostics".to_owned(), counts);
                                ToolCallReply::ok(Value::Object(out))
                            }
                            Err(message) => ToolCallReply::err(message),
                        }
                    }
                    "new" => {
                        let path = args
                            .get("path")
                            .and_then(Value::as_str)
                            .filter(|path| !path.is_empty());
                        match self.new_document(path, session_ref) {
                            Ok(tab_id) => {
                                self.target_reply(&tab_id, vec![("created", Value::Bool(true))])
                            }
                            Err(message) => ToolCallReply::err(message),
                        }
                    }
                    "save" => match self.save_document(&args, session_ref, cli_facing) {
                        Ok(saved) => {
                            let mut entries = vec![("saved", Value::Bool(true))];
                            if let Some(path) = args
                                .get("path")
                                .and_then(Value::as_str)
                                .filter(|path| !path.is_empty())
                            {
                                entries.push(("path", Value::String(path.to_owned())));
                            }
                            self.target_reply_for_page(
                                &saved.tab_id,
                                Some((&saved.page_id, &saved.page_name)),
                                entries,
                            )
                        }
                        Err(message) => ToolCallReply::err(message),
                    },
                    "close" => match self.close_document(&args, session_ref, cli_facing) {
                        Ok(()) => ToolCallReply::ok(json!({"closed": true})),
                        Err(message) => ToolCallReply::err(message),
                    },
                    "activate" => {
                        if args.get("document_id").and_then(Value::as_str).is_none() {
                            return ToolCallReply::err(
                                "Invalid arguments for document:\n× Missing required argument \"document_id\"\n  → at document_id",
                            );
                        }
                        match self.activate_document(&args) {
                            Ok(tab_id) => {
                                self.target_reply(&tab_id, vec![("activated", Value::Bool(true))])
                            }
                            Err(message) => ToolCallReply::err(message),
                        }
                    }
                    "recent" => {
                        let mut out = Map::new();
                        out.insert("files".to_owned(), Value::Array(self.recent_files_json()));
                        ToolCallReply::ok(Value::Object(out))
                    }
                    other => ToolCallReply::err(format!("Unknown document action: {other}")),
                }
            }
            "open_file" => {
                let Some(path) = args
                    .get("path")
                    .and_then(Value::as_str)
                    .filter(|path| !path.is_empty())
                else {
                    return ToolCallReply::err("Missing \"path\" in args");
                };
                match self.open_document(path, session_ref) {
                    Ok(tab_id) => {
                        let mut out = Map::new();
                        out.insert("opened".to_owned(), Value::Bool(true));
                        out.insert("target".to_owned(), self.target_json(&tab_id));
                        let [counts, components] = self.reader_notes(&tab_id);
                        out.insert("diagnostics".to_owned(), counts);
                        out.insert("diagnosticComponents".to_owned(), components);
                        ToolCallReply::ok(Value::Object(out))
                    }
                    Err(message) => ToolCallReply::err(message),
                }
            }
            "new_document" => {
                let path = args
                    .get("path")
                    .and_then(Value::as_str)
                    .filter(|path| !path.is_empty());
                match self.new_document(path, session_ref) {
                    Ok(tab_id) => self.target_reply(&tab_id, vec![("created", Value::Bool(true))]),
                    Err(message) => ToolCallReply::err(message),
                }
            }
            "save_file" => match self.save_document(&args, session_ref, cli_facing) {
                Ok(saved) => {
                    let mut entries = vec![("saved", Value::Bool(true))];
                    if let Some(path) = args
                        .get("path")
                        .and_then(Value::as_str)
                        .filter(|path| !path.is_empty())
                    {
                        entries.push(("path", Value::String(path.to_owned())));
                    }
                    self.target_reply_for_page(
                        &saved.tab_id,
                        Some((&saved.page_id, &saved.page_name)),
                        entries,
                    )
                }
                Err(message) => ToolCallReply::err(message),
            },
            "close_file" => match self.close_document(&args, session_ref, cli_facing) {
                Ok(()) => ToolCallReply::ok(json!({"closed": true})),
                Err(message) => ToolCallReply::err(message),
            },
            "activate_document" => match self.activate_document(&args) {
                Ok(tab_id) => self.target_reply(&tab_id, vec![("activated", Value::Bool(true))]),
                Err(message) => ToolCallReply::err(message),
            },
            "list_recent_files" => {
                let mut out = Map::new();
                out.insert("files".to_owned(), Value::Array(self.recent_files_json()));
                ToolCallReply::ok(Value::Object(out))
            }
            "get_settings" => {
                let mut out = Map::new();
                out.insert(
                    "settings".to_owned(),
                    self.preferences.read_automation_settings(),
                );
                ToolCallReply::ok(Value::Object(out))
            }
            "update_settings" => {
                let settings = match args.get("settings") {
                    None | Some(Value::Null) => Value::Object(Map::new()),
                    Some(value) => value.clone(),
                };
                match self.preferences.update_automation_settings(&settings) {
                    Ok(_) => {
                        let mut out = Map::new();
                        out.insert("updated".to_owned(), settings);
                        ToolCallReply::ok(Value::Object(out))
                    }
                    Err(message) => ToolCallReply::err(message),
                }
            }
            "agent_session_opened" => {
                if let Some(session) = read_agent_session(&Value::Object(args.clone())) {
                    self.registry.agent_session_opened(&session);
                }
                ToolCallReply::ok(Value::Null)
            }
            "agent_session_closed" => {
                if let Some(session) = args.get("session").and_then(Value::as_str) {
                    self.registry.end_agent_session(session);
                }
                ToolCallReply::ok(Value::Null)
            }
            other => ToolCallReply::err(format!("Unported: {other}")),
        }
    }

    fn handle_call(
        &mut self,
        req: ToolCallRequest,
        reply_tx: oneshot::Sender<ToolCallReply>,
    ) -> Option<RoutedCall> {
        let command = req.command.clone();
        if command == "list_documents" {
            let _ = reply_tx.send(self.list_documents_reply());
            return None;
        }
        if host_app_command_name(&command) {
            let args = req.args.as_object().cloned().unwrap_or_default();
            let reply = self.handle_app_command(&command, &args);
            let _ = reply_tx.send(reply);
            return None;
        }
        if command == "tool"
            && let Some(tool_name) = req.args.get("name").and_then(Value::as_str)
            && host_app_command_name(tool_name)
        {
            let mut raw_args = req
                .args
                .get("args")
                .and_then(Value::as_object)
                .cloned()
                .unwrap_or_default();
            if let Some(doc_id) = req.args.get("document_id") {
                raw_args.insert("document_id".to_owned(), doc_id.clone());
            }
            if let Some(page_id) = req.args.get("page_id") {
                raw_args.insert("page_id".to_owned(), page_id.clone());
            }
            if let Some(agent) = req.args.get("agent") {
                raw_args.insert("agent".to_owned(), agent.clone());
            }
            let reply = self.handle_app_command(tool_name, &raw_args);
            let _ = reply_tx.send(reply);
            return None;
        }
        let mut route_args = req.args.as_object().cloned().unwrap_or_default();
        self.attach_caller(&mut route_args);
        let selection_only = shares_only_selection(&route_args);
        let (session_id, cli_facing) = self.session_of(&route_args);
        // The shared selection is the one in front, whatever the session worked on before.
        let session_id = session_id.filter(|_| !selection_only);
        let document_id =
            self.map_document_id(route_args.get("document_id").and_then(Value::as_str));
        let page_id = route_args.get("page_id").and_then(Value::as_str);
        // Tool calls can add or switch pages since the tab last synced; refresh the target
        // document's pages before resolving an explicit page_id or current page. An untargeted
        // call can resolve to the session's bound document, which may not be the active tab.
        let session_tab = if document_id.is_none() {
            session_id.as_deref().and_then(|session| {
                match self.registry.session_document(session) {
                    SessionDocumentState::Open { tab_id, .. } => Some(tab_id),
                    _ => None,
                }
            })
        } else {
            None
        };
        let target_hint = document_id
            .as_deref()
            .and_then(|id| self.tab_for_display(id))
            .or(session_tab)
            .unwrap_or_else(|| self.registry.active_tab_id().to_owned());
        if self.actors.contains_key(&target_hint) {
            let _ = self.sync_tab(&target_hint);
        }
        let edits_document = request_edits_document(&req);
        let options = ResolveOptions {
            edit: edits_document,
            front_tab_id: None,
            session_id: session_id.clone(),
            document_command: None,
            names_node: call_names_node(&req),
            cli_facing,
            selection_only,
        };
        let before_tabs: HashSet<String> = self
            .registry
            .tabs()
            .iter()
            .map(|tab| tab.id.clone())
            .collect();
        let resolved =
            match self
                .registry
                .resolve_automation_target(document_id.as_deref(), page_id, &options)
            {
                Ok(target) => target,
                Err(message) => {
                    // The shared registry mirrors TS, which creates a provisional tab before page
                    // validation can throw; the host rolls any such new tab back on resolution errors.
                    let created: Vec<String> = self
                        .registry
                        .tabs()
                        .iter()
                        .filter(|tab| !before_tabs.contains(&tab.id))
                        .map(|tab| tab.id.clone())
                        .collect();
                    for tab_id in created {
                        self.registry.close_tab(&tab_id);
                    }
                    let message = name_as_asked(message, &route_args, document_id.as_deref());
                    let _ = reply_tx.send(ToolCallReply::err(message));
                    return None;
                }
            };
        let tab_id = resolved.tab_id;
        let mut target_page_id = resolved.page_id;
        let mut target_page_name = resolved.page_name.clone();
        if resolved.opened_for_call {
            // Home/New file in front: the registry created a document tab for this edit, so it
            // needs its own editor actor now. A refused call drops the tab again.
            let actor = match spawn_doc_actor(
                Some(DocumentSource::Empty),
                None,
                false,
                false,
                self.browser.clone(),
                self.image_ai.clone(),
            ) {
                Ok(actor) => actor,
                Err(message) => {
                    self.registry.close_tab(&tab_id);
                    let _ = reply_tx.send(ToolCallReply::err(message));
                    return None;
                }
            };
            let meta = match actor.ask_meta() {
                Ok(meta) => meta,
                Err(message) => {
                    self.registry.close_tab(&tab_id);
                    let _ = reply_tx.send(ToolCallReply::err(message));
                    return None;
                }
            };
            self.assign_display(&tab_id);
            self.actors.insert(tab_id.clone(), actor);
            self.registry
                .set_tab_pages(&tab_id, meta.pages.clone(), &meta.current_page_id);
            if let Some(tab) = self.registry.get_tab_mut(&tab_id) {
                tab.name = "Untitled".to_owned();
                tab.path = None;
                tab.blank = !meta.dirty;
                tab.source_format = None;
                tab.dirty = meta.dirty;
            }
            target_page_id = meta.current_page_id;
            target_page_name = meta
                .pages
                .iter()
                .find(|page| page.id == target_page_id)
                .map(|page| page.name.clone())
                .unwrap_or_default();
        }
        let Some(actor) = self.actors.get(&tab_id) else {
            if resolved.opened_for_call {
                self.registry.close_tab(&tab_id);
            }
            let reply = ToolCallReply::err("No active Pairdraw document");
            let _ = reply_tx.send(reply);
            return None;
        };
        Some(RoutedCall {
            tab_id,
            target_page_id,
            target_page_name,
            actor_tx: actor.tx.clone(),
            request: req,
            reply_tx,
            opened_for_call: resolved.opened_for_call,
            session_id,
            edits_document,
        })
    }
}

pub fn source_format_for_path(path: &str) -> String {
    if path.to_ascii_lowercase().ends_with(".pen") {
        "pen".to_owned()
    } else {
        "fig".to_owned()
    }
}

fn manager_main(mut init: ActorInit) {
    let initial_blank = init.checkpoint.is_none()
        && matches!(init.source.as_ref(), None | Some(DocumentSource::Empty));
    let initial_format = match init.source.as_ref() {
        Some(DocumentSource::Fig { .. }) => Some("fig".to_owned()),
        Some(DocumentSource::Pen { .. }) => Some("pen".to_owned()),
        Some(DocumentSource::Empty) => None,
        None if init.checkpoint.is_some() => Some("fig".to_owned()),
        None => None,
    };
    let browser = init.browser.take();
    let image_ai = init.image_ai.take();
    let initial = spawn_doc_actor(
        init.source.take(),
        init.checkpoint.take(),
        init.post_restore_reset,
        init.reset_fonts,
        browser.clone(),
        image_ai.clone(),
    );
    let actor = match initial {
        Ok(actor) => actor,
        Err(err) => {
            let _ = init.ready_tx.send(Err(err));
            return;
        }
    };
    let mut manager =
        match SessionManager::new(actor, initial_blank, initial_format, browser, image_ai) {
            Ok(manager) => manager,
            Err(err) => {
                let _ = init.ready_tx.send(Err(err));
                return;
            }
        };
    let _ = init.ready_tx.send(Ok(()));
    while let Ok(msg) = init.rx.recv() {
        match msg {
            HostMsg::Call(req, _, reply_tx) => {
                if req.is_cancelled() {
                    let _ = reply_tx.send(ToolCallReply::err("Request cancelled"));
                    continue;
                }
                if let Some(RoutedCall {
                    tab_id,
                    target_page_id,
                    target_page_name,
                    actor_tx,
                    request: req,
                    reply_tx,
                    opened_for_call,
                    session_id,
                    edits_document,
                }) = manager.handle_call(req, reply_tx)
                {
                    // The app runs every tool call on one thread, so a call forwarded to one
                    // document's actor completes before the next request is dispatched to any
                    // other document's actor.
                    let history = matches!(req.command.as_str(), "undo" | "redo");
                    let reads = core_rpc::COMMANDS.contains(&req.command.as_str());
                    let (actor_reply_tx, actor_reply_rx) = oneshot::channel();
                    let mut reply = match actor_tx.send(HostMsg::Call(
                        req,
                        Some(target_page_id.clone()),
                        actor_reply_tx,
                    )) {
                        Ok(()) => actor_reply_rx
                            .blocking_recv()
                            .unwrap_or_else(|_| ToolCallReply::err("document actor disconnected")),
                        Err(_) => ToolCallReply::err("document actor disconnected"),
                    };
                    let failed = reply_call_failed(&reply);
                    if history && reply.ok {
                        let _ = manager.sync_tab(&tab_id);
                        let target = manager.target_json_for_page(
                            &tab_id,
                            &target_page_id,
                            &target_page_name,
                        );
                        if let Some(Value::Object(result)) = reply.result.as_mut() {
                            result.insert("target".to_owned(), target);
                        }
                    }
                    if reads && reply.ok {
                        reply.target = Some(manager.target_json_for_page(
                            &tab_id,
                            &target_page_id,
                            &target_page_name,
                        ));
                    }
                    if opened_for_call && failed {
                        manager.actors.remove(&tab_id);
                        manager.registry.close_tab(&tab_id);
                        if let Some(display) = manager.display_ids.remove(&tab_id) {
                            manager.display_reverse.remove(&display);
                        }
                    } else if !failed
                        && edits_document
                        && let Some(session_id) = session_id.as_deref()
                    {
                        manager.registry.remember_session_document(
                            session_id,
                            &tab_id,
                            opened_for_call,
                        );
                    }
                    let _ = reply_tx.send(reply);
                }
            }
            HostMsg::Dump(dump_tx) => {
                let active = manager.registry.active_tab_id().to_owned();
                if let Some(actor) = manager.actors.get(&active) {
                    if let Err(err) = actor.tx.send(HostMsg::Dump(dump_tx))
                        && let HostMsg::Dump(dump_tx) = err.0
                    {
                        let _ = dump_tx.send(Value::Null);
                    }
                } else {
                    let _ = dump_tx.send(Value::Null);
                }
            }
            HostMsg::Describe(meta_tx) => {
                let meta = manager.active_meta().unwrap_or_default();
                let _ = meta_tx.send(meta);
            }
            HostMsg::Export { reply, .. } => {
                let _ = reply.send(Err("No active Pairdraw document".to_owned()));
            }
            HostMsg::SwitchPage { reply, .. } => {
                let _ = reply.send(Err("No active Pairdraw document".to_owned()));
            }
            HostMsg::Shutdown => break,
        }
    }
}

fn spawn_session(
    source: Option<DocumentSource>,
    checkpoint: Option<std::sync::Arc<LoadedArchive>>,
    post_restore_reset: bool,
    reset_fonts: bool,
    browser: Option<SharedBrowserApp>,
    image_ai: Option<SharedImageAiApp>,
) -> Result<(mpsc::Sender<HostMsg>, thread::JoinHandle<()>), String> {
    let (tx, rx) = mpsc::channel::<HostMsg>();
    let (ready_tx, ready_rx) = mpsc::channel::<Result<(), String>>();
    let handle = thread::spawn(move || {
        manager_main(ActorInit {
            source,
            checkpoint,
            post_restore_reset,
            reset_fonts,
            browser,
            image_ai,
            rx,
            ready_tx,
        });
    });
    match ready_rx.recv() {
        Ok(Ok(())) => Ok((tx, handle)),
        Ok(Err(err)) => {
            let _ = handle.join();
            Err(err)
        }
        Err(_) => {
            let _ = handle.join();
            Err("session failed before ready".to_owned())
        }
    }
}

/// The label a write call records, matching `atomic-tool.ts` and the runner (`Agent: <tool>`).
pub fn write_call_label(req: &ToolCallRequest) -> Option<String> {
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
    if matches!(
        old,
        "generate_image"
            | "generate_svg"
            | "remove_background"
            | "replace_background"
            | "vectorize_image"
            | "stock_photo"
    ) {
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
    if name == "notes" {
        let action = req.args.get("args")?.get("action")?.as_str()?;
        return crate::notes::write_label(action).map(str::to_owned);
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
        "image_ai" => match action {
            Some("generate") => Some("generate_image"),
            Some("generate_svg") => Some("generate_svg"),
            Some("remove_background") => Some("remove_background"),
            Some("replace_background") => Some("replace_background"),
            Some("vectorize") => Some("vectorize_image"),
            Some("stock_photo") => Some("stock_photo"),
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

/// `restoreDocumentChange`'s relayout of the pages an undo/redo changed
/// (`document-change.ts:610-616`).
fn layout_restored_pages(g: &mut Graph, pages: &[JsString]) -> Result<(), String> {
    let mut state = core_editor::layout::State::default();
    for page in pages {
        if g.node(page).is_some() {
            core_editor::layout::compute_all_layouts(&mut state, g, Some(page))?;
        }
    }
    Ok(())
}

fn history_step(
    g: &mut Graph,
    history: &mut SessionHistory,
    direction: &str,
    current_page: Option<JsString>,
) -> ToolCallReply {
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
        let pages = before.changed_pages(g, current_page.as_ref());
        if let Err(error) = before.restore(g) {
            return ToolCallReply::err(format!("{error:?}"));
        }
        // The restore's announced events are layout and flow edits, not a call's impact.
        core_editor::edit_scope::after_restore(g);
        if let Err(error) = layout_restored_pages(g, &pages) {
            core_editor::edit_scope::after_restore(g);
            return ToolCallReply::err(strip_error(&error));
        }
        core_editor::edit_scope::after_restore(g);
        history.redo.push((label.clone(), after));
        (label, true)
    } else {
        let Some((label, after)) = history.redo.pop() else {
            return empty();
        };
        let before = capture_graph_checkpoint(g);
        let pages = after.changed_pages(g, current_page.as_ref());
        if let Err(error) = after.restore(g) {
            return ToolCallReply::err(format!("{error:?}"));
        }
        core_editor::edit_scope::after_restore(g);
        if let Err(error) = layout_restored_pages(g, &pages) {
            core_editor::edit_scope::after_restore(g);
            return ToolCallReply::err(strip_error(&error));
        }
        core_editor::edit_scope::after_restore(g);
        history.undo.push((label.clone(), before));
        (label, true)
    };
    let mut out = Map::new();
    out.insert("applied".to_owned(), Value::Bool(step.1));
    out.insert("label".to_owned(), Value::String(step.0));
    out.insert("target".to_owned(), target);
    ToolCallReply::ok(Value::Object(out))
}

/// The loaded fonts as `font-status` reads them.
struct LoadedFonts<'a>(&'a core_font_host::FontHost);

impl core_rpc::FontStatusSource for LoadedFonts<'_> {
    fn loaded_source(&self, family: &str, style: &str) -> Option<String> {
        self.0
            .loaded_font_source(family, style)
            .map(|source| source.as_str().to_owned())
    }

    fn is_family_loaded(&self, family: &str) -> bool {
        self.0.is_family_loaded(family)
    }
}

/// One of the read commands (`packages/core/src/rpc/`), as the awaited command answers it.
fn read_command(g: &Graph, history: &SessionHistory, req: &ToolCallRequest) -> ToolCallReply {
    let answer = |fonts: Option<&dyn core_rpc::FontStatusSource>| {
        let host = core_rpc::Host {
            diagnostics: &history.extras.diagnostics,
            fonts,
        };
        core_rpc::execute(g, &req.command, &req.args, &host)
    };
    let answered = if req.command == "font-status" {
        // `resolveFontReadiness` loads the faces of every page before it reports them.
        core_font_host::process_host().and_then(|host| {
            let mut roots = g.get_pages(false);
            if roots.is_empty() {
                roots.push(g.root_id().clone());
            }
            host.borrow_mut()
                .resolve_graph_fonts(g, &roots, "", false)?;
            Ok(answer(Some(&LoadedFonts(&host.borrow()))))
        })
    } else {
        Ok(answer(None))
    };
    match answered {
        Ok(Some(Ok(result))) => ToolCallReply::ok(result),
        Ok(Some(Err(message))) | Err(message) => ToolCallReply::err(message),
        Ok(None) => ToolCallReply::err(format!("Unported: {}", req.command)),
    }
}

fn handle_request(
    script: &mut Script,
    g: &mut Graph,
    history: &mut SessionHistory,
    req: &ToolCallRequest,
) -> ToolCallReply {
    if req.command == "undo" || req.command == "redo" {
        let current = current_page(script, g);
        return history_step(g, history, &req.command, current);
    }
    if req.command != "tool" {
        return read_command(g, history, req);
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
        return run_design_memory(script, g, &raw_args_map);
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
        return run_design_memory(script, g, &args);
    }

    let tools_list = tools();
    let Some(schema) = consolidated_schema(&tools_list, tool_name) else {
        // The app takes any exposed core tool name; a real-app seed may send one directly.
        let Some(idx) = find_core_tool(&tools_list, tool_name) else {
            return ToolCallReply::err(format!("Unported: {tool_name}"));
        };
        let mut direct_args = raw_args_map;
        direct_args.remove("document_id");
        direct_args.remove("page_id");
        let js_args = json_value_to_js(&Value::Object(direct_args));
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
                "behaviour" => {
                    return scoped_tool_reply_result(script, g, |script, g| {
                        if get_str(&rest, "id").is_some_and(|id| !id.is_empty()) {
                            fresh_read(script, g)?;
                        }
                        Ok(run_get_behaviour(g, &rest))
                    });
                }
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
            if old_tool == "get_jsx"
                && ["ids", "depth", "max_bytes"]
                    .iter()
                    .any(|key| !matches!(get_entry(&rest, key), None | Some(JsValue::Undefined)))
            {
                return run_jsx_code(script, g, &rest);
            }
            // The server writes the reply to `path` itself, whatever the format.
            let omit: &[&str] = if old_tool == "get_css" {
                &["format", "path"]
            } else {
                &["format"]
            };
            let payload = omit_keys_and_undefined(&rest, omit);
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
            let reply = action_core_dispatch(script, g, &tools_list, "page", old_tool, payload);
            if action == "switch"
                && reply.ok
                && let Some(id) = reply
                    .result
                    .as_ref()
                    .and_then(|result| result.get("id"))
                    .and_then(Value::as_str)
                && let Err(error) = switch_editor_page(script, g, id)
            {
                return ToolCallReply::err(error);
            }
            reply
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
            // Each mode takes the other's argument and does nothing with it: a report already
            // lists every finding's suggestions, and fixing lists no findings to limit.
            let unused = if fix { "limit" } else { "suggestions" };
            let payload = omit_keys_and_undefined(&rest, &["fix", unused]);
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
        "notes" => {
            let agent = req.args.get("agent").and_then(read_agent_session);
            let client = agent.and_then(|agent| agent.client).unwrap_or_default();
            let Value::Object(args) = js_value_to_json(&validated) else {
                return ToolCallReply::err("Invalid arguments for notes");
            };
            scoped_tool_reply_result(script, g, |_, g| Ok(crate::notes::run(g, &args, &client)))
        }
        "browser" => run_browser_tool(history, &validated),
        "image_ai" => run_image_ai(script, g, &rest, history),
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

fn browser_target_args(params: &JsValue, out: &mut Map<String, Value>) {
    for key in ["document_id", "page_id"] {
        if let Some(value) = get_entry(params, key) {
            match value {
                JsValue::String(units) => {
                    out.insert(
                        key.to_owned(),
                        Value::String(String::from_utf16_lossy(units)),
                    );
                }
                JsValue::Undefined => {}
                other => {
                    out.insert(key.to_owned(), js_value_to_json(other));
                }
            }
        }
    }
}

fn non_null_or_empty(result: Value) -> Value {
    if result.is_null() {
        Value::Object(Map::new())
    } else {
        result
    }
}

/// The consolidated `browser` tool (`packages/mcp/src/tool/browser.ts`, shim.ts): validate the
/// action against its strict schema, forward the app command (`browser_*`) to the host's
/// [`crate::browser::BrowserApp`] seam, and shape the reply (`imported`/`placed`, snapshot `id`,
/// `target`) the way the TS shim does. Screenshot image framing is done by the server handler.
fn run_browser_tool(history: &mut SessionHistory, validated: &JsValue) -> ToolCallReply {
    let action = get_str(validated, "action").unwrap_or_default();
    let rest = omit_keys_and_undefined(validated, &["action"]);
    let Some(shape) = crate::schemas::browser_action_schema(&action) else {
        return ToolCallReply::err(format!("Unknown browser action: {action}"));
    };
    let params = match validate_args("browser", &shape, rest) {
        Ok(v) => v,
        Err(msg) => return ToolCallReply::err(msg),
    };
    let (command, args) = match action.as_str() {
        "load" => (
            "browser_load_page",
            json!({ "url": get_str(&params, "url").unwrap_or_default() }),
        ),
        "screenshot" => (
            "browser_screenshot",
            json!({ "kind": get_str(&params, "kind").unwrap_or_default() }),
        ),
        "element" => {
            let mut map = Map::new();
            browser_target_args(&params, &mut map);
            ("browser_element", Value::Object(map))
        }
        "read_element" => (
            "browser_read_element",
            json!({ "selector": get_str(&params, "selector").unwrap_or_default() }),
        ),
        "read_outline" => ("browser_read_outline", json!({})),
        "screenshot_to_canvas" => {
            let mut map = Map::new();
            browser_target_args(&params, &mut map);
            map.insert(
                "kind".into(),
                Value::String(get_str(&params, "kind").unwrap_or_default()),
            );
            ("browser_screenshot_to_canvas", Value::Object(map))
        }
        "snapshot" => {
            let mut map = Map::new();
            browser_target_args(&params, &mut map);
            if let Some(id) = get_str(&params, "id")
                && !id.is_empty()
            {
                map.insert("id".into(), Value::String(id));
            }
            ("browser_snapshot", Value::Object(map))
        }
        other => return ToolCallReply::err(format!("Unknown browser action: {other}")),
    };
    let Some(app) = history.browser.as_ref() else {
        return ToolCallReply::err(app_browser::tools::BROWSER_DESKTOP_ONLY);
    };
    let mut app = match app.lock() {
        Ok(guard) => guard,
        Err(_) => return ToolCallReply::err("Browser backend lock poisoned"),
    };
    let reply = match app.call(command, args) {
        Ok(reply) => reply,
        Err(msg) => return ToolCallReply::err(msg),
    };
    match action.as_str() {
        "load" | "read_element" | "read_outline" => {
            ToolCallReply::ok(non_null_or_empty(reply.result))
        }
        "screenshot" => ToolCallReply::ok(reply.result),
        "element" => {
            let mut body = Map::new();
            body.insert("imported".into(), Value::Bool(true));
            ToolCallReply::ok(Value::Object(crate::browser::with_target(
                body,
                reply.target,
            )))
        }
        "screenshot_to_canvas" => {
            let mut body = Map::new();
            body.insert("placed".into(), Value::Bool(true));
            ToolCallReply::ok(Value::Object(crate::browser::with_target(
                body,
                reply.target,
            )))
        }
        "snapshot" => {
            let body = crate::browser::snapshot_layer(&reply.result);
            ToolCallReply::ok(Value::Object(crate::browser::with_target(
                body,
                reply.target,
            )))
        }
        other => ToolCallReply::err(format!("Unknown browser action: {other}")),
    }
}

/// The consolidated `image_ai` tool: validate the action against its core tool's input schema,
/// then run it through the attached [`crate::image_ai::ImageAiRuntime`] (or the headless
/// no-service errors when none is attached).
fn run_image_ai(
    script: &mut Script,
    g: &mut Graph,
    rest: &JsValue,
    history: &mut SessionHistory,
) -> ToolCallReply {
    let action = get_str(rest, "action").unwrap_or_default();
    let old_tool = match action.as_str() {
        "generate" => "generate_image",
        "generate_svg" => "generate_svg",
        "remove_background" => "remove_background",
        "replace_background" => "replace_background",
        "vectorize" => "vectorize_image",
        "stock_photo" => "stock_photo",
        other => return ToolCallReply::err(format!("Unknown image_ai action: {other}")),
    };
    let Some(shape) = crate::schemas::image_ai_action_schema(old_tool) else {
        return ToolCallReply::err(format!("Unported: {old_tool}"));
    };
    let payload = omit_keys_and_undefined(rest, &["action"]);
    let validated = match validate_args("image_ai", &shape, payload) {
        Ok(v) => v,
        Err(msg) => return ToolCallReply::err(msg),
    };
    let args = js_value_to_json(&validated);
    let mut locked = match history.image_ai.as_ref() {
        Some(app) => match app.lock() {
            Ok(guard) => Some(guard),
            Err(_) => return ToolCallReply::err("Image AI backend lock poisoned"),
        },
        None => None,
    };
    let runtime = locked.as_deref_mut().map(|app| app.runtime());
    scoped_tool_reply_result(script, g, |script, g| {
        Ok(
            match crate::image_ai::run_action(script, g, old_tool, &args, runtime) {
                Ok(value) => ToolCallReply::ok(value),
                Err(message) => ToolCallReply::err(strip_error(&message)),
            },
        )
    })
}

/// The message of an engine error (`Error: ...` / `TypeError: ...` class prefix stripped).
pub(crate) fn tool_error_text(error: &str) -> String {
    strip_error(error)
}

/// Runs the SVG import tool body inside an enclosing image AI call's edit scope.
pub(crate) fn run_svg_import_in_scope(
    script: &mut Script,
    g: &mut Graph,
    args: &Map<String, Value>,
) -> ToolCallReply {
    match run_import_svg_body(script, g, args) {
        Ok(reply) => reply,
        Err(error) => ToolCallReply::err(strip_error(&error)),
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

/// The `jsx` format of `get_code` asked for several layers, a depth or a byte budget, each with the
/// meaning the `css` format gives it (`tools/read/css.ts`); `tools/read/jsx.ts` takes none.
fn run_jsx_code(script: &mut Script, g: &mut Graph, rest: &JsValue) -> ToolCallReply {
    /// `get_jsx`'s cap without a budget, and `get_css`'s largest budget.
    const MAX_JSX_LENGTH: usize = 12_000;
    const HARD_MAX_BYTES: f64 = 20_000.0;
    scoped_tool_reply_result(script, g, |script, g| {
        fresh_read(script, g)?;
        let number = |key: &str| match get_entry(rest, key) {
            Some(JsValue::Number(number)) => Some(*number),
            _ => None,
        };
        let ids: Option<Vec<String>> = match get_entry(rest, "ids") {
            Some(JsValue::Array(items)) => Some(
                items
                    .iter()
                    .filter_map(|item| match item {
                        JsValue::String(units) => Some(String::from_utf16_lossy(units)),
                        _ => None,
                    })
                    .collect(),
            ),
            _ => None,
        };
        let one = get_str(rest, "id").filter(|id| !id.is_empty());
        let Some(wanted) = ids.clone().or_else(|| one.clone().map(|id| vec![id])) else {
            return Ok(ToolCallReply::err("Provide id (string) or ids (string[])"));
        };
        let keys: Vec<JsString> = wanted
            .iter()
            .map(|id| JsString::from(id.as_str()))
            .collect();
        if let Some(missing) = keys.iter().position(|key| g.node(key).is_none()) {
            return Ok(ToolCallReply::err(format!(
                "Node \"{}\" not found",
                wanted[missing]
            )));
        }
        let text = design_jsx::export::node::selection_to_jsx_to_depth(g, &keys, number("depth"))?;
        let jsx = String::from_utf16_lossy(&scene_graph::types::read_spelled(&text));
        let total = jsx.encode_utf16().count();
        let shown = match number("max_bytes") {
            Some(budget) => {
                let mut end = jsx.len().min(budget.clamp(0.0, HARD_MAX_BYTES) as usize);
                while !jsx.is_char_boundary(end) {
                    end -= 1;
                }
                jsx[..end].to_owned()
            }
            None => String::from_utf16_lossy(
                &jsx.encode_utf16().take(MAX_JSX_LENGTH).collect::<Vec<_>>(),
            ),
        };
        let mut out = Map::new();
        match ids {
            Some(ids) => out.insert("ids".to_owned(), json!(ids)),
            None => out.insert("id".to_owned(), json!(wanted[0])),
        };
        let truncated = shown.len() < jsx.len();
        out.insert("jsx".to_owned(), Value::String(shown));
        if truncated {
            out.insert("truncated".to_owned(), Value::Bool(true));
            out.insert("totalLength".to_owned(), json!(total));
        }
        Ok(ToolCallReply::ok(Value::Object(out)))
    })
}

/// `design_memory` (`tools/design-memory`): get, check or record, as the TS tools do
/// (`describeDesignMemory`, `checkDesignValues`, `recordDesignDecision`).
fn run_design_memory(
    script: &mut Script,
    g: &mut Graph,
    args: &serde_json::Map<String, Value>,
) -> ToolCallReply {
    let action = args
        .get("action")
        .and_then(Value::as_str)
        .unwrap_or_default();
    if action == "record" && args.get("text").and_then(Value::as_str).is_none() {
        return ToolCallReply::err(
            "Invalid arguments for design_memory:\n× Missing required argument \"text\"\n  → at text",
        );
    }
    if !matches!(action, "get" | "check" | "record") {
        return ToolCallReply::err(format!("Unported: design_memory {action} (slice E7)"));
    }
    scoped_tool_reply_result(script, g, |script, g| {
        fresh_read(script, g)?;
        Ok(match action {
            "get" => match core_editor::e7::describe_design_memory(g, 64) {
                Ok(value) => {
                    let mut out = Map::new();
                    out.insert("design_memory".to_owned(), js_value_to_json(&value));
                    ToolCallReply::ok(Value::Object(out))
                }
                Err(error) => return Err(error),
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
                    Err(error) => ToolCallReply::err(strip_error(&error)),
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
                    Err(error) => ToolCallReply::err(strip_error(&error)),
                }
            }
            _ => ToolCallReply::err(format!("Unported: design_memory {action} (slice E7)")),
        })
    })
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
    let id = random_hex();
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
pub(crate) fn random_hex() -> String {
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
    let Some(id) = get_str(rest, "id").filter(|id| !id.is_empty()) else {
        let mut out = Map::new();
        out.insert(
            "kinds".to_owned(),
            js_value_to_json(&scene_graph::scene::behaviours::behaviour_kinds()),
        );
        return ToolCallReply::ok(Value::Object(out));
    };
    let key = scene_graph::types::JsString(id.encode_utf16().collect());
    let Some(node) = g.node(&key) else {
        return ToolCallReply::err(format!("No node {id}"));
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
        let mut out = Map::new();
        out.insert("behaviour".to_owned(), Value::Null);
        return ToolCallReply::ok(Value::Object(out));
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
    scoped_tool_reply_throw(script, g, |script, g| run_render_body(script, g, args))
}

fn run_render_body(script: &mut Script, g: &mut Graph, args: &Map<String, Value>) -> ToolCallReply {
    let jsx = args.get("jsx").and_then(Value::as_str).unwrap_or_default();
    // `resolveRenderPlacement` reads the replacement and parent through the fresh-read proxy.
    if let Err(error) = fresh_read(script, g) {
        return ToolCallReply::err(strip_error(&error));
    }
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
    let reply = JSX_SANDBOX.with(|cell| {
        let mut slot = cell.borrow_mut();
        if slot.is_none() {
            match js_sandbox::Sandbox::new(js_sandbox::Limits::default()) {
                Ok(sandbox) => *slot = Some(sandbox),
                Err(error) => return Err(error.to_string()),
            }
        }
        match slot.as_ref() {
            Some(sandbox) => core_editor::e10::render_design_jsx_reply(
                sandbox,
                jsx,
                std::time::Duration::from_secs(60),
            ),
            None => Err("Error: sandbox did not start".to_owned()),
        }
    });
    let reply = match reply {
        Ok(reply) => reply,
        Err(error) => return ToolCallReply::err(strip_error(&error)),
    };
    let Some(parsed) = js_json::parse(&reply.encode_utf16().collect::<Vec<_>>()) else {
        return ToolCallReply::err("invalid engine reply");
    };
    let Some(tree) = parsed
        .get("ok")
        .and_then(|ok| ok.get("tree"))
        .and_then(tree_from_json)
    else {
        return ToolCallReply::err("invalid engine reply");
    };
    let helper_warnings: Vec<String> = match parsed.get("ok").and_then(|ok| ok.get("warnings")) {
        Some(js_json::Json::Arr(items)) => items
            .iter()
            .filter_map(|item| match item {
                js_json::Json::Str(units) => Some(String::from_utf16_lossy(units)),
                _ => None,
            })
            .collect(),
        _ => Vec::new(),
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
    let results = match render_roots_fresh(&RenderArtworkHost, g, &tree, &options, &mut |graph| {
        fresh_read(script, graph)
    }) {
        Ok(results) => results,
        Err(error) => return ToolCallReply::err(strip_error(&error)),
    };
    if let Err(error) = fresh_read(script, g) {
        return ToolCallReply::err(strip_error(&error));
    }
    // `renderJSX` collects prop warnings on the graph as it renders, before `finishRenderPlacement`
    // inserts the roots and deletes the replaced layer.
    let mut warnings = match design_jsx::warnings::unsupported_prop_warnings(g, &tree) {
        Ok(warnings) => warnings,
        Err(error) => return ToolCallReply::err(strip_error(&error)),
    };
    for warning in helper_warnings {
        if !warnings.contains(&warning) {
            warnings.push(warning);
        }
    }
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
    if let Err(error) = fresh_read(script, g) {
        return ToolCallReply::err(strip_error(&error));
    }
    let ids: Vec<JsString> = results
        .iter()
        .map(|result| JsString(result.id.encode_utf16().collect()))
        .collect();
    // `finishRenderPlacement` runs `layoutAuthoredNodes` on the rendered roots with the fonts
    // loaded so far; the post-step sizes the text afterwards, as TS's `editDocument` does.
    if let Err(error) = core_editor::e9::layout_authored_nodes(g, &ids) {
        return ToolCallReply::err(strip_error(&error));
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
    for warning in &first.warnings {
        if !warnings.contains(warning) {
            warnings.push(warning.clone());
        }
    }
    if !warnings.is_empty() {
        out.insert(
            "warnings".to_owned(),
            Value::Array(warnings.into_iter().map(Value::String).collect()),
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
    scoped_tool_reply_result(script, g, |script, g| {
        fresh_read(script, g)?;
        let Some(page) = export_page(script, g) else {
            return Ok(ToolCallReply::err("No visible nodes to export"));
        };
        let mut ids = export_ids(args, "ids");
        if ids.is_empty() {
            ids = page_child_ids(g, &page);
        }
        if ids.is_empty() {
            return Ok(ToolCallReply::err("No visible nodes to export"));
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
            Err(error) => return Err(error),
        };
        core_export::resolve_svg_fonts(&mut host.borrow_mut(), g, &page, &ids)?;
        let _ = sync_session_fonts(script);
        let snapshot = match host.borrow_mut().snapshot_faces() {
            Ok(faces) => faces,
            Err(error) => return Err(error),
        };
        let host = core_font_host::FontHost::from_faces(snapshot);
        match core_svg_layout::render_nodes_to_laid_out_svg(g, &page, &ids, &options, &host) {
            Ok(Some(svg)) => {
                let mut out = Map::new();
                out.insert("svg".to_owned(), Value::String(svg));
                Ok(ToolCallReply::ok(Value::Object(out)))
            }
            Ok(None) => Ok(ToolCallReply::err("No visible nodes to export")),
            Err(error) => Err(error),
        }
    })
}

/// `export` (`shim.ts` `export` family) with `format: "pdf"`: `exportPDFDocument`'s pipeline —
/// plan, page SVG, then jsPDF and svg2pdf.js in the sandbox (ADR-045). A shipped program reads
/// the real clock, zone and random source; a replay gets the ones `rust/parity/mcp/record.ts`
/// pinned, so the recorded PDFs replay byte for byte.
fn run_export_pdf(script: &mut Script, g: &mut Graph, args: &Map<String, Value>) -> ToolCallReply {
    let embed_fonts = args
        .get("embed_fonts")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    scoped_tool_reply_result(script, g, |script, g| {
        fresh_read(script, g)?;
        let Some(page) = export_page(script, g) else {
            return Ok(ToolCallReply::err("No visible nodes to export"));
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
            Err(error) => return Ok(ToolCallReply::err(error.0)),
        };
        let shared_host = match core_font_host::process_host() {
            Ok(host) => host,
            Err(error) => return Err(error),
        };
        let mut host_guard = shared_host.borrow_mut();
        let host = &mut *host_guard;
        let color_space = if String::from_utf16_lossy(&g.document_color_space.0) == "display-p3" {
            core_svg_export::RenderColorSpace::DisplayP3
        } else {
            core_svg_export::RenderColorSpace::Srgb
        };
        let options =
            core_pdf_export::PdfExportOptions::live(js_value::date_text::local_offset_minutes)
                .unwrap_or_else(|| core_pdf_export::PdfExportOptions {
                    clock_millis: Some(1_796_947_200_000),
                    utc_offset_minutes: Some(540),
                    random_seed: Some(0x1234_5678),
                    ..core_pdf_export::PdfExportOptions::default()
                });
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
            Ok(None) => return Ok(ToolCallReply::err("No visible nodes to export")),
            Err(error) => return Err(error),
        };
        if result.data.is_empty() {
            return Ok(ToolCallReply::err("No visible nodes to export"));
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
        Ok(ToolCallReply::ok(Value::Object(out)))
    })
}

/// Whether a failed export/diff result is one the TS tool returns as `{ error }` (not a throw).
fn returned_tool_error(message: &str) -> bool {
    message == "No visible nodes to export"
        || message == "The renderer returned no image for these nodes"
        || message == "Both nodes need visible content to compare"
        || message == "Visual diff image could not be encoded"
        || (message.starts_with("Node \"")
            && (message.ends_with("\" not found")
                || message.ends_with("\" could not be rendered")
                || message.ends_with("\" has no visible content")))
}

/// `export_image` (`tools/vector/export.ts` `exportImage`): a raster of the layers at a bounded
/// scale, the reply the server turns into an image content block.
fn run_export_image(
    script: &mut Script,
    g: &mut Graph,
    args: &Map<String, Value>,
) -> ToolCallReply {
    let mut tools = pairdraw_mcp_manifest::manifest().tools.iter();
    if let Some(schema) = tools
        .find(|tool| tool["name"] == "export_image")
        .and_then(|tool| tool.get("inputSchema"))
        && let Err(message) =
            pairdraw_mcp_server::args::check_tool_ranges("export_image", schema, args)
    {
        return ToolCallReply::err(message);
    }
    let _ = sync_session_fonts(script);
    scoped_tool_reply_result(script, g, |script, g| {
        fresh_read(script, g)?;
        let Some(page) = export_page(script, g) else {
            return Ok(ToolCallReply::err("No visible nodes to export"));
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
            return Ok(ToolCallReply::err(format!(
                "Unsupported image format: {format_name}"
            )));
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
                Ok(ToolCallReply::ok(Value::Object(out)))
            }
            Err(error) if returned_tool_error(&error) => Ok(ToolCallReply::err(error)),
            Err(error) => Err(error),
        }
    })
}

/// `diff` (`shim.ts` `diff` family) with `mode: "visual"`: `diff_visual`'s body.
fn run_diff_visual(script: &mut Script, g: &mut Graph, args: &Map<String, Value>) -> ToolCallReply {
    let _ = sync_session_fonts(script);
    scoped_tool_reply_result(script, g, |script, g| {
        let Some(from) = args.get("from").and_then(Value::as_str) else {
            return Ok(ToolCallReply::err(
                "Invalid arguments for diff:\n× Missing required argument \"from\"\n  → at from",
            ));
        };
        let Some(to) = args.get("to").and_then(Value::as_str) else {
            return Ok(ToolCallReply::err(
                "Invalid arguments for diff:\n× Missing required argument \"to\"\n  → at to",
            ));
        };
        fresh_read(script, g)?;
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
                Ok(ToolCallReply::ok(Value::Object(out)))
            }
            Err(error) if returned_tool_error(&error) => Ok(ToolCallReply::err(error)),
            Err(error) => Err(error),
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
    scoped_tool_reply_result(script, g, |script, g| run_import_svg_body(script, g, args))
}

fn run_import_svg_body(
    script: &mut Script,
    g: &mut Graph,
    args: &serde_json::Map<String, Value>,
) -> Result<ToolCallReply, String> {
    let Some(source) = args
        .get("source")
        .and_then(Value::as_str)
        .filter(|source| !source.is_empty())
    else {
        return Ok(ToolCallReply::err("svg parameter is required"));
    };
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
    let default_color = args.get("color").and_then(Value::as_str);
    let has_data = core_editor::e9::svg_import_has_data(source, default_color)?;
    let fonts = svg_import_fonts(script, source, default_color);
    let font_host = core_font_host::process_host()?;
    for font in &fonts {
        match font_host
            .borrow_mut()
            .load_font(&font.family, &font.style, "")
        {
            Ok(true) => {}
            Ok(false) => {
                return Err(format!(
                    "The font \"{} {}\" could not be loaded",
                    font.family, font.style
                ));
            }
            Err(error) => return Err(error),
        }
    }
    // TS reads the current page (freshRead) when no parent is given, and `prepareSlotInsertion`
    // (a graph read) only when `prepareSVGImport` returned data; invalid markup with a parent
    // returns its error without flushing pending layout.
    if has_data || args.get("parent_id").and_then(Value::as_str).is_none() {
        fresh_read(script, g)?;
    }
    let result = run_op(script, g, "svgImport", &op);
    let Some(result) = result else {
        return Err("Unported: svgImport".to_owned());
    };
    match result {
        Ok(raw) => {
            let created = serde_json::from_str::<Value>(&raw).unwrap_or(Value::Null);
            let Value::String(id) = created else {
                return Ok(ToolCallReply::err(
                    "No supported SVG elements found in the markup",
                ));
            };
            let name = figma_node_get(script, g, &id, "name").unwrap_or(Value::Null);
            let type_ = figma_node_get(script, g, &id, "type").unwrap_or(Value::Null);
            let mut out = Map::new();
            out.insert("id".to_owned(), Value::String(id));
            out.insert("name".to_owned(), name);
            out.insert("type".to_owned(), type_);
            Ok(ToolCallReply::ok(Value::Object(out)))
        }
        Err(err) => Err(err),
    }
}

/// The oracle's seeded `crypto.randomUUID` (`record.ts:104`): the transfer namespace, then
/// `00000000-0000-4000-8000-<counter>`.
fn next_oracle_uuid() -> String {
    ORACLE_UUIDS.with(|counter| {
        let next = counter.get() + 1;
        counter.set(next);
        if let Some(uuid) = scene_graph::scene::uuid::random_uuid() {
            return uuid;
        }
        format!("00000000-0000-4000-8000-{next:012x}")
    })
}

/// A node id or name as the replies print it.
fn text_of(text: &JsString) -> String {
    String::from_utf16_lossy(&text.0)
}

/// The reply's message for an engine error: the TS tool reports `error.message`, with the JS
/// error class carried apart from a message that may itself begin with a class word.
fn strip_error(error: &str) -> String {
    core_editor::error::message_text(error).to_owned()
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
    let scanned = core_editor::e9::ops(script, &mut temp, "svgImport", &scan_op);
    let Some(Ok(raw)) = scanned else {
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
    scoped_tool_reply_result(script, g, |script, g| run_import_code_body(script, g, args))
}

fn run_import_code_body(
    script: &mut Script,
    g: &mut Graph,
    args: &Map<String, Value>,
) -> Result<ToolCallReply, String> {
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
            None => return Ok(ToolCallReply::err("No page")),
        },
    };
    fresh_read(script, g)?;
    g.assert_child_placement(&parent, "import_code")?;
    let Some(parent_node) = g.node(&parent) else {
        return Ok(ToolCallReply::err(format!(
            "Parent \"{}\" not found",
            text_of(&parent)
        )));
    };
    let is_canvas = parent_node.type_.value().map(|t| t.as_str()) == Some("CANVAS");
    if !is_canvas && find_page_id(g, &parent).is_none() {
        return Ok(ToolCallReply::err(format!(
            "Parent \"{}\" not found",
            text_of(&parent)
        )));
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
        Err(error) => return Ok(ToolCallReply::err(strip_error(&error))),
    };
    let mut report = read.report;
    let source_graph = read.graph;
    report.layers = dom_css_code_import::tokens::code_layer_count(&source_graph) as usize;
    let Some(page) = source_graph.get_pages(false).first().cloned() else {
        return Ok(ToolCallReply::err("The code draws no layers"));
    };
    let roots: Vec<JsString> = source_graph
        .node(&page)
        .and_then(|node| node.child_ids.value().cloned())
        .unwrap_or_default()
        .into_iter()
        .filter(|id| source_graph.node(id).is_some())
        .collect();
    if roots.is_empty() {
        return Ok(ToolCallReply::err("The code draws no layers"));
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
    let mut plan = scene_graph::scene::transfer::prepare_graph_transfer(
        &scene_graph::scene::transfer::GraphTransferInput {
            source: &source_graph,
            root_ids: &roots,
            dependency_page_ids: &[],
            target: g,
            parent_id: &parent,
            namespace: &namespace,
        },
    )?;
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
    scene_graph::scene::transfer::apply_graph_transfer(g, &plan)?;
    // The transfer's writes are pending layout; the tool's next read lays them out.
    fresh_read(script, g)?;
    // `bindCodeTokens(codeLayerNodes(graph, ids), graph, report)`: the layers now hold the
    // document's own variable IDs.
    let layer_ids = dom_css_code_import::tokens::code_layer_nodes(g, &plan.root_ids);
    let mut tokens_report = dom_css_code_import::tokens::TokenBindingReport::default();
    dom_css_code_import::tokens::bind_code_tokens(g, &layer_ids, &mut tokens_report);
    report.tokens_bound = tokens_report.tokens_bound;
    report.tokens_ambiguous = tokens_report.tokens_ambiguous;
    core_editor::e9::layout_authored_nodes(g, &plan.root_ids)?;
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
    Ok(ToolCallReply::ok(Value::Object(out)))
}

/// `set_image_fill`: implemented in E10 (`fill.rs`) but not in the registry, so the host calls it
/// directly. The MCP layer already validated the arguments against the manifest schema.
fn run_set_image_fill(
    script: &mut Script,
    g: &mut Graph,
    args: &serde_json::Map<String, Value>,
) -> ToolCallReply {
    scoped_tool_reply_result(script, g, |script, g| {
        fresh_read(script, g)?;
        let value = JsValue::Object({
            let mut obj = JsObject::new();
            for (key, value) in args {
                obj.insert(key, json_value_to_js(value));
            }
            obj
        });
        let result =
            core_editor::e10::set_image_fill(&mut core_editor::e10::Host { script, g }, &value);
        match result {
            Ok(v) => match v_to_json(&v) {
                Ok(json_val) => {
                    if let Some(err_str) = json_val.get("error").and_then(Value::as_str) {
                        Ok(ToolCallReply::err(err_str.to_owned()))
                    } else {
                        Ok(ToolCallReply::ok(json_val))
                    }
                }
                Err(message) => Err(message),
            },
            Err(err) => Err(err),
        }
    })
}

fn execute_core_step(
    script: &mut Script,
    g: &mut Graph,
    old_tool_name: &str,
    args: &JsValue,
) -> ToolCallReply {
    let outcome = run_scoped(script, g, |script, g| {
        let v = core_editor::e10::execute_tool_guarded(
            script,
            g,
            old_tool_name,
            args,
            core_editor::e10::guard::Mode::Refuse,
        )?;
        v_to_json(&v)
    });
    match outcome {
        Ok(json_val) => {
            if let Some(err_str) = json_val.get("error").and_then(Value::as_str) {
                return ToolCallReply::err(err_str.to_owned());
            }
            ToolCallReply::ok(json_val)
        }
        Err(err) => {
            if err.starts_with("Unported") {
                return ToolCallReply::err(err);
            }
            ToolCallReply::err(strip_error(&err))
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
    core_editor::edit_scope::after_rollback(g);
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
        Err(err) => return ToolCallReply::err(strip_error(&err)),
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
    fn history_keeps_the_last_200_steps() {
        let g = core_editor::e9::fresh_pen_graph().expect("graph");
        let mut history = SessionHistory::default();
        for step in 0..203 {
            history.record(format!("Agent: {step}"), capture_graph_checkpoint(&g));
        }
        assert_eq!(history.undo.len(), 200);
        assert_eq!(history.recorded, 203);
        let label = |step: Option<&(String, GraphCheckpoint)>| step.map(|s| s.0.clone());
        assert_eq!(label(history.undo.first()).as_deref(), Some("Agent: 3"));
        assert_eq!(label(history.undo.last()).as_deref(), Some("Agent: 202"));
    }

    #[test]
    fn an_editor_step_without_a_label_is_named_alone() {
        let mut g = core_editor::e9::fresh_pen_graph().expect("graph");
        let mut history = SessionHistory::default();
        history
            .undo
            .push((String::new(), capture_graph_checkpoint(&g)));
        let reply = history_step(&mut g, &mut history, "undo", None);
        assert!(!reply.ok);
        assert_eq!(
            reply.error.as_deref(),
            Some("The last change was made in the editor, not through automation; undo it there")
        );
    }

    #[test]
    fn undo_and_redo_lay_out_changed_pages_immediately() {
        use scene_graph::types::{LayoutMode, NodeField, NodePatch, Slot};
        let mut next = 0u64;
        let ids: scene_graph::scene::IdGen = Rc::new(RefCell::new(move |_: &Graph| {
            next += 1;
            format!("0:{next}")
        }));
        let mut g = Graph::new(ids).expect("graph");
        let page = g.get_pages(false).into_iter().next().expect("page");
        let frame = g
            .create_node(
                "FRAME",
                &page,
                &NodePatch(vec![
                    NodeField::Width(Slot::Value(100.0)),
                    NodeField::Height(Slot::Value(20.0)),
                    NodeField::Layoutmode(Slot::Value(LayoutMode::Horizontal)),
                ]),
            )
            .expect("frame");
        let first = g
            .create_node(
                "RECTANGLE",
                &frame,
                &NodePatch(vec![
                    NodeField::Width(Slot::Value(30.0)),
                    NodeField::Height(Slot::Value(10.0)),
                ]),
            )
            .expect("first");
        let second = g
            .create_node(
                "RECTANGLE",
                &frame,
                &NodePatch(vec![
                    NodeField::Width(Slot::Value(10.0)),
                    NodeField::Height(Slot::Value(10.0)),
                ]),
            )
            .expect("second");
        let mut state = core_editor::layout::State::default();
        core_editor::layout::compute_all_layouts(&mut state, &mut g, Some(&page))
            .expect("initial layout");
        // The saved geometry is stale for the second child (as in a checkpoint taken before
        // layout): restoring this page must lay it out at once.
        g.update_node(&second, NodePatch(vec![NodeField::X(Slot::Value(10.0))]))
            .expect("stale");
        let saved = capture_graph_checkpoint(&g);
        g.update_node(&first, NodePatch(vec![NodeField::Width(Slot::Value(40.0))]))
            .expect("edit");
        let _ = g.drain();
        let mut history = SessionHistory::default();
        history.undo.push(("Agent: Edit".to_owned(), saved));
        let reply = history_step(&mut g, &mut history, "undo", None);
        assert!(reply.ok, "undo failed: {:?}", reply.error);
        assert_eq!(
            g.node(&second).and_then(|node| node.x.value().copied()),
            Some(30.0),
            "undo lays out the restored page immediately"
        );
        assert!(g.drain().is_empty(), "the layout events are drained");
        let reply = history_step(&mut g, &mut history, "redo", None);
        assert!(reply.ok, "redo failed: {:?}", reply.error);
        assert_eq!(
            g.node(&second).and_then(|node| node.x.value().copied()),
            Some(40.0),
            "redo lays out the restored page immediately"
        );
        assert!(g.drain().is_empty(), "the layout events are drained");
    }

    #[test]
    fn changed_pages_include_the_current_page_when_variables_change() {
        use scene_graph::scene::variables::{VarType, VarValue};
        use scene_graph::types::JsString;
        let mut next = 0u64;
        let ids: scene_graph::scene::IdGen = Rc::new(RefCell::new(move |_: &Graph| {
            next += 1;
            format!("0:{next}")
        }));
        let mut g = Graph::new(ids).expect("graph");
        let page = g.get_pages(false).into_iter().next().expect("page");
        let collection = g
            .create_collection(JsString::from("Tokens"))
            .expect("collection");
        let variable = g
            .create_variable(
                JsString::from("size"),
                VarType::Float,
                collection,
                Some(VarValue::Num(1.0)),
            )
            .expect("variable");
        let saved = capture_graph_checkpoint(&g);
        if let Some(variable) = g.variable_mut(&variable)
            && let Some((_, value)) = variable.values_by_mode.0.first_mut()
        {
            *value = VarValue::Num(2.0);
        }
        let pages = saved.changed_pages(&g, Some(&page));
        assert!(
            pages.contains(&page),
            "a variable change relayouts the current page"
        );
    }

    #[test]
    fn visual_diff_encode_failure_is_a_returned_tool_error() {
        assert!(returned_tool_error(
            "Visual diff image could not be encoded"
        ));
    }

    #[test]
    fn undo_drains_the_restore_events_from_the_journal() {
        let mut g = core_editor::e9::fresh_pen_graph().expect("graph");
        let _ = g.drain();
        let mut history = SessionHistory::default();
        let before = capture_graph_checkpoint(&g);
        let page = g.get_pages(false).into_iter().next().expect("page");
        use scene_graph::types::{JsString, NodeField, NodePatch, Slot};
        g.update_node(
            &page,
            NodePatch(vec![NodeField::Name(Slot::Value(JsString::from("Edited")))]),
        )
        .expect("edit");
        history.undo.push(("Agent: Edit".to_owned(), before));
        let _ = g.drain();
        let reply = history_step(&mut g, &mut history, "undo", None);
        assert!(reply.ok, "undo failed: {:?}", reply.error);
        assert!(
            g.drain().is_empty(),
            "the restore's events must not remain in the journal"
        );
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn undo_after_a_thrown_call_restores_and_reads_the_restored_document() {
        let _guard = FONT_TEST_LOCK.lock().await;
        let runner = CachedEditorRunner::new();
        let host = runner.start_session(None).expect("session");
        let reply = dispatch_tool(
            &host,
            "render",
            serde_json::json!({ "jsx": "<Frame name=\"UndoMe\" width={10} height={10} />" }),
        )
        .await;
        assert!(reply.ok, "render failed: {:?}", reply.error);
        let reply = dispatch_tool(
            &host,
            "render",
            serde_json::json!({ "jsx": "<Frame><Icon /></Frame>" }),
        )
        .await;
        assert!(!reply.ok, "the throwing render must fail");
        let (tx, rx) = oneshot::channel();
        host.dispatch(
            ToolCallRequest {
                command: "undo".to_owned(),
                args: serde_json::json!({}),
                cancelled: std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)),
            },
            tx,
        );
        let reply = rx.await.expect("reply");
        assert!(reply.ok, "undo failed: {:?}", reply.error);
        let read = dispatch_tool(&host, "get_page_tree", serde_json::json!({})).await;
        assert!(read.ok, "read after undo failed: {:?}", read.error);
        let dump = host.dump_state().await.expect("dump");
        let names: Vec<&str> = dump
            .get("nodes")
            .and_then(Value::as_array)
            .expect("nodes")
            .iter()
            .filter_map(|node| node.get("name").and_then(Value::as_str))
            .collect();
        assert!(
            !names.contains(&"UndoMe"),
            "undo restored the document before the render"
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
    async fn render_lays_out_before_the_post_step_loads_the_web_font() {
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
        // TS's `finishRenderPlacement` lays out before the post-step resolves Geist: the Frame
        // keeps the unloaded-font layout (116×116) and only the Text is sized by the post-step.
        assert_eq!(frame.get("width").and_then(Value::as_f64), Some(116.0));
        assert_eq!(frame.get("height").and_then(Value::as_f64), Some(116.0));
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
        // With the recorded Google response for `text=Aa`, Google serves Galada: TS at
        // 003ed1ce49 reports source `google` for this render and session 1 sees it.
        assert!(
            after.contains("\"status\":\"available\"") && after.contains("\"source\":\"google\""),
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
        // TS at 003ed1ce49 with the recorded responses loads Google's new subset face (19688
        // sfnt bytes) over the two settled shards.
        assert_eq!(loaded.as_ref().map(Vec::len), Some(19688));
        assert_eq!(shards, vec![19132, 5696]);
        core_font_host::reset_process_fonts();
        core_font_host::configure_process_fetch_offline();
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn estimate_fonts_follow_the_process_font_lifetime() {
        let _guard = FONT_TEST_LOCK.lock().await;
        crate::install_process_font_source();
        core_font_host::reset_process_fonts();
        core_font_host::configure_process_fetch_offline();

        let mut next = 0u64;
        let ids: scene_graph::scene::IdGen = Rc::new(RefCell::new(move |_: &Graph| {
            next += 1;
            format!("0:{next}")
        }));
        let mut g = Graph::new(ids).expect("graph");
        let page = g.get_pages(false).into_iter().next().expect("page");
        let frame = g
            .create_node(
                "FRAME",
                &page,
                &scene_graph::types::decode_node_patch(
                    r#"{"name":"Row","width":200,"height":100,"layoutMode":"HORIZONTAL"}"#,
                )
                .expect("frame props"),
            )
            .expect("frame");
        let text = g
            .create_node(
                "TEXT",
                &frame,
                &scene_graph::types::decode_node_patch(
                    r#"{"text":"Hello","fontFamily":"Inter","fontWeight":400,"fontSize":16,"textAutoResize":"WIDTH_AND_HEIGHT","width":0,"height":0}"#,
                )
                .expect("text props"),
            )
            .expect("text");
        let measure = |g: &mut Graph| {
            g.update_node(
                &text,
                scene_graph::types::decode_node_patch(r#"{"width":0,"height":0}"#)
                    .expect("reset props"),
            )
            .expect("reset size");
            core_editor::e9::layout_for_impact(g, std::slice::from_ref(&frame), &[])
                .expect("layout");
            let node = g.node(&text).expect("text node");
            (
                node.width.value().copied().expect("width"),
                node.height.value().copied().expect("height"),
            )
        };

        // Laying authored layers out reads the process faces for the estimate fallback of later
        // impact layouts on every thread, as TS's process-wide module `fontManager` does.
        core_editor::e9::layout_authored_nodes(&mut g, std::slice::from_ref(&frame))
            .expect("authored layout");

        let fallback = measure(&mut g);
        assert_eq!(
            fallback,
            (48.0, 23.0),
            "without faces the estimate uses the glyph-width fallback"
        );

        // A face another call or session loads into the process host is seen by the next
        // estimate, without reinstalling the estimate fonts.
        let host = core_font_host::process_host().expect("process host");
        assert!(
            host.borrow_mut()
                .load_bundled("Inter", "Regular")
                .expect("bundled Inter")
        );
        let expected = host
            .borrow()
            .measure_text_with_font(g.node(&text).expect("text"), None)
            .expect("Inter measures the text");
        let loaded = measure(&mut g);
        assert_ne!(loaded, fallback);
        assert_eq!(loaded.0, expected.width);
        assert_eq!(loaded.1, expected.height);

        // Sizing text reads the same process faces for later impact layouts.
        core_editor::e6::size_auto_resizing_text(&mut g, &text, false).expect("size text");

        // A fresh process (the recorder's reset) has none of the earlier process's faces.
        core_font_host::reset_process_fonts();
        let reset = measure(&mut g);
        assert_eq!(reset, fallback, "no stale estimate faces after reset");

        let host = core_font_host::process_host().expect("process host");
        assert!(
            host.borrow_mut()
                .load_bundled("Inter", "Regular")
                .expect("bundled Inter")
        );
        let reloaded = measure(&mut g);
        assert_eq!(
            reloaded, loaded,
            "a later face is seen without reinstalling"
        );

        core_font_host::reset_process_fonts();
        core_font_host::configure_process_fetch_offline();
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn editor_loaded_face_is_seen_by_the_estimate() {
        let _guard = FONT_TEST_LOCK.lock().await;
        crate::install_process_font_source();
        core_font_host::reset_process_fonts();
        core_font_host::configure_process_fetch_offline();

        // The process source is the estimate's only face source: a face loaded through the
        // editor's own FontManager (its host loader writes the process font host) must be seen.
        let runner = CachedEditorRunner::new();
        let session = runner.start_session(None).expect("session");
        let reply = dispatch_tool(
            &session,
            "render",
            serde_json::json!({ "jsx": "<Text>Old</Text>" }),
        )
        .await;
        assert!(reply.ok, "render failed: {:?}", reply.error);
        let dump = session.dump_state().await.expect("dump");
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
        assert!(
            core_font_host::process_loaded_data("Inter", "Black").is_none(),
            "the session start did not load Inter Black"
        );

        let mut next = 0u64;
        let ids: scene_graph::scene::IdGen = Rc::new(RefCell::new(move |_: &Graph| {
            next += 1;
            format!("0:{next}")
        }));
        let mut g = Graph::new(ids).expect("graph");
        let page = g.get_pages(false).into_iter().next().expect("page");
        let frame = g
            .create_node(
                "FRAME",
                &page,
                &scene_graph::types::decode_node_patch(
                    r#"{"name":"Row","width":200,"height":100,"layoutMode":"HORIZONTAL"}"#,
                )
                .expect("frame props"),
            )
            .expect("frame");
        let text = g
            .create_node(
                "TEXT",
                &frame,
                &scene_graph::types::decode_node_patch(
                    r#"{"text":"Hello","fontFamily":"Inter","fontWeight":900,"fontSize":16,"textAutoResize":"WIDTH_AND_HEIGHT","width":0,"height":0}"#,
                )
                .expect("text props"),
            )
            .expect("text");
        let measure = |g: &mut Graph| {
            g.update_node(
                &text,
                scene_graph::types::decode_node_patch(r#"{"width":0,"height":0}"#)
                    .expect("reset props"),
            )
            .expect("reset size");
            core_editor::e9::layout_for_impact(g, std::slice::from_ref(&frame), &[])
                .expect("layout");
            let node = g.node(&text).expect("text node");
            (
                node.width.value().copied().expect("width"),
                node.height.value().copied().expect("height"),
            )
        };
        let fallback = measure(&mut g);
        assert_eq!(
            fallback,
            (48.0, 23.0),
            "without faces the estimate uses the glyph-width fallback"
        );

        let reply = dispatch_tool(
            &session,
            "set_font",
            serde_json::json!({ "id": text_id, "family": "Inter", "style": "Black" }),
        )
        .await;
        assert!(reply.ok, "set_font failed: {:?}", reply.error);
        assert!(
            core_font_host::process_loaded_data("Inter", "Black").is_some(),
            "the editor's face load reached the process font source"
        );

        let host = core_font_host::process_host().expect("process host");
        let expected = host
            .borrow()
            .measure_text_with_font(g.node(&text).expect("text"), None)
            .expect("Inter Black measures the text");
        let loaded = measure(&mut g);
        assert_ne!(loaded, fallback);
        assert_eq!(loaded.0, expected.width);
        assert_eq!(loaded.1, expected.height);

        drop(session);
        core_font_host::reset_process_fonts();
        core_font_host::configure_process_fetch_offline();
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn estimate_fonts_are_shared_across_mcp_sessions_until_reset() {
        let _guard = FONT_TEST_LOCK.lock().await;
        core_font_host::reset_process_fonts();
        crate::configure_recorded_web_fonts(recorded_fonts_root())
            .expect("recorded fonts configure");
        let galada_loaded = || {
            core_font_host::process_host()
                .expect("process host")
                .borrow()
                .loaded_data("Galada", "Regular")
                .is_some()
        };
        assert!(!galada_loaded(), "a fresh process has no Galada");

        // A session loads Galada into the process-wide font state.
        let loader = EditorToolHost::new(DocumentSource::Empty).expect("loader session");
        let reply = dispatch_tool(
            &loader,
            "render",
            serde_json::json!({ "jsx": "<Text fontFamily=\"Galada\" size={16}>Aa</Text>" }),
        )
        .await;
        assert!(reply.ok, "render failed: {:?}", reply.error);
        assert!(
            galada_loaded(),
            "the session loaded Galada into the process"
        );
        drop(loader);

        // A later MCP session in the same process starts with those faces, as TS's module
        // fontManager keeps them for the process's life.
        let later = EditorToolHost::new(DocumentSource::Empty).expect("later session");
        assert!(galada_loaded(), "a later session sees the process's faces");
        drop(later);

        // A fresh process (the recorder's per-session reset) has none of those faces.
        core_font_host::reset_process_fonts();
        assert!(!galada_loaded(), "a reset process has no Galada");
        let fresh = EditorToolHost::new(DocumentSource::Empty).expect("fresh session");
        assert!(
            !galada_loaded(),
            "a session after the reset sees no stale faces"
        );
        drop(fresh);

        core_font_host::reset_process_fonts();
        core_font_host::configure_process_fetch_offline();
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn pen_session_measures_empty_text_with_the_process_faces() {
        let _guard = FONT_TEST_LOCK.lock().await;
        crate::install_process_font_source();
        core_font_host::reset_process_fonts();
        core_font_host::configure_process_fetch_offline();
        let fixture = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../app-cases/fixtures/pen-empty-text.pen");
        let runner = CachedEditorRunner::new();
        let host = runner.start_session(Some(fixture)).expect("session");
        let dump = host.dump_state().await.expect("dump");
        let node = dump
            .get("nodes")
            .and_then(Value::as_array)
            .expect("nodes")
            .iter()
            .find(|node| node.get("name").and_then(Value::as_str) == Some("Empty Text"))
            .expect("empty text node");
        assert_eq!(node.get("height").and_then(Value::as_f64), Some(39.0));
        core_font_host::reset_process_fonts();
        core_font_host::configure_process_fetch_offline();
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn route_unrouted_connector_measures_its_label_with_the_process_faces() {
        let _guard = FONT_TEST_LOCK.lock().await;
        crate::install_process_font_source();
        core_font_host::reset_process_fonts();
        core_font_host::configure_process_fetch_offline();
        let host = core_font_host::process_host().expect("process host");
        assert!(
            host.borrow_mut()
                .load_bundled("Inter", "Medium")
                .expect("bundled Inter Medium")
        );
        let mut next = 0u64;
        let ids: scene_graph::scene::IdGen = Rc::new(RefCell::new(move |_: &Graph| {
            next += 1;
            format!("0:{next}")
        }));
        let mut g = Graph::new(ids).expect("graph");
        let page = g.get_pages(false).into_iter().next().expect("page");
        let endpoint = |x: f64| scene_graph::types::ConnectorEndpoint {
            magnet: scene_graph::types::ConnectorMagnet::None,
            node_id: None,
            position: scene_graph::types::Vector { x, y: 0.0 },
        };
        let text = JsString::from("Hi");
        let connector = g
            .create_connector(
                &page,
                endpoint(0.0),
                endpoint(100.0),
                None,
                None,
                None,
                Some(&text),
                scene_graph::types::NodePatch::default(),
            )
            .expect("connector");
        let parts = g
            .connector_sublayers(g.node(&connector).expect("connector node"))
            .expect("sublayers");
        // An unrouted connector: its line has no vertices, and the label carries a stale box.
        g.update_node(
            &parts.line,
            scene_graph::types::decode_node_patch(
                r#"{"vectorNetwork":{"vertices":[],"segments":[],"regions":[]}}"#,
            )
            .expect("empty route"),
        )
        .expect("clear route");
        g.update_node(
            &parts.label,
            scene_graph::types::decode_node_patch(r#"{"width":100,"height":10}"#).expect("box"),
        )
        .expect("stale box");
        let label = g.node(&parts.label).cloned().expect("label");
        let expected = host
            .borrow()
            .measure_text_with_font(&label, None)
            .expect("Inter Medium measures the label");
        assert!(expected.width < 20.0, "glyph advance width: {expected:?}");
        let mut state = LayoutState::default();
        compute_all_layouts(&mut state, &mut g, None).expect("layout");
        let width = g
            .node(&parts.label)
            .and_then(|node| node.width.value().copied())
            .expect("label width");
        assert_eq!(width, expected.width);

        // A fresh process (the recorder's reset) falls back to the glyph-width estimate.
        core_font_host::reset_process_fonts();
        g.update_node(
            &parts.label,
            scene_graph::types::decode_node_patch(r#"{"width":100,"height":10}"#).expect("box"),
        )
        .expect("stale box");
        g.update_node(
            &parts.line,
            scene_graph::types::decode_node_patch(
                r#"{"vectorNetwork":{"vertices":[],"segments":[],"regions":[]}}"#,
            )
            .expect("empty route"),
        )
        .expect("clear route");
        let mut state = LayoutState::default();
        compute_all_layouts(&mut state, &mut g, None).expect("layout");
        let fallback = g
            .node(&parts.label)
            .and_then(|node| node.width.value().copied())
            .expect("label width");
        assert_eq!(fallback, 20.0);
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

    #[test]
    fn browser_window_commands_run_over_app_browser_webview() {
        struct FakeWebview;
        impl app_browser::Webview for FakeWebview {
            fn open(&self, _url: &str) -> Result<(), String> {
                Ok(())
            }
            fn navigate(&self, _url: &str) -> Result<(), String> {
                Ok(())
            }
            fn back(&self) -> Result<(), String> {
                Ok(())
            }
            fn forward(&self) -> Result<(), String> {
                Ok(())
            }
            fn reload(&self) -> Result<(), String> {
                Ok(())
            }
            fn set_zoom(&self, _percent: f64) -> Result<(), String> {
                Ok(())
            }
            fn set_device(&self, _width: f64, _height: f64) -> Result<(), String> {
                Ok(())
            }
            fn close(&self) -> Result<(), String> {
                Ok(())
            }
            fn evaluate(
                &self,
                request: &app_browser::ScriptRequest,
            ) -> Result<serde_json::Value, String> {
                match request {
                    app_browser::ScriptRequest::ReadElement { .. } => Ok(Value::String(
                        r#"{"tag":"button","role":"button","text":"Buy now","box":{"x":1,"y":2,"width":30,"height":40}}"#
                            .to_owned(),
                    )),
                    app_browser::ScriptRequest::ReadOutline => Ok(Value::String(
                        r#"{"headings":[{"text":"Example Domain","selector":"h1","level":1}],"links":[],"buttons":[],"inputs":[]}"#
                            .to_owned(),
                    )),
                    _ => Ok(Value::String(String::new())),
                }
            }
            fn screenshot(&self, _kind: &str) -> Result<serde_json::Value, String> {
                Ok(Value::String(
                    "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNkYAAAAAYAAjCB0C8AAAAASUVORK5CYII="
                        .to_owned(),
                ))
            }
            fn listen(
                &self,
                _channel: app_browser::WebviewChannel,
                _handler: Box<dyn FnMut(serde_json::Value) + 'static>,
            ) -> Result<Box<dyn FnOnce()>, String> {
                Ok(Box::new(|| {}))
            }
            fn schedule(
                &self,
                _ms: f64,
                _on_time: Box<dyn FnOnce() + 'static>,
            ) -> Box<dyn FnOnce()> {
                Box::new(|| {})
            }
        }
        struct FakeCanvas;
        impl app_browser::shot::BrowserCanvas for FakeCanvas {
            fn place_image_files(
                &mut self,
                _files: &[app_browser::shot::BrowserImageFile],
                _x: f64,
                _y: f64,
            ) -> Result<(), String> {
                Ok(())
            }
            fn paste_web_clipboard_html(&mut self, _html: &str) -> Result<bool, String> {
                Ok(true)
            }
        }
        let webview = FakeWebview;
        let mut canvas = FakeCanvas;
        let mut state = app_browser::BrowserSessionState {
            open: true,
            ..Default::default()
        };
        let loaded = crate::browser::run_window_command(
            "browser_load_page",
            &json!({ "url": "example.com" }),
            true,
            &mut state,
            &webview,
            &mut canvas,
        )
        .expect("load");
        assert_eq!(
            loaded,
            json!({ "loaded": true, "url": "https://example.com/" })
        );
        assert_eq!(state.url.as_deref(), Some("https://example.com/"));
        let shot = crate::browser::run_window_command(
            "browser_screenshot",
            &json!({ "kind": "visible" }),
            true,
            &mut state,
            &webview,
            &mut canvas,
        )
        .expect("screenshot");
        assert_eq!(
            shot,
            json!({
                "base64": "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNkYAAAAAYAAjCB0C8AAAAASUVORK5CYII=",
                "mimeType": "image/png"
            })
        );
        let element = crate::browser::run_window_command(
            "browser_read_element",
            &json!({ "selector": "button.cta" }),
            true,
            &mut state,
            &webview,
            &mut canvas,
        )
        .expect("element");
        assert_eq!(
            element,
            json!({
                "untrustedPageText": true,
                "tag": "button",
                "role": "button",
                "text": "Buy now",
                "box": { "x": 1, "y": 2, "width": 30, "height": 40 }
            })
        );
        let outline = crate::browser::run_window_command(
            "browser_read_outline",
            &json!({}),
            true,
            &mut state,
            &webview,
            &mut canvas,
        )
        .expect("outline");
        assert_eq!(outline["headings"][0]["text"], json!("Example Domain"));
        state.open = false;
        let closed = crate::browser::run_window_command(
            "browser_load_page",
            &json!({ "url": "example.com" }),
            true,
            &mut state,
            &webview,
            &mut canvas,
        )
        .expect_err("closed window");
        assert_eq!(closed, app_browser::tools::BROWSER_WINDOW_CLOSED);
        state.open = true;
        let headless = crate::browser::run_window_command(
            "browser_load_page",
            &json!({ "url": "example.com" }),
            false,
            &mut state,
            &webview,
            &mut canvas,
        )
        .expect_err("desktop only");
        assert_eq!(headless, app_browser::tools::BROWSER_DESKTOP_ONLY);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn browser_backend_is_shared_with_new_documents() {
        struct SharedTestBrowser {
            calls: std::sync::Arc<std::sync::Mutex<Vec<String>>>,
        }
        impl crate::browser::BrowserApp for SharedTestBrowser {
            fn call(
                &mut self,
                command: &str,
                args: Value,
            ) -> Result<crate::browser::BrowserReply, String> {
                if let Ok(mut calls) = self.calls.lock() {
                    calls.push(format!("{command} {args}"));
                }
                Ok(crate::browser::BrowserReply {
                    result: json!({}),
                    target: None,
                })
            }
        }
        let calls = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let runner = CachedEditorRunner::new();
        let host = runner
            .start_session_with_browser(
                None,
                Some(Box::new(SharedTestBrowser {
                    calls: std::sync::Arc::clone(&calls),
                })),
            )
            .expect("session");
        let reopened = dispatch_tool(&host, "document", json!({ "action": "new" })).await;
        assert!(reopened.ok, "{:?}", reopened.error);
        let (tx, rx) = tokio::sync::oneshot::channel();
        pairdraw_mcp_server::ToolHost::dispatch(
            &host,
            pairdraw_mcp_server::ToolCallRequest {
                command: "tool".to_owned(),
                args: json!({
                    "name": "browser",
                    "args": { "action": "element" },
                    "document_id": "doc-2"
                }),
                cancelled: std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)),
            },
            tx,
        );
        let reply = rx.await.expect("reply");
        assert!(
            reply.ok,
            "browser call on a second document failed: {:?}",
            reply.error
        );
        assert_eq!(reply.result, Some(json!({ "imported": true })));
        assert_eq!(calls.lock().map(|calls| calls.len()).unwrap_or(0), 1);
    }

    #[test]
    fn image_ai_generate_schema_validates_prompt() {
        let shape = crate::schemas::image_ai_action_schema("generate_image").expect("schema");
        let args = super::json_value_to_js(&serde_json::json!({"prompt": "a sunset"}));
        let res = super::validate_args("image_ai", &shape, args);
        assert!(res.is_ok(), "{res:?}");
        let empty = super::json_value_to_js(&serde_json::json!({}));
        let err = super::validate_args("image_ai", &shape, empty).expect_err("missing prompt");
        assert_eq!(
            err,
            "Invalid arguments for image_ai:\n× Missing required argument \"prompt\"\n  → at prompt"
        );
    }
}
