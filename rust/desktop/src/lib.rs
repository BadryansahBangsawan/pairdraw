//! Slice U0 of the native app (`docs/specs/rust-native-ui.md`): the `rust/desktop` skeleton. An
//! empty Slint 1.19.1 shell around a canvas that draws the open `.pen`/`.fig` page with
//! `rust/renderer`, pans and zooms with the TS viewport transform, and can run headless on
//! Slint's testing backend with a CPU raster of the canvas (`render_viewport_png`).

pub mod browser;
#[cfg(not(target_os = "macos"))]
mod canvas_backing;
pub mod clipboard;
mod command_labels;
pub mod diagnostics_events;
pub mod document;
pub mod end;
pub mod export;
pub mod font_cache;
pub mod fuzzy;
#[cfg(not(target_os = "macos"))]
pub mod graphics;
pub mod imported;
mod kept;
pub mod list_rows;
pub mod mcp;
pub mod media;
mod media_keys;
pub mod memory;
pub mod menu;
pub mod number_field;
#[cfg(target_os = "macos")]
pub mod open_files;
pub mod panes;
mod reach;
pub mod render;
#[cfg(target_os = "macos")]
pub mod reopen;
#[cfg(target_os = "macos")]
mod run_loop;
mod saving;
pub mod services;
pub mod shell;
pub mod shot_labels;
#[cfg(not(target_os = "macos"))]
pub mod single_instance;
pub mod stack;
mod stale;
pub mod storage;
pub mod styler;
#[cfg(not(target_os = "macos"))]
pub mod system;
#[cfg(target_os = "macos")]
pub mod terminate;
#[cfg(target_os = "macos")]
pub mod update_menu;
pub mod web_fonts;
#[cfg(not(target_os = "macos"))]
mod webview_host;
#[cfg(target_os = "windows")]
mod wheel_windows;
pub mod window_buttons;
pub mod workspace;
pub mod xkb;
pub use core_editor::e3::viewport;

use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;

use document::Document;
use js_value::JsValue;
use render::{CanvasRender, encode_rgba_png};
use scene_graph::scene::Graph;
use scene_graph::scene::extra::paragraph_styles_after_text_change;
use scene_graph::types::{JsString, StyleRun, TextParagraphStyle};
use viewport::{Viewport, WheelInput, WheelStepper};

pub use pairdraw_desktop_ui::*;

/// Encodes a document for `path` (`.pen` or `.fig`) with every page it has, rendering a real
/// 512×512 `.fig` thumbnail through `pairdraw_renderer` (`core_export::fig_thumbnail`), matching TS
/// `fig/export/setup.ts`. The preview shows `shown`, the page in front (`buildFigFile` passes
/// `state.currentPageId`).
pub fn encode_document_for_path(
    document: &mut Document,
    path: &str,
    shown: &JsString,
) -> Result<Vec<u8>, String> {
    let (contents, _) = begin_with_warnings(document, path, shown)?;
    contents.finish()
}

/// [`encode_document_for_path`] up to the document's last read, and what the format could not hold
/// (`ExportResult.warningDetails`).
fn begin_with_warnings(
    document: &mut Document,
    path: &str,
    shown: &JsString,
) -> Result<(saving::Contents, Vec<JsValue>), String> {
    if !path.to_ascii_lowercase().ends_with(".pen") {
        let name = app_documents::files::document_name_from_fig_path(path);
        let fig = document.begin_fig(&name, Some(shown))?;
        return Ok((fig.into(), Vec::new()));
    }
    document.load_all_pages()?;
    let written = core_editor::e9::write_pen_document(document.graph_mut())?;
    let JsValue::Object(mut written) = written else {
        return Err("Error: the .pen writer returned no document".to_owned());
    };
    let text = match written.remove("data") {
        Some(JsValue::String(units)) => String::from_utf16_lossy(&units),
        _ => String::new(),
    };
    let warnings = match written.remove("warningDetails") {
        Some(JsValue::Array(details)) => details,
        _ => Vec::new(),
    };
    Ok((text.into_bytes().into(), warnings))
}

/// The top bar's height (`ShellTopBar`: `h-11`), above the canvas region.
pub const TOP_BAR_HEIGHT: f64 = 44.0;

/// A document at one moment: which changes it had, those its history does not hold, and where it
/// stood in that history.
#[derive(Clone, Copy)]
pub(crate) struct Mark {
    pub revision: u64,
    outside: u64,
    history: scene_graph::scene::undo::Position,
}

/// The editor session of one open document: the graph, the editor state over it, the viewport
/// and the Skia renderer. Document state stays in `shared/core-editor` (ADR-028); U0 sends no
/// commands yet, so the graph is only read.
pub struct App {
    pub document: Document,
    pub editor: core_editor::Editor,
    pub page_id: JsString,
    pub viewport: Viewport,
    stepper: WheelStepper,
    /// Settings › Canvas › Speed.
    zoom_speed: f64,
    pub render: CanvasRender,
    pub dirty: bool,
    /// The viewport at the start of a pinch gesture (`ScaleRotateGestureHandler`).
    pinch_base: Option<Viewport>,
    /// The file the document was opened from or last saved to.
    pub path: Option<String>,
    /// The name the document has when its file does not give it: a draft's, a copy's, or the one
    /// typed in its tab.
    pub name: Option<String>,
    /// This one only stands behind the loading screen until its file is read. It goes then, with
    /// whatever was done to it: it is never saved or kept.
    pub waits_for_file: bool,
    /// `savedRevision` and `savedHistory`: the document as it was opened or last saved.
    saved: Mark,
    /// The changes the history does not hold: an agent's, typing, a new name.
    pub mcp_edits: u64,
    /// Those of `mcp_edits` that are steps of the history as well.
    stepped_edits: u64,
    /// The revision that counted the latest typed text, and the changes of the history then.
    typed_at: Option<(u64, u64)>,
    /// What the last save could not put in its file; the shell takes it to say so.
    pub(crate) write_warnings: Vec<JsValue>,
    /// The layer being typed into and its text when that was last counted as a change.
    typed: Option<(JsString, Vec<u16>)>,
    /// The canvas pointer input (tools, drags, text typing).
    pub input: shell::canvas_input::Input,
    /// An input method's composition in progress (`CompositionDraft`,
    /// `canvas/text-edit/editing.ts:174`).
    ime: Option<ImeDraft>,
    /// `createRecentPages`: visited pages, most recent first, the current one leading; at most
    /// eight. May name deleted pages.
    pub recent_pages: Vec<JsString>,
    /// The pages of an opened `.fig` that were read, and laid out with their fonts.
    prepared_pages: HashSet<JsString>,
    /// Per-document desktop services: autosave, recovery, outside-change watch, and save failures.
    pub services: services::DocumentServices,
    /// The stylesheet the document's variables follow.
    pub token_css: shell::variables::TokenCssSession,
    /// Whether canvas rulers are shown (`store.state.showRulers`).
    pub show_rulers: bool,
    /// Whether the pixel grid overlay is shown when zoomed in (`store.state.showPixelGrid`).
    pub show_pixel_grid: bool,
    /// Whether canvas annotations are shown (`store.state.showAnnotations`).
    pub show_annotations: bool,
    /// `state.guides.selected`.
    /// The layer of the design issue being pointed at.
    pub issue_highlight: Option<pairdraw_renderer::overlays::state::DesignIssueHighlight>,
    pub selected_guide: Option<pairdraw_renderer::overlays::state::GuideSelection>,
    /// The pointer's last place on the canvas (`cursorCanvasX`, `cursorCanvasY`).
    pub canvas_cursor: Option<(f64, f64)>,
    /// Whether layout grids are shown (`store.state.showLayoutGrids !== false`).
    pub show_layout_grids: bool,
    /// Code mode: the canvas shows the selection's distances without a key held.
    pub inspecting: bool,
    /// The split views of the canvas area.
    panes: panes::Panes,
    /// The playing prototype, while this document shows it instead of the editor.
    pub play: Option<Box<shell::prototype::play::Play>>,
    /// What agents did here, and where they stand.
    pub agents: shell::agents::DocAgents,
    /// The steps of an agent played back in place of the document.
    pub replay: Option<Box<shell::agents::Replay>>,
}

/// The text a composition replaces: the text, range and caret when it started.
#[derive(Clone, Debug)]
struct ImeDraft {
    base: Vec<u16>,
    base_runs: Vec<StyleRun>,
    base_paragraphs: Vec<TextParagraphStyle>,
    start: usize,
    end: usize,
    cursor: usize,
    anchor: usize,
}

/// The canvas's reading of winit's `WindowEvent::Ime`: a composition update or a commit; the
/// input method turning on or off is left to Slint.
pub fn ime_from_winit(event: &slint::winit_030::winit::event::Ime) -> Option<ImeEvent> {
    use slint::winit_030::winit::event::Ime;
    match event {
        Ime::Preedit(text, _) => Some(ImeEvent::Preedit(text.clone())),
        Ime::Commit(text) => Some(ImeEvent::Commit(text.clone())),
        Ime::Enabled | Ime::Disabled => None,
    }
}

/// An input method event on the canvas text editor, as winit's `WindowEvent::Ime` reports it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ImeEvent {
    /// The text being composed (`compositionupdate`); empty ends it without text.
    Preedit(String),
    /// The text the input method settled on (`compositionend` with data).
    Commit(String),
}

/// Registers the process font host as the text estimate's face source, as TS's module
/// `fontManager` serves every estimate (the MCP host's `install_process_font_source`).
fn install_process_font_source() {
    core_editor::e10::set_process_face_source(|family, style| {
        core_font_host::process_loaded_data(family, style).map(|data| match data {
            core_font_host::FontData::Static(bytes) => core_editor::e10::FontData::Static(bytes),
            core_font_host::FontData::Owned(bytes) => core_editor::e10::FontData::Owned(bytes),
        })
    });
}

/// A canvas pointer event's kind, as the Slint `TouchArea` reports it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PointerKind {
    Down,
    Move,
    Up,
    Cancel,
}

/// The installed system font families (`localFonts.list()` in TS), from the platform's font
/// manager, read once.
struct SystemFonts(Option<Vec<String>>);

impl core_font_host::LocalFontSource for SystemFonts {
    fn list_families(&mut self) -> Vec<String> {
        self.0
            .get_or_insert_with(|| {
                skia_safe::FontMgr::new()
                    .family_names()
                    .filter(|family| !family.starts_with('.'))
                    .collect()
            })
            .clone()
    }

    fn load_face(&mut self, family: &str, style: &str) -> Option<Vec<u8>> {
        if family.starts_with('.') {
            return None;
        }
        let (weight, italic) = sg_font_style::parse(style);
        let slant = if italic {
            skia_safe::font_style::Slant::Italic
        } else {
            skia_safe::font_style::Slant::Upright
        };
        let font_style = skia_safe::FontStyle::new(
            skia_safe::font_style::Weight::from(weight.round() as i32),
            skia_safe::font_style::Width::NORMAL,
            slant,
        );
        let mgr = skia_safe::FontMgr::new();
        let typeface = mgr.match_family_style(family, font_style)?;
        if !typeface.family_name().eq_ignore_ascii_case(family) {
            return None;
        }
        let (bytes, ttc_index) = typeface.to_font_bytes()?;
        (ttc_index == 0).then_some(bytes)
    }
}

/// Lists the installed system fonts in the font picker. The window app does this; headless
/// runs (flows, tests) keep the bundled fonts only, as a headless TS host does.
pub fn install_system_fonts() {
    if let Ok(host) = core_font_host::process_host() {
        host.borrow_mut()
            .set_local_font_source(Some(Box::new(SystemFonts(None))));
        SYSTEM_FONTS.store(true, std::sync::atomic::Ordering::Relaxed);
    }
}

/// Whether the installed fonts are offered.
static SYSTEM_FONTS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// A face of an installed family: its weight, whether it is slanted, and its name.
pub(crate) type SystemFace = (f64, bool, String);

/// The faces an installed family has at its normal width, as the platform names them; `None` for
/// a family that is not installed.
pub(crate) fn system_family_faces(family: &str) -> Option<Vec<SystemFace>> {
    thread_local! {
        static KNOWN: std::cell::RefCell<std::collections::HashMap<String, Option<Vec<SystemFace>>>> =
            std::cell::RefCell::default();
    }
    if !SYSTEM_FONTS.load(std::sync::atomic::Ordering::Relaxed) || family.starts_with('.') {
        return None;
    }
    KNOWN.with(|known| {
        known
            .borrow_mut()
            .entry(family.to_owned())
            .or_insert_with(|| {
                let mut styles = skia_safe::FontMgr::new().match_family(family);
                let mut faces: Vec<SystemFace> = Vec::new();
                for index in 0..styles.count() {
                    let (style, name) = styles.style(index);
                    let weight = f64::from(*style.weight());
                    let italic = style.slant() != skia_safe::font_style::Slant::Upright;
                    let name = name.unwrap_or_default();
                    if !faces
                        .iter()
                        .any(|(w, i, n)| (*w, *i) == (weight, italic) && *n == name)
                    {
                        faces.push((weight, italic, name));
                    }
                }
                (!faces.is_empty()).then_some(faces)
            })
            .clone()
    })
}

/// The modifier keys of a Slint pointer event (`control` is ⌘ on macOS, `meta` is ⌃).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Modifiers {
    pub control: bool,
    pub alt: bool,
    pub shift: bool,
    pub meta: bool,
}

impl Modifiers {
    /// DOM `(metaKey, ctrlKey)`.
    fn dom(self) -> (bool, bool) {
        if cfg!(target_os = "macos") {
            (self.control, self.meta)
        } else {
            (self.meta, self.control)
        }
    }
}

impl App {
    /// Opens `path` and fits its first page into a `width`×`height` logical canvas, as the TS
    /// app's `zoomToFit` does on open. `theme` is the app's resolved interface theme, which the
    /// editor gets as the TS session does (`state.theme`). A page with no stored background stays
    /// light: the graph replaces that of a new tab (`replaceGraph`), which gives it no default.
    pub fn open(
        path: &str,
        width: f64,
        height: f64,
        theme: Option<core_editor::e3::InterfaceTheme>,
    ) -> Result<App, String> {
        let before = desktop_services::watch::read_file_fingerprint(std::path::Path::new(path));
        App::for_file(path, before, Document::open(path)?, width, height, theme)
    }

    /// The document of `path`, which another thread read ([`imported`]).
    pub(crate) fn open_imported(
        path: &str,
        file: &imported::Imported,
        width: f64,
        height: f64,
        theme: Option<core_editor::e3::InterfaceTheme>,
    ) -> Result<App, String> {
        let document = Document::from_imported(file)?;
        App::for_file(path, None, document, width, height, theme)
    }

    fn for_file(
        path: &str,
        before: Option<desktop_services::watch::FileFingerprint>,
        document: Document,
        width: f64,
        height: f64,
        theme: Option<core_editor::e3::InterfaceTheme>,
    ) -> Result<App, String> {
        let mut app = App::with_document(document, width, height, theme)?;
        app.path = Some(path.to_owned());
        app.services =
            services::DocumentServices::new_for_read(path, before, app.saved.revision, true, true);
        Ok(app)
    }

    /// A document from its `.fig` bytes, with no file of its own.
    pub fn open_bytes(
        bytes: &[u8],
        width: f64,
        height: f64,
        theme: Option<core_editor::e3::InterfaceTheme>,
    ) -> Result<App, String> {
        App::with_document(Document::open_fig(bytes)?, width, height, theme)
    }

    /// A document from `.pen` text the app carries, with no file of its own.
    pub fn open_pen_text(
        name: &str,
        text: &str,
        width: f64,
        height: f64,
        theme: Option<core_editor::e3::InterfaceTheme>,
    ) -> Result<App, String> {
        let document = Document::open_pen(&format!("{name}.pen"), text)?;
        let mut app = App::with_document(document, width, height, theme)?;
        app.name = Some(name.to_owned());
        Ok(app)
    }

    /// Restores a recovery copy from its `.fig` bytes as an unsaved document.
    pub fn open_recovery_bytes(
        snapshot_id: &str,
        bytes: &[u8],
        width: f64,
        height: f64,
        theme: Option<core_editor::e3::InterfaceTheme>,
        recovery_enabled: bool,
        autosave_enabled: bool,
    ) -> Result<App, String> {
        let document = Document::open_fig(bytes)?;
        let mut app = App::with_document(document, width, height, theme)?;
        app.services = services::DocumentServices::new_blank(
            app.revision(),
            recovery_enabled,
            autosave_enabled,
        );
        let _ = app
            .services
            .recovery
            .adopt_recovery_snapshot(snapshot_id.to_owned());
        // Force unsaved so closing prompts to save the recovered document.
        app.mark_changed();
        Ok(app)
    }

    /// A new empty design (`createDocumentTab('design')`) in a `width`×`height` canvas.
    pub fn blank(
        width: f64,
        height: f64,
        theme: Option<core_editor::e3::InterfaceTheme>,
    ) -> Result<App, String> {
        let mut document = Document::blank()?;
        // Only a new document's first page takes the theme's background (create.ts:234-240).
        core_editor::Editor::new_with_theme(document.graph_mut(), theme)?;
        App::with_document(document, width, height, theme)
    }

    fn with_document(
        mut document: Document,
        width: f64,
        height: f64,
        theme: Option<core_editor::e3::InterfaceTheme>,
    ) -> Result<App, String> {
        let page_id = document
            .first_page()
            .ok_or_else(|| "Document has no pages.".to_owned())?;
        install_process_font_source();
        let mut render = CanvasRender::new();
        render.prepare(document.graph(), &page_id)?;
        // `prepareForExport`: layout runs again with the resolved faces' measurer, so the
        // geometry the canvas draws is the exported geometry.
        if let Some(host) = render.font_host() {
            let measurer = host.install();
            let mut layout_state = core_editor::layout::State::default();
            // Derived, so opening a file is no edit of it.
            let _ = document.graph_mut().apply_derived_layout_during(|graph| {
                core_editor::layout::compute_all_layouts(&mut layout_state, graph, Some(&page_id))
            });
            drop(measurer);
        }
        let mut editor = core_editor::Editor::new(document.graph_mut())?;
        editor.observe_edits(document.edits.clone());
        editor.keeps_selection = true;
        editor.state.theme = theme;
        editor.set_viewport_motion(true);
        let mut viewport = Viewport::new(width, height);
        viewport.zoom_to_fit(document.graph(), &page_id);
        let saved = Mark {
            revision: 0,
            outside: 0,
            history: editor.undo.position(),
        };
        let mut app = App {
            document,
            editor,
            page_id,
            viewport,
            stepper: WheelStepper::new(viewport::WheelPlatform::current()),
            zoom_speed: 1.0,
            render,
            dirty: true,
            pinch_base: None,
            path: None,
            saved,
            mcp_edits: 0,
            stepped_edits: 0,
            typed_at: None,
            write_warnings: Vec::new(),
            name: None,
            waits_for_file: false,
            typed: None,
            input: shell::canvas_input::Input::default(),
            ime: None,
            recent_pages: Vec::new(),
            prepared_pages: HashSet::new(),
            services: services::DocumentServices::new_blank(0, true, true),
            token_css: shell::variables::TokenCssSession::default(),
            show_rulers: false,
            show_pixel_grid: true,
            show_annotations: false,
            issue_highlight: None,
            selected_guide: None,
            canvas_cursor: None,
            show_layout_grids: true,
            inspecting: false,
            panes: panes::Panes::new(width, height),
            play: None,
            agents: shell::agents::DocAgents::default(),
            replay: None,
        };
        app.recent_pages.push(app.page_id.clone());
        app.prepared_pages.insert(app.page_id.clone());
        app.saved = app.mark();
        app.services = services::DocumentServices::new_blank(app.saved.revision, true, true);
        app.sync_editor_view();
        Ok(app)
    }

    /// `changes.revision()`: one count of everything that changed the document, whoever did it.
    /// Autosave, recovery, the draft and the unsaved mark all go by it.
    pub fn revision(&self) -> u64 {
        self.editor.undo.changes().saturating_add(self.mcp_edits)
    }

    /// `hasUnsavedChanges()`: the document changed since it was opened or saved. One whose history is
    /// back where it was then, by undo or redo, holds the same again, unless something the history
    /// does not hold changed since.
    pub fn has_unsaved_changes(&self) -> bool {
        let (now, saved) = (self.mark(), &self.saved);
        !self.waits_for_file
            && (self.typed_since()
                || now.revision != saved.revision
                    && (now.outside != saved.outside
                        || now.history != saved.history
                        || self.typing_is_open(saved)))
    }

    /// The document as it is now, for a save to say what it holds.
    pub(crate) fn mark(&self) -> Mark {
        Mark {
            revision: self.revision(),
            outside: self.mcp_edits.saturating_sub(self.stepped_edits),
            history: self.editor.undo.position(),
        }
    }

    /// Whether text was typed since `saved` that the history does not hold yet: its step comes when
    /// the edit ends.
    fn typing_is_open(&self, saved: &Mark) -> bool {
        self.typed_at.is_some_and(|(revision, changes)| {
            revision > saved.revision && changes == self.editor.undo.changes()
        })
    }

    /// Whether the text being typed is not counted yet: typing writes the layer as it goes, and
    /// its undo step comes when the edit ends.
    fn typed_since(&self) -> bool {
        self.input
            .text
            .as_ref()
            .is_some_and(|session| match &self.typed {
                Some((id, text)) if *id == session.node_id => *text != session.text,
                _ => session.text != session.before_text,
            })
    }

    fn count_typing(&mut self) {
        if self.typed_since() {
            self.mark_stepped();
            self.typed_at = Some((self.revision(), self.editor.undo.changes()));
            self.typed = self
                .input
                .text
                .as_ref()
                .map(|session| (session.node_id.clone(), session.text.clone()));
        }
    }

    /// `isBlankDocument()`: a new design nobody has edited or saved.
    pub fn is_blank(&self) -> bool {
        self.path.is_none()
            && self.editor.undo.changes() == 0
            && self.mcp_edits == 0
            && !self.has_unsaved_changes()
    }

    /// The document's pages as the tab registry keeps them, and the page in front.
    pub fn page_refs(&self) -> Vec<app_documents::PageRef> {
        let graph = self.document.graph();
        graph
            .get_pages(false)
            .into_iter()
            .map(|id| app_documents::PageRef {
                name: graph
                    .node(&id)
                    .and_then(|node| node.name.value().map(|name| name.spelled()))
                    .unwrap_or_default(),
                id: id.spelled(),
            })
            .collect()
    }

    /// `createShape('RECTANGLE', x, y, w, h)` on the shown page: one history change.
    pub fn add_rectangle(&mut self, x: f64, y: f64, width: f64, height: f64) -> Result<(), String> {
        let App {
            document, editor, ..
        } = self;
        editor.create_shape(
            document.graph_mut(),
            "RECTANGLE",
            x,
            y,
            width,
            height,
            None,
            None,
        )?;
        self.dirty = true;
        Ok(())
    }

    /// Document display name derived from the file path, or `"Untitled"`.
    pub fn document_name(&self) -> String {
        self.name
            .clone()
            .or_else(|| {
                self.path
                    .as_deref()
                    .map(app_documents::files::document_name_from_fig_path)
            })
            .unwrap_or_else(|| "Untitled".to_owned())
    }

    /// `changes.markChanged()`: a change the history does not hold, such as a new name. It counts
    /// everywhere an edit does.
    pub fn mark_changed(&mut self) {
        self.mcp_edits = self.mcp_edits.saturating_add(1);
    }

    /// A change that is a step of the history too, or becomes one when the edit ends. It counts
    /// everywhere [`App::mark_changed`] does, and undoing the step takes it back.
    pub(crate) fn mark_stepped(&mut self) {
        self.mark_changed();
        self.stepped_edits = self.stepped_edits.saturating_add(1);
    }

    /// `changes.markSaved()`: everything up to now is kept somewhere.
    pub fn mark_saved(&mut self) {
        self.count_typing();
        self.saved = self.mark();
    }

    /// Exports `.fig` bytes without modifying `path` or the saved revision (for recovery snapshots).
    pub fn export_recovery_fig_bytes(&mut self) -> Result<Vec<u8>, String> {
        self.begin_copy()?.finish()
    }

    /// [`App::export_recovery_fig_bytes`] up to the document's last read.
    pub(crate) fn begin_copy(&mut self) -> Result<saving::Contents, String> {
        self.catch_up();
        let name = self.document_name();
        Ok(self
            .document
            .begin_fig(&format!("{name}.fig"), None)?
            .into())
    }

    /// Feeds the current revision into the autosave, recovery and draft state machines.
    pub fn sync_services(&mut self) {
        self.count_typing();
        let revision = self.revision();
        let unsaved = self.has_unsaved_changes();
        self.services.sync_revision(revision, unsaved);
        self.services.sync_draft(revision);
    }

    /// Reloads the document from `self.path`, replacing its graph and editor state while
    /// keeping the canvas size and theme.
    pub fn reload_from_disk(&mut self) -> Result<(), String> {
        let Some(path) = self.path.clone() else {
            return Err("Document has no file path to reload.".to_owned());
        };
        let before = desktop_services::watch::read_file_fingerprint(std::path::Path::new(&path));
        let document = Document::open(&path)?;
        let (width, height) = self.canvas_area();
        let theme = self.editor.state.theme;
        let recovery_enabled = true;
        let autosave_enabled = self.services.autosave.autosave_enabled();
        let mut reloaded = App::with_document(document, width, height, theme)?;
        reloaded.path = Some(path.clone());
        reloaded.services = services::DocumentServices::new_for_read(
            &path,
            before,
            reloaded.saved.revision,
            recovery_enabled,
            autosave_enabled,
        );
        let panes = std::mem::replace(&mut self.panes, panes::Panes::new(width, height));
        reloaded.adopt_panes(panes);
        *self = reloaded;
        Ok(())
    }

    /// Writes the document to `path` as a `.fig` (or `.pen` for a `.pen` path) through
    /// `desktop-services`' atomic writer, and marks it saved.
    pub fn save_to(&mut self, path: &str) -> Result<(), String> {
        let file = self.build_file(path)?;
        self.write_file(path, file)
    }

    /// The document as it is now, on its way to a file at `path`.
    pub(crate) fn begin_file(&mut self, path: &str) -> Result<saving::Begun, String> {
        // Whoever names it, a file the app only reads is never written.
        if imported::is_imported(path) {
            return Err(format!("Unsupported document format: {path}"));
        }
        self.catch_up();
        self.count_typing();
        let mark = self.mark();
        let (contents, warnings) = begin_with_warnings(&mut self.document, path, &self.page_id)?;
        Ok(saving::Begun {
            contents,
            warnings,
            mark,
        })
    }

    /// The first half of `save_to`, which can take a while: the bytes, and what `path`'s format
    /// cannot hold.
    pub(crate) fn build_file(&mut self, path: &str) -> Result<saving::Built, String> {
        self.write_warnings.clear();
        self.begin_file(path)
            .and_then(saving::Begun::finish)
            .inspect_err(|error| self.services.note_encode_failed(error))
    }

    /// The second half of `save_to`: writes what `build_file` made.
    pub(crate) fn write_file(&mut self, path: &str, file: saving::Built) -> Result<(), String> {
        self.services.note_write_started();
        match saving::write(path, &file.bytes) {
            Ok(write) => {
                let _ = self.file_saved(path, file.warnings, file.mark, write);
                Ok(())
            }
            Err(error) => {
                self.services.note_save_failed(&error);
                Err(error.message)
            }
        }
    }

    /// The file at `path` holds the document as it was at `mark`: what changed since is still to be
    /// saved.
    pub(crate) fn file_saved(
        &mut self,
        path: &str,
        warnings: Vec<JsValue>,
        mark: Mark,
        write: desktop_services::watch::OwnWrite,
    ) -> desktop_services::recovery::RecoveryEffect {
        if self.path.as_deref() != Some(path) {
            self.name = None;
        }
        self.path = Some(path.to_owned());
        self.write_warnings = warnings;
        self.saved = mark;
        self.services.note_written(path, mark.revision, write)
    }

    /// `state.pageColor`: the colour the shown page draws behind its layers.
    pub fn page_color(&self) -> scene_graph::types::Color {
        pairdraw_renderer::export::page_color(self.document.graph(), &self.page_id)
    }

    /// A pointer event at canvas point `(x, y)` (logical pixels in the canvas region), with the
    /// DOM button (0 left, 1 middle, 2 right): `useCanvasInput`'s mousedown, mousemove and
    /// mouseup. Returns whether the canvas needs a redraw.
    pub fn pointer(
        &mut self,
        kind: PointerKind,
        x: f64,
        y: f64,
        button: u8,
        mods: Modifiers,
    ) -> Result<bool, String> {
        let (cx, cy) = self.viewport.screen_to_canvas(x, y);
        let (meta, ctrl) = mods.dom();
        let pointer = core_editor::canvas_input::Pointer {
            cx,
            cy,
            sx: x,
            sy: y,
            button,
            shift: mods.shift,
            alt: mods.alt,
            meta,
            ctrl,
        };
        self.sync_editor_view();
        // Text drawn or typed is measured with the canvas's faces, as TS's installed measurer
        // measures every edit.
        let measurer = self.render.font_host().map(|host| host.install());
        let result = self.drive_pointer(kind, pointer);
        drop(measurer);
        self.catch_up();
        // A pan drag moves the editor's view; the canvas follows it.
        let place = self.editor.view.place;
        if place.pan_x != self.viewport.pan_x || place.pan_y != self.viewport.pan_y {
            self.viewport.pan_x = place.pan_x;
            self.viewport.pan_y = place.pan_y;
        }
        let redraw = result?;
        if redraw {
            self.dirty = true;
        }
        Ok(redraw)
    }

    /// `renderFromEditorState`'s overlay input: the editor state the selection, handles, size
    /// label, marquee, snap guides, rotation preview and text caret draw from, for a surface of
    /// `width` × `height` device pixels at `dpr`.
    pub fn screen_state(
        &self,
        dpr: f64,
        width: u32,
        height: u32,
    ) -> pairdraw_renderer::overlays::state::ScreenState {
        use pairdraw_renderer::overlays::state::{
            PenSegment, PenState, RectF, ScreenOverlays, ScreenState, TextEditorSnapshot, Vec2,
        };
        let graph = self.document.graph();
        let text_editor = self.input.text.as_ref().and_then(|session| {
            let node = graph.node(&session.node_id)?;
            let host = self.render.font_host();
            let rects = |start: usize, end: usize| {
                host.as_ref()
                    .and_then(|host| host.range_rects(node, start, end).ok())
                    .unwrap_or_default()
            };
            let (start, end) = session.range();
            let selection_rects = if start == end {
                Vec::new()
            } else {
                rects(start, end)
                    .iter()
                    .map(|rect| RectF {
                        x: f64::from(rect.left),
                        y: f64::from(rect.top),
                        width: f64::from(rect.width()),
                        height: f64::from(rect.height()),
                    })
                    .collect()
            };
            let caret = self.caret_rect(session, node);
            Some(TextEditorSnapshot {
                node_id: session.node_id.clone(),
                text: JsString(session.text.clone()),
                cursor: session.cursor,
                selection_anchor: session.anchor,
                text_direction: "ltr".to_owned(),
                caret_visible: true,
                caret_index: Some(session.cursor),
                has_selection: session.has_selection(),
                caret_rect: Some(caret),
                selection_rects,
                path_text_quads: Vec::new(),
                path_selection_quads: Vec::new(),
                path_caret: None,
            })
        });
        let vec2 = |(x, y): (f64, f64)| Vec2 { x, y };
        let pen_state = self.editor.pen_state().map(|pen| PenState {
            vertices: pen.vertices.iter().map(|v| vec2((v.x, v.y))).collect(),
            segments: pen
                .segments
                .iter()
                .map(|segment| PenSegment {
                    start: segment.start,
                    end: segment.end,
                    tangent_start: vec2(segment.tangent_start),
                    tangent_end: vec2(segment.tangent_end),
                })
                .collect(),
            drag_tangent: pen.drag_tangent.map(vec2),
            opposite_drag_tangent: pen.opposite_drag_tangent.map(vec2),
            closing_start_tangent: pen.closing_start_tangent.map(vec2),
            closing_to_first: pen.closing_to_first,
            pending_close: pen.pending_close,
            cursor_x: pen.cursor.map(|cursor| cursor.0),
            cursor_y: pen.cursor.map(|cursor| cursor.1),
        });
        let mut overlays = ScreenOverlays {
            pen_state,
            editing_text_id: self.input.text.as_ref().map(|s| s.node_id.clone()),
            text_editor,
            marquee: self.editor.view.marquee.map(|[x, y, width, height]| RectF {
                x,
                y,
                width,
                height,
            }),
            rotation_preview: self.input.rotation_preview.clone(),
            show_pixel_grid: Some(self.show_pixel_grid),
            show_annotations: self.show_annotations,
            design_issue_highlight: self.issue_highlight.clone(),
            show_layout_grids: Some(self.show_layout_grids),
            ..ScreenOverlays::default()
        };
        self.input_overlays(&mut overlays);
        ScreenState {
            page_id: self.page_id.clone(),
            width: width as usize,
            height: height as usize,
            viewport_width: self.viewport.width,
            viewport_height: self.viewport.height,
            dpr,
            pan_x: self.viewport.pan_x,
            pan_y: self.viewport.pan_y,
            zoom: self.viewport.zoom,
            show_rulers: self.show_rulers,
            edit_handles: self.editor.profile().edits,
            page_color: render::shown_page_color(graph, &self.page_id),
            ruler_theme: self.show_rulers.then(render::ruler_theme).flatten(),
            selection_theme: render::selection_theme(),
            playing: self.playing(),
            selected_ids: self.editor.state.selected_ids.iter().cloned().collect(),
            // What the names over the frames are found by: a layer's place, size and paint do not count.
            scene_version: stale::content_changes().cast_signed(),
            overlays,
        }
    }

    /// The text typed into the edited text layer changed (the hidden text field's text and its
    /// caret and anchor as byte offsets).
    pub fn text_edited(
        &mut self,
        text: &str,
        cursor: usize,
        anchor: usize,
    ) -> Result<bool, String> {
        let composing = self.composing();
        let Some(session) = self.input.text.as_mut() else {
            return Ok(false);
        };
        let units = |bytes: usize| {
            text.get(..bytes.min(text.len()))
                .map_or(0, |p| p.encode_utf16().count())
        };
        // The field does not hold a composition: its reports wait until the composition ends.
        if composing {
            return Ok(false);
        }
        let typed: Vec<u16> = text.encode_utf16().collect();
        let (cursor, anchor) = (units(cursor), units(anchor));
        // The field reports its cursor again on every layout pass; only a change redraws.
        if session.text == typed && session.cursor == cursor && session.anchor == anchor {
            return Ok(false);
        }
        let _measurer = self.render.font_host().map(|host| host.install());
        let App {
            document,
            editor,
            input,
            ..
        } = self;
        // The layer's style runs follow what was typed, pasted or deleted.
        let changed = input.text_typed(editor, document.graph_mut(), typed, cursor, anchor)?;
        self.dirty |= changed;
        self.catch_up();
        Ok(changed)
    }

    /// An input method event while typing (`createTextCompositionHandlers`, editing.ts): the
    /// composition shows inline in the layer's text, replacing the range it started over, with
    /// the caret after it; a commit leaves its text there; an empty composition puts the text
    /// back. Returns whether the text being typed changed.
    pub fn ime(&mut self, event: &ImeEvent) -> Result<bool, String> {
        if !self.composing() {
            self.ime = None;
        }
        let Some(session) = self.input.text.as_mut() else {
            return Ok(false);
        };
        let graph = self.document.graph();
        let draft = self.ime.get_or_insert_with(|| {
            let (start, end) = session.range();
            let node = graph.node(&session.node_id);
            ImeDraft {
                base: session.text.clone(),
                base_runs: node
                    .and_then(|n| n.style_runs.value().cloned())
                    .unwrap_or_default(),
                base_paragraphs: node
                    .and_then(|n| n.text_paragraphs.value().cloned())
                    .unwrap_or_default(),
                start,
                end,
                cursor: session.cursor,
                anchor: session.anchor,
            }
        });
        // `replaceComposedText`: the runs and paragraph styles over the composition, each time
        // from the text it started over.
        let styles = |draft: &ImeDraft, composed: &[u16], typed: usize| {
            let runs = core_editor::e6::runs_after_typing(
                &draft.base_runs,
                draft.base.len() as f64,
                draft.start as f64,
                draft.end as f64,
                typed as f64,
            );
            let paragraphs = (!draft.base_paragraphs.is_empty()).then(|| {
                paragraph_styles_after_text_change(&draft.base_paragraphs, &draft.base, composed)
            });
            (Some(runs), paragraphs)
        };
        let compose = |draft: &ImeDraft, text: &str| {
            let units: Vec<u16> = text.encode_utf16().collect();
            let mut out = draft.base[..draft.start].to_vec();
            out.extend_from_slice(&units);
            out.extend_from_slice(&draft.base[draft.end..]);
            (out, draft.start + units.len())
        };
        let (runs, paragraphs) = match event {
            // `restoreComposition`: a composition cancelled leaves the text as it was.
            ImeEvent::Preedit(text) if text.is_empty() => {
                session.text = draft.base.clone();
                session.cursor = draft.cursor;
                session.anchor = draft.anchor;
                session.preedit.clear();
                let styles = (
                    Some(draft.base_runs.clone()),
                    Some(draft.base_paragraphs.clone()),
                );
                self.ime = None;
                styles
            }
            // `replaceComposedText`.
            ImeEvent::Preedit(text) => {
                let (composed, caret) = compose(draft, text);
                let styles = styles(draft, &composed, caret - draft.start);
                session.text = composed;
                session.cursor = caret;
                session.anchor = caret;
                session.preedit = text.clone();
                styles
            }
            // `finishComposition`: the committed text stays, typed as one change.
            ImeEvent::Commit(text) => {
                let (composed, caret) = compose(draft, text);
                let styles = styles(draft, &composed, caret - draft.start);
                session.text = composed;
                session.cursor = caret;
                session.anchor = caret;
                session.preedit.clear();
                self.ime = None;
                styles
            }
        };
        let _measurer = self.render.font_host().map(|host| host.install());
        let App {
            document,
            editor,
            input,
            ..
        } = self;
        input.sync_text_with(editor, document.graph_mut(), runs, paragraphs)?;
        self.dirty = true;
        Ok(true)
    }

    /// Whether an input method is composing text. A composition ends with the edit it is in,
    /// whatever ended that: the next edit holds no composed text yet.
    pub fn composing(&self) -> bool {
        let text = self.input.text.as_ref();
        self.ime.is_some() && text.is_some_and(|session| !session.preedit.is_empty())
    }

    /// The caret of the text being typed, in canvas pixels: its left, top and height, where an
    /// input method places its candidate window.
    pub fn caret_screen_rect(&self) -> Option<(f64, f64, f64)> {
        let session = self.input.text.as_ref()?;
        let graph = self.document.graph();
        let node = graph.node(&session.node_id)?;
        let caret = self.caret_rect(session, node);
        let world = graph.world_matrix_of(node);
        let (x, y) = scene_graph::matrix::map_point(&world, caret.x, caret.y0);
        let (sx, sy) = self.viewport.canvas_to_screen(x, y);
        Some((sx, sy, (caret.y1 - caret.y0) * self.viewport.zoom))
    }

    /// The caret in the layer's own space, as the overlay draws it (`drawTextEditOverlay`).
    fn caret_rect(
        &self,
        session: &core_editor::canvas_input::TextSession,
        node: &scene_graph::types::SceneNode,
    ) -> pairdraw_renderer::overlays::state::CaretRect {
        use pairdraw_renderer::overlays::state::CaretRect;
        let host = self.render.font_host();
        let rects = |start: usize, end: usize| {
            host.as_ref()
                .and_then(|host| host.range_rects(node, start, end).ok())
                .unwrap_or_default()
        };
        let height = node.height.value().copied().unwrap_or(0.0);
        if session.cursor > 0 {
            rects(session.cursor - 1, session.cursor)
                .last()
                .map(|rect| CaretRect {
                    x: f64::from(rect.right),
                    y0: f64::from(rect.top),
                    y1: f64::from(rect.bottom),
                })
        } else {
            rects(0, 1).first().map(|rect| CaretRect {
                x: f64::from(rect.left),
                y0: f64::from(rect.top),
                y1: f64::from(rect.bottom),
            })
        }
        .unwrap_or(CaretRect {
            x: 0.0,
            y0: 0.0,
            y1: height,
        })
    }

    /// ⌘B, ⌘I or ⌘U while typing: the selected range, or the whole layer without one
    /// (`createTextFormattingActions`). Returns whether a text edit was in progress.
    pub fn format_text(&mut self, format: core_editor::e6::TextFormat) -> Result<bool, String> {
        if self.input.text.is_none() {
            return Ok(false);
        }
        let _measurer = self.render.font_host().map(|host| host.install());
        let App {
            document,
            editor,
            input,
            ..
        } = self;
        let offers = |family: &scene_graph::types::JsString, weight: f64, italic: bool| {
            core_editor::e10::offers_bundled_face(&family.spelled(), weight, italic)
        };
        input.format_text(editor, document.graph_mut(), format, &offers)?;
        self.dirty = true;
        Ok(true)
    }

    /// Ends the text edit in progress (Escape, a press elsewhere): one `Edit text` step.
    pub fn commit_text(&mut self) -> Result<bool, String> {
        if self.input.text.is_none() {
            return Ok(false);
        }
        let _measurer = self.render.font_host().map(|host| host.install());
        let App {
            document,
            editor,
            input,
            ..
        } = self;
        input.commit_text(editor, document.graph_mut())?;
        self.typed = None;
        self.dirty = true;
        self.catch_up();
        Ok(true)
    }

    /// `preparePageNodes(pageId)`: a page of an opened `.fig` is read out of the file, and laid out
    /// with its fonts, the first time something needs its layers.
    pub fn prepare_page(&mut self, page: &JsString) -> Result<(), String> {
        if self.prepared_pages.contains(page) || !self.document.load_page(page)? {
            return Ok(());
        }
        self.render.prepare(self.document.graph(), page)?;
        let measurer = self.render.font_host().map(|host| host.install());
        let laid_out = self.document.layout(Some(page));
        drop(measurer);
        laid_out?;
        self.prepared_pages.insert(page.clone());
        Ok(())
    }

    /// `deletePage(pageId)`: its layers come back with an undo, so they are read before they go.
    pub fn delete_page(&mut self, page: &JsString) -> Result<(), String> {
        self.prepare_page(page)?;
        let App {
            document, editor, ..
        } = self;
        editor.delete_page(document.graph_mut(), page)
    }

    /// Shows the page the editor has in front when an edit or its undo switched pages: the
    /// canvas takes that page's saved view (`restorePageViewport`) and prepares its fonts.
    pub fn follow_page(&mut self) {
        self.leave_gone_page();
        self.follow_editors_page();
        self.replace_gone_panes();
    }

    fn follow_editors_page(&mut self) {
        let current = self.editor.state.current_page_id.clone();
        if current == self.page_id || self.document.graph().node(&current).is_none() {
            return;
        }
        if let Err(error) = self.prepare_page(&current) {
            eprintln!("Could not read the page: {error}");
        }
        self.recent_pages.retain(|id| *id != current);
        self.recent_pages.insert(0, current.clone());
        self.recent_pages.truncate(8);
        self.page_id = current;
        let place = self.editor.view.place;
        self.viewport.pan_x = place.pan_x;
        self.viewport.pan_y = place.pan_y;
        self.viewport.zoom = place.zoom;
        let _ = self.render.prepare(self.document.graph(), &self.page_id);
        self.dirty = true;
    }

    /// The page in front can go without the editor's own `deletePage`: an agent deletes it, or
    /// the step that made it is undone. The page shown before it takes its place, or the first.
    fn leave_gone_page(&mut self) {
        let App {
            document,
            editor,
            page_id,
            recent_pages,
            ..
        } = self;
        let is_page = |page: &JsString| {
            let kind = document.graph().node(page).map(|node| &node.type_);
            kind.and_then(|kind| kind.value())
                .is_some_and(|kind| kind.as_str() == "CANVAS")
        };
        if is_page(&editor.state.current_page_id) {
            return;
        }
        let mut shown_before = std::iter::once(&*page_id).chain(recent_pages.iter());
        let next = shown_before
            .find(|page| is_page(page))
            .cloned()
            .or_else(|| document.graph().get_pages(false).into_iter().next());
        let Some(next) = next else { return };
        if let Err(error) = editor.show_page(document.graph_mut(), &next) {
            eprintln!("Could not show the page: {error}");
        }
        if *page_id == next {
            self.sync_editor_view();
        }
    }

    /// `switchPage(pageId)`: the current view is saved for the page it leaves.
    pub fn switch_page(&mut self, page: &JsString) -> Result<bool, String> {
        self.prepare_page(page)?;
        self.sync_editor_view();
        let App {
            document, editor, ..
        } = self;
        let shown = editor.show_page(document.graph_mut(), page)?;
        self.follow_page();
        Ok(shown)
    }

    /// Copies the viewport into the editor's view after a shell command moved it.
    pub fn sync_view(&mut self) {
        self.sync_editor_view();
    }

    /// Copies the editor's view back into the viewport after a viewport tween step.
    pub fn pull_editor_view(&mut self) {
        let place = &self.editor.view.place;
        self.viewport.pan_x = place.pan_x;
        self.viewport.pan_y = place.pan_y;
        self.viewport.zoom = place.zoom;
        self.dirty = true;
    }

    fn sync_editor_view(&mut self) {
        let place = &mut self.editor.view.place;
        place.pan_x = self.viewport.pan_x;
        place.pan_y = self.viewport.pan_y;
        place.zoom = self.viewport.zoom;
    }

    /// A window resize: the logical size of the canvas area changes, the view stays where it is.
    pub fn set_size(&mut self, width: f64, height: f64) {
        self.set_canvas_area(width, height);
    }

    /// A DOM wheel event at canvas point `(x, y)` in logical pixels, with DOM `deltaX`/`deltaY`
    /// (positive scrolls down/right). `control` and `meta` are the platform keys as Slint
    /// reports them: on macOS Slint maps ⌘ to `control` and ⌃ to `meta`, while the DOM's
    /// `metaKey` is ⌘ and `ctrlKey` is ⌃.
    #[expect(
        clippy::too_many_arguments,
        reason = "the Slint scroll-event callback's point, delta and modifier flags"
    )]
    pub fn wheel(
        &mut self,
        x: f64,
        y: f64,
        delta_x: f64,
        delta_y: f64,
        control: bool,
        meta: bool,
        shift: bool,
    ) {
        let (ctrl_key, meta_key) = if cfg!(target_os = "macos") {
            (meta, control)
        } else {
            (control, meta)
        };
        let event = WheelInput {
            delta_x,
            delta_y,
            delta_mode: 0.0,
            ctrl_key,
            meta_key,
            shift_key: shift,
            wheel_delta_x: None,
            wheel_delta_y: None,
            time_stamp: self.input.now(),
        };
        viewport::apply_wheel(&mut self.viewport, &mut self.stepper, &event, x, y);
        self.sync_editor_view();
        self.dirty = true;
    }

    /// A Slint `scroll-event` at canvas point `(x, y)`. Slint's `delta-x`/`delta-y` are the
    /// opposite sign of the DOM's `deltaX`/`deltaY` (winit/Wayland deliver wheel-up as positive,
    /// DOM wheel-down as positive; `scrollview.slint` adds `delta-y` to content-y), so they are
    /// negated into the DOM convention `viewport.ts` and `wheel.ts` use.
    #[expect(
        clippy::too_many_arguments,
        reason = "the Slint scroll-event callback's point, delta and modifier flags"
    )]
    pub fn scroll_event(
        &mut self,
        x: f64,
        y: f64,
        slint_delta_x: f64,
        slint_delta_y: f64,
        control: bool,
        meta: bool,
        shift: bool,
    ) {
        self.wheel(x, y, -slint_delta_x, -slint_delta_y, control, meta, shift);
    }

    /// A pinch gesture starts: remember the viewport it started from.
    pub fn gesture_started(&mut self) {
        self.pinch_base = Some(self.viewport);
    }

    /// A pinch moves: the cumulative `scale` zooms about the gesture's center, keeping the scene
    /// point that was under the center at the start there (as the TS viewport's zoom about a
    /// point does).
    pub fn gesture_updated(&mut self, scale: f64, center_x: f64, center_y: f64) {
        let Some(base) = self.pinch_base else { return };
        let mut next = base;
        next.gesture_zoom(base.zoom, scale, self.zoom_speed, center_x, center_y);
        if next == self.viewport {
            return;
        }
        self.viewport = next;
        self.sync_editor_view();
        self.dirty = true;
    }

    /// A pinch gesture ended or was cancelled: the view stays where the gesture left it.
    pub fn gesture_ended(&mut self) {
        self.pinch_base = None;
    }

    /// Zooms to 100% about the canvas centre (the flow helper of U0).
    pub fn zoom_to_100(&mut self) {
        self.viewport.zoom_to_100();
        self.sync_editor_view();
        self.dirty = true;
    }

    /// Pans by a screen delta.
    pub fn pan(&mut self, dx: f64, dy: f64) {
        self.viewport.pan(dx, dy);
        self.sync_editor_view();
        self.dirty = true;
    }

    pub fn graph(&self) -> &Graph {
        self.document.graph()
    }

    /// The CPU raster of the canvas at the current viewport, one pixel per logical pixel (for the
    /// GPU texture's readback comparison).
    pub fn render_canvas_rgba(&mut self) -> Result<(Vec<u8>, u32, u32), String> {
        self.render_canvas_rgba_at(1.0)
    }

    /// The direct CPU canvas raster at `pixel_scale` pixels per logical pixel (the same draw as
    /// the GPU canvas).
    pub fn render_canvas_rgba_at(
        &mut self,
        pixel_scale: f64,
    ) -> Result<(Vec<u8>, u32, u32), String> {
        let App {
            document,
            render,
            page_id,
            viewport,
            play,
            replay,
            ..
        } = self;
        let (graph, render) = match replay {
            Some(replay) => replay.picture(),
            None => (document.graph(), render),
        };
        render.raster_stage(graph, page_id, viewport, pixel_scale, None, play.as_deref())
    }

    /// The renderer's raster path for the viewport (the headless canvas raster): the canvas's
    /// own page-colour clear and viewport matrix drawn on the renderer's supersampled raster
    /// surface and downsampled, as `export -f png` draws the same page region. Returns RGBA
    /// pixels and their size.
    pub fn render_viewport_rgba(&mut self) -> Result<(Vec<u8>, u32, u32), String> {
        let png = self.render_viewport_png()?;
        let (_, image) = core_export::decode_raster(&png)?;
        Ok((image.data, image.width, image.height))
    }

    /// The headless canvas raster at the current viewport, PNG encoded.
    pub fn render_viewport_png(&mut self) -> Result<Vec<u8>, String> {
        let App {
            document,
            render,
            page_id,
            viewport,
            play,
            ..
        } = self;
        if play.as_ref().is_some_and(|play| play.session.is_some()) {
            let (graph, play) = (document.graph(), play.as_deref());
            let (rgba, width, height) =
                render.raster_stage(graph, page_id, viewport, 1.0, None, play)?;
            return render::encode_rgba_png(&rgba, width, height);
        }
        render.raster_viewport_png(document.graph_mut(), page_id, viewport)
    }

    /// Shows the page's export region at zoom 1: the content bounds of its non-slice children,
    /// rounded up to whole pixels, so the canvas has the same pixels as `export -f png` of the
    /// page (raster/render.ts:349).
    pub fn show_export_region(&mut self) -> Result<(), String> {
        let page_children: Vec<JsString> = self
            .graph()
            .node(&self.page_id)
            .and_then(|page| page.child_ids.value().cloned())
            .unwrap_or_default()
            .into_iter()
            .filter(|id| {
                self.graph()
                    .node(id)
                    .and_then(|node| node.type_.value().copied())
                    .is_none_or(|kind| kind != scene_graph::types::NodeType::Slice)
            })
            .collect();
        let Some(bounds) = pairdraw_renderer::export::compute_content_bounds(
            self.document.graph_mut(),
            &page_children,
        )?
        else {
            return Err("Nothing to export.".to_owned());
        };
        let width = (bounds.max_x - bounds.min_x).ceil().max(1.0);
        let height = (bounds.max_y - bounds.min_y).ceil().max(1.0);
        self.show_region(bounds.min_x, bounds.min_y, width, height);
        Ok(())
    }

    /// Moves the viewport for the fixture comparison: zoom 1 and the page region starting at
    /// `(min_x, min_y)` filling the `width`×`height` canvas.
    pub fn show_region(&mut self, min_x: f64, min_y: f64, width: f64, height: f64) {
        self.viewport = Viewport {
            pan_x: -min_x,
            pan_y: -min_y,
            zoom: 1.0,
            width,
            height,
        };
        self.sync_editor_view();
        self.dirty = true;
    }
}

thread_local! {
    /// Headless windows that closed: kept until the next session, as the call that closed one
    /// may still be running in it.
    static CLOSED_HEADLESS: RefCell<Vec<shell::windows::EditorWindow>> = const { RefCell::new(Vec::new()) };
    static HEADLESS_EXITED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Installs Slint's testing backend with the software renderer (once per process).
fn init_testing_backend() -> Result<(), String> {
    use std::sync::LazyLock;
    #[cfg(any(
        windows,
        target_os = "macos",
        all(target_os = "linux", target_env = "gnu")
    ))]
    end::exit_as_the_app();
    static INIT: LazyLock<Result<(), String>> = LazyLock::new(|| {
        let options = i_slint_backend_testing::TestingBackendOptions {
            renderer_name: Some("software".into()),
            mock_time: true,
            threading: true,
        };
        slint::platform::set_platform(Box::new(i_slint_backend_testing::TestingBackend::new(
            options,
        )))
        .map_err(|error| format!("testing backend: {error}"))
    });
    INIT.clone()
}

/// The window image of a headless canvas raster (RGBA8888, premultiplied, opaque background).
fn raster_image(rgba: &[u8], width: u32, height: u32) -> slint::Image {
    let buffer =
        slint::SharedPixelBuffer::<slint::Rgba8Pixel>::clone_from_slice::<u8>(rgba, width, height);
    slint::Image::from_rgba8_premultiplied(buffer)
}

/// Draws the front document into the window's canvas image; Home leaves it empty.
fn refresh_headless_window(
    headless: &shell::windows::EditorWindow,
) -> Result<(Vec<u8>, u32, u32), String> {
    let Some(app) = headless.workspace.borrow().active_app() else {
        headless.window.set_canvas(slint::Image::default());
        return Err("no document is in front".to_owned());
    };
    let (rgba, width, height) = {
        let mut app = app.borrow_mut();
        if app.visible_pane_count() == 1 {
            app.render_viewport_rgba()?
        } else {
            app.render_panes_rgba(1.0, false)?
        }
    };
    headless
        .window
        .set_canvas(raster_image(&rgba, width, height));
    Ok((rgba, width, height))
}

/// Redraws the front headless window's canvas image from the CPU raster.
fn refresh_headless() {
    if let Some(current) = shell::windows::front() {
        let _ = refresh_headless_window(&current);
    }
}

/// A window's workspace: Home pinned first, then `path` in front when one is given.
pub fn open_workspace(
    storage: storage::LocalStorage,
    path: Option<&str>,
    canvas: (f64, f64),
    theme: core_editor::e3::InterfaceTheme,
) -> Result<workspace::Workspace, String> {
    web_fonts::start(&storage);
    let mut workspace = workspace::Workspace::new(storage, canvas);
    workspace.theme = Some(theme);
    workspace.show_home();
    if let Some(path) = path {
        workspace.open_path(path)?;
    }
    Ok(workspace)
}

/// Headless mode: runs the same `MainWindow` on `i-slint-backend-testing` for `path`, at a
/// `width`×`height` logical window (the top bar and the canvas region under it), and draws the
/// canvas with the CPU raster path.
pub fn open_headless(path: &str, width: f64, height: f64) -> Result<(), String> {
    open_headless_with(path, width, height, ui_theme::theme::AppTheme::Dark)
}

/// [`open_headless`] with a theme setting.
pub fn open_headless_with(
    path: &str,
    width: f64,
    height: f64,
    theme: ui_theme::theme::AppTheme,
) -> Result<(), String> {
    open_headless_session(
        Some(path),
        width,
        height,
        theme,
        storage::LocalStorage::memory(),
    )
}

/// The headless window over `storage` (the stored preferences, recent files and theme), with
/// `path` open in front of Home, or Home alone.
pub fn open_headless_session(
    path: Option<&str>,
    width: f64,
    height: f64,
    theme: ui_theme::theme::AppTheme,
    storage: storage::LocalStorage,
) -> Result<(), String> {
    init_testing_backend()?;
    // The left panel's view belongs to the session, not to a document (`side-panels.ts`), so a
    // document opened after another starts on the view that was showing.
    let view = headless_shell().map(|shell| shell.borrow().left_panel_view());
    let window = build_headless_window(
        shell::windows::MAIN_WINDOW_LABEL,
        path,
        (width, height),
        theme,
        storage,
        true,
    )?;
    if let Some(view) = view {
        window.shell.borrow().keep_left_panel_view(&view);
    }
    shell::windows::reset(None);
    CLOSED_HEADLESS.with(|closed| closed.borrow_mut().clear());
    HEADLESS_EXITED.set(false);
    shell::windows::register(window);
    refresh_headless();
    Ok(())
}

/// [`open_headless_session`] as the app itself starts over `storage`, for a test of what a new
/// user meets: nothing is taken as opened.
pub fn open_headless_first_run(
    width: f64,
    height: f64,
    theme: ui_theme::theme::AppTheme,
    storage: storage::LocalStorage,
) -> Result<(), String> {
    init_testing_backend()?;
    let label = shell::windows::MAIN_WINDOW_LABEL;
    let window = build_headless_window(label, None, (width, height), theme, storage, false)?;
    shell::windows::reset(None);
    CLOSED_HEADLESS.with(|closed| closed.borrow_mut().clear());
    HEADLESS_EXITED.set(false);
    shell::windows::register(window);
    refresh_headless();
    Ok(())
}

/// One headless editor window named `label`, with `path` open in front of Home, or Home alone.
fn build_headless_window(
    label: &str,
    path: Option<&str>,
    (width, height): (f64, f64),
    theme: ui_theme::theme::AppTheme,
    storage: storage::LocalStorage,
    panel_opened: bool,
) -> Result<shell::windows::EditorWindow, String> {
    let window = Rc::new(MainWindow::new().map_err(|error| format!("window: {error}"))?);
    // The testing backend has no native menu bar; the shortcuts reach the canvas instead.
    window.global::<MenuModel>().set_native_menu(false);
    window
        .window()
        .set_size(slint::LogicalSize::new(width as f32, height as f32));
    let interface_theme = shell::interface_theme(shell::resolve_theme(theme, &window));
    let workspace = Rc::new(RefCell::new(open_workspace(
        storage,
        path,
        (width, height),
        interface_theme,
    )?));
    let redraw: Rc<dyn Fn()> = {
        let label = label.to_owned();
        Rc::new(move || {
            if let Some(window) = shell::windows::get(&label) {
                let _ = refresh_headless_window(&window);
            }
        })
    };
    let shell = shell::install(
        &window,
        Rc::clone(&workspace),
        redraw,
        theme,
        ui_theme::accent::DEFAULT_ACCENT,
        Box::new(shell::NoFilePicker),
    );
    // A session stands for someone who has opened the left panel, unless its storage says otherwise;
    // the app itself starts with it closed.
    let storage = |key: &str| workspace.borrow().storage.get(key).unwrap_or_default();
    let chose = storage(app_documents::preferences::STORAGE_KEY).contains("layersOpen")
        || storage("pairdraw:editor-layout").contains("layersOpen");
    if panel_opened && !chose {
        window.global::<Panels>().set_open(true);
    }
    // Headless sessions never touch the user's real OS pasteboard.
    shell.borrow_mut().u6.os_clipboard = Box::new(clipboard::MemoryOsClipboard::new());
    // Nor the icon services: they answer through the HTTP source a session was given.
    shell.borrow().icons.borrow_mut().offline = true;
    if let Some(app) = workspace.borrow().active_app() {
        app.borrow_mut().set_size(
            f64::from(window.get_canvas_width()),
            f64::from(window.get_canvas_height()),
        );
    }
    shell.borrow().refresh_frame();
    window.invoke_focus_canvas();
    Ok(shell::windows::EditorWindow {
        label: label.to_owned(),
        window,
        workspace,
        shell,
    })
}

/// The testing backend's windows (`WindowHost`).
struct HeadlessHost {
    keeps_running: bool,
}

impl shell::windows::WindowHost for HeadlessHost {
    fn build(&self, label: &str) -> Result<shell::windows::EditorWindow, String> {
        let front = shell::windows::front();
        let size = front.as_ref().map_or((1280.0, 800.0), |front| {
            let window = front.window.window();
            let size = window.size().to_logical(window.scale_factor());
            (f64::from(size.width), f64::from(size.height))
        });
        let storage = front
            .as_ref()
            .map_or_else(storage::LocalStorage::memory, |front| {
                front.workspace.borrow().storage.clone()
            });
        let theme =
            ui_theme::theme::AppTheme::from_name(&workspace::read_preferences(&storage).theme)
                .unwrap_or(ui_theme::theme::AppTheme::Dark);
        let window = build_headless_window(label, None, size, theme, storage, true)?;
        if let Some(front) = front {
            let stores = front.workspace.borrow().stores();
            window.workspace.borrow_mut().use_stores(stores);
        }
        Ok(window)
    }

    fn focus(&self, _window: &shell::windows::EditorWindow) {}

    fn destroy(&self, window: shell::windows::EditorWindow) {
        CLOSED_HEADLESS.with(|closed| closed.borrow_mut().push(window));
    }

    fn park(&self, _window: &shell::windows::EditorWindow) {}

    fn keeps_running(&self) -> bool {
        self.keeps_running
    }

    fn exit(&self) {
        HEADLESS_EXITED.set(true);
    }
}

/// Lets the headless session open and close windows as the app does (a plain session has one
/// window that stays, as the browser build). `keeps_running`: the app stays when its last window
/// closes, as on macOS.
pub fn allow_headless_windows(keeps_running: bool) {
    shell::windows::set_host(Rc::new(HeadlessHost { keeps_running }));
}

/// Whether the headless app quit.
pub fn headless_exited() -> bool {
    HEADLESS_EXITED.get()
}

/// The headless window's shell (palette, toasts, menu state, command dispatch).
pub fn headless_shell() -> Option<Rc<RefCell<shell::Shell>>> {
    shell::windows::front().map(|front| front.shell)
}

/// The canvas region of the headless window in logical pixels: `(x, y, width, height)`.
pub fn headless_canvas_region() -> Option<(f64, f64, f64, f64)> {
    headless_window().map(|window| {
        (
            f64::from(window.get_canvas_x()),
            f64::from(window.get_canvas_y()),
            f64::from(window.get_canvas_width()),
            f64::from(window.get_canvas_height()),
        )
    })
}

/// The whole headless window (shell and canvas) at `scale` pixels per logical pixel, PNG encoded.
pub fn snapshot_headless(scale: f32) -> Result<Vec<u8>, String> {
    let window = headless_window().ok_or_else(|| "no headless document is open".to_owned())?;
    let logical = window
        .window()
        .size()
        .to_logical(window.window().scale_factor());
    window
        .window()
        .dispatch_event(slint::platform::WindowEvent::ScaleFactorChanged {
            scale_factor: scale,
        });
    // The testing backend stores the physical size it is given and reports it as logical; the
    // window item then gets its logical size back through a `Resized` event.
    window.window().set_size(logical.to_physical(scale));
    window
        .window()
        .dispatch_event(slint::platform::WindowEvent::Resized { size: logical });
    refresh_headless();
    let shot = window
        .window()
        .take_snapshot()
        .map_err(|error| format!("snapshot: {error}"))?;
    encode_rgba_png(shot.as_bytes(), shot.width(), shot.height())
}

/// The whole headless window at `scale` like `snapshot_headless`, with the canvas drawn at that
/// scale and the editor overlays (selection, handles, marquee, guides, caret) over it, as the
/// GPU canvas shows them: the side-by-side shots of slice U2.
pub fn snapshot_headless_with_overlays(scale: f32) -> Result<Vec<u8>, String> {
    let window = headless_window().ok_or_else(|| "no headless document is open".to_owned())?;
    let logical = window
        .window()
        .size()
        .to_logical(window.window().scale_factor());
    window
        .window()
        .dispatch_event(slint::platform::WindowEvent::ScaleFactorChanged {
            scale_factor: scale,
        });
    window.window().set_size(logical.to_physical(scale));
    window
        .window()
        .dispatch_event(slint::platform::WindowEvent::Resized { size: logical });
    let app = headless_app().ok_or_else(|| "no document is in front".to_owned())?;
    let (rgba, width, height) = {
        let mut app = app.borrow_mut();
        let dpr = f64::from(scale);
        if app.visible_pane_count() > 1 {
            app.render_panes_rgba(dpr, true)?
        } else {
            let width = (app.viewport.width * dpr).round() as u32;
            let height = (app.viewport.height * dpr).round() as u32;
            let screen = app.screen_state(dpr, width, height);
            let App {
                document,
                render,
                page_id,
                viewport,
                play,
                replay,
                ..
            } = &mut *app;
            let screen = replay.is_none().then_some(&screen);
            let (graph, render) = match replay {
                Some(replay) => replay.picture(),
                None => (document.graph(), render),
            };
            render.raster_stage(graph, page_id, viewport, dpr, screen, play.as_deref())?
        }
    };
    window.set_canvas(raster_image(&rgba, width, height));
    let shot = window
        .window()
        .take_snapshot()
        .map_err(|error| format!("snapshot: {error}"))?;
    encode_rgba_png(shot.as_bytes(), shot.width(), shot.height())
}

/// The headless canvas raster at the current viewport, PNG encoded, for the flow interpreter.
/// The window's image is refreshed from the same CPU raster.
pub fn render_viewport_png() -> Result<Vec<u8>, String> {
    init_testing_backend()?;
    let front = shell::windows::front().ok_or_else(|| "no headless document is open".to_owned())?;
    let (rgba, width, height) = refresh_headless_window(&front)?;
    encode_rgba_png(&rgba, width, height)
}

/// Drives a Slint `scroll-event` on the headless window (the flow interpreter's zoom and pan
/// steps), with Slint's `delta_x`/`delta_y` sign convention.
pub fn scroll_headless(
    x: f64,
    y: f64,
    delta_x: f64,
    delta_y: f64,
    control: bool,
    meta: bool,
    shift: bool,
) -> Result<(), String> {
    init_testing_backend()?;
    let Some(app) = headless_app() else {
        return Err("no headless document is open".to_owned());
    };
    let canvas = app.borrow().active_canvas();
    app.borrow_mut().scroll_event(
        x - canvas.x,
        y - canvas.y,
        delta_x,
        delta_y,
        control,
        meta,
        shift,
    );
    let front = shell::windows::front().ok_or_else(|| "no headless document is open".to_owned())?;
    refresh_headless_window(&front).map(|_| ())
}

/// The headless window's document in front, for the flow interpreter and the fixture check.
pub fn headless_app() -> Option<Rc<RefCell<App>>> {
    shell::windows::front().and_then(|front| front.workspace.borrow().active_app())
}

/// The headless window, for `take_snapshot` of the shell around the canvas.
pub fn headless_window() -> Option<Rc<MainWindow>> {
    shell::windows::front().map(|front| front.window)
}
