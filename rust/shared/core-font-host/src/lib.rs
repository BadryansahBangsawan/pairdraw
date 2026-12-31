//! The font host of `packages/core` (ADR-013): the faces Pairdraw registers in a
//! `TypefaceFontProvider` read through FreeType, paragraph building with every style field the TS
//! sets, text measurement as `measureTextNode` gives it, and the shaped lines the renderer draws.
//!
//! A paragraph's collection falls back only through the registered faces, so a host never draws a
//! system font: the same faces the TS `loadFonts` registers in CanvasKit's WebAssembly heap.

#![deny(unsafe_code)]

mod blocks;
mod defer;
mod emoji;
mod fonts;
mod instance;
mod layout;
mod measure;
mod outline;
mod paragraph;
mod prepare;
mod scripts;
mod traditional_han;
mod variation;
mod web;

use std::rc::Rc;

use scene_graph::types::{NodeType, SceneNode};
use skia_safe::Rect;
use skia_safe::textlayout::Paragraph;

pub use core_text::measure::{Installed, TextMeasurer, TextSize};
pub use core_web_font::{
    FetchError, FetchInit, FetchResponse, ProviderId, ResolvedWebFont, WebFontFetch,
    configure_process_fetch_offline, process_web_font_fetch,
};
pub use defer::{
    DownloadHere, WantedFont, defer_downloads, download_here, keep_asking, keep_catalog,
    know_lost_fonts,
};
pub use emoji::{may_hold_emoji, may_hold_emoji_char};
pub use fonts::{
    DEFAULT_FONT_FAMILY, DEFAULT_FONT_SIZE, EMOJI_METRICS_FAMILY, Faces, Family, FontData,
    LoadedFace, SECTION_TITLE_FONT_FAMILY, bundled_faces,
};
pub use instance::{font_instance_variations, static_font_instance};
pub use layout::{LayoutLine, TextLayout, TextLayoutMarker};
pub use outline::{
    OutlineCommand, ShapedAdvance, ShapingFeature, ShapingOptions, TextOutlineGlyph,
    TextOutlineLayout, font_has_glyph, font_units_per_em_data, glyph_index_data, glyph_outline,
    glyph_outline_data, is_js_whitespace, shape_segment, shape_segment_data,
    text_node_to_outline_layout, text_outline_supported,
};
pub use paragraph::{
    ELLIPSIS, ParagraphEdges, ParagraphOptions, ShapedLine, ShapedRun, Truncation, build,
    drawn_face, drawn_variations, js_round, laid_out_text, layout_width,
    resolve_node_text_direction, shown_characters, shown_text, shown_text_slice, text_font_face,
    text_length_pixels,
};
pub use prepare::{
    FaceReadiness, FaceUse, FontReadiness, ReadinessStatus, can_draw_platform_emoji,
    read_font_readiness, resolve_font_readiness, set_platform_emoji_enabled,
};
pub use variation::Axis;
pub use web::{
    DownloadedFontCache, FamilySource, FontFamilyOption, LoadedSource, LocalFontSource,
    NOTO_COLOR_EMOJI_FAMILY, RecordedFontFetch, WebFontManager,
};
#[doc(hidden)]
pub use web::{TEST_CONFIG_LOCK, reset_web_font_config_for_tests};

/// The running font host: one manager (`FontManager` in TS) owning the faces, their paragraph
/// collections, the provider resolver and its caches.
pub struct FontHost {
    manager: web::WebFontManager,
    /// Whether loads on this host publish to the process-wide font state (`process_host`).
    publish_to_process: bool,
}

impl FontHost {
    /// `loadFonts`: the provider over an empty FreeType font manager, filled with the faces the
    /// recordings start from, with one paragraph collection per half-leading setting.
    pub fn new() -> Result<Self, String> {
        Ok(FontHost {
            manager: web::WebFontManager::new_for_product()?,
            publish_to_process: false,
        })
    }

    /// An empty host with no faces pre-registered (the state before `loadFonts` or
    /// `resolveFontReadiness` loads faces on demand, as headless PDF export starts).
    pub fn new_empty() -> Result<Self, String> {
        Ok(FontHost {
            manager: web::WebFontManager::new_empty_for_product()?,
            publish_to_process: false,
        })
    }

    /// A host over an already resolved set of faces (the renderer draws and measures with them).
    pub fn from_faces(faces: fonts::Faces) -> Self {
        FontHost {
            manager: web::WebFontManager::from_faces(faces),
            publish_to_process: false,
        }
    }

    /// A host over a web font manager.
    pub fn from_manager(manager: web::WebFontManager) -> Self {
        FontHost {
            manager,
            publish_to_process: false,
        }
    }

    /// Publishes this host's loaded state to the process-wide store (`process_host` hosts only).
    fn publish_process_state(&self) {
        if !self.publish_to_process {
            return;
        }
        let snapshot = self.manager.export_state();
        let mut state = lock_process_state();
        state.data.merge(&snapshot);
        state.data_revision = state.data_revision.wrapping_add(1);
    }

    /// Merges the process-wide state into this host.
    fn import_process_state(&mut self, state: &web::ManagerState) {
        self.manager.import_state(state);
    }

    /// `renderer.loadFonts()`: the three bundled faces TS loads at the start (Inter Regular,
    /// the emoji metrics face and the section titles' face).
    pub fn load_fonts(&mut self) -> Result<(), String> {
        for (family, style) in [
            (fonts::DEFAULT_FONT_FAMILY, "Regular"),
            (fonts::EMOJI_METRICS_FAMILY, "Regular"),
            (fonts::SECTION_TITLE_FONT_FAMILY, "SemiBold"),
        ] {
            self.load_bundled(family, style)?;
        }
        self.publish_process_state();
        Ok(())
    }

    /// `setOnlineFontProviders`: enables or disables online font providers on this host.
    pub fn set_online_font_providers(&mut self, settings: &[(core_web_font::ProviderId, bool)]) {
        self.manager.set_online_font_providers(settings);
        self.publish_process_state();
    }

    /// `enabledOnlineFontProviders`.
    pub fn enabled_online_font_providers(&self) -> Vec<core_web_font::ProviderId> {
        self.manager.enabled_online_font_providers()
    }

    /// `setWebFontFetch`: installs the HTTP/stub fetcher used by online providers on this host.
    pub fn set_web_font_fetch(&mut self, fetcher: Option<Box<dyn core_web_font::WebFontFetch>>) {
        self.manager.set_web_font_fetch(fetcher);
        self.publish_process_state();
    }

    /// `setDownloadedFontCache`.
    pub fn set_downloaded_font_cache(&mut self, cache: Option<Box<dyn DownloadedFontCache>>) {
        self.manager.set_downloaded_font_cache(cache);
    }

    /// `resetWebFontFailures`.
    pub fn reset_web_font_failures(&mut self, family: Option<&str>, style: Option<&str>) {
        self.manager.reset_web_font_failures(family, style);
    }

    /// `setHostFontCatalog` (family names): system font families supplied by the desktop host.
    pub fn set_host_font_families(&mut self, families: Vec<String>) {
        self.manager.set_host_font_families(families);
        self.publish_process_state();
    }

    /// Installs the desktop local-font source seam (`localFonts.list()`).
    pub fn set_local_font_source(&mut self, source: Option<Box<dyn LocalFontSource>>) {
        self.manager.set_local_font_source(source);
    }

    /// Registers a document font file on this host and records it as `registered` (TS
    /// `markLoaded`: the bytes stay loaded even when the provider rejects the face).
    pub fn register_font_file(
        &mut self,
        family: &str,
        style: &str,
        data: &[u8],
    ) -> Result<(), String> {
        let font_data = FontData::Owned(std::sync::Arc::from(data.to_vec()));
        self.manager
            .mark_loaded(family, style, font_data, LoadedSource::Registered);
        self.publish_process_state();
        Ok(())
    }

    /// `fontManager.listFamilyOptions()`.
    pub fn list_family_options(&self) -> Vec<FontFamilyOption> {
        self.manager.list_family_options()
    }
    /// `fontManager.generation()`: bumped whenever a face is registered, which invalidates the
    /// renderer's cached text pictures and missing emoji images (`syncFontGeneration`).
    pub fn generation(&self) -> u64 {
        self.manager.generation()
    }

    /// `fontManager.listFamilies()`.
    pub fn list_families(&self) -> Vec<String> {
        self.manager.list_families()
    }

    /// `fontManager.loadFont(family, style, characters)`: bundled, shared, cached or web face,
    /// always through the manager (no short-circuit on a loaded style, so remote coverage grows).
    pub fn load_font(
        &mut self,
        family: &str,
        style: &str,
        characters: &str,
    ) -> Result<bool, String> {
        let loaded = self.manager.load_font(family, style, characters).is_some();
        self.publish_process_state();
        Ok(loaded)
    }

    /// Settles the `.pen` read's deferred per-node font demands once the union face has loaded:
    /// each face ends on the last node's own subset, with the union face kept as a supplemental
    /// `(file 2)` shard, as TS's pending `demandFace` fetches resolve after the union fetch.
    pub fn settle_pen_font_demands(&mut self) {
        self.manager.settle_pen_demands();
        self.publish_process_state();
    }

    /// Settles the `.pen` read's pending demands only when a font resolution ran since the read
    /// (TS's convert leaves the demands' requests in flight after `measureDocumentText`).
    pub fn settle_pen_font_demands_if_armed(&mut self) {
        self.manager.settle_pen_demands_if_armed();
        self.publish_process_state();
    }

    /// `fontManager.loadRemoteFont(family, style, characters)`.
    pub fn load_remote_font(
        &mut self,
        family: &str,
        style: &str,
        characters: &str,
    ) -> Result<bool, String> {
        let loaded = self
            .manager
            .load_remote_font(family, style, characters)
            .is_some();
        self.publish_process_state();
        Ok(loaded)
    }

    /// The face a deferred download brought ([`defer_downloads`]), cut to `characters`. `false`
    /// when it does not hold the style.
    pub fn accept_web_font(&mut self, wanted: &WantedFont, resolved: ResolvedWebFont) -> bool {
        let accepted = self.manager.accept_web_font(wanted, resolved);
        self.publish_process_state();
        accepted
    }

    /// `loadedFontSource(family, style)`.
    pub fn loaded_font_source(&self, family: &str, style: &str) -> Option<LoadedSource> {
        self.manager.loaded_font_source(family, style)
    }

    /// `isStyleLoaded(family, style)`.
    pub fn is_style_loaded(&self, family: &str, style: &str) -> bool {
        self.manager.is_style_loaded(family, style)
    }

    /// `isLoaded(family)`.
    pub fn is_family_loaded(&self, family: &str) -> bool {
        self.manager.is_loaded(family)
    }

    /// `loadedData(family, style)`.
    pub fn loaded_data(&self, family: &str, style: &str) -> Option<Vec<u8>> {
        self.manager.loaded_data(family, style)
    }

    /// `shardData(family, style)`: the style's coverage shards after its own file.
    pub fn shard_data(&self, family: &str, style: &str) -> Vec<FontData> {
        self.manager.shard_data(family, style)
    }

    /// Every loaded face with its source, for a session's font state.
    pub fn loaded_entries(&self) -> Vec<(String, String, Option<LoadedSource>, FontData)> {
        self.manager.loaded_entries()
    }

    /// `fontManager.loadFont(family, style)` for a bundled face: registers it and refreshes the
    /// collections. `false` when the bundled files draw no such face.
    pub fn load_bundled(&mut self, family: &str, style: &str) -> Result<bool, String> {
        let loaded = self.manager.load_bundled_face(family, style);
        self.publish_process_state();
        Ok(loaded)
    }

    /// A fresh `Faces` snapshot of the manager's loaded faces (the renderer's host).
    pub fn snapshot_faces(&mut self) -> Result<fonts::Faces, String> {
        self.manager.snapshot_faces()
    }

    /// The faces this host has loaded.
    pub fn faces(&self) -> &fonts::Faces {
        self.manager.faces()
    }

    /// `resolveFontReadiness(graph, nodeIds, extra, settleUnavailable)` on this host's manager.
    pub fn resolve_graph_fonts(
        &mut self,
        graph: &scene_graph::scene::Graph,
        node_ids: &[scene_graph::types::JsString],
        extra_characters: &str,
        settle_unavailable: bool,
    ) -> Result<FontReadiness, String> {
        let readiness = self.manager.resolve_graph_fonts(
            graph,
            node_ids,
            extra_characters,
            settle_unavailable,
        )?;
        self.publish_process_state();
        Ok(readiness)
    }

    /// Re-applies the process fetch/provider configuration to this host.
    pub fn apply_process_config(&mut self) {
        self.manager.apply_process_config();
    }

    /// `ensureFallbackPack(missingGraphFontScripts(requirements), characters)` on this host.
    pub fn ensure_fallback_pack(
        &mut self,
        graph: &scene_graph::scene::Graph,
        node_ids: &[scene_graph::types::JsString],
        characters: &str,
    ) {
        self.manager
            .ensure_fallback_pack_for(graph, node_ids, characters);
        self.publish_process_state();
    }

    /// The paragraph of `node`'s text, not yet laid out (`buildSkParagraph`).
    pub fn paragraph(
        &self,
        node: &SceneNode,
        options: &ParagraphOptions,
    ) -> Result<Paragraph, String> {
        paragraph::build(self.faces(), node, options)
    }

    /// `buildParagraph`: the text laid out as the renderer draws it, at its own width.
    pub fn layout(
        &self,
        node: &SceneNode,
        options: &ParagraphOptions,
    ) -> Result<TextLayout, String> {
        measure::build_paragraph(self.faces(), node, options)
    }

    /// `measureTextNode(node, maxWidth)`: the ceiling of the longest line and of the height, `None`
    /// for a layer that is not text, has none, or asks for a face that is not loaded.
    pub fn measure_text(&self, node: &SceneNode, max_width: Option<f64>) -> Option<TextSize> {
        measure::measure_text(self.faces(), node, max_width)
            .ok()
            .flatten()
    }

    /// `measureTextNode` while a `.pen` document lays out on read: `isNodeFontLoaded` demands
    /// each required face (`demandFace`, before the empty-text check) and an unloaded face is
    /// recorded for the later settlement, then the text is measured as before.
    pub fn measure_text_for_layout(
        &mut self,
        node: &SceneNode,
        max_width: Option<f64>,
    ) -> Option<TextSize> {
        if pen_read_demands_active() {
            self.manager.record_pen_read_demands(node);
        }
        self.measure_text(node, max_width)
    }

    /// `estimateTextSize` -> `measureTextWithFont` (`text/font/glyphs.ts:128-152`): unshaped
    /// default-instance `hmtx` glyph advances for headless measurement without a CanvasKit
    /// measurer, or `None` when the requested face is not loaded.
    pub fn measure_text_with_font(
        &self,
        node: &SceneNode,
        max_width: Option<f64>,
    ) -> Option<TextSize> {
        measure::measure_text_with_font(self.faces(), node, max_width)
    }

    /// The paragraph's shaped lines as `getShapedLines()` visits them, laid out at the node's own
    /// width.
    pub fn shaped_lines(&self, node: &SceneNode) -> Result<Vec<ShapedLine>, String> {
        let mut layout = self.layout(node, &ParagraphOptions::default())?;
        layout.layout(self.faces(), paragraph::layout_width(node, None))?;
        Ok(layout.shaped_lines())
    }

    /// The glyph boxes of `[start, end)` in the laid-out paragraph, `getRectsForRange`.
    pub fn range_rects(
        &self,
        node: &SceneNode,
        start: usize,
        end: usize,
    ) -> Result<Vec<Rect>, String> {
        let mut layout = self.layout(node, &ParagraphOptions::default())?;
        layout.layout(self.faces(), paragraph::layout_width(node, None))?;
        Ok(layout.rects_for_range(start, end))
    }

    /// Installs this host as the layout measurer (`installTextMeasurer`) until the guard drops.
    pub fn install(self: &Rc<Self>) -> Installed {
        core_text::measure::install(self.clone())
    }
}

impl core_text::measure::TextMeasurer for FontHost {
    fn measure(&self, node: &SceneNode, max_width: Option<f64>) -> Option<TextSize> {
        self.measure_text(node, max_width)
    }

    fn list_families(&self) -> Option<Vec<String>> {
        Some(self.list_families())
    }
}

impl std::fmt::Debug for FontHost {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FontHost").finish_non_exhaustive()
    }
}

/// The node type text measurement answers for, so callers can skip other layers alike.
pub fn is_text_node(node: &SceneNode) -> bool {
    matches!(node.type_.value(), Some(NodeType::Text))
}

/// The process-wide font state (`fontManager` in TS is one module singleton per process): the
/// loaded faces and sources every session thread's host syncs with, plus the configuration epoch.
struct ProcessState {
    data: web::ManagerState,
    config_generation: u64,
    data_revision: u64,
    reset_epoch: u64,
}

static PROCESS_STATE: std::sync::LazyLock<std::sync::Mutex<ProcessState>> =
    std::sync::LazyLock::new(|| {
        std::sync::Mutex::new(ProcessState {
            data: web::ManagerState::default(),
            config_generation: 0,
            data_revision: 0,
            reset_epoch: 0,
        })
    });

fn lock_process_state() -> std::sync::MutexGuard<'static, ProcessState> {
    PROCESS_STATE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

struct ThreadProcessHost {
    host: Rc<std::cell::RefCell<FontHost>>,
    config_generation: u64,
    data_revision: u64,
    reset_epoch: u64,
}

#[derive(Default)]
struct SharedState {
    host: Option<Rc<std::cell::RefCell<FontHost>>>,
    guard: Option<Installed>,
}

impl SharedState {
    fn clear(&mut self) {
        self.host = None;
        if let Some(guard) = self.guard.take() {
            drop(guard);
        }
    }
}

thread_local! {
    /// The measuring host this thread installed (`measureTextHeadlessly`), with its guard.
    static SHARED: std::cell::RefCell<SharedState> =
        const { std::cell::RefCell::new(SharedState { host: None, guard: None }) };
    /// This thread's handle on the one process font host (`fontManager` in TS).
    static PROCESS_HOST: std::cell::RefCell<Option<ThreadProcessHost>> =
        const { std::cell::RefCell::new(None) };
}

thread_local! {
    /// Whether this thread is laying out a `.pen` read's graph, where TS's `measureTextNode`
    /// fires an un-awaited `demandFace` for every unloaded face it meets.
    static PEN_READ_DEMANDS: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Turns on the `.pen` read's per-node font demand recording until the guard drops.
pub struct PenReadDemandGuard {
    previous: bool,
}

impl Drop for PenReadDemandGuard {
    fn drop(&mut self) {
        PEN_READ_DEMANDS.with(|active| active.set(self.previous));
    }
}

/// Starts recording the per-node font demands a `.pen` read fires while it lays out.
pub fn begin_pen_read_demands() -> PenReadDemandGuard {
    let previous = PEN_READ_DEMANDS.with(|active| active.replace(true));
    PenReadDemandGuard { previous }
}

fn pen_read_demands_active() -> bool {
    PEN_READ_DEMANDS.with(|active| active.get())
}

/// Measures text with the process host, which tools extend while a session runs.
struct SharedFontHost(Rc<std::cell::RefCell<FontHost>>);

impl core_text::measure::TextMeasurer for SharedFontHost {
    fn measure(&self, node: &SceneNode, max_width: Option<f64>) -> Option<TextSize> {
        self.0.borrow_mut().measure_text_for_layout(node, max_width)
    }

    fn list_families(&self) -> Option<Vec<String>> {
        Some(self.0.borrow().list_families())
    }
}

/// The process's one web-capable host, synced with the process-wide state and the current
/// fetch/provider configuration. Created with the configured fetch and no faces loaded yet.
fn sync_thread_host() -> Result<Rc<std::cell::RefCell<FontHost>>, String> {
    let (config_generation, data_revision, reset_epoch) = {
        let state = lock_process_state();
        (
            state.config_generation,
            state.data_revision,
            state.reset_epoch,
        )
    };
    let existing = PROCESS_HOST.with(|cell| {
        let mut slot = cell.borrow_mut();
        if slot
            .as_ref()
            .is_some_and(|thread_host| thread_host.reset_epoch != reset_epoch)
        {
            *slot = None;
        }
        slot.as_ref().map(|thread_host| {
            (
                thread_host.host.clone(),
                thread_host.config_generation != config_generation,
                thread_host.data_revision != data_revision,
            )
        })
    });
    if let Some((host, needs_config, needs_state)) = existing {
        if needs_config {
            host.borrow_mut().apply_process_config();
        }
        if needs_state {
            let snapshot = lock_process_state().data.clone();
            host.borrow_mut().import_process_state(&snapshot);
        }
        PROCESS_HOST.with(|cell| {
            if let Some(thread_host) = cell.borrow_mut().as_mut() {
                thread_host.config_generation = config_generation;
                thread_host.data_revision = data_revision;
            }
        });
        return Ok(host);
    }
    let mut host = FontHost::from_manager(web::WebFontManager::new_empty_for_product()?);
    host.publish_to_process = true;
    host.apply_process_config();
    {
        let snapshot = lock_process_state().data.clone();
        host.import_process_state(&snapshot);
    }
    let host = Rc::new(std::cell::RefCell::new(host));
    PROCESS_HOST.with(|cell| {
        *cell.borrow_mut() = Some(ThreadProcessHost {
            host: host.clone(),
            config_generation,
            data_revision,
            reset_epoch,
        });
    });
    Ok(host)
}

/// The process's one web-capable host (`fontManager` in TS): every thread's handle syncs with
/// one process-wide store, so fonts a session loads are seen by every other session.
pub fn process_host() -> Result<Rc<std::cell::RefCell<FontHost>>, String> {
    sync_thread_host()
}

/// The most a document font file may hold (`MAX_DOCUMENT_FONT_BYTES`).
const MAX_DOCUMENT_FONT_BYTES: usize = 64 * 1024 * 1024;

/// `registerReaderFonts` (`kiwi/fig/session/reader.ts`): the fonts an archive carries (family,
/// style and file), so its text is measured and drawn in them.
pub fn register_document_fonts(
    fonts: impl IntoIterator<Item = (String, String, Vec<u8>)>,
) -> Result<(), String> {
    for (family, style, data) in fonts {
        if data.is_empty() || data.len() > MAX_DOCUMENT_FONT_BYTES {
            continue;
        }
        core_web_font::sfnt_font(data.clone())
            .map_err(|_| "Failed to decompress the font data.".to_owned())?;
        process_host()?
            .borrow_mut()
            .register_font_file(&family, &style, &data)?;
    }
    Ok(())
}

static PROCESS_RESET_HOOK: std::sync::OnceLock<Box<dyn Fn() + Send + Sync>> =
    std::sync::OnceLock::new();

/// Registers the callback that runs when [`reset_process_fonts`] clears the process state, so a
/// fresh-process reset also clears the observers' caches (the estimate's parsed faces). First call
/// wins.
pub fn set_process_font_reset_hook(hook: impl Fn() + Send + Sync + 'static) {
    let _ = PROCESS_RESET_HOOK.set(Box::new(hook));
}

/// Discards the process host, its loaded faces and its installed measurer (the MCP recorder's
/// per-session reset). Other threads rebuild their handle on their next `process_host`.
pub fn reset_process_fonts() {
    {
        let mut state = lock_process_state();
        state.data = web::ManagerState::default();
        state.reset_epoch = state.reset_epoch.wrapping_add(1);
        state.data_revision = state.data_revision.wrapping_add(1);
    }
    PROCESS_HOST.with(|cell| *cell.borrow_mut() = None);
    SHARED.with(|shared| shared.borrow_mut().clear());
    if let Some(hook) = PROCESS_RESET_HOOK.get() {
        hook();
    }
}

/// Re-applies a process-wide font configuration to the live host, if there is one.
pub(crate) fn apply_process_font_config() {
    let generation = {
        let mut state = lock_process_state();
        state.config_generation = state.config_generation.wrapping_add(1);
        state.config_generation
    };
    PROCESS_HOST.with(|cell| {
        let host = cell
            .borrow()
            .as_ref()
            .map(|thread_host| thread_host.host.clone());
        if let Some(host) = host {
            host.borrow_mut().apply_process_config();
            if let Some(thread_host) = cell.borrow_mut().as_mut() {
                thread_host.config_generation = generation;
            }
        }
    });
}

/// Installs the process web-capable host as the layout measurer for the rest of the process, as
/// `measureTextHeadlessly` does on its first call (loading `renderer.loadFonts()`'s faces), and
/// returns the running host.
pub fn install_shared() -> Result<Rc<std::cell::RefCell<FontHost>>, String> {
    let host = process_host()?;
    SHARED.with(|shared| {
        let mut shared = shared.borrow_mut();
        if shared
            .host
            .as_ref()
            .is_some_and(|installed| Rc::ptr_eq(installed, &host))
        {
            return;
        }
        shared.clear();
        let measurer: Rc<dyn TextMeasurer> = Rc::new(SharedFontHost(host.clone()));
        shared.guard = Some(core_text::measure::install(measurer));
        shared.host = Some(host.clone());
    });
    if !host
        .borrow()
        .is_style_loaded(fonts::DEFAULT_FONT_FAMILY, "Regular")
    {
        host.borrow_mut().load_fonts()?;
    }
    Ok(host)
}

/// TS's real await after a `.pen` read: the pending per-node demands settle on their own
/// subsets. Call it at the equivalent yield boundaries (a font resolve, a document write, a
/// thumbnail/preview, an edit finishing) when no host borrow is active.
pub fn settle_pen_demands_now() {
    if let Ok(host) = process_host() {
        host.borrow_mut().settle_pen_font_demands();
    }
}

/// Like [`settle_pen_demands_now`], but only when a font resolution ran since the `.pen` read
/// (TS's convert: the demands' fetch requests are in flight after `measureDocumentText`).
pub fn settle_pen_demands_if_armed() {
    if let Ok(host) = process_host() {
        host.borrow_mut().settle_pen_font_demands_if_armed();
    }
}

/// The shared file handle of a face the process font host has loaded now, as TS's module
/// `fontManager` (`text/font/manager.ts:1125`) serves `loadedData` across calls, sessions and
/// threads for the process's life; after `reset_process_fonts` (a fresh process) it has none.
/// Reading the process-wide store directly keeps it correct on every thread without a per-thread
/// host; the lock covers only the lookup and the handle clone shares the bytes.
pub fn process_loaded_data(family: &str, style: &str) -> Option<FontData> {
    let state = lock_process_state();
    state.data.loaded_data(family, style)
}

/// The host [`install_shared`] installed, if it did.
pub fn shared() -> Option<Rc<std::cell::RefCell<FontHost>>> {
    if SHARED.with(|shared| shared.borrow().host.is_none()) {
        return None;
    }
    process_host().ok()
}

#[cfg(test)]
mod tests;
