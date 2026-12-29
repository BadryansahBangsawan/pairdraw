//! The keyboard in front of the shortcuts: what a key press does before the toolkit sees it (the
//! focus comes home, ⌘K and `?` run anywhere, a letter held with Option gets its key back), the
//! eyedropper key, and the shortcut sheet's list, built from the menu and the registry.

use crate::shell::language::tr;
use std::cell::RefCell;

use core_editor::e5::eyedropper::Target;
use i_slint_core::window::WindowInner;
use slint::platform::{Key, WindowEvent};
use slint::winit_030::winit;
use slint::{ComponentHandle as _, SharedString};
use ui_commands::{
    KeyCombo, KeyMap, SheetMenuEntry, ShortcutAction, ShortcutPlatform, ShortcutSheetEntry,
    ShortcutSheetSection, editor_command_metadata, menu_shortcut_entries, shortcut_definitions,
    shortcut_sheet_sections, shown_shortcut,
};
use winit::keyboard::{KeyCode, PhysicalKey};

use super::{
    Labels, Shell, ToastTone, canvas, commands, key_platform, keymap, shortcut_command,
    shortcut_platform, text_or, toolbar,
};
use crate::{App, MainWindow};

/// The keyboard of one window.
#[derive(Default)]
pub struct KeysState {
    /// The modifiers down now, from the window system.
    held: Held,
    /// The eyedropper key waits for a press on the canvas.
    eyedropper: bool,
}

/// The modifiers held with a key, by their macOS names; `command` is Ctrl elsewhere.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Held {
    pub command: bool,
    pub option: bool,
    pub shift: bool,
    pub control: bool,
}

impl Held {
    pub fn from_winit(state: winit::keyboard::ModifiersState) -> Self {
        let (command, control) = if cfg!(target_os = "macos") {
            (state.super_key(), state.control_key())
        } else {
            (state.control_key(), state.super_key())
        };
        Self {
            command,
            option: state.alt_key(),
            shift: state.shift_key(),
            control,
        }
    }
}

/// A key as the window system reports it: what it types, and which key it is.
#[derive(Clone, Debug)]
pub struct KeyInput {
    /// `None` for a dead key, which types nothing yet (⌥U on macOS).
    pub types: Option<String>,
    /// What the layout gives the key without a modifier, where the system says it.
    pub alone: Option<String>,
    pub physical: PhysicalKey,
    pub pressed: bool,
    pub repeat: bool,
}

impl KeyInput {
    pub fn from_winit(event: &winit::event::KeyEvent) -> Self {
        use winit::keyboard::{Key, NativeKeyCode};
        use winit::platform::modifier_supplement::KeyEventExtModifierSupplement as _;
        let character = |key: &Key| match key {
            Key::Character(text) => Some(text.to_string()),
            _ => None,
        };
        Self {
            types: character(&event.logical_key),
            alone: character(&event.key_without_modifiers()),
            // An arrow or Escape that a layout puts on a letter is not that letter.
            physical: if matches!(event.logical_key, Key::Named(_)) {
                PhysicalKey::Unidentified(NativeKeyCode::Unidentified)
            } else {
                event.physical_key
            },
            pressed: event.state == winit::event::ElementState::Pressed,
            repeat: event.repeat,
        }
    }
}

/// The character a key types alone on the US layout, the reference of the shortcut tokens.
fn key_character(key: PhysicalKey) -> Option<char> {
    let PhysicalKey::Code(code) = key else {
        return None;
    };
    Some(match code {
        KeyCode::KeyA => 'a',
        KeyCode::KeyB => 'b',
        KeyCode::KeyC => 'c',
        KeyCode::KeyD => 'd',
        KeyCode::KeyE => 'e',
        KeyCode::KeyF => 'f',
        KeyCode::KeyG => 'g',
        KeyCode::KeyH => 'h',
        KeyCode::KeyI => 'i',
        KeyCode::KeyJ => 'j',
        KeyCode::KeyK => 'k',
        KeyCode::KeyL => 'l',
        KeyCode::KeyM => 'm',
        KeyCode::KeyN => 'n',
        KeyCode::KeyO => 'o',
        KeyCode::KeyP => 'p',
        KeyCode::KeyQ => 'q',
        KeyCode::KeyR => 'r',
        KeyCode::KeyS => 's',
        KeyCode::KeyT => 't',
        KeyCode::KeyU => 'u',
        KeyCode::KeyV => 'v',
        KeyCode::KeyW => 'w',
        KeyCode::KeyX => 'x',
        KeyCode::KeyY => 'y',
        KeyCode::KeyZ => 'z',
        KeyCode::Backslash => '\\',
        _ => return None,
    })
}

/// [`key_character`] for the keys with digits and punctuation.
fn mark_character(key: PhysicalKey) -> Option<char> {
    let PhysicalKey::Code(code) = key else {
        return None;
    };
    Some(match code {
        KeyCode::Digit0 => '0',
        KeyCode::Digit1 => '1',
        KeyCode::Digit2 => '2',
        KeyCode::Digit3 => '3',
        KeyCode::Digit4 => '4',
        KeyCode::Digit5 => '5',
        KeyCode::Digit6 => '6',
        KeyCode::Digit7 => '7',
        KeyCode::Digit8 => '8',
        KeyCode::Digit9 => '9',
        KeyCode::Minus => '-',
        KeyCode::Equal => '=',
        KeyCode::BracketLeft => '[',
        KeyCode::BracketRight => ']',
        KeyCode::Semicolon => ';',
        KeyCode::Quote => '\'',
        KeyCode::Comma => ',',
        KeyCode::Period => '.',
        KeyCode::Slash => '/',
        KeyCode::Backquote => '`',
        _ => return None,
    })
}

/// The character `key` has with Shift on the US layout.
fn with_shift(key: char) -> char {
    const PLAIN: &str = "1234567890-=[]\\;',./`";
    const SHIFT: &str = "!@#$%^&*()_+{}|:\"<>?~";
    PLAIN
        .chars()
        .position(|plain| plain == key)
        .and_then(|at| SHIFT.chars().nth(at))
        .unwrap_or_else(|| key.to_ascii_uppercase())
}

/// The character the shortcuts and the menu know `key` by, where that is not the one it types: Option makes an å
/// of A and a ¡ of 1 on macOS, and other layouts have a ü where the US layout, which the shortcuts are written
/// in, has [. A letter goes by what is printed on the key, a digit and a mark by its place (`event.code`), except
/// a sign people press for what it says, such as the - of a German keyboard.
pub fn own_character(key: &KeyInput, held: Held) -> Option<char> {
    let one = |text: &Option<String>| {
        let mut chars = text.as_deref()?.chars();
        chars.next().filter(|_| chars.next().is_none())
    };
    let types = one(&key.types);
    if types.is_some_and(|ch| ch.is_ascii_alphabetic()) {
        return None;
    }
    let command = held.command || held.control;
    // Zoom in is ⌘= in the menu, and ⌘+ to everyone.
    let zooms = |ch: char| ch == '+' && command && !held.option;
    if types.is_some_and(zooms) {
        return Some('=');
    }
    let shown = |ch: char| if held.shift { with_shift(ch) } else { ch };
    if let Some(letter) = one(&key.alone).filter(char::is_ascii_alphabetic) {
        return Some(shown(letter.to_ascii_lowercase()));
    }
    let place = key_character(key.physical).or_else(|| mark_character(key.physical))?;
    let own = Some(shown(place)).filter(|own| !zooms(*own)).unwrap_or('=');
    let keeps = types.is_some_and(|ch| match ch {
        '?' | '[' | ']' | '\\' => true,
        '-' => !held.shift && (command || !held.option && !place.is_ascii_digit()),
        _ if place.is_ascii_alphabetic() => ch.is_ascii() && !held.option,
        '=' | ',' | '/' | '\'' | '0'..='9' => command && !held.shift,
        _ => false,
    });
    (!keeps && types != Some(own)).then_some(own)
}

/// A key on its way to `window`; `true` when it is dealt with and must not go on. The window's
/// winit filter calls this for every key.
pub fn before_key(window: &MainWindow, shell: &RefCell<Shell>, key: &KeyInput) -> bool {
    if key.pressed {
        focus_home(window, shell);
    }
    let Ok((held, listening)) = shell
        .try_borrow()
        .map(|shell| (shell.keys.held, shell.keymap.listening()))
    else {
        return false;
    };
    let Held {
        command,
        option,
        shift,
        control,
    } = held;
    let keymap = keymap::current();
    let typing = window.get_typing();
    let letter = key
        .types
        .as_deref()
        .filter(|text| text.len() == 1 && text.as_bytes()[0].is_ascii_alphabetic())
        .and_then(|text| text.chars().next())
        .or_else(|| key_character(key.physical))
        .map(|ch| ch.to_ascii_lowercase());
    // `CommandPalette.vue` listens on the window, whatever has the focus.
    let palette = if keymap.changed("command-palette") {
        let own = letter.or_else(|| mark_character(key.physical));
        own.is_some_and(|own| {
            keymap.keys("command-palette").iter().any(|combo| {
                !combo.types()
                    && KeyCombo::parse(&own.to_string(), key_platform())
                        .is_some_and(|typed| typed.code == combo.code)
                    && held
                        == Held {
                            command: combo.command,
                            option: combo.option,
                            shift: combo.shift,
                            control: combo.control,
                        }
            })
        })
    } else {
        command && !option && !shift && !control && letter == Some('k')
    };
    if key.pressed && palette && !listening {
        if let Ok(mut shell) = shell.try_borrow_mut()
            && !shell.palette_is_open()
        {
            shell.open_palette();
        }
        return true;
    }
    if key.pressed && command && !option && !shift && !control && !listening {
        match letter {
            // The field's own redo is ⇧⌘Z, except on Windows; the text editor takes ⌘Y as well.
            Some('y') if typing && cfg!(not(windows)) => {
                let press = |text: SharedString| WindowEvent::KeyPressed { text };
                let release = |text: SharedString| WindowEvent::KeyReleased { text };
                for event in [
                    press(Key::Shift.into()),
                    press("Z".into()),
                    release("Z".into()),
                    release(Key::Shift.into()),
                ] {
                    window.window().dispatch_event(event);
                }
                return true;
            }
            _ => {}
        }
    }
    // There it is Ctrl+Y, and the text editor takes Ctrl+Shift+Z as well.
    if cfg!(windows)
        && key.pressed
        && typing
        && !listening
        && command
        && shift
        && !option
        && !control
        && letter == Some('z')
    {
        for event in [
            WindowEvent::KeyReleased {
                text: Key::Shift.into(),
            },
            WindowEvent::KeyPressed { text: "y".into() },
            WindowEvent::KeyReleased { text: "y".into() },
            WindowEvent::KeyPressed {
                text: Key::Shift.into(),
            },
        ] {
            window.window().dispatch_event(event);
        }
        return true;
    }
    if key.pressed
        && key.types.as_deref() == Some("?")
        && !command
        && !option
        && !control
        && !typing
        && !window.get_keys_held()
        && !keymap.changed("keyboard-shortcuts")
    {
        if let Ok(mut shell) = shell.try_borrow_mut() {
            shell.sh_shortcuts_toggle();
        }
        return true;
    }
    // The shortcuts match the key itself (`shortcutEvent` reads `event.code`), so it goes on as the character it is
    // known by. A field keeps what is typed, and Ctrl+Alt is AltGr there except on macOS.
    let mac = cfg!(target_os = "macos");
    let shortcut = if typing {
        (command || control) && (mac || !option) || option && listening
    } else {
        true
    };
    if shortcut && let Some(own) = own_character(key, held) {
        let text = SharedString::from(own.to_string().as_str());
        send_event(
            window,
            if !key.pressed {
                WindowEvent::KeyReleased { text }
            } else if key.repeat {
                WindowEvent::KeyPressRepeated { text }
            } else {
                WindowEvent::KeyPressed { text }
            },
        );
        return true;
    }
    false
}

/// Sends the window an event as the window system would. On Windows a key also says what it types alone: without that
/// the toolkit takes Ctrl+Alt with a key that is no letter or digit for AltGr and drops both modifiers.
pub fn send_event(window: &MainWindow, event: WindowEvent) {
    #[cfg(windows)]
    {
        use i_slint_core::input::{InternalKeyEvent, KeyEventType};
        let (event_type, repeat, text) = match &event {
            WindowEvent::KeyPressed { text } => (KeyEventType::KeyPressed, false, text),
            WindowEvent::KeyPressRepeated { text } => (KeyEventType::KeyPressed, true, text),
            WindowEvent::KeyReleased { text } => (KeyEventType::KeyReleased, false, text),
            _ => return window.window().dispatch_event(event),
        };
        let mut key = InternalKeyEvent {
            event_type,
            text_without_modifiers: text.clone(),
            ..Default::default()
        };
        key.key_event.text = text.clone();
        key.key_event.repeat = repeat;
        window.window().dispatch_event(WindowEvent::internal(key));
    }
    #[cfg(not(windows))]
    window.window().dispatch_event(event);
}

/// The browser listens for keys on the window, so an element that goes away hands them back to
/// the page. Slint delivers no key once the focused item was removed or hidden: the canvas takes
/// the focus then, whatever closed.
pub fn focus_home(window: &MainWindow, shell: &RefCell<Shell>) {
    let focused = WindowInner::from_pub(window.window())
        .focus_item
        .borrow()
        .upgrade();
    if focused.is_none()
        && let Ok(shell) = shell.try_borrow()
    {
        shell.focus_canvas();
    }
}

impl Shell {
    /// Whether an open dialog, menu, list or picker holds the canvas's keys
    /// (`overlayHoldsKeys`), and whether it holds undo and redo too.
    pub(super) fn overlay_holds_keys(&self) -> (bool, bool) {
        self.window().map_or((false, false), |window| {
            (window.get_keys_held(), window.get_history_held())
        })
    }

    /// Escape on something open that has no Escape of its own, or never took the focus. The
    /// selection behind it stays.
    pub(super) fn escape_covering(&mut self) -> bool {
        if self.paint_escape() {
            return true;
        }
        if !self.overlay_holds_keys().0 {
            return false;
        }
        let Some(window) = self.window() else {
            return false;
        };
        let panels = window.global::<crate::Panels>();
        if window.global::<crate::AlertUi>().get_open() {
            self.dismiss_question();
        } else if window.global::<crate::StatesUi>().get_about() {
            self.close_about();
        } else if window.get_import_open() {
            self.answer_import_dialog(0);
        } else if window.get_flyout_open() {
            self.close_flyout();
        } else if panels.get_menu_open() {
            self.menu_close();
        } else if panels.get_html_popover_open() {
            self.close_html_export_popover();
        } else if window.global::<crate::Paint>().get_styles_open() {
            self.close_styles();
        }
        true
    }

    /// The modifiers changed. The menu bar can take a key before the window sees it, never these.
    pub fn follow_modifiers(&mut self, held: Held) {
        self.keys.held = held;
    }

    /// The menu's key (⇧A) is the auto layout switch of the shortcut registry (`toggleAutoLayout`): it
    /// also takes the layout off a frame that has one. The item itself only adds one.
    pub(super) fn menu_command<'a>(&self, id: &'a str) -> &'a str {
        if id == "selection.wrapInAutoLayout" && keymap::held_as_key(id, self.keys.held) {
            "toggle-auto-layout"
        } else {
            id
        }
    }

    /// I: the next press on the canvas gives its colour to the selection's fill, with Option to
    /// its stroke. Escape or another tool gives it up.
    pub(super) fn eyedropper_key(&mut self) -> bool {
        self.keys.eyedropper = true;
        if !self.picker_eyedropper_active() {
            self.toggle_eyedropper();
        }
        true
    }

    /// Escape, or another tool. Whether the key's eyedropper was waiting.
    pub(super) fn eyedropper_dropped(&mut self) -> bool {
        let waiting = std::mem::take(&mut self.keys.eyedropper);
        if waiting {
            self.picker_cancel_eyedropper();
        }
        waiting
    }

    /// A press while the eyedropper samples; `false` when a colour picker waits for the colour.
    pub(super) fn eyedropper_press(&mut self, x: f64, y: f64, stroke: bool) -> bool {
        if !std::mem::take(&mut self.keys.eyedropper) || self.panels_picker_target().is_some() {
            return false;
        }
        self.picker_cancel_eyedropper();
        let Some(color) = self.canvas_pixel(x, y) else {
            return true;
        };
        let target = if stroke { Target::Stroke } else { Target::Fill };
        let result = self.with_app(|app| {
            let App {
                document, editor, ..
            } = app;
            editor.apply_sampled_color(document.graph_mut(), &color, target)
        });
        if let Some(Err(error)) = result {
            self.toast(&error, ToastTone::Error);
        }
        self.after_panel_edit();
        true
    }

    // -- the shortcut sheet -------------------------------------------------------------------

    /// The sheet's sections (`ShortcutSheetHost.vue`): the tools, every menu item with a key, and
    /// the canvas keys no menu lists. What this app cannot run is left out, and another key of
    /// the same command stands beside the first.
    pub fn shortcut_sections(&self) -> Vec<ShortcutSheetSection> {
        let platform = shortcut_platform();
        let keymap = keymap::current();
        let mut sections = vec![section(
            "tools",
            text_or("commands", "shortcutSheetTools", "Tools"),
            tool_entries(&keymap, platform, self.document_kind()),
        )];
        for (index, group) in self.top_menus().iter().enumerate() {
            let entries: Vec<SheetMenuEntry> = group
                .items
                .iter()
                .map(|view| sheet_entry(&keymap, view))
                .collect();
            let entries = menu_shortcut_entries(&entries)
                .into_iter()
                .filter(|entry| {
                    // The key on the Export selection submenu is the PNG's.
                    entry.id == "export-selection"
                        || commands::is_supported(&entry.id) && !commands::is_dropped(&entry.id)
                })
                .collect();
            sections.push(section(
                &format!("menu-{index}"),
                group.label.clone(),
                entries,
            ));
        }
        sections.push(section(
            "canvas",
            text_or("commands", "shortcutSheetCanvas", "Canvas and selection"),
            with_own_keys(
                &keymap,
                canvas_entries(platform)
                    .into_iter()
                    .chain(self.keyed_context_commands(&keymap))
                    .collect(),
            ),
        ));
        add_other_keys(&mut sections, &keymap, platform);
        sections.push(section(
            "vector-edit",
            text_or("commands", "shortcutSheetVectorEdit", "Vector edit mode"),
            with_own_keys(&keymap, vector_entries(platform)),
        ));
        shortcut_sheet_sections(&sections)
    }
}

/// The entries with the keys the user gave; one left without goes.
fn with_own_keys(keymap: &KeyMap, entries: Vec<ShortcutSheetEntry>) -> Vec<ShortcutSheetEntry> {
    entries
        .into_iter()
        .filter_map(|entry| {
            if !keymap.changed(&entry.id) {
                return Some(entry);
            }
            Some(ShortcutSheetEntry {
                shortcut: keymap::all_keys(keymap, &entry.id)?,
                ..entry
            })
        })
        .collect()
}

fn section(id: &str, label: String, entries: Vec<ShortcutSheetEntry>) -> ShortcutSheetSection {
    ShortcutSheetSection {
        entries,
        id: id.to_owned(),
        label,
    }
}

fn entry(
    id: &str,
    label: String,
    token: &str,
    platform: ShortcutPlatform,
) -> Option<ShortcutSheetEntry> {
    Some(ShortcutSheetEntry {
        gesture: None,
        id: id.to_owned(),
        label,
        shortcut: shown_shortcut(Some(token), platform)?,
    })
}

fn sheet_entry(keymap: &KeyMap, view: &ui_commands::MenuEntryView) -> SheetMenuEntry {
    let own = view.menu_id.as_deref().filter(|id| keymap.changed(id));
    SheetMenuEntry {
        menu_id: view.menu_id.clone(),
        id: None,
        label: view.label.clone(),
        shortcut: match own {
            Some(id) => keymap::all_keys(keymap, id),
            None => view.shortcut.clone(),
        },
        separator: view.separator == Some(true),
        sub: view
            .sub
            .iter()
            .flatten()
            .map(|view| sheet_entry(keymap, view))
            .collect(),
    }
}

/// The tools with a key, in toolbar order, and the hand held with Space.
fn tool_entries(
    keymap: &KeyMap,
    platform: ShortcutPlatform,
    kind: &str,
) -> Vec<ShortcutSheetEntry> {
    let facts = ui_commands::profile_facts(kind, "design");
    let keyed = |tool: &str| {
        let id = format!("tool-{tool}");
        if keymap.changed(&id) {
            return keymap::all_keys(keymap, &id).filter(|_| keymap.has_tool(&id, kind));
        }
        let keys: Vec<String> = facts
            .tool_keys
            .iter()
            .filter(|(_, name)| *name == tool)
            .filter_map(|(code, _)| shown_shortcut(Some(key_token(code).as_str()), platform))
            .collect();
        (!keys.is_empty()).then(|| keys.join(", "))
    };
    let tools = toolbar::tools_in_order().chain(["EYEDROPPER"]);
    let mut entries: Vec<ShortcutSheetEntry> = tools
        .filter_map(|tool| {
            Some(ShortcutSheetEntry {
                gesture: None,
                id: format!("tool-{tool}"),
                label: if tool == "EYEDROPPER" {
                    text_or("tools", "eyedropper", "Eyedropper")
                } else {
                    canvas::tool_label(tool).to_owned()
                },
                shortcut: keyed(tool)?,
            })
        })
        .collect();
    entries.extend(entry(
        "pan-while-held",
        text_or("commands", "panWhileHeld", "Pan while held"),
        "Space",
        platform,
    ));
    entries
}

/// `canvasEntries`, with Escape, which the web app's sheet leaves out.
fn canvas_entries(platform: ShortcutPlatform) -> Vec<ShortcutSheetEntry> {
    let command = |id: &str| {
        let token = editor_command_metadata(id)?.shortcut?;
        entry(
            id,
            ui_commands::MenuLabels::command(&Labels, id),
            token,
            platform,
        )
    };
    let said = |id: &str, namespace: &str, key: &str, english: &str, token: &str| {
        entry(id, text_or(namespace, key, english), token, platform)
    };
    [
        command("selection.selectChildren"),
        command("selection.selectParent"),
        command("selection.selectNextSibling"),
        command("selection.selectPreviousSibling"),
        entry(
            "escape",
            tr("files", "clearDocumentSelection", "Clear selection").to_owned(),
            "Esc",
            platform,
        ),
        command("selection.setOpacity"),
        said(
            "nudge",
            "commands",
            "nudgeSelection",
            "Nudge selection",
            "←→↑↓",
        ),
        said(
            "nudge-further",
            "commands",
            "nudgeSelectionFurther",
            "Nudge selection further",
            "SHIFT+←→↑↓",
        ),
        said(
            "copy-as-png",
            "menu",
            "copyAsPNG",
            "Copy as PNG",
            "MOD+SHIFT+C",
        ),
        said(
            "copy-properties",
            "menu",
            "copyProperties",
            "Copy properties",
            "MOD+ALT+C",
        ),
        said(
            "paste-properties",
            "menu",
            "pasteProperties",
            "Paste properties",
            "MOD+ALT+V",
        ),
        said(
            "command-palette",
            "commands",
            "paletteAriaLabel",
            "Command palette",
            "MOD+K",
        ),
        said(
            "keyboard-shortcuts",
            "commands",
            "shortcutSheet",
            "Keyboard shortcuts",
            ui_commands::SHORTCUT_SHEET_SHORTCUT,
        ),
    ]
    .into_iter()
    .flatten()
    .collect()
}

/// `vectorEditEntries`: the keys of path editing (`node-edit.ts`).
fn vector_entries(platform: ShortcutPlatform) -> Vec<ShortcutSheetEntry> {
    [
        ("vector-cut-tool", "vectorCutTool", "Cut tool", "X"),
        (
            "vector-join",
            "vectorJoinEndpoints",
            "Join end points",
            "MOD+J",
        ),
        ("vector-nudge", "vectorNudgePoints", "Nudge points", "←→↑↓"),
        (
            "vector-nudge-further",
            "vectorNudgePointsFurther",
            "Nudge points further",
            "SHIFT+←→↑↓",
        ),
    ]
    .into_iter()
    .filter_map(|(id, key, english, token)| {
        entry(id, text_or("commands", key, english), token, platform)
    })
    .collect()
}

/// A registry key (`$mod+Shift+KeyE`) in the notation of the shortcut tokens (`MOD+SHIFT+E`).
fn key_token(keys: &str) -> String {
    let named = |part: &str| match part {
        "$mod" | "Meta" => "MOD".to_owned(),
        "Control" => "CTRL".to_owned(),
        "Shift" | "Alt" => part.to_uppercase(),
        "Enter" => "↩".to_owned(),
        "Tab" => "⇥".to_owned(),
        "Escape" => "Esc".to_owned(),
        "PageUp" => "⇞".to_owned(),
        "PageDown" => "⇟".to_owned(),
        "Backspace" => "⌫".to_owned(),
        "Delete" => "⌦".to_owned(),
        "Minus" => "-".to_owned(),
        "Equal" => "=".to_owned(),
        "Quote" => "'".to_owned(),
        "Backslash" => "\\".to_owned(),
        "BracketLeft" => "[".to_owned(),
        "BracketRight" => "]".to_owned(),
        _ => part
            .strip_prefix("Key")
            .or_else(|| part.strip_prefix("Digit"))
            .unwrap_or(part)
            .to_owned(),
    };
    keys.split('+').map(named).collect::<Vec<_>>().join("+")
}

/// Puts the registry's other keys of a listed command beside its first (`⌘-, -`).
fn add_other_keys(
    sections: &mut [ShortcutSheetSection],
    keymap: &KeyMap,
    platform: ShortcutPlatform,
) {
    for def in shortcut_definitions() {
        let id = match def.action {
            ShortcutAction::SmartDelete(_) => "selection.delete",
            // The sheet names the row of digits once, and Tab, Enter and Escape by hand.
            ShortcutAction::Action(_)
            | ShortcutAction::OpacityDigit(_)
            | ShortcutAction::SelectNextSibling
            | ShortcutAction::SelectPreviousSibling => continue,
            ref action => match shortcut_command(action) {
                Some(id) => id,
                None => continue,
            },
        };
        let row = sections
            .iter_mut()
            .flat_map(|section| &mut section.entries)
            .find(|entry| entry.id == id);
        let Some(row) = row.filter(|_| !keymap.changed(id)) else {
            continue;
        };
        for key in def.keys_for(key_platform()) {
            // ⇧⌘= is the ⌘+ that ⌘= stands for, and ? needs Shift on most layouts.
            if matches!(key, "$mod+Shift+Equal" | "Shift+?") {
                continue;
            }
            let Some(shown) = shown_shortcut(Some(key_token(key).as_str()), platform) else {
                continue;
            };
            let listed = row.shortcut.replace('↵', "↩");
            if !listed.split(", ").any(|listed| listed == shown) {
                row.shortcut = format!("{}, {shown}", row.shortcut);
            }
        }
    }
}
