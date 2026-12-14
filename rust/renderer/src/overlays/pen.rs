//! `canvas/pen-overlay.ts`: the pen's committed segments, its next-segment preview, its tangent
//! handles and vertex circles, and the pencil's sampled stroke. Every point is page-space and
//! drawn at the live pan and zoom.

use skia_safe::{Canvas, Path, PathBuilder};

use crate::SkiaState;
use crate::overlays::state::{PenState, PencilState};

/// `PEN_HANDLE_RADIUS`, `PEN_VERTEX_RADIUS`, `PEN_ANCHOR_RADIUS` and `PEN_CLOSE_RADIUS_BOOST`
/// (`core/src/constants.ts:55`).
const PEN_HANDLE_RADIUS: f32 = 2.5;
const PEN_VERTEX_RADIUS: f32 = 3.0;
const PEN_ANCHOR_RADIUS: f32 = 4.0;
const PEN_CLOSE_RADIUS_BOOST: f32 = 2.0;
/// `PARENT_OUTLINE_ALPHA` (`constants.ts:60`), the colour of a tangent handle's line.
const PARENT_OUTLINE_ALPHA: f64 = 0.5;

fn to_screen(state: &SkiaState, x: f64, y: f64) -> (f32, f32) {
    (
        (x * state.zoom + state.pan_x) as f32,
        (y * state.zoom + state.pan_y) as f32,
    )
}

fn is_non_zero(x: f64, y: f64) -> bool {
    x != 0.0 || y != 0.0
}

/// `buildSegmentsPath` (`pen-overlay.ts:26`).
fn build_segments_path(state: &SkiaState, pen: &PenState) -> Path {
    let mut path = PathBuilder::new();
    for segment in &pen.segments {
        let (Some(start), Some(end)) = (
            pen.vertices.get(segment.start),
            pen.vertices.get(segment.end),
        ) else {
            continue;
        };
        let s = to_screen(state, start.x, start.y);
        let e = to_screen(state, end.x, end.y);
        path.move_to(s);
        let is_line = segment.tangent_start.x == 0.0
            && segment.tangent_start.y == 0.0
            && segment.tangent_end.x == 0.0
            && segment.tangent_end.y == 0.0;
        if is_line {
            path.line_to(e);
        } else {
            let cp1 = to_screen(
                state,
                start.x + segment.tangent_start.x,
                start.y + segment.tangent_start.y,
            );
            let cp2 = to_screen(
                state,
                end.x + segment.tangent_end.x,
                end.y + segment.tangent_end.y,
            );
            path.cubic_to(cp1, cp2, e);
        }
    }
    path.detach()
}

/// `buildCursorPath` (`pen-overlay.ts:57`): the closing preview or the segment to the cursor.
fn build_cursor_path(state: &SkiaState, pen: &PenState) -> Option<Path> {
    let last_vertex = pen.vertices.last()?;
    if pen.pending_close && pen.vertices.len() > 2 {
        let mut path = PathBuilder::new();
        let first_vertex = &pen.vertices[0];
        let last = to_screen(state, last_vertex.x, last_vertex.y);
        let first = to_screen(state, first_vertex.x, first_vertex.y);
        path.move_to(last);
        let start_tangent = pen
            .closing_start_tangent
            .filter(|tangent| is_non_zero(tangent.x, tangent.y));
        let end_drag = pen
            .drag_tangent
            .filter(|tangent| is_non_zero(tangent.x, tangent.y));
        if start_tangent.is_some() || end_drag.is_some() {
            let cp1 = start_tangent.map_or(last, |tangent| {
                to_screen(state, last_vertex.x + tangent.x, last_vertex.y + tangent.y)
            });
            let cp2 = end_drag.map_or(first, |tangent| {
                to_screen(
                    state,
                    first_vertex.x - tangent.x,
                    first_vertex.y - tangent.y,
                )
            });
            path.cubic_to(cp1, cp2, first);
        } else {
            path.line_to(first);
        }
        return Some(path.detach());
    }
    let (cursor_x, cursor_y) = (pen.cursor_x?, pen.cursor_y?);
    let mut path = PathBuilder::new();
    let last = to_screen(state, last_vertex.x, last_vertex.y);
    let cursor = to_screen(state, cursor_x, cursor_y);
    path.move_to(last);
    if let Some(tangent) = pen.drag_tangent {
        let cp1 = to_screen(state, last_vertex.x + tangent.x, last_vertex.y + tangent.y);
        path.cubic_to(cp1, cursor, cursor);
    } else {
        path.line_to(cursor);
    }
    Some(path.detach())
}

/// `drawPenPaths` (`pen-overlay.ts:117`).
fn draw_pen_paths(state: &mut SkiaState, canvas: &Canvas, pen: &PenState) {
    let segments = build_segments_path(state, pen);
    canvas.draw_path(&segments, &state.paints.pen_live_stroke);
    canvas.draw_path(&segments, &state.paints.pen_path);
    if let Some(cursor) = build_cursor_path(state, pen) {
        canvas.draw_path(&cursor, &state.paints.pen_vertex_stroke);
    }
}

fn draw_pen_handle_point(state: &SkiaState, canvas: &Canvas, point: (f32, f32)) {
    canvas.draw_circle(point, PEN_HANDLE_RADIUS, &state.paints.pen_vertex_fill);
    canvas.draw_circle(point, PEN_HANDLE_RADIUS, &state.paints.pen_handle);
}

/// `drawPenTangentHandles` (`pen-overlay.ts:151`).
fn draw_pen_tangent_handles(state: &SkiaState, canvas: &Canvas, pen: &PenState) {
    for segment in &pen.segments {
        let (Some(start), Some(end)) = (
            pen.vertices.get(segment.start),
            pen.vertices.get(segment.end),
        ) else {
            continue;
        };
        let ts = segment.tangent_start;
        if ts.x != 0.0 || ts.y != 0.0 {
            let s = to_screen(state, start.x, start.y);
            let cp = to_screen(state, start.x + ts.x, start.y + ts.y);
            canvas.draw_line(s, cp, &state.paints.pen_handle);
            draw_pen_handle_point(state, canvas, cp);
        }
        let te = segment.tangent_end;
        if te.x != 0.0 || te.y != 0.0 {
            let e = to_screen(state, end.x, end.y);
            let cp = to_screen(state, end.x + te.x, end.y + te.y);
            canvas.draw_line(e, cp, &state.paints.pen_handle);
            draw_pen_handle_point(state, canvas, cp);
        }
    }

    if pen.pending_close
        && let Some(tangent) = pen.closing_start_tangent
        && is_non_zero(tangent.x, tangent.y)
        && let Some(last) = pen.vertices.last()
    {
        let last_screen = to_screen(state, last.x, last.y);
        let cp = to_screen(state, last.x + tangent.x, last.y + tangent.y);
        canvas.draw_line(last_screen, cp, &state.paints.pen_handle);
        draw_pen_handle_point(state, canvas, cp);
    }

    let Some(drag_tangent) = pen.drag_tangent else {
        return;
    };
    let Some(anchor) = (if pen.pending_close {
        pen.vertices.first()
    } else {
        pen.vertices.last()
    }) else {
        return;
    };
    let anchor_screen = to_screen(state, anchor.x, anchor.y);
    let active = if pen.pending_close {
        (-drag_tangent.x, -drag_tangent.y)
    } else {
        (drag_tangent.x, drag_tangent.y)
    };
    let cp1 = to_screen(state, anchor.x + active.0, anchor.y + active.1);
    canvas.draw_line(anchor_screen, cp1, &state.paints.pen_handle);
    draw_pen_handle_point(state, canvas, cp1);
    let opposite = if pen.pending_close {
        pen.opposite_drag_tangent
    } else {
        pen.opposite_drag_tangent
            .or(Some(crate::overlays::state::Vec2 {
                x: -drag_tangent.x,
                y: -drag_tangent.y,
            }))
    };
    if let Some(opposite) = opposite
        && is_non_zero(opposite.x, opposite.y)
    {
        let cp2 = to_screen(state, anchor.x + opposite.x, anchor.y + opposite.y);
        canvas.draw_line(anchor_screen, cp2, &state.paints.pen_handle);
        draw_pen_handle_point(state, canvas, cp2);
    }
}

/// `drawPencilOverlay` (`pen-overlay.ts:214`): the stem as sampled so far, at the weight it will be
/// drawn with.
pub fn draw_pencil_overlay(state: &mut SkiaState, canvas: &Canvas, pencil: Option<&PencilState>) {
    let Some(pencil) = pencil else {
        return;
    };
    let Some(first) = pencil.points.first() else {
        return;
    };
    let mut path = PathBuilder::new();
    let start = to_screen(state, first.x, first.y);
    path.move_to(start);
    if pencil.points.len() == 1 {
        path.line_to(start);
    }
    for point in &pencil.points[1..] {
        path.line_to(to_screen(state, point.x, point.y));
    }
    let color = pencil.preview_color.clone();
    state.paints.pencil_stroke.set_color4f(
        skia_safe::Color4f::new(
            color.r as f32,
            color.g as f32,
            color.b as f32,
            color.a as f32,
        ),
        None,
    );
    state
        .paints
        .pencil_stroke
        .set_stroke_width((pencil.preview_weight * state.zoom) as f32);
    canvas.draw_path(&path.detach(), &state.paints.pencil_stroke);
}

/// `drawPenOverlay` (`pen-overlay.ts:240`).
pub fn draw_pen_overlay(state: &mut SkiaState, canvas: &Canvas, pen: Option<&PenState>) {
    let Some(pen) = pen else {
        return;
    };
    if pen.vertices.is_empty() {
        return;
    }
    // `initializeSelectionPaintColors` (`paints.ts:109`): rerun when the theme may have changed.
    let handle = state.sel_color(PARENT_OUTLINE_ALPHA);
    state.paints.pen_handle.set_color4f(handle, None);
    let vertex = state.sel_color(1.0);
    state.paints.pen_vertex_stroke.set_color4f(vertex, None);

    draw_pen_paths(state, canvas, pen);
    draw_pen_tangent_handles(state, canvas, pen);

    // The point the next segment starts from is solid, as in Figma; the others stay hollow.
    let anchor = if pen.pending_close {
        None
    } else {
        Some(pen.vertices.len() - 1)
    };
    for (index, point) in pen.vertices.iter().enumerate() {
        let position = to_screen(state, point.x, point.y);
        if Some(index) == anchor {
            state
                .paints
                .aux_fill
                .set_color4f(state.sel_color(1.0), None);
            canvas.draw_circle(position, PEN_ANCHOR_RADIUS, &state.paints.aux_fill);
            continue;
        }
        let radius = if index == 0 && pen.closing_to_first {
            PEN_VERTEX_RADIUS + PEN_CLOSE_RADIUS_BOOST
        } else {
            PEN_VERTEX_RADIUS
        };
        canvas.draw_circle(position, radius, &state.paints.pen_vertex_fill);
        canvas.draw_circle(position, radius, &state.paints.pen_vertex_stroke);
    }

    // Where the next click puts a point; a snapped cursor shows its cross inside this ring.
    if let (Some(cursor_x), Some(cursor_y)) = (pen.cursor_x, pen.cursor_y)
        && !pen.pending_close
        && !pen.closing_to_first
    {
        let cursor = to_screen(state, cursor_x, cursor_y);
        canvas.draw_circle(cursor, PEN_VERTEX_RADIUS, &state.paints.pen_vertex_stroke);
    }
}
