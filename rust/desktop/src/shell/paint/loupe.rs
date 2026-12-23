//! The eyedropper's loupe (`useEyedropperLoupe`, `CanvasEyedropperLoupe.vue`): the canvas pixels
//! around the pointer, enlarged, in place of the cursor.

use scene_graph::types::{Color, JsString};
use slint::{ComponentHandle as _, Image, Rgba8Pixel, SharedPixelBuffer};

use super::{Shell, color};
use crate::viewport::Viewport;
use crate::{App, Paint};

/// How many canvas pixels a side the loupe shows; odd, so one pixel is the centre
/// (`EYEDROPPER_LOUPE_PIXELS`).
const PIXELS: u32 = 9;

/// Where the pointer is over the canvas in front, and what the loupe last showed.
#[derive(Default)]
pub(super) struct Loupe {
    at: Option<(f64, f64)>,
    /// The pointer, the view and the page of the last sample: a still pointer costs nothing.
    sampled: Option<([f64; 5], JsString)>,
}

impl App {
    /// `sampleScenePixels`: the document's pixels in a square of `size` around a canvas point, the
    /// centre one under it, without selection or other marks. RGBA rows.
    fn scene_pixels(&mut self, (x, y): (f64, f64), size: u32) -> Option<Vec<u8>> {
        let side = f64::from(size);
        let around = Viewport {
            pan_x: self.viewport.pan_x - x + side / 2.0,
            pan_y: self.viewport.pan_y - y + side / 2.0,
            zoom: self.viewport.zoom,
            width: side,
            height: side,
        };
        let (rgba, _, _) = self
            .render
            .raster_rgba(self.document.graph(), &self.page_id, &around, 1.0, None)
            .ok()?;
        (rgba.len() == (size * size * 4) as usize).then_some(rgba)
    }
}

/// `scenePixelColor`: the opaque colour of the pixel in the middle.
fn centre_color(rgba: &[u8]) -> Color {
    let at = rgba.len() / 8 * 4;
    let part = |offset: usize| f64::from(rgba[at + offset]) / 255.0;
    Color {
        r: part(0),
        g: part(1),
        b: part(2),
        a: 1.0,
    }
}

impl Shell {
    /// The colour a press at a point of the canvas picks.
    pub(in crate::shell) fn canvas_pixel(&self, x: f64, y: f64) -> Option<Color> {
        self.with_app(|app| app.scene_pixels((x, y), 1))
            .flatten()
            .map(|rgba| centre_color(&rgba))
    }

    /// The pointer moved over the canvas, or left it.
    pub(in crate::shell) fn loupe_follows(&self, at: Option<(f64, f64)>) {
        self.paint.borrow_mut().loupe.at = at;
        self.refresh_loupe();
    }

    /// Shows the pixels under the pointer while the eyedropper samples.
    pub(in crate::shell) fn refresh_loupe(&self) {
        let Some(window) = self.window() else { return };
        let ui = window.global::<Paint>();
        let at = {
            let mut state = self.paint.borrow_mut();
            if !state.sampling {
                state.loupe.sampled = None;
            }
            state.loupe.at.filter(|_| state.sampling)
        };
        let Some((x, y)) = at else {
            ui.set_loupe_shown(false);
            return;
        };
        let pane = self.with_app(|app| {
            let place = &app.viewport;
            let key = (
                [x, y, place.zoom, place.pan_x, place.pan_y],
                app.page_id.clone(),
            );
            let pane = (app.visible_pane_count() > 1).then(|| app.active_canvas());
            (key, pane.map_or((0.0, 0.0), |pane| (pane.x, pane.y)))
        });
        let Some((key, (left, top))) = pane else {
            return;
        };
        if self.paint.borrow().loupe.sampled.as_ref() == Some(&key) {
            ui.set_loupe_shown(true);
            return;
        }
        let Some(rgba) = self
            .with_app(|app| app.scene_pixels((x, y), PIXELS))
            .flatten()
        else {
            ui.set_loupe_shown(false);
            return;
        };
        let profile = self.profile();
        let color = centre_color(&rgba);
        ui.set_loupe_x((left + x) as f32);
        ui.set_loupe_y((top + y) as f32);
        ui.set_loupe_pixels(Image::from_rgba8(
            SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(&rgba, PIXELS, PIXELS),
        ));
        ui.set_loupe_color(color::shown(&color, &profile));
        ui.set_loupe_hex(color::hex(&color, &profile).into());
        ui.set_loupe_shown(true);
        self.paint.borrow_mut().loupe.sampled = Some(key);
    }
}
