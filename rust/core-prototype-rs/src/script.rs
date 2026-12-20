//! The Rust side of `rust/parity/core-prototype/driver.ts`: one JSON script of ops over
//! `core-prototype`, each answered as `{"ok": ...}` or `{"error": "..."}` like the TS driver.

use std::collections::HashMap;

use core_prototype::ops::{Evaluation, dissolve_easing, evaluate, same_reaction};
use core_prototype::play::animation_for_of;
use core_prototype::play::{
    ComponentLayerResolver, POINTER_TRIGGERS, PlaySession, Vector, clamp_scroll, component_layer,
    effective_reactions, frames_on_page, has_pointer_triggers, lifted_child_ids, play_hit_test,
    pointer_path, pointer_reactions, reactions_with_inherited, scroll_along, scroll_into_view,
    scroll_range, scroll_shift_x, scroll_shift_y, scrolls_in_play, start_frame, step, top_frame_of,
    transition_ms_of, without_inherited_copies,
};
use core_prototype::port::proto::{self, easing_at, easing_css, primary_action};
use core_prototype::port::rt::{self, R, V};
use scene_graph::scene::{Graph, IdGen};
use scene_graph::types::{
    JsString, NodePatch, PrototypeNavigationType, PrototypeReaction, PrototypeTriggerType,
    SceneNode, Slot,
};
use serde_json::{Map, Value, json};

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
    for (id, node) in accepted {
        let node_id = js_string(&id);
        let mut fields = Vec::new();
        if let Some(name) = node.get("name").and_then(Value::as_str) {
            fields.push(scene_graph::types::NodeField::Name(Slot::Value(js_string(
                name,
            ))));
        }
        if let Some(visible) = node.get("visible").and_then(Value::as_bool) {
            fields.push(scene_graph::types::NodeField::Visible(Slot::Value(visible)));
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
                decoded.push(PrototypeReaction {
                    actions: Vec::new(),
                    id: js_string(&text_field(reaction.get("id"), "")),
                    trigger: scene_graph::types::PrototypeTrigger {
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
                    NodePatch(vec![scene_graph::types::NodeField::Prototypereactions(
                        Slot::Value(decoded),
                    )]),
                )
                .map_err(|error| error.to_string())?;
        }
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
