//! The node edit session of the app (`src/app/editor/vector/*`): geometry in page-absolute
//! space, session history, selection, handles, runs, cut/join, and commit back to the layer.

use indexmap::IndexSet;

use core_editor::{Editor, R};
use scene_graph::matrix::{invert, map_point};
use scene_graph::scene::Graph;
use scene_graph::scene::coordinate::node_local_matrix;
use scene_graph::scene::slots::SlotScope;
use scene_graph::types::{JsString, NodePatch, SceneNode, decode_node_patch, encode_node};
use serde_json::{Value, json};

pub const HIT_THRESHOLD: f64 = 8.0;
pub const JOIN_MERGE_DISTANCE: f64 = 1.0;
pub const NODE_HIT_THRESHOLD: f64 = 8.0;

#[derive(Clone, Debug, Default)]
pub struct NodeEditState {
    pub node_id: JsString,
    pub orig_network: Value,
    pub orig_bounds: (f64, f64, f64, f64),
    pub orig_abs_network: Value,
    pub vertices: Vec<Value>,
    pub segments: Vec<Value>,
    pub regions: Vec<Value>,
    pub history: Vec<Value>,
    pub future: Vec<Value>,
    pub future_baseline: Option<Value>,
    pub selected_vertices: IndexSet<usize>,
    pub selected_segments: IndexSet<usize>,
    pub dragged_handle_info: Option<(usize, &'static str, usize)>,
    pub selected_handles: IndexSet<usize>,
    pub hovered_handle: Option<(usize, String)>,
    pub hovered_region: Option<usize>,
    pub selected_regions: IndexSet<usize>,
    pub cut_tool: bool,
    pub transform_box: Option<Vec<(f64, f64)>>,
}

#[derive(Clone, Debug)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

#[derive(Clone, Debug)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

pub(crate) fn err<E: std::fmt::Display>(message: E) -> String {
    message.to_string()
}

fn js(s: &str) -> JsString {
    JsString::from(s)
}

fn f_num(value: Option<&Value>) -> f64 {
    value.and_then(Value::as_f64).unwrap_or(0.0)
}

fn x_of(v: &Value) -> f64 {
    f_num(v.get("x"))
}

fn y_of(v: &Value) -> f64 {
    f_num(v.get("y"))
}

pub fn point_json(p: &Point) -> Value {
    json!({ "x": p.x, "y": p.y })
}

fn rect_json(r: &Rect) -> Value {
    json!({ "x": r.x, "y": r.y, "width": r.width, "height": r.height })
}

pub fn clone_network(network: &Value) -> Value {
    sg_vector_network::clone_vector_network(network.clone()).unwrap_or_else(|_| network.clone())
}

pub fn networks_equal(a: &Value, b: &Value) -> bool {
    sg_vector_network::vector_networks_equal(a.clone(), b.clone()).unwrap_or(false)
}

pub fn get_live_network(es: &NodeEditState) -> Value {
    json!({
        "vertices": es.vertices,
        "segments": es.segments,
        "regions": es.regions,
    })
}

pub fn set_node_edit_network(es: &mut NodeEditState, network: Value) {
    es.vertices = network
        .get("vertices")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    es.segments = network
        .get("segments")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    es.regions = network
        .get("regions")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
}

fn snapshot(es: &NodeEditState) -> Value {
    clone_network(&json!({
        "vertices": es.vertices,
        "segments": es.segments,
        "regions": es.regions,
    }))
}

pub fn push_history(es: &mut NodeEditState) {
    es.history.push(snapshot(es));
}

fn invalidate_stale_future(es: &mut NodeEditState, current: &Value) {
    let Some(baseline) = &es.future_baseline else {
        return;
    };
    if es.future.is_empty() {
        return;
    }
    if !networks_equal(baseline, current) {
        es.future.clear();
        es.future_baseline = None;
    }
}

fn restore(es: &mut NodeEditState, network: &Value, editor: &mut Editor) {
    let clone = clone_network(network);
    set_node_edit_network(es, clone.clone());
    es.future_baseline = Some(clone);
    es.selected_vertices.clear();
    es.selected_segments.clear();
    es.selected_regions.clear();
    es.selected_handles.clear();
    es.hovered_handle = None;
    editor.request_render();
}

pub fn undo(es: &mut NodeEditState, editor: &mut Editor) {
    let current = snapshot(es);
    invalidate_stale_future(es, &current);
    let mut entry = es.history.pop();
    while let Some(candidate) = &entry {
        if !networks_equal(candidate, &current) {
            break;
        }
        entry = es.history.pop();
    }
    let Some(entry) = entry else {
        return;
    };
    es.future.push(current);
    restore(es, &entry, editor);
}

pub fn redo(es: &mut NodeEditState, editor: &mut Editor) {
    let current = snapshot(es);
    invalidate_stale_future(es, &current);
    let Some(next) = es.future.pop() else {
        return;
    };
    es.history.push(current);
    restore(es, &next, editor);
}

pub fn enter_node_edit(
    editor: &mut Editor,
    g: &mut Graph,
    id: &JsString,
) -> R<Option<NodeEditState>> {
    let Some(node) = g.node(id).cloned() else {
        return Ok(None);
    };
    let is_vector = node.type_.value().map(|t| t.as_str()) == Some("VECTOR");
    if !is_vector {
        return Ok(None);
    }
    let Some(network) = node.vector_network.value().and_then(|v| v.clone()) else {
        return Ok(None);
    };
    if let Some(parent) = node.parent_id.value().and_then(|p| p.clone())
        && matches!(g.slot_scope(&parent), SlotScope::Locked { .. })
    {
        return Ok(None);
    }
    let node_json: Value = serde_json::from_str(&encode_node(&node)).map_err(err)?;
    let orig_network = node_json
        .get("vectorNetwork")
        .cloned()
        .unwrap_or_else(|| json!(null));
    let world = g.world_matrix_of(&node);
    let abs = sg_vector_network::transform_vector_network(world.to_vec(), orig_network.clone())
        .map_err(err)?;
    let es = NodeEditState {
        node_id: id.clone(),
        orig_network: clone_network(&orig_network),
        orig_bounds: (
            node.x.value().copied().unwrap_or(0.0),
            node.y.value().copied().unwrap_or(0.0),
            node.width.value().copied().unwrap_or(0.0),
            node.height.value().copied().unwrap_or(0.0),
        ),
        orig_abs_network: clone_network(&abs),
        ..NodeEditState::default()
    };
    let mut es = es;
    set_node_edit_network(&mut es, abs);
    editor.select(g, std::slice::from_ref(id), false)?;
    editor.request_render();
    let _ = network;
    Ok(Some(es))
}

fn vector_changes_from_page_path(
    g: &Graph,
    node: &SceneNode,
    page_path: &Value,
) -> R<Option<NodePatch>> {
    let Some(inverse) = invert(&g.world_matrix_of(node)) else {
        return Ok(None);
    };
    let local = sg_vector_network::transform_vector_network(inverse.to_vec(), page_path.clone())
        .map_err(err)?;
    let bounds = core_vector::compute_accurate_bounds(local.clone()).map_err(err)?;
    let bx = f_num(bounds.get("x"));
    let by = f_num(bounds.get("y"));
    let width = f_num(bounds.get("width"));
    let height = f_num(bounds.get("height"));
    let mut relative = local;
    if let Some(list) = relative.get_mut("vertices").and_then(Value::as_array_mut) {
        for vertex in list.iter_mut() {
            let x = x_of(vertex) - bx;
            let y = y_of(vertex) - by;
            if let Some(map) = vertex.as_object_mut() {
                map.insert("x".to_owned(), json!(x));
                map.insert("y".to_owned(), json!(y));
            }
        }
    }
    let node_json: Value = serde_json::from_str(&encode_node(node)).map_err(err)?;
    let fill_geometry = core_vector::regenerate_fill_geometry(
        relative.clone(),
        node_json
            .get("fillGeometry")
            .cloned()
            .unwrap_or(Value::Null),
        node_json.get("cornerRadius").cloned().unwrap_or(json!(0)),
    )
    .map_err(err)?;
    let center = map_point(
        &node_local_matrix(node),
        bx + width / 2.0,
        by + height / 2.0,
    );
    let (cx, cy) = center;
    let patch = decode_node_patch(
        &json!({
            "x": cx - width / 2.0,
            "y": cy - height / 2.0,
            "width": width,
            "height": height,
            "vectorNetwork": relative,
            "fillGeometry": fill_geometry,
            "strokeGeometry": [],
        })
        .to_string(),
    )
    .map_err(err)?;
    Ok(Some(patch))
}

pub fn commit_node_edit_changes(
    editor: &mut Editor,
    g: &mut Graph,
    es: &mut NodeEditState,
) -> R<()> {
    let Some(node) = g.node(&es.node_id).cloned() else {
        return Ok(());
    };
    if node.type_.value().map(|t| t.as_str()) != Some("VECTOR") {
        return Ok(());
    }
    let live = get_live_network(es);
    if networks_equal(&live, &es.orig_abs_network) {
        return Ok(());
    }
    let Some(changes) = vector_changes_from_page_path(g, &node, &live)? else {
        return Ok(());
    };
    editor.update_node_with_undo(g, &es.node_id, &changes, js("Edit vector"))?;
    if let Some(committed) = g.node(&es.node_id).cloned()
        && committed.type_.value().map(|t| t.as_str()) == Some("VECTOR")
    {
        let committed_json: Value = serde_json::from_str(&encode_node(&committed)).map_err(err)?;
        if let Some(network) = committed_json.get("vectorNetwork").cloned() {
            es.orig_network = clone_network(&network);
            es.orig_bounds = (
                committed.x.value().copied().unwrap_or(0.0),
                committed.y.value().copied().unwrap_or(0.0),
                committed.width.value().copied().unwrap_or(0.0),
                committed.height.value().copied().unwrap_or(0.0),
            );
            let world = g.world_matrix_of(&committed);
            es.orig_abs_network = clone_network(
                &sg_vector_network::transform_vector_network(world.to_vec(), network)
                    .map_err(err)?,
            );
        }
    }
    editor.request_render();
    Ok(())
}

pub fn exit_node_edit(
    editor: &mut Editor,
    g: &mut Graph,
    es: &mut NodeEditState,
    commit: bool,
) -> R<()> {
    editor.request_render();
    let node_kind = g
        .node(&es.node_id)
        .and_then(|n| n.type_.value().map(|t| t.as_str().to_owned()));
    if node_kind.as_deref() != Some("VECTOR") {
        editor.request_render();
        return Ok(());
    }
    if commit {
        commit_node_edit_changes(editor, g, es)?;
    } else {
        let patch = decode_node_patch(
            &json!({
                "x": es.orig_bounds.0,
                "y": es.orig_bounds.1,
                "width": es.orig_bounds.2,
                "height": es.orig_bounds.3,
                "vectorNetwork": es.orig_network,
            })
            .to_string(),
        )
        .map_err(err)?;
        editor.update_node(g, &es.node_id, &patch)?;
        editor.request_render();
    }
    Ok(())
}

/// `nodeEditCancelDrag`: puts the geometry back to the history snapshot taken at drag start.
pub fn cancel_drag(es: &mut NodeEditState) {
    let Some(previous) = es.history.pop() else {
        return;
    };
    let vertices_len = previous
        .get("vertices")
        .and_then(Value::as_array)
        .map(|a| a.len())
        .unwrap_or(0);
    let segments_len = previous
        .get("segments")
        .and_then(Value::as_array)
        .map(|a| a.len())
        .unwrap_or(0);
    let regions_len = previous
        .get("regions")
        .and_then(Value::as_array)
        .map(|a| a.len())
        .unwrap_or(0);
    set_node_edit_network(es, previous);
    es.transform_box = None;
    es.selected_vertices.retain(|i| *i < vertices_len);
    es.selected_segments.retain(|i| *i < segments_len);
    es.selected_regions.retain(|i| *i < regions_len);
    es.selected_handles.retain(|i| *i < segments_len * 2);
}

pub fn select_vertex(es: &mut NodeEditState, index: usize, add: bool) {
    if add {
        if !es.selected_vertices.shift_remove(&index) {
            es.selected_vertices.insert(index);
        }
    } else {
        es.selected_vertices.clear();
        es.selected_vertices.insert(index);
        es.selected_segments.clear();
        es.selected_regions.clear();
    }
}

pub fn align_vertices(es: &mut NodeEditState, axis: &str, align: &str) {
    if es.selected_vertices.len() < 2 {
        return;
    }
    push_history(es);
    let indices: Vec<usize> = es.selected_vertices.iter().copied().collect();
    let key = if axis == "horizontal" { "x" } else { "y" };
    let mut lo = f64::INFINITY;
    let mut hi = f64::NEG_INFINITY;
    for &i in &indices {
        if let Some(v) = es.vertices.get(i) {
            let val = f_num(v.get(key));
            if val < lo {
                lo = val;
            }
            if val > hi {
                hi = val;
            }
        }
    }
    let target = match align {
        "min" => lo,
        "max" => hi,
        _ => (lo + hi) / 2.0,
    };
    for &i in &indices {
        if let Some(v) = es.vertices.get_mut(i).and_then(Value::as_object_mut) {
            v.insert(key.to_owned(), json!(target));
        }
    }
}

pub fn selected_points(es: &NodeEditState) -> Vec<usize> {
    let mut out: IndexSet<usize> = es.selected_vertices.clone();
    for &si in &es.selected_segments {
        if let Some(seg) = es.segments.get(si) {
            out.insert(f_num(seg.get("start")) as usize);
            out.insert(f_num(seg.get("end")) as usize);
        }
    }
    out.into_iter().collect()
}

pub fn delete_selected(editor: &mut Editor, g: &mut Graph, es: &mut NodeEditState) -> R<bool> {
    if es.selected_handles.is_empty()
        && es.selected_vertices.is_empty()
        && es.selected_segments.is_empty()
    {
        return Ok(false);
    }
    push_history(es);
    let mut live = get_live_network(es);
    for &handle_id in &es.selected_handles {
        let parts = core_vector::vector_handle_parts(json!(handle_id)).map_err(err)?;
        let Some(parts) = parts.as_object() else {
            continue;
        };
        let segment_index = f_num(parts.get("segmentIndex")) as usize;
        let field = parts
            .get("tangentField")
            .and_then(Value::as_str)
            .unwrap_or("tangentStart");
        if segment_index >= es.segments.len() {
            continue;
        }
        if let Some(seg) = live
            .get_mut("segments")
            .and_then(Value::as_array_mut)
            .and_then(|list| list.get_mut(segment_index))
            .and_then(Value::as_object_mut)
        {
            seg.insert(field.to_owned(), json!({ "x": 0.0, "y": 0.0 }));
        }
    }
    live = core_vector::delete_vector_parts(
        live,
        json!(es.selected_segments.iter().copied().collect::<Vec<_>>()),
        json!(es.selected_vertices.iter().copied().collect::<Vec<_>>()),
    )
    .map_err(err)?;
    let count = live
        .get("vertices")
        .and_then(Value::as_array)
        .map(|a| a.len())
        .unwrap_or(0);
    if count == 0 {
        let node_id = es.node_id.clone();
        exit_node_edit(editor, g, es, true)?;
        editor.select(g, std::slice::from_ref(&node_id), false)?;
        editor.delete_nodes(g, std::slice::from_ref(&node_id), None)?;
        return Ok(true);
    }
    set_node_edit_network(es, live);
    es.selected_vertices.clear();
    es.selected_segments.clear();
    es.selected_regions.clear();
    es.selected_handles.clear();
    editor.request_render();
    Ok(false)
}

pub fn break_at_vertex(es: &mut NodeEditState) {
    if es.selected_vertices.is_empty() {
        return;
    }
    push_history(es);
    let Some(&vertex_index) = es.selected_vertices.iter().next() else {
        return;
    };
    let live = get_live_network(es);
    if let Ok(next) = core_vector::break_at_vertex(live, json!(vertex_index)) {
        set_node_edit_network(es, next);
        es.selected_handles.clear();
        es.selected_segments.clear();
        es.selected_regions.clear();
        es.selected_vertices.clear();
        es.selected_vertices.insert(vertex_index);
    }
}

pub fn connect_endpoints(es: &mut NodeEditState, a: usize, b: usize) {
    let live = get_live_network(es);
    let Ok(joined) = core_vector::join_endpoints(live, json!(a), json!(b), json!(f64::INFINITY))
    else {
        return;
    };
    let Some(joined_network) = joined.get("network").cloned() else {
        return;
    };
    push_history(es);
    set_node_edit_network(es, joined_network);
    es.selected_vertices.clear();
    for index in joined
        .get("vertexIndices")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        if let Some(i) = index.as_f64() {
            es.selected_vertices.insert(i as usize);
        }
    }
    es.selected_segments.clear();
    es.selected_regions.clear();
    es.selected_handles.clear();
}

pub fn add_vertex_at(es: &mut NodeEditState, cx: f64, cy: f64, zoom: f64) -> bool {
    let live = get_live_network(es);
    let Ok(nearest) = core_vector::nearest_point_on_network(
        json!(cx),
        json!(cy),
        live.clone(),
        json!(HIT_THRESHOLD / zoom),
    ) else {
        return false;
    };
    if nearest.is_null() {
        return false;
    }
    let segment_index = f_num(nearest.get("segmentIndex"));
    let t = f_num(nearest.get("t"));
    let Ok(split) = core_vector::split_segment_at(live, json!(segment_index), json!(t)) else {
        return false;
    };
    let Some(network) = split.get("network").cloned() else {
        return false;
    };
    let new_vertex = f_num(split.get("newVertexIndex")) as usize;
    push_history(es);
    set_node_edit_network(es, network);
    es.selected_vertices.clear();
    es.selected_vertices.insert(new_vertex);
    es.selected_segments.clear();
    es.selected_regions.clear();
    es.selected_handles.clear();
    true
}

pub fn remove_vertex(es: &mut NodeEditState, vertex_index: usize) {
    let live = get_live_network(es);
    let Ok(next) = core_vector::remove_vertex(live, json!(vertex_index)) else {
        return;
    };
    if next.is_null() {
        return;
    }
    push_history(es);
    set_node_edit_network(es, next);
    es.selected_vertices.clear();
    es.selected_segments.clear();
    es.selected_regions.clear();
    es.selected_handles.clear();
}

pub fn set_cut_tool(editor: &mut Editor, es: &mut NodeEditState, on: bool) {
    if on {
        editor.set_active_tool("SELECT");
    }
    es.cut_tool = on;
}

fn all_handles(es: &NodeEditState, vertex_index: usize) -> Vec<Value> {
    core_vector::find_all_handles(get_live_network(es), json!(vertex_index))
        .ok()
        .and_then(|v| v.as_array().cloned())
        .unwrap_or_default()
}

fn tangent_field_of(handle: &Value) -> String {
    handle
        .get("tangentField")
        .and_then(Value::as_str)
        .unwrap_or("tangentStart")
        .to_owned()
}

fn segment_field(handle: &Value) -> usize {
    f_num(handle.get("segmentIndex")) as usize
}

fn handle_base(tangent: &Value, neighbor: &Value, origin: &Value) -> (f64, f64) {
    let mut base = (x_of(tangent), y_of(tangent));
    if ferrigura_jsmath::node::hypot(base.0, base.1) <= 1e-6 {
        base = (x_of(neighbor) - x_of(origin), y_of(neighbor) - y_of(origin));
    }
    base
}

fn constrain_continuous_tangent(
    es: &NodeEditState,
    new_tangent: &Point,
    active: &Value,
    all: &[Value],
    seg: &Value,
    tangent_field: &str,
    vertex: &Value,
) -> Option<Point> {
    let active_seg = segment_field(active);
    let active_field = tangent_field_of(active);
    let siblings: Vec<Value> = all
        .iter()
        .filter(|h| !(segment_field(h) == active_seg && tangent_field_of(h) == active_field))
        .cloned()
        .collect();
    if siblings.is_empty() {
        return None;
    }
    let active_neighbor = es
        .vertices
        .get(f_num(active.get("neighborIndex")) as usize)
        .cloned()?;
    let active_tangent = seg
        .get(tangent_field)
        .cloned()
        .unwrap_or(json!({"x":0,"y":0}));
    let active_base = handle_base(&active_tangent, &active_neighbor, vertex);
    let active_len = ferrigura_jsmath::node::hypot(active_base.0, active_base.1);
    let mut sister = siblings[0].clone();
    if active_len > 1e-6 {
        let active_dir = (active_base.0 / active_len, active_base.1 / active_len);
        let mut best_dot = f64::INFINITY;
        for sibling in &siblings {
            let s_seg = es
                .segments
                .get(segment_field(sibling))
                .cloned()
                .unwrap_or(json!({}));
            let s_neighbor = es
                .vertices
                .get(f_num(sibling.get("neighborIndex")) as usize)
                .cloned()
                .unwrap_or(json!({}));
            let s_base = handle_base(
                &s_seg
                    .get(tangent_field_of(sibling))
                    .cloned()
                    .unwrap_or(json!({"x":0,"y":0})),
                &s_neighbor,
                vertex,
            );
            let s_len = ferrigura_jsmath::node::hypot(s_base.0, s_base.1);
            if s_len < 1e-6 {
                continue;
            }
            let dot = active_dir.0 * (s_base.0 / s_len) + active_dir.1 * (s_base.1 / s_len);
            if dot < best_dot {
                best_dot = dot;
                sister = sibling.clone();
            }
        }
    }
    let sister_seg = es
        .segments
        .get(segment_field(&sister))
        .cloned()
        .unwrap_or(json!({}));
    let sister_neighbor = es
        .vertices
        .get(f_num(sister.get("neighborIndex")) as usize)
        .cloned()
        .unwrap_or(json!({}));
    let sister_base = handle_base(
        &sister_seg
            .get(tangent_field_of(&sister))
            .cloned()
            .unwrap_or(json!({"x":0,"y":0})),
        &sister_neighbor,
        vertex,
    );
    let sister_len = ferrigura_jsmath::node::hypot(sister_base.0, sister_base.1);
    if sister_len <= 1e-6 {
        return None;
    }
    let desired = (-sister_base.0 / sister_len, -sister_base.1 / sister_len);
    let len = (new_tangent.x * desired.0 + new_tangent.y * desired.1).max(0.0);
    Some(Point {
        x: desired.0 * len,
        y: desired.1 * len,
    })
}

pub struct HandleOptions {
    pub break_mirroring: bool,
    pub continuous: bool,
    pub lock_direction: bool,
}

pub fn set_handle(
    es: &mut NodeEditState,
    segment_index: usize,
    tangent_field: &str,
    new_tangent: Point,
    opts: &HandleOptions,
) -> bool {
    let Some(seg) = es.segments.get(segment_index).cloned() else {
        return false;
    };
    let vertex_index = f_num(if tangent_field == "tangentStart" {
        seg.get("start")
    } else {
        seg.get("end")
    }) as usize;
    let Some(vertex) = es.vertices.get(vertex_index).cloned() else {
        return false;
    };
    let live = get_live_network(es);
    let all = core_vector::find_all_handles(live.clone(), json!(vertex_index))
        .ok()
        .and_then(|v| v.as_array().cloned())
        .unwrap_or_default();
    let active = all
        .iter()
        .find(|h| segment_field(h) == segment_index && tangent_field_of(h) == tangent_field)
        .cloned();
    let mut applied = new_tangent.clone();
    if opts.continuous
        && let Some(active) = &active
        && let Some(constrained) = constrain_continuous_tangent(
            es,
            &new_tangent,
            active,
            &all,
            &seg,
            tangent_field,
            &vertex,
        )
    {
        applied = constrained;
        if let Some(v) = es
            .vertices
            .get_mut(vertex_index)
            .and_then(Value::as_object_mut)
        {
            v.insert("handleMirroring".to_owned(), json!("ANGLE"));
        }
    }
    if let Some(s) = es
        .segments
        .get_mut(segment_index)
        .and_then(Value::as_object_mut)
    {
        s.insert(tangent_field.to_owned(), point_json(&applied));
    }
    let mode = vertex
        .get("handleMirroring")
        .and_then(Value::as_str)
        .unwrap_or("NONE")
        .to_owned();
    if opts.lock_direction && mode == "NONE" {
        if let Some(s) = es
            .segments
            .get_mut(segment_index)
            .and_then(Value::as_object_mut)
        {
            s.insert(tangent_field.to_owned(), point_json(&new_tangent));
        }
        return true;
    }
    if opts.break_mirroring {
        if let Some(v) = es
            .vertices
            .get_mut(vertex_index)
            .and_then(Value::as_object_mut)
        {
            v.insert("handleMirroring".to_owned(), json!("NONE"));
        }
        return true;
    }
    if mode == "NONE" {
        return true;
    }
    let Ok(opposite) =
        core_vector::find_opposite_handle(live, json!(vertex_index), json!(segment_index))
    else {
        return true;
    };
    let Some(opposite) = opposite.as_object() else {
        return true;
    };
    let opp_seg_i = f_num(opposite.get("segmentIndex")) as usize;
    let opp_field = opposite
        .get("tangentField")
        .and_then(Value::as_str)
        .unwrap_or("tangentStart")
        .to_owned();
    let Some(opp_seg) = es.segments.get(opp_seg_i).cloned() else {
        return true;
    };
    let opp_current = opp_seg
        .get(&opp_field)
        .cloned()
        .unwrap_or(json!({"x":0,"y":0}));
    let opp_length = if mode == "ANGLE" {
        json!(ferrigura_jsmath::node::hypot(
            x_of(&opp_current),
            y_of(&opp_current)
        ))
    } else {
        Value::Null
    };
    if let Ok(mirrored) = core_vector::mirror_handle(point_json(&applied), json!(mode), opp_length)
        && !mirrored.is_null()
        && let Some(s) = es
            .segments
            .get_mut(opp_seg_i)
            .and_then(Value::as_object_mut)
    {
        s.insert(opp_field, mirrored);
    }
    true
}

pub fn bend_handle(
    es: &mut NodeEditState,
    vertex_index: usize,
    dx: f64,
    dy: f64,
    independent: bool,
    target_segment: Option<usize>,
    target_field: Option<&str>,
) {
    let (Some(target_segment), Some(target_field)) = (target_segment, target_field) else {
        return;
    };
    let handles = all_handles(es, vertex_index);
    if handles.is_empty() {
        return;
    }
    let effective: Vec<Value> = handles
        .iter()
        .filter(|h| segment_field(h) == target_segment && tangent_field_of(h) == target_field)
        .cloned()
        .collect();
    if effective.is_empty() {
        return;
    }
    let primary = json!({ "x": dx, "y": dy });
    let opposite = if independent {
        json!({ "x": dx, "y": dy })
    } else {
        json!({ "x": -dx, "y": -dy })
    };
    for h in &effective {
        let field = tangent_field_of(h);
        let value = primary.clone();
        if let Some(s) = es
            .segments
            .get_mut(segment_field(h))
            .and_then(Value::as_object_mut)
        {
            s.insert(field, value);
        }
    }
    if !independent {
        for h in &handles {
            if effective.contains(h) {
                continue;
            }
            if let Some(s) = es
                .segments
                .get_mut(segment_field(h))
                .and_then(Value::as_object_mut)
            {
                s.insert(tangent_field_of(h), opposite.clone());
            }
        }
    }
    if let Some(v) = es
        .vertices
        .get_mut(vertex_index)
        .and_then(Value::as_object_mut)
    {
        v.insert(
            "handleMirroring".to_owned(),
            json!(if independent {
                "NONE"
            } else {
                "ANGLE_AND_LENGTH"
            }),
        );
    }
}

pub fn zero_vertex_handles(es: &mut NodeEditState, vertex_index: usize) {
    push_history(es);
    let handles = all_handles(es, vertex_index);
    for h in &handles {
        let field = tangent_field_of(h);
        if let Some(s) = es
            .segments
            .get_mut(segment_field(h))
            .and_then(Value::as_object_mut)
        {
            s.insert(field, json!({"x":0,"y":0}));
        }
    }
    if let Some(v) = es
        .vertices
        .get_mut(vertex_index)
        .and_then(Value::as_object_mut)
    {
        v.insert("handleMirroring".to_owned(), json!("NONE"));
    }
}

pub fn cut_at(es: &mut NodeEditState, cx: f64, cy: f64, zoom: f64) -> bool {
    let threshold = HIT_THRESHOLD / zoom;
    let live = get_live_network(es);
    let vertex = es
        .vertices
        .iter()
        .position(|v| ferrigura_jsmath::node::hypot(cx - x_of(v), cy - y_of(v)) < threshold);
    let nearest = if vertex.is_some() {
        None
    } else {
        core_vector::nearest_point_on_network(json!(cx), json!(cy), live.clone(), json!(threshold))
            .ok()
            .filter(|v| !v.is_null())
    };
    if vertex.is_none() && nearest.is_none() {
        return false;
    }
    let result = if let Some(n) = &nearest {
        core_vector::cut_segment_at(
            live.clone(),
            json!(f_num(n.get("segmentIndex"))),
            json!(f_num(n.get("t"))),
        )
    } else if let Some(v) = vertex {
        core_vector::cut_at_vertex(live.clone(), json!(v))
    } else {
        return false;
    };
    let Ok(result) = result else {
        return false;
    };
    let Some(network) = result.get("network").cloned() else {
        return false;
    };
    if networks_equal(&network, &live) {
        return false;
    }
    push_history(es);
    set_node_edit_network(es, network);
    es.selected_vertices.clear();
    for index in result
        .get("vertexIndices")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        es.selected_vertices.insert(f_num(Some(index)) as usize);
    }
    es.selected_segments.clear();
    es.selected_regions.clear();
    es.selected_handles.clear();
    true
}

pub fn toggle_smooth(es: &mut NodeEditState, vertex_index: usize) {
    if vertex_index >= es.vertices.len() {
        return;
    }
    let live = get_live_network(es);
    let Ok(next) = core_vector::toggle_vertex_smooth(live.clone(), json!(vertex_index)) else {
        return;
    };
    if networks_equal(&next, &live) {
        return;
    }
    push_history(es);
    set_node_edit_network(es, next);
    es.selected_vertices.clear();
    es.selected_vertices.insert(vertex_index);
    es.selected_segments.clear();
    es.selected_regions.clear();
    es.selected_handles.clear();
}

pub fn straighten_segment(es: &mut NodeEditState, segment_index: usize) {
    if segment_index >= es.segments.len() {
        return;
    }
    let live = get_live_network(es);
    let Ok(next) = core_vector::straighten_segment(live.clone(), json!(segment_index)) else {
        return;
    };
    if networks_equal(&next, &live) {
        return;
    }
    push_history(es);
    set_node_edit_network(es, next);
    es.selected_vertices.clear();
    es.selected_segments.clear();
    es.selected_segments.insert(segment_index);
    es.selected_regions.clear();
    es.selected_handles.clear();
}

fn is_end_point(es: &NodeEditState, vertex: usize) -> bool {
    es.segments
        .iter()
        .filter(|s| {
            f_num(s.get("start")) as usize == vertex || f_num(s.get("end")) as usize == vertex
        })
        .count()
        == 1
}

pub fn join_selected_endpoints(es: &mut NodeEditState, zoom: f64) -> bool {
    let ends: Vec<usize> = selected_points(es)
        .into_iter()
        .filter(|v| is_end_point(es, *v))
        .collect();
    if ends.len() != 2 {
        return false;
    }
    let Ok(result) = core_vector::join_endpoints(
        get_live_network(es),
        json!(ends[0]),
        json!(ends[1]),
        json!(JOIN_MERGE_DISTANCE / zoom),
    ) else {
        return false;
    };
    if result.is_null() {
        return false;
    }
    let Some(network) = result.get("network").cloned() else {
        return false;
    };
    push_history(es);
    set_node_edit_network(es, network);
    es.selected_vertices.clear();
    for index in result
        .get("vertexIndices")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        es.selected_vertices.insert(f_num(Some(index)) as usize);
    }
    es.selected_segments.clear();
    es.selected_regions.clear();
    es.selected_handles.clear();
    true
}

pub fn duplicate_selection(es: &mut NodeEditState) -> Option<Vec<(usize, usize)>> {
    let points = selected_points(es);
    if points.is_empty() {
        return None;
    }
    let Ok(result) = core_vector::duplicate_vector_parts(
        get_live_network(es),
        json!(points),
        json!(es.selected_segments.iter().copied().collect::<Vec<_>>()),
    ) else {
        return None;
    };
    let network = result.get("network").cloned()?;
    let map_entries = |key: &str| -> Vec<(usize, usize)> {
        let map = result.get(key);
        if let Some(entries) = map.and_then(|m| m.get("$map")).and_then(Value::as_array) {
            return entries
                .iter()
                .filter_map(|pair| {
                    let pair = pair.as_array()?;
                    let k = pair.first()?.as_f64()?;
                    let v = pair.get(1)?.as_f64()?;
                    Some((k as usize, v as usize))
                })
                .collect();
        }
        map.and_then(Value::as_object)
            .map(|obj| {
                obj.iter()
                    .filter_map(|(k, v)| Some((k.parse().ok()?, v.as_f64()? as usize)))
                    .collect()
            })
            .unwrap_or_default()
    };
    let vertex_map = map_entries("vertices");
    let segment_map = map_entries("segments");
    let region_map = map_entries("regions");
    set_node_edit_network(es, network);
    let remap = |set: &IndexSet<usize>, map: &[(usize, usize)]| -> IndexSet<usize> {
        set.iter()
            .filter_map(|index| map.iter().find(|(k, _)| k == index).map(|(_, v)| *v))
            .collect()
    };
    es.selected_vertices = remap(&es.selected_vertices, &vertex_map);
    es.selected_segments = remap(&es.selected_segments, &segment_map);
    es.selected_regions = remap(&es.selected_regions, &region_map);
    es.selected_handles.clear();
    Some(vertex_map)
}

pub fn nudge_selected(es: &mut NodeEditState, dx: f64, dy: f64, record: bool) -> bool {
    let points = selected_points(es);
    if points.is_empty() {
        return false;
    }
    if record {
        push_history(es);
    }
    for index in points {
        if let Some(v) = es.vertices.get_mut(index).and_then(Value::as_object_mut) {
            let x = f_num(v.get("x")) + dx;
            let y = f_num(v.get("y")) + dy;
            v.insert("x".to_owned(), json!(x));
            v.insert("y".to_owned(), json!(y));
        }
    }
    true
}

pub fn bend_segment(
    es: &mut NodeEditState,
    origin: &Value,
    segment_index: usize,
    t: f64,
    delta: (f64, f64),
    keep_neighbours: bool,
) {
    if segment_index
        >= origin
            .get("segments")
            .and_then(Value::as_array)
            .map(|a| a.len())
            .unwrap_or(0)
    {
        return;
    }
    if let Ok(next) = core_vector::bend_segment(
        origin.clone(),
        json!(segment_index),
        json!(t),
        json!({ "x": delta.0, "y": delta.1 }),
        json!({ "keepNeighbours": keep_neighbours }),
    ) {
        set_node_edit_network(es, next);
    }
}

pub fn transform_points(
    es: &mut NodeEditState,
    origin: &Value,
    points: &[usize],
    bounds_box: &Rect,
    matrix: Value,
) {
    let Ok(next) =
        core_vector::transform_vector_points(origin.clone(), json!(points), matrix.clone())
    else {
        return;
    };
    set_node_edit_network(es, next);
    if let Ok(corners) = core_vector::box_corners(rect_json(bounds_box), matrix) {
        es.transform_box = corners
            .as_array()
            .map(|list| list.iter().map(|p| (x_of(p), y_of(p))).collect::<Vec<_>>());
    }
}

#[expect(
    clippy::too_many_arguments,
    reason = "mirrors nodeEditScalePoints' TS parameters"
)]
pub fn scale_points(
    es: &mut NodeEditState,
    origin: &Value,
    points: &[usize],
    bounds_box: &Rect,
    handle: &str,
    offset: (f64, f64),
    uniform: bool,
    from_center: bool,
) {
    let Ok(matrix) = core_vector::scale_box_matrix(
        rect_json(bounds_box),
        json!(handle),
        json!({ "x": offset.0, "y": offset.1 }),
        json!({ "uniform": uniform, "fromCenter": from_center }),
    ) else {
        return;
    };
    transform_points(es, origin, points, bounds_box, matrix);
}

pub fn rotate_points(
    es: &mut NodeEditState,
    origin: &Value,
    points: &[usize],
    bounds_box: &Rect,
    from: (f64, f64),
    to: (f64, f64),
    snap: bool,
) {
    let center = json!({ "x": bounds_box.x + bounds_box.width / 2.0, "y": bounds_box.y + bounds_box.height / 2.0 });
    let Ok(angle) = core_vector::rotation_about(
        center.clone(),
        json!({ "x": from.0, "y": from.1 }),
        json!({ "x": to.0, "y": to.1 }),
        json!(if snap { 15.0 } else { 0.0 }),
    ) else {
        return;
    };
    let Ok(matrix) = core_vector::rotate_box_matrix(center, angle) else {
        return;
    };
    transform_points(es, origin, points, bounds_box, matrix);
}

pub fn set_cut_state(es: &mut NodeEditState, on: bool) {
    es.cut_tool = on;
}

fn ordered_network_parts(
    vertices: &[Value],
    segments: &[Value],
    regions: &[Value],
) -> (Vec<Value>, Vec<Value>, Vec<Value>) {
    let mut out_v = Vec::with_capacity(vertices.len());
    for v in vertices {
        let mut o = serde_json::Map::new();
        for key in [
            "x",
            "y",
            "strokeCap",
            "strokeJoin",
            "cornerRadius",
            "handleMirroring",
        ] {
            if let Some(val) = v.get(key) {
                o.insert(key.to_owned(), val.clone());
            }
        }
        out_v.push(Value::Object(o));
    }
    let mut out_s = Vec::with_capacity(segments.len());
    for s in segments {
        let mut o = serde_json::Map::new();
        for key in ["start", "end", "tangentStart", "tangentEnd"] {
            if let Some(val) = s.get(key) {
                o.insert(key.to_owned(), val.clone());
            }
        }
        out_s.push(Value::Object(o));
    }
    let mut out_r = Vec::with_capacity(regions.len());
    for r in regions {
        let mut o = serde_json::Map::new();
        for key in ["windingRule", "loops"] {
            if let Some(val) = r.get(key) {
                o.insert(key.to_owned(), val.clone());
            }
        }
        out_r.push(Value::Object(o));
    }
    (out_v, out_s, out_r)
}

pub fn snapshot_json(es: &NodeEditState) -> Value {
    let list = |set: &IndexSet<usize>| -> Vec<usize> { set.iter().copied().collect() };
    let (vertices, segments, regions) =
        ordered_network_parts(&es.vertices, &es.segments, &es.regions);
    json!({
        "nodeId": String::from_utf16_lossy(&es.node_id.0),
        "vertices": vertices,
        "segments": segments,
        "regions": regions,
        "selectedVertexIndices": list(&es.selected_vertices),
        "selectedSegmentIndices": list(&es.selected_segments),
        "selectedHandles": list(&es.selected_handles),
        "selectedRegions": list(&es.selected_regions),
        "hoveredHandleInfo": match &es.hovered_handle {
            Some((segment, field)) => json!({ "segmentIndex": segment, "tangentField": field }),
            None => Value::Null,
        },
        "hoveredRegion": es.hovered_region,
        "cutTool": es.cut_tool,
        "transformBox": match &es.transform_box {
            Some(corners) => json!(corners.iter().map(|(x, y)| json!({"x": x, "y": y})).collect::<Vec<_>>()),
            None => Value::Null,
        },
        "historyLength": es.history.len(),
        "futureLength": es.future.len(),
    })
}

pub fn search_json(es: &NodeEditState) -> Value {
    json!({
        "nodeId": String::from_utf16_lossy(&es.node_id.0),
        "vertices": es.vertices,
        "segments": es.segments,
        "regions": es.regions,
        "selectedVertexIndices": es.selected_vertices.iter().copied().collect::<Vec<_>>(),
        "selectedSegmentIndices": es.selected_segments.iter().copied().collect::<Vec<_>>(),
        "selectedHandles": es.selected_handles.iter().copied().collect::<Vec<_>>(),
        "selectedRegions": es.selected_regions.iter().copied().collect::<Vec<_>>(),
        "cutTool": es.cut_tool,
        "hoveredHandleInfo": match &es.hovered_handle {
            Some((segment, field)) => json!({ "segmentIndex": segment, "tangentField": field }),
            None => Value::Null,
        },
        "hoveredRegion": es.hovered_region,
    })
}
