//! Home, tabs, layers and pages, toasts, recovered changes, the window's own notices and the
//! toolbar's layout, driven by pointer and key events on Slint's testing backend.

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Duration;

use desktop_services::drafts::{DraftStore, MemoryDraftStore};
use i_slint_backend_testing::{ElementHandle, mock_elapsed_time};
use pairdraw_desktop::services::{RecoveryStoreHandle, source_identity_for_path};
use pairdraw_desktop::shell::toasts::{ToastAction, ToastProgress};
use pairdraw_desktop::shell::{QueuedFilePicker, Shell, ToastTone, states};
use pairdraw_desktop::storage::LocalStorage;
use pairdraw_desktop::{
    HomeUi, MainWindow, Panels, StatesUi, ToolbarUi, headless_app, headless_shell, headless_window,
    open_headless_session,
};
use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{ComponentHandle as _, LogicalPosition, Model as _};

const LEFT: PointerEventButton = PointerEventButton::Left;
const RIGHT: PointerEventButton = PointerEventButton::Right;

// -- the pointer and the keys ---------------------------------------------------------------------

fn window() -> Rc<MainWindow> {
    headless_window().expect("window")
}

fn shell() -> Rc<RefCell<Shell>> {
    headless_shell().expect("shell")
}

fn wait(ms: u64) {
    for _ in 0..ms / 10 {
        mock_elapsed_time(Duration::from_millis(10));
    }
}

fn send(event: WindowEvent) {
    window().window().dispatch_event(event);
    mock_elapsed_time(Duration::from_millis(1));
}

fn move_to((x, y): (f32, f32)) {
    send(WindowEvent::PointerMoved {
        position: LogicalPosition::new(x, y),
    });
}

fn press((x, y): (f32, f32), button: PointerEventButton) {
    move_to((x, y));
    send(WindowEvent::PointerPressed {
        position: LogicalPosition::new(x, y),
        button,
    });
}

fn release((x, y): (f32, f32), button: PointerEventButton) {
    send(WindowEvent::PointerReleased {
        position: LogicalPosition::new(x, y),
        button,
    });
}

fn click(at: (f32, f32)) {
    press(at, LEFT);
    release(at, LEFT);
    wait(20);
}

fn right_click(at: (f32, f32)) {
    press(at, RIGHT);
    release(at, RIGHT);
    wait(20);
}

fn key(key: impl Into<slint::SharedString>) {
    let text = key.into();
    send(WindowEvent::KeyPressed { text: text.clone() });
    send(WindowEvent::KeyReleased { text });
    wait(10);
}

/// With the command key held (Slint names it Control on macOS).
fn with_command(run: impl FnOnce()) {
    send(WindowEvent::KeyPressed {
        text: Key::Control.into(),
    });
    run();
    send(WindowEvent::KeyReleased {
        text: Key::Control.into(),
    });
}

/// The boxes of the controls with this label: left, top, width, height.
fn boxes(label: &str) -> Vec<(f32, f32, f32, f32)> {
    ElementHandle::find_by_accessible_label(&*window(), label)
        .map(|found| {
            let (at, size) = (found.absolute_position(), found.size());
            (at.x, at.y, size.width, size.height)
        })
        .filter(|found| found.2 > 0.0 && found.3 > 0.0)
        .collect()
}

fn shows(label: &str) -> bool {
    !boxes(label).is_empty()
}

fn center(label: &str) -> (f32, f32) {
    let (x, y, width, height) = *boxes(label)
        .first()
        .unwrap_or_else(|| panic!("no control labelled {label:?}"));
    (x + width / 2.0, y + height / 2.0)
}

// -- the scenes -----------------------------------------------------------------------------------

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("pairdraw-u18a-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");
    dir
}

const EMPTY_PEN: &str = r#"{"version":"2.8","children":[]}"#;

fn pen(dir: &std::path::Path, name: &str) -> String {
    let path = dir.join(format!("{name}.pen"));
    std::fs::write(&path, EMPTY_PEN).expect("write");
    path.to_string_lossy().into_owned()
}

fn open(path: Option<&str>, storage: LocalStorage) {
    open_headless_session(
        path,
        1280.0,
        800.0,
        ui_theme::theme::AppTheme::Dark,
        storage,
    )
    .expect("open");
    window().set_show_actions(true);
    wait(50);
}

fn open_design(name: &str) {
    let path = pen(&temp_dir(name), name);
    open(Some(&path), LocalStorage::memory());
}

fn recents(paths: &[&str]) -> LocalStorage {
    let list: Vec<serde_json::Value> = paths
        .iter()
        .enumerate()
        .map(|(i, path)| {
            let name = app_documents::recent::file_name(path);
            let at = format!("2026-12-{}T09:30:00.000Z", 20 - i);
            serde_json::json!({"id": format!("local:{path}"), "kind": "local", "path": path,
                "name": name, "updatedAt": at, "createdAt": at})
        })
        .collect();
    let mut storage = LocalStorage::memory();
    storage.set(
        app_documents::recent::RECENT_DOCUMENTS_STORAGE_KEY,
        &serde_json::Value::Array(list).to_string(),
    );
    storage
}

/// Home without a moment to settle.
fn home_with_three_files_at_once() {
    open_headless_session(
        None,
        1280.0,
        800.0,
        ui_theme::theme::AppTheme::Dark,
        recents(&["/nowhere/Alpha.fig"]),
    )
    .expect("open");
}

fn home_with_three_files() {
    open(
        None,
        recents(&[
            "/nowhere/Alpha.fig",
            "/nowhere/Beta.fig",
            "/nowhere/Gamma.fig",
        ]),
    );
}

fn entry_names() -> Vec<String> {
    window()
        .get_home_entries()
        .iter()
        .map(|entry| entry.name.to_string())
        .collect()
}

fn tab_names() -> Vec<String> {
    window()
        .get_tabs()
        .iter()
        .filter(|tab| !tab.home)
        .map(|tab| tab.name.to_string())
        .collect()
}

fn active_tab() -> String {
    let shell = shell();
    let shell = shell.borrow();
    let workspace = shell.workspace.borrow();
    workspace.registry.active_tab_id().to_owned()
}

fn use_drafts() -> Rc<RefCell<Box<dyn DraftStore>>> {
    let store: Box<dyn DraftStore> = Box::new(MemoryDraftStore::new());
    let store = Rc::new(RefCell::new(store));
    shell().borrow().workspace.borrow_mut().drafts = Some(store.clone());
    store
}

fn draw() {
    headless_app()
        .expect("app")
        .borrow_mut()
        .add_rectangle(120.0, 90.0, 240.0, 140.0)
        .expect("rectangle");
}

// -- the files as they lie on Home ----------------------------------------------------------------

const MENU: &str = r##"{"version":"2.8","children":[
    {"type":"frame","id":"f","name":"Menu","x":0,"y":0,"width":390,"height":844,"fill":"#ffffff","layout":"none","children":[
        {"type":"text","id":"t","name":"Title","x":39,"y":84,"content":"Palm sugar latte","fontSize":20,"fill":"#111111"}]}
]}"##;

fn home_files() -> Vec<pairdraw_desktop::HomeFile> {
    window().global::<HomeUi>().get_files().iter().collect()
}

/// Refreshes Home until the worker has read what it was asked for.
fn once_read(done: impl Fn() -> bool) {
    for _ in 0..400 {
        window()
            .global::<pairdraw_desktop::UI5>()
            .invoke_thumbnails_read();
        wait(10);
        if done() {
            return;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    panic!("the files were not read");
}

fn the_search_dims_what_it_does_not_find_and_knows_the_nearest_name() {
    home_with_three_files();
    shell().borrow_mut().home_query_edited("beta");
    let dim: Vec<bool> = home_files().iter().map(|file| file.dim).collect();
    assert_eq!(dim, [true, false, true], "all of them stay where they lie");
    shell().borrow_mut().home_query_edited("alpa");
    assert_eq!(window().global::<HomeUi>().get_nearest(), "Alpha");
    window().global::<HomeUi>().invoke_take_nearest();
    wait(30);
    assert_eq!(entry_names(), ["Alpha.fig"]);
}

/// The first file the search found is in sight, wherever it lies; one that is in sight stays where it is.
fn the_search_goes_to_what_it_found() {
    let dir = temp_dir("goes");
    let mut paths: Vec<String> = (1..=8).map(|at| pen(&dir, &format!("Plan {at}"))).collect();
    paths.push(pen(&dir, "Zebra"));
    let some: Vec<&str> = paths.iter().map(String::as_str).collect();
    open(None, recents(&some));
    let whole = |name: &str| {
        boxes(name)
            .first()
            .is_some_and(|found| found.0 >= 0.0 && found.0 + found.2 <= 1280.0)
    };
    assert!(!whole("Zebra.pen"), "it starts outside");
    shell().borrow_mut().home_query_edited("zebra");
    wait(400);
    assert!(whole("Zebra.pen"), "{:?}", boxes("Zebra.pen"));
    // The same find is not gone to again.
    let place = boxes("Zebra.pen");
    shell().borrow_mut().home_query_edited("zebr");
    wait(400);
    assert_eq!(boxes("Zebra.pen"), place);
}

fn the_search_goes_to_the_layer_it_found() {
    let dir = temp_dir("goes-layer");
    let mut paths: Vec<String> = (1..=8).map(|at| pen(&dir, &format!("Plan {at}"))).collect();
    let menu = dir.join("Menu dinding.pen").to_string_lossy().into_owned();
    std::fs::write(&menu, MENU).expect("write");
    paths.push(menu);
    let some: Vec<&str> = paths.iter().map(String::as_str).collect();
    open(None, recents(&some));
    shell().borrow_mut().home_query_edited("LATTE");
    shell().borrow_mut().home_scope_chosen(1);
    once_read(|| window().global::<HomeUi>().get_found_text() == "1 in 1 file");
    wait(400);
    let (x, _, width, _) = boxes("Menu dinding.pen")[0];
    assert!(x + width > 0.0 && x < 1280.0, "{x}, {width}");
}

/// As on the web, where Home is gone while a document shows: the next look at Home starts without a search.
fn the_search_ends_when_a_found_file_opens() {
    let dir = temp_dir("search-ends");
    let (alpha, beta) = (pen(&dir, "Alpha"), pen(&dir, "Beta"));
    open(None, recents(&[&alpha, &beta]));
    for letter in ["b", "e", "t", "a"] {
        key(letter);
    }
    assert_eq!(window().get_home_query(), "beta");
    key(Key::Return);
    wait(50);
    assert_eq!(tab_names(), ["Beta"]);
    click(center("Home"));
    wait(50);
    assert_eq!(window().get_home_query(), "");
    assert!(!window().global::<HomeUi>().get_searching());
    assert_eq!(entry_names().len(), 2);
    assert!(home_files().iter().all(|file| !file.dim));
}

fn the_search_looks_into_the_files() {
    let dir = temp_dir("inside");
    let path = dir.join("Menu dinding.pen").to_string_lossy().into_owned();
    std::fs::write(&path, MENU).expect("write");
    open(None, recents(&[&path, "/nowhere/Alpha.fig"]));
    once_read(|| home_files().iter().any(|file| file.missing));
    let files = home_files();
    let menu = files
        .iter()
        .find(|file| file.name == "Menu dinding")
        .expect("menu");
    assert_eq!(menu.detail, "1 frame");
    assert!(
        menu.frames.row_data(0).expect("frame").picture.size().width > 1,
        "its own frame"
    );
    let gone = files.iter().find(|file| file.missing).expect("missing");
    assert_eq!(gone.detail, "Last seen in nowhere");

    shell().borrow_mut().home_query_edited("LATTE");
    shell().borrow_mut().home_scope_chosen(1);
    let found = || window().global::<HomeUi>().get_found_text() == "1 in 1 file";
    once_read(found);
    let files = home_files();
    let menu = files.iter().find(|file| !file.dim).expect("found");
    assert_eq!(menu.detail, "1 layer called LATTE");
    let ring = menu.rings.row_data(0).expect("ring");
    assert!((ring.x - menu.frames.row_data(0).expect("frame").width / 10.0).abs() < 1.0);
    window().global::<HomeUi>().invoke_open_found();
    wait(50);
    assert_eq!(tab_names(), ["Menu dinding"]);
    let app = headless_app().expect("app");
    assert_eq!(
        app.borrow().editor.state.selected_ids.len(),
        1,
        "at the layer"
    );
}

/// The ring stands around the text as the open document has it, in the first file read and in the next.
fn a_ring_is_as_large_as_the_text_it_is_around() {
    let dir = temp_dir("rings");
    // A face nothing has loaded yet: it comes in when the first file is drawn, after that file was measured.
    let styled = MENU.replace(
        "\"fontSize\":20",
        "\"fontSize\":20,\"fontFamily\":\"Instrument Sans\",\"fontWeight\":\"600\"",
    );
    assert_ne!(styled, MENU);
    let paths = ["One", "Two"].map(|name| {
        let path = dir
            .join(format!("{name}.pen"))
            .to_string_lossy()
            .into_owned();
        std::fs::write(&path, &styled).expect("write");
        path
    });
    open(None, recents(&[&paths[0], &paths[1]]));
    shell().borrow_mut().home_query_edited("latte");
    shell().borrow_mut().home_scope_chosen(1);
    once_read(|| window().global::<HomeUi>().get_found_text() == "2 in 2 files");
    let boxes: Vec<[f32; 4]> = home_files()
        .iter()
        .map(|file| {
            let ring = file.rings.row_data(0).expect("ring");
            let frame = file.frames.row_data(0).expect("frame");
            let by = 390.0 / frame.width;
            [
                (ring.x - frame.x) * by,
                (ring.y - frame.y) * by,
                ring.width * by,
                ring.height * by,
            ]
        })
        .collect();

    shell().borrow_mut().open_path(&paths[0]);
    let app = headless_app().expect("app");
    let mut app = app.borrow_mut();
    let page = app.page_id.clone();
    let graph = app.document.graph_mut();
    let frame = graph.get_children(&page)[0].clone();
    let text = graph.get_children(&frame)[0].clone();
    let (outer, inner) = (
        graph.get_absolute_bounds(&frame),
        graph.get_absolute_bounds(&text),
    );
    let real = [inner[0] - outer[0], inner[1] - outer[1], inner[2], inner[3]];
    assert!(real[2] > 100.0, "the text is laid out: {real:?}");
    for found in &boxes {
        for (ring, text) in found.iter().zip(real) {
            assert!(
                (f64::from(*ring) - text).abs() < 1.0,
                "{boxes:?} around {real:?}"
            );
        }
    }
}

fn a_size_of_the_dock_starts_a_design() {
    open(None, LocalStorage::memory());
    assert!(window().global::<HomeUi>().get_first_use());
    click(center("Phone"));
    let app = headless_app().expect("a design");
    let app = app.borrow();
    let graph = app.document.graph();
    let frames = graph.get_children(&app.page_id);
    let [frame] = frames.as_slice() else {
        panic!("one frame")
    };
    let frame = graph.node(frame).expect("frame");
    assert_eq!(
        (frame.width.value(), frame.height.value()),
        (Some(&390.0), Some(&844.0))
    );
}

fn a_file_can_be_pinned_and_copied() {
    let dir = temp_dir("pins");
    let first = pen(&dir, "First");
    let second = pen(&dir, "Second");
    open(None, recents(&[&first, &second]));
    let names = || -> Vec<String> {
        home_files()
            .iter()
            .map(|file| file.name.to_string())
            .collect()
    };
    let last = home_files().last().expect("file").clone();
    window().global::<HomeUi>().invoke_quick(last.id.clone(), 1);
    wait(20);
    assert_eq!(names()[0], last.name.as_str());
    assert!(home_files()[0].pinned);
    window().global::<HomeUi>().invoke_quick(last.id, 0);
    wait(20);
    let copy = dir.join(format!("{} copy.pen", last.name));
    assert_eq!(std::fs::read_to_string(copy).expect("copy"), EMPTY_PEN);
    assert_eq!(names().len(), 3);
}

// -- Home -----------------------------------------------------------------------------------------

fn home_opens_with_the_caret_in_its_search() {
    home_with_three_files();
    key("b");
    key("e");
    assert_eq!(entry_names(), ["Beta.fig"]);

    // A document that opens before Home had its turn keeps the keys.
    home_with_three_files_at_once();
    shell().borrow_mut().dispatch("new");
    key("r");
    assert_eq!(window().get_home_query(), "");
}

fn command_clicks_and_command_a_pick_entries_and_the_bar_removes_them() {
    home_with_three_files();
    assert!(!shows("Selected files"));
    with_command(|| click(center("Alpha.fig")));
    assert_eq!(
        shell().borrow().home_selection(),
        ["local:/nowhere/Alpha.fig"]
    );
    assert!(shows("Selected files"));
    with_command(|| key("a"));
    assert_eq!(shell().borrow().home_selection().len(), 3);
    key(Key::Escape);
    assert!(shell().borrow().home_selection().is_empty());
    assert!(!shows("Selected files"));

    with_command(|| click(center("Alpha.fig")));
    send(WindowEvent::KeyPressed {
        text: Key::Shift.into(),
    });
    click(center("Beta.fig"));
    send(WindowEvent::KeyReleased {
        text: Key::Shift.into(),
    });
    assert_eq!(shell().borrow().home_selection().len(), 2);
    click(center("Remove from Recents"));
    assert_eq!(entry_names(), ["Gamma.fig"]);
}

fn an_entry_has_a_menu_on_its_button_and_on_a_right_click() {
    home_with_three_files();
    move_to(center("Alpha.fig"));
    click(center("Actions for Alpha.fig"));
    click(center("Select"));
    assert_eq!(
        shell().borrow().home_selection(),
        ["local:/nowhere/Alpha.fig"]
    );
    right_click(center("Beta.fig"));
    // The bar has a button with that name too; the menu lies over it.
    let (x, y, width, height) = *boxes("Remove from Recents").last().expect("menu entry");
    click((x + width / 2.0, y + height / 2.0));
    assert_eq!(entry_names(), ["Alpha.fig", "Gamma.fig"]);
}

fn save_as_from_home_writes_a_copy() {
    let dir = temp_dir("copy");
    let source = pen(&dir, "Source");
    let target = dir.join("Copy.pen");
    open(None, recents(&[&source]));
    let mut picker = QueuedFilePicker::default();
    picker
        .save_queue
        .push_back(target.to_string_lossy().into_owned());
    shell().borrow_mut().file_picker = Box::new(picker);
    right_click(center("Source.pen"));
    click(center("Save As…"));
    assert_eq!(std::fs::read_to_string(&target).expect("copy"), EMPTY_PEN);
    assert!(entry_names().contains(&"Copy.pen".to_owned()));
}

fn a_file_that_is_gone_says_so_on_home() {
    home_with_three_files();
    click(center("Alpha.fig"));
    let error = window().get_home_open_error().to_string();
    assert!(error.contains("Alpha.fig"), "{error}");
    // The note is as high as its words, not as the window.
    let tallest = boxes(&error)
        .iter()
        .map(|found| found.3)
        .fold(0.0, f32::max);
    assert!(tallest < 160.0, "{tallest}");
}

fn a_new_design_is_kept_as_a_draft_and_opens_from_home() {
    open(None, LocalStorage::memory());
    let store = use_drafts();
    click(center("Drafts"));
    assert!(entry_names().is_empty());
    assert_eq!(
        window().global::<HomeUi>().get_placeholder_title(),
        "No drafts yet"
    );

    shell().borrow_mut().dispatch("new");
    draw();
    shell().borrow_mut().advance_services_clock(5000);
    assert_eq!(store.borrow_mut().list().expect("drafts").len(), 1);
    let id = active_tab();
    shell().borrow_mut().close_tab(&id);
    wait(20);
    assert_eq!(entry_names(), ["Untitled"]);
    let picture = || {
        home_files()[0]
            .frames
            .row_data(0)
            .is_some_and(|frame| frame.picture.size().width > 1)
    };
    once_read(picture);
    click(center("Untitled"));
    let shapes = headless_app()
        .expect("draft")
        .borrow()
        .document
        .graph()
        .nodes()
        .count();
    assert!(shapes > 2, "the draft holds the rectangle: {shapes}");
}

/// A new design left at Quit shows at the next start: Home opens on Drafts, with its picture,
/// unless a file was used after the design was last drawn on.
fn a_draft_left_at_quit_is_what_the_next_start_shows() {
    let dir = std::env::temp_dir().join(format!("pairdraw-left-draft-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("dir");
    let saved = pen(&dir, "Saved");
    let storage = LocalStorage::memory();
    open(None, storage.clone());
    let store = use_drafts();
    let start_again = || {
        open(None, storage.clone());
        shell().borrow().workspace.borrow_mut().drafts = Some(store.clone());
        shell().borrow_mut().restore_session();
        wait(1000);
    };
    // A file used before the design was drawn; the design is left at Quit.
    shell().borrow_mut().restore_session();
    shell().borrow_mut().open_path(&saved);
    std::thread::sleep(Duration::from_millis(20));
    shell().borrow_mut().dispatch("new");
    draw();
    shell().borrow_mut().request_quit();
    assert_eq!(store.borrow_mut().list().expect("drafts").len(), 1);

    // The file comes back with the session; Home behind it stands on Drafts.
    start_again();
    let close_file = || {
        let tab = shell().borrow().workspace.borrow().document_tabs()[0]
            .0
            .clone();
        shell().borrow_mut().close_tab(&tab);
        wait(20);
    };
    close_file();
    assert_eq!(window().global::<HomeUi>().get_place(), 1);
    assert_eq!(entry_names(), ["Untitled"]);
    once_read(|| {
        home_files()[0]
            .frames
            .row_data(0)
            .is_some_and(|frame| frame.picture.size().width > 1)
    });

    // A file used since: Home opens on Recent as ever.
    std::thread::sleep(Duration::from_millis(20));
    shell().borrow_mut().open_path(&saved);
    close_file();
    start_again();
    assert_eq!(window().global::<HomeUi>().get_place(), 0);
    assert_eq!(entry_names(), ["Saved.pen"]);
}

fn deleting_a_draft_asks_first() {
    open(None, LocalStorage::memory());
    let store = use_drafts();
    shell().borrow_mut().dispatch("new");
    draw();
    shell().borrow_mut().advance_services_clock(5000);
    let id = active_tab();
    shell().borrow_mut().close_tab(&id);
    click(center("Drafts"));
    for (answer, left) in [("Cancel", 1), ("Delete draft", 0)] {
        right_click(center("Untitled"));
        click(center("Delete draft"));
        assert_eq!(store.borrow_mut().list().expect("drafts").len(), 1);
        click(center(answer));
        assert_eq!(store.borrow_mut().list().expect("drafts").len(), left);
    }
    assert!(entry_names().is_empty());
}

fn a_design_system_starts_a_new_design() {
    home_with_three_files();
    click(center("Design systems"));
    let names = entry_names();
    assert!(!names.is_empty(), "the built-in library is listed");
    // The search of this place holds the caret at once.
    wait(50);
    key("~");
    assert!(entry_names().is_empty());
    key(Key::Escape);
    assert_eq!(entry_names(), names);
    let before = tab_names().len();
    click(center(&format!("New design with {}", names[0])));
    assert_eq!(tab_names().len(), before + 1);
    assert!(!window().get_show_home());
}

// -- tabs -----------------------------------------------------------------------------------------

fn a_double_click_renames_the_document() {
    open_design("rename");
    let tab = center("rename");
    click(tab);
    click(tab);
    assert!(shows("Document name") || window().get_tabs().iter().any(|tab| tab.editing));
    with_command(|| key("a"));
    for letter in ["P", "l", "a", "n"] {
        key(letter);
    }
    key(Key::Return);
    assert_eq!(tab_names(), ["Plan"]);

    let tab = center("Plan");
    click(tab);
    click(tab);
    key("x");
    key(Key::Escape);
    assert_eq!(tab_names(), ["Plan"]);
}

fn many_tabs_scroll_and_the_front_one_shows() {
    open_design("many");
    let (_, home_top, _, home_height) = boxes("Home")[0];
    for _ in 0..14 {
        shell().borrow_mut().dispatch("new");
    }
    wait(400);
    let new_file = boxes("New file");
    let plus = new_file.last().expect("plus").0;
    let (left, _, width, _) = *boxes("Untitled").last().expect("last tab");
    assert!(left + width <= plus, "the last tab shows before the plus");
    // A screen reader still finds the first tab; no part of it is in the row.
    let in_row = || {
        (boxes("many").iter())
            .any(|at| at.0 < plus && at.1 < home_top + home_height && at.1 + at.3 > home_top)
    };
    assert!(shows("many") && !in_row(), "the first tab is scrolled away");
    // The chevron stands before the plus. With the end in sight, a press goes back to the start.
    click((plus - 18.0, home_top + home_height / 2.0));
    wait(400);
    assert!(in_row(), "the row moved back");
}

fn a_large_file_opens_behind_a_loading_screen() {
    let dir = temp_dir("large");
    let path = dir.join("Large.pen");
    let padding = " ".repeat(1_100_000);
    std::fs::write(&path, format!("{EMPTY_PEN}{padding}")).expect("write");
    let path = path.to_string_lossy().into_owned();
    open(None, recents(&[&path]));
    shell().borrow_mut().set_loading_screen(true);
    click(center("Large.pen"));
    // The click itself lets 20 ms pass; the file is read after 50.
    let ui = window().global::<StatesUi>().get_loading();
    assert!(ui, "the loading screen shows first");
    assert!(shows("Preparing layers"));
    assert_eq!(tab_names(), ["Large"]);
    wait(100);
    assert!(!window().global::<StatesUi>().get_loading());
    assert!(!shows("Preparing layers"));
    assert_eq!(
        headless_app().expect("app").borrow().path.as_deref(),
        Some(path.as_str())
    );

    // At a start the window takes longer than that to draw anything: the file waits for the loading screen.
    let drawn = std::rc::Rc::new(std::cell::Cell::new(false));
    open(None, recents(&[&path]));
    shell().borrow_mut().set_loading_screen(true);
    shell()
        .borrow_mut()
        .read_after_first_picture(std::rc::Rc::clone(&drawn));
    click(center("Large.pen"));
    wait(1000);
    assert!(shows("Preparing layers"));
    drawn.set(true);
    wait(150);
    assert!(!shows("Preparing layers"));
    // A window that is minimized draws nothing, and opens it all the same.
    drawn.set(false);
    open(None, recents(&[&path]));
    shell().borrow_mut().set_loading_screen(true);
    shell().borrow_mut().read_after_first_picture(drawn);
    click(center("Large.pen"));
    wait(11_000);
    assert!(!shows("Preparing layers"));

    // A file that cannot be read takes its tab with it and leaves the message on Home.
    let broken = dir.join("Broken.fig");
    std::fs::write(&broken, vec![0_u8; 1_100_000]).expect("write");
    let broken = broken.to_string_lossy().into_owned();
    open(None, recents(&[&broken]));
    shell().borrow_mut().set_loading_screen(true);
    click(center("Broken.fig"));
    wait(100);
    assert!(tab_names().is_empty());
    assert!(!window().get_home_open_error().is_empty());
}

// -- layers and pages -----------------------------------------------------------------------------

/// `count` frames with one rectangle in each, named after their place.
fn open_layers(count: usize) {
    let children: Vec<serde_json::Value> = (0..count)
        .map(|i| {
            serde_json::json!({"type": "frame", "id": format!("f{i}"), "name": format!("Frame {i}"),
                "x": i * 120, "y": 0, "width": 100, "height": 100, "children": [
                    {"type": "rectangle", "id": format!("r{i}"), "name": format!("Box {i}"),
                     "x": 10, "y": 10, "width": 40, "height": 40}]})
        })
        .collect();
    let path = temp_dir("layers").join("layers.pen");
    let body = serde_json::json!({"version": "2.8", "children": children});
    std::fs::write(&path, body.to_string()).expect("write");
    open(Some(&path.to_string_lossy()), LocalStorage::memory());
    window().global::<Panels>().set_open(true);
    wait(50);
}

fn node_named(name: &str) -> scene_graph::types::JsString {
    let app = headless_app().expect("app");
    let app = app.borrow();
    let graph = app.document.graph();
    graph
        .nodes()
        .find(|node| {
            node.name
                .value()
                .is_some_and(|it| String::from_utf16_lossy(&it.0) == name)
        })
        .and_then(|node| node.id.value().cloned())
        .unwrap_or_else(|| panic!("no node named {name}"))
}

fn select(name: &str) {
    let id = node_named(name);
    let app = headless_app().expect("app");
    {
        let mut app = app.borrow_mut();
        app.editor.set_selected_ids(vec![id]);
    }
    shell().borrow_mut().refresh_panels(true);
    wait(50);
}

fn row_names() -> Vec<String> {
    window()
        .global::<Panels>()
        .get_layers()
        .iter()
        .map(|row| row.name.to_string())
        .collect()
}

fn the_tree_scrolls_to_what_the_canvas_selects() {
    open_layers(60);
    let panels = window().global::<Panels>().get_layers_scroll();
    assert_eq!(panels, 0.0);
    // The first frame is the lowest row; its rectangle sits in a closed frame.
    select("Box 0");
    let names = row_names();
    assert!(names.contains(&"Box 0".to_owned()), "its frame opens");
    assert!(
        window().global::<Panels>().get_layers_scroll() < -500.0,
        "the list scrolled down to it"
    );
}

fn the_top_level_row_stays_while_its_children_scroll() {
    open_layers(60);
    select("Box 0");
    let window = window();
    let panels = window.global::<Panels>();
    let at = row_names()
        .iter()
        .position(|name| name == "Frame 0")
        .expect("row");
    let top = at as f32 * 34.0;
    let sticky = panels.invoke_sticky_row(top + 10.0, 0);
    assert_eq!(sticky.index as usize, at);
    let sticky = panels.invoke_sticky_row(top, 0);
    assert_eq!(sticky.index, -1);
}

fn arrow_keys_walk_the_tree() {
    open_layers(3);
    let window = window();
    let panels = window.global::<Panels>();
    let first = row_names()[0].clone();
    // The disclosure at its start carries the name too; the row is the widest.
    let (x, y, width, height) = boxes(&panels.get_layers().row_data(0).expect("row").label)
        .into_iter()
        .max_by(|a, b| a.2.total_cmp(&b.2))
        .expect("row box");
    click((x + width / 2.0, y + height / 2.0));
    let row = |name: &str| {
        panels
            .get_layers()
            .iter()
            .find(|row| row.name == name)
            .expect("row")
    };
    assert_eq!(panels.get_focused_layer(), row(&first).id);
    key(Key::RightArrow);
    assert!(row(&first).expanded);
    key(Key::RightArrow);
    let child = row_names()[1].clone();
    assert_eq!(panels.get_focused_layer(), row(&child).id);
    key(Key::Return);
    assert!(row(&child).selected);
    key(Key::LeftArrow);
    assert_eq!(panels.get_focused_layer(), row(&first).id);
    key(Key::LeftArrow);
    assert!(!row(&first).expanded);
    key(Key::DownArrow);
    let second = row_names()[1].clone();
    assert_eq!(panels.get_focused_layer(), row(&second).id);
}

fn an_empty_page_of_dashes_is_a_line() {
    open_design("pages");
    let app = headless_app().expect("app");
    {
        let mut app = app.borrow_mut();
        let graph = app.document.graph_mut();
        graph.add_page(&"---".into()).expect("page");
        graph.add_page(&"Icons".into()).expect("page");
    }
    window().global::<Panels>().set_open(true);
    shell().borrow_mut().refresh_panels(true);
    wait(50);
    let pages: Vec<_> = window().global::<Panels>().get_pages().iter().collect();
    assert_eq!(pages.len(), 3);
    assert!(!pages[0].divider && pages[1].divider && !pages[2].divider);
    assert_eq!(pages[1].height, 9.0);
    assert_eq!(pages[2].top, 45.0);

    // The line can be taken away and named again, as in the web app.
    let (x, y, width, height) = *boxes("---").first().expect("the line");
    let middle = (x + width / 2.0, y + height / 2.0);
    assert!(height <= 9.0, "{height}");
    right_click(middle);
    let entries: Vec<String> = shell()
        .borrow()
        .context_menu_entries()
        .iter()
        .map(|entry| entry.label.clone())
        .collect();
    assert!(entries.iter().any(|label| label == "Delete"), "{entries:?}");
    key(Key::Escape);
    click(middle);
    click(middle);
    assert!(
        window()
            .global::<Panels>()
            .get_pages()
            .iter()
            .any(|page| page.editing),
        "a double click renames"
    );
}

// -- recovered changes ----------------------------------------------------------------------------

/// A file, and a backup of it that holds a rectangle more.
fn file_with_backup(name: &str) -> (String, PathBuf) {
    let dir = temp_dir(name);
    let path = dir
        .join(format!("{name}.fig"))
        .to_string_lossy()
        .into_owned();
    open(None, LocalStorage::memory());
    shell().borrow_mut().dispatch("new");
    let app = headless_app().expect("app");
    app.borrow_mut().save_to(&path).expect("save");
    draw();
    let changed = dir.join("changed.fig");
    app.borrow_mut()
        .save_to(&changed.to_string_lossy())
        .expect("save changes");
    let bytes = std::fs::read(&changed).expect("read");
    let store_dir = dir.join("recovery");
    let mut store = RecoveryStoreHandle::with_dir(store_dir.clone());
    store
        .write(desktop_services::recovery::RecoverySnapshotInput {
            id: "backup-1".to_owned(),
            document_name: name.to_owned(),
            fig_bytes: bytes,
            source: Some(desktop_services::recovery::StoredSourceIdentity {
                handle_name: source_identity_for_path(&path).handle_name,
                path: source_identity_for_path(&path).path,
                file: None,
            }),
        })
        .expect("backup");
    (path, store_dir)
}

fn reopen(path: &str, store_dir: &std::path::Path) {
    open(None, recents(&[path]));
    shell().borrow().workspace.borrow_mut().recovery_store =
        RecoveryStoreHandle::with_dir(store_dir.to_owned());
    let label = app_documents::recent::file_name(path);
    click(center(&label));
}

fn shapes_in(path: &str) -> usize {
    pairdraw_desktop::App::open(path, 800.0, 600.0, None)
        .expect("open")
        .document
        .graph()
        .nodes()
        .count()
}

fn a_file_with_changes_it_never_got_offers_them() {
    let (path, store_dir) = file_with_backup("offer");
    let before = shapes_in(&path);

    // Escape is later: the backup stays and is offered again.
    reopen(&path, &store_dir);
    assert!(shows("Recovered changes"));
    key(Key::Escape);
    assert!(!shows("Recovered changes"));
    reopen(&path, &store_dir);
    assert!(shows("Recovered changes"));

    click(center("Save"));
    shell().borrow_mut().finish_saves();
    assert!(!shows("Recovered changes"));
    assert_eq!(shapes_in(&path), before + 1);
    reopen(&path, &store_dir);
    assert!(!shows("Recovered changes"), "saved changes are not offered");
}

fn a_launch_with_a_file_offers_its_changes() {
    let (path, store_dir) = file_with_backup("launch");
    open(None, LocalStorage::memory());
    shell().borrow().workspace.borrow_mut().recovery_store =
        RecoveryStoreHandle::with_dir(store_dir);
    shell().borrow_mut().open_at_start(Some(&path));
    assert!(shows("Recovered changes"));
}

/// The second press of a double click lands beside the question the first one raised.
fn a_double_click_on_home_leaves_the_question_open() {
    let (path, store_dir) = file_with_backup("twice");
    open(None, recents(&[&path]));
    shell().borrow().workspace.borrow_mut().recovery_store =
        RecoveryStoreHandle::with_dir(store_dir);
    let file = center(&app_documents::recent::file_name(&path));
    click(file);
    assert!(shows("Recovered changes"));
    click(file);
    click((4.0, 400.0));
    assert!(shows("Recovered changes"), "a press beside it is no answer");
    click(center("Save"));
    shell().borrow_mut().finish_saves();
    assert!(!shows("Recovered changes"));
}

/// `RecoveryDialog.vue` looks at every start, whatever the start opens.
fn a_launch_with_a_file_still_shows_the_kept_work() {
    let dir = temp_dir("launch-kept");
    let path = pen(&dir, "plain");
    open(None, LocalStorage::memory());
    let mut store = RecoveryStoreHandle::with_dir(dir.join("recovery"));
    store
        .write(desktop_services::recovery::RecoverySnapshotInput {
            id: "kept".to_owned(),
            document_name: "Untitled".to_owned(),
            fig_bytes: vec![1, 2, 3],
            source: None,
        })
        .expect("copy");
    shell().borrow().workspace.borrow_mut().recovery_store =
        RecoveryStoreHandle::with_dir(dir.join("recovery"));
    shell().borrow_mut().open_at_start(Some(&path));
    assert!(headless_app().is_some(), "the file is open");
    assert!(shell().borrow().recovery_dialog_open());
}

fn a_launch_with_a_damaged_file_keeps_the_window() {
    let path = pen(&temp_dir("launch-damaged"), "half");
    std::fs::write(&path, r#"{"version":"2.8","chil"#).expect("write");
    open(None, LocalStorage::memory());
    shell().borrow_mut().open_at_start(Some(&path));
    let title = window().global::<StatesUi>().get_damaged_title();
    assert!(title.contains("half.pen"), "{title}");
}

fn a_launch_opens_every_file_it_names() {
    let dir = temp_dir("launch-all");
    let half = pen(&dir, "Half");
    std::fs::write(&half, r#"{"version":"2.8","chil"#).expect("write");
    let files = [pen(&dir, "Alpha"), pen(&dir, "Beta"), half];
    open(None, LocalStorage::memory());
    shell().borrow_mut().open_all_at_start(&files);
    assert_eq!(tab_names(), ["Alpha", "Beta"]);
    let title = window().global::<StatesUi>().get_damaged_title();
    assert!(title.contains("Half.pen"), "{title}");
}

const SESSION: &str = app_documents::session::SESSION_STORAGE_KEY;

fn session_of(paths: &[&str], active: usize) -> LocalStorage {
    let tabs: Vec<serde_json::Value> = paths
        .iter()
        .map(|path| serde_json::json!({ "path": path }))
        .collect();
    let mut storage = LocalStorage::memory();
    storage.set(
        SESSION,
        &serde_json::json!({ "tabs": tabs, "activeIndex": active }).to_string(),
    );
    storage
}

fn front_path() -> Option<String> {
    headless_app().and_then(|app| app.borrow().path.clone())
}

fn the_open_files_come_back_with_their_pages() {
    let dir = temp_dir("session");
    let alpha = pen(&dir, "Alpha");
    let beta = dir.join("Beta.fig").to_string_lossy().into_owned();
    let storage = LocalStorage::memory();
    open(None, storage.clone());
    shell().borrow_mut().restore_session();
    shell().borrow_mut().dispatch("new");
    window().global::<Panels>().invoke_add_page();
    let page = headless_app().expect("app").borrow().page_id.clone();
    let saved = headless_app().expect("app").borrow_mut().save_to(&beta);
    saved.expect("save");
    shell().borrow_mut().open_path(&alpha);
    // A design without a file is a draft on Home, not a part of the session.
    shell().borrow_mut().dispatch("new");
    draw();
    let tab = shell().borrow().workspace.borrow().document_tabs()[0]
        .0
        .clone();
    shell().borrow_mut().select_tab(&tab);
    assert_eq!(front_path().as_deref(), Some(beta.as_str()));

    open(None, storage.clone());
    assert!(tab_names().is_empty(), "the window shows first");
    shell().borrow_mut().restore_session();
    assert!(tab_names().is_empty(), "the window shows first");
    wait(1000);
    assert_eq!(tab_names(), ["Beta", "Alpha"]);
    assert_eq!(front_path().as_deref(), Some(beta.as_str()));
    assert_eq!(headless_app().expect("app").borrow().page_id, page);
    // A closed file stays closed.
    let front = active_tab();
    shell().borrow_mut().close_tab(&front);
    open(None, storage);
    shell().borrow_mut().restore_session();
    wait(1000);
    assert_eq!(tab_names(), ["Alpha"]);
}

fn a_start_that_ends_early_forgets_no_file() {
    let dir = temp_dir("session-early");
    let (alpha, beta) = (pen(&dir, "Alpha"), pen(&dir, "Beta"));
    let recent = app_documents::recent::RECENT_DOCUMENTS_STORAGE_KEY;
    let mut storage = recents(&[&beta, &alpha]);
    storage.set(
        SESSION,
        &session_of(&[&alpha, &beta], 1).get(SESSION).expect("tabs"),
    );
    let (session, opened) = (storage.get(SESSION), storage.get(recent));
    open(None, storage.clone());
    shell().borrow_mut().restore_session();
    for _ in 0..100 {
        if !tab_names().is_empty() {
            break;
        }
        wait(10);
    }
    assert_eq!(tab_names(), ["Alpha"], "the second one waits");
    assert_eq!(storage.get(SESSION), session);
    wait(1000);
    assert_eq!(tab_names(), ["Alpha", "Beta"]);
    // The person opened neither of them now.
    assert_eq!(storage.get(recent), opened);
}

fn a_session_with_lost_files_opens_the_others() {
    let dir = temp_dir("session-lost");
    let (alpha, beta) = (pen(&dir, "Alpha"), pen(&dir, "Beta"));
    let half = pen(&dir, "Half");
    std::fs::write(&half, r#"{"version":"2.8","chil"#).expect("write");
    let gone = dir.join("Gone.pen").to_string_lossy().into_owned();
    let drive = dir.join("drive/Plan.pen").to_string_lossy().into_owned();
    let storage = session_of(&[&gone, &alpha, &half, &drive, &beta], 1);
    open(None, storage.clone());
    shell().borrow_mut().restore_session();
    wait(1000);
    assert_eq!(tab_names(), ["Alpha", "Beta"]);
    assert_eq!(front_path().as_deref(), Some(alpha.as_str()));
    let told = "Couldn’t reopen Gone.pen, Half.pen, Plan.pen from your last session.";
    assert!(shows(told));
    // What may come back is tried again, and not told a second time.
    let kept = storage.get(SESSION).expect("session");
    assert!(!kept.contains("Gone.pen"), "{kept}");
    assert!(
        kept.contains("Half.pen") && kept.contains("Plan.pen"),
        "{kept}"
    );
    open(None, storage);
    shell().borrow_mut().restore_session();
    wait(1000);
    assert_eq!(tab_names(), ["Alpha", "Beta"]);
    assert!(!shows(told));
}

fn a_launch_with_a_file_keeps_it_in_front_of_the_session() {
    let dir = temp_dir("session-launch");
    let (alpha, beta) = (pen(&dir, "Alpha"), pen(&dir, "Beta"));
    let large = dir.join("Large.pen");
    let padding = " ".repeat(1_100_000);
    std::fs::write(&large, format!("{EMPTY_PEN}{padding}")).expect("write");
    let large = large.to_string_lossy().into_owned();
    open(None, session_of(&[&large, &beta], 0));
    shell().borrow_mut().set_loading_screen(true);
    shell()
        .borrow_mut()
        .open_all_at_start(std::slice::from_ref(&alpha));
    shell().borrow_mut().restore_session();
    wait(1000);
    assert_eq!(tab_names(), ["Alpha", "Large", "Beta"]);
    assert_eq!(front_path().as_deref(), Some(alpha.as_str()));
}

/// "We kept your work" stays while the files open, and a file of the session offers its own changes.
fn the_session_comes_back_behind_the_kept_work() {
    let dir = temp_dir("session-kept");
    let (alpha, beta) = (pen(&dir, "Alpha"), pen(&dir, "Beta"));
    open(None, session_of(&[&alpha, &beta], 1));
    let mut store = RecoveryStoreHandle::with_dir(dir.join("recovery"));
    store
        .write(desktop_services::recovery::RecoverySnapshotInput {
            id: "kept".to_owned(),
            document_name: "Untitled".to_owned(),
            fig_bytes: vec![1, 2, 3],
            source: None,
        })
        .expect("copy");
    shell().borrow().workspace.borrow_mut().recovery_store = store;
    shell().borrow_mut().open_all_at_start(&[]);
    assert!(shell().borrow().recovery_dialog_open());
    shell().borrow_mut().restore_session();
    wait(1000);
    assert_eq!(tab_names(), ["Alpha", "Beta"]);
    assert_eq!(front_path().as_deref(), Some(beta.as_str()));
    assert!(shell().borrow().recovery_dialog_open());

    let (path, store_dir) = file_with_backup("session-offer");
    open(None, session_of(&[&path], 0));
    shell().borrow().workspace.borrow_mut().recovery_store =
        RecoveryStoreHandle::with_dir(store_dir);
    shell().borrow_mut().open_all_at_start(&[]);
    shell().borrow_mut().restore_session();
    wait(1000);
    assert!(shows("Recovered changes"));
}

fn recovered_changes_can_be_dropped_or_saved_beside_the_file() {
    let (path, store_dir) = file_with_backup("drop");
    let before = shapes_in(&path);
    reopen(&path, &store_dir);
    click(center("Don’t Save"));
    assert_eq!(shapes_in(&path), before);
    reopen(&path, &store_dir);
    assert!(!shows("Recovered changes"));

    let (path, store_dir) = file_with_backup("beside");
    let target = store_dir.with_file_name("beside copy.fig");
    open(None, recents(&[&path]));
    shell().borrow().workspace.borrow_mut().recovery_store =
        RecoveryStoreHandle::with_dir(store_dir);
    let mut picker = QueuedFilePicker::default();
    picker
        .save_queue
        .push_back(target.to_string_lossy().into_owned());
    shell().borrow_mut().file_picker = Box::new(picker);
    click(center("beside.fig"));
    click(center("Save As…"));
    shell().borrow_mut().finish_saves();
    assert_eq!(shapes_in(&path), before);
    assert_eq!(shapes_in(&target.to_string_lossy()), before + 1);
}

fn a_save_keeps_a_copy_before_it_writes() {
    let dir = temp_dir("kept");
    let path = pen(&dir, "kept");
    open(Some(&path), LocalStorage::memory());
    let store = temp_dir("kept-store");
    shell().borrow().workspace.borrow_mut().recovery_store = RecoveryStoreHandle::with_dir(store);
    draw();
    // The write fails, as if the app ended before it.
    std::fs::remove_dir_all(&dir).expect("remove");
    shell().borrow_mut().dispatch("save");
    shell().borrow_mut().finish_saves();
    let copies = shell()
        .borrow()
        .workspace
        .borrow_mut()
        .recovery_store
        .list_all();
    assert_eq!(copies.len(), 1);
}

// -- toasts ---------------------------------------------------------------------------------------

fn a_toast_runs_its_action_and_goes() {
    open_design("toasts");
    let ran = Rc::new(std::cell::Cell::new(0));
    let count = ran.clone();
    shell().borrow_mut().toast_with_action(
        "Removed 2 files from recents",
        ToastTone::Default,
        ToastAction {
            label: "Undo".to_owned(),
            run: Rc::new(move |_| count.set(count.get() + 1)),
        },
    );
    wait(300);
    // Longer than a plain toast stays.
    wait(4000);
    click(center("Undo"));
    assert_eq!(ran.get(), 1);
    wait(300);
    assert!(!shows("Undo"));
}

fn a_toast_shows_how_far_work_is() {
    open_design("progress");
    let progress = |done: f32, label: &str| ToastProgress {
        done: Some(done),
        label: label.to_owned(),
    };
    let id = shell()
        .borrow_mut()
        .start_progress_toast("Exporting Card…", progress(0.25, "2 of 8"));
    wait(20_000);
    assert!(shows("2 of 8"), "work in progress keeps its toast");
    shell()
        .borrow_mut()
        .update_progress_toast(id, None, Some(progress(0.5, "4 of 8")));
    wait(300);
    assert!(shows("4 of 8"));
    let toast = window().get_toasts().row_data(0).expect("toast");
    assert_eq!(toast.progress, 0.5);
    shell().borrow_mut().dismiss_toast(id);
    wait(300);
    assert!(!shows("4 of 8"));
}

// -- the window's own notices ---------------------------------------------------------------------

fn a_canvas_that_failed_offers_another_attempt() {
    open_design("failed");
    let window = window();
    let tries = Rc::new(std::cell::Cell::new(0));
    let count = tries.clone();
    window
        .global::<StatesUi>()
        .on_retry(move || count.set(count.get() + 1));
    states::show_canvas_failure(&window, true);
    wait(50);
    click(center("Try again"));
    assert_eq!(tries.get(), 1);
    states::show_canvas_failure(&window, false);
    wait(50);
    assert!(!shows("Try again"));
}

fn a_wide_gamut_document_says_once_that_it_shows_in_srgb() {
    open_design("gamut");
    let window = window();
    let ui = window.global::<StatesUi>();
    assert!(!ui.get_notice());
    headless_app()
        .expect("app")
        .borrow_mut()
        .document
        .graph_mut()
        .document_color_space = "display-p3".into();
    shell().borrow_mut().refresh_workspace();
    wait(50);
    assert!(ui.get_notice());
    click(center("Dismiss"));
    assert!(!ui.get_notice());
    shell().borrow_mut().refresh_workspace();
    assert!(!ui.get_notice(), "it stays away");
}

fn about_shows_the_version_and_closes() {
    open_design("about");
    shell().borrow_mut().dispatch("about");
    wait(50);
    let window = window();
    let ui = window.global::<StatesUi>();
    assert!(ui.get_about());
    assert!(ui.get_about_version().contains(env!("CARGO_PKG_VERSION")));
    key(Key::Escape);
    assert!(!ui.get_about());
}

// -- the toolbar ----------------------------------------------------------------------------------

fn tools() -> Vec<String> {
    window()
        .get_tools()
        .iter()
        .map(|tool| tool.id.to_string())
        .collect()
}

fn layout_rows() -> Vec<(String, bool)> {
    window()
        .global::<ToolbarUi>()
        .get_rows()
        .iter()
        .map(|row| (row.id.to_string(), row.joined))
        .collect()
}

fn open_toolbar_page() {
    right_click(center("Place image"));
    click(center("Customize toolbar…"));
    wait(300);
}

fn the_toolbar_page_hides_moves_and_groups_tools() {
    open_design("toolbar");
    let before = tools();
    open_toolbar_page();
    assert!(shows("Drag to reorder"));
    let rows = layout_rows();
    assert_eq!(rows[0].0, "SELECT");
    assert_eq!(rows[1], ("SCALE".to_owned(), true));

    click(center("Show Scale"));
    assert!(!tools().contains(&"SCALE".to_owned()));
    click(center("Show Scale"));

    // The keys on a grip move within the menu.
    click(center("Reorder Scale"));
    key(Key::DownArrow);
    assert_eq!(layout_rows()[1], ("HAND".to_owned(), true));
    assert_eq!(layout_rows()[2], ("SCALE".to_owned(), true));
    key(Key::UpArrow);
    assert_eq!(layout_rows(), rows);

    // Zoom is last in the dock's first menu, so it steps out of it.
    assert_eq!(rows[3], ("ZOOM".to_owned(), true));
    click(center("Reorder Zoom"));
    key(Key::DownArrow);
    assert_eq!(layout_rows()[3], ("ZOOM".to_owned(), false));

    click(center("Zoom options"));
    click(center("Group with Move"));
    assert_eq!(layout_rows(), rows);

    click(center("Zoom options"));
    click(center("Ungroup"));
    assert_eq!(layout_rows()[3], ("ZOOM".to_owned(), false));

    click(center("Reset"));
    assert_eq!(layout_rows(), rows);
    assert_eq!(tools(), before);
}

fn a_dragged_grip_puts_a_tool_elsewhere() {
    open_design("toolbar-drag");
    open_toolbar_page();
    let from = center("Reorder Scale");
    let to = center("Reorder Move");
    press(from, LEFT);
    move_to((from.0, from.1 - 8.0));
    move_to((to.0, to.1 - 16.0));
    wait(20);
    assert_eq!(window().global::<ToolbarUi>().get_drop_line(), 0.0);
    release((to.0, to.1 - 16.0), LEFT);
    wait(20);
    let rows = layout_rows();
    assert_eq!(rows[0].0, "SCALE");
    assert_eq!(rows[1], ("SELECT".to_owned(), false));
}

// -- all of it ------------------------------------------------------------------------------------

/// Slint's testing platform belongs to one thread, so the scenes run one after another in a single
/// test; every failing one is named.
#[test]
fn home_tabs_layers_notices_and_toolbar() {
    let scenes: &[(&str, fn())] = &[
        (
            "home_opens_with_the_caret_in_its_search",
            home_opens_with_the_caret_in_its_search,
        ),
        (
            "command_clicks_and_command_a_pick_entries_and_the_bar_removes_them",
            command_clicks_and_command_a_pick_entries_and_the_bar_removes_them,
        ),
        (
            "an_entry_has_a_menu_on_its_button_and_on_a_right_click",
            an_entry_has_a_menu_on_its_button_and_on_a_right_click,
        ),
        (
            "save_as_from_home_writes_a_copy",
            save_as_from_home_writes_a_copy,
        ),
        (
            "a_file_that_is_gone_says_so_on_home",
            a_file_that_is_gone_says_so_on_home,
        ),
        (
            "a_new_design_is_kept_as_a_draft_and_opens_from_home",
            a_new_design_is_kept_as_a_draft_and_opens_from_home,
        ),
        ("deleting_a_draft_asks_first", deleting_a_draft_asks_first),
        (
            "a_draft_left_at_quit_is_what_the_next_start_shows",
            a_draft_left_at_quit_is_what_the_next_start_shows,
        ),
        (
            "a_design_system_starts_a_new_design",
            a_design_system_starts_a_new_design,
        ),
        (
            "a_double_click_renames_the_document",
            a_double_click_renames_the_document,
        ),
        (
            "many_tabs_scroll_and_the_front_one_shows",
            many_tabs_scroll_and_the_front_one_shows,
        ),
        (
            "a_large_file_opens_behind_a_loading_screen",
            a_large_file_opens_behind_a_loading_screen,
        ),
        (
            "the_tree_scrolls_to_what_the_canvas_selects",
            the_tree_scrolls_to_what_the_canvas_selects,
        ),
        (
            "the_top_level_row_stays_while_its_children_scroll",
            the_top_level_row_stays_while_its_children_scroll,
        ),
        ("arrow_keys_walk_the_tree", arrow_keys_walk_the_tree),
        (
            "an_empty_page_of_dashes_is_a_line",
            an_empty_page_of_dashes_is_a_line,
        ),
        (
            "a_file_with_changes_it_never_got_offers_them",
            a_file_with_changes_it_never_got_offers_them,
        ),
        (
            "a_launch_with_a_file_offers_its_changes",
            a_launch_with_a_file_offers_its_changes,
        ),
        (
            "a_double_click_on_home_leaves_the_question_open",
            a_double_click_on_home_leaves_the_question_open,
        ),
        (
            "a_launch_with_a_file_still_shows_the_kept_work",
            a_launch_with_a_file_still_shows_the_kept_work,
        ),
        (
            "a_launch_with_a_damaged_file_keeps_the_window",
            a_launch_with_a_damaged_file_keeps_the_window,
        ),
        (
            "a_launch_opens_every_file_it_names",
            a_launch_opens_every_file_it_names,
        ),
        (
            "the_open_files_come_back_with_their_pages",
            the_open_files_come_back_with_their_pages,
        ),
        (
            "a_start_that_ends_early_forgets_no_file",
            a_start_that_ends_early_forgets_no_file,
        ),
        (
            "a_session_with_lost_files_opens_the_others",
            a_session_with_lost_files_opens_the_others,
        ),
        (
            "a_launch_with_a_file_keeps_it_in_front_of_the_session",
            a_launch_with_a_file_keeps_it_in_front_of_the_session,
        ),
        (
            "the_session_comes_back_behind_the_kept_work",
            the_session_comes_back_behind_the_kept_work,
        ),
        (
            "recovered_changes_can_be_dropped_or_saved_beside_the_file",
            recovered_changes_can_be_dropped_or_saved_beside_the_file,
        ),
        (
            "a_save_keeps_a_copy_before_it_writes",
            a_save_keeps_a_copy_before_it_writes,
        ),
        (
            "the_search_dims_what_it_does_not_find_and_knows_the_nearest_name",
            the_search_dims_what_it_does_not_find_and_knows_the_nearest_name,
        ),
        (
            "the_search_goes_to_what_it_found",
            the_search_goes_to_what_it_found,
        ),
        (
            "the_search_goes_to_the_layer_it_found",
            the_search_goes_to_the_layer_it_found,
        ),
        (
            "the_search_ends_when_a_found_file_opens",
            the_search_ends_when_a_found_file_opens,
        ),
        (
            "the_search_looks_into_the_files",
            the_search_looks_into_the_files,
        ),
        (
            "a_ring_is_as_large_as_the_text_it_is_around",
            a_ring_is_as_large_as_the_text_it_is_around,
        ),
        (
            "a_size_of_the_dock_starts_a_design",
            a_size_of_the_dock_starts_a_design,
        ),
        (
            "a_file_can_be_pinned_and_copied",
            a_file_can_be_pinned_and_copied,
        ),
        (
            "a_toast_runs_its_action_and_goes",
            a_toast_runs_its_action_and_goes,
        ),
        (
            "a_toast_shows_how_far_work_is",
            a_toast_shows_how_far_work_is,
        ),
        (
            "a_canvas_that_failed_offers_another_attempt",
            a_canvas_that_failed_offers_another_attempt,
        ),
        (
            "a_wide_gamut_document_says_once_that_it_shows_in_srgb",
            a_wide_gamut_document_says_once_that_it_shows_in_srgb,
        ),
        (
            "about_shows_the_version_and_closes",
            about_shows_the_version_and_closes,
        ),
        (
            "the_toolbar_page_hides_moves_and_groups_tools",
            the_toolbar_page_hides_moves_and_groups_tools,
        ),
        (
            "a_dragged_grip_puts_a_tool_elsewhere",
            a_dragged_grip_puts_a_tool_elsewhere,
        ),
    ];
    let only = std::env::var("U18A_ONLY").unwrap_or_default();
    let failed: Vec<&str> = scenes
        .iter()
        .filter(|(name, _)| name.contains(&only))
        .filter(|(_, scene)| std::panic::catch_unwind(scene).is_err())
        .map(|(name, _)| *name)
        .collect();
    assert!(failed.is_empty(), "failed: {failed:#?}");
}
