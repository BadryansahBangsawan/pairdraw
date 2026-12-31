//! The native app menu (slice U1): the entries the Tauri app's native menu shows, built from the
//! `ui-commands` schema exactly as `tools/generate/tauri-menu/src/menu.ts` (`cleanGroup`,
//! `nativeItems`, `entryAccelerator`) and `desktop/src/menu/mod.rs` (`entries_for`,
//! `native_accelerator`, the macOS application menu ids) build it.
//!
//! Slint lowers a `MenuBar` at compile time and a repeater cannot mix items, separators and
//! submenus, so the menu's structure is generated as markup (`pairdraw-menu.slint`, [`menu_slint_source`])
//! and every entry reads its title, enabled state, check state and shortcut from the `MenuModel`
//! global by its index, which the app fills at run time ([`MenuModelState`]).

use ui_commands::{
    KeyPlatform, MenuEntry, MenuGroup, ShortcutPlatform, app_menu_schema, editor_command_metadata,
    gives_up_its_key, key_commands, shortcut_token_to_accelerator,
};

/// Schema items the macOS application menu holds instead (`MACOS_APP_MENU_IDS`).
pub const MACOS_APP_MENU_IDS: [&str; 3] = ["settings", "about", "check-updates"];

/// The menu features a document opened from a local file turns on (`set_native_menu_features`);
/// `cloud-document` belongs to the dropped cloud feature (ADR-003).
pub const NATIVE_FEATURES: [&str; 1] = ["local-file"];

/// Entries of the shared schema this app leaves out of every menu, the ⌘K list and the shortcut
/// sheet, with the reason (the owner's decision of 2026-12-23). The schema itself is the web
/// app's and stays as it is.
pub const REMOVED: &[(&str, &str)] = &[
    (
        "view-multiplayer-cursors",
        "there is nobody else's cursor to show",
    ),
    ("export-video", "there is no video export"),
    ("insert-script", "scripts do not run here"),
    ("goodies", "the gallery is not part of this app"),
    ("dev-tools", "the native app has no web inspector"),
    ("profiler", "a web app entry"),
    ("view-shader-mode", "there is no shader mode"),
    ("present", "did what Preview does; Preview took its key"),
    (
        "save-to",
        "online storage is not part of this app; its settings page went with it",
    ),
];

pub fn is_removed(id: &str) -> bool {
    REMOVED.iter().any(|(removed, _)| *removed == id)
}

/// What an indexed native menu entry is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NativeKind {
    /// A top-level menu.
    Group,
    Item,
    Checkbox,
    Separator,
    Submenu,
}

/// One entry of the native menu, in depth-first order: its index is its slot in `MenuModel`.
#[derive(Clone, Debug, PartialEq)]
pub struct NativeEntry {
    pub index: usize,
    pub depth: usize,
    pub kind: NativeKind,
    pub id: String,
    pub label: String,
    /// The Tauri accelerator spelling (`CmdOrCtrl+Shift+K`) on this platform.
    pub accelerator: Option<String>,
    /// The schema's editor command, for command items.
    pub command: Option<String>,
    pub children: Vec<usize>,
}

/// `entryAccelerator(entry)`: the explicit accelerator, else the shortcut token (or the command's)
/// as an accelerator; macOS registers `acceleratorMac` when the entry has one.
pub fn entry_accelerator(entry: &MenuEntry, platform: ShortcutPlatform) -> Option<String> {
    if platform == ShortcutPlatform::Mac
        && let Some(mac) = entry.accelerator_mac.clone()
    {
        return Some(mac);
    }
    if let Some(accelerator) = entry.accelerator.clone() {
        return Some(accelerator);
    }
    let shortcut = entry.shortcut.clone().or_else(|| {
        entry
            .command
            .as_deref()
            .and_then(editor_command_metadata)
            .and_then(|metadata| metadata.shortcut.map(str::to_owned))
    });
    shortcut_token_to_accelerator(shortcut.as_deref())
}

fn catalogue_accelerator(id: &str, platform: KeyPlatform) -> Option<String> {
    let command = key_commands(platform).iter().find(|known| known.id == id)?;
    command.defaults.first()?.accelerator()
}

fn keys_of(platform: ShortcutPlatform) -> KeyPlatform {
    if platform == ShortcutPlatform::Mac {
        KeyPlatform::Mac
    } else {
        KeyPlatform::Other
    }
}

fn is_separator(entry: &MenuEntry) -> bool {
    entry.entry_type.as_deref() == Some("separator")
}

/// `nativeItems` then `entries_for`: browser-only entries, the macOS application menu's entries
/// and entries waiting for a feature that is off leave, with the separators they would strand.
fn native_items(
    entries: &[MenuEntry],
    platform: ShortcutPlatform,
    features: &[&str],
    followed: &[&str],
    removed: &[(&str, &str)],
) -> Vec<MenuEntry> {
    let mut items: Vec<MenuEntry> = Vec::new();
    for entry in entries {
        if entry.target.as_deref() == Some("browser")
            && !entry.id.as_deref().is_some_and(|id| followed.contains(&id))
        {
            continue;
        }
        if platform == ShortcutPlatform::Mac
            && entry
                .id
                .as_deref()
                .is_some_and(|id| MACOS_APP_MENU_IDS.contains(&id))
        {
            continue;
        }
        if entry
            .id
            .as_deref()
            .is_some_and(|id| removed.iter().any(|(gone, _)| *gone == id))
        {
            continue;
        }
        if entry
            .feature
            .as_deref()
            .is_some_and(|feature| !features.contains(&feature))
        {
            continue;
        }
        if is_separator(entry) {
            if items.last().is_some_and(|last| !is_separator(last)) {
                items.push(entry.clone());
            }
            continue;
        }
        let mut entry = entry.clone();
        entry.sub = native_items(&entry.sub, platform, features, followed, removed);
        items.push(entry);
    }
    while items.last().is_some_and(is_separator) {
        items.pop();
    }
    items
}

/// The native menu's groups (`cleanGroup` over `APP_MENU_SCHEMA`), without the groups left empty.
pub fn native_groups(
    platform: ShortcutPlatform,
    features: &[&str],
) -> Vec<(MenuGroup, Vec<MenuEntry>)> {
    groups_with(platform, features, &[], &[])
}

/// Browser-menu entries this app's menu shows too: the Tauri menu left them out because it could
/// not follow the selection that enables them, which this one does.
const FOLLOWED_ENTRIES: [&str; 1] = ["text-add-link"];

fn groups_with(
    platform: ShortcutPlatform,
    features: &[&str],
    followed: &[&str],
    removed: &[(&str, &str)],
) -> Vec<(MenuGroup, Vec<MenuEntry>)> {
    app_menu_schema()
        .into_iter()
        .filter(|group| group.target.as_deref() != Some("browser"))
        .map(|group| {
            let items = native_items(&group.items, platform, features, followed, removed);
            (group, items)
        })
        .filter(|(_, items)| items.iter().any(|entry| !is_separator(entry)))
        .collect()
}

/// Every native menu entry, flattened depth first.
pub fn native_entries(platform: ShortcutPlatform, features: &[&str]) -> Vec<NativeEntry> {
    fn push(
        out: &mut Vec<NativeEntry>,
        entry: &MenuEntry,
        depth: usize,
        platform: ShortcutPlatform,
    ) -> usize {
        let index = out.len();
        let kind = if is_separator(entry) {
            NativeKind::Separator
        } else if !entry.sub.is_empty() || entry.id.as_deref() == Some("open-recent") {
            NativeKind::Submenu
        } else if entry.checkbox {
            NativeKind::Checkbox
        } else {
            NativeKind::Item
        };
        out.push(NativeEntry {
            index,
            depth,
            kind: kind.clone(),
            id: entry.id.clone().unwrap_or_default(),
            label: entry.label.clone().unwrap_or_default(),
            accelerator: if matches!(kind, NativeKind::Item | NativeKind::Checkbox)
                && !gives_up_its_key(entry.id.as_deref().unwrap_or_default(), keys_of(platform))
            {
                // Some keys are only in the catalogue: the panels of this app, and `?`.
                entry_accelerator(entry, platform)
                    .or_else(|| catalogue_accelerator(entry.id.as_deref()?, keys_of(platform)))
            } else {
                None
            },
            command: entry.command.clone(),
            children: Vec::new(),
        });
        let mut children = Vec::new();
        for child in &entry.sub {
            children.push(push(out, child, depth + 1, platform));
        }
        out[index].children = children;
        index
    }
    let mut out = Vec::new();
    for (group, items) in groups_with(platform, features, &FOLLOWED_ENTRIES, REMOVED) {
        let index = out.len();
        out.push(NativeEntry {
            index,
            depth: 0,
            kind: NativeKind::Group,
            id: String::new(),
            label: group.label.clone(),
            accelerator: None,
            command: None,
            children: Vec::new(),
        });
        let mut children = Vec::new();
        for item in &items {
            children.push(push(&mut out, item, 1, platform));
        }
        out[index].children = children;
    }
    out
}

/// Slint `keys` parts for a Tauri accelerator. Slint's `Control` is ⌘ on macOS and Ctrl
/// elsewhere, as `CmdOrCtrl` is; Tauri's `Ctrl` on macOS is the ⌃ key, Slint's `Meta`.
pub fn accelerator_key_parts(accelerator: &str, platform: ShortcutPlatform) -> Option<Vec<String>> {
    // The key itself may be `+` (`CmdOrCtrl++`), so split from the end.
    let (mods, key) = match accelerator.strip_suffix("++") {
        Some(rest) => (rest, "+"),
        None => match accelerator.rsplit_once('+') {
            Some((mods, key)) => (mods, key),
            None => ("", accelerator),
        },
    };
    let mut parts: Vec<String> = Vec::new();
    for modifier in mods.split('+').filter(|part| !part.is_empty()) {
        let name = match modifier {
            "CmdOrCtrl" | "CommandOrControl" | "Cmd" | "Command" | "Super" => "Control",
            "Ctrl" | "Control" => {
                if platform == ShortcutPlatform::Mac {
                    "Meta"
                } else {
                    "Control"
                }
            }
            "Alt" | "Option" => "Alt",
            "Shift" => "Shift",
            _ => return None,
        };
        parts.push(name.to_owned());
    }
    let key_name = match key {
        "=" => "Equals".to_owned(),
        "-" => "HyphenMinus".to_owned(),
        "+" => "Plus".to_owned(),
        "," => "Comma".to_owned(),
        "." => "Period".to_owned(),
        "/" => "Slash".to_owned(),
        "\\" => "BackSlash".to_owned(),
        "[" => "OpenBracket".to_owned(),
        "]" => "CloseBracket".to_owned(),
        "'" => "Quote".to_owned(),
        ";" => "Semicolon".to_owned(),
        "`" => "BackQuote".to_owned(),
        "Enter" | "Return" => "Return".to_owned(),
        "Backspace" => "Backspace".to_owned(),
        "Delete" => "Delete".to_owned(),
        "Tab" => "Tab".to_owned(),
        "PageUp" => "PageUp".to_owned(),
        "PageDown" => "PageDown".to_owned(),
        "Escape" => "Escape".to_owned(),
        "Space" => "Space".to_owned(),
        single if single.chars().count() == 1 => {
            let ch = single.chars().next()?;
            if ch.is_ascii_alphabetic() {
                ch.to_ascii_uppercase().to_string()
            } else if ch.is_ascii_digit() {
                format!("Digit{ch}")
            } else {
                return None;
            }
        }
        other if other.starts_with('F') && other[1..].parse::<u8>().is_ok() => other.to_owned(),
        _ => return None,
    };
    // Slint matches a key with a shifted variant (digits, punctuation) by the character it types,
    // with or without Shift (`Shift?`): Shift+1 is the `!` the US layout types, the reference
    // layout of the TS key tokens.
    let shifted = match key_name.as_str() {
        "Digit1" => Some("Exclamation"),
        "Digit2" => Some("At"),
        "Digit3" => Some("Hash"),
        "Digit4" => Some("Dollar"),
        "Digit5" => Some("Percent"),
        "Digit6" => Some("Circumflex"),
        "Digit7" => Some("Ampersand"),
        "Digit8" => Some("Asterisk"),
        "Digit9" => Some("OpenParen"),
        "Digit0" => Some("CloseParen"),
        "Equals" => Some("Plus"),
        "HyphenMinus" => Some("Underscore"),
        "Comma" => Some("LessThan"),
        "Period" => Some("GreaterThan"),
        "Slash" => Some("QuestionMark"),
        "BackSlash" => Some("Pipe"),
        "OpenBracket" => Some("OpenCurlyBracket"),
        "CloseBracket" => Some("CloseCurlyBracket"),
        "Quote" => Some("DoubleQuote"),
        "Semicolon" => Some("Colon"),
        "BackQuote" => Some("Tilde"),
        _ => None,
    };
    let key_name = match shifted {
        Some(shifted) if parts.iter().any(|part| part == "Shift") => {
            parts.retain(|part| part != "Shift");
            shifted.to_owned()
        }
        _ => key_name,
    };
    parts.push(key_name);
    Some(parts)
}

/// Shortcuts that run in every state (`global` in `registry.ts`): files, settings, zoom and tabs.
const GLOBAL_ENTRIES: [&str; 7] = [
    "save",
    "save-as",
    "settings",
    "zoom-in",
    "zoom-out",
    "next-tab",
    "previous-tab",
];

/// The items whose ⌘ or ⌃ key still runs while a text field or the canvas text has the keyboard:
/// files, tabs, the window and the app's own switches (`APP_LEVEL_SHORTCUTS` and the global ones
/// of `registry.ts`).
const TYPING_ENTRIES: [&str; 13] = [
    "new",
    "new-tab",
    "open",
    "close",
    "quit",
    "save",
    "save-as",
    "settings",
    "toggle-ui",
    "next-tab",
    "previous-tab",
    "zoom-in",
    "zoom-out",
];

/// Whether a focused text field needs `entry`'s key for itself: every key but the app's own, so
/// ⌘B formats the letters picked and ⌘D leaves the layers alone (`fieldKeepsKey`). A key that
/// types is the field's for every item (`MenuModel.typed-keys`).
fn field_needs(entry: &NativeEntry) -> bool {
    !TYPING_ENTRIES.contains(&entry.id.as_str())
}

/// The states of `MenuWindow` in which an item gives its key up. Slint matches a menu bar's
/// shortcuts, and AppKit its key equivalents, before the focused item sees the key; an item
/// without a shortcut is in neither, and the mouse still runs it. Any item can have a key: the
/// user gives them (`shell::keymap`).
fn key_given_up(entry: &NativeEntry) -> String {
    let mut states = vec!["MenuModel.listening"];
    if field_needs(entry) {
        states.push("root.menu-typing");
    }
    if matches!(entry.id.as_str(), "edit.undo" | "edit.redo") {
        states.push("root.menu-history-held");
    } else if !GLOBAL_ENTRIES.contains(&entry.id.as_str()) {
        states.push("root.menu-keys-held");
    }
    states.join(" || ")
}

/// The `pairdraw-menu.slint` source: the `MenuModel` global and `MenuWindow`, a window with the native
/// menu bar whose entries read their state from `MenuModel` by index.
pub fn menu_slint_source(entries: &[NativeEntry], platform: ShortcutPlatform) -> String {
    let mut out = String::new();
    out.push_str("// Generated by `rust/desktop-ui/build.rs` from the `ui-commands` schema (`src/menu.rs`).\n\n");
    out.push_str("export global MenuModel {\n");
    out.push_str("    in-out property <[string]> titles;\n");
    out.push_str("    in-out property <[bool]> enabled;\n");
    out.push_str("    in-out property <[keys]> shortcuts;\n");
    out.push_str("    /// Keys that type a character: they are not the item's while a field has the caret or a dialog the keys.\n");
    out.push_str("    in-out property <[bool]> typed-keys;\n");
    out.push_str("    /// Settings searches for the keys pressed, or waits for new ones, which may be any item's.\n");
    out.push_str("    in-out property <bool> listening;\n");
    out.push_str("    /// It waits for new ones, which may be the app menu's too.\n");
    out.push_str("    in-out property <bool> recording;\n");
    out.push_str("    in-out property <[string]> recent-files;\n");
    out.push_str("    in-out property <bool> recent-enabled;\n");
    out.push_str("    in-out property <string> clear-recent-title: \"Clear Menu\";\n");
    for entry in entries
        .iter()
        .filter(|entry| entry.kind == NativeKind::Checkbox)
    {
        out.push_str(&format!(
            "    in-out property <bool> checked-{}: false;\n",
            entry.index
        ));
    }
    out.push_str(
        "    /// Off on the headless testing backend, which has no native menu bar to put it in.\n",
    );
    out.push_str("    in-out property <bool> native-menu: true;\n");
    out.push_str("    in-out property <string> window-menu-title: \"Window\";\n");
    out.push_str("    in-out property <string> minimize-label: \"Minimize\";\n");
    out.push_str("    in-out property <string> zoom-label: \"Zoom\";\n");
    out.push_str("    in-out property <string> about-label: \"About Pairdraw\";\n");
    out.push_str("    in-out property <string> settings-label: \"Settings…\";\n");
    out.push_str("    in-out property <string> quit-label: \"Quit Pairdraw\";\n");
    out.push_str("    callback app-activated(id: string);\n");
    out.push_str("    callback minimize-window();\n");
    out.push_str("    callback zoom-window();\n");
    out.push_str("    callback activated(index: int);\n");
    out.push_str("    callback recent-activated(index: int);\n");
    out.push_str("    callback clear-recent();\n");
    out.push_str("}\n\n");
    out.push_str("export component MenuWindow inherits Window {\n");
    out.push_str("    /// A text field has the keyboard, also the one that types on the canvas.\n");
    out.push_str("    in property <bool> menu-typing;\n");
    out.push_str("    /// An open dialog, menu, list or picker holds the canvas's keys (`overlayHoldsKeys`).\n");
    out.push_str("    in property <bool> menu-keys-held;\n");
    out.push_str("    /// The same for undo and redo, which a picker leaves to the document.\n");
    out.push_str("    in property <bool> menu-history-held;\n");
    out.push_str("    if MenuModel.native-menu: MenuBar {\n");
    fn emit(entries: &[NativeEntry], index: usize, indent: usize, out: &mut String) {
        let entry = &entries[index];
        let pad = " ".repeat(indent);
        match entry.kind {
            NativeKind::Separator => out.push_str(&format!("{pad}MenuSeparator {{ }}\n")),
            NativeKind::Group | NativeKind::Submenu => {
                out.push_str(&format!("{pad}Menu {{\n"));
                out.push_str(&format!("{pad}    title: MenuModel.titles[{index}];\n"));
                if entry.kind == NativeKind::Submenu {
                    out.push_str(&format!("{pad}    enabled: MenuModel.enabled[{index}];\n"));
                }
                if entry.id == "open-recent" {
                    out.push_str(&format!(
                        "{pad}    for path[i] in MenuModel.recent-files: MenuItem {{\n{pad}        title: path;\n{pad}        activated => {{ MenuModel.recent-activated(i); }}\n{pad}    }}\n"
                    ));
                    out.push_str(&format!(
                        "{pad}    if MenuModel.recent-files.length > 0: MenuSeparator {{ }}\n{pad}    if MenuModel.recent-files.length > 0: MenuItem {{\n{pad}        title: MenuModel.clear-recent-title;\n{pad}        activated => {{ MenuModel.clear-recent(); }}\n{pad}    }}\n"
                    ));
                }
                for child in &entry.children {
                    emit(entries, *child, indent + 4, out);
                }
                out.push_str(&format!("{pad}}}\n"));
            }
            NativeKind::Item | NativeKind::Checkbox => {
                out.push_str(&format!("{pad}MenuItem {{\n"));
                out.push_str(&format!("{pad}    title: MenuModel.titles[{index}];\n"));
                out.push_str(&format!("{pad}    enabled: MenuModel.enabled[{index}];\n"));
                out.push_str(&format!(
                    "{pad}    shortcut: {} || (MenuModel.typed-keys[{index}] && (root.menu-typing || root.menu-keys-held)) ? @keys() : MenuModel.shortcuts[{index}];\n",
                    key_given_up(entry)
                ));
                if entry.kind == NativeKind::Checkbox {
                    out.push_str(&format!("{pad}    checkable: true;\n"));
                    out.push_str(&format!(
                        "{pad}    checked <=> MenuModel.checked-{index};\n"
                    ));
                }
                out.push_str(&format!(
                    "{pad}    activated => {{ MenuModel.activated({index}); }}\n"
                ));
                out.push_str(&format!("{pad}}}\n"));
            }
        }
    }
    for entry in entries
        .iter()
        .filter(|entry| entry.kind == NativeKind::Group)
    {
        emit(entries, entry.index, 8, &mut out);
    }
    // Elsewhere the schema's own menus hold About and Settings, and the window has its buttons.
    if platform != ShortcutPlatform::Mac {
        out.push_str("    }\n}\n");
        return out;
    }
    // `MACOS_WINDOW_MENU` (`desktop/src/menu/mod.rs`): Minimize and Zoom; the application menu's
    // items carry a role and move into the macOS application menu (`install_app_menu`).
    out.push_str(
        r#"        Menu {
            title: MenuModel.window-menu-title;
            MenuItem {
                title: MenuModel.minimize-label;
                shortcut: MenuModel.recording ? @keys() : @keys(Control + M);
                activated => { MenuModel.minimize-window(); }
            }
            MenuItem {
                title: MenuModel.zoom-label;
                activated => { MenuModel.zoom-window(); }
            }
            MenuItem {
                title: MenuModel.about-label;
                role: about;
                activated => { MenuModel.app-activated("about"); }
            }
            MenuItem {
                title: MenuModel.settings-label;
                role: preferences;
                shortcut: MenuModel.recording ? @keys() : @keys(Control + Comma);
                activated => { MenuModel.app-activated("settings"); }
            }
            MenuItem { role: services; }
            MenuItem { role: hide; }
            MenuItem { role: hide-others; }
            MenuItem { role: show-all; }
            MenuItem {
                title: MenuModel.quit-label;
                role: quit;
                shortcut: MenuModel.recording ? @keys() : @keys(Control + Q);
                activated => { MenuModel.app-activated("quit"); }
            }
        }
    }
}
"#,
    );
    out
}

/// Rust accessors for the generated `checked-<index>` properties of `MenuModel`.
pub fn checked_accessors_source(entries: &[NativeEntry]) -> String {
    let checkboxes: Vec<usize> = entries
        .iter()
        .filter(|entry| entry.kind == NativeKind::Checkbox)
        .map(|entry| entry.index)
        .collect();
    let mut out = String::from(
        "// Generated by `rust/desktop-ui/build.rs` (`src/menu.rs`).\n\n/// Sets the check state of the native menu checkbox at `index`.\npub fn set_menu_checked(model: &MenuModel<'_>, index: usize, value: bool) {\n    match index {\n",
    );
    for index in &checkboxes {
        out.push_str(&format!(
            "        {index} => model.set_checked_{index}(value),\n"
        ));
    }
    out.push_str("        _ => {}\n    }\n}\n\n/// The check state of the native menu checkbox at `index`.\npub fn menu_checked_at(model: &MenuModel<'_>, index: usize) -> bool {\n    match index {\n");
    for index in &checkboxes {
        out.push_str(&format!(
            "        {index} => model.get_checked_{index}(),\n"
        ));
    }
    out.push_str("        _ => false,\n    }\n}\n");
    out
}

/// The `pairdraw-menu.slint` the app is built with on macOS, the reference OS (ADR-061).
pub fn generated_menu_source() -> String {
    menu_source_for(ShortcutPlatform::Mac)
}

/// The `pairdraw-menu.slint` the app is built with on `platform`.
pub fn menu_source_for(platform: ShortcutPlatform) -> String {
    menu_slint_source(&native_entries(platform, &NATIVE_FEATURES), platform)
}

/// The platform of a system by the name Rust gives it (`target_os`).
pub fn platform_of(target_os: &str) -> ShortcutPlatform {
    match target_os {
        "macos" => ShortcutPlatform::Mac,
        "windows" => ShortcutPlatform::Windows,
        _ => ShortcutPlatform::Linux,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accelerators_become_slint_key_parts() {
        let mac = ShortcutPlatform::Mac;
        assert_eq!(
            accelerator_key_parts("CmdOrCtrl+Shift+K", mac),
            Some(vec!["Control".into(), "Shift".into(), "K".into()])
        );
        assert_eq!(
            accelerator_key_parts("Shift+1", mac),
            Some(vec!["Exclamation".into()])
        );
        assert_eq!(
            accelerator_key_parts("CmdOrCtrl+=", mac),
            Some(vec!["Control".into(), "Equals".into()])
        );
        assert_eq!(
            accelerator_key_parts("Ctrl+G", mac),
            Some(vec!["Meta".into(), "G".into()])
        );
        assert_eq!(
            accelerator_key_parts("Alt+CmdOrCtrl+\\", mac),
            Some(vec!["Alt".into(), "Control".into(), "BackSlash".into()])
        );
    }

    /// Home's search takes the caret when Home comes to the front: the menu runs these there.
    #[test]
    fn a_focused_field_leaves_the_file_keys_to_the_menu() {
        let entries = native_entries(ShortcutPlatform::Mac, &["local-file"]);
        for id in ["new", "new-tab", "open", "close"] {
            let entry = entries.iter().find(|entry| entry.id == id).expect(id);
            assert!(entry.accelerator.is_some(), "{id} has a key");
            let given_up = key_given_up(entry);
            assert!(!given_up.contains("menu-typing"), "{id}: {given_up}");
        }
    }

    /// The native menu matches the Tauri generator's artifact (`desktop/generated/menu.json`):
    /// the same entries, labels, accelerators, checkboxes and submenus in the same order.
    #[test]
    fn native_menu_matches_the_tauri_menu_artifact() {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../desktop/generated/menu.json"
        );
        let text = std::fs::read_to_string(path).expect("menu.json");
        let oracle: serde_json::Value = serde_json::from_str(&text).expect("json");
        let platform = ShortcutPlatform::Linux;
        let groups = native_groups(platform, &["local-file", "cloud-document"]);
        let oracle = oracle.as_array().expect("groups");
        assert_eq!(groups.len(), oracle.len());
        fn same(entries: &[MenuEntry], oracle: &serde_json::Value, platform: ShortcutPlatform) {
            let oracle = oracle.as_array().expect("items");
            assert_eq!(entries.len(), oracle.len(), "{oracle:?}");
            for (entry, expected) in entries.iter().zip(oracle) {
                let field = |name: &str| {
                    expected
                        .get(name)
                        .and_then(|v| v.as_str())
                        .map(str::to_owned)
                };
                if is_separator(entry) {
                    assert_eq!(field("type").as_deref(), Some("separator"));
                    continue;
                }
                assert_eq!(entry.id, field("id"));
                assert_eq!(entry.label, field("label"), "{:?}", entry.id);
                assert_eq!(
                    entry_accelerator(entry, platform),
                    field("accelerator"),
                    "{:?}",
                    entry.id
                );
                assert_eq!(
                    entry.accelerator_mac,
                    field("acceleratorMac"),
                    "{:?}",
                    entry.id
                );
                assert_eq!(
                    entry.checkbox,
                    expected
                        .get("checkbox")
                        .and_then(|v| v.as_bool())
                        .unwrap_or(false),
                    "{:?}",
                    entry.id
                );
                same(
                    &entry.sub,
                    expected
                        .get("sub")
                        .unwrap_or(&serde_json::Value::Array(Vec::new())),
                    platform,
                );
            }
        }
        for ((group, items), expected) in groups.iter().zip(oracle) {
            assert_eq!(
                Some(group.label.as_str()),
                expected.get("label").and_then(|v| v.as_str())
            );
            same(items, &expected["items"], platform);
        }
    }

    /// What the catalogue of keys gives an entry is in the menu, on every system, and no other key.
    #[test]
    fn every_entry_of_the_menu_shows_the_key_the_catalogue_has_for_it() {
        // The same keys in any order of the modifiers; off the Mac `CmdOrCtrl` is `Ctrl`.
        let held = |key: &String, platform: ShortcutPlatform| {
            let key = match platform {
                ShortcutPlatform::Mac => key.clone(),
                _ => key.replace("CmdOrCtrl", "Ctrl"),
            };
            let mut parts: Vec<&str> = key.split('+').collect();
            parts.sort_unstable();
            parts.join("+")
        };
        for platform in [
            ShortcutPlatform::Mac,
            ShortcutPlatform::Windows,
            ShortcutPlatform::Linux,
        ] {
            let mut wrong = Vec::new();
            // A submenu has no key in a bar (Export Selection's is its PNG's).
            for entry in native_entries(platform, &NATIVE_FEATURES)
                .into_iter()
                .filter(|entry| matches!(entry.kind, NativeKind::Item | NativeKind::Checkbox))
            {
                let Some(command) = key_commands(keys_of(platform))
                    .iter()
                    .find(|command| command.id == entry.id)
                else {
                    continue;
                };
                let keys: Vec<String> = command
                    .defaults
                    .iter()
                    .filter_map(|key| key.accelerator())
                    .map(|key| held(&key, platform))
                    .collect();
                let right = match &entry.accelerator {
                    Some(shown) => keys.contains(&held(shown, platform)),
                    None => keys.is_empty(),
                };
                if !right {
                    wrong.push((entry.id, entry.accelerator, keys));
                }
            }
            assert!(wrong.is_empty(), "{platform:?}: {wrong:?}");
        }
    }

    /// Text > Add link is in this app's menu, although the Tauri menu left it to the browser one.
    #[test]
    fn the_app_menu_has_the_text_link_entry() {
        let platform = ShortcutPlatform::Mac;
        let entries = native_entries(platform, &NATIVE_FEATURES);
        assert_eq!(
            entries
                .iter()
                .filter(|entry| entry.id == "text-add-link")
                .count(),
            1
        );
        let tauri = native_groups(platform, &NATIVE_FEATURES);
        assert!(
            tauri
                .iter()
                .flat_map(|(_, items)| items)
                .all(|entry| entry.id.as_deref() != Some("text-add-link"))
        );
    }

    /// Windows and Linux find Settings and About in the schema's own menus, and nothing twice.
    #[test]
    fn only_macos_has_the_window_and_app_items() {
        let mac = menu_source_for(ShortcutPlatform::Mac);
        assert!(mac.contains("role: quit"));
        for platform in [ShortcutPlatform::Windows, ShortcutPlatform::Linux] {
            let source = menu_source_for(platform);
            assert!(!source.contains("role:"));
            assert_eq!(source.matches('{').count(), source.matches('}').count());
            let entries = native_entries(platform, &NATIVE_FEATURES);
            for id in MACOS_APP_MENU_IDS {
                assert_eq!(entries.iter().filter(|entry| entry.id == id).count(), 1);
            }
        }
    }

    /// Every accelerator of the macOS menu becomes a Slint shortcut.
    #[test]
    fn every_mac_accelerator_has_slint_keys() {
        for entry in native_entries(ShortcutPlatform::Mac, &NATIVE_FEATURES) {
            if let Some(accelerator) = entry.accelerator.as_deref() {
                let parts = accelerator_key_parts(accelerator, ShortcutPlatform::Mac)
                    .unwrap_or_else(|| panic!("{} {accelerator}", entry.id));
                assert!(
                    slint::Keys::from_parts(parts.iter().map(String::as_str)).is_ok(),
                    "{} {accelerator} {parts:?}",
                    entry.id
                );
            }
        }
    }
}
