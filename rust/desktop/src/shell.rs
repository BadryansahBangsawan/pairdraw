//! The app shell of slice U1 (`docs/specs/rust-native-ui.md`): the theme the window draws with,
//! the native menu's state, the keyboard path through the `ui-commands` registry, the command
//! palette and the toasts, all driving the editor through one command dispatcher.

use crate::shell::dialogs::Ask;
use crate::shell::file_dialog::Files as _;
use crate::shell::language::{native, tr};
use std::cell::RefCell;
use std::rc::{Rc, Weak};

use slint::{ComponentHandle as _, Model as _, ModelRc, SharedString, VecModel};
use ui_commands::{
    FiredShortcut, KeyCombo, KeyEvent, KeyPlatform, MenuBuild, MenuGroupView, MenuInputState,
    MenuLabels, ShortcutAction, ShortcutPlatform, ShortcutState, app_menu_schema, gives_up_its_key,
    menu_checked, menu_disabled, platform_shortcut, profile_facts, resolve_shortcuts_with,
};
use ui_theme::accent::{AccentPreference, AccentTheme, DEFAULT_ACCENT, resolve_accent_palette};
use ui_theme::messages::{MessageValue, message};
use ui_theme::theme::{AppTheme, ResolvedTheme};

use app_editor_extras::place::files::PLACE_IMAGE_EXTENSIONS;

use crate::clipboard::ClipboardAction;
use crate::command_labels::COMMAND_LABEL_KEYS;
use crate::fuzzy::{Record, fuzzy_search};
use crate::menu::{
    NATIVE_FEATURES, NativeEntry, NativeKind, accelerator_key_parts, native_entries,
};
use crate::workspace::Workspace;
use crate::{App, MainWindow, MenuModel, PaletteRow, Theme};

pub use pairdraw_desktop_ui::menu_checked::{menu_checked_at, set_menu_checked};

pub mod agents;
mod alert;
mod app_menu;
mod assets_panel;
mod boards;
pub(crate) mod calls;
mod canvas;
pub mod canvas_input;
mod code;
pub mod commands;
mod comment_blocks;
mod comments;
mod components;
pub mod context_menu;
mod contrast;
mod dates;
pub mod design_check;
pub mod dialogs;
mod dp;
mod dp2;
mod drafts;
mod export_card;
mod exports;
mod file_dialog;
mod fonts;
pub mod frame;
mod home;
mod home_dates;
mod home_files;
mod home_layout;
pub mod home_lists;
mod home_looks;
mod home_place;
mod icons;
pub mod keymap;
pub mod keys;
pub(crate) mod language;
mod layer_icons;
mod layer_tree;
mod memory;
mod num;
mod paint;
mod panels;
mod panes;
pub mod props;
pub mod prototype;
mod recovered;
mod reorder;
mod saving;
mod search;
mod selection_bar;
pub mod services;
mod session;
pub mod settings;
mod sh;
mod side_layout;
pub mod states;
pub mod takeover;
mod thumbnails;
pub mod toasts;
mod toolbar;
mod tools;
mod tour;
mod u4;
mod u6;
mod u7;
mod u8;
mod u9;
mod u9p2;
mod ui5;
pub mod update;
pub mod variables;
pub mod windows;
mod write_warnings;

pub use canvas::{WindowState, nudge_window_event};
pub(crate) use fonts::with_document_faces;
pub use num::tooltip_window_event;
pub use paint::GradientEdit;
pub use services::stop_mcp_server;
pub(crate) use settings::online_font_settings;
pub use sh::ShUiState;
pub use u4::comments_for_dump;
pub use u6::{ImportConflict, U6UiState};
pub use u7::U7UiState;
pub use u8::U8UiState;
pub use u9::U9UiState;

// ---------------------------------------------------------------------------------------------
// Strings

thread_local! {
    /// The interface language in effect (`pairdraw:locale`).
    static LOCALE: RefCell<String> = RefCell::new(app_documents::preferences::DEFAULT_LOCALE.to_owned());
}

/// Sets the language `text` reads.
pub fn set_locale(locale: &str) {
    LOCALE.with(|current| *current.borrow_mut() = locale.to_owned());
    language::read_texts(locale);
}

/// The language `text` reads.
fn locale() -> String {
    LOCALE.with(|current| current.borrow().clone())
}

/// `namespace.key` in the language in effect, else its English default (a `params()` message
/// keeps its `{name}` slots).
pub fn text(namespace: &str, key: &str) -> Option<String> {
    let locale = locale();
    if locale != "en"
        && let Some(translated) = ui_theme::messages::translation(&locale, namespace, key)
    {
        return match translated {
            ui_theme::messages::Translation::Text(value) => Some((*value).to_owned()),
            ui_theme::messages::Translation::Plural(forms) => {
                forms.first().map(|(_, value)| (*value).to_owned())
            }
        };
    }
    match message(namespace, key)? {
        MessageValue::Text(value) | MessageValue::Params(value) => Some((*value).to_owned()),
        MessageValue::Count(forms) => forms.first().map(|(_, value)| (*value).to_owned()),
    }
}

pub(crate) fn text_or(namespace: &str, key: &str, fallback: &str) -> String {
    text(namespace, key).unwrap_or_else(|| fallback.to_owned())
}

fn show_comments_label() -> String {
    text_or("native", "showComments", "Show comments")
}

/// `menu` and `commands` labels for the browser menu model the palette is built from.
struct Labels;

impl MenuLabels for Labels {
    fn group(&self, key: &str) -> String {
        text("menu", key).unwrap_or_else(|| {
            let mut chars = key.chars();
            chars
                .next()
                .map(|first| first.to_uppercase().collect::<String>() + chars.as_str())
                .unwrap_or_default()
        })
    }

    fn item(&self, key: &str) -> String {
        // `view-comments` shows or hides the pins, which "Comments" alone does not say.
        if key == "comments" {
            return show_comments_label();
        }
        text_or("menu", key, key)
    }

    fn command(&self, id: &str) -> String {
        // `selection.toggleMask` reads `useAsMask` until the selection is a mask.
        let key = if id == "selection.toggleMask" {
            Some("useAsMask")
        } else {
            COMMAND_LABEL_KEYS
                .iter()
                .find(|(candidate, _)| *candidate == id)
                .map(|(_, key)| *key)
        };
        key.and_then(|key| text("commands", key))
            .unwrap_or_else(|| id.to_owned())
    }
}

// ---------------------------------------------------------------------------------------------
// Theme

/// A CSS colour token value: `#rgb`, `#rrggbb`, `#rrggbbaa` or `rgb(r g b / a)`.
pub fn parse_css_color(value: &str) -> Option<slint::Color> {
    let value = value.trim();
    if let Some(hex) = value.strip_prefix('#') {
        let digits: Vec<u8> = hex
            .chars()
            .map(|ch| ch.to_digit(16).map(|digit| digit as u8))
            .collect::<Option<_>>()?;
        let pair = |i: usize| digits[i] * 16 + digits[i + 1];
        return match digits.len() {
            3 => Some(slint::Color::from_rgb_u8(
                digits[0] * 17,
                digits[1] * 17,
                digits[2] * 17,
            )),
            6 => Some(slint::Color::from_rgb_u8(pair(0), pair(2), pair(4))),
            8 => Some(slint::Color::from_argb_u8(
                pair(6),
                pair(0),
                pair(2),
                pair(4),
            )),
            _ => None,
        };
    }
    let inner = value
        .strip_prefix("rgb(")
        .or_else(|| value.strip_prefix("rgba("))?
        .strip_suffix(')')?;
    let (rgb, alpha) = match inner.split_once('/') {
        Some((rgb, alpha)) => (rgb, alpha.trim().parse::<f32>().ok()?),
        None => (inner, 1.0),
    };
    let channels: Vec<f32> = rgb
        .split(|ch: char| ch == ',' || ch.is_whitespace())
        .filter(|part| !part.is_empty())
        .map(|part| part.parse::<f32>().ok())
        .collect::<Option<_>>()?;
    if channels.len() != 3 {
        return None;
    }
    Some(slint::Color::from_argb_u8(
        (alpha * 255.0).round() as u8,
        channels[0].round() as u8,
        channels[1].round() as u8,
        channels[2].round() as u8,
    ))
}

fn resolved_accent_theme(theme: ResolvedTheme) -> AccentTheme {
    match theme {
        ResolvedTheme::Dark => AccentTheme::Dark,
        ResolvedTheme::Light => AccentTheme::Light,
    }
}

/// Tells the window's `Theme` global which theme and accent hold; the colours themselves are in
/// `ui/theme.slint`. The canvas selection and the rulers follow.
pub fn apply_theme(window: &MainWindow, theme: ResolvedTheme, accent: &AccentPreference) {
    let global = window.global::<Theme>();
    global.set_dark(theme == ResolvedTheme::Dark);
    let palette = resolve_accent_palette(accent, resolved_accent_theme(theme)).ok();
    global.set_brand_accent(*accent == DEFAULT_ACCENT || palette.is_none());
    if let Some(palette) = &palette {
        let token = |name: &str| -> slint::Color {
            palette
                .tokens
                .iter()
                .find(|(candidate, _)| *candidate == name)
                .and_then(|(_, value)| parse_css_color(value))
                .unwrap_or_default()
        };
        global.set_own_accent(token("--color-accent"));
        global.set_own_accent_soft(token("--color-panel-selected-muted"));
        global.set_own_accent_text(token("--color-primary"));
        global.set_own_on_accent(token("--color-on-accent"));
    }
    let scene_color = |c: slint::Color| scene_graph::types::Color {
        r: f64::from(c.red()) / 255.0,
        g: f64::from(c.green()) / 255.0,
        b: f64::from(c.blue()) / 255.0,
        a: f64::from(c.alpha()) / 255.0,
    };
    crate::render::set_selection_theme(pairdraw_renderer::SelectionTheme {
        color: scene_color(global.get_selection_on_light()),
        foreground: scene_color(global.get_selection_on_light_2()),
        look: Some(pairdraw_renderer::SelectionLook {
            accent: scene_color(global.get_accent()),
            on_dark: (
                scene_color(global.get_selection_on_dark()),
                scene_color(global.get_selection_on_dark_2()),
            ),
        }),
    });
    crate::render::set_ground(Some(crate::render::Ground {
        instead_of: core_editor::e3::PAGE_DEFAULT_BACKGROUNDS.get(interface_theme(theme)),
        color: scene_color(global.get_canvas()),
        dots: scene_color(global.get_canvas_dot()),
    }));
    crate::render::set_ruler_theme(Some(pairdraw_renderer::RulerTheme {
        background: scene_color(global.get_ruler_bg()),
        tick: scene_color(global.get_ruler_tick()),
        text: scene_color(global.get_ruler_text()),
    }));
}

// ---------------------------------------------------------------------------------------------
// Commands

/// The menu items and registry commands the native editor runs today. Every other kept item is
/// shown disabled until its slice lands (see the lane report).
pub const SUPPORTED_COMMANDS: &[&str] = &[
    "zoom-in",
    "zoom-out",
    "view.zoom100",
    "view.zoomFit",
    "view.zoomSelection",
    "view.zoomNextFrame",
    "view.zoomPreviousFrame",
    "edit.undo",
    "edit.redo",
    "selection.selectAll",
    "selection.selectInverse",
    "selection.selectParent",
    "selection.selectChildren",
    "selection.selectNextSibling",
    "selection.selectPreviousSibling",
    "selection.group",
    "selection.ungroup",
    "selection.frameSelection",
    "selection.toggleVisibility",
    "selection.toggleLock",
    "selection.wrapInAutoLayout",
    "toggle-auto-layout",
    "remove-auto-layout",
    "view.nextPage",
    "view.previousPage",
    "theme-light",
    "theme-dark",
    "theme-auto",
    "quit",
    "new",
    "new-tab",
    "open",
    "close",
    "next-tab",
    "previous-tab",
    "save",
    "save-as",
    "settings",
    "export-selection-png",
    "copy",
    "cut",
    "paste",
    "paste-to-replace",
    "copy-properties",
    "paste-properties",
    "copy-as-png",
    "place-image",
    "selection.createComponent",
    "selection.createInstance",
    "selection.detachInstance",
    "selection.createComponentSet",
    "selection.goToMainComponent",
    "selection.pushInstanceOverrides",
    "selection.resetInstanceOverrides",
    "selection.convertToFrame",
    "variables",
    "view-comments",
    "toggle-comments",
    "toggle-preview",
];

/// The commands about tabs and files: the shell runs them, with or without a document in front.
const WORKSPACE_COMMANDS: &[&str] = &[
    "new",
    "new-tab",
    "open",
    "close",
    "next-tab",
    "previous-tab",
    "save",
    "save-as",
    "settings",
    "export-selection-png",
    "copy",
    "cut",
    "paste",
    "paste-to-replace",
    "copy-properties",
    "paste-properties",
    "copy-as-png",
    "place-image",
    "variables",
    "view-comments",
    "toggle-comments",
    "toggle-preview",
];

/// The schema items with a native accelerator or palette entry that this build cannot run yet.
pub fn unsupported_menu_ids() -> Vec<String> {
    native_entries(shortcut_platform(), &NATIVE_FEATURES)
        .into_iter()
        .filter(|entry| matches!(entry.kind, NativeKind::Item | NativeKind::Checkbox))
        .filter(|entry| !commands::is_supported(&entry.id))
        .map(|entry| entry.id)
        .collect()
}

/// Whether the editor command `id` can run now (`EditorCommand.enabled`); with no document in
/// front only the app commands run.
fn command_enabled(app: Option<&App>, id: &str) -> bool {
    if !commands::is_supported(id) || WORKSPACE_COMMANDS.contains(&id) {
        return false;
    }
    if matches!(id, "theme-light" | "theme-dark" | "theme-auto" | "quit") {
        return true;
    }
    let Some(app) = app else {
        return false;
    };
    if let Some(enabled) = commands::app_enabled(Some(app), id) {
        return enabled;
    }
    match id {
        "view.zoomSelection"
        | "selection.selectParent"
        | "selection.selectChildren"
        | "selection.selectNextSibling"
        | "selection.selectPreviousSibling" => !app.editor.state.selected_ids.is_empty(),
        "edit.undo" => app.path_open() || app.editor.undo.can_undo(),
        "edit.redo" => app.path_open() || app.editor.undo.can_redo(),
        "toggle-auto-layout" | "remove-auto-layout" => !app.editor.state.selected_ids.is_empty(),
        other => u4::u4_command_enabled(app, other).unwrap_or(true),
    }
}

/// The commands that work on the document in front, which its file has to be read for.
fn needs_document(id: &str) -> bool {
    id.contains('.')
        || id.starts_with("export-")
        || matches!(
            id,
            "save"
                | "save-as"
                | "copy"
                | "cut"
                | "paste"
                | "paste-to-replace"
                | "copy-properties"
                | "paste-properties"
                | "copy-as-png"
                | "place-image"
                | "variables"
                | "view-comments"
                | "toggle-comments"
                | "toggle-preview"
                | "toggle-auto-layout"
                | "remove-auto-layout"
                | "replace-in-instance"
                | "text-add-link"
                | "insert-icon"
                | "find-layers"
                | "view-split-right"
                | "view-split-down"
        )
}

/// Runs an editor command or view action on `app`; `false` when it is not available.
fn run_on_app(app: &mut App, id: &str) -> bool {
    if !command_enabled(Some(app), id) {
        return false;
    }
    let _measurer = app.render.font_host().map(|host| host.install());
    match id {
        "edit.undo" | "edit.redo" if app.undo_path(id == "edit.redo") => {}
        "edit.undo" | "edit.redo" => {
            app.catch_up();
            let App {
                document, editor, ..
            } = app;
            if editor
                .undo_or_redo(document.graph_mut(), id == "edit.redo")
                .is_err()
            {
                return false;
            }
            app.follow_edit();
        }
        "selection.selectAll" => {
            let App {
                document, editor, ..
            } = app;
            editor.select_all(document.graph());
        }
        "selection.selectInverse" => {
            let App {
                document, editor, ..
            } = app;
            editor.select_inverse(document.graph());
        }
        "selection.selectParent"
        | "selection.selectChildren"
        | "selection.selectNextSibling"
        | "selection.selectPreviousSibling" => {
            let App {
                document, editor, ..
            } = app;
            let g = document.graph_mut();
            let done = match id {
                "selection.selectParent" => editor.select_parent(g),
                "selection.selectChildren" => editor.select_children(g),
                "selection.selectNextSibling" => editor.select_sibling(g, 1),
                _ => editor.select_sibling(g, -1),
            };
            if done.is_err() {
                return false;
            }
        }
        "selection.group" | "selection.frameSelection" | "selection.ungroup" => {
            let App {
                document, editor, ..
            } = app;
            let g = document.graph_mut();
            let done = match id {
                "selection.group" => editor
                    .wrap_selection(g, core_editor::ContainerType::Group)
                    .map(|_| ()),
                "selection.frameSelection" => editor
                    .wrap_selection(g, core_editor::ContainerType::Frame)
                    .map(|_| ()),
                _ => editor.ungroup_selected(g),
            };
            if done.is_err() {
                return false;
            }
        }
        "selection.toggleVisibility" | "selection.toggleLock" => {
            let App {
                document, editor, ..
            } = app;
            let g = document.graph_mut();
            let done = if id == "selection.toggleLock" {
                editor.toggle_lock(g)
            } else {
                editor.toggle_visibility(g)
            };
            if done.is_err() {
                return false;
            }
        }
        "selection.wrapInAutoLayout" => {
            let nodes: Vec<scene_graph::types::SceneNode> = {
                let graph = app.document.graph();
                app.editor
                    .state
                    .selected_ids
                    .iter()
                    .filter_map(|id| graph.node(id).cloned())
                    .collect()
            };
            let App {
                document, editor, ..
            } = app;
            if editor
                .wrap_in_auto_layout(document.graph_mut(), &nodes)
                .is_err()
            {
                return false;
            }
        }
        "toggle-auto-layout" => {
            if !panels::toggle_auto_layout(app) {
                return false;
            }
        }
        "remove-auto-layout" => {
            if !panels::remove_selection_auto_layout(app) {
                return false;
            }
        }
        "view.nextPage" | "view.previousPage" => {
            let step = if id == "view.nextPage" { 1 } else { -1 };
            if !Shell::adjacent_page(app, step) {
                return false;
            }
        }
        other => {
            if !u4::u4_run_on_app(app, other) {
                return false;
            }
        }
    }
    // An undo or redo may have put another page in front.
    app.follow_page();
    app.sync_view();
    app.dirty = true;
    true
}

// ---------------------------------------------------------------------------------------------
// Keys

/// The DOM `key` of a Slint key event's text.
fn dom_key(text: &str) -> String {
    let mut chars = text.chars();
    let (Some(ch), None) = (chars.next(), chars.next()) else {
        return text.to_owned();
    };
    let named = match ch {
        '\u{8}' => "Backspace",
        // Slint names Shift+Tab apart.
        '\t' | '\u{19}' => "Tab",
        '\n' | '\r' => "Enter",
        '\u{1b}' => "Escape",
        '\u{7f}' => "Delete",
        '\u{10}' | '\u{15}' => "Shift",
        '\u{11}' | '\u{16}' => "Control",
        '\u{12}' => "Alt",
        '\u{17}' | '\u{18}' => "Meta",
        '\u{F700}' => "ArrowUp",
        '\u{F701}' => "ArrowDown",
        '\u{F702}' => "ArrowLeft",
        '\u{F703}' => "ArrowRight",
        '\u{F729}' => "Home",
        '\u{F72B}' => "End",
        '\u{F72C}' => "PageUp",
        '\u{F72D}' => "PageDown",
        '\u{F704}'..='\u{F71B}' => {
            return format!("F{}", ch as u32 - 0xF704 + 1);
        }
        _ => return ch.to_string(),
    };
    named.to_owned()
}

/// The physical `code` the US layout (the TS key tokens' reference) gives `key`; Slint reports
/// only the typed text.
fn dom_code(key: &str) -> String {
    let mut chars = key.chars();
    let ch = match (chars.next(), chars.next()) {
        (Some(ch), None) => ch,
        _ => {
            return match key {
                "Enter" | "Tab" | "Escape" | "Backspace" | "Delete" | "Home" | "End" | "PageUp"
                | "PageDown" | "ArrowUp" | "ArrowDown" | "ArrowLeft" | "ArrowRight" => {
                    key.to_owned()
                }
                "Shift" => "ShiftLeft".to_owned(),
                "Control" => "ControlLeft".to_owned(),
                "Alt" => "AltLeft".to_owned(),
                "Meta" => "MetaLeft".to_owned(),
                other => other.to_owned(),
            };
        }
    };
    if ch.is_ascii_alphabetic() {
        return format!("Key{}", ch.to_ascii_uppercase());
    }
    if ch.is_ascii_digit() {
        return format!("Digit{ch}");
    }
    let code = match ch {
        ' ' => "Space",
        '!' => "Digit1",
        '@' => "Digit2",
        '#' => "Digit3",
        '$' => "Digit4",
        '%' => "Digit5",
        '^' => "Digit6",
        '&' => "Digit7",
        '*' => "Digit8",
        '(' => "Digit9",
        ')' => "Digit0",
        '-' | '_' => "Minus",
        '=' | '+' => "Equal",
        '[' | '{' => "BracketLeft",
        ']' | '}' => "BracketRight",
        '\\' | '|' => "Backslash",
        ';' | ':' => "Semicolon",
        '\'' | '"' => "Quote",
        ',' | '<' => "Comma",
        '.' | '>' => "Period",
        '/' | '?' => "Slash",
        '`' | '~' => "Backquote",
        _ => return String::new(),
    };
    code.to_owned()
}

/// A Slint key event as the DOM `KeyboardEvent` the registry reads. Slint names ⌘ `control`
/// and ⌃ `meta` on macOS; the DOM names ⌘ `metaKey` and ⌃ `ctrlKey`.
pub fn key_event(
    text: &str,
    control: bool,
    alt: bool,
    shift: bool,
    meta: bool,
    repeat: bool,
) -> KeyEvent {
    let key = dom_key(text);
    let (ctrl_key, meta_key) = if cfg!(target_os = "macos") {
        (meta, control)
    } else {
        (control, meta)
    };
    KeyEvent {
        code: dom_code(&key),
        key,
        meta_key,
        ctrl_key,
        alt_key: alt,
        // The keypad and other layouts have a + without Shift; the shortcuts write it ⇧=.
        shift_key: shift || text == "+",
        repeat,
    }
}

fn key_platform() -> KeyPlatform {
    if cfg!(target_os = "macos") {
        KeyPlatform::Mac
    } else {
        KeyPlatform::Other
    }
}

fn shortcut_platform() -> ShortcutPlatform {
    if cfg!(target_os = "macos") {
        ShortcutPlatform::Mac
    } else if cfg!(target_os = "windows") {
        ShortcutPlatform::Windows
    } else {
        ShortcutPlatform::Linux
    }
}

/// The command a fired registry shortcut runs here.
fn shortcut_command(action: &ShortcutAction) -> Option<&'static str> {
    match action {
        ShortcutAction::Command(id) => Some(id),
        ShortcutAction::Align { axis, edge } => Some(match (*axis, *edge) {
            ("horizontal", "min") => "arrange.align-left",
            ("horizontal", "center") => "arrange.align-center",
            ("horizontal", "max") => "arrange.align-right",
            ("vertical", "min") => "arrange.align-top",
            ("vertical", "center") => "arrange.align-middle",
            ("vertical", "max") => "arrange.align-bottom",
            _ => return None,
        }),
        ShortcutAction::ZoomIn => Some("zoom-in"),
        ShortcutAction::ZoomOut => Some("zoom-out"),
        ShortcutAction::CreateTab => Some("new"),
        ShortcutAction::OpenNewFileTab => Some("new-tab"),
        ShortcutAction::CloseActiveTab => Some("close"),
        ShortcutAction::SwitchAdjacentTab(step) if *step > 0 => Some("next-tab"),
        ShortcutAction::SwitchAdjacentTab(_) => Some("previous-tab"),
        ShortcutAction::OpenFileDialog => Some("open"),
        ShortcutAction::OpenSettings => Some("settings"),
        ShortcutAction::Save => Some("save"),
        ShortcutAction::SaveAs => Some("save-as"),
        ShortcutAction::SaveVersion => Some("save-version"),
        ShortcutAction::ExportSelectionPng => Some("export-selection-png"),
        ShortcutAction::CopyProperties => Some("copy-properties"),
        ShortcutAction::PasteProperties => Some("paste-properties"),
        ShortcutAction::PasteToReplace => Some("paste-to-replace"),
        ShortcutAction::PasteToReplaceInInstance => Some("replace-in-instance"),
        ShortcutAction::CopyAsPng => Some("copy-as-png"),
        ShortcutAction::RemoveAutoLayout => Some("remove-auto-layout"),
        ShortcutAction::FindLayers => Some("find-layers"),
        ShortcutAction::ToggleRulers => Some("view-rulers"),
        ShortcutAction::ToggleLayoutGrids => Some("view-layout-grids"),
        ShortcutAction::TogglePixelGrid => Some("view-pixel-grid"),
        ShortcutAction::TogglePixelGridSnap => Some("snap-pixel-grid"),
        ShortcutAction::ToggleMultiplayerCursors => None,
        ShortcutAction::ToggleComments => Some("view-comments"),
        ShortcutAction::ToggleUi => Some("toggle-ui"),
        ShortcutAction::TogglePreview => Some("toggle-preview"),
        ShortcutAction::ToggleAutoLayout => Some("toggle-auto-layout"),
        // Present went into Preview, which keeps its key.
        ShortcutAction::Present => Some("toggle-preview"),
        ShortcutAction::RenameSelection => Some("selection.rename"),
        ShortcutAction::PlaceImage => Some("place-image"),
        ShortcutAction::OpenShortcutSheet => Some("keyboard-shortcuts"),
        _ => None,
    }
}

// ---------------------------------------------------------------------------------------------
// Palette

const PALETTE_RESULT_LIMIT: usize = 12;
/// `label: pt-2 pb-1` around an 11px label on the body's 1.5 line height.
const PALETTE_LABEL_HEIGHT: f32 = 34.0;
/// `item: h-8`.
const PALETTE_ITEM_HEIGHT: f32 = 48.0;
/// `group: mb-1 last:mb-0`.
const PALETTE_GROUP_GAP: f32 = 4.0;

#[derive(Clone, Debug)]
pub struct PaletteItem {
    pub id: String,
    pub label: String,
    pub icon: Option<String>,
    pub keys: Vec<String>,
    pub description: Option<String>,
    pub keywords: Vec<String>,
    pub disabled: bool,
    pub children: Vec<PaletteItem>,
    /// Listed only once the user types (`searchOnly`).
    pub search_only: bool,
}

#[derive(Clone, Debug)]
pub struct PaletteGroup {
    pub label: String,
    pub items: Vec<PaletteItem>,
}

/// `shortcutKeys(shortcut)`: a shortcut token as the keys the palette prints.
fn shortcut_keys(token: &str, platform: ShortcutPlatform) -> Vec<String> {
    let mac = platform == ShortcutPlatform::Mac;
    token
        .split('+')
        .map(|key| {
            match key {
                "MOD" if mac => "⌘",
                "MOD" => "Ctrl",
                "SHIFT" if mac => "⇧",
                "SHIFT" => "Shift",
                "ALT" if mac => "⌥",
                "ALT" => "Alt",
                "CTRL" if mac => "⌃",
                "CTRL" => "Ctrl",
                "↩" | "↵" if mac => "Return",
                other => return keymap::in_words(other),
            }
            .to_owned()
        })
        .collect()
}

fn find_schema_entry(id: &str) -> Option<ui_commands::MenuEntry> {
    fn walk(entries: &[ui_commands::MenuEntry], id: &str) -> Option<ui_commands::MenuEntry> {
        for entry in entries {
            if entry.id.as_deref() == Some(id) {
                return Some(entry.clone());
            }
            if let Some(found) = walk(&entry.sub, id) {
                return Some(found);
            }
        }
        None
    }
    app_menu_schema()
        .iter()
        .find_map(|group| walk(&group.items, id))
}

/// `buildPaletteEntries(entry, fallbackIcon, shortcutKeys)`.
fn palette_entries(
    entry: &ui_commands::MenuEntryView,
    fallback_icon: Option<&str>,
    platform: ShortcutPlatform,
) -> Vec<PaletteItem> {
    if entry.separator == Some(true) {
        return Vec::new();
    }
    let children: Vec<PaletteItem> = entry
        .sub
        .iter()
        .flatten()
        .flat_map(|child| palette_entries(child, fallback_icon, platform))
        .collect();
    let Some(menu_id) = entry.menu_id.as_deref() else {
        return children;
    };
    let schema = find_schema_entry(menu_id);
    let palette = schema.as_ref().and_then(|entry| entry.palette.clone());
    let label = palette
        .as_ref()
        .and_then(|palette| palette.label.as_deref())
        .and_then(|key| text("menu", key))
        .unwrap_or_else(|| entry.label.clone());
    let icon = palette
        .as_ref()
        .and_then(|palette| palette.icon.clone())
        .or_else(|| fallback_icon.map(str::to_owned));
    let keymap = keymap::current();
    let token = if keymap.changed(menu_id) {
        keymap.keys(menu_id).first().map(KeyCombo::token)
    } else {
        schema
            .as_ref()
            .and_then(|entry| platform_shortcut(entry, platform))
    };
    let keys = token
        .map(|token| shortcut_keys(&token, platform))
        .unwrap_or_default();
    let item = PaletteItem {
        id: menu_id.to_owned(),
        label,
        icon,
        keys,
        description: palette
            .as_ref()
            .and_then(|palette| palette.description.clone()),
        keywords: palette
            .as_ref()
            .map(|palette| palette.keywords.clone())
            .unwrap_or_default(),
        disabled: entry.disabled == Some(true),
        children: children.clone(),
        search_only: false,
    };
    let mut out = vec![item];
    out.extend(children);
    out
}

/// Takes the entries of [`crate::menu::REMOVED`] out of a built menu, at every depth, and the key of an item that
/// another command keeps.
fn leave_out_removed(items: &mut Vec<ui_commands::MenuEntryView>) {
    items.retain(|item| !item.menu_id.as_deref().is_some_and(crate::menu::is_removed));
    for item in items {
        if item
            .menu_id
            .as_deref()
            .is_some_and(|id| gives_up_its_key(id, key_platform()))
        {
            item.shortcut = None;
        }
        if let Some(sub) = &mut item.sub {
            leave_out_removed(sub);
        }
    }
}

/// `commandGroups` of `useAppMenu`: the browser menu's groups as palette groups. The page group
/// (`usePagePaletteGroup`) arrives with the pages slice; image AI and plugins are dropped.
pub fn palette_groups(menus: &[MenuGroupView], platform: ShortcutPlatform) -> Vec<PaletteGroup> {
    let schema = app_menu_schema();
    menus
        .iter()
        .map(|group| {
            let icon = schema
                .iter()
                .find(|candidate| Labels.group(&candidate.label.to_lowercase()) == group.label)
                .and_then(|candidate| candidate.palette_icon.clone());
            PaletteGroup {
                label: group.label.clone(),
                items: group
                    .items
                    .iter()
                    .flat_map(|entry| palette_entries(entry, icon.as_deref(), platform))
                    .filter(|item| item.id != "selection.createComponentSet")
                    .collect(),
            }
        })
        .collect()
}

/// `filteredGroups` of `useCommandPalette`: the groups with the items the query keeps.
pub fn filter_palette(groups: &[PaletteGroup], query: &str, nested: bool) -> Vec<PaletteGroup> {
    let query = query.trim();
    let limit = if nested && query.is_empty() {
        usize::MAX
    } else {
        PALETTE_RESULT_LIMIT
    };
    let items: Vec<(usize, &PaletteItem)> = groups
        .iter()
        .enumerate()
        .flat_map(|(group, g)| g.items.iter().map(move |item| (group, item)))
        .collect();
    let kept: Vec<usize> = if query.is_empty() {
        (0..items.len())
            .filter(|&at| !items[at].1.search_only)
            .take(limit)
            .collect()
    } else {
        let records: Vec<Record<'_>> = items
            .iter()
            .map(|(_, item)| Record {
                fields: vec![
                    vec![item.label.as_str()],
                    item.description.as_deref().into_iter().collect(),
                    item.keywords.iter().map(String::as_str).collect(),
                ],
            })
            .collect();
        fuzzy_search(&records, query)
            .into_iter()
            .take(limit)
            .collect()
    };
    groups
        .iter()
        .enumerate()
        .map(|(index, group)| PaletteGroup {
            label: group.label.clone(),
            items: kept
                .iter()
                .filter(|&&at| items[at].0 == index)
                .map(|&at| items[at].1.clone())
                .collect(),
        })
        .filter(|group| !group.items.is_empty())
        .collect()
}

fn icon_image(name: &str) -> Option<slint::Image> {
    macro_rules! icons {
        ($($name:literal),*) => {
            match name {
                $($name => Some(include_bytes!(concat!("../ui/icons/", $name, ".svg")).as_slice()),)*
                _ => None,
            }
        };
    }
    let bytes = icons!(
        "download",
        "eye",
        "file",
        "files",
        "folder-input",
        "layers",
        "pencil",
        "type",
        "variables",
        "zoom-in",
        "zoom-out",
        "square-round-corner",
        "blend",
        "move-horizontal",
        "move-vertical",
        "rotate-cw",
        "between-vertical-start",
        "message-circle"
    )?;
    slint::Image::load_from_svg_data(bytes).ok()
}

// ---------------------------------------------------------------------------------------------
// Toasts

/// `ToastVariant`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToastTone {
    Default,
    /// Something is finished: a tick.
    Done,
    Warning,
    Error,
}

// ---------------------------------------------------------------------------------------------
// Shell

/// The browser menu's label of a native entry (`menu` namespace or the command's label).
fn translated_title(entry: &NativeEntry) -> Option<String> {
    if entry.kind == NativeKind::Group {
        // The catalog has no `menu.help`; the web app's word for it is under another part of the app.
        return match entry.label.as_str() {
            "Help" => text("cloudPortal", "help"),
            label => text("menu", &label.to_lowercase()),
        };
    }
    if entry.id == "view-comments" {
        return Some(show_comments_label());
    }
    if let Some(key) = ui_commands::translated_label_key(&entry.id) {
        return text("menu", key);
    }
    entry
        .command
        .as_deref()
        .map(|command| Labels.command(command))
        .or_else(|| {
            COMMAND_LABEL_KEYS
                .iter()
                .any(|(id, _)| *id == entry.id)
                .then(|| Labels.command(&entry.id))
        })
}

/// The shell state of one window.
pub struct Shell {
    pub workspace: Rc<RefCell<Workspace>>,
    window: slint::Weak<MainWindow>,
    redraw: Rc<dyn Fn()>,
    entries: Vec<NativeEntry>,
    pub theme_setting: AppTheme,
    pub accent: AccentPreference,
    palette_open: bool,
    /// The list holds the layers of one page alone (`find-layers`).
    palette_layers: bool,
    /// What was typed into the value of a row.
    palette_value: Option<String>,
    palette_groups: Vec<PaletteGroup>,
    palette_nav: Vec<PaletteGroup>,
    palette_rows: Vec<(bool, Option<PaletteItem>)>,
    palette_highlighted: i32,
    toasts: Vec<toasts::Toast>,
    next_toast: i32,
    self_ref: Weak<RefCell<Shell>>,
    /// This window's name in the app (`windows.rs`).
    window_label: String,
    /// The split views' headers and seams (`panes.rs`).
    panes_ui: panes::PanesUi,
    /// Home's search text (`query`).
    home_query: String,
    /// The recent entries Home shows, in order (their ids for the click callbacks).
    home_ids: Vec<String>,
    /// Why a recent file did not open (`openError`), shown above the list.
    home_open_error: String,
    home_lists: home_lists::HomeLists,
    home_places: home_place::HomePlaces,
    home_looks: RefCell<home_looks::Looks>,
    home_system_looks: home_files::SystemLooks,
    /// The file the open question would put in the Trash: its entry and its path.
    home_trash: Option<(String, String)>,
    /// What the open question of `alert.slint` is about.
    question: Option<alert::QuestionKind>,
    recovered: recovered::Recovered,
    /// The tab whose name is being typed.
    renaming_tab: Option<String>,
    toolbar_dragged: Option<toolbar::Dragged>,
    loading_screen: bool,
    /// Whether the window has drawn a picture.
    drawn: Rc<std::cell::Cell<bool>>,
    troubles: states::Troubles,
    session: session::Session,
    settings_open: bool,
    settings: settings::SettingsState,
    /// The tab whose close waits on the unsaved-changes prompt.
    pending_close: Option<String>,
    /// Picks files for Open and Save As; tests replace it.
    pub file_picker: Box<dyn FilePicker>,
    /// The tool each toolbar flyout shows when none of its tools is active (`flyoutSelections`),
    /// by the flyout's first tool.
    flyout_selected: Vec<(&'static str, &'static str)>,
    /// The flyout whose menu is open, by its first tool.
    flyout_group: Option<String>,
    /// Counts nudges, so only the last one's timer commits the run.
    nudge_generation: u64,
    /// Spring-loaded `Z` zoom tool state (`src/app/shell/keyboard/zoom-tool.ts`).
    zoom_spring: canvas::ZoomKeySpring,
    /// Whether a viewport tween frame timer is already scheduled (no idle polling).
    tween_scheduled: bool,
    /// Where the pointer moved to last, and whether what is under it now will be looked up later.
    pointer_at: Option<(f32, f32, crate::Modifiers)>,
    look_waits: bool,
    /// Whether Alt/Option is held (switches `ZOOM` cursor to zoom-out).
    alt_held: bool,
    keys: keys::KeysState,
    /// The keys this window shows, and its Shortcuts page (`keymap.rs`).
    keymap: keymap::KeymapUi,
    /// The left sidebar's own state (`panels.rs`).
    panels: RefCell<panels::PanelState>,
    /// The number field being edited or scrubbed (`shell/num.rs`).
    num: Option<num::Active>,
    /// Command state outside a document (`shell/commands.rs`).
    pub commands: RefCell<commands::CommandsState>,
    /// U5 desktop services UI state (disk change, recovery, quit review, Storage, MCP).
    pub services_ui: services::DesktopServicesUi,
    /// U4 components, variables, prototype, comments, design memory, and design check state.
    pub u4: RefCell<u4::U4UiState>,
    comments: RefCell<comments::CommentsState>,
    /// The Variables dialog, the variable picker and the mode menu.
    pub vars: RefCell<variables::VarsState>,
    pub bound: variables::BoundFields,
    /// U6 export, clipboard, import prompt, and static Code panel UI state.
    pub u6: u6::U6UiState,
    /// The "..." button of the properties: its left, top and width.
    props_button: (f32, f32, f32),
    export_card: export_card::ExportCard,
    /// U7 built-in browser window hub and UI state.
    pub browser: Rc<crate::browser::BrowserHub>,
    pub u7: RefCell<u7::U7UiState>,
    /// U8 image AI, stock photo, vectorize, and context menu state + HTTP source seam.
    pub u8: RefCell<u8::U8UiState>,
    pub media_http: std::sync::Arc<dyn pairdraw_mcp_host::HttpClientSource>,
    /// The open paint picker and the shared style editors (`shell/paint`).
    paint: RefCell<paint::PaintState>,
    /// Lane SH cross-screen parity state (zoom pill, shortcut sheet, fonts/diagnostics settings).
    pub sh: RefCell<sh::ShUiState>,
    /// U9 Assets panel and component libraries state.
    pub u9: RefCell<u9::U9UiState>,
    /// U9 part 3: the layer type menu and the component-to-frame question.
    u9p2: RefCell<u9p2::U9P2State>,
    ui5: RefCell<ui5::Ui5State>,
    context_menu: RefCell<context_menu::ContextMenuState>,
    /// The icon picker and the Icon section.
    pub(crate) icons: RefCell<icons::IconUiState>,
    /// The font list, the banner of missing fonts and Replace fonts.
    fonts: RefCell<fonts::FontsUiState>,
    /// The shape picker of the board sections.
    boards: RefCell<boards::BoardsUiState>,
    memory: RefCell<memory::MemoryUiState>,
    design_check: RefCell<design_check::DesignCheckUiState>,
    /// What the agents' parts of this window show.
    agents: RefCell<agents::AgentsState>,
    /// The coloured code of the Code panel.
    code: RefCell<code::CodeView>,
    /// Takes the check off the button that copied the JSX reference.
    reference_timer: slint::Timer,
    /// The open tours, which follow the app's theme.
    tours: Vec<tour::Tour>,
    /// The design panel's Prototype section and play on the canvas (`shell/prototype.rs`).
    prototype: prototype::PrototypeUi,
    /// The Design panel's component controls (slice U14).
    components: RefCell<components::CompState>,
    thumbnails: RefCell<thumbnails::Thumbnails>,
}

/// The native open and save dialogs (`openFileDialog`, Save As).
pub trait FilePicker {
    /// Another of its kind to ask with while nothing of the app is borrowed, for one that opens dialogs of the system
    /// ([`dialogs`]); `None` for one that answers at once.
    fn dialog(&self) -> Option<Box<dyn FilePicker>> {
        None
    }
    /// Another of its kind that asks on a thread beside the window's, with a dialog of `window`; `None` for one that has
    /// to stay here.
    fn elsewhere(&self, _window: rfd::FileDialog) -> Option<Box<dyn FilePicker + Send>> {
        None
    }
    /// A `.fig`, `.jam` or `.pen` to open, or `None` when cancelled.
    fn pick_open(&mut self) -> Option<String>;
    /// An image to fill a layer with, or `None` when cancelled.
    fn pick_image(&mut self) -> Option<String> {
        self.pick_open()
    }
    /// Images and SVG to place; empty when cancelled.
    fn pick_images(&mut self) -> Vec<String> {
        self.pick_open().into_iter().collect()
    }
    /// Where to save `name`, or `None` when cancelled.
    fn pick_save(&mut self, name: &str) -> Option<String>;
    /// Where to save a document called `name`, in one of the formats the app writes. The dialog
    /// opens in `folder`, else in the folder used last.
    fn pick_save_document(
        &mut self,
        name: &str,
        _folder: Option<&std::path::Path>,
    ) -> Option<String> {
        self.pick_save(name)
    }
    /// A directory to select (e.g. MCP root directory), or `None` when cancelled.
    fn pick_folder(&mut self) -> Option<String> {
        None
    }
    /// Design token files to import; empty when cancelled.
    fn pick_token_files(&mut self) -> Vec<String> {
        Vec::new()
    }
    /// A stylesheet to link, or `None` when cancelled.
    fn pick_css(&mut self) -> Option<String> {
        None
    }
    /// Where to export `name`, a `label` file, or `None` when cancelled.
    fn pick_export(&mut self, _name: &str, _label: &str, _extension: &str) -> Option<String> {
        None
    }
}

/// No dialogs: the headless window (tests, flows, shots) answers every pick with Cancel.
pub struct NoFilePicker;

impl FilePicker for NoFilePicker {
    fn pick_open(&mut self) -> Option<String> {
        None
    }

    fn pick_save(&mut self, _name: &str) -> Option<String> {
        None
    }
}

/// Scripted file picker for tests and the Rust flow runner (`click saveAs`).
#[derive(Default)]
pub struct QueuedFilePicker {
    pub open_queue: std::collections::VecDeque<String>,
    pub images_queue: std::collections::VecDeque<Vec<String>>,
    pub save_queue: std::collections::VecDeque<String>,
    pub folder_queue: std::collections::VecDeque<String>,
    pub token_files_queue: std::collections::VecDeque<Vec<String>>,
    pub css_queue: std::collections::VecDeque<String>,
    pub export_queue: std::collections::VecDeque<String>,
}

impl FilePicker for QueuedFilePicker {
    fn pick_open(&mut self) -> Option<String> {
        self.open_queue.pop_front()
    }

    fn pick_images(&mut self) -> Vec<String> {
        self.images_queue
            .pop_front()
            .unwrap_or_else(|| self.open_queue.pop_front().into_iter().collect())
    }

    fn pick_save(&mut self, _name: &str) -> Option<String> {
        self.save_queue.pop_front()
    }

    fn pick_folder(&mut self) -> Option<String> {
        self.folder_queue.pop_front()
    }

    fn pick_token_files(&mut self) -> Vec<String> {
        self.token_files_queue.pop_front().unwrap_or_default()
    }

    fn pick_css(&mut self) -> Option<String> {
        self.css_queue.pop_front()
    }

    fn pick_export(&mut self, _name: &str, _label: &str, _extension: &str) -> Option<String> {
        self.export_queue.pop_front()
    }
}

/// The kind of file the save dialog offers for `name`: the panel replaces any other extension.
pub fn save_filter(name: &str) -> (String, String) {
    match std::path::Path::new(name)
        .extension()
        .and_then(|extension| extension.to_str())
    {
        Some(extension) if !extension.eq_ignore_ascii_case("fig") => {
            (extension.to_uppercase(), extension.to_owned())
        }
        _ => (native("figmaDesign").to_owned(), "fig".to_owned()),
    }
}

/// The system dialogs (`rfd`, the macOS `NSOpenPanel`/`NSSavePanel`), with what each starts from: the window it is of.
#[derive(Default)]
pub struct SystemFilePicker(rfd::FileDialog);

impl FilePicker for SystemFilePicker {
    fn dialog(&self) -> Option<Box<dyn FilePicker>> {
        Some(Box::new(SystemFilePicker::default()))
    }

    #[cfg(not(target_os = "macos"))]
    fn elsewhere(&self, window: rfd::FileDialog) -> Option<Box<dyn FilePicker + Send>> {
        Some(Box::new(SystemFilePicker(window)))
    }

    fn pick_open(&mut self) -> Option<String> {
        self.0
            .clone()
            .files(native("designFiles"), &crate::imported::OPENS)
            .pick_file()
            .map(|path| path.to_string_lossy().into_owned())
    }

    fn pick_image(&mut self) -> Option<String> {
        self.0
            .clone()
            .files(
                text_or("menu", "imageFiles", "Images"),
                &["png", "jpg", "jpeg", "webp"],
            )
            .pick_file()
            .map(|path| path.to_string_lossy().into_owned())
    }

    fn pick_images(&mut self) -> Vec<String> {
        self.0
            .clone()
            .files(
                text_or("menu", "imageFiles", "Images"),
                &PLACE_IMAGE_EXTENSIONS,
            )
            .pick_files()
            .unwrap_or_default()
            .iter()
            .map(|path| path.to_string_lossy().into_owned())
            .collect()
    }

    fn pick_save(&mut self, name: &str) -> Option<String> {
        let (label, extension) = save_filter(name);
        self.0
            .clone()
            .files(label, &[&extension])
            .set_file_name(name)
            .save_as(&[&extension])
            .map(|path| path.to_string_lossy().into_owned())
    }

    fn pick_save_document(
        &mut self,
        name: &str,
        folder: Option<&std::path::Path>,
    ) -> Option<String> {
        // `saveFilters(kind)`: a board is a `.jam`.
        let (label, extension) = if name.to_ascii_lowercase().ends_with(".jam") {
            ("FigJam board", "jam")
        } else {
            (native("figmaDesign"), "fig")
        };
        let dialog = match folder {
            Some(folder) => self.0.clone().set_directory(folder),
            None => self.0.clone(),
        };
        dialog
            .files(label, &[extension])
            .files(native("pencilFile"), &["pen"])
            .set_file_name(name)
            .save_as(&[extension, "pen"])
            .map(|path| path.to_string_lossy().into_owned())
    }

    fn pick_folder(&mut self) -> Option<String> {
        self.0
            .clone()
            .pick_folder()
            .map(|path| path.to_string_lossy().into_owned())
    }

    fn pick_token_files(&mut self) -> Vec<String> {
        self.0
            .clone()
            .files(native("designTokens"), &["json", "tokens", "zip"])
            .pick_files()
            .unwrap_or_default()
            .iter()
            .map(|path| path.to_string_lossy().into_owned())
            .collect()
    }

    fn pick_css(&mut self) -> Option<String> {
        self.0
            .clone()
            .files("CSS", &["css"])
            .pick_file()
            .map(|path| path.to_string_lossy().into_owned())
    }

    fn pick_export(&mut self, name: &str, label: &str, extension: &str) -> Option<String> {
        self.0
            .clone()
            .files(label, &[extension])
            .set_file_name(name)
            .save_as(&[extension])
            .map(|path| path.to_string_lossy().into_owned())
    }
}

impl Shell {
    fn window(&self) -> Option<MainWindow> {
        self.window.upgrade()
    }

    /// The editor of the tab in front, when it holds a document.
    pub fn app(&self) -> Option<Rc<RefCell<App>>> {
        self.workspace.borrow().active_app()
    }

    /// The theme in effect for the stored setting.
    pub fn resolved_theme(&self) -> ResolvedTheme {
        match self.window() {
            Some(window) => resolve_theme(self.theme_setting, &window),
            None => resolve_setting(self.theme_setting, true),
        }
    }

    /// `setTheme`: the setting is stored and applies at once; new documents take its colours.
    pub fn set_theme(&mut self, setting: AppTheme) {
        self.theme_setting = setting;
        let resolved = self.resolved_theme();
        {
            let mut workspace = self.workspace.borrow_mut();
            workspace.preferences.theme = setting.as_str().to_owned();
            workspace.theme = Some(interface_theme(resolved));
            workspace.store_preferences();
        }
        if let Some(window) = self.window() {
            apply_theme(&window, resolved, &self.accent);
        }
        self.follow_tour_theme(resolved);
        self.refresh_menu();
        if self.settings_open {
            self.refresh_settings();
        }
    }

    /// The theme another window chose.
    fn follow_theme(&mut self, setting: &str) {
        let Some(setting) = AppTheme::from_name(setting) else {
            return;
        };
        self.theme_setting = setting;
        let resolved = self.resolved_theme();
        {
            let mut workspace = self.workspace.borrow_mut();
            workspace.preferences.theme = setting.as_str().to_owned();
            workspace.theme = Some(interface_theme(resolved));
        }
        if let Some(window) = self.window() {
            apply_theme(&window, resolved, &self.accent);
        }
    }

    fn menu_state(&self) -> MenuInputState {
        let app = self.app();
        let app = app.as_ref().map(|app| app.borrow());
        let mut state = MenuInputState {
            has_writable_source: true,
            selected_count: app
                .as_ref()
                .map_or(0, |app| app.editor.state.selected_ids.len()),
            theme: self.theme_setting.as_str().to_owned(),
            ..MenuInputState::default()
        };
        commands::fill_menu_state(self, app.as_deref(), &mut state);
        state
    }

    /// Whether a tab or file command can run now.
    fn workspace_command_enabled(&self, id: &str) -> bool {
        let workspace = self.workspace.borrow();
        let front = workspace.registry.active_tab();
        match id {
            "new" | "new-tab" | "open" | "settings" => true,
            // A window holding Home alone closes; where windows cannot close, Home stays.
            "close" => windows::available() || front.is_some_and(|tab| !tab.is_home()),
            "save" | "save-as" => front.is_some_and(|tab| tab.is_document()),
            "export-selection-png"
            | "copy"
            | "cut"
            | "paste"
            | "paste-to-replace"
            | "copy-properties"
            | "paste-properties"
            | "copy-as-png"
            | "place-image"
            | "variables"
            | "view-comments"
            | "toggle-comments"
            | "toggle-preview" => front.is_some_and(|tab| tab.is_document()),
            "next-tab" | "previous-tab" => workspace.registry.tab_count() > 1,
            _ => false,
        }
    }

    /// Whether the command `id` (editor, view or app) can run now.
    pub fn can_run(&self, id: &str) -> bool {
        if needs_document(id) && self.waits_for_file() {
            return false;
        }
        if id == "selection.delete" && self.delete_has_a_part() {
            return true;
        }
        if let Some(enabled) = commands::shell_enabled(self, id) {
            return enabled;
        }
        if WORKSPACE_COMMANDS.contains(&id) {
            return self.workspace_command_enabled(id);
        }
        let app = self.app();
        let app = app.as_ref().map(|app| app.borrow());
        command_enabled(app.as_deref(), id)
    }

    /// Whether the native menu item `id` is enabled.
    fn item_enabled(&self, entry: &NativeEntry, state: &MenuInputState) -> bool {
        let id = entry.id.as_str();
        if id == "selection.delete" && self.delete_has_a_part() {
            return true;
        }
        self.can_run(id) && menu_disabled(id, state) != Some(true)
    }

    /// Writes the native menu's titles, shortcuts, enabled and check states (`MenuModel`).
    pub fn refresh_menu(&self) {
        let Some(window) = self.window() else { return };
        let state = self.menu_state();
        let model = window.global::<MenuModel>();
        let platform = shortcut_platform();
        // The titles follow the interface language; English keeps the native labels.
        let english = LOCALE.with(|current| current.borrow().as_str() == "en");
        let titles: Vec<SharedString> = self
            .entries
            .iter()
            .map(|entry| {
                let title = if english {
                    None
                } else {
                    translated_title(entry)
                };
                SharedString::from(title.unwrap_or_else(|| entry.label.clone()).as_str())
            })
            .collect();
        let runnable: Vec<bool> = self
            .entries
            .iter()
            .map(|entry| {
                matches!(entry.kind, NativeKind::Item | NativeKind::Checkbox)
                    && self.item_enabled(entry, &state)
            })
            .collect();
        let enabled: Vec<bool> = self
            .entries
            .iter()
            .zip(&runnable)
            .map(|(entry, runs)| match entry.kind {
                NativeKind::Item | NativeKind::Checkbox => *runs,
                NativeKind::Submenu => {
                    if entry.id == "open-recent" {
                        !self.workspace.borrow().recent_documents().is_empty()
                    } else {
                        menu_disabled(&entry.id, &state) != Some(true)
                            && entry.children.iter().any(|&child| runnable[child])
                    }
                }
                _ => true,
            })
            .collect();
        let keymap = keymap::current();
        let path_open =
            !keymap.is_default() && self.app().is_some_and(|app| app.borrow().path_open());
        let accelerator = |entry: &NativeEntry| {
            if keymap.is_default() {
                return entry.accelerator.clone();
            }
            let key = keymap.keys(&entry.id).first();
            // Path editing has its own use for the key. And the auto layout switch cannot tell a
            // key without modifiers from a click on the item, so the canvas takes that key.
            if key.is_some_and(|key| {
                path_open && keymap.path_takes(key)
                    || key.plain() && entry.id == "selection.wrapInAutoLayout"
            }) {
                return None;
            }
            if keymap.changed(&entry.id) {
                key.and_then(KeyCombo::accelerator)
            } else {
                entry.accelerator.clone()
            }
        };
        let typed_keys: Vec<bool> = self
            .entries
            .iter()
            .map(|entry| {
                keymap.changed(&entry.id)
                    && keymap.keys(&entry.id).first().is_some_and(KeyCombo::types)
            })
            .collect();
        let shortcuts: Vec<slint::Keys> = self
            .entries
            .iter()
            .map(|entry| {
                accelerator(entry)
                    .and_then(|accelerator| accelerator_key_parts(&accelerator, platform))
                    .and_then(|parts| {
                        slint::Keys::from_parts(parts.iter().map(String::as_str)).ok()
                    })
                    .unwrap_or_default()
            })
            .collect();
        // This runs at each move of the pointer over the canvas: a new list would build the menu bar anew.
        panels::sync_rows(model.get_titles(), titles, |m| model.set_titles(m));
        panels::sync_rows(model.get_enabled(), enabled, |m| model.set_enabled(m));
        panels::sync_rows(model.get_shortcuts(), shortcuts, |m| model.set_shortcuts(m));
        panels::sync_rows(model.get_typed_keys(), typed_keys, |m| {
            model.set_typed_keys(m)
        });
        for entry in self
            .entries
            .iter()
            .filter(|e| e.kind == NativeKind::Checkbox)
        {
            set_menu_checked(
                &model,
                entry.index,
                menu_checked(&entry.id, &state).unwrap_or(true),
            );
        }
        commands::sync_recent_menu(self, &model);
        self.refresh_panels(false);
    }

    /// Whether the document in front is still being read, behind the loading screen.
    fn waits_for_file(&self) -> bool {
        let workspace = self.workspace.borrow();
        workspace.is_loading(workspace.registry.active_tab_id())
    }

    /// Runs the command `id` (a menu item, a registry command or a palette item).
    pub fn dispatch(&mut self, id: &str) -> bool {
        if windows::is_parked(&self.window_label) {
            return self.run_without_window(id);
        }
        if needs_document(id) && self.waits_for_file() {
            return false;
        }
        self.end_nudges();
        if matches!(id, "edit.undo" | "edit.redo") {
            // The colours picked so far are one step, which undo then takes back whole.
            self.flush_icon_color();
        }
        // A command is for the open document, not for the copy that plays.
        if self.replays() && !agents::leaves_playback_alone(id) {
            self.stop_replay();
        }
        self.comp_settle();
        // Edit > Delete and its key: a picked guide or path point goes before any layer.
        if id == "selection.delete"
            && (self.delete_picked_guide("Backspace") || self.delete_path_part(false))
        {
            return true;
        }
        let ran = if let Some(ran) = self.run_context_command(id) {
            ran
        } else if let Some(ran) = commands::dispatch(self, id) {
            ran
        } else {
            match id {
                "theme-light" => {
                    self.set_theme(AppTheme::Light);
                    true
                }
                "theme-dark" => {
                    self.set_theme(AppTheme::Dark);
                    true
                }
                "theme-auto" => {
                    self.set_theme(AppTheme::Auto);
                    true
                }
                "quit" => {
                    self.quit_app();
                    true
                }
                _ if WORKSPACE_COMMANDS.contains(&id) => self.run_workspace_command(id),
                _ if self.run_image_ai_palette_item(id) => true,
                "selection.convertToFrame" => self.request_component_to_frame(),
                _ => {
                    let ran = self
                        .app()
                        .is_some_and(|app| run_on_app(&mut app.borrow_mut(), id));
                    if ran {
                        (self.redraw)();
                    }
                    ran
                }
            }
        };
        if ran {
            self.refresh_workspace();
        }
        ran
    }

    /// The tab and file commands (`File` menu, ⌘N, ⌘T, ⌘O, ⌘W, ⌃Tab, ⌘S, ⌘,).
    fn run_workspace_command(&mut self, id: &str) -> bool {
        if !self.workspace_command_enabled(id) {
            return false;
        }
        match id {
            "new" => self.new_design(),
            "open" => self.open_file_dialog(),
            "close" => self.close_active_tab_or_window(),
            "next-tab" | "previous-tab" => {
                let step = if id == "next-tab" { 1 } else { -1 };
                self.leave_document();
                self.workspace.borrow_mut().switch_adjacent(step);
                self.after_tab_change();
            }
            "save" => {
                let id = self.workspace.borrow().registry.active_tab_id().to_owned();
                self.save_tab(&id, false);
            }
            "save-as" => {
                let id = self.workspace.borrow().registry.active_tab_id().to_owned();
                self.save_tab(&id, true);
            }
            "settings" => self.open_settings(),
            "copy" => {
                self.run_clipboard(app_clipboard::ClipboardCommand::Copy, None);
            }
            "cut" => {
                self.run_clipboard(app_clipboard::ClipboardCommand::Cut, None);
            }
            "paste" => {
                self.run_clipboard(app_clipboard::ClipboardCommand::Paste, None);
            }
            "paste-to-replace" => {
                self.paste_to_replace();
            }
            "copy-properties" => {
                self.run_clipboard_action(ClipboardAction::CopyProperties);
            }
            "paste-properties" => {
                self.run_clipboard_action(ClipboardAction::PasteProperties);
            }
            "variables" => {
                self.open_variables_dialog();
            }
            "view-comments" | "toggle-comments" => {
                let is_comment = self
                    .app()
                    .is_some_and(|a| a.borrow().editor.view.active_tool == "COMMENT");
                self.set_tool(if is_comment { "SELECT" } else { "COMMENT" });
            }
            "toggle-preview" => {
                self.toggle_play();
            }
            "copy-as-png" => {
                self.run_clipboard_action(ClipboardAction::CopyAsPng);
            }
            "place-image" => {
                let Some(app) = self.app() else { return true };
                self.ask_dialog(Ask::Images, move |shell, picked| {
                    if !picked.is_empty() && shell.back_to(&app) {
                        shell.place_images(&picked);
                    }
                });
            }
            _ => return false,
        }
        true
    }

    /// A flow's `menu` step: the top menu and item titles (schema or translated, any case) of a
    /// native menu item, which then runs as if chosen.
    pub fn run_menu_path(&mut self, path: &[String]) -> Result<(), String> {
        if let Some(result) = commands::menu_path_special(self, path) {
            return result;
        }
        fn strip_shortcut(s: &str) -> &str {
            let trimmed = s.trim_end();
            if let Some((head, tail)) = trimmed.rsplit_once(' ')
                && tail.chars().any(|c| matches!(c, '⌥' | '⌘' | '⇧' | '⌃'))
            {
                head.trim_end()
            } else {
                trimmed
            }
        }
        let same = |a: &str, b: &str| {
            let a = a.trim_end_matches('…');
            let b = strip_shortcut(b).trim_end_matches('…');
            a.eq_ignore_ascii_case(b)
        };
        let mut level: Vec<usize> = self
            .entries
            .iter()
            .filter(|entry| entry.kind == NativeKind::Group)
            .map(|entry| entry.index)
            .collect();
        let mut found = None;
        for title in path {
            let entry = level
                .iter()
                .map(|&index| &self.entries[index])
                .find(|entry| {
                    same(&entry.label, title)
                        || translated_title(entry).is_some_and(|label| same(&label, title))
                })
                .ok_or_else(|| format!("menu step [{}]: no item {title:?}", path.join(", ")))?;
            level = entry.children.clone();
            found = Some(entry.index);
        }
        let index = found.ok_or_else(|| "menu step with an empty path".to_owned())?;
        let entry = self.entries[index].clone();
        if !matches!(entry.kind, NativeKind::Item | NativeKind::Checkbox) {
            return Err(format!("menu step [{}] names a submenu", path.join(", ")));
        }
        if self.dispatch(&entry.id) {
            Ok(())
        } else {
            Err(format!(
                "menu step [{}] ({}) is not available in rust/desktop yet",
                path.join(", "),
                entry.id
            ))
        }
    }

    /// A native menu item at `index` was chosen.
    pub fn menu_activated(&mut self, index: usize) {
        let Some(entry) = self.entries.get(index).cloned() else {
            return;
        };
        if entry.kind == NativeKind::Checkbox {
            // The item flipped its own check state; the app state decides it.
            self.refresh_menu();
        }
        self.dispatch(self.menu_command(&entry.id));
    }

    /// `state.documentKind` of the tab in front: "design" or "board".
    fn document_kind(&self) -> &'static str {
        self.app()
            .map_or("design", |app| app.borrow().editor.view.document_kind)
    }

    /// The registry's input state for a key on the canvas.
    fn shortcut_state(&self) -> ShortcutState {
        let view = if self.playing() { "play" } else { "design" };
        let facts = profile_facts(self.document_kind(), view);
        let typing = self
            .app()
            .is_some_and(|app| app.borrow().input.text.is_some());
        let (overlay_holds_keys, overlay_holds_keys_history) = self.overlay_holds_keys();
        ShortcutState {
            shortcuts_mode: facts.shortcuts,
            tool_keys: if facts.tool_keys.is_empty() {
                Vec::new()
            } else {
                keymap::current().tool_keys(self.document_kind())
            },
            canvas_focus: self.workspace.borrow().registry.shows_document(),
            editing_text: typing,
            canvas_text_input_focused: typing,
            overlay_holds_keys,
            overlay_holds_keys_history,
            plain_text_field_focused: !typing
                && self.window().is_some_and(|window| window.get_typing()),
            ..ShortcutState::default()
        }
    }

    /// A key reached the canvas: the palette key, then every shortcut the registry fires.
    /// Returns whether the key was consumed.
    pub fn key_pressed(&mut self, event: &KeyEvent) -> bool {
        if !self.goes_on_nudging(event) {
            self.end_nudges();
        }
        if self.context_menu_open() {
            return self.context_menu_key(event);
        }
        if self.home_key(event) {
            return true;
        }
        if self.asks_for("command-palette", event) {
            self.open_palette();
            return true;
        }
        for id in ["view-layers-panel", "view-properties-panel"] {
            if self.asks_for(id, event)
                && !self.overlay_holds_keys().0
                && self.workspace.borrow().registry.shows_document()
            {
                return self.dispatch(id);
            }
        }
        let playing = self.playing();
        // Behind a dialog, a menu or a picker only Escape and the app's own shortcuts work.
        let covered = self.overlay_holds_keys().0;
        if !covered && !self.path_takes(event) {
            let clipboard = [
                "copy",
                "cut",
                "paste",
                "copy-properties",
                "paste-properties",
            ];
            // ⌘Return in a text is the text's (`shouldIgnoreShortcut`).
            let writes = self
                .app()
                .is_some_and(|app| app.borrow().input.text.is_some());
            let asked = clipboard
                .into_iter()
                .filter(|_| !playing)
                .chain((!writes).then_some("toggle-preview"))
                .find(|id| self.asks_for(id, event));
            if let Some(id) = asked {
                return self.dispatch(id);
            }
        }
        let plain = !event.ctrl_key && !event.meta_key && !event.alt_key;
        if !covered && plain && self.play_key(&event.code, event.shift_key) {
            return true;
        }
        if event.code == "Escape" && self.eyedropper_dropped() {
            return true;
        }
        if !playing && (!covered || event.code == "Escape") && self.canvas_key(event) {
            if let Some(app) = self.app() {
                app.borrow_mut().catch_up();
            }
            return true;
        }
        if covered && event.code == "Escape" {
            return self.escape_or_deselect();
        }
        let keymap = keymap::current();
        let mut resolution = resolve_shortcuts_with(event, &keymap, &self.shortcut_state());
        if !self.workspace.borrow().registry.shows_document() {
            // Home: no tool, and only the commands that need no document.
            resolution.fired.retain(|fired| match fired {
                FiredShortcut::Tool { .. } => false,
                FiredShortcut::Shortcut { def, .. } => {
                    shortcut_command(&def.action).is_some_and(|id| self.can_run(id))
                }
            });
        }
        let mut consumed = resolution.prevented;
        // Spring-loaded Z (`bindZoomToolKey`): hear Z before `resolve_shortcuts` sets ZOOM so it
        // records the tool Z replaces.
        if keymap.is_key("tool-ZOOM", event)
            && !event.repeat
            && !playing
            && !covered
            && let Some(app) = self.app()
            && app.borrow().input.text.is_none()
        {
            let (tool, place) = {
                let a = app.borrow();
                let p = &a.editor.view.place;
                (a.editor.view.active_tool, (p.pan_x, p.pan_y, p.zoom))
            };
            self.zoom_spring.press(tool, place);
        }
        for fired in resolution.fired {
            match fired {
                FiredShortcut::Tool { tool, .. } => {
                    let facts = profile_facts(self.document_kind(), "design");
                    let named = facts.tool_keys.iter().map(|(_, name)| name);
                    if let Some(name) = named
                        .chain(canvas::RUNNABLE_TOOLS)
                        .find(|name| **name == tool)
                        && let Some(app) = self.app()
                    {
                        app.borrow_mut().drop_cut_tool();
                        if *name == "EYEDROPPER" {
                            self.eyedropper_key();
                        } else {
                            self.choose_tool(name);
                        }
                    }
                    consumed = true;
                }
                FiredShortcut::Shortcut { def, .. }
                    if def.action == ShortcutAction::Action("escapeOrDeselect") =>
                {
                    consumed |= self.escape_or_deselect();
                }
                FiredShortcut::Shortcut { def, .. }
                    if matches!(def.action, ShortcutAction::SmartDelete(_)) =>
                {
                    let break_open = matches!(def.action, ShortcutAction::SmartDelete(true));
                    consumed |= self.delete_path_part(break_open) || self.delete_selection();
                }
                FiredShortcut::Shortcut { def, .. }
                    if matches!(
                        def.action,
                        ShortcutAction::Action("confirmOrEditSelection")
                            | ShortcutAction::SelectNextSibling
                            | ShortcutAction::SelectPreviousSibling
                            | ShortcutAction::OpacityDigit(_)
                    ) =>
                {
                    consumed |= self.selection_key(event);
                }
                FiredShortcut::Shortcut { def, .. } => {
                    if let Some(id) = shortcut_command(&def.action) {
                        // A key the user gave asks what its menu item would.
                        if keymap.changed(id)
                            && let Some(entry) = self.entries.iter().find(|entry| entry.id == id)
                            && matches!(entry.kind, NativeKind::Item | NativeKind::Checkbox)
                            && !self.item_enabled(entry, &self.menu_state())
                        {
                            consumed = true;
                            continue;
                        }
                        consumed |= self.dispatch(id);
                    }
                }
            }
        }
        consumed
    }

    // -- palette ------------------------------------------------------------------------------

    fn rebuild_palette_groups(&mut self) {
        let menus = self.top_menus();
        let mut groups = palette_groups(&menus, shortcut_platform());
        // Items whose command this build cannot run are disabled, as in the native menu.
        let disable = |item: &mut PaletteItem| {
            if item.children.is_empty() && !commands::is_supported(&item.id) {
                item.disabled = true;
            } else if item.children.is_empty() {
                item.disabled |= !self.can_run(&item.id);
            }
        };
        for group in &mut groups {
            for item in &mut group.items {
                disable(item);
                for child in &mut item.children {
                    disable(child);
                }
            }
        }
        // Not in the menus: most people never have a use for it.
        if takeover::available()
            && let Some(files) = groups
                .iter_mut()
                .find(|group| group.items.iter().any(|item| item.id == "open"))
        {
            files.items.push(takeover::palette_item());
        }
        if let Some(pages) = self.page_palette_group() {
            groups.insert(0, pages);
        }
        if let Some(ai_images) = self.image_ai_palette_group() {
            groups.push(ai_images);
        }
        self.palette_groups = groups;
    }

    /// The menus as the browser app shows them (`topMenus`), with the state of now.
    fn top_menus(&self) -> Vec<ui_commands::MenuGroupView> {
        let state = self.menu_state();
        let command_enabled_map: std::collections::HashMap<String, bool> =
            ui_commands::all_command_metadata()
                .iter()
                .map(|(id, _)| ((*id).to_owned(), self.can_run(id)))
                .collect();
        let user_agent = if cfg!(target_os = "macos") {
            "Macintosh"
        } else {
            "Linux"
        };
        let build = MenuBuild {
            state: &state,
            user_agent,
            command_enabled: &command_enabled_map,
            other_pages: &[],
            language_entries: &[],
            labels: &Labels,
        };
        let mut menus = ui_commands::build_top_menus(&build).unwrap_or_default();
        for group in &mut menus {
            leave_out_removed(&mut group.items);
        }
        menus
    }

    /// `usePagePaletteGroup`: recently visited pages, a "Go to page…" step listing every page,
    /// and the rest of the pages for search only. Dividers are left out.
    fn page_palette_group(&self) -> Option<PaletteGroup> {
        let app = self.app()?;
        let app = app.borrow();
        let graph = app.document.graph();
        let current = app.page_id.clone();
        let pages: Vec<(scene_graph::types::JsString, String)> = graph
            .get_pages(false)
            .into_iter()
            .filter_map(|id| {
                let page = graph.node(&id)?;
                let name = page
                    .name
                    .value()
                    .map(scene_graph::types::JsString::spelled)
                    .unwrap_or_default();
                let empty = graph.get_children(&id).is_empty();
                (!(empty && layer_tree::names_divider(&name))).then_some((id, name))
            })
            .collect();
        let item =
            |id: &scene_graph::types::JsString, name: &str, note: Option<&str>| PaletteItem {
                id: format!("page:{}", id.spelled()),
                label: name.to_owned(),
                icon: Some("file".to_owned()),
                keys: Vec::new(),
                description: note.map(str::to_owned),
                keywords: Vec::new(),
                disabled: false,
                children: Vec::new(),
                search_only: false,
            };
        let recent: Vec<&(scene_graph::types::JsString, String)> = app
            .recent_pages
            .iter()
            .filter(|id| **id != current)
            .filter_map(|id| pages.iter().find(|(page, _)| page == id))
            .take(5)
            .collect();
        let mut items: Vec<PaletteItem> = recent
            .iter()
            .map(|(id, name)| item(id, name, Some(tr("pages", "recentPage", "Recent"))))
            .collect();
        items.push(PaletteItem {
            id: "pages:go-to".to_owned(),
            label: tr("pages", "goToPage", "Go to page…").to_owned(),
            icon: Some("files".to_owned()),
            keys: Vec::new(),
            description: None,
            keywords: Vec::new(),
            disabled: false,
            children: pages
                .iter()
                .map(|(id, name)| {
                    if *id == current {
                        PaletteItem {
                            disabled: true,
                            ..item(id, name, Some(tr("pages", "currentPage", "Current page")))
                        }
                    } else {
                        item(id, name, None)
                    }
                })
                .collect(),
            search_only: false,
        });
        items.extend(
            pages
                .iter()
                .filter(|(id, _)| *id != current && !recent.iter().any(|(r, _)| r == id))
                .map(|(id, name)| PaletteItem {
                    search_only: true,
                    ..item(id, name, None)
                }),
        );
        Some(PaletteGroup {
            label: tr("panels", "pages", "Pages").to_owned(),
            items,
        })
    }

    pub fn open_palette(&mut self) {
        self.learned_search();
        self.rebuild_palette_groups();
        let groups = std::mem::take(&mut self.palette_groups);
        self.open_palette_with(groups, false);
    }

    /// Opens the palette's list over `groups`: the commands, or the page's layers.
    fn open_palette_with(&mut self, groups: Vec<PaletteGroup>, layers: bool) {
        self.palette_groups = groups;
        self.palette_nav.clear();
        self.palette_open = true;
        self.palette_layers = layers;
        if let Some(window) = self.window() {
            ui5::apply_palette_labels(&window, layers);
        }
        if let Some(window) = self.window() {
            window.set_palette_query(SharedString::new());
            window.set_palette_open(true);
            window.invoke_focus_palette();
        }
        self.update_palette_rows("");
    }

    pub fn close_palette(&mut self) {
        self.palette_open = false;
        self.palette_nav.clear();
        if let Some(window) = self.window() {
            window.set_palette_open(false);
            window.set_palette_query(SharedString::new());
            window.invoke_focus_canvas();
        }
    }

    pub fn palette_query_edited(&mut self, query: &str) {
        self.update_palette_rows(query);
    }

    fn update_palette_rows(&mut self, query: &str) {
        let nested = !self.palette_nav.is_empty();
        let current: Vec<PaletteGroup> = match self.palette_nav.last() {
            Some(step) => vec![step.clone()],
            None => self.palette_groups.clone(),
        };
        let mut filtered = filter_palette(&current, query, nested);
        self.palette_value = None;
        if !nested && !self.palette_layers {
            self.search_document(query, &mut filtered);
        }
        let mut rows: Vec<PaletteRow> = Vec::new();
        let mut kept: Vec<(bool, Option<PaletteItem>)> = Vec::new();
        let mut y = 0.0f32;
        let count = filtered.len();
        for (index, group) in filtered.into_iter().enumerate() {
            if !group.label.is_empty() {
                rows.push(PaletteRow {
                    header: true,
                    label: group.label.as_str().into(),
                    y,
                    height: PALETTE_LABEL_HEIGHT,
                    ..PaletteRow::default()
                });
                kept.push((true, None));
                y += PALETTE_LABEL_HEIGHT;
            }
            for item in group.items {
                let icon = item
                    .icon
                    .as_deref()
                    .and_then(|name| icon_image(name).or_else(|| panels::layer_icon(name)));
                rows.push(PaletteRow {
                    header: false,
                    id: item.id.as_str().into(),
                    label: item.label.as_str().into(),
                    has_icon: icon.is_some(),
                    icon: icon.unwrap_or_default(),
                    keys: ModelRc::new(VecModel::from(
                        item.keys
                            .iter()
                            .map(|key| SharedString::from(key.as_str()))
                            .collect::<Vec<_>>(),
                    )),
                    disabled: item.disabled,
                    description: item.description.as_deref().unwrap_or_default().into(),
                    y,
                    height: PALETTE_ITEM_HEIGHT,
                    takes_value: search::value_of(&item.id).is_some(),
                    value: search::value_of(&item.id).unwrap_or_default().into(),
                    ..PaletteRow::default()
                });
                kept.push((false, Some(item)));
                y += PALETTE_ITEM_HEIGHT;
            }
            if index + 1 < count {
                y += PALETTE_GROUP_GAP;
            }
        }
        // The listbox highlights its first item when the list changes.
        self.palette_highlighted = kept
            .iter()
            .position(|(header, item)| !header && item.as_ref().is_some_and(|i| !i.disabled))
            .map_or(-1, |index| index as i32);
        self.palette_rows = kept;
        if let Some(window) = self.window() {
            window.set_palette_rows(ModelRc::new(VecModel::from(rows)));
            window.set_palette_highlighted(self.palette_highlighted);
            window.set_palette_nested(nested);
            window.set_palette_scroll_y(0.0);
        }
    }

    pub fn palette_move(&mut self, step: i32) {
        let selectable: Vec<i32> = self
            .palette_rows
            .iter()
            .enumerate()
            .filter(|(_, (header, item))| !header && item.as_ref().is_some_and(|i| !i.disabled))
            .map(|(index, _)| index as i32)
            .collect();
        if selectable.is_empty() {
            return;
        }
        let at = selectable
            .iter()
            .position(|&index| index == self.palette_highlighted);
        let next = match at {
            Some(at) => (at as i32 + step).clamp(0, selectable.len() as i32 - 1) as usize,
            None => 0,
        };
        self.palette_highlighted = selectable[next];
        self.palette_value = None;
        let Some(window) = self.window() else { return };
        window.set_palette_highlighted(self.palette_highlighted);
        // Keep the highlighted row in view.
        let rows = window.get_palette_rows();
        if let Some(row) = rows.row_data(self.palette_highlighted as usize) {
            let visible = window.get_palette_list_height();
            let top = -window.get_palette_scroll_y();
            let padding = 6.0;
            let row_top = row.y + padding;
            let row_bottom = row_top + row.height;
            if row_top < top {
                window.set_palette_scroll_y(-(row_top - padding).max(0.0));
            } else if row_bottom > top + visible {
                window.set_palette_scroll_y(-(row_bottom + padding - visible));
            }
        }
    }

    pub fn palette_hover(&mut self, index: i32) {
        let selectable = self
            .palette_rows
            .get(index as usize)
            .is_some_and(|(header, item)| !header && item.as_ref().is_some_and(|i| !i.disabled));
        if selectable && index != self.palette_highlighted {
            self.palette_highlighted = index;
            self.palette_value = None;
            if let Some(window) = self.window() {
                window.set_palette_highlighted(index);
            }
        }
    }

    /// `select(item)`: open its children, or run it and close.
    pub fn palette_run(&mut self, index: i32) {
        let Some((_, Some(item))) = self.palette_rows.get(index as usize).cloned() else {
            return;
        };
        if item.disabled {
            return;
        }
        if !item.children.is_empty() {
            self.palette_nav.push(PaletteGroup {
                label: item.label.clone(),
                items: item.children.clone(),
            });
            if let Some(window) = self.window() {
                window.set_palette_query(SharedString::new());
            }
            self.update_palette_rows("");
            return;
        }
        self.close_palette();
        if self.run_found(&item.id) {
            return;
        }
        if let Some(page) = item.id.strip_prefix("page:") {
            self.page_click(page);
            return;
        }
        if let Some(layer) = item.id.strip_prefix("layer:") {
            self.go_to_layer(layer);
            return;
        }
        if self.run_image_ai_palette_item(&item.id) {
            return;
        }
        self.dispatch(&item.id);
    }

    pub fn palette_back(&mut self) -> bool {
        if self.palette_nav.pop().is_none() {
            return false;
        }
        if let Some(window) = self.window() {
            window.set_palette_query(SharedString::new());
        }
        self.update_palette_rows("");
        true
    }

    /// The rows the palette shows, for tests: `(is_header, label, disabled)`.
    pub fn palette_row_labels(&self) -> Vec<(bool, String, bool)> {
        let Some(window) = self.window() else {
            return Vec::new();
        };
        window
            .get_palette_rows()
            .iter()
            .map(|row| (row.header, row.label.to_string(), row.disabled))
            .collect()
    }

    pub fn palette_is_open(&self) -> bool {
        self.palette_open
    }

    // -- toasts -------------------------------------------------------------------------------
}

/// `navigator.clipboard.writeText` outside macOS.
#[cfg(not(target_os = "macos"))]
pub(super) fn copy_to_clipboard(text: &str) -> bool {
    use app_clipboard::OsClipboard as _;
    // On X11 the app that copied holds the text, so this stays.
    thread_local! {
        static SYSTEM: RefCell<crate::clipboard::SystemOsClipboard> = RefCell::default();
    }
    SYSTEM.with_borrow_mut(|system| system.write_text(text).is_ok())
}

/// `navigator.clipboard.writeText`: the macOS pasteboard through `pbcopy`.
#[cfg(target_os = "macos")]
pub(super) fn copy_to_clipboard(text: &str) -> bool {
    use std::io::Write as _;
    let Ok(mut child) = std::process::Command::new("pbcopy")
        .stdin(std::process::Stdio::piped())
        .spawn()
    else {
        return false;
    };
    let written = child
        .stdin
        .take()
        .is_some_and(|mut stdin| stdin.write_all(text.as_bytes()).is_ok());
    child.wait().is_ok_and(|status| status.success()) && written
}

/// Sets the window's labels from the string catalog.
fn apply_labels(window: &MainWindow) {
    language::apply(window);
    let menu = window.global::<MenuModel>();
    menu.set_window_menu_title(native("menuWindow").into());
    menu.set_minimize_label(native("menuMinimize").into());
    menu.set_zoom_label(native("menuZoom").into());
    menu.set_about_label(native("aboutPairdraw").into());
    menu.set_settings_label(tr("menu", "settings", "Settings…").into());
    menu.set_quit_label(native("quitPairdraw").into());
    icons::apply_labels(window);
    fonts::apply_labels(window);
    boards::apply_labels(window);
    memory::apply_labels(window);
    design_check::apply_labels(window);
    code::apply_labels(window);
    comments::apply_labels(window);
    window.set_settings_label(text_or("settings", "title", "Settings").into());
    prototype::apply_labels(window);
    keymap::apply_labels(window);
    ui5::apply_labels(window);
    ui5::apply_palette_labels(window, false);
    window.set_palette_back_label(text_or("commands", "paletteBack", "Back").into());
    window.set_close_label(text_or("common", "close", "Close").into());
    window.set_copy_label(text_or("common", "copyMessage", "Copy message").into());
    window.set_copied_label(text_or("common", "copiedExclamation", "Copied!").into());
    window.set_toasts_label(
        format!(
            "{} (F8)",
            text_or("settings", "notifications", "Notifications")
        )
        .into(),
    );
    home::apply_home_labels(window);
    Shell::apply_services_labels(window);
}

/// Wires the shell into `window` for `app`; `redraw` draws the canvas after a view change.
/// `resolvedAppTheme`: the theme a setting stands for, `auto` following the OS colour scheme
/// (the window's `system-dark`).
pub fn resolve_theme(setting: AppTheme, window: &MainWindow) -> ResolvedTheme {
    resolve_setting(setting, window.get_system_dark())
}

fn resolve_setting(setting: AppTheme, system_dark: bool) -> ResolvedTheme {
    match setting {
        AppTheme::Dark => ResolvedTheme::Dark,
        AppTheme::Light => ResolvedTheme::Light,
        AppTheme::Auto if system_dark => ResolvedTheme::Dark,
        AppTheme::Auto => ResolvedTheme::Light,
    }
}

/// The editor's `state.theme` for a resolved app theme (`store.state.theme`, theme.ts:54).
pub fn interface_theme(theme: ResolvedTheme) -> core_editor::e3::InterfaceTheme {
    match theme {
        ResolvedTheme::Dark => core_editor::e3::InterfaceTheme::Dark,
        ResolvedTheme::Light => core_editor::e3::InterfaceTheme::Light,
    }
}

/// The body of the window's winit `WindowEvent::Ime` filter: a composition or a commit goes to
/// the canvas text editor. Returns whether a text edit took it (Slint's field then does not).
pub fn handle_winit_ime(
    shell: &RefCell<Shell>,
    event: &slint::winit_030::winit::event::Ime,
) -> bool {
    let Some(event) = crate::ime_from_winit(event) else {
        return false;
    };
    shell
        .try_borrow_mut()
        .is_ok_and(|mut shell| shell.ime_event(&event))
}

pub fn install(
    window: &MainWindow,
    workspace: Rc<RefCell<Workspace>>,
    redraw: Rc<dyn Fn()>,
    theme: AppTheme,
    accent: AccentPreference,
    file_picker: Box<dyn FilePicker>,
) -> Rc<RefCell<Shell>> {
    {
        let mut workspace = workspace.borrow_mut();
        workspace.preferences.theme = theme.as_str().to_owned();
        set_locale(&workspace.preferences.locale);
        keymap::read(&workspace.storage);
    }
    let ws_for_u9 = Rc::clone(&workspace);
    let shell = Rc::new_cyclic(|self_ref| {
        RefCell::new(Shell {
            workspace,
            window: window.as_weak(),
            redraw,
            entries: native_entries(shortcut_platform(), &NATIVE_FEATURES),
            theme_setting: theme,
            accent,
            palette_open: false,
            palette_layers: false,
            palette_value: None,
            palette_groups: Vec::new(),
            palette_nav: Vec::new(),
            palette_rows: Vec::new(),
            palette_highlighted: -1,
            toasts: Vec::new(),
            next_toast: 0,
            self_ref: self_ref.clone(),
            window_label: windows::MAIN_WINDOW_LABEL.to_owned(),
            home_query: String::new(),
            home_ids: Vec::new(),
            home_open_error: String::new(),
            home_lists: home_lists::HomeLists::default(),
            home_places: home_place::HomePlaces::default(),
            home_looks: RefCell::default(),
            home_system_looks: home_files::SystemLooks::default(),
            home_trash: None,
            question: None,
            recovered: recovered::Recovered::default(),
            renaming_tab: None,
            toolbar_dragged: None,
            loading_screen: false,
            drawn: Rc::new(std::cell::Cell::new(true)),
            troubles: states::Troubles::default(),
            session: session::Session::default(),
            settings_open: false,
            settings: settings::SettingsState::default(),
            pending_close: None,
            file_picker,
            flyout_selected: Vec::new(),
            flyout_group: None,
            nudge_generation: 0,
            zoom_spring: canvas::ZoomKeySpring::default(),
            tween_scheduled: false,
            pointer_at: None,
            look_waits: false,
            panes_ui: panes::PanesUi::default(),
            alt_held: false,
            keys: keys::KeysState::default(),
            keymap: keymap::KeymapUi::default(),
            panels: RefCell::default(),
            num: None,
            commands: RefCell::default(),
            services_ui: services::DesktopServicesUi::default(),
            u4: RefCell::default(),
            comments: RefCell::default(),
            vars: RefCell::default(),
            bound: Rc::default(),
            u6: u6::U6UiState::new(cfg!(not(test))),
            props_button: (0.0, 0.0, 0.0),
            export_card: export_card::ExportCard::default(),
            browser: Rc::new(crate::browser::BrowserHub::new()),
            u7: RefCell::default(),
            u8: RefCell::default(),
            media_http: crate::media::live_http_source(),
            paint: RefCell::default(),
            sh: RefCell::default(),
            u9: RefCell::new(u9::U9UiState::new(ws_for_u9)),
            u9p2: RefCell::default(),
            ui5: RefCell::default(),
            context_menu: RefCell::default(),
            icons: RefCell::default(),
            fonts: RefCell::default(),
            boards: RefCell::default(),
            memory: RefCell::default(),
            design_check: RefCell::default(),
            agents: RefCell::default(),
            code: RefCell::default(),
            reference_timer: slint::Timer::default(),
            tours: Vec::new(),
            prototype: prototype::PrototypeUi::default(),
            components: RefCell::default(),
            thumbnails: RefCell::default(),
        })
    });
    apply_labels(window);
    {
        let mut shell = shell.borrow_mut();
        shell.load_html_export_settings();
        if shell
            .workspace
            .borrow()
            .preferences
            .preferences
            .get("appearance")
            .is_some()
        {
            shell.apply_accent();
        } else {
            apply_theme(window, shell.resolved_theme(), &shell.accent);
        }
        shell.refresh_workspace();
        shell.focus_home_search();
    }
    commands::install(window, &shell);
    panels::install(window, &shell);
    props::install(window, &shell);
    selection_bar::install(window, &shell);
    export_card::install(window, &shell);
    assets_panel::install(window, &shell);
    num::install(window, &shell);
    reorder::install(window, &shell);
    side_layout::install(window, &shell);
    frame::install(window, &shell);
    u4::install(window, &shell);
    comments::install(window, &shell);
    variables::install(window, &shell);
    u7::install(window, &shell);
    u8::install(window, &shell);
    paint::install(window, &shell);
    sh::install(window, &shell);
    settings::install(window, &shell);
    u9::install(window, &shell);
    panes::install(window, &shell);
    u9p2::install(window, &shell);
    ui5::install(window, &shell);
    canvas_input::popovers::install(window, &shell);
    context_menu::install(window, &shell);
    home::install(window, &shell);
    home_lists::install(window, &shell);
    layer_tree::install(window, &shell);
    toolbar::install(window, &shell);
    states::install(window, &shell);
    alert::install(window, &shell);
    icons::install(window, &shell);
    prototype::install(window, &shell);
    components::install(window, &shell);
    fonts::install(window, &shell);
    boards::install(window, &shell);
    memory::install(window, &shell);
    design_check::install(window, &shell);
    agents::install(window, &shell);
    code::install(window, &shell);
    keymap::install(window, &shell);
    let weak = Rc::downgrade(&shell);
    let with = move |f: &dyn Fn(&mut Shell)| {
        if let Some(shell) = weak.upgrade() {
            f(&mut shell.borrow_mut());
        }
    };
    Shell::bind_u6_callbacks(window, with.clone());
    let model = window.global::<MenuModel>();
    {
        let with = with.clone();
        model.on_activated(move |index| with(&|shell| shell.menu_activated(index as usize)));
    }
    {
        let with = with.clone();
        model.on_app_activated(move |id| with(&|shell| _ = shell.dispatch(&id)));
    }
    {
        let window_weak = window.as_weak();
        model.on_minimize_window(move || {
            if let Some(window) = window_weak.upgrade() {
                window.window().set_minimized(true);
            }
        });
    }
    {
        let window_weak = window.as_weak();
        model.on_zoom_window(move || {
            if let Some(window) = window_weak.upgrade() {
                let maximized = window.window().is_maximized();
                window.window().set_maximized(!maximized);
            }
        });
    }
    {
        let window_weak = window.as_weak();
        window.on_drag_window(move || {
            use slint::winit_030::WinitWindowAccessor as _;
            if let Some(window) = window_weak.upgrade() {
                window.window().with_winit_window(|winit| {
                    let _ = winit.drag_window();
                });
            }
        });
    }
    {
        let with = with.clone();
        window.on_settings(move || with(&|shell| _ = shell.dispatch("settings")));
    }
    {
        let with = with.clone();
        window.on_preview(move || with(&|shell| _ = shell.dispatch("toggle-preview")));
    }
    {
        let with = with.clone();
        window.on_place_image(move || with(&|shell| _ = shell.dispatch("place-image")));
    }
    {
        let with = with.clone();
        window.on_select_tab(move |id| with(&|shell| shell.select_tab(&id)));
    }
    {
        let with = with.clone();
        window.on_close_tab(move |id| with(&|shell| shell.close_tab(&id)));
    }
    {
        let with = with.clone();
        window.on_new_tab(move || with(&|shell| shell.new_tab()));
    }
    {
        let with = with.clone();
        window.on_home_query_edited(move |query| with(&|shell| shell.home_query_edited(&query)));
    }
    {
        let with = with.clone();
        window.on_home_sort_chosen(move |index| {
            with(&|shell| shell.home_sort_chosen(index.max(0) as usize))
        });
    }
    {
        let with = with.clone();
        window.on_home_view_chosen(move |grid| with(&|shell| shell.home_view_chosen(grid)));
    }
    {
        let with = with.clone();
        window.on_open_file(move || with(&|shell| _ = shell.dispatch("open")));
    }
    {
        let with = with.clone();
        window.on_new_design(move || with(&|shell| _ = shell.dispatch("new")));
    }
    {
        let with = with.clone();
        window.on_open_recent(move |id| with(&|shell| shell.open_home_entry(&id)));
    }
    {
        let with = with.clone();
        window.on_unsaved_answer(move |choice| with(&|shell| shell.unsaved_answer(choice)));
    }
    {
        let with = with.clone();
        window.on_disk_change_answer(move |choice| with(&|shell| shell.disk_change_answer(choice)));
    }
    {
        let with = with.clone();
        window.on_recovery_restore(move |id| with(&|shell| shell.recovery_restore(&id)));
    }
    {
        let with = with.clone();
        window.on_recovery_discard(move |id| with(&|shell| shell.recovery_discard(&id)));
    }
    {
        let with = with.clone();
        window.on_recovery_close(move || with(&|shell| shell.recovery_close()));
    }
    {
        let with = with.clone();
        window
            .on_save_failure_action(move |action| with(&|shell| shell.save_failure_action(action)));
    }
    {
        let weak = Rc::downgrade(&shell);
        window.window().on_close_requested(move || {
            let Some(shell) = weak.upgrade() else {
                return slint::CloseRequestResponse::HideWindow;
            };
            shell.borrow_mut().request_close_window();
            // The registry takes the window down once its documents agree.
            slint::CloseRequestResponse::KeepWindowShown
        });
    }
    {
        let weak = Rc::downgrade(&shell);
        window.on_key_pressed(move |text, control, alt, shift, meta, repeat| {
            let event = key_event(&text, control, alt, shift, meta, repeat);
            weak.upgrade()
                .is_some_and(|shell| shell.borrow_mut().key_pressed(&event))
        });
    }
    {
        let weak = Rc::downgrade(&shell);
        window.on_key_released(move |text, control, alt, shift, meta| {
            let event = key_event(&text, control, alt, shift, meta, false);
            weak.upgrade()
                .is_some_and(|shell| shell.borrow_mut().key_released(&event))
        });
    }
    {
        let with = with.clone();
        window.on_tool_chosen(move |id| with(&|shell| shell.choose_tool(&id)));
    }
    {
        let with = with.clone();
        window.on_flyout_requested(move |id| with(&|shell| shell.toggle_flyout(&id)));
    }
    {
        let with = with.clone();
        window.on_flyout_closed(move || with(&|shell| shell.close_flyout()));
    }
    {
        let weak = Rc::downgrade(&shell);
        window.on_picker_press(move |x, y| {
            weak.upgrade()
                .and_then(|shell| {
                    let shell = shell.try_borrow().ok()?;
                    Some(shell.picker_press(f64::from(x), f64::from(y)) as i32)
                })
                .unwrap_or(0)
        });
    }
    {
        let weak = Rc::downgrade(&shell);
        let with = with.clone();
        window.on_canvas_pointer(move |kind, x, y, button, control, alt, shift, meta| {
            if kind == 4 {
                with(&|shell| {
                    shell.pointer_at = None;
                    shell.canvas_left();
                });
                return;
            }
            let kind = match kind {
                0 => crate::PointerKind::Down,
                1 => crate::PointerKind::Move,
                2 => crate::PointerKind::Up,
                _ => crate::PointerKind::Cancel,
            };
            let mods = crate::Modifiers {
                control,
                alt,
                shift,
                meta,
            };
            let at = (kind == crate::PointerKind::Move).then_some((x, y, mods));
            with(&|shell| {
                // A preview answers each event itself: a pointer that came back to the same place enters again.
                let again = at.is_some() && at == shell.pointer_at;
                if again && !shell.canvas_dragging() && !shell.playing() {
                    shell.look_under_pointer_later(&weak);
                    return;
                }
                shell.pointer_at = at;
                shell.canvas_area_pointer(kind, f64::from(x), f64::from(y), button as u8, mods);
            });
        });
    }
    {
        // The shell moves the field's caret itself (`set-text-cursor`), which reports back here
        // while the shell is busy: that report carries nothing new and is skipped.
        let weak = Rc::downgrade(&shell);
        window.on_text_edited(move |text, cursor, anchor| {
            if let Some(shell) = weak.upgrade()
                && let Ok(mut shell) = shell.try_borrow_mut()
            {
                shell.text_edited(
                    &text,
                    usize::try_from(cursor).unwrap_or(0),
                    usize::try_from(anchor).unwrap_or(0),
                );
            }
        });
    }
    {
        let with = with.clone();
        window.on_palette_query_edited(move |query| {
            with(&|shell| shell.palette_query_edited(&query))
        });
    }
    {
        let with = with.clone();
        window.on_palette_move(move |step| with(&|shell| shell.palette_move(step)));
    }
    {
        let with = with.clone();
        window.on_palette_run_highlighted(move || {
            with(&|shell| {
                let index = shell.palette_highlighted;
                shell.palette_run(index);
            })
        });
    }
    {
        let with = with.clone();
        window.on_palette_value_edited(move |index, value| {
            with(&|shell| shell.palette_value_edited(index, &value));
        });
    }
    {
        let with = with.clone();
        window.on_palette_run_row(move |index| with(&|shell| shell.palette_run(index)));
    }
    {
        let with = with.clone();
        window.on_palette_hover_row(move |index| with(&|shell| shell.palette_hover(index)));
    }
    {
        let weak = Rc::downgrade(&shell);
        window.on_palette_back(move || {
            weak.upgrade()
                .is_some_and(|shell| shell.borrow_mut().palette_back())
        });
    }
    {
        let with = with.clone();
        window.on_palette_close(move || with(&|shell| shell.close_palette()));
    }
    {
        let with = with.clone();
        window.on_toast_copy(move |id| with(&|shell| shell.copy_toast(id)));
    }
    {
        let with = with.clone();
        window.on_toast_dismiss(move |id| with(&|shell| shell.dismiss_toast(id)));
    }
    {
        let with = with.clone();
        window.on_toast_action(move |id| with(&|shell| shell.run_toast_action(id)));
    }
    {
        let with = with.clone();
        window.on_system_dark_changed(move || {
            with(&|shell| {
                if shell.theme_setting == AppTheme::Auto {
                    shell.set_theme(AppTheme::Auto);
                }
            })
        });
    }
    shell
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn css_colors_parse() {
        assert_eq!(
            parse_css_color("#0e0e10"),
            Some(slint::Color::from_rgb_u8(14, 14, 16))
        );
        assert_eq!(
            parse_css_color("rgb(255 255 255 / 0.075)"),
            Some(slint::Color::from_argb_u8(19, 255, 255, 255))
        );
    }

    #[test]
    fn slint_key_text_becomes_dom_keys() {
        let event = key_event("!", false, false, true, false, false);
        assert_eq!((event.key.as_str(), event.code.as_str()), ("!", "Digit1"));
        let event = key_event("=", true, false, false, false, false);
        assert_eq!(event.code, "Equal");
        assert_eq!(event.meta_key, cfg!(target_os = "macos"));
        assert_eq!(
            key_event("\u{1b}", false, false, false, false, false).key,
            "Escape"
        );
    }

    #[test]
    fn palette_shortcut_keys_use_mac_symbols() {
        assert_eq!(
            shortcut_keys("MOD+SHIFT+K", ShortcutPlatform::Mac),
            vec!["⌘", "⇧", "K"]
        );
        // The interface's fonts have no sign for it.
        assert_eq!(
            shortcut_keys("MOD+↩", ShortcutPlatform::Mac),
            vec!["⌘", "Return"]
        );
    }
}
