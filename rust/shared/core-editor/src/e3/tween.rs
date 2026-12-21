//! `packages/vue/src/canvas/viewport/tween.ts`: the glide a viewport change takes in the app
//! (`animateViewport`), its easing and interpolation. The engine has no animation frames of its
//! own, so motion is off by default (as headless TS has no `requestAnimationFrame`); the host
//! turns it on with [`Editor::set_viewport_motion`] and calls [`Editor::advance_viewport_tween`]
//! on each animation frame.

use std::time::Instant;

use ferrigura_jsmath::node::pow as js_pow;
use scene_graph::scene::coordinate::{js_max, js_min};

use crate::Editor;
use crate::view::Place;

/// `VIEWPORT_TWEEN_MS` (`tween.ts:5`): how long a viewport change glides, in milliseconds.
pub const VIEWPORT_TWEEN_MS: f64 = 220.0;

/// `easeViewport(t)` (`tween.ts:19`): a glide's progress eased in and out.
pub fn ease_viewport(t: f64) -> f64 {
    let p = js_min(1.0, js_max(0.0, t));
    if p < 0.5 {
        4.0 * p * p * p
    } else {
        let q = -2.0 * p + 2.0;
        1.0 - js_pow(q, 3.0) / 2.0
    }
}

fn lerp(from: f64, to: f64, t: f64) -> f64 {
    from + (to - from) * t
}

/// `interpolateViewport(from, to, t)` (`tween.ts:33`): the view `t` of the way from `from` to
/// `to`, zooming by equal ratios about the point both views put in the same screen place.
pub fn interpolate_viewport(from: &Place, to: &Place, t: f64) -> Place {
    if t <= 0.0 {
        return *from;
    }
    if t >= 1.0 {
        return *to;
    }
    let zoom = from.zoom * js_pow(to.zoom / from.zoom, t);
    let zoom_delta = from.zoom - to.zoom;
    if zoom_delta.abs() <= from.zoom * 1e-9 {
        return Place {
            pan_x: lerp(from.pan_x, to.pan_x, t),
            pan_y: lerp(from.pan_y, to.pan_y, t),
            zoom,
        };
    }
    let world_x = (to.pan_x - from.pan_x) / zoom_delta;
    let world_y = (to.pan_y - from.pan_y) / zoom_delta;
    let screen_x = world_x * from.zoom + from.pan_x;
    let screen_y = world_y * from.zoom + from.pan_y;
    Place {
        pan_x: screen_x - world_x * zoom,
        pan_y: screen_y - world_y * zoom,
        zoom,
    }
}

/// A viewport change gliding from `from` to `target` (`tween.ts:92`).
#[derive(Clone, Copy, Debug)]
pub struct ViewportTween {
    pub from: Place,
    pub target: Place,
    pub start: Instant,
}

impl Editor {
    /// `setViewportMotion(editor, enabled)` (`tween.ts:62`): whether viewport changes glide.
    pub fn set_viewport_motion(&mut self, enabled: bool) {
        self.e3.viewport_motion = enabled;
    }

    /// `isViewportTweening(editor)` (`tween.ts:103`).
    pub fn is_viewport_tweening(&self) -> bool {
        self.e3.viewport_tween.is_some()
    }

    /// `stopViewportTween(editor, finish)` (`tween.ts:89`): drops the glide where it is, or lands
    /// it at its target.
    pub fn stop_viewport_tween(&mut self, finish: bool) {
        if let Some(tween) = self.e3.viewport_tween.take()
            && finish
        {
            self.view.place = tween.target;
            self.request_repaint();
        }
    }

    /// `animateViewport(editor, change)` (`tween.ts:110`): runs a viewport change, gliding from
    /// where the view was to where the change put it when motion is on. With motion off it stays
    /// where the change put it.
    pub fn animate_viewport(&mut self, change: impl FnOnce(&mut Editor)) {
        self.stop_viewport_tween(true);
        let from = self.view.place;
        change(self);
        let target = self.view.place;
        let moved =
            from.pan_x != target.pan_x || from.pan_y != target.pan_y || from.zoom != target.zoom;
        if !moved || !self.e3.viewport_motion {
            return;
        }
        self.e3.viewport_tween = Some(ViewportTween {
            from,
            target,
            start: Instant::now(),
        });
        // `show(editor, from)`: the in-between glide starts where the view was.
        self.view.place = from;
        self.request_repaint();
    }

    /// Advances the glide to the time `elapsed_ms` since it started (`tween.ts:134`), landing it
    /// at its target when the duration is over.
    pub fn advance_viewport_tween_at(&mut self, elapsed_ms: f64) {
        let Some(tween) = self.e3.viewport_tween else {
            return;
        };
        let t = elapsed_ms / VIEWPORT_TWEEN_MS;
        if t >= 1.0 {
            self.stop_viewport_tween(true);
            return;
        }
        self.view.place = interpolate_viewport(&tween.from, &tween.target, ease_viewport(t));
        self.request_repaint();
    }

    /// The host calls this on each animation frame while [`Editor::is_viewport_tweening`].
    pub fn advance_viewport_tween(&mut self) {
        let Some(tween) = self.e3.viewport_tween else {
            return;
        };
        let elapsed_ms = tween.start.elapsed().as_secs_f64() * 1000.0;
        self.advance_viewport_tween_at(elapsed_ms);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use scene_graph::scene::Graph;

    fn editor() -> Editor {
        let mut next = 0u64;
        let ids: scene_graph::scene::IdGen =
            std::rc::Rc::new(std::cell::RefCell::new(move |_: &Graph| {
                next += 1;
                format!("0:{next}")
            }));
        let g = Graph::new(ids).expect("graph");
        Editor::new(&g).expect("editor")
    }

    fn place(pan_x: f64, pan_y: f64, zoom: f64) -> Place {
        Place { pan_x, pan_y, zoom }
    }

    #[test]
    fn ease_matches_the_cubic_curve() {
        assert_eq!(ease_viewport(0.0), 0.0);
        assert_eq!(ease_viewport(0.25), 0.0625);
        assert_eq!(ease_viewport(0.5), 0.5);
        assert_eq!(ease_viewport(0.75), 0.9375);
        assert_eq!(ease_viewport(1.0), 1.0);
        assert_eq!(ease_viewport(-1.0), 0.0);
        assert_eq!(ease_viewport(2.0), 1.0);
        assert!(ease_viewport(f64::NAN).is_nan());
    }

    #[test]
    fn interpolate_keeps_the_screen_point_while_zooming() {
        let from = place(0.0, 0.0, 1.0);
        let to = place(100.0, 50.0, 2.0);
        let mid = interpolate_viewport(&from, &to, 0.5);
        // The world point at the same screen place in both views stays there.
        let world_x = (to.pan_x - from.pan_x) / (from.zoom - to.zoom);
        let world_y = (to.pan_y - from.pan_y) / (from.zoom - to.zoom);
        let screen_x = world_x * from.zoom + from.pan_x;
        assert!((mid.pan_x + world_x * mid.zoom - screen_x).abs() < 1e-9);
        assert!((mid.pan_y + world_y * mid.zoom - (world_y * from.zoom + from.pan_y)).abs() < 1e-9);
        assert!((mid.zoom - 2_f64.sqrt()).abs() < 1e-12);
        assert_eq!(interpolate_viewport(&from, &to, 0.0), from);
        assert_eq!(interpolate_viewport(&from, &to, 1.0), to);
    }

    #[test]
    fn motion_glides_and_lands_at_the_target() {
        let mut editor = editor();
        editor.set_viewport_motion(true);
        let from = editor.view.place;
        editor.animate_viewport(|e| e.set_zoom_around_point(2.0, 100.0, 50.0));
        let target = place(-100.0, -50.0, 2.0);
        assert_eq!(editor.view.place, from);
        assert!(editor.is_viewport_tweening());
        editor.advance_viewport_tween_at(VIEWPORT_TWEEN_MS / 2.0);
        assert_eq!(
            editor.view.place,
            interpolate_viewport(&from, &target, ease_viewport(0.5))
        );
        assert!(editor.is_viewport_tweening());
        editor.advance_viewport_tween_at(VIEWPORT_TWEEN_MS);
        assert_eq!(editor.view.place, target);
        assert!(!editor.is_viewport_tweening());
    }

    #[test]
    fn motion_off_applies_the_change_at_once() {
        let mut editor = editor();
        editor.animate_viewport(|e| e.set_zoom_around_point(2.0, 100.0, 50.0));
        assert_eq!(editor.view.place, place(-100.0, -50.0, 2.0));
        assert!(!editor.is_viewport_tweening());
    }
}
