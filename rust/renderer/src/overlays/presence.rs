//! `canvas/overlays/presence.ts`: cursors of people and agents in screen space, with outlines
//! of their selection, focus transitions, sheen, and name pills.

use canvas_pure::overlays::{focus_outlines_value, next_focus_value};
use scene_graph::matrix::map_point;
use scene_graph::scene::Graph;
use scene_graph::scene::values::num;
use serde_json::{Value, json};
use skia_safe::canvas::SrcRectConstraint;
use skia_safe::{Canvas, Color4f, Data, Image, Paint, PathBuilder, RRect, Rect};

use crate::SkiaState;
use crate::labels::paragraph::build_label_paragraph;
use crate::overlays::state::{PresenceCursor, RectF};
use crate::scene::world_matrix;

const CURSOR_SIZE: f64 = 9.0;
const LABEL_PADDING_X: f64 = 4.0;
const LABEL_PADDING_Y: f64 = 2.0;
const LABEL_FONT_SIZE: f64 = 10.0;
const LABEL_OFFSET_X: f64 = 12.0;
const LABEL_OFFSET_Y: f64 = 20.0;
const LABEL_MAX_WIDTH: f64 = 160.0;
const LABEL_LOGO_SIZE: f64 = 9.0;
const LABEL_LOGO_GAP: f64 = 3.0;
const SHEEN_MS: f64 = 400.0;

fn draw_world_rect(state: &SkiaState, canvas: &Canvas, rect: &RectF, paint: &Paint) {
    let r = Rect::from_xywh(
        (rect.x * state.zoom + state.pan_x) as f32,
        (rect.y * state.zoom + state.pan_y) as f32,
        (rect.width * state.zoom) as f32,
        (rect.height * state.zoom) as f32,
    );
    canvas.draw_rect(r, paint);
}

fn rect_to_json(rect: &RectF) -> Value {
    json!({
        "x": rect.x,
        "y": rect.y,
        "width": rect.width,
        "height": rect.height,
    })
}

fn json_to_rect(value: &Value) -> Option<RectF> {
    Some(RectF {
        x: value.get("x")?.as_f64()?,
        y: value.get("y")?.as_f64()?,
        width: value.get("width")?.as_f64()?,
        height: value.get("height")?.as_f64()?,
    })
}

fn draw_focus(state: &mut SkiaState, canvas: &Canvas, cursor: &PresenceCursor) {
    if cursor.kind != "agent" {
        return;
    }
    let Some(ref focus) = cursor.focus else {
        return;
    };
    let no_focus = json!({ "current": null, "previous": null, "since": 0 });
    let focus_val = rect_to_json(focus);
    let now = 0.0;
    let Ok(next) = next_focus_value(&no_focus, Some(&focus_val), now) else {
        return;
    };
    let Ok(outlines) = focus_outlines_value(&next, cursor.pulse, now) else {
        return;
    };
    let c = &cursor.color;
    state.paints.aux_stroke.set_stroke_width(2.0);
    state.paints.aux_stroke.set_path_effect(None);
    for entry in &outlines {
        let alpha = entry.get("alpha").and_then(|v| v.as_f64()).unwrap_or(0.0);
        if alpha <= 0.0 {
            continue;
        }
        let Some(rect) = entry.get("rect").and_then(json_to_rect) else {
            continue;
        };
        state.paints.aux_stroke.set_color4f(
            Color4f::new(c.r as f32, c.g as f32, c.b as f32, alpha as f32),
            None,
        );
        draw_world_rect(state, canvas, &rect, &state.paints.aux_stroke);
    }
}

fn draw_sheen(state: &mut SkiaState, canvas: &Canvas, cursor: &PresenceCursor) {
    let Some((ref rect, at)) = cursor.sheen else {
        return;
    };
    let age = -at;
    if !(0.0..SHEEN_MS).contains(&age) {
        return;
    }
    let alpha = 0.07 * ferrigura_jsmath::node::sin((age / SHEEN_MS) * std::f64::consts::PI);
    state
        .paints
        .aux_fill
        .set_color4f(Color4f::new(1.0, 1.0, 1.0, alpha as f32), None);
    draw_world_rect(state, canvas, rect, &state.paints.aux_fill);
}

fn draw_selection(state: &mut SkiaState, canvas: &Canvas, graph: &Graph, cursor: &PresenceCursor) {
    draw_sheen(state, canvas, cursor);
    draw_focus(state, canvas, cursor);
    if cursor.selection.is_empty() && cursor.outline.is_empty() {
        return;
    }
    let c = &cursor.color;
    state
        .paints
        .aux_stroke
        .set_color4f(Color4f::new(c.r as f32, c.g as f32, c.b as f32, 0.6), None);
    state.paints.aux_stroke.set_stroke_width(1.5);
    state.paints.aux_stroke.set_path_effect(None);

    for rect in &cursor.outline {
        draw_world_rect(state, canvas, rect, &state.paints.aux_stroke);
    }

    for node_id in &cursor.selection {
        let Some(node) = graph.node(node_id) else {
            continue;
        };
        let world = world_matrix(graph, node, None);
        let w = num(&node.width);
        let h = num(&node.height);
        let corners = [
            map_point(&world, 0.0, 0.0),
            map_point(&world, w, 0.0),
            map_point(&world, w, h),
            map_point(&world, 0.0, h),
        ];
        let mut pb = PathBuilder::new();
        pb.move_to((
            (corners[0].0 * state.zoom + state.pan_x) as f32,
            (corners[0].1 * state.zoom + state.pan_y) as f32,
        ));
        for corner in &corners[1..] {
            pb.line_to((
                (corner.0 * state.zoom + state.pan_x) as f32,
                (corner.1 * state.zoom + state.pan_y) as f32,
            ));
        }
        pb.close();
        let path = pb.detach();
        canvas.draw_path(&path, &state.paints.aux_stroke);
    }
}

fn arrow_path(x: f64, y: f64) -> skia_safe::Path {
    let s = CURSOR_SIZE;
    let mut pb = PathBuilder::new();
    pb.move_to((x as f32, y as f32));
    pb.line_to((x as f32, (y + s * 1.35) as f32));
    pb.line_to(((x + s * 0.38) as f32, (y + s * 1.0) as f32));
    pb.line_to(((x + s * 0.72) as f32, (y + s * 1.5) as f32));
    pb.line_to(((x + s * 0.92) as f32, (y + s * 1.38) as f32));
    pb.line_to(((x + s * 0.58) as f32, (y + s * 0.88) as f32));
    pb.line_to(((x + s * 1.0) as f32, (y + s * 0.82) as f32));
    pb.close();
    pb.detach()
}

fn draw_arrow(state: &mut SkiaState, canvas: &Canvas, x: f64, y: f64, cursor: &PresenceCursor) {
    let path = arrow_path(x, y);
    state
        .paints
        .aux_stroke
        .set_color4f(Color4f::new(1.0, 1.0, 1.0, 1.0), None);
    state.paints.aux_stroke.set_stroke_width(2.0);
    state.paints.aux_stroke.set_path_effect(None);
    canvas.draw_path(&path, &state.paints.aux_stroke);

    let c = &cursor.color;
    state
        .paints
        .aux_fill
        .set_color4f(Color4f::new(c.r as f32, c.g as f32, c.b as f32, 1.0), None);
    canvas.draw_path(&path, &state.paints.aux_fill);
}

fn draw_label(state: &mut SkiaState, canvas: &Canvas, x: f64, y: f64, cursor: &PresenceCursor) {
    if cursor.name.0.is_empty() {
        return;
    }
    let Some(host) = state.font_host.as_ref() else {
        return;
    };
    let c = &cursor.color;
    let color = Color4f::new(c.r as f32, c.g as f32, c.b as f32, 1.0);
    let white = Color4f::new(1.0, 1.0, 1.0, 1.0);
    let agent = cursor.kind == "agent";
    let logo = if agent {
        cursor
            .logo
            .as_deref()
            .and_then(|bytes| Image::from_encoded(Data::new_copy(bytes)))
    } else {
        None
    };
    let badge = if logo.is_some() {
        LABEL_LOGO_SIZE + LABEL_LOGO_GAP
    } else {
        0.0
    };
    let mut units = cursor.name.0.clone();
    if let Some(ref status) = cursor.status
        && !status.0.is_empty()
    {
        units.push(b' ' as u16);
        units.extend_from_slice(&status.0);
    }
    let pill_x = x + LABEL_OFFSET_X - LABEL_PADDING_X;
    let pill_y = y + LABEL_OFFSET_Y - LABEL_FONT_SIZE - LABEL_PADDING_Y + 2.0;
    let pill_height = LABEL_FONT_SIZE + LABEL_PADDING_Y * 2.0;

    let Ok(built) = build_label_paragraph(
        host.faces(),
        &units,
        LABEL_FONT_SIZE,
        LABEL_MAX_WIDTH,
        if agent { color } else { white },
        400.0,
    ) else {
        return;
    };

    let pill = RRect::new_rect_xy(
        Rect::from_xywh(
            pill_x as f32,
            pill_y as f32,
            (badge + built.width + LABEL_PADDING_X * 2.0) as f32,
            pill_height as f32,
        ),
        4.0,
        4.0,
    );
    state
        .paints
        .aux_fill
        .set_color4f(if agent { white } else { color }, None);
    canvas.draw_rrect(pill, &state.paints.aux_fill);
    if agent {
        state.paints.aux_stroke.set_color4f(color, None);
        state.paints.aux_stroke.set_stroke_width(1.0);
        state.paints.aux_stroke.set_path_effect(None);
        canvas.draw_rrect(pill, &state.paints.aux_stroke);
        if let Some(ref img) = logo {
            state.paints.aux_fill.set_color4f(white, None);
            let src = Rect::from_xywh(0.0, 0.0, img.width() as f32, img.height() as f32);
            let dst = Rect::from_xywh(
                (pill_x + LABEL_PADDING_X) as f32,
                (pill_y + (pill_height - LABEL_LOGO_SIZE) / 2.0) as f32,
                LABEL_LOGO_SIZE as f32,
                LABEL_LOGO_SIZE as f32,
            );
            canvas.draw_image_rect(
                img,
                Some((&src, SrcRectConstraint::Fast)),
                dst,
                &state.paints.aux_fill,
            );
        }
    }
    built.paragraph.paint(
        canvas,
        (
            (pill_x + LABEL_PADDING_X + badge) as f32,
            (pill_y + (pill_height - built.height) / 2.0) as f32,
        ),
    );
}

/// `drawPresenceCursors(r, canvas, graph, cursors)` (`presence.ts:264`).
pub fn draw_presence_cursors(
    state: &mut SkiaState,
    canvas: &Canvas,
    graph: &Graph,
    cursors: &[PresenceCursor],
) {
    for cursor in cursors {
        let x = cursor.x * state.zoom + state.pan_x;
        let y = cursor.y * state.zoom + state.pan_y;
        draw_selection(state, canvas, graph, cursor);
        draw_arrow(state, canvas, x, y, cursor);
        draw_label(state, canvas, x, y, cursor);
    }
}
