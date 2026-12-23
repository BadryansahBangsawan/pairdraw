//! Clipboard UI adapters over `app-clipboard` and `web-capture` (milestone 4, slice U6).
//!
//! - [`SystemOsClipboard`]: macOS/desktop pasteboard via `clipboard-rs` (0.3, `objc2` on macOS;
//!   chosen over `arboard` because it writes HTML + plain text + PNG bytes natively, and over
//!   stagnant `copypasta`).
//! - [`MemoryOsClipboard`]: in-memory pasteboard for headless runs and flow parity tests.
//! - [`WebCaptureSupport`]: concrete `app_clipboard::WebClipboardSupport` backed by
//!   `rust/shared/web-capture` and `dom_css_import::html_to_design_document` (per `lane-U6W.md`).
//! - [`DesktopClipboardHost`]: `app_clipboard::ClipboardHost` over `App` (`core-editor`,
//!   `scene_graph::scene::transfer`, `dom_css_import`, `dom_css_code_import`,
//!   `core_html_import`, `core_mermaid_layers`, `core_export`).
//!
//! Adapters use the public `core-editor` APIs:
//! - `core_editor::e9::svg::create_svg_nodes` for SVG paste and Place SVG.
//! - `core_editor::e3::pairdraw::paste_pairdraw_html` and
//!   `core_editor::e3::fig_paste::paste_figma_html` for external Pairdraw / Figma HTML paste.
//! - In-app copy/paste between documents runs through `scene_graph::scene::transfer`.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use app_clipboard::{
    BuiltCode, ClipboardApp, ClipboardCommand, ClipboardHost, CodeBuildError, CodeBuilder, Flow,
    ImportPrompt, Json, Notice, NoticeLevel, NoticeSink, OsClipboard, PendingPaste, Thrown, Vector,
    WebCaptureInfo, WebCaptureRead, WebClipboardSupport,
};
use app_editor_extras::place::files::{IMPORTABLE_RASTER_TYPES, PlacedFile, place_image_file};
use dom_css_import::{DesignDocument, DesignElement, DesignNode, StyleMap};
use scene_graph::scene::Graph;
use scene_graph::scene::transfer::{
    GraphTransferInput, apply_graph_transfer, capture_transferred_state, prepare_graph_transfer,
    remove_graph_transfer,
};
use scene_graph::types::{
    JsString, NodeField, NodePatch, NodeType, SceneNode, SharedStyleType, Slot,
};
use serde_json::{Map, Value, json};

use crate::App;

/// The pasteboard with the images a paste event's `clipboardData.files` carries, which the shared
/// clipboard flow does not read.
pub trait DesktopOsClipboard: OsClipboard {
    /// `extractImageFilesFromClipboard`: raster images, the files copied in a file manager first.
    fn read_images(&mut self) -> Vec<PlacedFile>;
}

/// Concrete `OsClipboard` backed by `clipboard-rs` on the OS pasteboard.
pub struct SystemOsClipboard {
    ctx: Option<clipboard_rs::ClipboardContext>,
}

impl Default for SystemOsClipboard {
    fn default() -> Self {
        Self::new()
    }
}

impl SystemOsClipboard {
    #[must_use]
    pub fn new() -> Self {
        Self {
            ctx: clipboard_rs::ClipboardContext::new().ok(),
        }
    }

    fn context(&mut self) -> Result<&clipboard_rs::ClipboardContext, Thrown> {
        if self.ctx.is_none() {
            self.ctx = clipboard_rs::ClipboardContext::new().ok();
        }
        self.ctx
            .as_ref()
            .ok_or_else(|| Thrown::error("System clipboard unavailable"))
    }
}

impl OsClipboard for SystemOsClipboard {
    fn write_html(&mut self, html: &str, plain_text: &str) -> Result<(), Thrown> {
        use clipboard_rs::{Clipboard, ClipboardContent};
        let ctx = self.context()?;
        let mut contents = vec![ClipboardContent::Html(html.to_owned())];
        if !plain_text.is_empty() {
            contents.push(ClipboardContent::Text(plain_text.to_owned()));
        }
        ctx.set(contents)
            .map_err(|error| Thrown::error(error.to_string()))
    }

    fn write_text(&mut self, text: &str) -> Result<(), Thrown> {
        use clipboard_rs::Clipboard;
        let ctx = self.context()?;
        ctx.set_text(text.to_owned())
            .map_err(|error| Thrown::error(error.to_string()))
    }

    fn write_image(&mut self, png: &[u8]) -> Result<(), Thrown> {
        use clipboard_rs::common::RustImage;
        use clipboard_rs::{Clipboard, RustImageData};
        let ctx = self.context()?;
        let image = RustImageData::from_bytes(png)
            .map_err(|error| Thrown::error(format!("Invalid PNG image: {error}")))?;
        ctx.set_image(image)
            .map_err(|error| Thrown::error(error.to_string()))
    }

    fn read_text(&mut self) -> Result<Option<String>, Thrown> {
        use clipboard_rs::Clipboard;
        let ctx = self.context()?;
        if ctx.has(clipboard_rs::ContentFormat::Html)
            && let Ok(html) = ctx.get_html()
            && !html.is_empty()
            && (app_clipboard::is_design_clipboard_html(&html)
                || app_clipboard::has_web_capture_clipboard_marker(&html)
                || app_clipboard::is_layer_clipboard_html(&html))
        {
            return Ok(Some(html));
        }
        match ctx.get_text() {
            Ok(text) => Ok(Some(text)),
            Err(_) => Ok(None),
        }
    }
}

impl DesktopOsClipboard for SystemOsClipboard {
    fn read_images(&mut self) -> Vec<PlacedFile> {
        use clipboard_rs::common::RustImage;
        use clipboard_rs::{Clipboard, ContentFormat};
        let Ok(ctx) = self.context() else {
            return Vec::new();
        };
        // Files copied in Finder also carry their icon as an image.
        if ctx.has(ContentFormat::Files) {
            return ctx
                .get_files()
                .unwrap_or_default()
                .iter()
                .filter_map(|path| {
                    let bytes = std::fs::read(path).ok()?;
                    Some(place_image_file(path, bytes))
                })
                .filter(|file| IMPORTABLE_RASTER_TYPES.contains(&file.type_.as_str()))
                .collect();
        }
        if !ctx.has(ContentFormat::Image) {
            return Vec::new();
        }
        ctx.get_image()
            .and_then(|image| image.to_png())
            .map(|png| vec![place_image_file("image.png", png.get_bytes().to_vec())])
            .unwrap_or_default()
    }
}

/// In-memory `OsClipboard` used by headless sessions and parity flow runs.
#[derive(Clone, Debug, Default)]
pub struct MemoryOsClipboard {
    pub html: Option<String>,
    pub text: Option<String>,
    pub image: Option<Vec<u8>>,
}

impl MemoryOsClipboard {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    pub fn clear(&mut self) {
        self.html = None;
        self.text = None;
        self.image = None;
    }
}

impl OsClipboard for MemoryOsClipboard {
    fn write_html(&mut self, html: &str, plain_text: &str) -> Result<(), Thrown> {
        self.html = Some(html.to_owned());
        self.text = Some(plain_text.to_owned());
        self.image = None;
        Ok(())
    }

    fn write_text(&mut self, text: &str) -> Result<(), Thrown> {
        self.text = Some(text.to_owned());
        self.html = None;
        self.image = None;
        Ok(())
    }

    fn write_image(&mut self, png: &[u8]) -> Result<(), Thrown> {
        self.image = Some(png.to_vec());
        self.html = None;
        self.text = None;
        Ok(())
    }

    fn read_text(&mut self) -> Result<Option<String>, Thrown> {
        if let Some(html) = self.html.as_deref()
            && (app_clipboard::is_design_clipboard_html(html)
                || app_clipboard::has_web_capture_clipboard_marker(html)
                || app_clipboard::is_layer_clipboard_html(html))
        {
            return Ok(Some(html.to_owned()));
        }
        Ok(self.text.clone())
    }
}

impl DesktopOsClipboard for MemoryOsClipboard {
    fn read_images(&mut self) -> Vec<PlacedFile> {
        self.image
            .iter()
            .map(|png| place_image_file("image.png", png.clone()))
            .collect()
    }
}

/// Concrete `WebClipboardSupport` over `rust/shared/web-capture` (per `lane-U6W.md`).
#[derive(Default)]
pub struct WebCaptureSupport;

impl WebClipboardSupport for WebCaptureSupport {
    fn read_capture(&mut self, html: &str) -> Result<WebCaptureRead, Thrown> {
        match web_capture::clipboard::read_web_capture_clipboard(html) {
            None => Ok(WebCaptureRead::None),
            Some(web_capture::format::WebCaptureReadResult::Err(
                web_capture::format::WebCaptureReadError::Invalid,
            )) => Ok(WebCaptureRead::Invalid),
            Some(web_capture::format::WebCaptureReadResult::Err(
                web_capture::format::WebCaptureReadError::TooLarge,
            )) => Ok(WebCaptureRead::TooLarge),
            Some(web_capture::format::WebCaptureReadResult::Err(
                web_capture::format::WebCaptureReadError::UnsupportedVersion,
            )) => Ok(WebCaptureRead::UnsupportedVersion),
            Some(web_capture::format::WebCaptureReadResult::Ok(capture)) => {
                let title = capture
                    .get("source")
                    .and_then(|source| source.get("title"))
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_owned();
                let truncated = capture
                    .get("truncated")
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                let document =
                    web_capture::design_document::web_capture_design_document(&capture).to_json();
                Ok(WebCaptureRead::Capture(WebCaptureInfo {
                    title,
                    truncated,
                    document,
                }))
            }
        }
    }

    fn style_html(&mut self, html: &str) -> Result<Option<Json>, Thrown> {
        let sanitized = web_capture::sanitize::sanitize_web_html(html, None);
        if sanitized.is_empty() || !web_capture::sanitize::has_web_content(&sanitized) {
            return Ok(None);
        }
        let styled = crate::styler::style_html(&sanitized, None, false)
            .map_err(|error| Thrown::error(error.message))?;
        let doc = json_to_design_document(&styled.document);
        if doc.children.is_empty() {
            return Ok(None);
        }
        Ok(Some(styled.document))
    }
}

/// Converts a `dom_css_import::DesignDocument` into the JSON shape `app-clipboard` passes across seams.
#[must_use]
pub fn design_document_to_json(document: &DesignDocument) -> Json {
    json!({
        "children": document.children.iter().map(design_node_to_json).collect::<Vec<_>>()
    })
}

fn style_map_to_json(map: &StyleMap) -> Value {
    let mut out = Map::new();
    for (key, value) in map {
        out.insert(key.clone(), Value::String(value.clone()));
    }
    Value::Object(out)
}

fn design_node_to_json(node: &DesignNode) -> Value {
    match node {
        DesignNode::Text(text) => json!({ "type": "text", "text": text }),
        DesignNode::Element(element) => {
            let mut out = Map::new();
            out.insert("type".into(), Value::String("element".into()));
            out.insert("tagName".into(), Value::String(element.tag_name.clone()));
            out.insert("attrs".into(), style_map_to_json(&element.attrs));
            if let Some(inline) = &element.inline_style {
                out.insert("inlineStyle".into(), style_map_to_json(inline));
            }
            if let Some(computed) = &element.computed_style {
                out.insert("computedStyle".into(), style_map_to_json(computed));
            }
            out.insert(
                "children".into(),
                Value::Array(element.children.iter().map(design_node_to_json).collect()),
            );
            Value::Object(out)
        }
    }
}

fn json_to_style_map(value: Option<&Value>) -> StyleMap {
    let mut out = StyleMap::new();
    if let Some(Value::Object(map)) = value {
        for (key, val) in map {
            match val {
                Value::String(s) => {
                    out.insert(key.clone(), s.clone());
                }
                Value::Number(n) => {
                    out.insert(key.clone(), n.to_string());
                }
                Value::Bool(b) => {
                    out.insert(key.clone(), b.to_string());
                }
                _ => {}
            }
        }
    }
    out
}

fn json_to_design_node(value: &Value) -> Option<DesignNode> {
    let obj = value.as_object()?;
    match obj.get("type").and_then(Value::as_str) {
        Some("text") => Some(DesignNode::Text(
            obj.get("text")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_owned(),
        )),
        Some("element") => {
            let tag_name = obj
                .get("tagName")
                .and_then(Value::as_str)
                .unwrap_or("div")
                .to_ascii_lowercase();
            let attrs = json_to_style_map(obj.get("attrs"));
            let inline_style = obj
                .get("inlineStyle")
                .filter(|v| v.is_object())
                .map(|v| json_to_style_map(Some(v)));
            let computed_style = obj
                .get("computedStyle")
                .filter(|v| v.is_object())
                .map(|v| json_to_style_map(Some(v)));
            let children = obj
                .get("children")
                .and_then(Value::as_array)
                .map(|items| items.iter().filter_map(json_to_design_node).collect())
                .unwrap_or_default();
            Some(DesignNode::Element(Box::new(DesignElement {
                tag_name,
                attrs,
                children,
                inline_style,
                computed_style,
            })))
        }
        _ => None,
    }
}

/// Converts a JSON design document back into `dom_css_import::DesignDocument`.
#[must_use]
pub fn json_to_design_document(value: &Json) -> DesignDocument {
    let children = value
        .get("children")
        .and_then(Value::as_array)
        .map(|items| items.iter().filter_map(json_to_design_node).collect())
        .unwrap_or_default();
    DesignDocument { children }
}

/// An in-app copied graph snapshot stored between Copy and Paste (supports cross-document paste).
pub struct InAppSnapshot {
    pub source_root_id: JsString,
    pub graph: Graph,
    pub root_ids: Vec<JsString>,
    pub properties_only: bool,
    pub plain_text: String,
    pub core_snapshot: Option<core_editor::e3::ClipboardSnapshot>,
    /// Every copied layer as the editor pastes it back into its own document.
    pub layers: Option<core_editor::e3::ClipboardSnapshot>,
}

/// Holds built code graphs referenced by opaque handle IDs inside `CodeBuilder` / `ClipboardHost`.
#[derive(Default)]
pub struct BuiltCodeStore {
    next_id: u64,
    graphs: HashMap<u64, Graph>,
}

impl BuiltCodeStore {
    fn insert(&mut self, graph: Graph) -> u64 {
        self.next_id += 1;
        let id = self.next_id;
        self.graphs.insert(id, graph);
        id
    }

    fn remove(&mut self, id: u64) -> Option<Graph> {
        self.graphs.remove(&id)
    }
}

/// Concrete `CodeBuilder` backed by the hidden `wry` OS webview styler (matching TS
/// `src/app/code/code-styler.ts` `buildCodeLayers`).
pub struct DesktopCodeBuilder {
    pub store: Rc<RefCell<BuiltCodeStore>>,
}

impl CodeBuilder for DesktopCodeBuilder {
    fn build(&mut self, code: &str, kind: &str) -> Result<BuiltCode, CodeBuildError> {
        if code.encode_utf16().count() > dom_css_code_import::MAX_CODE_LENGTH {
            return Err(CodeBuildError::TooLarge);
        }
        let styled = if kind == "jsx" {
            crate::styler::style_jsx(code, None, None, true)
        } else {
            crate::styler::style_code_html(code, None, None, true)
        };
        let styled = match styled {
            Ok(output) => output,
            Err(error) => {
                if error.too_large {
                    return Err(CodeBuildError::TooLarge);
                }
                return Err(CodeBuildError::Other);
            }
        };
        let doc = json_to_design_document(&styled.document);
        let ids: scene_graph::scene::IdGen =
            Rc::new(RefCell::new(|_: &Graph| pen::read::ids::generate_id()));
        let graph = core_html_import::design_document_to_scene_graph(
            &doc,
            &core_html_import::Options::default(),
            ids,
        )
        .map_err(|_| CodeBuildError::Other)?;
        let first_page_children: Vec<String> = graph
            .get_pages(false)
            .first()
            .and_then(|page| graph.node(page))
            .and_then(|page| page.child_ids.value())
            .map(|children| children.iter().map(|id| id.spelled()).collect())
            .unwrap_or_default();
        let mut report = styled.report.unwrap_or_else(|| json!({}));
        if let Some(obj) = report.as_object_mut() {
            let layers = graph
                .nodes()
                .filter(|node| node.type_.value() != Some(&NodeType::Canvas))
                .count();
            obj.insert("layers".to_owned(), json!(layers));
        }
        let handle = self.store.borrow_mut().insert(graph);
        Ok(BuiltCode {
            graph: json!(handle),
            report,
            first_page_children,
        })
    }
}

/// Collects notices emitted by `app-clipboard` so the shell can display them as toasts.
#[derive(Default)]
pub struct CollectingNoticeSink {
    pub notices: Vec<(NoticeLevel, String)>,
}

impl NoticeSink for CollectingNoticeSink {
    fn notice(&mut self, notice: Notice) {
        self.notices.push((notice.level, notice.message_en()));
    }
}

/// Shared in-app clipboard state across all open document tabs in a window/session.
#[derive(Default)]
pub struct DesktopClipboard {
    pub app: ClipboardApp,
    pub last_snapshot: Option<InAppSnapshot>,
    pub built_code: Rc<RefCell<BuiltCodeStore>>,
    pub pending_paste: Option<PendingPaste>,
    pub uuid_seq: u64,
}

impl DesktopClipboard {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    pub fn next_namespace(&mut self) -> String {
        self.uuid_seq += 1;
        scene_graph::scene::uuid::random_uuid()
            .unwrap_or_else(|| format!("00000000-0000-4000-8000-{:012}", self.uuid_seq))
    }

    /// Captures the selected layers of `app` into `self.last_snapshot`.
    pub fn capture_selection(&mut self, app: &App, properties_only: bool) -> Result<Json, String> {
        let graph = app.document.graph();
        let selected: Vec<JsString> = app.editor.state.selected_ids.clone();
        if selected.is_empty() {
            return Ok(json!({ "html": "", "plainText": "" }));
        }
        let ids: scene_graph::scene::IdGen =
            Rc::new(RefCell::new(|_: &Graph| pen::read::ids::generate_id()));
        let mut target = Graph::new(ids)?;
        let page = target
            .get_pages(false)
            .first()
            .cloned()
            .ok_or_else(|| "Clipboard graph has no page.".to_owned())?;
        let namespace = self.next_namespace();
        let plan = prepare_graph_transfer(&GraphTransferInput {
            source: graph,
            root_ids: &selected,
            dependency_page_ids: &[],
            target: &target,
            parent_id: &page,
            namespace: &namespace,
        })?;
        apply_graph_transfer(&mut target, &plan)?;
        let plain_text = selected
            .iter()
            .filter_map(|id| graph.node(id))
            .map(|node| {
                if let Some(text) = node.text.value() {
                    text.spelled()
                } else {
                    node.name.value().map(|n| n.spelled()).unwrap_or_default()
                }
            })
            .filter(|text| !text.is_empty())
            .collect::<Vec<_>>()
            .join("\n");
        let snapshot_json = json!({
            "inApp": true,
            "sourceRootId": graph.root_id().spelled(),
            "properties": properties_only,
            "count": plan.root_ids.len(),
        });
        // Wrap with Pairdraw clipboard markers so `is_design_clipboard_html` recognizes it.
        let marker_html = format!(
            "<meta charset=\"utf-8\"><!--(pairdraw)in-app:{}(/pairdraw)-->{}",
            self.uuid_seq, plain_text
        );
        let selected_nodes: Vec<SceneNode> = selected
            .iter()
            .filter_map(|id| graph.node(id).cloned())
            .collect();
        let layers = core_editor::e3::clipboard::capture_snapshot(graph, &selected_nodes).ok();
        let core_snapshot = layers.clone().filter(|_| selected_nodes.len() == 1);
        self.last_snapshot = Some(InAppSnapshot {
            source_root_id: graph.root_id().clone(),
            graph: target,
            root_ids: plan.root_ids,
            properties_only,
            plain_text: plain_text.clone(),
            core_snapshot,
            layers,
        });
        Ok(json!({
            "html": marker_html,
            "plainText": plain_text,
            "snapshot": snapshot_json,
        }))
    }
}

/// Builds a `ClipboardImportPlan` JSON for an in-app snapshot pasted into `target`.
#[must_use]
pub fn plan_in_app_import(target: &Graph, snapshot: &InAppSnapshot) -> Json {
    if snapshot.source_root_id == *target.root_id() {
        return json!({ "collections": [], "styles": [] });
    }
    let collections: Vec<Value> = snapshot
        .graph
        .vars()
        .collections()
        .values()
        .map(|collection| {
            let name = collection.name.spelled();
            let existing = target
                .vars()
                .collections()
                .values()
                .find(|other| other.name == collection.name)
                .map(|other| {
                    json!({
                        "id": other.id.spelled(),
                        "name": other.name.spelled(),
                    })
                });
            let variable_count = snapshot
                .graph
                .vars()
                .variables()
                .values()
                .filter(|v| v.collection_id == collection.id)
                .count();
            json!({
                "id": collection.id.spelled(),
                "name": name,
                "variableCount": variable_count,
                "existing": existing,
            })
        })
        .collect();
    let styles: Vec<Value> = snapshot
        .graph
        .nodes()
        .filter(|node| {
            node.shared_style_type
                .value()
                .and_then(|s| s.as_ref())
                .is_some()
        })
        .filter_map(|node| {
            let style_type = node.shared_style_type.value()?.as_ref()?;
            let type_str = match style_type {
                SharedStyleType::Fill => "FILL",
                SharedStyleType::Text => "TEXT",
                SharedStyleType::Effect => "EFFECT",
                SharedStyleType::Grid => "GRID",
            };
            let source_id = node.source.value().and_then(|s| s.id.as_ref())?;
            let existing = target
                .nodes()
                .find(|other| {
                    other.name == node.name
                        && other.shared_style_type.value().and_then(|s| s.as_ref())
                            == Some(style_type)
                        && other.source.value().and_then(|s| s.id.as_ref()).is_some()
                })
                .and_then(|other| {
                    other.source.value().and_then(|s| s.id.as_ref()).map(|id| {
                        json!({
                            "id": id.spelled(),
                            "name": other.name.value().map(|n| n.spelled()).unwrap_or_default(),
                        })
                    })
                });
            Some(json!({
                "id": source_id.spelled(),
                "name": node.name.value().map(|n| n.spelled()).unwrap_or_default(),
                "type": type_str,
                "existing": existing,
            }))
        })
        .collect();
    json!({ "collections": collections, "styles": styles })
}

/// Matches `resolvePasteTarget` (`packages/core/src/editor/clipboard/paste/target.ts:11-23`):
/// when a single container accepting content is selected (or entered), paste inside it.
pub(crate) fn resolve_paste_target(app: &App) -> JsString {
    let page_id = &app.editor.state.current_page_id;
    let g = app.document.graph();
    if let Some(entered) = app.editor.state.entered_container_id.as_ref()
        && g.node(entered).is_some()
    {
        return entered.clone();
    }
    if app.editor.state.selected_ids.len() != 1 {
        return page_id.clone();
    }
    let Some(node) = g.node(&app.editor.state.selected_ids[0]) else {
        return page_id.clone();
    };
    if scene_graph::scene::icons::accepts_content(node) {
        return node.id.value().cloned().unwrap_or_else(|| page_id.clone());
    }
    node.parent_id
        .value()
        .and_then(Option::as_ref)
        .cloned()
        .unwrap_or_else(|| page_id.clone())
}

fn parent_canvas_origin(g: &Graph, parent_id: &JsString, page_id: &JsString) -> (f64, f64) {
    let mut ox = 0.0;
    let mut oy = 0.0;
    let mut current = Some(parent_id.clone());
    while let Some(id) = current {
        if id == *page_id {
            break;
        }
        let Some(node) = g.node(&id) else {
            break;
        };
        ox += node.x.value().copied().unwrap_or(0.0);
        oy += node.y.value().copied().unwrap_or(0.0);
        current = node.parent_id.value().and_then(Option::as_ref).cloned();
    }
    (ox, oy)
}

/// Transfers `roots` from `source` graph onto `app`'s paste target (selected container or current
/// page) as one undoable step using `Editor::push_undo_entry`.
pub fn transfer_into_app(
    app: &mut App,
    source: &Graph,
    roots: &[JsString],
    label: &str,
    cursor: Option<Vector>,
    namespace: &str,
) -> Result<Vec<JsString>, String> {
    if roots.is_empty() {
        return Ok(Vec::new());
    }
    let page_id = app.editor.state.current_page_id.clone();
    let parent_id = resolve_paste_target(app);
    let App {
        document,
        render,
        editor,
        dirty,
        ..
    } = app;
    let target = document.graph_mut();
    let plan = prepare_graph_transfer(&GraphTransferInput {
        source,
        root_ids: roots,
        dependency_page_ids: &[],
        target,
        parent_id: &parent_id,
        namespace,
    })?;
    apply_graph_transfer(target, &plan)?;
    let created = plan.root_ids.clone();
    core_editor::e9::layout_authored_nodes(target, &created)?;
    let (ox, oy) = parent_canvas_origin(target, &parent_id, &page_id);
    if let Some(pos) = cursor {
        center_nodes_at(target, &created, pos.x - ox, pos.y - oy)?;
    }
    fit_inside(target, &created, &parent_id, &page_id)?;
    // Match TS `pasteStyledDocument` / `pasteCode` -> `loadFontsForNodes(created)`: resolve the
    // pasted nodes' fonts (marking unavailable families exhausted so they substitute Inter, just
    // as TS `isNodeFontLoaded` does) and lay them out under the renderer's font host measurer.
    let _ = render.prepare(target, &page_id);
    let _measurer = render.font_host().map(|host| host.install());
    let _ = core_editor::layout::compute_all_layouts(&mut editor.layout, target, Some(&page_id));
    drop(_measurer);
    let captured = capture_transferred_state(target, &plan).unwrap_or(plan.clone());
    let prev_selection = editor.state.selected_ids.clone();
    let created_for_redo = created.clone();
    let redo_plan = captured.clone();
    let undo_plan = captured;
    let redo_page = page_id.clone();
    let undo_page = page_id;
    editor.set_selected_ids(created.clone());
    editor.push_undo_entry(
        target,
        &JsString::from(label),
        move |editor, g| {
            apply_graph_transfer(g, &redo_plan)?;
            let _ =
                core_editor::layout::compute_all_layouts(&mut editor.layout, g, Some(&redo_page));
            editor.set_selected_ids(created_for_redo.clone());
            Ok(())
        },
        move |editor, g| {
            remove_graph_transfer(g, &undo_plan)?;
            let _ =
                core_editor::layout::compute_all_layouts(&mut editor.layout, g, Some(&undo_page));
            editor.set_selected_ids(prev_selection.clone());
            Ok(())
        },
    );
    *dirty = true;
    Ok(created)
}

fn translate_nodes(g: &mut Graph, ids: &[JsString], dx: f64, dy: f64) -> Result<(), String> {
    if dx == 0.0 && dy == 0.0 {
        return Ok(());
    }
    for id in ids {
        if let Some(node) = g.node(id) {
            let nx = node.x.value().copied().unwrap_or(0.0) + dx;
            let ny = node.y.value().copied().unwrap_or(0.0) + dy;
            g.update_node(
                id,
                NodePatch(vec![
                    NodeField::X(Slot::Value(nx)),
                    NodeField::Y(Slot::Value(ny)),
                ]),
            )?;
        }
    }
    Ok(())
}

fn node_group_bounds(g: &Graph, ids: &[JsString]) -> Option<(f64, f64, f64, f64)> {
    let nodes: Vec<&SceneNode> = ids.iter().filter_map(|id| g.node(id)).collect();
    if nodes.is_empty() {
        return None;
    }
    let mut min_x = f64::INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut max_y = f64::NEG_INFINITY;
    for node in &nodes {
        let nx = node.x.value().copied().unwrap_or(0.0);
        let ny = node.y.value().copied().unwrap_or(0.0);
        let nw = node.width.value().copied().unwrap_or(0.0);
        let nh = node.height.value().copied().unwrap_or(0.0);
        min_x = min_x.min(nx);
        min_y = min_y.min(ny);
        max_x = max_x.max(nx + nw);
        max_y = max_y.max(ny + nh);
    }
    Some((min_x, min_y, max_x, max_y))
}

fn center_nodes_at(g: &mut Graph, ids: &[JsString], x: f64, y: f64) -> Result<(), String> {
    let Some((min_x, min_y, max_x, max_y)) = node_group_bounds(g, ids) else {
        return Ok(());
    };
    let dx = x - (min_x + max_x) / 2.0;
    let dy = y - (min_y + max_y) / 2.0;
    translate_nodes(g, ids, dx, dy)
}

/// Matches `fitInside` (`packages/core/src/editor/clipboard/placement.ts:150-162`).
fn fit_inside(
    g: &mut Graph,
    ids: &[JsString],
    parent_id: &JsString,
    page_id: &JsString,
) -> Result<(), String> {
    if parent_id == page_id || ids.is_empty() {
        return Ok(());
    }
    let Some(parent) = g.node(parent_id) else {
        return Ok(());
    };
    let parent_w = parent.width.value().copied().unwrap_or(0.0);
    let parent_h = parent.height.value().copied().unwrap_or(0.0);
    let Some((min_x, min_y, max_x, max_y)) = node_group_bounds(g, ids) else {
        return Ok(());
    };
    let fits_x = min_x >= 0.0 && max_x <= parent_w;
    let fits_y = min_y >= 0.0 && max_y <= parent_h;
    let dx = if fits_x {
        0.0
    } else {
        (parent_w - (max_x - min_x)) / 2.0 - min_x
    };
    let dy = if fits_y {
        0.0
    } else {
        (parent_h - (max_y - min_y)) / 2.0 - min_y
    };
    translate_nodes(g, ids, dx, dy)
}

/// `PasteOptions` as `app_clipboard` passes them on.
fn paste_options(options: &Json) -> core_editor::e3::PasteOptions {
    let set = |key: &str| options.get(key).and_then(Value::as_bool) == Some(true);
    core_editor::e3::PasteOptions {
        replace_selection: set("replaceSelection"),
        replace_in_instance: set("replaceInInstance"),
    }
}

/// Concrete `ClipboardHost` over `App` and [`DesktopClipboard`].
pub struct DesktopClipboardHost<'a> {
    pub app: &'a mut App,
    pub clipboard: &'a mut DesktopClipboard,
}

impl DesktopClipboardHost<'_> {
    /// `pasteSnapshot` of layers copied from this document, or that replace the selection.
    /// `false` leaves layers from another document to the graph transfer.
    fn paste_own_layers(&mut self, cursor: Option<Vector>, options: &Json) -> Result<bool, Thrown> {
        let options = paste_options(options);
        let Some(copied) = self.clipboard.last_snapshot.as_ref() else {
            return Ok(false);
        };
        let own = copied.source_root_id == *self.app.document.graph().root_id();
        if !own && !options.replace_selection && !options.replace_in_instance {
            return Ok(false);
        }
        let Some(layers) = copied.layers.as_ref() else {
            return Ok(false);
        };
        let App {
            document,
            render,
            editor,
            dirty,
            ..
        } = &mut *self.app;
        let graph = document.graph_mut();
        let page = editor.state.current_page_id.clone();
        let _ = render.prepare(graph, &page);
        let _measurer = render.font_host().map(|host| host.install());
        editor
            .paste_snapshot(graph, layers, cursor.map(|at| (at.x, at.y)), options)
            .map_err(Thrown::error)?;
        *dirty = true;
        Ok(true)
    }
}

impl ClipboardHost for DesktopClipboardHost<'_> {
    fn selected_ids(&self) -> Vec<String> {
        self.app
            .editor
            .state
            .selected_ids
            .iter()
            .map(|id| id.spelled())
            .collect()
    }

    fn set_selected_ids(&mut self, ids: &[String]) {
        let js_ids: Vec<JsString> = ids.iter().map(|id| JsString::from(id.as_str())).collect();
        self.app.editor.set_selected_ids(js_ids);
    }

    fn viewport_center(&self) -> Vector {
        Vector::new(
            self.app.viewport.width / 2.0,
            self.app.viewport.height / 2.0,
        )
    }

    fn viewport_transform(&self) -> (f64, f64, f64) {
        (
            self.app.viewport.pan_x,
            self.app.viewport.pan_y,
            self.app.viewport.zoom,
        )
    }

    fn plan_clipboard_import(&self, snapshot: &Json) -> Result<Json, Thrown> {
        if snapshot.get("inApp").and_then(Value::as_bool) == Some(true)
            && let Some(in_app) = self.clipboard.last_snapshot.as_ref()
        {
            return Ok(plan_in_app_import(self.app.document.graph(), in_app));
        }
        Ok(json!({ "collections": [], "styles": [] }))
    }

    fn paste_from_html(
        &mut self,
        html: &str,
        cursor: Option<Vector>,
        options: &Json,
    ) -> Result<(), Thrown> {
        if html.contains("<!--(pairdraw)in-app:") {
            if self.paste_own_layers(cursor, options)? {
                return Ok(());
            }
            let namespace = self.clipboard.next_namespace();
            if let Some(in_app) = self.clipboard.last_snapshot.take() {
                let res = transfer_into_app(
                    self.app,
                    &in_app.graph,
                    &in_app.root_ids,
                    "Paste",
                    cursor,
                    &namespace,
                );
                self.clipboard.last_snapshot = Some(in_app);
                res.map_err(Thrown::error)?;
                return Ok(());
            }
            return Err(Thrown::error("Nothing is in the in-app clipboard."));
        }
        let units: Vec<u16> = html.encode_utf16().collect();
        let pos = cursor.map(|v| (v.x, v.y));
        let options = paste_options(options);
        let graph = self.app.document.graph_mut();
        let handled = self
            .app
            .editor
            .paste_pairdraw_html(graph, &units, pos, options)
            .map_err(Thrown::error)?;
        if handled.is_none() {
            self.app
                .editor
                .paste_figma_html(graph, &units, pos, options)
                .map_err(Thrown::error)?;
        }
        self.app.dirty = true;
        Ok(())
    }

    fn paste_snapshot(
        &mut self,
        _snapshot: &Json,
        cursor: Option<Vector>,
        options: &Json,
    ) -> Result<(), Thrown> {
        if self.paste_own_layers(cursor, options)? {
            return Ok(());
        }
        let namespace = self.clipboard.next_namespace();
        let Some(in_app) = self.clipboard.last_snapshot.take() else {
            return Err(Thrown::error("No clipboard snapshot available."));
        };
        let res = transfer_into_app(
            self.app,
            &in_app.graph,
            &in_app.root_ids,
            "Paste",
            cursor,
            &namespace,
        );
        self.clipboard.last_snapshot = Some(in_app);
        res.map_err(Thrown::error)?;
        Ok(())
    }

    fn paste_plain_text(
        &mut self,
        text: &str,
        cx: Option<f64>,
        cy: Option<f64>,
    ) -> Result<bool, Thrown> {
        let content = text.replace("\r\n", "\n").replace('\r', "\n");
        let name = text_layer_name(&content);
        if name.is_empty() {
            return Ok(false);
        }
        let page = self.app.editor.state.current_page_id.clone();
        let parent = resolve_paste_target(self.app);
        let middle = app_clipboard::paste_point(self, None);
        let snap_to_grid = self.app.input.snapping.pixel_grid;
        let App {
            document,
            render,
            editor,
            dirty,
            ..
        } = &mut *self.app;
        let graph = document.graph_mut();
        let id = editor
            .create_shape(
                graph,
                "TEXT",
                0.0,
                0.0,
                100.0,
                100.0,
                Some(&parent),
                Some(JsString::from(name.as_str())),
            )
            .map_err(Thrown::error)?;
        graph
            .update_node(
                &id,
                NodePatch(vec![
                    NodeField::Text(Slot::Value(JsString::from(content.as_str()))),
                    NodeField::Textautoresize(Slot::Value(
                        scene_graph::types::TextAutoResize::WidthAndHeight,
                    )),
                ]),
            )
            .map_err(Thrown::error)?;
        // Measured with its font loaded, so it takes its content's size and centres on that.
        let _ = render.prepare(graph, &page);
        let _measurer = render.font_host().map(|host| host.install());
        let created = [id.clone()];
        core_editor::e9::layout_authored_nodes(graph, &created).map_err(Thrown::error)?;
        let (origin_x, origin_y) = parent_canvas_origin(graph, &parent, &page);
        let at = match (cx, cy) {
            (Some(x), Some(y)) => Vector { x, y },
            _ => middle,
        };
        center_nodes_at(graph, &created, at.x - origin_x, at.y - origin_y)
            .map_err(Thrown::error)?;
        if cx.is_none() || cy.is_none() {
            fit_inside(graph, &created, &parent, &page).map_err(Thrown::error)?;
        }
        if let Some((x, y, ..)) = node_group_bounds(graph, &created).filter(|_| snap_to_grid) {
            translate_nodes(graph, &created, x.round() - x, y.round() - y)
                .map_err(Thrown::error)?;
        }
        let _ = core_editor::layout::compute_all_layouts(&mut editor.layout, graph, Some(&page));
        editor.set_selected_ids(vec![id]);
        *dirty = true;
        Ok(true)
    }

    fn paste_svg(&mut self, markup: &str, x: f64, y: f64) -> Result<bool, Thrown> {
        let parent = self.app.editor.state.current_page_id.clone();
        let options = core_editor::e9::svg::Options {
            x: Some(x),
            y: Some(y),
            ..Default::default()
        };
        let created = core_editor::e9::svg::create_svg_nodes(
            self.app.document.graph_mut(),
            &parent,
            markup,
            &options,
        )
        .map_err(Thrown::error)?;
        let Some(id) = created else {
            return Ok(false);
        };
        let _ = core_editor::layout::compute_all_layouts(
            &mut self.app.editor.layout,
            self.app.document.graph_mut(),
            Some(&parent),
        );
        self.app.editor.set_selected_ids(vec![id]);
        self.app.dirty = true;
        Ok(true)
    }

    fn paste_mermaid(&mut self, text: &str, x: f64, y: f64) -> Result<bool, Thrown> {
        let chart =
            mermaid::parse_flowchart(text).map_err(|error| Thrown::error(error.to_string()))?;
        let parent = self.app.editor.state.current_page_id.clone();
        let placement = core_mermaid_layers::Placement::Center { x, y };
        let added = core_mermaid_layers::add_flowchart(
            self.app.document.graph_mut(),
            &parent,
            &chart,
            placement,
        )
        .map_err(Thrown::error)?;
        if added.ids.is_empty() {
            return Ok(false);
        }
        let _ = core_editor::layout::compute_all_layouts(
            &mut self.app.editor.layout,
            self.app.document.graph_mut(),
            Some(&parent),
        );
        self.app.editor.set_selected_ids(added.ids);
        self.app.dirty = true;
        Ok(true)
    }

    fn paste_code(
        &mut self,
        graph_handle: &Json,
        report: &Json,
        at: Vector,
    ) -> Result<app_clipboard::CodePasteResult, Thrown> {
        let handle = graph_handle
            .as_u64()
            .ok_or_else(|| Thrown::error("Invalid code graph handle"))?;
        let source = self
            .clipboard
            .built_code
            .borrow_mut()
            .remove(handle)
            .ok_or_else(|| Thrown::error("Code graph handle expired"))?;
        let roots: Vec<JsString> = source
            .get_pages(false)
            .first()
            .and_then(|page| source.node(page))
            .and_then(|page| page.child_ids.value().cloned())
            .unwrap_or_default();
        if roots.is_empty() {
            return Ok(app_clipboard::CodePasteResult {
                ids: Vec::new(),
                report: report.clone(),
            });
        }
        let namespace = self.clipboard.next_namespace();
        let created = transfer_into_app(
            self.app,
            &source,
            &roots,
            "Paste code",
            Some(at),
            &namespace,
        )
        .map_err(Thrown::error)?;
        Ok(app_clipboard::CodePasteResult {
            ids: created.into_iter().map(|id| id.spelled()).collect(),
            report: report.clone(),
        })
    }

    fn paste_styled_document(
        &mut self,
        styled: &Json,
        cursor: Option<Vector>,
        name: Option<&str>,
    ) -> Result<Vec<String>, Thrown> {
        let doc = json_to_design_document(styled);
        let ids: scene_graph::scene::IdGen =
            Rc::new(RefCell::new(|_: &Graph| pen::read::ids::generate_id()));
        let mut source = core_html_import::design_document_to_scene_graph(
            &doc,
            &core_html_import::Options::default(),
            ids,
        )
        .map_err(Thrown::error)?;
        let pages = source.get_pages(false);
        core_editor::e9::layout_authored_nodes(&mut source, &pages).map_err(Thrown::error)?;
        let roots: Vec<JsString> = pages
            .first()
            .and_then(|page| source.node(page))
            .and_then(|page| page.child_ids.value().cloned())
            .unwrap_or_default();
        if roots.is_empty() {
            return Ok(Vec::new());
        }
        if let (Some(name), [only]) = (name, roots.as_slice()) {
            let _ = source.update_node(
                only,
                NodePatch(vec![NodeField::Name(Slot::Value(JsString::from(name)))]),
            );
        }
        let namespace = self.clipboard.next_namespace();
        let created = transfer_into_app(self.app, &source, &roots, "Paste", cursor, &namespace)
            .map_err(Thrown::error)?;
        Ok(created.into_iter().map(|id| id.spelled()).collect())
    }

    fn paste_properties_from_snapshot(&mut self, _snapshot: &Json) -> Result<(), Thrown> {
        let Some(core_snapshot) = self
            .clipboard
            .last_snapshot
            .as_ref()
            .and_then(|snap| snap.core_snapshot.clone())
        else {
            return Ok(());
        };
        self.app
            .editor
            .paste_properties_from_snapshot(self.app.document.graph_mut(), &core_snapshot)
            .map(|_| ())
            .map_err(Thrown::error)
    }

    fn paste_properties_from_html(&mut self, html: &str) -> Result<(), Thrown> {
        let units: Vec<u16> = html.encode_utf16().collect();
        self.app
            .editor
            .paste_properties_from_html(self.app.document.graph_mut(), &units)
            .map(|_| ())
            .map_err(Thrown::error)
    }

    fn prepare_copy(&mut self, options: Option<&Json>) -> Result<Json, Thrown> {
        let properties_only = options
            .and_then(|opts| opts.get("properties"))
            .and_then(Value::as_bool)
            .unwrap_or(false);
        self.clipboard
            .capture_selection(self.app, properties_only)
            .map_err(Thrown::error)
    }

    fn render_export_image(
        &mut self,
        ids: &[String],
        scale: f64,
        format: &str,
    ) -> Result<Option<Vec<u8>>, Thrown> {
        let js_ids: Vec<JsString> = ids.iter().map(|id| JsString::from(id.as_str())).collect();
        let fmt = core_export::raster_format(&format.to_ascii_lowercase())
            .ok_or_else(|| Thrown::error(format!("Unsupported raster format: {format}")))?;
        let single = if js_ids.len() == 1 {
            Some(&js_ids[0])
        } else {
            None
        };
        let render_options = pairdraw_renderer::export::RenderOptions {
            scale,
            format: fmt,
            quality: None,
            trim_transparent: single.is_none(),
        };
        core_export::render_nodes(
            self.app.document.graph_mut(),
            &self.app.page_id,
            single,
            &js_ids,
            &render_options,
        )
        .map_err(Thrown::error)
    }

    fn delete_selected(&mut self) {
        let ids = self.app.editor.state.selected_ids.clone();
        if ids.is_empty() {
            return;
        }
        let _ = self
            .app
            .editor
            .delete_nodes(self.app.document.graph_mut(), &ids, None);
        self.app.dirty = true;
    }

    fn replaceable_instance_layers(&self, ids: &[String]) -> Vec<String> {
        let ids: Vec<JsString> = ids.iter().map(|id| JsString::from(id.as_str())).collect();
        self.app
            .editor
            .replaceable_instance_layers(self.app.document.graph(), &ids)
            .iter()
            .map(JsString::spelled)
            .collect()
    }
}

/// The name Figma gives pasted text: its first line, at most 64 characters
/// (`editor/clipboard.ts:313`).
fn text_layer_name(text: &str) -> String {
    let first = text.split('\n').next().unwrap_or("").trim();
    let units: Vec<u16> = first.encode_utf16().collect();
    if units.len() > 64 {
        format!("{}…", String::from_utf16_lossy(&units[..63]))
    } else {
        first.to_owned()
    }
}

/// Outcome of running a clipboard command through `app-clipboard`.
pub type ClipboardCommandOutcome = (Option<ImportPrompt>, Vec<(NoticeLevel, String)>);

/// Runs a clipboard command (`copy`, `cut`, `paste`) through `app-clipboard` and returns any
/// raised import prompt plus collected notices.
pub fn run_clipboard_command(
    app: &mut App,
    clipboard: &mut DesktopClipboard,
    os: &mut dyn OsClipboard,
    command: ClipboardCommand,
    cursor: Option<Vector>,
) -> Result<ClipboardCommandOutcome, String> {
    let built_code = Rc::clone(&clipboard.built_code);
    let mut builder = DesktopCodeBuilder { store: built_code };
    let mut web = WebCaptureSupport;
    let mut notices = CollectingNoticeSink::default();
    // Split borrow: execute on a local `ClipboardApp` and write back.
    let mut runner = clipboard.app.clone();
    let mut host = DesktopClipboardHost { app, clipboard };
    let flow = runner
        .execute(
            &mut host,
            &mut notices,
            command,
            cursor,
            os,
            &mut web,
            &mut builder,
        )
        .map_err(|error| error.message);
    clipboard.app = runner;
    match flow? {
        Flow::Done(_) => Ok((None, notices.notices)),
        Flow::NeedsImport { prompt, pending } => {
            clipboard.pending_paste = Some(*pending);
            Ok((Some(prompt), notices.notices))
        }
    }
}

/// `pasteClipboardToReplace(store)`: the clipboard's layers take the selection's place.
pub fn run_paste_to_replace(
    app: &mut App,
    clipboard: &mut DesktopClipboard,
    os: &mut dyn OsClipboard,
) -> ClipboardCommandOutcome {
    let mut web = WebCaptureSupport;
    let mut notices = CollectingNoticeSink::default();
    let mut runner = clipboard.app.clone();
    let mut host = DesktopClipboardHost { app, clipboard };
    let flow = runner.paste_to_replace(&mut host, &mut web, &mut notices, os);
    clipboard.app = runner;
    match flow {
        Flow::Done(()) => (None, notices.notices),
        Flow::NeedsImport { prompt, pending } => {
            clipboard.pending_paste = Some(*pending);
            (Some(prompt), notices.notices)
        }
    }
}

/// What a menu does with the clipboard beside copy, cut and paste
/// (`src/app/editor/canvas/menu/actions.ts`).
pub enum ClipboardAction {
    /// Paste the clipboard's code as layers, even when detection would keep it text.
    PasteAsCode(Option<Vector>),
    /// Keep the clipboard's text as one text layer, even when it looks like code.
    PasteAsText(Option<Vector>),
    ReplaceInInstance,
    CopyProperties,
    PasteProperties,
    CopyAsPng,
    /// The text and what the notice calls it; `None` has nothing to copy.
    CopyText(Option<String>, String),
}

/// Runs `action` through `app-clipboard`, as [`run_clipboard_command`] runs a command.
pub fn run_clipboard_action(
    app: &mut App,
    clipboard: &mut DesktopClipboard,
    os: &mut dyn OsClipboard,
    action: ClipboardAction,
) -> Result<ClipboardCommandOutcome, String> {
    let mut notices = CollectingNoticeSink::default();
    let mut runner = clipboard.app.clone();
    let mut builder = DesktopCodeBuilder {
        store: Rc::clone(&clipboard.built_code),
    };
    let mut host = DesktopClipboardHost { app, clipboard };
    let mut flow = Flow::Done(());
    let done = match action {
        ClipboardAction::PasteAsCode(cursor) => match pasted_text(&runner, os, &mut notices) {
            None => Ok(()),
            Some(text) => app_clipboard::paste_code_text(
                &mut host,
                &mut builder,
                &mut notices,
                &text,
                cursor,
                true,
            )
            .map(|pasted| {
                if !pasted && let Some(message) = crate::shell::text("files", "codePasteUnreadable")
                {
                    notices.notices.push((NoticeLevel::Error, message));
                }
            }),
        },
        ClipboardAction::PasteAsText(cursor) => match pasted_text(&runner, os, &mut notices) {
            None => Ok(()),
            Some(text) => host
                .paste_plain_text(&text, cursor.map(|at| at.x), cursor.map(|at| at.y))
                .map(|_| ()),
        },
        ClipboardAction::ReplaceInInstance => {
            let mut web = WebCaptureSupport;
            flow = runner.paste_to_replace_in_instance(&mut host, &mut web, &mut notices, os);
            Ok(())
        }
        ClipboardAction::CopyProperties => {
            runner.copy_properties(&mut host, &mut notices, os);
            Ok(())
        }
        ClipboardAction::PasteProperties => {
            runner.paste_properties(&mut host, &mut notices, os);
            host.app.dirty = true;
            Ok(())
        }
        ClipboardAction::CopyAsPng => runner.copy_selection_as_png(&mut host, &mut notices, os),
        ClipboardAction::CopyText(text, label) => match text.filter(|text| !text.is_empty()) {
            None => {
                app_clipboard::report_nothing_to_copy(&mut notices);
                Ok(())
            }
            Some(text) => {
                if runner.copy_text(os, &mut notices, &text, &label).is_err() {
                    notices.notice(Notice::new(
                        NoticeLevel::Error,
                        app_clipboard::NoticeKind::ClipboardAccessBlocked,
                    ));
                }
                Ok(())
            }
        },
    };
    clipboard.app = runner;
    done.map_err(|error| error.message)?;
    match flow {
        Flow::Done(()) => Ok((None, notices.notices)),
        Flow::NeedsImport { prompt, pending } => {
            clipboard.pending_paste = Some(*pending);
            Ok((Some(prompt), notices.notices))
        }
    }
}

/// The clipboard's text, or `None` with the notice that it holds nothing to paste.
fn pasted_text(
    runner: &ClipboardApp,
    os: &mut dyn OsClipboard,
    notices: &mut CollectingNoticeSink,
) -> Option<String> {
    let text = runner
        .read_clipboard_text(os)
        .filter(|text| !text.trim().is_empty());
    if text.is_none() {
        notices.notice(Notice::new(
            NoticeLevel::Error,
            app_clipboard::NoticeKind::ClipboardMissingDesignData,
        ));
    }
    text
}

/// Pastes clipboard HTML directly through `app_clipboard::paste_clipboard_html`, matching the
/// browser `paste` event path (`ClipboardEvent` carrying `text/html` -> `pasteClipboardHTML`).
pub fn run_paste_html(
    app: &mut App,
    clipboard: &mut DesktopClipboard,
    html: &str,
    cursor: Option<Vector>,
) -> Result<(bool, ClipboardCommandOutcome), String> {
    let mut web = WebCaptureSupport;
    let mut notices = CollectingNoticeSink::default();
    let mut runner = clipboard.app.clone();
    let mut host = DesktopClipboardHost { app, clipboard };
    let flow = app_clipboard::paste_clipboard_html(
        &mut host,
        &runner.memory,
        &mut web,
        &mut notices,
        &mut runner.prompts,
        html,
        cursor,
        &json!({}),
    )
    .map_err(|error| error.message);
    clipboard.app = runner;
    match flow? {
        Flow::Done(()) => Ok((true, (None, notices.notices))),
        Flow::NeedsImport { prompt, pending } => {
            clipboard.pending_paste = Some(*pending);
            Ok((true, (Some(prompt), notices.notices)))
        }
    }
}

/// Answers a pending `Flow::NeedsImport` prompt and resumes or cancels the paste.
pub fn answer_import_prompt(
    app: &mut App,
    clipboard: &mut DesktopClipboard,
    choice: Option<Json>,
) -> Result<(), String> {
    let answered = clipboard.app.answer_import(choice);
    let pending = clipboard.pending_paste.take();
    if let (Some(answered), Some(pending)) = (answered, pending)
        && let Some(choice) = answered.choice
    {
        let mut host = DesktopClipboardHost { app, clipboard };
        app_clipboard::resume_paste(&mut host, &pending, Some(choice))
            .map_err(|error| error.message)?;
    }
    Ok(())
}
