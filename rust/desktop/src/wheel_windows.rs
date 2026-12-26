//! A turn of the wheel in a real window on Windows, told the way Chromium tells it.

use core_editor::e3::viewport::{self, WheelInput};

use crate::App;

/// What Slint makes of one notch of the wheel.
const SLINT_NOTCH: f64 = 60.0;
/// `wheelDelta` and `deltaY` of one notch in Chromium.
const WHEEL_DELTA: f64 = 120.0;
const NOTCH_PIXELS: f64 = 100.0;

/// The wheel event of a page for the distances Slint reports. A precise touchpad turns the wheel by parts of a notch,
/// and its pinch comes as a wheel with Ctrl.
fn page_event(dx: f64, dy: f64, (control, meta, shift): (bool, bool, bool)) -> WheelInput {
    let (notches_x, notches_y) = (dx / SLINT_NOTCH, dy / SLINT_NOTCH);
    WheelInput {
        delta_x: -notches_x * NOTCH_PIXELS,
        delta_y: -notches_y * NOTCH_PIXELS,
        delta_mode: 0.0,
        ctrl_key: control,
        meta_key: meta,
        shift_key: shift,
        wheel_delta_x: Some(notches_x * WHEEL_DELTA),
        wheel_delta_y: Some(notches_y * WHEEL_DELTA),
        time_stamp: 0.0,
    }
}

impl App {
    /// `scroll_event` for a wheel that was really turned.
    pub fn wheel_turned(&mut self, at: (f64, f64), dx: f64, dy: f64, held: (bool, bool, bool)) {
        let event = WheelInput {
            time_stamp: self.input.now(),
            ..page_event(dx, dy, held)
        };
        viewport::apply_wheel(&mut self.viewport, &mut self.stepper, &event, at.0, at.1);
        self.sync_editor_view();
        self.dirty = true;
    }
}

#[cfg(test)]
mod tests {
    use core_editor::e3::viewport::{WheelPlatform, WheelStep, WheelStepper};

    use super::page_event;

    fn step(dy: f64, control: bool) -> WheelStep {
        WheelStepper::new(WheelPlatform::Windows).step(&page_event(
            0.0,
            dy,
            (control, false, false),
        ))
    }

    #[test]
    fn one_notch_zooms_and_pans_as_on_the_web() {
        // Eight units a notch, at 0.005 a unit.
        assert_eq!(
            step(60.0, true),
            WheelStep::Zoom {
                scale: 0.04_f64.exp()
            }
        );
        let WheelStep::Pan { dx, dy } = step(-60.0, false) else {
            panic!("a pan");
        };
        assert!(dx == 0.0 && dy > 0.0 && dy < 60.0, "{dx} {dy}");
    }

    #[test]
    fn a_pinch_on_a_touchpad_is_no_notch() {
        let WheelStep::Zoom { scale } = step(3.0, true) else {
            panic!("a zoom");
        };
        // A twentieth of a notch is 5 pixels, and a pinch doubles the zoom in 50.
        assert!((scale - 0.1_f64.exp2()).abs() < 1e-9, "{scale}");
    }
}
