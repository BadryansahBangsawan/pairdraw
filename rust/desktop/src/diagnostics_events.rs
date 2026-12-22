//! Diagnostic events recorded by the native app, ported from `src/app/diagnostics/**` and its
//! callers. Each event keeps the TS level and category and the Settings row message (the TS
//! summary's label plus optional detail). Dropped features record nothing (ADR-002 AI/ACP chat,
//! ADR-003 cloud storage sync, ADR-006 demo/Goodies).

use crate::shell::Shell;

const DOCUMENT_FAILED: &str = "Document operation failed";
const MCP_FAILED: &str = "MCP connection failed";
const MCP_SERVER_EXITED: &str = "MCP server exited";

/// The Settings row text: the TS summary label, and its detail after `: ` when present.
fn row(label: &str, detail: Option<&str>) -> String {
    match detail.map(str::trim).filter(|detail| !detail.is_empty()) {
        Some(detail) => format!("{label}: {detail}"),
        None => label.to_owned(),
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

/// `preparationDurationBucket` (`outcomes.ts`) as the summary's display label.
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
pub fn document_failed(shell: &mut Shell, operation: &str, format: &str, error: &str) {
    let _ = (operation, format);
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
pub fn runtime_error(
    shell: &mut Shell,
    error_name: &str,
    message: Option<&str>,
    info: Option<&str>,
) {
    let _ = info;
    let text = runtime_error_message(error_name, message);
    shell.record_diagnostic("error", "runtime", &text);
}

/// `recordMCPConnectionFailure`: error, `mcp`, `mcp.connection.failed`.
pub fn mcp_connection_failed(
    shell: &mut Shell,
    operation: &str,
    error_name: &str,
    message: Option<&str>,
) {
    let _ = operation;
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

/// One-line hook for an open failure: the preparation failed event TS emits before the
/// document failure event.
pub fn document_open_failed(shell: &mut Shell, path: &str, error: &str) {
    let format = document_format(path);
    preparation_outcome(
        shell,
        "document-open",
        "failed",
        None,
        Some("decode-failed"),
        0.0,
    );
    document_failed(shell, "open", format, error);
}

/// One-line hook for a successful open: the completed preparation event.
pub fn document_open_completed(shell: &mut Shell) {
    preparation_outcome(shell, "document-open", "completed", None, None, 0.0);
}

/// One-line hook for a reload failure: TS records the open failure and a failed reload.
pub fn document_reload_failed(shell: &mut Shell, error: &str) {
    preparation_outcome(
        shell,
        "document-reload",
        "failed",
        None,
        Some("decode-failed"),
        0.0,
    );
    document_failed(shell, "open", "fig", error);
}

/// One-line hook for a failed recovery restore.
pub fn recovery_restore_failed(shell: &mut Shell, error: &str) {
    preparation_outcome(
        shell,
        "recovery-restore",
        "failed",
        None,
        Some("decode-failed"),
        0.0,
    );
    document_failed(shell, "open", "fig", error);
}

fn document_format(path: &str) -> &'static str {
    let lower = path.to_ascii_lowercase();
    if lower.ends_with(".fig") || lower.ends_with(".jam") {
        "fig"
    } else if lower.ends_with(".pen") {
        "pen"
    } else if lower.ends_with(".svg") {
        "svg"
    } else if lower.ends_with(".html") || lower.ends_with(".htm") {
        "dom-css"
    } else {
        "unknown"
    }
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
    fn formats_are_named_like_the_ts_recorder() {
        assert_eq!(document_format("/a/b.fig"), "fig");
        assert_eq!(document_format("/a/b.PEN"), "pen");
        assert_eq!(document_format("/a/b.html"), "dom-css");
        assert_eq!(document_format("/a/b.txt"), "unknown");
    }
}
