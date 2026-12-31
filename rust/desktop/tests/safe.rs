//! Nothing the user or an agent made gets lost: closing, quitting, autosave, recovery copies,
//! drafts, the shared undo history and files that move while they are open.

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::time::{Duration, Instant};

use app_browser::editor::{BrowserEditor as _, ImageNodeProps};
use desktop_services::drafts::{DraftStore, DraftWriteInput, FileDraftStore, MemoryDraftStore};
use desktop_services::recovery::RecoverySnapshotInput;
use desktop_services::watch::RECENT_WRITE_MS;
use pairdraw_desktop::browser::AppBrowserEditor;
use pairdraw_desktop::mcp::DesktopMcpBridge;
use pairdraw_desktop::services::{RecoveryStoreHandle, SharedDraftStore, source_identity_for_path};
use pairdraw_desktop::shell::{FilePicker, QueuedFilePicker, Shell, key_event, windows};
use pairdraw_desktop::storage::LocalStorage;
use pairdraw_desktop::{
    App, Modifiers, PointerKind, allow_headless_windows, headless_app, headless_shell,
    headless_window, open_headless_session,
};
use pairdraw_mcp_server::{ToolCallReply, ToolCallRequest};
use scene_graph::types::{JsString, NodeField, NodePatch, NodeType, Slot};
use serde_json::{Value, json};
use slint::Model as _;
use ui_theme::theme::AppTheme;

const SAVE: i32 = 0;
const DISCARD: i32 = 1;

/// Long enough for autosave, a draft and a recovery copy.
const LATER: u64 = 11_000;

const POSTER: &str = r##"{"version":"2.8","children":[
    {"type":"rectangle","id":"r1","name":"Box","x":0,"y":0,"width":100,"height":80,"fill":"#ff0000"},
    {"type":"text","id":"t1","name":"Words","x":0,"y":300,"content":"Hello","fontSize":24,"fill":"#111111"}
]}"##;

// -- a session of its own for every scene ---------------------------------------------------------

fn temp_dir() -> PathBuf {
    std::env::temp_dir().join(format!("pairdraw-safe-{}", std::process::id()))
}

/// A window with its own folder, recovery folder and settings.
fn start(name: &str) -> PathBuf {
    let dir = temp_dir().join(name);
    std::fs::create_dir_all(&dir).expect("dir");
    open_headless_session(None, 1280.0, 900.0, AppTheme::Dark, LocalStorage::memory())
        .expect("session");
    let shell = shell();
    let shell = shell.borrow();
    shell.workspace.borrow_mut().recovery_store =
        RecoveryStoreHandle::with_dir(dir.join("recovery"));
    dir
}

fn shell() -> Rc<RefCell<Shell>> {
    headless_shell().expect("shell")
}

fn with<T>(run: impl FnOnce(&mut App) -> T) -> T {
    let app = headless_app().expect("app");
    let mut app = app.borrow_mut();
    run(&mut app)
}

fn write_poster(path: &Path) -> String {
    std::fs::write(path, POSTER).expect("write");
    path.to_string_lossy().into_owned()
}

fn open_poster(dir: &Path) -> String {
    let path = write_poster(&dir.join("Poster.pen"));
    shell().borrow_mut().open_path(&path);
    assert_eq!(with(|app| app.path.clone()).as_ref(), Some(&path));
    path
}

/// The same document kept as `.fig`, the one format an agent saves in place.
fn open_poster_fig(dir: &Path) -> String {
    open_poster(dir);
    let path = dir.join("Poster.fig").to_string_lossy().into_owned();
    with(|app| app.save_to(&path)).expect("save");
    path
}

fn autosave_off() {
    with(|app| app.services.autosave.set_autosave_enabled(false));
}

fn use_drafts() -> SharedDraftStore {
    let store: Box<dyn DraftStore> = Box::new(MemoryDraftStore::new());
    let store = Rc::new(RefCell::new(store));
    shell().borrow().workspace.borrow_mut().drafts = Some(Rc::clone(&store));
    store
}

fn draft_count(store: &SharedDraftStore) -> usize {
    store.borrow_mut().list().expect("drafts").len()
}

fn answers_save_with(path: &Path) {
    let mut picker = QueuedFilePicker::default();
    picker
        .save_queue
        .push_back(path.to_string_lossy().into_owned());
    shell().borrow_mut().file_picker = Box::new(picker);
}

fn later(ms: u64) {
    shell().borrow_mut().advance_services_clock(ms);
}

fn copies() -> Vec<String> {
    let shell = shell();
    let shell = shell.borrow();
    let copies = shell.workspace.borrow_mut().recovery_store.list_all();
    copies.into_iter().map(|copy| copy.id).collect()
}

fn active_tab() -> String {
    let shell = shell();
    let shell = shell.borrow();
    let workspace = shell.workspace.borrow();
    workspace.registry.active_tab_id().to_owned()
}

fn document_count() -> usize {
    let shell = shell();
    let shell = shell.borrow();
    shell.workspace.borrow().document_tabs().len()
}

/// Presses the X of the tab in front.
fn close() {
    let tab = active_tab();
    shell().borrow_mut().close_tab(&tab);
}

fn asked() -> bool {
    shell().borrow().unsaved_prompt_open()
}

fn answer(choice: i32) {
    shell().borrow_mut().unsaved_answer(choice);
}

fn on_disk(path: &str) -> String {
    std::fs::read_to_string(path).expect("read")
}

/// The names of the layers of the document in front.
fn layers() -> Vec<String> {
    with(|app| {
        app.document
            .graph()
            .nodes()
            .filter_map(|node| node.name.value().map(|name| name.spelled()))
            .collect()
    })
}

fn has_layer(name: &str) -> bool {
    layers().iter().any(|layer| layer == name)
}

fn layer(name: &str) -> JsString {
    with(|app| {
        app.document
            .graph()
            .nodes()
            .find(|node| node.name.value().is_some_and(|own| own.spelled() == name))
            .and_then(|node| node.id.value().cloned())
            .unwrap_or_else(|| panic!("no layer {name:?}"))
    })
}

fn rename(name: &str, next: &str) {
    let id = layer(name);
    with(|app| {
        app.document
            .graph_mut()
            .update_node(
                &id,
                NodePatch(vec![NodeField::Name(Slot::Value(JsString::from(next)))]),
            )
            .expect("rename");
    });
}

/// Types into the text layer and leaves the caret in it.
fn type_into_words(text: &str) {
    let id = layer("Words");
    with(|app| {
        let App {
            document,
            editor,
            input,
            ..
        } = app;
        input.start_text_editing(editor, document.graph(), &id);
        app.text_edited(text, text.len(), text.len()).expect("type");
        assert!(app.input.text.is_some());
    });
}

// -- an agent -------------------------------------------------------------------------------------

#[derive(Default)]
struct Agent {
    bridge: DesktopMcpBridge,
}

impl Agent {
    fn ask(&mut self, command: &str, args: Value) -> ToolCallReply {
        let shell = shell();
        let mut shell = shell.borrow_mut();
        self.bridge.handle_request(
            &mut shell,
            ToolCallRequest {
                command: command.to_owned(),
                args,
                cancelled: Arc::new(AtomicBool::new(false)),
            },
        )
    }

    fn done(&mut self, command: &str, args: Value) -> Value {
        let reply = self.ask(command, args);
        assert!(reply.ok, "{command}: {:?}", reply.error);
        reply.result.unwrap_or(Value::Null)
    }

    fn document(&mut self) -> String {
        let listed = self.done("list_documents", json!({}));
        let documents = listed["documents"].as_array().expect("documents");
        let front = documents
            .iter()
            .find(|document| document["active"] == json!(true))
            .expect("a document in front");
        front["id"].as_str().expect("id").to_owned()
    }

    fn tool(&mut self, name: &str, args: Value) -> Value {
        let document = self.document();
        self.done(
            "tool",
            json!({ "name": name, "args": args, "document_id": document }),
        )
    }

    fn draws(&mut self, name: &str) {
        self.tool(
            "create_shape",
            json!({ "type": "RECTANGLE", "x": 300, "y": 20, "width": 40, "height": 40, "name": name }),
        );
        assert!(has_layer(name), "{:?}", layers());
    }

    fn step(&mut self, direction: &str) -> ToolCallReply {
        let document = self.document();
        self.ask(direction, json!({ "document_id": document }))
    }
}

// -- 1: work in the middle of being done ----------------------------------------------------------

fn typing_is_saved_when_the_tab_closes() {
    let dir = start("typing-tab");
    let path = open_poster(&dir);
    type_into_words("A long paragraph");
    close();
    assert!(on_disk(&path).contains("A long paragraph"));
}

fn typing_is_asked_about_when_the_tab_closes() {
    let dir = start("typing-ask");
    let path = open_poster(&dir);
    autosave_off();
    type_into_words("A long paragraph");
    close();
    assert!(asked(), "a document with typed text closed without a word");
    answer(SAVE);
    assert!(on_disk(&path).contains("A long paragraph"));
}

fn typing_is_asked_about_on_quit() {
    let dir = start("typing-quit");
    open_poster(&dir);
    autosave_off();
    type_into_words("A long paragraph");
    assert!(!shell().borrow_mut().request_quit());
}

fn typing_shows_as_unsaved_and_gets_a_copy() {
    let dir = start("typing-copy");
    open_poster(&dir);
    autosave_off();
    type_into_words("A long paragraph");
    assert!(with(|app| app.has_unsaved_changes()));
    later(LATER);
    assert_eq!(copies().len(), 1);
    assert!(with(|app| app.input.text.is_some()), "typing goes on");
    // The next letter is one more change.
    let before = with(|app| app.services.recovery.persisted_version());
    with(|app| app.text_edited("A long paragraph!", 17, 17)).expect("type");
    later(LATER);
    assert_ne!(
        with(|app| app.services.recovery.persisted_version()),
        before
    );
}

fn typing_is_autosaved() {
    let dir = start("typing-autosave");
    let path = open_poster(&dir);
    type_into_words("A long paragraph");
    later(LATER);
    assert!(on_disk(&path).contains("A long paragraph"));
    assert!(!with(|app| app.has_unsaved_changes()));
}

fn a_path_being_drawn_is_asked_about() {
    let dir = start("pen");
    open_poster(&dir);
    autosave_off();
    shell().borrow_mut().set_tool("PEN");
    with(|app| {
        for (x, y) in [(300.0, 300.0), (420.0, 360.0)] {
            for kind in [PointerKind::Down, PointerKind::Up] {
                app.pointer(kind, x, y, 0, Modifiers::default())
                    .expect("pointer");
            }
        }
        assert!(app.editor.pen_active());
    });
    close();
    assert!(asked());
}

fn a_nudge_is_asked_about() {
    let dir = start("nudge");
    open_poster(&dir);
    autosave_off();
    let id = layer("Box");
    with(|app| {
        app.editor.set_selected_ids(vec![id]);
        app.editor
            .nudge_selected(app.document.graph_mut(), 1.0, 0.0)
            .expect("nudge");
    });
    close();
    assert!(asked());
}

// -- 2 and 13: one count of changes ---------------------------------------------------------------

fn an_agents_edit_is_autosaved() {
    let dir = start("agent-autosave");
    let path = open_poster(&dir);
    Agent::default().draws("Drawn");
    later(LATER);
    assert!(on_disk(&path).contains("Drawn"));
    assert!(!with(|app| app.has_unsaved_changes()));
}

fn an_agents_edit_gets_a_copy() {
    let dir = start("agent-copy");
    open_poster(&dir);
    autosave_off();
    Agent::default().draws("Drawn");
    later(LATER);
    assert_eq!(copies().len(), 1);
}

fn a_change_outside_the_history_is_autosaved_with_the_others() {
    let dir = start("marked");
    let path = open_poster(&dir);
    rename("Box", "Renamed");
    with(App::mark_changed);
    later(LATER);
    assert!(on_disk(&path).contains("Renamed"));
    with(App::mark_changed);
    with(|app| app.add_rectangle(5.0, 5.0, 10.0, 10.0)).expect("rectangle");
    later(LATER);
    assert!(
        !with(|app| app.has_unsaved_changes()),
        "autosave wrote every change"
    );
}

// -- 3: an agent discards -------------------------------------------------------------------------

fn an_agent_that_discards_leaves_a_copy() {
    let dir = start("agent-discard");
    open_poster(&dir);
    autosave_off();
    with(|app| app.add_rectangle(5.0, 5.0, 10.0, 10.0)).expect("rectangle");
    let mut agent = Agent::default();
    let document = agent.document();
    agent.done(
        "close_file",
        json!({ "document_id": document, "unsaved": "discard" }),
    );
    assert_eq!(document_count(), 0);
    assert_eq!(copies().len(), 1);
}

fn an_agent_that_discards_a_new_design_leaves_its_draft() {
    start("agent-discard-draft");
    let drafts = use_drafts();
    shell().borrow_mut().dispatch("new");
    with(|app| app.add_rectangle(5.0, 5.0, 10.0, 10.0)).expect("rectangle");
    let mut agent = Agent::default();
    let document = agent.document();
    agent.done(
        "close_file",
        json!({ "document_id": document, "unsaved": "discard" }),
    );
    assert_eq!(document_count(), 0);
    assert_eq!(draft_count(&drafts), 1);
}

// -- 4 and 5: one history -------------------------------------------------------------------------

fn an_agent_cannot_undo_past_a_reload() {
    let dir = start("agent-reload");
    let path = open_poster(&dir);
    let mut agent = Agent::default();
    agent.draws("Drawn");
    std::fs::write(&path, POSTER.replace("Box", "From disk")).expect("write");
    let tab = active_tab();
    shell().borrow_mut().check_outside_change(&tab, true);
    assert!(shell().borrow().disk_change_open());
    shell().borrow_mut().disk_change_answer(0);
    assert!(has_layer("From disk"));
    let reply = agent.step("undo");
    assert!(
        has_layer("From disk"),
        "the old document came back: {:?}",
        layers()
    );
    assert_eq!(
        reply.result.expect("a reply")["applied"],
        json!(false),
        "nothing to undo"
    );
}

fn undo_takes_back_what_an_agent_did() {
    let dir = start("shared-undo");
    open_poster(&dir);
    with(|app| app.add_rectangle(5.0, 5.0, 10.0, 10.0)).expect("rectangle");
    let own = layers().len();
    let mut agent = Agent::default();
    agent.draws("Drawn");
    let shell = shell();
    assert!(shell.borrow_mut().dispatch("edit.undo"));
    assert!(!has_layer("Drawn"));
    assert_eq!(layers().len(), own, "the user's own layer stays");
    assert!(shell.borrow_mut().dispatch("edit.redo"));
    assert!(has_layer("Drawn"));

    // A deleted layer comes back with everything it held.
    let id = layer("Box").spelled();
    agent.tool("delete_node", json!({ "id": id }));
    assert!(!has_layer("Box"));
    assert!(shell.borrow_mut().dispatch("edit.undo"));
    assert!(has_layer("Box"));
}

fn undo_takes_back_an_agents_variables() {
    let dir = start("shared-undo-variables");
    open_poster(&dir);
    let count = || with(|app| app.document.graph().vars().collections().len());
    let before = count();
    let mut agent = Agent::default();
    agent.tool("create_collection", json!({ "name": "Brand" }));
    assert_eq!(count(), before + 1);
    let shell = shell();
    assert!(shell.borrow_mut().dispatch("edit.undo"));
    assert_eq!(count(), before);
    assert!(shell.borrow_mut().dispatch("edit.redo"));
    assert_eq!(count(), before + 1);
}

fn an_agent_steps_through_the_same_history() {
    let dir = start("agent-undo");
    open_poster(&dir);
    let mut agent = Agent::default();
    let nothing = agent.step("undo").result.expect("a reply");
    assert_eq!(
        (&nothing["applied"], &nothing["label"]),
        (&json!(false), &Value::Null)
    );
    agent.draws("Drawn");
    let undone = agent.step("undo").result.expect("a reply");
    assert_eq!(
        (&undone["applied"], &undone["label"]),
        (&json!(true), &json!("Agent: create_shape"))
    );
    assert!(!has_layer("Drawn"));
    let redone = agent.step("redo").result.expect("a reply");
    assert_eq!(redone["applied"], json!(true));
    assert!(has_layer("Drawn"));

    // The user's undo of it is the agent's to redo, and the user's own step is not its to undo.
    let shell = shell();
    assert!(shell.borrow_mut().dispatch("edit.undo"));
    assert_eq!(
        agent.step("redo").result.expect("a reply")["applied"],
        json!(true)
    );
    assert!(has_layer("Drawn"));
    with(|app| app.add_rectangle(5.0, 5.0, 10.0, 10.0)).expect("rectangle");
    let refused = agent.step("undo");
    assert!(!refused.ok);
    let error = refused.error.expect("why");
    assert!(
        error.contains("was made in the editor, not through automation; undo it there"),
        "{error}"
    );
}

// -- 6 to 10: copies, drafts and failures ---------------------------------------------------------

fn dont_save_drops_the_copy_too() {
    let dir = start("dont-save");
    let path = open_poster(&dir);
    autosave_off();
    with(|app| app.add_rectangle(5.0, 5.0, 10.0, 10.0)).expect("rectangle");
    later(LATER);
    assert_eq!(copies().len(), 1);
    close();
    assert!(asked());
    answer(DISCARD);
    assert_eq!(copies(), Vec::<String>::new());
    assert_eq!(on_disk(&path), POSTER);
}

fn an_agents_save_ends_the_draft() {
    let dir = start("agent-save");
    let drafts = use_drafts();
    shell().borrow_mut().dispatch("new");
    with(|app| app.add_rectangle(5.0, 5.0, 10.0, 10.0)).expect("rectangle");
    later(LATER);
    assert_eq!(draft_count(&drafts), 1);
    let mut agent = Agent::default();
    let document = agent.document();
    agent.done(
        "save_file",
        json!({ "document_id": document, "path": dir.join("a.fig") }),
    );
    assert_eq!(draft_count(&drafts), 0);
}

fn an_agents_save_ends_older_backups() {
    let dir = start("agent-save-backup");
    let path = open_poster_fig(&dir);
    {
        let shell = shell();
        let shell = shell.borrow();
        let mut workspace = shell.workspace.borrow_mut();
        workspace
            .recovery_store
            .write(RecoverySnapshotInput {
                id: "older".to_owned(),
                document_name: "Poster".to_owned(),
                fig_bytes: vec![1, 2, 3],
                source: Some(
                    desktop_services::recovery::copy_target_source(
                        false,
                        Some(&source_identity_for_path(&path)),
                        true,
                    )
                    .flatten()
                    .expect("a file"),
                ),
            })
            .expect("write");
    }
    assert_eq!(copies(), ["older"]);
    let mut agent = Agent::default();
    agent.draws("Drawn");
    let document = agent.document();
    agent.done("save_file", json!({ "document_id": document }));
    assert_eq!(copies(), Vec::<String>::new());
}

/// Waits for what the system reports about the file, and lets the app act on it.
fn until(what: &str, done: impl Fn() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(8);
    while !done() {
        assert!(Instant::now() < deadline, "never: {what}");
        std::thread::sleep(Duration::from_millis(50));
        shell().borrow_mut().tick_services(None);
    }
}

fn recent_paths() -> Vec<String> {
    let shell = shell();
    let shell = shell.borrow();
    let documents = shell.workspace.borrow().recent_documents();
    documents
        .iter()
        .filter_map(|document| document.path().map(str::to_owned))
        .collect()
}

fn a_file_moved_away_is_not_written_again() {
    let dir = start("gone");
    let path = open_poster(&dir);
    std::thread::sleep(Duration::from_millis(300));
    later(RECENT_WRITE_MS as u64 + 200);
    let elsewhere = dir.join("elsewhere");
    std::fs::create_dir_all(&elsewhere).expect("dir");
    let toasts = || {
        let shell = shell();
        let shell = shell.borrow();
        let workspace = shell.workspace.borrow();
        let app = workspace.active_app().expect("app");
        let app = app.borrow();
        app.services.file_watcher.is_none()
    };
    std::fs::rename(&path, elsewhere.join("Poster.pen")).expect("move");
    until("the file is gone", toasts);
    with(|app| app.add_rectangle(5.0, 5.0, 10.0, 10.0)).expect("rectangle");
    later(LATER);
    shell().borrow_mut().dispatch("save");
    shell().borrow_mut().finish_saves();
    assert!(!Path::new(&path).exists(), "the old file came back");
    assert_eq!(with(|app| app.document_name()), "Poster");
    assert_eq!(recent_paths(), Vec::<String>::new());
    let next = dir.join("Next.pen");
    answers_save_with(&next);
    shell().borrow_mut().dispatch("save");
    shell().borrow_mut().finish_saves();
    assert!(next.exists(), "Save asks where");
}

fn a_restored_copy_stays_until_it_is_kept_elsewhere() {
    let dir = start("restore");
    let path = open_poster(&dir);
    autosave_off();
    with(|app| app.add_rectangle(5.0, 5.0, 10.0, 10.0)).expect("rectangle");
    let bytes = with(|app| app.export_recovery_fig_bytes()).expect("bytes");
    answer_close_without_saving();
    {
        let shell = shell();
        let shell = shell.borrow();
        let mut workspace = shell.workspace.borrow_mut();
        workspace
            .recovery_store
            .write(RecoverySnapshotInput {
                id: "crashed".to_owned(),
                document_name: "Untitled".to_owned(),
                fig_bytes: bytes,
                source: None,
            })
            .expect("write");
    }
    shell().borrow_mut().recovery_restore("crashed");
    assert_eq!(document_count(), 1);
    assert_eq!(copies(), ["crashed"], "its only copy");
    let next = Path::new(&path).with_file_name("Restored.fig");
    answers_save_with(&next);
    shell().borrow_mut().dispatch("save");
    shell().borrow_mut().finish_saves();
    assert!(next.exists());
    assert_eq!(copies(), Vec::<String>::new(), "the file keeps it now");
}

fn answer_close_without_saving() {
    close();
    if asked() {
        answer(DISCARD);
    }
}

fn a_document_that_cannot_be_written_says_so() {
    let dir = start("encode");
    let path = open_poster_fig(&dir);
    // The `.fig` writer refuses a text that holds the null character.
    rename("Box", "Bo\0x");
    with(|app| {
        app.add_rectangle(5.0, 5.0, 10.0, 10.0).expect("rectangle");
        let page = app.page_id.clone();
        assert!(
            pairdraw_desktop::encode_document_for_path(&mut app.document, &path, &page).is_err()
        );
    });
    later(LATER);
    assert!(
        with(|app| app.services.save_failure.is_some()),
        "autosave stopped without a word"
    );
    with(|app| app.services.save_failure = None);
    assert!(with(|app| app.save_to(&path)).is_err());
    assert!(with(|app| app.services.save_failure.is_some()));
}

// -- 12: a browser snapshot -----------------------------------------------------------------------

fn redo_brings_a_browser_snapshot_back() {
    let dir = start("snapshot");
    open_poster(&dir);
    with(|app| {
        let page = app.page_id.spelled();
        AppBrowserEditor::new(app).create_image_node(
            "RECTANGLE",
            &page,
            ImageNodeProps {
                name: "Snapshot".to_owned(),
                x: 10.0,
                y: 10.0,
                width: 50.0,
                height: 40.0,
                fills: Vec::new(),
                plugin_data: Vec::new(),
            },
        );
    });
    let id = layer("Snapshot");
    let shell = shell();
    assert!(shell.borrow_mut().dispatch("edit.undo"));
    assert!(!has_layer("Snapshot"));
    assert!(shell.borrow_mut().dispatch("edit.redo"));
    assert!(has_layer("Snapshot"));
    assert_eq!(layer("Snapshot"), id);
    assert!(shell.borrow_mut().dispatch("edit.undo"));
    assert!(!has_layer("Snapshot"));
}

// -- 11: the file dialogs -------------------------------------------------------------------------

fn picks_images(paths: &[&Path]) {
    let mut picker = QueuedFilePicker::default();
    picker.images_queue.push_back(
        paths
            .iter()
            .map(|path| path.to_string_lossy().into_owned())
            .collect(),
    );
    shell().borrow_mut().file_picker = Box::new(picker);
}

fn place_image_takes_several_images() {
    let dir = start("place-image");
    open_poster(&dir);
    let png = pairdraw_desktop::render::encode_rgba_png(&[200; 4 * 4 * 4], 4, 4).expect("png");
    let (one, two, svg) = (
        dir.join("One.png"),
        dir.join("Two.png"),
        dir.join("Three.svg"),
    );
    std::fs::write(&one, &png).expect("write");
    std::fs::write(&two, &png).expect("write");
    let markup = r#"<svg xmlns="http://www.w3.org/2000/svg" width="9" height="9"><rect width="9" height="9"/></svg>"#;
    std::fs::write(&svg, markup).expect("write");
    let before = layers().len();
    picks_images(&[&one, &two, &svg]);
    shell().borrow_mut().dispatch("place-image");
    assert!(layers().len() >= before + 3, "{:?}", layers());

    // A file that is no picture is named, not dropped without a word.
    let count = layers().len();
    let words = dir.join("Words.txt");
    std::fs::write(&words, "words").expect("write");
    picks_images(&[&words]);
    shell().borrow_mut().dispatch("place-image");
    picks_images(&[&dir.join("Missing.png")]);
    shell().borrow_mut().dispatch("place-image");
    assert_eq!(layers().len(), count);
}

fn the_save_dialog_keeps_the_kind_of_file() {
    use pairdraw_desktop::shell::save_filter;
    assert_eq!(save_filter("pairdraw-diagnostics.json").1, "json");
    assert_eq!(save_filter("Hero.png").1, "png");
    assert_eq!(save_filter("Poster.fig").1, "fig");
    assert_eq!(save_filter("Poster").1, "fig");
}

// -- quitting from outside ------------------------------------------------------------------------

fn the_system_asks_before_it_ends_the_app() {
    let dir = start("terminate");
    let path = open_poster(&dir);
    assert!(windows::may_terminate(), "nothing to ask");
    type_into_words("A long paragraph");
    assert!(windows::may_terminate(), "autosave wrote it");
    assert!(on_disk(&path).contains("A long paragraph"));
    autosave_off();
    with(|app| app.add_rectangle(5.0, 5.0, 10.0, 10.0)).expect("rectangle");
    assert!(
        !windows::may_terminate(),
        "the unsaved question comes first"
    );
    assert_eq!(document_count(), 1);
}

fn an_open_path_is_asked_about() {
    let dir = start("path");
    open_poster(&dir);
    shell().borrow_mut().set_tool("PEN");
    let press = |x: f64, y: f64| {
        with(|app| {
            for kind in [PointerKind::Down, PointerKind::Up] {
                app.pointer(kind, x, y, 0, Modifiers::default())
                    .expect("pointer");
            }
        });
    };
    for (x, y) in [(300.0, 300.0), (420.0, 360.0), (500.0, 300.0)] {
        press(x, y);
    }
    let id = with(|app| {
        let App {
            document,
            editor,
            input,
            ..
        } = app;
        input
            .finish_pen(editor, document.graph_mut(), false)
            .expect("path");
        app.editor.state.selected_ids[0].clone()
    });
    let saved = with(|app| {
        app.mark_saved();
        app.services.autosave.set_autosave_enabled(false);
        app.document
            .graph()
            .node(&id)
            .expect("layer")
            .x
            .value()
            .copied()
    });
    let press = |key: &str| {
        let event = key_event(key, false, false, false, false, false);
        let shell = shell();
        let mut shell = shell.borrow_mut();
        assert!(
            shell.canvas_key(&event) || shell.key_pressed(&event),
            "{key:?}"
        );
    };
    press("\n");
    with(|app| {
        assert!(app.path_open());
        let path = app.input.gesture.node_edit.as_mut().expect("path");
        path.selected_vertices.insert(0);
    });
    press("\u{F702}");
    assert_eq!(
        with(|app| app
            .document
            .graph()
            .node(&id)
            .expect("layer")
            .x
            .value()
            .copied()),
        saved,
        "still being edited"
    );
    close();
    assert!(asked());
}

// -- 14: autosave before the question -------------------------------------------------------------

fn closing_at_once_saves_without_asking() {
    let dir = start("close-at-once");
    let path = open_poster(&dir);
    with(|app| app.add_rectangle(5.0, 5.0, 10.0, 10.0)).expect("rectangle");
    close();
    assert!(!asked());
    assert_eq!(document_count(), 0);
    assert_ne!(on_disk(&path), POSTER);
}

// -- 15: damaged copies ---------------------------------------------------------------------------

fn a_damaged_copy_does_not_hide_the_others() {
    let dir = start("damaged");
    let mut store = RecoveryStoreHandle::with_dir(dir.join("recovery"));
    store
        .write(RecoverySnapshotInput {
            id: "good".to_owned(),
            document_name: "Good".to_owned(),
            fig_bytes: vec![1, 2, 3],
            source: None,
        })
        .expect("write");
    std::fs::write(dir.join("recovery/bad.0.json"), "{ cut off").expect("write");
    let ids: Vec<String> = store.list_all().into_iter().map(|copy| copy.id).collect();
    assert_eq!(ids, ["good"]);

    let mut drafts = FileDraftStore::new(desktop_services::WriteRoots {
        data: dir.join("data"),
        ..desktop_services::WriteRoots::for_home(&dir)
    });
    drafts
        .write(DraftWriteInput {
            id: "good".to_owned(),
            name: "Good".to_owned(),
            fig_bytes: vec![1, 2, 3],
        })
        .expect("write");
    std::fs::write(drafts.dir().join("bad.0.json"), "{ cut off").expect("write");
    let ids: Vec<String> = drafts
        .list()
        .expect("list")
        .into_iter()
        .map(|draft| draft.id)
        .collect();
    assert_eq!(ids, ["good"]);
}

// -- 16: a renamed file ---------------------------------------------------------------------------

fn a_renamed_file_keeps_its_backup() {
    let dir = start("renamed");
    let path = open_poster(&dir);
    autosave_off();
    std::thread::sleep(Duration::from_millis(300));
    later(RECENT_WRITE_MS as u64 + 200);
    let next = dir.join("Banner.pen");
    std::fs::rename(&path, &next).expect("rename");
    until("the file moved", || {
        with(|app| {
            app.path
                .as_deref()
                .is_some_and(|path| path.ends_with("Banner.pen"))
        })
    });
    assert_eq!(with(|app| app.document_name()), "Banner");
    with(|app| app.add_rectangle(5.0, 5.0, 10.0, 10.0)).expect("rectangle");
    later(LATER);
    let now = with(|app| app.path.clone()).expect("path");
    let shell = shell();
    let shell = shell.borrow();
    let backup = shell
        .workspace
        .borrow_mut()
        .recovery_store
        .take_file_backup(&source_identity_for_path(&now));
    assert!(backup.is_some(), "the backup belongs to the new name");
    let recent = shell.workspace.borrow().recent_documents();
    let recent: Vec<&str> = recent.iter().filter_map(|entry| entry.path()).collect();
    assert_eq!(recent, [now.as_str()]);
}

// -- 17: one tab for one file ---------------------------------------------------------------------

fn an_agent_does_not_open_a_file_twice() {
    let dir = start("agent-open");
    allow_headless_windows(true);
    open_poster(&dir);
    let link = temp_dir().join("agent-open-link");
    #[cfg(unix)]
    std::os::unix::fs::symlink(&dir, &link).expect("link");
    #[cfg(windows)]
    std::os::windows::fs::symlink_dir(&dir, &link).expect("link");
    let other_spelling = link.join("Poster.pen");
    let mut agent = Agent::default();
    agent.done("open_file", json!({ "path": other_spelling }));
    assert_eq!(document_count(), 1);

    // A file another window shows is not opened here.
    let second = windows::open_window().expect("a window");
    let second = windows::get(&second).expect("the new window");
    let reply = agent.bridge.handle_request(
        &mut second.shell.borrow_mut(),
        ToolCallRequest {
            command: "open_file".to_owned(),
            args: json!({ "path": dir.join("Poster.pen") }),
            cancelled: Arc::new(AtomicBool::new(false)),
        },
    );
    assert_eq!(second.workspace.borrow().document_tabs().len(), 0);
    assert!(reply.ok, "{:?}", reply.error);
}

/// `handleOpenFile`: the tab an agent's open made is its own to close; one that was there stays the person's.
fn an_agent_closes_only_the_tab_it_opened() {
    let dir = start("agent-close");
    let theirs = open_poster(&dir);
    let own = write_poster(&dir.join("Own.pen"));
    let mut agent = Agent::default();
    let session = |id: &str| json!({ "session": id, "kind": "mcp" });
    agent.done("open_file", json!({ "path": own, "agent": session("a") }));
    assert_eq!(document_count(), 2);
    agent.done("close_file", json!({ "agent": session("a") }));
    assert_eq!(document_count(), 1);

    agent.done(
        "open_file",
        json!({ "path": theirs, "agent": session("b") }),
    );
    let reply = agent.ask("close_file", json!({ "agent": session("b") }));
    assert!(!reply.ok);
    let error = format!("{:?}", reply.error);
    assert!(error.contains("did not open that document"), "{error}");
    assert_eq!(document_count(), 1);
}

// -- 18: Reload -----------------------------------------------------------------------------------

fn reload_drops_the_rejected_copy_and_keeps_the_preference() {
    let dir = start("reload");
    let path = open_poster(&dir);
    autosave_off();
    with(|app| app.add_rectangle(5.0, 5.0, 10.0, 10.0)).expect("rectangle");
    later(LATER);
    assert_eq!(copies().len(), 1);
    let reload = |name: &str| {
        std::fs::write(&path, POSTER.replace("Box", name)).expect("write");
        let tab = active_tab();
        shell().borrow_mut().check_outside_change(&tab, true);
        if shell().borrow().disk_change_open() {
            shell().borrow_mut().disk_change_answer(0);
        }
        assert!(has_layer(name));
    };
    reload("From disk");
    assert_eq!(copies(), Vec::<String>::new());

    {
        let shell = shell();
        let shell = shell.borrow();
        let mut workspace = shell.workspace.borrow_mut();
        workspace.preferences.preferences["recovery"]["enabled"] = json!(false);
        workspace.sync_recovery_preference();
    }
    reload("Again from disk");
    with(|app| app.add_rectangle(5.0, 5.0, 10.0, 10.0)).expect("rectangle");
    later(LATER);
    assert_eq!(copies(), Vec::<String>::new());
}

// -- 20: a save by hand looks at the disk ----------------------------------------------------------

/// Another program writes a layer of its own into the file.
fn changed_outside(path: &str, name: &str) {
    std::fs::write(path, POSTER.replace("Box", name)).expect("write");
}

fn draw() {
    with(|app| app.add_rectangle(5.0, 5.0, 10.0, 10.0)).expect("rectangle");
}

fn unsaved() -> bool {
    with(|app| app.has_unsaved_changes())
}

fn save_asks_when_the_file_just_changed() {
    let dir = start("save-changed");
    let path = open_poster(&dir);
    autosave_off();
    let asks = || {
        draw();
        changed_outside(&path, "Theirs");
        shell().borrow_mut().dispatch("save");
        shell().borrow_mut().finish_saves();
        assert!(on_disk(&path).contains("Theirs"), "overwritten");
        assert!(shell().borrow().disk_change_open());
        assert!(unsaved());
        // Asking for the save again answers nothing.
        shell().borrow_mut().dispatch("save");
        shell().borrow_mut().finish_saves();
        assert!(on_disk(&path).contains("Theirs"), "overwritten");
    };
    asks();
    shell().borrow_mut().disk_change_answer(1);
    shell().borrow_mut().finish_saves();
    assert!(!shell().borrow().disk_change_open());
    assert!(!on_disk(&path).contains("Theirs"), "mine is saved");
    assert!(!unsaved());
    // Right after a save of our own too.
    asks();
    shell().borrow_mut().disk_change_answer(0);
    assert!(has_layer("Theirs"));
    assert!(!unsaved());
    draw();
    shell().borrow_mut().dispatch("save");
    shell().borrow_mut().finish_saves();
    assert!(!unsaved());
    assert!(!shell().borrow().disk_change_open());
}

fn save_without_changes_takes_the_file_as_it_is() {
    let dir = start("save-clean");
    let path = open_poster(&dir);
    changed_outside(&path, "Theirs");
    shell().borrow_mut().dispatch("save");
    shell().borrow_mut().finish_saves();
    assert!(on_disk(&path).contains("Theirs"));
    assert!(has_layer("Theirs"));
}

fn save_on_closing_asks_when_the_file_just_changed() {
    let dir = start("save-changed-close");
    let path = open_poster(&dir);
    autosave_off();
    draw();
    close();
    assert!(asked());
    changed_outside(&path, "Theirs");
    answer(SAVE);
    assert!(on_disk(&path).contains("Theirs"), "overwritten");
    assert_eq!(document_count(), 1);
    assert!(shell().borrow().disk_change_open());
}

fn an_agents_save_does_not_overwrite_a_change() {
    let dir = start("agent-save-changed");
    let path = open_poster_fig(&dir);
    autosave_off();
    let mut agent = Agent::default();
    agent.draws("Mine");
    let theirs = b"written by another program";
    std::fs::write(&path, theirs).expect("write");
    let reply = agent.ask("save_file", json!({}));
    assert!(!reply.ok, "{:?}", reply.result);
    assert_eq!(std::fs::read(&path).expect("read"), theirs);
    assert!(shell().borrow().disk_change_open());
    shell().borrow_mut().disk_change_answer(1);
    let kept = agent.ask("save_file", json!({}));
    assert!(kept.ok, "{:?}", kept.error);
    assert_ne!(std::fs::read(&path).expect("read"), theirs);
}

// -- 21: a file deleted while it is open -----------------------------------------------------------

fn no_file() -> bool {
    with(|app| app.path.is_none())
}

fn a_deleted_file_leaves_the_document_unsaved() {
    let dir = start("deleted");
    let store = use_drafts();
    let path = open_poster(&dir);
    std::thread::sleep(Duration::from_millis(300));
    later(RECENT_WRITE_MS as u64 + 200);
    assert!(!unsaved());
    std::fs::remove_file(&path).expect("delete");
    until("the file is gone", no_file);
    assert!(unsaved());
    later(LATER);
    assert_eq!(copies().len(), 1, "a copy until it is saved");
    assert!(!shell().borrow_mut().request_quit());
    answer(2);
    close();
    assert!(asked());
    let next = dir.join("Next.pen");
    answers_save_with(&next);
    answer(SAVE);
    assert!(next.exists());
    assert_eq!(document_count(), 0);
    assert_eq!(draft_count(&store), 0);
}

fn closing_right_after_the_file_was_deleted_asks() {
    let dir = start("deleted-close");
    let path = open_poster(&dir);
    std::fs::remove_file(&path).expect("delete");
    close();
    assert!(asked());
    answer(2);
    assert!(!shell().borrow_mut().request_quit());
}

fn an_agent_closing_after_the_file_was_deleted_is_told() {
    let dir = start("deleted-agent");
    let path = open_poster(&dir);
    let mut agent = Agent::default();
    let document = agent.document();
    std::fs::remove_file(&path).expect("delete");
    let reply = agent.ask("close_file", json!({ "document_id": document }));
    assert!(!reply.ok);
    assert_eq!(document_count(), 1);
}

fn a_file_deleted_right_after_a_save_is_noticed() {
    let dir = start("deleted-saved");
    let path = open_poster(&dir);
    std::thread::sleep(Duration::from_millis(300));
    draw();
    shell().borrow_mut().dispatch("save");
    shell().borrow_mut().finish_saves();
    std::fs::remove_file(&path).expect("delete");
    until("the file is gone", no_file);
    assert!(unsaved());
}

/// The number of a deleted file goes to the next new one on ext4, as when git changes the branch.
fn save_leaves_another_new_file_alone() {
    let dir = start("number-taken");
    let path = open_poster(&dir);
    autosave_off();
    draw();
    let other = dir.join("Other.pen").to_string_lossy().into_owned();
    std::fs::remove_file(&path).expect("remove");
    changed_outside(&other, "Theirs");
    let next = dir.join("Next.pen");
    answers_save_with(&next);
    shell().borrow_mut().dispatch("save");
    shell().borrow_mut().finish_saves();
    assert!(on_disk(&other).contains("Theirs"), "overwritten");
    assert!(next.exists(), "Save asks where");
}

/// A change of the file goes with it when it is renamed.
fn save_asks_when_the_file_was_changed_and_renamed() {
    let dir = start("changed-renamed");
    let path = open_poster(&dir);
    autosave_off();
    std::thread::sleep(Duration::from_millis(300));
    draw();
    changed_outside(&path, "Theirs");
    shell().borrow_mut().dispatch("save");
    shell().borrow_mut().finish_saves();
    assert!(shell().borrow().disk_change_open());
    let next = dir.join("Next.pen").to_string_lossy().into_owned();
    later(RECENT_WRITE_MS as u64 + 200);
    std::fs::rename(&path, &next).expect("rename");
    until("the new name", || {
        with(|app| app.path.as_deref() == Some(next.as_str()))
    });
    shell().borrow_mut().dispatch("save");
    shell().borrow_mut().finish_saves();
    assert!(on_disk(&next).contains("Theirs"), "overwritten");
    assert!(unsaved());
}

fn save_asks_where_when_the_file_is_gone() {
    let dir = start("deleted-save");
    let path = open_poster(&dir);
    autosave_off();
    draw();
    std::fs::remove_file(&path).expect("delete");
    let next = dir.join("Next.pen");
    answers_save_with(&next);
    shell().borrow_mut().dispatch("save");
    shell().borrow_mut().finish_saves();
    assert!(!Path::new(&path).exists(), "the old file came back");
    assert!(next.exists());
    assert!(!unsaved());
}

// -- 22: a draft that cannot be kept ---------------------------------------------------------------

/// A store on a disk that is full while `full` holds.
struct FullDisk {
    full: Rc<std::cell::Cell<bool>>,
    kept: MemoryDraftStore,
}

impl DraftStore for FullDisk {
    fn list(&mut self) -> std::io::Result<Vec<desktop_services::drafts::DraftMeta>> {
        self.kept.list()
    }
    fn read(
        &mut self,
        id: &str,
    ) -> std::io::Result<Option<desktop_services::drafts::DraftSnapshot>> {
        self.kept.read(id)
    }
    fn write(
        &mut self,
        input: DraftWriteInput,
    ) -> std::io::Result<desktop_services::drafts::DraftMeta> {
        if self.full.get() {
            return Err(std::io::ErrorKind::StorageFull.into());
        }
        self.kept.write(input)
    }
    fn exists(&mut self, id: &str) -> std::io::Result<bool> {
        self.kept.exists(id)
    }
    fn remove(&mut self, id: &str) -> std::io::Result<()> {
        self.kept.remove(id)
    }
    fn clear(&mut self) -> std::io::Result<()> {
        self.kept.clear()
    }
}

fn a_draft_that_cannot_be_kept_says_so() {
    start("draft-full");
    let window = pairdraw_desktop::headless_window().expect("window");
    let full = Rc::new(std::cell::Cell::new(true));
    let store: Box<dyn DraftStore> = Box::new(FullDisk {
        full: Rc::clone(&full),
        kept: MemoryDraftStore::new(),
    });
    let store = Rc::new(RefCell::new(store));
    shell().borrow().workspace.borrow_mut().drafts = Some(Rc::clone(&store));
    shell().borrow_mut().dispatch("new");
    draw();
    later(LATER);
    assert!(window.get_save_failure_visible(), "not a word");
    let said = window.get_save_failure_heading();
    assert!(said.contains("the disk is full"), "{said}");
    close();
    assert!(asked());
    answer(2);
    // Try again.
    full.set(false);
    shell().borrow_mut().save_failure_action(2);
    assert!(!window.get_save_failure_visible());
    assert_eq!(draft_count(&store), 1);
    assert!(!unsaved());
    // The next change that finds room ends the message as well.
    full.set(true);
    draw();
    later(LATER);
    assert!(window.get_save_failure_visible());
    full.set(false);
    draw();
    later(LATER);
    assert!(!window.get_save_failure_visible());
}

// -- 23: a nudge is a step of its own --------------------------------------------------------------

/// The ids of the layers of a type; a page can have the name of its first layer.
fn of_type(kind: &NodeType) -> Vec<JsString> {
    with(|app| {
        let nodes = app.document.graph().nodes();
        nodes
            .filter(|node| node.type_.value() == Some(kind))
            .filter_map(|node| node.id.value().cloned())
            .collect()
    })
}

fn box_x() -> f64 {
    let id = of_type(&NodeType::Rectangle)[0].clone();
    with(|app| {
        let node = app.document.graph().node(&id).expect("layer");
        node.x.value().copied().expect("x")
    })
}

fn key(text: &str) {
    let event = key_event(text, false, false, false, false, false);
    assert!(shell().borrow_mut().key_pressed(&event), "{text:?}");
}

/// Two arrow keys, `next` before the pause that ends them, and undo.
fn nudged_before(name: &str, next: fn()) {
    let dir = start(name);
    open_poster(&dir);
    let mut ids = of_type(&NodeType::Rectangle);
    ids.extend(of_type(&NodeType::Text));
    assert_eq!(ids.len(), 2);
    with(|app| app.editor.set_selected_ids(ids));
    let steps = |app: &mut App| app.editor.undo.changes();
    let before = with(steps);
    key("\u{F703}");
    key("\u{F703}");
    assert_eq!(box_x(), 2.0);
    next();
    assert_eq!(with(steps), before + 2, "the nudges are one step");
    shell().borrow_mut().dispatch("edit.undo");
    assert_eq!(box_x(), 2.0, "back before the second step");
    shell().borrow_mut().dispatch("edit.undo");
    assert_eq!(box_x(), 0.0, "back before the nudges");
    shell().borrow_mut().dispatch("edit.redo");
    assert_eq!(box_x(), 2.0);
}

fn delete_after_a_nudge() {
    nudged_before("nudge-delete", || {
        key("\u{7f}");
        assert!(of_type(&NodeType::Rectangle).is_empty());
    });
}

fn group_after_a_nudge() {
    nudged_before("nudge-group", || {
        shell().borrow_mut().dispatch("selection.group");
        assert_eq!(of_type(&NodeType::Group).len(), 1);
    });
}

fn an_opacity_key_after_a_nudge() {
    nudged_before("nudge-opacity", || key("5"));
}

fn an_agents_edit_after_a_nudge() {
    nudged_before("nudge-agent", || Agent::default().draws("Agent"));
}

fn a_panels_edit_after_a_nudge() {
    use slint::winit_030::winit::event::{DeviceId, ElementState, MouseButton, WindowEvent};
    nudged_before("nudge-panel", || {
        let press = WindowEvent::MouseInput {
            device_id: DeviceId::dummy(),
            state: ElementState::Pressed,
            button: MouseButton::Left,
        };
        pairdraw_desktop::shell::nudge_window_event(&shell(), &press);
        with(|app| app.add_rectangle(5.0, 5.0, 10.0, 10.0)).expect("rectangle");
    });
}

// -- 25: the clock ---------------------------------------------------------------------------------

/// The app's timer hands over a clock that nobody can set: the time that passed is all it takes.
fn autosave_follows_the_steady_clock() {
    let dir = start("clock");
    let path = open_poster(&dir);
    let now = Instant::now();
    shell().borrow_mut().tick_services(Some(now));
    draw();
    shell().borrow_mut().tick_services(Some(now));
    assert_eq!(on_disk(&path), POSTER);
    shell()
        .borrow_mut()
        .tick_services(Some(now + Duration::from_secs(4)));
    assert_ne!(on_disk(&path), POSTER);
}

// -- 26: a recovery copy that cannot be written ----------------------------------------------------

fn a_recovery_copy_that_fails_is_told_and_tried_again() {
    let dir = start("copy-fails");
    open_poster(&dir);
    autosave_off();
    let window = pairdraw_desktop::headless_window().expect("window");
    let told = || {
        let toasts = window.get_toasts();
        toasts
            .iter()
            .filter(|toast| toast.message.contains("recovery copy"))
            .count()
    };
    // A file where the folder of the copies goes.
    let blocked = dir.join("blocked");
    std::fs::write(&blocked, "").expect("write");
    shell().borrow().workspace.borrow_mut().recovery_store =
        RecoveryStoreHandle::with_dir(blocked.clone());
    draw();
    later(LATER);
    assert_eq!(told(), 1, "not a word");
    later(60_000);
    assert_eq!(told(), 1, "said once");
    std::fs::remove_file(&blocked).expect("remove");
    later(60_000);
    assert_eq!(copies().len(), 1, "without another edit");
}

// -- 24: Save As opens beside the document ---------------------------------------------------------

struct AskedFolders(Rc<RefCell<Vec<Option<PathBuf>>>>);

impl FilePicker for AskedFolders {
    fn pick_open(&mut self) -> Option<String> {
        None
    }
    fn pick_save(&mut self, _name: &str) -> Option<String> {
        None
    }
    fn pick_save_document(&mut self, _name: &str, folder: Option<&Path>) -> Option<String> {
        self.0.borrow_mut().push(folder.map(Path::to_path_buf));
        None
    }
}

fn save_as_opens_beside_the_document() {
    let dir = start("save-as-folder");
    let asked = Rc::new(RefCell::new(Vec::new()));
    shell().borrow_mut().file_picker = Box::new(AskedFolders(Rc::clone(&asked)));
    shell().borrow_mut().dispatch("new");
    shell().borrow_mut().dispatch("save-as");
    shell().borrow_mut().finish_saves();
    open_poster(&dir);
    shell().borrow_mut().dispatch("save-as");
    shell().borrow_mut().finish_saves();
    assert_eq!(*asked.borrow(), [None, Some(dir)]);
}

// -- all of it ------------------------------------------------------------------------------------

/// Slint's testing platform belongs to one thread, so the scenes run one after another in a single
/// test; every failing one is named.
// -- 22: undone back to what the file holds ----------------------------------------------------------

fn undo() {
    shell().borrow_mut().dispatch("edit.undo");
}

fn redo() {
    shell().borrow_mut().dispatch("edit.redo");
}

fn undoing_every_change_leaves_nothing_to_save() {
    let dir = start("undone");
    let path = open_poster(&dir);
    autosave_off();
    for x in [5.0, 25.0] {
        with(|app| app.add_rectangle(x, 5.0, 10.0, 10.0)).expect("rectangle");
    }
    undo();
    assert!(unsaved(), "one is left");
    undo();
    assert!(!unsaved(), "as the file has it");
    redo();
    assert!(unsaved(), "back again");
    shell().borrow_mut().dispatch("save");
    shell().borrow_mut().finish_saves();
    assert!(!unsaved());
    undo();
    assert!(unsaved(), "the file has the one that is undone");
    redo();
    assert!(!unsaved());
    // Another step in the place of an undone one is not the one that was saved.
    undo();
    with(|app| app.add_rectangle(45.0, 5.0, 10.0, 10.0)).expect("rectangle");
    assert!(unsaved());
    close();
    assert!(asked());
    answer(DISCARD);
    assert!(Path::new(&path).exists());
}

fn undo_after_an_autosave_is_saved_too() {
    let dir = start("undone-autosave");
    let path = open_poster(&dir);
    with(|app| app.add_rectangle(5.0, 5.0, 10.0, 10.0)).expect("rectangle");
    later(LATER);
    assert!(!unsaved());
    let with_it = on_disk(&path);
    undo();
    assert!(unsaved());
    later(LATER);
    assert!(!unsaved());
    assert_ne!(on_disk(&path), with_it, "the file has it no more");
}

fn undo_does_not_hide_a_change_it_cannot_take_back() {
    let dir = start("undone-outside");
    open_poster(&dir);
    autosave_off();
    with(|app| app.add_rectangle(5.0, 5.0, 10.0, 10.0)).expect("rectangle");
    with(App::mark_changed);
    undo();
    assert!(unsaved());
}

fn undoing_an_agents_change_leaves_nothing_to_save() {
    let dir = start("undone-agent");
    open_poster(&dir);
    autosave_off();
    Agent::default().draws("Drawn");
    assert!(unsaved());
    undo();
    assert!(!unsaved());
}

fn undoing_typed_text_leaves_nothing_to_save() {
    let dir = start("undone-typing");
    open_poster(&dir);
    autosave_off();
    type_into_words("Hello there");
    assert!(unsaved());
    later(LATER);
    assert!(unsaved(), "a copy is not the file");
    with(App::commit_text).expect("commit");
    assert!(unsaved());
    undo();
    assert!(!unsaved());
}

/// The tab's dot and the star in the window's title, as they are on screen.
fn marks() -> (bool, bool) {
    let window = headless_window().expect("window");
    let active = window.get_tabs().iter().find(|tab| tab.active);
    (
        active.expect("a tab").dirty,
        window.get_window_title().contains('*'),
    )
}

fn the_tab_and_the_title_are_marked_together() {
    let dir = start("undone-marks");
    open_poster(&dir);
    autosave_off();
    assert_eq!(marks(), (false, false));
    shell().borrow_mut().set_tool("RECTANGLE");
    for (kind, at) in [
        (PointerKind::Down, 500.0),
        (PointerKind::Move, 560.0),
        (PointerKind::Up, 560.0),
    ] {
        shell()
            .borrow_mut()
            .canvas_pointer(kind, at, at, 0, Modifiers::default());
    }
    assert_eq!(marks(), (true, true), "drawn");
    undo();
    assert_eq!(marks(), (false, false), "undone");
    redo();
    assert_eq!(marks(), (true, true), "redone");
}

#[test]
fn nothing_made_is_lost() {
    std::fs::create_dir_all(temp_dir()).expect("dir");
    let scenes: &[(&str, fn())] = &[
        ("01 typing, tab", typing_is_saved_when_the_tab_closes),
        ("01 typing, ask", typing_is_asked_about_when_the_tab_closes),
        ("01 typing, quit", typing_is_asked_about_on_quit),
        ("01 typing, copy", typing_shows_as_unsaved_and_gets_a_copy),
        ("01 typing, autosave", typing_is_autosaved),
        ("01 pen", a_path_being_drawn_is_asked_about),
        ("01 nudge", a_nudge_is_asked_about),
        ("02 agent, autosave", an_agents_edit_is_autosaved),
        ("02 agent, copy", an_agents_edit_gets_a_copy),
        (
            "13 one count",
            a_change_outside_the_history_is_autosaved_with_the_others,
        ),
        ("03 discard", an_agent_that_discards_leaves_a_copy),
        (
            "03 discard, draft",
            an_agent_that_discards_a_new_design_leaves_its_draft,
        ),
        ("04 reload", an_agent_cannot_undo_past_a_reload),
        ("05 user undo", undo_takes_back_what_an_agent_did),
        ("05 variables", undo_takes_back_an_agents_variables),
        ("05 agent undo", an_agent_steps_through_the_same_history),
        ("06 don't save", dont_save_drops_the_copy_too),
        ("07 save, draft", an_agents_save_ends_the_draft),
        ("07 save, backups", an_agents_save_ends_older_backups),
        ("08 gone", a_file_moved_away_is_not_written_again),
        (
            "09 restore",
            a_restored_copy_stays_until_it_is_kept_elsewhere,
        ),
        ("10 encode", a_document_that_cannot_be_written_says_so),
        ("12 snapshot", redo_brings_a_browser_snapshot_back),
        ("01 open path", an_open_path_is_asked_about),
        ("11 place", place_image_takes_several_images),
        ("11 dialogs", the_save_dialog_keeps_the_kind_of_file),
        ("19 system quit", the_system_asks_before_it_ends_the_app),
        ("14 close at once", closing_at_once_saves_without_asking),
        ("15 damaged", a_damaged_copy_does_not_hide_the_others),
        ("16 renamed", a_renamed_file_keeps_its_backup),
        ("17 agent closes", an_agent_closes_only_the_tab_it_opened),
        ("17 twice", an_agent_does_not_open_a_file_twice),
        (
            "18 reload",
            reload_drops_the_rejected_copy_and_keeps_the_preference,
        ),
        ("20 save, changed", save_asks_when_the_file_just_changed),
        (
            "20 save, clean",
            save_without_changes_takes_the_file_as_it_is,
        ),
        (
            "20 save, closing",
            save_on_closing_asks_when_the_file_just_changed,
        ),
        ("22 undone", undoing_every_change_leaves_nothing_to_save),
        ("22 undone, autosave", undo_after_an_autosave_is_saved_too),
        (
            "22 undone, outside",
            undo_does_not_hide_a_change_it_cannot_take_back,
        ),
        (
            "22 undone, agent",
            undoing_an_agents_change_leaves_nothing_to_save,
        ),
        (
            "22 undone, marks",
            the_tab_and_the_title_are_marked_together,
        ),
        (
            "22 undone, typing",
            undoing_typed_text_leaves_nothing_to_save,
        ),
        ("20 save, agent", an_agents_save_does_not_overwrite_a_change),
        ("21 deleted", a_deleted_file_leaves_the_document_unsaved),
        (
            "21 deleted, close",
            closing_right_after_the_file_was_deleted_asks,
        ),
        (
            "21 deleted, agent",
            an_agent_closing_after_the_file_was_deleted_is_told,
        ),
        (
            "21 deleted, saved",
            a_file_deleted_right_after_a_save_is_noticed,
        ),
        ("21 deleted, save", save_asks_where_when_the_file_is_gone),
        ("21 number taken, save", save_leaves_another_new_file_alone),
        (
            "21 changed, renamed, save",
            save_asks_when_the_file_was_changed_and_renamed,
        ),
        ("22 draft", a_draft_that_cannot_be_kept_says_so),
        ("23 nudge, delete", delete_after_a_nudge),
        ("23 nudge, group", group_after_a_nudge),
        ("23 nudge, opacity", an_opacity_key_after_a_nudge),
        ("23 nudge, agent", an_agents_edit_after_a_nudge),
        ("23 nudge, panel", a_panels_edit_after_a_nudge),
        ("25 clock", autosave_follows_the_steady_clock),
        (
            "26 copy",
            a_recovery_copy_that_fails_is_told_and_tried_again,
        ),
        ("24 save as", save_as_opens_beside_the_document),
    ];
    let only = std::env::var("SAFE_ONLY").unwrap_or_default();
    let failed: Vec<&str> = scenes
        .iter()
        .filter(|(name, _)| name.contains(&only))
        .filter(|(_, scene)| std::panic::catch_unwind(scene).is_err())
        .map(|(name, _)| *name)
        .collect();
    std::fs::remove_dir_all(temp_dir()).expect("clean");
    assert!(failed.is_empty(), "failed: {failed:#?}");
}
