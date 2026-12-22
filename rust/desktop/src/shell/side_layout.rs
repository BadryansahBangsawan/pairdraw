//! The sidebar's width and the pages list's share of it (`app/shell/layout-storage.ts`,
//! `useEditorWorkspaceLayout.ts`, `LayersPanel.vue`): their limits, and what is remembered under
//! the names the web app stores them.

use std::cell::RefCell;
use std::rc::Rc;

use serde_json::{Map, Value, json};
use slint::ComponentHandle as _;

use super::Shell;
use super::commands::{shift_active_canvas_origin, sync_canvas_size};
use crate::storage::LocalStorage;
use crate::{MainWindow, Panels, SideLayout};

const EDITOR_LAYOUT_KEY: &str = "pairdraw:editor-layout";
/// reka-ui's name for the group saved as `layers-layout`.
const LAYERS_LAYOUT_KEY: &str = "reka:layers-layout";
/// reka-ui's key for the panels of that group: their constraints, sorted.
const LAYERS_PANELS_KEY: &str = r#"{"collapsible":false,"defaultSize":30,"maxSize":60,"minSize":10,"sizeUnit":"%"},{"collapsible":false,"defaultSize":70,"minSize":20,"sizeUnit":"%"}"#;

/// `EDITOR_PANEL_LIMITS` and `DEFAULT_CARD_WIDTHS`, each with the 10px inset.
const LAYERS: (f64, f64, f64) = (210.0, 490.0, 266.0);
const CHAT: (f64, f64, f64) = (290.0, 650.0, 330.0);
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

    /// Resizes, opens or closes the sidebar. The canvas gives or takes the width, and pans the
    /// other way so the drawing stays where it is (`onViewportMove`).
    fn resize_sidebar(&mut self, asked: f64) {
        let Some(window) = self.window() else { return };
        let (panels, side) = (window.global::<Panels>(), window.global::<SideLayout>());
        let was = if panels.get_open() {
            self.sidebar_width()
        } else {
            0.0
        };
        let next = sidebar_width(asked, self.window_width());
        if let Some(width) = next {
            side.set_sidebar_width(width as f32);
        }
        if panels.get_open() != next.is_some() {
            panels.set_open(next.is_some());
            self.workspace
                .borrow_mut()
                .set_preference(&["workspace", "layersOpen"], Value::Bool(next.is_some()));
            self.refresh_menu();
            self.refresh_panels(false);
        }
        let now = next.unwrap_or_default();
        if now != was {
            shift_active_canvas_origin(self, now - was);
            sync_canvas_size(self);
        }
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
        // Widths closer than this are one (`WIDTH_TOLERANCE`).
        if (stored - layers).abs() >= 0.5 {
            let text = json!({ "layers": number(layers), "chat": number(chat) }).to_string();
            storage.set(EDITOR_LAYOUT_KEY, &text);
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
        let (layers, _) = parse_editor_layout(
            workspace.storage.get(EDITOR_LAYOUT_KEY).as_deref(),
            shell.window_width(),
        );
        side.set_sidebar_width(layers as f32);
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
    use super::{pages_share, parse_editor_layout, sidebar_key_width, sidebar_width};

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
