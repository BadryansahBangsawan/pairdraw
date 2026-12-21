//! The Rust side of `rust/parity/core-prototype/driver.ts`: one JSON script of ops over
//! `core-prototype`, each answered as `{"ok": ...}` or `{"error": "..."}` like the TS driver.

use std::collections::HashMap;

use core_prototype::ops::{Evaluation, dissolve_easing, evaluate, same_reaction};
use core_prototype::play::animation_for_of;
use core_prototype::play::{
    ComponentLayerResolver, EasingPlayback, POINTER_TRIGGERS, PlayClick, PlaySession, Vector,
    as_instance_edit, clamp_scroll, component_layer, effective_reactions, frames_on_page,
    has_pointer_triggers, lifted_child_ids, play_hit_test, pointer_path, pointer_reactions,
    reaction_at, reactions_with_inherited, scroll_along, scroll_into_view, scroll_range,
    scroll_shift_x, scroll_shift_y, scrolls_in_play, start_frame, step, timeout_reactions,
    top_frame_of, transition_ms_of, without_inherited_copies,
};
use core_prototype::port::proto::{self, easing_at, easing_css, primary_action};
use core_prototype::port::rt::{self, R, V};
use core_prototype::scene::{change_target, create_play_scene};
use core_prototype::scenes::{
    BranchOutcome, PLAY_SCENE_LIMIT, PlayRevert, PlayScenes, PlayStep, ResolveOutcome,
};
use core_prototype::smart_animate::{PlayFrame, create_smart_animation, match_layers};
use core_prototype::snapshot::{
    SnapshotOptions, SnapshotRenderer, SnapshotSurface, WorldArea, snapshot_play_frame,
};
use core_prototype::timeline::{
    TimelineClick, TimelineError, TimelineFrame, TimelineOptions, TimelineSegment, frame_at,
    plan_timeline,
};
use indexmap::IndexMap;
use scene_graph::scene::instances::CloneMode;
use scene_graph::scene::variables::{Collection, Mode, VarType, VarValue, Variable};
use scene_graph::scene::{Graph, IdGen};
use scene_graph::types::{
    AxisSizingMode, Color, Field, Fill, FillType, JsString, KeyOrder, LayoutMode, NodeField,
    NodePatch, OverflowDirection, PrototypeAction, PrototypeBackAction, PrototypeBackActionType,
    PrototypeCloseAction, PrototypeCloseActionType, PrototypeConditionalAction,
    PrototypeConditionalBlock, PrototypeCubicBezier, PrototypeEasingType, PrototypeNavigationType,
    PrototypeNodeAction, PrototypeNodeActionType, PrototypeOverlayPositionType, PrototypeReaction,
    PrototypeSetVariableAction, PrototypeSetVariableActionType, PrototypeSetVariableModeAction,
    PrototypeSetVariableModeActionType, PrototypeSpring, PrototypeTransition,
    PrototypeTransitionType, PrototypeTrigger, PrototypeTriggerType, PrototypeVariableValue,
    PrototypeVariableValueAlias, PrototypeVariableValueAliasKind, PrototypeVariableValueBoolean,
    PrototypeVariableValueBooleanKind, PrototypeVariableValueColor,
    PrototypeVariableValueColorKind, PrototypeVariableValueExpression,
    PrototypeVariableValueExpressionKind, PrototypeVariableValueNumber,
    PrototypeVariableValueNumberKind, PrototypeVariableValueString,
    PrototypeVariableValueStringKind, Record, SceneNode, ScrollBehavior, Slot,
};
use serde_json::{Map, Value, json};
use std::collections::HashSet;
use std::rc::Rc;

fn text_field(value: Option<&Value>, fallback: &str) -> String {
    value
        .and_then(Value::as_str)
        .map_or_else(|| fallback.to_owned(), str::to_owned)
}

fn bool_field(value: Option<&Value>, fallback: bool) -> bool {
    value.and_then(Value::as_bool).unwrap_or(fallback)
}

fn num_field(value: Option<&Value>, fallback: f64) -> f64 {
    value.and_then(Value::as_f64).unwrap_or(fallback)
}

fn list_field(value: Option<&Value>) -> &[Value] {
    value.and_then(Value::as_array).map_or(&[], Vec::as_slice)
}

fn record_field(value: Option<&Value>) -> Map<String, Value> {
    match value {
        Some(Value::Object(map)) => map.clone(),
        _ => Map::new(),
    }
}

fn js_string(text: &str) -> JsString {
    JsString(text.encode_utf16().collect())
}

fn js_text(value: &JsString) -> String {
    String::from_utf16_lossy(&value.0)
}

fn node_of<'g>(graph: &'g Graph, id: &str) -> Option<&'g SceneNode> {
    graph.node(&js_string(id))
}

fn vector(value: Option<&Value>) -> Option<Vector> {
    value.map(|v| {
        let map = record_field(Some(v));
        Vector {
            x: num_field(map.get("x"), 0.0),
            y: num_field(map.get("y"), 0.0),
        }
    })
}

fn vector_json(v: Vector) -> Value {
    json!({ "x": num_json(v.x), "y": num_json(v.y) })
}

/// A number as JS writes it (`10`, not `10.0`).
fn num_json(value: f64) -> Value {
    if value == 0.0 {
        return json!(0);
    }
    serde_json::from_str(&js_json::number_to_string(value)).unwrap_or(Value::Null)
}

fn scroll_map(value: Option<&Value>) -> HashMap<JsString, Vector> {
    let map = record_field(value);
    map.into_iter()
        .filter_map(|(id, offset)| vector(Some(&offset)).map(|v| (js_string(&id), v)))
        .collect()
}

fn scroll_json(scroll: &HashMap<JsString, Vector>) -> Value {
    let mut out = Map::new();
    for (id, v) in scroll {
        out.insert(js_text(id), vector_json(*v));
    }
    Value::Object(out)
}

fn ids_json(ids: &[JsString]) -> Value {
    Value::Array(ids.iter().map(|id| json!(js_text(id))).collect())
}

fn node_json(node: Option<&SceneNode>) -> Value {
    node.map_or(
        Value::Null,
        |n| json!({ "id": js_text(&n.id.value().cloned().unwrap_or_default()) }),
    )
}

fn reactions_json(reactions: &[PrototypeReaction]) -> Value {
    Value::Array(
        reactions
            .iter()
            .map(|r| {
                json!({
                    "id": js_text(&r.id),
                    "trigger": r.trigger.type_.as_str(),
                    "actions": r.actions.len(),
                })
            })
            .collect(),
    )
}

fn enum_field<T: Copy>(raw: &str, parse: fn(&[u16]) -> Option<T>, fallback: T) -> Slot<T> {
    Slot::Value(parse(&raw.encode_utf16().collect::<Vec<_>>()).unwrap_or(fallback))
}

fn solid_fill(color: Color, opacity: f64) -> Fill {
    Fill {
        blend_mode: Field::Absent,
        color,
        custom_effect_id: Field::Absent,
        density: Field::Absent,
        filters: Field::Absent,
        gradient_stops: Field::Absent,
        gradient_transform: Field::Absent,
        horizontal_alignment: Field::Absent,
        image_hash: Field::Absent,
        image_rotation: Field::Absent,
        image_scale_mode: Field::Absent,
        image_transform: Field::Absent,
        mesh_columns: Field::Absent,
        mesh_points: Field::Absent,
        mesh_rows: Field::Absent,
        noise_size: Field::Absent,
        noise_type: Field::Absent,
        opacity,
        pattern_spacing: Field::Absent,
        pattern_tile_type: Field::Absent,
        scale: Field::Absent,
        source_node_id: Field::Absent,
        spacing: Field::Absent,
        type_: FillType::Solid,
        vertical_alignment: Field::Absent,
        visible: true,
        key_order: KeyOrder(Vec::new()),
    }
}

fn parse_stored_var_value(value: &Value) -> VarValue {
    match value {
        Value::Number(n) => VarValue::Num(n.as_f64().unwrap_or(f64::NAN)),
        Value::String(text) => VarValue::Str(js_string(text)),
        Value::Bool(b) => VarValue::Bool(*b),
        Value::Object(map) => {
            if let Some(Value::String(alias)) = map.get("aliasId") {
                return VarValue::Alias(js_string(alias));
            }
            if !map.contains_key("kind") && matches!(map.get("r"), Some(Value::Number(_))) {
                return VarValue::Color(color_from(Some(value)));
            }
            VarValue::Undefined
        }
        _ => VarValue::Undefined,
    }
}

fn color_from(value: Option<&Value>) -> Color {
    let map = record_field(value);
    Color {
        r: num_field(map.get("r"), 0.0),
        g: num_field(map.get("g"), 0.0),
        b: num_field(map.get("b"), 0.0),
        a: num_field(map.get("a"), 1.0),
    }
}

/// The graph a script's `graph` fixture builds, as app-collab-extras' driver does.
fn build_graph(spec: &Value) -> Result<Graph, String> {
    use std::cell::RefCell;
    use std::rc::Rc;
    let counter = Rc::new(RefCell::new(0u32));
    let id_counter = Rc::clone(&counter);
    let id_gen: IdGen = Rc::new(RefCell::new(move |_: &Graph| {
        let mut next = id_counter.borrow_mut();
        *next += 1;
        format!("0:{next}")
    }));
    let mut graph = Graph::new(id_gen).map_err(|error| error.to_string())?;
    for page in list_field(spec.get("pages")) {
        graph
            .add_page(&js_string(&text_field(Some(page), "")))
            .map_err(|error| error.to_string())?;
    }
    let pages = graph.get_pages(false);
    let mut ids: Vec<String> = Vec::new();
    let mut accepted: Vec<(String, &Value)> = Vec::new();
    for node in list_field(spec.get("nodes")) {
        let id = text_field(node.get("id"), "");
        if id.is_empty() || ids.contains(&id) {
            continue;
        }
        let Some(parent) = resolve_parent(node.get("parent"), &pages, &ids) else {
            continue;
        };
        let raw_kind = text_field(node.get("type"), "FRAME");
        let kind = match raw_kind.as_str() {
            "BOOLEAN_OPERATION" | "CANVAS" | "COMPONENT" | "COMPONENT_SET" | "CONNECTOR"
            | "ELLIPSE" | "FRAME" | "GROUP" | "INSTANCE" | "LINE" | "POLYGON" | "RECTANGLE"
            | "SCRIPT" | "SECTION" | "SHAPE_WITH_TEXT" | "SLICE" | "STAR" | "STICKY" | "TEXT"
            | "VECTOR" => raw_kind,
            _ => "FRAME".to_owned(),
        };
        let node_id = js_string(&id);
        graph
            .create_node_with_id(&node_id, &kind, parent.as_ref(), &NodePatch(Vec::new()))
            .map_err(|error| error.to_string())?;
        ids.push(id.clone());
        accepted.push((id, node));
    }
    for (id, node) in &accepted {
        let node_id = js_string(id);
        let mut fields: Vec<NodeField> = Vec::new();
        if let Some(name) = node.get("name").and_then(Value::as_str) {
            fields.push(NodeField::Name(Slot::Value(js_string(name))));
        }
        if let Some(visible) = node.get("visible").and_then(Value::as_bool) {
            fields.push(NodeField::Visible(Slot::Value(visible)));
        }
        type NumberField = fn(Slot<f64>) -> NodeField;
        let number_fields: [(&str, NumberField); 11] = [
            ("x", NodeField::X),
            ("y", NodeField::Y),
            ("width", NodeField::Width),
            ("height", NodeField::Height),
            ("rotation", NodeField::Rotation),
            ("opacity", NodeField::Opacity),
            ("cornerRadius", NodeField::Cornerradius),
            ("topLeftRadius", NodeField::Topleftradius),
            ("topRightRadius", NodeField::Toprightradius),
            ("bottomRightRadius", NodeField::Bottomrightradius),
            ("bottomLeftRadius", NodeField::Bottomleftradius),
        ];
        for (key, make) in number_fields {
            if let Some(value) = node.get(key).and_then(Value::as_f64) {
                fields.push(make(Slot::Value(value)));
            }
        }
        if let Some(text) = node.get("text").and_then(Value::as_str) {
            fields.push(NodeField::Text(Slot::Value(js_string(text))));
        }
        if let Some(mode) = node.get("layoutMode").and_then(Value::as_str) {
            fields.push(NodeField::Layoutmode(enum_field(
                mode,
                LayoutMode::from_units,
                LayoutMode::None,
            )));
        }
        if let Some(sizing) = node.get("primaryAxisSizing").and_then(Value::as_str) {
            fields.push(NodeField::Primaryaxissizing(enum_field(
                sizing,
                AxisSizingMode::from_units,
                AxisSizingMode::Fixed,
            )));
        }
        if let Some(sizing) = node.get("counterAxisSizing").and_then(Value::as_str) {
            fields.push(NodeField::Counteraxissizing(enum_field(
                sizing,
                AxisSizingMode::from_units,
                AxisSizingMode::Fixed,
            )));
        }
        if let Some(clips) = node.get("clipsContent").and_then(Value::as_bool) {
            fields.push(NodeField::Clipscontent(Slot::Value(clips)));
        }
        if let Some(overflow) = node.get("overflowDirection").and_then(Value::as_str) {
            fields.push(NodeField::Overflowdirection(enum_field(
                overflow,
                OverflowDirection::from_units,
                OverflowDirection::None,
            )));
        }
        if let Some(behavior) = node.get("scrollBehavior").and_then(Value::as_str) {
            fields.push(NodeField::Scrollbehavior(enum_field(
                behavior,
                ScrollBehavior::from_units,
                ScrollBehavior::Scrolls,
            )));
        }
        if let Some(component) = node
            .get("componentId")
            .or_else(|| node.get("instanceOf"))
            .and_then(Value::as_str)
        {
            fields.push(NodeField::Componentid(Slot::Value(Some(js_string(
                component,
            )))));
        }
        if let Some(modes) = node.get("variableModes").and_then(Value::as_object) {
            let mut record = Record::default();
            for (collection, mode) in modes {
                record.insert(
                    js_string(collection),
                    js_string(&text_field(Some(mode), "")),
                );
            }
            fields.push(NodeField::Variablemodes(Slot::Value(record)));
        }
        if let Some(values) = node
            .get("componentPropertyValues")
            .and_then(Value::as_object)
        {
            let mut record = Record::default();
            for (key, value) in values {
                record.insert(js_string(key), js_string(&text_field(Some(value), "")));
            }
            fields.push(NodeField::Componentpropertyvalues(Slot::Value(record)));
        }
        if let Some(fills) = node.get("fills").and_then(Value::as_array) {
            let decoded: Vec<Fill> = fills
                .iter()
                .map(|raw| {
                    let fill = record_field(Some(raw));
                    let color = color_from(Some(raw));
                    let opacity = num_field(fill.get("opacity"), 1.0);
                    solid_fill(color, opacity)
                })
                .collect();
            fields.push(NodeField::Fills(Slot::Value(decoded)));
        }
        if !fields.is_empty() {
            graph
                .update_node(&node_id, NodePatch(fields))
                .map_err(|error| error.to_string())?;
        }
        if let Some(reactions) = node.get("prototypeReactions").and_then(Value::as_array) {
            let mut decoded = Vec::with_capacity(reactions.len());
            for reaction in reactions {
                let trigger = record_field(reaction.get("trigger"));
                let raw = text_field(trigger.get("type"), "ON_CLICK");
                let mut actions = Vec::new();
                if let Some(list) = reaction.get("actions").and_then(Value::as_array) {
                    for action in list {
                        actions.push(parse_action(action)?);
                    }
                }
                decoded.push(PrototypeReaction {
                    actions,
                    id: js_string(&text_field(reaction.get("id"), "")),
                    trigger: PrototypeTrigger {
                        delay: num_field(trigger.get("delay"), 0.0),
                        type_: PrototypeTriggerType::from_units(
                            &raw.encode_utf16().collect::<Vec<_>>(),
                        )
                        .unwrap_or(PrototypeTriggerType::OnClick),
                    },
                });
            }
            graph
                .update_node(
                    &node_id,
                    NodePatch(vec![NodeField::Prototypereactions(Slot::Value(decoded))]),
                )
                .map_err(|error| error.to_string())?;
        }
    }
    for (id, node) in &accepted {
        if let Some(component) = node.get("instanceOf").and_then(Value::as_str) {
            graph
                .populate_instance_children(&js_string(id), &js_string(component), CloneMode::Deep)
                .map_err(|error| error.to_string())?;
        }
    }
    for collection in list_field(spec.get("collections")) {
        let data = record_field(Some(collection));
        let modes = list_field(data.get("modes"))
            .iter()
            .map(|mode| {
                let entry = record_field(Some(mode));
                Mode {
                    mode_id: js_string(&text_field(entry.get("modeId"), "")),
                    name: js_string(&text_field(entry.get("name"), "")),
                    condition: Field::Absent,
                    sort_position: Field::Absent,
                }
            })
            .collect();
        graph
            .add_collection(Collection {
                id: js_string(&text_field(data.get("id"), "")),
                name: js_string(&text_field(data.get("name"), "")),
                modes,
                default_mode_id: js_string(&text_field(data.get("defaultModeId"), "")),
                variable_ids: Vec::new(),
                deleted: Field::Absent,
                rest: Vec::new(),
            })
            .map_err(|error| error.to_string())?;
    }
    for variable in list_field(spec.get("variables")) {
        let data = record_field(Some(variable));
        let type_text = text_field(data.get("type"), "FLOAT");
        let var_type = match type_text.as_str() {
            "COLOR" => VarType::Color,
            "STRING" => VarType::String,
            "BOOLEAN" => VarType::Boolean,
            _ => VarType::Float,
        };
        let mut values_by_mode = Record::default();
        for (mode_id, value) in record_field(data.get("valuesByMode")) {
            values_by_mode.insert(js_string(&mode_id), parse_stored_var_value(&value));
        }
        graph
            .add_variable(Variable {
                id: js_string(&text_field(data.get("id"), "")),
                name: js_string(&text_field(data.get("name"), "")),
                type_: var_type,
                collection_id: js_string(&text_field(data.get("collectionId"), "")),
                values_by_mode,
                description: JsString::default(),
                hidden_from_publishing: false,
                deleted: Field::Absent,
                rest: Vec::new(),
            })
            .map_err(|error| error.to_string())?;
    }
    for mode in list_field(spec.get("activeModes")) {
        let data = record_field(Some(mode));
        graph.set_active_mode(
            js_string(&text_field(data.get("collectionId"), "")),
            js_string(&text_field(data.get("modeId"), "")),
        );
    }
    Ok(graph)
}

fn resolve_parent(
    parent: Option<&Value>,
    pages: &[JsString],
    ids: &[String],
) -> Option<Option<JsString>> {
    match parent {
        None | Some(Value::Null) => Some(None),
        Some(value) => {
            let name = text_field(Some(value), "");
            if let Some(index) = name.strip_prefix("$page") {
                let index: usize = index.parse().ok()?;
                let page = pages.get(index)?;
                return Some(Some(page.clone()));
            }
            ids.contains(&name).then(|| Some(js_string(&name)))
        }
    }
}

fn session_from(value: Option<&Value>) -> PlaySession {
    let map = record_field(value);
    PlaySession {
        frame_id: js_string(&text_field(map.get("frameId"), "")),
        start_frame_id: js_string(&text_field(map.get("startFrameId"), "")),
        history: list_field(map.get("history"))
            .iter()
            .map(|v| js_string(&text_field(Some(v), "")))
            .collect(),
        overlays: list_field(map.get("overlays"))
            .iter()
            .map(|v| js_string(&text_field(Some(v), "")))
            .collect(),
    }
}

/// A session as the JS object the bridged helpers read.
fn session_object(session: &PlaySession) -> js_value::JsObject {
    let mut o = js_value::JsObject::new();
    o.insert("frameId", V::String(session.frame_id.0.clone()));
    o.insert("startFrameId", V::String(session.start_frame_id.0.clone()));
    o.insert(
        "history",
        V::Array(
            session
                .history
                .iter()
                .map(|id| V::String(id.0.clone()))
                .collect(),
        ),
    );
    o.insert(
        "overlays",
        V::Array(
            session
                .overlays
                .iter()
                .map(|id| V::String(id.0.clone()))
                .collect(),
        ),
    );
    o
}

fn session_json(session: &PlaySession) -> Value {
    json!({
        "frameId": js_text(&session.frame_id),
        "startFrameId": js_text(&session.start_frame_id),
        "history": ids_json(&session.history),
        "overlays": ids_json(&session.overlays),
    })
}

fn value_to_wire(value: V) -> R<Value> {
    rt::to_wire(&value)
}

fn wire_to_value(value: Option<&Value>) -> R<V> {
    // A member the script leaves out is `undefined`, which reads differently from `null`.
    match value {
        Some(value) => rt::from_wire(value),
        None => Ok(V::Undefined),
    }
}

fn ok(value: Value) -> Value {
    json!({ "ok": value })
}

fn err(message: String) -> Value {
    json!({ "error": message })
}

/// One op's answer: `None` is `undefined`, which `ok(undefined)` stringifies as `{}`.
/// One op's answer: `None` is `undefined`, which the driver stringifies as `{}` when `ok` drops it.
fn run_op(script: &Value) -> R<Option<Value>> {
    if text_field(script.get("op"), "") == "evaluateVariable" {
        return evaluate_op(script);
    }
    run_op_value(script).map(Some)
}

/// `evaluateVariable(value, resolveAlias)` as the driver calls it.
fn evaluate_op(script: &Value) -> R<Option<Value>> {
    let value = wire_to_value(script.get("value"))?;
    let aliases = record_field(script.get("aliases"));
    let mut resolve = |id: &str| {
        aliases
            .get(id)
            .map(|v| rt::from_wire(v).unwrap_or(js_value::JsValue::Undefined))
    };
    match evaluate(&value, &mut resolve)? {
        Evaluation::Ok(js_value::JsValue::Undefined) => Ok(None),
        Evaluation::Ok(value) => Ok(Some(rt::to_wire(&value).unwrap_or(Value::Null))),
        Evaluation::Refused(reason) => Err(reason),
    }
}

fn run_op_value(script: &Value) -> R<Value> {
    let name = text_field(script.get("op"), "");
    match name.as_str() {
        // --- easing.ts, pointer.ts, reactions.ts, session.ts, timeline.ts (the bridged helpers) --
        "easingAt" => {
            let args = [
                wire_to_value(script.get("easing"))?,
                wire_to_value(script.get("progress"))?,
                wire_to_value(script.get("playback"))?,
            ];
            Ok(value_to_wire(easing_at(&args)?)?)
        }
        "easingCSS" => {
            let args = [
                wire_to_value(script.get("easing"))?,
                wire_to_value(script.get("curve"))?,
            ];
            Ok(value_to_wire(easing_css(&args)?)?)
        }
        "primaryAction" => {
            let args = [wire_to_value(script.get("reaction"))?];
            Ok(value_to_wire(primary_action(&args)?)?)
        }
        "dissolveEasing" => {
            let progress = num_field(script.get("progress"), f64::NAN);
            Ok(json!(num_json(dissolve_easing(progress)?)))
        }
        "sameReaction" => {
            let a = wire_to_value(script.get("a"))?;
            let b = wire_to_value(script.get("b"))?;
            Ok(json!(same_reaction(&a, &b)))
        }
        // --- session.ts, timeline.ts over plain values ---------------------------------------
        "startSession" => {
            let frame = js_string(&text_field(script.get("frameId"), ""));
            let args = [V::String(frame.0)];
            Ok(value_to_wire(proto::start_session(&args)?)?)
        }
        "shownFrame" => {
            let args = [V::Object(session_object(&session_from(
                script.get("session"),
            )))];
            Ok(value_to_wire(proto::shown_frame(&args)?)?)
        }
        "restartSession" => {
            let args = [V::Object(session_object(&session_from(
                script.get("session"),
            )))];
            Ok(value_to_wire(proto::restart_session(&args)?)?)
        }
        "sessionDrawKey" => {
            let args = [V::Object(session_object(&session_from(
                script.get("session"),
            )))];
            Ok(value_to_wire(proto::session_draw_key(&args)?)?)
        }
        "transitionMs" => {
            let map = record_field(script.get("action"));
            Ok(json!(num_json(transition_ms_of(
                &text_field(map.get("transitionType"), "INSTANT"),
                num_field(map.get("duration"), 0.0),
            ))))
        }
        "animationFor" => {
            let session = session_from(script.get("session"));
            let map = record_field(script.get("action"));
            Ok(json!(
                animation_for_of(
                    session.overlays.len(),
                    &text_field(map.get("transitionType"), "INSTANT"),
                    &text_field(map.get("navigation"), "NAVIGATE"),
                    num_field(map.get("duration"), 0.0),
                )
                .as_str()
            ))
        }

        // --- over the graph ------------------------------------------------------------------
        "framesOnPage" => {
            let graph = build_graph(&Value::Object(record_field(script.get("graph"))))?;
            let page = js_string(&text_field(script.get("pageId"), ""));
            Ok(ids_json(&frames_on_page(&graph, &page)))
        }
        "topFrameOf" => {
            let graph = build_graph(&Value::Object(record_field(script.get("graph"))))?;
            let id = text_field(script.get("id"), "");
            let node = node_of(&graph, &id);
            Ok(ids_json(
                &top_frame_of(&graph, node).into_iter().collect::<Vec<_>>(),
            ))
        }
        "startFrame" => {
            let graph = build_graph(&Value::Object(record_field(script.get("graph"))))?;
            let page = js_string(&text_field(script.get("pageId"), ""));
            let selected: Vec<JsString> = list_field(script.get("selectedIds"))
                .iter()
                .map(|v| js_string(&text_field(Some(v), "")))
                .collect();
            Ok(Value::Array(vec![
                start_frame(&graph, &page, &selected).map_or(Value::Null, |id| json!(js_text(&id))),
            ]))
        }
        "step" => {
            let graph = build_graph(&Value::Object(record_field(script.get("graph"))))?;
            let session = session_from(script.get("session"));
            let action = action_from(script.get("action"));
            Ok(session_json(&step(&graph, &session, &action)))
        }
        "scrollsInPlay" => {
            let graph = build_graph(&Value::Object(record_field(script.get("graph"))))?;
            let id = text_field(script.get("id"), "");
            Ok(json!(node_of(&graph, &id).is_some_and(scrolls_in_play)))
        }
        "scrollRange" => {
            let graph = build_graph(&Value::Object(record_field(script.get("graph"))))?;
            let id = js_string(&text_field(script.get("id"), ""));
            Ok(vector_json(scroll_range(&graph, &id)))
        }
        "scrollAlong" => {
            let graph = build_graph(&Value::Object(record_field(script.get("graph"))))?;
            let mut scroll = scroll_map(script.get("scroll"));
            let path: Vec<JsString> = list_field(script.get("path"))
                .iter()
                .map(|v| js_string(&text_field(Some(v), "")))
                .collect();
            let rest = scroll_along(
                &graph,
                &mut scroll,
                &path,
                num_field(script.get("dx"), 0.0),
                num_field(script.get("dy"), 0.0),
            );
            Ok(json!({ "rest": vector_json(rest), "scroll": scroll_json(&scroll) }))
        }
        "clampScroll" => {
            let graph = build_graph(&Value::Object(record_field(script.get("graph"))))?;
            let mut scroll = scroll_map(script.get("scroll"));
            clamp_scroll(&graph, &mut scroll);
            Ok(scroll_json(&scroll))
        }
        "scrollIntoView" => {
            let graph = build_graph(&Value::Object(record_field(script.get("graph"))))?;
            let mut scroll = scroll_map(script.get("scroll"));
            let root = js_string(&text_field(script.get("rootId"), ""));
            let target = js_string(&text_field(script.get("targetId"), ""));
            let (scrolled, reveal) = scroll_into_view(&graph, &mut scroll, &root, &target);
            Ok(json!({
                "scrolled": scrolled.iter().map(|c| json!({
                    "id": js_text(&c.id),
                    "from": vector_json(c.from),
                    "to": vector_json(c.to),
                })).collect::<Vec<_>>(),
                "reveal": reveal.map_or(Value::Null, vector_json),
                "scroll": scroll_json(&scroll),
            }))
        }
        "scrollShiftX" | "scrollShiftY" => {
            let graph = build_graph(&Value::Object(record_field(script.get("graph"))))?;
            let id = text_field(script.get("id"), "");
            let offset = vector(script.get("scroll"));
            let node = node_of(&graph, &id);
            let value = node.map_or(0.0, |n| {
                if name == "scrollShiftX" {
                    scroll_shift_x(n, offset)
                } else {
                    scroll_shift_y(n, offset)
                }
            });
            Ok(json!(num_json(value)))
        }
        "liftedChildIds" => {
            let graph = build_graph(&Value::Object(record_field(script.get("graph"))))?;
            let children: Vec<JsString> = list_field(script.get("childIds"))
                .iter()
                .map(|v| js_string(&text_field(Some(v), "")))
                .collect();
            let offset = vector(script.get("scroll"));
            Ok(ids_json(&lifted_child_ids(&graph, &children, offset)))
        }
        "playHitTest" => {
            let mut graph = build_graph(&Value::Object(record_field(script.get("graph"))))?;
            let root = js_string(&text_field(script.get("rootId"), ""));
            let scroll = scroll_map(script.get("scroll"));
            let takes_all = bool_field(script.get("takesAll"), true);
            let mut takes = |_node: &SceneNode| takes_all;
            let hit = play_hit_test(
                &mut graph,
                &root,
                num_field(script.get("x"), 0.0),
                num_field(script.get("y"), 0.0),
                &scroll,
                &mut takes,
            );
            Ok(hit.map_or(Value::Null, |id| json!(js_text(&id))))
        }
        "pointerPath" => {
            let mut graph = build_graph(&Value::Object(record_field(script.get("graph"))))?;
            let root = js_string(&text_field(script.get("rootId"), ""));
            let scroll = scroll_map(script.get("scroll"));
            let takes_all = bool_field(script.get("takesAll"), true);
            let mut takes = |_node: &SceneNode| takes_all;
            Ok(ids_json(&pointer_path(
                &mut graph,
                &root,
                num_field(script.get("x"), 0.0),
                num_field(script.get("y"), 0.0),
                &scroll,
                &mut takes,
            )))
        }
        "hasPointerTriggers" => {
            let graph = build_graph(&Value::Object(record_field(script.get("graph"))))?;
            let root = js_string(&text_field(script.get("rootId"), ""));
            Ok(json!(has_pointer_triggers(&graph, &root)))
        }
        "pointerReactions" => {
            let graph = build_graph(&Value::Object(record_field(script.get("graph"))))?;
            let id = js_string(&text_field(script.get("nodeId"), ""));
            let raw = text_field(script.get("trigger"), "ON_CLICK");
            let trigger = PrototypeTriggerType::from_units(&raw.encode_utf16().collect::<Vec<_>>())
                .unwrap_or(PrototypeTriggerType::OnClick);
            Ok(Value::Array(
                pointer_reactions(&graph, &id, trigger)
                    .iter()
                    .map(|r| {
                        json!({
                            "sourceId": js_text(&r.source_id),
                            "delayMs": num_json(r.delay_ms),
                            "transition": r.transition.as_ref().map_or(Value::Null, |t| json!(t.type_.as_str())),
                        })
                    })
                    .collect(),
            ))
        }
        "effectiveReactions" => {
            let graph = build_graph(&Value::Object(record_field(script.get("graph"))))?;
            let id = text_field(script.get("id"), "");
            Ok(node_of(&graph, &id).map_or_else(
                || Value::Array(Vec::new()),
                |node| reactions_json(&effective_reactions(&graph, node)),
            ))
        }
        "reactionsWithInherited" => {
            let graph = build_graph(&Value::Object(record_field(script.get("graph"))))?;
            let id = text_field(script.get("id"), "");
            let inherited = inherited_reactions(&graph, script.get("inheritedFrom"));
            Ok(node_of(&graph, &id).map_or_else(
                || Value::Array(Vec::new()),
                |node| reactions_json(&reactions_with_inherited(node, &inherited)),
            ))
        }
        "componentLayer" => {
            let graph = build_graph(&Value::Object(record_field(script.get("graph"))))?;
            let id = text_field(script.get("id"), "");
            Ok(node_json(
                node_of(&graph, &id)
                    .and_then(|node| component_layer(&graph, node))
                    .as_ref(),
            ))
        }
        "componentLayerResolver" => {
            let graph = build_graph(&Value::Object(record_field(script.get("graph"))))?;
            let mut resolver = ComponentLayerResolver::new();
            let mut out = Vec::new();
            for id in list_field(script.get("ids")) {
                let id = text_field(Some(id), "");
                let layer = node_of(&graph, &id).and_then(|node| resolver.resolve(&graph, node));
                out.push(node_json(layer.as_ref()));
            }
            Ok(Value::Array(out))
        }
        "withoutInheritedCopies" => {
            let graph = build_graph(&Value::Object(record_field(script.get("graph"))))?;
            let previous = text_field(script.get("previousMainId"), "");
            let own = reactions_from(&record_field(script.get("own")));
            let main = node_of(&graph, &previous);
            Ok(reactions_json(&without_inherited_copies(&own, main)))
        }
        "pointerTriggers" => Ok(Value::Array(
            POINTER_TRIGGERS.iter().map(|t| json!(t.as_str())).collect(),
        )),
        "asInstanceEdit" => as_instance_edit_op(script),
        "changeTarget" => change_target_op(script),
        "createPlayScene" => create_play_scene_op(script),
        "matchLayers" => match_layers_op(script),
        "createSmartAnimation" => create_smart_animation_op(script),
        "playScenes" => play_scenes_op(script),
        "timeoutReactions" => {
            let graph = build_graph(&Value::Object(record_field(script.get("graph"))))?;
            let session = session_from(script.get("session"));
            Ok(Value::Array(
                timeout_reactions(&graph, &session)
                    .iter()
                    .map(|entry| {
                        json!({
                            "action": action_summary(&entry.action),
                            "delayMs": num_json(entry.delay_ms),
                        })
                    })
                    .collect(),
            ))
        }
        "reactionAt" => {
            let mut graph = build_graph(&Value::Object(record_field(script.get("graph"))))?;
            let session = session_from(script.get("session"));
            let trigger_text = text_field(script.get("trigger"), "ON_CLICK");
            let trigger =
                PrototypeTriggerType::from_units(&trigger_text.encode_utf16().collect::<Vec<_>>())
                    .unwrap_or(PrototypeTriggerType::OnClick);
            let scroll = match script.get("scroll") {
                None | Some(Value::Null) => HashMap::new(),
                _ => scroll_map(script.get("scroll")),
            };
            let click = reaction_at(
                &mut graph,
                &session,
                num_field(script.get("x"), 0.0),
                num_field(script.get("y"), 0.0),
                trigger,
                &scroll,
            );
            Ok(click_summary(click))
        }
        "planTimeline" => plan_timeline_op(script),
        "frameAtEmpty" => frame_at_empty_op(script),
        "snapshotPlayFrame" => snapshot_op(script),
        other => Err(format!("unknown op {other}")),
    }
}

fn inherited_reactions(graph: &Graph, from: Option<&Value>) -> Vec<PrototypeReaction> {
    let id = text_field(from, "");
    node_of(graph, &id)
        .and_then(|node| node.prototype_reactions.value().cloned())
        .unwrap_or_default()
}

fn reactions_from(spec: &Map<String, Value>) -> Vec<PrototypeReaction> {
    list_field(spec.get("reactions"))
        .iter()
        .map(|r| {
            let trigger = record_field(r.get("trigger"));
            let raw = text_field(trigger.get("type"), "ON_CLICK");
            PrototypeReaction {
                actions: Vec::new(),
                id: js_string(&text_field(r.get("id"), "")),
                trigger: scene_graph::types::PrototypeTrigger {
                    delay: num_field(trigger.get("delay"), 0.0),
                    type_: PrototypeTriggerType::from_units(
                        &raw.encode_utf16().collect::<Vec<_>>(),
                    )
                    .unwrap_or(PrototypeTriggerType::OnClick),
                },
            }
        })
        .collect()
}

/// A typed action from the driver's fixture: `{type, nodeId, navigation, transitionType,
/// duration, overlayPosition}`.
fn action_from(value: Option<&Value>) -> scene_graph::types::PrototypeAction {
    use scene_graph::types::{
        PrototypeAction, PrototypeNodeAction, PrototypeNodeActionType,
        PrototypeOverlayPositionType, PrototypeTransition, PrototypeTransitionType,
    };
    let map = record_field(value);
    let transition_type = text_field(map.get("transitionType"), "INSTANT");
    let transition = PrototypeTransition {
        duration: num_field(map.get("duration"), 0.0),
        easing: if map.contains_key("easing") {
            scene_graph::types::Field::Value(
                scene_graph::types::PrototypeEasingType::from_units(
                    &text_field(map.get("easing"), "")
                        .encode_utf16()
                        .collect::<Vec<_>>(),
                )
                .unwrap_or(scene_graph::types::PrototypeEasingType::EaseOut),
            )
        } else {
            scene_graph::types::Field::Absent
        },
        easing_curve: scene_graph::types::Field::Absent,
        easing_spring: scene_graph::types::Field::Absent,
        type_: PrototypeTransitionType::from_units(
            &transition_type.encode_utf16().collect::<Vec<_>>(),
        )
        .unwrap_or(PrototypeTransitionType::Instant),
    };
    let navigation = text_field(map.get("navigation"), "NAVIGATE");
    let navigation =
        PrototypeNavigationType::from_units(&navigation.encode_utf16().collect::<Vec<_>>())
            .unwrap_or(PrototypeNavigationType::Navigate);
    let node_id = map.get("nodeId").and_then(Value::as_str).map(js_string);
    PrototypeAction::PrototypeNodeAction(PrototypeNodeAction {
        navigation,
        node_id,
        overlay_position: PrototypeOverlayPositionType::Center,
        transition,
        type_: PrototypeNodeActionType::Node,
    })
}

fn easing_from_text(text: &str) -> PrototypeEasingType {
    PrototypeEasingType::from_units(&text.encode_utf16().collect::<Vec<_>>())
        .unwrap_or(PrototypeEasingType::EaseOut)
}

fn parse_transition(value: &Value) -> PrototypeTransition {
    let map = record_field(Some(value));
    let easing = match map.get("easing") {
        Some(Value::String(text)) => Field::Value(easing_from_text(text)),
        _ => Field::Absent,
    };
    let easing_curve = match map.get("easingCurve") {
        Some(Value::Object(_)) => {
            let curve = record_field(map.get("easingCurve"));
            Field::Value(PrototypeCubicBezier {
                x1: num_field(curve.get("x1"), 0.0),
                x2: num_field(curve.get("x2"), 0.0),
                y1: num_field(curve.get("y1"), 0.0),
                y2: num_field(curve.get("y2"), 0.0),
            })
        }
        _ => Field::Absent,
    };
    let easing_spring = match map.get("easingSpring") {
        Some(Value::Object(_)) => {
            let spring = record_field(map.get("easingSpring"));
            Field::Value(PrototypeSpring {
                damping: num_field(spring.get("damping"), 0.0),
                initial_velocity: num_field(spring.get("initialVelocity"), 0.0),
                mass: num_field(spring.get("mass"), 1.0),
                stiffness: num_field(spring.get("stiffness"), 100.0),
            })
        }
        _ => Field::Absent,
    };
    let type_text = text_field(map.get("type"), "INSTANT");
    PrototypeTransition {
        duration: num_field(map.get("duration"), 0.0),
        easing,
        easing_curve,
        easing_spring,
        type_: PrototypeTransitionType::from_units(&type_text.encode_utf16().collect::<Vec<_>>())
            .unwrap_or(PrototypeTransitionType::Instant),
    }
}

fn parse_var_value(value: &Value) -> Result<PrototypeVariableValue, String> {
    let map = record_field(Some(value));
    match text_field(map.get("kind"), "").as_str() {
        "alias" => Ok(PrototypeVariableValue::PrototypeVariableValueAlias(
            PrototypeVariableValueAlias {
                kind: PrototypeVariableValueAliasKind::Alias,
                variable_id: js_string(&text_field(map.get("variableId"), "")),
            },
        )),
        "boolean" => Ok(PrototypeVariableValue::PrototypeVariableValueBoolean(
            PrototypeVariableValueBoolean {
                kind: PrototypeVariableValueBooleanKind::Boolean,
                value: bool_field(map.get("value"), false),
            },
        )),
        "color" => Ok(PrototypeVariableValue::PrototypeVariableValueColor(
            PrototypeVariableValueColor {
                kind: PrototypeVariableValueColorKind::Color,
                value: color_from(map.get("value")),
            },
        )),
        "number" => Ok(PrototypeVariableValue::PrototypeVariableValueNumber(
            PrototypeVariableValueNumber {
                kind: PrototypeVariableValueNumberKind::Number,
                value: num_field(map.get("value"), 0.0),
            },
        )),
        "string" => Ok(PrototypeVariableValue::PrototypeVariableValueString(
            PrototypeVariableValueString {
                kind: PrototypeVariableValueStringKind::String,
                value: js_string(&text_field(map.get("value"), "")),
            },
        )),
        "expression" => {
            let mut args = Vec::new();
            for arg in list_field(map.get("args")) {
                args.push(parse_var_value(arg)?);
            }
            Ok(PrototypeVariableValue::PrototypeVariableValueExpression(
                PrototypeVariableValueExpression {
                    args,
                    fn_: js_string(&text_field(map.get("fn"), "")),
                    kind: PrototypeVariableValueExpressionKind::Expression,
                },
            ))
        }
        _ => Ok(PrototypeVariableValue::PrototypeVariableValueBoolean(
            PrototypeVariableValueBoolean {
                kind: PrototypeVariableValueBooleanKind::Boolean,
                value: bool_field(map.get("value"), false),
            },
        )),
    }
}

fn parse_action(value: &Value) -> Result<PrototypeAction, String> {
    let map = record_field(Some(value));
    match text_field(map.get("type"), "").as_str() {
        "BACK" => Ok(PrototypeAction::PrototypeBackAction(PrototypeBackAction {
            type_: PrototypeBackActionType::Back,
        })),
        "CLOSE" => Ok(PrototypeAction::PrototypeCloseAction(
            PrototypeCloseAction {
                type_: PrototypeCloseActionType::Close,
            },
        )),
        "NODE" => {
            let navigation_text = text_field(map.get("navigation"), "NAVIGATE");
            let navigation = PrototypeNavigationType::from_units(
                &navigation_text.encode_utf16().collect::<Vec<_>>(),
            )
            .unwrap_or(PrototypeNavigationType::Navigate);
            let node_id = match map.get("nodeId") {
                Some(Value::String(text)) => Some(js_string(text)),
                _ => None,
            };
            let position_text = text_field(map.get("overlayPosition"), "CENTER");
            let overlay_position = PrototypeOverlayPositionType::from_units(
                &position_text.encode_utf16().collect::<Vec<_>>(),
            )
            .unwrap_or(PrototypeOverlayPositionType::Center);
            Ok(PrototypeAction::PrototypeNodeAction(PrototypeNodeAction {
                navigation,
                node_id,
                overlay_position,
                transition: parse_transition(map.get("transition").unwrap_or(&Value::Null)),
                type_: PrototypeNodeActionType::Node,
            }))
        }
        "SET_VARIABLE" => Ok(PrototypeAction::PrototypeSetVariableAction(
            PrototypeSetVariableAction {
                type_: PrototypeSetVariableActionType::SetVariable,
                value: parse_var_value(map.get("value").unwrap_or(&Value::Null))?,
                variable_id: match map.get("variableId") {
                    Some(Value::String(text)) => Some(js_string(text)),
                    _ => None,
                },
            },
        )),
        "SET_VARIABLE_MODE" => Ok(PrototypeAction::PrototypeSetVariableModeAction(
            PrototypeSetVariableModeAction {
                collection_id: match map.get("collectionId") {
                    Some(Value::String(text)) => Some(js_string(text)),
                    _ => None,
                },
                mode_id: match map.get("modeId") {
                    Some(Value::String(text)) => Some(js_string(text)),
                    _ => None,
                },
                type_: PrototypeSetVariableModeActionType::SetVariableMode,
            },
        )),
        "CONDITIONAL" => {
            let mut blocks = Vec::new();
            for block in list_field(map.get("blocks")) {
                let entry = record_field(Some(block));
                let condition = match entry.get("condition") {
                    None | Some(Value::Null) => Field::Undefined,
                    Some(condition) => Field::Value(parse_var_value(condition)?),
                };
                let mut actions = Vec::new();
                for action in list_field(entry.get("actions")) {
                    actions.push(parse_action(action)?);
                }
                blocks.push(PrototypeConditionalBlock { actions, condition });
            }
            Ok(PrototypeAction::PrototypeConditionalAction(
                PrototypeConditionalAction {
                    blocks,
                    type_: scene_graph::types::PrototypeConditionalActionType::Conditional,
                },
            ))
        }
        _ => Ok(PrototypeAction::PrototypeBackAction(PrototypeBackAction {
            type_: PrototypeBackActionType::Back,
        })),
    }
}

fn transition_summary(transition: &PrototypeTransition) -> Value {
    json!({
        "type": transition.type_.as_str(),
        "duration": num_json(transition.duration),
        "easing": match transition.easing.value() {
            Some(easing) => Value::String(easing.as_str().to_owned()),
            None => Value::Null,
        },
    })
}

fn color_json(color: &Color) -> Value {
    json!({
        "r": num_json(color.r),
        "g": num_json(color.g),
        "b": num_json(color.b),
        "a": num_json(color.a),
    })
}

fn stored_var_value_json(value: &VarValue) -> Value {
    match value {
        VarValue::Num(n) => num_json(*n),
        VarValue::Str(text) => Value::String(js_text(text)),
        VarValue::Bool(b) => Value::Bool(*b),
        VarValue::Color(color) => color_json(color),
        VarValue::Alias(id) => json!({ "kind": "alias", "variableId": js_text(id) }),
        VarValue::Formula { .. } | VarValue::Compose { .. } | VarValue::Unsupported { .. } => {
            json!({ "kind": "other" })
        }
        VarValue::Undefined => json!({ "kind": "other" }),
    }
}

fn proto_var_value_summary(value: &PrototypeVariableValue) -> Value {
    match value {
        PrototypeVariableValue::PrototypeVariableValueAlias(alias) => json!({
            "kind": "alias",
            "variableId": js_text(&alias.variable_id),
        }),
        PrototypeVariableValue::PrototypeVariableValueBoolean(boolean) => json!({
            "kind": "boolean",
            "value": boolean.value,
        }),
        PrototypeVariableValue::PrototypeVariableValueColor(color) => json!({
            "kind": "color",
            "value": color_json(&color.value),
        }),
        PrototypeVariableValue::PrototypeVariableValueNumber(number) => json!({
            "kind": "number",
            "value": num_json(number.value),
        }),
        PrototypeVariableValue::PrototypeVariableValueString(text) => json!({
            "kind": "string",
            "value": js_text(&text.value),
        }),
        PrototypeVariableValue::PrototypeVariableValueExpression(expression) => json!({
            "kind": "expression",
            "fn": js_text(&expression.fn_),
            "args": expression
                .args
                .iter()
                .map(proto_var_value_summary)
                .collect::<Vec<_>>(),
        }),
    }
}

fn action_summary(action: &PrototypeAction) -> Value {
    match action {
        PrototypeAction::PrototypeNodeAction(node) => json!({
            "type": "NODE",
            "navigation": node.navigation.as_str(),
            "nodeId": node
                .node_id
                .as_ref()
                .map_or(Value::Null, |id| Value::String(js_text(id))),
            "overlayPosition": node.overlay_position.as_str(),
            "transition": transition_summary(&node.transition),
        }),
        PrototypeAction::PrototypeBackAction(_) => json!({ "type": "BACK" }),
        PrototypeAction::PrototypeCloseAction(_) => json!({ "type": "CLOSE" }),
        PrototypeAction::PrototypeSetVariableAction(set) => json!({
            "type": "SET_VARIABLE",
            "variableId": set
                .variable_id
                .as_ref()
                .map_or(Value::Null, |id| Value::String(js_text(id))),
            "value": proto_var_value_summary(&set.value),
        }),
        PrototypeAction::PrototypeSetVariableModeAction(mode) => json!({
            "type": "SET_VARIABLE_MODE",
            "collectionId": mode
                .collection_id
                .as_ref()
                .map_or(Value::Null, |id| Value::String(js_text(id))),
            "modeId": mode
                .mode_id
                .as_ref()
                .map_or(Value::Null, |id| Value::String(js_text(id))),
        }),
        PrototypeAction::PrototypeConditionalAction(conditional) => json!({
            "type": "CONDITIONAL",
            "blocks": conditional
                .blocks
                .iter()
                .map(|block| json!({
                    "condition": match &block.condition {
                        Field::Value(condition) => proto_var_value_summary(condition),
                        _ => Value::Null,
                    },
                    "actions": block.actions.iter().map(action_summary).collect::<Vec<_>>(),
                }))
                .collect::<Vec<_>>(),
        }),
    }
}

struct MintNormalizer {
    originals: HashSet<JsString>,
    aliases: Vec<(JsString, String)>,
}

impl MintNormalizer {
    fn new(graph: &Graph) -> Self {
        MintNormalizer {
            originals: graph
                .nodes()
                .filter_map(|node| node.id.value().cloned())
                .collect(),
            aliases: Vec::new(),
        }
    }

    fn norm(&mut self, id: &JsString) -> String {
        if self.originals.contains(id) {
            return js_text(id);
        }
        if let Some((_, alias)) = self.aliases.iter().find(|(key, _)| key == id) {
            return alias.clone();
        }
        let alias = format!("<minted:{}>", self.aliases.len());
        self.aliases.push((id.clone(), alias.clone()));
        alias
    }
}

fn fill_summary(fill: &Fill) -> Value {
    if fill.type_.as_str() == "SOLID" {
        json!({
            "type": "SOLID",
            "color": color_json(&fill.color),
            "opacity": num_json(fill.opacity),
        })
    } else {
        json!({ "type": fill.type_.as_str() })
    }
}

fn field_number(field: &Field<f64>) -> f64 {
    field.value().copied().unwrap_or(f64::NAN)
}

fn node_summary(node: &SceneNode, normalize: &mut MintNormalizer) -> Value {
    let id = node.id.value().cloned().unwrap_or_default();
    let id_text = normalize.norm(&id);
    let parent = match &node.parent_id {
        Field::Value(Some(parent)) if !parent.0.is_empty() => Value::String(normalize.norm(parent)),
        _ => Value::Null,
    };
    let children: Vec<Value> = node
        .child_ids
        .value()
        .map(|ids| {
            ids.iter()
                .map(|child| Value::String(normalize.norm(child)))
                .collect()
        })
        .unwrap_or_default();
    let fills: Vec<Value> = node
        .fills
        .value()
        .map(|fills| fills.iter().map(fill_summary).collect())
        .unwrap_or_default();
    let reactions: Vec<Value> = node
        .prototype_reactions
        .value()
        .map(|reactions| {
            reactions
                .iter()
                .map(|reaction| {
                    json!({
                        "id": js_text(&reaction.id),
                        "trigger": reaction.trigger.type_.as_str(),
                        "delay": num_json(reaction.trigger.delay),
                        "actions": reaction.actions.iter().map(action_summary).collect::<Vec<_>>(),
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    let component_id = match &node.component_id {
        Field::Value(Some(component)) if !component.0.is_empty() => {
            Value::String(normalize.norm(component))
        }
        _ => Value::Null,
    };
    let mut modes = Map::new();
    if let Some(record) = node.variable_modes.value() {
        for (key, value) in &record.0 {
            modes.insert(js_text(key), Value::String(js_text(value)));
        }
    }
    json!({
        "id": id_text,
        "name": node.name.value().map(js_text).unwrap_or_default(),
        "type": core_prototype::play::kind(node),
        "parentId": parent,
        "childIds": children,
        "x": num_json(field_number(&node.x)),
        "y": num_json(field_number(&node.y)),
        "width": num_json(field_number(&node.width)),
        "height": num_json(field_number(&node.height)),
        "rotation": num_json(field_number(&node.rotation)),
        "opacity": num_json(field_number(&node.opacity)),
        "cornerRadius": num_json(field_number(&node.corner_radius)),
        "visible": node.visible.value().copied().unwrap_or(false),
        "layoutMode": node
            .layout_mode
            .value()
            .map_or("NONE", |mode| mode.as_str()),
        "fills": fills,
        "prototypeReactions": reactions,
        "componentId": component_id,
        "variableModes": Value::Object(modes),
        "text": node.text.value().map(js_text).unwrap_or_default(),
    })
}

fn graph_summary(graph: &Graph, normalize: &mut MintNormalizer) -> Value {
    let nodes: Vec<Value> = graph
        .nodes()
        .map(|node| node_summary(node, normalize))
        .collect();
    let root = normalize.norm(graph.root_id());
    let variables: Vec<Value> = graph
        .vars()
        .variables()
        .values()
        .map(|variable| {
            let mut values = Map::new();
            for (mode, value) in &variable.values_by_mode.0 {
                values.insert(js_text(mode), stored_var_value_json(value));
            }
            json!({
                "id": js_text(&variable.id),
                "collectionId": js_text(&variable.collection_id),
                "valuesByMode": Value::Object(values),
            })
        })
        .collect();
    let collections: Vec<Value> = graph
        .vars()
        .collections()
        .values()
        .map(|collection| {
            json!({
                "id": js_text(&collection.id),
                "defaultModeId": js_text(&collection.default_mode_id),
                "modes": collection
                    .modes
                    .iter()
                    .map(|mode| js_text(&mode.mode_id))
                    .collect::<Vec<_>>(),
                "variableIds": collection
                    .variable_ids
                    .iter()
                    .map(js_text)
                    .collect::<Vec<_>>(),
            })
        })
        .collect();
    let mut active = Map::new();
    for (collection, mode) in graph.vars().active_mode() {
        active.insert(js_text(collection), Value::String(js_text(mode)));
    }
    json!({
        "rootId": root,
        "nodes": nodes,
        "variables": variables,
        "collections": collections,
        "activeMode": Value::Object(active),
    })
}

fn step_summary(step: &mut PlayStep, normalize: &mut MintNormalizer, seeks: &[f64]) -> R<Value> {
    let mut out = Map::new();
    out.insert("session".to_owned(), session_json(&step.session));
    out.insert(
        "changed".to_owned(),
        match &step.changed {
            Some(changed) => json!({
                "rootId": normalize.norm(&changed.root_id),
                "instanceId": normalize.norm(&changed.instance_id),
                "from": normalize.norm(&changed.from),
                "to": normalize.norm(&changed.to),
            }),
            None => Value::Null,
        },
    );
    if let Some(scrolled) = &step.scrolled {
        out.insert(
            "scrolled".to_owned(),
            Value::Array(
                scrolled
                    .iter()
                    .map(|change| {
                        json!({
                            "id": normalize.norm(&change.id),
                            "from": vector_json(change.from),
                            "to": vector_json(change.to),
                        })
                    })
                    .collect(),
            ),
        );
    }
    if let Some(reveal) = &step.reveal {
        out.insert(
            "reveal".to_owned(),
            match reveal {
                Some(point) => vector_json(*point),
                None => Value::Null,
            },
        );
    }
    if let Some(refused) = &step.variables_refused {
        out.insert("variablesRefused".to_owned(), json!(refused));
    }
    if let Some(action) = &step.action {
        out.insert("action".to_owned(), action_summary(action));
    }
    if step.repaint == Some(true) {
        out.insert("repaint".to_owned(), json!(true));
    }
    if let Some(animation) = &mut step.animation {
        let mut frames = Vec::new();
        for progress in seeks {
            animation.seek(*progress)?;
            let graph = graph_summary(&animation.graph, normalize);
            frames.push(json!({
                "progress": num_json(*progress),
                "revision": animation.revision,
                "graph": graph,
            }));
        }
        let root = normalize.norm(&animation.root_id);
        let touched: Vec<Value> = animation
            .touched
            .iter()
            .map(|id| Value::String(normalize.norm(id)))
            .collect();
        out.insert(
            "animation".to_owned(),
            json!({
                "rootId": root,
                "touched": touched,
                "revision": animation.revision,
                "frames": frames,
            }),
        );
    }
    Ok(Value::Object(out))
}

fn click_summary(click: Option<PlayClick>) -> Value {
    match click {
        None => Value::Null,
        Some(click) => json!({
            "sourceId": js_text(&click.source_id),
            "action": action_summary(&click.action),
            "transition": click
                .transition
                .as_ref()
                .map_or(Value::Null, transition_summary),
        }),
    }
}

fn easing_option_json(easing: Option<PrototypeEasingType>) -> Value {
    match easing {
        Some(easing) => Value::String(easing.as_str().to_owned()),
        None => Value::Null,
    }
}

fn curve_json(curve: Option<&PrototypeCubicBezier>) -> Value {
    match curve {
        Some(curve) => json!({
            "x1": num_json(curve.x1),
            "y1": num_json(curve.y1),
            "x2": num_json(curve.x2),
            "y2": num_json(curve.y2),
        }),
        None => Value::Null,
    }
}

fn spring_json(spring: Option<&PrototypeSpring>) -> Value {
    match spring {
        Some(spring) => json!({
            "mass": num_json(spring.mass),
            "stiffness": num_json(spring.stiffness),
            "damping": num_json(spring.damping),
            "initialVelocity": num_json(spring.initial_velocity),
        }),
        None => Value::Null,
    }
}

fn timeline_summary(
    timeline: &core_prototype::timeline::Timeline,
    normalize: &mut MintNormalizer,
) -> Value {
    let segments: Vec<Value> = timeline
        .segments
        .iter()
        .map(|segment| match segment {
            TimelineSegment::Hold {
                session,
                start_ms,
                end_ms,
                graph,
            } => json!({
                "kind": "hold",
                "session": session_json(session),
                "startMs": num_json(*start_ms),
                "endMs": num_json(*end_ms),
                "graph": graph
                    .as_ref()
                    .map_or(Value::Null, |graph| graph_summary(graph, normalize)),
            }),
            TimelineSegment::Dissolve(transition) | TimelineSegment::Smart(transition) => json!({
                "kind": if matches!(segment, TimelineSegment::Smart(_)) { "smart" } else { "dissolve" },
                "from": session_json(&transition.from),
                "to": session_json(&transition.to),
                "startMs": num_json(transition.start_ms),
                "endMs": num_json(transition.end_ms),
                "fadeMs": num_json(transition.fade_ms),
                "easing": easing_option_json(transition.easing),
                "easingCurve": curve_json(transition.easing_curve.as_ref()),
                "easingSpring": spring_json(transition.easing_spring.as_ref()),
                "fromGraph": transition
                    .from_graph
                    .as_ref()
                    .map_or(Value::Null, |graph| graph_summary(graph, normalize)),
                "toGraph": transition
                    .to_graph
                    .as_ref()
                    .map_or(Value::Null, |graph| graph_summary(graph, normalize)),
            }),
        })
        .collect();
    let steps: Vec<Value> = timeline
        .steps
        .iter()
        .map(|step| {
            json!({
                "atMs": num_json(step.at_ms),
                "frameId": js_text(&step.frame_id),
                "trigger": step.trigger.as_str(),
                "transition": step.transition.as_str(),
            })
        })
        .collect();
    let skipped: Vec<Value> = timeline
        .skipped_clicks
        .iter()
        .map(|click| {
            json!({
                "atMs": num_json(click.at_ms),
                "nodeId": js_text(&click.node_id),
            })
        })
        .collect();
    let mut overlay = Map::new();
    for (id, position) in &timeline.overlay_positions {
        overlay.insert(js_text(id), Value::String(position.as_str().to_owned()));
    }
    json!({
        "durationMs": num_json(timeline.duration_ms),
        "loops": timeline.loops,
        "truncated": timeline.truncated,
        "segments": segments,
        "steps": steps,
        "skippedClicks": skipped,
        "overlayPositions": Value::Object(overlay),
    })
}

fn frame_summary(frame: &TimelineFrame<'_>, normalize: &mut MintNormalizer) -> Value {
    match frame {
        TimelineFrame::Smart { smart, progress } => json!({
            "kind": "smart",
            "progress": num_json(*progress),
            "from": session_json(&smart.from),
            "to": session_json(&smart.to),
            "startMs": num_json(smart.start_ms),
            "endMs": num_json(smart.end_ms),
            "fadeMs": num_json(smart.fade_ms),
            "easing": easing_option_json(smart.easing),
        }),
        TimelineFrame::Mix {
            from,
            to,
            mix,
            from_graph,
            to_graph,
        } => json!({
            "kind": "mix",
            "from": session_json(from),
            "to": session_json(to),
            "mix": num_json(*mix),
            "fromGraph": from_graph
                .map_or(Value::Null, |graph| graph_summary(graph, normalize)),
            "toGraph": to_graph.map_or(Value::Null, |graph| graph_summary(graph, normalize)),
        }),
        TimelineFrame::Hold { session, graph } => json!({
            "kind": "hold",
            "session": session_json(session),
            "graph": graph.map_or(Value::Null, |graph| graph_summary(graph, normalize)),
        }),
    }
}

fn revert_from(value: &Value) -> PlayRevert {
    let map = record_field(Some(value));
    let watch_id = js_string(&text_field(map.get("watchId"), ""));
    match text_field(map.get("kind"), "").as_str() {
        "change" => PlayRevert::Change {
            watch_id,
            root_id: js_string(&text_field(map.get("rootId"), "")),
            instance_id: js_string(&text_field(map.get("instanceId"), "")),
            from: js_string(&text_field(map.get("from"), "")),
            to: js_string(&text_field(map.get("to"), "")),
            transition: match map.get("transition") {
                Some(Value::Object(_)) => Some(parse_transition(
                    map.get("transition").unwrap_or(&Value::Null),
                )),
                _ => None,
            },
        },
        "overlay" => PlayRevert::Overlay {
            watch_id,
            frame_id: js_string(&text_field(map.get("frameId"), "")),
        },
        _ => PlayRevert::Back {
            watch_id,
            frame_id: js_string(&text_field(map.get("frameId"), "")),
        },
    }
}

fn timeline_error_message(error: &TimelineError) -> String {
    format!(
        "TimelineError[{}]: {}",
        error.reason.as_str(),
        error.message
    )
}

/// Sorted scroll record for the new play-scenes ops: both drivers sort by key text.
fn sorted_scroll_json(scroll: &HashMap<JsString, Vector>) -> Value {
    let mut entries: Vec<(&JsString, &Vector)> = scroll.iter().collect();
    entries.sort_by(|a, b| a.0.cmp(b.0));
    let mut out = Map::new();
    for (id, value) in entries {
        out.insert(js_text(id), vector_json(*value));
    }
    Value::Object(out)
}

struct MockSurface {
    calls: Rc<std::cell::RefCell<Vec<Value>>>,
    scroll_order: Vec<JsString>,
    encode: bool,
}

impl SnapshotSurface for MockSurface {
    fn clear_transparent(&mut self) {
        self.calls.borrow_mut().push(json!(["clear", 0]));
    }

    fn scale(&mut self, sx: f64, sy: f64) {
        self.calls
            .borrow_mut()
            .push(json!(["scale", num_json(sx), num_json(sy)]));
    }

    fn translate(&mut self, tx: f64, ty: f64) {
        self.calls
            .borrow_mut()
            .push(json!(["translate", num_json(tx), num_json(ty)]));
    }

    fn render_frame(
        &mut self,
        _graph: &Graph,
        frame_id: &JsString,
        scroll: Option<&HashMap<JsString, Vector>>,
        area: &WorldArea,
    ) {
        let scroll_value = match scroll {
            Some(map) => {
                let mut out = Map::new();
                for key in &self.scroll_order {
                    if let Some(point) = map.get(key) {
                        out.insert(js_text(key), vector_json(*point));
                    }
                }
                Value::Object(out)
            }
            None => Value::Null,
        };
        let viewport = json!({
            "x": num_json(area.min_x),
            "y": num_json(area.min_y),
            "w": num_json(area.max_x - area.min_x),
            "h": num_json(area.max_y - area.min_y),
        });
        self.calls.borrow_mut().push(json!([
            "render",
            js_text(frame_id),
            true,
            scroll_value,
            viewport,
        ]));
    }

    fn flush(&mut self) {
        self.calls.borrow_mut().push(json!(["flush"]));
    }

    fn encode_png(&mut self) -> Option<Vec<u8>> {
        self.calls.borrow_mut().push(json!(["image.delete"]));
        if self.encode {
            Some(vec![1, 2, 3])
        } else {
            None
        }
    }
}

impl Drop for MockSurface {
    fn drop(&mut self) {
        self.calls.borrow_mut().push(json!(["surface.delete"]));
    }
}

struct MockRenderer {
    calls: Rc<std::cell::RefCell<Vec<Value>>>,
    surface_ok: bool,
    encode: bool,
    scroll_order: Vec<JsString>,
}

impl SnapshotRenderer for MockRenderer {
    fn invalidate_node_picture(&mut self, id: &JsString) {
        self.calls
            .borrow_mut()
            .push(json!(["invalidate", js_text(id)]));
    }

    fn make_surface(&mut self, width: f64, height: f64) -> Option<Box<dyn SnapshotSurface>> {
        self.calls
            .borrow_mut()
            .push(json!(["makeSurface", num_json(width), num_json(height)]));
        if !self.surface_ok {
            return None;
        }
        Some(Box::new(MockSurface {
            calls: Rc::clone(&self.calls),
            scroll_order: self.scroll_order.clone(),
            encode: self.encode,
        }))
    }
}

fn snapshot_op(script: &Value) -> R<Value> {
    let graph = build_graph(&Value::Object(record_field(script.get("graph"))))?;
    let frame_id = js_string(&text_field(script.get("frameId"), ""));
    let calls = Rc::new(std::cell::RefCell::new(Vec::new()));
    let mut scroll_order: Vec<JsString> = Vec::new();
    let scroll = match script.get("scroll") {
        None | Some(Value::Null) => None,
        Some(Value::Object(map)) => {
            let mut scroll = HashMap::new();
            for (id, offset) in map {
                if let Some(point) = vector(Some(offset)) {
                    scroll_order.push(js_string(id));
                    scroll.insert(js_string(id), point);
                }
            }
            Some(scroll)
        }
        _ => None,
    };
    let touched: Option<Vec<JsString>> =
        script
            .get("touched")
            .and_then(Value::as_array)
            .map(|items| {
                items
                    .iter()
                    .map(|id| js_string(&text_field(Some(id), "")))
                    .collect()
            });
    let mut renderer = MockRenderer {
        calls: Rc::clone(&calls),
        surface_ok: bool_field(script.get("surface"), true),
        encode: bool_field(script.get("encode"), true),
        scroll_order,
    };
    let bytes = snapshot_play_frame(
        &mut renderer,
        &graph,
        &frame_id,
        &SnapshotOptions {
            scale: num_field(script.get("scale"), 1.0),
            scroll: scroll.as_ref(),
            touched: touched.as_deref(),
        },
    );
    Ok(json!({
        "bytes": bytes.map_or(Value::Null, |bytes| Value::Array(bytes.into_iter().map(|b| json!(b)).collect())),
        "calls": Value::Array(calls.borrow().clone()),
    }))
}

fn reaction_from_json(value: &Value) -> PrototypeReaction {
    let entry = record_field(Some(value));
    let trigger = record_field(entry.get("trigger"));
    let raw = text_field(trigger.get("type"), "ON_CLICK");
    PrototypeReaction {
        actions: Vec::new(),
        id: js_string(&text_field(entry.get("id"), "")),
        trigger: PrototypeTrigger {
            delay: num_field(trigger.get("delay"), 0.0),
            type_: PrototypeTriggerType::from_units(&raw.encode_utf16().collect::<Vec<_>>())
                .unwrap_or(PrototypeTriggerType::OnClick),
        },
    }
}

fn as_instance_edit_op(script: &Value) -> R<Value> {
    let reaction = reaction_from_json(script.get("reaction").unwrap_or(&Value::Null));
    let inherited: Vec<PrototypeReaction> = list_field(script.get("inherited"))
        .iter()
        .map(reaction_from_json)
        .collect();
    let result = as_instance_edit(&reaction, &inherited, &mut || js_string("<minted>"));
    let changed = result.id != reaction.id;
    Ok(json!({
        "changed": changed,
        "id": if changed { "<minted>".to_owned() } else { js_text(&reaction.id) },
        "trigger": result.trigger.type_.as_str(),
        "delay": num_json(result.trigger.delay),
        "actions": result.actions.len(),
    }))
}

fn change_target_op(script: &Value) -> R<Value> {
    let graph = build_graph(&Value::Object(record_field(script.get("graph"))))?;
    let target = change_target(
        &graph,
        &js_string(&text_field(script.get("rootId"), "")),
        &js_string(&text_field(script.get("sourceId"), "")),
        &js_string(&text_field(script.get("variantId"), "")),
    );
    Ok(target.map_or(Value::Null, |id| Value::String(js_text(&id))))
}

fn create_play_scene_op(script: &Value) -> R<Value> {
    let graph = build_graph(&Value::Object(record_field(script.get("graph"))))?;
    let mut normalize = MintNormalizer::new(&graph);
    let mut scene = create_play_scene(&graph, &js_string(&text_field(script.get("rootId"), "")))?;
    let mut results = Vec::new();
    for raw in list_field(script.get("changes")) {
        let change = record_field(Some(raw));
        let changed = scene.change_to(
            &js_string(&text_field(change.get("sourceId"), "")),
            &js_string(&text_field(change.get("variantId"), "")),
        )?;
        let changed_json = match &changed {
            Some(changed) => {
                let root = normalize.norm(&changed.root_id);
                let instance = normalize.norm(&changed.instance_id);
                let from = normalize.norm(&changed.from);
                let to = normalize.norm(&changed.to);
                json!({ "rootId": root, "instanceId": instance, "from": from, "to": to })
            }
            None => Value::Null,
        };
        let touched: Vec<Value> = scene
            .touched
            .iter()
            .map(|id| Value::String(normalize.norm(id)))
            .collect();
        let document = graph_summary(&graph, &mut normalize);
        let copy = graph_summary(&scene.graph, &mut normalize);
        results.push(json!({
            "changed": changed_json,
            "revision": scene.revision,
            "touched": touched,
            "document": document,
            "copy": copy,
        }));
    }
    Ok(json!({ "results": results }))
}

fn match_layers_op(script: &Value) -> R<Value> {
    let graph = build_graph(&Value::Object(record_field(script.get("graph"))))?;
    let matched = match_layers(
        &graph,
        &js_string(&text_field(script.get("fromRootId"), "")),
        &graph,
        &js_string(&text_field(script.get("toRootId"), "")),
    );
    Ok(json!({
        "pairs": matched
            .pairs
            .iter()
            .map(|pair| json!({ "from": js_text(&pair.from), "to": js_text(&pair.to) }))
            .collect::<Vec<_>>(),
        "leaving": matched.leaving.iter().map(js_text).collect::<Vec<_>>(),
        "entering": matched.entering.iter().map(js_text).collect::<Vec<_>>(),
    }))
}

fn parse_playback(value: Option<&Value>) -> EasingPlayback {
    let map = record_field(value);
    let curve = match map.get("curve") {
        Some(Value::Object(_)) => {
            let curve = record_field(map.get("curve"));
            Some(PrototypeCubicBezier {
                x1: num_field(curve.get("x1"), 0.0),
                x2: num_field(curve.get("x2"), 0.0),
                y1: num_field(curve.get("y1"), 0.0),
                y2: num_field(curve.get("y2"), 0.0),
            })
        }
        _ => None,
    };
    let spring = match map.get("spring") {
        Some(Value::Object(_)) => {
            let spring = record_field(map.get("spring"));
            Some(PrototypeSpring {
                damping: num_field(spring.get("damping"), 0.0),
                initial_velocity: num_field(spring.get("initialVelocity"), 0.0),
                mass: num_field(spring.get("mass"), 1.0),
                stiffness: num_field(spring.get("stiffness"), 100.0),
            })
        }
        _ => None,
    };
    EasingPlayback {
        curve,
        spring,
        duration: map.get("duration").and_then(Value::as_f64),
    }
}

fn create_smart_animation_op(script: &Value) -> R<Value> {
    let graph = build_graph(&Value::Object(record_field(script.get("graph"))))?;
    let mut normalize = MintNormalizer::new(&graph);
    let easing = match script.get("easing") {
        Some(Value::String(text)) => Some(easing_from_text(text)),
        _ => None,
    };
    let playback = parse_playback(script.get("playback"));
    let from_root = js_string(&text_field(script.get("fromRootId"), ""));
    let to_root = js_string(&text_field(script.get("toRootId"), ""));
    let mut animation = create_smart_animation(
        &PlayFrame {
            graph: &graph,
            root_id: from_root,
        },
        &PlayFrame {
            graph: &graph,
            root_id: to_root,
        },
        easing,
        playback,
    )?;
    let mut frames = Vec::new();
    for raw in list_field(script.get("seeks")) {
        let progress = raw.as_f64().unwrap_or(0.0);
        animation.seek(progress)?;
        let graph_value = graph_summary(&animation.graph, &mut normalize);
        frames.push(json!({
            "progress": num_json(progress),
            "revision": animation.revision,
            "graph": graph_value,
        }));
    }
    let touched: Vec<Value> = animation
        .touched
        .iter()
        .map(|id| Value::String(normalize.norm(id)))
        .collect();
    Ok(json!({
        "rootId": js_text(&animation.root_id),
        "touched": touched,
        "revision": animation.revision,
        "frames": frames,
    }))
}

fn play_scenes_op(script: &Value) -> R<Value> {
    let graph = build_graph(&Value::Object(record_field(script.get("graph"))))?;
    let mut normalize = MintNormalizer::new(&graph);
    let limit = match script.get("limit").and_then(Value::as_f64) {
        Some(limit) => limit.max(0.0) as usize,
        None => PLAY_SCENE_LIMIT,
    };
    let mut play = PlayScenes::with_limit(&graph, limit);
    let mut results = Vec::new();
    for raw in list_field(script.get("actions")) {
        let item = record_field(Some(raw));
        let kind = text_field(item.get("kind"), "");
        let value = match kind.as_str() {
            "hasVariables" => json!(play.has_variables()),
            "resolve" => {
                let action = parse_action(item.get("action").unwrap_or(&Value::Null))?;
                let root = item.get("rootId").and_then(Value::as_str).map(js_string);
                match play.resolve(&action, root.as_ref())? {
                    ResolveOutcome::Refused(reason) => json!({ "refused": reason }),
                    ResolveOutcome::Action(action) => json!({ "action": action_summary(&action) }),
                }
            }
            "resolveBranch" => {
                let action = parse_action(item.get("action").unwrap_or(&Value::Null))?;
                let root = item.get("rootId").and_then(Value::as_str).map(js_string);
                match play.resolve_branch(&action, root.as_ref())? {
                    BranchOutcome::Refused(reason) => json!({ "refused": reason }),
                    BranchOutcome::Actions(actions) => json!({
                        "actions": actions.iter().map(action_summary).collect::<Vec<_>>(),
                    }),
                }
            }
            "run" => {
                let session = session_from(item.get("session"));
                let click = record_field(item.get("click"));
                let action = parse_action(click.get("action").unwrap_or(&Value::Null))?;
                let transition = match click.get("transition") {
                    Some(Value::Object(_)) => Some(parse_transition(
                        click.get("transition").unwrap_or(&Value::Null),
                    )),
                    _ => None,
                };
                let root = item.get("rootId").and_then(Value::as_str).map(js_string);
                let seeks: Vec<f64> = list_field(item.get("seeks"))
                    .iter()
                    .map(|value| value.as_f64().unwrap_or(0.0))
                    .collect();
                let mut step = play.run(
                    &session,
                    &PlayClick {
                        source_id: js_string(&text_field(click.get("sourceId"), "")),
                        action,
                        transition,
                    },
                    root.as_ref(),
                )?;
                step_summary(&mut step, &mut normalize, &seeks)?
            }
            "revert" => {
                let session = session_from(item.get("session"));
                let revert = revert_from(item.get("revert").unwrap_or(&Value::Null));
                let seeks: Vec<f64> = list_field(item.get("seeks"))
                    .iter()
                    .map(|value| value.as_f64().unwrap_or(0.0))
                    .collect();
                let mut step = play.revert(&session, &revert)?;
                step_summary(&mut step, &mut normalize, &seeks)?
            }
            "graphFor" => {
                let root = js_string(&text_field(item.get("rootId"), ""));
                let graph_ref = play.graph_for(&root)?;
                graph_summary(graph_ref, &mut normalize)
            }
            "cloneGraphFor" => {
                let root = js_string(&text_field(item.get("rootId"), ""));
                let copy = play.clone_graph_for(&root)?;
                graph_summary(&copy, &mut normalize)
            }
            "instanceTimeouts" => {
                let root = js_string(&text_field(item.get("rootId"), ""));
                let timeouts = play.instance_timeouts(&root)?;
                let mut out = Vec::new();
                for timeout in &timeouts {
                    let source = normalize.norm(&timeout.source_id);
                    let variant = normalize.norm(&timeout.variant_id);
                    out.push(json!({
                        "sourceId": source,
                        "variantId": variant,
                        "reactionId": js_text(&timeout.reaction_id),
                        "action": action_summary(&timeout.action),
                        "delayMs": num_json(timeout.delay_ms),
                    }));
                }
                Value::Array(out)
            }
            "scrollBy" => {
                let root = js_string(&text_field(item.get("rootId"), ""));
                let path: Vec<JsString> = list_field(item.get("path"))
                    .iter()
                    .map(|value| js_string(&text_field(Some(value), "")))
                    .collect();
                let rest = play.scroll_by(
                    &root,
                    &path,
                    num_field(item.get("dx"), 0.0),
                    num_field(item.get("dy"), 0.0),
                )?;
                json!({
                    "rest": vector_json(rest),
                    "scroll": sorted_scroll_json(play.scroll()),
                })
            }
            "setScroll" => {
                let id = js_string(&text_field(item.get("id"), ""));
                let offset = vector(item.get("offset")).unwrap_or_default();
                play.set_scroll(id, offset);
                Value::Null
            }
            "forget" => {
                let ids: Vec<JsString> = list_field(item.get("nodeIds"))
                    .iter()
                    .map(|value| js_string(&text_field(Some(value), "")))
                    .collect();
                play.forget(&ids);
                Value::Null
            }
            "clear" => {
                play.clear();
                Value::Null
            }
            "views" => {
                let views: Vec<Value> = play
                    .views()
                    .keys()
                    .map(|id| Value::String(normalize.norm(id)))
                    .collect();
                json!({
                    "views": views,
                    "scroll": sorted_scroll_json(play.scroll()),
                })
            }
            "scroll" => sorted_scroll_json(play.scroll()),
            other => json!({ "error": format!("unknown playScenes action {other}") }),
        };
        results.push(value);
    }
    Ok(Value::Array(results))
}

fn plan_timeline_op(script: &Value) -> R<Value> {
    let graph = build_graph(&Value::Object(record_field(script.get("graph"))))?;
    let mut normalize = MintNormalizer::new(&graph);
    let options_map = record_field(script.get("options"));
    let clicks: Vec<TimelineClick> = list_field(options_map.get("clicks"))
        .iter()
        .map(|raw| {
            let click = record_field(Some(raw));
            TimelineClick {
                at_ms: num_field(click.get("atMs"), 0.0),
                node_id: js_string(&text_field(click.get("nodeId"), "")),
            }
        })
        .collect();
    let options = TimelineOptions {
        start_frame_id: js_string(&text_field(options_map.get("startFrameId"), "")),
        clicks,
        max_ms: num_field(options_map.get("maxMs"), 0.0),
        tail_ms: num_field(options_map.get("tailMs"), 0.0),
    };
    let timeline = match plan_timeline(&graph, &options) {
        Ok(timeline) => timeline,
        Err(error) => return Err(timeline_error_message(&error)),
    };
    let timeline_value = timeline_summary(&timeline, &mut normalize);
    let mut frames = Vec::new();
    for raw in list_field(script.get("framesAt")) {
        let at = raw.as_f64().unwrap_or(0.0);
        match frame_at(&timeline, at) {
            Ok(frame) => frames.push(frame_summary(&frame, &mut normalize)),
            Err(error) => return Err(timeline_error_message(&error)),
        }
    }
    Ok(json!({ "timeline": timeline_value, "frames": frames }))
}

fn frame_at_empty_op(script: &Value) -> R<Value> {
    let timeline = core_prototype::timeline::Timeline {
        segments: Vec::new(),
        duration_ms: 0.0,
        skipped_clicks: Vec::new(),
        loops: false,
        truncated: false,
        steps: Vec::new(),
        overlay_positions: IndexMap::new(),
    };
    match frame_at(&timeline, num_field(script.get("atMs"), 0.0)) {
        Ok(_) => Ok(Value::Null),
        Err(error) => Err(timeline_error_message(&error)),
    }
}

/// Runs one driver script and returns the answer as JSON text.
pub fn run_script(script: &str) -> String {
    let parsed: Value = match serde_json::from_str(script) {
        Ok(value) => value,
        Err(_) => return r#"{"error":"invalid script"}"#.to_owned(),
    };
    if !parsed.is_object() {
        return r#"{"error":"invalid script"}"#.to_owned();
    }
    match run_op(&parsed) {
        Ok(Some(value)) => ok(value).to_string(),
        // `JSON.stringify({ok: undefined})` is `{}`.
        Ok(None) => "{}".to_owned(),
        Err(error) => err(error).to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn starts_and_restarts_a_session() {
        let out = run_script(r#"{"op":"startSession","frameId":"a"}"#);
        assert_eq!(
            out,
            r#"{"ok":{"frameId":"a","startFrameId":"a","history":[],"overlays":[]}}"#
        );
    }

    #[test]
    fn refuses_an_unknown_op() {
        assert_eq!(
            run_script(r#"{"op":"nope"}"#),
            r#"{"error":"unknown op nope"}"#
        );
    }
}
