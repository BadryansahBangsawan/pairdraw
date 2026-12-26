//! The app menu where the system has no bar for it: Linux. A button beside "More" opens it as a menu of the app, with
//! the titles, keys and states the menu bar of macOS and Windows has.

use slint::{ComponentHandle as _, Model as _};

use super::context_menu::{ListPlace, MenuAction, MenuEntry, app_shortcut};
use super::{NativeKind, Shell, menu_checked_at};
use crate::MenuModel;

impl Shell {
    pub(super) fn open_app_menu(&mut self, x: f32, y: f32, size: f32) {
        self.refresh_menu();
        let entries = self.app_menu_entries();
        self.open_dropdown(entries, ListPlace::under((x, y, size), 160.0));
    }

    /// Every menu with its items, as `refresh_menu` left them in the model.
    pub fn app_menu_entries(&self) -> Vec<MenuEntry> {
        let Some(window) = self.window() else {
            return Vec::new();
        };
        let model = window.global::<MenuModel>();
        self.entries
            .iter()
            .filter(|entry| entry.kind == NativeKind::Group)
            .map(|group| {
                let mut items = Vec::new();
                for &child in &group.children {
                    self.add_app_menu_item(&model, child, &mut items);
                }
                if items.last().is_some_and(MenuEntry::is_separator) {
                    items.pop();
                }
                MenuEntry::submenu(self.app_menu_title(&model, group.index), items)
            })
            .collect()
    }

    fn app_menu_title(&self, model: &MenuModel<'_>, index: usize) -> String {
        model
            .get_titles()
            .row_data(index)
            .unwrap_or_default()
            .into()
    }

    fn add_app_menu_item(&self, model: &MenuModel<'_>, index: usize, items: &mut Vec<MenuEntry>) {
        let entry = &self.entries[index];
        let title = self.app_menu_title(model, index);
        match entry.kind {
            NativeKind::Item | NativeKind::Checkbox => {
                let item = MenuEntry::new(title, MenuAction::Native(index))
                    .shortcut(app_shortcut(&entry.id))
                    .disabled(!model.get_enabled().row_data(index).unwrap_or_default());
                items.push(if entry.kind == NativeKind::Checkbox {
                    item.checked(menu_checked_at(model, index))
                } else {
                    item
                });
            }
            NativeKind::Separator => part(items),
            // A menu here opens one level, so an inner menu lies open between two lines, its name before each item.
            NativeKind::Group | NativeKind::Submenu => {
                part(items);
                let from = items.len();
                if entry.id == "open-recent" {
                    for (at, name) in model.get_recent_files().iter().enumerate() {
                        items.push(MenuEntry::new(name.into(), MenuAction::Recent(at)));
                    }
                }
                for &child in &entry.children {
                    self.add_app_menu_item(model, child, items);
                }
                let name = title.trim_end_matches('…');
                for item in &mut items[from..] {
                    if !item.is_separator() {
                        item.label = format!("{name}: {}", item.label);
                    }
                }
                part(items);
            }
        }
    }
}

/// A line under what is there, but never two, nor one at the top.
fn part(items: &mut Vec<MenuEntry>) {
    if items.last().is_some_and(|last| !last.is_separator()) {
        items.push(MenuEntry::separator());
    }
}
