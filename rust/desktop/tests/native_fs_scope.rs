//! Native acceptance: `tests/e2e/native/fs-scope.spec.ts` — the app saves documents but not where
//! a written file would run, a hidden dot-file, or the MCP discovery file.

use std::path::PathBuf;

use pairdraw_desktop::storage::LocalStorage;
use pairdraw_desktop::{headless_app, headless_shell, open_headless_session};
use ui_theme::theme::AppTheme;

fn home_dir() -> PathBuf {
    std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
}

#[test]
fn document_save_refuses_launch_agents_hidden_and_discovery_paths() {
    let documents =
        std::env::temp_dir().join(format!("pairdraw-native-fs-scope-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&documents);
    std::fs::create_dir_all(&documents).expect("create temp dir");

    open_headless_session(None, 1280.0, 800.0, AppTheme::Dark, LocalStorage::memory())
        .expect("headless session");
    let shell = headless_shell().expect("shell");
    shell.borrow_mut().dispatch("new");
    let app = headless_app().expect("app");
    app.borrow_mut()
        .add_rectangle(10.0, 20.0, 100.0, 80.0)
        .expect("add rectangle");

    let allowed = documents.join("design.fig");
    app.borrow_mut()
        .save_to(&allowed.to_string_lossy())
        .expect("a document save in a temp dir must be allowed");
    assert!(allowed.exists(), "allowed save should write the file");

    let home = home_dir();
    let name = format!("pairdraw-native-test-scope-{}.txt", std::process::id());
    let refused = [
        home.join("Library").join("LaunchAgents").join(&name),
        home.join(format!(".{name}")),
        home.join(".pairdraw").join("mcp.json"),
    ];
    let created: Vec<PathBuf> = refused
        .iter()
        .filter(|path| !path.exists())
        .cloned()
        .collect();
    for path in &refused {
        let error = app
            .borrow_mut()
            .save_to(&path.to_string_lossy())
            .expect_err("a refused path must not save");
        assert!(
            error.contains("not allowed"),
            "{} should be refused, got: {error}",
            path.display()
        );
        assert!(
            !path.exists(),
            "{} must not be created by a refused save",
            path.display()
        );
    }
    for path in created {
        let _ = std::fs::remove_file(path);
    }
    let _ = std::fs::remove_dir_all(&documents);
}
