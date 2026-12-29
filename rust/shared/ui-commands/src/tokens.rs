//! Shortcut token conversion and printing: `src/app/shell/menu/shortcut.ts` and
//! `packages/vue/src/editor/commands/shortcut.ts`.

use super::FIELD_EDIT_IDS;
use super::commands::command_metadata_checked;
use super::schema::{MenuEntry, MenuGroup, app_menu_schema, is_separator};

/// The three platforms `shortcutPlatform` distinguishes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShortcutPlatform {
    Mac,
    Windows,
    Linux,
}

impl ShortcutPlatform {
    fn is_mac(self) -> bool {
        self == Self::Mac
    }
}

/// `shortcutPlatform(userAgent)`: the OS the user agent names.
pub fn shortcut_platform(user_agent: &str) -> ShortcutPlatform {
    if user_agent.contains("Mac")
        || user_agent.contains("iPhone")
        || user_agent.contains("iPad")
        || user_agent.contains("iPod")
    {
        return ShortcutPlatform::Mac;
    }
    if user_agent.contains("Win") {
        return ShortcutPlatform::Windows;
    }
    ShortcutPlatform::Linux
}

fn modifier_display(platform: ShortcutPlatform, modifier: &str) -> Option<&'static str> {
    match (platform, modifier) {
        (ShortcutPlatform::Mac, "MOD") => Some("⌘"),
        (ShortcutPlatform::Mac, "SHIFT") => Some("⇧"),
        (ShortcutPlatform::Mac, "ALT") => Some("⌥"),
        (ShortcutPlatform::Mac, "CTRL") => Some("⌃"),
        (_, "MOD") => Some("Ctrl"),
        (_, "SHIFT") => Some("Shift"),
        (_, "ALT") => Some("Alt"),
        (_, "CTRL") => Some("Ctrl"),
        _ => None,
    }
}

/// `CTRL` beside `MOD`, which is Ctrl itself off macOS: the key of the system's own.
pub(crate) fn second_control(platform: ShortcutPlatform) -> Option<&'static str> {
    match platform {
        ShortcutPlatform::Mac => None,
        ShortcutPlatform::Windows => Some("Win"),
        ShortcutPlatform::Linux => Some("Super"),
    }
}

fn key_display(key: &str) -> &str {
    match key {
        "⌫" => "Backspace",
        "⇥" => "Tab",
        "↩" => "Enter",
        "⇞" => "PageUp",
        "⇟" => "PageDown",
        other => other,
    }
}

fn modifier_rank(platform: ShortcutPlatform, modifier: &str) -> usize {
    let order: &[&str] = if platform.is_mac() {
        &["CTRL", "ALT", "SHIFT", "MOD"]
    } else {
        &["MOD", "CTRL", "ALT", "SHIFT"]
    };
    order
        .iter()
        .position(|candidate| *candidate == modifier)
        .unwrap_or(usize::MAX)
}

/// `formatShortcut(shortcut, platform)`: the keys as the platform prints them.
pub fn format_shortcut(shortcut: Option<&str>, platform: ShortcutPlatform) -> Option<String> {
    spell(shortcut, platform, None)
}

/// [`format_shortcut`] as the native app shows it: the web app calls both modifiers of `MOD+CTRL` Ctrl off macOS.
pub fn shown_shortcut(shortcut: Option<&str>, platform: ShortcutPlatform) -> Option<String> {
    let shown = spell(shortcut, platform, second_control(platform))?;
    // The web app leaves this sign of a Mac as it is.
    Some(if platform.is_mac() {
        shown
    } else {
        shown.replace('⌦', "Delete")
    })
}

fn spell(
    shortcut: Option<&str>,
    platform: ShortcutPlatform,
    beside_mod: Option<&'static str>,
) -> Option<String> {
    let shortcut = shortcut?;
    if shortcut.is_empty() {
        return None;
    }
    let combos: Vec<String> = shortcut
        .split(' ')
        .map(|combo| {
            let parts: Vec<&str> = combo.split('+').filter(|part| !part.is_empty()).collect();
            let mut modifiers: Vec<&str> = Vec::new();
            let mut keys: Vec<String> = Vec::new();
            for part in parts {
                if modifier_display(platform, part).is_some() {
                    modifiers.push(part);
                } else if platform.is_mac() {
                    keys.push(part.to_owned());
                } else {
                    keys.push(key_display(part).to_owned());
                }
            }
            modifiers.sort_by_key(|modifier| modifier_rank(platform, modifier));
            let separator = if platform.is_mac() { "" } else { "+" };
            let mut pieces: Vec<String> = modifiers
                .iter()
                .filter_map(|modifier| match beside_mod {
                    Some(name) if *modifier == "CTRL" && modifiers.contains(&"MOD") => Some(name),
                    _ => modifier_display(platform, modifier),
                })
                .map(str::to_owned)
                .collect();
            pieces.extend(keys);
            pieces.join(separator)
        })
        .collect();
    Some(combos.join(" "))
}

/// `normalizeShortcutToken`: mac key glyphs as the names other platforms print.
pub fn normalize_shortcut_token(shortcut: &str) -> String {
    if shortcut == "⌫" {
        return "Backspace".to_owned();
    }
    shortcut
        .replace('↩', "Enter")
        .replace('⇞', "PageUp")
        .replace('⇟', "PageDown")
}

/// The `/(^|\+)([A-Z])$/` step of `shortcutTokenToTinykeys`: a trailing single uppercase letter
/// becomes its key code (`+K` -> `+KeyK`).
fn letter_to_key_code(text: String) -> String {
    let mut chars: Vec<char> = text.chars().collect();
    let last = match chars.last() {
        Some(ch) if ch.is_ascii_uppercase() => *ch,
        _ => return text,
    };
    if chars.len() == 1 {
        return format!("Key{last}");
    }
    if chars[chars.len() - 2] == '+' {
        chars.pop();
        let mut out: String = chars.into_iter().collect();
        out.push_str("Key");
        out.push(last);
        return out;
    }
    text
}

/// `shortcutTokenToTinykeys`: a menu token (`MOD+SHIFT+K`) as tinykeys spells it.
pub fn shortcut_token_to_tinykeys(shortcut: Option<&str>) -> Option<String> {
    let shortcut = shortcut.filter(|shortcut| !shortcut.is_empty())?;
    let text = normalize_shortcut_token(shortcut)
        .replace("MOD", "$mod")
        .replace("CTRL", "Control")
        .replace("SHIFT", "Shift")
        .replace("ALT", "Alt");
    Some(letter_to_key_code(text))
}

/// `shortcutTokenToAccelerator`: a menu token as Tauri's accelerator spelling.
pub fn shortcut_token_to_accelerator(shortcut: Option<&str>) -> Option<String> {
    let shortcut = shortcut.filter(|shortcut| !shortcut.is_empty())?;
    Some(
        normalize_shortcut_token(shortcut)
            .replace("MOD", "CmdOrCtrl")
            .replace("CTRL", "Ctrl")
            .replace("SHIFT", "Shift")
            .replace("ALT", "Alt"),
    )
}

/// `platformShortcut(entry)`: the entry's shortcut token on this platform.
pub fn platform_shortcut(entry: &MenuEntry, platform: ShortcutPlatform) -> Option<String> {
    if platform.is_mac() {
        entry
            .shortcut_mac
            .clone()
            .or_else(|| entry.shortcut.clone())
    } else {
        entry.shortcut.clone()
    }
}

fn menu_shortcut_in_entries(
    entries: &[MenuEntry],
    id: &str,
    platform: ShortcutPlatform,
) -> Result<Option<String>, String> {
    for entry in entries {
        if is_separator(entry) {
            continue;
        }
        if entry.id.as_deref() == Some(id) {
            if let Some(shortcut) = platform_shortcut(entry, platform) {
                return Ok(Some(shortcut));
            }
            if let Some(command) = entry
                .command
                .as_deref()
                .filter(|command| !command.is_empty())
            {
                let metadata = command_metadata_checked(command)?;
                return Ok(metadata.shortcut.map(str::to_owned));
            }
            return Ok(None);
        }
        if !entry.sub.is_empty() {
            let found = menu_shortcut_in_entries(&entry.sub, id, platform)?;
            if let Some(shortcut) = found
                && !shortcut.is_empty()
            {
                return Ok(Some(shortcut));
            }
        }
    }
    Ok(None)
}

/// `appMenuShortcut(id)`: the id's shortcut token on `platform`, submenus included.
pub fn app_menu_shortcut(id: &str, platform: ShortcutPlatform) -> Result<Option<String>, String> {
    for group in app_menu_schema() {
        let shortcut = menu_shortcut_in_entries(&group.items, id, platform)?;
        if let Some(shortcut) = shortcut
            && !shortcut.is_empty()
        {
            return Ok(Some(shortcut));
        }
    }
    Ok(None)
}

fn collect_shortcuts(
    entries: &[MenuEntry],
    shortcuts: &mut Vec<String>,
    keep_field_edits: bool,
) -> Result<(), String> {
    for entry in entries {
        if is_separator(entry) {
            continue;
        }
        let id = entry.id.as_deref().unwrap_or("");
        if keep_field_edits || !FIELD_EDIT_IDS.contains(&id) {
            let shortcut = match &entry.shortcut {
                Some(shortcut) => Some(shortcut.clone()),
                None => match entry
                    .command
                    .as_deref()
                    .filter(|command| !command.is_empty())
                {
                    Some(command) => command_metadata_checked(command)?
                        .shortcut
                        .map(str::to_owned),
                    None => None,
                },
            };
            if let Some(shortcut) = shortcut
                && !shortcut.is_empty()
            {
                shortcuts.push(shortcut);
            }
        }
        if !entry.sub.is_empty() {
            collect_shortcuts(&entry.sub, shortcuts, keep_field_edits)?;
        }
    }
    Ok(())
}

/// `appMenuShortcuts(groups)`: every shortcut the menu assigns on this platform, as stored,
/// except the edits a focused text field does itself, in menu order.
pub fn app_menu_shortcuts(groups: Option<&[MenuGroup]>) -> Result<Vec<String>, String> {
    let owned;
    let groups = match groups {
        Some(groups) => groups,
        None => {
            owned = app_menu_schema();
            &owned
        }
    };
    let mut shortcuts = Vec::new();
    for group in groups {
        collect_shortcuts(&group.items, &mut shortcuts, false)?;
    }
    Ok(shortcuts)
}

/// `appMenuShortcutLabel(id)`: the id's shortcut as this platform prints it.
pub fn app_menu_shortcut_label(id: &str, user_agent: &str) -> Result<Option<String>, String> {
    let platform = shortcut_platform(user_agent);
    let shortcut = app_menu_shortcut(id, platform)?;
    Ok(format_shortcut(shortcut.as_deref(), platform))
}

/// `appMenuTinykeysShortcut(id)`: the id's shortcut in tinykeys spelling.
pub fn app_menu_tinykeys_shortcut(
    id: &str,
    platform: ShortcutPlatform,
) -> Result<Option<String>, String> {
    let shortcut = app_menu_shortcut(id, platform)?;
    Ok(shortcut_token_to_tinykeys(shortcut.as_deref()))
}

/// `appMenuAccelerator(id)`: the id's shortcut in accelerator spelling.
pub fn app_menu_accelerator(
    id: &str,
    platform: ShortcutPlatform,
) -> Result<Option<String>, String> {
    let shortcut = app_menu_shortcut(id, platform)?;
    Ok(shortcut_token_to_accelerator(shortcut.as_deref()))
}
