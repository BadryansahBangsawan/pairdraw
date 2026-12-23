//! `shapes/pen.ts`, `shapes/pencil.ts` and `shapes/vector.ts`: drawing a path with the pen and
//! freehand strokes with the pencil, each ending as a vector layer.
//!
//! A resumed path (`resumedPath`) continues the layer's network (`continuedNetwork`) and commits
//! into the layer in one undo step (`commitIntoLayer`).

use ferrigura_jsmath::node::hypot;
use scene_graph::matrix::{invert, map_point};
use scene_graph::scene::Graph;
use scene_graph::scene::coordinate::node_local_matrix;
use scene_graph::scene::fields::PatchExt;
use scene_graph::types::{
    Color, JsString, NodeField, NodePatch, SceneNode, Slot, decode_node_patch, encode_node,
};
use serde_json::{Value, json};
use sg_script::RecordedEvent;

use crate::text::next_numbered_name;
use crate::{Editor, R, kind};

/// `PEN_CLOSE_THRESHOLD`, `PEN_CLOSE_MIN_POINTS`, `PENCIL_TOLERANCE`, `PENCIL_STROKE_WEIGHT`.
const PEN_CLOSE_THRESHOLD: f64 = 8.0;
const PEN_CLOSE_MIN_POINTS: usize = 2;
const PENCIL_TOLERANCE: f64 = 2.5;
const PENCIL_STROKE_WEIGHT: f64 = 2.0;

type Point = (f64, f64);

/// `JSON.parse(state)` of `editorPenResume`'s state argument, with the JS SyntaxError text.
pub fn parse_pen_state(state: &str) -> R<Value> {
    serde_json::from_str(state).map_err(|_| {
        let units: Vec<u16> = state.encode_utf16().collect();
        js_json::parse_error(&units).map_or_else(
            || bad("pen state"),
            |message| format!("SyntaxError: {message}"),
        )
    })
}

fn state_object<'a>(
    value: &'a Value,
    required: &[&str],
    optional: &[&str],
) -> Option<&'a serde_json::Map<String, Value>> {
    let object = value.as_object()?;
    for key in object.keys() {
        if !required.contains(&key.as_str()) && !optional.contains(&key.as_str()) {
            return None;
        }
    }
    for key in required {
        if !object.contains_key(*key) {
            return None;
        }
    }
    Some(object)
}

fn state_vector(value: &Value) -> bool {
    state_object(value, &["x", "y"], &[]).is_some_and(|object| {
        object.get("x").and_then(Value::as_f64).is_some()
            && object.get("y").and_then(Value::as_f64).is_some()
    })
}

fn state_vertex(value: &Value) -> bool {
    let Some(object) = state_object(
        value,
        &["x", "y"],
        &["strokeCap", "strokeJoin", "cornerRadius", "handleMirroring"],
    ) else {
        return false;
    };
    if object.get("x").and_then(Value::as_f64).is_none()
        || object.get("y").and_then(Value::as_f64).is_none()
    {
        return false;
    }
    if let Some(value) = object.get("strokeCap")
        && !value.is_string()
    {
        return false;
    }
    if let Some(value) = object.get("strokeJoin")
        && !value.is_string()
    {
        return false;
    }
    if let Some(value) = object.get("cornerRadius")
        && value.as_f64().is_none()
    {
        return false;
    }
    if let Some(value) = object.get("handleMirroring")
        && !matches!(value.as_str(), Some("NONE" | "ANGLE" | "ANGLE_AND_LENGTH"))
    {
        return false;
    }
    true
}

fn state_int(value: &Value) -> Option<f64> {
    let value = value.as_f64()?;
    (value.is_finite() && value.fract() == 0.0).then_some(value)
}

fn state_index(value: &Value, len: usize) -> bool {
    state_int(value).is_some_and(|index| index >= 0.0 && index < len as f64)
}

fn state_segment(value: &Value, vertex_len: usize) -> bool {
    let Some(object) = state_object(value, &["start", "end", "tangentStart", "tangentEnd"], &[])
    else {
        return false;
    };
    state_index(object.get("start").unwrap_or(&Value::Null), vertex_len)
        && state_index(object.get("end").unwrap_or(&Value::Null), vertex_len)
        && state_vector(object.get("tangentStart").unwrap_or(&Value::Null))
        && state_vector(object.get("tangentEnd").unwrap_or(&Value::Null))
}

fn state_network(value: &Value) -> Option<(usize, usize)> {
    let object = state_object(value, &["vertices", "segments", "regions"], &[])?;
    let vertices = object.get("vertices")?.as_array()?;
    let segments = object.get("segments")?.as_array()?;
    let regions = object.get("regions")?.as_array()?;
    if !vertices.iter().all(state_vertex) {
        return None;
    }
    if !segments
        .iter()
        .all(|segment| state_segment(segment, vertices.len()))
    {
        return None;
    }
    for region in regions {
        let object = state_object(region, &["windingRule", "loops"], &[])?;
        if !matches!(
            object.get("windingRule").and_then(Value::as_str),
            Some("NONZERO" | "EVENODD")
        ) {
            return None;
        }
        let loops = object.get("loops")?.as_array()?;
        for segment_loop in loops {
            let segment_loop = segment_loop.as_array()?;
            if !segment_loop
                .iter()
                .all(|index| state_index(index, segments.len()))
            {
                return None;
            }
        }
    }
    Some((vertices.len(), segments.len()))
}

/// The `ResumedPath` + pen chain shape `editorPenResume` accepts; malformed state is an invalid
/// operation, never started editor work (`InvalidOp: "state" is malformed`).
pub fn valid_pen_state(state: &Value) -> bool {
    let Some(object) = state_object(state, &["nodeId", "vertices", "segments", "path"], &[]) else {
        return false;
    };
    if object.get("nodeId").and_then(Value::as_str).is_none() {
        return false;
    }
    let Some(vertices) = object.get("vertices").and_then(Value::as_array) else {
        return false;
    };
    let Some(segments) = object.get("segments").and_then(Value::as_array) else {
        return false;
    };
    if !vertices.iter().all(state_vertex)
        || !segments
            .iter()
            .all(|segment| state_segment(segment, vertices.len()))
    {
        return false;
    }
    let Some(path) = object.get("path") else {
        return false;
    };
    let Some(path_object) = state_object(path, &["network", "vertices", "segments"], &[]) else {
        return false;
    };
    let Some(network) = path_object.get("network") else {
        return false;
    };
    let Some((vertex_count, segment_count)) = state_network(network) else {
        return false;
    };
    let Some(path_vertices) = path_object.get("vertices").and_then(Value::as_array) else {
        return false;
    };
    if !path_vertices
        .iter()
        .all(|index| state_index(index, vertex_count))
    {
        return false;
    }
    let Some(path_segments) = path_object.get("segments").and_then(Value::as_array) else {
        return false;
    };
    path_segments.iter().all(|segment| {
        let Some(object) = state_object(segment, &["index", "reversed"], &[]) else {
            return false;
        };
        state_index(object.get("index").unwrap_or(&Value::Null), segment_count)
            && object.get("reversed").is_some_and(Value::is_boolean)
    })
}

/// What `penSetDragTangent` reads of its options (`PenDragOptions`).
#[derive(Clone, Copy, Debug, Default)]
pub struct PenDragOptions {
    pub keep_opposite: Option<bool>,
    pub constrain_to_opposite: bool,
    /// `oppositeTangent`: `Some(None)` for an explicit `null`.
    pub opposite_tangent: Option<Option<Point>>,
}

/// A point of the path the pen is drawing.
#[derive(Clone, Debug)]
pub struct Vertex {
    pub x: f64,
    pub y: f64,
    handle_mirroring: Option<&'static str>,
}

/// A line or curve of the path the pen is drawing, between two of its points.
#[derive(Clone, Debug)]
pub struct Segment {
    pub start: usize,
    pub end: usize,
    pub tangent_start: Point,
    pub tangent_end: Point,
}

/// The path a continued pen draws on (`ResumedPath` in `packages/core/src/editor/types.ts`).
#[derive(Clone, Debug)]
struct ResumedPath {
    network: Value,
    /// Each chain vertex's index in `network`; a point drawn after resuming has none.
    vertices: Vec<usize>,
    /// Each chain segment's index in `network`, and whether the chain runs it end to start.
    segments: Vec<(usize, bool)>,
}

/// The layer a resumed path came from, with the style a new layer keeps when the commit cannot
/// join it (`resumingNodeId`, `resumedFills`, `resumedStrokes`).
#[derive(Clone, Debug)]
struct ResumedPen {
    path: ResumedPath,
    node_id: JsString,
    style: NodePatch,
}

/// The path the pen is drawing (`penState`).
#[derive(Clone, Debug)]
pub struct PenState {
    pub vertices: Vec<Vertex>,
    pub segments: Vec<Segment>,
    pub drag_tangent: Option<Point>,
    pub opposite_drag_tangent: Option<Point>,
    pub closing_start_tangent: Option<Point>,
    pub pending_close: bool,
    pub closing_to_first: bool,
    /// Where the next click puts a point (`penCursorX`, `penCursorY`), while the pointer hovers.
    pub cursor: Option<Point>,
    resumed: Option<ResumedPen>,
}

/// The colour and weight the live pencil stroke shows (`pencilState.preview`).
#[derive(Clone, Debug, PartialEq)]
pub struct PencilPreview {
    pub color: Color,
    pub weight: f64,
}

/// The stroke the pencil is drawing (`pencilState`).
#[derive(Clone, Debug)]
pub struct PencilState {
    points: Vec<Point>,
    straight_from: Option<usize>,
    preview: PencilPreview,
}

/// The style the last pencil layer was restyled to (`remembered`).
#[derive(Clone, Debug)]
pub struct PencilStyle(Vec<NodeField>);

/// `projectTangentToAxis(active, opposite)`.
fn project_tangent_to_axis(active: Point, opposite: Point) -> Point {
    let axis = (-opposite.0, -opposite.1);
    let axis_len = hypot(axis.0, axis.1);
    if axis_len <= 1e-6 {
        return active;
    }
    let dir = (axis.0 / axis_len, axis.1 / axis_len);
    let len = super::align::js_max(0.0, active.0 * dir.0 + active.1 * dir.1);
    (dir.0 * len, dir.1 * len)
}

fn vertex_json(v: &Vertex) -> Value {
    match v.handle_mirroring {
        Some(m) => json!({ "x": v.x, "y": v.y, "handleMirroring": m }),
        None => json!({ "x": v.x, "y": v.y }),
    }
}

fn segment_json(s: &Segment) -> Value {
    json!({
        "start": s.start,
        "end": s.end,
        "tangentStart": { "x": s.tangent_start.0, "y": s.tangent_start.1 },
        "tangentEnd": { "x": s.tangent_end.0, "y": s.tangent_end.1 },
    })
}

fn bad(what: &str) -> String {
    format!("Error: {what}")
}

/// A number as the marker JSON writes it: a non-finite one is `{"$num": "Infinity"}` and the like.
fn marked(x: f64) -> Value {
    if x.is_finite() {
        json!(x)
    } else if x.is_nan() {
        json!({ "$num": "NaN" })
    } else if x > 0.0 {
        json!({ "$num": "Infinity" })
    } else {
        json!({ "$num": "-Infinity" })
    }
}

fn number(value: &Value, key: &str) -> R<f64> {
    let found = value.get(key);
    found
        .and_then(Value::as_f64)
        .or_else(|| match found?.get("$num")?.as_str()? {
            "NaN" => Some(f64::NAN),
            "Infinity" => Some(f64::INFINITY),
            "-Infinity" => Some(f64::NEG_INFINITY),
            _ => None,
        })
        .ok_or_else(|| bad("vector bounds"))
}

impl Editor {
    // --- vector.ts --------------------------------------------------------------------------

    /// `createVectorFromNetwork(ctx, createShape, network, style, parentId)`: `network` is in
    /// canvas coordinates and the layer is placed at its bounds in `parent`.
    fn create_vector_from_network(
        &mut self,
        g: &mut Graph,
        network: Value,
        mut style: NodePatch,
        parent: Option<&JsString>,
    ) -> R<JsString> {
        let local = in_parent_space(g, network, parent)?;
        let bounds = core_vector::compute_accurate_bounds(local.clone())?;
        let (bx, by) = (number(&bounds, "x")?, number(&bounds, "y")?);
        let shift = |v: &Value| -> R<Value> {
            let mut moved = v.clone();
            if let Some(map) = moved.as_object_mut() {
                map.insert("x".to_owned(), marked(number(v, "x")? - bx));
                map.insert("y".to_owned(), marked(number(v, "y")? - by));
            }
            Ok(moved)
        };
        let vertices = local
            .get("vertices")
            .and_then(Value::as_array)
            .ok_or_else(|| bad("vector network"))?
            .iter()
            .map(shift)
            .collect::<R<Vec<_>>>()?;
        let network = json!({
            "vertices": vertices,
            "segments": local.get("segments").cloned().unwrap_or(json!([])),
            "regions": local.get("regions").cloned().unwrap_or(json!([])),
        });
        let id = self.create_shape(
            g,
            "VECTOR",
            bx,
            by,
            number(&bounds, "width")?,
            number(&bounds, "height")?,
            parent,
            None,
        )?;
        let network = decode_node_patch(&json!({ "vectorNetwork": network }).to_string())?;
        for field in network.0 {
            style.put(field);
        }
        g.update_node(&id, style)?;
        Ok(id)
    }

    // --- pen.ts -----------------------------------------------------------------------------

    /// Whether the pen is drawing a path (`state.penState`).
    pub fn pen_active(&self) -> bool {
        self.e5.pen.is_some()
    }

    /// The path the pen is drawing (`state.penState`), for the overlay that shows it.
    pub fn pen_state(&self) -> Option<&PenState> {
        self.e5.pen.as_ref()
    }

    /// `state.penCursorX` and `state.penCursorY`.
    pub fn pen_set_cursor(&mut self, cursor: Option<(f64, f64)>) {
        if let Some(ps) = self.e5.pen.as_mut() {
            ps.cursor = cursor;
        }
    }

    /// Exchanges the path the pen is drawing with `other`: every view keeps its own
    /// (`EditorViewState.penState`).
    pub fn swap_pen(&mut self, other: &mut Option<PenState>) {
        std::mem::swap(&mut self.e5.pen, other);
    }

    /// The vertices the pen's next point lines up with (`penSnapVertices`): the resumed path's
    /// and the path's own, or none while the pen is idle.
    pub fn pen_snap_vertices(&self) -> Vec<(f64, f64)> {
        let Some(ps) = &self.e5.pen else {
            return Vec::new();
        };
        let mut out: Vec<(f64, f64)> = ps
            .resumed
            .as_ref()
            .and_then(|r| r.path.network.get("vertices"))
            .and_then(Value::as_array)
            .map(|vertices| {
                vertices
                    .iter()
                    .filter_map(|v| Some((v.get("x")?.as_f64()?, v.get("y")?.as_f64()?)))
                    .collect()
            })
            .unwrap_or_default();
        out.extend(ps.vertices.iter().map(|v| (v.x, v.y)));
        out
    }

    /// The pen's vertex count, its first vertex and whether it waits to close
    /// (`penState.vertices`, `penState.pendingClose`).
    pub fn pen_shape(&self) -> Option<(usize, (f64, f64), bool)> {
        let ps = self.e5.pen.as_ref()?;
        let first = ps.vertices.first()?;
        Some((ps.vertices.len(), (first.x, first.y), ps.pending_close))
    }

    /// `getPenAnchor(penState)` (`pen/drag.ts:25`): the vertex a drag shapes.
    pub fn pen_anchor(&self) -> Option<(f64, f64)> {
        let ps = self.e5.pen.as_ref()?;
        let closing = ps.pending_close && ps.vertices.len() > 2;
        let v = if closing {
            ps.vertices.first()?
        } else {
            ps.vertices.last()?
        };
        Some((v.x, v.y))
    }

    /// `getClosingOpposite(penState)` (`pen/drag.ts:61`).
    pub fn pen_closing_opposite(&self) -> Option<(f64, f64)> {
        let ps = self.e5.pen.as_ref()?;
        let first = ps.segments.first()?;
        if !ps.pending_close {
            return None;
        }
        if first.start == 0 {
            return Some(first.tangent_start);
        }
        if first.end == 0 {
            return Some(first.tangent_end);
        }
        None
    }

    /// `freezeOppositeTangent(penState, closingOpposite)` (`pen/drag.ts:75`).
    pub fn pen_frozen_opposite(&self, closing_opposite: Option<(f64, f64)>) -> Option<(f64, f64)> {
        if closing_opposite.is_some() {
            return closing_opposite;
        }
        let ps = self.e5.pen.as_ref()?;
        ps.segments.last().map(|s| s.tangent_end)
    }

    /// The pencil stroke's points (`state.pencilState.points`).
    pub fn pencil_points(&self) -> Vec<(f64, f64)> {
        self.e5
            .pencil
            .as_ref()
            .map(|p| p.points.clone())
            .unwrap_or_default()
    }

    /// `pencilState.preview`: what the in-progress pencil stroke shows, set at `pencilBegin`.
    pub fn pencil_preview(&self) -> Option<PencilPreview> {
        self.e5.pencil.as_ref().map(|p| p.preview.clone())
    }

    /// `penAddVertex(x, y)`.
    pub fn pen_add_vertex(&mut self, x: f64, y: f64) {
        let Some(ps) = self.e5.pen.as_mut() else {
            self.e5.pen = Some(PenState {
                vertices: vec![Vertex {
                    x,
                    y,
                    handle_mirroring: None,
                }],
                segments: Vec::new(),
                drag_tangent: None,
                opposite_drag_tangent: None,
                closing_start_tangent: None,
                pending_close: false,
                closing_to_first: false,
                cursor: None,
                resumed: None,
            });
            self.request_render();
            return;
        };
        let prev = ps.vertices.len() - 1;
        ps.vertices.push(Vertex {
            x,
            y,
            handle_mirroring: None,
        });
        let new = ps.vertices.len() - 1;
        ps.segments.push(Segment {
            start: prev,
            end: new,
            tangent_start: ps.drag_tangent.unwrap_or((0.0, 0.0)),
            tangent_end: (0.0, 0.0),
        });
        ps.drag_tangent = None;
        ps.opposite_drag_tangent = None;
        ps.closing_start_tangent = None;
        ps.pending_close = false;
        self.request_render();
    }

    /// `penSetDragTangent(tx, ty, options)`.
    pub fn pen_set_drag_tangent(&mut self, tx: f64, ty: f64, options: PenDragOptions) {
        let Some(ps) = self.e5.pen.as_mut() else {
            return;
        };
        let mut active = (tx, ty);
        let closing = ps.pending_close && ps.vertices.len() > 2;
        let anchor = if closing { 0 } else { ps.vertices.len() - 1 };
        let last = ps.segments.len().checked_sub(1);
        let opposite = match options.opposite_tangent {
            Some(Some(t)) => t,
            _ => ps
                .opposite_drag_tangent
                .or_else(|| last.map(|i| ps.segments[i].tangent_end))
                .unwrap_or((-tx, -ty)),
        };
        if options.constrain_to_opposite {
            active = project_tangent_to_axis(active, opposite);
        }
        ps.drag_tangent = Some(active);
        if options.keep_opposite.unwrap_or(closing) {
            ps.opposite_drag_tangent = Some(opposite);
            apply_anchor_tangent(ps, opposite, closing);
            ps.vertices[anchor].handle_mirroring = Some(if options.constrain_to_opposite {
                "ANGLE"
            } else {
                "NONE"
            });
        } else {
            let symmetric = (-active.0, -active.1);
            ps.opposite_drag_tangent = Some(symmetric);
            apply_anchor_tangent(ps, symmetric, closing);
            ps.vertices[anchor].handle_mirroring = Some("ANGLE_AND_LENGTH");
        }
        self.request_render();
    }

    /// `penSetClosingToFirst(closing)`.
    pub fn pen_set_closing_to_first(&mut self, closing: bool) {
        let Some(ps) = self.e5.pen.as_mut() else {
            return;
        };
        ps.closing_to_first = closing;
        self.request_render();
    }

    /// `penSetPendingClose(closing)`.
    pub fn pen_set_pending_close(&mut self, closing: bool) {
        let Some(ps) = self.e5.pen.as_mut() else {
            return;
        };
        if ps.pending_close == closing {
            self.request_repaint();
            return;
        }
        if closing {
            ps.closing_start_tangent = ps.drag_tangent;
            ps.drag_tangent = None;
        } else {
            ps.drag_tangent = ps.closing_start_tangent.take();
        }
        ps.opposite_drag_tangent = None;
        ps.pending_close = closing;
        self.request_repaint();
    }

    /// `penSetKnotPosition(x, y)`.
    pub fn pen_set_knot_position(&mut self, x: f64, y: f64) {
        let Some(ps) = self.e5.pen.as_mut() else {
            return;
        };
        let closing = ps.pending_close && ps.vertices.len() > 2;
        let anchor = if closing { 0 } else { ps.vertices.len() - 1 };
        ps.vertices[anchor].x = x;
        ps.vertices[anchor].y = y;
        self.request_render();
    }

    /// The pen a resumed path starts from (`createResumedPenState` in
    /// `src/app/editor/pen/resume.ts`): the chain, the path it continues and the layer's style.
    pub fn pen_resume(&mut self, g: &Graph, state: &str) -> R<()> {
        let state = parse_pen_state(state)?;
        let node_id = JsString(
            state
                .get("nodeId")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .encode_utf16()
                .collect(),
        );
        let Some(node) = g.node(&node_id) else {
            return Err("InvalidOp: \"nodeId\" names no layer".to_owned());
        };
        let vertices = state
            .get("vertices")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default()
            .iter()
            .map(|vertex| {
                Ok(Vertex {
                    x: number(vertex, "x")?,
                    y: number(vertex, "y")?,
                    handle_mirroring: None,
                })
            })
            .collect::<R<Vec<_>>>()?;
        let segments = state
            .get("segments")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default()
            .iter()
            .map(|segment| {
                let point = |key: &str| {
                    let tangent = segment.get(key).cloned().unwrap_or(json!({}));
                    Ok::<Point, String>((number(&tangent, "x")?, number(&tangent, "y")?))
                };
                Ok(Segment {
                    start: number(segment, "start")? as usize,
                    end: number(segment, "end")? as usize,
                    tangent_start: point("tangentStart")?,
                    tangent_end: point("tangentEnd")?,
                })
            })
            .collect::<R<Vec<_>>>()?;
        let path = state.get("path").cloned().unwrap_or(json!({}));
        let path_vertices = path
            .get("vertices")
            .and_then(Value::as_array)
            .map(|list| {
                list.iter()
                    .filter_map(Value::as_u64)
                    .map(|index| index as usize)
                    .collect()
            })
            .unwrap_or_default();
        let path_segments = path
            .get("segments")
            .and_then(Value::as_array)
            .map(|list| {
                list.iter()
                    .filter_map(|segment| {
                        Some((
                            segment.get("index")?.as_u64()? as usize,
                            segment.get("reversed")?.as_bool()?,
                        ))
                    })
                    .collect()
            })
            .unwrap_or_default();
        let mut style = NodePatch(vec![NodeField::Name(Slot::Value(JsString::from("Vector")))]);
        style.0.push(NodeField::Fills(Slot::Value(
            node.fills.value().cloned().unwrap_or_default(),
        )));
        style.0.push(NodeField::Strokes(Slot::Value(
            node.strokes.value().cloned().unwrap_or_default(),
        )));
        self.e5.pen = Some(PenState {
            vertices,
            segments,
            drag_tangent: None,
            opposite_drag_tangent: None,
            closing_start_tangent: None,
            pending_close: false,
            closing_to_first: false,
            cursor: None,
            resumed: Some(ResumedPen {
                path: ResumedPath {
                    network: path.get("network").cloned().unwrap_or(json!({})),
                    vertices: path_vertices,
                    segments: path_segments,
                },
                node_id,
                style,
            }),
        });
        Ok(())
    }

    /// `penCommit(closed)`.
    pub fn pen_commit(&mut self, g: &mut Graph, closed: bool) -> R<()> {
        let Some(mut ps) = self.e5.pen.clone().filter(|p| p.vertices.len() >= 2) else {
            self.e5.pen = None;
            return Ok(());
        };
        if closed && ps.vertices.len() >= PEN_CLOSE_MIN_POINTS {
            let prev = ps.vertices.len() - 1;
            // A press on the first point moves the last vertex's outgoing handle to
            // `closing_start_tangent` while `drag_tangent` tracks any handle pulled on the first
            // point; closing without a drag arrives straight into vertex 0.
            let start = if ps.pending_close {
                ps.closing_start_tangent
            } else {
                ps.drag_tangent
            };
            let end_drag = if ps.pending_close {
                ps.drag_tangent
            } else {
                None
            };
            let negate = |v: f64| if v == 0.0 { 0.0 } else { -v };
            ps.segments.push(Segment {
                start: prev,
                end: 0,
                tangent_start: start.unwrap_or((0.0, 0.0)),
                tangent_end: end_drag.map_or((0.0, 0.0), |d| (negate(d.0), negate(d.1))),
            });
        }
        let regions = if closed {
            let loop_: Vec<usize> = (0..ps.segments.len()).collect();
            json!([{ "windingRule": "NONZERO", "loops": [loop_] }])
        } else {
            json!([])
        };
        let chain = json!({
            "vertices": ps.vertices.iter().map(vertex_json).collect::<Vec<_>>(),
            "segments": ps.segments.iter().map(segment_json).collect::<Vec<_>>(),
            "regions": regions,
        });
        // A continued path writes the layer it came from (`continuedNetwork`) unless that layer
        // is gone or is not a vector; the new layer then keeps the chain and the resumed style.
        let continued = match &ps.resumed {
            Some(resumed) => Some(continued_network(
                &resumed.path,
                &ps.vertices,
                &ps.segments,
                closed,
            )?),
            None => None,
        };
        if let (Some(network), Some(resumed)) = (&continued, &ps.resumed)
            && let Some(node) = g.node(&resumed.node_id).cloned()
            && kind(&node) == "VECTOR"
            && self.commit_into_layer(g, &node, network)?
        {
            self.finish_path();
            return Ok(());
        }
        let style = match &ps.resumed {
            Some(resumed) => resumed.style.clone(),
            None => decode_node_patch(
                r#"{"name":"Vector","fills":[],"strokes":[{"type":"SOLID","color":{"r":0,"g":0,"b":0,"a":1},"weight":2,"opacity":1,"visible":true,"align":"CENTER"}]}"#,
            )?,
        };
        let id = self.create_vector_from_network(g, chain, style, None)?;
        self.set_selected_ids(vec![id]);
        self.finish_path();
        Ok(())
    }

    /// `commitIntoLayer(node, network)` (pen.ts:267): the layer keeps its name, place and style
    /// and takes the new path in one undo step; equal counts mean nothing was drawn.
    fn commit_into_layer(&mut self, g: &mut Graph, node: &SceneNode, network: &Value) -> R<bool> {
        let count = |key: &str| {
            network
                .get(key)
                .and_then(Value::as_array)
                .map_or(0, Vec::len)
        };
        let unchanged = node
            .vector_network
            .value()
            .and_then(|before| before.as_ref())
            .is_some_and(|before| {
                before.vertices.len() == count("vertices")
                    && before.segments.len() == count("segments")
                    && before.regions.len() == count("regions")
            });
        let id = node.id.value().cloned().unwrap_or_default();
        if !unchanged {
            let Some(changes) = vector_changes_from_page_path(g, node, network)? else {
                return Ok(false);
            };
            self.update_node_with_undo(g, &id, &changes, JsString::from("Edit vector"))?;
        }
        self.set_selected_ids(vec![id]);
        Ok(true)
    }

    fn finish_path(&mut self) {
        self.e5.pen = None;
        self.set_active_tool("SELECT");
        self.request_render();
    }

    /// `penCancel()`.
    pub fn pen_cancel(&mut self) {
        self.e5.pen = None;
        self.set_active_tool("SELECT");
        self.request_render();
    }

    // --- pencil.ts --------------------------------------------------------------------------

    /// `pencilBegin(x, y)`.
    pub fn pencil_begin(&mut self, x: f64, y: f64) {
        let preview = self.pencil_preview_at_begin();
        self.e5.pencil = Some(PencilState {
            points: vec![(x, y)],
            straight_from: None,
            preview,
        });
        self.request_repaint();
    }

    /// The preview style `pencilBegin` takes: the first visible stroke of the remembered style,
    /// else readable foreground over the page colour, with the default pencil weight.
    fn pencil_preview_at_begin(&self) -> PencilPreview {
        let page = self.e3.page_color.clone().unwrap_or(Color {
            r: 0.96,
            g: 0.96,
            b: 0.96,
            a: 1.0,
        });
        let fallback_color = pencil_readable_foreground(&page);
        if let Some(PencilStyle(fields)) = &self.e5.pencil_style {
            for field in fields {
                if let NodeField::Strokes(Slot::Value(strokes)) = field
                    && let Some(stroke) = strokes.iter().find(|s| s.visible)
                {
                    return PencilPreview {
                        color: stroke.color.clone(),
                        weight: stroke.weight,
                    };
                }
            }
        }
        PencilPreview {
            color: fallback_color,
            weight: PENCIL_STROKE_WEIGHT,
        }
    }

    /// `pencilAddPoint(x, y, straight)`: while `straight`, the stroke runs from where Shift was
    /// pressed along an axis.
    pub fn pencil_add_point(&mut self, x: f64, y: f64, straight: bool) {
        let Some(pencil) = self.e5.pencil.as_mut() else {
            return;
        };
        if straight {
            let from = *pencil
                .straight_from
                .get_or_insert(pencil.points.len().saturating_sub(1));
            let anchor = pencil.points.get(from).copied().unwrap_or((x, y));
            pencil.points.truncate(from + 1);
            // The horizontal or vertical line through the anchor, whichever is nearer.
            pencil
                .points
                .push(if (x - anchor.0).abs() >= (y - anchor.1).abs() {
                    (x, anchor.1)
                } else {
                    (anchor.0, y)
                });
        } else {
            pencil.straight_from = None;
            pencil.points.push((x, y));
        }
        self.request_repaint();
    }

    /// `pencilCancel()`.
    pub fn pencil_cancel(&mut self) {
        self.e5.pencil = None;
        self.request_repaint();
    }

    /// `pencilCommit(parentId)`: the stroke as a vector layer, or `None` for a press without
    /// movement.
    pub fn pencil_commit(
        &mut self,
        g: &mut Graph,
        parent: Option<&JsString>,
    ) -> R<Option<JsString>> {
        let points = self.e5.pencil.take().map(|p| p.points).unwrap_or_default();
        let zoom = self.view.place.zoom;
        let ends = match (points.first(), points.last()) {
            (Some(first), Some(last)) => hypot(last.0 - first.0, last.1 - first.1) * zoom,
            _ => 0.0,
        };
        let tolerance = PENCIL_TOLERANCE / zoom;
        let samples = json!(
            points
                .iter()
                .map(|p| json!({ "x": p.0, "y": p.1 }))
                .collect::<Vec<_>>()
        );
        let mut controls =
            core_vector::simplify_freehand(samples.clone(), json!(tolerance), json!(false))?;
        let count = |v: &Value| v.as_array().map_or(0, Vec::len);
        let closed = count(&controls) > 3 && ends <= PEN_CLOSE_THRESHOLD;
        if closed {
            controls = core_vector::simplify_freehand(samples, json!(tolerance), json!(true))?;
        }
        if count(&controls) < 2 {
            self.request_repaint();
            return Ok(None);
        }
        let page = parent
            .cloned()
            .unwrap_or_else(|| self.state.current_page_id.clone());
        let mut style = self.pencil_stroke_style(g, parent)?;
        style.put(NodeField::Name(Slot::Value(next_numbered_name(
            g, &page, "Vector",
        ))));
        for field in decode_node_patch(r#"{"fills":[]}"#)?.0 {
            style.put(field);
        }
        let network = core_vector::freehand_network(controls, json!(closed))?;
        let id = self.create_vector_from_network(g, network, style, parent)?;
        self.e5.pencil_last = Some(id.clone());
        self.e5.pencil_created = Some(id.clone());
        self.set_selected_ids(Vec::new());
        self.request_render();
        Ok(Some(id))
    }

    /// `state.pageColor`: the current page's colour, or the last remembered one when it is gone.
    fn pencil_page_color(&self, g: &Graph) -> R<Color> {
        match (
            g.node(&self.state.current_page_id),
            self.e3.page_color.clone(),
        ) {
            (None, Some(color)) => Ok(color),
            (page, _) => crate::e3::pages::page_color(page),
        }
    }

    /// Remembers the last pencil layer's style after an update to it that changed its style,
    /// as the `node:updated` listener does for the canvas-input driver.
    pub fn observe_pencil_style_update(&mut self, g: &Graph, id: &JsString, changes: &NodePatch) {
        let Some(last) = self.e5.pencil_last.clone() else {
            return;
        };
        if *id != last
            || !["strokes", "strokeCap", "strokeJoin"]
                .iter()
                .any(|f| changes.has(f))
        {
            return;
        }
        if let Some(node) = g.node(id) {
            self.remember_pencil_style(node);
        }
    }

    fn remember_pencil_style(&mut self, node: &SceneNode) {
        let mut fields = Vec::new();
        if let Some(s) = node.strokes.value() {
            fields.push(NodeField::Strokes(Slot::Value(s.clone())));
        }
        if let Some(c) = node.stroke_cap.value() {
            fields.push(NodeField::Strokecap(Slot::Value(*c)));
        }
        if let Some(j) = node.stroke_join.value() {
            fields.push(NodeField::Strokejoin(Slot::Value(*j)));
        }
        self.e5.pencil_style = Some(PencilStyle(fields));
    }

    /// `strokeStyle(parentId)`: what the last restyled pencil layer wore, else colours that
    /// contrast with what the stroke is drawn on.
    fn pencil_stroke_style(&self, g: &Graph, parent: Option<&JsString>) -> R<NodePatch> {
        if let Some(PencilStyle(fields)) = &self.e5.pencil_style {
            return Ok(NodePatch(fields.clone()));
        }
        let page_color = self.pencil_page_color(g)?;
        let page = pencil_color_json(&page_color);
        let fill = parent
            .and_then(|id| g.node(id))
            .and_then(|n| n.fills.value())
            .and_then(|fills| {
                fills
                    .iter()
                    .rfind(|p| p.visible && p.type_.as_str() == "SOLID")
            });
        let background = match fill {
            Some(f) => sg_color::composite_over(
                json!({ "r": f.color.r, "g": f.color.g, "b": f.color.b, "a": f.color.a }),
                page,
                json!(f.color.a * f.opacity),
            )?,
            None => page,
        };
        let color = sg_color::readable_foreground(background)?;
        decode_node_patch(
            &json!({
                "strokes": [{
                    "type": "SOLID",
                    "color": color,
                    "weight": PENCIL_STROKE_WEIGHT,
                    "opacity": 1,
                    "visible": true,
                    "align": "CENTER",
                }],
                "strokeCap": "ROUND",
                "strokeJoin": "ROUND",
            })
            .to_string(),
        )
    }

    /// The `node:updated` subscription of `createPencilActions`: restyling the last pencil layer
    /// makes its strokes, cap and join the pencil's from then on.
    pub(crate) fn observe_pencil_style(&mut self, events: &[RecordedEvent]) {
        let Some(last) = self.e5.pencil_last.clone() else {
            return;
        };
        // The commit's own creation event names the node `lastNodeId` was set to during the op;
        // TS's listener ran before that, so it did not remember the stroke it just made.
        let created = self.e5.pencil_created.take();
        for recorded in events {
            let scene_graph::scene::NodeEvent::Updated(id, changes) = &recorded.event else {
                continue;
            };
            if *id != last
                || created.as_ref() == Some(id)
                || !["strokes", "strokeCap", "strokeJoin"]
                    .iter()
                    .any(|f| changes.has(f))
            {
                continue;
            }
            if let Some(Some(node)) = &recorded.after_op {
                let mut fields = Vec::new();
                if let Some(s) = node.strokes.value() {
                    fields.push(NodeField::Strokes(Slot::Value(s.clone())));
                }
                if let Some(c) = node.stroke_cap.value() {
                    fields.push(NodeField::Strokecap(Slot::Value(*c)));
                }
                if let Some(j) = node.stroke_join.value() {
                    fields.push(NodeField::Strokejoin(Slot::Value(*j)));
                }
                self.e5.pencil_style = Some(PencilStyle(fields));
            }
        }
    }

    /// Read-only mode drops a pen or pencil stroke, a gradient edit and an image edit in progress (`endEdits`); the tool change and
    /// renders its cancels ask for are `set_read_only`'s.
    pub(crate) fn drop_pen_and_pencil(&mut self) {
        self.e5.pen = None;
        self.e5.pencil = None;
        self.e5.image_edit = None;
        self.e5.gradient_edit = None;
    }
}

/// A page colour as the JSON colour helpers take it.
fn pencil_color_json(color: &Color) -> Value {
    json!({ "r": color.r, "g": color.g, "b": color.b, "a": color.a })
}

/// `readableForeground(pageColor)`, as a `Color`.
fn pencil_readable_foreground(page: &Color) -> Color {
    let value = sg_color::readable_foreground(pencil_color_json(page))
        .unwrap_or_else(|_| json!({ "r": 0, "g": 0, "b": 0, "a": 1 }));
    let channel =
        |key: &str, fallback: f64| value.get(key).and_then(Value::as_f64).unwrap_or(fallback);
    Color {
        r: channel("r", 0.0),
        g: channel("g", 0.0),
        b: channel("b", 0.0),
        a: channel("a", 1.0),
    }
}

/// `applyAnchorTangent(tangent, isClosing, firstSeg, lastSeg)`.
fn apply_anchor_tangent(ps: &mut PenState, tangent: Point, closing: bool) {
    if closing {
        if let Some(first) = ps.segments.first_mut() {
            if first.start == 0 {
                first.tangent_start = tangent;
            } else if first.end == 0 {
                first.tangent_end = tangent;
            }
        }
    } else if let Some(last) = ps.segments.last_mut() {
        last.tangent_end = tangent;
    }
}

/// `continuedNetwork(resumed, vertices, segments, closed)` (pen.ts:64): the resumed layer's
/// network with the walked vertices and segments replaced and the new ones appended.
fn continued_network(
    resumed: &ResumedPath,
    vertices: &[Vertex],
    segments: &[Segment],
    closed: bool,
) -> R<Value> {
    let mut network = resumed.network.clone();
    let mut vertex_index: Vec<usize> = Vec::with_capacity(vertices.len());
    {
        let list = network
            .get_mut("vertices")
            .and_then(Value::as_array_mut)
            .ok_or_else(|| bad("vector network"))?;
        for (i, vertex) in vertices.iter().enumerate() {
            match resumed.vertices.get(i).copied() {
                Some(index) if index < list.len() => {
                    list[index] = vertex_json(vertex);
                    vertex_index.push(index);
                }
                _ => {
                    list.push(vertex_json(vertex));
                    vertex_index.push(list.len() - 1);
                }
            }
        }
    }
    let mut segment_index: Vec<usize> = Vec::with_capacity(segments.len());
    {
        let list = network
            .get_mut("segments")
            .and_then(Value::as_array_mut)
            .ok_or_else(|| bad("vector network"))?;
        for (i, segment) in segments.iter().enumerate() {
            let walked = resumed.segments.get(i).copied();
            match walked {
                Some((index, reversed)) if index < list.len() => {
                    let (start, end) = if reversed {
                        (segment.tangent_end, segment.tangent_start)
                    } else {
                        (segment.tangent_start, segment.tangent_end)
                    };
                    if let Some(map) = list[index].as_object_mut() {
                        map.insert(
                            "tangentStart".to_owned(),
                            json!({ "x": marked(start.0), "y": marked(start.1) }),
                        );
                        map.insert(
                            "tangentEnd".to_owned(),
                            json!({ "x": marked(end.0), "y": marked(end.1) }),
                        );
                    }
                    segment_index.push(index);
                }
                _ => {
                    list.push(json!({
                        "start": vertex_index[segment.start],
                        "end": vertex_index[segment.end],
                        "tangentStart": { "x": marked(segment.tangent_start.0), "y": marked(segment.tangent_start.1) },
                        "tangentEnd": { "x": marked(segment.tangent_end.0), "y": marked(segment.tangent_end.1) },
                    }));
                    segment_index.push(list.len() - 1);
                }
            }
        }
    }
    if closed && let Some(regions) = network.get_mut("regions").and_then(Value::as_array_mut) {
        regions.push(json!({ "windingRule": "NONZERO", "loops": [segment_index] }));
    }
    Ok(network)
}

/// `vectorChangesFromPagePath(graph, node, pagePath)` (`vector/placement.ts:19`): the layer's
/// fields for a network drawn in canvas coordinates.
fn vector_changes_from_page_path(
    g: &Graph,
    node: &SceneNode,
    page_path: &Value,
) -> R<Option<NodePatch>> {
    let Some(inverse) = invert(&g.world_matrix_of(node)) else {
        return Ok(None);
    };
    let local = sg_vector_network::transform_vector_network(inverse.to_vec(), page_path.clone())?;
    let bounds = core_vector::compute_accurate_bounds(local.clone())?;
    let (bx, by) = (number(&bounds, "x")?, number(&bounds, "y")?);
    let (width, height) = (number(&bounds, "width")?, number(&bounds, "height")?);
    let mut relative = local;
    let list = relative
        .get_mut("vertices")
        .and_then(Value::as_array_mut)
        .ok_or_else(|| bad("vector network"))?;
    for vertex in list.iter_mut() {
        let x = number(vertex, "x")? - bx;
        let y = number(vertex, "y")? - by;
        if let Some(map) = vertex.as_object_mut() {
            map.insert("x".to_owned(), marked(x));
            map.insert("y".to_owned(), marked(y));
        }
    }
    let center = map_point(
        &node_local_matrix(node),
        bx + width / 2.0,
        by + height / 2.0,
    );
    let node_json: Value =
        serde_json::from_str(&encode_node(node)).map_err(|_| bad("vector network"))?;
    let fill_geometry = core_vector::regenerate_fill_geometry(
        relative.clone(),
        node_json
            .get("fillGeometry")
            .cloned()
            .unwrap_or(Value::Null),
        node_json.get("cornerRadius").cloned().unwrap_or(json!(0)),
    )?;
    let patch = decode_node_patch(
        &json!({
            "x": marked(center.0 - width / 2.0),
            "y": marked(center.1 - height / 2.0),
            "width": marked(width),
            "height": marked(height),
            "vectorNetwork": relative,
            "fillGeometry": fill_geometry,
            "strokeGeometry": [],
        })
        .to_string(),
    )?;
    Ok(Some(patch))
}

/// `inParentSpace`: a network drawn in canvas coordinates, mapped into the axes of `parent`.
fn in_parent_space(g: &Graph, network: Value, parent: Option<&JsString>) -> R<Value> {
    let Some(node) = parent.and_then(|id| g.node(id)) else {
        return Ok(network);
    };
    if kind(node) == "CANVAS" {
        return Ok(network);
    }
    match invert(&g.world_matrix_of(node)) {
        Some(to_local) => sg_vector_network::transform_vector_network(to_local.to_vec(), network),
        None => Ok(network),
    }
}
