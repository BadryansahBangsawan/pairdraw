//! Shell wiring for U5 desktop services: autosave, recovery offer, quit confirmation,
//! outside-change detection and prompt, save-failure banner, window title, Settings › Storage
//! (credentials via `CredentialStore`/keychain), and Settings › MCP (client installer via U5M's
//! `pairdraw-mcp-install`).

use crate::shell::language::tr;
use std::collections::VecDeque;

use desktop_services::atomic_write::WriteDocumentErrorCode;
use desktop_services::autosave::SaveOutcome;
use desktop_services::close::{
    CloseChoice, CloseResult, DocumentState, QuitAction, ReviewUnsavedChoice, confirm_all_documents,
};
use desktop_services::credentials::{CredentialRef, CredentialStatus, CredentialStoreAvailability};
use desktop_services::recovery::{RecoveryEffect, RecoverySnapshotInput, RecoverySnapshotMeta};
use desktop_services::save::SaveFailure;
use desktop_services::watch::{
    AutosaveDiskCheck, DiskChangeAction, DiskChangeAnswer, DiskChangeChoice, DiskChangeQueue,
};
use pairdraw_mcp_install::{
    MCP_CLIENT_COMMAND, MCP_CLIENT_ENTRY, MCPClientChange, MCPClientChangeFailure, MCPClientState,
    MCPClientStatus, McpClientId, inspect_client_id, mcp_clients, set_client_entry_id,
};
use pairdraw_mcp_manifest::MCP_VERSION;
use pairdraw_mcp_manifest::policy::ToolPolicy;
use serde_json::{Map, Value};
use slint::{ModelRc, SharedString, VecModel};

use super::home::format_date_time;
use super::{Shell, ToastTone, copy_to_clipboard, text_or};
use crate::mcp::{
    DEFAULT_MCP_HTTP_PORT, DesktopMcpBridge, LocalMcpLaunchConfig, LocalMcpServer, McpRuntimeStatus,
};
use crate::services::{format_bytes, now_epoch_ms};
use crate::{McpClientRowData, McpToolRowData, RecoverySnapshotRowData};

pub const STORAGE_PREFERENCES_KEY: &str = "pairdraw:storage:preferences";
pub const STORAGE_PROVIDER_ID: &str = "s3-compatible";
pub const MCP_AUTH_KEY: &str = "pairdraw:mcp:authentication-enabled";
pub const MCP_SELECTION_ONLY_KEY: &str = "pairdraw:mcp:selection-only";
pub const MCP_ROOT_DIR_KEY: &str = "pairdraw:mcp:root-directory";
pub const MCP_DISABLED_TOOLS_KEY: &str = "pairdraw:mcp:disabled-tools";

const S3_CRED_ACCESS_KEY: &str = "access-key-id";
const S3_CRED_SECRET_KEY: &str = "secret-access-key";

fn fill(template: &str, name: &str, value: &str) -> String {
    template.replace(&format!("{{{name}}}"), value)
}

fn s3_ref(field: &str) -> CredentialRef {
    CredentialRef {
        integration_id: STORAGE_PROVIDER_ID.to_owned(),
        profile_id: "default".to_owned(),
        field: field.to_owned(),
    }
}

/// Active shell state for U5 desktop services.
#[derive(Default)]
pub struct DesktopServicesUi {
    /// Queued outside-change questions (`DiskChangeQueue`).
    pub disk_change_queue: DiskChangeQueue,
    /// Tab ids paired with each queued disk-change question id.
    pub disk_change_tabs: VecDeque<(u64, String)>,
    /// Current recovery snapshot list shown by `RecoveryDialog`.
    pub recovery_snapshots: Vec<RecoverySnapshotMeta>,
    /// Whether `RecoveryDialog` is open.
    pub recovery_open: bool,
    /// When `UnsavedDialog` is answering a quit request (`confirm_all_documents`).
    pub quit_pending: bool,
    /// Multiple-document review prompt is showing (`ReviewUnsavedChoice`).
    pub unsaved_multiple: bool,
    /// Dirty tab ids remaining to ask during a multi-document quit review.
    pub quit_review_queue: VecDeque<String>,
    /// Dirty tab ids the user chose to discard during quit.
    pub quit_discarded: Vec<String>,
    /// The documents that were open when this window was asked (`confirmAllDocuments`).
    quit_documents: Vec<String>,
    /// The answer closes this window.
    pub(super) closing_window: bool,
    /// The answer goes to the app's pending quit.
    pub(super) quitting: bool,
    /// Settings › Storage panel state.
    pub storage: StorageSettingsState,
    /// Settings › MCP panel state.
    pub mcp: McpSettingsState,
}

#[derive(Default)]
pub struct StorageSettingsState {
    pub editing: bool,
    pub endpoint: String,
    pub bucket: String,
    pub region: String,
    pub access_key_draft: String,
    pub secret_key_draft: String,
    pub access_key_status: Option<CredentialStatus>,
    pub secret_key_status: Option<CredentialStatus>,
    pub cleared_access_key: bool,
    pub cleared_secret_key: bool,
    pub store_availability: Option<CredentialStoreAvailability>,
    pub busy: bool,
    pub testing: bool,
    /// `(ok, message)` for the last Test connection attempt.
    pub test_result: Option<(bool, String)>,
    pub error: String,
    pub save_feedback: String,
    pub endpoint_error: String,
    pub bucket_error: String,
    pub access_key_error: String,
    pub secret_key_error: String,
}

impl StorageSettingsState {
    pub fn configured(&self) -> bool {
        !self.endpoint.trim().is_empty()
            && !self.bucket.trim().is_empty()
            && self.access_key_status == Some(CredentialStatus::Configured)
            && self.secret_key_status == Some(CredentialStatus::Configured)
    }

    pub fn access_key_effective_status(&self) -> CredentialStatus {
        if self.cleared_access_key {
            CredentialStatus::Missing
        } else {
            self.access_key_status.unwrap_or(CredentialStatus::Missing)
        }
    }

    pub fn secret_key_effective_status(&self) -> CredentialStatus {
        if self.cleared_secret_key {
            CredentialStatus::Missing
        } else {
            self.secret_key_status.unwrap_or(CredentialStatus::Missing)
        }
    }
}

type McpIncomingQueue = std::sync::Arc<
    std::sync::Mutex<
        VecDeque<(
            pairdraw_mcp_server::ToolCallRequest,
            tokio::sync::oneshot::Sender<pairdraw_mcp_server::ToolCallReply>,
        )>,
    >,
>;

pub struct McpSettingsState {
    pub loading: bool,
    pub pending: Option<McpClientId>,
    pub statuses: Vec<MCPClientStatus>,
    /// `(tone_error, heading, description)`.
    pub alert: Option<(bool, String, String)>,
    pub generation: u64,
    pub install_command: String,
    pub status: McpRuntimeStatus,
    pub version: String,
    pub endpoint: String,
    pub endpoint_copied: bool,
    endpoint_copy_timer: Option<slint::Timer>,
    pub restarting: bool,
    /// `(heading, description, detail)`.
    pub failure: Option<(String, String, String)>,
    pub failure_details_open: bool,
    pub failure_copied: bool,
    failure_copy_timer: Option<slint::Timer>,
    pub auth_enabled: bool,
    pub selection_only: bool,
    pub root_directory: String,
    pub disabled_tools: Vec<String>,
    pub tool_access_open: bool,
    pub tool_search: String,
    /// `0` = All, `1` = Enabled, `2` = Disabled.
    pub tool_filter: i32,
    pub read_expanded: bool,
    pub write_expanded: bool,
    pub server: Option<LocalMcpServer>,
    pub bridge: DesktopMcpBridge,
    pub port_override: Option<u16>,
    pub socket_override: Option<std::path::PathBuf>,
    pub discovery_override: Option<std::path::PathBuf>,
    pub with_tcp: bool,
    incoming_queue: Option<McpIncomingQueue>,
    refresh_rx: Option<(u64, std::sync::mpsc::Receiver<Vec<MCPClientStatus>>)>,
    toggle_rx: Option<
        std::sync::mpsc::Receiver<(McpClientId, &'static str, MCPClientChange, MCPClientStatus)>,
    >,
    poll_timer: Option<slint::Timer>,
}

impl Default for McpSettingsState {
    fn default() -> Self {
        Self {
            loading: false,
            pending: None,
            statuses: Vec::new(),
            alert: None,
            generation: 0,
            install_command: String::new(),
            status: McpRuntimeStatus::Idle,
            version: String::new(),
            endpoint: format!("http://127.0.0.1:{DEFAULT_MCP_HTTP_PORT}/mcp"),
            endpoint_copied: false,
            endpoint_copy_timer: None,
            restarting: false,
            failure: None,
            failure_details_open: false,
            failure_copied: false,
            failure_copy_timer: None,
            auth_enabled: true,
            selection_only: false,
            root_directory: String::new(),
            disabled_tools: Vec::new(),
            tool_access_open: false,
            tool_search: String::new(),
            tool_filter: 0,
            read_expanded: true,
            write_expanded: true,
            server: None,
            bridge: DesktopMcpBridge::default(),
            port_override: None,
            socket_override: None,
            discovery_override: None,
            with_tcp: true,
            incoming_queue: None,
            refresh_rx: None,
            toggle_rx: None,
            poll_timer: None,
        }
    }
}

pub fn describe_save_failure(document_name: &str, failure: &SaveFailure) -> (String, String) {
    let name = if document_name.is_empty() {
        "Untitled"
    } else {
        document_name
    };
    match failure.code {
        Some(WriteDocumentErrorCode::Locked) => (
            fill(
                &text_or(
                    "notifications",
                    "saveFailedLocked",
                    "“{name}” is locked and can’t be saved in place. Use Save As… to save a copy somewhere else.",
                ),
                "name",
                name,
            ),
            failure.error.clone(),
        ),
        Some(WriteDocumentErrorCode::ReadOnly) => (
            fill(
                &text_or(
                    "notifications",
                    "saveFailedReadOnly",
                    "“{name}” is read-only, so it was left unchanged. Use Save As… to save a copy somewhere else.",
                ),
                "name",
                name,
            ),
            failure.error.clone(),
        ),
        Some(WriteDocumentErrorCode::DiskFull) => (
            fill(
                &text_or(
                    "notifications",
                    "saveFailedDiskFull",
                    "Couldn’t save “{name}” because the disk is full. Free up space or use Save As… to save to another drive.",
                ),
                "name",
                name,
            ),
            failure.error.clone(),
        ),
        Some(WriteDocumentErrorCode::VolumeMissing) => (
            fill(
                &text_or(
                    "notifications",
                    "saveFailedVolumeMissing",
                    "Couldn’t save “{name}” because its folder or volume is no longer available. Reconnect it or use Save As… to save somewhere else.",
                ),
                "name",
                name,
            ),
            failure.error.clone(),
        ),
        Some(WriteDocumentErrorCode::PermissionDenied) => (
            fill(
                &text_or(
                    "notifications",
                    "saveFailedPermissionDenied",
                    "Couldn’t save “{name}” because you don’t have permission to write to its folder. Use Save As… to save somewhere else.",
                ),
                "name",
                name,
            ),
            failure.error.clone(),
        ),
        _ => (
            fill(
                &text_or(
                    "notifications",
                    "saveFailed",
                    "Couldn’t save “{name}”: {error}",
                ),
                "name",
                name,
            )
            .replace("{error}", &failure.error),
            String::new(),
        ),
    }
}

fn mcp_client_note(status: &MCPClientStatus) -> String {
    if status.state == MCPClientState::Unreadable {
        return text_or(
            "automation",
            "mcpClientUnreadable",
            "The file cannot be read",
        );
    }
    if !status.installed {
        return text_or(
            "automation",
            "mcpClientNotInstalled",
            "Not found on this computer",
        );
    }
    match status.state {
        MCPClientState::Entry(pairdraw_mcp_install::MCPClientEntryState::Absent)
        | MCPClientState::Entry(pairdraw_mcp_install::MCPClientEntryState::Added) => String::new(),
        MCPClientState::Entry(pairdraw_mcp_install::MCPClientEntryState::Custom) => text_or(
            "automation",
            "mcpClientCustom",
            "Added with a different command",
        ),
        MCPClientState::Entry(pairdraw_mcp_install::MCPClientEntryState::Manual) => text_or(
            "automation",
            "mcpClientManual",
            "Added by hand; edit the file to change it",
        ),
        MCPClientState::Entry(pairdraw_mcp_install::MCPClientEntryState::Invalid) => text_or(
            "automation",
            "mcpClientInvalid",
            "The file has errors; fix it to change this here",
        ),
        MCPClientState::Unreadable => text_or(
            "automation",
            "mcpClientUnreadable",
            "The file cannot be read",
        ),
    }
}

fn mcp_client_is_on(status: &MCPClientStatus) -> bool {
    matches!(
        status.state,
        MCPClientState::Entry(
            pairdraw_mcp_install::MCPClientEntryState::Added
                | pairdraw_mcp_install::MCPClientEntryState::Custom
                | pairdraw_mcp_install::MCPClientEntryState::Manual
        )
    )
}

fn mcp_client_is_locked(status: &MCPClientStatus, pending: Option<McpClientId>) -> bool {
    pending.is_some()
        || !status.installed
        || matches!(
            status.state,
            MCPClientState::Entry(
                pairdraw_mcp_install::MCPClientEntryState::Manual
                    | pairdraw_mcp_install::MCPClientEntryState::Invalid
            ) | MCPClientState::Unreadable
        )
}

fn mcp_failure_text(reason: MCPClientChangeFailure) -> String {
    match reason.as_str() {
        "changed" => text_or(
            "automation",
            "mcpClientFailedChanged",
            "The file changed while it was being edited. Try again.",
        ),
        "invalid" => text_or(
            "automation",
            "mcpClientFailedInvalid",
            "The file has errors, so it was left unchanged. Fix it, then try again.",
        ),
        "manual" => text_or(
            "automation",
            "mcpClientFailedManual",
            "This entry was added by hand; edit the file to change it.",
        ),
        "too-large" => text_or(
            "automation",
            "mcpClientFailedTooLarge",
            "The file is too large to edit here.",
        ),
        "not-installed" => text_or(
            "automation",
            "mcpClientNotInstalled",
            "Not found on this computer",
        ),
        "unreadable" => text_or(
            "automation",
            "mcpClientUnreadable",
            "The file cannot be read",
        ),
        _ => text_or(
            "automation",
            "mcpClientFailedWrite",
            "The file could not be written and was left unchanged.",
        ),
    }
}

fn mcp_change_alert(name: &str, change: &MCPClientChange) -> (bool, String, String) {
    match change {
        MCPClientChange::Failed { reason, .. } => (
            true,
            fill(
                &text_or("automation", "mcpClientFailed", "Could not change {client}"),
                "client",
                name,
            ),
            mcp_failure_text(*reason),
        ),
        MCPClientChange::Saved {
            enabled, backup, ..
        } => {
            let restart = fill(
                &text_or(
                    "automation",
                    "mcpClientRestartHint",
                    "Restart {client}, or reload its servers, to apply the change.",
                ),
                "client",
                name,
            );
            let description = match backup {
                Some(path) => format!(
                    "{restart} {}",
                    fill(
                        &text_or(
                            "automation",
                            "mcpClientBackup",
                            "The original file is kept as {path}.",
                        ),
                        "path",
                        path,
                    )
                ),
                None => restart,
            };
            let heading = if *enabled {
                fill(
                    &text_or("automation", "mcpClientAdded", "Added to {client}"),
                    "client",
                    name,
                )
            } else {
                fill(
                    &text_or("automation", "mcpClientRemoved", "Removed from {client}"),
                    "client",
                    name,
                )
            };
            (false, heading, description)
        }
    }
}

thread_local! {
    static MCP_UI_SHELL: std::cell::RefCell<Option<std::rc::Weak<std::cell::RefCell<Shell>>>> =
        const { std::cell::RefCell::new(None) };
}

fn mcp_owner() -> Option<std::rc::Rc<std::cell::RefCell<Shell>>> {
    MCP_UI_SHELL.with(|cell| cell.borrow().as_ref().and_then(std::rc::Weak::upgrade))
}

/// Stops the app's MCP server, whichever window runs it: the app is ending.
pub fn stop_mcp_server() {
    if let Some(owner) = mcp_owner() {
        owner.borrow_mut().stop_local_mcp_server();
    }
}

/// The app's one MCP server as it moves from the window that ran it to another.
pub(super) struct McpServerState {
    server: Option<LocalMcpServer>,
    queue: Option<McpIncomingQueue>,
    status: McpRuntimeStatus,
    version: String,
    endpoint: String,
    failure: Option<(String, String, String)>,
    port_override: Option<u16>,
    socket_override: Option<std::path::PathBuf>,
    discovery_override: Option<std::path::PathBuf>,
    with_tcp: bool,
}

fn drain_mcp_ui_requests() {
    let Some(owner) = mcp_owner() else {
        return;
    };
    loop {
        let next = {
            let shell = owner.borrow();
            let Some(queue) = shell.services_ui.mcp.incoming_queue.as_ref() else {
                return;
            };
            queue.lock().ok().and_then(|mut q| q.pop_front())
        };
        let Some((req, reply_tx)) = next else {
            return;
        };
        // The window in front answers for its own documents; without windows nobody does.
        let shell_rc = match super::windows::automation_target() {
            Some(window) => window.shell,
            None if !super::windows::available() => std::rc::Rc::clone(&owner),
            None => {
                let _ = reply_tx.send(pairdraw_mcp_server::ToolCallReply::err(
                    pairdraw_mcp_server::DISCONNECTED_MESSAGE,
                ));
                continue;
            }
        };
        let reply = {
            let mut shell = shell_rc.borrow_mut();
            let mut bridge = std::mem::take(&mut shell.services_ui.mcp.bridge);
            let reply = bridge.handle_request(&mut shell, req);
            shell.services_ui.mcp.bridge = bridge;
            reply
        };
        let _ = reply_tx.send(reply);
    }
}

impl Shell {
    /// Updates the window title for the active tab (and dirty dot state in the tab bar).
    pub(super) fn refresh_window_title(&self) {
        let Some(window) = self.window() else { return };
        let workspace = self.workspace.borrow();
        let title = match workspace.registry.active_tab() {
            Some(tab) if tab.is_document() => {
                if tab.dirty {
                    format!("{} — Pairdraw *", tab.name)
                } else {
                    format!("{} — Pairdraw", tab.name)
                }
            }
            _ => "Pairdraw".to_owned(),
        };
        window.set_window_title(title.into());
    }

    /// Shows or hides the `EditorWorkspaceSaveFailure` banner for the active document.
    pub(super) fn refresh_save_failure_banner(&self) {
        let Some(window) = self.window() else { return };
        let failure = self.workspace.borrow().active_app().and_then(|app| {
            let app = app.borrow();
            let failure = app.services.save_failure.as_ref()?;
            Some(describe_save_failure(&app.document_name(), failure))
        });
        match failure {
            Some((heading, detail)) => {
                window.set_save_failure_heading(heading.into());
                window.set_save_failure_detail(detail.into());
                window.set_save_failure_visible(true);
            }
            None => {
                window.set_save_failure_visible(false);
                window.set_save_failure_heading(SharedString::default());
                window.set_save_failure_detail(SharedString::default());
            }
        }
    }

    /// `EditorWorkspaceSaveFailure.vue`: 0 = Save As…, 1 = View diagnostics.
    pub fn save_failure_action(&mut self, action: i32) {
        if action == 0 {
            let id = self.workspace.borrow().registry.active_tab_id().to_owned();
            self.save_tab(&id, true);
        } else {
            self.open_settings();
            self.settings_section_chosen("diagnostics");
        }
    }

    /// Quietly runs an autosave write for `tab_id` if the disk fingerprint allows it (R14/R15).
    fn run_autosave_for(&mut self, tab_id: &str, version: f64) {
        let Some(app) = self.workspace.borrow().app_of(tab_id) else {
            return;
        };
        let path_and_name = {
            let app = app.borrow();
            let path = app.path.clone();
            let name = app.document_name();
            (path, name)
        };
        let (Some(path), doc_name) = path_and_name else {
            app.borrow_mut()
                .services
                .autosave_finished(SaveOutcome::Skipped);
            return;
        };
        let disk_check = app.borrow().services.check_disk_before_autosave(&path);
        match disk_check {
            AutosaveDiskCheck::FailClosed => {
                app.borrow_mut()
                    .services
                    .autosave_finished(SaveOutcome::Skipped);
                return;
            }
            AutosaveDiskCheck::DiskChange => {
                app.borrow_mut()
                    .services
                    .autosave_finished(SaveOutcome::Skipped);
                let has_unsaved = app.borrow().has_unsaved_changes();
                let action = app.borrow_mut().services.inspect_outside_change(
                    &path,
                    has_unsaved,
                    &doc_name,
                    true,
                );
                self.apply_disk_change_action(tab_id, action);
                return;
            }
            AutosaveDiskCheck::Proceed => {}
        }
        let result = {
            let mut app = app.borrow_mut();
            let encoded = crate::encode_document_for_path(&mut app.document, &path);
            match encoded {
                Ok(bytes) => {
                    app.services.note_write_started();
                    match app.services.write_atomic(&path, &bytes) {
                        Ok(()) => {
                            app.mark_saved();
                            let revision = app.revision();
                            let effect = app.services.note_saved(&path, revision);
                            Ok((revision, effect))
                        }
                        Err(error) => {
                            app.services.note_save_failed(&error);
                            Err(SaveOutcome::Failed(
                                desktop_services::save::save_failure_from_structured(
                                    desktop_services::save::StructuredWriteError {
                                        code: error.code,
                                        message: error.message,
                                    },
                                ),
                            ))
                        }
                    }
                }
                Err(message) => {
                    app.services.note_encode_failed(&message);
                    Err(SaveOutcome::Failed(SaveFailure {
                        code: None,
                        error: message,
                    }))
                }
            }
        };
        match result {
            Ok((revision, effect)) => {
                app.borrow_mut()
                    .services
                    .autosave_finished(SaveOutcome::Saved {
                        latest_version: version.max(revision as f64),
                    });
                self.apply_recovery_effect(&app, effect);
            }
            Err(outcome) => {
                app.borrow_mut().services.autosave_finished(outcome);
            }
        }
        self.refresh_workspace();
    }

    pub(super) fn apply_recovery_effect(
        &mut self,
        app: &std::rc::Rc<std::cell::RefCell<crate::App>>,
        effect: RecoveryEffect,
    ) {
        match effect {
            RecoveryEffect::None => {}
            RecoveryEffect::RemoveCopy(copy_id) => {
                let _ = self.workspace.borrow_mut().recovery_store.remove(&copy_id);
            }
            RecoveryEffect::Build(_request) => {
                let bytes = app.borrow_mut().export_recovery_fig_bytes();
                let next = app
                    .borrow_mut()
                    .services
                    .recovery
                    .build_finished(bytes.is_ok());
                if let (Ok(fig_bytes), RecoveryEffect::Write(write_req)) = (bytes, next) {
                    let (id, document_name) = {
                        let a = app.borrow();
                        (a.services.recovery.id().to_owned(), a.document_name())
                    };
                    let ok = self
                        .workspace
                        .borrow_mut()
                        .recovery_store
                        .write(RecoverySnapshotInput {
                            id,
                            document_name,
                            fig_bytes,
                            source: write_req.source,
                        })
                        .is_ok();
                    let followup = app
                        .borrow_mut()
                        .services
                        .recovery
                        .write_finished(write_req.version, ok);
                    self.apply_recovery_effect(app, followup);
                }
            }
            RecoveryEffect::Write(write_req) => {
                let bytes = app.borrow_mut().export_recovery_fig_bytes();
                let (id, document_name) = {
                    let a = app.borrow();
                    (a.services.recovery.id().to_owned(), a.document_name())
                };
                let ok = bytes
                    .ok()
                    .and_then(|fig_bytes| {
                        self.workspace
                            .borrow_mut()
                            .recovery_store
                            .write(RecoverySnapshotInput {
                                id,
                                document_name,
                                fig_bytes,
                                source: write_req.source,
                            })
                            .ok()
                    })
                    .is_some();
                let followup = app
                    .borrow_mut()
                    .services
                    .recovery
                    .write_finished(write_req.version, ok);
                self.apply_recovery_effect(app, followup);
            }
        }
    }

    /// Periodic tick for autosave, recovery snapshots, and outside-change polling.
    pub fn tick_services(&mut self, wall_clock_ms: Option<i64>) {
        let tabs = self.workspace.borrow().document_tabs();
        let mut any_changed = false;
        for (tab_id, tab_name, app) in tabs {
            app.borrow_mut().sync_services();
            if let Some(now_ms) = wall_clock_ms {
                app.borrow_mut().services.sync_wall_clock(now_ms);
            }
            let clock_ms = app.borrow().services.clock_ms;
            let autosave_req = {
                let mut a = app.borrow_mut();
                if a.services.disk_change.is_pending() {
                    None
                } else {
                    a.services.autosave.tick(clock_ms)
                }
            };
            if let Some(req) = autosave_req {
                self.run_autosave_for(&tab_id, req.version);
                any_changed = true;
            }
            any_changed |= self.tick_draft(&app);
            let recovery_effect = app.borrow_mut().services.recovery.tick(clock_ms);
            if recovery_effect != RecoveryEffect::None {
                self.apply_recovery_effect(&app, recovery_effect);
            }
            self.poll_token_css(&app);
            // Drain OS file-watcher events from `notify` (no fingerprint polling).
            let outcomes = app.borrow_mut().services.drain_watch_events();
            for outcome in outcomes {
                match outcome {
                    desktop_services::watch::WatchOutcome::None => {}
                    desktop_services::watch::WatchOutcome::DiskChange => {
                        let unsaved = app.borrow().has_unsaved_changes();
                        let action = app
                            .borrow_mut()
                            .services
                            .disk_change
                            .on_disk_change(unsaved, &tab_name);
                        if action != DiskChangeAction::None {
                            self.apply_disk_change_action(&tab_id, action);
                            any_changed = true;
                        }
                    }
                    desktop_services::watch::WatchOutcome::Moved(new_path) => {
                        let previous = {
                            let mut app = app.borrow_mut();
                            app.name = None;
                            app.path.replace(new_path.clone())
                        };
                        let mut workspace = self.workspace.borrow_mut();
                        if let Some(previous) = previous {
                            workspace.forget_recent_file(&previous);
                        }
                        workspace.remember_recent(&new_path);
                        any_changed = true;
                    }
                    desktop_services::watch::WatchOutcome::Gone => {
                        // Save asks where from here on instead of making the old file again.
                        let previous = {
                            let mut app = app.borrow_mut();
                            app.name = Some(app.document_name());
                            app.path.take()
                        };
                        if let Some(previous) = previous {
                            self.workspace.borrow_mut().forget_recent_file(&previous);
                        }
                        let message = fill(
                            &text_or(
                                "notifications",
                                "fileMovedOrDeleted",
                                "“{name}” was moved, renamed, or deleted. The document stays open; Save As writes a new copy.",
                            ),
                            "name",
                            &tab_name,
                        );
                        self.toast(&message, ToastTone::Error);
                        any_changed = true;
                    }
                }
            }
        }
        if any_changed {
            self.refresh_workspace();
        } else {
            self.refresh_save_failure_banner();
        }
    }

    /// Advances every open document's injectable service clock by `delta_ms` (flows & tests).
    pub fn advance_services_clock(&mut self, delta_ms: u64) {
        let tabs = self.workspace.borrow().document_tabs();
        for (_, _, app) in tabs {
            // Sync any revision made at the current time before advancing the clock so the
            // trailing debounce starts when the edit happened, not after the wait.
            let mut app = app.borrow_mut();
            app.sync_services();
            app.services.advance_clock(delta_ms);
        }
        self.tick_services(None);
    }

    /// Flushes autosave for every open document (`window: blur`).
    pub fn window_blur(&mut self) {
        self.canvas_blur();
        self.flush_all_autosaves();
    }

    /// Flushes autosave for every open document (`window: hide`).
    pub fn window_hide(&mut self) {
        self.flush_all_autosaves();
    }

    /// Flushes every open document's autosave immediately (R16).
    pub fn flush_all_autosaves(&mut self) {
        let tabs = self.workspace.borrow().document_tabs();
        for (tab_id, _, app) in tabs {
            self.flush_autosave(&tab_id, &app);
        }
    }

    /// `flushAutosave`: writes an edit autosave still owes, such as one made just before a close.
    pub(super) fn flush_autosave(
        &mut self,
        tab_id: &str,
        app: &std::rc::Rc<std::cell::RefCell<crate::App>>,
    ) {
        app.borrow_mut().sync_services();
        let req = {
            let mut a = app.borrow_mut();
            if a.services.disk_change.is_pending() {
                None
            } else {
                a.services.autosave.flush()
            }
        };
        if let Some(req) = req {
            self.run_autosave_for(tab_id, req.version);
        }
    }

    /// Immediately writes a recovery copy for every dirty document (used by tests/kill flows).
    pub fn flush_all_recovery_now(&mut self) {
        let tabs = self.workspace.borrow().document_tabs();
        for (_, _, app) in tabs {
            app.borrow_mut().sync_services();
            let effect = app.borrow_mut().services.recovery.persist_now();
            self.apply_recovery_effect(&app, effect);
        }
    }

    /// Forces an outside-change inspection on `tab_id` (used by F17 `outside` step and tests).
    pub fn check_outside_change(&mut self, tab_id: &str, force_modify: bool) {
        let Some(app) = self.workspace.borrow().app_of(tab_id) else {
            return;
        };
        let (path, name, unsaved) = {
            let a = app.borrow();
            (a.path.clone(), a.document_name(), a.has_unsaved_changes())
        };
        let Some(path) = path else { return };
        let action =
            app.borrow_mut()
                .services
                .inspect_outside_change(&path, unsaved, &name, force_modify);
        self.apply_disk_change_action(tab_id, action);
    }

    fn apply_disk_change_action(&mut self, tab_id: &str, action: DiskChangeAction) {
        match action {
            DiskChangeAction::None => {}
            DiskChangeAction::Reload => {
                self.reload_tab_from_disk(tab_id);
            }
            DiskChangeAction::Ask { document_name } => {
                let id = self.services_ui.disk_change_queue.ask(&document_name);
                self.services_ui
                    .disk_change_tabs
                    .push_back((id, tab_id.to_owned()));
                self.refresh_disk_change_dialog();
            }
        }
    }

    fn reload_tab_from_disk(&mut self, tab_id: &str) {
        let Some(app) = self.workspace.borrow().app_of(tab_id) else {
            return;
        };
        crate::diagnostics_events::begin_preparation("document-reload");
        // The copy of the changes given up here goes with them.
        let copy_id = app.borrow().services.recovery.id().to_owned();
        let reloaded = app.borrow_mut().reload_from_disk();
        match reloaded {
            Ok(()) => {
                {
                    let mut workspace = self.workspace.borrow_mut();
                    let _ = workspace.recovery_store.remove(&copy_id);
                    let _ = app
                        .borrow_mut()
                        .services
                        .recovery
                        .set_enabled(workspace.recovery_enabled());
                }
                crate::diagnostics_events::document_reload_completed(self);
                self.refresh_workspace();
                (self.redraw)();
            }
            Err(error) => {
                crate::diagnostics_events::document_reload_failed(self, &error);
                self.toast(&error, ToastTone::Error);
            }
        }
    }

    pub(super) fn refresh_disk_change_dialog(&self) {
        let Some(window) = self.window() else { return };
        match self.services_ui.disk_change_queue.current() {
            Some((_id, name)) => {
                window.set_disk_change_heading(
                    fill(
                        &text_or("files", "fileChangedOnDisk", "“{name}” changed on disk"),
                        "name",
                        name,
                    )
                    .into(),
                );
                window.set_disk_change_open(true);
                window.invoke_focus_disk_change();
            }
            None => {
                window.set_disk_change_open(false);
                window.invoke_focus_canvas();
            }
        }
    }

    /// Whether the outside-change dialog is open (for tests).
    pub fn disk_change_open(&self) -> bool {
        self.services_ui.disk_change_queue.current().is_some()
    }

    /// `DiskChangeDialog.vue`: 0 = Reload, 1 = Ignore.
    pub fn disk_change_answer(&mut self, choice: i32) {
        let choice = if choice == 0 {
            DiskChangeChoice::Reload
        } else {
            DiskChangeChoice::Ignore
        };
        let Some((question_id, _)) = self.services_ui.disk_change_queue.answer(choice) else {
            return;
        };
        let tab_id = self
            .services_ui
            .disk_change_tabs
            .iter()
            .position(|(id, _)| *id == question_id)
            .and_then(|pos| self.services_ui.disk_change_tabs.remove(pos))
            .map(|(_, tab_id)| tab_id);
        self.refresh_disk_change_dialog();
        let app = tab_id
            .as_deref()
            .and_then(|id| self.workspace.borrow().app_of(id));
        if let (Some(tab_id), Some(app)) = (tab_id, app) {
            let path = app.borrow().path.clone();
            let answer = match path.as_deref() {
                Some(path) => app.borrow_mut().services.answer_disk_change(path, choice),
                None => DiskChangeAnswer::None,
            };
            if answer == DiskChangeAnswer::Reload {
                self.reload_tab_from_disk(&tab_id);
            }
        }
    }

    // -- recovery dialog ---------------------------------------------------------------------

    /// Lists unclaimed recovery copies at startup (`RecoveryDialog.vue` `onMounted`).
    pub fn check_startup_recovery(&mut self) {
        if !self.workspace.borrow().recovery_enabled() {
            return;
        }
        let snapshots = self
            .workspace
            .borrow_mut()
            .recovery_store
            .list_startup(now_epoch_ms() as f64);
        self.services_ui.recovery_snapshots = snapshots;
        self.services_ui.recovery_open = !self.services_ui.recovery_snapshots.is_empty();
        self.refresh_recovery_dialog();
    }

    pub fn recovery_dialog_open(&self) -> bool {
        self.services_ui.recovery_open
    }

    pub(super) fn refresh_recovery_dialog(&self) {
        let Some(window) = self.window() else { return };
        let rows: Vec<RecoverySnapshotRowData> = self
            .services_ui
            .recovery_snapshots
            .iter()
            .map(|snapshot| {
                let time = format_date_time(&snapshot.updated_at);
                let size =
                    super::dates::decimal(&format_bytes(snapshot.byte_length), &super::locale());
                let subtitle = if time.is_empty() {
                    size
                } else {
                    format!("{time} · {size}")
                };
                RecoverySnapshotRowData {
                    id: snapshot.id.as_str().into(),
                    name: snapshot.document_name.as_str().into(),
                    subtitle: subtitle.into(),
                }
            })
            .collect();
        window.set_recovery_snapshots(ModelRc::new(VecModel::from(rows)));
        window.set_recovery_open(self.services_ui.recovery_open);
        if self.services_ui.recovery_open {
            window.invoke_focus_recovery();
        }
    }

    pub fn recovery_restore(&mut self, id: &str) {
        let read = self.workspace.borrow_mut().recovery_store.read(id);
        match read {
            Ok(Some(snapshot)) => {
                self.leave_document();
                crate::diagnostics_events::begin_preparation("recovery-restore");
                let restored = self.workspace.borrow_mut().restore_recovery(
                    &snapshot.meta.id,
                    &snapshot.meta.document_name,
                    &snapshot.fig_bytes,
                );
                match restored {
                    // The document took the copy over: it stays until a draft or a file holds it.
                    Ok(_) => {
                        self.services_ui
                            .recovery_snapshots
                            .retain(|item| item.id != id);
                        if self.services_ui.recovery_snapshots.is_empty() {
                            self.services_ui.recovery_open = false;
                        }
                        crate::diagnostics_events::recovery_restore_completed(self);
                        self.refresh_recovery_dialog();
                        self.after_tab_change();
                    }
                    Err(error) => {
                        let msg = fill(
                            &text_or(
                                "notifications",
                                "operationFailed",
                                "Operation failed: {error}",
                            ),
                            "error",
                            &error,
                        );
                        self.toast(&msg, ToastTone::Error);
                        crate::diagnostics_events::recovery_restore_failed(self, &error);
                    }
                }
            }
            Ok(None) => {
                self.services_ui
                    .recovery_snapshots
                    .retain(|item| item.id != id);
                if self.services_ui.recovery_snapshots.is_empty() {
                    self.services_ui.recovery_open = false;
                }
                self.refresh_recovery_dialog();
                let msg = text_or(
                    "recovery",
                    "restoreFailed",
                    "Could not restore this document.",
                );
                self.toast(&msg, ToastTone::Error);
            }
            Err(error) => {
                let msg = fill(
                    &text_or(
                        "notifications",
                        "operationFailed",
                        "Operation failed: {error}",
                    ),
                    "error",
                    &error.to_string(),
                );
                self.toast(&msg, ToastTone::Error);
            }
        }
    }

    pub fn recovery_discard(&mut self, id: &str) {
        let _ = self.workspace.borrow_mut().recovery_store.remove(id);
        self.services_ui
            .recovery_snapshots
            .retain(|item| item.id != id);
        if self.services_ui.recovery_snapshots.is_empty() {
            self.services_ui.recovery_open = false;
        }
        self.refresh_recovery_dialog();
    }

    pub fn recovery_close(&mut self) {
        self.services_ui.recovery_open = false;
        self.refresh_recovery_dialog();
        if let Some(window) = self.window() {
            window.invoke_focus_canvas();
        }
    }

    // -- quit confirmation (`confirm_all_documents`) ----------------------------------------

    /// Attempts to quit the app. Returns `true` when safe to exit immediately; `false` when a
    /// prompt was opened and the exit will run once the user finishes answering.
    pub fn request_quit(&mut self) -> bool {
        self.leave_document();
        // A drag in progress is not saved half done.
        self.canvas_blur();
        let open = self.workspace.borrow().document_tabs();
        for (_, _, app) in &open {
            self.settle(app);
        }
        self.flush_all_autosaves();
        for (_, _, app) in &open {
            self.persist_draft(app);
        }
        let docs: Vec<(i64, String, String, bool)> = self
            .workspace
            .borrow()
            .document_tabs()
            .into_iter()
            .enumerate()
            .map(|(i, (tab_id, name, app))| {
                let dirty = app.borrow().has_unsaved_changes();
                (i as i64, tab_id, name, dirty)
            })
            .collect();
        self.services_ui.quit_documents = docs.iter().map(|d| d.1.clone()).collect();
        self.services_ui.quit_discarded.clear();
        let dirty: Vec<(i64, String, String, bool)> =
            docs.iter().filter(|d| d.3).cloned().collect();
        if dirty.is_empty() {
            let decision = confirm_all_documents(
                &mut || {
                    docs.iter()
                        .map(|(id, _, name, dirty)| DocumentState {
                            id: *id,
                            document_name: name.clone(),
                            has_unsaved_changes: *dirty,
                        })
                        .collect()
                },
                &mut |_| CloseResult::Saved,
                &mut |_| ReviewUnsavedChoice::Cancel,
                &mut |action| match action {
                    QuitAction::DiscardRecovery(id) => {
                        if let Some((_, tab_id, _, _)) = docs.iter().find(|d| d.0 == *id)
                            && let Some(app) = self.workspace.borrow().app_of(tab_id)
                        {
                            let copy_id = app.borrow().services.recovery.id().to_owned();
                            let _ = self.workspace.borrow_mut().recovery_store.remove(&copy_id);
                        }
                    }
                    QuitAction::PersistRecoveryNow(_) => {}
                },
            );
            return decision.agreed;
        }
        self.services_ui.quit_pending = true;
        if dirty.len() >= 2 {
            self.services_ui.unsaved_multiple = true;
            self.services_ui.quit_review_queue = dirty.into_iter().map(|d| d.1).collect();
            self.show_unsaved_multiple(self.services_ui.quit_review_queue.len());
        } else {
            self.services_ui.unsaved_multiple = false;
            let (_, tab_id, name, _) = dirty[0].clone();
            self.pending_close = Some(tab_id.clone());
            self.workspace.borrow_mut().switch_tab(&tab_id);
            self.after_tab_change();
            self.show_unsaved_single(&name);
        }
        false
    }

    pub(super) fn show_unsaved_single(&self, name: &str) {
        if let Some(window) = self.window() {
            window.set_unsaved_heading(
                fill(
                    &text_or("files", "saveBeforeClosing", "Save changes to “{name}”?"),
                    "name",
                    name,
                )
                .into(),
            );
            window.set_unsaved_description(
                text_or(
                    "files",
                    "saveBeforeClosingDescription",
                    "Your changes will be discarded if you close without saving.",
                )
                .into(),
            );
            window.set_unsaved_discard_label(text_or("files", "discard", "Don’t Save").into());
            window.set_unsaved_cancel_label(text_or("common", "cancel", "Cancel").into());
            window.set_unsaved_save_label(text_or("common", "save", "Save").into());
            window.set_unsaved_open(true);
            window.invoke_focus_unsaved();
        }
    }

    fn show_unsaved_multiple(&self, count: usize) {
        if let Some(window) = self.window() {
            window.set_unsaved_heading(
                fill(
                    &text_or(
                        "files",
                        "reviewUnsavedDocuments",
                        "You have {count} documents with unsaved changes. Do you want to review them?",
                    ),
                    "count",
                    &count.to_string(),
                )
                .into(),
            );
            window.set_unsaved_description(
                text_or(
                    "files",
                    "reviewUnsavedDocumentsDescription",
                    "Your changes will be lost if you don’t review them.",
                )
                .into(),
            );
            window.set_unsaved_discard_label(
                text_or("files", "discardChanges", "Discard Changes").into(),
            );
            window.set_unsaved_cancel_label(text_or("common", "cancel", "Cancel").into());
            window.set_unsaved_save_label(
                text_or("files", "reviewChanges", "Review Changes…").into(),
            );
            window.set_unsaved_open(true);
            window.invoke_focus_unsaved();
        }
    }

    /// Handles the `UnsavedDialog` answer when `quit_pending` or `unsaved_multiple` is active.
    pub(super) fn handle_quit_unsaved_answer(&mut self, choice: i32) -> bool {
        if !self.services_ui.quit_pending {
            return false;
        }
        if let Some(window) = self.window() {
            window.set_unsaved_open(false);
            window.invoke_focus_canvas();
        }
        if self.services_ui.unsaved_multiple {
            self.services_ui.unsaved_multiple = false;
            match choice {
                // Review Changes…
                0 => self.advance_quit_review(),
                // Discard Changes
                1 => {
                    let ids: Vec<String> = self.services_ui.quit_review_queue.drain(..).collect();
                    self.services_ui.quit_discarded.extend(ids);
                    self.finish_quit_review();
                }
                // Cancel
                _ => self.finish_leaving(false),
            }
            return true;
        }
        let Some(tab_id) = self.pending_close.take() else {
            self.finish_leaving(false);
            return true;
        };
        let choice = match choice {
            0 => CloseChoice::Save,
            1 => CloseChoice::Discard,
            _ => CloseChoice::Cancel,
        };
        let app = self.workspace.borrow().app_of(&tab_id);
        let result = desktop_services::close::confirm_document_close(
            || {
                app.as_ref()
                    .is_some_and(|app| app.borrow().has_unsaved_changes())
            },
            || choice,
            || self.save_tab(&tab_id, false),
        );
        // Nothing closes yet: a later answer, here or in another window, may still cancel.
        match result {
            CloseResult::Cancel => self.finish_leaving(false),
            CloseResult::Discard => {
                self.services_ui.quit_discarded.push(tab_id);
                self.advance_quit_review();
            }
            CloseResult::Saved => self.advance_quit_review(),
        }
        self.after_tab_change();
        true
    }

    fn advance_quit_review(&mut self) {
        if let Some(next_id) = self.services_ui.quit_review_queue.pop_front() {
            let name = self
                .workspace
                .borrow()
                .registry
                .get_tab(&next_id)
                .map(|tab| tab.name.clone())
                .unwrap_or_else(|| "Untitled".to_owned());
            self.pending_close = Some(next_id.clone());
            self.workspace.borrow_mut().switch_tab(&next_id);
            self.after_tab_change();
            self.show_unsaved_single(&name);
        } else {
            self.finish_quit_review();
        }
    }

    /// Every document was answered for (`canClose`): the same documents are open and each is
    /// saved or given up, whose recovery copies then go.
    fn finish_quit_review(&mut self) {
        let documents = self.workspace.borrow().document_tabs();
        let discarded = std::mem::take(&mut self.services_ui.quit_discarded);
        let asked = &self.services_ui.quit_documents;
        let can_close = documents.len() == asked.len()
            && documents.iter().all(|(id, _, app)| {
                asked.contains(id)
                    && (discarded.contains(id) || !app.borrow().has_unsaved_changes())
            });
        if can_close {
            for (id, _, app) in &documents {
                if discarded.contains(id) {
                    let copy_id = app.borrow().services.recovery.id().to_owned();
                    let _ = self.workspace.borrow_mut().recovery_store.remove(&copy_id);
                    self.discard_draft(app);
                }
            }
        }
        self.finish_leaving(can_close);
    }

    // -- Settings › Storage (credentials via keychain/CredentialStore) ----------------------

    pub(super) fn load_storage_settings(&mut self) {
        let prefs_json = self
            .workspace
            .borrow()
            .storage
            .get(STORAGE_PREFERENCES_KEY)
            .and_then(|raw| serde_json::from_str::<Value>(&raw).ok())
            .and_then(|v| v.get(STORAGE_PROVIDER_ID).cloned())
            .unwrap_or(Value::Null);
        let state = &mut self.services_ui.storage;
        state.endpoint = prefs_json
            .get("endpoint")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        state.bucket = prefs_json
            .get("bucket")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        state.region = prefs_json
            .get("region")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        state.access_key_draft.clear();
        state.secret_key_draft.clear();
        state.cleared_access_key = false;
        state.cleared_secret_key = false;
        state.test_result = None;
        state.error.clear();
        state.save_feedback.clear();
        state.endpoint_error.clear();
        state.bucket_error.clear();
        state.access_key_error.clear();
        state.secret_key_error.clear();
        self.refresh_storage_credential_statuses();
    }

    fn refresh_storage_credential_statuses(&mut self) {
        let store = self.workspace.borrow().credential_store.clone();
        let (availability, access, secret) = match store.lock() {
            Ok(guard) => {
                let avail = guard.store_availability().ok();
                let access = guard.status(&s3_ref(S3_CRED_ACCESS_KEY)).ok();
                let secret = guard.status(&s3_ref(S3_CRED_SECRET_KEY)).ok();
                (avail, access, secret)
            }
            Err(_) => (
                Some(CredentialStoreAvailability::Unavailable),
                Some(CredentialStatus::Unavailable),
                Some(CredentialStatus::Unavailable),
            ),
        };
        let state = &mut self.services_ui.storage;
        state.store_availability = availability;
        state.access_key_status = access;
        state.secret_key_status = secret;
    }

    pub(super) fn push_storage_settings_to_window(&self) {
        let Some(window) = self.window() else { return };
        let state = &self.services_ui.storage;
        window.set_storage_editing(state.editing);
        window.set_storage_configured(state.configured());
        window.set_storage_endpoint(state.endpoint.as_str().into());
        window.set_storage_bucket(state.bucket.as_str().into());
        window.set_storage_region(state.region.as_str().into());
        window.set_storage_access_key_draft(state.access_key_draft.as_str().into());
        window.set_storage_secret_key_draft(state.secret_key_draft.as_str().into());
        window.set_storage_access_key_configured(
            state.access_key_effective_status() == CredentialStatus::Configured,
        );
        window.set_storage_secret_key_configured(
            state.secret_key_effective_status() == CredentialStatus::Configured,
        );
        window.set_storage_busy(state.busy);
        window.set_storage_testing(state.testing);
        window.set_storage_endpoint_error(state.endpoint_error.as_str().into());
        window.set_storage_bucket_error(state.bucket_error.as_str().into());
        window.set_storage_access_key_error(state.access_key_error.as_str().into());
        window.set_storage_secret_key_error(state.secret_key_error.as_str().into());
        window.set_storage_error(state.error.as_str().into());
        window.set_storage_save_feedback(state.save_feedback.as_str().into());
        match &state.test_result {
            Some((ok, msg)) => {
                window.set_storage_test_status(if *ok { 1 } else { 2 });
                window.set_storage_test_message(msg.as_str().into());
            }
            None => {
                window.set_storage_test_status(0);
                window.set_storage_test_message(SharedString::default());
            }
        }
        let paused = self
            .workspace
            .borrow()
            .credential_store
            .lock()
            .is_ok_and(|g| g.access_paused());
        window.set_storage_credential_paused(paused);
    }

    pub fn storage_begin_edit(&mut self) {
        self.load_storage_settings();
        self.services_ui.storage.editing = true;
        self.push_storage_settings_to_window();
    }

    pub fn storage_cancel_edit(&mut self) {
        self.services_ui.storage.editing = false;
        self.load_storage_settings();
        self.push_storage_settings_to_window();
    }

    pub fn storage_field_edited(&mut self, field: &str, value: &str) {
        let state = &mut self.services_ui.storage;
        match field {
            "endpoint" => {
                state.endpoint = value.to_owned();
                state.endpoint_error.clear();
            }
            "bucket" => {
                state.bucket = value.to_owned();
                state.bucket_error.clear();
            }
            "region" => {
                state.region = value.to_owned();
            }
            "access-key-id" => {
                state.access_key_draft = value.to_owned();
                state.access_key_error.clear();
            }
            "secret-access-key" => {
                state.secret_key_draft = value.to_owned();
                state.secret_key_error.clear();
            }
            _ => {}
        }
        state.save_feedback.clear();
    }

    pub fn storage_clear_credential(&mut self, field: &str) {
        let state = &mut self.services_ui.storage;
        if state.busy {
            return;
        }
        match field {
            S3_CRED_ACCESS_KEY => {
                state.access_key_draft.clear();
                state.cleared_access_key = true;
            }
            S3_CRED_SECRET_KEY => {
                state.secret_key_draft.clear();
                state.cleared_secret_key = true;
            }
            _ => return,
        }
        self.push_storage_settings_to_window();
    }

    pub fn storage_retry_keychain(&mut self) {
        if let Ok(mut guard) = self.workspace.borrow().credential_store.lock() {
            guard.retry_access();
        }
        self.services_ui.storage.error.clear();
        self.refresh_storage_credential_statuses();
        self.push_storage_settings_to_window();
    }

    fn validate_storage_form(&mut self) -> bool {
        let state = &mut self.services_ui.storage;
        state.endpoint_error.clear();
        state.bucket_error.clear();
        state.access_key_error.clear();
        state.secret_key_error.clear();
        let mut ok = true;
        let endpoint = state.endpoint.trim();
        if endpoint.is_empty() {
            state.endpoint_error =
                tr("settings", "requiredField", "Endpoint is required.").to_owned();
            ok = false;
        } else if !endpoint.starts_with("https://") && !endpoint.starts_with("http://") {
            state.endpoint_error =
                tr("settings", "invalidURL", "Enter a valid HTTP or HTTPS URL.").to_owned();
            ok = false;
        }
        if state.bucket.trim().is_empty() {
            state.bucket_error = tr("settings", "requiredField", "Bucket is required.").to_owned();
            ok = false;
        }
        let has_access = !state.access_key_draft.trim().is_empty()
            || state.access_key_effective_status() == CredentialStatus::Configured;
        if !has_access {
            state.access_key_error =
                tr("settings", "requiredField", "Access key ID is required.").to_owned();
            ok = false;
        }
        let has_secret = !state.secret_key_draft.trim().is_empty()
            || state.secret_key_effective_status() == CredentialStatus::Configured;
        if !has_secret {
            state.secret_key_error = tr(
                "settings",
                "requiredField",
                "Secret access key is required.",
            )
            .to_owned();
            ok = false;
        }
        ok
    }

    pub fn storage_save(&mut self) {
        if self.services_ui.storage.busy {
            return;
        }
        if !self.validate_storage_form() {
            self.push_storage_settings_to_window();
            return;
        }
        self.services_ui.storage.busy = true;
        self.services_ui.storage.error.clear();
        self.services_ui.storage.save_feedback.clear();
        // Write preferences to LocalStorage (`pairdraw:storage:preferences`).
        let mut root = self
            .workspace
            .borrow()
            .storage
            .get(STORAGE_PREFERENCES_KEY)
            .and_then(|raw| serde_json::from_str::<Value>(&raw).ok())
            .and_then(|v| match v {
                Value::Object(m) => Some(m),
                _ => None,
            })
            .unwrap_or_default();
        let mut provider_map = Map::new();
        provider_map.insert(
            "endpoint".to_owned(),
            Value::String(self.services_ui.storage.endpoint.trim().to_owned()),
        );
        provider_map.insert(
            "bucket".to_owned(),
            Value::String(self.services_ui.storage.bucket.trim().to_owned()),
        );
        provider_map.insert(
            "region".to_owned(),
            Value::String(self.services_ui.storage.region.trim().to_owned()),
        );
        root.insert(STORAGE_PROVIDER_ID.to_owned(), Value::Object(provider_map));
        self.workspace
            .borrow_mut()
            .storage
            .set(STORAGE_PREFERENCES_KEY, &Value::Object(root).to_string());
        let persisted = true;

        // Write/clear credentials via CredentialStore (OS keychain in GUI).
        let store = self.workspace.borrow().credential_store.clone();
        let ops = [
            (
                S3_CRED_ACCESS_KEY,
                self.services_ui.storage.access_key_draft.trim().to_owned(),
                self.services_ui.storage.cleared_access_key,
            ),
            (
                S3_CRED_SECRET_KEY,
                self.services_ui.storage.secret_key_draft.trim().to_owned(),
                self.services_ui.storage.cleared_secret_key,
            ),
        ];
        let mut err_msg: Option<String> = None;
        for (field, draft, cleared) in ops {
            if draft.is_empty() && !cleared {
                continue;
            }
            let result = match store.lock() {
                Ok(mut guard) => {
                    if !draft.is_empty() {
                        guard.write(&s3_ref(field), &draft)
                    } else {
                        guard.remove(&s3_ref(field))
                    }
                }
                Err(_) => {
                    err_msg = Some("The system credential store is unavailable".to_owned());
                    break;
                }
            };
            match result {
                Ok(()) => {}
                Err(error) => {
                    err_msg = Some(error.message);
                    break;
                }
            }
        }
        self.services_ui.storage.busy = false;
        match err_msg {
            Some(message) => {
                self.services_ui.storage.error = message;
                self.services_ui.storage.save_feedback = if persisted {
                    "partial".to_owned()
                } else {
                    "failed".to_owned()
                };
                self.refresh_storage_credential_statuses();
            }
            None => {
                self.services_ui.storage.editing = false;
                self.load_storage_settings();
                self.services_ui.storage.save_feedback = "saved".to_owned();
            }
        }
        self.push_storage_settings_to_window();
    }

    pub fn storage_test_connection(&mut self) {
        if self.services_ui.storage.busy {
            return;
        }
        self.services_ui.storage.test_result = None;
        if !self.validate_storage_form() {
            self.push_storage_settings_to_window();
            return;
        }
        // Validate endpoint and stored/draft credentials are reachable through CredentialStore.
        let store = self.workspace.borrow().credential_store.clone();
        let cred_check = match store.lock() {
            Ok(mut guard) => {
                let access = if !self.services_ui.storage.access_key_draft.trim().is_empty() {
                    Ok(Some(
                        self.services_ui.storage.access_key_draft.trim().to_owned(),
                    ))
                } else {
                    guard.read(&s3_ref(S3_CRED_ACCESS_KEY))
                };
                let secret = if !self.services_ui.storage.secret_key_draft.trim().is_empty() {
                    Ok(Some(
                        self.services_ui.storage.secret_key_draft.trim().to_owned(),
                    ))
                } else {
                    guard.read(&s3_ref(S3_CRED_SECRET_KEY))
                };
                match (access, secret) {
                    (Ok(Some(_)), Ok(Some(_))) => Ok(()),
                    (Err(e), _) | (_, Err(e)) => Err(e.message),
                    _ => Err(text_or(
                        "settings",
                        "connectionFailed",
                        "Could not connect. Check the endpoint and credentials, then try again.",
                    )),
                }
            }
            Err(_) => Err("The system credential store is unavailable".to_owned()),
        };
        match cred_check {
            Ok(()) => {
                // Live S3 HTTP probe is outside U5U; report validated credentials honestly.
                self.services_ui.storage.test_result = Some((
                    true,
                    text_or(
                        "notifications",
                        "storageConnected",
                        "Connected. Storage namespace is ready.",
                    ),
                ));
            }
            Err(message) => {
                self.services_ui.storage.test_result = Some((false, message));
            }
        }
        self.push_storage_settings_to_window();
    }

    // -- Settings › MCP (U5M `pairdraw-mcp-install` + U5S `pairdraw-mcp-server`) ------------

    pub(super) fn load_mcp_settings(&mut self) {
        // Another window runs the server: its state shows here too.
        if let Some(owner) = self.other_mcp_owner()
            && let Ok(owner) = owner.try_borrow()
        {
            let (from, to) = (&owner.services_ui.mcp, &mut self.services_ui.mcp);
            to.status = from.status;
            to.version.clone_from(&from.version);
            to.endpoint.clone_from(&from.endpoint);
            to.failure.clone_from(&from.failure);
        }
        let storage = &self.workspace.borrow().storage;
        self.services_ui.mcp.auth_enabled = storage
            .get(MCP_AUTH_KEY)
            .map(|v| v != "false")
            .unwrap_or(true);
        self.services_ui.mcp.selection_only = storage
            .get(MCP_SELECTION_ONLY_KEY)
            .is_some_and(|v| v == "true");
        self.services_ui.mcp.root_directory = storage.get(MCP_ROOT_DIR_KEY).unwrap_or_default();
        self.services_ui.mcp.disabled_tools = storage
            .get(MCP_DISABLED_TOOLS_KEY)
            .and_then(|raw| serde_json::from_str::<Vec<String>>(&raw).ok())
            .unwrap_or_default();
        self.services_ui.mcp.install_command = pairdraw_mcp_install::install_command(MCP_VERSION);
    }

    pub fn mcp_launch_config(&self) -> LocalMcpLaunchConfig {
        let mcp = &self.services_ui.mcp;
        let http_port = mcp.port_override.unwrap_or(DEFAULT_MCP_HTTP_PORT);
        LocalMcpLaunchConfig {
            with_tcp: mcp.with_tcp,
            http_port,
            socket_path: mcp.socket_override.clone(),
            discovery_path: mcp.discovery_override.clone(),
            auth_enabled: mcp.auth_enabled,
            selection_only: mcp.selection_only,
            root_directory: mcp.root_directory.clone(),
            disabled_tools: mcp.disabled_tools.clone(),
        }
    }

    fn mcp_status_text(status: McpRuntimeStatus) -> String {
        match status {
            McpRuntimeStatus::Idle => text_or("automation", "statusIdle", "Not initialized"),
            McpRuntimeStatus::Starting => text_or("automation", "statusStarting", "Starting"),
            McpRuntimeStatus::Running => text_or("automation", "statusRunning", "Running"),
            McpRuntimeStatus::Stopped => text_or("automation", "statusStopped", "Stopped"),
            McpRuntimeStatus::Error => text_or("automation", "statusError", "Error"),
        }
    }

    fn mcp_configurable_tools() -> Vec<pairdraw_mcp_manifest::policy::ToolDescriptor> {
        pairdraw_mcp_manifest::tool_descriptors_for_policy(&ToolPolicy::default(), true)
            .into_iter()
            .filter(|tool| tool.availability != "eval")
            .collect()
    }

    fn mcp_group_state(enabled: usize, total: usize) -> i32 {
        if enabled == 0 {
            0
        } else if enabled < total {
            1
        } else {
            2
        }
    }

    pub(super) fn push_mcp_settings_to_window(&self) {
        let Some(window) = self.window() else { return };
        let state = &self.services_ui.mcp;
        let clients = mcp_clients();
        let rows: Vec<McpClientRowData> = clients
            .iter()
            .map(|client| {
                let status = state.statuses.iter().find(|s| s.id == client.id);
                match status {
                    Some(status) => McpClientRowData {
                        id: client.id.as_str().into(),
                        name: client.name.into(),
                        path: status.display_path.clone().unwrap_or_default().into(),
                        note: mcp_client_note(status).into(),
                        loaded: true,
                        on: mcp_client_is_on(status),
                        locked: mcp_client_is_locked(status, state.pending),
                        pending: state.pending == Some(client.id),
                        toggle_label: fill(
                            &text_or("automation", "mcpClientToggle", "Connect {client}"),
                            "client",
                            client.name,
                        )
                        .into(),
                    },
                    None => McpClientRowData {
                        id: client.id.as_str().into(),
                        name: client.name.into(),
                        loaded: false,
                        toggle_label: fill(
                            &text_or("automation", "mcpClientToggle", "Connect {client}"),
                            "client",
                            client.name,
                        )
                        .into(),
                        ..McpClientRowData::default()
                    },
                }
            })
            .collect();
        window.set_mcp_clients(ModelRc::new(VecModel::from(rows)));
        window.set_mcp_loading(state.loading);
        window.set_mcp_pending(state.pending.is_some());
        window.set_mcp_install_command(state.install_command.as_str().into());
        window.set_mcp_status(state.status.code());
        window.set_mcp_status_label(Self::mcp_status_text(state.status).into());
        window.set_mcp_version(state.version.as_str().into());
        window.set_mcp_endpoint(state.endpoint.as_str().into());
        window.set_mcp_endpoint_copied(state.endpoint_copied);
        window.set_mcp_restarting(state.restarting || state.status == McpRuntimeStatus::Starting);
        match &state.failure {
            Some((heading, description, detail)) => {
                window.set_mcp_failure_visible(true);
                window.set_mcp_failure_heading(heading.as_str().into());
                window.set_mcp_failure_description(description.as_str().into());
                window.set_mcp_failure_detail(detail.as_str().into());
                window.set_mcp_failure_details_open(state.failure_details_open);
                window.set_mcp_failure_copied(state.failure_copied);
            }
            None => {
                window.set_mcp_failure_visible(false);
                window.set_mcp_failure_heading(SharedString::default());
                window.set_mcp_failure_description(SharedString::default());
                window.set_mcp_failure_detail(SharedString::default());
                window.set_mcp_failure_details_open(false);
                window.set_mcp_failure_copied(false);
            }
        }
        window.set_mcp_auth_enabled(state.auth_enabled);
        window.set_mcp_selection_only(state.selection_only);
        window.set_mcp_root_directory(state.root_directory.as_str().into());
        let root_custom = !state.root_directory.trim().is_empty();
        window.set_mcp_root_custom(root_custom);
        window.set_mcp_root_display(if root_custom {
            state.root_directory.trim().into()
        } else {
            text_or(
                "automation",
                "rootDirectoryDefault",
                "Server default directory",
            )
            .into()
        });

        let tools = Self::mcp_configurable_tools();
        let disabled: std::collections::HashSet<&str> =
            state.disabled_tools.iter().map(String::as_str).collect();
        let total = tools.len();
        let enabled_total = tools
            .iter()
            .filter(|t| !disabled.contains(t.name.as_str()))
            .count();
        let fmt_count = |en: usize, tot: usize| {
            fill(
                &fill(
                    &text_or("automation", "toolsEnabled", "{enabled} of {total} enabled"),
                    "enabled",
                    &en.to_string(),
                ),
                "total",
                &tot.to_string(),
            )
        };
        window.set_mcp_tools_summary(fmt_count(enabled_total, total).into());
        window.set_mcp_tool_access_open(state.tool_access_open);
        window.set_mcp_tool_search(state.tool_search.as_str().into());
        window.set_mcp_tool_filter(state.tool_filter);
        window.set_mcp_read_expanded(state.read_expanded);
        window.set_mcp_write_expanded(state.write_expanded);

        let query = state.tool_search.trim().to_lowercase();
        let mut read_total = 0usize;
        let mut read_enabled = 0usize;
        let mut write_total = 0usize;
        let mut write_enabled = 0usize;
        let mut read_rows = Vec::new();
        let mut write_rows = Vec::new();
        for tool in &tools {
            let is_read = tool.effect == "read";
            let is_enabled = !disabled.contains(tool.name.as_str());
            if is_read {
                read_total += 1;
                if is_enabled {
                    read_enabled += 1;
                }
            } else {
                write_total += 1;
                if is_enabled {
                    write_enabled += 1;
                }
            }
            let matches_query = query.is_empty()
                || tool.name.to_lowercase().contains(&query)
                || tool.description.to_lowercase().contains(&query);
            let matches_filter = match state.tool_filter {
                1 => is_enabled,
                2 => !is_enabled,
                _ => true,
            };
            if matches_query && matches_filter {
                let row = McpToolRowData {
                    name: tool.name.as_str().into(),
                    description: tool.description.as_str().into(),
                    enabled: is_enabled,
                    is_read,
                };
                if is_read {
                    read_rows.push(row);
                } else {
                    write_rows.push(row);
                }
            }
        }
        window.set_mcp_read_count(fmt_count(read_enabled, read_total).into());
        window.set_mcp_write_count(fmt_count(write_enabled, write_total).into());
        window.set_mcp_read_state(Self::mcp_group_state(read_enabled, read_total));
        window.set_mcp_write_state(Self::mcp_group_state(write_enabled, write_total));
        window.set_mcp_has_matching_tools(!read_rows.is_empty() || !write_rows.is_empty());
        window.set_mcp_read_tools(ModelRc::new(VecModel::from(read_rows)));
        window.set_mcp_write_tools(ModelRc::new(VecModel::from(write_rows)));

        match &state.alert {
            Some((is_error, heading, description)) => {
                window.set_mcp_alert_visible(true);
                window.set_mcp_alert_error(*is_error);
                window.set_mcp_alert_heading(heading.as_str().into());
                window.set_mcp_alert_description(description.as_str().into());
            }
            None => {
                window.set_mcp_alert_visible(false);
                window.set_mcp_alert_heading(SharedString::default());
                window.set_mcp_alert_description(SharedString::default());
            }
        }
    }

    /// Starts the in-app `pairdraw-mcp-server` using the current MCP preferences and routes
    /// incoming calls back onto the Slint UI thread.
    pub fn start_local_mcp_server(&mut self) -> Result<(), String> {
        // One server for the app: a restart from another window takes it over from the one
        // that ran it.
        if let Some(owner) = self.other_mcp_owner()
            && let Ok(mut owner) = owner.try_borrow_mut()
        {
            let state = owner.release_mcp_server();
            self.adopt_mcp_server(state);
        }
        self.load_mcp_settings();
        if let Some(mut old) = self.services_ui.mcp.server.take() {
            old.stop();
        }
        self.services_ui.mcp.status = McpRuntimeStatus::Starting;
        self.services_ui.mcp.failure = None;
        let cfg = self.mcp_launch_config();
        self.services_ui.mcp.endpoint = cfg.endpoint_url();
        self.push_mcp_settings_to_window();

        let queue: McpIncomingQueue = std::sync::Arc::new(std::sync::Mutex::new(VecDeque::new()));
        let shell_weak = self
            .self_ref
            .upgrade()
            .map(|rc| std::rc::Rc::downgrade(&rc));
        MCP_UI_SHELL.with(|cell| {
            *cell.borrow_mut() = shell_weak;
        });
        self.services_ui.mcp.incoming_queue = Some(std::sync::Arc::clone(&queue));
        let queue_for_dispatch = std::sync::Arc::clone(&queue);
        let dispatch_fn: std::sync::Arc<
            dyn Fn(
                    pairdraw_mcp_server::ToolCallRequest,
                    tokio::sync::oneshot::Sender<pairdraw_mcp_server::ToolCallReply>,
                ) + Send
                + Sync
                + 'static,
        > = std::sync::Arc::new(move |req, reply_tx| {
            if let Ok(mut pending) = queue_for_dispatch.lock() {
                pending.push_back((req, reply_tx));
            } else {
                let _ = reply_tx.send(pairdraw_mcp_server::ToolCallReply::err(
                    pairdraw_mcp_server::DISCONNECTED_MESSAGE,
                ));
                return;
            }
            let _ = slint::invoke_from_event_loop(drain_mcp_ui_requests);
        });

        match LocalMcpServer::start(&cfg, dispatch_fn) {
            Ok(server) => {
                self.services_ui.mcp.endpoint = server.endpoint.clone();
                self.services_ui.mcp.version = server.version.clone();
                self.services_ui.mcp.status = McpRuntimeStatus::Running;
                self.services_ui.mcp.failure = None;
                self.services_ui.mcp.server = Some(server);
                self.push_mcp_settings_to_window();
                Ok(())
            }
            Err(err) => {
                crate::diagnostics_events::mcp_connection_failed(self, "Error", Some(&err));
                self.services_ui.mcp.version.clear();
                self.services_ui.mcp.status = McpRuntimeStatus::Error;
                self.services_ui.mcp.failure = Some((
                    text_or(
                        "automation",
                        "mcpFailureUnknown",
                        "MCP server could not start",
                    ),
                    text_or(
                        "automation",
                        "mcpFailureUnknownHint",
                        "Start it again, or check the diagnostic details below.",
                    ),
                    err.clone(),
                ));
                self.push_mcp_settings_to_window();
                Err(err)
            }
        }
    }

    /// The window that runs the server, when it is not this one.
    fn other_mcp_owner(&self) -> Option<std::rc::Rc<std::cell::RefCell<Shell>>> {
        mcp_owner()
            .filter(|owner| !std::rc::Weak::ptr_eq(&std::rc::Rc::downgrade(owner), &self.self_ref))
    }

    /// Hands the server over, when this window runs it.
    pub(super) fn release_mcp_server(&mut self) -> Option<McpServerState> {
        let mcp = &mut self.services_ui.mcp;
        mcp.incoming_queue.as_ref()?;
        Some(McpServerState {
            server: mcp.server.take(),
            queue: mcp.incoming_queue.take(),
            status: mcp.status,
            version: mcp.version.clone(),
            endpoint: mcp.endpoint.clone(),
            failure: mcp.failure.clone(),
            port_override: mcp.port_override,
            socket_override: mcp.socket_override.clone(),
            discovery_override: mcp.discovery_override.clone(),
            with_tcp: mcp.with_tcp,
        })
    }

    pub(super) fn adopt_mcp_server(&mut self, state: Option<McpServerState>) {
        let Some(state) = state else { return };
        let mcp = &mut self.services_ui.mcp;
        mcp.server = state.server;
        mcp.incoming_queue = state.queue;
        mcp.status = state.status;
        mcp.version = state.version;
        mcp.endpoint = state.endpoint;
        mcp.failure = state.failure;
        mcp.port_override = state.port_override;
        mcp.socket_override = state.socket_override;
        mcp.discovery_override = state.discovery_override;
        mcp.with_tcp = state.with_tcp;
        MCP_UI_SHELL.with(|cell| *cell.borrow_mut() = Some(self.self_ref.clone()));
        self.push_mcp_settings_to_window();
    }

    pub fn stop_local_mcp_server(&mut self) {
        self.services_ui.mcp.incoming_queue = None;
        MCP_UI_SHELL.with(|cell| {
            *cell.borrow_mut() = None;
        });
        if let Some(mut server) = self.services_ui.mcp.server.take() {
            server.stop();
            crate::diagnostics_events::mcp_server_exited(self, None, None, true);
        }
        self.services_ui.mcp.version.clear();
        self.services_ui.mcp.status = McpRuntimeStatus::Stopped;
        self.services_ui.mcp.failure = None;
        self.push_mcp_settings_to_window();
    }

    pub fn mcp_restart_server(&mut self) {
        if self.services_ui.mcp.restarting {
            return;
        }
        self.services_ui.mcp.restarting = true;
        self.push_mcp_settings_to_window();
        let _ = self.start_local_mcp_server();
        self.services_ui.mcp.restarting = false;
        self.push_mcp_settings_to_window();
    }

    pub fn mcp_copy_endpoint(&mut self) {
        if copy_to_clipboard(&self.services_ui.mcp.endpoint) {
            self.services_ui.mcp.endpoint_copied = true;
            self.push_mcp_settings_to_window();
            let Some(shell_weak) = self
                .self_ref
                .upgrade()
                .map(|rc| std::rc::Rc::downgrade(&rc))
            else {
                return;
            };
            let timer = slint::Timer::default();
            timer.start(
                slint::TimerMode::SingleShot,
                std::time::Duration::from_millis(1500),
                move || {
                    if let Some(shell) = shell_weak.upgrade() {
                        shell.borrow_mut().services_ui.mcp.endpoint_copied = false;
                        shell.borrow().push_mcp_settings_to_window();
                    }
                },
            );
            self.services_ui.mcp.endpoint_copy_timer = Some(timer);
        }
    }

    pub fn mcp_copy_failure(&mut self) {
        let Some((heading, description, detail)) = &self.services_ui.mcp.failure else {
            return;
        };
        let payload = if detail.is_empty() {
            format!("{heading}\n{description}")
        } else {
            format!("{heading}\n{description}\n{detail}")
        };
        if copy_to_clipboard(&payload) {
            self.services_ui.mcp.failure_copied = true;
            self.push_mcp_settings_to_window();
            let Some(shell_weak) = self
                .self_ref
                .upgrade()
                .map(|rc| std::rc::Rc::downgrade(&rc))
            else {
                return;
            };
            let timer = slint::Timer::default();
            timer.start(
                slint::TimerMode::SingleShot,
                std::time::Duration::from_millis(1500),
                move || {
                    if let Some(shell) = shell_weak.upgrade() {
                        shell.borrow_mut().services_ui.mcp.failure_copied = false;
                        shell.borrow().push_mcp_settings_to_window();
                    }
                },
            );
            self.services_ui.mcp.failure_copy_timer = Some(timer);
        }
    }

    pub fn mcp_toggle_failure_details(&mut self) {
        self.services_ui.mcp.failure_details_open = !self.services_ui.mcp.failure_details_open;
        self.push_mcp_settings_to_window();
    }

    pub fn mcp_choose_root_directory(&mut self) {
        if let Some(dir) = self.file_picker.pick_folder() {
            self.services_ui.mcp.root_directory = dir.clone();
            self.workspace
                .borrow_mut()
                .storage
                .set(MCP_ROOT_DIR_KEY, &dir);
            self.push_mcp_settings_to_window();
        }
    }

    pub fn mcp_set_tool_access_open(&mut self, open: bool) {
        self.services_ui.mcp.tool_access_open = open;
        self.push_mcp_settings_to_window();
    }

    pub fn mcp_set_tool_search(&mut self, query: &str) {
        self.services_ui.mcp.tool_search = query.to_owned();
        if !query.trim().is_empty() {
            self.services_ui.mcp.read_expanded = true;
            self.services_ui.mcp.write_expanded = true;
        }
        self.push_mcp_settings_to_window();
    }

    pub fn mcp_set_tool_filter(&mut self, filter: i32) {
        self.services_ui.mcp.tool_filter = filter;
        self.push_mcp_settings_to_window();
    }

    fn save_disabled_tools(&mut self) {
        let json = serde_json::to_string(&self.services_ui.mcp.disabled_tools)
            .unwrap_or_else(|_| "[]".to_owned());
        self.workspace
            .borrow_mut()
            .storage
            .set(MCP_DISABLED_TOOLS_KEY, &json);
    }

    pub fn mcp_reset_tool_access(&mut self) {
        self.services_ui.mcp.disabled_tools.clear();
        self.save_disabled_tools();
        self.push_mcp_settings_to_window();
    }

    pub fn mcp_set_tool_enabled(&mut self, name: &str, enabled: bool) {
        if enabled {
            self.services_ui.mcp.disabled_tools.retain(|t| t != name);
        } else if !self
            .services_ui
            .mcp
            .disabled_tools
            .iter()
            .any(|t| t == name)
        {
            self.services_ui.mcp.disabled_tools.push(name.to_owned());
        }
        self.save_disabled_tools();
        self.push_mcp_settings_to_window();
    }

    pub fn mcp_set_tool_group_enabled(&mut self, is_read: bool, enabled: bool) {
        let effect = if is_read { "read" } else { "write" };
        let names: Vec<String> = Self::mcp_configurable_tools()
            .into_iter()
            .filter(|t| t.effect == effect)
            .map(|t| t.name)
            .collect();
        for name in names {
            if enabled {
                self.services_ui.mcp.disabled_tools.retain(|t| t != &name);
            } else if !self
                .services_ui
                .mcp
                .disabled_tools
                .iter()
                .any(|t| t == &name)
            {
                self.services_ui.mcp.disabled_tools.push(name);
            }
        }
        self.save_disabled_tools();
        self.push_mcp_settings_to_window();
    }

    pub fn mcp_toggle_tool_group_expanded(&mut self, is_read: bool) {
        if is_read {
            self.services_ui.mcp.read_expanded = !self.services_ui.mcp.read_expanded;
        } else {
            self.services_ui.mcp.write_expanded = !self.services_ui.mcp.write_expanded;
        }
        self.push_mcp_settings_to_window();
    }

    /// Refreshes window tabs, panels, title, and canvas after an MCP call mutates state.
    pub fn refresh_after_mcp_change(&mut self) {
        self.workspace.borrow_mut().sync_tabs();
        self.refresh_workspace();
        self.refresh_window_title();
        (self.redraw)();
    }

    /// Synchronously inspects every MCP client config (used in headless tests and `--shot`).
    pub fn mcp_refresh_sync(&mut self) {
        self.services_ui.mcp.generation = self.services_ui.mcp.generation.wrapping_add(1);
        let store = self.workspace.borrow().mcp_client_store.clone();
        let statuses = match store.lock() {
            Ok(mut guard) => mcp_clients()
                .iter()
                .map(|client| inspect_client_id(&mut **guard, client.id))
                .collect(),
            Err(_) => mcp_clients()
                .iter()
                .map(|client| MCPClientStatus {
                    id: client.id,
                    name: client.name,
                    display_path: None,
                    installed: true,
                    state: MCPClientState::Unreadable,
                })
                .collect(),
        };
        self.services_ui.mcp.statuses = statuses;
        self.services_ui.mcp.loading = false;
        self.push_mcp_settings_to_window();
    }

    /// Polls any in-flight MCP worker thread results on the main event loop.
    pub fn poll_mcp_workers(&mut self) {
        if let Some((generation, rx)) = self.services_ui.mcp.refresh_rx.take() {
            match rx.try_recv() {
                Ok(statuses) => {
                    if self.services_ui.mcp.generation == generation {
                        self.services_ui.mcp.statuses = statuses;
                        self.services_ui.mcp.loading = false;
                        self.push_mcp_settings_to_window();
                    }
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {
                    self.services_ui.mcp.refresh_rx = Some((generation, rx));
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    if self.services_ui.mcp.generation == generation {
                        self.services_ui.mcp.loading = false;
                        self.push_mcp_settings_to_window();
                    }
                }
            }
        }
        if let Some(rx) = self.services_ui.mcp.toggle_rx.take() {
            match rx.try_recv() {
                Ok((client_id, client_name, change, refreshed)) => {
                    self.apply_mcp_toggle_result(client_id, client_name, change, refreshed);
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {
                    self.services_ui.mcp.toggle_rx = Some(rx);
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    self.services_ui.mcp.pending = None;
                    self.push_mcp_settings_to_window();
                }
            }
        }
        if self.services_ui.mcp.refresh_rx.is_none() && self.services_ui.mcp.toggle_rx.is_none() {
            self.services_ui.mcp.poll_timer = None;
        }
    }

    fn ensure_mcp_poll_timer(&mut self) {
        if self.services_ui.mcp.poll_timer.is_some() {
            return;
        }
        let Some(shell_weak) = self
            .self_ref
            .upgrade()
            .map(|rc| std::rc::Rc::downgrade(&rc))
        else {
            return;
        };
        let timer = slint::Timer::default();
        timer.start(
            slint::TimerMode::Repeated,
            std::time::Duration::from_millis(25),
            move || {
                if let Some(shell) = shell_weak.upgrade() {
                    shell.borrow_mut().poll_mcp_workers();
                }
            },
        );
        self.services_ui.mcp.poll_timer = Some(timer);
    }

    /// Inspects every MCP client config on a worker thread (non-blocking UI).
    pub fn mcp_refresh(&mut self) {
        let generation = self.services_ui.mcp.generation.wrapping_add(1);
        self.services_ui.mcp.generation = generation;
        self.services_ui.mcp.loading = true;
        self.push_mcp_settings_to_window();
        let store = self.workspace.borrow().mcp_client_store.clone();
        let (tx, rx) = std::sync::mpsc::channel();
        self.services_ui.mcp.refresh_rx = Some((generation, rx));
        self.ensure_mcp_poll_timer();
        std::thread::spawn(move || {
            let statuses = match store.lock() {
                Ok(mut guard) => mcp_clients()
                    .iter()
                    .map(|client| inspect_client_id(&mut **guard, client.id))
                    .collect::<Vec<_>>(),
                Err(_) => mcp_clients()
                    .iter()
                    .map(|client| MCPClientStatus {
                        id: client.id,
                        name: client.name,
                        display_path: None,
                        installed: true,
                        state: MCPClientState::Unreadable,
                    })
                    .collect::<Vec<_>>(),
            };
            let _ = tx.send(statuses);
        });
    }

    /// Toggles one MCP client entry synchronously (used in headless tests).
    pub fn mcp_toggle_sync(&mut self, id_str: &str, enabled: bool) {
        let Some(client) = mcp_clients().into_iter().find(|c| c.id.as_str() == id_str) else {
            return;
        };
        if self.services_ui.mcp.pending.is_some() {
            return;
        }
        self.services_ui.mcp.generation = self.services_ui.mcp.generation.wrapping_add(1);
        self.services_ui.mcp.loading = false;
        self.services_ui.mcp.pending = Some(client.id);
        self.services_ui.mcp.alert = None;
        let store = self.workspace.borrow().mcp_client_store.clone();
        let (change, refreshed) = match store.lock() {
            Ok(mut guard) => {
                let change = set_client_entry_id(&mut **guard, client.id, enabled);
                let status = match &change {
                    MCPClientChange::Saved { status, .. } => status.clone(),
                    MCPClientChange::Failed { .. } => inspect_client_id(&mut **guard, client.id),
                };
                (change, status)
            }
            Err(_) => (
                MCPClientChange::Failed {
                    enabled,
                    reason: MCPClientChangeFailure::File(
                        pairdraw_mcp_install::MCPClientFileError::Unreadable,
                    ),
                },
                MCPClientStatus {
                    id: client.id,
                    name: client.name,
                    display_path: None,
                    installed: true,
                    state: MCPClientState::Unreadable,
                },
            ),
        };
        self.apply_mcp_toggle_result(client.id, client.name, change, refreshed);
    }

    /// Toggles one MCP client entry on a worker thread (one switch in flight at a time).
    pub fn mcp_toggle(&mut self, id_str: &str, enabled: bool) {
        let Some(client) = mcp_clients().into_iter().find(|c| c.id.as_str() == id_str) else {
            return;
        };
        if self.services_ui.mcp.pending.is_some() {
            return;
        }
        self.services_ui.mcp.generation = self.services_ui.mcp.generation.wrapping_add(1);
        self.services_ui.mcp.loading = false;
        self.services_ui.mcp.pending = Some(client.id);
        self.services_ui.mcp.alert = None;
        self.push_mcp_settings_to_window();
        let client_id = client.id;
        let client_name = client.name;
        let store = self.workspace.borrow().mcp_client_store.clone();
        let (tx, rx) = std::sync::mpsc::channel();
        self.services_ui.mcp.toggle_rx = Some(rx);
        self.ensure_mcp_poll_timer();
        std::thread::spawn(move || {
            let (change, refreshed) = match store.lock() {
                Ok(mut guard) => {
                    let change = set_client_entry_id(&mut **guard, client_id, enabled);
                    let status = match &change {
                        MCPClientChange::Saved { status, .. } => status.clone(),
                        MCPClientChange::Failed { .. } => {
                            inspect_client_id(&mut **guard, client_id)
                        }
                    };
                    (change, status)
                }
                Err(_) => (
                    MCPClientChange::Failed {
                        enabled,
                        reason: MCPClientChangeFailure::File(
                            pairdraw_mcp_install::MCPClientFileError::Unreadable,
                        ),
                    },
                    MCPClientStatus {
                        id: client_id,
                        name: client_name,
                        display_path: None,
                        installed: true,
                        state: MCPClientState::Unreadable,
                    },
                ),
            };
            let _ = tx.send((client_id, client_name, change, refreshed));
        });
    }

    fn apply_mcp_toggle_result(
        &mut self,
        client_id: McpClientId,
        client_name: &str,
        change: MCPClientChange,
        refreshed: MCPClientStatus,
    ) {
        if let Some(slot) = self
            .services_ui
            .mcp
            .statuses
            .iter_mut()
            .find(|s| s.id == client_id)
        {
            *slot = refreshed;
        } else {
            self.services_ui.mcp.statuses.push(refreshed);
        }
        self.services_ui.mcp.alert = Some(mcp_change_alert(client_name, &change));
        self.services_ui.mcp.pending = None;
        self.push_mcp_settings_to_window();
    }

    pub fn mcp_toggle_local_pref(&mut self, id: &str) {
        match id {
            "auth" => {
                let next = !self.services_ui.mcp.auth_enabled;
                self.services_ui.mcp.auth_enabled = next;
                self.workspace
                    .borrow_mut()
                    .storage
                    .set(MCP_AUTH_KEY, if next { "true" } else { "false" });
            }
            "selection-only" => {
                let next = !self.services_ui.mcp.selection_only;
                self.services_ui.mcp.selection_only = next;
                self.workspace
                    .borrow_mut()
                    .storage
                    .set(MCP_SELECTION_ONLY_KEY, if next { "true" } else { "false" });
            }
            "reset-root" => {
                self.services_ui.mcp.root_directory.clear();
                self.workspace.borrow_mut().storage.remove(MCP_ROOT_DIR_KEY);
            }
            _ => {}
        }
        self.push_mcp_settings_to_window();
    }

    /// Fixed translated labels for U5 dialogs, banner, Storage, and MCP sections.
    pub(super) fn apply_services_labels(window: &crate::MainWindow) {
        window.set_disk_change_description(
            text_or(
                "files",
                "fileChangedOnDiskDescription",
                "The file was modified by another application. Reloading discards your unsaved changes.",
            )
            .into(),
        );
        window.set_disk_change_reload_label(text_or("files", "reloadFromDisk", "Reload").into());
        window.set_disk_change_ignore_label(text_or("files", "ignoreDiskChange", "Ignore").into());
        window
            .set_recovery_title(text_or("recovery", "dialogTitle", "Recover unsaved work").into());
        window.set_recovery_description(
            text_or(
                "recovery",
                "dialogDescription",
                "Pairdraw found documents from a previous session.",
            )
            .into(),
        );
        window.set_recovery_restore_label(text_or("recovery", "restore", "Restore").into());
        window.set_recovery_discard_label(text_or("recovery", "discard", "Discard").into());
        window.set_save_failure_save_as_label(text_or("menu", "saveAs", "Save as…").into());
        window.set_save_failure_diagnostics_label(
            text_or("notifications", "viewDiagnostics", "View diagnostics").into(),
        );
        // Storage labels
        window.set_storage_title(text_or("settings", "storage", "Storage").into());
        window.set_storage_description(
            "AWS S3, Backblaze B2, Cloudflare R2, MinIO, and compatible storage".into(),
        );
        window.set_storage_provider_label(tr("storage", "providerS3", "S3 storage").into());
        window.set_storage_configured_label(text_or("settings", "configured", "Configured").into());
        window.set_storage_not_configured_label(
            text_or("settings", "notConfigured", "Not configured").into(),
        );
        window.set_storage_edit_label(text_or("settings", "edit", "Edit").into());
        window.set_storage_open_workspace_label(
            text_or("storage", "openWorkspace", "Open workspace").into(),
        );
        window.set_storage_configure_hint(
            text_or(
                "settings",
                "configureStorageHint",
                "Configure the connection before opening the workspace.",
            )
            .into(),
        );
        window.set_storage_endpoint_label(text_or("storage", "endpoint", "Endpoint").into());
        window.set_storage_bucket_label(text_or("storage", "bucket", "Bucket").into());
        window.set_storage_region_label(text_or("storage", "region", "Region").into());
        window.set_storage_access_key_label(
            text_or("storage", "accessKeyID", "Access key ID").into(),
        );
        window.set_storage_secret_key_label(
            text_or("storage", "secretAccessKey", "Secret access key").into(),
        );
        window.set_storage_saved_hint(
            text_or(
                "settings",
                "savedCredentialHint",
                "Leave blank to keep the saved credential. Use Clear to remove it.",
            )
            .into(),
        );
        window.set_storage_saved_replace(
            text_or(
                "credentials",
                "savedReplace",
                "Key saved — enter new to replace",
            )
            .into(),
        );
        window.set_storage_clear_label(text_or("common", "clear", "Clear").into());
        window
            .set_storage_test_label(text_or("common", "testConnection", "Test connection").into());
        window.set_storage_testing_label(
            text_or("common", "testingConnection", "Testing connection…").into(),
        );
        window.set_storage_cancel_label(text_or("common", "cancel", "Cancel").into());
        window.set_storage_save_label(text_or("common", "save", "Save").into());
        window.set_storage_base_url_hint(
            text_or(
                "settings",
                "baseURLHint",
                "Enter the API endpoint, including any required path.",
            )
            .into(),
        );
        // MCP labels
        window.set_mcp_section_title(text_or("settings", "mcp", "MCP").into());
        window.set_mcp_local_title(text_or("automation", "localServer", "Local server").into());
        window.set_mcp_local_description(
            text_or(
                "automation",
                "description",
                "Monitor and restart the local MCP server used by agents and automation.",
            )
            .into(),
        );
        window.set_mcp_status_label(text_or("automation", "statusIdle", "Not initialized").into());
        window.set_mcp_version_label(text_or("automation", "version", "Version").into());
        window.set_mcp_restart_label(text_or("automation", "restart", "Restart MCP server").into());
        window.set_mcp_copy_label(text_or("common", "copy", "Copy").into());
        window.set_mcp_copied_label(text_or("common", "copied", "Copied").into());
        window.set_mcp_auth_label(
            text_or("automation", "authentication", "Require authentication").into(),
        );
        window.set_mcp_auth_description(
            text_or(
                "automation",
                "authenticationDescription",
                "Protect the localhost MCP endpoint with a bearer token. Disable only on a trusted machine. Restart the server to apply changes.",
            )
            .into(),
        );
        window.set_mcp_selection_label(
            text_or("automation", "selectionScope", "Share only the selection").into(),
        );
        window.set_mcp_selection_description(
            text_or(
                "automation",
                "selectionScopeDescription",
                "Let MCP clients read only the layers you select, with get_selection, get_node, get_page_tree, describe, and export_image, and no other tools. Restart the server to apply changes.",
            )
            .into(),
        );
        window.set_mcp_root_label(
            text_or("automation", "rootDirectory", "MCP root directory").into(),
        );
        window.set_mcp_root_description(
            text_or(
                "automation",
                "rootDirectoryDescription",
                "File tools are limited to this folder. Restart the MCP server to apply changes.",
            )
            .into(),
        );
        window.set_mcp_root_choose_label(
            text_or("automation", "chooseRootDirectory", "Choose folder").into(),
        );
        window.set_mcp_root_default_label(
            text_or("automation", "useDefaultRoot", "Use default").into(),
        );
        window.set_mcp_tool_access_label(text_or("settings", "toolAccess", "Tool access").into());
        window.set_mcp_edit_label(text_or("settings", "edit", "Edit").into());
        window.set_mcp_tool_access_description(
            text_or(
                "automation",
                "mcpToolAccessDescription",
                "Choose tools advertised by the local server to connected agents and clients.",
            )
            .into(),
        );
        window.set_mcp_tool_search_placeholder(
            text_or("automation", "searchTools", "Search tools").into(),
        );
        window.set_mcp_tool_restore_label(
            text_or("automation", "restoreToolDefaults", "Restore defaults").into(),
        );
        window.set_mcp_read_tools_label(
            text_or("automation", "readOnlyTools", "Read-only tools").into(),
        );
        window.set_mcp_write_tools_label(
            text_or("automation", "sideEffectTools", "Tools with side effects").into(),
        );
        window.set_mcp_no_matching_tools_label(
            text_or(
                "automation",
                "noMatchingTools",
                "No tools match your search.",
            )
            .into(),
        );
        window.set_mcp_tools_restart_notice(
            text_or(
                "automation",
                "toolsRestartNotice",
                "Restart the MCP server, then reconnect stdio clients, to apply tool availability changes.",
            )
            .into(),
        );
        window.set_mcp_failure_details_label(
            text_or("automation", "mcpFailureDetails", "Details").into(),
        );
        window.set_mcp_failure_copy_label(
            text_or("automation", "mcpFailureCopy", "Copy details").into(),
        );
        window.set_mcp_clients_title(text_or("automation", "mcpClientsTitle", "Other apps").into());
        window.set_mcp_clients_description(
            fill(
                &fill(
                    &text_or(
                        "automation",
                        "mcpClientsDescription",
                        "Add the {server} server ({command}) to agents and editors installed on this computer.",
                    ),
                    "server",
                    MCP_CLIENT_ENTRY,
                ),
                "command",
                MCP_CLIENT_COMMAND,
            )
            .into(),
        );
        window.set_mcp_clients_refresh_label(
            text_or("automation", "mcpClientsRefresh", "Check again").into(),
        );
    }
}
