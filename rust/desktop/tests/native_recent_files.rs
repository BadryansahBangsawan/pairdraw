//! Native acceptance: `tests/e2e/native/recent-files.spec.ts`: Home's recent `.fig` entries show
//! the preview stored in the file, read off the UI thread; other files keep the file icon.

use std::time::{Duration, Instant};

use pairdraw_desktop::storage::LocalStorage;
use pairdraw_desktop::{headless_shell, headless_window, open_headless_session};
use slint::Model as _;
use ui_theme::theme::AppTheme;

#[test]
fn home_recent_entries_show_fig_thumbnails() {
    let fixtures = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/fixtures");
    let with_preview = format!("{fixtures}/gold-preview.fig");
    let missing = "/nowhere/Gone.fig";
    let entry = |path: &str, name: &str| {
        serde_json::json!({
            "kind": "local", "id": format!("local:{path}"), "path": path, "name": name,
            "createdAt": "2026-12-01T09:00:00.000Z", "updatedAt": "2026-12-20T09:00:00.000Z"
        })
    };
    let recent = serde_json::json!([
        entry(&with_preview, "gold-preview.fig"),
        entry(missing, "Gone.fig"),
        entry("/nowhere/Icons.pen", "Icons.pen"),
    ]);
    let mut storage = LocalStorage::memory();
    storage.set(
        app_documents::recent::RECENT_DOCUMENTS_STORAGE_KEY,
        &recent.to_string(),
    );
    open_headless_session(None, 1280.0, 800.0, AppTheme::Dark, storage).expect("session");
    let window = headless_window().expect("window");
    let shell = headless_shell().expect("shell");
    let previews = || -> Vec<(String, bool, u32)> {
        window
            .get_home_entries()
            .iter()
            .map(|entry| {
                (
                    entry.name.to_string(),
                    entry.has_preview,
                    entry.preview.size().width,
                )
            })
            .collect()
    };
    assert_eq!(previews().len(), 3);

    let started = Instant::now();
    while !previews().iter().any(|(_, shown, _)| *shown) {
        assert!(started.elapsed() < Duration::from_secs(20), "no preview");
        std::thread::sleep(Duration::from_millis(20));
        shell.borrow_mut().home_query_edited("");
    }
    for (name, shown, width) in previews() {
        assert_eq!(shown, name == "gold-preview.fig", "{name}");
        assert_eq!(width > 1, shown, "{name}");
    }
}
