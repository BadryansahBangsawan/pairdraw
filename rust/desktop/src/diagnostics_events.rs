//! Diagnostic events recorded by the native app, ported from `src/app/diagnostics/**` and its
//! callers. Each event keeps the TS level and category and the Settings row message (the TS
//! summary's label plus optional detail). Dropped features record nothing (ADR-002 AI/ACP chat,
//! ADR-003 cloud storage sync, ADR-006 demo/Goodies).

use crate::shell::language::{fill as fill_slots, tr};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::time::Instant;

use crate::shell::Shell;

const DOCUMENT_FAILED: &str = "Document operation failed";
const MCP_FAILED: &str = "MCP connection failed";
const MCP_SERVER_EXITED: &str = "MCP server exited";

/// One recorded event, as the Settings list shows it.
pub struct DiagnosticEvent {
    pub id: String,
    pub timestamp: String,
    pub level: String,
    pub category: String,
    pub message: String,
}

/// The events of the app, oldest first. Its windows record into and list the same ones, as the
/// Vue app's windows share one database (`idb.ts`).
#[derive(Default)]
pub struct DiagnosticsLog {
    pub events: Vec<DiagnosticEvent>,
    recorded: u64,
}

pub type SharedDiagnostics = Rc<RefCell<DiagnosticsLog>>;

impl DiagnosticsLog {
    pub fn record(&mut self, level: &str, category: &str, message: &str, retention: usize) {
        self.recorded += 1;
        self.events.push(DiagnosticEvent {
            id: format!("diag-{}", self.recorded),
            timestamp: chrono::Local::now().format("%H:%M:%S").to_string(),
            level: level.to_owned(),
            category: category.to_owned(),
            message: message.to_owned(),
        });
        self.prune(retention);
    }

    /// Keeps the newest `retention` events.
    pub fn prune(&mut self, retention: usize) {
        let excess = self.events.len().saturating_sub(retention);
        self.events.drain(..excess);
    }
}

thread_local! {
    /// `performance.now()` at the start of each in-flight preparation, by kind.
    static STARTED: RefCell<HashMap<&'static str, Instant>> = RefCell::new(HashMap::new());
}

/// Marks the start of a TS `preparationController.begin` as the row's duration baseline.
pub fn begin_preparation(kind: &'static str) {
    STARTED.with(|started| {
        started.borrow_mut().insert(kind, Instant::now());
    });
}

fn elapsed_ms(kind: &'static str) -> f64 {
    STARTED
        .with(|started| started.borrow_mut().remove(kind))
        .map_or(0.0, |start| start.elapsed().as_secs_f64() * 1000.0)
}

/// The Settings row text: the TS summary label, and its detail after `: ` when present.
fn row(label: &str, detail: Option<&str>) -> String {
    match detail.map(str::trim).filter(|detail| !detail.is_empty()) {
        Some(detail) => format!("{label}: {detail}"),
        None => label.to_owned(),
    }
}

/// The labels a recorded row can start with, and their messages.
const LABELS: [(&str, &str); 9] = [
    ("documentFailed", DOCUMENT_FAILED),
    ("mcpFailed", MCP_FAILED),
    ("mcpServerExited", MCP_SERVER_EXITED),
    ("preparationDocumentOpen", "Open document"),
    ("preparationDocumentReload", "Reload document"),
    ("preparationRecoveryRestore", "Restore recovered document"),
    ("preparationPageSwitch", "Switch page"),
    ("preparationFontRetry", "Retry fonts"),
    ("preparationDomImport", "Import HTML"),
];

/// A recorded row in the language in effect. Rows are stored in English, as the copied report
/// has them.
pub fn shown_message(message: &str) -> String {
    if let Some(error) = message.strip_prefix("Error: ") {
        let (name, detail) = error
            .split_once(": ")
            .map_or((error, None), |(name, detail)| (name, Some(detail)));
        let label = fill_slots(
            tr("diagnostics", "runtimeError", "Error: {name}"),
            &[("name", name)],
        );
        return row(&label, detail);
    }
    let found = LABELS.iter().find_map(|(key, english)| {
        let rest = message.strip_prefix(english)?;
        Some((key, english, rest))
    });
    let Some((key, english, rest)) = found else {
        return message.to_owned();
    };
    let label = tr("diagnostics", key, english);
    let Some(detail) = rest.strip_prefix(": ") else {
        return format!("{label}{rest}");
    };
    row(label, Some(&shown_outcome(detail)))
}

/// `preparationOutcome` in the language in effect; any other detail stays as recorded.
fn shown_outcome(detail: &str) -> String {
    if let Some(duration) = detail.strip_prefix("Completed · ") {
        return fill_slots(
            tr(
                "diagnostics",
                "preparationCompleted",
                "Completed · {duration}",
            ),
            &[("duration", duration)],
        );
    }
    let outcome = |prefix: &str| detail.strip_prefix(prefix)?.rsplit_once(" · ");
    if let Some((reason, duration)) = outcome("Cancelled: ") {
        fill_slots(
            tr(
                "diagnostics",
                "preparationCancelled",
                "Cancelled: {reason} · {duration}",
            ),
            &[("reason", reason), ("duration", duration)],
        )
    } else if let Some((code, duration)) = outcome("Failed: ") {
        fill_slots(
            tr(
                "diagnostics",
                "preparationFailed",
                "Failed: {code} · {duration}",
            ),
            &[("code", code), ("duration", duration)],
        )
    } else {
        detail.to_owned()
    }
}

/// TS `errorDetail`: `name: message`, or whichever of the two was recorded.
fn error_detail(error_name: &str, message: Option<&str>) -> String {
    match message.map(str::trim).filter(|message| !message.is_empty()) {
        Some(message) => format!("{error_name}: {message}"),
        None => error_name.to_owned(),
    }
}

pub fn document_failure_message(error: &str) -> String {
    row(DOCUMENT_FAILED, Some(&error_detail("Error", Some(error))))
}

/// TS `preparationDurationBucket` (`outcomes.ts`) as the summary's display label.
fn duration_label(duration_ms: f64) -> &'static str {
    if duration_ms < 100.0 {
        "< 100 ms"
    } else if duration_ms < 1_000.0 {
        "0.1–1 s"
    } else if duration_ms < 5_000.0 {
        "1–5 s"
    } else if duration_ms < 30_000.0 {
        "5–30 s"
    } else {
        "> 30 s"
    }
}

fn preparation_label(kind: &str) -> &str {
    match kind {
        "document-open" => "Open document",
        "document-reload" => "Reload document",
        "recovery-restore" => "Restore recovered document",
        "page-switch" => "Switch page",
        "font-retry" => "Retry fonts",
        "dom-import" => "Import HTML",
        other => other,
    }
}

pub fn preparation_message(
    kind: &str,
    outcome: &str,
    cancellation_reason: Option<&str>,
    failure_code: Option<&str>,
    duration_ms: f64,
) -> String {
    let duration = duration_label(duration_ms);
    let detail = match outcome {
        "failed" => format!("Failed: {} · {duration}", failure_code.unwrap_or("?")),
        "cancelled" => format!(
            "Cancelled: {} · {duration}",
            cancellation_reason.unwrap_or("?")
        ),
        _ => format!("Completed · {duration}"),
    };
    row(preparation_label(kind), Some(&detail))
}

/// TS `openFileInNewTab`/`read.ts` failure code: reading the file is `read-failed`; anything
/// that reached the decoder is `decode-failed`.
pub fn open_failure_code(error: &str) -> &'static str {
    if error.starts_with("failed to read ") {
        "read-failed"
    } else {
        "decode-failed"
    }
}

pub fn runtime_error_message(error_name: &str, message: Option<&str>) -> String {
    let label = format!("Error: {error_name}");
    row(&label, message)
}

pub fn mcp_connection_failure_message(error_name: &str, message: Option<&str>) -> String {
    row(MCP_FAILED, Some(&error_detail(error_name, message)))
}

pub fn mcp_server_exit_message(
    code: Option<i32>,
    signal: Option<i32>,
    intentional: bool,
) -> String {
    let detail = if intentional {
        Some("stopped by the app".to_owned())
    } else {
        let mut parts = Vec::new();
        if let Some(code) = code {
            parts.push(format!("code={code}"));
        }
        if let Some(signal) = signal {
            parts.push(format!("signal={signal}"));
        }
        (!parts.is_empty()).then(|| parts.join(" "))
    };
    row(MCP_SERVER_EXITED, detail.as_deref())
}

/// `recordDocumentFailure`: error, `document`, `document.operation.failed`.
pub fn document_failed(shell: &mut Shell, error: &str) {
    let message = document_failure_message(error);
    shell.record_diagnostic("error", "document", &message);
}

/// `recordPreparationOutcome`: the event's outcome sets the level; `document` category.
pub fn preparation_outcome(
    shell: &mut Shell,
    kind: &str,
    outcome: &str,
    cancellation_reason: Option<&str>,
    failure_code: Option<&str>,
    duration_ms: f64,
) {
    let level = if outcome == "failed" { "error" } else { "info" };
    let message = preparation_message(
        kind,
        outcome,
        cancellation_reason,
        failure_code,
        duration_ms,
    );
    shell.record_diagnostic(level, "document", &message);
}

/// `recordRuntimeError`: error, `runtime`, `runtime.error`.
pub fn runtime_error(shell: &mut Shell, error_name: &str, message: Option<&str>) {
    let text = runtime_error_message(error_name, message);
    shell.record_diagnostic("error", "runtime", &text);
}

/// `recordMCPConnectionFailure`: error, `mcp`, `mcp.connection.failed`.
pub fn mcp_connection_failed(shell: &mut Shell, error_name: &str, message: Option<&str>) {
    let text = mcp_connection_failure_message(error_name, message);
    shell.record_diagnostic("error", "mcp", &text);
}

/// `recordMCPServerExit`: info when intentional, warning otherwise, `mcp` category.
pub fn mcp_server_exited(
    shell: &mut Shell,
    code: Option<i32>,
    signal: Option<i32>,
    intentional: bool,
) {
    let level = if intentional { "info" } else { "warning" };
    let text = mcp_server_exit_message(code, signal, intentional);
    shell.record_diagnostic(level, "mcp", &text);
}

/// The two rows an open failure records: the failed preparation, then the document failure.
pub fn open_failure_events(
    error: &str,
    duration_ms: f64,
) -> Vec<(&'static str, &'static str, String)> {
    vec![
        (
            "error",
            "document",
            preparation_message(
                "document-open",
                "failed",
                None,
                Some(open_failure_code(error)),
                duration_ms,
            ),
        ),
        ("error", "document", document_failure_message(error)),
    ]
}

/// One-line hook for an open failure: the preparation failed event TS emits before the
/// document failure event.
pub fn document_open_failed(shell: &mut Shell, error: &str) {
    let duration = elapsed_ms("document-open");
    for (level, category, message) in open_failure_events(error, duration) {
        shell.record_diagnostic(level, category, &message);
    }
}

/// One-line hook for a successful open: the completed preparation event.
pub fn document_open_completed(shell: &mut Shell) {
    let duration = elapsed_ms("document-open");
    preparation_outcome(shell, "document-open", "completed", None, None, duration);
}

/// One-line hook for a successful reload.
pub fn document_reload_completed(shell: &mut Shell) {
    let duration = elapsed_ms("document-reload");
    preparation_outcome(shell, "document-reload", "completed", None, None, duration);
}

/// One-line hook for a reload failure: TS records the open failure and a failed reload.
pub fn document_reload_failed(shell: &mut Shell, error: &str) {
    let duration = elapsed_ms("document-reload");
    preparation_outcome(
        shell,
        "document-reload",
        "failed",
        None,
        Some("decode-failed"),
        duration,
    );
    document_failed(shell, error);
}

/// One-line hook for a successful recovery restore.
pub fn recovery_restore_completed(shell: &mut Shell) {
    let duration = elapsed_ms("recovery-restore");
    preparation_outcome(shell, "recovery-restore", "completed", None, None, duration);
}

/// One-line hook for a failed recovery restore.
pub fn recovery_restore_failed(shell: &mut Shell, error: &str) {
    let duration = elapsed_ms("recovery-restore");
    preparation_outcome(
        shell,
        "recovery-restore",
        "failed",
        None,
        Some("decode-failed"),
        duration,
    );
    document_failed(shell, error);
}

/// One-line hook for a completed page switch.
pub fn page_switch_completed(shell: &mut Shell) {
    let duration = elapsed_ms("page-switch");
    preparation_outcome(shell, "page-switch", "completed", None, None, duration);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn messages_match_the_ts_summary() {
        assert_eq!(
            document_failure_message("bad file"),
            "Document operation failed: Error: bad file"
        );
        assert_eq!(
            preparation_message("document-open", "completed", None, None, 42.0),
            "Open document: Completed · < 100 ms"
        );
        assert_eq!(
            preparation_message(
                "document-open",
                "failed",
                None,
                Some("decode-failed"),
                1_500.0
            ),
            "Open document: Failed: decode-failed · 1–5 s"
        );
        assert_eq!(
            preparation_message("page-switch", "cancelled", Some("user"), None, 100.0),
            "Switch page: Cancelled: user · 0.1–1 s"
        );
        assert_eq!(
            runtime_error_message("TypeError", Some("boom")),
            "Error: TypeError: boom"
        );
        assert_eq!(
            mcp_connection_failure_message("Error", Some("refused")),
            "MCP connection failed: Error: refused"
        );
        assert_eq!(
            mcp_server_exit_message(Some(1), None, false),
            "MCP server exited: code=1"
        );
        assert_eq!(
            mcp_server_exit_message(None, Some(9), true),
            "MCP server exited: stopped by the app"
        );
    }

    #[test]
    fn measured_duration_over_100ms_is_not_under_100ms() {
        begin_preparation("document-open");
        std::thread::sleep(std::time::Duration::from_millis(110));
        let duration = elapsed_ms("document-open");
        assert!(duration >= 100.0, "{duration}");
        let message = preparation_message("document-open", "completed", None, None, duration);
        assert!(message.contains("0.1–1 s"), "{message}");
        assert!(!message.contains("< 100 ms"), "{message}");
    }

    #[test]
    fn open_failure_codes_match_the_failing_step() {
        assert_eq!(
            open_failure_code("failed to read /tmp/missing.fig: No such file or directory"),
            "read-failed"
        );
        assert_eq!(
            open_failure_code("fig read: unexpected end of input"),
            "decode-failed"
        );
        begin_preparation("document-open");
        std::thread::sleep(std::time::Duration::from_millis(110));
        let events = open_failure_events(
            "failed to read missing.fig: No such file or directory",
            elapsed_ms("document-open"),
        );
        assert_eq!(events[0].0, "error");
        assert_eq!(events[0].1, "document");
        assert!(
            events[0].2.contains("Failed: read-failed"),
            "{}",
            events[0].2
        );
        assert!(events[0].2.contains("0.1–1 s"), "{}", events[0].2);
        assert!(!events[0].2.contains("< 100 ms"), "{}", events[0].2);
        let broken = open_failure_events("fig read: bad", 5.0);
        assert!(
            broken[0].2.contains("Failed: decode-failed"),
            "{}",
            broken[0].2
        );
        assert!(broken[0].2.contains("< 100 ms"), "{}", broken[0].2);
    }
}
