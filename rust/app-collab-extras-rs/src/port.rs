//! The Rust port of `rust/parity/app-collab-extras/driver.ts`: the same JSON script, executed on
//! `rust/shared/app-collab-extras`.

use std::cell::RefCell;
use std::rc::Rc;

use app_collab_extras::comments::format::{
    CommentEdit, CommentFormat, FormatKeyEvent, comment_format_for_key, comment_preview,
    continue_list, edit_to_json, format_comment,
};
use app_collab_extras::comments::region::{
    StrokeBox, live_stroke_box, region_canvas_bounds, region_stroke_box, simplify_stroke,
    stroke_mask_url, stroke_to_comment,
};
use app_collab_extras::design_memory::{
    DesignMemoryUiState, allow_design_memory_value, change_design_memory,
    create_design_memory_from_document, learn_design_memory, open_design_memory_dialog,
    show_design_example, toggle_design_examples,
};
use app_collab_extras::prototype::destinations::{
    inherited_reaction_count, scroll_destinations, variant_destinations,
};
use app_collab_extras::prototype::reactions::{
    action_choice, add_conditional_block, create_reaction, remove_conditional_block,
    set_action_choice, set_action_type, set_conditional_condition, set_conditional_target,
    set_delay, set_navigation, set_target, set_transition, set_transition_curve,
    set_transition_duration, set_transition_easing, set_transition_spring, set_trigger_type,
    set_variable_mode_target, set_variable_target, set_variable_value, trigger_has_delay,
    with_reaction, with_reaction_change, without_reaction,
};
use app_collab_extras::prototype::scroll::split_wheel;
use app_collab_extras::prototype::viewport::{
    Overflow, Rect, Stage, View, play_fit_area, reveal_pan,
};
use app_collab_extras::{Editor, from_js, json_stringify, number_to_string, to_js};
use scene_graph::scene::{Graph, IdGen};
use scene_graph::types::{
    JsString, LayoutMode, NodeField, NodePatch, OverflowDirection, PrototypeReaction,
    PrototypeTrigger, PrototypeTriggerType, ScrollBehavior, Slot,
};
use serde_json::{Map, Value, json};

fn invalid_script() -> String {
    json_stringify(&json!({"error": "invalid script"}))
}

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

fn point_field(value: Option<&Value>) -> (f64, f64) {
    let map = record_field(value);
    (num_field(map.get("x"), 0.0), num_field(map.get("y"), 0.0))
}

fn points_field(value: Option<&Value>) -> Vec<(f64, f64)> {
    list_field(value)
        .iter()
        .map(|item| point_field(Some(item)))
        .collect()
}

fn num_value(value: f64) -> Value {
    if value == 0.0 {
        return json!(0);
    }
    serde_json::Number::from_f64(value).map_or(Value::Null, Value::Number)
}

/// JS number formatting in template strings (`${n}`).
fn js_number_text(value: f64) -> String {
    number_to_string(value)
}

fn js_units(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

fn js_string(text: &str) -> JsString {
    JsString(js_units(text))
}

fn from_js_string(value: &JsString) -> String {
    String::from_utf16_lossy(&value.0)
}

// --- graph fixtures ---------------------------------------------------------------------------

fn build_graph(spec: &Value) -> Result<Graph, String> {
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
    let nodes = list_field(spec.get("nodes"));
    let mut accepted: Vec<(String, &Value)> = Vec::new();
    let mut ids: std::collections::HashSet<String> = std::collections::HashSet::new();
    for node in nodes {
        let id = text_field(node.get("id"), "");
        if id.is_empty() || ids.contains(&id) {
            continue;
        }
        let Some(parent) = resolve_parent(node.get("parent"), &pages, &ids) else {
            continue;
        };
        let raw_kind = text_field(node.get("type"), "FRAME");
        let kind = if matches!(
            raw_kind.as_str(),
            "BOOLEAN_OPERATION"
                | "CANVAS"
                | "COMPONENT"
                | "COMPONENT_SET"
                | "CONNECTOR"
                | "ELLIPSE"
                | "FRAME"
                | "GROUP"
                | "INSTANCE"
                | "LINE"
                | "POLYGON"
                | "RECTANGLE"
                | "ROUNDED_RECTANGLE"
                | "SCRIPT"
                | "SECTION"
                | "SHAPE_WITH_TEXT"
                | "SLICE"
                | "STAR"
                | "STICKY"
                | "TEXT"
                | "VECTOR"
        ) {
            raw_kind
        } else {
            "FRAME".to_owned()
        };
        let node_id = js_string(&id);
        graph
            .create_node_with_id(&node_id, &kind, parent.as_ref(), &NodePatch(Vec::new()))
            .map_err(|error| error.to_string())?;
        ids.insert(id.clone());
        accepted.push((id, node));
    }
    for (node_id_text, node) in accepted {
        let id = js_string(&node_id_text);
        let mut fields: Vec<NodeField> = Vec::new();
        if let Some(name) = node.get("name").and_then(Value::as_str) {
            fields.push(NodeField::Name(Slot::Value(js_string(name))));
        }
        if let Some(visible) = node.get("visible").and_then(Value::as_bool) {
            fields.push(NodeField::Visible(Slot::Value(visible)));
        }
        if let Some(clips) = node.get("clipsContent").and_then(Value::as_bool) {
            fields.push(NodeField::Clipscontent(Slot::Value(clips)));
        }
        if let Some(rotation) = node.get("rotation").and_then(Value::as_f64) {
            fields.push(NodeField::Rotation(Slot::Value(rotation)));
        }
        if let Some(name) = node.get("overflowDirection").and_then(Value::as_str)
            && let Some(overflow) = OverflowDirection::from_units(&js_units(name))
        {
            fields.push(NodeField::Overflowdirection(Slot::Value(overflow)));
        }
        if let Some(name) = node.get("layoutMode").and_then(Value::as_str)
            && let Some(mode) = LayoutMode::from_units(&js_units(name))
        {
            fields.push(NodeField::Layoutmode(Slot::Value(mode)));
        }
        if let Some(name) = node.get("scrollBehavior").and_then(Value::as_str)
            && let Some(behavior) = ScrollBehavior::from_units(&js_units(name))
        {
            fields.push(NodeField::Scrollbehavior(Slot::Value(behavior)));
        }
        if let Some(component) = node.get("componentId") {
            let id = component.as_str().map(js_string);
            fields.push(NodeField::Componentid(Slot::Value(id)));
        }
        if let Some(reactions) = node.get("prototypeReactions").and_then(Value::as_array) {
            let mut decoded: Vec<PrototypeReaction> = Vec::with_capacity(reactions.len());
            for reaction in reactions {
                let trigger = record_field(reaction.get("trigger"));
                let trigger_type = text_field(trigger.get("type"), "ON_CLICK");
                let trigger_type = PrototypeTriggerType::from_units(&js_units(&trigger_type))
                    .unwrap_or(PrototypeTriggerType::OnClick);
                decoded.push(PrototypeReaction {
                    actions: Vec::new(),
                    id: js_string(&text_field(reaction.get("id"), "")),
                    trigger: PrototypeTrigger {
                        delay: num_field(trigger.get("delay"), 0.0),
                        type_: trigger_type,
                    },
                });
            }
            fields.push(NodeField::Prototypereactions(Slot::Value(decoded)));
        }
        if !fields.is_empty() {
            graph
                .update_node(&id, NodePatch(fields))
                .map_err(|error| error.to_string())?;
        }
    }
    Ok(graph)
}

fn resolve_parent(
    parent: Option<&Value>,
    pages: &[JsString],
    ids: &std::collections::HashSet<String>,
) -> Option<Option<JsString>> {
    match parent {
        None | Some(Value::Null) => Some(None),
        Some(value) => {
            let name = value.as_str().unwrap_or("");
            if let Some(rest) = name.strip_prefix("$page") {
                let index = rest.parse::<usize>().unwrap_or(0);
                return pages.get(index).cloned().map(Some);
            }
            ids.contains(name).then(|| Some(js_string(name)))
        }
    }
}

// --- op groups --------------------------------------------------------------------------------

fn utf16_boundary(value: &str, index: f64) -> f64 {
    if !index.is_finite() {
        return index;
    }
    let at = index.trunc();
    let units: Vec<u16> = value.encode_utf16().collect();
    if at < 0.0 || at >= units.len() as f64 {
        return at;
    }
    let index = at as usize;
    let unit = units[index];
    if (0xDC00..=0xDFFF).contains(&unit)
        && index > 0
        && (0xD800..=0xDBFF).contains(&units[index - 1])
    {
        return at - 1.0;
    }
    at
}

fn format_edit(script: &Value) -> Result<CommentEdit, String> {
    let edit = record_field(script.get("edit"));
    let value = text_field(edit.get("value"), "");
    Ok(CommentEdit {
        start: utf16_boundary(&value, num_field(edit.get("start"), 0.0)),
        end: utf16_boundary(&value, num_field(edit.get("end"), 0.0)),
        value,
    })
}

fn reaction_field(script: &Value) -> Value {
    script.get("reaction").cloned().unwrap_or(Value::Null)
}

fn optional_string(script: &Value, key: &str) -> Option<String> {
    if script.get(key) == Some(&Value::Null) {
        None
    } else if script.get(key).is_none() {
        Some(String::new())
    } else {
        Some(text_field(script.get(key), ""))
    }
}

fn run_format_op(op: &str, script: &Value) -> Result<Option<Value>, String> {
    let result = match op {
        "commentFormatForKey" => {
            let code = text_field(script.get("code"), "");
            let event = FormatKeyEvent {
                code: &code,
                shift_key: bool_field(script.get("shiftKey"), false),
                alt_key: bool_field(script.get("altKey"), false),
                mod_key: bool_field(script.get("mod"), false),
            };
            let format = comment_format_for_key(&event);
            let mut map = Map::new();
            map.insert(
                "format".into(),
                format.map_or(Value::Null, |format| {
                    Value::String(
                        match format {
                            CommentFormat::Bold => "bold",
                            CommentFormat::Italic => "italic",
                            CommentFormat::Strikethrough => "strikethrough",
                            CommentFormat::Link => "link",
                            CommentFormat::Numbered => "numbered",
                            CommentFormat::Bulleted => "bulleted",
                        }
                        .to_owned(),
                    )
                }),
            );
            Value::Object(map)
        }
        "formatComment" => {
            let edit = format_edit(script)?;
            let format = text_field(script.get("format"), "");
            let format = CommentFormat::parse(&format).ok_or_else(|| {
                "Cannot read properties of undefined (reading 'length')".to_owned()
            })?;
            edit_to_json(&format_comment(&edit, format))
        }
        "continueList" => {
            let edit = format_edit(script)?;
            continue_list(&edit).map_or(Value::Null, |next| edit_to_json(&next))
        }
        "commentPreview" => Value::String(comment_preview(&text_field(script.get("text"), ""))),
        _ => return Ok(None),
    };
    Ok(Some(result))
}

fn run_region_op(op: &str, script: &Value) -> Result<Option<Value>, String> {
    let result = match op {
        "simplifyStroke" => {
            let max = num_field(script.get("maxPoints"), 128.0);
            let points = simplify_stroke(
                &points_field(script.get("points")),
                num_field(script.get("tolerance"), 0.0),
                max,
            );
            Value::Array(
                points
                    .iter()
                    .map(|(x, y)| {
                        let mut map = Map::new();
                        map.insert("x".into(), num_value(*x));
                        map.insert("y".into(), num_value(*y));
                        Value::Object(map)
                    })
                    .collect(),
            )
        }
        "strokeToComment" => {
            let stroke = stroke_to_comment(
                &points_field(script.get("points")),
                num_field(script.get("zoom"), 0.0),
            );
            match stroke {
                None => Value::Null,
                Some(stroke) => {
                    let mut at = Map::new();
                    at.insert("x".into(), num_value(stroke.at.0));
                    at.insert("y".into(), num_value(stroke.at.1));
                    let mut map = Map::new();
                    map.insert("at".into(), Value::Object(at));
                    map.insert("region".into(), stroke.region);
                    Value::Object(map)
                }
            }
        }
        "regionCanvasBounds" => {
            let region = typed_region(script.get("region"));
            let bounds = region_canvas_bounds(&region, point_field(script.get("origin")))
                .ok_or_else(|| "invalid region".to_owned())?;
            bounds.to_json()
        }
        "regionStrokeBox" => {
            let region = typed_region(script.get("region"));
            let box_ = region_stroke_box(
                &region,
                point_field(script.get("origin")),
                num_field(script.get("zoom"), 0.0),
            );
            box_.map_or(Value::Null, |box_| box_.to_json())
        }
        "liveStrokeBox" => {
            let box_ = live_stroke_box(
                &points_field(script.get("points")),
                num_field(script.get("zoom"), 0.0),
            );
            box_.map_or(Value::Null, |box_| box_.to_json())
        }
        "strokeMaskURL" => {
            let box_ = typed_box(script.get("box"));
            Value::String(stroke_mask_url(&box_))
        }
        _ => return Ok(None),
    };
    Ok(Some(result))
}

fn typed_region(value: Option<&Value>) -> Value {
    let region = record_field(value);
    let bounds = record_field(region.get("bounds"));
    let points: Vec<Value> = list_field(region.get("points"))
        .iter()
        .map(|point| {
            let pair = list_field(Some(point));
            let x = num_field(pair.first(), 0.0);
            let y = num_field(pair.get(1), 0.0);
            Value::Array(vec![num_value(x), num_value(y)])
        })
        .collect();
    let mut bounds_map = Map::new();
    bounds_map.insert("minX".into(), num_value(num_field(bounds.get("minX"), 0.0)));
    bounds_map.insert("minY".into(), num_value(num_field(bounds.get("minY"), 0.0)));
    bounds_map.insert("maxX".into(), num_value(num_field(bounds.get("maxX"), 0.0)));
    bounds_map.insert("maxY".into(), num_value(num_field(bounds.get("maxY"), 0.0)));
    let mut map = Map::new();
    map.insert("points".into(), Value::Array(points));
    map.insert(
        "width".into(),
        num_value(num_field(region.get("width"), 0.0)),
    );
    map.insert("bounds".into(), Value::Object(bounds_map));
    Value::Object(map)
}

fn typed_box(value: Option<&Value>) -> StrokeBox {
    let map = record_field(value);
    StrokeBox {
        left: num_field(map.get("left"), 0.0),
        top: num_field(map.get("top"), 0.0),
        width: num_field(map.get("width"), 0.0),
        height: num_field(map.get("height"), 0.0),
        d: text_field(map.get("d"), ""),
        stroke: num_field(map.get("stroke"), 0.0),
    }
}

fn rect_field(value: Option<&Value>) -> Rect {
    let map = record_field(value);
    Rect {
        x: num_field(map.get("x"), 0.0),
        y: num_field(map.get("y"), 0.0),
        width: num_field(map.get("width"), 0.0),
        height: num_field(map.get("height"), 0.0),
    }
}

fn rect_json(rect: &Rect) -> Value {
    let mut map = Map::new();
    map.insert("x".into(), num_value(rect.x));
    map.insert("y".into(), num_value(rect.y));
    map.insert("width".into(), num_value(rect.width));
    map.insert("height".into(), num_value(rect.height));
    Value::Object(map)
}

fn overflow_field(script: &Value) -> Result<Overflow, String> {
    let name = text_field(script.get("overflow"), "NONE");
    Ok(Overflow::parse(&name).unwrap_or(Overflow::None))
}

fn run_viewport_op(op: &str, script: &Value) -> Result<Option<Value>, String> {
    let result = match op {
        "playFitArea" => {
            let frame = rect_field(script.get("frame"));
            let stage = record_field(script.get("stage"));
            let stage = Stage {
                width: num_field(stage.get("width"), 0.0),
                height: num_field(stage.get("height"), 0.0),
            };
            rect_json(&play_fit_area(frame, overflow_field(script)?, stage))
        }
        "revealPan" => {
            let frame = rect_field(script.get("frame"));
            let view = record_field(script.get("view"));
            let view = View {
                pan_x: num_field(view.get("panX"), 0.0),
                pan_y: num_field(view.get("panY"), 0.0),
                zoom: num_field(view.get("zoom"), 0.0),
            };
            let stage = record_field(script.get("stage"));
            let stage = Stage {
                width: num_field(stage.get("width"), 0.0),
                height: num_field(stage.get("height"), 0.0),
            };
            let (dx, dy) = reveal_pan(
                frame,
                point_field(script.get("reveal")),
                overflow_field(script)?,
                view,
                stage,
            );
            let mut map = Map::new();
            map.insert("dx".into(), num_value(dx));
            map.insert("dy".into(), num_value(dy));
            Value::Object(map)
        }
        "splitWheel" => {
            let rest = record_field(script.get("rest"));
            let fixed = (num_field(rest.get("x"), 0.0), num_field(rest.get("y"), 0.0));
            let path: Vec<String> = list_field(script.get("path"))
                .iter()
                .map(|item| text_field(Some(item), ""))
                .collect();
            let mut scroll_by = |_path: &[String], _dx: f64, _dy: f64| fixed;
            let (scrolled, pan) = split_wheel(
                &mut scroll_by,
                &path,
                num_field(script.get("dx"), 0.0),
                num_field(script.get("dy"), 0.0),
                num_field(script.get("zoom"), 0.0),
            );
            let mut pan_map = Map::new();
            pan_map.insert("x".into(), num_value(pan.0));
            pan_map.insert("y".into(), num_value(pan.1));
            let mut map = Map::new();
            map.insert("scrolled".into(), Value::Bool(scrolled));
            map.insert("pan".into(), Value::Object(pan_map));
            Value::Object(map)
        }
        _ => return Ok(None),
    };
    Ok(Some(result))
}

fn run_reaction_op(op: &str, script: &Value) -> Result<Option<Value>, String> {
    let result = match op {
        "createReaction" => {
            let session = num_field(script.get("session"), 1.0);
            create_reaction(&format!("{}:1", js_number_text(session)))
        }
        "withReaction" => Value::Array(with_reaction(
            list_field(script.get("reactions")),
            record_field(script.get("reaction")).into(),
        )),
        "withoutReaction" => Value::Array(without_reaction(
            list_field(script.get("reactions")),
            &text_field(script.get("id"), ""),
        )),
        "withReactionChange" => {
            let delta = num_field(script.get("delta"), 1.0);
            let id = text_field(script.get("id"), "");
            let mut change = |reaction: &Value| -> Result<Value, String> {
                let mut object = reaction.as_object().cloned().unwrap_or_default();
                let mut trigger = object
                    .get("trigger")
                    .and_then(Value::as_object)
                    .cloned()
                    .unwrap_or_default();
                let delay = trigger
                    .get("delay")
                    .and_then(Value::as_f64)
                    .unwrap_or(f64::NAN)
                    + delta;
                trigger.insert("delay".into(), num_value(delay));
                object.insert("trigger".into(), Value::Object(trigger));
                Ok(Value::Object(object))
            };
            Value::Array(with_reaction_change(
                list_field(script.get("reactions")),
                &id,
                &mut change,
            )?)
        }
        "triggerHasDelay" => Value::Bool(trigger_has_delay(&text_field(script.get("type"), ""))),
        "setTriggerType" => {
            set_trigger_type(&reaction_field(script), &text_field(script.get("type"), ""))?
        }
        "setDelay" => set_delay(&reaction_field(script), num_field(script.get("delay"), 0.0))?,
        "setActionType" => {
            set_action_type(&reaction_field(script), &text_field(script.get("type"), ""))?
        }
        "setVariableTarget" => {
            let target = optional_string(script, "variableId");
            set_variable_target(&reaction_field(script), target.as_deref())?
        }
        "setVariableValue" => set_variable_value(
            &reaction_field(script),
            &record_field(script.get("value")).into(),
        )?,
        "setVariableModeTarget" => {
            let collection = optional_string(script, "collectionId");
            let mode = optional_string(script, "modeId");
            set_variable_mode_target(
                &reaction_field(script),
                collection.as_deref(),
                mode.as_deref(),
            )?
        }
        "setConditionalCondition" => {
            let condition = script.get("condition").map(|value| {
                if value.is_object() {
                    value.clone()
                } else {
                    Value::Object(Map::new())
                }
            });
            set_conditional_condition(
                &reaction_field(script),
                num_field(script.get("index"), 0.0),
                condition.as_ref(),
            )?
        }
        "setConditionalTarget" => {
            let target = optional_string(script, "nodeId");
            set_conditional_target(
                &reaction_field(script),
                num_field(script.get("index"), 0.0),
                target.as_deref(),
            )?
        }
        "addConditionalBlock" => add_conditional_block(&reaction_field(script))?,
        "removeConditionalBlock" => {
            remove_conditional_block(&reaction_field(script), num_field(script.get("index"), 0.0))?
        }
        "setNavigation" => set_navigation(
            &reaction_field(script),
            &text_field(script.get("navigation"), ""),
        )?,
        "setTarget" => {
            let target = optional_string(script, "nodeId");
            set_target(&reaction_field(script), target.as_deref())?
        }
        "setTransition" => {
            set_transition(&reaction_field(script), &text_field(script.get("type"), ""))?
        }
        "setTransitionEasing" => set_transition_easing(
            &reaction_field(script),
            &text_field(script.get("easing"), ""),
        )?,
        "setTransitionCurve" => set_transition_curve(
            &reaction_field(script),
            &text_field(script.get("field"), ""),
            num_field(script.get("value"), 0.0),
        )?,
        "setTransitionSpring" => set_transition_spring(
            &reaction_field(script),
            &text_field(script.get("field"), ""),
            num_field(script.get("value"), 0.0),
        )?,
        "setTransitionDuration" => set_transition_duration(
            &reaction_field(script),
            num_field(script.get("duration"), 0.0),
        )?,
        "actionChoice" => {
            action_choice(&reaction_field(script))?.map_or(Value::Null, Value::String)
        }
        "setActionChoice" => {
            let choice = text_field(script.get("choice"), "");
            set_action_choice(&reaction_field(script), &choice)?
        }
        _ => return Ok(None),
    };
    Ok(Some(result))
}

fn run_destination_op(op: &str, script: &Value) -> Result<Option<Value>, String> {
    let result = match op {
        "variantDestinations" | "inheritedReactionCount" | "scrollDestinations" => {
            let graph = build_graph(script.get("graph").unwrap_or(&Value::Null))?;
            let node_id = js_string(&text_field(script.get("nodeId"), ""));
            match op {
                "variantDestinations" => Value::Array(
                    variant_destinations(&graph, &node_id)
                        .iter()
                        .map(|option| option.to_json())
                        .collect(),
                ),
                "inheritedReactionCount" => {
                    Value::Number((inherited_reaction_count(&graph, &node_id) as u64).into())
                }
                _ => Value::Array(
                    scroll_destinations(&graph, &node_id)
                        .iter()
                        .map(|option| option.to_json())
                        .collect(),
                ),
            }
        }
        _ => return Ok(None),
    };
    Ok(Some(result))
}

struct DesignFixture {
    graph: Graph,
    editor: Editor,
    state: DesignMemoryUiState,
    current_page: String,
}

fn design_fixture(script: &Value) -> Result<DesignFixture, String> {
    let mut graph = build_graph(script.get("graph").unwrap_or(&Value::Null))?;
    if let Some(memory) = script.get("memory") {
        graph
            .write_design_memory(Some(&to_js(memory)))
            .map_err(|error| error.to_string())?;
    }
    let pages = graph.get_pages(false);
    let default_page = pages.first().map(from_js_string).unwrap_or_default();
    let current_page = script
        .get("currentPageId")
        .and_then(Value::as_str)
        .map(str::to_owned)
        .unwrap_or(default_page);
    let state = DesignMemoryUiState {
        open: bool_field(script.get("open"), false),
        learn_from: script
            .get("learnFrom")
            .and_then(Value::as_array)
            .map(|items| {
                items
                    .iter()
                    .map(|item| text_field(Some(item), ""))
                    .collect()
            }),
    };
    let mut editor = Editor::new(&graph).map_err(|error| error.to_string())?;
    editor.state.current_page_id = js_string(&current_page);
    Ok(DesignFixture {
        graph,
        editor,
        state,
        current_page,
    })
}

fn memory_of(graph: &Graph) -> Value {
    Editor::design_memory(graph).map_or(Value::Null, |memory| from_js(&memory))
}

fn design_output(
    fixture: &DesignFixture,
    selected: &[String],
    revealed: &[String],
    switched: &[String],
    applied: bool,
) -> Value {
    let mut map = Map::new();
    map.insert("open".into(), Value::Bool(fixture.state.open));
    map.insert(
        "learnFrom".into(),
        fixture
            .state
            .learn_from
            .as_ref()
            .map_or(Value::Null, |ids| {
                Value::Array(ids.iter().cloned().map(Value::String).collect())
            }),
    );
    map.insert(
        "currentPageId".into(),
        Value::String(fixture.current_page.clone()),
    );
    map.insert(
        "selected".into(),
        Value::Array(selected.iter().cloned().map(Value::String).collect()),
    );
    map.insert(
        "revealed".into(),
        Value::Array(revealed.iter().cloned().map(Value::String).collect()),
    );
    map.insert(
        "switched".into(),
        Value::Array(switched.iter().cloned().map(Value::String).collect()),
    );
    map.insert("applied".into(), Value::Bool(applied));
    map.insert("memory".into(), memory_of(&fixture.graph));
    Value::Object(map)
}

fn run_design_op(op: &str, script: &Value) -> Result<Option<Value>, String> {
    let empty: [String; 0] = [];
    let result = match op {
        "openDesignMemoryDialog" => {
            let mut fixture = design_fixture(script)?;
            open_design_memory_dialog(&mut fixture.state);
            design_output(&fixture, &empty, &empty, &empty, false)
        }
        "learnDesignMemory" => {
            let mut fixture = design_fixture(script)?;
            let ids: Vec<String> = list_field(script.get("nodeIds"))
                .iter()
                .map(|item| text_field(Some(item), ""))
                .collect();
            learn_design_memory(&mut fixture.state, &ids);
            design_output(&fixture, &empty, &empty, &empty, false)
        }
        "createDesignMemoryFromDocument" => {
            let mut fixture = design_fixture(script)?;
            create_design_memory_from_document(&mut fixture.state, &fixture.graph);
            design_output(&fixture, &empty, &empty, &empty, false)
        }
        "changeDesignMemory" => {
            let mut fixture = design_fixture(script)?;
            let mode = text_field(script.get("mode"), "clearDecisions");
            let label = script
                .get("label")
                .and_then(Value::as_str)
                .unwrap_or("Test change")
                .to_owned();
            let applied = change_design_memory(
                &mut fixture.editor,
                &mut fixture.graph,
                |memory| {
                    if mode == "same" {
                        None
                    } else {
                        let mut next = memory.as_object().cloned().unwrap_or_default();
                        next.insert("decisions".into(), Value::Array(Vec::new()));
                        Some(Value::Object(next))
                    }
                },
                Some(label),
            )?;
            design_output(&fixture, &empty, &empty, &empty, applied)
        }
        "allowDesignMemoryValue" => {
            let mut fixture = design_fixture(script)?;
            let group = text_field(script.get("group"), "");
            let value = script.get("value").cloned().unwrap_or(Value::Null);
            let applied =
                allow_design_memory_value(&mut fixture.editor, &mut fixture.graph, &group, &value)?;
            design_output(&fixture, &empty, &empty, &empty, applied)
        }
        "toggleDesignExamples" => {
            let mut fixture = design_fixture(script)?;
            let ids: Vec<String> = list_field(script.get("nodeIds"))
                .iter()
                .map(|item| text_field(Some(item), ""))
                .collect();
            let applied = toggle_design_examples(&mut fixture.editor, &mut fixture.graph, &ids)?;
            design_output(&fixture, &empty, &empty, &empty, applied)
        }
        "showDesignExample" => {
            let mut fixture = design_fixture(script)?;
            let node_id = text_field(script.get("nodeId"), "");
            let outcome = show_design_example(
                &mut fixture.editor,
                &mut fixture.graph,
                &mut fixture.state,
                &node_id,
            )?;
            match outcome {
                None => design_output(&fixture, &empty, &empty, &empty, false),
                Some(outcome) => {
                    let switched = if outcome.page_switched {
                        vec![outcome.page_id.clone()]
                    } else {
                        Vec::new()
                    };
                    if outcome.page_switched {
                        fixture.current_page = outcome.page_id.clone();
                    }
                    design_output(
                        &fixture,
                        &outcome.selected,
                        &outcome.revealed,
                        &switched,
                        false,
                    )
                }
            }
        }
        _ => return Ok(None),
    };
    Ok(Some(result))
}

async fn run_script(script: &Map<String, Value>) -> Result<Value, String> {
    let value = Value::Object(script.clone());
    let op = text_field(script.get("op"), "");
    if let Some(result) = run_format_op(&op, &value)? {
        return Ok(result);
    }
    if let Some(result) = run_region_op(&op, &value)? {
        return Ok(result);
    }
    if let Some(result) = run_viewport_op(&op, &value)? {
        return Ok(result);
    }
    if let Some(result) = run_reaction_op(&op, &value)? {
        return Ok(result);
    }
    if let Some(result) = run_destination_op(&op, &value)? {
        return Ok(result);
    }
    if let Some(result) = run_design_op(&op, &value)? {
        return Ok(result);
    }
    Ok(json!({"error": "unknown op"}))
}

pub async fn run_app_collab_extras_script(script: String) -> Result<String, String> {
    let parsed: Value = match serde_json::from_str(&script) {
        Ok(value) => value,
        Err(_) => return Ok(invalid_script()),
    };
    let Value::Object(map) = parsed else {
        return Ok(invalid_script());
    };
    match run_script(&map).await {
        Ok(value) => Ok(json_stringify(&value)),
        Err(error) => Ok(json_stringify(&json!({ "error": error }))),
    }
}
