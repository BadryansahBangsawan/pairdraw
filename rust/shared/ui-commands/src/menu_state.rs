//! Menu enablement, checked state and the built menu model: `src/app/shell/menu/app-menu.ts`
//! (`disabled`, `checked`, `isVisible`, `translatedMenuItemLabels`, `buildEntry`) and
//! `features.ts` (`menuFeatureAvailable`), as pure functions over a plain input state.

use std::collections::HashMap;

use serde::ser::SerializeStruct;
use serde::{Serialize, Serializer};

use super::MENU_ITEMS_NEEDING_SELECTION;
use super::schema::{MenuEntry, MenuGroup, app_menu_schema, is_separator};
use super::tokens::app_menu_shortcut_label;

/// The menu features an entry can wait for (`AppMenuFeature`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuFeature {
    LocalFile,
    CloudDocument,
}

impl MenuFeature {
    pub fn parse(name: &str) -> Result<Self, String> {
        match name {
            "local-file" => Ok(Self::LocalFile),
            "cloud-document" => Ok(Self::CloudDocument),
            other => Err(format!("TypeError: available[{other}] is not a function")),
        }
    }
}

/// The plain input state every menu enablement and checked-state rule reads. The native app fills
/// it from the Rust editor and shell instead of the Vue store.
#[derive(Clone, Debug, PartialEq)]
pub struct MenuInputState {
    pub has_writable_source: bool,
    /// `getStorageBinding()` is set: the document lives behind a storage provider, not a plain file.
    pub has_storage_binding: bool,
    /// `isCloudBinding(getStorageBinding())`.
    pub is_cloud_binding: bool,
    pub selected_count: usize,
    /// A selected node's `layoutMode !== 'NONE'` (`remove-auto-layout`), missing nodes count as
    /// having auto layout like the TS optional chain does.
    pub selected_has_auto_layout: bool,
    pub text_selected_count: usize,
    pub visible_pane_count: usize,
    pub max_visible_panes: usize,
    pub can_start_shader_mode: bool,
    pub text_link_targets: usize,
    pub replaceable_instance_layers: usize,
    pub can_auto_arrange_nodes: bool,
    pub autosave_enabled: bool,
    pub profiler_hud_visible: bool,
    pub show_rulers: bool,
    pub show_annotations: Option<bool>,
    pub show_pixel_grid: Option<bool>,
    pub show_layout_grids: Option<bool>,
    pub show_remote_cursors: bool,
    pub comments_show_on_canvas: bool,
    pub layers_panel_open: bool,
    pub design_panel_open: bool,
    pub snapping_geometry: bool,
    pub snapping_objects: bool,
    pub snapping_pixel_grid: bool,
    pub theme: String,
}

impl Default for MenuInputState {
    fn default() -> Self {
        Self {
            has_writable_source: false,
            has_storage_binding: false,
            is_cloud_binding: false,
            selected_count: 0,
            selected_has_auto_layout: false,
            text_selected_count: 0,
            visible_pane_count: 1,
            max_visible_panes: 2,
            can_start_shader_mode: false,
            text_link_targets: 0,
            replaceable_instance_layers: 0,
            can_auto_arrange_nodes: false,
            autosave_enabled: false,
            profiler_hud_visible: false,
            show_rulers: false,
            show_annotations: None,
            show_pixel_grid: None,
            show_layout_grids: None,
            show_remote_cursors: false,
            comments_show_on_canvas: false,
            layers_panel_open: false,
            design_panel_open: false,
            snapping_geometry: true,
            snapping_objects: true,
            snapping_pixel_grid: true,
            theme: "light".to_owned(),
        }
    }
}

/// What kind of control a menu entry becomes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuRole {
    Separator,
    Checkbox,
    Submenu,
    Item,
}

/// The derived role of a schema entry (`isMenuSeparator`, `isMenuCheckbox`, `hasMenuSubItems`).
pub fn menu_role(entry: &MenuEntry) -> MenuRole {
    if is_separator(entry) {
        MenuRole::Separator
    } else if entry.checkbox {
        MenuRole::Checkbox
    } else if !entry.sub.is_empty() {
        MenuRole::Submenu
    } else {
        MenuRole::Item
    }
}

/// `menuFeatureAvailable(feature)`: whether a feature an item waits for is available.
pub fn menu_feature_available(
    feature: Option<&str>,
    state: &MenuInputState,
) -> Result<bool, String> {
    let Some(name) = feature else {
        return Ok(true);
    };
    match MenuFeature::parse(name)? {
        // `hasWritableSource() && !getStorageBinding()`
        MenuFeature::LocalFile => Ok(state.has_writable_source && !state.has_storage_binding),
        // `isCloudBinding(getStorageBinding())`
        MenuFeature::CloudDocument => Ok(state.is_cloud_binding),
    }
}

/// `isVisible(entry)`: browser-menu visibility of a schema entry on this state.
pub fn menu_entry_visible(entry: &MenuEntry, state: &MenuInputState) -> Result<bool, String> {
    Ok(entry.target.as_deref() != Some("native")
        && menu_feature_available(entry.feature.as_deref(), state)?)
}

/// `disabled(item)` of `app-menu.ts`, or `None` when the item has no disabled rule.
pub fn menu_disabled(id: &str, state: &MenuInputState) -> Option<bool> {
    if MENU_ITEMS_NEEDING_SELECTION.contains(&id) {
        return Some(state.selected_count == 0);
    }
    match id {
        "view-split-right" | "view-split-down" => {
            Some(state.visible_pane_count >= state.max_visible_panes)
        }
        "view-shader-mode" => Some(!state.can_start_shader_mode),
        "text-add-link" => Some(state.text_link_targets == 0),
        "paste-to-replace"
        | "selection.rename"
        | "arrange.align-left"
        | "arrange.align-center"
        | "arrange.align-right"
        | "arrange.align-top"
        | "arrange.align-middle"
        | "arrange.align-bottom" => Some(state.selected_count == 0),
        "replace-in-instance" => Some(state.replaceable_instance_layers == 0),
        "remove-auto-layout" => Some(!state.selected_has_auto_layout),
        "arrange-layout" => Some(!state.can_auto_arrange_nodes),
        "text.bold" | "text.italic" | "text.underline" => Some(state.text_selected_count == 0),
        _ => None,
    }
}

/// `checked(item)` of `app-menu.ts`, or `None` when the item is not a checkbox.
pub fn menu_checked(id: &str, state: &MenuInputState) -> Option<bool> {
    match id {
        "autosave" => Some(state.autosave_enabled),
        "profiler" => Some(state.profiler_hud_visible),
        "view-rulers" => Some(state.show_rulers),
        "view-annotations" => Some(state.show_annotations == Some(true)),
        "view-pixel-grid" => Some(state.show_pixel_grid != Some(false)),
        "view-layout-grids" => Some(state.show_layout_grids != Some(false)),
        "view-multiplayer-cursors" => Some(state.show_remote_cursors),
        "view-comments" => Some(state.comments_show_on_canvas),
        "view-layers-panel" => Some(state.layers_panel_open),
        "view-properties-panel" => Some(state.design_panel_open),
        "snap-geometry" => Some(state.snapping_geometry),
        "snap-objects" => Some(state.snapping_objects),
        "snap-pixel-grid" => Some(state.snapping_pixel_grid),
        "theme-light" => Some(state.theme == "light"),
        "theme-dark" => Some(state.theme == "dark"),
        "theme-auto" => Some(state.theme == "auto"),
        _ => None,
    }
}

/// The i18n key each menu entry id translates through (`translatedMenuItemLabels` of
/// `app-menu.ts`).
pub fn translated_label_key(id: &str) -> Option<&'static str> {
    match id {
        "new" => Some("new"),
        "new-tab" => Some("newTab"),
        "open" => Some("open"),
        "place-image" => Some("placeImage"),
        "open-tour" => Some("openTour"),
        "diagnostics" => Some("diagnostics"),
        "save" => Some("save"),
        "save-as" => Some("saveAs"),
        "save-to" => Some("saveTo"),
        "save-version" => Some("saveToVersionHistory"),
        "version-history" => Some("showVersionHistory"),
        "export-selection" => Some("exportSelection"),
        "export-pdf" => Some("exportFramesToPDF"),
        "export-video" => Some("exportPrototypeVideo"),
        "autosave" => Some("autosave"),
        "close" => Some("closeTab"),
        "previous-tab" => Some("selectPreviousTab"),
        "next-tab" => Some("selectNextTab"),
        "copy" => Some("copy"),
        "cut" => Some("cut"),
        "paste" => Some("paste"),
        "paste-to-replace" => Some("pasteToReplace"),
        "replace-in-instance" => Some("replaceInInstance"),
        "selection.rename" => Some("renameSelection"),
        "find-layers" => Some("findLayers"),
        "selection.moveToPage" => Some("moveToPage"),
        "arrange-layout" => Some("autoArrange"),
        "language" => Some("language"),
        "preferences" => Some("preferences"),
        "settings" => Some("settings"),
        "variables" => Some("variables"),
        "insert-icon" => Some("insertIcon"),
        "insert-script" => Some("insertScript"),
        "goodies" => Some("goodies"),
        "view-rulers" => Some("rulers"),
        "view-pixel-grid" => Some("pixelGrid"),
        "view-multiplayer-cursors" => Some("multiplayerCursors"),
        "view-comments" => Some("comments"),
        "view-layers-panel" => Some("layersPanel"),
        "view-properties-panel" => Some("designPanel"),
        "keyboard-shortcuts" => Some("keyboardShortcuts"),
        "remove-auto-layout" => Some("removeAutoLayout"),
        "snap-geometry" => Some("snapToGeometry"),
        "snap-objects" => Some("snapToObjects"),
        "snap-pixel-grid" => Some("snapToPixelGrid"),
        "profiler" => Some("profiler"),
        "toggle-ui" => Some("toggleUI"),
        "toggle-preview" => Some("togglePreview"),
        "present" => Some("present"),
        "view-shader-mode" => Some("shaderMode"),
        "theme" => Some("theme"),
        "theme-light" => Some("themeLight"),
        "theme-dark" => Some("themeDark"),
        "theme-auto" => Some("themeAuto"),
        "zoom-in" => Some("zoomIn"),
        "zoom-out" => Some("zoomOut"),
        "view-zoom-tool" => Some("zoomTool"),
        "view-split-right" => Some("splitRight"),
        "view-split-down" => Some("splitDown"),
        "text.bold" => Some("bold"),
        "text.italic" => Some("italic"),
        "text.underline" => Some("underline"),
        "text-add-link" => Some("addLink"),
        "arrange.align-left" => Some("arrangeAlignLeft"),
        "arrange.align-center" => Some("arrangeAlignCenter"),
        "arrange.align-right" => Some("arrangeAlignRight"),
        "arrange.align-top" => Some("arrangeAlignTop"),
        "arrange.align-middle" => Some("arrangeAlignMiddle"),
        "arrange.align-bottom" => Some("arrangeAlignBottom"),
        _ => None,
    }
}

/// One built menu entry: an action (or submenu) entry with sorted keys, or a bare separator.
#[derive(Clone, Debug, PartialEq)]
pub struct MenuEntryView {
    pub checked: Option<bool>,
    pub disabled: Option<bool>,
    pub label: String,
    pub menu_id: Option<String>,
    pub shortcut: Option<String>,
    pub sub: Option<Vec<MenuEntryView>>,
    pub separator: Option<bool>,
}

impl Serialize for MenuEntryView {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        if self.separator == Some(true) {
            let mut state = serializer.serialize_struct("MenuEntryView", 1)?;
            state.serialize_field("separator", &true)?;
            return state.end();
        }
        let len = 5 + usize::from(self.sub.is_some());
        let mut state = serializer.serialize_struct("MenuEntryView", len)?;
        state.serialize_field("checked", &self.checked)?;
        state.serialize_field("disabled", &self.disabled)?;
        state.serialize_field("label", &self.label)?;
        state.serialize_field("menuId", &self.menu_id)?;
        state.serialize_field("shortcut", &self.shortcut)?;
        if let Some(sub) = &self.sub {
            state.serialize_field("sub", sub)?;
        }
        state.end()
    }
}

impl MenuEntryView {
    fn separator() -> Self {
        Self {
            checked: None,
            disabled: None,
            label: String::new(),
            menu_id: None,
            shortcut: None,
            sub: None,
            separator: Some(true),
        }
    }
}

/// One built top-level menu, in the serialized key order.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct MenuGroupView {
    pub items: Vec<MenuEntryView>,
    pub label: String,
}

/// A page entry for `selection.moveToPage`.
#[derive(Clone, Debug, PartialEq)]
pub struct PageRef {
    pub id: String,
    pub name: String,
}

/// The i18n labels the menu builder asks for: the app passes its theme strings; the driver passes
/// the recording's markers.
pub trait MenuLabels {
    /// The group label for the lowercased schema label `key`.
    fn group(&self, key: &str) -> String;
    /// The item label for the i18n `key` (an entry in `translated_label_key`).
    fn item(&self, key: &str) -> String;
    /// The label of a command menu entry (`EditorCommand.label`).
    fn command(&self, id: &str) -> String;
}

/// Everything `build_top_menus` reads besides the schema.
pub struct MenuBuild<'a> {
    pub state: &'a MenuInputState,
    /// The user agent `shortcutPlatform` reads to format shortcuts and choose `shortcutMac`.
    pub user_agent: &'a str,
    pub command_enabled: &'a HashMap<String, bool>,
    pub other_pages: &'a [PageRef],
    pub language_entries: &'a [MenuEntryView],
    pub labels: &'a dyn MenuLabels,
}

fn menu_label(entry: &MenuEntry, labels: &dyn MenuLabels) -> String {
    let id = entry.id.as_deref().unwrap_or("");
    match translated_label_key(id) {
        Some(key) => labels.item(key),
        None => entry.label.clone().unwrap_or_default(),
    }
}

fn command_enabled(build: &MenuBuild<'_>, id: &str) -> bool {
    build.command_enabled.get(id).copied().unwrap_or(true)
}

fn build_entry(entry: &MenuEntry, build: &MenuBuild<'_>) -> Result<Option<MenuEntryView>, String> {
    if !menu_entry_visible(entry, build.state)? {
        return Ok(None);
    }
    if is_separator(entry) {
        return Ok(Some(MenuEntryView::separator()));
    }
    let id = entry.id.as_deref().unwrap_or("");
    if id == "language" {
        return Ok(Some(MenuEntryView {
            checked: None,
            disabled: None,
            label: menu_label(entry, build.labels),
            menu_id: None,
            shortcut: None,
            sub: Some(build.language_entries.to_vec()),
            separator: None,
        }));
    }
    if id == "selection.moveToPage" {
        if build.other_pages.is_empty() {
            return Ok(None);
        }
        let disabled = !command_enabled(build, "selection.moveToPage");
        let sub = build
            .other_pages
            .iter()
            .map(|page| MenuEntryView {
                checked: None,
                disabled: Some(disabled),
                label: page.name.clone(),
                menu_id: None,
                shortcut: None,
                sub: None,
                separator: None,
            })
            .collect();
        return Ok(Some(MenuEntryView {
            checked: None,
            disabled: Some(disabled),
            label: menu_label(entry, build.labels),
            menu_id: None,
            shortcut: None,
            sub: Some(sub),
            separator: None,
        }));
    }
    if let Some(command) = entry.command.as_deref() {
        let shortcut = if id.is_empty() {
            None
        } else {
            app_menu_shortcut_label(id, build.user_agent)?
        };
        return Ok(Some(MenuEntryView {
            checked: None,
            disabled: Some(!command_enabled(build, command)),
            label: build.labels.command(command),
            menu_id: entry.id.clone(),
            shortcut,
            sub: None,
            separator: None,
        }));
    }
    let shortcut = if id.is_empty() {
        None
    } else {
        app_menu_shortcut_label(id, build.user_agent)?
    };
    let sub = if entry.sub.is_empty() {
        None
    } else {
        let mut items = Vec::new();
        for child in &entry.sub {
            if let Some(view) = build_entry(child, build)? {
                items.push(view);
            }
        }
        Some(items)
    };
    Ok(Some(MenuEntryView {
        checked: menu_checked(id, build.state),
        disabled: menu_disabled(id, build.state),
        label: menu_label(entry, build.labels),
        menu_id: entry.id.clone(),
        shortcut,
        sub,
        separator: None,
    }))
}

/// Build the browser menu groups from the schema with the app state (`topMenus` of `useAppMenu`):
/// native-only and unavailable-feature entries drop out, commands carry their enabled state, and
/// every item gets its formatted shortcut, disabled and checked state.
pub fn build_top_menus(build: &MenuBuild<'_>) -> Result<Vec<MenuGroupView>, String> {
    let mut groups = Vec::new();
    for group in app_menu_schema() {
        if !group_visible(&group) {
            continue;
        }
        let mut items = Vec::new();
        for entry in &group.items {
            if let Some(view) = build_entry(entry, build)? {
                items.push(view);
            }
        }
        let key = group.label.to_lowercase();
        groups.push(MenuGroupView {
            items,
            label: build.labels.group(&key),
        });
    }
    Ok(groups)
}

fn group_visible(group: &MenuGroup) -> bool {
    group.target.as_deref() != Some("native")
}
