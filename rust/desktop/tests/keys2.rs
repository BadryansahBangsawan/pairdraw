//! Keys that must act where the user is: in the text being typed, on the point or the ruler
//! guide picked, with a board's own tools. The menu's shortcuts are on, as in `tests/keys.rs`,
//! whose helpers these are.
#![allow(dead_code)]

use std::rc::Rc;

use i_slint_backend_testing::{AccessibleRole, ElementHandle};
use pairdraw_desktop::shell::keymap::as_shown_here as here;
use pairdraw_desktop::shell::keys::{Held, KeyInput, before_key};
use pairdraw_desktop::{
    App, Boards, Comp, Fonts, Icons, MainWindow, MenuModel, Modifiers, Paint, Panels, PointerKind,
    UI5, Vars, headless_app, headless_shell, headless_window,
};
use scene_graph::types::SceneNode;
use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::winit_030::winit::keyboard::{KeyCode, PhysicalKey};
use slint::{ComponentHandle as _, LogicalPosition, SharedString};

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
    let dir = std::env::temp_dir().join(format!("pairdraw-keys2-{}", std::process::id()));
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
        .unwrap_or_else(|| panic!("no {role:?} {label:?}"))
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

/// A key reaches the canvas without a click.
fn assert_canvas_has_the_keys(after: &str) {
    plain('r');
    assert_eq!(tool(), "RECTANGLE", "R after: {after}");
    plain('v');
    assert_eq!(tool(), "SELECT", "V after: {after}");
}

// ---------------------------------------------------------------------------------------------
// Cases

fn names() -> Vec<String> {
    let app = headless_app().expect("app");
    let app = app.borrow();
    let graph = app.document.graph();
    graph
        .get_children(&app.page_id)
        .iter()
        .filter_map(|id| Some(graph.node(id)?.name.value()?.spelled()))
        .collect()
}

fn with_app<T>(run: impl FnOnce(&mut App) -> T) -> T {
    let app = headless_app().expect("app");
    let mut app = app.borrow_mut();
    run(&mut app)
}

/// A click on the canvas at a place of the document.
fn canvas_click(x: f64, y: f64) {
    // Two clicks in a row are not a double-click.
    let at = with_app(|app| {
        app.input.at = Some(app.input.now() + 520.0);
        app.viewport.canvas_to_screen(x, y)
    });
    let shell = headless_shell().expect("shell");
    for kind in [PointerKind::Down, PointerKind::Up] {
        shell
            .borrow_mut()
            .canvas_pointer(kind, at.0, at.1, 0, Modifiers::default());
    }
    settle();
}

fn choose(tool: &str) {
    headless_shell()
        .expect("shell")
        .borrow_mut()
        .choose_tool(tool);
    settle();
}

fn typed_text() -> Option<(String, bool)> {
    with_app(|app| {
        app.input.text.as_ref().map(|text| {
            (
                core_editor::canvas_input::TextSession::string(text),
                text.cursor != text.anchor,
            )
        })
    })
}

/// A new text on the canvas holding `hello`, its last two letters selected.
fn type_and_select_two() {
    choose("TEXT");
    canvas_click(300.0, 400.0);
    for typed in ['h', 'e', 'l', 'l', 'o'] {
        plain(typed);
    }
    for _ in 0..2 {
        press_named(Key::LeftArrow, KeyCode::ArrowLeft, SHIFT);
    }
    assert_eq!(
        typed_text(),
        Some(("hello".to_owned(), true)),
        "two letters selected"
    );
}

/// The JSON of the text layer being typed in.
fn edited_layer() -> String {
    with_app(|app| {
        let id = app
            .input
            .text
            .as_ref()
            .expect("a text is open")
            .node_id
            .clone();
        scene_graph::types::encode_node(app.document.graph().node(&id).expect("layer"))
    })
}

fn canvas_text_formats_only_the_letters() {
    for (key, mark) in [('b', "700"), ('i', "true"), ('u', "UNDERLINE")] {
        open(TWO_LAYERS);
        type_and_select_two();
        press(key, COMMAND);
        let layer: serde_json::Value = serde_json::from_str(&edited_layer()).expect("layer");
        let runs = layer["styleRuns"].to_string();
        assert!(runs.contains(mark), "⌘{key} made no run of letters: {runs}");
        for field in ["fontWeight", "italic", "textDecoration"] {
            let own = layer[field].to_string();
            assert!(
                !own.contains(mark),
                "⌘{key} formatted the whole layer: {field} {own}"
            );
        }
    }
}

fn the_composer_formats_only_the_letters() {
    // A text layer is selected, which the menu's Bold, Italic and Underline would format. A
    // comment has no underline, so ⌘U does nothing there.
    for (key, wanted) in [('b', "hel**lo**"), ('i', "hel*lo*"), ('u', "hello")] {
        open(ONE_TEXT);
        select(&["Words"]);
        let before = layer_text("Words");
        choose("COMMENT");
        canvas_click(150.0, 300.0);
        for typed in ['h', 'e', 'l', 'l', 'o'] {
            plain(typed);
        }
        for _ in 0..2 {
            press_named(Key::LeftArrow, KeyCode::ArrowLeft, SHIFT);
        }
        press(key, COMMAND);
        assert_eq!(layer_text("Words"), before, "⌘{key} left the layer");
        assert!(
            ElementHandle::find_by_element_type_name(&*window(), "TextInput")
                .filter_map(|input| input.accessible_value())
                .any(|value| value == wanted),
            "⌘{key}: the comment box does not read {wanted:?}"
        );
    }
}

const FIELD_KEYS: [char; 5] = ['d', 'g', 'r', ']', '['];

/// What the layer commands would change.
fn page() -> (Vec<String>, Vec<String>, bool) {
    (
        names(),
        selected(),
        window().global::<UI5>().get_rename_open(),
    )
}

fn a_panel_field_keeps_the_layer_keys() {
    let mut acted = Vec::new();
    for key in FIELD_KEYS {
        open(TWO_LAYERS);
        // `[` has something to do on the upper layer, the others on the lower one.
        select(if key == '[' { &["Two"] } else { &["One"] });
        window()
            .global::<Panels>()
            .invoke_choose_view("design".into());
        settle();
        click_element(&element("X Axis", AccessibleRole::Spinbox));
        let before = page();
        press(key, COMMAND);
        if page() != before {
            acted.push(format!("⌘{key}: {before:?} -> {:?}", page()));
        }
    }
    assert!(acted.is_empty(), "layer keys ran from a field: {acted:#?}");
}

fn canvas_text_keeps_the_layer_keys() {
    let mut acted = Vec::new();
    for key in FIELD_KEYS {
        open(TWO_LAYERS);
        type_and_select_two();
        // `]` has nothing to do on the newest layer, which is on top.
        if key == ']' {
            with_app(|app| {
                let below = app.document.graph().get_children(&app.page_id)[0].clone();
                app.editor.state.selected_ids = vec![below];
            });
            headless_shell().expect("shell").borrow().refresh_menu();
            settle();
        }
        let before = page();
        press(key, COMMAND);
        if page() != before {
            acted.push(format!("⌘{key}: {before:?} -> {:?}", page()));
        }
    }
    assert!(acted.is_empty(), "layer keys ran while typing: {acted:#?}");
}

fn delete_item() -> (usize, bool) {
    let index = pairdraw_desktop::menu::native_entries(
        pairdraw_desktop::menu::platform_of(std::env::consts::OS),
        &pairdraw_desktop::menu::NATIVE_FEATURES,
    )
    .into_iter()
    .find(|entry| entry.id == "selection.delete")
    .expect("Delete")
    .index;
    let enabled = window().global::<MenuModel>().get_enabled();
    (index, slint::Model::row_data(&enabled, index) == Some(true))
}

/// Edit > Delete chosen with the mouse.
fn click_delete_item() {
    let (index, enabled) = delete_item();
    assert!(enabled, "Edit > Delete is greyed out");
    window()
        .global::<MenuModel>()
        .invoke_activated(index as i32);
    settle();
}

fn points() -> usize {
    with_app(|app| {
        app.input
            .open_path(app.document.graph())
            .map_or(0, |path| path.vertices.len())
    })
}

/// A triangle drawn with the pen, open in path editing with its first point picked.
fn pick_a_point() {
    open(TWO_LAYERS);
    choose("PEN");
    for (x, y) in [(0.0, 300.0), (150.0, 300.0), (150.0, 420.0), (0.0, 420.0)] {
        canvas_click(x, y);
    }
    enter();
    choose("SELECT");
    if !with_app(|app| app.path_open()) {
        assert_eq!(selected().len(), 1, "the path stays selected");
        enter();
    }
    assert!(with_app(|app| app.path_open()), "the path is open");
    // An end of the open path, so no other point is left alone by its going.
    canvas_click(0.0, 420.0);
    let picked = with_app(|app| {
        app.input
            .gesture
            .node_edit
            .as_ref()
            .map_or(0, |path| path.selected_vertices.len())
    });
    assert_eq!((picked, points()), (1, 4), "one point of four");
}

fn delete_takes_the_point_not_the_layer() {
    for by_mouse in [false, true] {
        pick_a_point();
        if by_mouse {
            click_delete_item();
        } else {
            backspace();
        }
        assert_eq!(
            (names().len(), points()),
            (3, 3),
            "by mouse: {by_mouse}; layers and points"
        );
    }
}

fn guides() -> usize {
    with_app(|app| {
        let page = app.document.graph().node(&app.page_id).expect("page");
        page.guides.value().map_or(0, |guides| guides.len())
    })
}

/// A vertical ruler guide picked with a click, `layers` selected beside it.
fn pick_a_guide(layers: &[&str]) {
    open(TWO_LAYERS);
    with_app(|app| {
        let page = app.page_id.clone();
        app.editor
            .add_guide(app.document.graph_mut(), &page, "x", 150.0)
            .expect("guide");
    });
    canvas_click(150.0, 250.0);
    assert!(
        with_app(|app| app.selected_guide.is_some()),
        "the guide is picked"
    );
    if !layers.is_empty() {
        select(layers);
    }
    headless_shell().expect("shell").borrow().refresh_menu();
    settle();
    assert!(
        with_app(|app| app.selected_guide.is_some()),
        "the guide stays picked"
    );
}

fn delete_takes_the_guide_not_the_layer() {
    for by_mouse in [false, true] {
        for layers in [&["One"][..], &[]] {
            pick_a_guide(layers);
            if by_mouse {
                click_delete_item();
            } else {
                backspace();
            }
            assert_eq!(
                (names().len(), guides()),
                (2, 0),
                "by mouse: {by_mouse}, selected: {layers:?}; layers and guides"
            );
        }
    }
}

fn open_board() {
    open(TWO_LAYERS);
    // What opening a `.jam` file sets (`View::for_graph`).
    with_app(|app| {
        app.document.graph_mut().document_kind = "board".into();
        app.editor.view.document_kind = "board";
    });
    headless_shell()
        .expect("shell")
        .borrow_mut()
        .refresh_canvas_ui();
    settle();
}

fn a_board_has_its_own_tool_keys() {
    open_board();
    for (key, held, wanted) in [
        ('s', NONE, "STICKY"),
        ('r', NONE, "SHAPE_WITH_TEXT"),
        ('x', NONE, "CONNECTOR"),
        ('s', SHIFT, "SECTION"),
        ('t', NONE, "TEXT"),
        ('v', NONE, "SELECT"),
    ] {
        press(key, held);
        assert_eq!(tool(), wanted, "the key {key}");
    }
    press('f', NONE);
    assert_eq!(tool(), "SELECT", "F picks no tool on a board");
}

/// The keys the shortcut sheet prints for a row.
fn sheet_keys(id: &str) -> Option<String> {
    headless_shell()
        .expect("shell")
        .borrow()
        .shortcut_sections()
        .iter()
        .flat_map(|section| &section.entries)
        .find(|entry| entry.id == id)
        .map(|entry| entry.shortcut.clone())
}

fn a_board_names_its_tool_keys() {
    open_board();
    for (tool, key) in [
        ("STICKY", "S"),
        ("SHAPE_WITH_TEXT", "R"),
        ("CONNECTOR", "X"),
    ] {
        assert_eq!(
            sheet_keys(&format!("tool-{tool}")).as_deref(),
            Some(key),
            "{tool}"
        );
    }
    for tool in ["SLICE", "RECTANGLE", "FRAME"] {
        assert_eq!(sheet_keys(&format!("tool-{tool}")), None, "{tool}");
    }
    let tips: Vec<String> = slint::Model::iter(&window().get_tools())
        .map(|button| button.tip.to_string())
        .collect();
    assert!(tips.contains(&"Sticky note (S)".to_owned()), "{tips:?}");
    assert!(!tips.iter().any(|tip| tip == "Slice (S)"), "{tips:?}");
    assert!(!tips.iter().any(|tip| tip == "Rectangle (R)"), "{tips:?}");

    open(TWO_LAYERS);
    assert_eq!(sheet_keys("tool-SLICE").as_deref(), Some("S"), "a design");
    assert_eq!(sheet_keys("tool-STICKY"), None, "a design");
}

fn the_sheet_lists_the_path_keys() {
    open(TWO_LAYERS);
    for (id, key) in [
        ("vector-cut-tool", "X"),
        ("vector-join", "⌘J"),
        ("vector-nudge", "←→↑↓"),
        ("vector-nudge-further", "⇧←→↑↓"),
    ] {
        assert_eq!(sheet_keys(id), Some(here(key)), "{id}");
    }
}

/// Where what has the keyboard lies in the window: x, y, width, height.
fn focus_place() -> Option<(f32, f32, f32, f32)> {
    let window = window();
    let inner = i_slint_core::window::WindowInner::from_pub(window.window());
    let item = inner.focus_item.borrow().upgrade()?;
    let place = item.geometry();
    let at = item
        .parent_item(i_slint_core::item_tree::ParentItemTraversalMode::StopAtPopups)
        .map_or(place.origin, |parent| parent.map_to_window(place.origin));
    Some((at.x, at.y, place.width(), place.height()))
}

/// Tab and Shift+Tab go round inside what is open, past its last control and its first.
fn assert_tab_stays_in(what: &str) {
    let card = ElementHandle::find_by_accessible_label(&*window(), what)
        .filter(|card| {
            matches!(
                card.accessible_role(),
                Some(AccessibleRole::Groupbox | AccessibleRole::List)
            )
        })
        .find(|card| card.size().width > 0.0)
        .unwrap_or_else(|| panic!("no {what:?}"));
    let (at, size) = (card.absolute_position(), card.size());
    for held in [NONE, SHIFT] {
        let mut places = Vec::new();
        for step in 0..40 {
            press_named(Key::Tab, KeyCode::Tab, held);
            settle();
            let (x, y, width, height) =
                focus_place().unwrap_or_else(|| panic!("{what}: no focus after {step}"));
            // The rows of a list are in it, also where the list has scrolled past them.
            assert!(
                x >= at.x - 24.0 && x + width <= at.x + size.width + 24.0 && height < 700.0,
                "{what}: {step} steps in, the focus is at {x} {y} {width} {height}, not in {at:?} {size:?}"
            );
            places.push((x.to_bits(), y.to_bits()));
        }
        places.sort_unstable();
        places.dedup();
        assert!(places.len() > 1, "{what}: Tab moves");
    }
}

fn tab_goes_round_in_a_picker() {
    open(TWO_LAYERS);
    select(&["One"]);
    let window = window();
    window
        .global::<Panels>()
        .invoke_choose_view("design".into());
    settle();

    let vars = window.global::<Vars>();
    vars.invoke_pick_open_for("num:width".into(), 300.0);
    settle();
    assert_tab_stays_in(&vars.get_pick_heading());
    vars.invoke_pick_close();
    settle();

    let paint = window.global::<Paint>();
    paint.set_styles_title("Color styles".into());
    paint.set_styles_open(true);
    settle();
    assert_tab_stays_in("Color styles");
    paint.set_styles_open(false);
    settle();

    click_element(&element("Fill", AccessibleRole::Button));
    assert!(window.global::<Panels>().get_picker_open());
    settle();
    assert_tab_stays_in("Color picker");
    window.global::<Panels>().invoke_picker_close();
    settle();

    let fonts = window.global::<Fonts>();
    fonts.set_open(true);
    settle();
    assert_tab_stays_in("Fonts");
    fonts.set_open(false);
    settle();

    let boards = window.global::<Boards>();
    boards.set_pick_title("Shapes".into());
    boards.set_picking(true);
    settle();
    assert_tab_stays_in("Shapes");
    boards.set_picking(false);
    settle();

    assert!(run("insert-icon"));
    let icons = window.global::<Icons>();
    assert_tab_stays_in(&icons.get_heading());
    icons.invoke_close();
    settle();

    let comp = window.global::<Comp>();
    comp.set_picker_title("Choices".into());
    comp.set_picker_open(true);
    settle();
    assert_tab_stays_in("Choices");
    comp.set_picker_open(false);
    settle();

    open(ONE_TEXT);
    select(&["Words"]);
    let link = self::window();
    let link = link.global::<UI5>();
    link.set_link_open(true);
    settle();
    assert_tab_stays_in("Link");
    link.set_link_open(false);
    settle();
}

/// A drag that begins on a button of a number field scrubs the number; a click on it does what
/// the button is for.
fn a_drag_from_a_button_of_a_field_scrubs() {
    let wide = |name: &str| {
        with_app(|app| layer_named(app, name).and_then(|node| node.width.value().copied()))
            .expect("a width")
    };
    let button = PointerEventButton::Left;
    let send = |event| {
        window().window().dispatch_event(event);
        settle();
    };
    // From the field's right end: the variables, and before them the sizing.
    for (from_right, by) in [(17.0, 30.0), (17.0, -30.0), (38.0, 30.0)] {
        open(TWO_LAYERS);
        select(&["One"]);
        window()
            .global::<Panels>()
            .invoke_choose_view("design".into());
        settle();
        let field = element("Width", AccessibleRole::Spinbox);
        let (at, size) = (field.absolute_position(), field.size());
        let at = |by: f32| {
            LogicalPosition::new(
                at.x + size.width - from_right + by,
                at.y + size.height / 2.0,
            )
        };
        send(WindowEvent::PointerMoved { position: at(0.0) });
        send(WindowEvent::PointerPressed {
            position: at(0.0),
            button,
        });
        let before = wide("One");
        for step in 1_u8..=10 {
            send(WindowEvent::PointerMoved {
                position: at(by * f32::from(step) / 10.0),
            });
        }
        send(WindowEvent::PointerReleased {
            position: at(by),
            button,
        });
        let moved = wide("One") - before;
        assert!(
            (moved - f64::from(by)).abs() < 0.01,
            "{by} from {from_right} before the end moved it by {moved}"
        );
        let vars = window().global::<Vars>().get_pick_open();
        let menu = window().global::<Panels>().get_menu_open();
        assert!(!vars && !menu, "the drag opened nothing");
        run("edit.undo");
        assert!((wide("One") - before).abs() < 0.01, "one step to undo");
    }
    let field = element("Width", AccessibleRole::Spinbox);
    let (at, size) = (field.absolute_position(), field.size());
    let end = |from: f32| LogicalPosition::new(at.x + size.width - from, at.y + size.height / 2.0);
    click(end(17.0));
    assert!(window().global::<Vars>().get_pick_open(), "the variables");
    window().global::<Vars>().invoke_pick_close();
    settle();
    click(end(38.0));
    assert!(window().global::<Panels>().get_menu_open(), "the sizing");
}

fn main() {
    let cases: &[(&str, fn())] = &[
        ("tab_goes_round_in_a_picker", tab_goes_round_in_a_picker),
        (
            "a_drag_from_a_button_of_a_field_scrubs",
            a_drag_from_a_button_of_a_field_scrubs,
        ),
        (
            "canvas_text_formats_only_the_letters",
            canvas_text_formats_only_the_letters,
        ),
        (
            "the_composer_formats_only_the_letters",
            the_composer_formats_only_the_letters,
        ),
        (
            "a_panel_field_keeps_the_layer_keys",
            a_panel_field_keeps_the_layer_keys,
        ),
        (
            "canvas_text_keeps_the_layer_keys",
            canvas_text_keeps_the_layer_keys,
        ),
        (
            "delete_takes_the_point_not_the_layer",
            delete_takes_the_point_not_the_layer,
        ),
        (
            "delete_takes_the_guide_not_the_layer",
            delete_takes_the_guide_not_the_layer,
        ),
        (
            "a_board_has_its_own_tool_keys",
            a_board_has_its_own_tool_keys,
        ),
        ("a_board_names_its_tool_keys", a_board_names_its_tool_keys),
        (
            "the_sheet_lists_the_path_keys",
            the_sheet_lists_the_path_keys,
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
