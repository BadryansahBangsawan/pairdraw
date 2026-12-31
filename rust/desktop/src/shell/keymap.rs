//! The keys in effect (`ui_commands::KeyMap`), stored with the other settings and shared by every
//! window, and the Shortcuts page that changes them (`ui/shortcut-settings.slint`).

use std::cell::RefCell;
use std::rc::Rc;

use slint::{ComponentHandle as _, Model as _, ModelRc, SharedString, VecModel};
use ui_commands::{
    KeyCombo, KeyEvent, KeyMap, KeyPlace, KeyRefusal, MenuLabels as _, ShortcutPlatform,
    ShortcutSheetEntry, gives_up_its_key, key_commands, normalize_shortcut_token, shown_shortcut,
};

use super::alert::{Question, QuestionKind};
use super::keys::Held;
use super::language::{native, tr};
use super::{Labels, Shell, canvas, commands, key_event, key_platform, shortcut_platform, toolbar};
use crate::menu::{NativeEntry, NativeKind};
use crate::storage::LocalStorage;
use crate::{
    BoardKeyData, BoardRowData, KeyComboData, KeyGroupData, KeyRowData, MainWindow, MenuModel, SH,
    ShortcutUi,
};

/// Where the changed keys are stored.
pub const STORAGE_KEY: &str = "pairdraw:shortcuts";
/// The filter's list, in `SettingsFocus.open-list` and `Panels`.
pub(super) const FILTER_LIST: &str = "shortcut-filter";

thread_local! {
    static CURRENT: RefCell<Rc<KeyMap>> = RefCell::new(Rc::new(KeyMap::new(key_platform())));
}

/// The keys in effect.
pub fn current() -> Rc<KeyMap> {
    CURRENT.with(|current| Rc::clone(&current.borrow()))
}

/// Reads the stored keys. A map that did not change stays the same one.
pub(super) fn read(storage: &LocalStorage) {
    let stored = storage.get(STORAGE_KEY).unwrap_or_default();
    let map = KeyMap::read(&stored, key_platform());
    CURRENT.with(|current| {
        if **current.borrow() != map {
            *current.borrow_mut() = Rc::new(map);
        }
    });
}

/// The key a label shows for the command `id`: `default` until the user changed it.
pub(super) fn label(id: &str, default: Option<String>) -> Option<String> {
    let map = current();
    if !map.changed(id) {
        if gives_up_its_key(id, key_platform()) {
            return None;
        }
        // Some keys are only in the catalogue, such as those of the panels and `?`.
        return default
            .map(|keys| in_system_words(&keys, shortcut_platform()))
            .or_else(|| map.default_keys(id).first().map(printed));
    }
    map.keys(id).first().map(printed)
}

/// Every key of `id` as one text, `None` when it has none.
pub(super) fn all_keys(map: &KeyMap, id: &str) -> Option<String> {
    let keys = map.keys(id);
    (!keys.is_empty()).then(|| spoken(keys))
}

/// What stands on the key of a Mac, and of other keyboards.
const ENTER: &str = if cfg!(target_os = "macos") {
    "Return"
} else {
    "Enter"
};

/// The keys whose sign no font of the interface has, by what stands on them.
const WORDS: [(&str, &str); 7] = [
    ("↩", ENTER),
    ("↵", ENTER),
    ("⇥", "Tab"),
    ("⇞", "Page Up"),
    ("⇟", "Page Down"),
    ("↖", "Home"),
    ("↘", "End"),
];

/// `text` with a word for each sign the interface would show as a gap.
pub(super) fn in_words(text: &str) -> String {
    WORDS.iter().fold(text.to_owned(), |text, (sign, word)| {
        text.replace(sign, word)
    })
}

/// A key written with the signs of a Mac (`⇧⌘K`) as `platform` writes it (`Ctrl+Shift+K`).
pub(super) fn in_system_words(keys: &str, platform: ShortcutPlatform) -> String {
    let mut token = String::new();
    let mut rest = keys;
    while let Some((sign, name)) = MODIFIER_SIGNS
        .iter()
        .find(|(sign, _)| rest.starts_with(*sign))
    {
        token.push_str(name);
        rest = &rest[sign.len_utf8()..];
    }
    if platform == ShortcutPlatform::Mac {
        return keys.to_owned();
    }
    if token.is_empty() {
        return normalize_shortcut_token(keys).replace('⌦', "Delete");
    }
    token.push_str(rest);
    shown_shortcut(Some(&token), platform).unwrap_or_default()
}

/// `text` with its keys as this system shows them, from how a Mac does: `Duplicate ⌘D` is `Duplicate Ctrl+D` here. The
/// recordings and the tests name them as a Mac.
pub fn as_shown_here(text: &str) -> String {
    let words: Vec<String> = text
        .split(' ')
        .map(|word| in_system_words(word, shortcut_platform()))
        .collect();
    words.join(" ")
}

const MODIFIER_SIGNS: [(char, &str); 4] = [
    ('⌘', "MOD+"),
    ('⇧', "SHIFT+"),
    ('⌥', "ALT+"),
    ('⌃', "CTRL+"),
];

/// `key` as the lists print it.
fn printed(key: &KeyCombo) -> String {
    in_words(&key.shown(shortcut_platform()))
}

fn spoken(keys: &[KeyCombo]) -> String {
    let keys: Vec<String> = keys.iter().map(printed).collect();
    keys.join(", ")
}

/// Whether `held` are the modifiers of a key of `id`, and there is one.
pub(super) fn held_as_key(id: &str, held: Held) -> bool {
    held != Held::default()
        && current().keys(id).iter().any(|key| {
            held == Held {
                command: key.command,
                option: key.option,
                shift: key.shift,
                control: key.control,
            }
        })
}

/// `event` for the editing of a path, which knows its two commands by their default keys.
pub(super) fn path_event(event: &KeyEvent) -> KeyEvent {
    let map = current();
    if !map.changed("vector-cut-tool") && !map.changed("vector-join") {
        return event.clone();
    }
    let defaults = |id: &str| {
        KeyCombo::of(event, key_platform()).is_some_and(|key| map.default_keys(id).contains(&key))
    };
    if map.is_key("vector-cut-tool", event) {
        key_event("x", false, false, false, false, event.repeat)
    } else if map.is_key("vector-join", event) {
        key_event("j", true, false, false, false, event.repeat)
    } else if defaults("vector-cut-tool") || defaults("vector-join") {
        KeyEvent::default()
    } else {
        event.clone()
    }
}

/// The keys written in the window: the preview button, the zoom menu, two tooltips.
pub(super) fn apply_labels(window: &MainWindow) {
    let mac = cfg!(target_os = "macos");
    let preview = |mac_keys: &str| {
        let default = if mac { mac_keys } else { "Ctrl+Alt+Enter" };
        label("toggle-preview", Some(in_words(default)))
    };
    // A label without a key loses its brackets.
    let bracketed = |text: String, keys: Option<String>| match keys {
        Some(keys) => text.replace("{shortcut}", &keys),
        None => ["({shortcut})", "（{shortcut}）", "{shortcut}"]
            .iter()
            .fold(text, |text, slot| text.replace(slot, ""))
            .trim()
            .to_owned(),
    };
    window.set_preview_label(
        bracketed(
            super::text_or("editor", "startPreview", "Preview ({shortcut})"),
            preview("⌘⌥↩"),
        )
        .into(),
    );
    window.global::<crate::Proto>().set_leave_label(
        bracketed(
            super::text_or("editor", "leavePreview", "Leave preview ({shortcut})"),
            preview("⌥⌘↩"),
        )
        .into(),
    );
    let sh = window.global::<SH>();
    let shown = |id: &str, default: &str| -> SharedString {
        label(id, Some(default.to_owned()))
            .unwrap_or_default()
            .into()
    };
    sh.set_zoom_in_shortcut(shown("zoom-in", "⌘="));
    sh.set_zoom_out_shortcut(shown("zoom-out", "⌘-"));
    sh.set_zoom_fit_shortcut(shown("view.zoomFit", "⇧1"));
    sh.set_zoom_100_shortcut(shown("view.zoom100", "⌘0"));
    sh.set_pixel_grid_shortcut(shown("view-pixel-grid", "⇧'"));
    sh.set_rulers_shortcut(shown("view-rulers", "⇧R"));
    sh.set_comments_shortcut(shown("view-comments", "⇧C"));
    let tip = |id: &str, default: &str| -> SharedString {
        label(id, Some(default.to_owned()))
            .map(|keys| format!(" ({keys})"))
            .unwrap_or_default()
            .into()
    };
    sh.set_place_image_tip(tip("place-image", "⇧⌘K"));
    sh.set_sheet_tip(tip("keyboard-shortcuts", "?"));
}

// ---------------------------------------------------------------------------------------------
// The page

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Filter {
    #[default]
    All,
    Changed,
    WithoutKeys,
}

impl Filter {
    const EVERY: [Self; 3] = [Self::All, Self::Changed, Self::WithoutKeys];

    fn id(self) -> &'static str {
        match self {
            Self::All => "all",
            Self::Changed => "changed",
            Self::WithoutKeys => "without",
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::All => tr("diagnostics", "filterAll", "All"),
            Self::Changed => native("filterChanged"),
            Self::WithoutKeys => native("filterWithoutKeys"),
        }
    }
}

/// What the page waits for.
#[derive(Clone, Debug, Default, PartialEq)]
enum Asking {
    #[default]
    Nothing,
    /// The new keys of a command; `refused` says why the last ones were not taken.
    Keys { id: String, refused: String },
    /// Whether `id` gets `keys`, which other commands have.
    Taken { id: String, keys: Vec<KeyCombo> },
}

#[derive(Clone, Debug, Default, PartialEq)]
struct Row {
    id: String,
    label: String,
    detail: String,
    combos: Vec<Vec<String>>,
    gesture: String,
    spoken: String,
    changed: bool,
    recording: bool,
    refused: bool,
    taken: bool,
    keep: String,
    take: String,
    fixed: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
struct Group {
    title: String,
    rows: Vec<Row>,
}

/// The keys as one window knows them, and its Shortcuts page.
pub struct KeymapUi {
    seen: Rc<KeyMap>,
    query: String,
    /// The keys pressed in the search field.
    pressed: Option<KeyCombo>,
    searching: bool,
    filter: Filter,
    asking: Asking,
    shown: RefCell<Vec<Group>>,
    /// The modifiers the drawn keyboard is held with, of [`HOLDS`].
    held: usize,
}

impl Default for KeymapUi {
    fn default() -> Self {
        Self {
            seen: current(),
            query: String::new(),
            pressed: None,
            searching: false,
            filter: Filter::All,
            asking: Asking::Nothing,
            shown: RefCell::default(),
            held: 0,
        }
    }
}

impl KeymapUi {
    fn recording(&self) -> bool {
        matches!(self.asking, Asking::Keys { .. })
    }

    /// The page takes every key, also those of the menu.
    pub(super) fn listening(&self) -> bool {
        self.searching || self.recording()
    }
}

/// The letters of the drawn keyboard.
const BOARD: [&str; 3] = ["QWERTYUIOP", "ASDFGHJKL", "ZXCVBNM"];

/// What the drawn keyboard can be held with: command, shift, option.
const HOLDS: [(bool, bool, bool); 5] = [
    (false, false, false),
    (true, false, false),
    (false, true, false),
    (false, false, true),
    (true, true, false),
];

/// The key of `letter` under the modifiers `held`.
fn board_combo(letter: char, held: usize) -> KeyCombo {
    let (command, shift, option) = HOLDS[held.min(HOLDS.len() - 1)];
    KeyCombo {
        command,
        control: false,
        option,
        shift,
        code: format!("Key{letter}"),
    }
}

/// The sign of a command on its key and before its name.
fn command_icon(id: &str) -> slint::Image {
    if id == "tool-EYEDROPPER" {
        return super::settings::icon("pipette");
    }
    if let Some(tool) = id.strip_prefix("tool-") {
        return canvas::tool_icon(tool);
    }
    super::settings::icon(match id {
        "undo" | "edit.undo" => "undo-2",
        "redo" | "edit.redo" => "redo",
        "copy" => "copy",
        "paste" => "clipboard",
        "selection.duplicate" => "copy-plus",
        "selection.delete" => "trash-2",
        "selection.group" | "selection.ungroup" => "group",
        "selection.createComponent" => "component",
        "open" => "folder-open",
        "save" | "save-as" => "save",
        "export-selection" => "download",
        "command-palette" => "search",
        "zoom-in" => "zoom-in",
        "zoom-out" => "zoom-out",
        "place-image" => "image",
        "toggle-preview" => "play",
        "keyboard-shortcuts" => "keyboard",
        id if id.starts_with("view") => "eye",
        id if id.starts_with("vector") => "spline",
        _ => "square-round-corner",
    })
}

/// A menu item whose command another row has, and those of the app menu that have no key.
const NOT_LISTED: [&str; 3] = ["export-png", "about", "check-updates"];

/// The keys of gestures and of the page's own rows, which stay as they are: label, keys (`, `
/// between two), what goes with them.
fn fixed_rows() -> Vec<Row> {
    let platform = shortcut_platform();
    let between = if platform == ShortcutPlatform::Mac {
        ""
    } else {
        "+"
    };
    let row = |label: String, keys: &str, gesture: &str| {
        let combos: Vec<Vec<String>> = keys
            .split(", ")
            .map(|keys| {
                keys.split('+')
                    .filter_map(|key| shown_shortcut(Some(key), platform))
                    .map(|key| in_words(&key))
                    .collect()
            })
            .collect();
        let spoken: Vec<String> = combos.iter().map(|caps| caps.join(between)).collect();
        Row {
            label,
            spoken: format!("{} {gesture}", spoken.join(", ")).trim().to_owned(),
            combos,
            gesture: gesture.to_owned(),
            fixed: true,
            ..Row::default()
        }
    };
    let command = |id: &str| Labels.command(id);
    let said = |key: &str, english: &'static str| tr("commands", key, english).to_owned();
    let own = |key: &str| native(key).to_owned();
    let (hold, drag, click) = (
        native("gestureHold"),
        native("gestureDrag"),
        native("gestureClick"),
    );
    let mut rows = vec![row(said("panWhileHeld", "Pan while held"), "Space", hold)];
    if let Some(key) = current().keys("tool-ZOOM").first() {
        rows.push(row(own("zoomWhileHeld"), &key.token(), hold));
    }
    rows.extend([
        row(own("measureDistances"), "ALT", hold),
        row(own("duplicateByDragging"), "ALT", drag),
        row(own("selectDeepest"), "MOD", click),
        row(own("keepParent"), "Space", drag),
        row(own("pickStroke"), "ALT", click),
        row(own("editOrConfirm"), "↵", ""),
        row(command("selection.selectNextSibling"), "⇥", ""),
        row(command("selection.selectPreviousSibling"), "SHIFT+⇥", ""),
        row(
            tr("files", "clearDocumentSelection", "Clear selection").to_owned(),
            "Esc",
            "",
        ),
        row(command("selection.setOpacity"), "0–9", ""),
        row(said("nudgeSelection", "Nudge selection"), "←→↑↓", ""),
        row(
            said("nudgeSelectionFurther", "Nudge selection further"),
            "SHIFT+←→↑↓",
            "",
        ),
        row(
            tr("panels", "listNumbered", "Numbered list").to_owned(),
            "MOD+SHIFT+7",
            "",
        ),
        row(
            tr("panels", "listBulleted", "Bulleted list").to_owned(),
            "MOD+SHIFT+8",
            "",
        ),
        row(super::text_or("settings", "title", "Settings"), "MOD+,", ""),
    ]);
    rows
}

fn caps_of(key: &KeyCombo) -> Vec<String> {
    let caps = key.caps(shortcut_platform());
    caps.iter().map(|cap| in_words(cap)).collect()
}

fn caps(keys: &[KeyCombo]) -> Vec<Vec<String>> {
    keys.iter().map(caps_of).collect()
}

fn fill(text: &str, slots: &[(&str, &str)]) -> String {
    slots.iter().fold(text.to_owned(), |text, (slot, value)| {
        text.replace(&format!("{{{slot}}}"), value)
    })
}

fn none() -> &'static str {
    tr("panels", "none", "None")
}

fn row_data(row: &Row) -> KeyRowData {
    let combos: Vec<KeyComboData> = row
        .combos
        .iter()
        .map(|caps| {
            let caps: Vec<SharedString> = caps.iter().map(SharedString::from).collect();
            KeyComboData {
                caps: ModelRc::new(VecModel::from(caps)),
            }
        })
        .collect();
    KeyRowData {
        icon: if row.fixed {
            super::settings::icon("mouse")
        } else {
            command_icon(&row.id)
        },
        id: row.id.as_str().into(),
        label: row.label.as_str().into(),
        detail: row.detail.as_str().into(),
        combos: ModelRc::new(VecModel::from(combos)),
        gesture: row.gesture.as_str().into(),
        spoken: row.spoken.as_str().into(),
        changed: row.changed,
        recording: row.recording,
        refused: row.refused,
        taken: row.taken,
        keep: row.keep.as_str().into(),
        take: row.take.as_str().into(),
        fixed: row.fixed,
    }
}

impl Shell {
    /// Whether the text caret is in a field or in canvas text, where a key without ⌘ or ⌃ types.
    fn types_now(&self) -> bool {
        self.window().is_some_and(|window| window.get_typing())
            || self
                .app()
                .is_some_and(|app| app.borrow().input.text.is_some())
    }

    /// Whether `event` asks for the command `id` where the caret is.
    pub(super) fn asks_for(&self, id: &str, event: &KeyEvent) -> bool {
        current().is_key(id, event)
            && !(KeyCombo::of(event, key_platform()).is_some_and(|key| key.types())
                && self.types_now())
    }

    /// Whether a path is open whose editing takes `event` first.
    pub(super) fn path_takes(&self, event: &KeyEvent) -> bool {
        self.app().is_some_and(|app| app.borrow().path_open())
            && KeyCombo::of(event, key_platform()).is_some_and(|key| current().path_takes(&key))
    }

    /// Another window, or this one, changed the keys: every label and list here follows.
    pub(super) fn follow_keymap(&mut self) {
        let now = current();
        if Rc::ptr_eq(&self.keymap.seen, &now) {
            return;
        }
        self.keymap.seen = now;
        if let Some(window) = self.window() {
            apply_labels(&window);
        }
        self.refresh_menu();
        self.refresh_canvas_ui();
        self.refresh_sh_shortcuts();
        if self.settings_is_open() {
            self.refresh_settings();
        }
        self.refresh_shortcut_page();
    }

    /// Stores `map`; the other windows follow through the storage's change.
    fn set_keymap(&mut self, map: KeyMap) {
        {
            let mut workspace = self.workspace.borrow_mut();
            if map.is_default() {
                workspace.storage.remove(STORAGE_KEY);
            } else {
                workspace.storage.set(STORAGE_KEY, &map.write());
            }
        }
        CURRENT.with(|current| *current.borrow_mut() = Rc::new(map));
        self.follow_keymap();
    }

    /// The name of the command `id` in the lists.
    fn key_command_label(&self, id: &str) -> String {
        if let Some(tool) = id.strip_prefix("tool-") {
            return if tool == "EYEDROPPER" {
                super::text_or("tools", "eyedropper", "Eyedropper")
            } else {
                canvas::tool_label(tool).to_owned()
            };
        }
        let menu = |key: &str, english: &'static str| tr("menu", key, english).to_owned();
        match id {
            "copy-as-text" => menu("copyAsText", "Copy as text"),
            "copy-as-svg" => menu("copyAsSVG", "Copy as SVG"),
            "copy-as-png" => menu("copyAsPNG", "Copy as PNG"),
            "copy-as-jsx" => menu("copyAsJSX", "Copy as JSX"),
            "copy-as-html" => menu("copyAsHTML", "Copy as HTML"),
            "copy-node-id" => menu("copyNodeId", "Copy node ID"),
            "copy-xpath" => menu("copyXPath", "Copy XPath"),
            "paste-as-text" => menu("pasteAsText", "Paste as text"),
            "paste-as-code" => menu("pasteAsCode", "Paste as code"),
            "copy-properties" => menu("copyProperties", "Copy properties"),
            "paste-properties" => menu("pasteProperties", "Paste properties"),
            "command-palette" => super::text_or("commands", "paletteAriaLabel", "Command palette"),
            "vector-cut-tool" => super::text_or("commands", "vectorCutTool", "Cut tool"),
            "vector-join" => super::text_or("commands", "vectorJoinEndpoints", "Join end points"),
            _ => self.menu_label(id).unwrap_or_else(|| Labels.command(id)),
        }
    }

    /// The title of the menu item `id`, after its submenu's (`Theme: Dark`).
    fn menu_label(&self, id: &str) -> Option<String> {
        let title = |entry: &NativeEntry| {
            super::translated_title(entry).unwrap_or_else(|| entry.label.clone())
        };
        let entry = self.entries.iter().find(|entry| entry.id == id)?;
        if id == "export-selection" {
            return Some(format!("{}: PNG", title(entry).trim_end_matches('…')));
        }
        let above = self.entries.iter().find(|above| {
            above.kind == NativeKind::Submenu && above.children.contains(&entry.index)
        });
        Some(match above {
            Some(above) => {
                let above = title(above);
                format!("{}: {}", above.trim_end_matches('…'), title(entry))
            }
            None => title(entry),
        })
    }

    /// The commands only the context menu has, once they have a key, for the shortcut sheet.
    pub(super) fn keyed_context_commands(&self, map: &KeyMap) -> Vec<ShortcutSheetEntry> {
        key_commands(key_platform())
            .iter()
            .filter(|command| super::context_menu::context_command(&command.id).is_some())
            .filter_map(|command| {
                Some(ShortcutSheetEntry {
                    gesture: None,
                    id: command.id.clone(),
                    label: self.key_command_label(&command.id),
                    shortcut: all_keys(map, &command.id)?,
                })
            })
            .collect()
    }

    /// Whether this app runs the command `id`.
    fn runs_key_command(&self, id: &str) -> bool {
        id.starts_with("tool-")
            || matches!(id, "export-selection" | "command-palette")
            || super::context_menu::context_command(id).is_some()
            || (commands::is_supported(id)
                && !commands::is_dropped(id)
                && !NOT_LISTED.contains(&id))
    }

    /// Every command under the heading it has in the shortcut sheet.
    fn key_groups(&self) -> Vec<(String, Vec<&'static str>)> {
        let mut left: Vec<(&'static str, KeyPlace)> = key_commands(key_platform())
            .iter()
            .filter(|command| command.place == KeyPlace::Path || self.runs_key_command(&command.id))
            .map(|command| (command.id.as_str(), command.place))
            .collect();
        let mut take = |wanted: &dyn Fn(&str, KeyPlace) -> bool| -> Vec<&'static str> {
            let (taken, rest): (Vec<_>, Vec<_>) = std::mem::take(&mut left)
                .into_iter()
                .partition(|(id, place)| wanted(id, *place));
            left = rest;
            taken.into_iter().map(|(id, _)| id).collect()
        };
        let heading =
            |key: &str, english: &str| -> String { super::text_or("commands", key, english) };
        let order: Vec<String> = toolbar::tools_in_order()
            .map(|tool| format!("tool-{tool}"))
            .collect();
        let mut tools = take(&|id, _| id.starts_with("tool-"));
        tools.sort_by_key(|id| {
            order
                .iter()
                .position(|tool| tool == id)
                .unwrap_or(order.len())
        });
        let mut groups = vec![(heading("shortcutSheetTools", "Tools"), tools)];
        for group in self
            .entries
            .iter()
            .filter(|entry| entry.kind == NativeKind::Group)
        {
            fn under<'a>(entries: &'a [NativeEntry], at: usize, out: &mut Vec<&'a str>) {
                for &child in &entries[at].children {
                    out.push(&entries[child].id);
                    under(entries, child, out);
                }
            }
            let mut order = Vec::new();
            under(&self.entries, group.index, &mut order);
            let mut ids = take(&|id, _| order.contains(&id));
            ids.sort_by_key(|id| order.iter().position(|item| item == id));
            let title = super::translated_title(group).unwrap_or_else(|| group.label.clone());
            groups.push((title, ids));
        }
        let path = take(&|_, place| place == KeyPlace::Path);
        groups.push((
            heading("shortcutSheetCanvas", "Canvas and selection"),
            take(&|_, _| true),
        ));
        groups.push((heading("shortcutSheetVectorEdit", "Vector edit mode"), path));
        groups.retain(|(_, ids)| !ids.is_empty());
        groups
    }

    fn key_row(&self, map: &KeyMap, id: &str, board: bool) -> Row {
        let keys = map.keys(id);
        let mut row = Row {
            id: id.to_owned(),
            label: self.key_command_label(id),
            combos: caps(&listed(map, id, keys)),
            spoken: spoken(&listed(map, id, keys)),
            changed: map.changed(id),
            ..Row::default()
        };
        if row.changed {
            let before = spoken(&listed(map, id, map.default_keys(id)));
            let before = if before.is_empty() { none() } else { &before };
            row.detail = fill(native("changedFrom"), &[("keys", before)]);
        } else if board {
            row.detail = native("boardsOnly").to_owned();
        }
        match &self.keymap.asking {
            Asking::Keys { id: asked, refused } if asked == id => {
                row.recording = true;
                if !refused.is_empty() {
                    row.refused = true;
                    row.detail.clone_from(refused);
                }
            }
            Asking::Taken { id: asked, keys } if asked == id => {
                let owners = map.owners(id, keys);
                let taken: Vec<KeyCombo> = keys
                    .iter()
                    .filter(|key| owners.iter().any(|owner| map.keys(owner).contains(key)))
                    .cloned()
                    .collect();
                let names: Vec<String> = owners
                    .iter()
                    .map(|owner| self.key_command_label(owner))
                    .collect();
                row.taken = true;
                row.detail = fill(
                    native("keysTaken"),
                    &[("keys", &spoken(&taken)), ("command", &names.join(", "))],
                );
                row.keep = if row.spoken.is_empty() {
                    tr("common", "cancel", "Cancel").to_owned()
                } else {
                    fill(native("keepKeys"), &[("keys", &row.spoken)])
                };
                row.take = fill(native("useKeysHere"), &[("keys", &spoken(keys))]);
            }
            _ => {}
        }
        row
    }

    /// The rows the search and the filter leave.
    fn shown_key_groups(&self) -> Vec<Group> {
        let map = current();
        let state = &self.keymap;
        let boards: Vec<&str> = key_commands(key_platform())
            .iter()
            .filter(|command| command.place == KeyPlace::Board)
            .map(|command| command.id.as_str())
            .collect();
        let mut groups: Vec<Group> = self
            .key_groups()
            .into_iter()
            .map(|(title, ids)| Group {
                title,
                rows: ids
                    .into_iter()
                    .map(|id| self.key_row(&map, id, boards.contains(&id)))
                    .collect(),
            })
            .collect();
        groups.push(Group {
            title: native("fixedKeys").to_owned(),
            rows: fixed_rows(),
        });
        // The row being changed stays, whatever its new keys are.
        let asked = |row: &Row| row.recording || row.taken;
        for group in &mut groups {
            group.rows.retain(|row| {
                asked(row)
                    || match state.filter {
                        Filter::All => true,
                        Filter::Changed => row.changed,
                        Filter::WithoutKeys => !row.fixed && row.combos.is_empty(),
                    }
            });
        }
        let query = state.query.trim().to_lowercase();
        // One letter is also a key: its own command comes alone.
        let one = (query.chars().count() == 1).then(|| query.to_uppercase());
        let has = |row: &Row, keys: &str| row.combos.iter().any(|caps| caps.concat() == keys);
        let pressed = state
            .pressed
            .as_ref()
            .map(|key| caps_of(key).concat())
            .or_else(|| {
                one.filter(|key| {
                    groups
                        .iter()
                        .any(|group| group.rows.iter().any(|row| has(row, key)))
                })
            });
        if !query.is_empty() || pressed.is_some() {
            for group in &mut groups {
                if pressed.is_none() && group.title.to_lowercase().contains(&query) {
                    continue;
                }
                group.rows.retain(|row| {
                    asked(row)
                        || match &pressed {
                            Some(keys) => has(row, keys),
                            None => {
                                row.label.to_lowercase().contains(&query)
                                    || row.spoken.to_lowercase().contains(&query)
                            }
                        }
                });
            }
        }
        groups.retain(|group| !group.rows.is_empty());
        groups
    }

    /// The command that has `key`, among those the page lists.
    fn command_of(&self, map: &KeyMap, key: &KeyCombo) -> Option<&'static str> {
        key_commands(key_platform())
            .iter()
            .filter(|command| command.place != KeyPlace::Path && self.runs_key_command(&command.id))
            .map(|command| command.id.as_str())
            .find(|id| map.keys(id).contains(key))
    }

    /// The drawn keyboard: which letters have a command under the held modifiers.
    fn refresh_key_board(&self, ui: &ShortcutUi) {
        let map = current();
        let held = self.keymap.held;
        let asked = match &self.keymap.asking {
            Asking::Nothing => None,
            Asking::Keys { id, .. } | Asking::Taken { id, .. } => Some(id.as_str()),
        };
        let rows: Vec<BoardRowData> = BOARD
            .iter()
            .map(|letters| {
                let keys: Vec<BoardKeyData> = letters
                    .chars()
                    .map(|letter| {
                        let key = board_combo(letter, held);
                        let command = self.command_of(&map, &key);
                        BoardKeyData {
                            cap: letter.to_string().into(),
                            label: command
                                .map(|id| self.key_command_label(id))
                                .unwrap_or_default()
                                .into(),
                            icon: command.map(command_icon).unwrap_or_default(),
                            taken: command.is_some(),
                            lit: (command.is_some() && command == asked)
                                || self.keymap.pressed.as_ref() == Some(&key),
                        }
                    })
                    .collect();
                BoardRowData {
                    keys: ModelRc::new(VecModel::from(keys)),
                }
            })
            .collect();
        ui.set_board(ModelRc::new(VecModel::from(rows)));
        let mac = cfg!(target_os = "macos");
        let holds: Vec<SharedString> = HOLDS
            .iter()
            .map(|(command, shift, option)| {
                let signs: Vec<&str> = [
                    (*shift, if mac { "⇧" } else { "Shift" }),
                    (*command, if mac { "⌘" } else { "Ctrl" }),
                    (*option, if mac { "⌥" } else { "Alt" }),
                ]
                .into_iter()
                .filter_map(|(held, sign)| held.then_some(sign))
                .collect();
                signs.join(if mac { "" } else { "+" }).into()
            })
            .collect();
        ui.set_holds(ModelRc::new(VecModel::from(holds)));
        ui.set_held(held as i32);
    }

    /// The drawn keyboard is held with other modifiers.
    fn hold_board(&mut self, held: usize) {
        self.keymap.held = held.min(HOLDS.len() - 1);
        self.refresh_shortcut_page();
    }

    /// A key of the drawn keyboard: its command is searched for, or, while a command waits for new keys, gets it.
    fn board_pressed(&mut self, cap: &str) {
        let Some(letter) = cap.chars().next() else {
            return;
        };
        let key = board_combo(letter, self.keymap.held);
        if let Asking::Keys { id, .. } = self.keymap.asking.clone() {
            self.ask_for_keys(&id, vec![key]);
            return;
        }
        let shown = printed(&key);
        self.set_shortcut_query(&shown);
        self.keymap.query = shown;
        self.keymap.pressed = Some(key);
        self.refresh_shortcut_page();
    }

    /// Writes the page. Rows that stay keep their element, and with it the focus.
    pub(super) fn refresh_shortcut_page(&self) {
        let Some(window) = self.window() else { return };
        let menu = window.global::<MenuModel>();
        menu.set_listening(self.keymap.listening());
        menu.set_recording(self.keymap.recording());
        if !self.shortcut_page_is_shown() {
            return;
        }
        let ui = window.global::<ShortcutUi>();
        ui.set_filter(self.keymap.filter.label().into());
        ui.set_any_changed(!current().is_default());
        let removes = native("backspaceRemoves");
        ui.set_backspace_removes(if cfg!(target_os = "macos") {
            removes.into()
        } else {
            // Japanese and Chinese write no space after the sign.
            removes.replace('⌫', "Backspace").into()
        });
        self.refresh_key_board(&ui);
        let groups = self.shown_key_groups();
        let mut shown = self.keymap.shown.borrow_mut();
        let ids = |groups: &[Group]| -> Vec<(String, Vec<(String, String)>)> {
            groups
                .iter()
                .map(|group| {
                    let rows = group.rows.iter();
                    let rows = rows
                        .map(|row| (row.id.clone(), row.label.clone()))
                        .collect();
                    (group.title.clone(), rows)
                })
                .collect()
        };
        let model = ui.get_groups();
        if model.row_count() == groups.len() && ids(&shown) == ids(&groups) {
            for (at, (before, now)) in shown.iter().zip(&groups).enumerate() {
                let Some(rows) = model.row_data(at).map(|group| group.rows) else {
                    continue;
                };
                for (at, (before, now)) in before.rows.iter().zip(&now.rows).enumerate() {
                    if before != now {
                        rows.set_row_data(at, row_data(now));
                    }
                }
            }
        } else {
            let data: Vec<KeyGroupData> = groups
                .iter()
                .map(|group| {
                    let rows: Vec<KeyRowData> = group.rows.iter().map(row_data).collect();
                    KeyGroupData {
                        title: group.title.as_str().into(),
                        icons: true,
                        rows: ModelRc::new(VecModel::from(rows)),
                    }
                })
                .collect();
            ui.set_groups(ModelRc::new(VecModel::from(data)));
        }
        *shown = groups;
    }

    /// The window closed its Settings: the page forgets what it was asked.
    pub(super) fn close_shortcut_page(&mut self) {
        self.keymap = KeymapUi {
            seen: Rc::clone(&self.keymap.seen),
            ..KeymapUi::default()
        };
        if let Some(window) = self.window() {
            let ui = window.global::<ShortcutUi>();
            ui.set_query(SharedString::default());
            ui.set_groups(ModelRc::default());
        }
        self.refresh_shortcut_page();
    }

    fn record_keys(&mut self, id: &str) {
        self.keymap.asking = Asking::Keys {
            id: id.to_owned(),
            refused: String::new(),
        };
        self.refresh_shortcut_page();
    }

    /// A key while the page waits for the new keys of a command.
    fn recorded(&mut self, event: &KeyEvent) {
        let Asking::Keys { id, .. } = self.keymap.asking.clone() else {
            return;
        };
        if matches!(event.key.as_str(), "Shift" | "Control" | "Alt" | "Meta") {
            return;
        }
        let key = KeyCombo::of(event, key_platform());
        if key.as_ref().is_some_and(KeyCombo::plain) {
            match event.code.as_str() {
                "Escape" => {
                    self.keymap.asking = Asking::Nothing;
                    self.refresh_shortcut_page();
                    return;
                }
                "Backspace" => {
                    self.keymap.asking = Asking::Nothing;
                    self.give_keys(&id, Vec::new());
                    return;
                }
                _ => {}
            }
        }
        let refused = match &key {
            None => native("keyUnknown").to_owned(),
            Some(key) => {
                // Alone, the Super or Windows key is the desktop's.
                let desktop = !cfg!(target_os = "macos") && key.control && !key.command;
                let shown = if desktop {
                    key.caps(shortcut_platform()).join("+")
                } else {
                    printed(key)
                };
                let slots = [("keys", shown.as_str())];
                match key.refusal().or(desktop.then_some(KeyRefusal::System)) {
                    Some(KeyRefusal::System) => fill(native("keyOfSystem"), &slots),
                    Some(KeyRefusal::Typing) => fill(native("keyOfTyping"), &slots),
                    None => String::new(),
                }
            }
        };
        match key {
            Some(key) if refused.is_empty() => self.ask_for_keys(&id, vec![key]),
            _ => {
                self.keymap.asking = Asking::Keys { id, refused };
                self.refresh_shortcut_page();
            }
        }
    }

    /// Gives `keys` to `id`, or asks first when another command has one of them.
    fn ask_for_keys(&mut self, id: &str, keys: Vec<KeyCombo>) {
        if current().owners(id, &keys).is_empty() {
            self.keymap.asking = Asking::Nothing;
            self.give_keys(id, keys);
        } else {
            self.keymap.asking = Asking::Taken {
                id: id.to_owned(),
                keys,
            };
            self.refresh_shortcut_page();
        }
    }

    fn give_keys(&mut self, id: &str, keys: Vec<KeyCombo>) {
        let mut map = (*current()).clone();
        map.give(id, keys);
        self.set_keymap(map);
        self.refresh_shortcut_page();
    }

    fn reset_keys(&mut self, id: &str) {
        let keys = current().default_keys(id).to_vec();
        self.ask_for_keys(id, keys);
    }

    fn answer_taken(&mut self, take: bool) {
        let Asking::Taken { id, keys } = self.keymap.asking.clone() else {
            return;
        };
        self.keymap.asking = Asking::Nothing;
        // The answers go; the row's keys, which come back, take the focus.
        if let Some(window) = self.window() {
            window
                .global::<ShortcutUi>()
                .set_return_to(id.as_str().into());
        }
        if take {
            self.give_keys(&id, keys);
        } else {
            self.refresh_shortcut_page();
        }
    }

    /// Reset all, in the head of the page: asks first.
    pub(super) fn ask_reset_shortcuts(&mut self) {
        if current().is_default() {
            return;
        }
        self.keymap.asking = Asking::Nothing;
        self.refresh_shortcut_page();
        self.ask(Question {
            kind: QuestionKind::ResetShortcuts,
            heading: native("resetShortcutsHeading").to_owned(),
            description: native("resetShortcutsDetail").to_owned(),
            aside: String::new(),
            cancel: tr("common", "cancel", "Cancel").to_owned(),
            confirm: native("resetAll").to_owned(),
            danger: true,
            close_like: false,
        });
    }

    pub(super) fn answer_reset_shortcuts(&mut self, reset: bool) {
        if reset {
            self.set_keymap(KeyMap::new(key_platform()));
            self.refresh_shortcut_page();
        }
        if self.settings_is_open()
            && let Some(window) = self.window()
        {
            window.invoke_focus_settings();
        }
    }

    /// The filter's choices over its field.
    pub(super) fn open_shortcut_filter(&mut self, place: (f32, f32, f32)) {
        let options = Filter::EVERY
            .iter()
            .map(|filter| (filter.id().to_owned(), filter.label().to_owned()))
            .collect();
        self.show_menu(
            FILTER_LIST,
            native("showShortcuts"),
            options,
            Some(self.keymap.filter.id().to_owned()),
            Vec::new(),
            place,
        );
    }

    pub(super) fn pick_shortcut_filter(&mut self, value: &str) {
        if let Some(filter) = Filter::EVERY
            .into_iter()
            .find(|filter| filter.id() == value)
        {
            self.keymap.filter = filter;
            self.refresh_shortcut_page();
        }
    }

    fn search_shortcuts(&mut self, query: &str) {
        self.keymap.pressed = None;
        self.keymap.query = query.to_owned();
        if let Some(window) = self.window() {
            window
                .global::<ShortcutUi>()
                .set_return_to(SharedString::default());
        }
        self.refresh_shortcut_page();
    }

    /// A key in the search field: keys with ⌘, ⌃ or ⌥ and function keys are searched for, the
    /// others type. The field keeps its own editing keys while it holds text.
    fn search_key(&mut self, event: &KeyEvent) -> bool {
        let Some(key) = KeyCombo::of(event, key_platform()) else {
            return false;
        };
        let held = self.keymap.pressed.is_some();
        if key.plain() && ((event.code == "Escape" && !self.keymap.query.is_empty()) || held) {
            self.set_shortcut_query("");
            self.search_shortcuts("");
            // What is typed next starts a new search.
            return matches!(event.code.as_str(), "Escape" | "Backspace");
        }
        let function = event.code.len() > 1
            && event.code.starts_with('F')
            && event.code[1..].bytes().all(|byte| byte.is_ascii_digit());
        if key.types() && !key.option && !function {
            return false;
        }
        let edits = key.command
            && !key.option
            && !key.control
            && match event.code.as_str() {
                "KeyV" => !key.shift,
                "KeyA" | "KeyC" | "KeyX" | "KeyZ" => !held && !self.keymap.query.is_empty(),
                code => code.starts_with("Arrow") || code == "Backspace",
            };
        if edits || event.code.starts_with("Arrow") || event.code == "Backspace" {
            return false;
        }
        let shown = printed(&key);
        self.set_shortcut_query(&shown);
        self.keymap.query = shown;
        self.keymap.pressed = Some(key);
        self.refresh_shortcut_page();
        true
    }

    fn set_shortcut_query(&self, query: &str) {
        if let Some(window) = self.window() {
            window.global::<ShortcutUi>().set_query(query.into());
        }
    }

    fn show_all_shortcuts(&mut self) {
        self.keymap.filter = Filter::All;
        self.set_shortcut_query("");
        self.search_shortcuts("");
    }

    /// Opens Settings on the Shortcuts page.
    pub fn open_shortcut_settings(&mut self) {
        self.open_settings_at(super::settings::SettingsPage::Shortcuts);
    }
}

/// The keys of `id` a list shows: ⇧⌘= is the ⌘+ that ⌘= stands for.
fn listed(map: &KeyMap, id: &str, keys: &[KeyCombo]) -> Vec<KeyCombo> {
    let alias = |key: &KeyCombo| {
        id == "zoom-in" && !map.changed(id) && key.shift && key.command && key.code == "Equal"
    };
    keys.iter().filter(|key| !alias(key)).cloned().collect()
}

pub(super) fn install(window: &MainWindow, shell: &Rc<RefCell<Shell>>) {
    let weak = Rc::downgrade(shell);
    // A row can lose the focus while the shell is at work on it.
    let with = move |f: &mut dyn FnMut(&mut Shell)| {
        if let Some(shell) = weak.upgrade()
            && let Ok(mut shell) = shell.try_borrow_mut()
        {
            f(&mut shell);
        }
    };
    let ui = window.global::<ShortcutUi>();
    {
        let with = with.clone();
        ui.on_query_edited(move |query| with(&mut |shell| shell.search_shortcuts(&query)));
    }
    {
        let with = with.clone();
        ui.on_query_key(move |text, control, alt, shift, meta| {
            let event = key_event(&text, control, alt, shift, meta, false);
            let mut searched = false;
            with(&mut |shell| searched = shell.search_key(&event));
            searched
        });
    }
    {
        let with = with.clone();
        ui.on_searching(move |on| {
            with(&mut |shell| {
                shell.keymap.searching = on;
                shell.refresh_shortcut_page();
            });
        });
    }
    {
        let with = with.clone();
        ui.on_show_all(move || with(&mut |shell| shell.show_all_shortcuts()));
    }
    {
        let with = with.clone();
        ui.on_record(move |id| with(&mut |shell| shell.record_keys(&id)));
    }
    {
        let with = with.clone();
        ui.on_pressed(move |text, control, alt, shift, meta| {
            let event = key_event(&text, control, alt, shift, meta, false);
            with(&mut |shell| shell.recorded(&event));
        });
    }
    {
        let with = with.clone();
        ui.on_left(move |id| {
            with(&mut |shell| {
                if matches!(&shell.keymap.asking, Asking::Keys { id: asked, .. } if asked.as_str() == id.as_str()) {
                    shell.keymap.asking = Asking::Nothing;
                    shell.refresh_shortcut_page();
                }
            });
        });
    }
    {
        let with = with.clone();
        ui.on_reset(move |id| with(&mut |shell| shell.reset_keys(&id)));
    }
    {
        let with = with.clone();
        ui.on_keep(move || with(&mut |shell| shell.answer_taken(false)));
    }
    {
        let with = with.clone();
        ui.on_take(move || with(&mut |shell| shell.answer_taken(true)));
    }
    {
        let with = with.clone();
        ui.on_hold(move |held| with(&mut |shell| shell.hold_board(held.max(0) as usize)));
    }
    {
        let with = with.clone();
        ui.on_board_pressed(move |cap| with(&mut |shell| shell.board_pressed(&cap)));
    }
    ui.on_reset_all(move || with(&mut |shell| shell.ask_reset_shortcuts()));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_written_for_a_mac_are_written_as_the_system_does() {
        for (mac, linux) in [
            ("⌘K", "Ctrl+K"),
            ("⇧⌘K", "Ctrl+Shift+K"),
            ("⌥1", "Alt+1"),
            ("⌘-", "Ctrl+-"),
            ("⇧'", "Shift+'"),
            ("V", "V"),
            ("⌫", "Backspace"),
            ("⌦", "Delete"),
            ("⌥⌦", "Alt+Delete"),
            ("Ctrl+Alt+Enter", "Ctrl+Alt+Enter"),
        ] {
            assert_eq!(in_system_words(mac, ShortcutPlatform::Linux), linux);
            assert_eq!(in_system_words(mac, ShortcutPlatform::Mac), mac);
        }
    }

    #[test]
    fn the_drawn_keyboard_knows_the_taken_keys() {
        let map = KeyMap::new(key_platform());
        let has =
            |id: &str, letter: char, held: usize| map.keys(id).contains(&board_combo(letter, held));
        assert!(has("tool-RECTANGLE", 'R', 0));
        assert!(
            !has("tool-RECTANGLE", 'R', 1),
            "held with ⌘ it is another key"
        );
        assert!(has("selection.duplicate", 'D', 1));
        assert!(has("tool-SECTION", 'S', 2));
    }
}
