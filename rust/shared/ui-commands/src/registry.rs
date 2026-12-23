//! The shortcut registry of `src/app/shell/keyboard/registry.ts`, `layout.ts` and `reserved.ts`:
//! the shortcut definitions, the tinykeys binding maps, resolution of a key event to the shortcuts
//! that run, focus/overlay gating, reserved keys and conflicts.

use std::collections::{HashMap, HashSet};

use super::APP_LEVEL_SHORTCUTS;
use super::RESERVED_MOD_CODES;
use super::commands::{editor_command_metadata, keybinding_spellings};
use super::keymap::KeyMap;

/// The registry's two platform behaviours: macOS (`$mod` is Meta) and every other OS (`$mod` is
/// Control).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyPlatform {
    Mac,
    Other,
}

impl KeyPlatform {
    fn main_modifier(self) -> &'static str {
        match self {
            Self::Mac => "Meta",
            Self::Other => "Control",
        }
    }
}

/// Whether the resolved profile runs every shortcut or only the view's own keys.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ShortcutsMode {
    #[default]
    All,
    View,
}

/// What a shortcut's `shouldPreventDefault` decides when it runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PreventDefault {
    Always,
    /// The opacity digits: only without any modifier.
    NoModifiers,
    /// The sibling keys: only while the canvas has focus (`isCanvasFocus`).
    CanvasFocus,
}

/// What a shortcut runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShortcutAction {
    /// An `EditorCommandId`, run through `runCommand`.
    Command(&'static str),
    /// A keyboard action method on `actions` (`toggleUI`, `togglePlay`, ...).
    Action(&'static str),
    SmartDelete(bool),
    OpacityDigit(char),
    Align {
        axis: &'static str,
        edge: &'static str,
    },
    OpenFileDialog,
    CloseActiveTab,
    CreateTab,
    OpenNewFileTab,
    SwitchAdjacentTab(i32),
    ExportSelectionPng,
    CopyProperties,
    PasteProperties,
    PasteToReplace,
    PasteToReplaceInInstance,
    CopyAsPng,
    RemoveAutoLayout,
    FindLayers,
    OpenSettings,
    ToggleRulers,
    ToggleLayoutGrids,
    TogglePixelGrid,
    TogglePixelGridSnap,
    ToggleMultiplayerCursors,
    ToggleComments,
    ToggleUi,
    ToggleAi,
    TogglePreview,
    ToggleAutoLayout,
    Present,
    ZoomIn,
    ZoomOut,
    Save,
    SaveAs,
    SaveVersion,
    RenameSelection,
    PlaceImage,
    OpenShortcutSheet,
    SelectNextSibling,
    SelectPreviousSibling,
}

/// One entry of the shortcut registry (`ShortcutDefinition`).
#[derive(Clone, Debug, PartialEq)]
pub struct ShortcutDef {
    pub id: &'static str,
    pub keys: Vec<&'static str>,
    pub global: bool,
    pub view: bool,
    pub prevent: PreventDefault,
    pub action: ShortcutAction,
    /// `layoutGridShortcut()`: Control+G on macOS, Control+Shift+4 elsewhere.
    pub layout_grid: bool,
}

impl ShortcutDef {
    /// The tinykeys spellings this shortcut binds on `platform`.
    pub fn keys_for(&self, platform: KeyPlatform) -> Vec<&'static str> {
        if self.layout_grid {
            return vec![match platform {
                KeyPlatform::Mac => "Control+KeyG",
                KeyPlatform::Other => "Control+Shift+Digit4",
            }];
        }
        self.keys.clone()
    }
}

pub(super) fn def(id: &'static str, keys: &[&'static str], action: ShortcutAction) -> ShortcutDef {
    ShortcutDef {
        id,
        keys: keys.to_vec(),
        global: false,
        view: false,
        prevent: PreventDefault::Always,
        action,
        layout_grid: false,
    }
}

fn global(mut shortcut: ShortcutDef) -> ShortcutDef {
    shortcut.global = true;
    shortcut
}

fn view(mut shortcut: ShortcutDef) -> ShortcutDef {
    shortcut.view = true;
    shortcut
}

fn push_commands(defs: &mut Vec<ShortcutDef>, ids: &[&'static str]) {
    for id in ids {
        let Some(metadata) = editor_command_metadata(id) else {
            continue;
        };
        let keys = keybinding_spellings(metadata);
        if keys.is_empty() {
            continue;
        }
        defs.push(ShortcutDef {
            id,
            keys,
            global: false,
            view: false,
            prevent: PreventDefault::Always,
            action: ShortcutAction::Command(id),
            layout_grid: false,
        });
    }
}

/// `TOOL_SHORTCUTS` keys (`tool-registry.ts`).
pub const TOOL_SHORTCUTS_DESIGN: &[(&str, &str)] = &[
    ("KeyV", "SELECT"),
    ("KeyF", "FRAME"),
    ("KeyA", "FRAME"),
    ("Shift+KeyS", "SECTION"),
    ("KeyR", "RECTANGLE"),
    ("KeyS", "SLICE"),
    ("KeyO", "ELLIPSE"),
    ("KeyL", "LINE"),
    ("KeyT", "TEXT"),
    ("KeyP", "PEN"),
    ("Shift+KeyP", "PENCIL"),
    ("KeyH", "HAND"),
    ("KeyC", "COMMENT"),
    ("KeyK", "SCALE"),
    ("KeyZ", "ZOOM"),
    ("KeyI", "EYEDROPPER"),
];

/// `BOARD_TOOL_SHORTCUTS` (`tool-registry.ts`).
pub const TOOL_SHORTCUTS_BOARD: &[(&str, &str)] = &[
    ("KeyV", "SELECT"),
    ("KeyH", "HAND"),
    ("KeyS", "STICKY"),
    ("Shift+KeyS", "SECTION"),
    ("KeyR", "SHAPE_WITH_TEXT"),
    ("KeyX", "CONNECTOR"),
    ("KeyT", "TEXT"),
    ("KeyC", "COMMENT"),
    ("KeyZ", "ZOOM"),
];

/// The unique key strings of `TOOL_SHORTCUTS` and `BOARD_TOOL_SHORTCUTS`, in `uniq` order.
pub fn tool_shortcut_keys() -> Vec<&'static str> {
    let mut keys: Vec<&'static str> = Vec::new();
    for (key, _) in TOOL_SHORTCUTS_DESIGN.iter().chain(TOOL_SHORTCUTS_BOARD) {
        if !keys.contains(key) {
            keys.push(key);
        }
    }
    keys
}

/// A resolved profile's shortcut facts, from `resolveEditorProfile` (`views/profile.ts`):
/// `shortcuts` mode and `toolKeys`.
#[derive(Clone, Debug, PartialEq)]
pub struct ProfileFacts {
    pub shortcuts: ShortcutsMode,
    pub tool_keys: &'static [(&'static str, &'static str)],
}

/// The shortcut layer's view of `resolveEditorProfile(state)`.
pub fn profile_facts(document_kind: &str, canvas_view_id: &str) -> ProfileFacts {
    let shortcuts = if matches!(canvas_view_id, "play" | "shader" | "present") {
        ShortcutsMode::View
    } else {
        ShortcutsMode::All
    };
    let tool_keys: &'static [(&'static str, &'static str)] = match document_kind {
        "design" => TOOL_SHORTCUTS_DESIGN,
        "board" => TOOL_SHORTCUTS_BOARD,
        _ => &[],
    };
    ProfileFacts {
        shortcuts,
        tool_keys,
    }
}

/// `ALIGN_SHORTCUTS` order.
const ALIGN: &[(&str, &str, &str, &str)] = &[
    ("arrange.align-left", "Alt+KeyA", "horizontal", "min"),
    ("arrange.align-center", "Alt+KeyH", "horizontal", "center"),
    ("arrange.align-right", "Alt+KeyD", "horizontal", "max"),
    ("arrange.align-top", "Alt+KeyW", "vertical", "min"),
    ("arrange.align-middle", "Alt+KeyV", "vertical", "center"),
    ("arrange.align-bottom", "Alt+KeyS", "vertical", "max"),
];

/// Every shortcut the registry binds, in `registerKeyboardShortcuts` order.
pub fn shortcut_definitions() -> Vec<ShortcutDef> {
    let mut defs: Vec<ShortcutDef> = Vec::new();
    push_commands(
        &mut defs,
        &[
            "selection.createComponent",
            "selection.detachInstance",
            "selection.createComponentSet",
            "selection.toggleMask",
            "selection.toggleVisibility",
            "selection.toggleLock",
            "selection.flipHorizontal",
            "selection.flipVertical",
            "selection.tidyUp",
            "selection.distributeHorizontal",
            "selection.distributeVertical",
        ],
    );
    defs.push(def(
        "copy-properties",
        &["$mod+Alt+KeyC"],
        ShortcutAction::CopyProperties,
    ));
    defs.push(def(
        "paste-properties",
        &["$mod+Alt+KeyV"],
        ShortcutAction::PasteProperties,
    ));
    defs.push(def(
        "export-selection-png",
        &["$mod+Shift+KeyE"],
        ShortcutAction::ExportSelectionPng,
    ));
    defs.push(global(def(
        "save-as",
        &["$mod+Shift+KeyS"],
        ShortcutAction::SaveAs,
    )));
    defs.push(def(
        "save-version",
        &["Alt+$mod+KeyS"],
        ShortcutAction::SaveVersion,
    ));
    push_commands(&mut defs, &["selection.ungroup", "edit.redo"]);
    defs.push(view(def(
        "toggle-preview",
        &["$mod+Alt+Enter"],
        ShortcutAction::TogglePreview,
    )));
    defs.push(view(def(
        "present",
        &["$mod+Enter"],
        ShortcutAction::Present,
    )));
    defs.push(def(
        "toggle-rulers",
        &["Shift+KeyR"],
        ShortcutAction::ToggleRulers,
    ));
    defs.push(def(
        "toggle-multiplayer-cursors",
        &["$mod+Alt+Backslash"],
        ShortcutAction::ToggleMultiplayerCursors,
    ));
    defs.push(ShortcutDef {
        id: "toggle-layout-grids",
        keys: Vec::new(),
        global: false,
        view: false,
        prevent: PreventDefault::Always,
        action: ShortcutAction::ToggleLayoutGrids,
        layout_grid: true,
    });
    defs.push(def(
        "toggle-pixel-grid",
        &["Shift+Quote"],
        ShortcutAction::TogglePixelGrid,
    ));
    defs.push(def(
        "toggle-pixel-grid-snap",
        &["$mod+Shift+Quote"],
        ShortcutAction::TogglePixelGridSnap,
    ));
    defs.push(def("toggle-ui", &["$mod+\\"], ShortcutAction::ToggleUi));
    defs.push(def("toggle-ai", &["$mod+KeyJ"], ShortcutAction::ToggleAi));
    defs.push(def(
        "toggle-comments",
        &["Shift+KeyC"],
        ShortcutAction::ToggleComments,
    ));
    defs.push(global(def(
        "open-settings",
        &["$mod+,"],
        ShortcutAction::OpenSettings,
    )));
    defs.push(global(def(
        "zoom-in",
        &["$mod+=", "$mod+Shift+Equal"],
        ShortcutAction::ZoomIn,
    )));
    defs.push(global(def(
        "zoom-out",
        &["$mod+-"],
        ShortcutAction::ZoomOut,
    )));
    defs.push(def(
        "zoom-in-unmodified",
        &["Shift+Equal"],
        ShortcutAction::ZoomIn,
    ));
    defs.push(def(
        "zoom-out-unmodified",
        &["Minus"],
        ShortcutAction::ZoomOut,
    ));
    defs.push(def(
        "close-tab",
        &["$mod+KeyW"],
        ShortcutAction::CloseActiveTab,
    ));
    defs.push(def("new-design", &["$mod+KeyN"], ShortcutAction::CreateTab));
    defs.push(def(
        "new-tab",
        &["$mod+KeyT"],
        ShortcutAction::OpenNewFileTab,
    ));
    defs.push(global(def(
        "next-tab",
        &["Control+Tab"],
        ShortcutAction::SwitchAdjacentTab(1),
    )));
    defs.push(global(def(
        "previous-tab",
        &["Control+Shift+Tab"],
        ShortcutAction::SwitchAdjacentTab(-1),
    )));
    defs.push(def(
        "rename-selection",
        &["$mod+KeyR"],
        ShortcutAction::RenameSelection,
    ));
    push_commands(
        &mut defs,
        &[
            "edit.undo",
            "view.zoom100",
            "view.zoomFit",
            "view.zoomSelection",
            "view.zoomNextFrame",
            "view.zoomPreviousFrame",
            "view.nextPage",
            "view.previousPage",
            "selection.selectParent",
            "selection.duplicate",
            "selection.selectAll",
            "selection.selectInverse",
        ],
    );
    defs.push(global(def("save", &["$mod+KeyS"], ShortcutAction::Save)));
    defs.push(def(
        "open-file",
        &["$mod+KeyO"],
        ShortcutAction::OpenFileDialog,
    ));
    defs.push(def(
        "place-image",
        &["$mod+Shift+KeyK"],
        ShortcutAction::PlaceImage,
    ));
    push_commands(&mut defs, &["selection.group"]);
    defs.push(def(
        "toggle-auto-layout",
        &["Shift+KeyA"],
        ShortcutAction::ToggleAutoLayout,
    ));
    push_commands(
        &mut defs,
        &[
            "selection.bringForward",
            "selection.bringToFront",
            "selection.sendBackward",
            "selection.sendToBack",
        ],
    );
    defs.push(def(
        "delete-backspace",
        &["Backspace"],
        ShortcutAction::SmartDelete(false),
    ));
    defs.push(def(
        "delete",
        &["Delete"],
        ShortcutAction::SmartDelete(false),
    ));
    defs.push(def(
        "delete-alt",
        &["Alt+Delete"],
        ShortcutAction::SmartDelete(true),
    ));
    defs.push(def(
        "enter",
        &["Enter"],
        ShortcutAction::Action("confirmOrEditSelection"),
    ));
    defs.push(view(def(
        "escape",
        &["Escape"],
        ShortcutAction::Action("escapeOrDeselect"),
    )));
    defs.push(ShortcutDef {
        id: "selection.selectNextSibling",
        keys: vec!["Tab"],
        global: false,
        view: false,
        prevent: PreventDefault::CanvasFocus,
        action: ShortcutAction::SelectNextSibling,
        layout_grid: false,
    });
    defs.push(ShortcutDef {
        id: "selection.selectPreviousSibling",
        keys: vec!["Shift+Tab"],
        global: false,
        view: false,
        prevent: PreventDefault::CanvasFocus,
        action: ShortcutAction::SelectPreviousSibling,
        layout_grid: false,
    });
    for digit in '0'..='9' {
        let id: &'static str = match digit {
            '0' => "selection-opacity-0",
            '1' => "selection-opacity-1",
            '2' => "selection-opacity-2",
            '3' => "selection-opacity-3",
            '4' => "selection-opacity-4",
            '5' => "selection-opacity-5",
            '6' => "selection-opacity-6",
            '7' => "selection-opacity-7",
            '8' => "selection-opacity-8",
            _ => "selection-opacity-9",
        };
        let key: &'static str = match digit {
            '0' => "0",
            '1' => "1",
            '2' => "2",
            '3' => "3",
            '4' => "4",
            '5' => "5",
            '6' => "6",
            '7' => "7",
            '8' => "8",
            _ => "9",
        };
        defs.push(ShortcutDef {
            id,
            keys: vec![key],
            global: false,
            view: false,
            prevent: PreventDefault::NoModifiers,
            action: ShortcutAction::OpacityDigit(digit),
            layout_grid: false,
        });
    }

    // browserMenuShortcuts()
    defs.push(def(
        "find-layers",
        &["$mod+KeyF"],
        ShortcutAction::FindLayers,
    ));
    push_commands(
        &mut defs,
        &[
            "selection.frameSelection",
            "selection.booleanUnion",
            "selection.booleanSubtract",
            "selection.booleanIntersect",
            "selection.booleanExclude",
            "selection.flatten",
        ],
    );
    for (id, keys, axis, edge) in ALIGN {
        defs.push(def(id, &[keys], ShortcutAction::Align { axis, edge }));
    }
    defs.push(def(
        "paste-to-replace",
        &["$mod+Shift+KeyR"],
        ShortcutAction::PasteToReplace,
    ));
    defs.push(def(
        "replace-in-instance",
        &["Alt+Shift+KeyR"],
        ShortcutAction::PasteToReplaceInInstance,
    ));
    defs.push(def(
        "copy-as-png",
        &["$mod+Shift+KeyC"],
        ShortcutAction::CopyAsPng,
    ));
    defs.push(def(
        "remove-auto-layout",
        &["Shift+Alt+KeyA"],
        ShortcutAction::RemoveAutoLayout,
    ));
    defs.push(view(def(
        "shortcut-sheet",
        &["Shift+?"],
        ShortcutAction::OpenShortcutSheet,
    )));
    defs
}

/// A key event, without any DOM state.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct KeyEvent {
    pub key: String,
    pub code: String,
    pub meta_key: bool,
    pub ctrl_key: bool,
    pub alt_key: bool,
    pub shift_key: bool,
    pub repeat: bool,
}

/// The input state the registry's gating reads, fed by the app instead of the Vue store and DOM.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ShortcutState {
    /// `isButtonActivation(event)`: unmodified Enter/Space on a button in the event path.
    pub is_button_activation: bool,
    /// `overlayHoldsKeys(event, false)`.
    pub overlay_holds_keys: bool,
    /// `overlayHoldsKeys(event, true)` (undo/redo let pickers through).
    pub overlay_holds_keys_history: bool,
    /// A panel or page text field has focus, not the canvas text input.
    pub plain_text_field_focused: bool,
    /// The focused element is the canvas text editor's hidden input.
    pub canvas_text_input_focused: bool,
    /// `store.state.editingTextId` is set.
    pub editing_text: bool,
    /// `store.state.numberFieldFocused`.
    pub number_field_focused: bool,
    /// `resolveEditorProfile(state).shortcuts`.
    pub shortcuts_mode: ShortcutsMode,
    /// `resolveEditorProfile(state).toolKeys`.
    pub tool_keys: Vec<(String, String)>,
    /// `isCanvasFocus(event)` for the sibling layer keys.
    pub canvas_focus: bool,
}

/// A shortcut that ran, or a tool that was picked.
#[derive(Clone, Debug, PartialEq)]
pub enum FiredShortcut {
    Tool {
        key: String,
        tool: String,
    },
    Shortcut {
        def: ShortcutDef,
        prevent_default: bool,
    },
}

/// The result of resolving one key event: what ran, in binding order, and whether any of it
/// called `preventDefault`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct KeyResolution {
    pub fired: Vec<FiredShortcut>,
    pub prevented: bool,
}

/// `shortcutCode(event)`: the letter a Latin layout types, else the physical key code.
pub fn shortcut_code(key: &str, code: &str) -> String {
    let mut chars = key.chars();
    match (chars.next(), chars.next()) {
        (Some(ch), None) if ch.is_ascii_alphabetic() => {
            format!("Key{}", ch.to_ascii_uppercase())
        }
        _ => code.to_owned(),
    }
}

/// `isReservedModShortcut(event)`: a mod shortcut the browser or native shell keeps.
pub fn is_reserved_mod_shortcut(event: &KeyEvent) -> bool {
    if !(event.meta_key || event.ctrl_key) {
        return false;
    }
    let code = shortcut_code(&event.key, &event.code);
    if event.alt_key {
        return code == "KeyB" || code == "KeyK";
    }
    RESERVED_MOD_CODES.contains(&code.as_str())
}

fn modifier_state(event: &KeyEvent, modifier: &str) -> bool {
    match modifier {
        "Shift" => event.shift_key,
        "Meta" => event.meta_key,
        "Alt" => event.alt_key,
        "Control" => event.ctrl_key,
        _ => false,
    }
}

const MODIFIER_KEYS: &[&str] = &["Shift", "Meta", "Alt", "Control"];

struct ParsedBinding {
    mods: Vec<String>,
    key: String,
}

fn parse_binding(keybinding: &str, platform: KeyPlatform) -> ParsedBinding {
    let mut parts: Vec<&str> = keybinding.trim().split('+').collect();
    let key = parts.pop().unwrap_or("").to_owned();
    let mods = parts
        .into_iter()
        .map(|part| {
            if part == "$mod" {
                platform.main_modifier().to_owned()
            } else {
                part.to_owned()
            }
        })
        .collect();
    ParsedBinding { mods, key }
}

fn binding_matches(parsed: &ParsedBinding, event: &KeyEvent, code: &str) -> bool {
    let key_matches = parsed.key.to_uppercase() == event.key.to_uppercase() || parsed.key == code;
    if !key_matches {
        return false;
    }
    if parsed
        .mods
        .iter()
        .any(|modifier| !modifier_state(event, modifier))
    {
        return false;
    }
    !MODIFIER_KEYS.iter().any(|modifier| {
        !parsed.mods.iter().any(|part| part == modifier)
            && parsed.key != *modifier
            && modifier_state(event, modifier)
    })
}

fn field_keeps_key(event: &KeyEvent, state: &ShortcutState, shortcut_id: &str) -> bool {
    if !state.plain_text_field_focused {
        return false;
    }
    if !(event.meta_key || event.ctrl_key) {
        return true;
    }
    !APP_LEVEL_SHORTCUTS.contains(&shortcut_id)
}

fn editing_text_handles(state: &ShortcutState, history: bool) -> bool {
    if !state.editing_text {
        return false;
    }
    !history || state.canvas_text_input_focused
}

fn should_ignore(
    event: &KeyEvent,
    state: &ShortcutState,
    shortcut_id: &str,
    history: bool,
) -> bool {
    let overlay = if history {
        state.overlay_holds_keys_history
    } else {
        state.overlay_holds_keys
    };
    state.is_button_activation
        || overlay
        || field_keeps_key(event, state, shortcut_id)
        || editing_text_handles(state, history)
        || state.number_field_focused
}

fn prevent_default(def: &ShortcutDef, event: &KeyEvent, state: &ShortcutState) -> bool {
    match def.prevent {
        PreventDefault::Always => true,
        PreventDefault::NoModifiers => {
            !(event.meta_key || event.ctrl_key || event.alt_key || event.shift_key)
        }
        PreventDefault::CanvasFocus => state.canvas_focus,
    }
}

enum EditorEntry {
    Tool,
    Shortcut(ShortcutDef),
}

struct BindingMaps {
    editor: Vec<(String, EditorEntry)>,
    global: Vec<(String, ShortcutDef)>,
    shortcut_ids: HashMap<String, String>,
    view_keys: HashSet<String>,
    history_keys: HashSet<String>,
}

fn build_maps(keymap: &KeyMap) -> BindingMaps {
    let defs = keymap.bind();
    let mut shortcut_ids: HashMap<String, String> = HashMap::new();
    let mut view_keys: HashSet<String> = HashSet::new();
    let mut history_keys: HashSet<String> = HashSet::new();
    for (def, keys) in &defs {
        if def.view {
            view_keys.extend(keys.iter().cloned());
        }
        if def.id == "edit.undo" || def.id == "edit.redo" {
            history_keys.extend(keys.iter().cloned());
        }
        if def.global {
            continue;
        }
        for key in keys {
            shortcut_ids.insert(key.clone(), def.id.to_owned());
        }
    }
    let mut editor: Vec<(String, EditorEntry)> = Vec::new();
    let mut global_entries: Vec<(String, ShortcutDef)> = Vec::new();
    for key in tool_shortcut_keys() {
        editor.push((key.to_owned(), EditorEntry::Tool));
    }
    for kind in ["design", "board"] {
        for (key, _) in keymap.tool_keys(kind) {
            upsert_editor(&mut editor, key, EditorEntry::Tool);
        }
    }
    for (def, keys) in defs {
        for key in keys {
            if def.global {
                upsert_global(&mut global_entries, key, def.clone());
            } else {
                upsert_editor(&mut editor, key, EditorEntry::Shortcut(def.clone()));
            }
        }
    }
    BindingMaps {
        editor,
        global: global_entries,
        shortcut_ids,
        view_keys,
        history_keys,
    }
}

fn upsert_editor(map: &mut Vec<(String, EditorEntry)>, key: String, entry: EditorEntry) {
    if let Some(slot) = map.iter_mut().find(|(existing, _)| *existing == key) {
        slot.1 = entry;
    } else {
        map.push((key, entry));
    }
}

fn upsert_global(map: &mut Vec<(String, ShortcutDef)>, key: String, def: ShortcutDef) {
    if let Some(slot) = map.iter_mut().find(|(existing, _)| *existing == key) {
        slot.1 = def;
    } else {
        map.push((key, def));
    }
}

/// Resolve one key event against the registry on `platform` with the app's `state`.
///
/// Reproduces `registerKeyboardShortcuts`: tinykeys matching of the editor and global binding maps
/// (last binding wins per key), the editor wrapper's `shouldIgnoreShortcut` and view-mode filter,
/// the global map's unfiltered handler, and `shouldPreventDefault`.
pub fn resolve_shortcuts(
    event: &KeyEvent,
    platform: KeyPlatform,
    state: &ShortcutState,
) -> KeyResolution {
    resolve_shortcuts_with(event, &KeyMap::new(platform), state)
}

/// [`resolve_shortcuts`] with the keys of `keymap`.
pub fn resolve_shortcuts_with(
    event: &KeyEvent,
    keymap: &KeyMap,
    state: &ShortcutState,
) -> KeyResolution {
    let platform = keymap.platform();
    let maps = build_maps(keymap);
    let code = shortcut_code(&event.key, &event.code);
    let mut prepared: Vec<(String, ParsedBinding)> = Vec::new();
    let mut parsed_for = |key: &str| -> ParsedBinding {
        if let Some((_, parsed)) = prepared.iter().find(|(candidate, _)| candidate == key) {
            return ParsedBinding {
                mods: parsed.mods.clone(),
                key: parsed.key.clone(),
            };
        }
        let parsed = parse_binding(key, platform);
        prepared.push((
            key.to_owned(),
            ParsedBinding {
                mods: parsed.mods.clone(),
                key: parsed.key.clone(),
            },
        ));
        parsed
    };

    let mut resolution = KeyResolution::default();
    for (key, entry) in &maps.editor {
        let binding = parsed_for(key);
        if !binding_matches(&binding, event, &code) {
            continue;
        }
        let id = maps.shortcut_ids.get(key).map(String::as_str).unwrap_or("");
        let history = maps.history_keys.contains(key);
        if should_ignore(event, state, id, history) {
            continue;
        }
        if state.shortcuts_mode == ShortcutsMode::View && !maps.view_keys.contains(key) {
            continue;
        }
        match entry {
            EditorEntry::Tool => {
                if let Some((_, tool)) = state
                    .tool_keys
                    .iter()
                    .find(|(candidate, _)| candidate == key)
                {
                    resolution.fired.push(FiredShortcut::Tool {
                        key: key.clone(),
                        tool: tool.clone(),
                    });
                    resolution.prevented = true;
                }
            }
            EditorEntry::Shortcut(def) => {
                let prevent = prevent_default(def, event, state);
                resolution.prevented = resolution.prevented || prevent;
                resolution.fired.push(FiredShortcut::Shortcut {
                    def: def.clone(),
                    prevent_default: prevent,
                });
            }
        }
    }
    for (key, def) in &maps.global {
        let binding = parsed_for(key);
        if !binding_matches(&binding, event, &code) {
            continue;
        }
        let prevent = prevent_default(def, event, state);
        resolution.prevented = resolution.prevented || prevent;
        resolution.fired.push(FiredShortcut::Shortcut {
            def: def.clone(),
            prevent_default: prevent,
        });
    }
    resolution
}

/// A key claimed by more than one binding in the same map (or by both maps).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BindingConflict {
    /// The concrete key press (`Meta+Shift+Z`).
    pub signature: String,
    /// The shortcuts that claim it, in binding order (`tool:KeyA`, `edit.undo`).
    pub bindings: Vec<String>,
}

fn signature(parsed: &ParsedBinding) -> String {
    let mut mods: Vec<&str> = parsed.mods.iter().map(String::as_str).collect();
    mods.sort_unstable();
    mods.push(&parsed.key);
    mods.join("+")
}

/// Every key press that more than one shortcut or tool claims on `platform`, including keys the
/// editor map and the global map both fire.
pub fn shortcut_conflicts(platform: KeyPlatform) -> Vec<BindingConflict> {
    let maps = build_maps(&KeyMap::new(platform));
    let mut claims: Vec<(String, Vec<String>)> = Vec::new();
    let mut claim = |key: &str, name: String| {
        let sig = signature(&parse_binding(key, platform));
        if let Some((_, names)) = claims.iter_mut().find(|(existing, _)| *existing == sig) {
            names.push(name);
        } else {
            claims.push((sig, vec![name]));
        }
    };
    for (key, entry) in &maps.editor {
        let name = match entry {
            EditorEntry::Tool => format!("tool:{key}"),
            EditorEntry::Shortcut(def) => def.id.to_owned(),
        };
        claim(key, name);
    }
    for (key, def) in &maps.global {
        claim(key, def.id.to_owned());
    }
    claims
        .into_iter()
        .filter(|(_, names)| names.len() > 1)
        .map(|(signature, bindings)| BindingConflict {
            signature,
            bindings,
        })
        .collect()
}
