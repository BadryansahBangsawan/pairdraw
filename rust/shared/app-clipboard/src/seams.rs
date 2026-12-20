//! The seams between the clipboard app logic and the rest of the native app: the editor/store
//! actions (`ClipboardHost`), the system clipboard (`OsClipboard`), the import question state and
//! the shared value types.

use serde_json::{Map, Value, json};

use crate::paste::CodePasteResult;

/// Clipboard payloads, snapshots, styled documents, plans and choices cross as JSON, the same
/// shapes the TS helpers take and return.
pub type Json = Value;

/// A paste choice from another document's variables or styles (`ClipboardImportChoice`).
pub type ClipboardImport = Json;

/// A point on the canvas (`Vector` of `@pairdraw/scene-graph/primitives`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vector {
    pub x: f64,
    pub y: f64,
}

impl Vector {
    #[must_use]
    pub fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }

    #[must_use]
    pub fn to_json(self) -> Value {
        json!({ "x": self.x, "y": self.y })
    }

    #[must_use]
    pub fn from_json(value: &Value) -> Option<Self> {
        Some(Self {
            x: value.get("x")?.as_f64()?,
            y: value.get("y")?.as_f64()?,
        })
    }
}

/// A thrown value crossing a seam. `is_error` distinguishes a JS `Error` from another thrown value
/// where the TS code branches on `instanceof Error`; `message` is `error.message` for an `Error`
/// and `String(value)` otherwise.
#[derive(Clone, Debug, PartialEq)]
pub struct Thrown {
    pub message: String,
    pub is_error: bool,
}

impl Thrown {
    #[must_use]
    pub fn error(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            is_error: true,
        }
    }

    #[must_use]
    pub fn value(text: impl Into<String>) -> Self {
        Self {
            message: text.into(),
            is_error: false,
        }
    }

    /// The message a top-level catch or `reason = error instanceof Error ? error.message : String(error)`
    /// produces.
    #[must_use]
    pub fn reason(&self) -> &str {
        &self.message
    }
}

/// `CopyOptions` of `packages/core/src/editor/clipboard/copy.ts`: copy properties marks the
/// snapshot so Paste skips it and Paste properties reads it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PasteOptions {
    pub replace_selection: bool,
    pub replace_in_instance: bool,
}

impl PasteOptions {
    /// The options object the TS functions pass on (`{}` or only the true keys, as call sites
    /// spell them).
    #[must_use]
    pub fn to_json(self) -> Json {
        let mut map = Map::new();
        if self.replace_selection {
            map.insert("replaceSelection".into(), Value::Bool(true));
        }
        if self.replace_in_instance {
            map.insert("replaceInInstance".into(), Value::Bool(true));
        }
        Value::Object(map)
    }
}

/// The editor and editor-store actions the clipboard app calls (`@pairdraw/core`'s editor methods
/// and `EditorStore`). The UI slice implements it over `core-editor` and the renderer.
pub trait ClipboardHost {
    /// `store.state.selectedIds`, in insertion order.
    fn selected_ids(&self) -> Vec<String>;
    /// `store.state.selectedIds = new Set(ids)`; used by the clipboard test doubles through
    /// `execute_clipboard_command`.
    fn set_selected_ids(&mut self, ids: &[String]);
    /// `editor.viewportCanvasCenter()`.
    fn viewport_center(&self) -> Vector;
    /// `editor.state.panX`, `panY`, `zoom`.
    fn viewport_transform(&self) -> (f64, f64, f64);
    /// `planClipboardImport(graph, snapshot)` (`packages/core/src/editor/clipboard/conflicts.ts`).
    fn plan_clipboard_import(&self, snapshot: &Json) -> Result<Json, Thrown>;
    /// `editor.pasteFromHTML(html, cursorPos, options)`.
    fn paste_from_html(
        &mut self,
        html: &str,
        cursor: Option<Vector>,
        options: &Json,
    ) -> Result<(), Thrown>;
    /// `editor.pasteSnapshot(snapshot, cursorPos, options)`.
    fn paste_snapshot(
        &mut self,
        snapshot: &Json,
        cursor: Option<Vector>,
        options: &Json,
    ) -> Result<(), Thrown>;
    /// `editor.pastePlainText(text, cx, cy)`.
    fn paste_plain_text(
        &mut self,
        text: &str,
        cx: Option<f64>,
        cy: Option<f64>,
    ) -> Result<bool, Thrown>;
    /// `editor.pasteSVG(markup, x, y)`.
    fn paste_svg(&mut self, markup: &str, x: f64, y: f64) -> Result<bool, Thrown>;
    /// `editor.pasteMermaid(text, x, y)`.
    fn paste_mermaid(&mut self, text: &str, x: f64, y: f64) -> Result<bool, Thrown>;
    /// `editor.pasteCode(graph, report, cursorPos)`.
    fn paste_code(
        &mut self,
        graph: &Json,
        report: &Json,
        at: Vector,
    ) -> Result<CodePasteResult, Thrown>;
    /// `editor.pasteStyledDocument(styled, cursorPos, { name }?)`.
    fn paste_styled_document(
        &mut self,
        styled: &Json,
        cursor: Option<Vector>,
        name: Option<&str>,
    ) -> Result<Vec<String>, Thrown>;
    /// `editor.pastePropertiesFromSnapshot(snapshot)`.
    fn paste_properties_from_snapshot(&mut self, snapshot: &Json) -> Result<(), Thrown>;
    /// `editor.pastePropertiesFromHTML(html)`.
    fn paste_properties_from_html(&mut self, html: &str) -> Result<(), Thrown>;
    /// `store.prepareCopy(options?)`, returning `{ html, plainText, snapshot? }`.
    fn prepare_copy(&mut self, options: Option<&Json>) -> Result<Json, Thrown>;
    /// `store.renderExportImage(ids, scale, format)`; `None` when the layers draw nothing.
    fn render_export_image(
        &mut self,
        ids: &[String],
        scale: f64,
        format: &str,
    ) -> Result<Option<Vec<u8>>, Thrown>;
    /// `store.deleteSelected()`.
    fn delete_selected(&mut self);
    /// `store.replaceableInstanceLayers(selectedIds)`.
    fn replaceable_instance_layers(&self, ids: &[String]) -> Vec<String>;
}

/// The system clipboard (`@/app/tauri/clipboard`): text, HTML with its plain-text form, and PNG
/// bytes. The native app writes to the OS pasteboard.
pub trait OsClipboard {
    fn write_html(&mut self, html: &str, plain_text: &str) -> Result<(), Thrown>;
    fn write_text(&mut self, text: &str) -> Result<(), Thrown>;
    fn write_image(&mut self, png: &[u8]) -> Result<(), Thrown>;
    fn read_text(&mut self) -> Result<Option<String>, Thrown>;
}

/// The dependency question `paste/import-prompt.ts` shows (`{ id, plan }`).
#[derive(Clone, Debug, PartialEq)]
pub struct ImportPrompt {
    pub id: u64,
    pub plan: Json,
}

/// A request's answer, as `answerClipboardImport(choice)` resolves it (`None` cancels).
#[derive(Clone, Debug, PartialEq)]
pub struct ImportAnswered {
    pub id: u64,
    pub choice: Option<Json>,
}

/// The question state of `paste/import-prompt.ts`: at most one pending question; starting a new
/// one cancels the earlier with `null`.
#[derive(Clone, Debug, Default)]
pub struct ImportPromptState {
    next_id: u64,
    current: Option<ImportPrompt>,
}

impl ImportPromptState {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The question the dialog shows, or `None` while nothing is asked.
    #[must_use]
    pub fn prompt(&self) -> Option<&ImportPrompt> {
        self.current.as_ref()
    }

    /// `requestClipboardImport(plan)`: answers any pending question with `null` first, then
    /// raises the new one.
    pub fn request(&mut self, plan: Json) -> (ImportPrompt, Option<ImportAnswered>) {
        let cancelled = self.answer(None);
        self.next_id += 1;
        let prompt = ImportPrompt {
            id: self.next_id,
            plan,
        };
        self.current = Some(prompt.clone());
        (prompt, cancelled)
    }

    /// `answerClipboardImport(choice)`: answers the pending question and clears it.
    pub fn answer(&mut self, choice: Option<Json>) -> Option<ImportAnswered> {
        let prompt = self.current.take()?;
        Some(ImportAnswered {
            id: prompt.id,
            choice,
        })
    }
}

/// A snapshot paste waiting for the import answer. Pass it to [`crate::resume_paste`] once the
/// person answers.
#[derive(Clone, Debug, PartialEq)]
pub struct PendingPaste {
    pub snapshot: Json,
    pub cursor: Option<Vector>,
    pub options: Json,
}

/// A flow's outcome: finished, or paused on the import question with a pending snapshot paste.
#[derive(Clone, Debug, PartialEq)]
pub enum Flow<T> {
    Done(T),
    NeedsImport {
        prompt: ImportPrompt,
        pending: Box<PendingPaste>,
    },
}

impl<T> Flow<T> {
    /// Whether the flow paused on the import question.
    #[must_use]
    pub fn needs_import(&self) -> bool {
        matches!(self, Self::NeedsImport { .. })
    }

    /// The finished value, or `None` when the flow paused.
    #[must_use]
    pub fn done(self) -> Option<T> {
        match self {
            Self::Done(value) => Some(value),
            Self::NeedsImport { .. } => None,
        }
    }

    /// Maps the finished value, keeping a pause as it is.
    #[must_use]
    pub fn map<U>(self, f: impl FnOnce(T) -> U) -> Flow<U> {
        match self {
            Self::Done(value) => Flow::Done(f(value)),
            Self::NeedsImport { prompt, pending } => Flow::NeedsImport { prompt, pending },
        }
    }
}
