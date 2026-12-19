//! The keyboard shortcut sheet's pure helpers: `src/app/shell/keyboard/sheet.ts`.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};
use unicode_normalization::UnicodeNormalization;

/// The key that opens the sheet, as the sheet and tooltips print it.
pub const SHORTCUT_SHEET_SHORTCUT: &str = "?";
/// The keys that open the sheet: `?` by the character typed, wherever the layout puts it.
pub const SHORTCUT_SHEET_KEYBINDINGS: &[&str] = &["Shift+?"];

/// One entry of the sheet (`ShortcutSheetEntry`).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ShortcutSheetEntry {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gesture: Option<String>,
    pub id: String,
    pub label: String,
    pub shortcut: String,
}

/// One section of the sheet (`ShortcutSheetSection`).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ShortcutSheetSection {
    pub entries: Vec<ShortcutSheetEntry>,
    pub id: String,
    pub label: String,
}

/// A menu entry as `menuShortcutEntries` reads it (`MenuEntry` of the vue menu model).
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SheetMenuEntry {
    pub menu_id: Option<String>,
    pub id: Option<String>,
    pub label: String,
    pub shortcut: Option<String>,
    pub separator: bool,
    pub sub: Vec<SheetMenuEntry>,
}

/// `menuShortcutEntries(entries)`: every item of a menu, its submenus included, that has a
/// shortcut, in menu order.
pub fn menu_shortcut_entries(entries: &[SheetMenuEntry]) -> Vec<ShortcutSheetEntry> {
    let mut out = Vec::new();
    for entry in entries {
        if entry.separator {
            continue;
        }
        let children = menu_shortcut_entries(&entry.sub);
        let shortcut = match &entry.shortcut {
            Some(shortcut) if !shortcut.is_empty() => shortcut,
            _ => {
                out.extend(children);
                continue;
            }
        };
        let id = entry
            .menu_id
            .clone()
            .or_else(|| entry.id.clone())
            .unwrap_or_else(|| entry.label.clone());
        out.push(ShortcutSheetEntry {
            gesture: None,
            id,
            label: entry.label.clone(),
            shortcut: shortcut.clone(),
        });
        out.extend(children);
    }
    out
}

/// `shortcutSheetSections(sections)`: drop empty sections and entries listed twice under the
/// same keys, pointer action and name.
pub fn shortcut_sheet_sections(sections: &[ShortcutSheetSection]) -> Vec<ShortcutSheetSection> {
    let mut seen: HashSet<String> = HashSet::new();
    let mut out = Vec::new();
    for section in sections {
        let mut entries = Vec::new();
        for entry in &section.entries {
            let key = format!(
                "{}\0{}\0{}",
                entry.shortcut,
                entry.gesture.as_deref().unwrap_or(""),
                entry.label
            );
            if !seen.insert(key) {
                continue;
            }
            entries.push(entry.clone());
        }
        if !entries.is_empty() {
            out.push(ShortcutSheetSection {
                entries,
                id: section.id.clone(),
                label: section.label.clone(),
            });
        }
    }
    out
}

/// `shortcutKeyGroups(shortcut)`: each alternative's key caps. Only `, ` and space part them.
pub fn shortcut_key_groups(shortcut: &str) -> Vec<Vec<String>> {
    shortcut
        .split(", ")
        .map(|alternative| {
            alternative
                .split(' ')
                .filter(|part| !part.is_empty())
                .map(str::to_owned)
                .collect::<Vec<String>>()
        })
        .filter(|caps| !caps.is_empty())
        .collect()
}

fn search_text(value: &str) -> String {
    let normalized: String = value.nfkc().collect();
    let lowered = normalized.to_lowercase();
    let mut out = String::with_capacity(lowered.len());
    let mut pending_space = false;
    for ch in lowered.chars() {
        if ch.is_whitespace() || ch == '\u{feff}' {
            pending_space = !out.is_empty();
        } else {
            if pending_space {
                out.push(' ');
                pending_space = false;
            }
            out.push(ch);
        }
    }
    out
}

/// `filterShortcutSheet(sections, query)`: entries whose name, keys or pointer action contain the
/// query; a section's name matches all of it.
pub fn filter_shortcut_sheet(
    sections: &[ShortcutSheetSection],
    query: &str,
) -> Vec<ShortcutSheetSection> {
    let needle = search_text(query);
    if needle.is_empty() {
        return sections.to_vec();
    }
    let mut out = Vec::new();
    for section in sections {
        if search_text(&section.label).contains(&needle) {
            out.push(section.clone());
            continue;
        }
        let entries: Vec<ShortcutSheetEntry> = section
            .entries
            .iter()
            .filter(|entry| {
                search_text(&entry.label).contains(&needle)
                    || search_text(&entry.shortcut).contains(&needle)
                    || search_text(entry.gesture.as_deref().unwrap_or("")).contains(&needle)
            })
            .cloned()
            .collect();
        if !entries.is_empty() {
            out.push(ShortcutSheetSection {
                entries,
                id: section.id.clone(),
                label: section.label.clone(),
            });
        }
    }
    out
}
