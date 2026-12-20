//! Open documents, recent files, kept app settings and MCP agent-session bindings for the native
//! Pairdraw app (milestone 4, slice U1).
//!
//! Plain library crate (ADR-026): no Slint, no Skia, no bindings. The pure rules follow the TS app
//! at `003ed1ce49`; the pure pieces are proven by `diff` through `rust/app-documents-rs`, and the
//! rest by Rust tests. Saving and opening go through `desktop-services`, never a second write path.

pub mod agents;
pub mod files;
pub mod preferences;
pub mod recent;
pub mod registry;
pub mod session;

pub use agents::{AgentCaller, AgentSession, attach_caller, read_agent_session};
pub use preferences::{
    PreferencesState, default_app_preferences, parse_app_preferences, read_stored_app_preferences,
};
pub use recent::{
    RecentDocument, forget_recent_documents, forget_recent_file, matching_recent_files,
    read_stored_recent_documents, recent_local_file_paths, remember_recent_file,
    resolve_recent_files_limit, sort_recent_documents,
};
pub use registry::{
    CloseAction, DocumentRegistry, PageRef, ResolveOptions, ResolvedTarget, SessionDocument,
    SessionDocumentState, Tab, TabKind,
};
pub use session::{
    SavedSession, SessionTab, read_stored_session, remember_session_tabs, session_of_tabs,
    with_home_pinned,
};
