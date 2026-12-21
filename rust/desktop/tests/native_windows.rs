//! Native acceptance: `tests/e2e/native/windows.spec.ts` — second editor windows and the
//! per-window close guard. The Rust app has one Slint `MainWindow`; `new-window` is not a
//! supported command (`rust/desktop/src/shell.rs:292`), so both multi-window cases stay ignored.

#[test]
#[ignore = "missing: multiple editor windows (new-window is not in SUPPORTED_COMMANDS; one Slint MainWindow)"]
fn second_editor_window_takes_the_next_label() {
    // TS `windows.spec.ts`: `open_window` creates `editor-2`, boots a second WebView editor, then
    // `editor-3`.
    panic!("multiple editor windows are not implemented");
}

#[test]
#[ignore = "missing: multi-window close guard (Cmd+W closing a window that holds only Home)"]
fn home_only_window_closes_itself() {
    // TS `windows.spec.ts`: `plugin:window|close` destroys a clean window holding only Home.
    // Rust has one window; single-document close prompts are covered by tests/services.rs:267.
    panic!("multi-window close guard is not implemented");
}
