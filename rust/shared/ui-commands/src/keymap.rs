//! The keys of every command, in one place: what each has by default (read from the menu schema,
//! the shortcut registry and the tool maps) and what the user changed. The menu bar, the canvas
//! keys, the tooltips and the shortcut lists all ask a [`KeyMap`].

use std::collections::BTreeMap;
use std::sync::OnceLock;

use serde_json::{Map, Value};

use super::commands::editor_command_metadata;
use super::registry::{
    KeyEvent, KeyPlatform, ShortcutAction, TOOL_SHORTCUTS_BOARD, TOOL_SHORTCUTS_DESIGN,
    profile_facts, shortcut_code, shortcut_definitions,
};
use super::schema::{MenuEntry, app_menu_schema};
use super::tokens::{ShortcutPlatform, platform_shortcut, second_control, shown_shortcut};

/// One key with the modifiers held, by their macOS names; `command` is Ctrl elsewhere.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct KeyCombo {
    pub command: bool,
    pub control: bool,
    pub option: bool,
    pub shift: bool,
    /// The key's code on the US layout (`KeyK`, `Digit1`, `BracketLeft`, `Enter`).
    pub code: String,
}

/// Why a key cannot be a shortcut.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyRefusal {
    /// The system, or every app, uses it (⌘Q).
    System,
    /// Typing, the focus or the canvas needs it (Return, arrows, digits).
    Typing,
}

/// A key's code, the character it types alone where it types one, and the glyph a Mac shows.
const NAMED_KEYS: &[(&str, &str, &str)] = &[
    ("Minus", "-", "-"),
    ("Equal", "=", "="),
    ("BracketLeft", "[", "["),
    ("BracketRight", "]", "]"),
    ("Backslash", "\\", "\\"),
    ("Semicolon", ";", ";"),
    ("Quote", "'", "'"),
    ("Comma", ",", ","),
    ("Period", ".", "."),
    ("Slash", "/", "/"),
    ("Backquote", "`", "`"),
    ("Enter", "↩", "↩"),
    ("Enter", "↵", "↩"),
    ("Enter", "Return", "↩"),
    ("Backspace", "⌫", "⌫"),
    ("Delete", "⌦", "⌦"),
    ("Tab", "⇥", "⇥"),
    ("PageUp", "⇞", "⇞"),
    ("PageDown", "⇟", "⇟"),
    ("Escape", "Esc", "Esc"),
    ("Space", " ", "Space"),
    ("Home", "↖", "↖"),
    ("End", "↘", "↘"),
    ("ArrowLeft", "←", "←"),
    ("ArrowRight", "→", "→"),
    ("ArrowUp", "↑", "↑"),
    ("ArrowDown", "↓", "↓"),
];

fn key_code(key: &str) -> Option<String> {
    let mut chars = key.chars();
    if let (Some(ch), None) = (chars.next(), chars.next()) {
        if ch.is_ascii_alphabetic() {
            return Some(format!("Key{}", ch.to_ascii_uppercase()));
        }
        if ch.is_ascii_digit() {
            return Some(format!("Digit{ch}"));
        }
    }
    if let Some((code, ..)) = NAMED_KEYS
        .iter()
        .find(|(code, typed, _)| *code == key || *typed == key)
    {
        return Some((*code).to_owned());
    }
    let known = match (key.strip_prefix("Key"), key.strip_prefix("Digit")) {
        (Some(letter), _) => letter.len() == 1 && letter.as_bytes()[0].is_ascii_uppercase(),
        (_, Some(digit)) => digit.len() == 1 && digit.as_bytes()[0].is_ascii_digit(),
        _ => key
            .strip_prefix('F')
            .and_then(|number| number.parse::<u8>().ok())
            .is_some_and(|number| (1..=24).contains(&number)),
    };
    known.then(|| key.to_owned())
}

impl KeyCombo {
    /// Reads a registry binding (`$mod+Shift+KeyK`), a menu token (`MOD+SHIFT+K`) or an
    /// accelerator (`Ctrl+Tab`).
    pub fn parse(text: &str, platform: KeyPlatform) -> Option<Self> {
        let (modifiers, key) = text.rsplit_once('+').unwrap_or(("", text));
        let mut combo = Self::default();
        let mac = platform == KeyPlatform::Mac;
        // Ctrl is the command key off macOS; beside it `Control` is how this type spells the Super or Windows key.
        let both = modifiers
            .split('+')
            .any(|part| matches!(part, "$mod" | "MOD" | "CmdOrCtrl"));
        for modifier in modifiers.split('+').filter(|part| !part.is_empty()) {
            match modifier {
                "Meta" if !mac => combo.control = true,
                "$mod" | "MOD" | "CmdOrCtrl" | "Meta" => combo.command = true,
                "Control" | "CTRL" | "Ctrl" if mac || both => combo.control = true,
                "Control" | "CTRL" | "Ctrl" => combo.command = true,
                "Alt" | "ALT" => combo.option = true,
                "Shift" | "SHIFT" => combo.shift = true,
                _ => return None,
            }
        }
        if key == "?" {
            combo.shift = true;
            combo.code = "Slash".to_owned();
        } else {
            combo.code = key_code(key)?;
        }
        Some(combo)
    }

    /// The key and modifiers of a key press; `None` for a modifier alone and for a key the US
    /// layout does not have.
    pub fn of(event: &KeyEvent, platform: KeyPlatform) -> Option<Self> {
        let mac = platform == KeyPlatform::Mac;
        Some(Self {
            command: if mac { event.meta_key } else { event.ctrl_key },
            control: if mac { event.ctrl_key } else { event.meta_key },
            option: event.alt_key,
            shift: event.shift_key,
            code: key_code(&shortcut_code(&event.key, &event.code))?,
        })
    }

    fn joined(&self, names: [&str; 4], key: &str) -> String {
        let held = [self.command, self.control, self.option, self.shift];
        let mut text = String::new();
        for (name, _) in names.iter().zip(held).filter(|(_, held)| *held) {
            text.push_str(name);
            text.push('+');
        }
        text + key
    }

    fn glyph(&self) -> &str {
        NAMED_KEYS
            .iter()
            .find(|(code, ..)| *code == self.code)
            .map(|(.., glyph)| *glyph)
            .or_else(|| self.code.strip_prefix("Key"))
            .or_else(|| self.code.strip_prefix("Digit"))
            .unwrap_or(&self.code)
    }

    /// ⇧/, which every list calls by what it types.
    fn types_question_mark(&self) -> bool {
        self.shift && self.types() && !self.option && self.code == "Slash"
    }

    /// The registry's spelling, which is also how a changed key is stored.
    pub fn binding(&self) -> String {
        self.joined(["$mod", "Control", "Alt", "Shift"], &self.code)
    }

    /// The menu's spelling (`MOD+SHIFT+K`).
    pub fn token(&self) -> String {
        if self.types_question_mark() {
            return "?".to_owned();
        }
        self.joined(["MOD", "CTRL", "ALT", "SHIFT"], self.glyph())
    }

    /// The accelerator's spelling (`CmdOrCtrl+Shift+K`); `None` for a key a menu cannot have.
    pub fn accelerator(&self) -> Option<String> {
        let key = match self.code.as_str() {
            "Home" | "End" | "Space" => return None,
            "Enter" | "Backspace" | "Delete" | "Tab" | "PageUp" | "PageDown" => &self.code,
            code if code.starts_with("Arrow") => return None,
            _ => self.glyph(),
        };
        Some(self.joined(["CmdOrCtrl", "Ctrl", "Alt", "Shift"], key))
    }

    /// As the platform prints it (`⇧⌘K`).
    pub fn shown(&self, platform: ShortcutPlatform) -> String {
        shown_shortcut(Some(&self.token()), platform).unwrap_or_default()
    }

    /// [`Self::shown`] as one text per key cap.
    pub fn caps(&self, platform: ShortcutPlatform) -> Vec<String> {
        if self.types_question_mark() {
            return vec!["?".to_owned()];
        }
        let order = if platform == ShortcutPlatform::Mac {
            [
                (self.control, "CTRL"),
                (self.option, "ALT"),
                (self.shift, "SHIFT"),
                (self.command, "MOD"),
            ]
        } else {
            [
                (self.command, "MOD"),
                (self.control, "CTRL"),
                (self.option, "ALT"),
                (self.shift, "SHIFT"),
            ]
        };
        order
            .into_iter()
            .filter(|(held, _)| *held)
            .map(|(_, modifier)| modifier)
            .chain([self.glyph()])
            .filter_map(|part| match second_control(platform) {
                Some(name) if part == "CTRL" => Some(name.to_owned()),
                _ => shown_shortcut(Some(part), platform),
            })
            .collect()
    }

    /// Neither ⌘ nor ⌃: a text field needs it to type.
    pub fn types(&self) -> bool {
        !self.command && !self.control
    }

    /// No modifier at all.
    pub fn plain(&self) -> bool {
        self.types() && !self.option && !self.shift
    }

    /// Why this key cannot be given to a command.
    pub fn refusal(&self) -> Option<KeyRefusal> {
        let only_command = self.command && !self.control && !self.option && !self.shift;
        let code = self.code.as_str();
        let system = match code {
            "KeyQ" => self.command,
            // ⇧⌘H and ⌥⌘M are commands of this app.
            "KeyH" => self.command && !self.shift && !self.control,
            "KeyM" | "Comma" => only_command,
            "Tab" | "Space" => self.command || (code == "Space" && !self.types()),
            "Escape" => !self.plain(),
            "Backquote" => self.command,
            "Digit3" | "Digit4" | "Digit5" => self.command && self.shift,
            _ => false,
        };
        if system {
            return Some(KeyRefusal::System);
        }
        let typing = match code {
            "Escape" | "Space" => true,
            "Enter" | "Tab" | "Home" | "End" | "Backspace" => self.types() && !self.option,
            _ if code.starts_with("Arrow") => true,
            _ if code.starts_with("Digit") => self.plain(),
            _ => false,
        };
        typing.then_some(KeyRefusal::Typing)
    }
}

/// Where a command's key works: two commands that never listen at the same time may share one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyPlace {
    Everywhere,
    /// A tool only a design has.
    Design,
    /// A tool only a board has.
    Board,
    /// While a path is edited, where these keys go first.
    Path,
}

impl KeyPlace {
    fn meets(self, other: Self) -> bool {
        match (self, other) {
            (Self::Path, _) | (_, Self::Path) => self == other,
            (Self::Design, Self::Board) | (Self::Board, Self::Design) => false,
            _ => true,
        }
    }
}

/// A command whose keys can be changed.
#[derive(Clone, Debug, PartialEq)]
pub struct KeyCommand {
    /// The id its row has in the shortcut sheet: a menu item's, `tool-RECTANGLE`, …
    pub id: String,
    pub place: KeyPlace,
    pub defaults: Vec<KeyCombo>,
}

/// The tools without a key of their own.
const TOOLS_WITHOUT_KEYS: &[&str] = &["POLYGON", "STAR"];
/// Commands only the context menu has.
const COMMANDS_WITHOUT_KEYS: &[&str] = &[
    "copy-as-text",
    "copy-as-svg",
    "copy-as-jsx",
    "copy-as-html",
    "copy-node-id",
    "copy-xpath",
    "paste-as-text",
    "paste-as-code",
];
/// The app asks for these itself, before the registry (`Shell::key_pressed`).
const ASKED_BY_THE_APP: &[&str] = &[
    "copy",
    "cut",
    "paste",
    "command-palette",
    "vector-cut-tool",
    "vector-join",
    "view-layers-panel",
    "view-properties-panel",
];
/// Its key off macOS is that of Paste properties, which keeps it.
pub fn gives_up_its_key(id: &str, platform: KeyPlatform) -> bool {
    platform == KeyPlatform::Other && id == "selection.distributeVertical"
}

/// Menu items whose key is every app's, and those the native app does not have: `menu::REMOVED` of
/// the desktop app and `save-version`.
const LEFT_OUT: &[&str] = &[
    "settings",
    "quit",
    "save-version",
    "view-multiplayer-cursors",
    "export-video",
    "insert-script",
    "goodies",
    "dev-tools",
    "profiler",
    "view-shader-mode",
    "present",
    "save-to",
];

/// The command a registry shortcut belongs to.
fn command_of(action: &ShortcutAction) -> Option<&'static str> {
    Some(match action {
        ShortcutAction::Command(id) => id,
        ShortcutAction::Align { axis, edge } => match (*axis, *edge) {
            ("horizontal", "min") => "arrange.align-left",
            ("horizontal", "center") => "arrange.align-center",
            ("horizontal", "max") => "arrange.align-right",
            ("vertical", "min") => "arrange.align-top",
            ("vertical", "center") => "arrange.align-middle",
            ("vertical", "max") => "arrange.align-bottom",
            _ => return None,
        },
        ShortcutAction::SmartDelete(_) => "selection.delete",
        ShortcutAction::ZoomIn => "zoom-in",
        ShortcutAction::ZoomOut => "zoom-out",
        ShortcutAction::CreateTab => "new",
        ShortcutAction::OpenNewFileTab => "new-tab",
        ShortcutAction::CloseActiveTab => "close",
        ShortcutAction::SwitchAdjacentTab(step) if *step > 0 => "next-tab",
        ShortcutAction::SwitchAdjacentTab(_) => "previous-tab",
        ShortcutAction::OpenFileDialog => "open",
        ShortcutAction::Save => "save",
        ShortcutAction::SaveAs => "save-as",
        ShortcutAction::ExportSelectionPng => "export-selection",
        ShortcutAction::CopyProperties => "copy-properties",
        ShortcutAction::PasteProperties => "paste-properties",
        ShortcutAction::PasteToReplace => "paste-to-replace",
        ShortcutAction::PasteToReplaceInInstance => "replace-in-instance",
        ShortcutAction::CopyAsPng => "copy-as-png",
        ShortcutAction::RemoveAutoLayout => "remove-auto-layout",
        ShortcutAction::ToggleAutoLayout => "selection.wrapInAutoLayout",
        ShortcutAction::FindLayers => "find-layers",
        ShortcutAction::ToggleRulers => "view-rulers",
        ShortcutAction::ToggleLayoutGrids => "view-layout-grids",
        ShortcutAction::TogglePixelGrid => "view-pixel-grid",
        ShortcutAction::TogglePixelGridSnap => "snap-pixel-grid",
        ShortcutAction::ToggleComments => "view-comments",
        ShortcutAction::ToggleUi => "toggle-ui",
        // Present went into Preview, which has both keys.
        ShortcutAction::TogglePreview | ShortcutAction::Present => "toggle-preview",
        ShortcutAction::RenameSelection => "selection.rename",
        ShortcutAction::PlaceImage => "place-image",
        ShortcutAction::OpenShortcutSheet => "keyboard-shortcuts",
        ShortcutAction::Action(_)
        | ShortcutAction::OpacityDigit(_)
        | ShortcutAction::OpenSettings
        | ShortcutAction::ToggleAi
        | ShortcutAction::ToggleMultiplayerCursors
        | ShortcutAction::SaveVersion
        | ShortcutAction::SelectNextSibling
        | ShortcutAction::SelectPreviousSibling => return None,
    })
}

struct Catalogue {
    platform: KeyPlatform,
    commands: Vec<KeyCommand>,
}

impl Catalogue {
    fn add(&mut self, id: &str, place: KeyPlace, keys: &[&str]) {
        let platform = self.platform;
        let at = self
            .commands
            .iter()
            .position(|command| command.id == id)
            .unwrap_or_else(|| {
                self.commands.push(KeyCommand {
                    id: id.to_owned(),
                    place,
                    defaults: Vec::new(),
                });
                self.commands.len() - 1
            });
        let command = &mut self.commands[at];
        if command.place != place {
            // A tool of designs and of boards.
            command.place = KeyPlace::Everywhere;
        }
        if gives_up_its_key(id, platform) {
            return;
        }
        for combo in keys.iter().filter_map(|key| KeyCombo::parse(key, platform)) {
            if !command.defaults.contains(&combo) {
                command.defaults.push(combo);
            }
        }
    }

    fn add_menu(&mut self, entries: &[MenuEntry]) {
        let platform = match self.platform {
            KeyPlatform::Mac => ShortcutPlatform::Mac,
            KeyPlatform::Other => ShortcutPlatform::Linux,
        };
        for entry in entries {
            let Some(id) = entry.id.as_deref() else {
                continue;
            };
            if LEFT_OUT.contains(&id) {
                continue;
            }
            let token = platform_shortcut(entry, platform)
                .or_else(|| entry.accelerator.clone())
                .or_else(|| {
                    let metadata = editor_command_metadata(entry.command.as_deref()?)?;
                    metadata.shortcut.map(str::to_owned)
                });
            if entry.sub.is_empty() || token.is_some() {
                let keys: Vec<&str> = token.as_deref().into_iter().collect();
                self.add(id, KeyPlace::Everywhere, &keys);
            }
            self.add_menu(&entry.sub);
        }
    }
}

fn catalogue(platform: KeyPlatform) -> Vec<KeyCommand> {
    let mut all = Catalogue {
        platform,
        commands: Vec::new(),
    };
    for (key, tool) in TOOL_SHORTCUTS_DESIGN {
        all.add(&format!("tool-{tool}"), KeyPlace::Design, &[key]);
    }
    for (key, tool) in TOOL_SHORTCUTS_BOARD {
        let id = format!("tool-{tool}");
        let known = all.commands.iter().any(|command| command.id == id);
        let place = if known {
            KeyPlace::Everywhere
        } else {
            KeyPlace::Board
        };
        all.add(&id, place, &[key]);
    }
    for tool in TOOLS_WITHOUT_KEYS {
        all.add(&format!("tool-{tool}"), KeyPlace::Design, &[]);
    }
    for group in app_menu_schema() {
        all.add_menu(&group.items);
    }
    for def in shortcut_definitions() {
        if let Some(id) = command_of(&def.action) {
            all.add(id, KeyPlace::Everywhere, &def.keys_for(platform));
        }
    }
    all.add("command-palette", KeyPlace::Everywhere, &["$mod+KeyK"]);
    // The panels at the left and at the right of the native app.
    all.add("view-layers-panel", KeyPlace::Everywhere, &["Alt+Digit1"]);
    all.add(
        "view-properties-panel",
        KeyPlace::Everywhere,
        &["Alt+Digit2"],
    );
    for id in COMMANDS_WITHOUT_KEYS {
        all.add(id, KeyPlace::Everywhere, &[]);
    }
    all.add("vector-cut-tool", KeyPlace::Path, &["KeyX"]);
    all.add("vector-join", KeyPlace::Path, &["$mod+KeyJ"]);
    all.commands
}

/// Every command whose keys can be changed, with its default keys.
pub fn key_commands(platform: KeyPlatform) -> &'static [KeyCommand] {
    static MAC: OnceLock<Vec<KeyCommand>> = OnceLock::new();
    static OTHER: OnceLock<Vec<KeyCommand>> = OnceLock::new();
    match platform {
        KeyPlatform::Mac => MAC.get_or_init(|| catalogue(platform)),
        KeyPlatform::Other => OTHER.get_or_init(|| catalogue(platform)),
    }
}

/// The keys in effect: the defaults and the user's changes. No two commands that listen at the
/// same time have the same key.
#[derive(Clone, Debug, PartialEq)]
pub struct KeyMap {
    platform: KeyPlatform,
    changed: BTreeMap<&'static str, Vec<KeyCombo>>,
}

impl KeyMap {
    pub fn new(platform: KeyPlatform) -> Self {
        Self {
            platform,
            changed: BTreeMap::new(),
        }
    }

    /// Reads what [`Self::write`] wrote. What does not fit is left out: an unknown command, a key
    /// that is none or may not be one, a key another command has.
    pub fn read(stored: &str, platform: KeyPlatform) -> Self {
        let mut map = Self::new(platform);
        let Ok(Value::Object(stored)) = serde_json::from_str::<Value>(stored) else {
            return map;
        };
        for (id, keys) in &stored {
            let Some(command) = map.command(id) else {
                continue;
            };
            let keys: Option<Vec<KeyCombo>> = keys.as_array().and_then(|keys| {
                keys.iter()
                    .map(|key| {
                        KeyCombo::parse(key.as_str()?, platform)
                            .filter(|key| key.refusal().is_none() || command.defaults.contains(key))
                    })
                    .collect()
            });
            if let Some(keys) = keys {
                map.put(command, keys);
            }
        }
        while let Some(id) = map
            .changed
            .iter()
            .find(|(id, keys)| !map.owners(id, keys).is_empty())
            .map(|(id, _)| *id)
        {
            map.changed.remove(id);
        }
        map
    }

    /// The changes as JSON: a command's id and its keys, none when it has no key any more.
    pub fn write(&self) -> String {
        let changed: Map<String, Value> = self
            .changed
            .iter()
            .map(|(id, keys)| {
                let keys = keys.iter().map(|key| key.binding().into()).collect();
                ((*id).to_owned(), Value::Array(keys))
            })
            .collect();
        Value::Object(changed).to_string()
    }

    fn command(&self, id: &str) -> Option<&'static KeyCommand> {
        key_commands(self.platform)
            .iter()
            .find(|command| command.id == id)
    }

    pub(super) fn platform(&self) -> KeyPlatform {
        self.platform
    }

    pub fn is_default(&self) -> bool {
        self.changed.is_empty()
    }

    /// Whether the user changed the keys of `id`.
    pub fn changed(&self, id: &str) -> bool {
        self.changed.contains_key(id)
    }

    /// Whether `id` is a command whose keys can be changed.
    pub fn knows(&self, id: &str) -> bool {
        self.command(id).is_some()
    }

    pub fn default_keys(&self, id: &str) -> &'static [KeyCombo] {
        self.command(id)
            .map_or(&[], |command| command.defaults.as_slice())
    }

    /// The keys of `id` now, the one the menu shows first.
    pub fn keys(&self, id: &str) -> &[KeyCombo] {
        match self.changed.get(id) {
            Some(keys) => keys,
            None => self.default_keys(id),
        }
    }

    /// Whether `event` is a key of `id`.
    pub fn is_key(&self, id: &str, event: &KeyEvent) -> bool {
        KeyCombo::of(event, self.platform).is_some_and(|combo| self.keys(id).contains(&combo))
    }

    /// Whether editing a path takes `key` before any other command.
    pub fn path_takes(&self, key: &KeyCombo) -> bool {
        key_commands(self.platform)
            .iter()
            .filter(|command| command.place == KeyPlace::Path)
            .any(|command| self.keys(&command.id).contains(key))
    }

    /// The other commands that have one of `keys` and listen where `id` does.
    pub fn owners(&self, id: &str, keys: &[KeyCombo]) -> Vec<&'static str> {
        let Some(place) = self.command(id).map(|command| command.place) else {
            return Vec::new();
        };
        key_commands(self.platform)
            .iter()
            .filter(|other| other.id != id && other.place.meets(place))
            .filter(|other| self.keys(&other.id).iter().any(|key| keys.contains(key)))
            .map(|other| other.id.as_str())
            .collect()
    }

    fn put(&mut self, command: &'static KeyCommand, keys: Vec<KeyCombo>) {
        if keys == command.defaults {
            self.changed.remove(command.id.as_str());
        } else {
            self.changed.insert(&command.id, keys);
        }
    }

    /// Gives `keys` to `id`, which loses those it had; a command that had one of them loses it.
    pub fn give(&mut self, id: &str, keys: Vec<KeyCombo>) {
        let Some(command) = self.command(id) else {
            return;
        };
        for owner in self.owners(id, &keys) {
            if let Some(owner) = self.command(owner) {
                let mut left = self.keys(&owner.id).to_vec();
                left.retain(|key| !keys.contains(key));
                self.put(owner, left);
            }
        }
        self.put(command, keys);
    }

    /// Every command has its default keys again.
    pub fn reset(&mut self) {
        self.changed.clear();
    }

    /// Whether a document of `kind` has the tool command `id`.
    pub fn has_tool(&self, id: &str, kind: &str) -> bool {
        self.command(id).is_some_and(|command| match command.place {
            KeyPlace::Design => kind == "design",
            KeyPlace::Board => kind == "board",
            _ => true,
        })
    }

    /// The keys of the tools a document of `kind` has, as [`profile_facts`] lists them.
    pub fn tool_keys(&self, kind: &str) -> Vec<(String, String)> {
        let own = |tool: &str| self.changed(&format!("tool-{tool}"));
        let mut keys: Vec<(String, String)> = profile_facts(kind, "design")
            .tool_keys
            .iter()
            .filter(|(_, tool)| !own(tool))
            .map(|(key, tool)| ((*key).to_owned(), (*tool).to_owned()))
            .collect();
        for (id, changed) in &self.changed {
            let Some(tool) = id.strip_prefix("tool-") else {
                continue;
            };
            if self.has_tool(id, kind) {
                keys.extend(changed.iter().map(|key| (key.binding(), tool.to_owned())));
            }
        }
        keys
    }

    /// The registry's shortcuts with the keys in effect: a changed command's own, given to its
    /// first shortcut, or to a new one when the registry has none for it.
    pub(super) fn bind(&self) -> Vec<(super::registry::ShortcutDef, Vec<String>)> {
        let mut bound: Vec<_> = shortcut_definitions()
            .into_iter()
            .map(|def| {
                let keys = def.keys_for(self.platform);
                (def, keys.into_iter().map(str::to_owned).collect::<Vec<_>>())
            })
            .collect();
        if self.is_default() {
            return bound;
        }
        let mut left: Vec<(&'static str, Vec<KeyCombo>)> = self
            .changed
            .iter()
            .filter(|(id, _)| {
                self.command(id)
                    .is_some_and(|command| command.place != KeyPlace::Path)
            })
            .map(|(id, keys)| (*id, keys.clone()))
            .collect();
        for (def, keys) in &mut bound {
            let id = command_of(&def.action);
            if id.is_some_and(|id| gives_up_its_key(id, self.platform) && !self.changed(id)) {
                keys.clear();
            }
            keys.retain(|key| {
                let Some(combo) = KeyCombo::parse(key, self.platform) else {
                    return true;
                };
                match left.iter_mut().find(|(own, _)| Some(*own) == id) {
                    Some((_, own)) => match own.iter().position(|key| *key == combo) {
                        Some(at) => {
                            own.remove(at);
                            true
                        }
                        None => false,
                    },
                    // A shortcut of no command here gives way.
                    None => !left.iter().any(|(_, keys)| keys.contains(&combo)),
                }
            });
        }
        for (id, keys) in left {
            if keys.is_empty() || id.starts_with("tool-") || ASKED_BY_THE_APP.contains(&id) {
                continue;
            }
            // A global shortcut asks nobody, so a key that types is not one.
            let types = keys.iter().any(KeyCombo::types);
            let keys = keys.iter().map(KeyCombo::binding);
            match bound
                .iter_mut()
                .find(|(def, _)| command_of(&def.action) == Some(id))
            {
                Some((def, own)) => {
                    def.global &= !types;
                    own.extend(keys);
                }
                None => bound.push((
                    super::registry::def(id, &[], ShortcutAction::Command(id)),
                    keys.collect(),
                )),
            }
        }
        bound
    }
}

#[cfg(test)]
mod tests {
    use super::super::registry::{FiredShortcut, ShortcutState, resolve_shortcuts_with};
    use super::*;

    const MAC: KeyPlatform = KeyPlatform::Mac;

    fn combo(text: &str) -> KeyCombo {
        KeyCombo::parse(text, MAC).unwrap_or_else(|| panic!("{text}"))
    }

    fn event(text: &str) -> KeyEvent {
        let combo = combo(text);
        let key = combo.code.strip_prefix("Key").unwrap_or(&combo.code);
        KeyEvent {
            key: key.to_lowercase(),
            code: combo.code.clone(),
            meta_key: combo.command,
            ctrl_key: combo.control,
            alt_key: combo.option,
            shift_key: combo.shift,
            repeat: false,
        }
    }

    /// What `keys` runs on the canvas: the tool, or the command.
    fn runs(map: &KeyMap, keys: &str, state: &ShortcutState) -> Vec<String> {
        let state = ShortcutState {
            tool_keys: map.tool_keys("design"),
            ..state.clone()
        };
        resolve_shortcuts_with(&event(keys), map, &state)
            .fired
            .into_iter()
            .map(|fired| match fired {
                FiredShortcut::Tool { tool, .. } => tool,
                FiredShortcut::Shortcut { def, .. } => {
                    command_of(&def.action).unwrap_or(def.id).to_owned()
                }
            })
            .collect()
    }

    fn on_canvas(map: &KeyMap, keys: &str) -> Vec<String> {
        runs(map, keys, &ShortcutState::default())
    }

    #[test]
    fn a_key_reads_and_prints_in_every_spelling() {
        for (text, binding, shown) in [
            ("MOD+SHIFT+K", "$mod+Shift+KeyK", "⇧⌘K"),
            ("$mod+Alt+Enter", "$mod+Alt+Enter", "⌥⌘↩"),
            ("Ctrl+Tab", "Control+Tab", "⌃⇥"),
            ("$mod+\\", "$mod+Backslash", "⌘\\"),
            ("MOD+-", "$mod+Minus", "⌘-"),
            ("⌫", "Backspace", "⌫"),
            ("F5", "F5", "F5"),
            ("Shift+?", "Shift+Slash", "?"),
        ] {
            let read = combo(text);
            assert_eq!(read.binding(), binding);
            assert_eq!(read.shown(ShortcutPlatform::Mac), shown);
            assert_eq!(combo(&read.binding()), read, "{text}");
            assert_eq!(combo(&read.token()), read, "{text}");
        }
        assert_eq!(
            combo("$mod+Shift+Control+KeyK").caps(ShortcutPlatform::Mac),
            ["⌃", "⇧", "⌘", "K"]
        );
        // Off macOS the key beside Ctrl is the system's own.
        let mask = KeyCombo::parse("Control+Meta+KeyM", KeyPlatform::Other).expect("a key");
        assert!(mask.command && mask.control);
        assert_eq!(mask.shown(ShortcutPlatform::Linux), "Ctrl+Super+M");
        assert_eq!(mask.shown(ShortcutPlatform::Windows), "Ctrl+Win+M");
        assert_eq!(mask.caps(ShortcutPlatform::Linux), ["Ctrl", "Super", "M"]);
        for text in [mask.binding(), mask.token()] {
            assert_eq!(
                KeyCombo::parse(&text, KeyPlatform::Other),
                Some(mask.clone())
            );
        }
        for bad in ["", "KeyÉ", "é", "Hyper+KeyA", "F99", "$mod+", "Digit12"] {
            assert_eq!(KeyCombo::parse(bad, MAC), None, "{bad:?}");
        }
    }

    /// No default key belongs to two commands that listen at the same time.
    #[test]
    fn the_default_keys_do_not_clash() {
        for platform in [KeyPlatform::Mac, KeyPlatform::Other] {
            let map = KeyMap::new(platform);
            let clashing: Vec<&str> = key_commands(platform)
                .iter()
                .filter(|command| !map.owners(&command.id, &command.defaults).is_empty())
                .map(|command| command.id.as_str())
                .collect();
            assert_eq!(clashing, Vec::<&str>::new(), "{platform:?}");
        }
        assert!(
            KeyMap::new(KeyPlatform::Other)
                .keys("selection.distributeVertical")
                .is_empty()
        );
    }

    /// Every default key, by hand from the list of the app's keys.
    #[test]
    fn the_catalogue_has_the_keys_of_today() {
        let expected = "
            tool-SELECT V|tool-SCALE K|tool-FRAME F A|tool-SECTION ⇧S|tool-SLICE S|tool-RECTANGLE R
            tool-LINE L|tool-ELLIPSE O|tool-PEN P|tool-PENCIL ⇧P|tool-TEXT T|tool-HAND H
            tool-COMMENT C|tool-ZOOM Z|tool-EYEDROPPER I|tool-STICKY S|tool-SHAPE_WITH_TEXT R
            tool-CONNECTOR X|new ⌘N|new-tab ⌘T|open ⌘O|save ⌘S|save-as ⇧⌘S|close ⌘W
            next-tab ⌃⇥|previous-tab ⌃⇧⇥|place-image ⇧⌘K|export-selection ⇧⌘E|command-palette ⌘K
            keyboard-shortcuts ?|edit.undo ⌘Z|edit.redo ⇧⌘Z ⌘Y|copy ⌘C|cut ⌘X
            paste ⌘V|paste-to-replace ⇧⌘R|replace-in-instance ⌥⇧R|copy-properties ⌥⌘C
            paste-properties ⌥⌘V|copy-as-png ⇧⌘C|selection.duplicate ⌘D|selection.delete ⌫ ⌦ ⌥⌦
            selection.rename ⌘R|find-layers ⌘F|selection.selectAll ⌘A|selection.selectInverse ⇧⌘A
            zoom-in ⌘= ⇧⌘= ⇧=|zoom-out ⌘- -|view.zoom100 ⌘0 ⇧0|view.zoomFit ⇧1 ⌘1
            view.zoomSelection ⇧2 ⌘2|view.zoomNextFrame N|view.zoomPreviousFrame ⇧N
            view.nextPage ⇟|view.previousPage ⇞|view-rulers ⇧R|view-comments ⇧C
            view-layout-grids ⌃G|view-pixel-grid ⇧'|snap-pixel-grid ⇧⌘'
            toggle-ui ⌘\\|toggle-preview ⌥⌘↩ ⌘↩
            selection.group ⌘G|selection.ungroup ⇧⌘G|selection.frameSelection ⌥⌘G
            selection.bringToFront ]|selection.sendToBack [|selection.bringForward ⌘]
            selection.sendBackward ⌘[|selection.toggleMask ⌥⌘M ⌃⌘M|selection.toggleVisibility ⇧⌘H
            selection.toggleLock ⇧⌘L|selection.flipHorizontal ⇧H|selection.flipVertical ⇧V
            selection.booleanUnion ⌥⇧U|selection.booleanSubtract ⌥⇧S|selection.booleanIntersect ⌥⇧I
            selection.booleanExclude ⌥⇧E|selection.flatten ⌥⇧F|selection.createComponent ⌥⌘K
            selection.detachInstance ⌥⌘B|arrange.align-left ⌥A|arrange.align-center ⌥H
            arrange.align-right ⌥D|arrange.align-top ⌥W|arrange.align-middle ⌥V
            arrange.align-bottom ⌥S|selection.distributeHorizontal ⌃⌥H
            selection.distributeVertical ⌃⌥V|selection.tidyUp ⌃⌥T|selection.wrapInAutoLayout ⇧A
            remove-auto-layout ⌥⇧A|text.bold ⌘B|text.italic ⌘I|text.underline ⌘U
            selection.selectParent ⇧↩ \\|vector-cut-tool X|vector-join ⌘J
            view-layers-panel ⌥1|view-properties-panel ⌥2";
        let sorted = |mut lines: Vec<String>| {
            lines.sort_unstable();
            lines
        };
        let expected = expected
            .split(['|', '\n'])
            .map(|line| line.trim().to_owned())
            .filter(|line| !line.is_empty())
            .collect();
        let own = key_commands(MAC)
            .iter()
            .filter(|command| !command.defaults.is_empty())
            .map(|command| {
                let keys = command.defaults.iter();
                let mut keys: Vec<String> =
                    keys.map(|key| key.shown(ShortcutPlatform::Mac)).collect();
                keys.insert(0, command.id.clone());
                keys.join(" ")
            })
            .collect();
        assert_eq!(sorted(own), sorted(expected));
        let map = KeyMap::new(MAC);
        for id in ["tool-POLYGON", "tool-STAR", "theme-dark", "copy-as-svg"] {
            assert!(map.knows(id) && map.keys(id).is_empty(), "{id}");
        }
        assert!(!map.knows("settings") && !map.knows("quit"));
    }

    #[test]
    fn a_changed_tool_key_picks_the_tool() {
        let mut map = KeyMap::new(MAC);
        map.give("tool-ELLIPSE", vec![combo("E")]);
        assert_eq!(on_canvas(&map, "E"), ["ELLIPSE"]);
        assert!(on_canvas(&map, "O").is_empty());
        assert_eq!(on_canvas(&map, "R"), ["RECTANGLE"]);
        // Chosen while typing it is a letter.
        let field = ShortcutState {
            plain_text_field_focused: true,
            ..ShortcutState::default()
        };
        assert!(runs(&map, "E", &field).is_empty());
    }

    #[test]
    fn a_taken_key_moves_and_leaves_its_command_without() {
        let mut map = KeyMap::new(MAC);
        let group = combo("$mod+KeyG");
        assert_eq!(
            map.owners("selection.duplicate", std::slice::from_ref(&group)),
            ["selection.group"]
        );
        map.give("selection.duplicate", vec![group]);
        assert!(map.keys("selection.group").is_empty());
        assert_eq!(on_canvas(&map, "$mod+KeyG"), ["selection.duplicate"]);
        assert!(on_canvas(&map, "$mod+KeyD").is_empty());
        // Of several keys only the taken one goes.
        map.give("tool-ELLIPSE", vec![combo("A")]);
        assert_eq!(map.keys("tool-FRAME"), [combo("F")]);
        assert_eq!(on_canvas(&map, "A"), ["ELLIPSE"]);
        assert_eq!(on_canvas(&map, "F"), ["FRAME"]);
        map.reset();
        assert_eq!(map, KeyMap::new(MAC));
    }

    #[test]
    fn a_command_the_registry_does_not_have_runs_from_its_new_key() {
        let mut map = KeyMap::new(MAC);
        map.give("copy-as-svg", vec![combo("$mod+Alt+KeyJ")]);
        assert_eq!(on_canvas(&map, "$mod+Alt+KeyJ"), ["copy-as-svg"]);
        // ⌘J is the web app's AI chat, which this app does not have.
        map.give("selection.group", vec![combo("$mod+KeyJ")]);
        assert_eq!(on_canvas(&map, "$mod+KeyJ"), ["selection.group"]);
    }

    /// Save runs from anywhere with ⌘S; with a plain key it must not run while typing.
    #[test]
    fn a_global_command_with_a_plain_key_leaves_text_alone() {
        let mut map = KeyMap::new(MAC);
        let field = ShortcutState {
            plain_text_field_focused: true,
            ..ShortcutState::default()
        };
        assert_eq!(runs(&map, "$mod+KeyS", &field), ["save"]);
        map.give("save", vec![combo("J")]);
        assert!(runs(&map, "J", &field).is_empty());
        assert_eq!(on_canvas(&map, "J"), ["save"]);
    }

    #[test]
    fn boards_designs_and_paths_share_keys() {
        let map = KeyMap::new(MAC);
        assert!(map.owners("tool-STAR", &[combo("X")]).is_empty());
        assert_eq!(
            map.owners("selection.group", &[combo("X")]),
            ["tool-CONNECTOR"]
        );
        assert!(
            map.owners("vector-cut-tool", &[combo("$mod+KeyG")])
                .is_empty()
        );
        assert_eq!(
            map.owners("vector-cut-tool", &[combo("$mod+KeyJ")]),
            ["vector-join"]
        );
    }

    #[test]
    fn the_changes_come_back_as_they_were_stored() {
        let mut map = KeyMap::new(MAC);
        map.give("selection.duplicate", vec![combo("$mod+KeyG")]);
        map.give("selection.group", vec![combo("$mod+KeyD")]);
        map.give("edit.undo", Vec::new());
        assert_eq!(KeyMap::read(&map.write(), MAC), map);
        // The defaults again are no change.
        map.give("selection.group", Vec::new());
        map.give("selection.duplicate", vec![combo("$mod+KeyD")]);
        map.give("selection.group", vec![combo("$mod+KeyG")]);
        map.give("edit.undo", vec![combo("$mod+KeyZ")]);
        assert!(map.is_default());
    }

    #[test]
    fn a_stored_value_that_does_not_fit_is_left_out() {
        for bad in [
            "",
            "null",
            "[]",
            "{",
            r#"{"no-such-command":["KeyE"]}"#,
            r#"{"tool-ELLIPSE":"KeyE"}"#,
            r#"{"tool-ELLIPSE":["Hyper+E"]}"#,
            r#"{"tool-ELLIPSE":[7]}"#,
            // Quit, Return, and a key another command has.
            r#"{"tool-ELLIPSE":["$mod+KeyQ"]}"#,
            r#"{"tool-ELLIPSE":["Enter"]}"#,
            r#"{"tool-ELLIPSE":["KeyR"]}"#,
        ] {
            assert!(KeyMap::read(bad, MAC).is_default(), "{bad}");
        }
        let half = KeyMap::read(
            r#"{"gone":["KeyE"],"tool-ELLIPSE":["KeyE"],"tool-LINE":[]}"#,
            MAC,
        );
        assert_eq!(half.keys("tool-ELLIPSE"), [combo("E")]);
        assert!(half.keys("tool-LINE").is_empty() && half.changed("tool-LINE"));
        let both = KeyMap::read(r#"{"tool-ELLIPSE":["KeyE"],"tool-LINE":["KeyE"]}"#, MAC);
        assert_eq!(both.keys("tool-LINE"), [combo("E")]);
        assert_eq!(both.keys("tool-ELLIPSE"), [combo("O")]);
    }

    #[test]
    fn keys_the_system_or_typing_needs_are_refused() {
        for keys in ["$mod+Q", "$mod+H", "$mod+Alt+H", "$mod+M", "$mod+,"] {
            assert_eq!(combo(keys).refusal(), Some(KeyRefusal::System), "{keys}");
        }
        for keys in [
            "Escape",
            "Enter",
            "Shift+Enter",
            "Tab",
            "Shift+Tab",
            "ArrowLeft",
            "Shift+ArrowUp",
            "Space",
            "5",
        ] {
            assert_eq!(combo(keys).refusal(), Some(KeyRefusal::Typing), "{keys}");
        }
        for keys in [
            "E",
            "Shift+1",
            "$mod+1",
            "F5",
            "PageUp",
            "Delete",
            "Alt+E",
            "$mod+Alt+Enter",
            "Control+Tab",
        ] {
            assert_eq!(combo(keys).refusal(), None, "{keys}");
        }
        // Of the default keys, only ⇧Return of Select parent could not be recorded.
        let refused: Vec<String> = key_commands(MAC)
            .iter()
            .flat_map(|command| &command.defaults)
            .filter(|key| key.refusal().is_some())
            .map(KeyCombo::binding)
            .collect();
        assert_eq!(refused, ["Backspace", "Shift+Enter"]);
    }
}
