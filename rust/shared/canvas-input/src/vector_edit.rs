//! `packages/vue/src/shared/input/vector/{hit-test,index}.ts`,
//! `packages/vue/src/canvas/vector-input/{bend,double-click,input}.ts`: the decisions of vector
//! edit mode over a plain node-edit state. The engine calls (`nodeEditBendHandle`,
//! `nodeEditToggleVertexSmooth`, `nodeEditStraightenSegment`) are a seam the app wires to
//! `core-editor`'s node edit.

use serde_json::{Value, json};

pub const NODE_HIT_THRESHOLD: f64 = 8.0;
const HANDLE_HIT_THRESHOLD_NE: f64 = 6.0;
const REGION_POINT_CLEARANCE: f64 = 4.0;
const REGION_SEGMENT_CLEARANCE: f64 = 8.0 / 3.0;

#[derive(Debug, Clone, Copy)]
pub struct Vector {
    pub x: f64,
    pub y: f64,
}

#[derive(Debug, Clone, Copy)]
pub struct EditSegment {
    pub start: f64,
    pub end: f64,
    pub tangent_start: Vector,
    pub tangent_end: Vector,
}

#[derive(Debug, Clone)]
pub struct EditState {
    pub node_id: String,
    pub vertices: Vec<Vector>,
    pub segments: Vec<EditSegment>,
    pub regions: Value,
    pub selected_vertex_indices: Vec<f64>,
    pub selected_segment_indices: Vec<f64>,
    pub selected_handles: Vec<f64>,
    pub selected_regions: Vec<f64>,
    pub cut_tool: bool,
    pub hovered_handle_info: Option<(f64, String)>,
    pub hovered_region: Option<f64>,
}

fn number_list(value: Option<&Value>) -> Vec<f64> {
    value
        .and_then(Value::as_array)
        .map(|items| items.iter().filter_map(Value::as_f64).collect::<Vec<f64>>())
        .unwrap_or_default()
}

fn num(value: Option<&Value>) -> f64 {
    value.and_then(Value::as_f64).unwrap_or(0.0)
}

fn text(value: Option<&Value>) -> String {
    value.and_then(Value::as_str).unwrap_or_default().to_owned()
}

impl EditState {
    pub fn from_json(value: Option<&Value>) -> Self {
        let map = value.and_then(Value::as_object);
        let vertices = map
            .and_then(|m| m.get("vertices"))
            .and_then(Value::as_array)
            .map(|items| {
                items
                    .iter()
                    .map(|item| {
                        let entry = item.as_object();
                        Vector {
                            x: num(entry.and_then(|e| e.get("x"))),
                            y: num(entry.and_then(|e| e.get("y"))),
                        }
                    })
                    .collect()
            })
            .unwrap_or_default();
        let vector_of = |value: Option<&Value>| {
            let entry = value.and_then(Value::as_object);
            Vector {
                x: num(entry.and_then(|e| e.get("x"))),
                y: num(entry.and_then(|e| e.get("y"))),
            }
        };
        let segments = map
            .and_then(|m| m.get("segments"))
            .and_then(Value::as_array)
            .map(|items| {
                items
                    .iter()
                    .map(|item| {
                        let entry = item.as_object();
                        EditSegment {
                            start: num(entry.and_then(|e| e.get("start"))),
                            end: num(entry.and_then(|e| e.get("end"))),
                            tangent_start: vector_of(entry.and_then(|e| e.get("tangentStart"))),
                            tangent_end: vector_of(entry.and_then(|e| e.get("tangentEnd"))),
                        }
                    })
                    .collect()
            })
            .unwrap_or_default();
        let regions = map
            .and_then(|m| m.get("regions"))
            .filter(|value| value.is_array())
            .cloned()
            .unwrap_or_else(|| json!([]));
        let hovered_handle_info = map
            .and_then(|m| m.get("hoveredHandleInfo"))
            .and_then(Value::as_object)
            .map(|info| {
                (
                    num(info.get("segmentIndex")),
                    text(info.get("tangentField")),
                )
            });
        let hovered_region = map
            .and_then(|m| m.get("hoveredRegion"))
            .and_then(Value::as_f64);
        Self {
            node_id: text(map.and_then(|m| m.get("nodeId"))),
            vertices,
            segments,
            regions,
            selected_vertex_indices: number_list(map.and_then(|m| m.get("selectedVertexIndices"))),
            selected_segment_indices: number_list(
                map.and_then(|m| m.get("selectedSegmentIndices")),
            ),
            selected_handles: number_list(map.and_then(|m| m.get("selectedHandles"))),
            selected_regions: number_list(map.and_then(|m| m.get("selectedRegions"))),
            cut_tool: map
                .and_then(|m| m.get("cutTool"))
                .and_then(Value::as_bool)
                .unwrap_or(false),
            hovered_handle_info,
            hovered_region,
        }
    }

    fn network(&self, with_regions: bool) -> Value {
        let vertices: Vec<Value> = self
            .vertices
            .iter()
            .map(|vertex| json!({ "x": vertex.x, "y": vertex.y }))
            .collect();
        let segments: Vec<Value> = self
            .segments
            .iter()
            .map(|segment| {
                json!({
                    "start": segment.start,
                    "end": segment.end,
                    "tangentStart": { "x": segment.tangent_start.x, "y": segment.tangent_start.y },
                    "tangentEnd": { "x": segment.tangent_end.x, "y": segment.tangent_end.y },
                })
            })
            .collect();
        json!({
            "vertices": vertices,
            "segments": segments,
            "regions": if with_regions { self.regions.clone() } else { json!([]) },
        })
    }
}

/// A number as the marker JSON core-vector reads (`NaN`, `Infinity` and `-0` are markers).
fn js_number(value: f64) -> Value {
    if value.is_nan() {
        json!({ "$num": "NaN" })
    } else if value == f64::INFINITY {
        json!({ "$num": "Infinity" })
    } else if value == f64::NEG_INFINITY {
        json!({ "$num": "-Infinity" })
    } else if value == 0.0 && value.is_sign_negative() {
        json!({ "$num": "-0" })
    } else {
        json!(value)
    }
}

fn vertex_at(state: &EditState, index: f64) -> Option<Vector> {
    if index.fract() != 0.0 || index < 0.0 || index >= state.vertices.len() as f64 {
        return None;
    }
    state.vertices.get(index as usize).copied()
}

pub fn is_endpoint(vertex_index: f64, segments: &[EditSegment]) -> bool {
    let count = segments
        .iter()
        .filter(|segment| segment.start == vertex_index || segment.end == vertex_index)
        .count();
    count == 1
}

/// `hitTestEditVertex(editor, cx, cy)` (hit-test.ts:39).
pub fn hit_test_edit_vertex(state: &EditState, cx: f64, cy: f64, zoom: f64) -> Option<usize> {
    let iz = 1.0 / zoom;
    for (index, vertex) in state.vertices.iter().enumerate() {
        if (cx - vertex.x).hypot(cy - vertex.y) < NODE_HIT_THRESHOLD * iz {
            return Some(index);
        }
    }
    None
}

/// `hitTestEditSegment(editor, cx, cy)` (hit-test.ts:51).
pub fn hit_test_edit_segment(
    state: &EditState,
    cx: f64,
    cy: f64,
    zoom: f64,
) -> Result<Option<usize>, String> {
    let network = state.network(false);
    let hit = tsu::nearest_point_on_network(
        js_number(cx),
        js_number(cy),
        network,
        js_number(NODE_HIT_THRESHOLD / zoom),
    )?;
    let Some(index) = hit.get("segmentIndex").and_then(Value::as_f64) else {
        return Ok(None);
    };
    if index.fract() == 0.0 && index >= 0.0 {
        Ok(Some(index as usize))
    } else {
        Ok(None)
    }
}

/// `hitTestEditRegion(editor, cx, cy)` (hit-test.ts:67).
pub fn hit_test_edit_region(
    state: &EditState,
    cx: f64,
    cy: f64,
    zoom: f64,
) -> Result<Option<usize>, String> {
    let empty = state
        .regions
        .as_array()
        .is_none_or(|regions| regions.is_empty());
    if empty {
        return Ok(None);
    }
    let iz = 1.0 / zoom;
    if state
        .vertices
        .iter()
        .any(|vertex| (cx - vertex.x).hypot(cy - vertex.y) <= REGION_POINT_CLEARANCE * iz)
    {
        return Ok(None);
    }
    let network = state.network(true);
    let nearest = tsu::nearest_point_on_network(
        js_number(cx),
        js_number(cy),
        network.clone(),
        js_number(REGION_SEGMENT_CLEARANCE * iz),
    )?;
    if !nearest.is_null() {
        return Ok(None);
    }
    let region = tsu::region_at_point(
        network,
        json!({ "x": cx, "y": cy }),
        js_number((REGION_SEGMENT_CLEARANCE * iz) / 2.0),
    )?;
    Ok(region.as_f64().and_then(|index| {
        if index.fract() == 0.0 && index >= 0.0 {
            Some(index as usize)
        } else {
            None
        }
    }))
}

/// `editVerticesInRect(editor, rect)` (hit-test.ts:81).
pub fn edit_vertices_in_rect(
    state: &EditState,
    x: f64,
    y: f64,
    width: f64,
    height: f64,
) -> Vec<usize> {
    state
        .vertices
        .iter()
        .enumerate()
        .filter(|(_, vertex)| {
            vertex.x >= x && vertex.x <= x + width && vertex.y >= y && vertex.y <= y + height
        })
        .map(|(index, _)| index)
        .collect()
}

fn handle_visible_vertices(state: &EditState) -> Result<Vec<f64>, String> {
    let mut seed: Vec<f64> = state.selected_vertex_indices.clone();
    for handle_id in &state.selected_handles {
        let id = *handle_id;
        if id.fract() != 0.0 || id < 0.0 || id > 9_007_199_254_740_991.0 {
            continue;
        }
        let is_end = (id % 2.0) == 1.0;
        let segment_index = (id / 2.0).floor();
        if segment_index >= state.segments.len() as f64 {
            continue;
        }
        let segment = &state.segments[segment_index as usize];
        let vertex = if is_end { segment.end } else { segment.start };
        if !seed.contains(&vertex) {
            seed.push(vertex);
        }
    }
    let mut visible = seed.clone();
    for segment in &state.segments {
        if seed.contains(&segment.start) && !visible.contains(&segment.end) {
            visible.push(segment.end);
        }
        if seed.contains(&segment.end) && !visible.contains(&segment.start) {
            visible.push(segment.start);
        }
    }
    Ok(visible)
}

/// `hitTestEditHandle(editor, cx, cy)` (hit-test.ts:112).
pub fn hit_test_edit_handle(
    state: &EditState,
    cx: f64,
    cy: f64,
    zoom: f64,
) -> Result<Option<(usize, &'static str, usize)>, String> {
    let iz = 1.0 / zoom;
    let visible = handle_visible_vertices(state)?;
    for (si, segment) in state.segments.iter().enumerate() {
        if visible.contains(&segment.start) {
            let ts = segment.tangent_start;
            if ts.x != 0.0 || ts.y != 0.0 {
                let start =
                    vertex_at(state, segment.start).ok_or_else(|| "bad vertex".to_owned())?;
                let hx = start.x + ts.x;
                let hy = start.y + ts.y;
                if (cx - hx).hypot(cy - hy) < HANDLE_HIT_THRESHOLD_NE * iz {
                    return Ok(Some((si, "tangentStart", segment.start as usize)));
                }
            }
        }
        if visible.contains(&segment.end) {
            let te = segment.tangent_end;
            if te.x != 0.0 || te.y != 0.0 {
                let end = vertex_at(state, segment.end).ok_or_else(|| "bad vertex".to_owned())?;
                let hx = end.x + te.x;
                let hy = end.y + te.y;
                if (cx - hx).hypot(cy - hy) < HANDLE_HIT_THRESHOLD_NE * iz {
                    return Ok(Some((si, "tangentEnd", segment.end as usize)));
                }
            }
        }
    }
    Ok(None)
}

/// `resolveBendTargetHandle(es, vertexIndex, samples)` (bend.ts:37).
pub fn resolve_bend_target_handle(
    state: &EditState,
    vertex_index: f64,
    samples: &[Vector],
) -> Result<Option<(usize, &'static str)>, String> {
    if samples.is_empty() {
        return Ok(None);
    }
    let Some(vertex) = vertex_at(state, vertex_index) else {
        return Ok(None);
    };
    let vx = vertex.x;
    let vy = vertex.y;
    let mut sample_x = 0.0;
    let mut sample_y = 0.0;
    for point in samples {
        sample_x += point.x - vx;
        sample_y += point.y - vy;
    }
    let sample_len = sample_x.hypot(sample_y);
    if sample_len < 1e-6 {
        return Ok(None);
    }
    let sample_dir = (sample_x / sample_len, sample_y / sample_len);
    let mut best: Option<(usize, &'static str)> = None;
    let mut best_dot = f64::NEG_INFINITY;
    for (i, segment) in state.segments.iter().enumerate() {
        let (tangent_field, neighbor_index, tangent) = if segment.start == vertex_index {
            ("tangentStart", segment.end, segment.tangent_start)
        } else if segment.end == vertex_index {
            ("tangentEnd", segment.start, segment.tangent_end)
        } else {
            continue;
        };
        let tangent_len = tangent.x.hypot(tangent.y);
        let base = if tangent_len > 1e-6 {
            tangent
        } else {
            let neighbor =
                vertex_at(state, neighbor_index).ok_or_else(|| "bad vertex".to_owned())?;
            Vector {
                x: neighbor.x - vx,
                y: neighbor.y - vy,
            }
        };
        let base_len = base.x.hypot(base.y);
        if base_len < 1e-6 {
            continue;
        }
        let dot = (base.x / base_len) * sample_dir.0 + (base.y / base_len) * sample_dir.1;
        if dot > best_dot {
            best_dot = dot;
            best = Some((i, tangent_field));
        }
    }
    Ok(best)
}

/// `handleNodeEditDoubleClick(e, cx, cy, editor)` (double-click.ts:19): result and calls.
pub struct DoubleClickResult {
    pub result: bool,
    pub calls: Vec<Value>,
}

pub fn handle_node_edit_double_click(
    state: Option<&EditState>,
    active_tool: &str,
    cx: f64,
    cy: f64,
    zoom: f64,
    modified: bool,
) -> Result<DoubleClickResult, String> {
    let Some(state) = state else {
        return Ok(DoubleClickResult {
            result: false,
            calls: Vec::new(),
        });
    };
    if state.cut_tool || active_tool != "SELECT" {
        return Ok(DoubleClickResult {
            result: true,
            calls: Vec::new(),
        });
    }
    let mut calls = Vec::new();
    if let Some(vertex) = hit_test_edit_vertex(state, cx, cy, zoom) {
        if !modified {
            calls.push(json!(["nodeEditToggleVertexSmooth", vertex as f64]));
        }
        return Ok(DoubleClickResult {
            result: true,
            calls,
        });
    }
    if let Some(segment) = hit_test_edit_segment(state, cx, cy, zoom)?
        && modified
    {
        calls.push(json!(["nodeEditStraightenSegment", segment as f64]));
    }
    Ok(DoubleClickResult {
        result: true,
        calls,
    })
}

pub struct HoverResult {
    pub result: bool,
    pub hovered_handle_info: Option<(f64, String)>,
    pub hovered_region: Option<f64>,
    pub repaints: u32,
}

/// `updateNodeEditHover(editor, cx, cy)` (canvas/vector-input/input.ts:21).
pub fn update_node_edit_hover(
    state: Option<&mut EditState>,
    cx: f64,
    cy: f64,
    zoom: f64,
) -> Result<HoverResult, String> {
    let Some(state) = state else {
        return Ok(HoverResult {
            result: false,
            hovered_handle_info: None,
            hovered_region: None,
            repaints: 0,
        });
    };
    let hit = hit_test_edit_handle(state, cx, cy, zoom)?;
    let mut repaints = 0u32;
    match hit {
        Some((segment_index, tangent_field, _)) => {
            let changed = match &state.hovered_handle_info {
                Some((prev_segment, prev_field)) => {
                    *prev_segment != segment_index as f64 || prev_field != tangent_field
                }
                None => true,
            };
            if changed {
                state.hovered_handle_info = Some((segment_index as f64, tangent_field.to_owned()));
                repaints += 1;
            }
        }
        None => {
            if state.hovered_handle_info.is_some() {
                state.hovered_handle_info = None;
                repaints += 1;
            }
        }
    }
    let region = if hit.is_some() {
        None
    } else {
        hit_test_edit_region(state, cx, cy, zoom)?
    };
    let current_region = state.hovered_region;
    if current_region != region.map(|index| index as f64) {
        state.hovered_region = region.map(|index| index as f64);
        repaints += 1;
    }
    Ok(HoverResult {
        result: true,
        hovered_handle_info: state.hovered_handle_info.clone(),
        hovered_region: state.hovered_region,
        repaints,
    })
}

pub struct BendDragResult {
    pub locked_mode: Option<String>,
    pub drag_samples: Vec<Vector>,
    pub target_segment_index: Option<f64>,
    pub target_tangent_field: Option<String>,
    pub calls: Vec<Value>,
}

/// `handleBendHandleMove(d, cx, cy, event, editor)` (bend.ts:92).
#[expect(
    clippy::too_many_arguments,
    reason = "the handler takes the drag state and the pointer, as TS does"
)]
pub fn handle_bend_handle_move(
    state: &EditState,
    vertex_index: f64,
    start_x: f64,
    start_y: f64,
    mut locked_mode: Option<String>,
    mut drag_samples: Vec<Vector>,
    mut target_segment_index: Option<f64>,
    mut target_tangent_field: Option<String>,
    cx: f64,
    cy: f64,
    alt_key: bool,
) -> Result<BendDragResult, String> {
    let dx = cx - start_x;
    let dy = cy - start_y;
    let mut calls = Vec::new();
    if dx.hypot(dy) < 2.0 {
        return Ok(BendDragResult {
            locked_mode,
            drag_samples,
            target_segment_index,
            target_tangent_field,
            calls,
        });
    }
    if locked_mode.is_none() {
        locked_mode = Some(if alt_key { "independent" } else { "symmetric" }.to_owned());
    }
    if drag_samples.len() < 3 {
        drag_samples.push(Vector { x: cx, y: cy });
    }
    if target_segment_index.is_none()
        && drag_samples.len() >= 3
        && let Some((segment_index, tangent_field)) =
            resolve_bend_target_handle(state, vertex_index, &drag_samples)?
    {
        target_segment_index = Some(segment_index as f64);
        target_tangent_field = Some(tangent_field.to_owned());
    }
    if let (Some(segment_index), Some(tangent_field)) =
        (target_segment_index, target_tangent_field.as_deref())
    {
        calls.push(json!([
            "nodeEditBendHandle",
            vertex_index,
            dx,
            dy,
            locked_mode.as_deref() == Some("independent"),
            segment_index,
            tangent_field,
        ]));
    }
    Ok(BendDragResult {
        locked_mode,
        drag_samples,
        target_segment_index,
        target_tangent_field,
        calls,
    })
}

mod tsu {
    pub fn nearest_point_on_network(
        px: serde_json::Value,
        py: serde_json::Value,
        network: serde_json::Value,
        threshold: serde_json::Value,
    ) -> Result<serde_json::Value, String> {
        core_vector::nearest_point_on_network(px, py, network, threshold)
    }

    pub fn region_at_point(
        network: serde_json::Value,
        point: serde_json::Value,
        tolerance: serde_json::Value,
    ) -> Result<serde_json::Value, String> {
        core_vector::region_at_point(network, point, tolerance)
    }
}
