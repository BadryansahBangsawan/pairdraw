//! `canvas/node-edit-overlay.ts` and `node-edit/transform-box.ts`: the path being edited — its
//! live shape, the technical outline over it, selected segments, tangent handles, the transform
//! box and the vertex circles.
//!
//! The captured edit state carries vertices, segments, regions and selected indices; the region
//! hatch covers each selected or hovered region (`region-hatch.ts`).

use std::collections::BTreeSet;

use scene_graph::matrix::{Mat3, invert, map_point};
use scene_graph::scene::Graph;
use scene_graph::scene::values::num;
use scene_graph::types::{
    Field, HandleMirroring, NodeField, SceneNode, Slot, Vector, VectorNetwork, VectorSegment,
    VectorVertex, WindingRule, decode_node_patch, encode_node,
};
use skia_safe::{Canvas, ClipOp, Color4f, Paint, PaintStyle, PathBuilder, Rect};

use crate::SkiaState;
use crate::overlays::selection::has_transform_handles;
use crate::overlays::state::{NodeEditState, PenSegment, Vec2};

/// `PEN_HANDLE_RADIUS` and `PEN_VERTEX_RADIUS` (`core/src/constants.ts:55`).
const PEN_HANDLE_RADIUS: f32 = 2.5;
const PEN_VERTEX_RADIUS: f32 = 3.0;
/// `HANDLE_HALF_SIZE` (`constants.ts:70`).
const HANDLE_HALF_SIZE: f32 = 3.0;
/// `BLUE` and `LIGHT_BLUE` (`node-edit-overlay.ts:57`).
const BLUE: Color4f = Color4f::new(0.23, 0.51, 0.96, 1.0);
const LIGHT_BLUE: Color4f = Color4f::new(0.376, 0.647, 0.98, 1.0);

/// The draws `ensureNodeEditPaints` makes (`node-edit-overlay.ts:161`).
struct NodeEditPaints {
    handle_line: Paint,
    handle_line_selected: Paint,
    handle_line_hover: Paint,
    vertex_stroke: Paint,
    vertex_selected_fill: Paint,
    handle_selected_fill: Paint,
    handle_selected_stroke: Paint,
    handle_hover_fill: Paint,
    handle_hover_stroke: Paint,
    tech_stroke: Paint,
    segment_selected: Paint,
}

fn stroke_paint(color: Color4f, width: f32) -> Paint {
    let mut paint = Paint::default();
    paint.set_style(PaintStyle::Stroke);
    paint.set_stroke_width(width);
    paint.set_color4f(color, None);
    paint.set_anti_alias(true);
    paint
}

fn fill_paint(color: Color4f) -> Paint {
    let mut paint = Paint::default();
    paint.set_style(PaintStyle::Fill);
    paint.set_color4f(color, None);
    paint.set_anti_alias(true);
    paint
}

impl NodeEditPaints {
    fn new(state: &SkiaState) -> Self {
        let white = state.handle_fill();
        // The own look has no blue: ink for a point, the accent for the one that is held or pointed at.
        let (edge, held, hover) = if state.selection_theme.look.is_some() {
            (
                state.sel_color(1.0),
                state.accent_color(1.0),
                state.accent_color(1.0),
            )
        } else {
            (BLUE, BLUE, LIGHT_BLUE)
        };
        NodeEditPaints {
            handle_line: stroke_paint(Color4f::new(0.6, 0.6, 0.6, 1.0), 1.0),
            handle_line_selected: stroke_paint(held, 1.0),
            handle_line_hover: stroke_paint(hover, 1.0),
            vertex_stroke: stroke_paint(edge, 1.0),
            vertex_selected_fill: fill_paint(held),
            handle_selected_fill: fill_paint(held),
            handle_selected_stroke: stroke_paint(white, 3.0),
            handle_hover_fill: fill_paint(hover),
            handle_hover_stroke: stroke_paint(white, 3.0),
            tech_stroke: stroke_paint(Color4f::new(0.698, 0.698, 0.698, 1.0), 1.0),
            segment_selected: stroke_paint(held, 2.0),
        }
    }
}

fn vertex(x: f64, y: f64, corner_radius: Option<f64>) -> VectorVertex {
    VectorVertex {
        corner_radius: corner_radius.map_or(Field::Absent, Field::Value),
        handle_mirroring: Field::<HandleMirroring>::Absent,
        stroke_cap: Field::Absent,
        stroke_join: Field::Absent,
        x,
        y,
    }
}

fn segment(value: &PenSegment) -> VectorSegment {
    VectorSegment {
        start: value.start as f64,
        end: value.end as f64,
        tangent_start: Vector {
            x: value.tangent_start.x,
            y: value.tangent_start.y,
        },
        tangent_end: Vector {
            x: value.tangent_end.x,
            y: value.tangent_end.y,
        },
    }
}

fn network(edit: &NodeEditState) -> VectorNetwork {
    VectorNetwork {
        vertices: edit
            .vertices
            .iter()
            .enumerate()
            .map(|(index, point)| {
                vertex(
                    point.x,
                    point.y,
                    edit.vertex_corner_radii.get(index).copied().flatten(),
                )
            })
            .collect(),
        segments: edit.segments.iter().map(segment).collect(),
        regions: edit.regions.clone(),
    }
}

/// `transformVectorNetwork(matrix, network)` (`scene-graph/src/vector-network.ts`).
fn transform_network(matrix: &Mat3, source: &VectorNetwork) -> VectorNetwork {
    let linear = |point: Vector| Vector {
        x: matrix[0] * point.x + matrix[1] * point.y,
        y: matrix[3] * point.x + matrix[4] * point.y,
    };
    VectorNetwork {
        vertices: source
            .vertices
            .iter()
            .map(|source| {
                let (x, y) = map_point(matrix, source.x, source.y);
                VectorVertex {
                    x,
                    y,
                    ..source.clone()
                }
            })
            .collect(),
        segments: source
            .segments
            .iter()
            .map(|source| VectorSegment {
                start: source.start,
                end: source.end,
                tangent_start: linear(source.tangent_start.clone()),
                tangent_end: linear(source.tangent_end.clone()),
            })
            .collect(),
        regions: source.regions.clone(),
    }
}

fn local_network(graph: &Graph, node: &SceneNode, edit: &NodeEditState) -> Option<VectorNetwork> {
    let world = crate::scene::world_matrix(graph, node, None);
    let inverse = invert(&world)?;
    Some(transform_network(&inverse, &network(edit)))
}

/// `computeHandleVisibleVertices` (`node-edit-overlay.ts:64`).
fn handle_visible_vertices(
    selected_vertices: &BTreeSet<usize>,
    selected_handles: &BTreeSet<usize>,
    segments: &[PenSegment],
) -> BTreeSet<usize> {
    let mut seed = selected_vertices.clone();
    for handle in selected_handles {
        let segment_index = handle / 2;
        let Some(segment) = segments.get(segment_index) else {
            continue;
        };
        // `vectorHandleParts`: even ids are `tangentStart`, odd ids `tangentEnd`.
        seed.insert(if handle % 2 == 0 {
            segment.start
        } else {
            segment.end
        });
    }
    let mut visible = seed.clone();
    for segment in segments {
        if seed.contains(&segment.start) {
            visible.insert(segment.end);
        }
        if seed.contains(&segment.end) {
            visible.insert(segment.start);
        }
    }
    visible
}

/// A copy of `node` with the live network and regenerated fill geometry, as `drawLiveShape`
/// patches the node: `regenerateFillGeometry(localNetwork, origFillGeometry, node.cornerRadius)`
/// with TS's default `cornerRadius = 0`, without decoding the whole node.
fn patched_live_node(node: &SceneNode, local: &VectorNetwork) -> SceneNode {
    let mut patched = node.clone();
    let regenerated = (|| {
        let node_json: serde_json::Value = serde_json::from_str(&encode_node(node)).ok()?;
        let mut local_node = node.clone();
        local_node.vector_network = Field::Value(Some(local.clone()));
        let local_json: serde_json::Value = serde_json::from_str(&encode_node(&local_node)).ok()?;
        let corner_radius = node.corner_radius.value().copied().unwrap_or(0.0);
        let fill_geometry = core_vector::regenerate_fill_geometry(
            local_json.get("vectorNetwork").cloned()?,
            node_json.get("fillGeometry").cloned()?,
            serde_json::json!(corner_radius),
        )
        .ok()?;
        let patch =
            decode_node_patch(&serde_json::json!({ "fillGeometry": fill_geometry }).to_string())
                .ok()?;
        patch.0.into_iter().find_map(|field| match field {
            NodeField::Fillgeometry(Slot::Value(paths)) => Some(Field::Value(paths)),
            _ => None,
        })
    })();
    if let Some(fill_geometry) = regenerated {
        patched.fill_geometry = fill_geometry;
    }
    patched.vector_network = Field::Value(Some(local.clone()));
    patched
}

/// `drawLiveShape` (`node-edit-overlay.ts:139`): the layer drawn from the live network.
fn draw_live_shape(state: &mut SkiaState, canvas: &Canvas, graph: &Graph, edit: &NodeEditState) {
    let Some(node) = graph.node(&edit.node_id) else {
        return;
    };
    let Some(local) = local_network(graph, node, edit) else {
        return;
    };
    let mut patched = patched_live_node(node, &local);
    // Strokes draw the live network, not a stale imported stroke blob.
    patched.stroke_geometry = Field::Value(Vec::new());
    if let Some(id) = node.id.value().and_then(|id| id.to_rust()) {
        state.node_paths.invalidate(&id);
    }
    let world = crate::scene::world_matrix(graph, node, None);
    canvas.save();
    canvas.translate((state.pan_x as f32, state.pan_y as f32));
    canvas.scale((state.zoom as f32, state.zoom as f32));
    canvas.concat(&crate::sk_matrix(&world));
    let _ = crate::scene::render_shape_uncached(state, canvas, &patched, graph);
    canvas.restore();
    if let Some(id) = node.id.value().and_then(|id| id.to_rust()) {
        state.node_paths.invalidate(&id);
    }
}

/// `drawTechStroke` (`node-edit-overlay.ts:336`).
fn draw_tech_stroke(
    state: &mut SkiaState,
    canvas: &Canvas,
    graph: &Graph,
    edit: &NodeEditState,
    paints: &mut NodeEditPaints,
) {
    let Some(node) = graph.node(&edit.node_id) else {
        return;
    };
    let Some(local) = local_network(graph, node, edit) else {
        return;
    };
    let Ok(paths) = crate::paths::vector_network_to_path(&local, num(&node.corner_radius)) else {
        return;
    };
    paints
        .tech_stroke
        .set_stroke_width((1.0 / state.zoom) as f32);
    let world = crate::scene::world_matrix(graph, node, None);
    canvas.save();
    canvas.translate((state.pan_x as f32, state.pan_y as f32));
    canvas.scale((state.zoom as f32, state.zoom as f32));
    canvas.concat(&crate::sk_matrix(&world));
    for path in &paths {
        canvas.draw_path(path, &paints.tech_stroke);
    }
    canvas.restore();
}

/// The four absolute points of a cubic: start, its control, the end's control and the end.
type CubicPoints = ((f64, f64), (f64, f64), (f64, f64), (f64, f64));

/// The absolute cubic points of one segment (`segmentToAbsolute`).
fn segment_to_absolute(vertices: &[Vec2], segment: &PenSegment) -> Option<CubicPoints> {
    let start = vertices.get(segment.start)?;
    let end = vertices.get(segment.end)?;
    Some((
        (start.x, start.y),
        (
            start.x + segment.tangent_start.x,
            start.y + segment.tangent_start.y,
        ),
        (end.x + segment.tangent_end.x, end.y + segment.tangent_end.y),
        (end.x, end.y),
    ))
}

fn eval_cubic(
    p0: (f64, f64),
    p1: (f64, f64),
    p2: (f64, f64),
    p3: (f64, f64),
    t: f64,
) -> (f64, f64) {
    let u = 1.0 - t;
    (
        u * u * u * p0.0 + 3.0 * u * u * t * p1.0 + 3.0 * u * t * t * p2.0 + t * t * t * p3.0,
        u * u * u * p0.1 + 3.0 * u * u * t * p1.1 + 3.0 * u * t * t * p2.1 + t * t * t * p3.1,
    )
}

/// `drawSelectedSegments` (`node-edit-overlay.ts:388`).
fn draw_selected_segments(
    state: &mut SkiaState,
    canvas: &Canvas,
    edit: &NodeEditState,
    paints: &NodeEditPaints,
) {
    if edit.selected_segment_indices.is_empty() {
        return;
    }
    let to_screen = |point: (f64, f64)| {
        (
            (point.0 * state.zoom + state.pan_x) as f32,
            (point.1 * state.zoom + state.pan_y) as f32,
        )
    };
    for index in &edit.selected_segment_indices {
        let Some(segment) = edit.segments.get(*index) else {
            continue;
        };
        let Some((p0, cp1, cp2, p3)) = segment_to_absolute(&edit.vertices, segment) else {
            continue;
        };
        let s0 = to_screen(p0);
        let s1 = to_screen(cp1);
        let s2 = to_screen(cp2);
        let s3 = to_screen(p3);
        let mut path = PathBuilder::new();
        path.move_to(s0);
        path.cubic_to(s1, s2, s3);
        canvas.draw_path(&path.detach(), &paints.segment_selected);
        let mid = eval_cubic(
            (f64::from(s0.0), f64::from(s0.1)),
            (f64::from(s1.0), f64::from(s1.1)),
            (f64::from(s2.0), f64::from(s2.1)),
            (f64::from(s3.0), f64::from(s3.1)),
            0.5,
        );
        let mid = (mid.0 as f32, mid.1 as f32);
        canvas.draw_circle(mid, PEN_HANDLE_RADIUS, &state.paints.pen_vertex_fill);
        canvas.draw_circle(mid, PEN_HANDLE_RADIUS, &paints.vertex_stroke);
    }
}

fn draw_handle_diamond(canvas: &Canvas, x: f32, y: f32, fill: &Paint, stroke: &Paint) {
    let s = PEN_HANDLE_RADIUS;
    let mut path = PathBuilder::new();
    path.move_to((x, y - s));
    path.line_to((x + s, y));
    path.line_to((x, y + s));
    path.line_to((x - s, y));
    path.close();
    let path = path.detach();
    // Draw the stroke first (outset), then the fill over it.
    canvas.draw_path(&path, stroke);
    canvas.draw_path(&path, fill);
}

/// `drawSegmentHandle` (`node-edit-overlay.ts:465`).
#[expect(
    clippy::too_many_arguments,
    reason = "one argument per draw input, as the TS function takes"
)]
fn draw_segment_handle(
    state: &SkiaState,
    canvas: &Canvas,
    edit: &NodeEditState,
    segment: &PenSegment,
    segment_index: usize,
    tangent_end: bool,
    visible: &BTreeSet<usize>,
    selected_handles: &BTreeSet<usize>,
    paints: &NodeEditPaints,
) {
    let vertex_index = if tangent_end {
        segment.end
    } else {
        segment.start
    };
    if !visible.contains(&vertex_index) {
        return;
    }
    let tangent = if tangent_end {
        segment.tangent_end
    } else {
        segment.tangent_start
    };
    if tangent.x == 0.0 && tangent.y == 0.0 {
        return;
    }
    let key = segment_index * 2 + usize::from(tangent_end);
    let is_selected = selected_handles.contains(&key);
    let is_hovered = !is_selected
        && edit
            .hovered_handle_info
            .as_ref()
            .is_some_and(|(index, field)| {
                *index == segment_index
                    && field
                        == if tangent_end {
                            "tangentEnd"
                        } else {
                            "tangentStart"
                        }
            });
    let line = if is_selected {
        &paints.handle_line_selected
    } else if is_hovered {
        &paints.handle_line_hover
    } else {
        &paints.handle_line
    };
    let Some(anchor) = edit.vertices.get(vertex_index) else {
        return;
    };
    let anchor_screen = (
        (anchor.x * state.zoom + state.pan_x) as f32,
        (anchor.y * state.zoom + state.pan_y) as f32,
    );
    let cp = (
        ((anchor.x + tangent.x) * state.zoom + state.pan_x) as f32,
        ((anchor.y + tangent.y) * state.zoom + state.pan_y) as f32,
    );
    canvas.draw_line(anchor_screen, cp, line);
    if is_selected {
        draw_handle_diamond(
            canvas,
            cp.0,
            cp.1,
            &paints.handle_selected_fill,
            &paints.handle_selected_stroke,
        );
    } else if is_hovered {
        draw_handle_diamond(
            canvas,
            cp.0,
            cp.1,
            &paints.handle_hover_fill,
            &paints.handle_hover_stroke,
        );
    } else {
        draw_handle_diamond(
            canvas,
            cp.0,
            cp.1,
            &state.paints.pen_vertex_fill,
            &paints.vertex_stroke,
        );
    }
}

/// `drawNodeEditTransformBox` (`node-edit/transform-box.ts:36`).
fn draw_transform_box(state: &mut SkiaState, canvas: &Canvas, edit: &NodeEditState) {
    if edit.cut_tool || !edit.points_transformable {
        return;
    }
    let corners = if edit.transform_box.is_empty() {
        transform_box_corners(state, edit)
    } else {
        Some(edit.transform_box.clone())
    };
    let Some(corners) = corners else {
        return;
    };
    let screen: Vec<(f32, f32)> = corners
        .iter()
        .map(|point| {
            (
                (point.x * state.zoom + state.pan_x) as f32,
                (point.y * state.zoom + state.pan_y) as f32,
            )
        })
        .collect();
    state.paints.aux_stroke.set_stroke_width(1.0);
    state
        .paints
        .aux_stroke
        .set_color4f(state.sel_color(1.0), None);
    state.paints.aux_stroke.set_path_effect(None);
    let mut outline = PathBuilder::new();
    outline.move_to(screen[0]);
    for corner in &screen[1..] {
        outline.line_to(*corner);
    }
    outline.close();
    canvas.draw_path(&outline.detach(), &state.paints.aux_stroke);

    let degrees = (screen[1].1 - screen[0].1)
        .atan2(screen[1].0 - screen[0].0)
        .to_degrees();
    let square = Rect::new(
        -HANDLE_HALF_SIZE,
        -HANDLE_HALF_SIZE,
        HANDLE_HALF_SIZE,
        HANDLE_HALF_SIZE,
    );
    state.paints.aux_fill.set_color4f(state.handle_fill(), None);
    for corner in &screen {
        canvas.save();
        canvas.translate(*corner);
        canvas.rotate(degrees, None);
        canvas.draw_rect(square, &state.paints.aux_fill);
        canvas.draw_rect(square, &state.paints.aux_stroke);
        canvas.restore();
    }
}

/// `nodeEditTransformBoxCorners` (`transform-box.ts:13`) for a state without a drag box.
fn transform_box_corners(state: &SkiaState, edit: &NodeEditState) -> Option<Vec<Vec2>> {
    if edit.selected_vertex_indices.len() + edit.selected_segment_indices.len() < 2 {
        return None;
    }
    let mut points: BTreeSet<usize> = edit.selected_vertex_indices.clone();
    for index in &edit.selected_segment_indices {
        if let Some(segment) = edit.segments.get(*index) {
            points.insert(segment.start);
            points.insert(segment.end);
        }
    }
    let points: Vec<&Vec2> = points
        .iter()
        .filter_map(|index| edit.vertices.get(*index))
        .collect();
    if points.len() < 2 {
        return None;
    }
    let mut min_x = f64::INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut max_y = f64::NEG_INFINITY;
    for point in &points {
        min_x = min_x.min(point.x);
        min_y = min_y.min(point.y);
        max_x = max_x.max(point.x);
        max_y = max_y.max(point.y);
    }
    if !has_transform_handles((max_x - min_x) * state.zoom, (max_y - min_y) * state.zoom) {
        return None;
    }
    Some(vec![
        Vec2 { x: min_x, y: min_y },
        Vec2 { x: max_x, y: min_y },
        Vec2 { x: max_x, y: max_y },
        Vec2 { x: min_x, y: max_y },
    ])
}

/// `drawNodeEditOverlay(r, canvas, graph, editState)` (`node-edit-overlay.ts:89`).
pub fn draw_node_edit_overlay(
    state: &mut SkiaState,
    canvas: &Canvas,
    graph: &Graph,
    edit: Option<&NodeEditState>,
) {
    let Some(edit) = edit else {
        return;
    };
    if edit.vertices.is_empty() {
        return;
    }
    let mut paints = NodeEditPaints::new(state);
    let visible = handle_visible_vertices(
        &edit.selected_vertex_indices,
        &edit.selected_handles,
        &edit.segments,
    );

    draw_live_shape(state, canvas, graph, edit);
    // Hatch the hovered and selected regions, as Figma does.
    draw_region_hatch(state, canvas, graph, edit);
    draw_tech_stroke(state, canvas, graph, edit, &mut paints);
    draw_selected_segments(state, canvas, edit, &paints);

    for (segment_index, segment) in edit.segments.iter().enumerate() {
        for tangent_end in [false, true] {
            draw_segment_handle(
                state,
                canvas,
                edit,
                segment,
                segment_index,
                tangent_end,
                &visible,
                &edit.selected_handles,
                &paints,
            );
        }
    }

    draw_transform_box(state, canvas, edit);

    for (index, point) in edit.vertices.iter().enumerate() {
        let position = (
            (point.x * state.zoom + state.pan_x) as f32,
            (point.y * state.zoom + state.pan_y) as f32,
        );
        let fill = if edit.selected_vertex_indices.contains(&index) {
            &paints.vertex_selected_fill
        } else {
            &state.paints.pen_vertex_fill
        };
        canvas.draw_circle(position, PEN_VERTEX_RADIUS, fill);
        canvas.draw_circle(position, PEN_VERTEX_RADIUS, &paints.vertex_stroke);
    }
}

/// Width of a hatch line in screen pixels, as Figma's shaded-region shader covers it.
const HATCH_LINE_WIDTH: f64 = 1.4;

/// The c values of the lines `x + y = c` that cover `[left, right] × [top, bottom]`, a period
/// apart across the lines (`region-hatch.ts:57`).
fn hatch_positions(
    left: f64,
    top: f64,
    right: f64,
    bottom: f64,
    ox: f64,
    oy: f64,
    step: f64,
) -> Vec<f64> {
    let first = ((left + top - ox - oy) / step).floor();
    let last = ((right + bottom - ox - oy) / step).ceil();
    let mut out = Vec::new();
    let mut k = first;
    while k <= last {
        out.push(ox + oy + k * step);
        k += 1.0;
    }
    out
}

/// `drawRegionHatch(r, canvas, graph, editState)` (`region-hatch.ts:20`): Figma's shaded regions,
/// 45° lines running "/" in screen space, anchored at the node's origin and clipped to each
/// region by its fill rule.
fn draw_region_hatch(state: &SkiaState, canvas: &Canvas, graph: &Graph, edit: &NodeEditState) {
    let mut hatched = edit.selected_regions.clone();
    if let Some(hovered) = edit.hovered_region {
        hatched.insert(hovered);
    }
    if hatched.is_empty() {
        return;
    }
    let Some(node) = graph.node(&edit.node_id) else {
        return;
    };

    // The edit session's network is in canvas coordinates; draw it in screen pixels.
    let zoom = state.zoom;
    let vertices: Vec<VectorVertex> = edit
        .vertices
        .iter()
        .enumerate()
        .map(|(index, vertex)| VectorVertex {
            // A point's own radius is in the same units as its position, so it scales with them.
            corner_radius: edit
                .vertex_corner_radii
                .get(index)
                .copied()
                .flatten()
                .map_or(Field::Absent, |radius| Field::Value(radius * zoom)),
            handle_mirroring: Field::Absent,
            stroke_cap: Field::Absent,
            stroke_join: Field::Absent,
            x: vertex.x * zoom + state.pan_x,
            y: vertex.y * zoom + state.pan_y,
        })
        .collect();
    let segments: Vec<VectorSegment> = edit
        .segments
        .iter()
        .map(|segment| VectorSegment {
            start: segment.start as f64,
            end: segment.end as f64,
            tangent_start: Vector {
                x: segment.tangent_start.x * zoom,
                y: segment.tangent_start.y * zoom,
            },
            tangent_end: Vector {
                x: segment.tangent_end.x * zoom,
                y: segment.tangent_end.y * zoom,
            },
        })
        .collect();
    let world = crate::scene::world_matrix(graph, node, None);
    let (origin_x, origin_y) = map_point(&world, 0.0, 0.0);
    let ox = origin_x * zoom + state.pan_x;
    let oy = origin_y * zoom + state.pan_y;
    // Lines x + y = c, a period apart across them, so √2 periods apart along either axis.
    let period = core_vector::region_hatch_period(serde_json::json!(zoom)).unwrap_or_default();
    let step = period.as_f64().unwrap_or(8.0) * std::f64::consts::SQRT_2;

    let mut paint = Paint::default();
    paint.set_anti_alias(true);
    paint.set_style(PaintStyle::Stroke);
    paint.set_stroke_width(HATCH_LINE_WIDTH as f32);
    paint.set_color4f(state.sel_color(1.0), None);

    for index in hatched {
        let Some(region) = edit.regions.get(index) else {
            continue;
        };
        let mut builder = PathBuilder::new();
        // The vertices are in screen pixels, so the layer's radius scales with the zoom too.
        for loop_ in &region.loops {
            if crate::paths::add_loop_to_path(
                &mut builder,
                loop_,
                &segments,
                &vertices,
                num(&node.corner_radius) * zoom,
            )
            .is_err()
            {
                continue;
            }
        }
        let mut path = builder.detach();
        path.set_fill_type(if region.winding_rule == WindingRule::Evenodd {
            skia_safe::PathFillType::EvenOdd
        } else {
            skia_safe::PathFillType::Winding
        });
        // Lines only where the region is on screen.
        let bounds = path.bounds();
        let left = f64::from(bounds.left).max(0.0);
        let top = f64::from(bounds.top).max(0.0);
        let right = f64::from(bounds.right).min(state.viewport_width);
        let bottom = f64::from(bounds.bottom).min(state.viewport_height);
        if left < right && top < bottom {
            canvas.save();
            canvas.clip_path(&path, ClipOp::Intersect, true);
            for c in hatch_positions(left, top, right, bottom, ox, oy, step) {
                canvas.draw_line(
                    ((c - top) as f32, top as f32),
                    ((c - bottom) as f32, bottom as f32),
                    &paint,
                );
            }
            canvas.restore();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        handle_visible_vertices, hatch_positions, patched_live_node, transform_box_corners,
    };
    use crate::SkiaState;
    use crate::overlays::state::{NodeEditState, PenSegment, Vec2};
    use scene_graph::scene::{Graph, IdGen};
    use scene_graph::types::{Field, GeometryPath, WindingRule, decode_node_patch};
    use std::cell::RefCell;
    use std::collections::BTreeSet;
    use std::rc::Rc;

    fn counter() -> IdGen {
        let mut n = 0;
        Rc::new(RefCell::new(move |_: &Graph| {
            n += 1;
            format!("0:{n}")
        }))
    }

    fn segment(start: usize, end: usize) -> PenSegment {
        PenSegment {
            start,
            end,
            tangent_start: Vec2::default(),
            tangent_end: Vec2::default(),
        }
    }

    fn edit_state() -> NodeEditState {
        NodeEditState {
            node_id: scene_graph::types::JsString::from("n"),
            vertices: vec![
                Vec2 { x: 0.0, y: 120.0 },
                Vec2 { x: 110.0, y: 0.0 },
                Vec2 { x: 220.0, y: 120.0 },
            ],
            vertex_corner_radii: Vec::new(),
            segments: vec![segment(0, 1), segment(1, 2)],
            selected_vertex_indices: BTreeSet::new(),
            selected_segment_indices: BTreeSet::new(),
            selected_handles: BTreeSet::new(),
            hovered_handle_info: None,
            hovered_region: None,
            selected_regions: BTreeSet::new(),
            cut_tool: false,
            points_transformable: true,
            transform_box: Vec::new(),
            regions: Vec::new(),
        }
    }

    #[test]
    fn selected_points_show_their_neighbours_handles() {
        let segments = vec![segment(0, 1)];
        let selected = BTreeSet::from([1usize]);
        assert_eq!(
            handle_visible_vertices(&selected, &BTreeSet::new(), &segments),
            BTreeSet::from([0usize, 1])
        );
        // A selected handle makes the vertex it leaves visible too.
        assert_eq!(
            handle_visible_vertices(&BTreeSet::new(), &BTreeSet::from([1usize]), &segments),
            BTreeSet::from([0usize, 1])
        );
    }

    #[test]
    fn hatch_lines_span_the_region_at_their_period() {
        // x + y ranges 0..40, so with a 10 step the lines sit at c = 0, 10, 20, 30, 40.
        let positions = hatch_positions(0.0, 0.0, 20.0, 20.0, 0.0, 0.0, 10.0);
        assert_eq!(positions, vec![0.0, 10.0, 20.0, 30.0, 40.0]);
        // The region's origin moves the lines with it: c = 5 + k·10 covers 0..40.
        let moved = hatch_positions(0.0, 0.0, 20.0, 20.0, 5.0, 0.0, 10.0);
        assert_eq!(moved, vec![-5.0, 5.0, 15.0, 25.0, 35.0, 45.0]);
    }

    #[test]
    fn live_shape_regenerates_fill_geometry_without_a_corner_radius() {
        let mut graph = Graph::new(counter()).unwrap_or_else(|error| panic!("{error}"));
        graph.drain();
        let page = graph.get_pages(false).remove(0);
        let fields = decode_node_patch(
            r#"{"vectorNetwork":{"vertices":[{"x":0,"y":0},{"x":50,"y":0}],"segments":[{"start":0,"end":1,"tangentStart":{"x":0,"y":0},"tangentEnd":{"x":0,"y":0}}],"regions":[]}}"#,
        )
        .unwrap_or_else(|error| panic!("{error}"));
        let id = graph
            .create_node("VECTOR", &page, &fields)
            .unwrap_or_else(|error| panic!("{error}"));
        let mut node = graph.node(&id).expect("the node").clone();
        node.fill_geometry = Field::Value(vec![GeometryPath {
            commands_blob: vec![99],
            fill_style_id: Field::Absent,
            fills: Field::Absent,
            winding_rule: WindingRule::Nonzero,
        }]);
        node.corner_radius = Field::Absent;
        let network = node
            .vector_network
            .value()
            .and_then(Option::as_ref)
            .expect("the live network")
            .clone();
        let patched = patched_live_node(&node, &network);
        assert_eq!(patched.corner_radius, Field::Absent);
        let paths = patched
            .fill_geometry
            .value()
            .expect("fillGeometry stays present");
        assert_eq!(paths.len(), 1);
        // TS defaults an absent cornerRadius to 0, so the open chain is rebuilt.
        assert_ne!(paths[0].commands_blob, vec![99]);
        assert_eq!(paths[0].commands_blob.len(), 18);
        assert_eq!(paths[0].winding_rule, WindingRule::Nonzero);
    }

    #[test]
    fn the_transform_box_needs_two_parts_and_draws_around_them() {
        let state = SkiaState::new();
        let mut edit = edit_state();
        // One point is not enough for a box.
        edit.selected_vertex_indices = BTreeSet::from([1usize]);
        assert!(transform_box_corners(&state, &edit).is_none());
        // A point and a selected segment are two parts.
        edit.selected_segment_indices = BTreeSet::from([0usize]);
        let corners = transform_box_corners(&state, &edit).expect("a box");
        assert_eq!(
            corners,
            vec![
                Vec2 { x: 0.0, y: 0.0 },
                Vec2 { x: 110.0, y: 0.0 },
                Vec2 { x: 110.0, y: 120.0 },
                Vec2 { x: 0.0, y: 120.0 },
            ]
        );
    }
}
