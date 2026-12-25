//! Native acceptance: `tests/e2e/native/windows.spec.ts`, its first case — second editor windows
//! with their own tabs, and what the windows of one app share. The close guard is
//! `tests/native_window_close.rs`: one test per file, because the testing backend belongs to one
//! thread.

use desktop_services::credentials::BackendError;
use pairdraw_desktop::services::failing_credential_store;
use pairdraw_desktop::shell::settings::SettingsPage;
use pairdraw_desktop::shell::windows;
use pairdraw_desktop::storage::LocalStorage;
use pairdraw_desktop::{
    AlertUi, Panels, SettingsUi, allow_headless_windows, open_headless_session,
};
use slint::ComponentHandle as _;
use slint::Model as _;
use ui_theme::theme::AppTheme;

fn tab_names(label: &str) -> Vec<String> {
    let window = windows::get(label).expect(label);
    window
        .window
        .get_tabs()
        .iter()
        .map(|tab| tab.name.to_string())
        .collect()
}

#[test]
fn second_editor_window_takes_the_next_label() {
    let dir = std::env::temp_dir().join(format!("pairdraw-windows-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("dir");
    let file = dir.join("Poster.pen");
    std::fs::write(&file, r#"{"version":"2.8","children":[]}"#).expect("write");
    let file = file.to_string_lossy().into_owned();

    open_headless_session(None, 1280.0, 800.0, AppTheme::Dark, LocalStorage::memory())
        .expect("open");
    // The browser build has one window: New Window is off.
    let main = windows::get("main").expect("main");
    assert!(!main.shell.borrow().can_run("new-window"));
    allow_headless_windows(true);
    assert!(main.shell.borrow().can_run("new-window"));

    // The first window takes a document of its own.
    assert!(main.shell.borrow_mut().dispatch("new"));
    assert_eq!(tab_names("main").len(), 2);

    // New Window: a real second editor on Home, in front, beside the first.
    assert!(main.shell.borrow_mut().dispatch("new-window"));
    assert_eq!(windows::labels(), ["main", "editor-2"]);
    assert_eq!(windows::front().expect("front").label, "editor-2");
    assert_eq!(tab_names("editor-2"), ["Home"]);
    assert_eq!(tab_names("main").len(), 2);

    // The first window still runs; the next takes the next free label.
    assert_eq!(windows::open_window().as_deref(), Ok("editor-3"));
    let second = windows::get("editor-2").expect("editor-2");
    second.shell.borrow_mut().request_close_window();
    assert_eq!(windows::labels(), ["main", "editor-3"]);
    assert_eq!(windows::open_window().as_deref(), Ok("editor-2"));

    // Documents are a window's own: an edit in one leaves the others alone.
    let second = windows::get("editor-2").expect("editor-2");
    assert!(second.shell.borrow_mut().dispatch("new"));
    second
        .workspace
        .borrow()
        .active_app()
        .expect("a document")
        .borrow_mut()
        .add_rectangle(0.0, 0.0, 10.0, 10.0)
        .expect("a rectangle");
    let pages = |label: &str| {
        let window = windows::get(label).expect(label);
        let app = window.workspace.borrow().active_app().expect("a document");
        let app = app.borrow();
        app.document
            .graph()
            .node(&app.page_id)
            .and_then(|page| page.child_ids.value())
            .map_or(0, Vec::len)
    };
    assert_eq!((pages("main"), pages("editor-2")), (0, 1));

    // Settings are the app's: theme, language and preferences follow in every window.
    // Until its first turn of the loop a new window still takes itself for a narrow one.
    i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(16));
    second.shell.borrow_mut().set_theme(AppTheme::Light);
    second
        .workspace
        .borrow_mut()
        .set_preference(&["files", "autosave"], serde_json::Value::Bool(false));
    let sidebar = main.window.global::<Panels>().get_open();
    assert!(second.shell.borrow_mut().dispatch("view-layers-panel"));
    assert_ne!(second.window.global::<Panels>().get_open(), sidebar);
    // The write reaches the other windows once the one that wrote is done.
    i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(1));
    let light = second
        .window
        .global::<pairdraw_desktop::Theme>()
        .get_panel();
    assert_eq!(
        main.window.global::<pairdraw_desktop::Theme>().get_panel(),
        light
    );
    assert!(!main.workspace.borrow().autosave_enabled());
    assert_ne!(main.window.global::<Panels>().get_open(), sidebar);

    // A window that is busy meanwhile follows once it is free, whatever was written last.
    let elapse =
        |ms| i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(ms));
    let busy = main.shell.borrow_mut();
    second.shell.borrow_mut().set_theme(AppTheme::Dark);
    elapse(200);
    let small = |value: f64| {
        second
            .workspace
            .borrow_mut()
            .set_preference(&["editing", "nudge", "small"], value.into());
    };
    small(3.0);
    elapse(200);
    small(4.0);
    elapse(1);
    assert_eq!(
        main.window.global::<pairdraw_desktop::Theme>().get_panel(),
        light
    );
    drop(busy);
    elapse(60);
    assert_ne!(
        main.window.global::<pairdraw_desktop::Theme>().get_panel(),
        light
    );
    assert_eq!(main.shell.borrow().nudge_preferences().small, 4.0);

    // Diagnostics are the app's: Settings lists and clears what every window recorded.
    let recorded = |window: &windows::EditorWindow| {
        let mut shell = window.shell.borrow_mut();
        shell.open_settings_at(SettingsPage::Log);
        let events = window
            .window
            .global::<SettingsUi>()
            .get_groups()
            .row_data(2);
        events.map_or(0, |events| events.rows.row_count())
    };
    let before = recorded(&main);
    second
        .shell
        .borrow_mut()
        .record_diagnostic("error", "document", "elsewhere");
    assert_eq!(recorded(&main), before + 1);
    main.shell.borrow_mut().settings_press("log.clear");
    main.window.global::<AlertUi>().invoke_answer(0);
    assert_eq!((recorded(&main), recorded(&second)), (0, 0));

    // A file another window shows is brought forward there instead of opened twice.
    main.shell.borrow_mut().open_path(&file);
    let tabs = tab_names("main");
    assert!(tabs.contains(&"Poster".to_owned()), "{tabs:?}");
    windows::focused("editor-2");
    let before = tab_names("editor-2");
    second.shell.borrow_mut().open_path(&file);
    assert_eq!(tab_names("editor-2"), before);
    assert_eq!(windows::front().expect("front").label, "main");
    // And it is a recent file everywhere.
    i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(1));
    let recent = second.workspace.borrow().recent_documents().len();
    assert_eq!(recent, 1);

    // The keychain is the app's: refused in one window, it is paused in every window, also one
    // opened later, until a retry in any of them.
    main.workspace.borrow_mut().credential_store = failing_credential_store(BackendError::Locked);
    let label = windows::open_window().expect("a window");
    let third = windows::get(&label).expect("the new window");
    let paused = |window: &windows::EditorWindow| {
        let mut shell = window.shell.borrow_mut();
        shell.open_settings_at(SettingsPage::Images);
        let groups = window.window.global::<SettingsUi>().get_groups();
        let first = groups.row_data(0).expect("the page has parts");
        first.title == "Access to saved credentials is paused."
    };
    assert!(!paused(&main) && !paused(&third));
    let key = desktop_services::credentials::CredentialRef {
        integration_id: "s3-compatible".to_owned(),
        profile_id: "default".to_owned(),
        field: "access-key-id".to_owned(),
    };
    let store = main.workspace.borrow().credential_store.clone();
    assert!(store.lock().expect("lock").read(&key).is_err());
    assert!(paused(&main) && paused(&third));
    third.shell.borrow_mut().settings_press("keys:retry");
    assert!(!paused(&main) && !paused(&third));

    let _ = std::fs::remove_dir_all(dir);
}
