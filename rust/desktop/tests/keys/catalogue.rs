//! Every command of the shortcut catalogue (`ui_commands::key_commands`) from its default keys, pressed as a person
//! does: through the filter in front of the window, the menu's own shortcuts and what has the focus.

use pairdraw_desktop::shell::keys::own_character;
use pairdraw_desktop::shell::windows;
use pairdraw_desktop::{ContextMenuUi, Frame, ShortcutUi, allow_headless_windows};
use slint::Model as _;
use ui_commands::{KeyCombo, KeyCommand, KeyPlace, KeyPlatform, ShortcutPlatform, key_commands};

use super::*;

const PLATFORM: KeyPlatform = if MAC {
    KeyPlatform::Mac
} else {
    KeyPlatform::Other
};

/// Commands without a key; a new one belongs here or gets a key.
const WITHOUT_A_KEY: &[&str] = &[
    "tool-POLYGON",
    "tool-STAR",
    "new-window",
    "open-recent",
    "open-tour",
    "diagnostics",
    "version-history",
    "export-png",
    "export-svg",
    "export-fig",
    "export-pdf",
    "autosave",
    "view-zoom-tool",
    "view-split-right",
    "view-split-down",
    "variables",
    "view-annotations",
    "theme-light",
    "theme-dark",
    "theme-auto",
    "language",
    "snap-geometry",
    "snap-objects",
    "insert-icon",
    "selection.outlineText",
    "selection.outlineStroke",
    "selection.createComponentSet",
    "selection.createInstance",
    "selection.createSlot",
    "selection.convertToFrame",
    "selection.goToMainComponent",
    "selection.pushInstanceOverrides",
    "selection.resetInstanceOverrides",
    "selection.detachIcon",
    "selection.moveToPage",
    "text-add-link",
    "selection.packHorizontal",
    "selection.packVertical",
    "selection.arrangeSpread",
    "selection.arrangeCompact",
    "selection.arrangePack",
    "selection.arrangeFlowDown",
    "selection.arrangeFlowRight",
    "selection.arrangeTreeDown",
    "selection.arrangeTreeRight",
    "selection.arrangeRadial",
    "selection.arrangeNetwork",
    "check-updates",
    "about",
    "copy-as-text",
    "copy-as-svg",
    "copy-as-jsx",
    "copy-as-html",
    "copy-node-id",
    "copy-xpath",
    "paste-as-text",
    "paste-as-code",
];

/// What a person sees; the panels at the sides are not in [`state`].
fn seen() -> String {
    let window = window();
    let frame = window.global::<Frame>();
    format!(
        "{}{:?}",
        state(),
        (
            window.global::<Panels>().get_open(),
            frame.get_right_shown(),
            window.global::<HomeUi>().get_searching(),
            window.get_settings_open(),
        )
    )
}

fn held(combo: &KeyCombo) -> Held {
    Held {
        command: combo.command,
        option: combo.option,
        shift: combo.shift,
        control: combo.control,
    }
}

/// The character a key has alone on the US layout, by its code; `None` for a key with a name.
fn character(code: &str) -> Option<char> {
    if let Some(letter) = code.strip_prefix("Key") {
        return letter.chars().next().map(|ch| ch.to_ascii_lowercase());
    }
    if let Some(digit) = code.strip_prefix("Digit") {
        return digit.chars().next();
    }
    Some(match code {
        "Minus" => '-',
        "Equal" => '=',
        "BracketLeft" => '[',
        "BracketRight" => ']',
        "Backslash" => '\\',
        "Quote" => '\'',
        "Comma" => ',',
        "Slash" => '/',
        _ => return None,
    })
}

fn press_combo(combo: &KeyCombo) {
    let held = held(combo);
    if let Some(key) = character(&combo.code) {
        return press(key, held);
    }
    let (key, code) = match combo.code.as_str() {
        "Enter" => (Key::Return, KeyCode::Enter),
        "Tab" => (Key::Tab, KeyCode::Tab),
        "Backspace" => (Key::Backspace, KeyCode::Backspace),
        "Delete" => (Key::Delete, KeyCode::Delete),
        "PageUp" => (Key::PageUp, KeyCode::PageUp),
        "PageDown" => (Key::PageDown, KeyCode::PageDown),
        other => panic!("which key is {other}"),
    };
    press_named(key, code, held);
}

/// The document of the tab in front is a board from here on.
fn turn_into_a_board() {
    let app = headless_app().expect("app");
    let mut app = app.borrow_mut();
    app.document.graph_mut().document_kind = "board".into();
    app.editor.view.document_kind = "board";
}

/// What has the keyboard when the key comes.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Focus {
    Canvas,
    /// A button of a panel was clicked before.
    Button(&'static str),
    /// Nothing at all, as after what had it went away.
    Nothing,
}

fn give_focus(focus: Focus) {
    match focus {
        Focus::Canvas => {}
        Focus::Button(label) => {
            window()
                .global::<Panels>()
                .invoke_choose_view("file".into());
            settle();
            let button = element(label, AccessibleRole::Button);
            click_element(&button);
        }
        Focus::Nothing => {
            let window = window();
            let inner = i_slint_core::window::WindowInner::from_pub(window.window());
            let focused = inner.focus_item.borrow().upgrade();
            if let Some(item) = focused {
                inner.set_focus_item(&item, false, i_slint_core::input::FocusReason::Programmatic);
            }
        }
    }
    settle();
}

fn dead_keys(focus: Focus, commands: &[&KeyCommand]) -> Vec<String> {
    let mut dead = Vec::new();
    for command in commands {
        for combo in &command.defaults {
            set_up(&command.id);
            if command.place == KeyPlace::Board {
                turn_into_a_board();
            }
            give_focus(focus);
            let before = seen();
            press_combo(combo);
            if before == seen() {
                dead.push(format!("{} {}", command.id, combo.binding()));
            }
        }
    }
    dead
}

fn all() -> Vec<&'static KeyCommand> {
    key_commands(PLATFORM).iter().collect()
}

pub fn every_command_has_a_working_key() {
    let none: Vec<&'static str> = key_commands(PLATFORM)
        .iter()
        .filter(|command| command.defaults.is_empty())
        .map(|command| command.id.as_str())
        .collect();
    let wanted: Vec<&'static str> = WITHOUT_A_KEY
        .iter()
        .copied()
        .chain((!MAC).then_some("selection.distributeVertical"))
        .collect();
    let sorted = |mut ids: Vec<&'static str>| {
        ids.sort_unstable();
        ids
    };
    assert_eq!(sorted(none), sorted(wanted));
    assert_eq!(dead_keys(Focus::Canvas, &all()), Vec::<String>::new());
}

pub fn keys_work_when_nothing_has_the_focus() {
    assert_eq!(dead_keys(Focus::Nothing, &all()), Vec::<String>::new());
}

/// What the sheet, the page in Settings and the menu of layers call the keys, with the id of the command where they know it.
fn written_keys() -> Vec<(String, String)> {
    let mut written = Vec::new();
    open(MANY_LAYERS);
    press('/', SHIFT);
    for group in window().global::<SH>().get_shortcuts_groups().iter() {
        for row in group.rows.iter() {
            let caps: Vec<String> = row.keys.iter().map(|cap| cap.to_string()).collect();
            written.push((row.id.to_string(), row.spoken.to_string()));
            written.push((row.id.to_string(), caps.join(" ")));
        }
    }
    escape();
    let shell = headless_shell().expect("shell");
    shell.borrow_mut().open_shortcut_settings();
    settle();
    let window = window();
    let page = window.global::<ShortcutUi>();
    for group in page.get_groups().iter() {
        for row in group.rows.iter() {
            let caps: Vec<String> = row
                .combos
                .iter()
                .flat_map(|combo| combo.caps.iter().collect::<Vec<_>>())
                .map(|cap| cap.to_string())
                .collect();
            written.push((row.id.to_string(), row.spoken.to_string()));
            written.push((row.id.to_string(), caps.join(" ")));
        }
    }
    written.push((String::new(), page.get_backspace_removes().to_string()));
    shell.borrow_mut().close_settings();
    settle();
    select(&["One", "Two", "Three"]);
    let menu = window.global::<ContextMenuUi>();
    let app = headless_app().expect("app");
    let at = app.borrow().viewport.canvas_to_screen(20.0, 20.0);
    shell
        .borrow_mut()
        .canvas_pointer(PointerKind::Down, at.0, at.1, 2, Modifiers::default());
    settle();
    assert!(menu.get_open(), "the menu of the layers");
    for row in menu.get_rows().iter() {
        written.push((row.label.to_string(), row.shortcut.to_string()));
    }
    written
}

/// Backspace and Delete have their signs on a Mac keyboard alone; the others print the words.
pub fn key_names_are_those_of_the_system() {
    let written = written_keys();
    let has = |name: &str| written.iter().any(|(_, keys)| keys.contains(name));
    assert_eq!((has("⌫"), has("⌦")), (MAC, MAC), "{written:#?}");
    assert_eq!((has("Backspace"), has("Delete")), (!MAC, !MAC));
}

/// Off macOS its key is that of Paste properties, so nothing shows one for it.
pub fn distribute_vertically_shows_no_key_that_is_not_its_own() {
    let id = "selection.distributeVertical";
    let written = written_keys();
    let keys: Vec<&String> = written
        .iter()
        .filter(|(own, keys)| own == id && !keys.is_empty())
        .map(|(_, keys)| keys)
        .collect();
    assert_eq!(keys.is_empty(), !MAC, "{keys:?}");
    for (platform, has) in [
        (ShortcutPlatform::Mac, true),
        (ShortcutPlatform::Windows, false),
        (ShortcutPlatform::Linux, false),
    ] {
        let entries = pairdraw_desktop::menu::native_entries(platform, &[]);
        let entry = entries
            .iter()
            .find(|entry| entry.id == id)
            .expect("an item");
        assert_eq!(entry.accelerator.is_some(), has, "{platform:?}");
    }
}

/// A key as a layout has it: its place, what it types alone and with Shift.
struct LayoutKey(KeyCode, &'static str, &'static str);

/// Presses `key` of another layout.
fn press_on(key: &LayoutKey, held: Held) {
    let LayoutKey(code, alone, with_shift) = *key;
    strike_with(
        Some(if held.shift { with_shift } else { alone }.into()),
        Some(alone.to_owned()),
        PhysicalKey::Code(code),
        held,
    );
}

/// The keys of the canvas on layouts that have other characters on the places of the US marks and digits.
pub fn keys_work_on_other_layouts() {
    use KeyCode::*;
    let command_shift = Held {
        shift: true,
        ..COMMAND
    };
    let german: &[(LayoutKey, Held, &str)] = &[
        (LayoutKey(Digit1, "1", "!"), SHIFT, "view.zoomFit"),
        (LayoutKey(Digit2, "2", "\""), SHIFT, "view.zoomSelection"),
        (
            LayoutKey(BracketLeft, "ü", "Ü"),
            NONE,
            "selection.sendToBack",
        ),
        (
            LayoutKey(BracketRight, "+", "*"),
            NONE,
            "selection.bringToFront",
        ),
        (
            LayoutKey(BracketLeft, "ü", "Ü"),
            COMMAND,
            "selection.sendBackward",
        ),
        (LayoutKey(BracketRight, "+", "*"), COMMAND, "zoom-in"),
        (LayoutKey(Slash, "-", "_"), COMMAND, "zoom-out"),
        (LayoutKey(Slash, "-", "_"), NONE, "zoom-out"),
        (LayoutKey(Quote, "ä", "Ä"), SHIFT, "view-pixel-grid"),
        (LayoutKey(KeyZ, "y", "Y"), COMMAND, "edit.redo"),
        (LayoutKey(KeyY, "z", "Z"), COMMAND, "edit.undo"),
        (LayoutKey(Minus, "ß", "?"), SHIFT, "keyboard-shortcuts"),
    ];
    let french: &[(LayoutKey, Held, &str)] = &[
        (LayoutKey(Digit1, "&", "1"), NONE, "selection.setOpacity"),
        (LayoutKey(Digit6, "-", "6"), NONE, "selection.setOpacity"),
        (LayoutKey(Digit1, "&", "1"), SHIFT, "view.zoomFit"),
        (LayoutKey(Digit0, "à", "0"), COMMAND, "view.zoom100"),
        (LayoutKey(Digit6, "-", "6"), COMMAND, "zoom-out"),
        (LayoutKey(Digit4, "'", "4"), SHIFT, ""),
        (LayoutKey(Digit1, "&", "1"), OPTION, "view-layers-panel"),
        (LayoutKey(KeyQ, "a", "A"), COMMAND, "selection.selectAll"),
        (LayoutKey(Semicolon, "m", "M"), NONE, ""),
        (
            LayoutKey(BracketRight, "$", "£"),
            COMMAND,
            "selection.bringForward",
        ),
    ];
    let russian: &[(LayoutKey, Held, &str)] = &[
        (LayoutKey(KeyR, "к", "К"), NONE, "tool-RECTANGLE"),
        (LayoutKey(KeyA, "ф", "Ф"), COMMAND, "selection.selectAll"),
        (
            LayoutKey(KeyG, "п", "П"),
            command_shift,
            "selection.ungroup",
        ),
        (
            LayoutKey(BracketLeft, "х", "Х"),
            NONE,
            "selection.sendToBack",
        ),
        (LayoutKey(KeyK, "л", "Л"), COMMAND, "command-palette"),
    ];
    let keypad: &[(LayoutKey, Held, &str)] = &[
        (LayoutKey(NumpadAdd, "+", "+"), NONE, "zoom-in"),
        (LayoutKey(NumpadAdd, "+", "+"), COMMAND, "zoom-in"),
        (LayoutKey(NumpadSubtract, "-", "-"), NONE, "zoom-out"),
        (LayoutKey(NumpadSubtract, "-", "-"), COMMAND, "zoom-out"),
        (LayoutKey(Numpad0, "0", "0"), COMMAND, "view.zoom100"),
        (LayoutKey(Numpad1, "1", "1"), COMMAND, "view.zoomFit"),
        (LayoutKey(Numpad5, "5", "5"), NONE, "selection.setOpacity"),
    ];
    let mut wrong = Vec::new();
    for (layout, keys) in [
        ("German", german),
        ("French", french),
        ("Russian", russian),
        ("keypad", keypad),
    ] {
        for (key, held, id) in keys {
            set_up(id);
            press_on(key, *held);
            let pressed = outcome();
            set_up(id);
            // What the US layout does for the same command, or nothing at all.
            match *id {
                "" => {}
                "selection.setOpacity" => plain(match key.0 {
                    Digit1 => '1',
                    Digit6 => '6',
                    _ => '5',
                }),
                id => press_combo(
                    &key_commands(PLATFORM)
                        .iter()
                        .find(|command| command.id == id)
                        .expect("a command")
                        .defaults[0],
                ),
            }
            if pressed != outcome() {
                wrong.push(format!("{layout} {:?} {held:?}: not {id:?}", key.0));
            }
        }
    }
    assert_eq!(wrong, Vec::<String>::new());
}

/// [`seen`] without what differs between two runs of the same command: the ids of new layers.
fn outcome() -> String {
    let app = headless_app().expect("app");
    let app = app.borrow();
    let window = window();
    let graph = app.document.graph();
    let order: Vec<String> = graph
        .get_children(&app.page_id)
        .iter()
        .filter_map(|id| Some(graph.node(id)?.name.value()?.spelled()))
        .collect();
    let look: Vec<String> = ["One", "Two"]
        .iter()
        .filter_map(|name| Some(format!("{:?}", layer_named(&app, name)?.opacity)))
        .collect();
    let view = &app.viewport;
    format!(
        "{:?}",
        (
            order,
            look,
            selected(),
            app.editor.view.active_tool,
            (view.pan_x, view.pan_y, view.zoom),
            (app.show_pixel_grid, app.show_layout_grids, app.show_rulers),
            window.get_palette_open(),
            window.global::<SH>().get_shortcuts_open(),
            window.global::<Panels>().get_open(),
        )
    )
}

/// The macOS spelling of every key, on any system: what a key types there with Option held, or nothing for a
/// dead key, still reaches the shortcuts as the key itself.
pub fn option_keeps_the_key_on_macos() {
    for command in key_commands(KeyPlatform::Mac) {
        for combo in &command.defaults {
            let Some(alone) = character(&combo.code) else {
                continue;
            };
            let held = held(combo);
            let shown = if held.shift { shifted(alone) } else { alone };
            let typed = if held.option && !held.command && !held.control {
                // Never the character itself, whichever the layout.
                vec![Some("å"), Some("¡"), None]
            } else {
                vec![None]
            };
            for typed in typed {
                let own = own_character(
                    &KeyInput {
                        types: typed.map(str::to_owned),
                        alone: Some(alone.to_string()),
                        physical: physical(alone),
                        pressed: true,
                        repeat: false,
                    },
                    held,
                );
                let shown = if shown == '+' && held.command {
                    '='
                } else {
                    shown
                };
                assert_eq!(own, Some(shown), "{} {}", command.id, combo.binding());
            }
        }
    }
}

/// Caps Lock types capitals without Shift.
pub fn caps_lock_changes_no_key() {
    let mut dead = Vec::new();
    for command in all() {
        for combo in &command.defaults {
            let Some(letter) = character(&combo.code).filter(char::is_ascii_alphabetic) else {
                continue;
            };
            set_up(&command.id);
            if command.place == KeyPlace::Board {
                turn_into_a_board();
            }
            let before = seen();
            let typed = letter.to_ascii_uppercase().to_string();
            strike_with(
                Some(typed.as_str().into()),
                Some(letter.to_string()),
                physical(letter),
                held(combo),
            );
            if before == seen() {
                dead.push(format!("{} {}", command.id, combo.binding()));
            }
        }
    }
    assert_eq!(dead, Vec::<String>::new());
}

/// After a click on a button of a panel, which may keep the focus.
pub fn keys_work_after_a_click_on_a_button() {
    let commands: Vec<&KeyCommand> = all()
        .into_iter()
        // Enter and Tab belong to the button.
        .filter(|command| {
            !command
                .defaults
                .iter()
                .any(|key| key.types() && matches!(key.code.as_str(), "Enter" | "Tab"))
        })
        .collect();
    for button in ["Pages", "Zoom in"] {
        assert_eq!(
            dead_keys(Focus::Button(button), &commands),
            Vec::<String>::new(),
            "{button}"
        );
    }
}

/// A field of the design panel gets the caret.
fn type_in_a_field() {
    window()
        .global::<Panels>()
        .invoke_choose_view("design".into());
    settle();
    click_element(&element("X Axis", AccessibleRole::Spinbox));
}

/// A new text layer is typed in on the canvas.
fn type_on_the_canvas() {
    let app = headless_app().expect("app");
    let at = app.borrow().viewport.canvas_to_screen(300.0, 400.0);
    let shell = headless_shell().expect("shell");
    shell.borrow_mut().choose_tool("TEXT");
    for kind in [PointerKind::Down, PointerKind::Up] {
        shell
            .borrow_mut()
            .canvas_pointer(kind, at.0, at.1, 0, Modifiers::default());
    }
    settle();
}

/// The keys a text field and the text on the canvas leave to the app, and that every other one leaves the layers
/// and the view alone.
pub fn typing_leaves_the_apps_own_keys() {
    let own = [
        "new",
        "new-tab",
        "open",
        "close",
        "save",
        "save-as",
        "toggle-ui",
        "next-tab",
        "previous-tab",
        "zoom-in",
        "zoom-out",
        "command-palette",
    ];
    let mut wrong = Vec::new();
    for (place, start) in [
        ("field", type_in_a_field as fn()),
        ("canvas", type_on_the_canvas as fn()),
    ] {
        for command in all() {
            // Undo, cut and paste are the text's own, and change it.
            if matches!(
                command.id.as_str(),
                "edit.undo" | "edit.redo" | "paste" | "cut"
            ) {
                continue;
            }
            for combo in &command.defaults {
                if matches!(combo.code.as_str(), "Enter" | "Tab") && combo.types() {
                    continue;
                }
                set_up(&command.id);
                if !select_one() {
                    continue;
                }
                start();
                assert!(window().get_typing(), "{place}");
                let before = (outcome(), seen());
                press_combo(combo);
                let is_wrong = if own.contains(&command.id.as_str()) && !combo.types() {
                    before.1 == seen()
                } else {
                    before.0 != outcome()
                };
                if is_wrong {
                    wrong.push(format!("{place}: {} {}", command.id, combo.binding()));
                }
            }
        }
    }
    assert_eq!(wrong, Vec::<String>::new());
}

/// Settings has its key from every place, though the catalogue leaves it to the app menu.
pub fn settings_opens_from_everywhere() {
    for (place, start) in [
        ("canvas", (|| {}) as fn()),
        ("field", type_in_a_field),
        ("text", type_on_the_canvas),
        ("Home", || {
            run("new-tab");
        }),
    ] {
        open(MANY_LAYERS);
        select(&["One"]);
        start();
        press(',', COMMAND);
        assert!(window().get_settings_open(), "{place}");
        escape();
        assert!(!window().get_settings_open(), "{place}");
    }
}

/// Behind a dialog and a popover only the keys of the files, the tabs and the zoom work (`global` in the registry).
pub fn a_dialog_keeps_the_canvas_keys() {
    let global = [
        "save",
        "save-as",
        "next-tab",
        "previous-tab",
        "zoom-in",
        "zoom-out",
        "command-palette",
    ];
    let openers: [(&str, fn()); 2] = [
        ("about", || {
            headless_shell().expect("shell").borrow_mut().open_about();
        }),
        ("zoom", || window().global::<SH>().invoke_zoom_toggle()),
    ];
    let mut wrong = Vec::new();
    for ((name, open), command) in openers
        .into_iter()
        .flat_map(|open| all().into_iter().map(move |command| (open, command)))
    {
        for combo in &command.defaults {
            // The dialog's own keys.
            if matches!(combo.code.as_str(), "Enter" | "Tab") && combo.types() {
                continue;
            }
            set_up(&command.id);
            open();
            settle();
            let before = seen();
            press_combo(combo);
            let works = before != seen();
            let should = global.contains(&command.id.as_str()) && !combo.types();
            if works != should && !(should && command.id == "save") {
                wrong.push(format!(
                    "{name}: {} {} {works}",
                    command.id,
                    combo.binding()
                ));
            }
        }
    }
    assert_eq!(wrong, Vec::<String>::new());
}

/// Selects a layer in the document in front; `false` when it is an empty one.
fn select_one() -> bool {
    let app = headless_app().expect("app");
    let one = layer_named(&app.borrow(), "One").is_some();
    if one {
        select(&["One"]);
    }
    one
}

/// The documents and the view behind Home, and how many tabs there are.
fn behind_home() -> String {
    let shell = headless_shell().expect("shell");
    let tabs = shell.borrow().workspace.borrow().document_tabs();
    let mut out = format!(
        "{} {}",
        tabs.len(),
        window().global::<UI5>().get_ui_hidden()
    );
    for (id, _, app) in tabs {
        let app = app.borrow();
        let mut nodes: Vec<String> = app
            .document
            .graph()
            .nodes()
            .map(scene_graph::types::encode_node)
            .collect();
        nodes.sort();
        let view = &app.viewport;
        out += &format!(
            "{id} {nodes:?} {:?} {} {:?}",
            app.editor.state.selected_ids,
            app.editor.view.active_tool,
            (view.pan_x, view.pan_y, view.zoom),
        );
    }
    out
}

/// Home in front: the keys of the files and the tabs work, and no other reaches a document behind it, whether the
/// search has the caret or the focus went elsewhere.
pub fn home_has_the_keys_of_the_files() {
    let works = [
        "new",
        "new-tab",
        "open",
        "close",
        "next-tab",
        "previous-tab",
        "find-layers",
        "command-palette",
    ];
    let active = || {
        let shell = headless_shell().expect("shell");
        let shell = shell.borrow();
        let workspace = shell.workspace.borrow();
        workspace.registry.active_tab().map(|tab| tab.id.clone())
    };
    let mut wrong = Vec::new();
    for focus in [Focus::Canvas, Focus::Nothing] {
        for command in all() {
            for combo in &command.defaults {
                set_up(&command.id);
                assert!(run("new-tab"));
                assert!(window().get_show_home());
                give_focus(focus);
                let documents = behind_home();
                let before = (active(), seen());
                press_combo(combo);
                let works = works.contains(&command.id.as_str());
                if works && before == (active(), seen()) || !works && documents != behind_home() {
                    wrong.push(format!("{focus:?} {} {}", command.id, combo.binding()));
                }
            }
        }
    }
    assert_eq!(wrong, Vec::<String>::new());
}

/// The same keys in a second window, which is the one in front.
pub fn a_second_window_has_its_keys() {
    open(MANY_LAYERS);
    allow_headless_windows(true);
    let label = windows::open_window().expect("a window");
    let second = windows::get(&label).expect("the second window");
    assert!(second.shell.borrow_mut().dispatch("new"));
    second.window.global::<MenuModel>().set_native_menu(true);
    windows::focused(&label);
    settle();
    let first = windows::get("main").expect("the first window");
    let tool_of = |window: &windows::EditorWindow| {
        let app = window.workspace.borrow().active_app().expect("a document");
        app.borrow().editor.view.active_tool
    };
    for (key, wanted) in [('r', "RECTANGLE"), ('o', "ELLIPSE"), ('v', "SELECT")] {
        plain(key);
        assert_eq!(tool_of(&second), wanted);
        assert_eq!(tool_of(&first), "SELECT");
    }
    press('/', SHIFT);
    assert!(second.window.global::<SH>().get_shortcuts_open());
    assert!(!first.window.global::<SH>().get_shortcuts_open());
    escape();
    press('k', COMMAND);
    assert!(second.window.get_palette_open());
    assert!(!first.window.get_palette_open());
    escape();
    press('r', SHIFT);
    press('n', COMMAND);
    assert_eq!(
        second.workspace.borrow().document_tabs().len(),
        2,
        "⌘N in its own window"
    );
    assert_eq!(first.workspace.borrow().document_tabs().len(), 1);
    allow_headless_windows(false);
}
