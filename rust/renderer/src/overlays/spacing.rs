//! `canvas/overlays/spacing.ts`: the equal-spacing snap guide and its gap pill.

use skia_safe::{Canvas, Color4f, RRect, Rect};

use crate::SkiaState;
use crate::overlays::state::SnapGuide;
use crate::overlays::text::{draw_text, measure_label_text, size_font, white_text_paint};

/// `SNAP_COLOR` (`core/src/constants.ts:24`).
const SNAP_COLOR: (f64, f64, f64) = (1.0, 0.0, 0.56);
/// `SPACING_GUIDE_CAP` (:29).
const SPACING_GUIDE_CAP: f64 = 4.0;
/// `MEASUREMENT_PILL_PADDING_X` (:33).
const MEASUREMENT_PILL_PADDING_X: f64 = 5.0;
/// `MEASUREMENT_PILL_HEIGHT` (:34).
const MEASUREMENT_PILL_HEIGHT: f64 = 18.0;
/// `MEASUREMENT_PILL_RADIUS` (:35).
const MEASUREMENT_PILL_RADIUS: f64 = 3.0;
/// `MEASUREMENT_TEXT_BASELINE` (:36).
const MEASUREMENT_TEXT_BASELINE: f64 = 4.0;

/// `spacingGuideLabel(guide)` (`spacing.ts:12`): the gap to two decimals.
pub fn spacing_guide_label(guide: &SnapGuide) -> String {
    let gap = (guide.to - guide.from).abs();
    let value = (gap * 100.0).round() / 100.0;
    if value.fract() == 0.0 {
        format!("{}", value as i64)
    } else {
        format!("{value}")
    }
}

/// `guideScreenLine(r, guide)` (`spacing.ts:18`).
pub fn guide_screen_line(state: &SkiaState, guide: &SnapGuide) -> (f64, f64, f64, f64) {
    let vertical = guide.axis == "x";
    let at = guide.position * state.zoom + if vertical { state.pan_x } else { state.pan_y };
    let pan = if vertical { state.pan_y } else { state.pan_x };
    let from = guide.from * state.zoom + pan;
    let to = guide.to * state.zoom + pan;
    if vertical {
        (at, from, at, to)
    } else {
        (from, at, to, at)
    }
}

/// `drawPill(r, canvas, text, x, y, color)` (`measurement.ts:194`): a rounded plate with the size
/// on it, centred at `x`, `y`.
pub fn draw_pill(
    state: &mut SkiaState,
    canvas: &Canvas,
    text: &str,
    x: f64,
    y: f64,
    color: (f64, f64, f64),
) {
    let Some(font) = size_font(state) else {
        return;
    };
    let units: Vec<u16> = text.encode_utf16().collect();
    let width = measure_label_text(&font, &units) + MEASUREMENT_PILL_PADDING_X * 2.0;
    let rect = Rect::new(
        (x - width / 2.0) as f32,
        (y - MEASUREMENT_PILL_HEIGHT / 2.0) as f32,
        (x + width / 2.0) as f32,
        (y + MEASUREMENT_PILL_HEIGHT / 2.0) as f32,
    );
    let rounded = RRect::new_rect_xy(
        rect,
        MEASUREMENT_PILL_RADIUS as f32,
        MEASUREMENT_PILL_RADIUS as f32,
    );
    state.paints.aux_fill.set_color4f(
        Color4f::new(color.0 as f32, color.1 as f32, color.2 as f32, 1.0),
        None,
    );
    canvas.draw_rrect(rounded, &state.paints.aux_fill);
    let paint = white_text_paint();
    draw_text(
        canvas,
        &units,
        x - width / 2.0 + MEASUREMENT_PILL_PADDING_X,
        y + MEASUREMENT_TEXT_BASELINE,
        &paint,
        &font,
    );
}

/// `drawSpacingGuide(r, canvas, guide)` (`spacing.ts:33`): a line across the gap, a tick at each
/// end, and the gap's size on a plate in the middle.
pub fn draw_spacing_guide(state: &mut SkiaState, canvas: &Canvas, guide: &SnapGuide) {
    let label = spacing_guide_label(guide);
    let (x1, y1, x2, y2) = guide_screen_line(state, guide);
    state.paints.snap.set_style(skia_safe::paint::Style::Stroke);
    state.paints.snap.set_stroke_width(1.0);
    state.paints.snap.set_color4f(
        Color4f::new(
            SNAP_COLOR.0 as f32,
            SNAP_COLOR.1 as f32,
            SNAP_COLOR.2 as f32,
            1.0,
        ),
        None,
    );
    canvas.draw_line(
        (x1 as f32, y1 as f32),
        (x2 as f32, y2 as f32),
        &state.paints.snap,
    );
    if guide.axis == "y" {
        canvas.draw_line(
            (x1 as f32, (y1 - SPACING_GUIDE_CAP) as f32),
            (x1 as f32, (y1 + SPACING_GUIDE_CAP) as f32),
            &state.paints.snap,
        );
        canvas.draw_line(
            (x2 as f32, (y2 - SPACING_GUIDE_CAP) as f32),
            (x2 as f32, (y2 + SPACING_GUIDE_CAP) as f32),
            &state.paints.snap,
        );
    } else {
        canvas.draw_line(
            ((x1 - SPACING_GUIDE_CAP) as f32, y1 as f32),
            ((x1 + SPACING_GUIDE_CAP) as f32, y1 as f32),
            &state.paints.snap,
        );
        canvas.draw_line(
            ((x2 - SPACING_GUIDE_CAP) as f32, y2 as f32),
            ((x2 + SPACING_GUIDE_CAP) as f32, y2 as f32),
            &state.paints.snap,
        );
    }
    draw_pill(
        state,
        canvas,
        &label,
        (x1 + x2) / 2.0,
        (y1 + y2) / 2.0,
        SNAP_COLOR,
    );
}
