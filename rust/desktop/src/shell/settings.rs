//! The Settings dialog (`SettingsDialog.vue`): the kept sections' rows over the stored app
//! preferences (`app_documents::preferences`), written back at once; theme, accent and language
//! apply live. Sections whose services belong to later slices (fonts, storage, image services,
//! MCP, diagnostics) are listed but not available yet.

use serde_json::{Value, json};
use slint::{ModelRc, SharedString, VecModel};
use ui_theme::accent::{
    AccentPreference, AccentPreset, accent_base_color, accent_preset_color, preference_from_value,
};
use ui_theme::theme::AppTheme;

use super::{Shell, apply_theme, parse_css_color, set_locale, text_or};
use crate::{SettingsNavItem, SettingsRowData, SettingsSectionData};

/// The settings sections: `(id, group, label key, fallback, icon, available)`.
const SECTIONS: [(&str, &str, &str, &str, &str, bool); 8] = [
    (
        "general", "groupApp", "general", "General", "settings", true,
    ),
    ("editor", "groupApp", "editor", "Editor", "pen-tool", true),
    ("fonts", "groupApp", "fonts", "Fonts", "type", true),
    (
        "storage", "groupApp", "storage", "Storage", "database", true,
    ),
    (
        "notifications",
        "groupApp",
        "notifications",
        "Notifications",
        "bell",
        true,
    ),
    (
        "services",
        "groupAI",
        "imageServices",
        "Image services",
        "image",
        true,
    ),
    ("mcp", "groupAI", "mcp", "MCP", "plug", true),
    (
        "diagnostics",
        "groupDataAndPrivacy",
        "diagnostics",
        "Diagnostics",
        "activity",
        true,
    ),
];

const RECENT_LIMIT_PRESETS: [i64; 4] = [10, 25, 50, 100];
const SMALL_NUDGE_PRESETS: [f64; 4] = [0.5, 1.0, 2.0, 4.0];
const BIG_NUDGE_PRESETS: [f64; 5] = [5.0, 8.0, 10.0, 16.0, 20.0];

pub(super) fn icon(name: &str) -> slint::Image {
    macro_rules! icons {
        ($($name:literal),*) => {
            match name {
                $($name => include_bytes!(concat!("../../ui/icons/", $name, ".svg")).as_slice(),)*
                _ => &[],
            }
        };
    }
    let bytes = icons!(
        "settings",
        "pen-tool",
        "type",
        "database",
        "bell",
        "image",
        "plug",
        "activity",
        "image-plus",
        "smile-plus"
    );
    slint::Image::load_from_svg_data(bytes).unwrap_or_default()
}

/// `1×`, `0.5×`: the number as `Intl.NumberFormat` writes it.
fn number(value: f64) -> String {
    if value.fract() == 0.0 {
        format!("{}", value as i64)
    } else {
        format!("{value}")
    }
}

fn switch(
    id: &str,
    label: String,
    description: String,
    checked: bool,
    modified: bool,
) -> SettingsRowData {
    SettingsRowData {
        id: id.into(),
        kind: 0,
        label: label.into(),
        description: description.into(),
        checked,
        modified,
        ..SettingsRowData::default()
    }
}

fn select(
    id: &str,
    label: String,
    description: String,
    options: Vec<String>,
    selected: usize,
    modified: bool,
) -> SettingsRowData {
    SettingsRowData {
        id: id.into(),
        kind: 1,
        label: label.into(),
        description: description.into(),
        value: options.get(selected).cloned().unwrap_or_default().into(),
        options: ModelRc::new(VecModel::from(
            options
                .into_iter()
                .map(SharedString::from)
                .collect::<Vec<_>>(),
        )),
        selected: selected as i32,
        modified,
        ..SettingsRowData::default()
    }
}

fn section(title: String, description: String, rows: Vec<SettingsRowData>) -> SettingsSectionData {
    SettingsSectionData {
        title: title.into(),
        description: description.into(),
        rows: ModelRc::new(VecModel::from(rows)),
    }
}

/// A row id is the preference path, dotted (`editing.snapping.geometry`).
fn path_of(id: &str) -> Vec<&str> {
    id.split('.').collect()
}

fn s(key: &str, fallback: &str) -> String {
    text_or("settings", key, fallback)
}

impl Shell {
    pub(super) fn preference(&self, id: &str) -> Option<Value> {
        self.workspace.borrow().preference(&path_of(id)).cloned()
    }

    fn default_preference(id: &str) -> Option<Value> {
        let defaults = app_documents::default_app_preferences();
        let mut at = &defaults;
        for key in path_of(id) {
            at = at.get(key)?;
        }
        Some(at.clone())
    }

    fn bool_row(&self, id: &str, label: String, description: String) -> SettingsRowData {
        let value = self.preference(id);
        let checked = value.as_ref().and_then(Value::as_bool).unwrap_or(false);
        let modified = value != Self::default_preference(id);
        switch(id, label, description, checked, modified)
    }

    fn number_row(
        &self,
        id: &str,
        label: String,
        description: String,
        presets: &[f64],
        suffix: &str,
    ) -> SettingsRowData {
        let value = self.preference(id).and_then(|value| value.as_f64());
        let mut options: Vec<f64> = presets.to_vec();
        if let Some(value) = value
            && !options.contains(&value)
        {
            options.push(value);
        }
        let selected = value
            .and_then(|value| options.iter().position(|option| *option == value))
            .unwrap_or(0);
        let modified = self.preference(id) != Self::default_preference(id);
        select(
            id,
            label,
            description,
            options
                .iter()
                .map(|option| {
                    let option = super::dates::decimal(&number(*option), &super::locale());
                    format!("{option}{suffix}")
                })
                .collect(),
            selected,
            modified,
        )
    }

    fn general_sections(&self) -> Vec<SettingsSectionData> {
        let workspace = self.workspace.borrow();
        let locale = workspace.preferences.locale.clone();
        let theme = workspace.preferences.theme.clone();
        drop(workspace);
        let locales: Vec<&str> = app_documents::preferences::AVAILABLE_LOCALES.to_vec();
        let language = select(
            "language",
            text_or("menu", "language", "Language"),
            String::new(),
            locales
                .iter()
                .map(|code| {
                    ui_theme::locale::locale_label(code)
                        .unwrap_or(code)
                        .to_owned()
                })
                .collect(),
            locales.iter().position(|code| *code == locale).unwrap_or(0),
            false,
        );
        let themes = ["auto", "light", "dark"];
        let theme_row = select(
            "theme",
            text_or("menu", "theme", "Theme"),
            String::new(),
            vec![
                text_or("menu", "themeAuto", "Auto"),
                text_or("menu", "themeLight", "Light"),
                text_or("menu", "themeDark", "Dark"),
            ],
            themes.iter().position(|value| *value == theme).unwrap_or(2),
            theme != app_documents::preferences::DEFAULT_THEME,
        );
        let accent_value = self.preference("appearance.accent");
        let accent = accent_value
            .as_ref()
            .and_then(|value| preference_from_value(value).ok());
        let presets = AccentPreset::ALL;
        let selected = presets
            .iter()
            .position(|preset| accent == Some(AccentPreference::Preset(*preset)))
            .map_or(-1, |at| at as i32);
        let accent_row = SettingsRowData {
            id: "appearance.accent".into(),
            kind: 2,
            label: s("accentColor", "Accent color").into(),
            swatches: ModelRc::new(VecModel::from(
                presets
                    .iter()
                    .map(|preset| parse_css_color(accent_preset_color(*preset)).unwrap_or_default())
                    .collect::<Vec<_>>(),
            )),
            options: ModelRc::new(VecModel::from(
                presets
                    .iter()
                    .map(|preset| SharedString::from(preset.as_str()))
                    .collect::<Vec<_>>(),
            )),
            selected,
            custom: accent
                .as_ref()
                .filter(|accent| matches!(accent, AccentPreference::Custom(_)))
                .and_then(|accent| accent_base_color(accent).ok())
                .map(|color| {
                    slint::Color::from_rgb_f32(color.r as f32, color.g as f32, color.b as f32)
                })
                .unwrap_or_default(),
            custom_label: s("accentCustom", "Custom color").into(),
            modified: accent_value != Self::default_preference("appearance.accent"),
            ..SettingsRowData::default()
        };
        let animations = self
            .preference("appearance.animations")
            .and_then(|value| value.as_str().map(str::to_owned))
            .unwrap_or_else(|| "system".to_owned());
        let animations_row = select(
            "appearance.animations",
            s("animations", "Animations"),
            String::new(),
            vec![
                s("animationsSystem", "Follow system"),
                s("animationsOff", "Off"),
            ],
            usize::from(animations == "off"),
            self.preference("appearance.animations")
                != Self::default_preference("appearance.animations"),
        );
        let limit = self
            .preference("files.recentLimit")
            .and_then(|value| value.as_i64());
        let mut limits: Vec<i64> = RECENT_LIMIT_PRESETS.to_vec();
        if let Some(limit) = limit
            && !limits.contains(&limit)
        {
            limits.push(limit);
        }
        let limit_row = select(
            "files.recentLimit",
            s("recentFilesLimit", "Files to keep"),
            String::new(),
            limits.iter().map(i64::to_string).collect(),
            limit
                .and_then(|limit| limits.iter().position(|option| *option == limit))
                .unwrap_or(0),
            self.preference("files.recentLimit") != Self::default_preference("files.recentLimit"),
        );
        vec![
            section(
                text_or("menu", "language", "Language"),
                s(
                    "languageDescription",
                    "Choose the language used by the app interface.",
                ),
                vec![language],
            ),
            section(
                s("appearance", "Appearance"),
                String::new(),
                vec![theme_row, accent_row, animations_row],
            ),
            section(
                text_or("recovery", "settingsTitle", "Recovery"),
                String::new(),
                vec![self.bool_row(
                    "recovery.enabled",
                    text_or(
                        "recovery",
                        "preserveUnsavedWork",
                        "Automatically preserve unsaved work",
                    ),
                    text_or("recovery", "preserveUnsavedWorkDescription", ""),
                )],
            ),
            section(
                s("recentFiles", "Recent files"),
                s("recentFilesDescription", ""),
                vec![limit_row],
            ),
        ]
    }

    fn editor_sections(&self) -> Vec<SettingsSectionData> {
        let zoom_speeds: Vec<f64> = app_documents::preferences::ZOOM_SPEEDS.to_vec();
        vec![
            section(
                s("editing", "Editing"),
                s("snappingDescription", ""),
                vec![
                    self.bool_row(
                        "editing.snapping.geometry",
                        s("snapToGeometry", "Snap to geometry"),
                        s("snapToGeometryDescription", ""),
                    ),
                    self.bool_row(
                        "editing.snapping.objects",
                        s("snapToObjects", "Snap to objects"),
                        s("snapToObjectsDescription", ""),
                    ),
                    self.bool_row(
                        "editing.snapping.pixelGrid",
                        s("snapToPixelGrid", "Snap to pixel grid"),
                        s("snapToPixelGridDescription", ""),
                    ),
                    self.bool_row(
                        "editing.snapping.halfPixel",
                        s("snapToHalfPixel", "Snap to half pixels"),
                        s("snapToHalfPixelDescription", ""),
                    ),
                    self.bool_row(
                        "view.pixelGrid",
                        s("showPixelGrid", "Show pixel grid"),
                        s("showPixelGridDescription", ""),
                    ),
                ],
            ),
            section(
                s("nudge", "Nudge"),
                String::new(),
                vec![
                    self.number_row(
                        "editing.nudge.small",
                        s("smallNudge", "Small nudge"),
                        s("smallNudgeDescription", ""),
                        &SMALL_NUDGE_PRESETS,
                        "",
                    ),
                    self.number_row(
                        "editing.nudge.large",
                        s("bigNudge", "Big nudge"),
                        s("bigNudgeDescription", ""),
                        &BIG_NUDGE_PRESETS,
                        "",
                    ),
                ],
            ),
            section(
                s("navigation", "Navigation"),
                s("navigationDescription", ""),
                vec![
                    self.number_row(
                        "navigation.zoomSpeed",
                        s("zoomSpeed", "Zoom speed"),
                        s("zoomSpeedDescription", ""),
                        &zoom_speeds,
                        "×",
                    ),
                    self.bool_row(
                        "navigation.wheelZoom",
                        s("wheelZoom", "Zoom with the scroll wheel"),
                        s("wheelZoomDescription", ""),
                    ),
                    self.bool_row(
                        "navigation.invertZoom",
                        s("invertZoom", "Invert zoom direction"),
                        s("invertZoomDescription", ""),
                    ),
                ],
            ),
        ]
    }

    fn notification_sections(&self) -> Vec<SettingsSectionData> {
        let hint = format!(
            "{} {}",
            text_or("ai", "notificationsHint", ""),
            text_or("ai", "notificationsSystemHint", "")
        );
        vec![section(
            s("notifications", "Notifications"),
            hint.trim().to_owned(),
            vec![
                self.bool_row(
                    "notifications.agentNeedsInput",
                    text_or("ai", "notifyNeedsInput", "Agent needs input"),
                    text_or("ai", "notifyNeedsInputHint", ""),
                ),
                self.bool_row(
                    "notifications.agentFinished",
                    text_or("ai", "notifyFinished", "Agent finished"),
                    String::new(),
                ),
                self.bool_row(
                    "notifications.agentFailed",
                    text_or("ai", "notifyFailed", "Agent failed"),
                    String::new(),
                ),
            ],
        )]
    }

    /// Writes the dialog's section list and the open section's rows.
    pub fn refresh_settings(&self) {
        let Some(window) = self.window() else { return };
        self.apply_motion(&window);
        let mut nav: Vec<SettingsNavItem> = Vec::new();
        let mut group = "";
        for (id, section_group, key, fallback, icon_name, enabled) in SECTIONS {
            if section_group != group {
                group = section_group;
                nav.push(SettingsNavItem {
                    header: true,
                    label: s(section_group, section_group).into(),
                    ..SettingsNavItem::default()
                });
            }
            nav.push(SettingsNavItem {
                id: id.into(),
                label: s(key, fallback).into(),
                icon: icon(icon_name),
                header: false,
                enabled,
            });
        }
        let sections = match self.settings_section.as_str() {
            "editor" => self.editor_sections(),
            "notifications" => self.notification_sections(),
            "storage" | "mcp" | "services" | "fonts" | "diagnostics" => Vec::new(),
            _ => self.general_sections(),
        };
        window.set_settings_nav(ModelRc::new(VecModel::from(nav)));
        window.set_settings_section(self.settings_section.as_str().into());
        window.set_settings_sections(ModelRc::new(VecModel::from(sections)));
        self.refresh_credential_access();
        self.push_storage_settings_to_window();
        self.push_mcp_settings_to_window();
        if self.settings_section == "editor" {
            self.refresh_toolbar_settings();
        } else if self.settings_section == "services" {
            self.refresh_media_settings();
        } else if self.settings_section == "fonts" {
            self.refresh_sh_fonts();
        } else if self.settings_section == "diagnostics" {
            self.refresh_sh_diagnostics();
        }
    }

    /// `openSettingsDialog()` (File › Settings…, ⌘, and the Settings buttons).
    pub fn open_settings(&mut self) {
        if self.settings_section.is_empty() {
            self.settings_section = "general".to_owned();
        }
        self.settings_open = true;
        self.refresh_settings();
        if let Some(window) = self.window() {
            window.set_settings_open(true);
            window.invoke_focus_settings();
        }
    }

    pub fn close_settings(&mut self) {
        self.settings_open = false;
        self.services_ui.storage.editing = false;
        self.services_ui.storage.access_key_draft.clear();
        self.services_ui.storage.secret_key_draft.clear();
        self.services_ui.mcp.tool_access_open = false;
        self.media_settings_cancel();
        if let Some(window) = self.window() {
            window.set_settings_open(false);
            window.invoke_focus_canvas();
        }
    }

    pub fn settings_is_open(&self) -> bool {
        self.settings_open
    }

    pub fn settings_section_chosen(&mut self, id: &str) {
        if SECTIONS
            .iter()
            .any(|(candidate, .., enabled)| *candidate == id && *enabled)
        {
            self.settings_section = id.to_owned();
            if id == "storage" {
                self.load_storage_settings();
                self.services_ui.mcp.tool_access_open = false;
            } else if id == "mcp" {
                self.load_mcp_settings();
                self.services_ui.mcp.tool_access_open = false;
                if self.services_ui.mcp.statuses.is_empty() && !self.services_ui.mcp.loading {
                    self.mcp_refresh();
                }
            } else {
                self.services_ui.mcp.tool_access_open = false;
            }
            if id != "services" {
                self.media_settings_cancel();
            }
            self.refresh_settings();
        }
    }

    /// The rows of the open section, for tests: `(id, label, value or checked)`.
    pub fn settings_rows(&self) -> Vec<(String, String, String)> {
        let sections = match self.settings_section.as_str() {
            "editor" => self.editor_sections(),
            "notifications" => self.notification_sections(),
            _ => self.general_sections(),
        };
        use slint::Model as _;
        sections
            .iter()
            .flat_map(|section| section.rows.iter().collect::<Vec<_>>())
            .map(|row| {
                let value = match row.kind {
                    0 => row.checked.to_string(),
                    2 => row.selected.to_string(),
                    _ => row.value.to_string(),
                };
                (row.id.to_string(), row.label.to_string(), value)
            })
            .collect()
    }

    pub fn settings_switch_toggled(&mut self, id: &str) {
        let checked = self
            .preference(id)
            .and_then(|value| value.as_bool())
            .unwrap_or(false);
        self.workspace
            .borrow_mut()
            .set_preference(&path_of(id), Value::Bool(!checked));
        if id == "view.pixelGrid" {
            self.apply_pixel_grid();
        }
        if id == "recovery.enabled" {
            self.workspace.borrow_mut().sync_recovery_preference();
        } else if id == "files.autosave" {
            self.workspace.borrow_mut().sync_autosave_preference();
        }
        self.refresh_settings();
    }

    /// An option of a select (or a swatch) was chosen.
    pub fn settings_option_chosen(&mut self, id: &str, index: usize) {
        match id {
            "language" => {
                let Some(code) = app_documents::preferences::AVAILABLE_LOCALES.get(index) else {
                    return;
                };
                self.set_language(code);
            }
            "theme" => {
                let Some(theme) = ["auto", "light", "dark"].get(index) else {
                    return;
                };
                if let Some(setting) = AppTheme::from_name(theme) {
                    self.set_theme(setting);
                }
            }
            "appearance.accent" => {
                let Some(preset) = AccentPreset::ALL.get(index) else {
                    return;
                };
                self.store_accent(&AccentPreference::Preset(*preset));
            }
            "appearance.animations" => {
                let value = if index == 1 { "off" } else { "system" };
                self.workspace
                    .borrow_mut()
                    .set_preference(&["appearance", "animations"], json!(value));
            }
            "files.recentLimit" => {
                let mut limits: Vec<i64> = RECENT_LIMIT_PRESETS.to_vec();
                if let Some(current) = self
                    .preference(id)
                    .and_then(|value| value.as_i64())
                    .filter(|current| !limits.contains(current))
                {
                    limits.push(current);
                }
                let Some(limit) = limits.get(index) else {
                    return;
                };
                self.workspace
                    .borrow_mut()
                    .set_preference(&["files", "recentLimit"], json!(limit));
                self.refresh_home();
            }
            "editing.nudge.small" | "editing.nudge.large" | "navigation.zoomSpeed" => {
                let presets: Vec<f64> = match id {
                    "editing.nudge.small" => SMALL_NUDGE_PRESETS.to_vec(),
                    "editing.nudge.large" => BIG_NUDGE_PRESETS.to_vec(),
                    _ => app_documents::preferences::ZOOM_SPEEDS.to_vec(),
                };
                let mut options = presets;
                if let Some(current) = self
                    .preference(id)
                    .and_then(|value| value.as_f64())
                    .filter(|current| !options.contains(current))
                {
                    options.push(current);
                }
                let Some(value) = options.get(index) else {
                    return;
                };
                self.workspace
                    .borrow_mut()
                    .set_preference(&path_of(id), json!(value));
            }
            _ => return,
        }
        self.refresh_settings();
    }

    /// `SettingsResetButton`: the row goes back to its default.
    pub fn settings_reset(&mut self, id: &str) {
        if id == "theme" {
            if let Some(setting) = AppTheme::from_name(app_documents::preferences::DEFAULT_THEME) {
                self.set_theme(setting);
            }
        } else if let Some(default) = Self::default_preference(id) {
            self.workspace
                .borrow_mut()
                .set_preference(&path_of(id), default);
            if id == "appearance.accent" {
                self.apply_accent();
            }
            if id == "files.recentLimit" {
                self.refresh_home();
            }
            if id == "view.pixelGrid" {
                self.apply_pixel_grid();
            }
            if id == "recovery.enabled" {
                self.workspace.borrow_mut().sync_recovery_preference();
            } else if id == "files.autosave" {
                self.workspace.borrow_mut().sync_autosave_preference();
            }
        }
        self.refresh_settings();
    }

    /// Stores an accent and shows it at once.
    pub(super) fn store_accent(&mut self, accent: &AccentPreference) {
        let value = match accent {
            AccentPreference::Preset(preset) => {
                json!({"kind": "preset", "preset": preset.as_str()})
            }
            AccentPreference::Custom(color) => json!({"kind": "custom", "color": color}),
        };
        self.workspace
            .borrow_mut()
            .set_preference(&["appearance", "accent"], value);
        self.apply_accent();
        self.refresh_settings();
    }

    /// The accent preference in effect, applied to the window.
    pub(super) fn apply_accent(&mut self) {
        if let Some(accent) = self
            .preference("appearance.accent")
            .and_then(|value| preference_from_value(&value).ok())
        {
            self.accent = accent;
        }
        if let Some(window) = self.window() {
            apply_theme(&window, self.resolved_theme(), &self.accent);
        }
    }

    /// `setLocale(code)`: the language is stored and every label follows at once.
    pub fn set_language(&mut self, code: &str) {
        self.workspace.borrow_mut().preferences.locale = code.to_owned();
        self.workspace.borrow_mut().store_preferences();
        set_locale(code);
        self.follow_language();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_print_as_intl_does() {
        assert_eq!(number(1.0), "1");
        assert_eq!(number(0.5), "0.5");
    }
}
