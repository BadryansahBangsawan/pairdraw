//! The pointer flow of vector edit mode (`packages/vue/src/shared/input/vector/*` and
//! `packages/vue/src/canvas/vector-input/*`) plus its keys (`src/app/shell/keyboard/node-edit.ts`).

use core_editor::canvas_input::Pointer;
use core_editor::{Editor, R};
use scene_graph::scene::Graph;
use scene_graph::types::{JsString, encode_node};
use serde_json::{Value, json};

use crate::drag_threshold::is_past_pointer_drag_threshold;
use crate::gesture::{Gesture, GestureDrag, KeyChord};
use crate::handles::{
    self, Rect, TransformZone, build_resize_cursor, build_rotation_cursor, transform_zone_at,
};
use crate::move_snap::{Guide, SnapPrefs, resolve_object_pixel_snap};
use crate::vector_edit::{
    EditState, NODE_HIT_THRESHOLD, Vector, edit_vertices_in_rect, handle_bend_handle_move,
    hit_test_edit_handle, hit_test_edit_region, hit_test_edit_segment, hit_test_edit_vertex,
    is_endpoint, update_node_edit_hover,
};
use crate::vector_engine::{
    self, JOIN_MERGE_DISTANCE, NodeEditState, Point, Rect as EngineRect, get_live_network,
};
use crate::world::visible;

const CUT_SVG: &str = include_str!("assets/cut.svg");

#[derive(Clone, Debug)]
pub struct Mods {
    pub shift: bool,
    pub alt: bool,
    pub meta: bool,
    pub ctrl: bool,
}

#[derive(Clone, Debug)]
pub enum ClickPart {
    Segment { index: usize, deselect: bool },
    Region { index: usize, deselect: bool },
}

#[derive(Clone, Debug)]
pub struct EditNodeDrag {
    pub start_x: f64,
    pub start_y: f64,
    pub orig_positions: Vec<(usize, (f64, f64))>,
    pub click: Option<ClickPart>,
    pub duplicate: bool,
}

#[derive(Clone, Debug)]
pub struct EditHandleDrag {
    pub segment_index: usize,
    pub tangent_field: &'static str,
    pub vertex_index: usize,
    pub start_x: f64,
    pub start_y: f64,
    pub initial_tangent: Option<(f64, f64)>,
}

#[derive(Clone, Debug)]
pub struct BendHandleDrag {
    pub vertex_index: usize,
    pub start_x: f64,
    pub start_y: f64,
    pub locked_mode: Option<String>,
    pub drag_samples: Vec<Vector>,
    pub target_segment_index: Option<f64>,
    pub target_tangent_field: Option<String>,
}

#[derive(Clone, Debug)]
pub struct BendSegmentDrag {
    pub segment_index: usize,
    pub t: f64,
    pub start_x: f64,
    pub start_y: f64,
    pub origin: Value,
}

#[derive(Clone, Debug)]
pub struct EditTransformDrag {
    pub zone: TransformZone,
    pub points: Vec<usize>,
    pub bounds_box: EngineRect,
    pub start_x: f64,
    pub start_y: f64,
    pub origin: Value,
}

#[derive(Clone, Debug)]
pub struct EditMarqueeDrag {
    pub start_x: f64,
    pub start_y: f64,
    pub base_selection: Vec<usize>,
    pub base_segments: Vec<usize>,
}

#[derive(Clone, Debug)]
pub enum VectorDrag {
    Node(EditNodeDrag),
    Handle(EditHandleDrag),
    BendHandle(BendHandleDrag),
    BendSegment(BendSegmentDrag),
    Transform(EditTransformDrag),
    Marquee(EditMarqueeDrag),
}

impl VectorDrag {
    pub fn kind(&self) -> &'static str {
        match self {
            VectorDrag::Node(_) => "edit-node",
            VectorDrag::Handle(_) => "edit-handle",
            VectorDrag::BendHandle(_) => "bend-handle",
            VectorDrag::BendSegment(_) => "bend-segment",
            VectorDrag::Transform(_) => "edit-transform",
            VectorDrag::Marquee(_) => "edit-marquee",
        }
    }
}

fn f_num(v: Option<&Value>) -> f64 {
    v.and_then(Value::as_f64).unwrap_or(0.0)
}

fn edit_state(es: &NodeEditState) -> EditState {
    EditState::from_json(Some(&vector_engine::search_json(es)))
}

fn rect_from_handles(r: &Rect) -> EngineRect {
    EngineRect {
        x: r.x,
        y: r.y,
        width: r.width,
        height: r.height,
    }
}

fn region_points(es: &NodeEditState, region: usize) -> Vec<usize> {
    let network =
        json!({ "vertices": es.vertices, "segments": es.segments, "regions": es.regions });
    core_vector::region_vertex_indices(network, json!(region))
        .ok()
        .and_then(|v| {
            v.as_array().map(|list| {
                list.iter()
                    .filter_map(Value::as_f64)
                    .map(|n| n as usize)
                    .collect()
            })
        })
        .unwrap_or_default()
}

/// `updateNodeEditHover`: updates the hovered handle info and region of the open session.
pub fn hover(gesture: &mut Gesture, editor: &Editor, cx: f64, cy: f64) -> bool {
    let Some(es) = gesture.node_edit.as_mut() else {
        return false;
    };
    let zoom = editor.view.place.zoom;
    let mut state = edit_state(es);
    let Ok(result) = update_node_edit_hover(Some(&mut state), cx, cy, zoom) else {
        return false;
    };
    if result.repaints > 0 {
        es.hovered_handle = result.hovered_handle_info.map(|(segment, field)| {
            let field = if field == "tangentEnd" {
                "tangentEnd"
            } else {
                "tangentStart"
            };
            (segment as usize, field.to_owned())
        });
        es.hovered_region = result.hovered_region.map(|n| n as usize);
    }
    result.result
}

fn edit_transform_zone_at(
    editor: &Editor,
    es: &NodeEditState,
    cx: f64,
    cy: f64,
    mod_held: bool,
) -> Option<(TransformZone, Vec<usize>, Rect, EditState)> {
    if mod_held {
        return None;
    }
    if es.cut_tool || editor.view.active_tool != "SELECT" {
        return None;
    }
    // `transformBoxPoints`: fewer than two selected vertices or segments has no box.
    if es.selected_vertices.len() + es.selected_segments.len() < 2 {
        return None;
    }
    let live = get_live_network(es);
    let points = core_vector::transform_box_points(
        live,
        json!(es.selected_vertices.iter().copied().collect::<Vec<_>>()),
        json!(es.selected_segments.iter().copied().collect::<Vec<_>>()),
    )
    .ok()
    .and_then(|v| {
        v.as_array().map(|list| {
            list.iter()
                .filter_map(Value::as_f64)
                .map(|n| n as usize)
                .collect::<Vec<_>>()
        })
    })?;
    let box_value = core_vector::vector_points_box(json!(es.vertices), json!(points)).ok()?;
    if box_value.is_null() {
        return None;
    }
    let box_rect = Rect {
        x: f_num(box_value.get("x")),
        y: f_num(box_value.get("y")),
        width: f_num(box_value.get("width")),
        height: f_num(box_value.get("height")),
    };
    let zone = transform_zone_at((cx, cy), box_rect, editor.view.place.zoom)?;
    if let TransformZone::Resize(handle) = &zone
        && !core_vector::scales_box(
            json!({"x":box_rect.x,"y":box_rect.y,"width":box_rect.width,"height":box_rect.height}),
            json!(handle),
        )
        .ok()
        .and_then(|v| v.as_bool())
        .unwrap_or(false)
    {
        return None;
    }
    let state = edit_state(es);
    if hit_test_edit_vertex(&state, cx, cy, editor.view.place.zoom).is_some() {
        return None;
    }
    if hit_test_edit_segment(&state, cx, cy, editor.view.place.zoom)
        .ok()
        .flatten()
        .is_some()
    {
        return None;
    }
    Some((zone, points, box_rect, state))
}

/// `editTransformCursor` / `nodeEditCursor`.
pub fn cursor(
    gesture: &Gesture,
    editor: &Editor,
    cx: f64,
    cy: f64,
    mod_held: bool,
) -> Option<String> {
    let es = gesture.node_edit.as_ref()?;
    if es.cut_tool {
        let uri = handles::encode_uri_component(CUT_SVG);
        return Some(format!(
            "url(\"data:image/svg+xml,{uri}\") 16 16, crosshair"
        ));
    }
    let (zone, _, _, _) = edit_transform_zone_at(editor, es, cx, cy, mod_held)?;
    match zone {
        TransformZone::Resize(handle) => {
            let angle = match handle {
                "nw" => 45.0,
                "n" => 90.0,
                "ne" => 135.0,
                "e" => 0.0,
                "se" => 225.0,
                "s" => 270.0,
                "sw" => 315.0,
                _ => 180.0,
            };
            Some(build_resize_cursor(angle))
        }
        TransformZone::Rotate(corner) => {
            let (dx, dy) = match corner {
                "nw" => (-1.0, -1.0),
                "ne" => (1.0, -1.0),
                "se" => (1.0, 1.0),
                _ => (-1.0, 1.0),
            };
            let angle = (f64::atan2(dy, dx) * 180.0 / std::f64::consts::PI) + 135.0;
            Some(build_rotation_cursor(angle))
        }
    }
}

fn start_points_drag(
    drag: &mut Option<GestureDrag>,
    es: &mut NodeEditState,
    pressed: &[usize],
    cx: f64,
    cy: f64,
    click: Option<ClickPart>,
    duplicate: bool,
) {
    let mut orig_positions: Vec<(usize, (f64, f64))> = Vec::new();
    let push = |index: usize, es: &NodeEditState, orig: &mut Vec<(usize, (f64, f64))>| {
        if orig.iter().any(|(i, _)| *i == index) {
            return;
        }
        if let Some(v) = es.vertices.get(index) {
            orig.push((index, (f_num(v.get("x")), f_num(v.get("y")))));
        }
    };
    let selected_segments: Vec<usize> = es.selected_segments.iter().copied().collect();
    let segment_ends: Vec<usize> = selected_segments
        .iter()
        .flat_map(|&si| {
            es.segments
                .get(si)
                .map(|seg| {
                    vec![
                        f_num(seg.get("start")) as usize,
                        f_num(seg.get("end")) as usize,
                    ]
                })
                .unwrap_or_default()
        })
        .collect();
    let selected_vertices: Vec<usize> = es.selected_vertices.iter().copied().collect();
    for index in selected_vertices
        .into_iter()
        .chain(segment_ends)
        .chain(pressed.iter().copied())
    {
        push(index, es, &mut orig_positions);
    }
    vector_engine::push_history(es);
    *drag = Some(GestureDrag::Vector(Box::new(VectorDrag::Node(
        EditNodeDrag {
            start_x: cx,
            start_y: cy,
            orig_positions,
            click,
            duplicate,
        },
    ))));
}

fn try_start_points_transform(
    drag: &mut Option<GestureDrag>,
    es: &mut NodeEditState,
    editor: &Editor,
    cx: f64,
    cy: f64,
    mods: &Mods,
) -> bool {
    if mods.meta || mods.ctrl {
        return false;
    }
    let Some((zone, points, box_rect, _)) = edit_transform_zone_at(editor, es, cx, cy, false)
    else {
        return false;
    };
    let origin = vector_engine::get_live_network(es);
    vector_engine::push_history(es);
    *drag = Some(GestureDrag::Vector(Box::new(VectorDrag::Transform(
        EditTransformDrag {
            zone,
            points,
            bounds_box: rect_from_handles(&box_rect),
            start_x: cx,
            start_y: cy,
            origin,
        },
    ))));
    true
}

fn try_start_segment_bend(
    drag: &mut Option<GestureDrag>,
    es: &mut NodeEditState,
    editor: &Editor,
    cx: f64,
    cy: f64,
) -> bool {
    let origin = vector_engine::get_live_network(es);
    let Ok(hit) = core_vector::nearest_point_on_network_ref(
        &json!(cx),
        &json!(cy),
        &origin,
        &json!(NODE_HIT_THRESHOLD / editor.view.place.zoom),
    ) else {
        return false;
    };
    if hit.is_null() {
        return false;
    }
    es.selected_handles.clear();
    es.selected_vertices.clear();
    es.selected_regions.clear();
    es.selected_segments.clear();
    es.selected_segments
        .insert(f_num(hit.get("segmentIndex")) as usize);
    vector_engine::push_history(es);
    *drag = Some(GestureDrag::Vector(Box::new(VectorDrag::BendSegment(
        BendSegmentDrag {
            segment_index: f_num(hit.get("segmentIndex")) as usize,
            t: f_num(hit.get("t")),
            start_x: cx,
            start_y: cy,
            origin,
        },
    ))));
    true
}

/// `handleNodeEditDown` for a SELECT press while a path is open.
pub fn press(gesture: &mut Gesture, editor: &mut Editor, cx: f64, cy: f64, mods: &Mods) -> R<bool> {
    if gesture.node_edit.is_none() {
        return Ok(false);
    }
    let zoom = editor.view.place.zoom;
    let Some(es) = gesture.node_edit.as_mut() else {
        return Ok(false);
    };
    if es.cut_tool {
        if vector_engine::cut_at(es, cx, cy, zoom) {
            editor.request_render();
        }
        return Ok(true);
    }
    let state = edit_state(es);
    let handle_hit = hit_test_edit_handle(&state, cx, cy, zoom).unwrap_or_default();
    if handle_hit.is_none()
        && try_start_points_transform(&mut gesture.drag, es, editor, cx, cy, mods)
    {
        return Ok(true);
    }
    let ri = if handle_hit.is_some() {
        None
    } else {
        hit_test_edit_region(&state, cx, cy, zoom).ok().flatten()
    };
    if !mods.shift && !(ri.is_some_and(|r| es.selected_regions.contains(&r))) {
        es.selected_regions.clear();
    }
    if let Some((segment_index, tangent_field, vertex_index)) = handle_hit {
        let id = core_vector::vector_handle_id(json!(segment_index), json!(tangent_field))
            .ok()
            .and_then(|v| v.as_f64())
            .unwrap_or(0.0) as usize;
        if mods.shift {
            if !es.selected_handles.shift_remove(&id) {
                es.selected_handles.insert(id);
            }
        } else {
            es.selected_vertices.clear();
            es.selected_segments.clear();
            es.selected_handles.clear();
            es.selected_handles.insert(id);
        }
        vector_engine::push_history(es);
        let initial_tangent = es.segments.get(segment_index).and_then(|seg| {
            seg.get(tangent_field)
                .map(|t| (f_num(t.get("x")), f_num(t.get("y"))))
        });
        gesture.drag = Some(GestureDrag::Vector(Box::new(VectorDrag::Handle(
            EditHandleDrag {
                segment_index,
                tangent_field,
                vertex_index,
                start_x: cx,
                start_y: cy,
                initial_tangent,
            },
        ))));
        return Ok(true);
    }
    if let Some(ri) = ri {
        let click = if es.selected_regions.contains(&ri) {
            Some(ClickPart::Region {
                index: ri,
                deselect: mods.shift,
            })
        } else {
            let points = region_points(es, ri);
            es.selected_handles.clear();
            if mods.shift {
                es.selected_regions.insert(ri);
                for p in &points {
                    es.selected_vertices.insert(*p);
                }
            } else {
                es.selected_regions.clear();
                es.selected_regions.insert(ri);
                es.selected_vertices.clear();
                for p in &points {
                    es.selected_vertices.insert(*p);
                }
                es.selected_segments.clear();
            }
            None
        };
        let points = region_points(es, ri);
        start_points_drag(&mut gesture.drag, es, &points, cx, cy, click, mods.alt);
        editor.request_render();
        return Ok(true);
    }
    if let Some(vi) = hit_test_edit_vertex(&state, cx, cy, zoom) {
        if !mods.shift {
            es.selected_handles.clear();
        }
        if mods.meta || mods.ctrl {
            vector_engine::select_vertex(es, vi, false);
            vector_engine::push_history(es);
            gesture.drag = Some(GestureDrag::Vector(Box::new(VectorDrag::BendHandle(
                BendHandleDrag {
                    vertex_index: vi,
                    start_x: f_num(es.vertices.get(vi).and_then(|v| v.get("x"))),
                    start_y: f_num(es.vertices.get(vi).and_then(|v| v.get("y"))),
                    locked_mode: None,
                    drag_samples: Vec::new(),
                    target_segment_index: None,
                    target_tangent_field: None,
                },
            ))));
            return Ok(true);
        }
        if !(es.selected_vertices.contains(&vi) && !mods.shift) {
            vector_engine::select_vertex(es, vi, mods.shift);
        }
        start_points_drag(&mut gesture.drag, es, &[vi], cx, cy, None, mods.alt);
        return Ok(true);
    }
    if let Ok(Some(si)) = hit_test_edit_segment(&state, cx, cy, zoom) {
        if (mods.meta || mods.ctrl) && try_start_segment_bend(&mut gesture.drag, es, editor, cx, cy)
        {
            return Ok(true);
        }
        let click = if es.selected_segments.contains(&si) {
            Some(ClickPart::Segment {
                index: si,
                deselect: mods.shift,
            })
        } else {
            es.selected_handles.clear();
            if !mods.shift {
                es.selected_vertices.clear();
            }
            if !mods.shift {
                es.selected_segments.clear();
            }
            es.selected_segments.insert(si);
            None
        };
        let ends: Vec<usize> = es
            .segments
            .get(si)
            .map(|seg| {
                vec![
                    f_num(seg.get("start")) as usize,
                    f_num(seg.get("end")) as usize,
                ]
            })
            .unwrap_or_default();
        start_points_drag(&mut gesture.drag, es, &ends, cx, cy, click, mods.alt);
        editor.request_render();
        return Ok(true);
    }
    gesture.drag = Some(GestureDrag::Vector(Box::new(VectorDrag::Marquee(
        EditMarqueeDrag {
            start_x: cx,
            start_y: cy,
            base_selection: if mods.shift {
                es.selected_vertices.iter().copied().collect()
            } else {
                Vec::new()
            },
            base_segments: if mods.shift {
                es.selected_segments.iter().copied().collect()
            } else {
                Vec::new()
            },
        },
    ))));
    Ok(true)
}

fn sibling_targets(
    g: &mut Graph,
    edited: &scene_graph::types::SceneNode,
    page: &JsString,
) -> Vec<scene_graph::types::SceneNode> {
    let parent = edited
        .parent_id
        .value()
        .and_then(|p| p.clone())
        .unwrap_or_else(|| page.clone());
    g.get_children(&parent)
        .iter()
        .filter_map(|id| g.node(id).cloned())
        .filter(|node| node.id.value() != edited.id.value() && visible(node))
        .map(|node| crate::move_snap::world_bounds_node(g, &node))
        .collect()
}

fn page_guides(g: &Graph, page_id: &JsString) -> Vec<Guide> {
    let mut explicit = Vec::new();
    if let Some(page) = g.node(page_id)
        && let Some(guides) = page.guides.value()
    {
        for guide in guides {
            let axis = match guide.axis.as_str() {
                "X" => "x",
                _ => "y",
            };
            explicit.push(Guide::line(axis, guide.position, -1_000_000.0, 1_000_000.0));
        }
    }
    explicit
}

#[expect(
    clippy::too_many_arguments,
    reason = "mirrors applyNodeEditSnap's TS inputs"
)]
fn apply_node_edit_snap(
    guides_out: &mut Vec<Guide>,
    snapping: SnapPrefs,
    half_pixel: bool,
    editor: &mut Editor,
    g: &mut Graph,
    es: &NodeEditState,
    drag: &EditNodeDrag,
    dx: f64,
    dy: f64,
) -> (f64, f64) {
    if drag.orig_positions.is_empty() {
        guides_out.clear();
        return (dx, dy);
    }
    let mut min_x = f64::INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut max_y = f64::NEG_INFINITY;
    for &(_, (x, y)) in &drag.orig_positions {
        let x = x + dx;
        let y = y + dy;
        min_x = min_x.min(x);
        min_y = min_y.min(y);
        max_x = max_x.max(x);
        max_y = max_y.max(y);
    }
    let Some(edited) = g.node(&es.node_id).cloned() else {
        guides_out.clear();
        return (dx, dy);
    };
    let page = editor.state.current_page_id.clone();
    let targets = sibling_targets(g, &edited, &page);
    let explicit = page_guides(g, &page);
    let moving: std::collections::BTreeSet<usize> =
        drag.orig_positions.iter().map(|(i, _)| *i).collect();
    let mut geometry = Vec::new();
    for (index, vertex) in es.vertices.iter().enumerate() {
        if moving.contains(&index) {
            continue;
        }
        let x = f_num(vertex.get("x"));
        let y = f_num(vertex.get("y"));
        geometry.push(Guide {
            axis: "x",
            position: x,
            from: y,
            to: y,
            marks: None,
            spacing: false,
        });
        geometry.push(Guide {
            axis: "y",
            position: y,
            from: x,
            to: x,
            marks: None,
            spacing: false,
        });
    }
    let bounds = scene_graph::scene::coordinate::Bounds {
        x: min_x,
        y: min_y,
        width: max_x - min_x,
        height: max_y - min_y,
    };
    let grid = crate::snap::snap_grid_step(1.0, half_pixel);
    let prefs = SnapPrefs {
        objects: snapping.objects,
        pixel_grid: snapping.pixel_grid,
        half_pixel: snapping.half_pixel,
    };
    let (cx, cy, guides) = resolve_object_pixel_snap(
        &[],
        &bounds,
        &targets,
        g,
        &geometry,
        &explicit,
        prefs,
        editor.view.place.zoom,
        grid,
        false,
    );
    *guides_out = guides;
    (dx + cx, dy + cy)
}

fn duplicate_dragged_points(
    es: &mut NodeEditState,
    editor: &Editor,
    drag: &mut EditNodeDrag,
    dx: f64,
    dy: f64,
) -> bool {
    if !drag.duplicate {
        return true;
    }
    let zoom = editor.view.place.zoom;
    if !is_past_pointer_drag_threshold(0.0, 0.0, dx * zoom, dy * zoom, 3.0) {
        return false;
    }
    drag.duplicate = false;
    let Some(copies) = vector_engine::duplicate_selection(es) else {
        return true;
    };
    let mut orig_positions = Vec::new();
    for &(index, position) in &drag.orig_positions {
        if let Some((_, copy)) = copies.iter().find(|(k, _)| *k == index) {
            orig_positions.push((*copy, position));
        }
    }
    drag.orig_positions = orig_positions;
    drag.click = None;
    true
}

/// `handleNodeEditMove`, `handleBendHandleMove`, `handleNodeEditTransformMove` and the marquee.
pub fn move_drag(
    gesture: &mut Gesture,
    editor: &mut Editor,
    g: &mut Graph,
    p: &Pointer,
    mods: &Mods,
) -> R<()> {
    let Some(GestureDrag::Vector(mut boxed)) = gesture.drag.take() else {
        return Ok(());
    };
    let result = move_vector_drag(gesture, editor, g, p, mods, boxed.as_mut());
    gesture.drag = Some(GestureDrag::Vector(boxed));
    result
}

fn move_vector_drag(
    gesture: &mut Gesture,
    editor: &mut Editor,
    g: &mut Graph,
    p: &Pointer,
    mods: &Mods,
    drag: &mut VectorDrag,
) -> R<()> {
    let zoom = editor.view.place.zoom;
    match drag {
        VectorDrag::Node(d) => {
            let unsnapped_dx = p.cx - d.start_x;
            let unsnapped_dy = p.cy - d.start_y;
            let Some(es) = gesture.node_edit.as_mut() else {
                return Ok(());
            };
            if !duplicate_dragged_points(es, editor, d, unsnapped_dx, unsnapped_dy) {
                return Ok(());
            }
            let snapped = if mods.ctrl {
                gesture.guide_guides.clear();
                (unsnapped_dx, unsnapped_dy)
            } else {
                let snapping = gesture.snapping;
                apply_node_edit_snap(
                    &mut gesture.guide_guides,
                    snapping,
                    snapping.half_pixel,
                    editor,
                    g,
                    es,
                    d,
                    unsnapped_dx,
                    unsnapped_dy,
                )
            };
            for &(idx, (orig_x, orig_y)) in &d.orig_positions {
                if let Some(v) = es.vertices.get_mut(idx).and_then(Value::as_object_mut) {
                    v.insert("x".to_owned(), json!(orig_x + snapped.0));
                    v.insert("y".to_owned(), json!(orig_y + snapped.1));
                }
            }
            editor.request_render();
        }
        VectorDrag::Handle(d) => {
            let Some(es) = gesture.node_edit.as_mut() else {
                return Ok(());
            };
            let Some(vertex) = es.vertices.get(d.vertex_index).cloned() else {
                return Ok(());
            };
            let vx = f_num(vertex.get("x"));
            let vy = f_num(vertex.get("y"));
            let mut new_tangent = Point {
                x: p.cx - vx,
                y: p.cy - vy,
            };
            let mode = vertex
                .get("handleMirroring")
                .and_then(Value::as_str)
                .unwrap_or("NONE");
            let can_lock = mods.shift && (mode == "ANGLE" || mode == "ANGLE_AND_LENGTH");
            if can_lock && let Some((ix, iy)) = d.initial_tangent {
                let len = ix.hypot(iy);
                if len > 1e-6 {
                    let dir = (ix / len, iy / len);
                    let projected = (new_tangent.x * dir.0 + new_tangent.y * dir.1).max(0.0);
                    new_tangent = Point {
                        x: dir.0 * projected,
                        y: dir.1 * projected,
                    };
                }
            }
            let opts = vector_engine::HandleOptions {
                break_mirroring: mods.alt,
                continuous: mods.meta || mods.ctrl,
                lock_direction: mods.shift,
            };
            vector_engine::set_handle(es, d.segment_index, d.tangent_field, new_tangent, &opts);
            editor.request_render();
        }
        VectorDrag::BendHandle(d) => {
            let Some(es) = gesture.node_edit.as_ref() else {
                return Ok(());
            };
            let state = edit_state(es);
            let Ok(result) = handle_bend_handle_move(
                &state,
                d.vertex_index as f64,
                d.start_x,
                d.start_y,
                d.locked_mode.clone(),
                d.drag_samples.clone(),
                d.target_segment_index,
                d.target_tangent_field.clone(),
                p.cx,
                p.cy,
                mods.alt,
            ) else {
                return Ok(());
            };
            d.locked_mode = result.locked_mode;
            d.drag_samples = result.drag_samples;
            d.target_segment_index = result.target_segment_index;
            d.target_tangent_field = result.target_tangent_field;
            if let Some(call) = result.calls.first().and_then(Value::as_array) {
                let independent = call.get(4).and_then(Value::as_bool).unwrap_or(false);
                let segment_index = call.get(5).and_then(Value::as_f64).unwrap_or(0.0) as usize;
                let field = call
                    .get(6)
                    .and_then(Value::as_str)
                    .unwrap_or("tangentStart");
                let dx = call.get(2).and_then(Value::as_f64).unwrap_or(0.0);
                let dy = call.get(3).and_then(Value::as_f64).unwrap_or(0.0);
                if let Some(es) = gesture.node_edit.as_mut() {
                    vector_engine::bend_handle(
                        es,
                        d.vertex_index,
                        dx,
                        dy,
                        independent,
                        Some(segment_index),
                        Some(field),
                    );
                    editor.request_render();
                }
            }
        }
        VectorDrag::BendSegment(d) => {
            let Some(es) = gesture.node_edit.as_mut() else {
                return Ok(());
            };
            vector_engine::bend_segment(
                es,
                &d.origin,
                d.segment_index,
                d.t,
                (p.cx - d.start_x, p.cy - d.start_y),
                mods.alt,
            );
            editor.request_render();
        }
        VectorDrag::Transform(d) => {
            let Some(es) = gesture.node_edit.as_mut() else {
                return Ok(());
            };
            let offset = (p.cx - d.start_x, p.cy - d.start_y);
            match d.zone {
                TransformZone::Rotate(_) => vector_engine::rotate_points(
                    es,
                    &d.origin,
                    &d.points,
                    &d.bounds_box,
                    (d.start_x, d.start_y),
                    (p.cx, p.cy),
                    mods.shift,
                ),
                TransformZone::Resize(handle) => vector_engine::scale_points(
                    es,
                    &d.origin,
                    &d.points,
                    &d.bounds_box,
                    handle,
                    offset,
                    mods.shift,
                    mods.alt,
                ),
            }
            editor.request_render();
        }
        VectorDrag::Marquee(d) => {
            let Some(es) = gesture.node_edit.as_mut() else {
                return Ok(());
            };
            let marquee = EngineRect {
                x: d.start_x.min(p.cx),
                y: d.start_y.min(p.cy),
                width: (p.cx - d.start_x).abs(),
                height: (p.cy - d.start_y).abs(),
            };
            let state = edit_state(es);
            let enclosed: Vec<usize> =
                edit_vertices_in_rect(&state, marquee.x, marquee.y, marquee.width, marquee.height);
            let mut selected_set: indexmap::IndexSet<usize> =
                d.base_selection.iter().copied().collect();
            selected_set.extend(enclosed.iter().copied());
            let selected: Vec<usize> = selected_set.into_iter().collect();
            let enclosed_segments: Vec<usize> = es
                .segments
                .iter()
                .enumerate()
                .filter(|(_, seg)| {
                    let s = f_num(seg.get("start")) as usize;
                    let e = f_num(seg.get("end")) as usize;
                    enclosed.contains(&s) && enclosed.contains(&e)
                })
                .map(|(i, _)| i)
                .collect();
            let mut segments_set: indexmap::IndexSet<usize> =
                d.base_segments.iter().copied().collect();
            segments_set.extend(enclosed_segments);
            let segments: Vec<usize> = segments_set.into_iter().collect();
            es.selected_vertices = selected.into_iter().collect();
            es.selected_segments = segments.into_iter().collect();
            es.selected_handles.clear();
            editor.set_marquee(Some([marquee.x, marquee.y, marquee.width, marquee.height]));
            editor.request_render();
        }
    }
    let _ = zoom;
    Ok(())
}

fn finish_part_click(es: &mut NodeEditState, click: &ClickPart) {
    match click {
        ClickPart::Segment { index, deselect } => {
            if *deselect {
                es.selected_segments.shift_remove(index);
            } else {
                es.selected_vertices.clear();
                es.selected_segments.clear();
                es.selected_segments.insert(*index);
            }
        }
        ClickPart::Region { index, deselect } => {
            if !*deselect {
                es.selected_regions.clear();
                es.selected_regions.insert(*index);
                es.selected_vertices.clear();
                for point in region_points(es, *index) {
                    es.selected_vertices.insert(point);
                }
                es.selected_segments.clear();
                return;
            }
            let rest: Vec<usize> = es
                .selected_regions
                .iter()
                .copied()
                .filter(|r| r != index)
                .collect();
            let mut kept = std::collections::BTreeSet::new();
            for r in &rest {
                for point in region_points(es, *r) {
                    kept.insert(point);
                }
            }
            let dropped: std::collections::BTreeSet<usize> = region_points(es, *index)
                .into_iter()
                .filter(|p| !kept.contains(p))
                .collect();
            es.selected_regions = rest.into_iter().collect();
            es.selected_vertices.retain(|p| !dropped.contains(p));
        }
    }
}

fn finish_node_edit_marquee(gesture: &mut Gesture, editor: &mut Editor, g: &mut Graph) {
    let marquee = editor.view.marquee;
    let zoom = editor.view.place.zoom;
    editor.set_marquee(None);
    let dragged = marquee
        .is_some_and(|m| is_past_pointer_drag_threshold(0.0, 0.0, m[2] * zoom, m[3] * zoom, 3.0));
    if !dragged {
        let Some(mut es) = gesture.node_edit.take() else {
            return;
        };
        let _ = vector_engine::exit_node_edit(editor, g, &mut es, true);
    }
}

fn join_dropped_endpoint(
    gesture: &mut Gesture,
    zoom: f64,
    orig: &[(usize, (f64, f64))],
    edited: bool,
) {
    if !edited || orig.len() != 1 {
        return;
    }
    let (dragged_index, _) = orig[0];
    let Some(es) = gesture.node_edit.as_mut() else {
        return;
    };
    if !es.segments.iter().any(|seg| {
        let start = f_num(seg.get("start")) as usize;
        let end = f_num(seg.get("end")) as usize;
        (start == dragged_index || end == dragged_index)
            && es
                .segments
                .iter()
                .filter(|s| {
                    f_num(s.get("start")) as usize == dragged_index
                        || f_num(s.get("end")) as usize == dragged_index
                })
                .count()
                == 1
    }) {
        return;
    }
    let Some(vertex) = es.vertices.get(dragged_index).cloned() else {
        return;
    };
    let vx = f_num(vertex.get("x"));
    let vy = f_num(vertex.get("y"));
    let threshold = NODE_HIT_THRESHOLD / zoom;
    let mut target = None;
    for index in 0..es.vertices.len() {
        if index == dragged_index {
            continue;
        }
        let segment_count = es
            .segments
            .iter()
            .filter(|s| {
                f_num(s.get("start")) as usize == index || f_num(s.get("end")) as usize == index
            })
            .count();
        if segment_count != 1 {
            continue;
        }
        let other = &es.vertices[index];
        if (vx - f_num(other.get("x"))).hypot(vy - f_num(other.get("y"))) < threshold {
            target = Some(index);
            break;
        }
    }
    if let Some(target) = target {
        vector_engine::connect_endpoints(es, dragged_index, target);
    }
}

/// `handleNodeEditPointerUp`: returns true when a vector drag was released.
pub fn release(gesture: &mut Gesture, editor: &mut Editor, g: &mut Graph) -> R<bool> {
    let Some(drag) = gesture.drag.take() else {
        return Ok(false);
    };
    let GestureDrag::Vector(drag) = drag else {
        gesture.drag = Some(drag);
        return Ok(false);
    };
    let mut drag = *drag;
    match drag {
        VectorDrag::Node(ref mut d) => {
            gesture.guide_guides.clear();
            if let Some(click) = &d.click
                && let Some(es) = gesture.node_edit.as_mut()
            {
                let moved = d.orig_positions.iter().any(|&(index, (ox, oy))| {
                    es.vertices
                        .get(index)
                        .is_some_and(|v| f_num(v.get("x")) != ox || f_num(v.get("y")) != oy)
                });
                if !moved {
                    finish_part_click(es, click);
                    editor.request_render();
                }
            }
            let zoom = editor.view.place.zoom;
            let orig = d.orig_positions.clone();
            join_dropped_endpoint(gesture, zoom, &orig, true);
            if let Some(es) = gesture.node_edit.as_mut() {
                vector_engine::commit_node_edit_changes(editor, g, es)?;
            }
        }
        VectorDrag::Handle(_) => {
            gesture.guide_guides.clear();
            if let Some(es) = gesture.node_edit.as_mut() {
                vector_engine::commit_node_edit_changes(editor, g, es)?;
            }
        }
        VectorDrag::BendHandle(ref d) => {
            gesture.guide_guides.clear();
            if d.locked_mode.is_none()
                && let Some(es) = gesture.node_edit.as_mut()
            {
                vector_engine::zero_vertex_handles(es, d.vertex_index);
            }
            if let Some(es) = gesture.node_edit.as_mut() {
                vector_engine::commit_node_edit_changes(editor, g, es)?;
            }
        }
        VectorDrag::BendSegment(_) | VectorDrag::Transform(_) => {
            if let Some(es) = gesture.node_edit.as_mut() {
                es.transform_box = None;
                vector_engine::commit_node_edit_changes(editor, g, es)?;
            }
        }
        VectorDrag::Marquee(_) => {
            finish_node_edit_marquee(gesture, editor, g);
        }
    }
    if let VectorDrag::Node(ref d) = drag {
        let _ = d;
    }
    Ok(true)
}

/// `cancelNodeEditDrag`: a cancelled drag puts the path back or drops the marquee.
pub fn cancel(gesture: &mut Gesture, editor: &mut Editor) {
    let drag = match gesture.drag.take() {
        Some(GestureDrag::Vector(drag)) => Some(*drag),
        other => {
            gesture.drag = other;
            None
        }
    };
    match drag {
        Some(VectorDrag::Marquee(_)) => editor.set_marquee(None),
        Some(_) => {
            if let Some(es) = gesture.node_edit.as_mut() {
                vector_engine::cancel_drag(es);
                editor.request_render();
            }
        }
        None => {}
    }
}

/// `handleNodeEditDoubleClick`.
pub fn double_click(
    gesture: &mut Gesture,
    editor: &mut Editor,
    cx: f64,
    cy: f64,
    modified: bool,
) -> bool {
    let Some(es) = gesture.node_edit.as_mut() else {
        return false;
    };
    if es.cut_tool || editor.view.active_tool != "SELECT" {
        return true;
    }
    let zoom = editor.view.place.zoom;
    let state = edit_state(es);
    if let Some(vertex) = hit_test_edit_vertex(&state, cx, cy, zoom) {
        if !modified {
            vector_engine::toggle_smooth(es, vertex);
            editor.request_render();
        }
        return true;
    }
    if modified && let Ok(Some(segment)) = hit_test_edit_segment(&state, cx, cy, zoom) {
        vector_engine::straighten_segment(es, segment);
        editor.request_render();
    }
    true
}

/// `handlePenNodeEditDown`.
pub fn pen_press(
    gesture: &mut Gesture,
    editor: &mut Editor,
    g: &mut Graph,
    cx: f64,
    cy: f64,
    alt: bool,
) -> R<()> {
    let Some(es) = gesture.node_edit.as_mut() else {
        return Ok(());
    };
    let zoom = editor.view.place.zoom;
    let state = edit_state(es);
    if let Some(vi) = hit_test_edit_vertex(&state, cx, cy, zoom) {
        if alt {
            vector_engine::remove_vertex(es, vi);
            editor.request_render();
            return Ok(());
        }
        if is_endpoint(vi as f64, &state.segments) {
            let node_id = es.node_id.clone();
            let Some(mut es) = gesture.node_edit.take() else {
                return Ok(());
            };
            vector_engine::exit_node_edit(editor, g, &mut es, true)?;
            pen_resume(editor, g, &node_id, Some(vi))?;
            return Ok(());
        }
        return Ok(());
    }
    if vector_engine::add_vertex_at(es, cx, cy, zoom) {
        editor.request_render();
        return Ok(());
    }
    let node_id = es.node_id.clone();
    // The pen snaps its new piece's point to the path's vertices, then the grid.
    let vertices: Vec<(f64, f64)> = es
        .vertices
        .iter()
        .map(|v| (f_num(v.get("x")), f_num(v.get("y"))))
        .collect();
    let (point, _) = crate::snap::resolve_vertex_snap((cx, cy), &vertices, true, zoom);
    let Some(mut es) = gesture.node_edit.take() else {
        return Ok(());
    };
    vector_engine::exit_node_edit(editor, g, &mut es, true)?;
    decode_pen_start(editor, g, &node_id, point)
}

fn decode_pen_start(
    editor: &mut Editor,
    g: &mut Graph,
    node_id: &JsString,
    point: (f64, f64),
) -> R<()> {
    let Some(node) = g.node(node_id).cloned() else {
        return Ok(());
    };
    let node_json: Value = serde_json::from_str(&encode_node(&node)).map_err(vector_engine::err)?;
    let local = node_json
        .get("vectorNetwork")
        .cloned()
        .unwrap_or(Value::Null);
    let world = g.world_matrix_of(&node);
    let network = sg_vector_network::transform_vector_network(world.to_vec(), local)
        .map_err(vector_engine::err)?;
    let state = json!({
        "nodeId": String::from_utf16_lossy(&node_id.0),
        "vertices": [{ "x": point.0, "y": point.1 }],
        "segments": [],
        "path": {
            "network": network,
            "vertices": [],
            "segments": [],
        }
    });
    editor.clear_selection();
    editor.pen_resume(g, &state.to_string())?;
    editor.set_active_tool("PEN");
    editor.request_render();
    Ok(())
}

/// Starts the pen on a layer's path: the whole chain from endpoint `end` or a new piece.
fn pen_resume(
    editor: &mut Editor,
    g: &mut Graph,
    node_id: &JsString,
    endpoint: Option<usize>,
) -> R<()> {
    let Some(node) = g.node(node_id).cloned() else {
        return Ok(());
    };
    let node_json: Value = serde_json::from_str(&encode_node(&node)).map_err(vector_engine::err)?;
    let local = node_json
        .get("vectorNetwork")
        .cloned()
        .unwrap_or(Value::Null);
    let world = g.world_matrix_of(&node);
    let network = sg_vector_network::transform_vector_network(world.to_vec(), local)
        .map_err(vector_engine::err)?;
    let Some(end) = endpoint else {
        return Ok(());
    };
    let vertices = network
        .get("vertices")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let segments = network
        .get("segments")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let mut walk = vec![end];
    let mut walked: Vec<usize> = Vec::new();
    let mut visited = std::collections::BTreeSet::from([end]);
    while let Some(&from) = walk.last() {
        let found = segments.iter().enumerate().find(|(_, s)| {
            let start = f_num(s.get("start")) as usize;
            let end = f_num(s.get("end")) as usize;
            (start == from && !visited.contains(&end)) || (end == from && !visited.contains(&start))
        });
        let Some((index, segment)) = found else {
            break;
        };
        let start = f_num(segment.get("start")) as usize;
        let end_i = f_num(segment.get("end")) as usize;
        let next = if start == from { end_i } else { start };
        visited.insert(next);
        walk.push(next);
        walked.push(index);
    }
    let vertex_order: Vec<usize> = walk.iter().rev().copied().collect();
    let path_segments: Vec<Value> = walked
        .iter()
        .rev()
        .enumerate()
        .map(|(k, &index)| {
            let segment = &segments[index];
            let reversed = f_num(segment.get("start")) as usize != vertex_order[k];
            json!({ "index": index, "reversed": reversed })
        })
        .collect();
    let chain_vertices: Vec<Value> = vertex_order
        .iter()
        .map(|&index| vertices[index].clone())
        .collect();
    let chain_segments: Vec<Value> = walked
        .iter()
        .rev()
        .enumerate()
        .map(|(k, &index)| {
            let segment = &segments[index];
            let reversed = f_num(segment.get("start")) as usize != vertex_order[k];
            let tangent_start = if reversed {
                segment.get("tangentEnd").cloned().unwrap_or(json!({"x":0,"y":0}))
            } else {
                segment.get("tangentStart").cloned().unwrap_or(json!({"x":0,"y":0}))
            };
            let tangent_end = if reversed {
                segment.get("tangentStart").cloned().unwrap_or(json!({"x":0,"y":0}))
            } else {
                segment.get("tangentEnd").cloned().unwrap_or(json!({"x":0,"y":0}))
            };
            json!({ "start": k, "end": k + 1, "tangentStart": tangent_start, "tangentEnd": tangent_end })
        })
        .collect();
    let state = json!({
        "nodeId": String::from_utf16_lossy(&node_id.0),
        "vertices": chain_vertices,
        "segments": chain_segments,
        "path": {
            "network": network,
            "vertices": vertex_order,
            "segments": path_segments,
        }
    });
    editor.clear_selection();
    editor.pen_resume(g, &state.to_string())?;
    editor.set_active_tool("PEN");
    editor.request_render();
    Ok(())
}

/// `runNodeEditKey` plus the shell delete/backspace action for a selected part.
pub fn key_down(
    gesture: &mut Gesture,
    editor: &mut Editor,
    g: &mut Graph,
    chord: &KeyChord,
) -> R<bool> {
    if gesture.node_edit.is_none() || editor.e6.editing_text_id.is_some() {
        return Ok(false);
    }
    let mod_key = chord.meta || chord.ctrl;
    let code = chord.code.as_str();
    let alt_code = chord.alt;
    if mod_key && !alt_code && !chord.shift && code == "KeyJ" {
        let zoom = editor.view.place.zoom;
        if let Some(es) = gesture.node_edit.as_mut()
            && vector_engine::join_selected_endpoints(es, zoom)
        {
            editor.request_render();
        }
        return Ok(true);
    }
    if (code == "Delete" || code == "Backspace") && !mod_key {
        let mut closed = false;
        if let Some(es) = gesture.node_edit.as_mut() {
            if alt_code {
                vector_engine::break_at_vertex(es);
            } else {
                closed = vector_engine::delete_selected(editor, g, es)?;
            }
        }
        if closed {
            gesture.node_edit = None;
        }
        return Ok(true);
    }
    if mod_key || alt_code {
        return Ok(false);
    }
    if let Some((dx, dy)) = match code {
        "ArrowUp" => Some((0.0, -1.0)),
        "ArrowDown" => Some((0.0, 1.0)),
        "ArrowLeft" => Some((-1.0, 0.0)),
        "ArrowRight" => Some((1.0, 0.0)),
        _ => None,
    } {
        let step = if chord.shift { 10.0 } else { 1.0 };
        if let Some(es) = gesture.node_edit.as_mut()
            && vector_engine::nudge_selected(es, dx * step, dy * step, true)
        {
            editor.request_render();
        }
        return Ok(true);
    }
    if chord.shift {
        return Ok(false);
    }
    if code == "KeyX" {
        if let Some(es) = gesture.node_edit.as_mut() {
            let on = !es.cut_tool;
            vector_engine::set_cut_tool(editor, es, on);
        }
        return Ok(true);
    }
    if code == "Escape" && gesture.node_edit.as_ref().is_some_and(|es| es.cut_tool) {
        if let Some(es) = gesture.node_edit.as_mut() {
            vector_engine::set_cut_tool(editor, es, false);
        }
        return Ok(true);
    }
    Ok(false)
}

/// Escape action of the app while a path is open (`escapeOrDeselect`).
pub fn escape(gesture: &mut Gesture, editor: &mut Editor, g: &mut Graph) -> R<bool> {
    if gesture.node_edit.is_none() {
        return Ok(false);
    }
    let Some(mut es) = gesture.node_edit.take() else {
        return Ok(false);
    };
    vector_engine::exit_node_edit(editor, g, &mut es, true)?;
    Ok(true)
}

/// `updatePenHover` while a path is open and the pen tool is active.
pub fn pen_hover(gesture: &mut Gesture, editor: &Editor, cx: f64, cy: f64) {
    if editor.view.active_tool != "PEN" {
        return;
    }
    let Some(es) = gesture.node_edit.as_ref() else {
        return;
    };
    if editor.pen_state().is_some() {
        return;
    }
    let vertices: Vec<(f64, f64)> = es
        .vertices
        .iter()
        .map(|v| (f_num(v.get("x")), f_num(v.get("y"))))
        .collect();
    let (_, guides) =
        crate::snap::resolve_vertex_snap((cx, cy), &vertices, true, editor.view.place.zoom);
    gesture.guide_guides = guides
        .into_iter()
        .map(|guide| Guide {
            axis: guide.axis,
            position: guide.position,
            from: guide.from,
            to: guide.to,
            marks: guide.marks,
            spacing: false,
        })
        .collect();
}

/// `nodeEditAlignVertices` (`selection.ts:33`).
pub fn align(gesture: &mut Gesture, editor: &mut Editor, axis: &str, mode: &str) {
    if let Some(es) = gesture.node_edit.as_mut() {
        vector_engine::align_vertices(es, axis, mode);
        editor.request_render();
    }
}

/// Unused helper reference so the cutoff constant stays part of the module's seam.
pub const _JOIN_MERGE_DISTANCE: f64 = JOIN_MERGE_DISTANCE;
