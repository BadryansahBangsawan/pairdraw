//! `packages/vue/src/canvas/guides/input.ts`'s pure decisions plus the guide geometry of
//! `packages/core/src/canvas/guides/{geometry,hit-test,redlines}.ts`.

use canvas_pure::guides::{GuideScreenSegment, distance_to_guide_segment};
use scene_graph::matrix::map_point;
use scene_graph::scene::Graph;
use scene_graph::scene::coordinate::{js_max, js_min};
use scene_graph::types::{CanvasGuide, CanvasGuideAxis, JsString, SceneNode};

use crate::world::{f64_field, kind_of, visible};

pub const RULER_SIZE: f64 = 20.0;

pub struct GuideViewport {
    pub pan_x: f64,
    pub pan_y: f64,
    pub zoom: f64,
    pub width: f64,
    pub height: f64,
}

fn axis_name(axis: CanvasGuideAxis) -> &'static str {
    match axis {
        CanvasGuideAxis::X => "x",
        CanvasGuideAxis::Y => "y",
    }
}

fn id_of(node: &SceneNode) -> String {
    node.id
        .value()
        .map(|id| String::from_utf16_lossy(&id.0))
        .unwrap_or_default()
}

/// `getGuideScreenSegment(graph, owner, guide, viewport)`.
pub fn get_guide_screen_segment(
    graph: &Graph,
    owner: &SceneNode,
    axis: CanvasGuideAxis,
    position: f64,
    viewport: &GuideViewport,
) -> GuideScreenSegment {
    if kind_of(owner) == "CANVAS" {
        return match axis {
            CanvasGuideAxis::X => {
                let x = position * viewport.zoom + viewport.pan_x;
                GuideScreenSegment {
                    x1: x,
                    y1: 0.0,
                    x2: x,
                    y2: viewport.height,
                }
            }
            CanvasGuideAxis::Y => {
                let y = position * viewport.zoom + viewport.pan_y;
                GuideScreenSegment {
                    x1: 0.0,
                    y1: y,
                    x2: viewport.width,
                    y2: y,
                }
            }
        };
    }
    let matrix = graph.world_matrix_of(owner);
    let width = f64_field(&owner.width);
    let height = f64_field(&owner.height);
    let (start, end) = match axis {
        CanvasGuideAxis::X => (
            map_point(&matrix, position, 0.0),
            map_point(&matrix, position, height),
        ),
        CanvasGuideAxis::Y => (
            map_point(&matrix, 0.0, position),
            map_point(&matrix, width, position),
        ),
    };
    GuideScreenSegment {
        x1: start.0 * viewport.zoom + viewport.pan_x,
        y1: start.1 * viewport.zoom + viewport.pan_y,
        x2: end.0 * viewport.zoom + viewport.pan_x,
        y2: end.1 * viewport.zoom + viewport.pan_y,
    }
}

pub struct GuideHit {
    pub owner_id: String,
    pub guide_id: String,
    pub axis: CanvasGuideAxis,
    pub position: f64,
    pub distance: f64,
}

/// `hitTestGuides(graph, pageId, viewport, x, y, tolerance = 5)`.
pub fn hit_test_guides(
    graph: &Graph,
    page_id: &str,
    viewport: &GuideViewport,
    x: f64,
    y: f64,
    tolerance: f64,
) -> Option<GuideHit> {
    let page = JsString::from(page_id);
    graph.node(&page)?;
    let mut closest: Option<GuideHit> = None;
    for owner in graph.nodes() {
        let guides: &[CanvasGuide] = match owner.guides.value() {
            Some(guides) if !guides.is_empty() => guides.as_slice(),
            _ => continue,
        };
        if graph.page_of(&id_js(owner)) != Some(page.clone()) {
            continue;
        }
        for guide in guides {
            let segment =
                get_guide_screen_segment(graph, owner, guide.axis, guide.position, viewport);
            let distance = distance_to_guide_segment(x, y, segment);
            if distance <= tolerance
                && closest
                    .as_ref()
                    .is_none_or(|closest| distance < closest.distance)
            {
                closest = Some(GuideHit {
                    owner_id: id_of(owner),
                    guide_id: String::from_utf16_lossy(&guide.id.0),
                    axis: guide.axis,
                    position: guide.position,
                    distance,
                });
            }
        }
    }
    closest
}

fn id_js(node: &SceneNode) -> JsString {
    node.id.value().cloned().unwrap_or_default()
}

fn axis_gap(
    axis: &str,
    position: f64,
    bounds: &scene_graph::scene::coordinate::Bounds,
) -> Option<(f64, f64, f64)> {
    let start = if axis == "x" { bounds.x } else { bounds.y };
    let end = start
        + if axis == "x" {
            bounds.width
        } else {
            bounds.height
        };
    if position < start {
        return Some((position, start, start - position));
    }
    if position > end {
        return Some((end, position, position - end));
    }
    None
}

#[derive(Clone, Debug)]
pub struct RedlineSegment {
    pub axis: &'static str,
    pub from: f64,
    pub to: f64,
    pub value: f64,
    pub cross: f64,
}

#[derive(Clone, Debug)]
pub struct GuideRedline {
    pub segment: RedlineSegment,
    pub target_id: String,
}

fn frame_redline(
    graph: &Graph,
    axis: &'static str,
    position: f64,
    frame: &SceneNode,
) -> Option<GuideRedline> {
    let bounds = graph.axis_aligned_world_bounds(frame);
    let (from, to, value) = axis_gap(axis, position, &bounds)?;
    let cross = if axis == "x" {
        bounds.y + bounds.height / 2.0
    } else {
        bounds.x + bounds.width / 2.0
    };
    Some(GuideRedline {
        segment: RedlineSegment {
            axis,
            from,
            to,
            value,
            cross,
        },
        target_id: id_of(frame),
    })
}

fn visits_redline(
    graph: &Graph,
    axis: &'static str,
    position: f64,
    frame_bounds: &scene_graph::scene::coordinate::Bounds,
    owner_id: &JsString,
    deep: bool,
    closest: &mut Option<GuideRedline>,
) {
    let Some(owner) = graph.node(owner_id) else {
        return;
    };
    let child_ids: Vec<JsString> = owner.child_ids.value().cloned().unwrap_or_default();
    for child_id in child_ids {
        let Some(child) = graph.node(&child_id) else {
            continue;
        };
        if !visible(child) {
            continue;
        }
        let bounds = graph.axis_aligned_world_bounds(child);
        if let Some((from, to, value)) = axis_gap(axis, position, &bounds) {
            let cross = if axis == "x" {
                js_max(
                    frame_bounds.y,
                    js_min(
                        frame_bounds.y + frame_bounds.height,
                        bounds.y + bounds.height / 2.0,
                    ),
                )
            } else {
                js_max(
                    frame_bounds.x,
                    js_min(
                        frame_bounds.x + frame_bounds.width,
                        bounds.x + bounds.width / 2.0,
                    ),
                )
            };
            let candidate = GuideRedline {
                segment: RedlineSegment {
                    axis,
                    from,
                    to,
                    value,
                    cross,
                },
                target_id: id_of(child),
            };
            if closest
                .as_ref()
                .is_none_or(|closest| candidate.segment.value < closest.segment.value)
            {
                *closest = Some(candidate);
            }
        }
        if deep {
            visits_redline(
                graph,
                axis,
                position,
                frame_bounds,
                &child_id,
                deep,
                closest,
            );
        }
    }
}

fn object_redline(
    graph: &Graph,
    axis: &'static str,
    position: f64,
    frame: &SceneNode,
    deep: bool,
) -> Option<GuideRedline> {
    let frame_bounds = graph.axis_aligned_world_bounds(frame);
    let mut closest = None;
    visits_redline(
        graph,
        axis,
        position,
        &frame_bounds,
        &id_js(frame),
        deep,
        &mut closest,
    );
    closest
}

/// `computeGuideRedline(graph, pageId, frameId, axis, position, deep)` (redlines.ts:71).
pub fn compute_guide_redline(
    graph: &Graph,
    page_id: &str,
    frame_id: &str,
    axis: &'static str,
    position: f64,
    deep: bool,
) -> Option<GuideRedline> {
    let frame = graph.node(&JsString::from(frame_id))?;
    let frame_page = frame
        .parent_id
        .value()
        .and_then(|p| p.as_ref())
        .map(|id| String::from_utf16_lossy(&id.0));
    if frame_page.as_deref() != Some(page_id) {
        return None;
    }
    let bounds = graph.axis_aligned_world_bounds(frame);
    let start = if axis == "x" { bounds.x } else { bounds.y };
    let end = start
        + if axis == "x" {
            bounds.width
        } else {
            bounds.height
        };
    if position >= start && position <= end {
        object_redline(graph, axis, position, frame, deep)
    } else {
        frame_redline(graph, axis, position, frame)
    }
}

/// `selectedTopLevelGuideFrameId(editor)` (guides/input.ts:18).
pub fn selected_top_level_guide_frame_id(
    graph: &Graph,
    selected_ids: &[String],
    current_page_id: &str,
) -> Option<String> {
    if selected_ids.len() != 1 {
        return None;
    }
    let node = graph.node(&JsString::from(selected_ids[0].as_str()))?;
    let parent = node
        .parent_id
        .value()
        .and_then(|p| p.as_ref())
        .map(|id| String::from_utf16_lossy(&id.0));
    if kind_of(node) == "FRAME" && parent.as_deref() == Some(current_page_id) {
        Some(id_of(node))
    } else {
        None
    }
}

/// `rulerAxis(sx, sy)` (guides/input.ts:70).
pub fn ruler_axis(sx: f64, sy: f64) -> Option<&'static str> {
    if sx < RULER_SIZE && sy < RULER_SIZE {
        return None;
    }
    if sy < RULER_SIZE {
        return Some("y");
    }
    if sx < RULER_SIZE {
        return Some("x");
    }
    None
}

pub fn guide_axis_name(axis: CanvasGuideAxis) -> &'static str {
    axis_name(axis)
}
