//! `canvas/overlays/measurement.ts` (the redline's segment): a measured line with its size pill.

use skia_safe::{Canvas, Color4f};

use crate::SkiaState;
use crate::overlays::spacing::draw_pill;
use crate::overlays::state::GuideRedline;

/// `MEASUREMENT_COLOR` (`core/src/constants.ts:32`).
const MEASUREMENT_COLOR: (f64, f64, f64) = (0.949, 0.282, 0.133);

fn center(start: f64, size: f64) -> f64 {
    start + size / 2.0
}

/// `drawMeasurementSegment(r, canvas, segment)` (`measurement.ts:251`).
pub fn draw_measurement_segment(state: &mut SkiaState, canvas: &Canvas, segment: &GuideRedline) {
    state.paints.aux_stroke.set_stroke_width(1.0);
    state.paints.aux_stroke.set_color4f(
        Color4f::new(
            MEASUREMENT_COLOR.0 as f32,
            MEASUREMENT_COLOR.1 as f32,
            MEASUREMENT_COLOR.2 as f32,
            1.0,
        ),
        None,
    );
    state.paints.aux_stroke.set_path_effect(None);
    if segment.axis == "x" {
        let x1 = segment.from * state.zoom + state.pan_x;
        let x2 = segment.to * state.zoom + state.pan_x;
        let y = segment.cross * state.zoom + state.pan_y;
        canvas.draw_line(
            (x1 as f32, y as f32),
            (x2 as f32, y as f32),
            &state.paints.aux_stroke,
        );
        draw_pill(
            state,
            canvas,
            &format!("{}", segment.value.round() as i64),
            center(x1, x2 - x1),
            y,
            MEASUREMENT_COLOR,
        );
    } else {
        let x = segment.cross * state.zoom + state.pan_x;
        let y1 = segment.from * state.zoom + state.pan_y;
        let y2 = segment.to * state.zoom + state.pan_y;
        canvas.draw_line(
            (x as f32, y1 as f32),
            (x as f32, y2 as f32),
            &state.paints.aux_stroke,
        );
        draw_pill(
            state,
            canvas,
            &format!("{}", segment.value.round() as i64),
            x,
            center(y1, y2 - y1),
            MEASUREMENT_COLOR,
        );
    }
}
