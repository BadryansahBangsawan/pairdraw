//! Comments and the custom accent, driven by pointer and key events on Slint's testing backend:
//! the list and its menus, going to a comment, moving pins, drawing a region, the composer's
//! lines and Markdown keys, and the accent's picker in Settings.

use std::time::Duration;

use i_slint_backend_testing::{AccessibleRole, ElementHandle, mock_elapsed_time};
use js_value::JsValue;
use pairdraw_desktop::storage::LocalStorage;
use pairdraw_desktop::{
    CommentThreadRowData, ContextMenuUi, MainWindow, Panels, U4, headless_app, headless_shell,
    headless_window, open_headless_session,
};
use serde_json::{Value, json};
use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{ComponentHandle as _, LogicalPosition, Model as _, SharedString};

const LEFT: PointerEventButton = PointerEventButton::Left;
const RIGHT: PointerEventButton = PointerEventButton::Right;
const AUTHOR: &str = "Lilac Crane";

type Window = std::rc::Rc<MainWindow>;

/// A document with a frame at (300, 200), 200 by 150.
fn open(name: &str) -> Window {
    let dir = std::env::temp_dir().join(format!("pairdraw-u18b-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("dir");
    let pen = dir.join(format!("{name}.pen"));
    std::fs::write(
        &pen,
        r##"{"version":"2.8","children":[{"type":"frame","id":"card","name":"Card","x":300,"y":200,"width":200,"height":150,"fill":"#FFFFFF"}]}"##,
    )
    .expect("write");
    open_headless_session(
        Some(&pen.to_string_lossy()),
        1280.0,
        800.0,
        ui_theme::theme::AppTheme::Dark,
        LocalStorage::memory(),
    )
    .expect("open");
    let window = headless_window().expect("window");
    window.set_show_actions(true);
    let app = headless_app().expect("app");
    {
        let mut app = app.borrow_mut();
        app.viewport.pan_x = 0.0;
        app.viewport.pan_y = 0.0;
        app.viewport.zoom = 1.0;
        app.sync_view();
    }
    {
        let shell = headless_shell().expect("shell");
        let mut shell = shell.borrow_mut();
        shell.set_comment_author_for_shot(AUTHOR);
        shell.choose_tool("COMMENT");
        shell.refresh_panels(true);
    }
    wait(50);
    window
}

fn wait(ms: u64) {
    for _ in 0..ms / 10 {
        mock_elapsed_time(Duration::from_millis(10));
    }
    mock_elapsed_time(Duration::from_millis(ms % 10));
}

fn send(event: WindowEvent) {
    headless_window()
        .expect("window")
        .window()
        .dispatch_event(event);
    wait(1);
}

fn move_to((x, y): (f32, f32)) {
    send(WindowEvent::PointerMoved {
        position: LogicalPosition::new(x, y),
    });
}

fn press_with(at: (f32, f32), button: PointerEventButton) {
    move_to(at);
    send(WindowEvent::PointerPressed {
        position: LogicalPosition::new(at.0, at.1),
        button,
    });
}

fn release_with(at: (f32, f32), button: PointerEventButton) {
    send(WindowEvent::PointerReleased {
        position: LogicalPosition::new(at.0, at.1),
        button,
    });
    wait(20);
}

fn click(at: (f32, f32)) {
    press_with(at, LEFT);
    release_with(at, LEFT);
}

fn right_click(at: (f32, f32)) {
    press_with(at, RIGHT);
    release_with(at, RIGHT);
}

fn drag(points: &[(f32, f32)]) {
    press_with(points[0], LEFT);
    for point in &points[1..] {
        move_to(*point);
    }
    release_with(points[points.len() - 1], LEFT);
}

fn key(key: impl Into<SharedString>) {
    let text = key.into();
    send(WindowEvent::KeyPressed { text: text.clone() });
    send(WindowEvent::KeyReleased { text });
}

fn with_keys(modifiers: &[Key], pressed: impl Into<SharedString>) {
    for modifier in modifiers {
        send(WindowEvent::KeyPressed {
            text: (*modifier).into(),
        });
    }
    key(pressed);
    for modifier in modifiers {
        send(WindowEvent::KeyReleased {
            text: (*modifier).into(),
        });
    }
}

fn type_text(text: &str) {
    for ch in text.chars() {
        key(ch);
    }
}

fn on_canvas(window: &Window, x: f32, y: f32) -> (f32, f32) {
    (window.get_canvas_x() + x, window.get_canvas_y() + y)
}

/// The middles of the visible controls with this label.
fn all(label: &str) -> Vec<(f32, f32)> {
    let window = headless_window().expect("window");
    ElementHandle::find_by_accessible_label(&*window, label)
        .map(|found| (found.absolute_position(), found.size()))
        .filter(|(_, size)| size.width > 0.0)
        .map(|(at, size)| (at.x + size.width / 2.0, at.y + size.height / 2.0))
        .collect()
}

fn center(label: &str) -> (f32, f32) {
    *all(label)
        .first()
        .unwrap_or_else(|| panic!("no control labelled {label}"))
}

/// The labels of the open menu's entries.
fn menu(window: &Window) -> Vec<String> {
    let ui = window.global::<ContextMenuUi>();
    if !ui.get_open() {
        return Vec::new();
    }
    ui.get_rows()
        .iter()
        .filter(|row| !row.separator)
        .map(|row| row.label.to_string())
        .collect()
}

/// Whether each choice of the open menu is on.
fn checks(window: &Window) -> Vec<bool> {
    window
        .global::<ContextMenuUi>()
        .get_rows()
        .iter()
        .filter(|row| !row.separator)
        .map(|row| row.check == 2)
        .collect()
}

fn choose(window: &Window, label: &str) {
    let ui = window.global::<ContextMenuUi>();
    assert!(ui.get_open(), "no menu for {label}");
    let row = ui
        .get_rows()
        .iter()
        .find(|row| row.label == label)
        .unwrap_or_else(|| panic!("no entry {label}"));
    let label = if row.shortcut.is_empty() {
        label.to_owned()
    } else {
        format!("{label} {}", row.shortcut)
    };
    let at = all(&label)
        .into_iter()
        .rfind(|at| at.0 >= ui.get_at_x() - 330.0)
        .unwrap_or_else(|| panic!("no entry {label}"));
    click(at);
}

fn rows(window: &Window) -> Vec<CommentThreadRowData> {
    window.global::<U4>().get_comment_threads().iter().collect()
}

fn previews(window: &Window) -> Vec<String> {
    rows(window)
        .iter()
        .map(|row| row.preview.to_string())
        .collect()
}

/// The row of the list in the right panel. The pin on the canvas has the same name.
fn row_at(preview: &str) -> (f32, f32) {
    let label = format!("{AUTHOR}: {preview}");
    let window = headless_window().expect("window");
    let list = ElementHandle::find_by_accessible_label(&*window, "Comments")
        .find(|found| found.size().height > 200.0)
        .expect("the list of notes");
    let left = list.absolute_position().x;
    all(&label)
        .into_iter()
        .find(|(x, _)| *x > left)
        .unwrap_or_else(|| panic!("no row of {label}"))
}

/// The document's threads as stored.
fn stored() -> Vec<Value> {
    let app = headless_app().expect("app");
    let comments = app.borrow().document.graph().read_comments();
    match comments {
        JsValue::Array(threads) => threads.iter().map(app_collab_extras::from_js).collect(),
        _ => Vec::new(),
    }
}

fn comment(window: &Window, x: f32, y: f32, text: &str) {
    click(on_canvas(window, x, y));
    assert!(
        window.global::<U4>().get_comment_draft_open(),
        "no composer for {text}"
    );
    type_text(text);
    key(Key::Return);
    // Creation times order the threads.
    std::thread::sleep(Duration::from_millis(3));
    key(Key::Escape);
    wait(10);
}

fn steps() -> usize {
    let app = headless_app().expect("app");
    let app = app.borrow();
    (0..)
        .take_while(|depth| app.editor.undo.peek_undo(f64::from(*depth)).is_some())
        .count()
}

fn preference(path: &[&str]) -> Option<Value> {
    let shell = headless_shell().expect("shell");
    let shell = shell.borrow();
    let workspace = shell.workspace.borrow();
    workspace.preference(path).cloned()
}

fn the_list_filters_sorts_and_searches() {
    let window = open("list");
    let u4 = window.global::<U4>();
    assert_eq!(
        u4.get_comments_empty_label(),
        "No comments yet. Click the canvas to leave one."
    );
    comment(&window, 600.0, 200.0, "First");
    comment(&window, 700.0, 300.0, "Second");
    headless_shell()
        .expect("shell")
        .borrow_mut()
        .set_comment_author_for_shot("Olive Panda");
    comment(&window, 650.0, 420.0, "Third");
    assert_eq!(previews(&window), ["Third", "Second", "First"]);
    let page = {
        let app = headless_app().expect("app");
        let app = app.borrow();
        let page = app.document.graph().node(&app.page_id).expect("page");
        page.name.value().expect("name").spelled()
    };
    assert_eq!(rows(&window)[0].place, format!("#3 · {page}"));
    assert_eq!(steps(), 0, "a comment is no undo step");

    // Order.
    click(center("Filter and sort"));
    assert_eq!(
        menu(&window),
        [
            "Newest first",
            "Oldest first",
            "Show resolved comments",
            "Only my threads",
            "Only current page"
        ]
    );
    assert_eq!(checks(&window), [true, false, false, false, false]);
    choose(&window, "Oldest first");
    assert!(menu(&window).is_empty(), "a choice closes the menu");
    assert_eq!(previews(&window), ["First", "Second", "Third"]);

    // Only mine.
    assert!(!u4.get_comments_filtered());
    click(center("Filter and sort"));
    choose(&window, "Only my threads");
    assert_eq!(previews(&window), ["Third"]);
    assert!(u4.get_comments_filtered());
    assert_eq!(preference(&["comments", "onlyMine"]), Some(json!(true)));
    click(center("Filter and sort"));
    assert_eq!(checks(&window), [false, true, false, true, false]);
    // A press on the button only closes its menu.
    click(center("Filter and sort"));
    assert!(menu(&window).is_empty());
    click(center("Filter and sort"));
    choose(&window, "Only my threads");
    assert_eq!(previews(&window).len(), 3);

    // Only this page.
    add_page();
    assert_eq!(previews(&window).len(), 3, "every page's comments show");
    click(center("Filter and sort"));
    choose(&window, "Only current page");
    assert!(rows(&window).is_empty());
    assert_eq!(u4.get_comments_empty_label(), "No comments match.");
    click(center("Filter and sort"));
    choose(&window, "Only current page");

    // The search reads the text and the authors.
    click(center("Search comments"));
    type_text("SEC");
    assert_eq!(previews(&window), ["Second"]);
    key(Key::Escape);
    assert_eq!(previews(&window).len(), 3, "Escape empties the search");
}

fn notes_have_numbers_tabs_and_an_agent() {
    let window = open("notes");
    let u4 = window.global::<U4>();
    comment(&window, 600.0, 200.0, "First");
    comment(&window, 700.0, 300.0, "Second");
    assert_eq!(u4.get_comments_count(), "2 open");
    let numbers: Vec<_> = u4.get_comment_pins().iter().map(|pin| pin.number).collect();
    assert_eq!(numbers, ["1", "2"]);

    // The open note is for the agent chosen in its composer.
    let first = rows(&window).last().expect("First").id.clone();
    u4.invoke_comment_select_thread(first.clone());
    u4.invoke_comment_choose_agent("claude".into());
    assert_eq!(u4.get_comment_agent_name(), "Claude Code");
    u4.invoke_comment_choose_tab("agents".into());
    assert_eq!(previews(&window), ["First"]);
    let row = &rows(&window)[0];
    assert_eq!(
        (row.agent.as_str(), row.status.as_str()),
        ("claude", "For Claude Code")
    );

    u4.invoke_comment_choose_tab("done".into());
    assert_eq!(u4.get_comments_empty_label(), "Nothing done yet.");
    u4.invoke_comment_set_resolved(first, true);
    assert_eq!(previews(&window), ["First"]);
    assert_eq!(u4.get_comments_count(), "1 open");
    u4.invoke_comment_choose_tab("open".into());
    assert_eq!(previews(&window), ["Second"]);
}

fn add_page() {
    let window = headless_window().expect("window");
    window.global::<Panels>().invoke_add_page();
    wait(20);
    key(Key::Escape);
    let shell = headless_shell().expect("shell");
    let mut shell = shell.borrow_mut();
    shell.choose_tool("COMMENT");
    shell.refresh_panels(true);
    drop(shell);
    wait(20);
}

fn a_row_has_a_menu_and_goes_to_its_comment() {
    let window = open("rows");
    let u4 = window.global::<U4>();
    comment(&window, 600.0, 200.0, "First");
    comment(&window, 700.0, 300.0, "Second");

    // The right button on a row, and its "…" button.
    right_click(row_at("First"));
    assert_eq!(
        menu(&window),
        ["Go to comment", "Resolve", "Copy text", "Delete"]
    );
    choose(&window, "Resolve");
    assert_eq!(previews(&window), ["Second"]);
    assert_eq!(stored()[0]["resolved"], json!(true));
    let row = row_at("Second");
    move_to(row);
    wait(20);
    let more = all("More actions");
    click(more[0]);
    assert_eq!(menu(&window).len(), 4);
    choose(&window, "Resolve");
    assert_eq!(
        u4.get_comments_empty_label(),
        "All comments are resolved. Show resolved comments to read them."
    );
    click(center("Filter and sort"));
    choose(&window, "Show resolved comments");
    assert!(rows(&window).iter().all(|row| row.resolved));
    right_click(row_at("First"));
    assert_eq!(menu(&window)[1], "Reopen");
    choose(&window, "Reopen");
    assert_eq!(stored()[0]["resolved"], json!(false));

    // From another page, far from what the view shows, a row goes to its comment.
    add_page();
    let app = headless_app().expect("app");
    {
        let mut app = app.borrow_mut();
        app.viewport.pan_x = -5000.0;
        app.viewport.zoom = 2.0;
        app.sync_view();
    }
    let page = app.borrow().editor.state.current_page_id.clone();
    click(row_at("First"));
    assert_ne!(app.borrow().editor.state.current_page_id, page);
    assert!(u4.get_comment_card_open());
    assert_eq!(u4.get_comment_card_text(), "First");
    let (x, y) = app.borrow().viewport.canvas_to_screen(600.0, 200.0);
    let (width, height) = {
        let app = app.borrow();
        (app.viewport.width, app.viewport.height)
    };
    assert!(
        (x - width / 2.0).abs() < 40.0 && (y - height / 2.0).abs() < 40.0,
        "the pin is in the middle, not at {x}, {y}"
    );
    assert!(rows(&window).iter().any(|row| row.active));

    // Deleting asks first; Escape keeps, Enter deletes and leaves a tombstone.
    right_click(row_at("First"));
    choose(&window, "Delete");
    assert!(u4.get_comment_delete_open());
    key(Key::Escape);
    assert!(!u4.get_comment_delete_open());
    assert_eq!(rows(&window).len(), 2);
    right_click(row_at("First"));
    choose(&window, "Delete");
    key(Key::Return);
    assert!(!u4.get_comment_delete_open());
    assert_eq!(previews(&window), ["Second"]);
    assert_eq!(stored()[0]["deleted"], json!(true));
    assert!(!u4.get_comment_card_open());
}

fn a_pin_opens_drags_and_has_a_menu() {
    let window = open("pins");
    let u4 = window.global::<U4>();
    comment(&window, 350.0, 250.0, "On the card");
    let first = stored()[0].clone();
    assert_eq!(first["nodeName"], json!("Card"));
    assert_eq!(
        (&first["offsetX"], &first["offsetY"]),
        (&json!(50.0), &json!(50.0))
    );
    let pin = on_canvas(&window, 366.0, 234.0);

    // A click opens the card and another closes it.
    click(pin);
    assert!(u4.get_comment_card_open());
    click(pin);
    assert!(!u4.get_comment_card_open());

    // Under three pixels it is still a click; past them the pin goes along.
    press_with(pin, LEFT);
    move_to((pin.0 + 2.0, pin.1));
    release_with((pin.0 + 2.0, pin.1), LEFT);
    assert!(u4.get_comment_card_open());
    key(Key::Escape);
    assert!(!u4.get_comment_card_open());
    press_with(pin, LEFT);
    move_to((pin.0 + 100.0, pin.1 + 20.0));
    let shown = u4.get_comment_pins().row_data(0).expect("pin");
    assert!(shown.dragging);
    assert_eq!((shown.x, shown.y), (450.0, 270.0), "the pin follows");
    assert_eq!(
        stored()[0]["offsetX"],
        json!(50.0),
        "nothing is written yet"
    );
    let off = (pin.0 + 300.0, pin.1 + 20.0);
    move_to(off);
    release_with(off, LEFT);
    let moved = stored()[0].clone();
    assert_eq!((&moved["x"], &moved["y"]), (&json!(650.0), &json!(270.0)));
    assert_eq!(moved["nodeId"], Value::Null, "it left the card");
    assert!(!u4.get_comment_card_open(), "a drag is no click");
    assert_eq!(steps(), 0);

    // The pins go along with the canvas under them.
    send(WindowEvent::PointerScrolled {
        position: LogicalPosition::new(off.0, off.1 + 200.0),
        delta_x: 0.0,
        delta_y: 40.0,
    });
    let shown = u4.get_comment_pins().row_data(0).expect("pin");
    let pan = headless_app().expect("app").borrow().viewport.pan_y;
    assert_ne!(pan, 0.0);
    assert_eq!(f64::from(shown.y), 270.0 + pan);
    send(WindowEvent::PointerScrolled {
        position: LogicalPosition::new(off.0, off.1 + 200.0),
        delta_x: 0.0,
        delta_y: -40.0,
    });

    // With another tool the pins stay, and Hide comments takes them away.
    headless_shell()
        .expect("shell")
        .borrow_mut()
        .choose_tool("SELECT");
    wait(20);
    assert_eq!(u4.get_comment_pins().row_count(), 1);
    right_click(on_canvas(&window, 666.0, 254.0));
    assert_eq!(
        menu(&window),
        ["Resolve", "Copy text", "Delete", "Hide comments"]
    );
    choose(&window, "Hide comments");
    assert_eq!(u4.get_comment_pins().row_count(), 0);
}

fn a_drawn_ring_is_a_region() {
    let window = open("region");
    let u4 = window.global::<U4>();
    let at = |x, y| on_canvas(&window, x, y);
    press_with(at(550.0, 200.0), LEFT);
    move_to(at(553.0, 200.0));
    assert_eq!(u4.get_comment_strokes().row_count(), 0, "3 px is a click");
    for point in [
        (650.0, 200.0),
        (660.0, 300.0),
        (560.0, 310.0),
        (550.0, 205.0),
    ] {
        move_to(at(point.0, point.1));
    }
    assert_eq!(u4.get_comment_strokes().row_count(), 1, "the line shows");
    assert!(!u4.get_comment_draft_open());
    release_with(at(550.0, 205.0), LEFT);
    assert!(u4.get_comment_draft_open());
    type_text("This block");
    key(Key::Return);
    let thread = stored()[0].clone();
    assert!(thread["region"].is_object(), "no region in {thread}");
    assert_eq!(u4.get_comment_strokes().row_count(), 1);
    assert!(u4.get_comment_card_open());

    // With the card open a press on the canvas only closes it.
    click(at(300.0, 500.0));
    assert!(!u4.get_comment_card_open() && !u4.get_comment_draft_open());

    // Escape takes back a line being drawn, and leaving the tool drops an unsent comment.
    press_with(at(300.0, 500.0), LEFT);
    move_to(at(400.0, 500.0));
    assert_eq!(u4.get_comment_strokes().row_count(), 2);
    key(Key::Escape);
    assert_eq!(u4.get_comment_strokes().row_count(), 1);
    release_with(at(400.0, 500.0), LEFT);
    assert!(!u4.get_comment_draft_open());
    drag(&[at(300.0, 500.0), at(400.0, 500.0), at(400.0, 560.0)]);
    assert!(u4.get_comment_draft_open());
    headless_shell()
        .expect("shell")
        .borrow_mut()
        .choose_tool("SELECT");
    wait(10);
    assert!(!u4.get_comment_draft_open());
    assert_eq!(stored().len(), 1);
}

fn the_composer_writes_lines_and_markdown() {
    let window = open("composer");
    let u4 = window.global::<U4>();
    click(on_canvas(&window, 600.0, 300.0));
    // Nothing to send yet.
    key(" ");
    key(Key::Return);
    assert!(u4.get_comment_draft_open());
    assert!(stored().is_empty());
    key(Key::Backspace);

    // Enter with a modifier breaks the line and sends nothing.
    type_text("a");
    with_keys(&[Key::Control], Key::Return);
    type_text("b");
    with_keys(&[Key::Alt], Key::Return);
    with_keys(&[Key::Meta], Key::Return);
    assert_eq!(u4.get_comment_draft_text(), "a\nb\n\n");
    assert!(stored().is_empty());
    for _ in 0..5 {
        key(Key::Backspace);
    }

    type_text("- one");
    with_keys(&[Key::Shift], Key::Return);
    assert_eq!(u4.get_comment_draft_text(), "- one\n- ", "a list goes on");
    type_text("two");
    with_keys(&[Key::Shift], Key::Return);
    with_keys(&[Key::Shift], Key::Return);
    assert_eq!(
        u4.get_comment_draft_text(),
        "- one\n- two\n",
        "an empty item ends it"
    );
    type_text("word");
    for _ in 0..4 {
        with_keys(&[Key::Shift], Key::LeftArrow);
    }
    with_keys(&[Key::Control], "b");
    assert_eq!(u4.get_comment_draft_text(), "- one\n- two\n**word**");
    with_keys(&[Key::Control], "b");
    assert_eq!(
        u4.get_comment_draft_text(),
        "- one\n- two\nword",
        "the same key takes it off, so the word is still selected"
    );
    with_keys(&[Key::Control], "i");
    let italic = u4.get_comment_draft_text().to_string();
    assert_ne!(italic, "- one\n- two\nword");
    key(Key::Return);
    assert_eq!(stored()[0]["text"], json!(italic));

    // The card's reply box takes the keys next.
    assert!(u4.get_comment_card_open());
    type_text("Agreed");
    key(Key::Return);
    let thread = stored()[0].clone();
    assert_eq!(thread["replies"][0]["text"], json!("Agreed"));
    assert_eq!(u4.get_comment_reply_text(), "");
    assert_eq!(rows(&window)[0].reply_count, 1);
    assert_eq!(rows(&window)[0].replies, "Replies: 1");

    // A task is drawn with its box, not as its marks.
    type_text("- [x] ship it");
    key(Key::Return);
    let tasks: Vec<_> = ElementHandle::find_by_accessible_label(&*window, "Task")
        .filter(|found| found.accessible_role() == Some(AccessibleRole::Checkbox))
        .collect();
    assert!(!tasks.is_empty(), "the task has its box");
    assert!(
        tasks
            .iter()
            .all(|task| task.accessible_checked() == Some(true))
    );
    key(Key::Escape);
    assert!(!u4.get_comment_card_open());
    assert_eq!(steps(), 0);
}

fn settings_pick_any_accent() {
    let window = open("accent");
    let panels = window.global::<Panels>();
    let accent = || preference(&["appearance", "accent"]);
    let before = accent();
    headless_shell()
        .expect("shell")
        .borrow_mut()
        .open_settings();
    wait(50);
    click(center("Custom color"));
    assert!(panels.get_picker_open());
    assert_eq!(accent(), before, "opening changes nothing");

    // The colour area applies as it is dragged, and Escape puts the accent back.
    let (x, y) = center("Color picker");
    press_with((x, y - 60.0), LEFT);
    move_to((x + 30.0, y - 80.0));
    let picked = accent();
    assert_eq!(
        picked.as_ref().and_then(|value| value.get("kind")),
        Some(&json!("custom")),
        "{picked:?}"
    );
    release_with((x + 30.0, y - 80.0), LEFT);
    key(Key::Escape);
    assert!(!panels.get_picker_open());
    assert!(window.get_settings_open(), "only the picker closed");
    assert_eq!(accent(), before);

    // A press outside keeps what was picked.
    click(center("Custom color"));
    let (x, y) = center("Color picker");
    click((x + 30.0, y - 80.0));
    click((20.0, 780.0));
    assert!(!panels.get_picker_open());
    assert!(window.get_settings_open());
    assert_eq!(accent(), picked);
    assert_eq!(steps(), 0);

    // A preset takes over, and Escape closes Settings once no picker is open.
    click(center("blue"));
    assert_eq!(accent(), Some(json!({"kind": "preset", "preset": "blue"})));
    key(Key::Escape);
    assert!(!window.get_settings_open());
}

/// One test, because Slint's testing backend belongs to one thread; each scenario opens its own
/// document, and all of them run so one failure does not hide the next.
#[test]
fn comments_and_the_accent_answer_the_pointer_and_the_keys() {
    let scenarios: [(&str, fn()); 7] = [
        (
            "notes_have_numbers_tabs_and_an_agent",
            notes_have_numbers_tabs_and_an_agent,
        ),
        (
            "the_list_filters_sorts_and_searches",
            the_list_filters_sorts_and_searches,
        ),
        (
            "a_row_has_a_menu_and_goes_to_its_comment",
            a_row_has_a_menu_and_goes_to_its_comment,
        ),
        (
            "a_pin_opens_drags_and_has_a_menu",
            a_pin_opens_drags_and_has_a_menu,
        ),
        ("a_drawn_ring_is_a_region", a_drawn_ring_is_a_region),
        (
            "the_composer_writes_lines_and_markdown",
            the_composer_writes_lines_and_markdown,
        ),
        ("settings_pick_any_accent", settings_pick_any_accent),
    ];
    let failed: Vec<&str> = scenarios
        .iter()
        .filter(|(_, run)| std::panic::catch_unwind(run).is_err())
        .map(|(name, _)| *name)
        .collect();
    assert!(failed.is_empty(), "failed: {failed:?}");
}
