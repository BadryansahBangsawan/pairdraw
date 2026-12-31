//! Open-document registry (`src/app/tabs/index.ts`, `src/app/tabs/open/draft.ts`,
//! `src/app/automation/bridge/session-document.ts`, `src/app/automation/bridge/target.ts`,
//! `src/app/automation/bridge/handlers.ts`).
//!
//! The registry owns the tab list, the active tab, per-session document memory and the MCP
//! agent-session binding. It holds metadata only; document content lives in the editor.

use std::collections::{HashMap, HashSet};

use serde_json::{Map, Value, json};

use crate::agents::AgentSession;
use crate::session::{SavedSession, SessionTab, session_of_tabs};

pub const APP_NAME: &str = "Pairdraw";
/// After this long without a tool call a quiet session's document is forgotten
/// (`src/app/automation/lifetime.ts`, `MCP_AGENT_GONE_MS`).
pub const MCP_AGENT_GONE_MS: f64 = 10.0 * 60_000.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TabKind {
    Home,
    NewFile,
    Document,
}

impl TabKind {
    pub fn as_str(self) -> &'static str {
        match self {
            TabKind::Home => "home",
            TabKind::NewFile => "new-file",
            TabKind::Document => "document",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PageRef {
    pub id: String,
    pub name: String,
}

/// A storage provider binding carried by a document tab (`StorageDocumentBinding` in the app).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StorageBinding {
    pub provider_id: String,
    pub profile_id: Option<String>,
    pub container_id: Option<String>,
    pub document_id: String,
}

#[derive(Clone, Debug)]
pub struct Tab {
    pub id: String,
    pub kind: TabKind,
    /// `store.state.documentName`; "Untitled" until the document is named.
    pub name: String,
    /// `store.getDocumentFilePath()`, set for local files.
    pub path: Option<String>,
    /// Pages of a document (`graph.getPages()`), in order.
    pub pages: Vec<PageRef>,
    pub current_page_id: String,
    /// `hasUnsavedChanges()`.
    pub dirty: bool,
    /// `isBlankDocument()`: an untouched empty design can be reused by an open.
    pub blank: bool,
    /// `documentKind`: "design" or "board" (drives the save extension).
    pub document_kind: String,
    pub source_format: Option<String>,
    pub storage: Option<StorageBinding>,
    /// `state.preparation?.progress`, when a document is still loading.
    pub preparation_progress: Option<f64>,
}

/// What an agent is told while the file of the document called `name` is still being read.
pub fn still_loading(name: &str) -> String {
    format!("\"{name}\" is still loading, so nothing was done. Try again shortly.")
}

impl Tab {
    fn new(id: String, kind: TabKind) -> Self {
        Self {
            id,
            kind,
            name: "Untitled".to_owned(),
            path: None,
            // Document state (pages, name, dirty flag) belongs to the editor session; the UI or
            // host writes it into the tab as the session changes.
            pages: Vec::new(),
            current_page_id: String::new(),
            dirty: false,
            blank: matches!(kind, TabKind::Document),
            document_kind: "design".to_owned(),
            source_format: None,
            storage: None,
            preparation_progress: None,
        }
    }

    pub fn is_home(&self) -> bool {
        self.kind == TabKind::Home
    }

    pub fn is_new_file(&self) -> bool {
        self.kind == TabKind::NewFile
    }

    pub fn is_document(&self) -> bool {
        self.kind == TabKind::Document
    }

    pub fn current_page_name(&self) -> &str {
        self.pages
            .iter()
            .find(|page| page.id == self.current_page_id)
            .map_or("", |page| page.name.as_str())
    }

    /// The tab as the tab strip sees it (`allTabs`).
    pub fn all_tabs_json(&self, active: bool) -> Value {
        let mut map = Map::new();
        map.insert("id".into(), Value::String(self.id.clone()));
        map.insert("name".into(), Value::String(self.name.clone()));
        map.insert("isHome".into(), Value::Bool(self.is_home()));
        map.insert("isNewFile".into(), Value::Bool(self.is_new_file()));
        map.insert(
            "isDirty".into(),
            Value::Bool(self.is_document() && self.dirty),
        );
        map.insert(
            "isPreparing".into(),
            Value::Bool(self.preparation_progress.is_some()),
        );
        map.insert(
            "preparationProgress".into(),
            self.preparation_progress
                .and_then(serde_json::Number::from_f64)
                .map_or(Value::Null, Value::Number),
        );
        map.insert("isActive".into(), Value::Bool(active));
        Value::Object(map)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SessionDocumentState {
    None,
    Closed,
    Open { tab_id: String, owns: bool },
}

#[derive(Clone, Debug)]
struct SessionEntry {
    closed: bool,
    tab_id: String,
    owns: bool,
    expires_at: Option<f64>,
}

/// What a session has open, as `sessionDocument` returns it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SessionDocument {
    pub tab_id: String,
    pub owns: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DocumentCommand {
    Close,
    Save,
}

#[derive(Clone, Debug, Default)]
pub struct ResolveOptions {
    pub edit: bool,
    /// The tab in front when it is not the active one (tests and the driver pin it).
    pub front_tab_id: Option<String>,
    pub session_id: Option<String>,
    pub document_command: Option<DocumentCommand>,
    pub names_node: bool,
    pub cli_facing: bool,
    pub selection_only: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResolvedTarget {
    pub tab_id: String,
    pub document_name: String,
    pub path: Option<String>,
    pub page_id: String,
    pub page_name: String,
    pub opened_for_call: bool,
}

/// What closing a tab does beyond removing it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CloseAction {
    /// `unsaved === 'discard'`.
    Discard,
    /// `unsaved === 'save'` or a clean close.
    Save,
}

#[derive(Clone, Debug)]
pub struct DocumentRegistry {
    next_tab_id: u64,
    tabs: Vec<Tab>,
    active_tab_id: String,
    preserved_session_tabs: Vec<SessionTab>,
    session_restore_depth: u32,
    window_label: String,
    now_ms: f64,
    sessions: HashMap<String, SessionEntry>,
    /// Sessions nothing reports the end of: their document expires after a quiet period.
    ends_when_quiet: HashSet<String>,
    /// The agent session each MCP session opened with, by session id.
    agent_sessions: HashMap<String, AgentSession>,
    waiting_chats: HashSet<String>,
    /// Makes the editor page a new untargeted-edit document starts with; the editor/session owner
    /// supplies it, so the registry never invents page ids.
    pub blank_document_page: Option<fn(&str) -> PageRef>,
}

impl Default for DocumentRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl DocumentRegistry {
    pub fn new() -> Self {
        Self {
            next_tab_id: 1,
            tabs: Vec::new(),
            active_tab_id: String::new(),
            preserved_session_tabs: Vec::new(),
            session_restore_depth: 0,
            window_label: "main".to_owned(),
            now_ms: 0.0,
            sessions: HashMap::new(),
            ends_when_quiet: HashSet::new(),
            agent_sessions: HashMap::new(),
            waiting_chats: HashSet::new(),
            blank_document_page: None,
        }
    }

    pub fn with_window_label(label: &str) -> Self {
        let mut registry = Self::new();
        registry.window_label = label.to_owned();
        registry
    }

    pub fn set_window_label(&mut self, label: &str) {
        self.window_label = label.to_owned();
    }

    fn generate_tab_id(&mut self) -> String {
        let id = format!("tab-{}", self.next_tab_id);
        self.next_tab_id += 1;
        id
    }

    /// A Home or New file tab that is not in the list yet (`detachedTab`).
    pub fn detached_tab(&mut self, kind: TabKind) -> Tab {
        let id = self.generate_tab_id();
        Tab::new(id, kind)
    }

    pub fn tabs(&self) -> &[Tab] {
        &self.tabs
    }

    pub fn active_tab_id(&self) -> &str {
        &self.active_tab_id
    }

    pub fn active_tab(&self) -> Option<&Tab> {
        self.tabs.iter().find(|tab| tab.id == self.active_tab_id)
    }

    pub fn active_tab_mut(&mut self) -> Option<&mut Tab> {
        let id = self.active_tab_id.clone();
        self.tabs.iter_mut().find(|tab| tab.id == id)
    }

    pub fn get_tab(&self, tab_id: &str) -> Option<&Tab> {
        self.tabs.iter().find(|tab| tab.id == tab_id)
    }

    pub fn get_tab_mut(&mut self, tab_id: &str) -> Option<&mut Tab> {
        self.tabs.iter_mut().find(|tab| tab.id == tab_id)
    }

    pub fn tab_count(&self) -> usize {
        self.tabs.len()
    }

    pub fn tabs_snapshot(&self) -> Vec<Tab> {
        self.tabs.clone()
    }

    /// The editor session reports a tab's pages and current page.
    pub fn set_tab_pages(&mut self, tab_id: &str, pages: Vec<PageRef>, current_page_id: &str) {
        if let Some(tab) = self.get_tab_mut(tab_id) {
            tab.pages = pages;
            tab.current_page_id = current_page_id.to_owned();
        }
    }

    pub fn shows_document(&self) -> bool {
        self.active_tab().is_some_and(Tab::is_document)
    }

    /// Replaces the tab list (`replaceTabs`).
    pub fn replace_tabs(&mut self, next: Vec<Tab>) {
        self.tabs = next;
    }

    fn activate(&mut self, tab_id: &str) {
        self.active_tab_id = tab_id.to_owned();
    }

    /// `createTab`: a new empty document tab.
    pub fn create_tab(&mut self, active: bool) -> String {
        let id = self.generate_tab_id();
        let tab = Tab::new(id.clone(), TabKind::Document);
        self.tabs.push(tab);
        if active {
            self.activate(&id);
        }
        id
    }

    /// `createDocumentTab`: opens a document of `kind`; picked in a New file tab it takes that
    /// tab's place.
    pub fn create_document_tab(&mut self, kind: &str) -> String {
        let picker = self
            .active_tab()
            .filter(|tab| tab.is_new_file())
            .map(|tab| tab.id.clone());
        let id = self.generate_tab_id();
        let mut tab = Tab::new(id.clone(), TabKind::Document);
        tab.document_kind = kind.to_owned();
        self.tabs.push(tab);
        self.activate(&id);
        if let Some(picker_id) = picker {
            let mut rest: Vec<Tab> = self.tabs.drain(..).filter(|entry| entry.id != id).collect();
            let mut moved = Tab::new(id.clone(), TabKind::Document);
            moved.document_kind = kind.to_owned();
            if let Some(at) = rest.iter().position(|entry| entry.id == picker_id) {
                rest[at] = moved;
            } else {
                rest.push(moved);
            }
            self.tabs = rest;
        }
        id
    }

    /// `openNewFileTab`.
    pub fn open_new_file_tab(&mut self) -> String {
        let id = self.generate_tab_id();
        let tab = Tab::new(id.clone(), TabKind::NewFile);
        self.tabs.push(tab);
        self.activate(&id);
        id
    }

    /// `createHomeTab`: Home is pinned first, made once, never closes.
    pub fn create_home_tab(&mut self) -> String {
        if let Some(existing) = self.tabs.iter().find(|tab| tab.is_home()) {
            let id = existing.id.clone();
            self.activate(&id);
            return id;
        }
        let id = self.generate_tab_id();
        let tab = Tab::new(id.clone(), TabKind::Home);
        self.tabs.insert(0, tab);
        self.activate(&id);
        id
    }

    pub fn show_new_tab(&mut self) {
        self.create_home_tab();
    }

    /// Pins Home first when it is missing, leaving the active tab where it is (`ensureHomeTab`).
    pub fn ensure_home_tab(&mut self) {
        let pinned = match with_home_pinned_tabs(&self.tabs, || {
            let id = format!("tab-{}", self.next_tab_id);
            Tab::new(id, TabKind::Home)
        }) {
            Some(next) => next,
            None => return,
        };
        if pinned.iter().any(|(_, created)| *created) {
            self.next_tab_id += 1;
        }
        self.tabs = pinned.into_iter().map(|(tab, _)| tab).collect();
    }

    /// `switchTab`.
    pub fn switch_tab(&mut self, tab_id: &str) -> bool {
        if !self.tabs.iter().any(|tab| tab.id == tab_id) {
            return false;
        }
        self.activate(tab_id);
        true
    }

    /// `switchAdjacentTab`: wrapping around the ends; Home counts.
    pub fn switch_adjacent_tab(&mut self, step: i32) {
        let len = self.tabs.len();
        if len < 2 {
            return;
        }
        let index = self
            .tabs
            .iter()
            .position(|tab| tab.id == self.active_tab_id)
            .unwrap_or(0);
        let len_i = i64::try_from(len).unwrap_or(i64::MAX);
        let at = i64::try_from(index).unwrap_or(0);
        let next = (at + i64::from(step) + len_i) % len_i;
        let next = usize::try_from(next).unwrap_or(0);
        let id = self.tabs[next].id.clone();
        self.activate(&id);
    }

    /// `removeTab` after the close choice is made. Home never closes. Returns whether the tab was
    /// removed.
    pub fn close_tab(&mut self, tab_id: &str) -> bool {
        let Some(idx) = self.tabs.iter().position(|tab| tab.id == tab_id) else {
            return false;
        };
        if self.tabs[idx].is_home() {
            return false;
        }
        let was_active = self.active_tab_id == tab_id;
        self.tabs.remove(idx);
        if self.tabs.is_empty() {
            self.create_home_tab();
            return true;
        }
        if was_active {
            let new_idx = idx.min(self.tabs.len() - 1);
            let id = self.tabs[new_idx].id.clone();
            self.activate(&id);
        }
        true
    }

    /// The tab strip (`allTabs`).
    pub fn all_tabs(&self) -> Vec<Value> {
        self.tabs
            .iter()
            .map(|tab| tab.all_tabs_json(tab.id == self.active_tab_id))
            .collect()
    }

    // -----------------------------------------------------------------------------------------
    // Saved session (`src/app/tabs/session.ts`, session persistence in `tabs/index.ts`)
    // -----------------------------------------------------------------------------------------

    pub fn with_session_restore<F>(&mut self, run: F) -> Vec<SessionTab>
    where
        F: FnOnce() -> Vec<SessionTab>,
    {
        self.session_restore_depth += 1;
        let failed = run();
        if !failed.is_empty() {
            self.preserved_session_tabs = failed.clone();
        }
        self.session_restore_depth -= 1;
        if self.session_restore_depth == 0 {
            self.persist_session_now();
        }
        failed
    }

    /// `persistSessionNow`: the open files and the active one for the next launch.
    pub fn persist_session_now(&mut self) -> SavedSession {
        if self.session_restore_depth > 0 {
            return self.saved_session();
        }
        let entries: Vec<(&str, &str, Option<&str>, Option<&str>)> = self
            .tabs
            .iter()
            .map(|tab| {
                (
                    tab.id.as_str(),
                    tab.kind.as_str(),
                    tab.path.as_deref(),
                    if tab.current_page_id.is_empty() {
                        None
                    } else {
                        Some(tab.current_page_id.as_str())
                    },
                )
            })
            .collect();
        crate::session::remember_session_tabs(
            &entries,
            &self.active_tab_id,
            &self.preserved_session_tabs,
        )
    }

    /// The tuple form `session_of_tabs` takes: (id, kind, path, current page id).
    pub fn session_entries(&self) -> Vec<(String, String, Option<String>, Option<String>)> {
        self.tabs
            .iter()
            .map(|tab| {
                (
                    tab.id.clone(),
                    tab.kind.as_str().to_owned(),
                    tab.path.clone(),
                    if tab.current_page_id.is_empty() {
                        None
                    } else {
                        Some(tab.current_page_id.clone())
                    },
                )
            })
            .collect()
    }

    pub fn saved_session(&self) -> SavedSession {
        let entries: Vec<(&str, &str, Option<&str>, Option<&str>)> = self
            .tabs
            .iter()
            .map(|tab| {
                (
                    tab.id.as_str(),
                    tab.kind.as_str(),
                    tab.path.as_deref(),
                    if tab.current_page_id.is_empty() {
                        None
                    } else {
                        Some(tab.current_page_id.as_str())
                    },
                )
            })
            .collect();
        session_of_tabs(&entries, &self.active_tab_id)
    }

    // -----------------------------------------------------------------------------------------
    // Per-session document memory (`src/app/automation/bridge/session-document.ts`)
    // -----------------------------------------------------------------------------------------

    pub fn now_ms(&self) -> f64 {
        self.now_ms
    }

    /// Advances the session clock; quiet-session documents expire after `MCP_AGENT_GONE_MS`.
    pub fn advance_time(&mut self, ms: f64) {
        self.now_ms += ms;
        let now = self.now_ms;
        let expires: Vec<String> = self
            .sessions
            .iter()
            .filter(|(id, entry)| {
                self.ends_when_quiet.contains(*id) && entry.expires_at.is_some_and(|at| at <= now)
            })
            .map(|(id, _)| id.clone())
            .collect();
        for id in expires {
            self.sessions.remove(&id);
        }
    }

    fn schedule_expiry(&mut self, session_id: &str) {
        let expires_at = if self.ends_when_quiet.contains(session_id) {
            Some(self.now_ms + MCP_AGENT_GONE_MS)
        } else {
            None
        };
        if let Some(entry) = self.sessions.get_mut(session_id) {
            entry.expires_at = expires_at;
        }
    }

    /// The session has no end signal, so its document is forgotten after a quiet period.
    pub fn expire_session_document_when_quiet(&mut self, session_id: &str) {
        self.ends_when_quiet.insert(session_id.to_owned());
        self.schedule_expiry(session_id);
    }

    /// `sessionDocument`: the document this session is editing, when still open.
    pub fn session_document(&mut self, session_id: &str) -> SessionDocumentState {
        let Some(entry) = self.sessions.get(session_id).cloned() else {
            return SessionDocumentState::None;
        };
        self.schedule_expiry(session_id);
        if entry.closed {
            return SessionDocumentState::Closed;
        }
        match self.get_tab(&entry.tab_id) {
            Some(tab) if tab.is_document() => SessionDocumentState::Open {
                tab_id: entry.tab_id,
                owns: entry.owns,
            },
            _ => {
                if let Some(current) = self.sessions.get_mut(session_id) {
                    current.closed = true;
                }
                SessionDocumentState::Closed
            }
        }
    }

    /// `rememberSessionDocument`: remember the document this session just edited.
    pub fn remember_session_document(&mut self, session_id: &str, tab_id: &str, owns: bool) {
        let kept = owns
            || self
                .sessions
                .get(session_id)
                .is_some_and(|current| !current.closed && current.tab_id == tab_id && current.owns);
        self.sessions.insert(
            session_id.to_owned(),
            SessionEntry {
                closed: false,
                tab_id: tab_id.to_owned(),
                owns: kept,
                expires_at: None,
            },
        );
        self.schedule_expiry(session_id);
    }

    /// `markSessionDocumentClosed`.
    pub fn mark_session_document_closed(&mut self, session_id: &str) {
        self.sessions.insert(
            session_id.to_owned(),
            SessionEntry {
                closed: true,
                tab_id: String::new(),
                owns: false,
                expires_at: None,
            },
        );
        self.schedule_expiry(session_id);
    }

    /// `forgetSessionDocument`.
    pub fn forget_session_document(&mut self, session_id: &str) {
        self.ends_when_quiet.remove(session_id);
        self.sessions.remove(session_id);
    }

    // -----------------------------------------------------------------------------------------
    // MCP agent-session binding (`src/app/automation/agents.ts`, `handlers.ts`)
    // -----------------------------------------------------------------------------------------

    /// The MCP server says an agent opened a session; an ACP chat waiting for it may go on.
    pub fn agent_session_opened(&mut self, session: &AgentSession) {
        if session.kind != "acp" {
            return;
        }
        if let Some(chat) = &session.chat {
            self.waiting_chats.remove(chat);
        }
        self.agent_sessions
            .insert(session.session.clone(), session.clone());
    }

    /// An app chat waits for its agent to open an MCP session.
    pub fn watch_chat_agent(&mut self, chat: &str) {
        self.waiting_chats.insert(chat.to_owned());
    }

    pub fn is_waiting_chat(&self, chat: &str) -> bool {
        self.waiting_chats.contains(chat)
    }

    /// The MCP server says a session ended: forget its agent and its document memory.
    pub fn end_agent_session(&mut self, session_id: &str) {
        self.agent_sessions.remove(session_id);
        self.forget_session_document(session_id);
    }

    pub fn agent_session(&self, session_id: &str) -> Option<&AgentSession> {
        self.agent_sessions.get(session_id)
    }

    /// `attachCaller` from `handlers.ts`: a missing agent is anonymous MCP and expires when quiet.
    pub fn attach_caller(args: &Value) -> (Value, Option<AgentSession>) {
        let mut raw = match args {
            Value::Object(map) => map.clone(),
            _ => Map::new(),
        };
        let caller = raw.get("agent").and_then(crate::agents::read_agent_session);
        if caller.is_none() {
            raw.insert(
                "agent".to_owned(),
                json!({"session": "anonymous", "kind": "mcp"}),
            );
        }
        let session = caller.clone().or_else(|| {
            Some(AgentSession {
                session: "anonymous".to_owned(),
                kind: "mcp".to_owned(),
                client: None,
                chat: None,
                call: None,
            })
        });
        (Value::Object(raw), session)
    }

    /// `callerOf`: session id and whether it is the CLI.
    pub fn caller_of(args: &Value) -> (Option<String>, bool) {
        let Some(session) = args
            .get("agent")
            .and_then(crate::agents::read_agent_session)
        else {
            return (None, false);
        };
        let cli = session.client.as_deref() == Some("CLI");
        (Some(session.session), cli)
    }

    pub fn attach_caller_value(&mut self, args: &Value) -> (Value, Option<AgentSession>) {
        let (value, session) = Self::attach_caller(args);
        if let Some(session) = &session {
            let quiet = session.session == "anonymous" || session.client.as_deref() == Some("CLI");
            if quiet {
                self.expire_session_document_when_quiet(&session.session);
            }
        }
        (value, session)
    }

    // -----------------------------------------------------------------------------------------
    // Automation targets (`src/app/automation/bridge/target.ts`)
    // -----------------------------------------------------------------------------------------

    /// `windowDocumentId`: a tab id that means the same inside and outside this window.
    pub fn window_document_id(&self, tab_id: &str) -> String {
        format!("{}:{tab_id}", self.window_label)
    }

    /// `localDocumentId`: the tab id an outside id names in this window, when it is ours.
    pub fn local_document_id(&self, id: &str) -> Option<String> {
        let Some(separator) = id.find(':') else {
            return Some(id.to_owned());
        };
        if separator == 0 || separator == id.len() - 1 {
            return Some(id.to_owned());
        }
        let (window, tab_id) = (&id[..separator], &id[separator + 1..]);
        (window == self.window_label).then(|| tab_id.to_owned())
    }

    /// `listAutomationDocuments`.
    pub fn list_automation_documents(&self) -> Vec<Value> {
        self.tabs
            .iter()
            .filter(|tab| tab.is_document())
            .map(|tab| {
                let mut map = Map::new();
                map.insert(
                    "id".to_owned(),
                    Value::String(self.window_document_id(&tab.id)),
                );
                map.insert("name".to_owned(), Value::String(tab.name.clone()));
                if let Some(path) = &tab.path
                    && !path.is_empty()
                {
                    map.insert("path".to_owned(), Value::String(path.clone()));
                }
                map.insert(
                    "active".to_owned(),
                    Value::Bool(tab.id == self.active_tab_id),
                );
                map.insert(
                    "current_page_id".to_owned(),
                    Value::String(tab.current_page_id.clone()),
                );
                map.insert(
                    "current_page_name".to_owned(),
                    Value::String(tab.current_page_name().to_owned()),
                );
                let pages = tab
                    .pages
                    .iter()
                    .map(|page| json!({"id": page.id, "name": page.name}))
                    .collect();
                map.insert("pages".to_owned(), Value::Array(pages));
                Value::Object(map)
            })
            .collect()
    }

    /// `resolveAutomationTarget`.
    pub fn resolve_automation_target(
        &mut self,
        document_id: Option<&str>,
        page_id: Option<&str>,
        options: &ResolveOptions,
    ) -> Result<ResolvedTarget, String> {
        let requested_document_id = document_id.filter(|id| !id.is_empty());
        let local_id = match requested_document_id {
            Some(id) => match self.local_document_id(id) {
                Some(local) => Some(local),
                None => {
                    return Err(format!("Document \"{id}\" is not open in this window"));
                }
            },
            None => None,
        };
        let front_tab = options
            .front_tab_id
            .clone()
            .or_else(|| self.active_tab().map(|tab| tab.id.clone()));
        let (tab_id, opened) = if options.selection_only {
            let front = front_tab.clone();
            if let Some(local) = &local_id
                && front.as_deref() != Some(local.as_str())
            {
                let requested = requested_document_id.unwrap_or_default();
                return Err(format!(
                    "Document \"{requested}\" is outside the selection {APP_NAME} shares; omit document_id"
                ));
            }
            (front, false)
        } else if let Some(local) = local_id.clone() {
            let Some(tab) = self.get_tab(&local).cloned() else {
                let requested = requested_document_id.unwrap_or_default();
                return Err(format!("Document \"{requested}\" not found"));
            };
            if (options.edit || options.document_command.is_some()) && !tab.is_document() {
                return Err(format!(
                    "\"{}\" is not a document an agent can change. Open a document first.",
                    tab.name
                ));
            }
            (Some(tab.id), false)
        } else {
            self.untargeted_tab(options, front_tab.clone())?
        };
        let Some(tab_id) = tab_id else {
            return Err(match requested_document_id {
                Some(id) => format!("Document \"{id}\" not found"),
                None => format!("No active {APP_NAME} document"),
            });
        };
        let tab = self
            .get_tab(&tab_id)
            .cloned()
            .ok_or_else(|| match requested_document_id {
                Some(id) => format!("Document \"{id}\" not found"),
                None => format!("No active {APP_NAME} document"),
            })?;
        let closes = options.document_command == Some(DocumentCommand::Close);
        if tab.preparation_progress.is_some() && !closes {
            return Err(still_loading(&tab.name));
        }
        let requested_page_id = page_id.filter(|id| !id.is_empty());
        if options.selection_only
            && let Some(requested) = requested_page_id
            && requested != tab.current_page_id
        {
            return Err(format!(
                "Page \"{requested}\" is outside the selection {APP_NAME} shares; omit page_id"
            ));
        }
        let resolved_page_id = requested_page_id
            .map(str::to_owned)
            .unwrap_or_else(|| tab.current_page_id.clone());
        // A document closes before its pages are read as well, and one that lost its last page
        // is where the next is made.
        let without_page = tab.is_document() && tab.pages.is_empty()
            || closes && tab.preparation_progress.is_some();
        if without_page && requested_page_id.is_none() {
            return Ok(ResolvedTarget {
                tab_id: tab.id,
                document_name: tab.name,
                path: tab.path,
                page_id: String::new(),
                page_name: String::new(),
                opened_for_call: opened,
            });
        }
        if tab.pages.is_empty() && !tab.is_document() {
            return Err(self.no_document(options.cli_facing));
        }
        let Some(page) = tab.pages.iter().find(|page| page.id == resolved_page_id) else {
            return Err(format!(
                "Page \"{resolved_page_id}\" not found in document \"{}\"",
                tab.id
            ));
        };
        Ok(ResolvedTarget {
            tab_id: tab.id.clone(),
            document_name: tab.name.clone(),
            path: tab.path.clone(),
            page_id: resolved_page_id,
            page_name: page.name.clone(),
            opened_for_call: opened,
        })
    }

    /// What a caller is told when it named no document and none is in front.
    fn no_document(&self, cli_facing: bool) -> String {
        if !self.tabs.iter().any(Tab::is_document) {
            return if cli_facing {
                "No document is open. Open or create one first with open_file or new_document."
            } else {
                "No document is open. Open or create one first with the document tool: action \"open\" or \"new\"."
            }
            .to_owned();
        }
        if cli_facing {
            "No document is in front. Call list_documents and pass a --document-id, or call new_document or open_file."
        } else {
            "No document is in front. Call list_documents and pass a document_id, or open or create one with the document tool."
        }
        .to_owned()
    }

    fn untargeted_tab(
        &mut self,
        options: &ResolveOptions,
        front: Option<String>,
    ) -> Result<(Option<String>, bool), String> {
        let id_name = if options.cli_facing {
            "--document-id"
        } else {
            "document_id"
        };
        let known = match &options.session_id {
            Some(session_id) => self.session_document(session_id),
            None => SessionDocumentState::None,
        };
        match known {
            SessionDocumentState::Closed => {
                return Err(format!(
                    "The document this session was editing was closed. Call list_documents and pass its {id_name}, or call new_document or open_file."
                ));
            }
            SessionDocumentState::Open { tab_id, owns } => {
                if options.document_command == Some(DocumentCommand::Close) && !owns {
                    return Err(format!(
                        "This session did not open that document. Pass its {id_name} to close it."
                    ));
                }
                return Ok((Some(tab_id), false));
            }
            SessionDocumentState::None => {}
        }
        match options.document_command {
            Some(DocumentCommand::Close) => {
                return Err(format!(
                    "This session has no document to close. Pass a {id_name}, or edit one first."
                ));
            }
            Some(DocumentCommand::Save) => {
                if let Some(front_id) = &front
                    && self.get_tab(front_id).is_some_and(Tab::is_document)
                {
                    return Ok((front, false));
                }
                return Err(format!(
                    "This session has no document to save. Pass a {id_name}, or edit one first."
                ));
            }
            None => {}
        }
        if let Some(front_id) = &front
            && self.get_tab(front_id).is_some_and(|tab| !tab.is_document())
            && options.edit
        {
            if options.names_node {
                return Err("That layer is not in a document this session has open.".to_owned());
            }
            let Some(make_page) = self.blank_document_page else {
                return Err(self.no_document(options.cli_facing));
            };
            let id = self.create_tab(false);
            let page = make_page(&id);
            if let Some(tab) = self.get_tab_mut(&id) {
                tab.current_page_id = page.id.clone();
                tab.pages.push(page);
            }
            return Ok((Some(id), true));
        }
        Ok((front, false))
    }

    /// `responseWithTarget`: adds the target to a reply body for a document tab.
    pub fn response_with_target(&self, body: Value, target: &ResolvedTarget) -> Value {
        let is_document = self.get_tab(&target.tab_id).is_some_and(Tab::is_document);
        let mut body_object = match body {
            Value::Object(map) => map,
            other => {
                let mut map = Map::new();
                map.insert("ok".into(), Value::Bool(true));
                map.insert("result".into(), other);
                map
            }
        };
        if is_document {
            let mut target_map = Map::new();
            target_map.insert(
                "documentId".into(),
                Value::String(self.window_document_id(&target.tab_id)),
            );
            target_map.insert(
                "documentName".into(),
                Value::String(target.document_name.clone()),
            );
            if let Some(path) = &target.path
                && !path.is_empty()
            {
                target_map.insert("path".into(), Value::String(path.clone()));
            }
            target_map.insert("pageId".into(), Value::String(target.page_id.clone()));
            target_map.insert("pageName".into(), Value::String(target.page_name.clone()));
            body_object.insert("target".into(), Value::Object(target_map));
        }
        Value::Object(body_object)
    }

    /// `targetToResult` shape for the host's normalized session target.
    pub fn target_json(&self, target: &ResolvedTarget) -> Value {
        let mut map = Map::new();
        map.insert(
            "documentId".into(),
            Value::String(self.window_document_id(&target.tab_id)),
        );
        map.insert(
            "documentName".into(),
            Value::String(target.document_name.clone()),
        );
        if let Some(path) = &target.path
            && !path.is_empty()
        {
            map.insert("path".into(), Value::String(path.clone()));
        }
        map.insert("pageId".into(), Value::String(target.page_id.clone()));
        map.insert("pageName".into(), Value::String(target.page_name.clone()));
        Value::Object(map)
    }

    /// `stripAutomationTargetArgs`.
    pub fn strip_automation_target_args(args: &Map<String, Value>) -> Map<String, Value> {
        let mut out = args.clone();
        out.remove("document_id");
        out.remove("page_id");
        out
    }

    /// The diff-face comparison the TS `handlers.ts` uses: which commands edit a document.
    pub fn document_action(command: &str) -> Option<DocumentCommand> {
        match command {
            "close_file" => Some(DocumentCommand::Close),
            "save_file" => Some(DocumentCommand::Save),
            _ => None,
        }
    }
}

/// `withHomePinned` returning `None` when the list already has Home first, and `(tab, created)`
/// flags so the caller can allocate a tab id only when a Home is added.
fn with_home_pinned_tabs(
    tabs: &[Tab],
    create_home: impl FnOnce() -> Tab,
) -> Option<Vec<(Tab, bool)>> {
    if tabs.first().is_some_and(Tab::is_home) {
        return None;
    }
    if let Some(at) = tabs.iter().position(Tab::is_home) {
        let mut pinned = Vec::with_capacity(tabs.len());
        pinned.push((tabs[at].clone(), false));
        pinned.extend(
            tabs.iter()
                .enumerate()
                .filter(|(index, _)| *index != at)
                .map(|(_, tab)| (tab.clone(), false)),
        );
        return Some(pinned);
    }
    let mut pinned = Vec::with_capacity(tabs.len() + 1);
    pinned.push((create_home(), true));
    pinned.extend(tabs.iter().cloned().map(|tab| (tab, false)));
    Some(pinned)
}

/// `withHomePinned` over cloning tabs: Home first, reusing an existing Home or adding `create_home`.
pub fn with_home_pinned_tabs_clone(
    tabs: Vec<(String, bool)>,
    create_home: impl FnOnce() -> (String, bool),
) -> Vec<(String, bool)> {
    if tabs.first().is_some_and(|(_, is_home)| *is_home) {
        return tabs;
    }
    if let Some(at) = tabs.iter().position(|(_, is_home)| *is_home) {
        let mut pinned = Vec::with_capacity(tabs.len());
        let home = tabs[at].clone();
        pinned.push(home);
        pinned.extend(
            tabs.into_iter()
                .enumerate()
                .filter_map(|(index, tab)| (index != at).then_some(tab)),
        );
        return pinned;
    }
    let mut pinned = Vec::with_capacity(tabs.len() + 1);
    pinned.push(create_home());
    pinned.extend(tabs);
    pinned
}

/// `documentTabForUntargetedEdit`: a new document for an untargeted edit, left behind the active tab.
pub fn new_tab_for_untargeted_edit(registry: &mut DocumentRegistry) -> String {
    registry.create_tab(false)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn creates_home_pinned_and_switches() {
        let mut registry = DocumentRegistry::new();
        let home = registry.create_home_tab();
        assert_eq!(home, "tab-1");
        let new_file = registry.open_new_file_tab();
        assert_eq!(registry.active_tab_id(), new_file);
        let doc = registry.create_tab(false);
        assert_eq!(registry.active_tab_id(), new_file);
        assert!(registry.switch_tab(&doc));
        assert!(!registry.switch_tab("missing"));
        registry.switch_adjacent_tab(1);
        assert_eq!(registry.active_tab_id(), home);
        assert_eq!(registry.tab_count(), 3);
        assert!(!registry.shows_document());
    }

    #[test]
    fn new_file_picker_takes_the_document_place() {
        let mut registry = DocumentRegistry::new();
        registry.create_home_tab();
        let picker = registry.open_new_file_tab();
        let doc = registry.create_document_tab("board");
        let ids: Vec<&str> = registry.tabs().iter().map(|tab| tab.id.as_str()).collect();
        assert_eq!(ids, vec!["tab-1", doc.as_str()]);
        assert!(!ids.contains(&picker.as_str()));
        assert_eq!(registry.active_tab_id(), doc);
        assert_eq!(
            registry.get_tab(&doc).map(|tab| tab.document_kind.as_str()),
            Some("board")
        );
    }

    #[test]
    fn closes_and_activates_neighbour_or_home() {
        let mut registry = DocumentRegistry::new();
        let home = registry.create_home_tab();
        let first = registry.create_tab(true);
        let second = registry.create_tab(true);
        assert!(registry.close_tab(&second));
        assert_eq!(registry.active_tab_id(), first);
        assert!(!registry.close_tab(&home));
        assert!(registry.close_tab(&first));
        assert_eq!(registry.tabs().len(), 1);
        assert_eq!(registry.active_tab_id(), home);
    }

    #[test]
    fn session_memory_tracks_ownership_and_expires() {
        let mut registry = DocumentRegistry::new();
        let home = registry.create_home_tab();
        let doc = registry.create_tab(true);
        assert_eq!(registry.session_document("s"), SessionDocumentState::None);
        registry.expire_session_document_when_quiet("s");
        registry.remember_session_document("s", &doc, true);
        assert_eq!(
            registry.session_document("s"),
            SessionDocumentState::Open {
                tab_id: doc.clone(),
                owns: true
            }
        );
        registry.remember_session_document("s", &doc, false);
        assert!(matches!(
            registry.session_document("s"),
            SessionDocumentState::Open { owns: true, .. }
        ));
        // `session_document` reschedules the quiet period on every read.
        registry.advance_time(MCP_AGENT_GONE_MS - 1.0);
        assert!(matches!(
            registry.session_document("s"),
            SessionDocumentState::Open { .. }
        ));
        registry.advance_time(MCP_AGENT_GONE_MS - 1.0);
        assert!(matches!(
            registry.session_document("s"),
            SessionDocumentState::Open { .. }
        ));
        registry.advance_time(MCP_AGENT_GONE_MS + 1.0);
        assert_eq!(registry.session_document("s"), SessionDocumentState::None);
        registry.remember_session_document("s", &doc, true);
        registry.close_tab(&doc);
        assert_eq!(registry.session_document("s"), SessionDocumentState::Closed);
        let _ = home;
    }

    #[test]
    fn targets_resolve_and_report_errors() {
        let mut registry = DocumentRegistry::new();
        let home = registry.create_home_tab();
        let doc = registry.create_tab(true);
        registry.get_tab_mut(&doc).unwrap_or_else(|| panic!("doc"));
        if let Some(tab) = registry.get_tab_mut(&doc) {
            tab.name = "Design".into();
            tab.path = Some("/a/Design.fig".into());
            tab.pages = vec![PageRef {
                id: "0:1".into(),
                name: "Page 1".into(),
            }];
            tab.current_page_id = "0:1".into();
        }
        let target = registry
            .resolve_automation_target(None, None, &ResolveOptions::default())
            .expect("target");
        assert_eq!(target.tab_id, doc);
        assert_eq!(target.page_name, "Page 1");
        let listed = registry.list_automation_documents();
        assert_eq!(listed[0]["id"], json!("main:".to_owned() + &doc));
        assert_eq!(listed[0]["path"], json!("/a/Design.fig"));
        let response =
            registry.response_with_target(json!({"ok": true, "result": {"closed": true}}), &target);
        assert_eq!(response["target"]["documentName"], json!("Design"));
        assert_eq!(
            registry.resolve_automation_target(
                Some("missing-doc"),
                None,
                &ResolveOptions::default()
            ),
            Err("Document \"missing-doc\" not found".to_owned())
        );
        assert_eq!(
            registry.resolve_automation_target(
                Some("other:tab-2"),
                None,
                &ResolveOptions::default()
            ),
            Err("Document \"other:tab-2\" is not open in this window".to_owned())
        );
        assert_eq!(
            registry.resolve_automation_target(
                None,
                None,
                &ResolveOptions {
                    document_command: Some(DocumentCommand::Close),
                    ..ResolveOptions::default()
                }
            ),
            Err(
                "This session has no document to close. Pass a document_id, or edit one first."
                    .into()
            )
        );
        let _ = home;
    }

    #[test]
    fn local_and_window_ids() {
        let registry = DocumentRegistry::new();
        assert_eq!(registry.window_document_id("tab-1"), "main:tab-1");
        assert_eq!(registry.local_document_id("tab-1"), Some("tab-1".into()));
        assert_eq!(
            registry.local_document_id("main:tab-1"),
            Some("tab-1".into())
        );
        assert_eq!(registry.local_document_id("other:tab-1"), None);
        assert_eq!(registry.local_document_id(":"), Some(":".into()));
    }
}
