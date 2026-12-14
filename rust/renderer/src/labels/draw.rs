//! `canvas/labels/draw.ts`: section titles, component labels and the names above frames.

use std::collections::BTreeSet;

use scene_graph::matrix::{invert, map_point};
use scene_graph::scene::Graph;
use scene_graph::scene::values::num;
use scene_graph::types::{Color, JsString, SceneNode};
use skia_safe::{Canvas, Color4f, PathBuilder, RRect};

use crate::SkiaState;
use crate::colors::resolve_fill_color;
use crate::labels::cache::LabelCache;
use crate::labels::layout::{
    LabelKind, LabelLayout, LabelTextMetrics, label_layout, label_viewport,
};
use crate::labels::paragraph::{build_label_paragraph, draw_label_paragraph};
use crate::labels::status::{
    SECTION_STATUS_ROOM, SECTION_TITLE_RADIUS, SectionTitleColors, StatusState, TITLE_STATUS_ROOM,
    draw_section_status, draw_status_dot, place_status_label, status_dot_center,
    status_dot_hit_rect,
};
use crate::labels::transform::{frame_label_placement, label_screen_matrix, label_transform};
/// `FRAME_TITLE_ALPHA` (`labels/style.ts:24`).
const FRAME_TITLE_ALPHA_DARK: f64 = 0.23;
const FRAME_TITLE_ALPHA_LIGHT: f64 = 0.5;

/// The inputs `drawLabelPass` reads from the editing UI (`RenderOverlays`).
pub struct LabelPassInputs<'a> {
    pub selected_ids: &'a BTreeSet<JsString>,
    pub hovered_node_id: Option<&'a JsString>,
    pub renaming_label_id: Option<&'a JsString>,
    pub rotation_preview: Option<crate::RotationPreview<'a>>,
}

pub fn color4f(color: &Color) -> Color4f {
    Color4f::new(
        color.r as f32,
        color.g as f32,
        color.b as f32,
        color.a as f32,
    )
}

pub fn color_value(color: &Color) -> serde_json::Value {
    serde_json::json!({"r": color.r, "g": color.g, "b": color.b, "a": color.a})
}

pub fn color_from_value(value: &serde_json::Value) -> Color {
    let read = |name: &str| {
        value
            .get(name)
            .and_then(serde_json::Value::as_f64)
            .unwrap_or(0.0)
    };
    Color {
        r: read("r"),
        g: read("g"),
        b: read("b"),
        a: read("a"),
    }
}

/// `compositeOver(foreground, background)` (`scene-graph/src/color.ts`).
pub fn composite_over(foreground: &Color, background: &Color) -> Color {
    let composited = sg_color::composite_over(
        color_value(foreground),
        color_value(background),
        serde_json::Value::Null,
    )
    .unwrap_or(serde_json::Value::Null);
    color_from_value(&composited)
}

/// `canvasLabelForeground(background, canvasBackground)` (`labels/color.ts:5`).
pub fn canvas_label_foreground(background: &Color, canvas_background: Option<&Color>) -> Color {
    let value = canvas_pure::labels::canvas_label_foreground_value(
        color_value(background),
        canvas_background.map(color_value),
    )
    .unwrap_or(serde_json::Value::Null);
    color_from_value(&value)
}

/// `sectionLabelColors(r, graph, node)` (`labels/style.ts:14`).
fn section_label_colors(
    state: &SkiaState,
    graph: &Graph,
    node: &SceneNode,
) -> (Color, Color4f, Color4f, Color4f) {
    let fills = node.fills.value().map_or(&[][..], Vec::as_slice);
    let background = match fills.first() {
        Some(fill) if fill.visible => resolve_fill_color(fill, 0, node, graph),
        _ => Color {
            r: 0.37,
            g: 0.37,
            b: 0.37,
            a: 1.0,
        },
    };
    let foreground = canvas_label_foreground(&background, Some(&state.page_color));
    (
        background,
        Color4f::new(
            foreground.r as f32,
            foreground.g as f32,
            foreground.b as f32,
            0.22,
        ),
        Color4f::new(
            foreground.r as f32,
            foreground.g as f32,
            foreground.b as f32,
            0.08,
        ),
        color4f(&foreground),
    )
}

/// `sectionContains(geometry, section, point)` (`labels/style.ts:47`).
fn section_contains(graph: &Graph, section: &SceneNode, point: (f64, f64)) -> bool {
    let world = crate::scene::world_matrix(graph, section, None);
    let Some(inverse) = invert(&world) else {
        return false;
    };
    let (x, y) = map_point(&inverse, point.0, point.1);
    x >= 0.0 && y >= 0.0 && x <= num(&section.width) && y <= num(&section.height)
}

/// `frameTitlePoint` (`labels/style.ts:31`): the point a frame's name is drawn over, in world.
fn frame_title_point(
    layout: &LabelLayout,
    placement: &crate::labels::transform::FrameLabelPlacement,
    zoom: f64,
) -> (f64, f64) {
    let angle = (placement.rotation * std::f64::consts::PI) / 180.0;
    let inside_x = layout.text.0 / zoom + 1.0 / zoom;
    let inside_y = (layout.text.1 + layout.font_size / 2.0) / zoom;
    (
        placement.x + inside_x * angle.cos() - inside_y * angle.sin(),
        placement.y + inside_x * angle.sin() + inside_y * angle.cos(),
    )
}

/// `frameTitleBackground` (`labels/style.ts:61`): the page, under the sections around the frame
/// whose own box the name falls inside.
fn frame_title_background(
    state: &SkiaState,
    graph: &Graph,
    node: &SceneNode,
    layout: &LabelLayout,
    preview: Option<crate::RotationPreview<'_>>,
) -> Color {
    let placement = frame_label_placement(graph, node, preview, (0.0, 0.0));
    let point = frame_title_point(layout, &placement, state.zoom);
    let mut sections: Vec<&SceneNode> = Vec::new();
    let mut ancestor = node
        .parent_id
        .value()
        .and_then(Option::as_ref)
        .and_then(|id| graph.node(id));
    let mut steps = 0;
    while let Some(current) = ancestor {
        if current.type_.value().map(|kind| kind.as_str()) == Some("SECTION")
            && section_contains(graph, current, point)
        {
            sections.insert(0, current);
        }
        ancestor = current
            .parent_id
            .value()
            .and_then(Option::as_ref)
            .and_then(|id| graph.node(id));
        steps += 1;
        if steps > graph.nodes().count() {
            break;
        }
    }
    let mut background = state.page_color.clone();
    for section in sections {
        let fills = section.fills.value().map_or(&[][..], Vec::as_slice);
        for (index, fill) in fills.iter().enumerate() {
            if fill.visible {
                background = composite_over(
                    &resolve_fill_color(fill, index, section, graph),
                    &background,
                );
            }
        }
    }
    background
}

/// `frameTitleColor` (`labels/style.ts:92`).
fn frame_title_color(
    state: &SkiaState,
    graph: &Graph,
    node: &SceneNode,
    layout: &LabelLayout,
    highlighted: bool,
    preview: Option<crate::RotationPreview<'_>>,
) -> Color4f {
    if highlighted {
        return state.sel_color(1.0);
    }
    let background = frame_title_background(state, graph, node, layout, preview);
    let foreground = canvas_label_foreground(&background, None);
    let alpha = if foreground.r < 0.5 {
        FRAME_TITLE_ALPHA_DARK
    } else {
        FRAME_TITLE_ALPHA_LIGHT
    };
    Color4f::new(
        foreground.r as f32,
        foreground.g as f32,
        foreground.b as f32,
        alpha as f32,
    )
}

fn set_fill_color(state: &mut SkiaState, color: Color4f) {
    state.paints.aux_fill.set_color4f(color, None);
}

/// `drawSectionTitles(r, canvas, graph, overlays)` (`labels/draw.ts:24`).
pub fn draw_section_titles(
    state: &mut SkiaState,
    canvas: &Canvas,
    graph: &Graph,
    cache: &LabelCache,
    inputs: &LabelPassInputs<'_>,
) {
    let Some(host) = state.font_host.clone() else {
        return;
    };
    let sections = cache.sections(
        graph,
        label_viewport(state.world_viewport, state.zoom),
        inputs.rotation_preview,
    );
    for label in sections {
        if inputs.renaming_label_id == label.node.id.value() {
            continue;
        }
        draw_section_title(
            state,
            canvas,
            graph,
            cache,
            &host,
            label.node,
            label.nested,
            inputs,
        );
    }
}

#[expect(
    clippy::too_many_arguments,
    reason = "the TS drawSectionTitle takes the same inputs"
)]
fn draw_section_title(
    state: &mut SkiaState,
    canvas: &Canvas,
    graph: &Graph,
    _cache: &LabelCache,
    host: &core_font_host::FontHost,
    node: &SceneNode,
    nested: bool,
    inputs: &LabelPassInputs<'_>,
) {
    let status = graph
        .shown_status_state(node)
        .as_ref()
        .and_then(StatusState::from_js_value);
    // A title leaves room for its status, so zooming out cuts the title short, not the status.
    let title_width = num(&node.width) * state.zoom
        - if status.is_some() {
            SECTION_STATUS_ROOM
        } else {
            0.0
        };
    let Some(initial_layout) = label_layout(LabelKind::Section, title_width, nested, None) else {
        return;
    };
    let (background, border, hover, foreground) = section_label_colors(state, graph, node);
    let Ok(text) = build_label_paragraph(
        host.faces(),
        node.name.value().map_or(&[][..], |name| name.0.as_slice()),
        initial_layout.font_size,
        initial_layout.max_text_width,
        foreground,
        initial_layout.font_weight,
    ) else {
        return;
    };
    let metrics = LabelTextMetrics {
        width: text.width,
        height: text.height,
    };
    let Some(layout) = label_layout(LabelKind::Section, title_width, nested, Some(metrics)) else {
        return;
    };
    let matrix = label_screen_matrix(
        &label_transform(graph, node, inputs.rotation_preview, (0.0, 0.0)),
        state.pan_x,
        state.pan_y,
        state.zoom,
    );
    canvas.save();
    canvas.concat(&crate::sk_matrix(&matrix));
    set_fill_color(state, color4f(&background));
    let bounds = RRect::new_rect_xy(
        layout.bounds,
        SECTION_TITLE_RADIUS as f32,
        SECTION_TITLE_RADIUS as f32,
    );
    canvas.draw_rrect(bounds, &state.paints.aux_fill);
    if inputs.hovered_node_id == node.id.value() {
        set_fill_color(state, hover);
        canvas.draw_rrect(bounds, &state.paints.aux_fill);
    }
    set_aux_stroke(state, border, 1.0);
    canvas.draw_rrect(bounds, &state.paints.aux_stroke);
    set_fill_color(state, foreground);
    draw_label_paragraph(&text.paragraph, canvas, layout.text.0, layout.text.1);
    if let Some(status) = status
        && let Some(node_id) = node.id.value().cloned()
    {
        let colors = SectionTitleColors {
            background,
            foreground,
            border,
        };
        draw_section_status(
            state,
            canvas,
            host,
            &status,
            layout.bounds,
            &colors,
            num(&node.width) * state.zoom,
            &node_id,
            &matrix,
        );
    }
    canvas.restore();
}

fn set_aux_stroke(state: &mut SkiaState, color: Color4f, width: f64) {
    state.paints.aux_stroke.set_color4f(color, None);
    state.paints.aux_stroke.set_stroke_width(width as f32);
    state.paints.aux_stroke.set_path_effect(None);
}

/// `drawComponentLabels(r, canvas, graph, overlays)` (`labels/draw.ts:128`).
pub fn draw_component_labels(
    state: &mut SkiaState,
    canvas: &Canvas,
    graph: &Graph,
    cache: &LabelCache,
    inputs: &LabelPassInputs<'_>,
) {
    let Some(host) = state.font_host.clone() else {
        return;
    };
    let components = cache.components(
        graph,
        label_viewport(state.world_viewport, state.zoom),
        inputs.rotation_preview,
    );
    let comp_color = state.comp_color(1.0);
    for label in components {
        let node = label.node;
        let transform = label_transform(graph, node, inputs.rotation_preview, (0.0, 0.0));
        let status = graph
            .shown_status_state(node)
            .as_ref()
            .and_then(StatusState::from_js_value);
        let room = if status.is_some() {
            TITLE_STATUS_ROOM
        } else {
            0.0
        };
        let Some(layout) = label_layout(
            LabelKind::Component,
            num(&node.width) * state.zoom - room,
            false,
            None,
        ) else {
            continue;
        };
        let Some(icon) = layout.icon else {
            continue;
        };
        let matrix = label_screen_matrix(&transform, state.pan_x, state.pan_y, state.zoom);
        canvas.save();
        canvas.concat(&crate::sk_matrix(&matrix));
        state.paints.aux_fill.set_color4f(comp_color, None);
        let icon_size = f64::from(icon.width());
        let icon_cx = f64::from(icon.left()) + icon_size / 2.0;
        let icon_cy = f64::from(icon.top()) + icon_size / 2.0;
        let icon_r = icon_size / 2.0;
        let mut path = PathBuilder::new();
        if node.type_.value().map(|kind| kind.as_str()) == Some("COMPONENT_SET") {
            let s = icon_r * 0.45;
            let gap = icon_r * 0.2;
            for (dx, dy) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                let cx = icon_cx + dx * (s + gap);
                let cy = icon_cy + dy * (s + gap);
                path.move_to((cx as f32, (cy - s) as f32));
                path.line_to(((cx + s) as f32, cy as f32));
                path.line_to((cx as f32, (cy + s) as f32));
                path.line_to(((cx - s) as f32, cy as f32));
                path.close();
            }
        } else {
            path.move_to((icon_cx as f32, (icon_cy - icon_r) as f32));
            path.line_to(((icon_cx + icon_r) as f32, icon_cy as f32));
            path.line_to((icon_cx as f32, (icon_cy + icon_r) as f32));
            path.line_to(((icon_cx - icon_r) as f32, icon_cy as f32));
            path.close();
        }
        let path = path.detach();
        canvas.draw_path(&path, &state.paints.aux_fill);
        if inputs.renaming_label_id != node.id.value()
            && let Ok(text) = build_label_paragraph(
                host.faces(),
                node.name.value().map_or(&[][..], |name| name.0.as_slice()),
                layout.font_size,
                layout.max_text_width,
                comp_color,
                layout.font_weight,
            )
        {
            draw_label_paragraph(&text.paragraph, canvas, layout.text.0, layout.text.1);
            draw_title_status(
                state,
                canvas,
                graph,
                node,
                &layout,
                text.width,
                num(&node.width) * state.zoom,
                &matrix,
            );
        }
        canvas.restore();
    }
}

/// `drawFrameTitles(r, canvas, graph, selectedIds, overlays)` (`labels/draw.ts:224`).
pub fn draw_frame_titles(
    state: &mut SkiaState,
    canvas: &Canvas,
    graph: &Graph,
    cache: &LabelCache,
    inputs: &LabelPassInputs<'_>,
) {
    let Some(host) = state.font_host.clone() else {
        return;
    };
    let frames = cache.frames(
        graph,
        label_viewport(state.world_viewport, state.zoom),
        inputs.rotation_preview,
    );
    for label in frames {
        let node = label.node;
        if inputs.renaming_label_id == node.id.value() {
            continue;
        }
        let placement = frame_label_placement(graph, node, inputs.rotation_preview, (0.0, 0.0));
        let status = graph
            .shown_status_state(node)
            .as_ref()
            .and_then(StatusState::from_js_value);
        let room = if status.is_some() {
            TITLE_STATUS_ROOM
        } else {
            0.0
        };
        let Some(layout) = label_layout(
            LabelKind::Frame,
            placement.width * state.zoom - room,
            false,
            None,
        ) else {
            continue;
        };
        let highlighted = node
            .id
            .value()
            .is_some_and(|id| inputs.selected_ids.contains(id))
            || inputs.hovered_node_id == node.id.value();
        let color = frame_title_color(
            state,
            graph,
            node,
            &layout,
            highlighted,
            inputs.rotation_preview,
        );
        let matrix = label_screen_matrix(
            &crate::labels::transform::LabelTransform {
                x: placement.x,
                y: placement.y,
                rotation: placement.rotation,
            },
            state.pan_x,
            state.pan_y,
            state.zoom,
        );
        canvas.save();
        canvas.concat(&crate::sk_matrix(&matrix));
        if let Ok(text) = build_label_paragraph(
            host.faces(),
            node.name.value().map_or(&[][..], |name| name.0.as_slice()),
            layout.font_size,
            layout.max_text_width,
            color,
            layout.font_weight,
        ) {
            draw_label_paragraph(&text.paragraph, canvas, layout.text.0, layout.text.1);
            draw_title_status(
                state,
                canvas,
                graph,
                node,
                &layout,
                text.width,
                placement.width * state.zoom,
                &matrix,
            );
        }
        canvas.restore();
    }
}

/// `drawTitleStatus(r, canvas, graph, node, layout, textWidth, screenWidth, matrix)`
/// (`draw.ts:109`): a frame's or component's status dot after its name, recorded for hit testing.
#[expect(
    clippy::too_many_arguments,
    reason = "the TS drawTitleStatus takes the same inputs"
)]
fn draw_title_status(
    state: &mut SkiaState,
    canvas: &Canvas,
    graph: &Graph,
    node: &SceneNode,
    layout: &LabelLayout,
    text_width: f64,
    screen_width: f64,
    matrix: &[f64; 9],
) {
    let Some(status) = graph
        .shown_status_state(node)
        .as_ref()
        .and_then(StatusState::from_js_value)
    else {
        return;
    };
    let Some(center) = status_dot_center(
        layout.text.0,
        layout.text.1,
        text_width,
        layout.font_size,
        screen_width,
    ) else {
        return;
    };
    draw_status_dot(state, canvas, &status, center);
    if let Some(node_id) = node.id.value().cloned() {
        place_status_label(state, &node_id, matrix, status_dot_hit_rect(center));
    }
}

/// `drawLabelPass` (`renderer/overlay-pass.ts:34`): sections under components under frames.
pub fn draw_label_pass(
    state: &mut SkiaState,
    canvas: &Canvas,
    graph: &Graph,
    cache: &LabelCache,
    inputs: &LabelPassInputs<'_>,
) {
    draw_frame_titles(state, canvas, graph, cache, inputs);
    draw_section_titles(state, canvas, graph, cache, inputs);
    draw_component_labels(state, canvas, graph, cache, inputs);
}
