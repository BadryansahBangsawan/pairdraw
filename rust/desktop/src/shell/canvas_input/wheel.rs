//! Settings › Editor › Navigation and the pixel grid, for the open documents.

use core_editor::e3::viewport::WheelZoomOptions;

use super::super::Shell;
use crate::App;

impl App {
    /// How far the wheel and a pinch zoom, whether a plain wheel zooms and whether it is turned
    /// round (`zoomSpeed`, `zoomOptions`).
    pub fn set_wheel_preferences(&mut self, zoom_speed: f64, options: WheelZoomOptions) {
        self.zoom_speed = zoom_speed;
        self.stepper.set_zoom_speed(zoom_speed);
        self.stepper.set_options(options);
    }
}

impl Shell {
    /// Hands the front document the wheel settings in force, before it reads the wheel.
    pub(in crate::shell) fn apply_wheel_preferences(&self) {
        let Some(app) = self.app() else { return };
        let workspace = self.workspace.borrow();
        let navigation = workspace.preferences.preferences.get("navigation");
        let read = |key: &str| navigation.and_then(|navigation| navigation.get(key));
        let on = |key: &str| {
            read(key)
                .and_then(serde_json::Value::as_bool)
                .unwrap_or(false)
        };
        let speed = read("zoomSpeed")
            .and_then(serde_json::Value::as_f64)
            .unwrap_or(1.0);
        app.borrow_mut().set_wheel_preferences(
            speed,
            WheelZoomOptions {
                wheel_zooms: on("wheelZoom"),
                invert: on("invertZoom"),
            },
        );
    }

    /// `setPixelGridShown(shown)`: every open document shows or hides the pixel grid.
    pub(in crate::shell) fn apply_pixel_grid(&mut self) {
        let shown = self
            .preference("view.pixelGrid")
            .and_then(|value| value.as_bool())
            .unwrap_or(true);
        for (_, _, app) in self.workspace.borrow().document_tabs() {
            let mut app = app.borrow_mut();
            app.show_pixel_grid = shown;
            app.dirty = true;
        }
        (self.redraw)();
        self.refresh_sh_zoom();
        self.refresh_menu();
    }
}
