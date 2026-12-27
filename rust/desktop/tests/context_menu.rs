//! The context menu of the canvas, the layers and the pages: its entries, places and styles against
//! the TS app (`tests/fixtures/context-menu.json`, read from the page by lane REF2), one entry of
//! every group run through the menu, and the pointer and key rules.

#[path = "../src/ctx_shots.rs"]
mod ctx_shots;

use i_slint_backend_testing::{AccessibleRole, ElementHandle};
use js_value::JsValue;
use pairdraw_desktop::shell::keymap::as_shown_here as here;
use pairdraw_desktop::{
    ContextMenuUi, ContextRowData, MainWindow, Panels, U4, U8, UI5, headless_app, headless_shell,
    headless_window, shell::commands,
};
use scene_graph::types::{JsString, SceneNode};
use serde_json::Value;
use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{ComponentHandle as _, Model as _, ModelRc, SharedString};

/// Entries this app leaves out (ADR-007 and ADR-002).
const LEFT_OUT: [&str; 2] = ["Duplicate as variation", "Variations…"];

fn window() -> std::rc::Rc<MainWindow> {
    headless_window().expect("window")
}

fn menu(window: &MainWindow) -> ContextMenuUi<'_> {
    window.global::<ContextMenuUi>()
}

fn wait(ms: u64) {
    i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(ms));
}

/// A state of the TS shots in a new document.
fn show(name: &str) -> (f32, f32) {
    let shell = headless_shell().expect("shell");
    assert!(shell.borrow_mut().dispatch("new"));
    ctx_shots::show(&shell, name).unwrap_or_else(|error| panic!("{name}: {error}"))
}

/// The rows as the fixture writes them: `-`, or label, shortcut and flags.
fn rows(model: &ModelRc<ContextRowData>, on: &[i32]) -> Vec<Value> {
    model
        .iter()
        .enumerate()
        .map(|(index, row)| {
            if row.separator {
                return Value::from("-");
            }
            let flags: Vec<&str> = [
                ("off", !row.enabled),
                ("component", row.component),
                ("sub", row.sub),
                ("on", on.contains(&(index as i32))),
            ]
            .into_iter()
            .filter_map(|(flag, set)| set.then_some(flag))
            .collect();
            serde_json::json!([row.label.as_str(), row.shortcut.as_str(), flags.join(" ")])
        })
        .collect()
}

/// The TS rows without what this app leaves out, nor the separator of a group that is then empty.
/// Return is a word here: the interface's fonts have no sign for it.
fn expected_rows(rows: &Value) -> Vec<Value> {
    let mut kept: Vec<Value> = Vec::new();
    for row in rows.as_array().expect("rows") {
        let label = row.get(0).and_then(Value::as_str);
        if label.is_some_and(|label| LEFT_OUT.contains(&label)) {
            continue;
        }
        if row == "-" && kept.last().is_none_or(|last| last == "-") {
            continue;
        }
        let mut row = row.clone();
        if let Some(keys) = row.get(1).and_then(Value::as_str) {
            row[1] = match keys {
                "↵" if cfg!(target_os = "macos") => "Return".into(),
                "↵" => "Enter".into(),
                keys => here(keys).into(),
            };
        }
        kept.push(row);
    }
    kept
}

fn height(rows: &[Value]) -> f64 {
    let body: f64 = rows
        .iter()
        .map(|row| if *row == "-" { 11.0 } else { 36.0 })
        .sum();
    (body + 14.0).min(792.0)
}

fn near(what: &str, got: f32, wanted: f64) {
    assert!(
        (f64::from(got) - wanted).abs() < 1.5,
        "{what}: {got}, TS {wanted}"
    );
}

/// Every entry the TS menu has is in this one, with the shortcut and the state it has there: in its rows or one step
/// away in a submenu, since the redesign groups what is used less. Sizes are those of the approved design.
fn entries_match_ts_and_places_the_design() {
    let fixture: Value =
        serde_json::from_str(include_str!("fixtures/context-menu.json")).expect("fixture");
    for (name, state) in fixture.as_object().expect("states") {
        let pointer = show(name);
        // On the canvas the right button goes down where it did in the TS app; the rows of the
        // left panel stand elsewhere now.
        if !name.starts_with("layers") && !name.starts_with("pages") {
            near(
                name,
                pointer.0,
                state["pointer"][0].as_f64().expect("number"),
            );
            near(
                name,
                pointer.1,
                state["pointer"][1].as_f64().expect("number"),
            );
        }
        let window = window();
        let ui = menu(&window);
        assert!(ui.get_open(), "{name}: the menu is open");
        let menus = state["menus"].as_array().expect("menus");

        let own = rows(&ui.get_rows(), &[]);
        let mut held = own.clone();
        if let Some(shell) = headless_shell().filter(|_| own.len() > 2) {
            for entry in shell.borrow().context_menu_entries() {
                for sub in &entry.sub {
                    held.push(serde_json::json!([
                        sub.label,
                        sub.shortcut,
                        if sub.disabled { "off" } else { "" }
                    ]));
                }
            }
        }
        let bare = |row: &Value| {
            let flags = row[2]
                .as_str()
                .unwrap_or_default()
                .replace("on", "")
                .trim()
                .to_owned();
            serde_json::json!([row[0], row[1], flags])
        };
        let held: Vec<Value> = held.iter().map(bare).collect();
        for wanted in expected_rows(&menus[0]["rows"])
            .iter()
            .filter(|row| *row != "-")
        {
            assert!(
                held.contains(&bare(wanted)),
                "{name}: {wanted} is not in {held:?}"
            );
        }
        let tall = height(&own);
        let top = f64::from(pointer.1).min(800.0 - tall);
        // After the pointer, or before it where the window ends.
        let (at, wide) = (f64::from(pointer.0), f64::from(ui.get_menu_width()));
        let left = if at + 2.0 + wide <= 1280.0 {
            at + 2.0
        } else {
            at - 2.0 - wide
        };
        near(name, ui.get_menu_x(), left);
        near(name, ui.get_menu_y(), top);
        near(name, ui.get_menu_height(), tall);
        press_key(Key::Escape);
        assert!(!ui.get_open(), "{name}: Escape closes");
    }
}

fn press_key(key: impl Into<SharedString>) {
    let text: SharedString = key.into();
    let window = window();
    window
        .window()
        .dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
    window
        .window()
        .dispatch_event(WindowEvent::KeyReleased { text });
    wait(20);
}

/// Clicks a row of the open menu, then a row of its submenu.
fn pick(path: &[&str]) {
    let window = window();
    let at = ctx_shots::row_middle(&window, path[0])
        .unwrap_or_else(|| panic!("no entry {} in the menu", path[0]));
    ctx_shots::click(&window, at, PointerEventButton::Left);
    let Some(label) = path.get(1) else { return };
    let ui = menu(&window);
    assert_eq!(ui.get_sub_label(), path[0], "a click opens the submenu");
    let row = ui
        .get_sub_rows()
        .iter()
        .find(|row| row.label == *label)
        .unwrap_or_else(|| panic!("no entry {label} in {}", path[0]));
    let at = (
        ui.get_sub_x() + ui.get_sub_width() / 2.0,
        ui.get_sub_y() + 7.0 + row.top + 18.0,
    );
    ctx_shots::click(&window, at, PointerEventButton::Left);
}

#[track_caller]
fn right_click(at: (f32, f32)) {
    ctx_shots::click(&window(), at, PointerEventButton::Right);
    assert!(menu(&window()).get_open());
}

fn run(id: &str) -> bool {
    headless_shell().expect("shell").borrow_mut().dispatch(id)
}

/// The top layers of the page, back to front.
fn layers<T>(read: impl Fn(&SceneNode) -> T) -> Vec<T> {
    let app = headless_app().expect("app");
    let app = app.borrow();
    let graph = app.document.graph();
    let page = graph.node(&app.page_id).expect("page");
    page.child_ids
        .value()
        .into_iter()
        .flatten()
        .filter_map(|id| graph.node(id))
        .map(read)
        .collect()
}

fn names() -> Vec<String> {
    layers(|node| node.name.value().map(JsString::spelled).unwrap_or_default())
}

fn kinds() -> Vec<String> {
    layers(|node| node.type_.value().map_or("", |t| t.as_str()).to_owned())
}

fn copied() -> String {
    let shell = headless_shell().expect("shell");
    let mut shell = shell.borrow_mut();
    shell
        .u6
        .os_clipboard
        .read_text()
        .ok()
        .flatten()
        .unwrap_or_default()
}

fn put_on_clipboard(text: &str) {
    let shell = headless_shell().expect("shell");
    let mut shell = shell.borrow_mut();
    shell.u6.os_clipboard.write_text(text).expect("clipboard");
}

fn toasts() -> Vec<String> {
    window()
        .get_toasts()
        .iter()
        .map(|toast| toast.message.to_string())
        .collect()
}

fn undo_restores(kinds_before: &[&str]) {
    assert!(run("edit.undo"));
    assert_eq!(kinds(), kinds_before, "undo");
}

fn one_entry_of_every_group_runs() {
    let card = (546.0, 254.0);
    show("rect");
    pick(&["Copy"]);
    right_click((900.0, 600.0));
    pick(&["Paste here"]);
    assert_eq!(kinds(), ["RECTANGLE", "RECTANGLE"]);
    let centre = layers(|node| {
        let number = |value: Option<&f64>| value.copied().unwrap_or(0.0);
        (
            number(node.x.value()) + number(node.width.value()) / 2.0,
            number(node.y.value()) + number(node.height.value()) / 2.0,
        )
    })[1];
    assert_eq!(centre, (900.0 - 266.0, 600.0 - 44.0), "at the pointer");
    undo_restores(&["RECTANGLE"]);

    right_click((900.0, 600.0));
    put_on_clipboard("<div>Hello</div>");
    pick(&["Copy/Paste as", "Paste as text"]);
    assert_eq!(names(), ["Card", "<div>Hello</div>"]);
    undo_restores(&["RECTANGLE"]);
    right_click((900.0, 600.0));
    pick(&["Copy/Paste as", "Paste as code"]);
    assert_eq!(kinds().len(), 2, "the code became a layer");
    assert_ne!(names()[1], "<div>Hello</div>");
    undo_restores(&["RECTANGLE"]);
    right_click((900.0, 600.0));
    put_on_clipboard(" ");
    pick(&["Copy/Paste as", "Paste as text"]);
    assert_eq!(kinds(), ["RECTANGLE"]);

    right_click(card);
    pick(&["Duplicate"]);
    assert_eq!(kinds().len(), 2);
    undo_restores(&["RECTANGLE"]);
    right_click(card);
    pick(&["Frame selection"]);
    assert_eq!(kinds(), ["FRAME"]);
    undo_restores(&["RECTANGLE"]);
    right_click(card);
    pick(&["Create component"]);
    assert_eq!(kinds(), ["COMPONENT"]);
    undo_restores(&["RECTANGLE"]);
    right_click(card);
    pick(&["Show/Hide"]);
    assert_eq!(layers(|node| node.visible.value().copied()), [Some(false)]);
    assert!(run("edit.undo"));
    right_click(card);
    pick(&["More actions", "Flip horizontal"]);
    assert_eq!(layers(|node| node.flip_x.value().copied()), [Some(true)]);
    assert!(run("edit.undo"));

    right_click(card);
    pick(&["Copy/Paste as", "Copy as text"]);
    assert_eq!(copied(), "Card");
    let app = headless_app().expect("app");
    let id = app.borrow().editor.state.selected_ids[0].spelled();
    for (entry, starts) in [
        (
            "Copy as SVG",
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<svg",
        ),
        ("Copy as JSX", "<"),
        ("Copy as HTML", "<div"),
        ("Copy node ID", id.as_str()),
        ("Copy XPath", "//RECTANGLE[@name='Card']"),
    ] {
        right_click(card);
        pick(&["Copy/Paste as", entry]);
        let text = copied();
        assert!(text.starts_with(starts), "{entry}: {text:.120}");
        // The HTML names its layers.
        assert!(entry != "Copy as HTML" || text.contains("Card"), "{text}");
    }
    let shown = toasts();
    for message in ["Copied as SVG.", "Copied as HTML.", "Copied as XPath."] {
        assert!(shown.iter().any(|toast| toast == message), "{shown:?}");
    }
    right_click(card);
    pick(&["Copy/Paste as", "Copy as PNG"]);
    assert!(
        toasts().iter().any(|toast| toast == "Copied as PNG."),
        "{:?}",
        toasts()
    );
    right_click(card);
    pick(&["Copy/Paste as", "Copy properties"]);
    right_click(card);
    pick(&["Copy/Paste as", "Paste properties"]);

    right_click(card);
    pick(&["AI image", "Generate image fill…"]);
    assert!(window().global::<U8>().get_prompt_open());
    press_key(Key::Escape);
    let shell = headless_shell().expect("shell");
    shell.borrow_mut().escape_or_deselect();
    assert!(!window().global::<U8>().get_prompt_open());

    right_click(card);
    pick(&["Delete"]);
    assert!(kinds().is_empty());

    show("three");
    pick(&["Order", "Bring to front"]);
    let selected = |ids: Vec<JsString>| {
        headless_app()
            .expect("app")
            .borrow_mut()
            .editor
            .set_selected_ids(ids);
    };
    let ids = layers(|node| node.id.value().cloned().expect("id"));
    selected(vec![ids[0].clone()]);
    right_click((446.0, 244.0));
    pick(&["Order", "Bring to front"]);
    assert_eq!(names(), ["Card 2", "Card 3", "Card 1"]);
    selected(ids.clone());
    right_click((446.0, 244.0));
    pick(&["Group selection"]);
    assert_eq!(kinds(), ["GROUP"]);
    right_click((446.0, 244.0));
    pick(&["Ungroup"]);
    assert_eq!(kinds().len(), 3);
    let before = layers(|node| node.x.value().copied());
    right_click((446.0, 244.0));
    pick(&["Auto arrange", "Tree, left to right"]);
    assert_ne!(layers(|node| node.x.value().copied()), before);

    show("two-pages");
    pick(&["Move to page", "Archive"]);
    let app = headless_app().expect("app");
    // The page in front stays, without the layer and with nothing selected (`moveToPage`).
    assert!(names().is_empty());
    assert!(app.borrow().editor.state.selected_ids.is_empty());
    {
        let app = app.borrow();
        let graph = app.document.graph();
        let archive = graph
            .get_pages(false)
            .into_iter()
            .find(|page| *page != app.page_id)
            .expect("Archive");
        assert_eq!(graph.get_children(&archive).len(), 1);
    }
    undo_restores(&["RECTANGLE"]);

    show("instance");
    pick(&["Detach instance"]);
    assert_eq!(kinds(), ["COMPONENT", "FRAME"]);

    show("text");
    pick(&["Add link"]);
    assert!(window().global::<UI5>().get_link_open());
    window().global::<UI5>().invoke_link_close();

    show("guide");
    pick(&["Remove guide"]);
    let app = headless_app().expect("app");
    let guides = || {
        let app = app.borrow();
        let page = app.document.graph().node(&app.page_id).expect("page");
        page.guides.value().map_or(0, |guides| guides.len())
    };
    assert_eq!(guides(), 0);
    assert!(app.borrow().selected_guide.is_none());
    assert!(run("edit.undo"));
    assert_eq!(guides(), 1);
    // A vertical guide answers within 5 px, and not further away.
    {
        let app = &mut *app.borrow_mut();
        let page = app.page_id.clone();
        let graph = app.document.graph_mut();
        app.editor
            .add_guide(graph, &page, "x", 500.0)
            .expect("guide");
    }
    for (x, hit) in [(770.0, true), (774.0, false)] {
        right_click((x, 600.0));
        assert_eq!(app.borrow().selected_guide.is_some(), hit);
        press_key(Key::Escape);
    }

    let row = show("pages-two");
    pick(&["Rename"]);
    let editing = |window: &MainWindow| {
        window
            .global::<Panels>()
            .get_pages()
            .iter()
            .any(|page| page.editing)
    };
    assert!(editing(&window()));
    press_key(Key::Escape);
    assert!(!editing(&window()));
    right_click(row);
    pick(&["Delete"]);
    let pages = headless_app()
        .expect("app")
        .borrow()
        .document
        .graph()
        .get_pages(false)
        .len();
    assert_eq!(pages, 1);
}

fn pointer_and_keys_follow_reka() {
    show("three");
    let window = window();
    let ui = menu(&window);
    let labelled = |row: i32| ui.get_rows().row_data(row as usize).map(|row| row.label);
    assert_eq!(ui.get_highlighted(), -1, "nothing is highlighted at first");
    press_key(Key::DownArrow);
    assert_eq!(labelled(ui.get_highlighted()).as_deref(), Some("Copy"));
    press_key(Key::End);
    assert_eq!(
        labelled(ui.get_highlighted()).as_deref(),
        Some("Delete"),
        "what deletes stands last"
    );
    press_key("o");
    assert_eq!(labelled(ui.get_highlighted()).as_deref(), Some("Order"));
    wait(1100);
    press_key(Key::RightArrow);
    assert_eq!((ui.get_sub_row() >= 0, ui.get_sub_highlighted()), (true, 0));
    press_key(Key::LeftArrow);
    assert_eq!(ui.get_sub_row(), -1);
    // A letter goes to the next entry that starts with it, past the disabled ones.
    press_key("g");
    assert_eq!(
        labelled(ui.get_highlighted()).as_deref(),
        Some("Group selection")
    );
    wait(1100);
    press_key("d");
    assert_eq!(labelled(ui.get_highlighted()).as_deref(), Some("Delete"));
    wait(1100);
    press_key("d");
    assert_eq!(labelled(ui.get_highlighted()).as_deref(), Some("Duplicate"));
    // The canvas keys do nothing while the menu has them.
    press_key(Key::Delete);
    assert_eq!(kinds().len(), 3);
    press_key(Key::Return);
    assert!(!ui.get_open());
    assert_eq!(kinds().len(), 6, "Enter ran Duplicate");
    // The canvas has the keys again.
    assert!(run("edit.undo"));
    press_key(Key::Escape);

    // Hover opens a submenu after 100 ms; the way to it crosses other rows without closing it.
    show("rect");
    let row = |label: &str| ctx_shots::row_middle(&window, label).expect("row");
    let sub_label = || (ui.get_sub_row() >= 0).then(|| ui.get_sub_label().to_string());
    ctx_shots::hover(&window, row("AI image"));
    assert_eq!(sub_label(), None);
    wait(120);
    assert_eq!(sub_label().as_deref(), Some("AI image"));
    ctx_shots::hover(&window, row("Copy/Paste as"));
    wait(120);
    assert_eq!(sub_label().as_deref(), Some("Copy/Paste as"));
    let (x, y) = row("Copy/Paste as");
    ctx_shots::hover(&window, (x + 90.0, y));
    // The submenu hangs down from its row, so the way to it crosses the rows below.
    let (below_x, below_y) = (x + 100.0, y + 40.0);
    ctx_shots::hover(&window, (below_x, below_y));
    assert_eq!(sub_label().as_deref(), Some("Copy/Paste as"), "on its way");
    ctx_shots::hover(&window, (ui.get_sub_x() + 30.0, ui.get_sub_y() + 18.0));
    assert_eq!(ui.get_sub_highlighted(), 0);
    ctx_shots::hover(&window, row("Duplicate"));
    assert_eq!(sub_label(), None, "another entry closes it");

    // A disabled entry neither highlights nor runs.
    ctx_shots::hover(&window, row("Group selection"));
    assert_eq!(ui.get_highlighted(), -1);
    ctx_shots::click(&window, row("Group selection"), PointerEventButton::Left);
    assert!(ui.get_open());

    // A click outside closes the menu and selects what it hits.
    let app = headless_app().expect("app");
    assert_eq!(app.borrow().editor.state.selected_ids.len(), 1);
    ctx_shots::click(&window, (400.0, 700.0), PointerEventButton::Left);
    wait(20);
    assert!(!ui.get_open() && !ui.get_held());
    assert!(app.borrow().editor.state.selected_ids.is_empty());
    // A right click outside opens the menu there.
    right_click((546.0, 254.0));
    ctx_shots::click(&window, (400.0, 700.0), PointerEventButton::Right);
    wait(20);
    assert!(ui.get_open());
    assert!((ui.get_at_x() - 400.0).abs() < 0.5);
    press_key(Key::Escape);
    // The page menu keeps that click for itself.
    show("pages");
    let selected = app.borrow().editor.state.selected_ids.clone();
    ctx_shots::click(&window, (900.0, 600.0), PointerEventButton::Left);
    assert!(!ui.get_open() && !ui.get_held());
    assert_eq!(app.borrow().editor.state.selected_ids, selected);
}

/// The states no TS shot covers: a group, a linked text, an icon-free layer inside an instance and
/// a component set, from `menu-model/canvas.ts` and `canvas/menu/links.ts`.
fn states_without_a_shot() {
    let labels = || -> Vec<String> {
        menu(&window())
            .get_rows()
            .iter()
            .filter(|row| !row.separator)
            .map(|row| row.label.to_string())
            .collect()
    };
    show("three");
    pick(&["Group selection"]);
    right_click((446.0, 244.0));
    let shown = labels();
    let at = |label: &str| shown.iter().position(|shown| shown == label);
    assert_eq!(at("Ungroup"), at("Frame selection").map(|row| row + 1));
    press_key(Key::Escape);

    // Auto arrange takes layers that share a parent.
    show("three");
    press_key(Key::Escape);
    let app = headless_app().expect("app");
    let select = |ids: Vec<JsString>| app.borrow_mut().editor.set_selected_ids(ids);
    let ids = layers(|node| node.id.value().cloned().expect("id"));
    select(vec![ids[0].clone(), ids[1].clone()]);
    right_click((446.0, 244.0));
    assert!(labels().iter().any(|label| label == "Auto arrange"));
    press_key(Key::Escape);
    assert!(run("selection.frameSelection"));
    select(vec![ids[1].clone(), ids[2].clone()]);
    right_click((766.0, 324.0));
    assert_eq!(app.borrow().editor.state.selected_ids.len(), 2);
    assert!(!labels().iter().any(|label| label == "Auto arrange"));
    press_key(Key::Escape);

    // The boolean commands need an outline from every selected layer: an image fill has none, an
    // empty frame has its box (`canMakeBooleanSourceNode`).
    let union = || {
        let app = headless_app().expect("app");
        let app = app.borrow();
        commands::app_enabled(Some(&app), "selection.booleanUnion")
    };
    show("image");
    press_key(Key::Escape);
    assert!(run("selection.duplicate"));
    let app = headless_app().expect("app");
    let ids = layers(|node| node.id.value().cloned().expect("id"));
    assert_eq!(ids.len(), 2);
    app.borrow_mut().editor.set_selected_ids(ids);
    assert_eq!(union(), Some(false));
    show("layers-three");
    press_key(Key::Escape);
    let app = headless_app().expect("app");
    assert_eq!(app.borrow().editor.state.selected_ids.len(), 3);
    assert_eq!(union(), Some(true));

    // Below the rows of the layers panel, the menu opens for what is selected.
    right_click((98.0, 700.0));
    assert_eq!(app.borrow().editor.state.selected_ids.len(), 3);
    assert!(labels().iter().any(|label| label == "Copy/Paste as"));
    press_key(Key::Escape);

    // A note from there is about the selected layer and stands on it.
    let selected = app.borrow().editor.state.selected_ids[0].clone();
    app.borrow_mut()
        .editor
        .set_selected_ids(vec![selected.clone()]);
    right_click((98.0, 700.0));
    pick(&["Note for agent"]);
    let shown = window();
    let u4 = shown.global::<U4>();
    assert!(u4.get_comment_draft_open());
    u4.invoke_comment_submit_draft("Look".into());
    let app = app.borrow();
    let graph = app.document.graph();
    let JsValue::Object(note) = &graph.comment_threads()[0] else {
        panic!("a note is an object")
    };
    let id = JsValue::string(&selected.spelled());
    assert_eq!(note.get("nodeId"), Some(&id));
    let width = graph
        .node(&selected)
        .and_then(|node| node.width.value().copied());
    assert_eq!(note.get("offsetX"), width.map(JsValue::Number).as_ref());
    drop(app);
    press_key(Key::Escape);

    show("text");
    press_key(Key::Escape);
    let shell = headless_shell().expect("shell");
    assert!(shell.borrow_mut().dispatch("text-add-link"));
    let window = window();
    let ui = window.global::<UI5>();
    ui.set_link_draft("https://example.com/docs".into());
    ui.invoke_link_apply();
    right_click((506.0, 258.0));
    let shown = labels();
    let edit = shown.iter().position(|label| label == "Edit link");
    let edit = edit.expect("Edit link");
    assert_eq!(shown[edit + 1..edit + 3], ["Open link", "Remove link"]);
    // A screen reader hears the shortcut with the name, as in the browser.
    let duplicate = ElementHandle::find_by_accessible_label(&*window, &here("Duplicate ⌘D"))
        .find(|row| row.accessible_role() == Some(AccessibleRole::ListItem));
    assert!(duplicate.is_some());
    press_key(Key::Escape);
}

/// Paste as code styles its HTML in a web view, which macOS runs on the main thread only.
fn main() {
    let dir = std::env::temp_dir().join(format!("pairdraw-context-menu-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("dir");
    let pen = dir.join("doc.pen");
    std::fs::write(&pen, r#"{"version":"2.8","children":[]}"#).expect("write");
    pairdraw_desktop::open_headless(&pen.to_string_lossy(), 1280.0, 800.0).expect("open");
    entries_match_ts_and_places_the_design();
    one_entry_of_every_group_runs();
    pointer_and_keys_follow_reka();
    states_without_a_shot();
    std::fs::remove_dir_all(&dir).expect("cleanup");
    println!("test context_menus ... ok");
}
