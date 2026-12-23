//! The Rust port of `rust/parity/canvas-input/driver.ts`: the same JSON script over
//! `rust/shared/canvas-input`.

use canvas_input::auto_layout::{
    AutoLayoutHover, DragInput, HandleHit, auto_layout_drag_changes, auto_layout_insert_index,
    auto_layout_value_anchor, auto_layout_value_field, hit_auto_layout_handle, indicator_for_frame,
    measure_auto_layout_handles_of, resolve_auto_layout_hover,
};
use canvas_input::click_count::ClickCounter;
use canvas_input::drag_threshold::is_past_pointer_drag_threshold;
use canvas_input::gesture::{Gesture, GestureDrag, KeyChord};
use canvas_input::guides::{
    GuideViewport, compute_guide_redline, guide_axis_name, hit_test_guides,
    selected_top_level_guide_frame_id,
};
use canvas_input::handles::{
    HandleKind, RadiusCorner, TransformZone, Viewport, arc_at_point, arc_handles,
    build_resize_cursor, build_rotation_cursor, corner_radius_at_point, corner_radius_changes,
    drags_single_corner, move_cursor, point_count_at_point, presses_tiny_layer,
    resolve_shape_handle_hover, star_ratio_at_point, transform_zone_at,
};
use canvas_input::moving::{
    FlowDrag, collect_flow_drags, cycle_safe_target, find_move_drop_target, flow_block_bounds,
    flow_order, flow_slot, reparent_dropped_nodes,
};
use canvas_input::paragraphs::{
    TextNode, change_indentation, list_type_of, paragraph_spacing_changes, paragraph_spacing_of,
    styles_json, toggle_list_type,
};
use canvas_input::snap::{compute_pixel_grid_snap, resolve_vertex_snap};
use canvas_input::text_keys::{
    KeyEvent, TextKeyOptions, extend_selection_for_deletion, handle_navigation_key, text_key_down,
};
use canvas_input::vector_edit::{
    EditState, Vector, edit_vertices_in_rect, handle_bend_handle_move,
    handle_node_edit_double_click, hit_test_edit_handle, hit_test_edit_region,
    hit_test_edit_segment, hit_test_edit_vertex, is_endpoint, update_node_edit_hover,
};
use canvas_input::world::{build_world, node_from_props};
use core_editor::Editor;
use core_editor::canvas_input::Pointer;
use scene_graph::scene::Graph;
use scene_graph::types::{JsString, SceneNode, TextListType, encode_node};
use serde_json::{Map, Value, json};

fn as_object(value: Option<&Value>) -> Option<&serde_json::Map<String, Value>> {
    value.and_then(Value::as_object)
}

fn text(value: Option<&Value>) -> String {
    value.and_then(Value::as_str).unwrap_or_default().to_owned()
}

fn opt_text(value: Option<&Value>) -> Option<String> {
    value.and_then(Value::as_str).map(str::to_owned)
}

fn num(value: Option<&Value>) -> f64 {
    value.and_then(Value::as_f64).unwrap_or(0.0)
}

fn flag(value: Option<&Value>, fallback: bool) -> bool {
    value.and_then(Value::as_bool).unwrap_or(fallback)
}

fn string_list(value: Option<&Value>) -> Vec<String> {
    let mut out = Vec::new();
    if let Some(items) = value.and_then(Value::as_array) {
        for item in items {
            if let Some(text) = item.as_str() {
                out.push(text.to_owned());
            }
        }
    }
    out
}

fn key_event(op: &Map<String, Value>) -> KeyEvent {
    KeyEvent {
        code: text(op.get("code")),
        shift: flag(op.get("shift"), false),
        alt: flag(op.get("alt"), false),
        meta: flag(op.get("meta"), false),
        ctrl: flag(op.get("ctrl"), false),
        is_composing: flag(op.get("isComposing"), false),
    }
}

fn editing_state(op: &Map<String, Value>) -> (bool, Option<(f64, f64)>, f64) {
    let editing = flag(op.get("editing"), true);
    let selection = op
        .get("selection")
        .and_then(Value::as_array)
        .and_then(|items| {
            if items.len() >= 2 {
                match (items[0].as_f64(), items[1].as_f64()) {
                    (Some(a), Some(b)) => Some((a, b)),
                    _ => None,
                }
            } else {
                None
            }
        });
    (editing, selection, num(op.get("cursor")))
}

fn indicator_json(value: Option<&canvas_input::auto_layout::Indicator>) -> Value {
    match value {
        None => Value::Null,
        Some(indicator) => json!({
            "parentId": indicator.parent_id,
            "index": indicator.index,
            "x": indicator.x,
            "y": indicator.y,
            "length": indicator.length,
            "direction": indicator.direction,
        }),
    }
}

fn hover_from_json(value: Option<&Value>) -> AutoLayoutHover {
    let map = as_object(value);
    let node_id = text(map.and_then(|m| m.get("nodeId")));
    let kind = text(map.and_then(|m| m.get("kind")));
    match kind.as_str() {
        "padding" | "padding-value" => AutoLayoutHover::Padding {
            node_id,
            kind: if kind == "padding-value" {
                "padding-value"
            } else {
                "padding"
            },
            side: match map.and_then(|m| m.get("side")).and_then(Value::as_str) {
                Some("top") => "top",
                Some("right") => "right",
                Some("bottom") => "bottom",
                Some("left") => "left",
                _ => "",
            },
        },
        "spacing" | "spacing-value" => AutoLayoutHover::Spacing {
            node_id,
            kind: if kind == "spacing-value" {
                "spacing-value"
            } else {
                "spacing"
            },
            axis: if map.and_then(|m| m.get("axis")).and_then(Value::as_str) == Some("counter") {
                "counter"
            } else {
                "primary"
            },
            index: num(map.and_then(|m| m.get("index"))).round() as i64,
        },
        "children" => AutoLayoutHover::Children {
            node_id,
            index: num(map.and_then(|m| m.get("index"))).round() as i64,
        },
        _ => AutoLayoutHover::Frame { node_id },
    }
}

fn read_handle_props(
    raw: Option<&Value>,
    fallback_id: &str,
) -> Result<(String, String, Value), String> {
    if let Some(raw) = raw {
        canvas_input::world::validate_node_enums(raw)?;
    }
    let src = as_object(raw);
    let id = match src.and_then(|m| m.get("id")).and_then(Value::as_str) {
        Some(id) => id.to_owned(),
        None => fallback_id.to_owned(),
    };
    let kind = match src.and_then(|m| m.get("type")).and_then(Value::as_str) {
        Some(kind)
            if matches!(
                kind,
                "RECTANGLE"
                    | "POLYGON"
                    | "STAR"
                    | "ELLIPSE"
                    | "FRAME"
                    | "GROUP"
                    | "COMPONENT"
                    | "INSTANCE"
                    | "TEXT"
                    | "VECTOR"
                    | "LINE"
                    | "SLICE"
                    | "SECTION"
                    | "BOOLEAN_OPERATION"
                    | "COMPONENT_SET"
                    | "STICKY"
                    | "SHAPE_WITH_TEXT"
                    | "CONNECTOR"
            ) =>
        {
            kind
        }
        _ => "RECTANGLE",
    };
    let layout_mode = match src
        .and_then(|m| m.get("layoutMode"))
        .and_then(Value::as_str)
    {
        Some("HORIZONTAL") => "HORIZONTAL",
        Some("VERTICAL") => "VERTICAL",
        _ => "NONE",
    };
    let layout_wrap = match src
        .and_then(|m| m.get("layoutWrap"))
        .and_then(Value::as_str)
    {
        Some("WRAP") => "WRAP",
        _ => "NO_WRAP",
    };
    let primary_align = match src
        .and_then(|m| m.get("primaryAxisAlign"))
        .and_then(Value::as_str)
    {
        Some(align) if matches!(align, "MIN" | "CENTER" | "MAX" | "SPACE_BETWEEN") => align,
        _ => "MIN",
    };
    let positioning = match src
        .and_then(|m| m.get("layoutPositioning"))
        .and_then(Value::as_str)
    {
        Some("ABSOLUTE") => "ABSOLUTE",
        _ => "AUTO",
    };
    let visible = flag(src.and_then(|m| m.get("visible")), true);
    let mut props = Map::new();
    props.insert("x".into(), json!(num(src.and_then(|m| m.get("x")))));
    props.insert("y".into(), json!(num(src.and_then(|m| m.get("y")))));
    props.insert("width".into(), json!(num(src.and_then(|m| m.get("width")))));
    props.insert(
        "height".into(),
        json!(num(src.and_then(|m| m.get("height")))),
    );
    props.insert("layoutMode".into(), json!(layout_mode));
    props.insert("layoutWrap".into(), json!(layout_wrap));
    props.insert("primaryAxisAlign".into(), json!(primary_align));
    props.insert("layoutPositioning".into(), json!(positioning));
    props.insert("visible".into(), json!(visible));
    props.insert(
        "itemSpacing".into(),
        json!(num(src.and_then(|m| m.get("itemSpacing")))),
    );
    props.insert(
        "counterAxisSpacing".into(),
        json!(num(src.and_then(|m| m.get("counterAxisSpacing")))),
    );
    for key in ["paddingTop", "paddingRight", "paddingBottom", "paddingLeft"] {
        props.insert(key.into(), json!(num(src.and_then(|m| m.get(key)))));
    }
    Ok((id, kind.to_owned(), Value::Object(props)))
}

fn read_flow(value: Option<&Value>) -> FlowDrag {
    let src = as_object(value);
    FlowDrag {
        parent_id: text(src.and_then(|m| m.get("parentId"))),
        ids: string_list(src.and_then(|m| m.get("ids"))),
        others: string_list(src.and_then(|m| m.get("others"))),
        start: num(src.and_then(|m| m.get("start"))).trunc(),
    }
}

fn flow_json(flow: &FlowDrag) -> Value {
    json!({
        "parentId": flow.parent_id,
        "ids": flow.ids,
        "others": flow.others,
        "start": flow.start,
    })
}

fn world_node_spec(op: &Map<String, Value>) -> (Value, String) {
    let spec = as_object(op.get("node"));
    let id = match spec.and_then(|m| m.get("id")).and_then(Value::as_str) {
        Some(id) if !id.is_empty() => id.to_owned(),
        _ => "n".to_owned(),
    };
    let kind = match spec.and_then(|m| m.get("type")).and_then(Value::as_str) {
        Some(kind) if !kind.is_empty() => kind.to_owned(),
        _ => "RECTANGLE".to_owned(),
    };
    let props = match spec.and_then(|m| m.get("props")) {
        Some(Value::Object(map)) => Value::Object(map.clone()),
        _ => Value::Object(Map::new()),
    };
    let node = json!({
        "id": id,
        "type": kind,
        "parentId": "$page",
        "props": props,
    });
    let mut nodes = vec![node];
    if let Some(extra) = op.get("extraNodes").and_then(Value::as_array) {
        nodes.extend(extra.iter().cloned());
    }
    (Value::Array(nodes), id)
}

fn handle_kind_from_name(name: &str) -> Option<HandleKind> {
    HandleKind::from_name(name)
}

fn radius_corner_from_name(name: &str) -> Option<RadiusCorner> {
    Some(match name {
        "topLeft" => RadiusCorner::TopLeft,
        "topRight" => RadiusCorner::TopRight,
        "bottomRight" => RadiusCorner::BottomRight,
        "bottomLeft" => RadiusCorner::BottomLeft,
        "point" => RadiusCorner::Point,
        _ => return None,
    })
}

fn edit_state(op: &Map<String, Value>) -> Option<EditState> {
    match op.get("state") {
        Some(value @ Value::Object(_)) => Some(EditState::from_json(Some(value))),
        _ => None,
    }
}

fn js_text(id: &JsString) -> String {
    String::from_utf16_lossy(&id.0)
}

fn opt_js_text(value: Option<&JsString>) -> Value {
    match value {
        Some(id) => Value::String(js_text(id)),
        None => Value::Null,
    }
}

fn static_tool(name: &str) -> &'static str {
    match name {
        "SELECT" => "SELECT",
        "SCALE" => "SCALE",
        "HAND" => "HAND",
        "PEN" => "PEN",
        "PENCIL" => "PENCIL",
        "TEXT" => "TEXT",
        "STICKY" => "STICKY",
        "ZOOM" => "ZOOM",
        "CONNECTOR" => "CONNECTOR",
        "EYEDROPPER" => "EYEDROPPER",
        "FRAME" => "FRAME",
        "RECTANGLE" => "RECTANGLE",
        "ELLIPSE" => "ELLIPSE",
        "LINE" => "LINE",
        "STAR" => "STAR",
        "POLYGON" => "POLYGON",
        "SECTION" => "SECTION",
        "SLICE" => "SLICE",
        "COMMENT" => "COMMENT",
        "SHAPE_WITH_TEXT" => "SHAPE_WITH_TEXT",
        _ => "__INVALID_TOOL__",
    }
}

fn gesture_pointer(spec: &Map<String, Value>, editor: &Editor) -> Pointer {
    let sx = num(spec.get("sx"));
    let sy = num(spec.get("sy"));
    let zoom = editor.view.place.zoom;
    let pan_x = editor.view.place.pan_x;
    let pan_y = editor.view.place.pan_y;
    Pointer {
        cx: (sx - pan_x) / zoom,
        cy: (sy - pan_y) / zoom,
        sx,
        sy,
        button: num(spec.get("button")) as u8,
        shift: flag(spec.get("shift"), false),
        alt: flag(spec.get("alt"), false),
        meta: flag(spec.get("meta"), false),
        ctrl: flag(spec.get("ctrl"), false),
    }
}

fn gesture_node_json(node: &SceneNode) -> Value {
    json!({
        "id": js_text(&node.id.value().cloned().unwrap_or_default()),
        "canonical": encode_node(node)
    })
}

fn vec2_json(x: f64, y: f64) -> Value {
    json!({ "x": x, "y": y })
}

fn gradient_edit_json(editor: &Editor) -> Value {
    match editor.gradient_edit_state() {
        Some(edit) => json!({
            "nodeId": js_text(&edit.node),
            "paint": match edit.paint {
                core_editor::e5::gradient_edit::PaintList::Fills => "fills",
                core_editor::e5::gradient_edit::PaintList::Strokes => "strokes",
            },
            "index": edit.index,
            "stop": edit.stop,
        }),
        None => Value::Null,
    }
}

fn gradient_layout_json(g: &Graph, editor: &Editor, viewport: (f64, f64, f64)) -> Value {
    let Some(layout) = canvas_input::edit_handles::edited_gradient_layout(
        g,
        editor.gradient_edit_state(),
        viewport,
        None,
    ) else {
        return Value::Null;
    };
    let point = |p: canvas_input::edit_handles::Vec2| vec2_json(p.x, p.y);
    let dots: Vec<Value> = layout
        .dots
        .iter()
        .map(|(handle, point_value)| json!({ "handle": handle, "point": point(*point_value) }))
        .collect();
    let ellipse = match layout.ellipse {
        Some((center, rx, ry)) => json!({
            "center": point(center),
            "radiusX": point(rx),
            "radiusY": point(ry),
        }),
        None => Value::Null,
    };
    let stops: Vec<Value> = layout
        .stops
        .iter()
        .map(|stop| {
            json!({
                "index": stop.index,
                "anchor": point(stop.anchor),
                "center": point(stop.center),
                "pointing": point(stop.pointing),
            })
        })
        .collect();
    json!({
        "type": layout.kind,
        "dots": dots,
        "line": { "from": point(layout.line_from), "to": point(layout.line_to) },
        "ellipse": ellipse,
        "stops": stops,
    })
}

fn image_edit_json(editor: &Editor) -> Value {
    match editor.image_edit_state() {
        Some((node, index)) => json!({ "nodeId": js_text(&node), "index": index }),
        None => Value::Null,
    }
}

fn image_crop_layout_json(g: &Graph, editor: &Editor, viewport: (f64, f64, f64)) -> Value {
    let state = editor.image_edit_state();
    let Some(layout) =
        canvas_input::edit_handles::edited_image_layout(g, state.as_ref(), viewport, None)
    else {
        return Value::Null;
    };
    let point = |p: canvas_input::edit_handles::Vec2| vec2_json(p.x, p.y);
    let quad = |q: &[canvas_input::edit_handles::Vec2; 4]| -> Vec<Value> {
        q.iter().map(|p| point(*p)).collect()
    };
    json!({
        "frame": quad(&layout.frame),
        "image": quad(&layout.image),
        "croppable": layout.croppable,
    })
}

fn selected_connector<'a>(editor: &Editor, g: &'a Graph) -> Option<&'a SceneNode> {
    if editor.state.selected_ids.len() != 1 {
        return None;
    }
    let node = g.node(&editor.state.selected_ids[0])?;
    (canvas_input::world::kind_of(node) == "CONNECTOR").then_some(node)
}

fn connector_screen_ends_json(
    g: &Graph,
    editor: &Editor,
    gesture: &Gesture,
    viewport: (f64, f64, f64),
) -> Value {
    let Some(connector) = selected_connector(editor, g) else {
        return Value::Null;
    };
    let preview = gesture
        .canvas
        .rotation_preview
        .as_ref()
        .map(|(node, angle)| (node, *angle));
    match canvas_input::edit_handles::connector_screen_ends(g, connector, viewport, preview) {
        Some((start, end)) => json!({
            "start": vec2_json(start.x, start.y),
            "end": vec2_json(end.x, end.y),
        }),
        None => Value::Null,
    }
}

fn connector_route_handles_json(
    g: &Graph,
    editor: &Editor,
    gesture: &Gesture,
    viewport: (f64, f64, f64),
) -> Value {
    let Some(connector) = selected_connector(editor, g) else {
        return Value::Null;
    };
    let preview = gesture
        .canvas
        .rotation_preview
        .as_ref()
        .map(|(node, angle)| (node, *angle));
    let handles =
        canvas_input::edit_handles::connector_route_handles(g, connector, viewport, preview);
    Value::Array(
        handles
            .into_iter()
            .map(|handle| match handle {
                canvas_input::edit_handles::ConnectorRouteHandle::Curve { at } => {
                    json!({ "kind": "curve", "at": vec2_json(at.x, at.y) })
                }
                canvas_input::edit_handles::ConnectorRouteHandle::Segment {
                    index,
                    at,
                    vertical,
                    length,
                } => json!({
                    "kind": "segment",
                    "index": index,
                    "at": vec2_json(at.x, at.y),
                    "vertical": vertical,
                    "length": length,
                }),
            })
            .collect(),
    )
}

fn gesture_snapshot(editor: &Editor, g: &Graph, gesture: &Gesture) -> Value {
    let mut nodes: Vec<Value> = g.nodes().map(gesture_node_json).collect();
    nodes.sort_by(|a, b| {
        let a = a.get("id").and_then(Value::as_str).unwrap_or_default();
        let b = b.get("id").and_then(Value::as_str).unwrap_or_default();
        a.cmp(b)
    });
    let selected: Vec<Value> = editor
        .state
        .selected_ids
        .iter()
        .map(|id| Value::String(js_text(id)))
        .collect();
    let drag = match &gesture.drag {
        Some(GestureDrag::Move(d)) => {
            let originals: Vec<Value> = d
                .originals
                .iter()
                .map(|orig| json!([js_text(&orig.id), orig.x, orig.y, js_text(&orig.parent_id)]))
                .collect();
            json!({
                "type": "move",
                "startX": d.start_x,
                "startY": d.start_y,
                "currentX": d.current_x,
                "currentY": d.current_y,
                "appliedDx": d.applied_dx,
                "appliedDy": d.applied_dy,
                "dragStarted": d.drag_started,
                "duplicated": d.duplicated,
                "keepParents": d.keep_parents,
                "originals": originals,
                "clickDeselectsId": d.click_deselects_id.as_ref().map(js_text),
                "selectOnClick": d.select_on_click.as_ref().map(js_text),
                "autoLayoutParentId": d.auto_layout_parent_id.as_ref().map(js_text),
                "brokeFromAutoLayout": d.broke_from_auto_layout,
                "flowSlots": d.flow_slots.clone()
            })
        }
        Some(GestureDrag::Resize(_)) => json!({ "type": "resize" }),
        Some(GestureDrag::Rotate(_)) => json!({ "type": "rotate" }),
        Some(GestureDrag::TextSelect(_)) => json!({ "type": "text-select" }),
        Some(GestureDrag::Handled(handled)) => json!({ "type": handled.kind() }),
        Some(GestureDrag::Guide(_)) => json!({ "type": "guide" }),
        Some(GestureDrag::Vector(drag)) => json!({ "type": drag.kind() }),
        Some(GestureDrag::ConnectorDraw(_)) => json!({ "type": "connector-draw" }),
        None => match &gesture.canvas.drag {
            Some(drag) => json!({ "type": drag.kind() }),
            None => Value::Null,
        },
    };
    let guides: Vec<Value> = gesture
        .guide_guides
        .iter()
        .map(|guide| {
            json!({
                "axis": guide.axis,
                "position": guide.position,
                "from": guide.from,
                "to": guide.to,
                "marks": guide.marks.clone(),
                "spacing": guide.spacing
            })
        })
        .collect();
    let indicator = match &editor.view.layout_insert_indicator {
        Some(indicator) => json!({
            "parentId": js_text(&indicator.parent_id),
            "index": indicator.index,
            "x": indicator.x,
            "y": indicator.y,
            "length": indicator.length,
            "direction": indicator.direction
        }),
        None => Value::Null,
    };
    let rotation_preview = match &gesture.canvas.rotation_preview {
        Some((id, angle)) => json!({ "nodeId": js_text(id), "angle": angle }),
        None => Value::Null,
    };
    let auto_layout_hover = match &editor.view.auto_layout_hover {
        Some(hover) => json!({
            "nodeId": js_text(&hover.node_id),
            "kind": hover.kind,
            "axis": hover.axis,
            "index": hover.index,
            "side": hover.side
        }),
        None => Value::Null,
    };
    let marquee = match &editor.view.marquee {
        Some(rect) => json!({
            "x": rect[0],
            "y": rect[1],
            "width": rect[2],
            "height": rect[3]
        }),
        None => Value::Null,
    };
    let mut depth = 0u64;
    while editor.undo.peek_undo(depth as f64).is_some() {
        depth += 1;
        if depth > 100_000 {
            break;
        }
    }
    let pencil = match canvas_input::pencil::live_stroke(editor) {
        Some(stroke) => json!({
            "points": stroke.points.iter().map(|(x, y)| json!({ "x": x, "y": y })).collect::<Vec<_>>(),
            "preview": { "color": stroke.color, "weight": stroke.weight }
        }),
        None => Value::Null,
    };
    let viewport_tuple = (
        editor.view.place.pan_x,
        editor.view.place.pan_y,
        editor.view.place.zoom,
    );
    json!({
        "gradientEdit": gradient_edit_json(editor),
        "gradientLayout": gradient_layout_json(g, editor, viewport_tuple),
        "imageEdit": image_edit_json(editor),
        "imageCropLayout": image_crop_layout_json(g, editor, viewport_tuple),
        "connectorScreenEnds": connector_screen_ends_json(g, editor, gesture, viewport_tuple),
        "connectorRouteHandles": connector_route_handles_json(g, editor, gesture, viewport_tuple),
        "connectorTarget": match gesture.connector_target() {
            Some((id, magnet)) => json!({ "nodeId": js_text(&id), "magnet": magnet }),
            None => Value::Null,
        },
        "nodes": nodes,
        "selectedIds": selected,
        "enteredContainerId": opt_js_text(editor.state.entered_container_id.as_ref()),
        "editingTextId": opt_js_text(editor.e6.editing_text_id.as_ref()),
        "textEdit": match &gesture.text_edit {
            Some(text) => json!({
                "nodeId": js_text(&text.node_id),
                "text": String::from_utf16_lossy(&text.text),
                "cursor": text.cursor,
                "selectionAnchor": text.anchor
            }),
            None => Value::Null,
        },
        "pencil": pencil,
        "autoLayoutValueEdit": match &gesture.value_edit {
            Some(edit) => json!({
                "nodeId": js_text(&edit.node_id),
                "field": edit.field,
                "gap": edit.gap,
                "value": edit.value
            }),
            None => Value::Null,
        },
        "cursor": gesture.cursor,
        "drag": drag,
        "snapGuides": guides,
        "guides": canvas_input::guide_drags::guide_state_json(gesture),
        "dropTargetId": opt_js_text(editor.view.drop_target_id.as_ref()),
        "layoutInsertIndicator": indicator,
        "rotationPreview": rotation_preview,
        "hoveredNodeId": opt_js_text(editor.view.hovered_node_id.as_ref()),
        "autoLayoutHover": auto_layout_hover,
        "pen": match editor.pen_state() {
            Some(ps) => json!({
                "count": ps.vertices.len(),
                "first": ps.vertices.first().map(|v| json!({ "x": v.x, "y": v.y })),
                "pendingClose": ps.pending_close,
                "snapVertices": editor.pen_snap_vertices().iter().map(|(x, y)| json!({ "x": x, "y": y })).collect::<Vec<_>>()
            }),
            None => Value::Null,
        },
        "nodeEditState": match &gesture.node_edit {
            Some(es) => canvas_input::vector_engine::snapshot_json(es),
            None => Value::Null,
        },
        "shapeHandleHover": match &gesture.shape_handle_hover {
            Some(hover) => json!({
                "nodeId": hover.node_id,
                "single": hover.single,
                "handle": hover.handle.map(|h| h.name()),
                "label": hover.label,
                "pointer": { "x": hover.pointer.0, "y": hover.pointer.1 }
            }),
            None => Value::Null,
        },
        "transforming": editor.view.transforming,
        "measurementMode": editor.view.measurement_mode,
        "marquee": marquee,
        "undo": {
            "depth": depth,
            "canUndo": editor.undo.can_undo(),
            "canRedo": editor.undo.can_redo(),
            "undoLabel": editor.undo.undo_label().map(js_text),
            "redoLabel": editor.undo.redo_label().map(js_text)
        }
    })
}

fn run_gesture(op: &Map<String, Value>) -> Result<Value, String> {
    // Every node description is checked before a missing id drops it, as the TS driver does.
    let nodes = match op.get("nodes").and_then(Value::as_array) {
        Some(items) => {
            for item in items {
                canvas_input::world::validate_node_enums(item)?;
            }
            Some(Value::Array(
                items
                    .iter()
                    .filter(|item| {
                        as_object(Some(item))
                            .and_then(|spec| spec.get("id"))
                            .and_then(Value::as_str)
                            .is_some_and(|id| !id.is_empty())
                    })
                    .cloned()
                    .collect(),
            ))
        }
        None => None,
    };
    let world = build_world(nodes.as_ref())?;
    let mut graph = world.graph;
    let mut editor = Editor::new(&graph)?;
    // The driver attaches a renderer (`setCanvasKit`), whose first call lays out the stale
    // current page (`pages.layOutStaleCurrentPage`).
    let page = editor.state.current_page_id.clone();
    let layout = &mut editor.layout;
    graph.apply_derived_layout_during(|g| {
        core_editor::layout::compute_all_layouts(layout, g, Some(&page))
    })?;
    if let Some(viewport) = as_object(op.get("viewport")) {
        if let Some(zoom) = viewport.get("zoom").and_then(Value::as_f64) {
            editor.view.place.zoom = zoom;
        }
        if let Some(pan_x) = viewport.get("panX").and_then(Value::as_f64) {
            editor.view.place.pan_x = pan_x;
        }
        if let Some(pan_y) = viewport.get("panY").and_then(Value::as_f64) {
            editor.view.place.pan_y = pan_y;
        }
    }
    if let Some(tool) = op.get("tool").and_then(Value::as_str) {
        editor.view.active_tool = static_tool(tool);
    }
    if let Some(selection) = op.get("selection").and_then(Value::as_array) {
        let ids: Vec<JsString> = selection
            .iter()
            .filter_map(Value::as_str)
            .map(JsString::from)
            .collect();
        if !ids.is_empty() {
            editor.select(&graph, &ids, false)?;
        }
    }
    if let Some(ge) = as_object(op.get("gradientEdit")) {
        editor.set_gradient_edit_state(Some(core_editor::e5::gradient_edit::GradientEdit {
            node: JsString::from(text(ge.get("nodeId")).as_str()),
            paint: if text(ge.get("paint")) == "strokes" {
                core_editor::e5::gradient_edit::PaintList::Strokes
            } else {
                core_editor::e5::gradient_edit::PaintList::Fills
            },
            index: num(ge.get("index")).trunc(),
            stop: num(ge.get("stop")).trunc(),
        }));
    }
    if let Some(ie) = as_object(op.get("imageEdit")) {
        let node_id = JsString::from(text(ie.get("nodeId")).as_str());
        let Some(index) = ie.get("index").and_then(Value::as_f64) else {
            return Err("invalid imageEdit index".to_owned());
        };
        let fill_count = graph
            .node(&node_id)
            .and_then(|node| node.fills.value().map(|fills| fills.len()))
            .unwrap_or(0);
        if !index.is_finite() || index.fract() != 0.0 || index < 0.0 || index >= fill_count as f64 {
            return Err("invalid imageEdit index".to_owned());
        }
        editor.set_image_edit_state(Some((node_id, index as usize)));
    }
    if let Some(pc) = as_object(op.get("pageColor")) {
        editor.set_page_color(
            &mut graph,
            &scene_graph::types::Color {
                r: num(pc.get("r")),
                g: num(pc.get("g")),
                b: num(pc.get("b")),
                a: num(pc.get("a")),
            },
        )?;
    }
    let mut gesture = Gesture::new();
    gesture.show_rulers = flag(op.get("rulers"), false);
    let mut steps = vec![gesture_snapshot(&editor, &graph, &gesture)];
    let events = op
        .get("events")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let base_now = op
        .get("startAt")
        .and_then(Value::as_f64)
        .unwrap_or(1_000_000.0);
    let mut image_drag_start: Option<String> = None;
    for (index, step) in events.iter().enumerate() {
        let Some(spec) = as_object(Some(step)) else {
            continue;
        };
        let now = spec
            .get("at")
            .and_then(Value::as_f64)
            .unwrap_or(base_now + index as f64 * 1000.0);
        gesture.advance_time(&mut editor, &mut graph, now)?;
        let kind = text(spec.get("type"));
        let old_kind = gesture.drag_kind();
        let selected_before = editor.state.selected_ids.clone();
        let image_edit_node_before = editor.image_edit_state().map(|(id, _)| {
            graph
                .node(&id)
                .map(scene_graph::types::encode_node)
                .unwrap_or_default()
        });
        match kind.as_str() {
            "viewport" => {
                if let Some(zoom) = spec.get("zoom").and_then(Value::as_f64) {
                    editor.view.place.zoom = zoom;
                }
                if let Some(pan_x) = spec.get("panX").and_then(Value::as_f64) {
                    editor.view.place.pan_x = pan_x;
                }
                if let Some(pan_y) = spec.get("panY").and_then(Value::as_f64) {
                    editor.view.place.pan_y = pan_y;
                }
            }
            "tool" => {
                let tool = text(spec.get("tool"));
                editor.view.active_tool =
                    static_tool(if tool.is_empty() { "SELECT" } else { &tool });
            }
            "valueEditUpdate" => {
                gesture.value_edit_update(&mut editor, &mut graph, num(spec.get("value")))?;
            }
            "valueEditCommit" => {
                gesture.value_edit_commit(&mut editor, &mut graph, num(spec.get("value")))?;
            }
            "valueEditCancel" => {
                gesture.value_edit_cancel(&mut editor, &mut graph)?;
            }
            "select" => {
                let ids: Vec<JsString> = spec
                    .get("ids")
                    .and_then(Value::as_array)
                    .map(|items| {
                        items
                            .iter()
                            .filter_map(Value::as_str)
                            .map(JsString::from)
                            .collect()
                    })
                    .unwrap_or_default();
                editor.select(&graph, &ids, flag(spec.get("additive"), false))?;
            }
            "down" | "mousedown" | "pointerdown" => {
                let pointer = gesture_pointer(spec, &editor);
                if kind != "pointerdown" {
                    gesture.press(&mut editor, &mut graph, pointer)?;
                }
            }
            "move" | "mousemove" => {
                let pointer = gesture_pointer(spec, &editor);
                gesture.hover(&mut editor, &mut graph, &pointer)?;
                gesture.move_to(&mut editor, &mut graph, pointer)?;
            }
            "up" | "mouseup" | "pointerup" => {
                gesture.release(&mut editor, &mut graph)?;
            }
            "pointercancel" | "blur" => {
                gesture.cancel_interaction(&mut editor, &mut graph)?;
            }
            "leave" => {
                gesture.leave(&mut editor);
            }
            "dblclick" => {
                let pointer = gesture_pointer(spec, &editor);
                gesture.double_click(&mut editor, &mut graph, &pointer)?;
            }
            "pageColor" => {
                editor.set_page_color(
                    &mut graph,
                    &scene_graph::types::Color {
                        r: num(spec.get("r")),
                        g: num(spec.get("g")),
                        b: num(spec.get("b")),
                        a: num(spec.get("a")),
                    },
                )?;
            }
            "restyle" => {
                let id = JsString::from(text(spec.get("id")).as_str());
                let changes = match spec.get("changes") {
                    Some(Value::Object(changes)) => Value::Object(changes.clone()),
                    _ => json!({}),
                };
                let patch_text = serde_json::to_string(&changes).map_err(|e| e.to_string())?;
                let patch = scene_graph::types::decode_node_patch(&patch_text)?;
                editor.update_node(&mut graph, &id, &patch)?;
                editor.observe_pencil_style_update(&graph, &id, &patch);
            }
            "deleteNode" => {
                let id = JsString::from(text(spec.get("id")).as_str());
                graph.delete_node(&id)?;
            }
            "alignVertices" => {
                let or = |key: &str, default: &str| {
                    let word = text(spec.get(key));
                    if word.is_empty() {
                        default.to_owned()
                    } else {
                        word
                    }
                };
                let (axis, mode) = (or("axis", "horizontal"), or("mode", "min"));
                gesture.node_edit_align(&mut editor, &axis, &mode);
            }
            "keydown" => {
                let code = text(spec.get("code"));
                let chord = KeyChord {
                    code: code.clone(),
                    key: text(spec.get("key")),
                    shift: flag(spec.get("shift"), false),
                    alt: flag(spec.get("alt"), false),
                    meta: flag(spec.get("meta"), false),
                    ctrl: flag(spec.get("ctrl"), false),
                };
                if !gesture.node_edit_key(&mut editor, &mut graph, &chord)? {
                    gesture.key_down(&mut editor, &mut graph, &code)?;
                    gesture.selection_key_down(&mut editor, &mut graph, &chord)?;
                }
                let key = {
                    let value = text(spec.get("key"));
                    if value.is_empty() {
                        code.clone()
                    } else {
                        value
                    }
                };
                gesture.refresh_connector_drag(
                    &mut editor,
                    &mut graph,
                    &key,
                    flag(spec.get("shift"), false),
                    flag(spec.get("meta"), false),
                    flag(spec.get("ctrl"), false),
                )?;
            }
            "keyup" => {
                let code = text(spec.get("code"));
                gesture.key_up(&mut editor, &mut graph, &code)?;
                let key = {
                    let value = text(spec.get("key"));
                    if value.is_empty() {
                        code.clone()
                    } else {
                        value
                    }
                };
                gesture.refresh_connector_drag(
                    &mut editor,
                    &mut graph,
                    &key,
                    flag(spec.get("shift"), false),
                    flag(spec.get("meta"), false),
                    flag(spec.get("ctrl"), false),
                )?;
            }
            _ => {}
        }
        if kind != "down" && kind != "mousedown" && editor.state.selected_ids != selected_before {
            gesture.cancel_on_selection_change(&mut editor, &mut graph, old_kind, false)?;
            gesture.value_edit_on_selection_change(&mut editor, &mut graph)?;
        }
        if let Some((id, _)) = editor.image_edit_state() {
            let now = graph
                .node(&id)
                .map(scene_graph::types::encode_node)
                .unwrap_or_default();
            if old_kind.is_none() && (gesture.drag.is_some() || gesture.canvas.drag.is_some()) {
                image_drag_start = image_edit_node_before.clone();
            }
            let drag_ended =
                old_kind.is_some() && gesture.drag.is_none() && gesture.canvas.drag.is_none();
            let committed_up =
                drag_ended && matches!(kind.as_str(), "up" | "mouseup" | "pointerup");
            if committed_up {
                let changed = image_drag_start.take().is_some_and(|before| before != now);
                if changed {
                    editor.sync_image_edit(&graph);
                    if editor.image_edit_state().is_none() {
                        gesture.refresh_after_image_edit(&mut editor, &mut graph)?;
                    }
                }
            } else if gesture.drag.is_none() && gesture.canvas.drag.is_none() {
                let drag_cancelled =
                    old_kind.is_some() && !matches!(kind.as_str(), "up" | "mouseup" | "pointerup");
                let changed = !drag_cancelled
                    && image_edit_node_before
                        .as_deref()
                        .is_some_and(|before| before != now);
                if changed {
                    editor.sync_image_edit(&graph);
                    if editor.image_edit_state().is_none() {
                        gesture.refresh_after_image_edit(&mut editor, &mut graph)?;
                    }
                }
            }
        } else {
            image_drag_start = None;
        }
        steps.push(gesture_snapshot(&editor, &graph, &gesture));
    }
    Ok(json!({ "steps": steps }))
}

fn run_op(op: &Map<String, Value>) -> Result<Value, String> {
    match text(op.get("op")).as_str() {
        "gesture" => run_gesture(op),
        "editHitVertex" => {
            let Some(state) = edit_state(op) else {
                return Ok(Value::Null);
            };
            Ok(
                match hit_test_edit_vertex(
                    &state,
                    num(op.get("cx")),
                    num(op.get("cy")),
                    num(op.get("zoom")),
                ) {
                    Some(index) => json!(index),
                    None => Value::Null,
                },
            )
        }
        "editHitSegment" => {
            let Some(state) = edit_state(op) else {
                return Ok(Value::Null);
            };
            Ok(
                match hit_test_edit_segment(
                    &state,
                    num(op.get("cx")),
                    num(op.get("cy")),
                    num(op.get("zoom")),
                )? {
                    Some(index) => json!(index),
                    None => Value::Null,
                },
            )
        }
        "editHitRegion" => {
            let Some(state) = edit_state(op) else {
                return Ok(Value::Null);
            };
            Ok(
                match hit_test_edit_region(
                    &state,
                    num(op.get("cx")),
                    num(op.get("cy")),
                    num(op.get("zoom")),
                )? {
                    Some(index) => json!(index),
                    None => Value::Null,
                },
            )
        }
        "editHitHandle" => {
            let Some(state) = edit_state(op) else {
                return Ok(Value::Null);
            };
            Ok(
                match hit_test_edit_handle(
                    &state,
                    num(op.get("cx")),
                    num(op.get("cy")),
                    num(op.get("zoom")),
                )? {
                    None => Value::Null,
                    Some((segment_index, tangent_field, vertex_index)) => json!({
                        "segmentIndex": segment_index,
                        "tangentField": tangent_field,
                        "vertexIndex": vertex_index,
                    }),
                },
            )
        }
        "editIsEndpoint" => {
            let Some(state) = edit_state(op) else {
                return Ok(json!(false));
            };
            Ok(json!(is_endpoint(
                num(op.get("vertexIndex")),
                &state.segments
            )))
        }
        "editVerticesInRect" => {
            let Some(state) = edit_state(op) else {
                return Ok(json!([]));
            };
            Ok(json!(edit_vertices_in_rect(
                &state,
                num(op.get("rx")),
                num(op.get("ry")),
                num(op.get("rw")),
                num(op.get("rh")),
            )))
        }
        "nodeEditDoubleClick" => {
            let state = edit_state(op);
            let active_tool = match op.get("activeTool").and_then(Value::as_str) {
                Some(tool) if !tool.is_empty() => tool.to_owned(),
                _ => "SELECT".to_owned(),
            };
            let result = handle_node_edit_double_click(
                state.as_ref(),
                &active_tool,
                num(op.get("cx")),
                num(op.get("cy")),
                num(op.get("zoom")),
                flag(op.get("meta"), false) || flag(op.get("ctrl"), false),
            )?;
            Ok(json!({
                "result": result.result,
                "calls": result.calls,
            }))
        }
        "nodeEditHover" => {
            let mut state = edit_state(op);
            let result = update_node_edit_hover(
                state.as_mut(),
                num(op.get("cx")),
                num(op.get("cy")),
                num(op.get("zoom")),
            )?;
            Ok(json!({
                "result": result.result,
                "hoveredHandleInfo": match &result.hovered_handle_info {
                    Some((segment_index, field)) => json!({
                        "segmentIndex": segment_index,
                        "tangentField": field,
                    }),
                    None => Value::Null,
                },
                "hoveredRegion": result.hovered_region,
                "repaints": result.repaints,
            }))
        }
        "bendHandleMove" => {
            let state = edit_state(op).unwrap_or_else(|| EditState::from_json(Some(&json!({}))));
            let raw_drag = as_object(op.get("drag"));
            let samples: Vec<Vector> = raw_drag
                .and_then(|d| d.get("dragSamples"))
                .and_then(Value::as_array)
                .map(|items| {
                    items
                        .iter()
                        .map(|item| {
                            let entry = as_object(Some(item));
                            Vector {
                                x: num(entry.and_then(|e| e.get("x"))),
                                y: num(entry.and_then(|e| e.get("y"))),
                            }
                        })
                        .collect()
                })
                .unwrap_or_default();
            let locked_mode = raw_drag
                .and_then(|d| d.get("lockedMode"))
                .and_then(Value::as_str)
                .map(str::to_owned);
            let target_segment_index = raw_drag
                .and_then(|d| d.get("targetSegmentIndex"))
                .and_then(Value::as_f64);
            let target_tangent_field = raw_drag
                .and_then(|d| d.get("targetTangentField"))
                .and_then(Value::as_str)
                .map(str::to_owned);
            let result = handle_bend_handle_move(
                &state,
                num(raw_drag.and_then(|d| d.get("vertexIndex"))),
                num(raw_drag.and_then(|d| d.get("startX"))),
                num(raw_drag.and_then(|d| d.get("startY"))),
                locked_mode,
                samples,
                target_segment_index,
                target_tangent_field,
                num(op.get("cx")),
                num(op.get("cy")),
                flag(op.get("alt"), false),
            )?;
            Ok(json!({
                "lockedMode": result.locked_mode,
                "dragSamples": result.drag_samples.iter().map(|s| json!({"x": s.x, "y": s.y})).collect::<Vec<_>>(),
                "targetSegmentIndex": result.target_segment_index,
                "targetTangentField": result.target_tangent_field,
                "calls": result.calls,
            }))
        }
        "pixelGridSnap" => {
            let step = op.get("step").and_then(Value::as_f64).unwrap_or(1.0);
            let (dx, dy) = compute_pixel_grid_snap(
                (
                    num(op.get("x")),
                    num(op.get("y")),
                    num(op.get("width")),
                    num(op.get("height")),
                ),
                step,
            );
            Ok(json!({
                "delta": { "x": dx, "y": dy },
                "guides": [],
            }))
        }
        "vertexSnap" => {
            let point = (num(op.get("pointX")), num(op.get("pointY")));
            let vertices: Vec<(f64, f64)> = op
                .get("vertices")
                .and_then(Value::as_array)
                .map(|items| {
                    items
                        .iter()
                        .map(|item| {
                            let entry = as_object(Some(item));
                            (
                                num(entry.and_then(|m| m.get("x"))),
                                num(entry.and_then(|m| m.get("y"))),
                            )
                        })
                        .collect()
                })
                .unwrap_or_default();
            let (snapped, guides) = resolve_vertex_snap(
                point,
                &vertices,
                flag(op.get("geometry"), true),
                num(op.get("zoom")),
            );
            Ok(json!({
                "point": { "x": snapped.0, "y": snapped.1 },
                "guides": guides.iter().map(|guide| guide.to_json()).collect::<Vec<_>>(),
            }))
        }
        "guideHitTest" => {
            let world = build_world(op.get("nodes"))?;
            let page_id = String::from_utf16_lossy(&world.page_id.0);
            let viewport = GuideViewport {
                pan_x: num(op.get("panX")),
                pan_y: num(op.get("panY")),
                zoom: num(op.get("zoom")),
                width: num(op.get("width")),
                height: num(op.get("height")),
            };
            let hit = hit_test_guides(
                &world.graph,
                &page_id,
                &viewport,
                num(op.get("sx")),
                num(op.get("sy")),
                5.0,
            );
            Ok(match hit {
                None => Value::Null,
                Some(hit) => json!({
                    "ownerId": hit.owner_id,
                    "guideId": hit.guide_id,
                    "axis": guide_axis_name(hit.axis),
                    "position": hit.position,
                    "distance": hit.distance,
                }),
            })
        }
        "guideRedline" => {
            let world = build_world(op.get("nodes"))?;
            let page_id = String::from_utf16_lossy(&world.page_id.0);
            let axis = if text(op.get("axis")) == "x" {
                "x"
            } else {
                "y"
            };
            let redline = compute_guide_redline(
                &world.graph,
                &page_id,
                &text(op.get("frameId")),
                axis,
                num(op.get("position")),
                flag(op.get("deep"), false),
            );
            Ok(match redline {
                None => Value::Null,
                Some(redline) => json!({
                    "segment": {
                        "axis": redline.segment.axis,
                        "from": redline.segment.from,
                        "to": redline.segment.to,
                        "value": redline.segment.value,
                        "cross": redline.segment.cross,
                    },
                    "targetId": redline.target_id,
                }),
            })
        }
        "selectedGuideFrame" => {
            let world = build_world(op.get("nodes"))?;
            let page_id = String::from_utf16_lossy(&world.page_id.0);
            let selected = string_list(op.get("selectedIds"));
            Ok(
                match selected_top_level_guide_frame_id(&world.graph, &selected, &page_id) {
                    Some(id) => json!(id),
                    None => Value::Null,
                },
            )
        }
        "transformZone" => {
            let rect = canvas_input::handles::Rect {
                x: num(op.get("rx")),
                y: num(op.get("ry")),
                width: num(op.get("rw")),
                height: num(op.get("rh")),
            };
            Ok(
                match transform_zone_at(
                    (num(op.get("x")), num(op.get("y"))),
                    rect,
                    num(op.get("zoom")),
                ) {
                    None => Value::Null,
                    Some(TransformZone::Resize(handle)) => {
                        json!({ "kind": "resize", "handle": handle })
                    }
                    Some(TransformZone::Rotate(corner)) => {
                        json!({ "kind": "rotate", "corner": corner })
                    }
                },
            )
        }
        "pressesTinyLayer" => {
            let rect = canvas_input::handles::Rect {
                x: num(op.get("rx")),
                y: num(op.get("ry")),
                width: num(op.get("rw")),
                height: num(op.get("rh")),
            };
            Ok(json!(presses_tiny_layer(
                (num(op.get("x")), num(op.get("y"))),
                rect,
                num(op.get("zoom"))
            )))
        }
        "cursors" => Ok(json!({
            "move": move_cursor(),
            "resize": build_resize_cursor(num(op.get("angle"))),
            "rotate": build_rotation_cursor(num(op.get("rotateAngle"))),
        })),
        "shapeHandleHover" => {
            let (nodes, node_id) = world_node_spec(op);
            let world = build_world(Some(&nodes))?;
            let active_tool = match op.get("activeTool").and_then(Value::as_str) {
                Some(tool) if !tool.is_empty() => tool.to_owned(),
                _ => "SELECT".to_owned(),
            };
            let selected = match op.get("selectedIds") {
                Some(Value::Array(_)) => string_list(op.get("selectedIds")),
                _ => vec![node_id],
            };
            let blocked = active_tool != "SELECT"
                || selected.len() != 1
                || flag(op.get("editingText"), false)
                || flag(op.get("nodeEdit"), false)
                || flag(op.get("pen"), false)
                || flag(op.get("gradient"), false);
            if blocked {
                return Ok(Value::Null);
            }
            let viewport = Viewport {
                pan_x: num(op.get("panX")),
                pan_y: num(op.get("panY")),
                zoom: num(op.get("zoom")),
            };
            let hover = resolve_shape_handle_hover(
                &world.graph,
                &selected[0],
                num(op.get("sx")),
                num(op.get("sy")),
                flag(op.get("alt"), false),
                viewport,
            )?;
            Ok(match hover {
                None => Value::Null,
                Some(hover) => json!({
                    "nodeId": hover.node_id,
                    "single": hover.single,
                    "handle": hover.handle.map(|h| h.name()),
                    "label": hover.label,
                    "pointer": { "x": hover.pointer.0, "y": hover.pointer.1 },
                }),
            })
        }
        "arcHandles" => {
            let (nodes, id) = world_node_spec(op);
            let world = build_world(Some(&nodes))?;
            let node = world.node(&id).ok_or_else(|| "no node".to_owned())?;
            let handles = arc_handles(node, num(op.get("zoom")));
            Ok(Value::Array(
                handles
                    .into_iter()
                    .map(|(handle, local)| {
                        json!({
                            "handle": handle.name(),
                            "local": { "x": local.0, "y": local.1 },
                        })
                    })
                    .collect(),
            ))
        }
        "shapeHandleChanges" => {
            let (nodes, id) = world_node_spec(op);
            let world = build_world(Some(&nodes))?;
            let node = world.node(&id).ok_or_else(|| "no node".to_owned())?;
            let handle_name = text(op.get("handle"));
            let local = (num(op.get("localX")), num(op.get("localY")));
            let snap = flag(op.get("snap"), false);
            let alt = flag(op.get("alt"), false);
            let single = drags_single_corner(node, alt);
            let kind =
                handle_kind_from_name(&handle_name).ok_or_else(|| "bad handle".to_owned())?;
            if matches!(
                kind,
                HandleKind::ArcStart | HandleKind::ArcEnd | HandleKind::ArcRatio
            ) {
                let arc = arc_at_point(node, kind, local, snap);
                return Ok(json!({
                    "kind": "arc",
                    "arc": {
                        "startingAngle": arc.starting_angle,
                        "endingAngle": arc.ending_angle,
                        "innerRadius": arc.inner_radius,
                    },
                    "fillGeometry": [],
                    "strokeGeometry": [],
                }));
            }
            if kind == HandleKind::Count {
                return Ok(json!({ "kind": "count", "value": point_count_at_point(node, local) }));
            }
            if kind == HandleKind::Ratio {
                return Ok(json!({ "kind": "ratio", "value": star_ratio_at_point(node, local) }));
            }
            let corner =
                radius_corner_from_name(&handle_name).ok_or_else(|| "bad handle".to_owned())?;
            let radius = corner_radius_at_point(node, corner, local, snap);
            let changes = corner_radius_changes(node, corner, radius, single);
            let mut map = Map::new();
            for (key, value) in changes {
                if key == "independentCorners" {
                    map.insert(key.to_owned(), json!(value != 0.0));
                } else {
                    map.insert(key.to_owned(), json!(value));
                }
            }
            Ok(json!({
                "kind": "radius",
                "value": radius,
                "single": single,
                "changes": Value::Object(map),
            }))
        }
        "flowCollect" => {
            let world = build_world(op.get("nodes"))?;
            let mut originals = Vec::new();
            if let Some(items) = op.get("originals").and_then(Value::as_array) {
                for item in items {
                    let entry = as_object(Some(item));
                    originals.push((
                        text(entry.and_then(|m| m.get("id"))),
                        text(entry.and_then(|m| m.get("parentId"))),
                    ));
                }
            }
            let flows = collect_flow_drags(&world.graph, &originals)?;
            Ok(match flows {
                Some(flows) => Value::Array(flows.iter().map(flow_json).collect()),
                None => Value::Null,
            })
        }
        "flowSlot" => {
            let world = build_world(op.get("nodes"))?;
            let flow = read_flow(op.get("flow"));
            Ok(json!(flow_slot(
                &world.graph,
                &flow,
                num(op.get("dx")),
                num(op.get("dy"))
            )))
        }
        "flowOrder" => {
            let world = build_world(op.get("nodes"))?;
            let flow = read_flow(op.get("flow"));
            let slot = num(op.get("slot")).trunc();
            Ok(json!(flow_order(&world.graph, &flow, slot)))
        }
        "flowBlockBounds" => {
            let world = build_world(op.get("nodes"))?;
            let flow = read_flow(op.get("flow"));
            let (left, top, right, bottom) =
                flow_block_bounds(&world.graph, &flow, num(op.get("dx")), num(op.get("dy")));
            Ok(json!({
                "left": left,
                "top": top,
                "right": right,
                "bottom": bottom,
            }))
        }
        "cycleSafeTarget" => {
            let world = build_world(op.get("nodes"))?;
            let target = opt_text(op.get("targetId"));
            let ids = string_list(op.get("ids"));
            Ok(
                match cycle_safe_target(&world.graph, target.as_deref(), &ids) {
                    Some(id) => json!(id),
                    None => Value::Null,
                },
            )
        }
        "findMoveDropTarget" => {
            let mut world = build_world(op.get("nodes"))?;
            let exclude = string_list(op.get("excludeIds"));
            let page_id = String::from_utf16_lossy(&world.page_id.0);
            let target = find_move_drop_target(
                &mut world.graph,
                num(op.get("cx")),
                num(op.get("cy")),
                &exclude,
                &page_id,
            )?;
            Ok(match target {
                Some(id) => json!(id),
                None => Value::Null,
            })
        }
        "reparentDroppedNodes" => {
            let world = build_world(op.get("nodes"))?;
            let ids = string_list(op.get("ids"));
            let target = opt_text(op.get("targetId"));
            let moved = reparent_dropped_nodes(
                &world.graph,
                &ids,
                target.as_deref(),
                &String::from_utf16_lossy(&world.page_id.0),
            );
            Ok(match moved {
                Some(ids) => json!(ids),
                None => Value::Null,
            })
        }
        "autoLayoutInsertIndex" => {
            let mut world = build_world(op.get("nodes"))?;
            let parent_id = text(op.get("parentId"));
            let moving = string_list(op.get("movingIds"));
            let index = auto_layout_insert_index(
                &mut world.graph,
                &parent_id,
                num(op.get("cx")),
                num(op.get("cy")),
                &moving,
            )?;
            Ok(json!(index))
        }
        "autoLayoutIndicator" => {
            let mut world = build_world(op.get("nodes"))?;
            let parent_id = text(op.get("parentId"));
            let moving = string_list(op.get("movingIds"));
            let indicator = indicator_for_frame(
                &mut world.graph,
                &parent_id,
                num(op.get("cx")),
                num(op.get("cy")),
                &moving,
            )?;
            Ok(indicator_json(indicator.as_ref()))
        }
        "autoLayoutHover" => {
            let mut world = build_world(op.get("nodes"))?;
            let selected = opt_text(op.get("selectedId")).filter(|id| !id.is_empty());
            let hover = resolve_auto_layout_hover(
                &mut world.graph,
                selected.as_deref(),
                num(op.get("cx")),
                num(op.get("cy")),
            )?;
            Ok(hover.map_or(Value::Null, |h| h.to_json()))
        }
        "autoLayoutValueField" => {
            let hover = hover_from_json(op.get("hover"));
            Ok(match auto_layout_value_field(&hover) {
                Some(field) => json!(field),
                None => Value::Null,
            })
        }
        "autoLayoutValueAnchor" => {
            let mut world = build_world(op.get("nodes"))?;
            let point = auto_layout_value_anchor(
                &mut world.graph,
                &text(op.get("nodeId")),
                &text(op.get("field")),
                num(op.get("gap")),
            )?;
            Ok(match point {
                Some((x, y)) => json!({ "x": x, "y": y }),
                None => Value::Null,
            })
        }
        "autoLayoutDrag" => {
            let (parent_id, parent_kind, parent_props) = read_handle_props(op.get("node"), "node")?;
            let parent = node_from_props(&parent_id, &parent_kind, Some(&parent_props))?;
            let raw_children = op
                .get("children")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            let mut children = Vec::new();
            for (index, child) in raw_children.iter().enumerate() {
                let fallback = format!("child{index}");
                let (id, kind, props) = read_handle_props(Some(child), &fallback)?;
                children.push(node_from_props(&id, &kind, Some(&props))?);
            }
            let layout = measure_auto_layout_handles_of(&parent, &children);
            let hit = hit_auto_layout_handle(layout.as_ref(), num(op.get("x")), num(op.get("y")));
            let Some(hit) = hit else {
                return Ok(json!({ "hit": null, "value": 0, "changes": {} }));
            };
            let layout = layout.ok_or_else(|| "no layout".to_owned())?;
            let input = as_object(op.get("input"));
            let drag_input = DragInput {
                dx: num(input.and_then(|m| m.get("dx"))),
                dy: num(input.and_then(|m| m.get("dy"))),
                zoom: num(input.and_then(|m| m.get("zoom"))),
                alt: flag(input.and_then(|m| m.get("alt")), false),
                shift: flag(input.and_then(|m| m.get("shift")), false),
                big_nudge: input
                    .and_then(|m| m.get("bigNudge"))
                    .and_then(Value::as_f64),
            };
            let (value, changes) = auto_layout_drag_changes(&layout, hit, drag_input);
            let hit_json = match hit {
                HandleHit::Padding(side) => json!({ "kind": "padding", "side": side }),
                HandleHit::Gap { axis, index } => {
                    json!({ "kind": "gap", "axis": axis, "index": index })
                }
            };
            let mut change_map = Map::new();
            for (key, value) in changes {
                change_map.insert(key.to_owned(), json!(value));
            }
            Ok(json!({
                "hit": hit_json,
                "value": value,
                "changes": Value::Object(change_map),
            }))
        }
        "listTypeOf" => {
            let node = TextNode::from_json(op.get("node"));
            let (editing, selection, cursor) = editing_state(op);
            Ok(match list_type_of(editing, selection, cursor, &node) {
                Some(list_type) => json!(list_type.as_str()),
                None => Value::Null,
            })
        }
        "paragraphSpacingOf" => {
            let node = TextNode::from_json(op.get("node"));
            let (editing, selection, cursor) = editing_state(op);
            let field = text(op.get("field"));
            if !matches!(
                field.as_str(),
                "listSpacing" | "paragraphSpacing" | "paragraphIndent"
            ) {
                return Ok(Value::Null);
            }
            Ok(
                match paragraph_spacing_of(editing, selection, cursor, &node, &field) {
                    Some(value) => json!(value),
                    None => Value::Null,
                },
            )
        }
        "paragraphSpacingChanges" => {
            let node = TextNode::from_json(op.get("node"));
            let (editing, selection, cursor) = editing_state(op);
            let field = text(op.get("field"));
            let value = num(op.get("value"));
            let (field_value, paragraphs) =
                paragraph_spacing_changes(editing, selection, cursor, &node, &field, Some(value));
            Ok(json!({
                "field": field_value,
                "paragraphs": styles_json(&paragraphs),
            }))
        }
        "textListAction" => {
            let node = TextNode::from_json(op.get("node"));
            let (editing, selection, cursor) = editing_state(op);
            match text(op.get("action")).as_str() {
                "indent" => {
                    let delta = if op.get("delta").and_then(Value::as_f64) == Some(-1.0) {
                        -1.0
                    } else {
                        1.0
                    };
                    let (ok, label, paragraphs) =
                        change_indentation(editing, selection, cursor, &node, delta);
                    Ok(json!({
                        "ok": ok,
                        "label": if ok { json!(label) } else { Value::Null },
                        "paragraphs": styles_json(&paragraphs),
                    }))
                }
                "toggle" => {
                    let list_type = if text(op.get("listType")) == "UNORDERED" {
                        TextListType::Unordered
                    } else {
                        TextListType::Ordered
                    };
                    let (ok, label, paragraphs) =
                        toggle_list_type(editing, selection, cursor, &node, list_type);
                    Ok(json!({
                        "ok": ok,
                        "label": label,
                        "paragraphs": styles_json(&paragraphs),
                    }))
                }
                _ => Ok(json!({
                    "ok": false,
                    "label": Value::Null,
                    "paragraphs": styles_json(&node.paragraphs),
                })),
            }
        }
        "clickCounter" => {
            let mut counter = ClickCounter::new();
            let mut counts = Vec::new();
            if let Some(clicks) = op.get("clicks").and_then(Value::as_array) {
                for click in clicks {
                    let entry = as_object(Some(click));
                    let now = num(entry.and_then(|e| e.get("now")));
                    let sx = num(entry.and_then(|e| e.get("sx")));
                    let sy = num(entry.and_then(|e| e.get("sy")));
                    counts.push(counter.record_click(now, sx, sy));
                }
            }
            Ok(json!({ "counts": counts, "last": counter.get_click_count() }))
        }
        "isPastDragThreshold" => {
            let threshold = op.get("threshold").and_then(Value::as_f64).unwrap_or(3.0);
            Ok(json!(is_past_pointer_drag_threshold(
                num(op.get("startX")),
                num(op.get("startY")),
                num(op.get("x")),
                num(op.get("y")),
                threshold,
            )))
        }
        "textKey" => {
            let options = TextKeyOptions {
                has_editor: flag(op.get("hasEditor"), true),
                has_node: flag(op.get("hasNode"), true),
                has_canvas: flag(op.get("hasCanvas"), true),
                node_id: text(op.get("nodeId")),
                indentation_result: flag(op.get("indentationResult"), true),
            };
            Ok(json!(text_key_down(&options, &key_event(op))))
        }
        "navigationKey" => {
            let mut actions = Vec::new();
            let handled = handle_navigation_key(&key_event(op), &mut actions);
            Ok(json!({ "handled": handled, "actions": actions }))
        }
        "extendDelete" => {
            let mut actions = Vec::new();
            extend_selection_for_deletion(&key_event(op), &mut actions);
            Ok(json!(actions))
        }
        other => Ok(json!({ "error": format!("unknown op {other}") })),
    }
}

/// Turns whole finite numbers into integers, as `JSON.stringify` writes `4` for `4.0`.
fn normalize_numbers(value: &Value) -> Value {
    match value {
        Value::Number(number) => match number.as_f64() {
            Some(f) if f.is_finite() => {
                let text = js_json::number_to_string(f);
                serde_json::from_str(&text).unwrap_or(Value::Null)
            }
            _ => Value::Null,
        },
        Value::Array(items) => Value::Array(items.iter().map(normalize_numbers).collect()),
        Value::Object(map) => Value::Object(
            map.iter()
                .map(|(key, item)| (key.clone(), normalize_numbers(item)))
                .collect(),
        ),
        _ => value.clone(),
    }
}

/// `runCanvasInputScript(script)`.
pub fn run_canvas_input_script(script: String) -> Result<String, String> {
    let parsed: Value = match serde_json::from_str(&script) {
        Ok(value) => value,
        Err(_) => return Ok(r#"{"error":"invalid script"}"#.to_owned()), // recorded-literal: the parity driver's own invalid-script JSON reply
    };
    let root = as_object(Some(&parsed));
    let mut results = Vec::new();
    if let Some(ops) = root.and_then(|r| r.get("ops")).and_then(Value::as_array) {
        for step in ops {
            let Some(op) = as_object(Some(step)) else {
                results.push(json!({ "error": "unknown op " }));
                continue;
            };
            match run_op(op) {
                Ok(result) => results.push(normalize_numbers(&result)),
                Err(_) => results.push(json!({ "error": "op failed" })),
            }
        }
    }
    Ok(json!({ "results": results }).to_string())
}

#[allow(dead_code)]
fn _keep_import(node: &JsString) -> String {
    String::from_utf16_lossy(&node.0)
}
