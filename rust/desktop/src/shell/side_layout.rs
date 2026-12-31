//! The panels beside the canvas: which of them stand open, their widths and the pages list's share of the left one,
//! with their limits. What is remembered stands under the names the web app stored it
//! (`app/shell/layout-storage.ts`); the native app adds the properties' width and what is folded away.

use std::cell::RefCell;
use std::rc::Rc;

use serde_json::{Map, Value, json};
use slint::ComponentHandle as _;

use super::Shell;
use super::commands::{shift_active_canvas_origin, sync_canvas_size};
use crate::storage::LocalStorage;
use crate::{Frame, MainWindow, Panels, SideLayout};

const EDITOR_LAYOUT_KEY: &str = "pairdraw:editor-layout";
/// reka-ui's name for the group saved as `layers-layout`.
const LAYERS_LAYOUT_KEY: &str = "reka:layers-layout";
/// reka-ui's key for the panels of that group: their constraints, sorted.
const LAYERS_PANELS_KEY: &str = r#"{"collapsible":false,"defaultSize":30,"maxSize":60,"minSize":10,"sizeUnit":"%"},{"collapsible":false,"defaultSize":70,"minSize":20,"sizeUnit":"%"}"#;

/// `EDITOR_PANEL_LIMITS` and `DEFAULT_CARD_WIDTHS`, each with the 10px inset.
const LAYERS: (f64, f64, f64) = (210.0, 490.0, 266.0);
const CHAT: (f64, f64, f64) = (290.0, 650.0, 330.0);
/// The card of the properties: as narrow as its fields allow, as drawn, and wide enough for code.
const PROPERTIES: (f64, f64, f64) = (240.0, 480.0, 264.0);
/// The canvas keeps at least this share of the window (`min-size="30"`).
const CANVAS_MIN: f64 = 0.3;
/// The pages list's share, in percent; the layers below keep at least 20.
const PAGES: (f64, f64, f64) = (10.0, 60.0, 30.0);

/// `parseEditorLayout(text, windowWidth)`: the widths of the sidebar and of the chat column.
pub fn parse_editor_layout(text: Option<&str>, window_width: f64) -> (f64, f64) {
    let width = |value: Option<&Value>| value.and_then(Value::as_f64).filter(|width| *width >= 0.0);
    let (layers, chat) = match text.and_then(|text| serde_json::from_str::<Value>(text).ok()) {
        Some(Value::Object(map)) => (width(map.get("layers")), width(map.get("chat"))),
        // Saved before the chat column: layers, canvas and properties in percent of the window.
        Some(Value::Array(shares))
            if shares.len() == 3 && shares.iter().all(|share| width(Some(share)).is_some()) =>
        {
            (
                width(shares.first()).map(|share| share / 100.0 * window_width),
                None,
            )
        }
        _ => (None, None),
    };
    let fit = |found: Option<f64>, (min, max, default): (f64, f64, f64)| {
        found.unwrap_or(default).clamp(min, max)
    };
    (fit(layers, LAYERS), fit(chat, CHAT))
}

/// What the same text says about the panels of this app.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PanelPlaces {
    pub left_open: bool,
    pub right_open: bool,
    pub right_width: f64,
}

impl Default for PanelPlaces {
    fn default() -> Self {
        PanelPlaces {
            left_open: true,
            right_open: true,
            right_width: PROPERTIES.2,
        }
    }
}

/// Reads [`PanelPlaces`] from the stored layout; whatever is missing or broken has its first value.
pub fn parse_panel_places(text: Option<&str>) -> PanelPlaces {
    let stored = text
        .and_then(|text| serde_json::from_str::<Value>(text).ok())
        .unwrap_or_default();
    let open = |key: &str| stored.get(key).and_then(Value::as_bool).unwrap_or(true);
    PanelPlaces {
        left_open: open("layersOpen"),
        right_open: open("propertiesOpen"),
        right_width: stored
            .get("propertiesWidth")
            .and_then(Value::as_f64)
            .map_or(PROPERTIES.2, properties_width),
    }
}

/// Whether the preferences leave the left panel open: closed unless it was opened.
fn opened(preferences: &Value) -> bool {
    let open = preferences
        .get("workspace")
        .and_then(|workspace| workspace.get("layersOpen"));
    open.and_then(Value::as_bool) == Some(true)
}

/// The web app kept whether its left panel stood open in the preferences (`workspace.layersOpen`,
/// closed unless opened); here the layout says so, where nothing means open. A takeover calls this
/// once it has brought the preferences.
///
/// Whether it closed the panel.
pub(super) fn keep_left_closed(storage: &mut LocalStorage) -> bool {
    let Some(preferences) = storage.get(app_documents::preferences::STORAGE_KEY) else {
        return false;
    };
    let preferences = app_documents::read_stored_app_preferences(&preferences);
    let open = preferences
        .get("workspace")
        .and_then(|workspace| workspace.get("layersOpen"));
    if open.and_then(Value::as_bool) == Some(true) {
        return false;
    }
    let stored = storage.get(EDITOR_LAYOUT_KEY);
    let mut layout = match stored.as_deref().map(serde_json::from_str::<Value>) {
        Some(Ok(Value::Object(layout))) => layout,
        // Percent of a window, from before the chat column: the web app reads such a layout for
        // 1280 pixels when there is no window yet.
        Some(Ok(Value::Array(_))) => {
            let (layers, chat) = parse_editor_layout(stored.as_deref(), 1280.0);
            Map::from_iter([
                ("layers".to_owned(), number(layers)),
                ("chat".to_owned(), number(chat)),
            ])
        }
        _ => Map::new(),
    };
    layout.insert("layersOpen".to_owned(), Value::Bool(false));
    storage.set(EDITOR_LAYOUT_KEY, &Value::Object(layout).to_string());
    true
}

/// The card's width after a resize to `asked` pixels.
pub fn properties_width(asked: f64) -> f64 {
    asked.clamp(PROPERTIES.0, PROPERTIES.1)
}

/// Where a resize to `asked` pixels lands (`resizePanel`): `None` closes the sidebar, which gives
/// way at half its smallest width.
pub fn sidebar_width(asked: f64, window_width: f64) -> Option<f64> {
    let (min, max, _) = LAYERS;
    if asked < min / 2.0 {
        return None;
    }
    Some(
        asked
            .max(min)
            .min(max.min(window_width * (1.0 - CANVAS_MIN)).max(min)),
    )
}

/// The width a key asks for: from its smallest width the sidebar closes, and from closed it opens
/// at least that far (`adjustLayoutByDelta`'s keyboard steps).
pub fn sidebar_key_width(open: Option<f64>, change: f64) -> f64 {
    let (min, _, _) = LAYERS;
    match open {
        None if change > 0.0 => change.max(min),
        None => 0.0,
        Some(width) if width <= min && change < 0.0 => 0.0,
        Some(width) => width + change,
    }
}

/// The pages list's share after a resize to `asked` percent.
pub fn pages_share(asked: f64) -> f64 {
    asked.clamp(PAGES.0, PAGES.1)
}

fn stored_pages_share(storage: &LocalStorage) -> f64 {
    storage
        .get(LAYERS_LAYOUT_KEY)
        .and_then(|text| serde_json::from_str::<Value>(&text).ok())
        .and_then(|state| {
            state
                .get(LAYERS_PANELS_KEY)?
                .get("layout")?
                .get(0)?
                .as_f64()
        })
        .map_or(PAGES.2, pages_share)
}

/// A whole number is written without a fraction, as `JSON.stringify` does.
fn number(value: f64) -> Value {
    if value.fract() == 0.0 {
        json!(value as i64)
    } else {
        json!(value)
    }
}

impl Shell {
    /// The sidebar's width with its inset, open or not.
    pub(super) fn sidebar_width(&self) -> f64 {
        self.window().map_or(LAYERS.2, |window| {
            f64::from(window.global::<SideLayout>().get_sidebar_width())
        })
    }

    fn window_width(&self) -> f64 {
        self.window().map_or(1280.0, |window| {
            f64::from(window.window().size().width) / f64::from(window.window().scale_factor())
        })
    }

    /// Resizes the left panel, or folds it away below half of its smallest width.
    fn resize_sidebar(&mut self, asked: f64) {
        let Some(window) = self.window() else { return };
        let was = if window.global::<Panels>().get_open() {
            self.sidebar_width()
        } else {
            0.0
        };
        let next = sidebar_width(asked, self.window_width());
        if let Some(width) = next {
            let side = window.global::<SideLayout>();
            side.set_sidebar_width(width as f32);
        }
        let now = next.unwrap_or_default();
        if now != was {
            shift_active_canvas_origin(self, now - was);
            self.note_left_open(next.is_some());
            sync_canvas_size(self);
        }
    }

    /// Writes down whether the left panel stands open, without moving anything.
    fn note_left_open(&mut self, open: bool) {
        let Some(window) = self.window() else { return };
        let panels = window.global::<Panels>();
        if panels.get_open() == open {
            return;
        }
        panels.set_open(open);
        self.workspace
            .borrow_mut()
            .set_preference(&["workspace", "layersOpen"], Value::Bool(open));
        self.save_side_layout();
        self.refresh_menu();
        self.refresh_panels(false);
    }

    /// Opens the left panel beside the canvas or folds it away; the choice is kept.
    pub(super) fn set_left_open(&mut self, open: bool) {
        let Some(window) = self.window() else { return };
        if window.global::<Panels>().get_open() == open {
            return;
        }
        let width = self.sidebar_width();
        shift_active_canvas_origin(self, if open { width } else { -width });
        self.note_left_open(open);
        sync_canvas_size(self);
    }

    fn narrow(&self) -> bool {
        self.window()
            .is_some_and(|window| window.global::<Frame>().get_narrow())
    }

    /// The left panel's button and key: in a narrow window it opens over the canvas.
    pub(super) fn toggle_left(&mut self) {
        let Some(window) = self.window() else { return };
        let frame = window.global::<Frame>();
        if self.narrow() {
            let over = !frame.get_left_over();
            frame.set_left_over(over);
            if over {
                frame.set_right_over(false);
            }
            self.refresh_panels(false);
        } else {
            self.set_left_open(!frame.get_left_open());
        }
    }

    /// Escape folds a panel that lies over the canvas of a narrow window.
    pub(super) fn close_over_canvas(&mut self) -> bool {
        let Some(window) = self.window() else {
            return false;
        };
        let frame = window.global::<Frame>();
        if !frame.get_narrow() || !(frame.get_left_over() || frame.get_right_over()) {
            return false;
        }
        frame.set_left_over(false);
        if frame.get_right_over() {
            self.set_right_open(false);
        }
        true
    }

    /// Brings the left panel into sight, for a layer to rename or a search.
    pub(super) fn show_left(&mut self) {
        if self.narrow() {
            if let Some(window) = self.window() {
                window.global::<Frame>().set_left_over(true);
            }
            self.refresh_panels(false);
        } else {
            self.set_left_open(true);
        }
    }

    /// Whether the properties are on the screen, or stand beside a canvas that hides them for a moment.
    pub fn properties_shown(&self) -> bool {
        self.window().is_some_and(|window| {
            let frame = window.global::<Frame>();
            if frame.get_narrow() {
                frame.get_right_over()
            } else {
                frame.get_right_open()
            }
        })
    }

    fn set_right_open(&mut self, open: bool) {
        let Some(window) = self.window() else { return };
        let frame = window.global::<Frame>();
        if self.narrow() {
            frame.set_right_over(open);
            if open {
                frame.set_left_over(false);
            }
        } else if frame.get_right_open() != open {
            frame.set_right_open(open);
            self.save_side_layout();
        } else {
            return;
        }
        if !open {
            // The panel goes with its fields, which then report nothing themselves.
            self.heading_rename_end();
            self.spacing_preview(false);
        }
        sync_canvas_size(self);
        self.refresh_menu();
        self.refresh_panels(true);
    }

    /// The properties' button and key.
    pub(super) fn toggle_right(&mut self) {
        let shown = self.properties_shown();
        self.set_right_open(!shown);
    }

    pub fn show_properties(&mut self) {
        if !self.properties_shown() {
            self.set_right_open(true);
        }
    }

    pub(super) fn resize_properties(&mut self, asked: f64) {
        let Some(window) = self.window() else { return };
        if asked < PROPERTIES.0 / 2.0 {
            self.set_right_open(false);
            return;
        }
        self.set_right_open(true);
        window
            .global::<Frame>()
            .set_right_width(properties_width(asked) as f32);
        sync_canvas_size(self);
    }

    pub(super) fn step_properties(&mut self, percent: f64) {
        let Some(window) = self.window() else { return };
        let width = f64::from(window.global::<Frame>().get_right_width());
        let asked = width + percent / 100.0 * self.window_width();
        self.resize_properties(if width <= PROPERTIES.0 && percent < 0.0 {
            0.0
        } else {
            asked.max(PROPERTIES.0)
        });
        self.save_side_layout();
    }

    fn step_sidebar(&mut self, percent: f64) {
        let Some(window) = self.window() else { return };
        let open = window
            .global::<Panels>()
            .get_open()
            .then(|| self.sidebar_width());
        let change = percent / 100.0 * self.window_width();
        self.resize_sidebar(sidebar_key_width(open, change));
        self.save_side_layout();
    }

    /// `saveResizedLayout` and reka-ui's `savePanelGroupState`, once a resize ends.
    fn save_side_layout(&self) {
        let Some(window) = self.window() else { return };
        let side = window.global::<SideLayout>();
        let (layers, pages) = (
            f64::from(side.get_sidebar_width()),
            f64::from(side.get_pages_share()),
        );
        let window_width = self.window_width();
        let mut workspace = self.workspace.borrow_mut();
        let storage = &mut workspace.storage;
        let (stored, chat) =
            parse_editor_layout(storage.get(EDITOR_LAYOUT_KEY).as_deref(), window_width);
        let frame = window.global::<Frame>();
        let places = PanelPlaces {
            left_open: frame.get_left_open(),
            right_open: frame.get_right_open(),
            right_width: f64::from(frame.get_right_width()),
        };
        // Widths closer than this are one (`WIDTH_TOLERANCE`).
        if (stored - layers).abs() >= 0.5
            || parse_panel_places(storage.get(EDITOR_LAYOUT_KEY).as_deref()) != places
        {
            let mut layout = json!({ "layers": number(layers), "chat": number(chat) });
            if !places.left_open {
                layout["layersOpen"] = json!(false);
            }
            if !places.right_open {
                layout["propertiesOpen"] = json!(false);
            }
            if (places.right_width - PROPERTIES.2).abs() >= 0.5 {
                layout["propertiesWidth"] = number(places.right_width);
            }
            storage.set(EDITOR_LAYOUT_KEY, &layout.to_string());
        }
        if (stored_pages_share(storage) - pages).abs() >= 1e-3 {
            let mut state = storage
                .get(LAYERS_LAYOUT_KEY)
                .and_then(|text| serde_json::from_str::<Map<String, Value>>(&text).ok())
                .unwrap_or_default();
            state.insert(
                LAYERS_PANELS_KEY.to_owned(),
                json!({ "expandToSizes": {}, "layout": [number(pages), number(100.0 - pages)] }),
            );
            storage.set(LAYERS_LAYOUT_KEY, &Value::Object(state).to_string());
        }
    }
}

pub(super) fn install(window: &MainWindow, shell: &Rc<RefCell<Shell>>) {
    let side = window.global::<SideLayout>();
    {
        let shell = shell.borrow();
        let workspace = shell.workspace.borrow();
        let stored = workspace.storage.get(EDITOR_LAYOUT_KEY);
        let (layers, _) = parse_editor_layout(stored.as_deref(), shell.window_width());
        side.set_sidebar_width(layers as f32);
        let places = parse_panel_places(stored.as_deref());
        let frame = window.global::<Frame>();
        frame.set_left_open(places.left_open && opened(&workspace.preferences.preferences));
        frame.set_right_open(places.right_open);
        frame.set_right_width(places.right_width as f32);
        side.set_pages_share(stored_pages_share(&workspace.storage) as f32);
    }
    let weak = Rc::downgrade(shell);
    let with = move |f: &dyn Fn(&mut Shell)| {
        if let Some(shell) = weak.upgrade()
            && let Ok(mut shell) = shell.try_borrow_mut()
        {
            f(&mut shell);
        }
    };
    {
        let with = with.clone();
        side.on_sidebar_drag(move |width| with(&|s| s.resize_sidebar(f64::from(width))));
    }
    {
        let with = with.clone();
        side.on_sidebar_step(move |percent| with(&|s| s.step_sidebar(f64::from(percent))));
    }
    {
        let weak = window.as_weak();
        side.on_pages_drag(move |percent| {
            if let Some(window) = weak.upgrade() {
                window
                    .global::<SideLayout>()
                    .set_pages_share(pages_share(f64::from(percent)) as f32);
            }
        });
    }
    side.on_done(move || with(&|s| s.save_side_layout()));
}

#[cfg(test)]
mod tests {
    use super::{
        EDITOR_LAYOUT_KEY, PanelPlaces, keep_left_closed, pages_share, parse_editor_layout,
        parse_panel_places, properties_width, sidebar_key_width, sidebar_width,
    };
    use crate::storage::LocalStorage;

    #[test]
    fn every_value_of_the_web_apps_left_panel_preference_is_kept() {
        let open = |preferences: Option<&str>, layout: Option<&str>| {
            let mut storage = LocalStorage::memory();
            if let Some(preferences) = preferences {
                storage.set(app_documents::preferences::STORAGE_KEY, preferences);
            }
            if let Some(layout) = layout {
                storage.set(EDITOR_LAYOUT_KEY, layout);
            }
            keep_left_closed(&mut storage);
            let stored = storage.get(EDITOR_LAYOUT_KEY);
            let (layers, _) = parse_editor_layout(stored.as_deref(), 1280.0);
            (parse_panel_places(stored.as_deref()).left_open, layers)
        };
        // What is not `true` showed the panel closed in the web app.
        for preferences in [
            r#"{"workspace":{"layersOpen":false}}"#,
            r#"{"workspace":{}}"#,
            r#"{}"#,
            r#"{"workspace":{"layersOpen":"yes"}}"#,
            "broken",
        ] {
            assert_eq!(
                open(Some(preferences), None),
                (false, 266.0),
                "{preferences}"
            );
        }
        let shown = r#"{"workspace":{"layersOpen":true}}"#;
        assert_eq!(open(Some(shown), None), (true, 266.0));
        assert_eq!(open(None, None), (true, 266.0));
        // The width comes along, also from the older form.
        let widths = r#"{"layers":300,"chat":400}"#;
        assert_eq!(open(Some("{}"), Some(widths)), (false, 300.0));
        assert_eq!(open(Some("{}"), Some("[25,55,20]")), (false, 320.0));
        assert_eq!(open(Some(shown), Some("[25,55,20]")), (true, 320.0));
    }

    #[test]
    fn folded_panels_and_the_width_of_the_properties_are_read_back() {
        let first = PanelPlaces::default();
        assert_eq!(parse_panel_places(None), first);
        assert_eq!(parse_panel_places(Some("nonsense")), first);
        assert_eq!(parse_panel_places(Some(r#"[20,60,20]"#)), first);
        let stored = r#"{"layers":266,"chat":330,"layersOpen":false,"propertiesWidth":300}"#;
        let read = parse_panel_places(Some(stored));
        assert_eq!(
            (read.left_open, read.right_open, read.right_width),
            (false, true, 300.0)
        );
        assert_eq!(
            parse_panel_places(Some(r#"{"propertiesWidth":9000}"#)).right_width,
            480.0
        );
        assert_eq!(
            (properties_width(10.0), properties_width(300.0)),
            (240.0, 300.0)
        );
    }

    /// Results of `parseEditorLayout` (`layout-storage.ts`) for stored texts, good and broken.
    #[test]
    fn stored_layouts_read_as_the_web_app_reads_them() {
        type Case = (Option<&'static str>, f64, (f64, f64));
        #[rustfmt::skip]
        let cases: &[Case] = &[
            (None, 1280.0, (266.0, 330.0)),
            (Some(r#""#), 1280.0, (266.0, 330.0)),
            (Some(r#"{"layers":300,"chat":400}"#), 1280.0, (300.0, 400.0)),
            (Some(r#"{"layers":100,"chat":9000}"#), 1280.0, (210.0, 650.0)),
            (Some(r#"{"layers":900}"#), 1280.0, (490.0, 330.0)),
            (Some(r#"{"layers":-5,"chat":300}"#), 1280.0, (266.0, 300.0)),
            (Some(r#"{"layers":"x","chat":300}"#), 1280.0, (266.0, 300.0)),
            (Some(r#"[20,60,20]"#), 1440.0, (288.0, 330.0)),
            (Some(r#"[20,60]"#), 1440.0, (266.0, 330.0)),
            (Some(r#"[50,30,20]"#), 1280.0, (490.0, 330.0)),
            (Some(r#"{"chat":300,"properties":266}"#), 1280.0, (266.0, 300.0)),
            (Some(r#"{}"#), 1280.0, (266.0, 330.0)),
            (Some(r#"nonsense"#), 1280.0, (266.0, 330.0)),
            (Some(r#"{"layers":266.5}"#), 1280.0, (266.5, 330.0)),
            (Some(r#"[1,2,-3]"#), 1280.0, (266.0, 330.0)),
        ];
        for (text, window, expected) in cases {
            assert_eq!(parse_editor_layout(*text, *window), *expected, "{text:?}");
        }
    }

    #[test]
    fn the_sidebar_stops_at_its_limits_and_closes_below_half() {
        assert_eq!(sidebar_width(300.0, 1280.0), Some(300.0));
        assert_eq!(sidebar_width(700.0, 1280.0), Some(490.0));
        assert_eq!(sidebar_width(190.0, 1280.0), Some(210.0));
        assert_eq!(sidebar_width(105.0, 1280.0), Some(210.0));
        assert_eq!(sidebar_width(104.0, 1280.0), None);
        // A narrow window keeps 30% for the canvas.
        assert_eq!(sidebar_width(490.0, 600.0), Some(420.0));
    }

    #[test]
    fn keys_step_the_sidebar_open_and_shut() {
        assert_eq!(sidebar_key_width(Some(266.0), 128.0), 394.0);
        assert_eq!(sidebar_key_width(Some(210.0), -50.0), 0.0);
        assert_eq!(sidebar_key_width(None, 128.0), 210.0);
        assert_eq!(sidebar_key_width(None, -128.0), 0.0);
    }

    #[test]
    fn the_pages_list_keeps_its_limits() {
        assert_eq!(pages_share(5.0), 10.0);
        assert_eq!(pages_share(75.0), 60.0);
        assert_eq!(pages_share(42.5), 42.5);
    }
}
