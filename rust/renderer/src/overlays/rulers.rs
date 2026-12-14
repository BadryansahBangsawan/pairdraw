//! `canvas/rulers.ts`: the two rulers, their ticks and labels, the selection's highlight and edge
//! badges, and the guide positions marked on them. The label forms come from
//! `canvas_pure::root::{ruler_label, ruler_edge_label}`.

use std::collections::BTreeSet;

use scene_graph::matrix::map_point;
use scene_graph::scene::Graph;
use scene_graph::scene::values::num;
use scene_graph::types::{JsString, SceneNode};
use skia_safe::{Canvas, Color4f, RRect, Rect};

use canvas_pure::root::{ruler_edge_label, ruler_label, separated_badge_centers};

use crate::SkiaState;
use crate::overlays::selection::panel_text;
use crate::overlays::state::{GuideOverlayState, GuideSelection};
use crate::overlays::text::{draw_text, measure_label_text, size_font};

/// `RULER_SIZE` (`core/src/constants.ts:42`).
const RULER_SIZE: f64 = 20.0;
/// `RULER_BADGE_HEIGHT` (:46).
const RULER_BADGE_HEIGHT: f64 = 14.0;
/// `RULER_BADGE_PADDING` (:47).
const RULER_BADGE_PADDING: f64 = 3.0;
/// `RULER_BADGE_RADIUS` (:48).
const RULER_BADGE_RADIUS: f64 = 2.0;
/// `RULER_BADGE_EXCLUSION` (:49).
const RULER_BADGE_EXCLUSION: f64 = 30.0;
/// `RULER_TEXT_BASELINE` (:50).
const RULER_TEXT_BASELINE: f64 = 0.65;
/// `RULER_MAJOR_TICK` (:51).
const RULER_MAJOR_TICK: f64 = 0.5;
/// `RULER_MINOR_TICK` (:52).
const RULER_MINOR_TICK: f64 = 0.25;
/// `RULER_HIGHLIGHT_ALPHA` (:53).
const RULER_HIGHLIGHT_ALPHA: f64 = 0.3;
/// `RULER_TARGET_PIXEL_SPACING` (:136).
const RULER_TARGET_PIXEL_SPACING: f64 = 100.0;
/// `RULER_MAJOR_TOLERANCE` (:137).
const RULER_MAJOR_TOLERANCE: f64 = 0.01;
/// `MEASUREMENT_COLOR` (:32): the colour a guide's ruler label is drawn in.
const MEASUREMENT_COLOR: (f64, f64, f64) = (0.949, 0.282, 0.133);

/// `SelectionScreenBounds` (`rulers.ts:27`).
struct SelectionScreenBounds {
    sx1: f64,
    sx2: f64,
    sy1: f64,
    sy2: f64,
}

/// `getSelectionScreenBounds` (`rulers.ts:35`).
fn selection_screen_bounds(
    state: &SkiaState,
    graph: &Graph,
    nodes: &[&SceneNode],
) -> SelectionScreenBounds {
    let bounds = graph.compute_absolute_bounds(nodes);
    SelectionScreenBounds {
        sx1: bounds.x * state.zoom + state.pan_x,
        sx2: (bounds.x + bounds.width) * state.zoom + state.pan_x,
        sy1: bounds.y * state.zoom + state.pan_y,
        sy2: (bounds.y + bounds.height) * state.zoom + state.pan_y,
    }
}

/// `rulerStep(r)` (`rulers.ts:365`).
pub fn ruler_step(zoom: f64) -> f64 {
    let raw_step = RULER_TARGET_PIXEL_SPACING / zoom;
    let magnitude = 10f64.powf(raw_step.log10().floor());
    let normalized = raw_step / magnitude;
    if normalized <= 1.0 {
        magnitude
    } else if normalized <= 2.0 {
        2.0 * magnitude
    } else if normalized <= 5.0 {
        5.0 * magnitude
    } else {
        10.0 * magnitude
    }
}

/// `drawHorizontalRulerTicks` (`rulers.ts:45`).
fn draw_horizontal_ruler_ticks(
    state: &mut SkiaState,
    canvas: &Canvas,
    step: f64,
    selection: Option<&SelectionScreenBounds>,
) {
    let r = RULER_SIZE;
    let viewport = state.viewport_width;
    let minor_step = step / 5.0;
    let badge_w = RULER_BADGE_EXCLUSION;
    let Some(font) = size_font(state) else {
        return;
    };
    canvas.save();
    canvas.clip_rect(
        Rect::new(r as f32, 0.0, viewport as f32, r as f32),
        None,
        false,
    );
    let world_left = -state.pan_x / state.zoom;
    let world_right = (viewport - state.pan_x) / state.zoom;
    let start_x = (world_left / step).floor() * step;
    let (pan_x, zoom) = (state.pan_x, state.zoom);

    let mut wx = start_x;
    while wx <= world_right {
        let sx = wx * zoom + pan_x;
        if sx >= r {
            let is_major = (wx % step).abs() < RULER_MAJOR_TOLERANCE;
            let tick_len = r * if is_major {
                RULER_MAJOR_TICK
            } else {
                RULER_MINOR_TICK
            };
            canvas.draw_line(
                (sx as f32, (r - tick_len) as f32),
                (sx as f32, r as f32),
                &state.paints.ruler_tick,
            );
            if is_major {
                let skip_for_badge = selection.is_some_and(|selection| {
                    (sx - selection.sx1).abs() < badge_w || (sx - selection.sx2).abs() < badge_w
                });
                if !skip_for_badge {
                    draw_text(
                        canvas,
                        &ruler_label(wx),
                        sx + 2.0,
                        r * RULER_TEXT_BASELINE,
                        &state.paints.ruler_text,
                        &font,
                    );
                }
            }
        }
        wx += minor_step;
    }
    canvas.restore();
}

/// `drawVerticalRulerTicks` (`rulers.ts:76`).
fn draw_vertical_ruler_ticks(
    state: &mut SkiaState,
    canvas: &Canvas,
    step: f64,
    selection: Option<&SelectionScreenBounds>,
) {
    let r = RULER_SIZE;
    let viewport = state.viewport_height;
    let minor_step = step / 5.0;
    let badge_w = RULER_BADGE_EXCLUSION;
    let Some(font) = size_font(state) else {
        return;
    };
    canvas.save();
    canvas.clip_rect(
        Rect::new(0.0, r as f32, r as f32, viewport as f32),
        None,
        false,
    );
    let world_top = -state.pan_y / state.zoom;
    let world_bottom = (viewport - state.pan_y) / state.zoom;
    let start_y = (world_top / step).floor() * step;
    let (pan_y, zoom) = (state.pan_y, state.zoom);

    let mut wy = start_y;
    while wy <= world_bottom {
        let sy = wy * zoom + pan_y;
        if sy >= r {
            let is_major = (wy % step).abs() < RULER_MAJOR_TOLERANCE;
            let tick_len = r * if is_major {
                RULER_MAJOR_TICK
            } else {
                RULER_MINOR_TICK
            };
            canvas.draw_line(
                ((r - tick_len) as f32, sy as f32),
                (r as f32, sy as f32),
                &state.paints.ruler_tick,
            );
            if is_major {
                let skip_for_badge = selection.is_some_and(|selection| {
                    (sy - selection.sy1).abs() < badge_w || (sy - selection.sy2).abs() < badge_w
                });
                if !skip_for_badge {
                    canvas.save();
                    canvas.translate(skia_safe::Vector::new(
                        (r * RULER_TEXT_BASELINE) as f32,
                        (sy - 2.0) as f32,
                    ));
                    canvas.rotate(-90.0, None);
                    draw_text(
                        canvas,
                        &ruler_label(wy),
                        0.0,
                        3.0,
                        &state.paints.ruler_text,
                        &font,
                    );
                    canvas.restore();
                }
            }
        }
        wy += minor_step;
    }
    canvas.restore();
}

/// `drawRulers(r, canvas, graph, selectedIds, guides)` (`rulers.ts:126`).
pub fn draw_rulers(
    state: &mut SkiaState,
    canvas: &Canvas,
    graph: &Graph,
    selected_ids: &BTreeSet<JsString>,
    guides: Option<&GuideOverlayState>,
) {
    let r = RULER_SIZE;
    let viewport_width = state.viewport_width;
    let viewport_height = state.viewport_height;
    if viewport_width == 0.0 || viewport_height == 0.0 {
        return;
    }

    if let Some(theme) = state.ruler_theme.clone() {
        let color = |c: &scene_graph::types::Color| {
            Color4f::new(c.r as f32, c.g as f32, c.b as f32, c.a as f32)
        };
        state
            .paints
            .ruler_bg
            .set_color4f(color(&theme.background), None);
        state
            .paints
            .ruler_tick
            .set_color4f(color(&theme.tick), None);
        state
            .paints
            .ruler_text
            .set_color4f(color(&theme.text), None);
    }

    canvas.draw_rect(
        Rect::new(0.0, 0.0, viewport_width as f32, r as f32),
        &state.paints.ruler_bg,
    );
    canvas.draw_rect(
        Rect::new(0.0, r as f32, r as f32, viewport_height as f32),
        &state.paints.ruler_bg,
    );
    canvas.draw_rect(
        Rect::new(0.0, 0.0, r as f32, r as f32),
        &state.paints.ruler_bg,
    );

    if size_font(state).is_none() {
        return;
    }

    let step = ruler_step(state.zoom);
    let selected_nodes: Vec<&SceneNode> = selected_ids
        .iter()
        .filter_map(|id| graph.node(id))
        .collect();
    let selection = if selected_nodes.is_empty() {
        None
    } else {
        Some(selection_screen_bounds(state, graph, &selected_nodes))
    };

    draw_horizontal_ruler_ticks(state, canvas, step, selection.as_ref());
    draw_vertical_ruler_ticks(state, canvas, step, selection.as_ref());

    if let Some(selection) = selection {
        let highlight = state.sel_color(RULER_HIGHLIGHT_ALPHA);
        state.paints.ruler_highlight.set_color4f(highlight, None);
        canvas.draw_rect(
            Rect::new(
                r.max(selection.sx1) as f32,
                0.0,
                selection.sx2 as f32,
                r as f32,
            ),
            &state.paints.ruler_highlight,
        );
        canvas.draw_rect(
            Rect::new(
                0.0,
                r.max(selection.sy1) as f32,
                r as f32,
                selection.sy2 as f32,
            ),
            &state.paints.ruler_highlight,
        );

        draw_edge_badges(
            state,
            canvas,
            [
                ruler_edge_label((selection.sx1 - state.pan_x) / state.zoom),
                ruler_edge_label((selection.sx2 - state.pan_x) / state.zoom),
            ],
            [r.max(selection.sx1), selection.sx2],
            "horizontal",
        );
        draw_edge_badges(
            state,
            canvas,
            [
                ruler_edge_label((selection.sy1 - state.pan_y) / state.zoom),
                ruler_edge_label((selection.sy2 - state.pan_y) / state.zoom),
            ],
            [r.max(selection.sy1), selection.sy2],
            "vertical",
        );
    }

    draw_guide_ruler_positions(state, canvas, graph, guides);
}

/// `guideSelections(guides)` (`rulers.ts:191`): a preview hides them; the selected guide first.
fn guide_selections(guides: Option<&GuideOverlayState>) -> Vec<GuideSelection> {
    let Some(guides) = guides else {
        return Vec::new();
    };
    if guides.preview.is_some() {
        return Vec::new();
    }
    let mut selections: Vec<GuideSelection> = Vec::new();
    if let Some(selected) = &guides.selected {
        selections.push(selected.clone());
    }
    if let Some(hovered) = &guides.hovered
        && (guides.selected.as_ref().map(|selected| &selected.owner_id) != Some(&hovered.owner_id)
            || guides.selected.as_ref().map(|selected| &selected.guide_id)
                != Some(&hovered.guide_id))
    {
        selections.push(hovered.clone());
    }
    selections
}

/// `getGuideScreenSegment(graph, owner, guide, viewport)` (`guides/geometry.ts:18`).
fn guide_screen_segment(
    state: &SkiaState,
    graph: &Graph,
    owner: &SceneNode,
    axis: &str,
    position: f64,
) -> (f64, f64, f64, f64) {
    let (pan_x, pan_y, zoom) = (state.pan_x, state.pan_y, state.zoom);
    if owner.type_.value().map(|kind| kind.as_str()) == Some("CANVAS") {
        if axis == "x" {
            let x = position * zoom + pan_x;
            return (x, 0.0, x, state.viewport_height);
        }
        let y = position * zoom + pan_y;
        return (0.0, y, state.viewport_width, y);
    }
    let matrix = crate::scene::world_matrix(graph, owner, None);
    let (start_x, start_y) = if axis == "x" {
        map_point(&matrix, position, 0.0)
    } else {
        map_point(&matrix, 0.0, position)
    };
    let (end_x, end_y) = if axis == "x" {
        map_point(&matrix, position, num(&owner.height))
    } else {
        map_point(&matrix, num(&owner.width), position)
    };
    (
        start_x * zoom + pan_x,
        start_y * zoom + pan_y,
        end_x * zoom + pan_x,
        end_y * zoom + pan_y,
    )
}

/// `drawGuideRulerLabel` (`rulers.ts:207`): the guide's position where it meets the ruler.
fn draw_guide_ruler_label(
    state: &mut SkiaState,
    canvas: &Canvas,
    axis: &str,
    position: f64,
    screen_position: f64,
) {
    let Some(font) = size_font(state) else {
        return;
    };
    let label = panel_text(position);
    state.paints.aux_fill.set_color4f(
        Color4f::new(
            MEASUREMENT_COLOR.0 as f32,
            MEASUREMENT_COLOR.1 as f32,
            MEASUREMENT_COLOR.2 as f32,
            1.0,
        ),
        None,
    );
    if axis == "x" {
        let text_width = measure_label_text(&font, &label);
        draw_text(
            canvas,
            &label,
            screen_position - text_width / 2.0,
            RULER_SIZE * RULER_TEXT_BASELINE,
            &state.paints.aux_fill,
            &font,
        );
    } else {
        canvas.save();
        canvas.translate(skia_safe::Vector::new(
            (RULER_SIZE * RULER_TEXT_BASELINE) as f32,
            screen_position as f32,
        ));
        canvas.rotate(-90.0, None);
        draw_text(canvas, &label, 2.0, 3.0, &state.paints.aux_fill, &font);
        canvas.restore();
    }
}

/// `drawGuideRulerPositions` (`rulers.ts:238`).
fn draw_guide_ruler_positions(
    state: &mut SkiaState,
    canvas: &Canvas,
    graph: &Graph,
    guides: Option<&GuideOverlayState>,
) {
    let Some(guides) = guides else {
        return;
    };
    if let Some(preview) = &guides.preview {
        let Some(owner) = graph.node(&preview.owner_id) else {
            return;
        };
        let segment = guide_screen_segment(state, graph, owner, &preview.axis, preview.position);
        let at = if preview.axis == "x" {
            segment.0
        } else {
            segment.1
        };
        draw_guide_ruler_label(state, canvas, &preview.axis, preview.position, at);
        return;
    }

    for selection in guide_selections(Some(guides)) {
        let Some(owner) = graph.node(&selection.owner_id) else {
            continue;
        };
        let Some(guide) = owner
            .guides
            .value()
            .and_then(|guides| guides.iter().find(|guide| guide.id == selection.guide_id))
            .cloned()
        else {
            continue;
        };
        let axis = guide.axis.as_str().to_owned();
        let segment = guide_screen_segment(state, graph, owner, &axis, guide.position);
        let at = if axis == "x" { segment.0 } else { segment.1 };
        draw_guide_ruler_label(state, canvas, &axis, guide.position, at);
    }
}

/// `drawEdgeBadges` (`rulers.ts:311`): a selection's two edge badges, kept apart when narrow.
fn draw_edge_badges(
    state: &mut SkiaState,
    canvas: &Canvas,
    labels: [String; 2],
    edges: [f64; 2],
    axis: &str,
) {
    let Some(font) = size_font(state) else {
        return;
    };
    let width = |label: &str| measure_label_text(&font, label) + RULER_BADGE_PADDING * 2.0;
    let (near, far) =
        separated_badge_centers((edges[0], edges[1]), (width(&labels[0]), width(&labels[1])));
    let (x0, y0) = if axis == "horizontal" {
        (near, 0.0)
    } else {
        (0.0, near)
    };
    draw_ruler_badge(state, canvas, &labels[0], x0, y0, axis);
    let (x1, y1) = if axis == "horizontal" {
        (far, 0.0)
    } else {
        (0.0, far)
    };
    draw_ruler_badge(state, canvas, &labels[1], x1, y1, axis);
}

/// `drawRulerBadge` (`rulers.ts:330`): one edge value on a plate, turned on the vertical ruler.
pub fn draw_ruler_badge(
    state: &mut SkiaState,
    canvas: &Canvas,
    label: &str,
    x: f64,
    y: f64,
    axis: &str,
) {
    let r = RULER_SIZE;
    let Some(font) = size_font(state) else {
        return;
    };
    let text_w = measure_label_text(&font, label);
    let pad = RULER_BADGE_PADDING;
    let h = RULER_BADGE_HEIGHT;

    let badge = state.sel_color(1.0);
    state.paints.ruler_badge.set_color4f(badge, None);
    let foreground = state.selection_foreground();
    state.paints.ruler_label.set_color4f(foreground, None);

    if axis == "horizontal" {
        let bx = x - (text_w + pad * 2.0) / 2.0;
        let by = (r - h) / 2.0;
        canvas.draw_rrect(
            RRect::new_rect_xy(
                Rect::new(
                    bx as f32,
                    by as f32,
                    (bx + text_w + pad * 2.0) as f32,
                    (by + h) as f32,
                ),
                RULER_BADGE_RADIUS as f32,
                RULER_BADGE_RADIUS as f32,
            ),
            &state.paints.ruler_badge,
        );
        draw_text(
            canvas,
            label,
            bx + pad,
            r * RULER_TEXT_BASELINE,
            &state.paints.ruler_label,
            &font,
        );
    } else {
        let bw = text_w + pad * 2.0;
        let bx = (r - h) / 2.0;
        let by = y - bw / 2.0;
        canvas.save();
        canvas.translate(skia_safe::Vector::new(
            (bx + h / 2.0) as f32,
            (by + bw / 2.0) as f32,
        ));
        canvas.rotate(-90.0, None);
        canvas.draw_rrect(
            RRect::new_rect_xy(
                Rect::new(
                    (-bw / 2.0) as f32,
                    (-h / 2.0) as f32,
                    (bw / 2.0) as f32,
                    (h / 2.0) as f32,
                ),
                RULER_BADGE_RADIUS as f32,
                RULER_BADGE_RADIUS as f32,
            ),
            &state.paints.ruler_badge,
        );
        draw_text(
            canvas,
            label,
            -bw / 2.0 + pad,
            h / 2.0 - 3.0,
            &state.paints.ruler_label,
            &font,
        );
        canvas.restore();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ruler_step_follows_the_zoom() {
        assert_eq!(ruler_step(1.0), 100.0);
        assert_eq!(ruler_step(2.5), 50.0);
        assert_eq!(ruler_step(0.25), 500.0);
        assert_eq!(ruler_label(12.4), "12");
        assert_eq!(ruler_edge_label(8000.375), "8000.375");
    }
}
