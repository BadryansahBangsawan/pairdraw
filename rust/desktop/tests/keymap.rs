//! Shortcuts the user changes: the Shortcuts page of Settings, and that every key, menu item, label
//! and window follows it. The menu's shortcuts are on, as in `tests/keys2.rs`, whose helpers these
//! are.
#![allow(dead_code)]

use std::rc::Rc;

use i_slint_backend_testing::{AccessibleRole, ElementHandle};
use pairdraw_desktop::shell::keymap::{STORAGE_KEY, as_shown_here as here};
use pairdraw_desktop::shell::keys::{Held, KeyInput, before_key};
use pairdraw_desktop::shell::windows;
use pairdraw_desktop::storage::LocalStorage;
use pairdraw_desktop::{
    App, MainWindow, MenuModel, SH, ShortcutUi, allow_headless_windows, headless_app,
    headless_shell, headless_window, open_headless_session,
};
use scene_graph::types::SceneNode;
use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::winit_030::winit::keyboard::{KeyCode, PhysicalKey};
use slint::{ComponentHandle as _, LogicalPosition, Model as _, SharedString};
use ui_theme::theme::AppTheme;

const ONE_TEXT: &str = r##"{"version":"2.8","children":[
    {"type":"text","id":"t1","name":"Words","x":0,"y":0,"content":"Hello","fontSize":24,"fill":"#111111"}
]}"##;

const TWO_LAYERS: &str = r##"{"version":"2.8","children":[
    {"type":"rectangle","id":"r1","name":"One","x":0,"y":0,"width":100,"height":80,"fill":"#ff0000"},
    {"type":"rectangle","id":"r2","name":"Two","x":200,"y":0,"width":100,"height":80,"fill":"#00ff00"}
]}"##;

const MAC: bool = cfg!(target_os = "macos");

// ---------------------------------------------------------------------------------------------
// The window

fn open(document: &str) {
    open_tall(document, 800.0);
}

fn open_tall(document: &str, height: f64) {
    let dir = std::env::temp_dir().join(format!("pairdraw-keymap-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("dir");
    let pen = dir.join("doc.pen");
    std::fs::write(&pen, document).expect("write");
    pairdraw_desktop::open_headless(&pen.to_string_lossy(), 1280.0, height).expect("open");
    window().global::<MenuModel>().set_native_menu(true);
    settle();
}

fn window() -> Rc<MainWindow> {
    headless_window().expect("window")
}

fn settle() {
    i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(50));
}

fn run(command: &str) -> bool {
    let shell = headless_shell().expect("shell");
    let ran = shell.borrow_mut().dispatch(command);
    settle();
    ran
}

/// What macOS types for a key held with Option on the ABC layout, read from `UCKeyTranslate`;
/// `None` is a dead key, which types nothing until the next one.
fn option_types(letter: char, shift: bool) -> Option<&'static str> {
    Some(match (letter, shift) {
        ('a', false) => "å",
        ('a', true) => "Å",
        ('d', false) => "∂",
        ('e', false) | ('i', false) | ('n', false) | ('u', false) => return None,
        ('e', true) => "´",
        ('f', false) => "ƒ",
        ('f', true) => "Ï",
        ('h', false) => "˙",
        ('i', true) => "ˆ",
        ('r', false) => "®",
        ('r', true) => "‰",
        ('s', false) => "ß",
        ('s', true) => "Í",
        ('u', true) => "¨",
        ('v', false) => "√",
        ('w', false) => "∑",
        other => panic!("read what ⌥{other:?} types first"),
    })
}

/// The character `key` types with Shift on the US layout.
fn shifted(key: char) -> char {
    const PLAIN: &str = "1234567890-=[]\\;',./`";
    const SHIFT: &str = "!@#$%^&*()_+{}|:\"<>?~";
    PLAIN
        .chars()
        .position(|plain| plain == key)
        .and_then(|at| SHIFT.chars().nth(at))
        .unwrap_or_else(|| key.to_ascii_uppercase())
}

fn physical(key: char) -> PhysicalKey {
    use KeyCode::*;
    PhysicalKey::Code(match key {
        'a'..='z' => [
            KeyA, KeyB, KeyC, KeyD, KeyE, KeyF, KeyG, KeyH, KeyI, KeyJ, KeyK, KeyL, KeyM, KeyN,
            KeyO, KeyP, KeyQ, KeyR, KeyS, KeyT, KeyU, KeyV, KeyW, KeyX, KeyY, KeyZ,
        ][key as usize - 'a' as usize],
        '0'..='9' => [
            Digit0, Digit1, Digit2, Digit3, Digit4, Digit5, Digit6, Digit7, Digit8, Digit9,
        ][key as usize - '0' as usize],
        '-' => Minus,
        '=' => Equal,
        '[' => BracketLeft,
        ']' => BracketRight,
        '\\' => Backslash,
        '\'' => Quote,
        ',' => Comma,
        '/' => Slash,
        ' ' => Space,
        other => panic!("which key is {other:?}"),
    })
}

/// A key press as the window system tells it: the modifiers, then the key with what it types
/// (`text` of `None` for a dead key), through the same filter as the app's window.
fn strike(text: Option<SharedString>, physical: PhysicalKey, held: Held) {
    let shell = headless_shell().expect("shell");
    // Slint names ⌘ Control and ⌃ Meta on macOS.
    let modifiers: Vec<SharedString> = [
        (held.command, Key::Control),
        (held.control, Key::Meta),
        (held.option, Key::Alt),
        (held.shift, Key::Shift),
    ]
    .into_iter()
    .filter(|(held, _)| *held)
    .map(|(_, key)| key.into())
    .collect();
    let window = window();
    shell.borrow_mut().follow_modifiers(held);
    for text in &modifiers {
        window
            .window()
            .dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
    }
    let types = text
        .as_ref()
        .map(|text| text.to_string())
        .filter(|text| !text.chars().any(|ch| ch.is_control() || ch >= '\u{f700}'));
    for pressed in [true, false] {
        let key = KeyInput {
            types: types.clone(),
            alone: None,
            physical,
            pressed,
            repeat: false,
        };
        if before_key(&window, &shell, &key) {
            continue;
        }
        let Some(text) = text.clone() else { continue };
        window.window().dispatch_event(if pressed {
            WindowEvent::KeyPressed { text }
        } else {
            WindowEvent::KeyReleased { text }
        });
    }
    shell.borrow_mut().follow_modifiers(Held::default());
    for text in modifiers.into_iter().rev() {
        window
            .window()
            .dispatch_event(WindowEvent::KeyReleased { text });
    }
    settle();
}

/// Presses the key that types `key` alone on the US layout.
fn press(key: char, held: Held) {
    let text = if held.option && MAC && !held.command && !held.control {
        option_types(key, held.shift).map(SharedString::from)
    } else if held.shift {
        Some(shifted(key).into())
    } else {
        Some(key.into())
    };
    strike(text, physical(key), held);
}

fn press_named(key: Key, code: KeyCode, held: Held) {
    // Slint names Shift+Tab apart.
    let key = if key == Key::Tab && held.shift {
        Key::Backtab
    } else {
        key
    };
    strike(Some(key.into()), PhysicalKey::Code(code), held);
}

fn plain(key: char) {
    press(key, Held::default());
}

fn backspace() {
    press_named(Key::Backspace, KeyCode::Backspace, Held::default());
}

fn escape() {
    press_named(Key::Escape, KeyCode::Escape, Held::default());
}

fn enter() {
    press_named(Key::Return, KeyCode::Enter, Held::default());
}

const NONE: Held = Held {
    command: false,
    option: false,
    shift: false,
    control: false,
};
const COMMAND: Held = Held {
    command: true,
    ..NONE
};
const SHIFT: Held = Held {
    shift: true,
    ..NONE
};
const OPTION: Held = Held {
    option: true,
    ..NONE
};

fn click(position: LogicalPosition) {
    let button = PointerEventButton::Left;
    for event in [
        WindowEvent::PointerMoved { position },
        WindowEvent::PointerPressed { position, button },
        WindowEvent::PointerReleased { position, button },
    ] {
        window().window().dispatch_event(event);
    }
    settle();
}

fn click_element(element: &ElementHandle) {
    let (origin, size) = (element.absolute_position(), element.size());
    click(LogicalPosition::new(
        origin.x + size.width / 2.0,
        origin.y + size.height / 2.0,
    ));
}

fn element(label: &str, role: AccessibleRole) -> ElementHandle {
    ElementHandle::find_by_accessible_label(&*window(), label)
        .find(|element| element.accessible_role() == Some(role))
        .unwrap_or_else(|| {
            let all: Vec<_> = i_slint_backend_testing::ElementQuery::from_root(&*window())
                .find_all()
                .iter()
                .filter(|element| element.accessible_role() == Some(role))
                .filter_map(|element| element.accessible_label())
                .collect();
            panic!("no {role:?} {label:?} in {all:?}")
        })
}

fn field_value(label: &str) -> String {
    element(label, AccessibleRole::TextInput)
        .accessible_value()
        .map(|value| value.to_string())
        .unwrap_or_default()
}

// ---------------------------------------------------------------------------------------------
// The document

fn layers() -> usize {
    let app = headless_app().expect("app");
    let app = app.borrow();
    app.document.graph().get_children(&app.page_id).len()
}

fn selected() -> Vec<String> {
    let app = headless_app().expect("app");
    let app = app.borrow();
    let graph = app.document.graph();
    app.editor
        .state
        .selected_ids
        .iter()
        .filter_map(|id| Some(graph.node(id)?.name.value()?.spelled()))
        .collect()
}

/// The page is not a layer; an opened file names it after its first one.
fn layer_named<'a>(app: &'a App, name: &str) -> Option<&'a SceneNode> {
    app.document
        .graph()
        .nodes()
        .filter(|node| node.id.value() != Some(&app.page_id))
        .find(|node| node.name.value().is_some_and(|own| own.spelled() == name))
}

fn select(names: &[&str]) {
    let app = headless_app().expect("app");
    {
        let mut app = app.borrow_mut();
        let ids: Vec<_> = names
            .iter()
            .map(|name| {
                layer_named(&app, name)
                    .and_then(|node| node.id.value().cloned())
                    .unwrap_or_else(|| panic!("no layer {name:?}"))
            })
            .collect();
        let app = &mut *app;
        app.editor
            .select(app.document.graph(), &ids, false)
            .expect("select");
    }
    headless_shell().expect("shell").borrow().refresh_menu();
    settle();
}

fn layer_text(name: &str) -> String {
    let app = headless_app().expect("app");
    let app = app.borrow();
    layer_named(&app, name)
        .map(scene_graph::types::encode_node)
        .unwrap_or_default()
}

fn tool() -> &'static str {
    let app = headless_app().expect("app");
    let app = app.borrow();
    app.editor.view.active_tool
}

// ---------------------------------------------------------------------------------------------
// The page

const COMMAND_SHIFT: Held = Held {
    command: true,
    shift: true,
    ..NONE
};

/// Opens the page. How Settings hosts it is not this file's concern.
fn open_page() {
    headless_shell()
        .expect("shell")
        .borrow_mut()
        .open_shortcut_settings();
    settle();
}

fn close_page() {
    headless_shell()
        .expect("shell")
        .borrow_mut()
        .close_settings();
    settle();
}

fn settings_open() -> bool {
    headless_shell().expect("shell").borrow().settings_is_open()
}

/// The page's rows: name, keys, the line under the name.
fn rows() -> Vec<(String, String, String)> {
    let mut rows = Vec::new();
    for group in window().global::<ShortcutUi>().get_groups().iter() {
        rows.extend(group.rows.iter().map(|row| {
            (
                row.label.to_string(),
                row.spoken.to_string(),
                row.detail.to_string(),
            )
        }));
    }
    rows
}

fn names() -> Vec<String> {
    rows().into_iter().map(|(name, ..)| name).collect()
}

fn row(name: &str) -> (String, String) {
    rows()
        .into_iter()
        .find(|(own, ..)| own == name)
        .map(|(_, keys, detail)| (keys, detail))
        .unwrap_or_else(|| panic!("no row {name:?}"))
}

fn search(text: &str) {
    click_element(&element(
        "Type a name, or press the keys",
        AccessibleRole::TextInput,
    ));
    escape();
    if !settings_open() {
        open_page();
        click_element(&element(
            "Type a name, or press the keys",
            AccessibleRole::TextInput,
        ));
    }
    // The keys a name is typed with; what stands before a mark is enough to find it.
    let typed = text
        .split([':', '…'])
        .next_back()
        .filter(|end| !end.is_empty());
    for ch in typed.unwrap_or(text).trim_matches(['…', ' ']).chars() {
        if ch == ' ' {
            press_named(Key::Space, KeyCode::Space, NONE);
        } else {
            plain(ch);
        }
    }
}

/// Clicks the keys of the command `name`, found by its name.
fn record(name: &str) {
    search(&name.to_lowercase());
    let keys = row(name).0;
    click_element(&element(&format!("{name}: {keys}"), AccessibleRole::Button));
    assert!(waiting(name), "{name} waits for keys");
}

fn waiting(name: &str) -> bool {
    let label = format!("{name}: Press the new keys");
    ElementHandle::find_by_accessible_label(&*window(), &label)
        .next()
        .is_some()
}

fn button(label: &str) {
    click_element(&element(label, AccessibleRole::Button));
}

/// The command `name` gets the keys `press` strikes, in the page; the page is closed after.
fn change(name: &str, press: impl Fn()) {
    open_page();
    record(name);
    press();
    close_page();
}

fn stored() -> Option<String> {
    let shell = headless_shell().expect("shell");
    let shell = shell.borrow();
    let workspace = shell.workspace.borrow();
    workspace.storage.get(STORAGE_KEY)
}

fn sheet_row(name: &str) -> Option<String> {
    let shell = headless_shell().expect("shell");
    let sections = shell.borrow().shortcut_sections();
    sections
        .iter()
        .flat_map(|section| &section.entries)
        .find(|entry| entry.label == name)
        .map(|entry| entry.shortcut.clone())
}

fn tool_tips() -> Vec<String> {
    let tools = window().get_tools();
    tools.iter().map(|tool| tool.tip.to_string()).collect()
}

// ---------------------------------------------------------------------------------------------
// Cases

fn a_tool_gets_another_letter() {
    open(TWO_LAYERS);
    plain('o');
    assert_eq!(tool(), "ELLIPSE");
    escape();
    open_page();
    record("Ellipse");
    plain('e');
    assert_eq!(row("Ellipse"), ("E".into(), "Changed from O".into()));
    assert!(settings_open());
    close_page();
    plain('o');
    assert_ne!(tool(), "ELLIPSE", "O is free");
    plain('e');
    assert_eq!(tool(), "ELLIPSE");
    assert_eq!(sheet_row("Ellipse").as_deref(), Some("E"));
    plain('r');
    assert_eq!(tool(), "RECTANGLE");
}

fn a_menu_command_gets_other_keys() {
    open(TWO_LAYERS);
    change("Duplicate", || press('e', COMMAND));
    select(&["One"]);
    press('d', COMMAND);
    assert_eq!(layers(), 2, "⌘D is free");
    press('e', COMMAND);
    assert_eq!(layers(), 3);
    assert_eq!(sheet_row("Duplicate").as_deref(), Some(here("⌘E").as_str()));
}

fn a_command_loses_its_key() {
    open(TWO_LAYERS);
    change("Duplicate", backspace);
    select(&["One"]);
    press('d', COMMAND);
    assert_eq!(layers(), 2);
    assert_eq!(sheet_row("Duplicate"), None);
    open_page();
    assert_eq!(row("Duplicate"), (String::new(), here("Changed from ⌘D")));
    // By mouse it still runs.
    close_page();
    assert!(run("selection.duplicate"));
    assert_eq!(layers(), 3);
}

fn two_commands_swap_their_keys() {
    open(TWO_LAYERS);
    open_page();
    record("Duplicate");
    press('g', COMMAND);
    let detail = row("Duplicate").1;
    assert_eq!(detail, here("⌘G already belongs to Group selection"));
    // Nothing changed yet; Keep leaves all as it was.
    assert_eq!(stored(), None);
    button(&here("Keep ⌘D"));
    assert_eq!(row("Duplicate"), (here("⌘D"), String::new()));
    assert_eq!(stored(), None);
    // The focus is back on the keys: Return asks for new ones.
    enter();
    assert!(waiting("Duplicate"));
    press('g', COMMAND);
    button(&here("Use ⌘G here"));
    assert_eq!(row("Duplicate").0, here("⌘G"));
    record("Group selection");
    press('d', COMMAND);
    assert_eq!(
        row("Group selection"),
        (here("⌘D"), here("Changed from ⌘G"))
    );
    close_page();

    select(&["One", "Two"]);
    press('d', COMMAND);
    assert_eq!(layers(), 1, "⌘D groups");
    press('g', COMMAND);
    assert_eq!(layers(), 2, "⌘G duplicates");
}

fn a_command_whose_key_went_shows_none() {
    open(TWO_LAYERS);
    open_page();
    record("Duplicate");
    press('g', COMMAND);
    // The safe answer has the focus: Tab goes on to the other one.
    press_named(Key::Tab, KeyCode::Tab, NONE);
    enter();
    search("group selection");
    assert_eq!(
        row("Group selection"),
        (String::new(), here("Changed from ⌘G"))
    );
    close_page();
    select(&["One", "Two"]);
    press('g', COMMAND);
    assert_eq!(layers(), 4, "⌘G duplicates both and groups none");
}

fn a_key_goes_back_to_what_it_was() {
    open(TWO_LAYERS);
    change("Ellipse", || plain('e'));
    change("Duplicate", || press('e', COMMAND));
    open_page();
    search("ellipse");
    button("Reset to default: Ellipse");
    assert_eq!(row("Ellipse"), ("O".into(), String::new()));
    search("");
    // Reset all asks first.
    button("Reset all");
    assert!(stored().is_some());
    button("Cancel");
    assert!(stored().is_some());
    button("Reset all");
    let confirm: Vec<_> =
        ElementHandle::find_by_accessible_label(&*window(), "Reset all").collect();
    click_element(confirm.last().expect("the answer"));
    assert_eq!(stored(), None);
    assert!(settings_open());
    close_page();
    select(&["One"]);
    press('d', COMMAND);
    assert_eq!(layers(), 3);
    plain('o');
    assert_eq!(tool(), "ELLIPSE");
}

/// The key of a command that lost it to another is asked for again, not taken.
fn a_reset_asks_for_a_taken_key() {
    open(TWO_LAYERS);
    open_page();
    record("Duplicate");
    press('g', COMMAND);
    button(&here("Use ⌘G here"));
    search("group selection");
    button("Reset to default: Group selection");
    assert_eq!(
        row("Group selection").1,
        here("⌘G already belongs to Duplicate")
    );
    button(&here("Use ⌘G here"));
    assert_eq!(row("Group selection"), (here("⌘G"), String::new()));
    search("duplicate");
    assert_eq!(row("Duplicate"), (String::new(), here("Changed from ⌘D")));
}

fn keys_others_need_are_refused() {
    open(TWO_LAYERS);
    open_page();
    record("Duplicate");
    press('q', COMMAND);
    let system = here("The system needs ⌘Q. Press other keys.");
    assert_eq!(row("Duplicate").1, system);
    assert!(waiting("Duplicate"));
    press(',', COMMAND);
    assert_eq!(row("Duplicate").1, system.replace('Q', ","));
    enter();
    let typing = "is needed to type and move around. Press other keys.";
    assert_eq!(
        row("Duplicate").1,
        format!("{} {typing}", if MAC { "Return" } else { "Enter" })
    );
    press_named(Key::Tab, KeyCode::Tab, NONE);
    assert_eq!(row("Duplicate").1, format!("Tab {typing}"));
    press_named(Key::LeftArrow, KeyCode::ArrowLeft, NONE);
    assert_eq!(row("Duplicate").1, format!("← {typing}"));
    // Escape gives the recording up, and only that.
    escape();
    assert!(!waiting("Duplicate"));
    assert!(settings_open());
    assert_eq!(row("Duplicate"), (here("⌘D"), String::new()));
    assert_eq!(stored(), None);
    escape();
    assert!(!settings_open());
}

fn a_click_elsewhere_gives_the_recording_up() {
    open(TWO_LAYERS);
    open_page();
    record("Duplicate");
    click_element(&element(
        "Type a name, or press the keys",
        AccessibleRole::TextInput,
    ));
    assert!(!waiting("Duplicate"));
    plain('s');
    assert_eq!(stored(), None);
}

fn the_page_is_searched_by_name_and_by_keys() {
    open(TWO_LAYERS);
    open_page();
    let all = rows().len();
    assert!(all > 120, "{all} rows");
    let raw: Vec<_> = names()
        .into_iter()
        .filter(|name| !name.starts_with(char::is_uppercase))
        .collect();
    assert!(raw.is_empty(), "rows without a name: {raw:?}");
    search("ellip");
    assert_eq!(names(), ["Ellipse"]);
    // Keys of the menu and of the app itself do not run here.
    search("");
    press('g', COMMAND);
    assert_eq!(names(), ["Group selection"]);
    assert_eq!(window().global::<ShortcutUi>().get_query(), here("⌘G"));
    press('s', COMMAND);
    assert_eq!(names(), ["Save"]);
    press('k', COMMAND);
    assert_eq!(names(), ["Command palette"]);
    if MAC {
        press('a', OPTION);
        assert_eq!(names(), ["Align left"]);
    }
    backspace();
    assert_eq!(rows().len(), all);
    // One letter is a key.
    plain('o');
    assert_eq!(names(), ["Ellipse"]);
    search("no such thing");
    assert!(rows().is_empty());
    button("Show all shortcuts");
    assert_eq!(rows().len(), all);
}

fn the_page_is_filtered() {
    open(TWO_LAYERS);
    change("Ellipse", || plain('e'));
    open_page();
    let pick = |at: i32| {
        element("Which shortcuts to show", AccessibleRole::Combobox)
            .invoke_accessible_default_action();
        settle();
        window()
            .global::<pairdraw_desktop::Panels>()
            .invoke_menu_pick(at);
        settle();
    };
    pick(1);
    assert_eq!(names(), ["Ellipse"]);
    pick(2);
    let without = names();
    for name in ["Polygon", "Star", "Copy as SVG", "Paste as code"] {
        assert!(without.iter().any(|own| own == name), "{name}: {without:?}");
    }
    assert!(!without.iter().any(|own| own == "Rectangle"));
}

fn a_command_without_a_key_gets_one() {
    open(TWO_LAYERS);
    change("Star", || press('8', SHIFT));
    press('8', SHIFT);
    assert_eq!(tool(), "STAR");
    assert_eq!(sheet_row("Star").as_deref(), Some(here("⇧8").as_str()));
    change("Copy as SVG", || press('l', COMMAND));
    assert_eq!(
        sheet_row("Copy as SVG").as_deref(),
        Some(here("⌘L").as_str())
    );
    change("Theme: Dark", || press('9', COMMAND));
    press('9', COMMAND);
    let shell = headless_shell().expect("shell");
    assert_eq!(shell.borrow().theme_setting, AppTheme::Dark);
}

fn gestures_are_listed_to_read() {
    open(TWO_LAYERS);
    open_page();
    let groups = window().global::<ShortcutUi>().get_groups();
    let last = groups.iter().last().expect("a group");
    assert_eq!(last.title, "Always the same");
    assert!(last.rows.iter().all(|row| row.fixed));
    let text = |name: &str| row(name).0;
    assert_eq!(text("Pan while held"), "Space hold");
    assert_eq!(
        text("Duplicate layers"),
        if MAC { "⌥ drag" } else { "Alt drag" }
    );
    assert_eq!(text("Settings"), here("⌘,"));
}

/// A key without ⌘ is a letter while the caret is in text, also when a menu item has it.
fn a_plain_key_of_a_menu_command_still_types() {
    open(ONE_TEXT);
    change("Duplicate", || plain('j'));
    select(&["Words"]);
    plain('j');
    assert_eq!(layers(), 2);
    select(&["Words"]);
    enter();
    assert!(window().get_typing(), "the text is edited");
    plain('j');
    escape();
    assert_eq!(layers(), 2);
    let app = headless_app().expect("app");
    let app = app.borrow();
    let texts: Vec<String> = app
        .document
        .graph()
        .nodes()
        .filter_map(|node| Some(node.text.value()?.spelled()))
        .collect();
    assert!(texts.iter().any(|text| text.contains('j')), "{texts:?}");
}

fn the_auto_layout_switch_keeps_switching() {
    open(TWO_LAYERS);
    let frames = || {
        select(&["One", "Two"]);
        plain('j');
        assert_eq!(layers(), 1, "wrapped");
        plain('j');
    };
    change("Add auto layout", || plain('j'));
    frames();
    let app = headless_app().expect("app");
    let app = app.borrow();
    let graph = app.document.graph();
    let id = &graph.get_children(&app.page_id)[0];
    let frame = graph.node(id).expect("frame");
    assert!(
        !scene_graph::types::encode_node(frame).contains("\"layoutMode\":\"HORIZONTAL\""),
        "the second press takes the layout off"
    );
}

fn labels_name_the_keys_in_effect() {
    open(TWO_LAYERS);
    let rulers = || window().global::<SH>().get_rulers_shortcut();
    assert_eq!(rulers(), here("⇧R"));
    assert!(window().get_preview_label().contains(if MAC {
        "⌘⌥Return"
    } else {
        "Ctrl+Alt+Enter"
    }));
    change("Rulers", || press('9', SHIFT));
    change("Place image…", || press('i', COMMAND_SHIFT));
    change("Preview", backspace);
    assert_eq!(rulers(), here("⇧9"));
    assert_eq!(
        window().global::<SH>().get_place_image_tip(),
        format!(" ({})", here("⇧⌘I"))
    );
    assert_eq!(window().get_preview_label(), "Preview");
    assert!(tool_tips().iter().any(|tip| tip == "Text (T)"));
    change("Text", || plain('y'));
    assert!(tool_tips().iter().any(|tip| tip == "Text (Y)"));
}

fn the_changes_are_there_after_a_restart() {
    let storage = LocalStorage::memory();
    let session = || {
        open_headless_session(None, 1280.0, 800.0, AppTheme::Light, storage.clone()).expect("open");
        window().global::<MenuModel>().set_native_menu(true);
        assert!(run("new"));
    };
    session();
    change("Ellipse", || plain('e'));
    assert_eq!(
        storage.get(STORAGE_KEY).as_deref(),
        Some(r#"{"tool-ELLIPSE":["KeyE"]}"#)
    );
    session();
    plain('e');
    assert_eq!(tool(), "ELLIPSE");

    // What does not fit is left out, and the rest works.
    let mut storage_now = storage.clone();
    storage_now.set(
        STORAGE_KEY,
        r#"{"gone":["KeyE"],"tool-LINE":["Hyper+J"],"tool-RECTANGLE":["KeyJ"]}"#,
    );
    session();
    plain('j');
    assert_eq!(tool(), "RECTANGLE");
    plain('l');
    assert_eq!(tool(), "LINE");
    storage_now.set(STORAGE_KEY, "{broken");
    session();
    plain('o');
    assert_eq!(tool(), "ELLIPSE");
}

fn a_second_window_follows_at_once() {
    open_headless_session(None, 1280.0, 800.0, AppTheme::Light, LocalStorage::memory())
        .expect("open");
    allow_headless_windows(true);
    assert!(run("new"));
    let label = windows::open_window().expect("a window");
    let second = windows::get(&label).expect("the second window");
    assert!(second.shell.borrow_mut().dispatch("new"));
    // The keys are changed in the first window, which is in front.
    windows::focused("main");
    settle();
    change("Rulers", || press('9', SHIFT));
    change("Ellipse", || plain('e'));
    assert_eq!(windows::front().expect("front").label, "main");
    let sh = second.window.global::<SH>();
    assert_eq!(sh.get_rulers_shortcut(), here("⇧9"));
    let event = pairdraw_desktop::shell::key_event("e", false, false, false, false, false);
    assert!(second.shell.borrow_mut().key_pressed(&event));
    let app = second.workspace.borrow().active_app().expect("a document");
    assert_eq!(app.borrow().editor.view.active_tool, "ELLIPSE");
    allow_headless_windows(false);
}

fn main() {
    let cases: &[(&str, fn())] = &[
        ("a_tool_gets_another_letter", a_tool_gets_another_letter),
        (
            "a_menu_command_gets_other_keys",
            a_menu_command_gets_other_keys,
        ),
        ("a_command_loses_its_key", a_command_loses_its_key),
        ("two_commands_swap_their_keys", two_commands_swap_their_keys),
        (
            "a_command_whose_key_went_shows_none",
            a_command_whose_key_went_shows_none,
        ),
        (
            "a_key_goes_back_to_what_it_was",
            a_key_goes_back_to_what_it_was,
        ),
        ("a_reset_asks_for_a_taken_key", a_reset_asks_for_a_taken_key),
        ("keys_others_need_are_refused", keys_others_need_are_refused),
        (
            "a_click_elsewhere_gives_the_recording_up",
            a_click_elsewhere_gives_the_recording_up,
        ),
        (
            "the_page_is_searched_by_name_and_by_keys",
            the_page_is_searched_by_name_and_by_keys,
        ),
        ("the_page_is_filtered", the_page_is_filtered),
        (
            "a_command_without_a_key_gets_one",
            a_command_without_a_key_gets_one,
        ),
        ("gestures_are_listed_to_read", gestures_are_listed_to_read),
        (
            "a_plain_key_of_a_menu_command_still_types",
            a_plain_key_of_a_menu_command_still_types,
        ),
        (
            "the_auto_layout_switch_keeps_switching",
            the_auto_layout_switch_keeps_switching,
        ),
        (
            "labels_name_the_keys_in_effect",
            labels_name_the_keys_in_effect,
        ),
        (
            "the_changes_are_there_after_a_restart",
            the_changes_are_there_after_a_restart,
        ),
        (
            "a_second_window_follows_at_once",
            a_second_window_follows_at_once,
        ),
    ];
    let wanted = std::env::args().skip(1).find(|arg| !arg.starts_with('-'));
    let mut failed = 0;
    for (name, case) in cases {
        if wanted.as_ref().is_none_or(|wanted| name.contains(wanted)) {
            let ok = std::panic::catch_unwind(case).is_ok();
            failed += i32::from(!ok);
            println!("test {name} ... {}", if ok { "ok" } else { "FAILED" });
        }
    }
    std::process::exit(failed.min(1));
}
