//! The keyboard: menu shortcuts and the text fields, where the focus goes, the canvas keys and
//! the shortcut sheet. The menu's shortcuts are on here, as in the app, and not off as in the
//! other headless tests: Slint matches them before the focused item sees a key. One `main`,
//! because the testing backend and the headless session belong to one thread; an argument picks
//! the cases whose name contains it.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use app_clipboard::{OsClipboard, Thrown};
use i_slint_backend_testing::{AccessibleRole, ElementHandle};
use pairdraw_desktop::shell::FilePicker;
use pairdraw_desktop::shell::keys::{Held, KeyInput, before_key, send_event};
use pairdraw_desktop::{
    AlertUi, App, Boards, DesignCheck, Fonts, HomeUi, Icons, MainWindow, Memory, MenuModel,
    Modifiers, Paint, PaintStyleRow, Panels, PointerKind, RecentEntry, SH, StatesUi, U7, U8, U9,
    UI5, Vars, headless_app, headless_shell, headless_window,
};
use scene_graph::types::SceneNode;
use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::winit_030::winit::keyboard::{KeyCode, PhysicalKey};
use slint::{ComponentHandle as _, LogicalPosition, SharedString};

#[path = "keys/catalogue.rs"]
mod catalogue;

const TWO_LAYERS: &str = r##"{"version":"2.8","children":[
    {"type":"rectangle","id":"r1","name":"One","x":0,"y":0,"width":100,"height":80,"fill":"#ff0000"},
    {"type":"rectangle","id":"r2","name":"Two","x":200,"y":0,"width":100,"height":80,"fill":"#00ff00"}
]}"##;

/// A layer of every kind the shortcuts ask for.
const MANY_LAYERS: &str = r##"{"version":"2.8","children":[
    {"type":"rectangle","id":"r1","name":"One","x":0,"y":0,"width":100,"height":80,"fill":"#ff0000","stroke":{"thickness":4,"fill":"#000000"}},
    {"type":"rectangle","id":"r2","name":"Two","x":60,"y":50,"width":120,"height":90,"fill":"#00ff00"},
    {"type":"rectangle","id":"r3","name":"Three","x":400,"y":170,"width":40,"height":60,"fill":"#0000ff"},
    {"type":"text","id":"t1","name":"Words","x":0,"y":300,"content":"Hello","fontSize":24,"fill":"#111111"},
    {"type":"frame","id":"f1","name":"Frame","layout":"none","x":500,"y":0,"width":300,"height":200,"fill":"#ffffff","children":[
        {"type":"rectangle","id":"c1","name":"Child one","x":10,"y":10,"width":50,"height":50,"fill":"#ff00ff"},
        {"type":"rectangle","id":"c2","name":"Child two","x":90,"y":30,"width":60,"height":70,"fill":"#00ffff"}
    ]},
    {"type":"frame","id":"l1","name":"Flow","layout":"vertical","x":900,"y":0,"width":200,"height":200,"fill":"#ffffff","children":[
        {"type":"rectangle","id":"c3","name":"Child three","width":50,"height":50,"fill":"#ff00ff"}
    ]}
]}"##;

const MAC: bool = cfg!(target_os = "macos");

// ---------------------------------------------------------------------------------------------
// The window

fn open(document: &str) {
    open_tall(document, 800.0);
}

fn open_tall(document: &str, height: f64) {
    let dir = std::env::temp_dir().join(format!("pairdraw-keys-{}", std::process::id()));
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
        ('1', false) => "¡",
        ('2', false) => "™",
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
    strike_with(text, None, physical, held);
}

/// [`strike`] with what the layout gives the key without a modifier.
fn strike_with(
    text: Option<SharedString>,
    alone: Option<String>,
    physical: PhysicalKey,
    held: Held,
) {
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
        send_event(&window, WindowEvent::KeyPressed { text: text.clone() });
    }
    let types = text
        .as_ref()
        .map(|text| text.to_string())
        .filter(|text| !text.chars().any(|ch| ch.is_control() || ch >= '\u{f700}'));
    for pressed in [true, false] {
        let key = KeyInput {
            types: types.clone(),
            alone: alone.clone(),
            physical,
            pressed,
            repeat: false,
        };
        if before_key(&window, &shell, &key) {
            continue;
        }
        let Some(text) = text.clone() else { continue };
        send_event(
            &window,
            if pressed {
                WindowEvent::KeyPressed { text }
            } else {
                WindowEvent::KeyReleased { text }
            },
        );
    }
    shell.borrow_mut().follow_modifiers(Held::default());
    for text in modifiers.into_iter().rev() {
        send_event(&window, WindowEvent::KeyReleased { text });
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

/// A field of the design panel, with its layer still selected behind it.
fn a_panel_field_keeps_its_keys() {
    open(TWO_LAYERS);
    select(&["One"]);
    window()
        .global::<Panels>()
        .invoke_choose_view("design".into());
    settle();
    click_element(&element("X Axis", AccessibleRole::Spinbox));
    press('a', COMMAND);
    for typed in ['1', '2', '3'] {
        plain(typed);
    }
    backspace();
    press('a', COMMAND);
    press('c', COMMAND);
    press_named(Key::RightArrow, KeyCode::ArrowRight, NONE);
    press('v', COMMAND);
    plain('r');
    backspace();
    assert_eq!(
        (layers(), selected(), tool()),
        (2, vec!["One".to_owned()], "SELECT")
    );
    enter();
    assert!(layer_text("One").contains("\"x\":1212"), "12 and 12 again");
    assert_eq!(layers(), 2);
}

/// Undo in a number field is one step, as in the web app: the number it had is there again, picked, and in effect.
fn undo_in_a_number_field_gives_its_number_back() {
    open(TWO_LAYERS);
    select(&["One"]);
    window()
        .global::<Panels>()
        .invoke_choose_view("design".into());
    settle();
    let width = |value: &str| {
        let text = layer_text("One");
        assert!(
            text.contains(&format!("\"width\":{value},")),
            "{value}: {text}"
        );
    };
    let before = layer_text("One");
    let before = before
        .split_once("\"width\":")
        .and_then(|(_, rest)| rest.split_once(','))
        .expect("width")
        .0;
    click_element(&element("Width", AccessibleRole::Spinbox));
    plain('5');
    plain('5');
    width("55");
    press('z', COMMAND);
    width(before);
    press('z', COMMAND);
    width(before);
    press(
        'z',
        Held {
            shift: true,
            ..COMMAND
        },
    );
    width("55");
    press('z', COMMAND);
    // The number is picked: what is typed next takes its place.
    plain('7');
    plain('0');
    enter();
    width("70");
    assert_eq!(layers(), 2);
}

/// The rename dialog's first field takes the focus when it opens.
fn a_text_field_keeps_its_keys() {
    open(TWO_LAYERS);
    assert!(run("selection.selectAll"));
    assert!(run("selection.rename"));
    assert!(window().global::<UI5>().get_rename_open());

    for typed in ['n', '[', ']', '1', 'a'] {
        plain(typed);
    }
    for typed in ['h', 'v', 'r', 'c', 'a', '1', '2'] {
        press(typed, SHIFT);
    }
    assert_eq!(field_value("Match"), "n[]1aHVRCA!@");
    backspace();
    assert_eq!(
        (layers(), selected().len()),
        (2, 2),
        "Backspace left the layers"
    );
    assert_eq!(field_value("Match"), "n[]1aHVRCA!");

    press('a', COMMAND);
    press('x', COMMAND);
    assert_eq!((layers(), selected().len()), (2, 2), "⌘X left the layers");
    assert_eq!(field_value("Match"), "");
    press('v', COMMAND);
    assert_eq!(field_value("Match"), "n[]1aHVRCA!");
    press('a', COMMAND);
    press('c', COMMAND);
    press_named(Key::RightArrow, KeyCode::ArrowRight, NONE);
    press('v', COMMAND);
    assert_eq!(field_value("Match"), "n[]1aHVRCA!n[]1aHVRCA!");
    // The field takes both pastes back in one step.
    press('z', COMMAND);
    assert_eq!(field_value("Match"), "");
    press(
        'z',
        Held {
            shift: true,
            ..COMMAND
        },
    );
    assert_eq!(field_value("Match"), "n[]1aHVRCA!n[]1aHVRCA!");
    press('z', COMMAND);
    press('y', COMMAND);
    assert_eq!(field_value("Match"), "n[]1aHVRCA!n[]1aHVRCA!");
    if MAC {
        press('a', COMMAND);
        press_named(Key::RightArrow, KeyCode::ArrowRight, NONE);
        backspace();
        press('a', OPTION);
        assert_eq!(field_value("Match"), "n[]1aHVRCA!n[]1aHVRCAå");
    }
    assert_eq!(layers(), 2);

    // Closed, the same key belongs to the layers again.
    escape();
    assert!(!window().global::<UI5>().get_rename_open());
    backspace();
    assert_eq!(layers(), 0);
}

/// Text typed on the canvas is typed in a field too.
fn canvas_text_keeps_its_keys() {
    open(MANY_LAYERS);
    {
        let app = headless_app().expect("app");
        let at = app.borrow().viewport.canvas_to_screen(300.0, 400.0);
        let shell = headless_shell().expect("shell");
        shell.borrow_mut().choose_tool("TEXT");
        for kind in [PointerKind::Down, PointerKind::Up] {
            shell
                .borrow_mut()
                .canvas_pointer(kind, at.0, at.1, 0, Modifiers::default());
        }
    }
    settle();
    for typed in ['h', 'e', 'l', 'l', 'o'] {
        plain(typed);
    }
    let count = layers();
    let text = || {
        let app = headless_app().expect("app");
        let app = app.borrow();
        app.input
            .text
            .as_ref()
            .map(core_editor::canvas_input::TextSession::string)
    };
    assert_eq!(text().as_deref(), Some("hello"), "the text is open");
    press('a', COMMAND);
    press('x', COMMAND);
    assert_eq!(text().as_deref(), Some(""));
    press('v', COMMAND);
    plain('r');
    plain('1');
    press('h', SHIFT);
    press('1', SHIFT);
    assert_eq!(text().as_deref(), Some("hellor1H!"));
    backspace();
    press('z', COMMAND);
    assert_eq!(text().as_deref(), Some("hellor1H!"));
    assert_eq!((layers(), tool()), (count, "SELECT"));
    escape();
    assert_canvas_has_the_keys("a text edit");
}

/// The mouse still runs an item whose key the field has, and the item keeps its key otherwise.
fn menu_items_stay_enabled() {
    open(TWO_LAYERS);
    run("selection.selectAll");
    let index = pairdraw_desktop::menu::native_entries(
        pairdraw_desktop::menu::platform_of(std::env::consts::OS),
        &pairdraw_desktop::menu::NATIVE_FEATURES,
    )
    .into_iter()
    .find(|entry| entry.id == "selection.delete")
    .expect("Delete")
    .index;
    run("selection.rename");
    let model = window().global::<MenuModel>().get_enabled();
    assert_eq!(slint::Model::row_data(&model, index), Some(true));
    headless_shell()
        .expect("shell")
        .borrow_mut()
        .menu_activated(index);
    assert_eq!(layers(), 0);
}

/// Opens something over the canvas, checks that the canvas's keys wait behind it, closes it and
/// checks that they are back without a click.
fn over_the_canvas(what: &str, open_it: impl Fn(), close_it: impl Fn()) {
    open(TWO_LAYERS);
    window()
        .global::<Panels>()
        .invoke_choose_view("file".into());
    run("selection.selectAll");
    open_it();
    settle();
    assert!(window().get_keys_held(), "{what} is open");
    let before = (layers(), tool());
    plain('r');
    backspace();
    press('g', COMMAND);
    press('d', COMMAND);
    assert_eq!((layers(), tool()), before, "the canvas behind {what}");
    close_it();
    settle();
    assert!(!window().get_keys_held(), "{what} is closed");
    assert_canvas_has_the_keys(what);
}

fn focus_comes_home() {
    let sheet = || {
        headless_shell()
            .expect("shell")
            .borrow_mut()
            .sh_shortcuts_toggle()
    };
    over_the_canvas("the sheet, Escape", sheet, escape);
    over_the_canvas("the sheet, a click beside it", sheet, || {
        click(LogicalPosition::new(4.0, 400.0));
    });
    over_the_canvas(
        "the zoom menu with a percent typed",
        || {
            let window = window();
            let sh = window.global::<SH>();
            sh.invoke_zoom_toggle();
            sh.invoke_zoom_start_edit();
        },
        || {
            press('a', COMMAND);
            plain('5');
            plain('0');
            enter();
            let app = headless_app().expect("app");
            assert_eq!(app.borrow().viewport.zoom, 0.5);
        },
    );
    over_the_canvas(
        "the browser popover",
        || window().global::<U7>().invoke_toggle_toolbar(),
        || window().global::<U7>().invoke_close_toolbar(),
    );
    // The caret is in its address field.
    over_the_canvas(
        "the browser popover, a click beside it",
        || window().global::<U7>().invoke_toggle_toolbar(),
        || click(LogicalPosition::new(4.0, 400.0)),
    );
    over_the_canvas(
        "the image prompt",
        || {
            headless_shell()
                .expect("shell")
                .borrow_mut()
                .open_image_ai_prompt("generate-image", None);
        },
        || window().global::<U8>().invoke_prompt_close(),
    );
    over_the_canvas(
        "the photo picker",
        || {
            headless_shell()
                .expect("shell")
                .borrow_mut()
                .open_photo_picker(292.0, 120.0);
        },
        || window().global::<U8>().invoke_photo_close(),
    );
    over_the_canvas(
        "the libraries",
        || window().global::<U9>().invoke_open_libraries(),
        || window().global::<U9>().invoke_close_manager(),
    );
    over_the_canvas(
        "the publish dialog",
        || {
            window().global::<U9>().invoke_open_libraries();
            window().global::<U9>().invoke_open_publish();
            settle();
            click_element(&element("Library ID", AccessibleRole::TextInput));
            assert!(window().get_typing());
        },
        || {
            window().global::<U9>().invoke_close_publish();
            window().global::<U9>().invoke_close_manager();
        },
    );
    over_the_canvas(
        "the asset details",
        || {
            run("selection.createComponent");
            window().global::<U9>().set_details_open(true);
            tab_into();
        },
        || window().global::<U9>().invoke_close_details(),
    );
    over_the_canvas(
        "the clipboard prompt",
        || window().set_import_open(true),
        || window().set_import_open(false),
    );
    over_the_canvas(
        "settings",
        || {
            run("settings");
        },
        escape,
    );
    over_the_canvas("the palette", || press('k', COMMAND), escape);
    over_the_canvas(
        "About",
        || headless_shell().expect("shell").borrow_mut().open_about(),
        escape,
    );
    over_the_canvas(
        "a question",
        || window().global::<AlertUi>().set_open(true),
        || window().global::<AlertUi>().set_open(false),
    );
    over_the_canvas(
        "the font list",
        || window().global::<Fonts>().set_open(true),
        escape,
    );
    over_the_canvas(
        "the replace fonts dialog",
        || window().global::<Fonts>().set_replacing(true),
        || window().global::<Fonts>().set_replacing(false),
    );
    over_the_canvas(
        "the design memory",
        || window().global::<Memory>().set_open(true),
        || window().global::<Memory>().set_open(false),
    );
    over_the_canvas(
        "the shape list",
        || window().global::<Boards>().set_picking(true),
        || window().global::<Boards>().set_picking(false),
    );
    over_the_canvas(
        "the design check's menu",
        || window().global::<DesignCheck>().set_menu("filter".into()),
        || window().global::<DesignCheck>().set_menu("".into()),
    );

    // A colour picker without the focus closes with Escape, and the selection stays.
    open_tall(TWO_LAYERS, 1600.0);
    select(&["One"]);
    window()
        .global::<Panels>()
        .invoke_choose_view("design".into());
    settle();
    click_element(&element("Fill", AccessibleRole::Button));
    assert!(window().global::<Panels>().get_picker_open());
    let shell = headless_shell().expect("shell");
    shell.borrow_mut().escape_or_deselect();
    assert!(!window().global::<Panels>().get_picker_open());
    assert_eq!(selected(), ["One"]);
    assert_canvas_has_the_keys("the colour picker");

    // A panel field: Enter gives the canvas its keys, a tab or a section that goes takes no key
    // with it, and a field that is being typed in keeps them.
    open(TWO_LAYERS);
    select(&["One"]);
    window()
        .global::<Panels>()
        .invoke_choose_view("design".into());
    settle();
    let field = || element("X Axis", AccessibleRole::Spinbox);
    click_element(&field());
    assert!(window().get_typing(), "the field has the caret");
    press('a', COMMAND);
    plain('7');
    enter();
    assert!(layer_text("One").contains('7'));
    assert_canvas_has_the_keys("a number field, Enter");
    click_element(&field());
    // The layers have a panel of their own now: the field goes when its own panel folds away.
    assert!(run("view-properties-panel"));
    settle();
    assert_canvas_has_the_keys("a folded panel");
    assert!(run("view-properties-panel"));
    settle();
    window()
        .global::<Panels>()
        .invoke_choose_view("design".into());
    settle();
    click_element(&field());
    assert!(window().get_typing());
    run("selection.delete");
    assert_canvas_has_the_keys("the section went with its layer");
}

/// Tab goes to the first control of what is open.
fn tab_into() {
    settle();
    press_named(Key::Tab, KeyCode::Tab, NONE);
}

fn keys_that_work_anywhere() {
    open(TWO_LAYERS);
    run("selection.selectAll");
    run("selection.rename");
    press('/', SHIFT);
    assert_eq!(field_value("Match"), "?", "a field types ?");
    assert!(!window().global::<SH>().get_shortcuts_open());
    press('k', COMMAND);
    assert!(window().get_palette_open(), "⌘K from a dialog's field");
    escape();
    assert!(!window().get_palette_open());
    escape();
    // With nothing focused at all.
    window()
        .global::<Panels>()
        .invoke_choose_view("design".into());
    press('/', SHIFT);
    assert!(window().global::<SH>().get_shortcuts_open(), "? opens");
    escape();
    press('k', COMMAND);
    assert!(window().get_palette_open());
    for key in "shortcuts".chars() {
        plain(key);
    }
    press_named(Key::Return, KeyCode::Enter, NONE);
    assert!(!window().get_palette_open(), "Enter runs what is marked");
    assert!(window().global::<SH>().get_shortcuts_open());
}

/// The eyedropper takes the colour under the press.
fn the_eyedropper_key() {
    open(MANY_LAYERS);
    select(&["Three"]);
    let before = layer_text("Three");
    plain('i');
    let at = {
        let app = headless_app().expect("app");
        let app = app.borrow();
        app.viewport.canvas_to_screen(20.0, 20.0)
    };
    headless_shell()
        .expect("shell")
        .borrow_mut()
        .canvas_pointer(PointerKind::Down, at.0, at.1, 0, Modifiers::default());
    settle();
    let after = layer_text("Three");
    assert_ne!(before, after, "I and a press change the fill");
    assert_eq!(selected(), ["Three"]);

    let sampling = || window().global::<pairdraw_desktop::Paint>().get_sampling();
    plain('i');
    assert!(sampling());
    escape();
    assert!(!sampling(), "Escape gives it up");
    assert_eq!(selected(), ["Three"]);
}

/// Option types another character, or none at all yet; the shortcuts go by the key.
fn option_shortcuts() {
    open(MANY_LAYERS);
    for key in ['a', 'h', 'd', 'w', 'v', 's'] {
        open(MANY_LAYERS);
        select(&["One", "Two"]);
        let before = state();
        press(key, OPTION);
        assert_ne!(before, state(), "⌥{key} aligns");
    }
    for key in ['u', 's', 'i', 'e', 'f'] {
        open(MANY_LAYERS);
        select(&["One", "Two"]);
        let before = layers();
        press(
            key,
            Held {
                shift: true,
                ..OPTION
            },
        );
        assert!(layers() < before, "⌥⇧{key} joins the shapes");
    }
}

/// ⇧A switches auto layout, as `toggleAutoLayout` does; the menu item by mouse adds a frame.
fn shift_a_switches_auto_layout() {
    open(MANY_LAYERS);
    select(&["Flow"]);
    assert!(layer_text("Flow").contains("VERTICAL"));
    press('a', SHIFT);
    assert!(!layer_text("Flow").contains("VERTICAL"), "⇧A takes it off");
    assert_eq!(selected(), ["Flow"]);
    press('a', SHIFT);
    assert!(layer_text("Flow").contains("VERTICAL"), "and puts it back");
    let count = layers();
    select(&["One", "Two"]);
    select(&["One", "Two"]);
    press('a', SHIFT);
    assert_eq!(layers(), count - 1, "two layers go into one frame");
}

// ---------------------------------------------------------------------------------------------
// Every key of the sheet

thread_local! {
    static ASKED: Cell<u32> = const { Cell::new(0) };
    static COPIED: Cell<u32> = const { Cell::new(0) };
}

/// Counts the file dialogs, and cancels them.
struct Dialogs;

impl FilePicker for Dialogs {
    fn pick_open(&mut self) -> Option<String> {
        ASKED.set(ASKED.get() + 1);
        None
    }

    fn pick_save(&mut self, _name: &str) -> Option<String> {
        ASKED.set(ASKED.get() + 1);
        None
    }
}

/// Counts what is copied.
struct Copies(pairdraw_desktop::clipboard::MemoryOsClipboard);

impl OsClipboard for Copies {
    fn write_html(&mut self, html: &str, plain_text: &str) -> Result<(), Thrown> {
        COPIED.set(COPIED.get() + 1);
        self.0.write_html(html, plain_text)
    }

    fn write_text(&mut self, text: &str) -> Result<(), Thrown> {
        COPIED.set(COPIED.get() + 1);
        self.0.write_text(text)
    }

    fn write_image(&mut self, png: &[u8]) -> Result<(), Thrown> {
        COPIED.set(COPIED.get() + 1);
        self.0.write_image(png)
    }

    fn read_text(&mut self) -> Result<Option<String>, Thrown> {
        self.0.read_text()
    }
}

impl pairdraw_desktop::clipboard::DesktopOsClipboard for Copies {
    fn read_images(&mut self) -> Vec<app_editor_extras::place::files::PlacedFile> {
        self.0.read_images()
    }
}

/// What the user sees or keeps: the documents, the view, what is open, what was copied or asked
/// for. Two equal states: nothing happened.
fn state() -> String {
    use std::fmt::Write as _;
    let shell = headless_shell().expect("shell");
    let window = window();
    // What Save does shows once the file is there.
    shell.borrow_mut().finish_saves();
    let mut out = String::new();
    let tabs = shell.borrow().workspace.borrow().document_tabs();
    for (id, name, app) in tabs {
        let app = app.borrow();
        let mut nodes: Vec<String> = app
            .document
            .graph()
            .nodes()
            .map(scene_graph::types::encode_node)
            .collect();
        nodes.sort();
        let view = &app.viewport;
        let _ = write!(
            out,
            "{id} {name} {nodes:?} {:?} {:?} {} {:?} {} {} {} {} {} {}",
            app.page_id,
            app.editor.state.selected_ids,
            app.editor.view.active_tool,
            (view.pan_x, view.pan_y, view.zoom),
            app.show_rulers,
            app.show_pixel_grid,
            app.show_layout_grids,
            app.input.text.is_some(),
            app.input.space_held,
            app.play.is_some(),
        );
        if let Some(path) = app.input.gesture.node_edit.as_ref() {
            let _ = write!(
                out,
                " path {} {:?} {:?} {:?}",
                path.cut_tool,
                path.selected_vertices,
                app.input
                    .open_path(app.document.graph())
                    .map(|path| &path.segments),
                app.input
                    .open_path(app.document.graph())
                    .map(|path| &path.vertices),
            );
        }
    }
    let ui5 = window.global::<UI5>();
    let _ = write!(
        out,
        "{:?}",
        (
            window.get_window_title(),
            window.get_show_home(),
            window.get_settings_open(),
            window.get_palette_open(),
            window.global::<SH>().get_shortcuts_open(),
            ui5.get_rename_open(),
            ui5.get_ui_hidden(),
            window.global::<pairdraw_desktop::Proto>().get_previewing(),
            window.global::<pairdraw_desktop::Paint>().get_sampling(),
            ASKED.get(),
            COPIED.get(),
        )
    );
    let shell = shell.borrow();
    let storage = &shell.workspace.borrow().storage;
    let mut keys = storage.keys();
    keys.sort();
    for key in keys {
        let _ = write!(out, "{key}={:?}", storage.get(&key));
    }
    out
}

/// A document on which the shortcut `id` has something to do.
/// An open path drawn with the pen, in path editing with its two end points picked.
fn pick_the_ends_of_a_path() {
    let shell = headless_shell().expect("shell");
    let click = |x: f64, y: f64, shift: bool| {
        // Two clicks in a row are not a double-click.
        let at = {
            let app = headless_app().expect("app");
            let mut app = app.borrow_mut();
            app.input.at = Some(app.input.now() + 520.0);
            app.viewport.canvas_to_screen(x, y)
        };
        let modifiers = Modifiers {
            shift,
            ..Modifiers::default()
        };
        for kind in [PointerKind::Down, PointerKind::Up] {
            shell
                .borrow_mut()
                .canvas_pointer(kind, at.0, at.1, 0, modifiers);
        }
        settle();
    };
    shell.borrow_mut().choose_tool("PEN");
    for (x, y) in [(150.0, 400.0), (300.0, 400.0), (300.0, 500.0)] {
        click(x, y, false);
    }
    enter();
    shell.borrow_mut().choose_tool("SELECT");
    if !headless_app().expect("app").borrow().path_open() {
        enter();
    }
    click(150.0, 400.0, false);
    click(300.0, 500.0, true);
}

fn set_up(id: &str) {
    open(MANY_LAYERS);
    {
        let shell = headless_shell().expect("shell");
        let mut shell = shell.borrow_mut();
        shell.file_picker = Box::new(Dialogs);
        shell.u6.os_clipboard =
            Box::new(Copies(pairdraw_desktop::clipboard::MemoryOsClipboard::new()));
    }
    let instance = || {
        select(&["One"]);
        assert!(run("selection.createComponent"));
        assert!(run("selection.createInstance"));
    };
    match id {
        // The document opens fitted already.
        "view.zoomFit" => {
            run("zoom-in");
        }
        "selection.selectChildren" => select(&["Frame"]),
        "selection.selectParent"
        | "selection.selectNextSibling"
        | "selection.selectPreviousSibling" => select(&["Child one"]),
        "selection.bringToFront" | "selection.bringForward" => select(&["One"]),
        "selection.sendToBack" | "selection.sendBackward" => select(&["Three"]),
        "selection.distributeHorizontal"
        | "selection.distributeVertical"
        | "selection.tidyUp"
        | "selection.packHorizontal"
        | "selection.packVertical" => select(&["One", "Two", "Three"]),
        "text.bold"
        | "text.italic"
        | "text.underline"
        | "text-add-link"
        | "selection.outlineText" => {
            select(&["Words"]);
        }
        "selection.ungroup" => {
            select(&["One", "Two"]);
            run("selection.group");
        }
        "edit.redo" => {
            select(&["One"]);
            run("selection.delete");
            run("edit.undo");
        }
        "edit.undo" => {
            select(&["One"]);
            run("selection.delete");
        }
        "paste" => {
            select(&["One"]);
            run("copy");
        }
        "paste-to-replace" | "paste-properties" => {
            select(&["One"]);
            run(if id == "paste-properties" {
                "copy-properties"
            } else {
                "copy"
            });
            select(&["Three"]);
        }
        "remove-auto-layout" => select(&["Flow"]),
        "vector-cut-tool" | "vector-join" | "vector-nudge" | "vector-nudge-further" => {
            pick_the_ends_of_a_path();
        }
        "selection.detachInstance"
        | "selection.goToMainComponent"
        | "selection.resetInstanceOverrides"
        | "selection.pushInstanceOverrides" => instance(),
        "next-tab" | "previous-tab" | "close" => {
            run("new");
        }
        "view.nextPage" | "view.previousPage" => {
            window().global::<Panels>().invoke_add_page();
            settle();
            escape();
            if id == "view.nextPage" {
                run("view.previousPage");
            }
        }
        "view.zoom100" => {
            select(&["One"]);
            run("zoom-in");
        }
        "tool-SELECT" => plain('r'),
        "replace-in-instance" => {
            select(&["Frame"]);
            assert!(run("selection.createComponent"));
            assert!(run("selection.createInstance"));
            let app = headless_app().expect("app");
            let inside = {
                let app = app.borrow();
                let instance = app.editor.state.selected_ids[0].clone();
                app.document.graph().get_children(&instance)[0].clone()
            };
            select(&["One"]);
            run("copy");
            let app = &mut *app.borrow_mut();
            app.editor
                .select(app.document.graph(), &[inside], false)
                .expect("select");
        }
        _ => select(&["One", "Two"]),
    }
    headless_shell().expect("shell").borrow().refresh_menu();
    settle();
}

/// Presses one combination as the sheet prints it (`⌥⇧⌘S`, `Ctrl+Alt+Shift+S`).
fn press_shown(shown: &str) {
    let mut held = NONE;
    let mut rest = shown;
    loop {
        let mut chars = rest.chars();
        match chars.next() {
            Some('⌘') => held.command = true,
            Some('⌥') => held.option = true,
            Some('⇧') => held.shift = true,
            Some('⌃') => held.control = true,
            _ => break,
        }
        rest = chars.as_str();
    }
    while let Some((name, key)) = rest.split_once('+').filter(|(name, _)| !name.is_empty()) {
        match name {
            "Ctrl" => held.command = true,
            "Alt" => held.option = true,
            "Shift" => held.shift = true,
            "Super" | "Win" => held.control = true,
            _ => panic!("which modifier is {name:?} in {shown:?}"),
        }
        rest = key;
    }
    let named = |key, code| press_named(key, code, held);
    match rest {
        "⌫" | "Backspace" => named(Key::Backspace, KeyCode::Backspace),
        "⌦" | "Delete" => named(Key::Delete, KeyCode::Delete),
        "↵" | "↩" | "Enter" => named(Key::Return, KeyCode::Enter),
        "⇥" | "Tab" => named(Key::Tab, KeyCode::Tab),
        "Esc" => named(Key::Escape, KeyCode::Escape),
        "⇞" | "PageUp" => named(Key::PageUp, KeyCode::PageUp),
        "⇟" | "PageDown" => named(Key::PageDown, KeyCode::PageDown),
        "←" => named(Key::LeftArrow, KeyCode::ArrowLeft),
        "→" => named(Key::RightArrow, KeyCode::ArrowRight),
        "↑" => named(Key::UpArrow, KeyCode::ArrowUp),
        "↓" => named(Key::DownArrow, KeyCode::ArrowDown),
        "Space" => press(' ', held),
        "?" => press('/', SHIFT),
        "+" => press(
            '=',
            Held {
                shift: true,
                ..held
            },
        ),
        key => {
            let mut chars = key.chars();
            match (chars.next(), chars.next()) {
                (Some(one), None) => press(one.to_ascii_lowercase(), held),
                _ => panic!("which key is {key:?} in {shown:?}"),
            }
        }
    }
}

/// The combinations of a row: ranges and arrow groups name several keys.
fn combinations(shortcut: &str) -> Vec<String> {
    shortcut
        .split(", ")
        .flat_map(|one| {
            if one == "1-9" {
                (1..=9).map(|digit| digit.to_string()).collect()
            } else if let Some(prefix) = one.strip_suffix("←→↑↓") {
                "←→↑↓"
                    .chars()
                    .map(|arrow| format!("{prefix}{arrow}"))
                    .collect()
            } else {
                vec![one.to_owned()]
            }
        })
        .collect()
}

fn every_key_of_the_sheet_works() {
    open(MANY_LAYERS);
    let sections = headless_shell()
        .expect("shell")
        .borrow()
        .shortcut_sections();
    let rows: Vec<_> = sections
        .iter()
        .flat_map(|section| &section.entries)
        .collect();
    assert!(rows.len() > 70, "the sheet lists {} shortcuts", rows.len());
    // A key without a shortcut leaves the state equal, so a change is the shortcut's.
    set_up("");
    let before = state();
    plain('j');
    assert_eq!(before, state(), "J is not a shortcut");
    let mut dead = Vec::new();
    for row in rows {
        for shown in combinations(&row.shortcut) {
            set_up(&row.id);
            let before = state();
            // What a key does only while it is down shows between its press and its release.
            if row.id == "pan-while-held" {
                assert!(held_space_pans(), "Space holds the hand");
                continue;
            }
            press_shown(&shown);
            // `0` is the full opacity a layer has already; the digit before it was not.
            if row.id == "selection.setOpacity" && shown == "0" {
                plain('5');
                let half = state();
                i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_secs(1));
                std::thread::sleep(std::time::Duration::from_millis(900));
                press_shown(&shown);
                if half != state() {
                    continue;
                }
            }
            if before == state() {
                dead.push(format!("{shown} ({}, {})", row.label, row.id));
            }
        }
    }
    assert!(dead.is_empty(), "keys without effect: {dead:#?}");
}

fn held_space_pans() -> bool {
    let window = window();
    let tool = || {
        let app = headless_app().expect("app");
        let app = app.borrow();
        app.editor.view.active_tool
    };
    let before = tool();
    let text = SharedString::from(" ");
    send_event(&window, WindowEvent::KeyPressed { text: text.clone() });
    let held = tool();
    send_event(&window, WindowEvent::KeyReleased { text });
    before != "HAND" && held == "HAND" && tool() == before
}

/// The dialog shows the list, and its search narrows it.
fn the_sheet_searches() {
    // The card is as high as 80% of the window, up to 768: enough rows of the left column in view.
    open_tall(TWO_LAYERS, 1200.0);
    press('/', SHIFT);
    let window = window();
    let sh = window.global::<SH>();
    let rows = || {
        let groups = sh.get_shortcuts_groups();
        slint::Model::iter(&groups)
            .map(|group| slint::Model::row_count(&group.rows))
            .sum::<usize>()
    };
    let all = rows();
    assert!(all > 80);
    let groups = sh.get_shortcuts_groups();
    let first = slint::Model::row_data(&groups, 0)
        .and_then(|group| slint::Model::row_data(&group.rows, 0))
        .expect("a first row");
    let left = element(&first.label, AccessibleRole::Text)
        .absolute_position()
        .x;
    // Each name once: two rows may share one, and a search for it finds both.
    let names: std::collections::BTreeSet<SharedString> = slint::Model::iter(&groups)
        .flat_map(|group| slint::Model::iter(&group.rows).collect::<Vec<_>>())
        .map(|row| row.label)
        .collect();
    let mut places: Vec<(f32, f32)> = names
        .iter()
        .flat_map(|name| {
            ElementHandle::find_by_accessible_label(&*window, name).collect::<Vec<_>>()
        })
        // The row; the words in it have the same name and no role.
        .filter(|found| found.accessible_role() == Some(AccessibleRole::Text))
        .map(|found| (found.absolute_position(), found.size().height))
        .filter(|(at, _)| at.x == left)
        .map(|(at, height)| (at.y, height))
        .collect();
    places.sort_by(|a, b| a.0.total_cmp(&b.0));
    assert!(places.len() >= 14, "{} rows in view", places.len());
    for pair in places.windows(2) {
        assert!(
            pair[1].0 >= pair[0].0 + pair[0].1,
            "rows overlap at {pair:?}"
        );
    }
    for letter in "pan while".chars() {
        plain(letter);
    }
    assert_eq!(rows(), 1);
    element("Pan while held", AccessibleRole::Text);
    for _ in 0.."pan while".len() {
        backspace();
    }
    assert_eq!(rows(), all);
    for letter in "duplicate".chars() {
        plain(letter);
    }
    assert_eq!(rows(), 1);
    assert!(
        ElementHandle::find_by_accessible_label(&*window, "Duplicate")
            .next()
            .is_some()
    );
    // The first Escape empties the search, the next one closes the sheet.
    escape();
    assert!(sh.get_shortcuts_open());
    assert_eq!(rows(), all);
    escape();
    assert!(!sh.get_shortcuts_open());
    press('/', SHIFT);
    for letter in "duplicate".chars() {
        plain(letter);
    }
    assert_eq!(rows(), 1);
    sh.invoke_shortcuts_close();
    press('/', SHIFT);
    assert_eq!(rows(), all, "it opens without the last search");
}

// A single-line text field keeps Enter, the arrows, Home, End and Backspace for itself, so a key
// scope around it hears of them only before the field does. These cases press what each of
// those places says it answers to, with the caret in its field.

type Said = Rc<RefCell<Vec<String>>>;

fn said() -> (Said, impl Fn(&str) + Clone + 'static) {
    let said = Said::default();
    let write = Rc::clone(&said);
    (said, move |what: &str| {
        write.borrow_mut().push(what.to_owned());
    })
}

fn heard(said: &Said) -> Vec<String> {
    std::mem::take(&mut *said.borrow_mut())
}

fn down() {
    press_named(Key::DownArrow, KeyCode::ArrowDown, NONE);
}

fn up() {
    press_named(Key::UpArrow, KeyCode::ArrowUp, NONE);
}

fn tab_back() {
    press_named(Key::Tab, KeyCode::Tab, SHIFT);
}

/// The arrows move the mark, and Backspace on an empty line leaves the list that is open.
fn the_command_search_moves_and_goes_back() {
    open(TWO_LAYERS);
    press('k', COMMAND);
    let marked = || window().get_palette_highlighted();
    let first = marked();
    down();
    assert!(marked() > first, "Down marks the next one");
    let next = marked();
    down();
    up();
    assert_eq!(marked(), next, "Up marks the one before");
    plain('z');
    backspace();
    assert!(window().get_palette_open(), "Backspace takes back a letter");
    for key in "go to page".chars() {
        plain(key);
    }
    enter();
    assert!(window().get_palette_nested(), "Enter opened its list");
    plain('z');
    backspace();
    assert!(window().get_palette_nested(), "the letter goes first");
    backspace();
    assert!(!window().get_palette_nested(), "then the list");
    assert!(window().get_palette_open());
    escape();
    assert!(!window().get_palette_open());
}

/// ⌘Enter sends the image prompt from its text, and Enter alone breaks the line.
fn the_image_prompt_is_sent() {
    open(TWO_LAYERS);
    headless_shell()
        .expect("shell")
        .borrow_mut()
        .open_image_ai_prompt("generate-image", None);
    settle();
    let window = window();
    let (said, say) = said();
    window.global::<U8>().on_prompt_submit(move || say("sent"));
    plain('a');
    enter();
    plain('b');
    assert_eq!(window.global::<U8>().get_prompt_text(), "a\nb");
    assert!(heard(&said).is_empty());
    press_named(Key::Return, KeyCode::Enter, COMMAND);
    assert_eq!(heard(&said), ["sent"]);
}

/// Enter publishes from each field of what is published, as the browser's form does.
fn publishing_from_its_fields() {
    open(TWO_LAYERS);
    run("selection.selectAll");
    run("selection.createComponent");
    let window = window();
    let u9 = window.global::<U9>();
    u9.invoke_open_libraries();
    u9.invoke_open_publish();
    settle();
    let (said, say) = said();
    u9.on_publish_submit(move || say("published"));
    click_element(&element("Library ID", AccessibleRole::TextInput));
    enter();
    assert!(heard(&said).is_empty(), "not without an ID");
    plain('a');
    assert_eq!(u9.get_publish_library_id(), "a");
    for field in ["Library ID", "Library name", "Revision description"] {
        click_element(&element(field, AccessibleRole::TextInput));
        enter();
        assert_eq!(heard(&said), ["published"], "{field}");
    }
}

/// Enter confirms a dialog from its field, and where it has none.
fn a_dialog_is_confirmed() {
    open(TWO_LAYERS);
    run("selection.selectAll");
    run("selection.rename");
    for letter in "new".chars() {
        plain(letter);
    }
    tab_into();
    for letter in "old".chars() {
        plain(letter);
    }
    tab_back();
    press('a', COMMAND);
    backspace();
    enter();
    assert!(!window().global::<UI5>().get_rename_open());
    assert!(layer_text_exists("old"), "Enter renamed the layers");

    headless_shell().expect("shell").borrow_mut().open_about();
    settle();
    let open = window().global::<StatesUi>().get_about();
    enter();
    assert!(open && !window().global::<StatesUi>().get_about());
}

fn layer_text_exists(name: &str) -> bool {
    let app = headless_app().expect("app");
    let app = app.borrow();
    layer_named(&app, name).is_some()
}

/// The pickers with a search: the arrows move, Enter takes what is marked and Escape closes.
/// Enter on a button beside the search presses the button.
fn a_picker_is_worked_from_its_search() {
    open(TWO_LAYERS);
    let window = window();
    let (said, say) = said();

    let boards = window.global::<Boards>();
    boards.set_picking(true);
    settle();
    {
        let say = say.clone();
        boards.on_move(move |x, y| say(&format!("move {x} {y}")));
    }
    {
        let say = say.clone();
        boards.on_pick_highlighted(move || say("pick"));
    }
    {
        let say = say.clone();
        boards.on_close_picker(move || say("close"));
    }
    plain('a');
    down();
    press_named(Key::LeftArrow, KeyCode::ArrowLeft, NONE);
    enter();
    escape();
    assert_eq!(heard(&said), ["move 0 1", "move -1 0", "pick", "close"]);
    tab_back();
    enter();
    assert_eq!(heard(&said), ["close"], "Close beside the shapes' search");
    boards.set_picking(false);
    settle();

    assert!(run("insert-icon"));
    let icons = window.global::<Icons>();
    {
        let say = say.clone();
        icons.on_move(move |by| say(&format!("icon {by}")));
    }
    {
        let say = say.clone();
        icons.on_pick_highlighted(move || say("icon"));
    }
    {
        let say = say.clone();
        icons.on_sets_move(move |by| say(&format!("set {by}")));
    }
    {
        let say = say.clone();
        icons.on_set_pick_highlighted(move || say("set"));
    }
    down();
    up();
    press_named(Key::Home, KeyCode::Home, NONE);
    press_named(Key::End, KeyCode::End, NONE);
    enter();
    assert_eq!(
        heard(&said),
        ["icon 4", "icon -4", "icon -9999", "icon 9999", "icon"]
    );
    click_element(&element("Icon set", AccessibleRole::Combobox));
    assert!(icons.get_sets_open());
    down();
    up();
    press_named(Key::Home, KeyCode::Home, NONE);
    press_named(Key::End, KeyCode::End, NONE);
    enter();
    assert_eq!(
        heard(&said),
        ["set 1", "set -1", "set -9999", "set 9999", "set"]
    );
    escape();
    assert!(!icons.get_sets_open());
    icons.invoke_close();
    settle();

    let paint = window.global::<Paint>();
    let style = |id: &str| PaintStyleRow {
        id: id.into(),
        name: id.into(),
        ..PaintStyleRow::default()
    };
    paint.set_styles([style("a"), style("b")].as_slice().into());
    paint.set_styles_open(true);
    settle();
    {
        let say = say.clone();
        paint.on_style_choose(move |id| say(&id));
    }
    {
        let say = say.clone();
        paint.on_styles_close(move || say("close"));
    }
    down();
    enter();
    escape();
    assert_eq!(heard(&said), ["b", "close"]);
    tab_back();
    enter();
    assert_eq!(heard(&said), ["close"], "Close beside the styles' search");
}

/// Enter on the action under the variables makes one, though the search marks a variable.
fn the_variable_picker_has_its_actions() {
    open(TWO_LAYERS);
    select(&["One"]);
    window()
        .global::<Panels>()
        .invoke_choose_view("design".into());
    settle();
    let window = window();
    let vars = window.global::<Vars>();
    vars.invoke_pick_open_for("num:width".into(), 300.0);
    settle();
    let create = vars.get_pick_create_label();
    assert_ne!(create, "");
    let mut tabs = 0;
    while !vars.get_pick_creating() && tabs < 4 {
        tab_into();
        enter();
        tabs += 1;
        assert!(vars.get_pick_open(), "{tabs} tabs in, Enter closed it");
    }
    assert!(vars.get_pick_creating(), "Enter pressed {create:?}");
}

/// Home: Enter in the search opens the first file it finds, and on a file opens that.
fn home_opens_files() {
    open(TWO_LAYERS);
    let window = window();
    assert!(run("new-tab"));
    assert!(window.get_show_home());
    let home = window.global::<HomeUi>();
    let (said, say) = said();
    window.on_open_recent(move |id| say(&id));
    window.on_home_query_edited(|_| {});
    plain('p');
    assert_eq!(window.get_home_query(), "p", "the search has the caret");
    let entry = RecentEntry {
        id: "first".into(),
        ..RecentEntry::default()
    };
    window.set_home_entries([entry].as_slice().into());
    enter();
    assert_eq!(heard(&said), ["first"]);
    home.set_scope(1);
    let (moves, next) = self::said();
    {
        let next = next.clone();
        home.on_next_found(move || next("next"));
    }
    home.on_open_found(move || next("open"));
    down();
    enter();
    assert_eq!(heard(&moves), ["next", "open"]);
    home.set_scope(0);
    escape();
    assert_eq!(window.get_home_query(), "", "Escape ends the search");

    // The file itself. Only a file answers to the menu key, which tells when the focus is there.
    let clicked = Rc::clone(&moves);
    home.on_entry_clicked(move |_, control, _, _, _, _| {
        clicked.borrow_mut().push(format!("file {control}"));
    });
    let menu = Rc::clone(&moves);
    home.on_entry_menu(move |_, _, _, _| menu.borrow_mut().push("menu".to_owned()));
    let reached = (0..40).any(|_| {
        tab_back();
        press_named(Key::Menu, KeyCode::ContextMenu, NONE);
        !heard(&moves).is_empty()
    });
    assert!(reached, "Shift+Tab reaches the file");
    enter();
    assert_eq!(heard(&moves), ["file false"]);
}

/// What has the keyboard without a field in it: a component in Assets.
fn enter_without_a_field() {
    open(TWO_LAYERS);
    select(&["One"]);
    run("selection.createComponent");
    let window = window();
    let (said, say) = said();
    window
        .global::<Panels>()
        .invoke_choose_view("assets".into());
    settle();
    {
        let say = say.clone();
        window
            .global::<U9>()
            .on_insert_asset(move |_| say("insert"));
    }
    {
        let say = say.clone();
        window
            .global::<U9>()
            .on_open_details(move |_| say("details"));
    }
    click_element(&element(
        "Search local components",
        AccessibleRole::TextInput,
    ));
    // Past the way the components are listed.
    tab_into();
    tab_into();
    enter();
    press_named(Key::Return, KeyCode::Enter, COMMAND);
    assert_eq!(heard(&said), ["insert", "details"]);
}

fn main() {
    let cases: &[(&str, fn())] = &[
        ("a_panel_field_keeps_its_keys", a_panel_field_keeps_its_keys),
        (
            "undo_in_a_number_field_gives_its_number_back",
            undo_in_a_number_field_gives_its_number_back,
        ),
        ("a_text_field_keeps_its_keys", a_text_field_keeps_its_keys),
        ("canvas_text_keeps_its_keys", canvas_text_keeps_its_keys),
        ("menu_items_stay_enabled", menu_items_stay_enabled),
        ("focus_comes_home", focus_comes_home),
        ("keys_that_work_anywhere", keys_that_work_anywhere),
        (
            "the_command_search_moves_and_goes_back",
            the_command_search_moves_and_goes_back,
        ),
        ("the_image_prompt_is_sent", the_image_prompt_is_sent),
        ("publishing_from_its_fields", publishing_from_its_fields),
        ("a_dialog_is_confirmed", a_dialog_is_confirmed),
        (
            "a_picker_is_worked_from_its_search",
            a_picker_is_worked_from_its_search,
        ),
        (
            "the_variable_picker_has_its_actions",
            the_variable_picker_has_its_actions,
        ),
        ("home_opens_files", home_opens_files),
        ("enter_without_a_field", enter_without_a_field),
        ("the_eyedropper_key", the_eyedropper_key),
        ("option_shortcuts", option_shortcuts),
        ("shift_a_switches_auto_layout", shift_a_switches_auto_layout),
        ("the_sheet_searches", the_sheet_searches),
        ("every_key_of_the_sheet_works", every_key_of_the_sheet_works),
        (
            "every_command_has_a_working_key",
            catalogue::every_command_has_a_working_key,
        ),
        (
            "keys_work_when_nothing_has_the_focus",
            catalogue::keys_work_when_nothing_has_the_focus,
        ),
        (
            "keys_work_after_a_click_on_a_button",
            catalogue::keys_work_after_a_click_on_a_button,
        ),
        (
            "typing_leaves_the_apps_own_keys",
            catalogue::typing_leaves_the_apps_own_keys,
        ),
        (
            "key_names_are_those_of_the_system",
            catalogue::key_names_are_those_of_the_system,
        ),
        (
            "distribute_vertically_shows_no_key_that_is_not_its_own",
            catalogue::distribute_vertically_shows_no_key_that_is_not_its_own,
        ),
        (
            "settings_opens_from_everywhere",
            catalogue::settings_opens_from_everywhere,
        ),
        (
            "a_dialog_keeps_the_canvas_keys",
            catalogue::a_dialog_keeps_the_canvas_keys,
        ),
        (
            "home_has_the_keys_of_the_files",
            catalogue::home_has_the_keys_of_the_files,
        ),
        (
            "a_second_window_has_its_keys",
            catalogue::a_second_window_has_its_keys,
        ),
        (
            "keys_work_on_other_layouts",
            catalogue::keys_work_on_other_layouts,
        ),
        (
            "caps_lock_changes_no_key",
            catalogue::caps_lock_changes_no_key,
        ),
        (
            "option_keeps_the_key_on_macos",
            catalogue::option_keeps_the_key_on_macos,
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
