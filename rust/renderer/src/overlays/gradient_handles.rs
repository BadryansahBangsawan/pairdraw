//! `canvas/overlays/gradient-handles.ts`, `editor/gradient-edit.ts`, and `geometry/gradient.ts`'s
//! `gradientHandleLayout`: Figma's on-canvas gradient handles for the paint whose picker is open.

use scene_graph::matrix::map_point;
use scene_graph::scene::Graph;
use scene_graph::scene::values::num;
use scene_graph::types::{Color, GradientStop, Matrix as SgMatrix, SceneNode};
use sg_gradient::{GradientTransform, apply_gradient_transform, invert_gradient_transform};
use skia_safe::{Canvas, Color4f, Path, PathBuilder, Rect};

use crate::SkiaState;
use crate::effects::get_cached_mask_blur;
use crate::overlays::outline::screen_matrix;
use crate::overlays::state::GradientEdit;

/// Colours measured on Figma desktop 126's gradient handles (`gradient-handles.ts:14-18`).
const SELECTED_BORDER: (f32, f32, f32) = (
    0x4b as f32 / 255.0,
    0x9e as f32 / 255.0,
    0xf4 as f32 / 255.0,
);
const STOP_BORDER: (f32, f32, f32) = (
    0xd0 as f32 / 255.0,
    0xd0 as f32 / 255.0,
    0xd0 as f32 / 255.0,
);
const SHADOW_ALPHA: f32 = 0.35;
const SHADOW_BLUR: f64 = 1.0;
const POINTER_HALF_WIDTH: f64 = 3.0;

/// `GRADIENT_HANDLE` (`geometry/gradient.ts:186`).
const STOP_SIZE: f64 = 24.0;
const STOP_GAP: f64 = 5.5;
const DOT_RADIUS: f32 = 4.0;

#[derive(Clone, Copy)]
struct Pt {
    x: f64,
    y: f64,
}

struct StopLayout {
    index: usize,
    center: Pt,
    pointing: Pt,
}

struct EllipseLayout {
    center: Pt,
    radius_x: Pt,
    radius_y: Pt,
}

struct HandleLayout {
    dots: Vec<Pt>,
    line_from: Pt,
    line_to: Pt,
    ellipse: Option<EllipseLayout>,
    stops: Vec<StopLayout>,
}

struct EditedGradient<'a> {
    node: &'a SceneNode,
    fill_type: &'static str,
    transform: GradientTransform,
    stops: &'a [GradientStop],
}

fn gradient_type_str(t: &str) -> Option<&'static str> {
    match t {
        "GRADIENT_LINEAR" => Some("GRADIENT_LINEAR"),
        "GRADIENT_RADIAL" => Some("GRADIENT_RADIAL"),
        "GRADIENT_ANGULAR" => Some("GRADIENT_ANGULAR"),
        "GRADIENT_DIAMOND" => Some("GRADIENT_DIAMOND"),
        _ => None,
    }
}

fn to_sg_transform(m: &SgMatrix) -> GradientTransform {
    [m.m00, m.m01, m.m02, m.m10, m.m11, m.m12]
}

/// `editedGradient(graph, edit)` (`editor/gradient-edit.ts:15`).
pub fn has_edited_gradient(graph: &Graph, edit: Option<&GradientEdit>) -> bool {
    edited_gradient(graph, edit).is_some()
}

fn edited_gradient<'a>(
    graph: &'a Graph,
    edit: Option<&GradientEdit>,
) -> Option<EditedGradient<'a>> {
    let edit = edit?;
    let node = graph.node(&edit.node_id)?;
    if edit.paint == "fills" {
        let fill = node.fills.value()?.get(edit.index)?;
        let fill_type = gradient_type_str(fill.type_.as_str())?;
        let transform = to_sg_transform(fill.gradient_transform.value()?);
        let stops = fill.gradient_stops.value().map_or(&[][..], Vec::as_slice);
        Some(EditedGradient {
            node,
            fill_type,
            transform,
            stops,
        })
    } else if edit.paint == "strokes" {
        let stroke = node.strokes.value()?.get(edit.index)?;
        let fill_type = gradient_type_str(stroke.type_.as_str())?;
        let transform = to_sg_transform(stroke.gradient_transform.value()?);
        let stops = stroke.gradient_stops.value().map_or(&[][..], Vec::as_slice);
        Some(EditedGradient {
            node,
            fill_type,
            transform,
            stops,
        })
    } else {
        None
    }
}

fn grad_point(to_layer: GradientTransform, width: f64, height: f64, x: f64, y: f64) -> Pt {
    let (ux, uy) = apply_gradient_transform(to_layer, (x, y));
    Pt {
        x: ux * width,
        y: uy * height,
    }
}

fn gradient_handles_local(
    fill_type: &str,
    t: GradientTransform,
    width: f64,
    height: f64,
) -> (Pt, Pt, Pt, Option<Pt>) {
    let to_layer = invert_gradient_transform(t);
    if fill_type == "GRADIENT_LINEAR" {
        let start = grad_point(to_layer, width, height, 0.0, 0.5);
        let end = grad_point(to_layer, width, height, 1.0, 0.5);
        let center = Pt {
            x: (start.x + end.x) / 2.0,
            y: (start.y + end.y) / 2.0,
        };
        return (start, end, center, None);
    }
    let center = grad_point(to_layer, width, height, 0.5, 0.5);
    let end = grad_point(to_layer, width, height, 1.0, 0.5);
    let radius_y = grad_point(to_layer, width, height, 0.5, 1.0);
    (center, end, center, Some(radius_y))
}

fn gradient_stop_point(
    fill_type: &str,
    t: GradientTransform,
    width: f64,
    height: f64,
    position: f64,
) -> Pt {
    if fill_type == "GRADIENT_ANGULAR" {
        let angle = position * 2.0 * std::f64::consts::PI;
        return grad_point(
            invert_gradient_transform(t),
            width,
            height,
            0.5 + 0.5 * ferrigura_jsmath::node::cos(angle),
            0.5 + 0.5 * ferrigura_jsmath::node::sin(angle),
        );
    }
    let (start, end, _, _) = gradient_handles_local(fill_type, t, width, height);
    Pt {
        x: start.x + (end.x - start.x) * position,
        y: start.y + (end.y - start.y) * position,
    }
}

fn gradient_handle_layout(
    edited: &EditedGradient<'_>,
    to_screen: impl Fn(Pt) -> Pt,
) -> HandleLayout {
    let width = num(&edited.node.width);
    let height = num(&edited.node.height);
    let (local_start, local_end, local_center, local_ry) =
        gradient_handles_local(edited.fill_type, edited.transform, width, height);
    let start = to_screen(local_start);
    let end = to_screen(local_end);
    let center = to_screen(local_center);
    let radius_y = local_ry.map(&to_screen);
    let offset = STOP_GAP + STOP_SIZE / 2.0;
    let along_x = end.x - start.x;
    let along_y = end.y - start.y;
    let hypot = along_x.hypot(along_y);
    let length = if hypot == 0.0 { 1.0 } else { hypot };
    let above = Pt {
        x: along_y / length,
        y: -along_x / length,
    };

    let stops = edited
        .stops
        .iter()
        .enumerate()
        .map(|(index, stop)| {
            let anchor = to_screen(gradient_stop_point(
                edited.fill_type,
                edited.transform,
                width,
                height,
                stop.position,
            ));
            let outward = if edited.fill_type == "GRADIENT_ANGULAR" {
                let dx = anchor.x - center.x;
                let dy = anchor.y - center.y;
                let d = dx.hypot(dy);
                let dist = if d == 0.0 { 1.0 } else { d };
                Pt {
                    x: dx / dist,
                    y: dy / dist,
                }
            } else {
                above
            };
            StopLayout {
                index,
                center: Pt {
                    x: anchor.x + outward.x * offset,
                    y: anchor.y + outward.y * offset,
                },
                pointing: Pt {
                    x: -outward.x,
                    y: -outward.y,
                },
            }
        })
        .collect();

    if edited.fill_type == "GRADIENT_LINEAR" {
        return HandleLayout {
            dots: vec![start, end],
            line_from: start,
            line_to: end,
            ellipse: None,
            stops,
        };
    }

    let mut dots = vec![center, end];
    if let Some(ry) = radius_y {
        dots.push(ry);
    }
    let ellipse = if edited.fill_type == "GRADIENT_ANGULAR" {
        radius_y.map(|ry| EllipseLayout {
            center,
            radius_x: end,
            radius_y: ry,
        })
    } else {
        None
    };
    HandleLayout {
        dots,
        line_from: center,
        line_to: end,
        ellipse,
        stops,
    }
}

fn polyline(points: &[Pt], closed: bool) -> Path {
    let mut pb = PathBuilder::new();
    if let Some((first, rest)) = points.split_first() {
        pb.move_to((first.x as f32, first.y as f32));
        for pt in rest {
            pb.line_to((pt.x as f32, pt.y as f32));
        }
        if closed {
            pb.close();
        }
    }
    pb.detach()
}

fn ellipse_path(ellipse: &EllipseLayout) -> Path {
    let mut pb = PathBuilder::new();
    pb.add_oval(Rect::new(-1.0, -1.0, 1.0, 1.0), None, None);
    let m = [
        ellipse.radius_x.x - ellipse.center.x,
        ellipse.radius_y.x - ellipse.center.x,
        ellipse.center.x,
        ellipse.radius_x.y - ellipse.center.y,
        ellipse.radius_y.y - ellipse.center.y,
        ellipse.center.y,
        0.0,
        0.0,
        1.0,
    ];
    pb.transform(&crate::sk_matrix(&m));
    pb.detach()
}

fn stroke_with_shadow(state: &mut SkiaState, canvas: &Canvas, path: &Path) {
    let blur = get_cached_mask_blur(state, SHADOW_BLUR);
    let paint = &mut state.paints.aux_stroke;
    paint.set_path_effect(None);
    paint.set_stroke_width(1.0);
    paint.set_mask_filter(blur);
    paint.set_color4f(Color4f::new(0.0, 0.0, 0.0, SHADOW_ALPHA), None);
    canvas.draw_path(path, paint);
    paint.set_mask_filter(None);
    paint.set_color4f(Color4f::new(1.0, 1.0, 1.0, 1.0), None);
    canvas.draw_path(path, paint);
}

fn draw_dot(state: &mut SkiaState, canvas: &Canvas, point: Pt) {
    let blur = get_cached_mask_blur(state, SHADOW_BLUR);
    let paint = &mut state.paints.aux_fill;
    paint.set_mask_filter(blur);
    paint.set_color4f(Color4f::new(0.0, 0.0, 0.0, SHADOW_ALPHA), None);
    canvas.draw_circle((point.x as f32, (point.y + 0.5) as f32), DOT_RADIUS, paint);
    paint.set_mask_filter(None);
    paint.set_color4f(Color4f::new(1.0, 1.0, 1.0, 1.0), None);
    canvas.draw_circle((point.x as f32, point.y as f32), DOT_RADIUS, paint);
}

fn draw_stop(
    state: &mut SkiaState,
    canvas: &Canvas,
    stop: &StopLayout,
    color: &Color,
    selected: bool,
) {
    let half = STOP_SIZE / 2.0;
    let border = if selected {
        SELECTED_BORDER
    } else {
        STOP_BORDER
    };
    let paint = &mut state.paints.aux_fill;
    paint.set_mask_filter(None);
    paint.set_color4f(Color4f::new(border.0, border.1, border.2, 1.0), None);

    let center = stop.center;
    let pointing = stop.pointing;
    let edge = Pt {
        x: center.x + pointing.x * half,
        y: center.y + pointing.y * half,
    };
    let across = Pt {
        x: -pointing.y,
        y: pointing.x,
    };
    let tip = Pt {
        x: edge.x + pointing.x * POINTER_HALF_WIDTH,
        y: edge.y + pointing.y * POINTER_HALF_WIDTH,
    };
    let pointer = polyline(
        &[
            Pt {
                x: edge.x + across.x * POINTER_HALF_WIDTH,
                y: edge.y + across.y * POINTER_HALF_WIDTH,
            },
            tip,
            Pt {
                x: edge.x - across.x * POINTER_HALF_WIDTH,
                y: edge.y - across.y * POINTER_HALF_WIDTH,
            },
        ],
        true,
    );
    canvas.draw_path(&pointer, paint);

    let rect = |inset: f64| {
        Rect::new(
            (center.x - half + inset) as f32,
            (center.y - half + inset) as f32,
            (center.x + half - inset) as f32,
            (center.y + half - inset) as f32,
        )
    };
    canvas.draw_rect(rect(0.0), paint);
    paint.set_color4f(Color4f::new(1.0, 1.0, 1.0, 1.0), None);
    canvas.draw_rect(rect(2.0), paint);
    paint.set_color4f(
        Color4f::new(
            color.r as f32,
            color.g as f32,
            color.b as f32,
            color.a as f32,
        ),
        None,
    );
    canvas.draw_rect(rect(3.0), paint);
}

/// `drawGradientHandles(r, canvas, graph, edit, preview)` (`gradient-handles.ts:113`).
pub fn draw_gradient_handles(
    state: &mut SkiaState,
    canvas: &Canvas,
    graph: &Graph,
    edit: Option<&GradientEdit>,
    preview: Option<crate::RotationPreview<'_>>,
) {
    let Some(edit) = edit else {
        return;
    };
    let Some(edited) = edited_gradient(graph, Some(edit)) else {
        return;
    };
    let matrix = screen_matrix(
        graph,
        edited.node,
        preview,
        state.pan_x,
        state.pan_y,
        state.zoom,
    );
    let layout = gradient_handle_layout(&edited, |local| {
        let (x, y) = map_point(&matrix, local.x, local.y);
        Pt { x, y }
    });

    if let Some(ref ellipse) = layout.ellipse {
        let path = ellipse_path(ellipse);
        stroke_with_shadow(state, canvas, &path);
    }
    let line = polyline(&[layout.line_from, layout.line_to], false);
    stroke_with_shadow(state, canvas, &line);

    for dot in &layout.dots {
        draw_dot(state, canvas, *dot);
    }

    let mut order: Vec<&StopLayout> = layout.stops.iter().collect();
    order.sort_by_key(|stop| usize::from(stop.index == edit.stop));
    for stop in order {
        if let Some(gs) = edited.stops.get(stop.index) {
            draw_stop(state, canvas, stop, &gs.color, stop.index == edit.stop);
        }
    }
}
