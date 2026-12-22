//! Native acceptance: `tests/e2e/native/windows.spec.ts`, its second case, and the close and quit
//! rules around it (`src/app/window/close.ts`, `src/app/document/close/all.ts`,
//! `desktop/src/system/quit.rs`): a window asks for its own unsaved documents, a quit asks in
//! every window, and macOS keeps running without a window.

use pairdraw_desktop::shell::windows::{self, EditorWindow};
use pairdraw_desktop::storage::LocalStorage;
use pairdraw_desktop::{allow_headless_windows, headless_exited, open_headless_session};
use slint::Model as _;
use ui_theme::theme::AppTheme;

/// The unsaved question's buttons (`UnsavedDialog.vue`).
const SAVE: i32 = 0;
const DISCARD: i32 = 1;
const CANCEL: i32 = 2;

fn start(keeps_running: bool) -> EditorWindow {
    open_headless_session(None, 1280.0, 800.0, AppTheme::Dark, LocalStorage::memory())
        .expect("open");
    allow_headless_windows(keeps_running);
    windows::get("main").expect("main")
}

fn second_window() -> EditorWindow {
    let label = windows::open_window().expect("a window");
    windows::get(&label).expect("the new window")
}

/// A new design with an unsaved layer in `window`.
fn edit(window: &EditorWindow) {
    assert!(window.shell.borrow_mut().dispatch("new"));
    window
        .workspace
        .borrow()
        .active_app()
        .expect("a document")
        .borrow_mut()
        .add_rectangle(0.0, 0.0, 10.0, 10.0)
        .expect("a rectangle");
}

fn asks(window: &EditorWindow) -> bool {
    window.window.get_unsaved_open()
}

fn answer(window: &EditorWindow, choice: i32) {
    window.shell.borrow_mut().unsaved_answer(choice);
}

fn command(window: &EditorWindow, id: &str) {
    window.shell.borrow_mut().dispatch(id);
}

#[test]
fn home_only_window_closes_itself() {
    // A window that holds only Home goes on ⌘W, and the other stays.
    let main = start(true);
    let second = second_window();
    assert!(second.shell.borrow().can_run("close"));
    command(&second, "close");
    assert_eq!(windows::labels(), ["main"]);
    assert!(!headless_exited());

    // With a document in front ⌘W closes the tab; Home in front of others closes nothing.
    let second = second_window();
    command(&second, "new");
    command(&second, "close");
    assert_eq!(second.window.get_tabs().row_count(), 1);
    assert_eq!(windows::labels(), ["main", "editor-2"]);
    command(&second, "new");
    second.workspace.borrow_mut().show_home();
    command(&second, "close");
    assert_eq!(second.window.get_tabs().row_count(), 2);
    assert_eq!(windows::labels(), ["main", "editor-2"]);

    // The close button asks for that window's documents only; Cancel keeps it and its tabs.
    edit(&main);
    edit(&second);
    second.shell.borrow_mut().request_close_window();
    assert!(asks(&second) && !asks(&main));
    answer(&second, CANCEL);
    assert!(!asks(&second));
    assert_eq!(windows::labels(), ["main", "editor-2"]);
    assert_eq!(second.window.get_tabs().row_count(), 3);

    // Two unsaved documents are reviewed one by one; the window goes after the last answer.
    edit(&second);
    second.shell.borrow_mut().request_close_window();
    answer(&second, 0); // Review Changes…
    assert!(asks(&second));
    answer(&second, DISCARD);
    assert!(asks(&second), "the second document has its own question");
    assert_eq!(windows::labels(), ["main", "editor-2"]);
    answer(&second, DISCARD);
    assert_eq!(windows::labels(), ["main"]);
    assert!(!asks(&main), "the other window was not asked");

    // A cancel halfway keeps the window and both documents, the discarded one too.
    let second = second_window();
    edit(&second);
    edit(&second);
    second.shell.borrow_mut().request_close_window();
    answer(&second, 0);
    answer(&second, DISCARD);
    answer(&second, CANCEL);
    assert_eq!(windows::labels(), ["main", "editor-2"]);
    assert_eq!(second.window.get_tabs().row_count(), 3);

    // Quit asks in both windows at once, whichever it came from; one refusal cancels it.
    command(&second, "quit");
    assert!(asks(&main) && asks(&second));
    answer(&main, DISCARD);
    assert!(!headless_exited(), "the other window has not answered");
    answer(&second, CANCEL);
    assert!(!headless_exited());
    assert_eq!(windows::labels(), ["main", "editor-2"]);

    // A window that is busy when the quit asks is asked once it is free.
    let busy = second.shell.borrow_mut();
    command(&main, "quit");
    assert!(asks(&main) && !asks(&second));
    i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(200));
    assert!(!asks(&second));
    drop(busy);
    i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(60));
    assert!(asks(&second), "asked again");
    answer(&main, CANCEL);
    answer(&second, CANCEL);
    // One that is still busy when the quit is over is left alone.
    let busy = second.shell.borrow_mut();
    command(&main, "quit");
    answer(&main, CANCEL);
    drop(busy);
    i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(60));
    assert!(!asks(&second));

    // Agreeing to a quit is not agreeing to close: the next quit asks again.
    command(&main, "quit");
    assert!(asks(&main) && asks(&second));
    answer(&second, 1); // Discard Changes, for both documents
    assert!(!headless_exited());
    answer(&main, DISCARD);
    assert!(headless_exited());

    // A window closed while a quit waits for it counts as a yes.
    let main = start(true);
    let second = second_window();
    edit(&main);
    edit(&second);
    command(&main, "quit");
    answer(&main, DISCARD);
    second.shell.borrow_mut().request_close_window();
    answer(&second, DISCARD);
    assert!(headless_exited());

    // macOS keeps running without a window: its menu bar opens `main` again, on Home.
    let main = start(true);
    edit(&main);
    main.shell.borrow_mut().request_close_window();
    answer(&main, DISCARD);
    assert_eq!(windows::labels(), Vec::<String>::new());
    assert!(!headless_exited());
    command(&main, "save");
    command(&main, "theme-light");
    i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(1));
    assert_eq!(windows::labels(), Vec::<String>::new());
    command(&main, "new");
    i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(1));
    assert_eq!(windows::labels(), ["main"]);
    let again = windows::get("main").expect("main");
    assert_eq!(again.window.get_tabs().row_count(), 1);
    assert!(again.window.get_show_home());
    // Closed again, Quit has nothing to ask.
    again.shell.borrow_mut().request_close_window();
    command(&again, "quit");
    assert!(headless_exited());

    // Elsewhere the last window takes the app with it.
    let main = start(false);
    main.shell.borrow_mut().request_close_window();
    assert!(headless_exited());

    // The question's Save, for a document without a file: the dialog is dismissed, nothing goes.
    let main = start(true);
    edit(&main);
    main.shell.borrow_mut().request_close_window();
    answer(&main, SAVE);
    assert_eq!(windows::labels(), ["main"]);
    assert_eq!(main.window.get_tabs().row_count(), 2);
}
