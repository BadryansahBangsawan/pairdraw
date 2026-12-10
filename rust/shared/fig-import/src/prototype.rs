//! The import side of `packages/fig/src/node-change/prototype.ts`: reactions, scroll behavior and
//! overflow of a `.fig` record.

use std::collections::HashMap;

use serde_json::{Map, Value, json};

use crate::js;
use crate::rec::{self, Res, get, gn, n, num};

/// Where the frame a reaction opens as an overlay sits, by the destination record's node id.
pub type Placements = HashMap<String, String>;

const SUPPORTED_EXPRESSION_FUNCTIONS: [&str; 21] = [
    "ADDITION",
    "SUBTRACTION",
    "RESOLVE_VARIANT",
    "MULTIPLY",
    "DIVIDE",
    "EQUALS",
    "NOT_EQUAL",
    "LESS_THAN",
    "LESS_THAN_OR_EQUAL",
    "GREATER_THAN",
    "GREATER_THAN_OR_EQUAL",
    "AND",
    "OR",
    "NOT",
    "STRINGIFY",
    "TERNARY",
    "VAR_MODE_LOOKUP",
    "NEGATE",
    "IS_TRUTHY",
    "KEYFRAME",
    "COMPOSE_COLOR",
];

const MODELED_TRIGGERS: [&str; 6] = [
    "ON_CLICK",
    "ON_HOVER",
    "ON_PRESS",
    "MOUSE_ENTER",
    "MOUSE_LEAVE",
    "AFTER_TIMEOUT",
];
const DELAYED_TRIGGERS: [&str; 3] = ["AFTER_TIMEOUT", "MOUSE_ENTER", "MOUSE_LEAVE"];

const OVERLAY_POSITIONS: [&str; 7] = [
    "CENTER",
    "TOP_LEFT",
    "TOP_CENTER",
    "TOP_RIGHT",
    "BOTTOM_LEFT",
    "BOTTOM_CENTER",
    "BOTTOM_RIGHT",
];

fn navigation_from_figma(name: &str) -> Option<&'static str> {
    match name {
        "NAVIGATE" => Some("NAVIGATE"),
        "OVERLAY" => Some("OVERLAY"),
        "SWAP_STATE" => Some("CHANGE_TO"),
        "SCROLL_TO" => Some("SCROLL_TO"),
        _ => None,
    }
}

fn easing_from_figma(name: &str) -> Option<&'static str> {
    Some(match name {
        "LINEAR" => "LINEAR",
        "IN_CUBIC" => "EASE_IN",
        "OUT_CUBIC" => "EASE_OUT",
        "INOUT_CUBIC" => "EASE_IN_AND_OUT",
        "IN_BACK_CUBIC" => "EASE_IN_BACK",
        "OUT_BACK_CUBIC" => "EASE_OUT_BACK",
        "INOUT_BACK_CUBIC" => "EASE_IN_AND_OUT_BACK",
        "CUSTOM_CUBIC" => "CUSTOM_CUBIC_BEZIER",
        "SPRING" | "GENTLE_SPRING" => "GENTLE",
        "CUSTOM_SPRING" => "CUSTOM_SPRING",
        "SPRING_PRESET_ONE" => "QUICK",
        "SPRING_PRESET_TWO" => "BOUNCY",
        "SPRING_PRESET_THREE" => "SLOW",
        _ => return None,
    })
}

// ---- valibot schemas (`interactionsSchema`) ----------------------------------------------

/// `v.number()`: a number that is not NaN.
fn is_number(v: &Value) -> bool {
    num(v).is_some_and(|x| !x.is_nan())
}

fn optional(v: Option<&Value>, check: impl Fn(&Value) -> bool) -> bool {
    v.is_none_or(check)
}

fn is_guid(v: &Value) -> bool {
    v.is_object()
        && get(v, "sessionID").is_some_and(is_number)
        && get(v, "localID").is_some_and(is_number)
}

fn is_vector(v: &Value) -> bool {
    v.is_object() && get(v, "x").is_some_and(is_number) && get(v, "y").is_some_and(is_number)
}

fn is_array_of(v: &Value, check: impl Fn(&Value) -> bool) -> bool {
    v.as_array().is_some_and(|items| items.iter().all(check))
}

fn is_action(a: &Value) -> bool {
    a.is_object()
        && optional(get(a, "transitionNodeID"), is_guid)
        && optional(get(a, "transitionType"), Value::is_string)
        && optional(get(a, "transitionDuration"), is_number)
        && optional(get(a, "easingType"), Value::is_string)
        && optional(get(a, "connectionType"), Value::is_string)
        && optional(get(a, "navigationType"), Value::is_string)
        && optional(get(a, "overlayRelativePosition"), is_vector)
        && optional(get(a, "easingFunction"), |v| is_array_of(v, is_number))
        && optional(get(a, "targetVariableID"), is_guid)
        && optional(get(a, "conditions"), Value::is_array)
        && optional(get(a, "conditionalActions"), Value::is_array)
        && optional(get(a, "targetVariableModeID"), is_guid)
        && optional(get(a, "targetVariableSetKey"), Value::is_string)
}

fn is_event(e: &Value) -> bool {
    e.is_object()
        && optional(get(e, "interactionType"), Value::is_string)
        && optional(get(e, "interactionMaintained"), Value::is_boolean)
        && optional(get(e, "interactionDuration"), is_number)
        && optional(get(e, "transitionTimeout"), is_number)
}

fn is_interaction(i: &Value) -> bool {
    i.is_object()
        && optional(get(i, "id"), is_guid)
        && optional(get(i, "event"), is_event)
        && optional(get(i, "actions"), |v| is_array_of(v, is_action))
        && optional(get(i, "isDeleted"), Value::is_boolean)
        && optional(get(i, "stateManagementVersion"), is_number)
}

// ---- variable values ----------------------------------------------------------------------

fn guid_string(guid: &Value) -> Res<String> {
    fig_paint::guid_to_string(guid)
}

/// `aliasGuidToString(alias)`.
fn alias_guid_to_string(alias: Option<&Value>) -> Res<Option<String>> {
    let Some(alias) = alias.filter(|a| rec::truthy(a) && a.is_object()) else {
        return Ok(None);
    };
    let guid = gn(alias, "guid").unwrap_or(alias);
    if guid.is_object() && get(guid, "sessionID").is_some() {
        return guid_string(guid).map(Some);
    }
    Ok(None)
}

/// `anyValueFromFigma(raw)`.
fn any_value_from_figma(raw: Option<&Value>) -> Res<Option<Value>> {
    let Some(value) = raw.filter(|r| rec::truthy(r) && r.is_object()) else {
        return Ok(None);
    };
    if let Some(b) = get(value, "boolValue").filter(|b| b.is_boolean()) {
        return Ok(Some(json!({ "kind": "boolean", "value": b })));
    }
    if let Some(x) = get(value, "floatValue").filter(|x| num(x).is_some()) {
        return Ok(Some(json!({ "kind": "number", "value": x })));
    }
    if let Some(s) = get(value, "textValue").filter(|s| s.is_string()) {
        return Ok(Some(json!({ "kind": "string", "value": s })));
    }
    if let Some(c) = get(value, "colorValue").filter(|c| rec::truthy(c)) {
        return Ok(Some(json!({ "kind": "color", "value": c })));
    }
    if let Some(id) = alias_guid_to_string(get(value, "alias"))? {
        return Ok(Some(json!({ "kind": "alias", "variableId": id })));
    }
    let expression = gn(value, "expressionValue");
    if let Some(expression) = expression
        && let Some(function) = get(expression, "expressionFunction").filter(|f| rec::truthy(f))
    {
        let Some(name) = function
            .as_str()
            .filter(|f| SUPPORTED_EXPRESSION_FUNCTIONS.contains(f))
        else {
            return Ok(None);
        };
        let mut args = Vec::new();
        match gn(expression, "expressionArguments") {
            None => {}
            Some(Value::Array(items)) => {
                for arg in items {
                    match data_value_from_figma(Some(arg))? {
                        Some(parsed) => args.push(parsed),
                        None => return Ok(None),
                    }
                }
            }
            Some(Value::String(chars)) => {
                if !chars.is_empty() {
                    return Ok(None);
                }
            }
            Some(_) => {
                return Err("TypeError: expression.expressionArguments is not iterable".to_owned());
            }
        }
        return Ok(Some(
            json!({ "kind": "expression", "fn": name, "args": args }),
        ));
    }
    Ok(None)
}

/// `dataValueFromFigma(raw)`.
fn data_value_from_figma(raw: Option<&Value>) -> Res<Option<Value>> {
    let Some(raw) = raw.filter(|r| rec::truthy(r) && r.is_object()) else {
        return Ok(None);
    };
    any_value_from_figma(get(raw, "value"))
}

fn variable_set_id_to_string(raw: Option<&Value>) -> Res<Option<String>> {
    let guid = raw
        .filter(|r| rec::truthy(r) && r.is_object())
        .and_then(|r| get(r, "guid"));
    match guid.filter(|g| rec::truthy(g)) {
        Some(g) => guid_string(g).map(Some),
        None => Ok(None),
    }
}

// ---- actions ------------------------------------------------------------------------------

fn transition_of(action: &Value) -> Value {
    let kind = match get(action, "transitionType").and_then(Value::as_str) {
        Some("SMART_ANIMATE") => "SMART_ANIMATE",
        Some("DISSOLVE" | "SCROLL_ANIMATE") => "DISSOLVE",
        _ => "INSTANT",
    };
    let mut transition = Map::new();
    transition.insert("type".into(), json!(kind));
    transition.insert(
        "duration".into(),
        gn(action, "transitionDuration")
            .cloned()
            .unwrap_or(json!(0)),
    );
    let Some(easing) = get(action, "easingType")
        .and_then(Value::as_str)
        .and_then(easing_from_figma)
    else {
        return Value::Object(transition);
    };
    let values = get(action, "easingFunction").and_then(Value::as_array);
    transition.insert("easing".into(), json!(easing));
    let value_at = |i: usize, fallback: f64| {
        values
            .and_then(|v| v.get(i))
            .filter(|x| !x.is_null() && !js::is_undefined(x))
            .cloned()
            .unwrap_or_else(|| n(fallback))
    };
    match (easing, values) {
        ("CUSTOM_CUBIC_BEZIER", Some(v)) if v.len() >= 4 => {
            transition.insert(
                "easingCurve".into(),
                json!({ "x1": value_at(0, 0.0), "y1": value_at(1, 0.0), "x2": value_at(2, 1.0), "y2": value_at(3, 1.0) }),
            );
        }
        ("CUSTOM_SPRING", Some(v)) if v.len() >= 3 => {
            transition.insert(
                "easingSpring".into(),
                json!({
                    "mass": value_at(0, 1.0), "stiffness": value_at(1, 100.0),
                    "damping": value_at(2, 15.0), "initialVelocity": value_at(3, 0.0),
                }),
            );
        }
        _ => {}
    }
    Value::Object(transition)
}

/// The variable-writing actions.
fn variable_action(connection: &str, action: &Value) -> Res<Option<Value>> {
    if connection == "SET_VARIABLE" {
        let Some(value) = any_value_from_figma(get(action, "targetVariableValue"))? else {
            return Ok(None);
        };
        let variable_id = match get(action, "targetVariableID").filter(|g| rec::truthy(g)) {
            Some(g) => json!(guid_string(g)?),
            None if value["kind"] == "alias" => value["variableId"].clone(),
            None => Value::Null,
        };
        return Ok(Some(
            json!({ "type": "SET_VARIABLE", "variableId": variable_id, "value": value }),
        ));
    }
    if connection == "SET_VARIABLE_MODE" {
        let collection = variable_set_id_to_string(get(action, "targetVariableSetID"))?;
        let mode = match get(action, "targetVariableModeID").filter(|g| rec::truthy(g)) {
            Some(g) => json!(guid_string(g)?),
            None => Value::Null,
        };
        return Ok(Some(
            json!({ "type": "SET_VARIABLE_MODE", "collectionId": collection, "modeId": mode }),
        ));
    }
    let mut blocks = Vec::new();
    for raw in rec::list(gn(action, "conditionalActions")) {
        if raw.is_null() || js::is_undefined(raw) {
            let which = if raw.is_null() { "null" } else { "undefined" };
            return Err(format!(
                "TypeError: Cannot read properties of {which} (reading 'condition')"
            ));
        }
        let condition_raw = get(raw, "condition");
        let condition = match condition_raw {
            None => None,
            Some(c) => data_value_from_figma(Some(c))?,
        };
        if condition_raw.is_some() && condition.is_none() {
            return Ok(None);
        }
        let mut block_actions = Vec::new();
        match gn(raw, "actions") {
            None => {}
            Some(Value::Array(nested)) => {
                for nested in nested {
                    if nested.is_null() || js::is_undefined(nested) {
                        let which = if nested.is_null() {
                            "null"
                        } else {
                            "undefined"
                        };
                        return Err(format!(
                            "TypeError: Cannot read properties of {which} (reading 'connectionType')"
                        ));
                    }
                    match action_from_figma(nested, None)? {
                        Some(parsed) => block_actions.push(parsed),
                        None => return Ok(None),
                    }
                }
            }
            // A string iterates its characters, none of which has a field to read.
            Some(Value::String(chars)) => {
                for _ in chars.chars() {
                    match action_from_figma(&json!({}), None)? {
                        Some(parsed) => block_actions.push(parsed),
                        None => return Ok(None),
                    }
                }
            }
            Some(_) => return Err("TypeError: block.actions is not iterable".to_owned()),
        }
        let mut block = Map::new();
        if let Some(c) = condition {
            block.insert("condition".into(), c);
        }
        block.insert("actions".into(), Value::Array(block_actions));
        blocks.push(Value::Object(block));
    }
    Ok(Some(json!({ "type": "CONDITIONAL", "blocks": blocks })))
}

/// `actionFromFigma(action, placementOf)`.
fn action_from_figma(action: &Value, placements: Option<&Placements>) -> Res<Option<Value>> {
    let connection = gn(action, "connectionType")
        .and_then(Value::as_str)
        .unwrap_or("INTERNAL_NODE");
    match connection {
        "BACK" => return Ok(Some(json!({ "type": "BACK" }))),
        "CLOSE" => return Ok(Some(json!({ "type": "CLOSE" }))),
        "SET_VARIABLE" | "SET_VARIABLE_MODE" | "CONDITIONAL" => {
            return variable_action(connection, action);
        }
        "INTERNAL_NODE" => {}
        _ => return Ok(None),
    }
    let navigation = get(action, "navigationType").and_then(Value::as_str);
    if let Some(name) = navigation.filter(|n| !n.is_empty())
        && navigation_from_figma(name).is_none()
    {
        return Ok(None);
    }
    let node_id = match get(action, "transitionNodeID").filter(|g| rec::truthy(g)) {
        Some(g) => Some(guid_string(g)?),
        None => None,
    };
    let placement = node_id
        .as_ref()
        .and_then(|id| placements.and_then(|p| p.get(id)));
    Ok(Some(json!({
        "type": "NODE",
        "nodeId": node_id,
        "navigation": navigation.and_then(navigation_from_figma).unwrap_or("NAVIGATE"),
        "transition": transition_of(action),
        "overlayPosition": placement.map_or("CENTER", String::as_str),
    })))
}

fn is_modeled_interaction(interaction: &Value) -> Res<bool> {
    if get(interaction, "isDeleted") == Some(&Value::Bool(true)) {
        return Ok(false);
    }
    let trigger =
        rec::chain(Some(interaction), &["event", "interactionType"]).and_then(Value::as_str);
    if !trigger.is_some_and(|t| MODELED_TRIGGERS.contains(&t)) {
        return Ok(false);
    }
    let actions = rec::list(gn(interaction, "actions"));
    if actions.is_empty() {
        return Ok(false);
    }
    for action in actions {
        if action_from_figma(action, None)?.is_none() {
            return Ok(false);
        }
    }
    Ok(true)
}

fn reaction_from_figma(interaction: &Value, placements: Option<&Placements>) -> Res<Option<Value>> {
    if !is_modeled_interaction(interaction)? {
        return Ok(None);
    }
    let Some(id) = get(interaction, "id").filter(|g| rec::truthy(g)) else {
        return Ok(None);
    };
    let id = guid_string(id)?;
    let event = gn(interaction, "event");
    let kind = event
        .and_then(|e| get(e, "interactionType"))
        .and_then(Value::as_str)
        .filter(|t| MODELED_TRIGGERS.contains(t))
        .unwrap_or("ON_CLICK");
    let delay = if DELAYED_TRIGGERS.contains(&kind) {
        event
            .and_then(|e| gn(e, "transitionTimeout"))
            .cloned()
            .unwrap_or(json!(0))
    } else {
        json!(0)
    };
    let mut actions = Vec::new();
    for action in rec::list(gn(interaction, "actions")) {
        match action_from_figma(action, placements)? {
            Some(parsed) => actions.push(parsed),
            None => return Ok(None),
        }
    }
    Ok(Some(
        json!({ "id": id, "trigger": { "type": kind, "delay": delay }, "actions": actions }),
    ))
}

/// `extractPrototypeReactions(nc, placementOf)`.
pub fn extract_prototype_reactions(nc: &Value, placements: Option<&Placements>) -> Res<Vec<Value>> {
    let Some(Value::Array(interactions)) = get(nc, "prototypeInteractions") else {
        return Ok(Vec::new());
    };
    if !interactions.iter().all(is_interaction) {
        return Ok(Vec::new());
    }
    let mut out = Vec::new();
    for interaction in interactions {
        if let Some(reaction) = reaction_from_figma(interaction, placements)? {
            out.push(reaction);
        }
    }
    Ok(out)
}

/// `overflowFromFigma(scrollDirection)`.
pub fn overflow_from_figma(value: Option<&Value>) -> &'static str {
    match value.and_then(Value::as_str) {
        Some("HORIZONTAL") => "HORIZONTAL",
        Some("VERTICAL") => "VERTICAL",
        Some("BOTH") => "BOTH",
        _ => "NONE",
    }
}

/// `scrollBehaviorFromFigma(value)`.
pub fn scroll_behavior_from_figma(value: Option<&Value>) -> &'static str {
    match value.and_then(Value::as_str) {
        Some("FIXED_WHEN_CHILD_OF_SCROLLING_FRAME") => "FIXED",
        Some("STICKY_SCROLLS") => "STICKY_SCROLLS",
        _ => "SCROLLS",
    }
}

/// `overlayPositionFromFigma(value)`.
pub fn overlay_position_from_figma(value: &str) -> Option<&'static str> {
    OVERLAY_POSITIONS.iter().find(|p| **p == value).copied()
}
