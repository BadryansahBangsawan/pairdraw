//! What an open document brings from its file: the reader's notes of a `.fig`, and the images and
//! libraries beside a `.pen`.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use pairdraw_mcp_host::{CachedEditorRunner, EditorSessionHost};
use pairdraw_mcp_server::{ToolCallRequest, ToolHost};
use serde_json::{Value, json};

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../app/tests/fixtures")
}

async fn ask(host: &EditorSessionHost, command: &str, args: Value) -> Value {
    let request = ToolCallRequest {
        command: command.to_owned(),
        args,
        cancelled: Arc::default(),
    };
    let (reply, answer) = tokio::sync::oneshot::channel();
    host.dispatch(request, reply);
    let answer = answer.await.expect("an answer");
    assert_eq!(answer.error, None, "{command}");
    answer.result.expect("a result")
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_document_tells_what_the_reader_could_not_use() {
    let path = fixtures().join("reader-notes.fig");
    let host = CachedEditorRunner::new()
        .start_session(None)
        .expect("session");
    let opened = ask(&host, "open_file", json!({ "path": path })).await;
    let info = ask(&host, "info", json!({})).await;
    // `info --json` of the TypeScript CLI on the same file (`rust/app/tests/cases/info.jsonl`).
    let recorded = fs::read_to_string(fixtures().join("../cases/info.jsonl")).expect("recording");
    let recorded = recorded
        .lines()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .find_map(|case| serde_json::from_str::<Value>(case["stdout"].as_str()?).ok())
        .expect("a case with --json");
    assert!(recorded["diagnostics"][0].is_object());
    for name in ["diagnostics", "diagnosticComponents"] {
        assert_eq!(info[name], recorded[name], "info {name}");
        assert_eq!(opened[name], recorded[name], "open_file {name}");
    }
    let again = json!({ "name": "document", "args": { "action": "open", "path": path } });
    let again = ask(&host, "tool", again).await;
    assert_eq!(again["diagnostics"], recorded["diagnostics"]);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_saved_document_keeps_the_fonts_it_carries() {
    // Nothing is saved into a hidden folder, which the default name would make.
    let folder = tempfile::Builder::new().prefix("pairdraw-fonts-").tempdir();
    let folder = folder.expect("folder");
    let path = folder.path().join("own-font.fig");
    fs::copy(fixtures().join("own-font.fig"), &path).expect("copy");
    let host = CachedEditorRunner::new()
        .start_session(None)
        .expect("session");
    ask(&host, "open_file", json!({ "path": path })).await;
    let copy = folder.path().join("copy.fig");
    ask(&host, "save_file", json!({ "path": copy })).await;
    let fonts = |path: &Path| {
        let bytes = fs::read(path).expect("document");
        let read = core_editor::e9::open_session_with_fonts(&bytes, fig_session::Populate::None);
        let (_, _, fonts) = read.expect("a .fig");
        let names = fonts
            .into_iter()
            .map(|font| (font.family, font.style, font.data.len()));
        names.collect::<Vec<_>>()
    };
    let carried = vec![("Office Face".to_owned(), "Regular".to_owned(), 864)];
    assert_eq!(fonts(&path), carried);
    assert_eq!(fonts(&copy), carried);
}

/// The layers of the document, as `[type] name`, and how many image fills they have.
async fn layers(path: &Path) -> (Vec<String>, usize) {
    let host = CachedEditorRunner::new()
        .start_session(None)
        .expect("session");
    ask(&host, "open_file", json!({ "path": path })).await;
    let found = ask(&host, "find", json!({})).await;
    let mut names = Vec::new();
    let mut images = 0;
    for layer in found.as_array().expect("layers") {
        names.push(format!(
            "{} {}",
            layer["type"].as_str().unwrap_or_default(),
            layer["name"].as_str().unwrap_or_default()
        ));
        let node = json!({ "name": "get_node", "args": { "id": layer["id"] } });
        let node = ask(&host, "tool", node).await;
        let fills = node["fills"].as_array().cloned().unwrap_or_default();
        images += fills.iter().filter(|fill| fill["type"] == "IMAGE").count();
    }
    (names, images)
}

fn copy_document(folder: &Path) -> PathBuf {
    let source = fixtures().join("pen");
    fs::create_dir_all(folder.join("library")).expect("folder");
    for name in [
        "screen.pen",
        "own.png",
        "library/ui.lib.pen",
        "library/face.png",
    ] {
        fs::copy(source.join(name), folder.join(name)).expect(name);
    }
    folder.join("screen.pen")
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_pen_document_brings_its_images_and_libraries() {
    let root = tempfile::tempdir().expect("folder");
    let root = dunce::canonicalize(root.path()).expect("folder");
    let (names, images) = layers(&copy_document(&root)).await;
    assert!(names.contains(&"RECTANGLE Bar".to_owned()), "{names:?}");
    assert_eq!(images, 2);
}

#[cfg(unix)]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_pen_document_reads_nothing_outside_its_folders() {
    let root = tempfile::tempdir().expect("folder");
    let root = dunce::canonicalize(root.path()).expect("folder");
    // Three folders down, so a library three folders up is one too far.
    let document = copy_document(&root.join("a/b/c"));
    let folder = document.parent().expect("folder");
    fs::rename(folder.join("own.png"), root.join("a/b/own.png")).expect("move");
    std::os::unix::fs::symlink(root.join("a/b/own.png"), folder.join("own.png")).expect("link");
    let text = fs::read_to_string(&document).expect("document");
    let (names, images) = layers(&document).await;
    assert!(names.contains(&"RECTANGLE Bar".to_owned()), "{names:?}");
    assert_eq!(images, 1, "an image through a link is left out");

    fs::rename(folder.join("library"), root.join("library")).expect("move");
    let far = text.replace("library/ui.lib.pen", "../../../library/ui.lib.pen");
    fs::write(&document, far).expect("document");
    let (names, images) = layers(&document).await;
    assert!(!names.contains(&"RECTANGLE Bar".to_owned()), "{names:?}");
    assert_eq!(images, 0);
}
