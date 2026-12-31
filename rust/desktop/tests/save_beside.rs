//! A document's files are made and written beside the window: the window stays free, what changes
//! meanwhile is saved next, and nothing ends before its save does.

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, Instant};

use pairdraw_desktop::document::Document;
use pairdraw_desktop::services::RecoveryStoreHandle;
use pairdraw_desktop::shell::{QueuedFilePicker, Shell};
use pairdraw_desktop::storage::LocalStorage;
use pairdraw_desktop::{App, headless_app, headless_shell, open_headless_session};
use scene_graph::types::{JsString, decode_node_patch};
use ui_theme::theme::AppTheme;

/// Long enough for autosave.
const LATER: u64 = 11_000;

fn shell() -> Rc<RefCell<Shell>> {
    headless_shell().expect("shell")
}

fn front() -> Rc<RefCell<App>> {
    headless_app().expect("app")
}

fn with<T>(run: impl FnOnce(&mut App) -> T) -> T {
    run(&mut front().borrow_mut())
}

fn draw(x: f64) {
    with(|app| app.add_rectangle(x, 0.0, 10.0, 10.0)).expect("rectangle");
}

fn unsaved() -> bool {
    with(|app| app.has_unsaved_changes())
}

fn saving() -> bool {
    let app = front();
    shell().borrow().is_saving(&app)
}

fn dispatch(id: &str) {
    assert!(shell().borrow_mut().dispatch(id), "{id} did not run");
}

/// How many layers the first page of the file has.
fn layers(path: &Path) -> usize {
    let document = Document::open(&path.to_string_lossy()).expect("a whole file");
    let page = document.first_page().expect("a page");
    document.graph().get_children(&page).len()
}

/// Layers that no two bytes of the file repeat much of, so making the file takes its time.
fn crowd(document: &mut Document, count: usize) {
    let page = document.first_page().expect("page");
    let mut seed = 0x9e37_79b9_u32;
    for _ in 0..count {
        let mut next = || {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            f64::from(seed) / f64::from(u32::MAX)
        };
        let patch = format!(
            r#"{{"name":"{:x}","x":{},"y":{},"width":{},"height":{}}}"#,
            (next() * 1e12) as u64,
            next() * 9e3,
            next() * 9e3,
            next() * 90.0 + 1.0,
            next() * 90.0 + 1.0
        );
        let patch = decode_node_patch(&patch).expect("patch");
        let _ = document.graph_mut().create_node("RECTANGLE", &page, &patch);
    }
}

/// A window with a `.fig` of `count` layers open.
fn open(name: &str, count: usize) -> PathBuf {
    let dir = std::env::temp_dir()
        .join(format!("pairdraw-beside-{}", std::process::id()))
        .join(name);
    std::fs::create_dir_all(&dir).expect("dir");
    let path = dir.join("Work.fig");
    let mut document = Document::blank().expect("document");
    crowd(&mut document, count);
    std::fs::write(&path, document.fig_bytes("Work", None).expect("bytes")).expect("write");
    open_headless_session(None, 1280.0, 900.0, AppTheme::Dark, LocalStorage::memory())
        .expect("session");
    shell().borrow().workspace.borrow_mut().recovery_store =
        RecoveryStoreHandle::with_dir(dir.join("recovery"));
    shell().borrow_mut().open_path(&path.to_string_lossy());
    assert!(!unsaved());
    path
}

/// The window has the key press back before the file is there, and not a moment later.
fn a_save_leaves_the_window_free() {
    let path = open("free", 3_000);
    let mut held = f64::MAX;
    for round in 0..5 {
        draw(f64::from(round));
        let before = std::fs::read(&path).expect("read");
        let start = Instant::now();
        dispatch("save");
        let back = start.elapsed();
        assert!(saving(), "the window waited for the file");
        shell().borrow_mut().finish_saves();
        assert_ne!(std::fs::read(&path).expect("read"), before);
        assert!(!unsaved());
        held = held.min(back.as_secs_f64() / start.elapsed().as_secs_f64());
    }
    assert!(held < 1.0, "{held}");
    eprintln!("the window is held for {:.0}% of a save", held * 100.0);
}

fn a_change_during_a_save_is_saved_next() {
    let path = open("during", 1_000);
    draw(1.0);
    dispatch("save");
    draw(2.0);
    assert!(saving());
    shell().borrow_mut().finish_saves();
    assert!(unsaved(), "the second one is in no file");
    assert_eq!(layers(&path), 1_001);
    shell().borrow_mut().advance_services_clock(LATER);
    assert!(!unsaved());
    assert_eq!(layers(&path), 1_002);
}

fn saves_follow_one_another() {
    let path = open("order", 1_000);
    for x in 1..=4 {
        draw(f64::from(x));
        dispatch("save");
    }
    shell().borrow_mut().finish_saves();
    assert!(!unsaved());
    assert_eq!(layers(&path), 1_004, "the last one is the one that stays");
}

/// The event loop hears of a save by itself, without another key press.
fn a_save_ends_on_its_own() {
    open("alone", 200);
    draw(1.0);
    dispatch("save");
    let deadline = Instant::now() + Duration::from_secs(20);
    while saving() {
        assert!(Instant::now() < deadline, "never");
        std::thread::sleep(Duration::from_millis(10));
        shell().borrow_mut().tick_services(None);
    }
    assert!(!unsaved());
}

fn closing_a_tab_waits_for_its_save() {
    let path = open("close", 1_000);
    draw(1.0);
    dispatch("save");
    draw(2.0);
    dispatch("close");
    assert_eq!(shell().borrow().workspace.borrow().document_tabs().len(), 0);
    assert_eq!(layers(&path), 1_002);
}

fn quitting_waits_for_a_save() {
    let path = open("quit", 1_000);
    draw(1.0);
    dispatch("save");
    draw(2.0);
    shell().borrow_mut().request_quit();
    assert_eq!(layers(&path), 1_002);
    assert!(!unsaved());
}

/// Another program writes the file while a save of it waits its turn.
fn a_file_changed_outside_is_not_written_over() {
    let path = open("outside", 1_000);
    with(|app| app.services.autosave.set_autosave_enabled(false));
    let mut other = Document::blank().expect("document");
    crowd(&mut other, 3);
    let theirs = other.fig_bytes("Work", None).expect("bytes");
    draw(1.0);
    std::fs::write(&path, &theirs).expect("write");
    dispatch("save");
    shell().borrow_mut().finish_saves();
    assert_eq!(std::fs::read(&path).expect("read"), theirs);
    assert!(unsaved());
}

fn a_save_that_fails_says_so() {
    let path = open("fails", 200);
    with(|app| app.services.autosave.set_autosave_enabled(false));
    draw(1.0);
    let mut picker = QueuedFilePicker::default();
    let nowhere = path.with_file_name("missing").join("Work.fig");
    picker
        .save_queue
        .push_back(nowhere.to_string_lossy().into_owned());
    shell().borrow_mut().file_picker = Box::new(picker);
    dispatch("save-as");
    shell().borrow_mut().finish_saves();
    assert!(unsaved());
    assert!(with(|app| app.services.save_failure.is_some()));
}

/// A name changed during the save is not in the file, and what the file holds is whole.
fn the_file_holds_one_moment() {
    let path = open("moment", 1_000);
    let ids: Vec<JsString> = with(|app| {
        let page = app.page_id.clone();
        app.document
            .graph()
            .get_children(&page)
            .iter()
            .cloned()
            .collect()
    });
    draw(1.0);
    dispatch("save");
    with(|app| {
        for id in &ids {
            let patch = decode_node_patch(r#"{"name":"Later"}"#).expect("patch");
            let _ = app.document.graph_mut().update_node(id, patch);
        }
    });
    shell().borrow_mut().finish_saves();
    let document = Document::open(&path.to_string_lossy()).expect("file");
    let page = document.first_page().expect("page");
    let graph = document.graph();
    let later = JsString::from("Later");
    assert!(
        graph
            .get_children(&page)
            .iter()
            .filter_map(|id| graph.node(id))
            .all(|node| node.name.value() != Some(&later))
    );
}

#[test]
fn files_are_saved_beside_the_window() {
    a_save_leaves_the_window_free();
    a_change_during_a_save_is_saved_next();
    saves_follow_one_another();
    a_save_ends_on_its_own();
    closing_a_tab_waits_for_its_save();
    quitting_waits_for_a_save();
    a_file_changed_outside_is_not_written_over();
    a_save_that_fails_says_so();
    the_file_holds_one_moment();
    let _ = std::fs::remove_dir_all(
        std::env::temp_dir().join(format!("pairdraw-beside-{}", std::process::id())),
    );
}
