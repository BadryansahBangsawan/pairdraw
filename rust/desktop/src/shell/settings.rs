//! The Settings window (`ui/settings.slint`): its eight pages, their rows over the stored app
//! preferences, written back at once, and the search over all of them. A page is a list of
//! [`Group`]s; a search shows the same rows, so a control works wherever it is shown.

mod assistants;
mod fonts;
mod images;
mod log;
mod number;

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};

use serde_json::{Value, json};
use slint::{ComponentHandle as _, Model as _, ModelRc, SharedString, VecModel};
use ui_theme::accent::{
    AccentPreference, AccentPreset, accent_base_color, accent_preset_color, preference_from_value,
};
use ui_theme::theme::AppTheme;

pub use fonts::deliver_downloaded;
pub(crate) use fonts::online_font_settings;
pub(super) use images::KeyChecked;

use super::language::{fill, native, tr, tr_count};
use super::panels::sync_rows;
use super::{Shell, apply_theme, parse_css_color, set_locale};
use crate::{
    MainWindow, SettingsButtonData, SettingsFocus, SettingsGroupData, SettingsPageData,
    SettingsRowData, SettingsUi,
};

const RECENT_LIMIT_PRESETS: [f64; 4] = [10.0, 25.0, 50.0, 100.0];
const SMALL_NUDGE_PRESETS: [f64; 4] = [0.5, 1.0, 2.0, 4.0];
const BIG_NUDGE_PRESETS: [f64; 5] = [5.0, 8.0, 10.0, 16.0, 20.0];
const THEMES: [&str; 3] = ["light", "dark", "auto"];
const ANIMATIONS: [&str; 3] = ["full", "off", "system"];

/// Whether the pointers of the assistants leave a trail, and whether an assistant may ask at a layer.
pub(crate) const AGENT_TRAILS_KEY: &str = "pairdraw:agents:trails";
pub(crate) const ASK_ON_CANVAS_KEY: &str = "pairdraw:agents:ask-on-canvas";

/// The kinds of a row, as `SettingsRowData.kind` numbers them.
mod kind {
    pub const SWITCH: i32 = 0;
    pub const LIST: i32 = 1;
    pub const SEGMENTS: i32 = 2;
    pub const ACCENT: i32 = 3;
    pub const LINK: i32 = 4;
    pub const BUTTON: i32 = 5;
    pub const SERVICE_KEY: i32 = 6;
    pub const SHORTCUT: i32 = 7;
    pub const PROBLEM: i32 = 8;
    pub const ACTIONS: i32 = 9;
    pub const ACTION: i32 = 10;
    pub const LINE: i32 = 11;
    pub const THEME: i32 = 12;
}

/// The kinds of a group, as `SettingsGroupData.kind` numbers them.
mod part {
    pub const ROWS: i32 = 0;
    pub const ERROR: i32 = 1;
    pub const NOTE: i32 = 2;
    pub const KEY_FORM: i32 = 3;
    pub const FILTERS: i32 = 4;
    pub const TOOLBAR: i32 = 5;
    pub const SHORTCUTS: i32 = 6;
    pub const MORE: i32 = 7;
    pub const ACTION_SEARCH: i32 = 8;
    pub const NOTHING: i32 = 9;
    pub const SERVER: i32 = 10;
}

/// A page of Settings; the last two open from a row and have no place in the sidebar.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SettingsPage {
    #[default]
    Look,
    Canvas,
    Shortcuts,
    Files,
    Fonts,
    Images,
    Assistants,
    Log,
    Toolbar,
    Actions,
}

impl SettingsPage {
    const LISTED: [Self; 8] = [
        Self::Look,
        Self::Canvas,
        Self::Shortcuts,
        Self::Files,
        Self::Fonts,
        Self::Images,
        Self::Assistants,
        Self::Log,
    ];

    pub fn id(self) -> &'static str {
        match self {
            Self::Look => "look",
            Self::Canvas => "canvas",
            Self::Shortcuts => "shortcuts",
            Self::Files => "files",
            Self::Fonts => "fonts",
            Self::Images => "images",
            Self::Assistants => "assistants",
            Self::Log => "log",
            Self::Toolbar => "toolbar",
            Self::Actions => "actions",
        }
    }

    fn from_id(id: &str) -> Option<Self> {
        Self::LISTED
            .into_iter()
            .chain([Self::Toolbar, Self::Actions])
            .find(|page| page.id() == id)
    }

    /// The page of the sidebar this one belongs to.
    fn listed(self) -> Self {
        match self {
            Self::Toolbar => Self::Canvas,
            Self::Actions => Self::Assistants,
            page => page,
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Look => native("pageLook"),
            Self::Canvas => native("pageCanvas"),
            Self::Shortcuts => native("pageShortcuts"),
            Self::Files => native("pageFiles"),
            Self::Fonts => tr("settings", "fonts", "Fonts"),
            Self::Images => native("pageImages"),
            Self::Assistants => native("pageAssistants"),
            Self::Log => native("pageLog"),
            Self::Toolbar => tr("settings", "toolbar", "Toolbar"),
            Self::Actions => native("allowedActions"),
        }
    }

    fn icon(self) -> &'static str {
        match self {
            Self::Look => "palette",
            Self::Canvas | Self::Toolbar => "mouse-pointer-2",
            Self::Shortcuts => "keyboard",
            Self::Files => "save",
            Self::Fonts => "type",
            Self::Images => "image",
            Self::Assistants | Self::Actions => "bot",
            Self::Log => "activity",
        }
    }
}

/// What the open window remembers; the page stays for the next time it opens.
#[derive(Default)]
pub(super) struct SettingsState {
    page: SettingsPage,
    search: String,
    action_search: String,
    /// The groups of actions unfolded on the Allowed actions page.
    unfolded: HashSet<&'static str>,
    form: Option<images::KeyForm>,
    typed: number::Typed,
    log: log::LogState,
    /// Whether a service has its key: asked from the keychain once for each time the window opens.
    keys: RefCell<HashMap<&'static str, desktop_services::credentials::CredentialStatus>>,
    /// The page and search the window shows, to tell when it goes to another.
    shown: RefCell<(SettingsPage, bool)>,
}

/// One part of a page, before it goes to the window.
#[derive(Default)]
struct Group {
    id: &'static str,
    kind: i32,
    title: String,
    hint_key: &'static str,
    hint: String,
    page: &'static str,
    refresh: String,
    busy: bool,
    rows: Vec<SettingsRowData>,
    buttons: Vec<SettingsButtonData>,
}

impl Group {
    fn rows(id: &'static str, title: &str, rows: Vec<SettingsRowData>) -> Self {
        Self {
            id,
            title: title.to_owned(),
            rows,
            ..Self::default()
        }
    }

    fn part(id: &'static str, kind: i32) -> Self {
        Self {
            id,
            kind,
            ..Self::default()
        }
    }
}

/// An icon of `ui/icons`, loaded once.
pub(super) fn icon(name: &str) -> slint::Image {
    thread_local! {
        static LOADED: RefCell<HashMap<String, slint::Image>> = RefCell::default();
    }
    macro_rules! icons {
        ($($name:literal),* $(,)?) => {
            match name {
                $($name => include_bytes!(concat!("../../ui/icons/", $name, ".svg")).as_slice(),)*
                _ => &[],
            }
        };
    }
    if let Some(image) = LOADED.with(|loaded| loaded.borrow().get(name).cloned()) {
        return image;
    }
    let bytes = icons!(
        "activity",
        "arrow-up-down",
        "bot",
        "clipboard",
        "component",
        "copy-plus",
        "eye",
        "folder-open",
        "group",
        "languages",
        "list-checks",
        "message-circle-question",
        "redo",
        "search",
        "square-round-corner",
        "undo-2",
        "wind",
        "zoom-in",
        "zoom-out",
        "chevrons-right",
        "circle-alert",
        "clock",
        "copy",
        "download",
        "eraser",
        "folder",
        "gauge",
        "globe",
        "grid-2x2",
        "grid-3x3",
        "image",
        "image-plus",
        "key-round",
        "keyboard",
        "layout-panel-top",
        "life-buoy",
        "list",
        "magnet",
        "mouse",
        "mouse-pointer-2",
        "move",
        "paintbrush",
        "palette",
        "play",
        "pipette",
        "plug",
        "refresh-cw",
        "save",
        "scan",
        "sliders-horizontal",
        "smile-plus",
        "spline",
        "square-dashed",
        "sun-moon",
        "trash-2",
        "triangle-alert",
        "type",
        "wand-sparkles",
    );
    let image = slint::Image::load_from_svg_data(bytes).unwrap_or_default();
    LOADED.with(|loaded| loaded.borrow_mut().insert(name.to_owned(), image.clone()));
    image
}

/// What the user calls the computer.
pub(super) fn device() -> &'static str {
    if cfg!(target_os = "macos") {
        "Mac"
    } else {
        "PC"
    }
}

fn on_device(key: &str) -> String {
    fill(native(key), &[("device", device())])
}

/// `1`, `0.5`: the number as `Intl.NumberFormat` writes it, in the language in effect.
fn number(value: f64) -> String {
    let text = if value.fract() == 0.0 {
        format!("{}", value as i64)
    } else {
        format!("{value}")
    };
    super::dates::decimal(&text, &super::locale())
}

fn row(id: &str, kind: i32, icon_name: &str, label: &str) -> SettingsRowData {
    SettingsRowData {
        id: id.into(),
        kind,
        label: label.into(),
        icon: if icon_name.is_empty() {
            slint::Image::default()
        } else {
            icon(icon_name)
        },
        has_icon: !icon_name.is_empty(),
        ..SettingsRowData::default()
    }
}

fn button(id: &str, label: &str, icon_name: &str) -> SettingsButtonData {
    SettingsButtonData {
        id: id.into(),
        label: label.into(),
        icon: if icon_name.is_empty() {
            slint::Image::default()
        } else {
            icon(icon_name)
        },
        has_icon: !icon_name.is_empty(),
        solid: false,
    }
}

fn texts(values: impl IntoIterator<Item = impl Into<SharedString>>) -> ModelRc<SharedString> {
    ModelRc::new(VecModel::from(
        values.into_iter().map(Into::into).collect::<Vec<_>>(),
    ))
}

/// The list a select field opens: its values with their labels, and the one in effect.
struct Choices {
    label: String,
    options: Vec<(String, String)>,
    current: String,
}

impl Choices {
    fn shown(&self) -> &str {
        self.options
            .iter()
            .find(|(value, _)| *value == self.current)
            .map_or(self.current.as_str(), |(_, label)| label)
    }
}

/// A row id is the preference path, dotted (`editing.snapping.geometry`).
fn path_of(id: &str) -> Vec<&str> {
    id.split('.').collect()
}

/// Puts `rows` in the model the window holds, so a row that stays keeps its elements and with them
/// the focus: rows that are gone or new come off or on at the end.
fn follow_rows(held: &ModelRc<SettingsRowData>, rows: Vec<SettingsRowData>) {
    let same = |a: &ModelRc<SharedString>, b: &ModelRc<SharedString>| a.iter().eq(b.iter());
    let Some(model) = held.as_any().downcast_ref::<VecModel<SettingsRowData>>() else {
        return;
    };
    let count = rows.len();
    for (index, mut new) in rows.into_iter().enumerate() {
        let Some(old) = model.row_data(index) else {
            model.push(new);
            continue;
        };
        if same(&old.options, &new.options) {
            new.options = old.options.clone();
        }
        if old.colors.iter().eq(new.colors.iter()) {
            new.colors = old.colors.clone();
        }
        if old != new {
            model.set_row_data(index, new);
        }
    }
    while model.row_count() > count {
        model.remove(model.row_count() - 1);
    }
}

fn follow_groups(ui: &SettingsUi, groups: Vec<Group>) {
    if ui
        .get_groups()
        .as_any()
        .downcast_ref::<VecModel<SettingsGroupData>>()
        .is_none()
    {
        ui.set_groups(ModelRc::new(VecModel::default()));
    }
    let held = ui.get_groups();
    let Some(model) = held.as_any().downcast_ref::<VecModel<SettingsGroupData>>() else {
        return;
    };
    let count = groups.len();
    for (index, group) in groups.into_iter().enumerate() {
        let old = model.row_data(index);
        let (rows, buttons) = match &old {
            Some(old) => (old.rows.clone(), old.buttons.clone()),
            None => (
                ModelRc::new(VecModel::default()),
                ModelRc::new(VecModel::default()),
            ),
        };
        follow_rows(&rows, group.rows);
        let mut kept = buttons.clone();
        sync_rows(buttons, group.buttons, |new| kept = new);
        let new = SettingsGroupData {
            id: group.id.into(),
            kind: group.kind,
            title: group.title.into(),
            hint_key: group.hint_key.into(),
            hint: group.hint.into(),
            page: group.page.into(),
            refresh: group.refresh.into(),
            busy: group.busy,
            rows,
            buttons: kept,
        };
        match old {
            None => model.push(new),
            Some(old) if old != new => model.set_row_data(index, new),
            Some(_) => {}
        }
    }
    while model.row_count() > count {
        model.remove(model.row_count() - 1);
    }
}

/// The key caps of a shortcut as it is written (`⇧⌘K`, `Ctrl+Shift+K`), one for each key.
fn key_caps(shortcut: &str) -> Vec<String> {
    let first = shortcut.split(", ").next().unwrap_or_default();
    let mut caps = Vec::new();
    for combo in first.split(' ').filter(|combo| !combo.is_empty()) {
        let mut rest = combo;
        while let Some(key) = rest.chars().next() {
            // `+` parts the words of Windows and Linux, and is a key of its own at the end.
            let end = match rest.char_indices().skip(1).find(|(_, next)| *next == '+') {
                _ if "⌃⌥⇧⌘".contains(key) => key.len_utf8(),
                Some((at, _)) => at,
                None => rest.len(),
            };
            caps.push(rest[..end].to_owned());
            rest = &rest[end..];
            if rest.len() > 1 {
                rest = rest.strip_prefix('+').unwrap_or(rest);
            }
        }
    }
    caps
}

impl Shell {
    pub(super) fn preference(&self, id: &str) -> Option<Value> {
        self.workspace.borrow().preference(&path_of(id)).cloned()
    }

    /// A switch the app keeps under a key of its own.
    fn stored_switch(&self, key: &str, default: bool) -> bool {
        match self.workspace.borrow().storage.get(key).as_deref() {
            Some("true") => true,
            Some("false") => false,
            _ => default,
        }
    }

    fn store_switch(&self, key: &str, on: bool) {
        self.workspace
            .borrow_mut()
            .storage
            .set(key, if on { "true" } else { "false" });
    }

    fn default_preference(id: &str) -> Option<Value> {
        let defaults = app_documents::default_app_preferences();
        let mut at = &defaults;
        for key in path_of(id) {
            at = at.get(key)?;
        }
        Some(at.clone())
    }

    fn is_changed(&self, id: &str) -> bool {
        self.preference(id) != Self::default_preference(id)
    }

    fn switch_row(&self, id: &str, icon_name: &str, label: &str) -> SettingsRowData {
        SettingsRowData {
            on: self
                .preference(id)
                .and_then(|value| value.as_bool())
                .unwrap_or(false),
            changed: self.is_changed(id),
            ..row(id, kind::SWITCH, icon_name, label)
        }
    }

    fn list_row(&self, id: &str, icon_name: &str) -> SettingsRowData {
        let Some(choices) = self.choices(id) else {
            return SettingsRowData::default();
        };
        let row = SettingsRowData {
            value: choices.shown().into(),
            changed: match id {
                "language" => false,
                "log.keep" => self.log_keeps_changed(),
                id => self.is_changed(id),
            },
            narrow: id != "language",
            ..row(id, kind::LIST, icon_name, &choices.label)
        };
        self.with_field(id, &choices, row)
    }

    // -- What a list offers ---------------------------------------------------------------------

    /// The numbers offered for a preference. One that takes no typed number lists the one in effect
    /// when it is another; the others show it in their field.
    fn number_choices(&self, id: &str, label: &str, presets: &[f64], unit: &str) -> Choices {
        let current = self.preference(id).and_then(|value| value.as_f64());
        let mut values = presets.to_vec();
        if id == "navigation.zoomSpeed" {
            values.extend(current.filter(|current| !presets.contains(current)));
        }
        values.sort_by(f64::total_cmp);
        Choices {
            label: label.to_owned(),
            options: values
                .iter()
                .map(|value| {
                    let label = fill(unit, &[("count", &number(*value))]);
                    (value.to_string(), label)
                })
                .collect(),
            current: current.unwrap_or(presets[0]).to_string(),
        }
    }

    /// What the select field `id` offers.
    fn choices(&self, id: &str) -> Option<Choices> {
        let px = native("pixels");
        let choices = match id {
            "language" => Choices {
                label: native("appLanguage").to_owned(),
                options: app_documents::preferences::AVAILABLE_LOCALES
                    .iter()
                    .map(|code| {
                        let label = ui_theme::locale::locale_label(code).unwrap_or(code);
                        ((*code).to_owned(), label.to_owned())
                    })
                    .collect(),
                current: self.workspace.borrow().preferences.locale.clone(),
            },
            "editing.nudge.small" => {
                self.number_choices(id, native("nudgeSmall"), &SMALL_NUDGE_PRESETS, px)
            }
            "editing.nudge.large" => {
                self.number_choices(id, native("nudgeLarge"), &BIG_NUDGE_PRESETS, px)
            }
            "navigation.zoomSpeed" => self.number_choices(
                id,
                native("speed"),
                &app_documents::preferences::ZOOM_SPEEDS,
                "{count}×",
            ),
            "files.recentLimit" => {
                self.number_choices(id, native("recentLimit"), &RECENT_LIMIT_PRESETS, "{count}")
            }
            id if id.starts_with("log.") => self.log_choices(id)?,
            "form:service" => self.form_choices()?,
            _ => return None,
        };
        Some(self.with_custom(id, choices))
    }

    /// Opens the list of the select field `id` over it.
    fn open_settings_list(&mut self, id: &str, place: (f32, f32, f32)) {
        if id == super::keymap::FILTER_LIST {
            self.open_shortcut_filter(place);
            return;
        }
        let Some(choices) = self.choices(id) else {
            return;
        };
        let field = format!("settings:{id}");
        self.show_menu(
            &field,
            &choices.label,
            choices.options,
            Some(choices.current),
            Vec::new(),
            place,
        );
    }

    /// `value` was chosen in the list, the segments or the colours of `id`.
    pub fn settings_choose(&mut self, id: &str, value: &str) {
        self.apply_typed();
        if self.choose_custom(id, value) {
            return;
        }
        match id {
            "language" => {
                if app_documents::preferences::AVAILABLE_LOCALES.contains(&value) {
                    self.set_language(value);
                }
                return;
            }
            "theme" => {
                if let Some(setting) = AppTheme::from_name(value) {
                    self.set_theme(setting);
                }
            }
            "appearance.accent" => {
                if let Some(preset) = AccentPreset::ALL
                    .iter()
                    .find(|preset| preset.as_str() == value)
                {
                    self.store_accent(&AccentPreference::Preset(*preset));
                }
            }
            "appearance.animations" => {
                self.workspace
                    .borrow_mut()
                    .set_preference(&path_of(id), json!(value));
            }
            "files.recentLimit" => {
                if let Ok(limit) = value.parse::<i64>() {
                    self.workspace
                        .borrow_mut()
                        .set_preference(&path_of(id), json!(limit));
                    self.refresh_home();
                }
            }
            "editing.nudge.small" | "editing.nudge.large" | "navigation.zoomSpeed" => {
                if let Ok(value) = value.parse::<f64>() {
                    self.workspace
                        .borrow_mut()
                        .set_preference(&path_of(id), json!(value));
                }
            }
            "form:service" => self.form_service_chosen(value),
            id if id.starts_with("log.") => self.log_choose(id, value),
            _ => return,
        }
        self.refresh_settings();
    }

    /// A segment or a colour, by its place.
    fn settings_picked(&mut self, id: &str, index: usize) {
        let value = match id {
            "theme" => THEMES.get(index).copied(),
            "appearance.animations" => ANIMATIONS.get(index).copied(),
            _ => AccentPreset::ALL.get(index).map(|preset| preset.as_str()),
        };
        if let Some(value) = value {
            self.settings_choose(id, value);
        }
    }

    // -- The pages ------------------------------------------------------------------------------

    fn look_page(&self) -> Vec<Group> {
        let theme = self.workspace.borrow().preferences.theme.clone();
        let theme_row = SettingsRowData {
            options: texts([
                tr("menu", "themeLight", "Light"),
                tr("menu", "themeDark", "Dark"),
                on_device("sameAsDevice").as_str(),
            ]),
            index: THEMES
                .iter()
                .position(|value| *value == theme)
                .map_or(-1, |at| at as i32),
            ..row(
                "theme",
                kind::THEME,
                "sun-moon",
                tr("menu", "theme", "Theme"),
            )
        };
        let motion = self
            .preference("appearance.animations")
            .and_then(|value| value.as_str().map(str::to_owned))
            .unwrap_or_else(|| "system".to_owned());
        let animations = SettingsRowData {
            options: texts([
                native("motionFull"),
                native("motionLess"),
                on_device("sameAsDevice").as_str(),
            ]),
            index: ANIMATIONS
                .iter()
                .position(|value| *value == motion)
                .map_or(-1, |at| at as i32),
            changed: self.is_changed("appearance.animations"),
            ..row(
                "appearance.animations",
                kind::SEGMENTS,
                "wind",
                tr("settings", "animations", "Animations"),
            )
        };
        let trails = SettingsRowData {
            on: self.stored_switch(AGENT_TRAILS_KEY, true),
            ..row(
                AGENT_TRAILS_KEY,
                kind::SWITCH,
                "mouse-pointer-2",
                native("agentTrails"),
            )
        };
        vec![
            Group::rows("theme", "", vec![theme_row]),
            Group::rows("accent", native("accentGroup"), vec![self.accent_row()]),
            Group::rows(
                "language",
                tr("menu", "language", "Language"),
                vec![self.list_row("language", "languages")],
            ),
            Group::rows("motion", native("motionGroup"), vec![animations, trails]),
        ]
    }

    fn accent_row(&self) -> SettingsRowData {
        let accent = self
            .preference("appearance.accent")
            .and_then(|value| preference_from_value(&value).ok());
        let presets = AccentPreset::ALL;
        SettingsRowData {
            colors: ModelRc::new(VecModel::from(
                presets
                    .iter()
                    .map(|preset| parse_css_color(accent_preset_color(*preset)).unwrap_or_default())
                    .collect::<Vec<_>>(),
            )),
            options: texts(presets.iter().map(|preset| preset.as_str())),
            index: presets
                .iter()
                .position(|preset| accent == Some(AccentPreference::Preset(*preset)))
                .map_or(-1, |at| at as i32),
            custom: accent
                .as_ref()
                .filter(|accent| matches!(accent, AccentPreference::Custom(_)))
                .and_then(|accent| accent_base_color(accent).ok())
                .map(|color| {
                    slint::Color::from_rgb_f32(color.r as f32, color.g as f32, color.b as f32)
                })
                .unwrap_or_default(),
            name: tr("settings", "accentCustom", "Custom color").into(),
            changed: self.is_changed("appearance.accent"),
            ..row(
                "appearance.accent",
                kind::ACCENT,
                "paintbrush",
                tr("settings", "accentColor", "Accent color"),
            )
        }
    }

    fn canvas_page(&self) -> Vec<Group> {
        let mac = cfg!(target_os = "macos");
        let wheel = fill(
            native("wheelZoom"),
            &[("key", if mac { "⌘" } else { "Ctrl" })],
        );
        let (shown, all) = self.toolbar_counts();
        let toolbar = SettingsRowData {
            value: count_of(shown, all).into(),
            ..row(
                "toolbar",
                kind::LINK,
                "layout-panel-top",
                SettingsPage::Toolbar.label(),
            )
        };
        vec![
            Group {
                hint_key: if mac { "⌃" } else { "Ctrl" },
                hint: native("pauseSnapping").to_owned(),
                ..Group::rows(
                    "snapping",
                    native("snapping"),
                    vec![
                        self.switch_row(
                            "editing.snapping.objects",
                            "magnet",
                            native("snapObjects"),
                        ),
                        self.switch_row(
                            "editing.snapping.geometry",
                            "spline",
                            native("snapGeometry"),
                        ),
                        self.switch_row(
                            "editing.snapping.pixelGrid",
                            "grid-3x3",
                            native("snapPixels"),
                        ),
                        self.switch_row(
                            "editing.snapping.halfPixel",
                            "grid-2x2",
                            native("snapHalfPixels"),
                        ),
                        self.switch_row("view.pixelGrid", "scan", native("showPixelGrid")),
                    ],
                )
            },
            Group::rows(
                "arrows",
                native("arrowKeys"),
                vec![
                    self.list_row("editing.nudge.small", "move"),
                    self.list_row("editing.nudge.large", "chevrons-right"),
                ],
            ),
            Group::rows(
                "zoom",
                tr("tools", "zoom", "Zoom"),
                vec![
                    self.list_row("navigation.zoomSpeed", "gauge"),
                    self.switch_row("navigation.wheelZoom", "mouse", &wheel),
                    self.switch_row(
                        "navigation.invertZoom",
                        "arrow-up-down",
                        native("reverseZoom"),
                    ),
                ],
            ),
            Group::rows("toolbar", "", vec![toolbar]),
        ]
    }

    fn files_page(&self) -> Vec<Group> {
        vec![
            Group::rows(
                "saving",
                native("saving"),
                vec![
                    SettingsRowData {
                        detail: native("autosaveDetail").into(),
                        on: self.workspace.borrow().autosave_enabled(),
                        ..self.switch_row("files.autosave", "save", native("autosave"))
                    },
                    self.switch_row("recovery.enabled", "life-buoy", native("recoveryCopy")),
                ],
            ),
            Group::rows(
                "home",
                tr("files", "home", "Home"),
                vec![self.list_row("files.recentLimit", "clock")],
            ),
        ]
    }

    /// The shortcuts as rows of the search: a name and its keys.
    fn shortcut_rows(&self) -> Vec<SettingsRowData> {
        let mut seen = HashSet::new();
        self.shortcut_sections()
            .iter()
            .flat_map(|section| &section.entries)
            .filter(|entry| seen.insert((entry.label.clone(), entry.shortcut.clone())))
            .map(|entry| SettingsRowData {
                value: entry.shortcut.as_str().into(),
                options: texts(key_caps(&entry.shortcut).iter().map(String::as_str)),
                ..row(
                    &format!("shortcut.{}", entry.id),
                    kind::SHORTCUT,
                    "",
                    &entry.label,
                )
            })
            .collect()
    }

    fn page_groups(&self, page: SettingsPage) -> Vec<Group> {
        match page {
            SettingsPage::Look => self.look_page(),
            SettingsPage::Canvas => self.canvas_page(),
            SettingsPage::Shortcuts => vec![Group::part("shortcuts", part::SHORTCUTS)],
            SettingsPage::Files => self.files_page(),
            SettingsPage::Fonts => self.fonts_page(),
            SettingsPage::Images => self.images_page(),
            SettingsPage::Assistants => self.assistants_page(),
            SettingsPage::Log => self.log_page(),
            SettingsPage::Toolbar => vec![Group::part("toolbar", part::TOOLBAR)],
            SettingsPage::Actions => self.actions_page(),
        }
    }

    // -- The search -----------------------------------------------------------------------------

    /// The settings and shortcuts whose name holds `query`, by page; all of a page whose own name
    /// does.
    fn found_groups(&self, query: &str) -> Vec<Group> {
        let query = query.trim().to_lowercase();
        let holds = |text: &str| text.to_lowercase().contains(&query);
        SettingsPage::LISTED
            .into_iter()
            .filter_map(|page| {
                let rows = match page {
                    SettingsPage::Shortcuts => self.shortcut_rows(),
                    // The settings only, not the problems.
                    SettingsPage::Log => self.log_settings_rows(),
                    page => self
                        .page_groups(page)
                        .into_iter()
                        .filter(|group| group.kind == part::ROWS)
                        .flat_map(|group| group.rows)
                        .filter(|row| row.kind != kind::LINE)
                        .collect(),
                };
                let whole = holds(page.label());
                let rows: Vec<SettingsRowData> = rows
                    .into_iter()
                    .filter(|row| whole || holds(&row.label))
                    .collect();
                (!rows.is_empty()).then(|| Group {
                    page: page.id(),
                    ..Group::rows(page.id(), page.label(), rows)
                })
            })
            .collect()
    }

    // -- The window -----------------------------------------------------------------------------

    /// Writes the open page, or what the search found, into the window.
    pub fn refresh_settings(&self) {
        let Some(window) = self.window() else { return };
        self.apply_motion(&window);
        self.agents_follow_settings();
        if !self.settings_open {
            return;
        }
        let ui = window.global::<SettingsUi>();
        let state = &self.settings;
        let page = state.page;
        let searching = !state.search.trim().is_empty();
        let pages = SettingsPage::LISTED
            .iter()
            .map(|page| SettingsPageData {
                id: page.id().into(),
                label: page.label().into(),
                icon: icon(page.icon()),
            })
            .collect();
        sync_rows(ui.get_pages(), pages, |pages| ui.set_pages(pages));
        ui.set_page(if searching { "" } else { page.listed().id() }.into());
        ui.set_version(format!("Pairdraw {}", env!("CARGO_PKG_VERSION")).into());
        let (groups, title) = if searching {
            let mut groups = self.found_groups(&state.search);
            let count: usize = groups.iter().map(|group| group.rows.len()).sum();
            if count == 0 {
                let title = fill(native("noSetting"), &[("query", state.search.trim())]);
                groups.push(Group {
                    title,
                    buttons: vec![button("search:clear", native("clearSearch"), "")],
                    ..Group::part("nothing", part::NOTHING)
                });
            }
            let title = tr_count(
                "panels",
                "iconResultCount",
                count,
                "{count} result",
                "{count} results",
            );
            (groups, title)
        } else {
            (self.page_groups(page), page.label().to_owned())
        };
        ui.set_title(title.into());
        ui.set_back(!searching && page != page.listed());
        ui.set_action(
            match page {
                SettingsPage::Toolbar if !searching => tr("code", "reset", "Reset"),
                SettingsPage::Actions if !searching => native("allowAll"),
                SettingsPage::Assistants if !searching => self.assistants_action(),
                _ => "",
            }
            .into(),
        );
        ui.set_action_busy(page == SettingsPage::Assistants && self.assistants_starting());
        if page == SettingsPage::Toolbar && !searching {
            self.refresh_toolbar_settings();
            let shown = self.toolbar_preview();
            sync_rows(ui.get_toolbar_preview(), shown, |shown| {
                ui.set_toolbar_preview(shown);
            });
        }
        follow_groups(&ui, groups);
        self.refresh_shortcut_page();
        self.refresh_key_form(&ui);
        if state.shown.replace((page, searching)) != (page, searching) {
            ui.set_page_changes(ui.get_page_changes().wrapping_add(1));
        }
    }

    /// Opens Settings at the page it had last.
    pub fn open_settings(&mut self) {
        self.open_settings_at(self.settings.page.listed());
    }

    pub fn open_settings_at(&mut self, page: SettingsPage) {
        self.settings.keys.borrow_mut().clear();
        self.settings_open = true;
        self.clear_settings_search();
        self.show_settings_page(page);
        if let Some(window) = self.window() {
            window.global::<SettingsFocus>().set_keyed(false);
            window.set_settings_open(true);
        }
    }

    pub fn close_settings(&mut self) {
        self.leave_typed();
        self.settings_open = false;
        self.close_shortcut_page();
        self.drop_key_form();
        self.clear_settings_search();
        if let Some(window) = self.window() {
            window.set_settings_open(false);
        }
        self.focus_canvas();
    }

    pub fn settings_is_open(&self) -> bool {
        self.settings_open
    }

    /// Whether the Shortcuts page stands in front, and not what the search found.
    pub(super) fn shortcut_page_is_shown(&self) -> bool {
        self.settings_open
            && self.settings.page == SettingsPage::Shortcuts
            && self.settings.search.trim().is_empty()
    }

    /// The page in front, by its id.
    pub fn settings_page(&self) -> &'static str {
        self.settings.page.id()
    }

    fn clear_settings_search(&mut self) {
        self.settings.search.clear();
        self.settings.action_search.clear();
        if let Some(window) = self.window() {
            let ui = window.global::<SettingsUi>();
            ui.set_search(SharedString::default());
            ui.set_action_search(SharedString::default());
        }
    }

    pub fn show_settings_page(&mut self, page: SettingsPage) {
        self.leave_typed();
        self.clear_settings_search();
        self.drop_key_form();
        self.settings.page = page;
        self.close_shortcut_page();
        if page.listed() == SettingsPage::Assistants {
            self.prepare_assistants();
        }
        if page.listed() == SettingsPage::Fonts {
            fonts::read_downloaded();
        }
        self.refresh_settings();
    }

    /// The next page of the sidebar, or the one before, with the focus on it.
    fn step_settings_page(&mut self, by: i32) {
        let at = SettingsPage::LISTED
            .iter()
            .position(|page| *page == self.settings.page.listed())
            .unwrap_or(0) as i32;
        let last = SettingsPage::LISTED.len() as i32 - 1;
        let next = SettingsPage::LISTED[(at + by).clamp(0, last) as usize];
        self.show_settings_page(next);
        if let Some(window) = self.window() {
            let ui = window.global::<SettingsUi>();
            ui.set_page_focus(ui.get_page_focus().wrapping_add(1));
        }
    }

    /// The back arrow: to the page whose row led here, with the focus on that row.
    fn settings_back(&mut self) {
        let row = self.settings.page.id();
        self.show_settings_page(self.settings.page.listed());
        self.focus_settings_row(row);
    }

    /// Escape: out of the open form, else out of Settings.
    fn settings_escaped(&mut self) {
        if self.settings.form.is_some() {
            self.close_key_form();
        } else {
            self.close_settings();
        }
    }

    /// Gives the focus to the control of a row that is only now on the page.
    fn focus_settings_row(&self, id: &str) {
        let Some(window) = self.window() else { return };
        let (window, id) = (window.as_weak(), SharedString::from(id));
        slint::Timer::single_shot(std::time::Duration::from_millis(20), move || {
            if let Some(window) = window.upgrade() {
                let focus = window.global::<SettingsFocus>();
                focus.set_name(id);
                focus.set_asked(focus.get_asked().wrapping_add(1));
            }
        });
    }

    fn settings_searched(&mut self, query: &str) {
        self.apply_typed();
        self.settings.search = query.to_owned();
        self.drop_key_form();
        if !query.trim().is_empty() {
            self.close_shortcut_page();
            self.prepare_assistants();
        }
        self.refresh_settings();
    }

    /// The rows of the open page, for tests: `(id, label, value or whether it is on)`.
    pub fn settings_rows(&self) -> Vec<(String, String, String)> {
        let groups = if self.settings.search.trim().is_empty() {
            self.page_groups(self.settings.page)
        } else {
            self.found_groups(&self.settings.search)
        };
        groups
            .iter()
            .flat_map(|group| &group.rows)
            .map(|row| {
                let value = match row.kind {
                    kind::SWITCH | kind::ACTION => row.on.to_string(),
                    kind::ACCENT | kind::SEGMENTS | kind::THEME => row.index.to_string(),
                    _ => row.value.to_string(),
                };
                (row.id.to_string(), row.label.to_string(), value)
            })
            .collect()
    }

    // -- What a control does --------------------------------------------------------------------

    /// A switch was turned, or a button or a row pressed.
    pub fn settings_press(&mut self, id: &str) {
        self.apply_typed();
        match id {
            "toolbar" | "actions" => {
                if let Some(page) = SettingsPage::from_id(id) {
                    self.show_settings_page(page);
                    self.focus_canvas();
                }
            }
            "search:clear" => {
                self.clear_settings_search();
                self.refresh_settings();
                self.focus_canvas();
            }
            _ => {
                if id.starts_with("fonts.") || id == "refresh:fonts-cache" {
                    self.fonts_press(id);
                } else if id.starts_with("key.") || id.starts_with("form:") || id == "keys:retry" {
                    self.images_press(id);
                } else if id.starts_with("log.") {
                    self.log_press(id);
                } else if matches!(id, AGENT_TRAILS_KEY | ASK_ON_CANVAS_KEY) {
                    let on = self.stored_switch(id, true);
                    self.store_switch(id, !on);
                } else if self.preference(id).is_some_and(|value| value.is_boolean()) {
                    self.toggle_preference(id);
                } else {
                    self.assistants_press(id);
                }
            }
        }
        self.refresh_settings();
        self.refresh_menu();
    }

    fn toggle_preference(&mut self, id: &str) {
        let on = self
            .preference(id)
            .and_then(|value| value.as_bool())
            .unwrap_or(false);
        self.workspace
            .borrow_mut()
            .set_preference(&path_of(id), Value::Bool(!on));
        self.follow_preference(id);
    }

    /// What follows a stored preference at once.
    fn follow_preference(&mut self, id: &str) {
        match id {
            "view.pixelGrid" => self.apply_pixel_grid(),
            "recovery.enabled" => self.workspace.borrow_mut().sync_recovery_preference(),
            "files.autosave" => self.workspace.borrow_mut().sync_autosave_preference(),
            "files.recentLimit" => self.refresh_home(),
            "appearance.accent" => self.apply_accent(),
            _ => {}
        }
    }

    /// The arrow of a row: back to its default.
    pub fn settings_reset(&mut self, id: &str) {
        // What was typed there gives way to the default.
        self.forget_typed(id);
        self.apply_typed();
        if id == "theme" {
            if let Some(setting) = AppTheme::from_name(app_documents::preferences::DEFAULT_THEME) {
                self.set_theme(setting);
            }
        } else if id == "log.keep" {
            self.log_reset_keep();
        } else if id == "mcp.folder" {
            self.mcp_use_default_root();
        } else if let Some(default) = Self::default_preference(id) {
            self.workspace
                .borrow_mut()
                .set_preference(&path_of(id), default);
            self.follow_preference(id);
        }
        self.refresh_settings();
        self.refresh_menu();
        // The arrow itself is gone.
        self.focus_canvas();
    }

    fn settings_header_action(&mut self) {
        match self.settings.page {
            SettingsPage::Toolbar => self.reset_toolbar(),
            SettingsPage::Actions => self.mcp_reset_tool_access(),
            SettingsPage::Assistants => self.mcp_restart_server(),
            _ => {}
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

/// `13 of 15`.
fn count_of(some: usize, all: usize) -> String {
    fill(
        tr("diagnostics", "showingEvents", "{shown} of {total}"),
        &[("shown", &some.to_string()), ("total", &all.to_string())],
    )
}

pub(super) fn install(window: &MainWindow, shell: &std::rc::Rc<RefCell<Shell>>) {
    let weak = std::rc::Rc::downgrade(shell);
    let with = move |run: &dyn Fn(&mut Shell)| {
        if let Some(shell) = weak.upgrade()
            && let Ok(mut shell) = shell.try_borrow_mut()
        {
            run(&mut shell);
        }
    };
    let ui = window.global::<SettingsUi>();
    macro_rules! on {
        ($set:ident, |$shell:ident $(, $arg:ident)*| $run:expr) => {{
            let with = with.clone();
            ui.$set(move |$($arg),*| with(&|$shell| $run));
        }};
    }
    on!(on_choose_page, |shell, id| {
        if let Some(page) = SettingsPage::from_id(&id) {
            shell.show_settings_page(page);
        }
    });
    on!(on_step_page, |shell, by| shell.step_settings_page(by));
    on!(on_go_back, |shell| shell.settings_back());
    on!(on_escaped, |shell| shell.settings_escaped());
    on!(on_header_action, |shell| shell.settings_header_action());
    on!(on_close, |shell| shell.close_settings());
    on!(on_search_edited, |shell, text| shell
        .settings_searched(&text));
    on!(on_action_search_edited, |shell, text| {
        shell.settings.action_search = text.to_string();
        shell.refresh_settings();
    });
    on!(on_press, |shell, id| shell.settings_press(&id));
    on!(on_pick, |shell, id, index| shell
        .settings_picked(&id, index.max(0) as usize));
    on!(on_reset, |shell, id| shell.settings_reset(&id));
    on!(on_form_edited, |shell| shell.key_form_edited());
    on!(on_typed_edited, |shell, id, text| shell
        .typed_edited(&id, &text));
    on!(on_typed_done, |shell| shell.apply_typed());
    on!(on_typed_cancelled, |shell, id| shell.typed_cancelled(&id));
    window
        .global::<SettingsFocus>()
        .on_open_list(move |id, x, y, width| {
            with(&|shell| shell.open_settings_list(&id, (x, y, width)));
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_print_as_intl_does() {
        assert_eq!(number(1.0), "1");
        assert_eq!(number(0.5), "0.5");
    }

    #[test]
    fn every_page_is_found_by_its_id() {
        for page in SettingsPage::LISTED
            .into_iter()
            .chain([SettingsPage::Toolbar, SettingsPage::Actions])
        {
            assert_eq!(SettingsPage::from_id(page.id()), Some(page));
        }
    }

    #[test]
    fn a_shortcut_shows_a_cap_for_each_key() {
        for (shortcut, caps) in [
            ("⇧⌘'", &["⇧", "⌘", "'"][..]),
            ("⌘+", &["⌘", "+"]),
            ("F2", &["F2"]),
            ("V", &["V"]),
            ("Ctrl+Shift+K", &["Ctrl", "Shift", "K"]),
            ("Ctrl++", &["Ctrl", "+"]),
            ("⌘K ⌘S", &["⌘", "K", "⌘", "S"]),
            ("Backspace, Delete", &["Backspace"]),
            ("", &[]),
        ] {
            assert_eq!(key_caps(shortcut), caps, "{shortcut}");
        }
    }
}
