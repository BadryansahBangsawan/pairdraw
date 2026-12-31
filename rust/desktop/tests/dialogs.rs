//! Nothing of the app is borrowed while a dialog of the system is open. On a Mac the dialog runs a loop in which
//! Slint's display clock goes on: it fires timers, runs change handlers and draws, and each of them borrows the shell,
//! the workspace and the documents. The picker of this test does the same while it is "open".

use std::cell::RefCell;
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::time::{Duration, Instant};

use i_slint_backend_testing::mock_elapsed_time;
use pairdraw_desktop::mcp::DesktopMcpBridge;
use pairdraw_desktop::shell::agents::{forget_everyone, set_clock};
use pairdraw_desktop::shell::dialogs::dialog_open;
use pairdraw_desktop::shell::{FilePicker, Shell, ToastTone, WindowState, windows};
use pairdraw_desktop::storage::LocalStorage;
use pairdraw_desktop::{
    AgentsUi, ContextMenuUi, ExportUi, HomeUi, Paint, Props, U4, Vars, allow_headless_windows,
    headless_app, headless_exited, headless_shell, headless_window, open_headless_session,
};
use pairdraw_mcp_server::ToolCallRequest;
use scene_graph::scene::variables::VarType;
use serde_json::{Value, json};
use slint::ComponentHandle as _;
use slint::winit_030::winit::event::WindowEvent;
use slint::winit_030::winit::keyboard::ModifiersState;
use ui_theme::theme::AppTheme;

const SAVE: i32 = 0;

/// A dialog that stays open for as long as the agent's label pulses, and longer than the app's services wait.
#[derive(Clone, Default)]
struct Dialog {
    asked: Rc<RefCell<Vec<String>>>,
    /// What the person picks, dialog after dialog; none left is Cancel.
    answers: Rc<RefCell<VecDeque<PathBuf>>>,
}

impl Dialog {
    fn opens(&self, what: &str) -> Vec<String> {
        assert!(dialog_open());
        for window in windows::all() {
            assert!(window.shell.try_borrow_mut().is_ok(), "{what}: the shell");
            let workspace = window.workspace.try_borrow_mut();
            let documents = workspace.expect(what).document_tabs();
            for (_, name, app) in documents {
                assert!(app.try_borrow_mut().is_ok(), "{what}: document {name}");
            }
        }
        for _ in 0..80 {
            mock_elapsed_time(Duration::from_millis(16));
        }
        let window = headless_window().expect("window");
        window.window().take_snapshot().expect("a picture");
        self.asked.borrow_mut().push(what.to_owned());
        let answer = self.answers.borrow_mut().pop_front();
        answer
            .into_iter()
            .map(|path| path.to_string_lossy().into_owned())
            .collect()
    }

    fn one(&self, what: &str) -> Option<String> {
        self.opens(what).pop()
    }
}

impl FilePicker for Dialog {
    fn dialog(&self) -> Option<Box<dyn FilePicker>> {
        Some(Box::new(self.clone()))
    }
    fn pick_open(&mut self) -> Option<String> {
        self.one("open")
    }
    fn pick_image(&mut self) -> Option<String> {
        self.one("image")
    }
    fn pick_images(&mut self) -> Vec<String> {
        self.opens("images")
    }
    fn pick_save(&mut self, name: &str) -> Option<String> {
        self.one(&format!("save {name}"))
    }
    fn pick_save_document(&mut self, name: &str, _folder: Option<&Path>) -> Option<String> {
        self.one(&format!("save document {name}"))
    }
    fn pick_folder(&mut self) -> Option<String> {
        self.one("folder")
    }
    fn pick_token_files(&mut self) -> Vec<String> {
        self.opens("tokens")
    }
    fn pick_css(&mut self) -> Option<String> {
        self.one("css")
    }
    fn pick_export(&mut self, name: &str, _label: &str, _extension: &str) -> Option<String> {
        self.one(&format!("export {name}"))
    }
}

/// A window with a new document in which an agent just drew two frames.
struct Desk {
    dialog: Dialog,
    folder: PathBuf,
    /// The turn of the app's services, as `main.rs` starts it.
    _services: slint::Timer,
}

fn shell() -> Rc<RefCell<Shell>> {
    headless_shell().expect("shell")
}

fn run(command: &str) {
    shell().borrow_mut().dispatch(command);
}

fn select(count: usize) {
    let app = headless_app().expect("app");
    let mut app = app.borrow_mut();
    let page = app.page_id.clone();
    let ids = app.document.graph().get_children(&page)[..count].to_vec();
    app.editor.set_selected_ids(ids);
    drop(app);
    shell().borrow_mut().refresh_panels(true);
}

/// A button of the variables.
fn act(id: &str) {
    let window = headless_window().expect("window");
    window.global::<Vars>().invoke_action(id.into(), "".into());
}

/// Picks from a menu of the variables.
fn pick_from(menu: &str, id: &str) {
    let window = headless_window().expect("window");
    let vars = window.global::<Vars>();
    vars.invoke_open_menu(menu.into(), "".into(), 100.0, 100.0, 200.0, false);
    vars.invoke_menu_pick(id.into());
}

impl Desk {
    fn open(name: &str) -> Self {
        forget_everyone();
        set_clock(Some(1000.0));
        open_headless_session(None, 1280.0, 800.0, AppTheme::Dark, LocalStorage::memory())
            .expect("session");
        let folder =
            std::env::temp_dir().join(format!("pairdraw-dialogs-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).expect("a folder");
        let dialog = Dialog::default();
        shell().borrow_mut().file_picker = Box::new(dialog.clone());
        shell().borrow().set_less_motion(false);
        let services = slint::Timer::default();
        services.start(
            slint::TimerMode::Repeated,
            Duration::from_millis(500),
            || windows::tick_services(Instant::now()),
        );
        run("new");
        let desk = Self {
            dialog,
            folder,
            _services: services,
        };
        let mut bridge = DesktopMcpBridge::default();
        for (name, x) in [("One", 0), ("Two", 300)] {
            let jsx = format!("<Frame name=\"{name}\" w={{200}} h={{100}} bg=\"#1F3D2E\" />");
            desk.call(&mut bridge, "render", json!({ "jsx": jsx, "x": x, "y": 0 }));
        }
        let window = headless_window().expect("window");
        assert!(
            window.global::<AgentsUi>().get_island() != "",
            "an agent is here"
        );
        desk
    }

    fn call(&self, bridge: &mut DesktopMcpBridge, tool: &str, args: Value) {
        let agent = json!({ "session": "s", "kind": "mcp", "client": "a-client" });
        let reply = bridge.handle_request(
            &mut shell().borrow_mut(),
            ToolCallRequest {
                command: "tool".to_owned(),
                args: json!({ "name": tool, "args": args, "agent": agent }),
                cancelled: Arc::new(AtomicBool::new(false)),
            },
        );
        assert!(reply.ok, "{:?}", reply.error);
    }

    fn picks(&self, name: &str) -> PathBuf {
        let path = self.folder.join(name);
        self.dialog.answers.borrow_mut().push_back(path.clone());
        path
    }

    /// Turns the event loop until every dialog that was asked for is answered; what they asked.
    fn answered(&self) -> Vec<String> {
        loop {
            slint::quit_event_loop().expect("an event loop");
            slint::run_event_loop_until_quit().expect("the event loop turns");
            if !dialog_open() {
                // The answer may start a save, which is written beside the window.
                shell().borrow_mut().finish_saves();
                return self.dialog.asked.take();
            }
        }
    }
}

fn tabs() -> usize {
    shell().borrow().workspace.borrow().document_tabs().len()
}

/// Every place that opens a dialog, and the person cancels.
fn every_dialog_opens_with_nothing_borrowed() {
    let desk = Desk::open("every");
    let window = headless_window().expect("window");
    let places: Vec<(&str, fn())> = vec![
        ("open", || run("open")),
        ("save document Untitled.fig", || run("save")),
        ("save document Untitled.fig", || run("save-as")),
        ("images", || run("place-image")),
        ("save One@1x.png", || run("export-png")),
        ("save One.svg", || run("export-svg")),
        ("save One.fig", || run("export-fig")),
        ("save One.pdf", || run("export-pdf")),
        ("save One.html", || shell().borrow_mut().export_code_html()),
        ("image", || {
            headless_window()
                .expect("window")
                .global::<Paint>()
                .invoke_image_choose();
        }),
        ("tokens", || act("import")),
        ("folder", || act("import-folder")),
        ("export Untitled tokens.zip", || pick_from("copy", "export")),
        ("css", || pick_from("css-sync", "choose")),
        ("folder", || {
            shell().borrow_mut().mcp_choose_root_directory()
        }),
        ("save pairdraw-diagnostics.json", || {
            shell().borrow_mut().settings_press("log.save")
        }),
    ];
    window.global::<U4>().invoke_variables_open_dialog();
    for (what, ask) in places {
        select(1);
        ask();
        assert!(dialog_open(), "{what} waits for its dialog");
        assert_eq!(desk.answered(), [what]);
    }
}

fn a_picked_file_opens() {
    let desk = Desk::open("open");
    let path = desk.picks("Poster.pen");
    let poster = r##"{"version":"2.8","children":[{"type":"rectangle","id":"r1","name":"Box","x":0,"y":0,"width":100,"height":80,"fill":"#ff0000"}]}"##;
    std::fs::write(&path, poster).expect("write");
    run("open");
    assert_eq!(tabs(), 1, "the dialog is not open yet");
    assert_eq!(desk.answered(), ["open"]);
    assert_eq!(tabs(), 2);
    let app = headless_app().expect("app");
    assert_eq!(app.borrow().path.as_deref(), path.to_str());
}

fn a_second_dialog_waits_for_the_first() {
    let desk = Desk::open("second");
    let (first, second) = (desk.picks("first.png"), desk.picks("second.svg"));
    select(1);
    run("export-png");
    run("export-svg");
    assert_eq!(desk.answered(), ["save One@1x.png", "save One.svg"]);
    assert!(first.exists() && second.exists());
}

/// Saving before a tab closes: it closes once the document is in its file, and stays when the person cancels.
fn a_tab_closes_after_its_save() {
    let desk = Desk::open("close");
    let id = shell().borrow().workspace.borrow().document_tabs()[0]
        .0
        .clone();
    let close = || {
        shell().borrow_mut().close_tab(&id);
        assert!(shell().borrow().unsaved_prompt_open());
        shell().borrow_mut().unsaved_answer(SAVE);
        assert_eq!(tabs(), 1, "it waits for the dialog");
        assert_eq!(desk.answered(), ["save document Untitled.fig"]);
    };
    close();
    assert_eq!(tabs(), 1, "cancelled");
    let path = desk.picks("Kept.fig");
    close();
    assert_eq!(tabs(), 0);
    assert!(path.exists());
}

fn the_app_quits_after_its_save() {
    let desk = Desk::open("quit");
    allow_headless_windows(false);
    let quit = || {
        run("quit");
        shell().borrow_mut().unsaved_answer(SAVE);
        assert!(!windows::may_terminate(), "the dialog is not answered yet");
        assert!(!headless_exited());
        assert_eq!(desk.answered(), ["save document Untitled.fig"]);
    };
    quit();
    assert!(!headless_exited(), "cancelled");
    assert_eq!(tabs(), 1);
    let path = desk.picks("Kept.fig");
    quit();
    assert!(headless_exited() && path.exists());
}

fn a_document_closed_meanwhile_is_not_written() {
    let desk = Desk::open("gone");
    let path = desk.picks("gone.png");
    select(1);
    run("export-png");
    let id = shell().borrow().workspace.borrow().document_tabs()[0]
        .0
        .clone();
    shell().borrow().workspace.borrow_mut().remove_tab(&id);
    assert_eq!(desk.answered(), ["save One@1x.png"]);
    assert!(!path.exists());
}

/// The answer is for the document the dialog was opened for, whichever tab an agent brought forward.
fn an_answer_goes_to_its_document() {
    let desk = Desk::open("other");
    let path = desk.picks("one.png");
    select(1);
    let first = headless_app().expect("app");
    run("export-png");
    run("new");
    assert!(!Rc::ptr_eq(&first, &headless_app().expect("app")));
    assert_eq!(desk.answered(), ["save One@1x.png"]);
    assert!(Rc::ptr_eq(&first, &headless_app().expect("app")));
    assert!(path.exists());
}

fn the_export_card_writes_where_the_person_said() {
    let desk = Desk::open("card");
    let folder = desk.picks("");
    let app = headless_app().expect("app");
    app.borrow_mut().editor.set_selected_ids(Vec::new());
    shell().borrow_mut().refresh_panels(true);
    let window = headless_window().expect("window");
    window.global::<Props>().invoke_export(900.0, 40.0, 80.0);
    mock_elapsed_time(Duration::from_millis(20));
    window.global::<ExportUi>().invoke_start();
    assert_eq!(desk.answered(), ["folder"]);
    for _ in 0..20 {
        mock_elapsed_time(Duration::from_millis(16));
    }
    assert_eq!(std::fs::read_dir(folder).expect("files").count(), 2);
}

/// The copy of a file on Home, and the file that is gone.
fn home_asks_with_nothing_borrowed() {
    let desk = Desk::open("home");
    let (kept, gone) = (desk.folder.join("Kept.pen"), desk.folder.join("Gone.pen"));
    std::fs::write(&kept, r#"{"version":"2.8","children":[]}"#).expect("write");
    let at = "2026-12-20T09:30:00.000Z";
    let recent: Vec<Value> = [&kept, &gone]
        .iter()
        .map(|path| {
            json!({"id": format!("local:{}", path.display()), "kind": "local", "path": path,
                "name": path.file_name().and_then(|name| name.to_str()),
                "updatedAt": at, "createdAt": at})
        })
        .collect();
    let mut storage = LocalStorage::memory();
    let key = app_documents::recent::RECENT_DOCUMENTS_STORAGE_KEY;
    storage.set(key, &Value::Array(recent).to_string());
    open_headless_session(None, 1280.0, 800.0, AppTheme::Dark, storage).expect("session");
    shell().borrow_mut().file_picker = Box::new(desk.dialog.clone());
    let window = headless_window().expect("window");

    let copy = desk.picks("Copy.pen");
    let home = window.global::<HomeUi>();
    home.invoke_entry_menu(
        format!("local:{}", kept.display()).into(),
        false,
        100.0,
        100.0,
    );
    let row = shell()
        .borrow()
        .context_menu_entries()
        .iter()
        .position(|entry| entry.label == "Save As…")
        .expect("Save As");
    let row = i32::try_from(row).expect("a row");
    window.global::<ContextMenuUi>().invoke_pick(0, row);
    assert_eq!(desk.answered(), ["save Kept.pen"]);
    assert!(copy.exists());

    let gone = format!("local:{}", gone.display());
    window.global::<HomeUi>().invoke_quick(gone.into(), 2);
    assert_eq!(desk.answered(), ["open"]);
}

/// A stylesheet without a place on disk is written as a copy.
fn tokens_are_pushed_to_a_copy() {
    use app_design_extras::tokens::css_sync::link_from_file;
    let desk = Desk::open("push");
    let app = headless_app().expect("app");
    {
        let mut app = app.borrow_mut();
        let graph = app.document.graph_mut();
        let colors = graph
            .create_collection("Colors".into())
            .expect("a collection");
        graph
            .create_variable("brand".into(), VarType::Color, colors, None)
            .expect("a variable");
    }
    let before = ":root {\n  --brand: #00ff00;\n}\n";
    app.borrow_mut().token_css.state.link = Some(link_from_file("id", "tokens.css", before));
    let window = headless_window().expect("window");
    window.global::<U4>().invoke_variables_open_dialog();
    let push = || {
        pick_from("css-sync", "push");
        assert_eq!(desk.answered(), ["export tokens.css"]);
    };
    let text = || {
        let app = app.borrow();
        app.token_css
            .state
            .link
            .as_ref()
            .map(|link| link.text.clone())
    };
    // A copy that cannot be written leaves the link as it was, so the push can be repeated.
    desk.picks("missing/tokens.css");
    push();
    assert_eq!(text().as_deref(), Some(before));
    let path = desk.picks("tokens.css");
    push();
    let written = std::fs::read_to_string(path).expect("written");
    assert!(written.contains("--color-brand"), "{written}");
    assert_eq!(text(), Some(written));
}

/// A timer can also fire while the shell itself is busy: it waits for a page in the system's loop.
fn a_timer_that_finds_the_shell_busy_comes_again() {
    let _desk = Desk::open("busy");
    let window = headless_window().expect("window");
    let toasts = || slint::Model::row_count(&window.get_toasts());
    let shell = shell();
    let mut busy = shell.borrow_mut();
    busy.toast("Saved", ToastTone::Default);
    assert_eq!(toasts(), 1);
    for _ in 0..1000 {
        mock_elapsed_time(Duration::from_millis(16));
    }
    drop(busy);
    mock_elapsed_time(Duration::from_millis(100));
    assert_eq!(toasts(), 0);
}

/// On a Mac the window hears that it lost the focus within the call that opened the browser's, with its shell busy.
fn a_window_that_loses_the_focus_to_the_browser_waits_for_its_shell() {
    let desk = Desk::open("focus");
    let path = desk.picks("kept.fig");
    run("save");
    assert_eq!(desk.answered().len(), 1);
    let (app, shell) = (headless_app().expect("app"), shell());
    let state = WindowState::new(Rc::downgrade(&shell));
    let before = std::fs::read(&path).expect("saved");
    app.borrow_mut()
        .add_rectangle(0.0, 0.0, 50.0, 50.0)
        .expect("a layer");
    let held = |keys: ModifiersState| WindowEvent::ModifiersChanged(keys.into());
    let busy = shell.borrow_mut();
    state.event(&held(ModifiersState::SHIFT));
    state.event(&held(ModifiersState::empty()));
    state.event(&WindowEvent::Focused(false));
    state.event(&WindowEvent::Occluded(true));
    drop(busy);
    mock_elapsed_time(Duration::from_millis(60));
    shell.borrow_mut().finish_saves();
    assert!(!app.borrow().has_unsaved_changes(), "it saves then");
    assert_ne!(before, std::fs::read(&path).expect("saved again"));
}

#[test]
fn dialogs() {
    every_dialog_opens_with_nothing_borrowed();
    a_picked_file_opens();
    a_second_dialog_waits_for_the_first();
    a_tab_closes_after_its_save();
    the_app_quits_after_its_save();
    a_document_closed_meanwhile_is_not_written();
    an_answer_goes_to_its_document();
    the_export_card_writes_where_the_person_said();
    home_asks_with_nothing_borrowed();
    tokens_are_pushed_to_a_copy();
    a_timer_that_finds_the_shell_busy_comes_again();
    a_window_that_loses_the_focus_to_the_browser_waits_for_its_shell();
}
