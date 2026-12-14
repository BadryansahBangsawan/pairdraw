//! `canvas/overlays/feedback.ts`: snap guides, their vertex crosses, the marquee, the layout
//! insert indicator and the drop target.

use skia_safe::{Canvas, Color4f, Paint, Rect};

use crate::SkiaState;
use crate::overlays::outline::outline_node;
use crate::overlays::spacing::{draw_spacing_guide, guide_screen_line};
use crate::overlays::state::{LayoutInsertIndicator, SnapGuide};

/// `SNAP_COLOR` (`core/src/constants.ts:24`).
const SNAP_COLOR: Color4f = Color4f::new(1.0, 0.0, 0.56, 1.0);
/// `VERTEX_SNAP_COLOR` (`constants.ts:26`).
const VERTEX_SNAP_COLOR: (f64, f64, f64) = (0.81, 0.3, 0.18);
/// `VERTEX_SNAP_GUIDE_ALPHA` (:27).
const VERTEX_SNAP_GUIDE_ALPHA: f64 = 0.6;
/// `VERTEX_SNAP_MARK_RADIUS` (:28).
const VERTEX_SNAP_MARK_RADIUS: f64 = 2.5;
/// `MARQUEE_FILL_ALPHA` (:84).
const MARQUEE_FILL_ALPHA: f64 = 0.08;
/// `DROP_HIGHLIGHT_ALPHA` (:88).
const DROP_HIGHLIGHT_ALPHA: f64 = 0.8;
/// `DROP_HIGHLIGHT_STROKE` (:89).
const DROP_HIGHLIGHT_STROKE: f64 = 2.0;
/// `LAYOUT_INDICATOR_STROKE` (:90).
const LAYOUT_INDICATOR_STROKE: f64 = 2.0;

fn snap_paint(state: &mut SkiaState) -> &Paint {
    state.paints.snap.set_style(skia_safe::paint::Style::Stroke);
    state.paints.snap.set_stroke_width(1.0);
    state.paints.snap.set_color4f(SNAP_COLOR, None);
    state.paints.snap.set_anti_alias(true);
    &state.paints.snap
}

fn vertex_snap_alpha(state: &mut SkiaState, alpha: f64) -> &Paint {
    state.paints.aux_stroke.set_stroke_width(1.0);
    state.paints.aux_stroke.set_color4f(
        Color4f::new(
            VERTEX_SNAP_COLOR.0 as f32,
            VERTEX_SNAP_COLOR.1 as f32,
            VERTEX_SNAP_COLOR.2 as f32,
            alpha as f32,
        ),
        None,
    );
    &state.paints.aux_stroke
}

/// `drawSnapGuides(r, canvas, guides)` (`feedback.ts:30`).
pub fn draw_snap_guides(state: &mut SkiaState, canvas: &Canvas, guides: &[SnapGuide]) {
    for guide in guides {
        if guide.spacing {
            draw_spacing_guide(state, canvas, guide);
            continue;
        }
        let markup = !guide.marks.is_empty();
        if markup {
            vertex_snap_alpha(state, VERTEX_SNAP_GUIDE_ALPHA);
        } else {
            snap_paint(state);
        }
        let paint = if markup {
            &state.paints.aux_stroke
        } else {
            &state.paints.snap
        };
        let line = guide_screen_line(state, guide);
        canvas.draw_line(
            (line.0 as f32, line.1 as f32),
            (line.2 as f32, line.3 as f32),
            paint,
        );
    }
}

/// `drawSnapMarks(r, canvas, guides)` (`feedback.ts:48`).
pub fn draw_snap_marks(state: &mut SkiaState, canvas: &Canvas, guides: &[SnapGuide]) {
    let arm = VERTEX_SNAP_MARK_RADIUS;
    for guide in guides {
        for mark in &guide.marks {
            let (along, across) = if guide.axis == "x" {
                (guide.position, *mark)
            } else {
                (*mark, guide.position)
            };
            let x = along * state.zoom + state.pan_x;
            let y = across * state.zoom + state.pan_y;
            vertex_snap_alpha(state, 1.0);
            canvas.draw_line(
                ((x - arm) as f32, (y - arm) as f32),
                ((x + arm) as f32, (y + arm) as f32),
                &state.paints.aux_stroke,
            );
            canvas.draw_line(
                ((x - arm) as f32, (y + arm) as f32),
                ((x + arm) as f32, (y - arm) as f32),
                &state.paints.aux_stroke,
            );
        }
    }
}

/// `drawMarquee(r, canvas, marquee)` (`feedback.ts:71`).
pub fn draw_marquee(
    state: &mut SkiaState,
    canvas: &Canvas,
    marquee: Option<&crate::overlays::state::RectF>,
) {
    let Some(marquee) = marquee else {
        return;
    };
    if marquee.width <= 0.0 || marquee.height <= 0.0 {
        return;
    }
    let x1 = marquee.x * state.zoom + state.pan_x;
    let y1 = marquee.y * state.zoom + state.pan_y;
    let x2 = (marquee.x + marquee.width) * state.zoom + state.pan_x;
    let y2 = (marquee.y + marquee.height) * state.zoom + state.pan_y;
    let rect = Rect::new(x1 as f32, y1 as f32, x2 as f32, y2 as f32);
    state
        .paints
        .aux_fill
        .set_color4f(state.sel_color(MARQUEE_FILL_ALPHA), None);
    canvas.draw_rect(rect, &state.paints.aux_fill);
    state.paints.aux_stroke.set_stroke_width(1.0);
    state
        .paints
        .aux_stroke
        .set_color4f(state.sel_color(1.0), None);
    state.paints.aux_stroke.set_path_effect(None);
    canvas.draw_rect(rect, &state.paints.aux_stroke);
}

/// `drawLayoutInsertIndicator(r, canvas, indicator)` (`feedback.ts:132`).
pub fn draw_layout_insert_indicator(
    state: &mut SkiaState,
    canvas: &Canvas,
    indicator: Option<&LayoutInsertIndicator>,
) {
    let Some(indicator) = indicator else {
        return;
    };
    state
        .paints
        .aux_stroke
        .set_stroke_width(LAYOUT_INDICATOR_STROKE as f32);
    state
        .paints
        .aux_stroke
        .set_color4f(state.sel_color(1.0), None);
    state.paints.aux_stroke.set_path_effect(None);
    if indicator.direction == "HORIZONTAL" {
        let y = indicator.y * state.zoom + state.pan_y;
        let x1 = indicator.x * state.zoom + state.pan_x;
        let x2 = (indicator.x + indicator.length) * state.zoom + state.pan_x;
        canvas.draw_line(
            (x1 as f32, y as f32),
            (x2 as f32, y as f32),
            &state.paints.aux_stroke,
        );
    } else {
        let x = indicator.x * state.zoom + state.pan_x;
        let y1 = indicator.y * state.zoom + state.pan_y;
        let y2 = (indicator.y + indicator.length) * state.zoom + state.pan_y;
        canvas.draw_line(
            (x as f32, y1 as f32),
            (x as f32, y2 as f32),
            &state.paints.aux_stroke,
        );
    }
}

/// `drawDropTarget(r, canvas, graph, dropTargetId, preview)` (`feedback.ts:157`).
pub fn draw_drop_target(
    state: &mut SkiaState,
    canvas: &Canvas,
    graph: &scene_graph::scene::Graph,
    drop_target_id: Option<&scene_graph::types::JsString>,
    preview: Option<crate::RotationPreview<'_>>,
) {
    outline_node(
        state,
        canvas,
        graph,
        drop_target_id,
        state.sel_color(DROP_HIGHLIGHT_ALPHA),
        DROP_HIGHLIGHT_STROKE,
        preview,
    );
}
