//! `src/app/editor/preparation/`: the editor's preparation lifecycle (open, reload, page switch,
//! font retry) as plain state, events and a controller over timer and visibility seams.

use std::collections::BTreeMap;

pub mod controller;
pub mod outcomes;

/// `EDITOR_PREPARATION_KINDS`.
pub const EDITOR_PREPARATION_KINDS: [&str; 8] = [
    "document-open",
    "document-reload",
    "recovery-restore",
    "storage-open",
    "page-switch",
    "font-retry",
    "dom-import",
    "demo-load",
];

/// `EDITOR_PREPARATION_PHASES`.
pub const EDITOR_PREPARATION_PHASES: [&str; 9] = [
    "reading",
    "decoding",
    "materializing",
    "populating-page",
    "resolving-fonts",
    "resolving-fallbacks",
    "layout",
    "drawing-shaders",
    "preparing-render",
];

/// The unit a progress report counts in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProgressUnit {
    Bytes,
    Nodes,
    Fonts,
    Pages,
    Shaders,
}

impl ProgressUnit {
    pub fn as_str(self) -> &'static str {
        match self {
            ProgressUnit::Bytes => "bytes",
            ProgressUnit::Nodes => "nodes",
            ProgressUnit::Fonts => "fonts",
            ProgressUnit::Pages => "pages",
            ProgressUnit::Shaders => "shaders",
        }
    }

    pub fn parse(text: &str) -> Option<ProgressUnit> {
        [
            ProgressUnit::Bytes,
            ProgressUnit::Nodes,
            ProgressUnit::Fonts,
            ProgressUnit::Pages,
            ProgressUnit::Shaders,
        ]
        .into_iter()
        .find(|unit| unit.as_str() == text)
    }
}

/// `EditorPreparationProgress`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EditorPreparationProgress {
    pub completed: f64,
    pub total: f64,
    pub unit: ProgressUnit,
}

/// `EditorPreparation`.
#[derive(Clone, Debug, PartialEq)]
pub struct EditorPreparation {
    pub id: f64,
    pub kind: String,
    pub phase: String,
    pub subject: Option<String>,
    pub detail: Option<String>,
    pub progress: Option<EditorPreparationProgress>,
    pub started_at: f64,
}

/// `BeginEditorPreparation`.
#[derive(Clone, Debug, PartialEq)]
pub struct BeginEditorPreparation {
    pub kind: String,
    pub phase: Option<String>,
    pub subject: Option<String>,
}

/// `EditorPreparationUpdate`.
#[derive(Clone, Debug, PartialEq)]
pub struct EditorPreparationUpdate {
    pub phase: String,
    pub detail: Option<String>,
    pub completed: Option<f64>,
    pub total: Option<f64>,
    pub unit: Option<ProgressUnit>,
}

/// `EDITOR_PREPARATION_CANCEL_REASONS`.
pub const EDITOR_PREPARATION_CANCEL_REASONS: [&str; 3] = ["superseded", "tab-closed", "user"];

/// `EDITOR_PREPARATION_FAILURE_CODES`.
pub const EDITOR_PREPARATION_FAILURE_CODES: [&str; 5] = [
    "read-failed",
    "decode-failed",
    "font-failed",
    "layout-failed",
    "render-failed",
];

/// `EditorPreparationFailure`.
#[derive(Clone, Debug, PartialEq)]
pub struct EditorPreparationFailure {
    pub id: f64,
    pub kind: String,
    pub code: String,
    pub message: String,
    pub retryable: bool,
}

/// `EditorPreparationResult`.
#[derive(Clone, Debug, PartialEq)]
pub enum EditorPreparationResult {
    Completed {
        id: f64,
        kind: String,
    },
    Cancelled {
        id: f64,
        kind: String,
        reason: String,
    },
}

impl EditorPreparationResult {
    pub fn id(&self) -> f64 {
        match self {
            EditorPreparationResult::Completed { id, .. }
            | EditorPreparationResult::Cancelled { id, .. } => *id,
        }
    }

    pub fn kind(&self) -> &str {
        match self {
            EditorPreparationResult::Completed { kind, .. }
            | EditorPreparationResult::Cancelled { kind, .. } => kind,
        }
    }

    pub fn status(&self) -> &'static str {
        match self {
            EditorPreparationResult::Completed { .. } => "completed",
            EditorPreparationResult::Cancelled { .. } => "cancelled",
        }
    }
}

/// The unit a page's preparation counts in, for the phases that count anything.
pub fn page_progress_unit(phase: &str) -> Option<ProgressUnit> {
    match phase {
        "resolving-fonts" => Some(ProgressUnit::Fonts),
        "drawing-shaders" => Some(ProgressUnit::Shaders),
        "populating-page" => Some(ProgressUnit::Pages),
        _ => None,
    }
}

/// One event of the preparation lifecycle (`EditorPreparationEvents`).
#[derive(Clone, Debug, PartialEq)]
pub enum EditorPreparationEvent {
    Started(EditorPreparation),
    Updated {
        preparation: EditorPreparation,
        previous: EditorPreparation,
    },
    Finished(EditorPreparationResult),
    Failed(EditorPreparationFailure),
}

/// A registered event listener.
type PreparationListener = Box<dyn FnMut(&EditorPreparationEvent)>;

/// The listeners of each event, in registration order (`createEditorPreparationEvents`).
#[derive(Default)]
pub struct EditorPreparationEvents {
    started: Vec<usize>,
    updated: Vec<usize>,
    finished: Vec<usize>,
    failed: Vec<usize>,
    handlers: BTreeMap<usize, PreparationListener>,
    next: usize,
}

impl std::fmt::Debug for EditorPreparationEvents {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("EditorPreparationEvents")
            .finish_non_exhaustive()
    }
}

impl EditorPreparationEvents {
    pub fn new() -> Self {
        Self::default()
    }

    /// `on(event, handler)`: returns the unsubscribe token.
    pub fn on(
        &mut self,
        event: &str,
        handler: impl FnMut(&EditorPreparationEvent) + 'static,
    ) -> usize {
        let id = self.next;
        self.next += 1;
        self.handlers.insert(id, Box::new(handler));
        match event {
            "preparation:started" => self.started.push(id),
            "preparation:updated" => self.updated.push(id),
            "preparation:finished" => self.finished.push(id),
            "preparation:failed" => self.failed.push(id),
            _ => return id,
        }
        id
    }

    /// The unsubscribe function the registration returns.
    pub fn off(&mut self, event: &str, id: usize) {
        let list = match event {
            "preparation:started" => &mut self.started,
            "preparation:updated" => &mut self.updated,
            "preparation:finished" => &mut self.finished,
            "preparation:failed" => &mut self.failed,
            _ => return,
        };
        list.retain(|other| *other != id);
        self.handlers.remove(&id);
    }

    /// `emit(event, ...args)`: every listener of that event, in registration order.
    pub fn emit(&mut self, event: &EditorPreparationEvent) {
        let list = match event {
            EditorPreparationEvent::Started(_) => &self.started,
            EditorPreparationEvent::Updated { .. } => &self.updated,
            EditorPreparationEvent::Finished(_) => &self.finished,
            EditorPreparationEvent::Failed(_) => &self.failed,
        };
        for id in list.clone() {
            if let Some(handler) = self.handlers.get_mut(&id) {
                handler(event);
            }
        }
    }
}
