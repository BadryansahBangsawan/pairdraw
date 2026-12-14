//! `canvas/guides/draw.ts`: the canvas guides of every layer on the page, their hover and
//! selection colours, and the dashed preview of a guide being dragged.

use skia_safe::{Canvas, Color4f, PathEffect, Rect};

use scene_graph::matrix::map_point;
use scene_graph::scene::Graph;
use scene_graph::scene::values::num;
use scene_graph::types::{CanvasGuide, CanvasGuideAxis, SceneNode};

use crate::SkiaState;
use crate::overlays::state::{GuideOverlayState, GuideSelection};

const GUIDE_COLOR: (f64, f64, f64, f64) = (0.85, 0.29, 0.2, 0.78);
const HOVERED_GUIDE_COLOR: (f64, f64, f64, f64) = (0.96, 0.4, 0.26, 1.0);
const SELECTED_GUIDE_COLOR: (f64, f64, f64, f64) = (0.1, 0.45, 0.95, 1.0);
const GUIDE_DASH: [f64; 2] = [3.0, 4.0];

#[derive(Clone, Copy, PartialEq)]
enum GuideVisualState {
    Idle,
    Hovered,
    Selected,
}

fn guide_color(state: GuideVisualState) -> (f64, f64, f64, f64) {
    match state {
        GuideVisualState::Selected => SELECTED_GUIDE_COLOR,
        GuideVisualState::Hovered => HOVERED_GUIDE_COLOR,
        GuideVisualState::Idle => GUIDE_COLOR,
    }
}

fn guide_state(selected: bool, hovered: bool) -> GuideVisualState {
    if selected {
        GuideVisualState::Selected
    } else if hovered {
        GuideVisualState::Hovered
    } else {
        GuideVisualState::Idle
    }
}

fn axis_of(guide: &CanvasGuide) -> &'static str {
    match guide.axis {
        CanvasGuideAxis::X => "x",
        CanvasGuideAxis::Y => "y",
    }
}

/// `getGuideScreenSegment(graph, owner, guide, viewport)` (`guides/geometry.ts:22`).
fn guide_screen_segment(
    state: &SkiaState,
    graph: &Graph,
    owner: &SceneNode,
    axis: &str,
    position: f64,
) -> (f64, f64, f64, f64) {
    if owner.type_.value().map(|kind| kind.as_str()) == Some("CANVAS") {
        if axis == "x" {
            let x = position * state.zoom + state.pan_x;
            return (x, 0.0, x, state.viewport_height);
        }
        let y = position * state.zoom + state.pan_y;
        return (0.0, y, state.viewport_width, y);
    }
    let matrix = graph.world_matrix_of(owner);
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
        start_x * state.zoom + state.pan_x,
        start_y * state.zoom + state.pan_y,
        end_x * state.zoom + state.pan_x,
        end_y * state.zoom + state.pan_y,
    )
}

struct GuideDraw<'a> {
    axis: &'a str,
    position: f64,
    preview: bool,
    visual: GuideVisualState,
}

fn draw_guide(
    state: &mut SkiaState,
    canvas: &Canvas,
    graph: &Graph,
    owner: &SceneNode,
    guide: GuideDraw<'_>,
) {
    let GuideDraw {
        axis,
        position,
        preview,
        visual,
    } = guide;
    let color = guide_color(visual);
    state.paints.aux_stroke.set_color4f(
        Color4f::new(
            color.0 as f32,
            color.1 as f32,
            color.2 as f32,
            color.3 as f32,
        ),
        None,
    );
    let (x1, y1, x2, y2) = guide_screen_segment(state, graph, owner, axis, position);
    if owner.type_.value().map(|kind| kind.as_str()) == Some("CANVAS") {
        if axis == "x" {
            canvas.draw_rect(
                Rect::new(x1 as f32, y1 as f32, (x1 + 1.0) as f32, y2 as f32),
                &state.paints.aux_stroke,
            );
        } else {
            canvas.draw_rect(
                Rect::new(x1 as f32, y1 as f32, x2 as f32, (y1 + 1.0) as f32),
                &state.paints.aux_stroke,
            );
        }
    } else {
        canvas.draw_line(
            (x1 as f32, y1 as f32),
            (x2 as f32, y2 as f32),
            &state.paints.aux_stroke,
        );
    }
    if !preview || owner.type_.value().map(|kind| kind.as_str()) == Some("CANVAS") {
        return;
    }
    let dash = PathEffect::dash(&[GUIDE_DASH[0] as f32, GUIDE_DASH[1] as f32], 0.0);
    state.paints.aux_stroke.set_path_effect(dash);
    if axis == "x" {
        canvas.draw_line(
            (x1 as f32, 0.0),
            (x1 as f32, state.viewport_height as f32),
            &state.paints.aux_stroke,
        );
    } else {
        canvas.draw_line(
            (0.0, y1 as f32),
            (state.viewport_width as f32, y1 as f32),
            &state.paints.aux_stroke,
        );
    }
    state.paints.aux_stroke.set_path_effect(None);
}

fn same_selection(
    selection: Option<&GuideSelection>,
    owner: &SceneNode,
    guide: &CanvasGuide,
) -> bool {
    selection.is_some_and(|selection| {
        owner.id.value() == Some(&selection.owner_id) && guide.id == selection.guide_id
    })
}

/// `drawGuides(r, canvas, graph, guides)` (`guides/draw.ts:78`).
pub fn draw_guides(
    state: &mut SkiaState,
    canvas: &Canvas,
    graph: &Graph,
    page_id: &scene_graph::types::JsString,
    guides: Option<&GuideOverlayState>,
) {
    let Some(page) = graph.node(page_id) else {
        return;
    };
    let index = scene_graph::scene::guides::GuideOwners::scan(graph);
    let Ok(index) = index else {
        return;
    };
    let owners = index.on_page(graph, &page.id.value().cloned().unwrap_or_default());
    let preview = guides.and_then(|guides| guides.preview.as_ref());
    let hovered = guides.and_then(|guides| guides.hovered.as_ref());
    let selected = guides.and_then(|guides| guides.selected.as_ref());

    state.paints.aux_stroke.set_stroke_width(1.0);
    state.paints.aux_stroke.set_path_effect(None);
    for owner_id in owners {
        let Some(owner) = graph.node(&owner_id) else {
            continue;
        };
        let owner_guides = owner.guides.value().cloned().unwrap_or_default();
        for guide in &owner_guides {
            if preview.is_some_and(|preview| {
                owner.id.value() == Some(&preview.owner_id) && preview.axis == axis_of(guide)
            }) {
                // A preview replaces the guide it drags, when the same guide is dragged from a
                // source; the capture passes no source, so the preview draws beside it.
            }
            draw_guide(
                state,
                canvas,
                graph,
                owner,
                GuideDraw {
                    axis: axis_of(guide),
                    position: guide.position,
                    preview: false,
                    visual: guide_state(
                        same_selection(selected, owner, guide),
                        same_selection(hovered, owner, guide),
                    ),
                },
            );
        }
    }
    if let Some(preview) = preview
        && let Some(owner) = graph.node(&preview.owner_id)
    {
        draw_guide(
            state,
            canvas,
            graph,
            owner,
            GuideDraw {
                axis: &preview.axis,
                position: preview.position,
                preview: true,
                visual: GuideVisualState::Selected,
            },
        );
    }
}
