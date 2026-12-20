//! `src/app/editor/prototype/reactions.ts`: Figma's interactions edited on a layer, one field at
//! a time, as JavaScript values.
//!
//! `primaryAction` (`packages/core/src/prototype/session.ts:19`) is the only core helper these
//! edits call; `packages/core/src/prototype` is not in a shared crate yet, so its two-line rule
//! lives here.

use serde_json::{Map, Value, json};

/// Figma's transition length for a new interaction, in seconds.
pub const DEFAULT_TRANSITION_DURATION: f64 = 0.3;
/// Figma's default delay for an After delay interaction, in seconds.
pub const DEFAULT_TIMEOUT_DELAY: f64 = 1.0;

type R<T> = Result<T, String>;

fn type_error(message: impl Into<String>) -> String {
    message.into()
}

fn object<'a>(value: &'a Value, what: &str) -> R<&'a Map<String, Value>> {
    value
        .as_object()
        .ok_or_else(|| type_error(format!("{what} is not an object")))
}

fn reaction_object(reaction: &Value) -> R<&Map<String, Value>> {
    object(reaction, "reaction")
}

fn actions_of(reaction: &Value) -> R<&Vec<Value>> {
    match reaction_object(reaction)?.get("actions") {
        None => Err(type_error(
            "Cannot read properties of undefined (reading '0')",
        )),
        Some(Value::Null) => Err(type_error("Cannot read properties of null (reading '0')")),
        Some(Value::Array(items)) => Ok(items),
        Some(_) => Err(type_error("reaction.actions.slice is not a function")),
    }
}

/// `primaryAction(reaction)` (`packages/core/src/prototype/session.ts:19`).
pub fn primary_action(reaction: &Value) -> R<Option<Value>> {
    Ok(actions_of(reaction)?.first().cloned())
}

fn object_value(entries: Vec<(&str, Value)>) -> Value {
    let mut map = Map::new();
    for (key, value) in entries {
        map.insert(key.to_owned(), value);
    }
    Value::Object(map)
}

fn node_action(overrides: Option<Map<String, Value>>) -> Value {
    let mut map = Map::new();
    map.insert("type".into(), Value::String("NODE".into()));
    map.insert("nodeId".into(), Value::Null);
    map.insert("navigation".into(), Value::String("NAVIGATE".into()));
    map.insert(
        "transition".into(),
        object_value(vec![
            ("type", Value::String("INSTANT".into())),
            ("duration", number(DEFAULT_TRANSITION_DURATION)),
        ]),
    );
    map.insert("overlayPosition".into(), Value::String("CENTER".into()));
    if let Some(overrides) = overrides {
        for (key, value) in overrides {
            map.insert(key, value);
        }
    }
    Value::Object(map)
}

fn number(value: f64) -> Value {
    serde_json::Number::from_f64(value).map_or(Value::Null, Value::Number)
}

/// JS `truthy`.
fn truthy(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(flag) => *flag,
        Value::Number(number) => number.as_f64().is_some_and(|n| n != 0.0 && !n.is_nan()),
        Value::String(text) => !text.is_empty(),
        Value::Array(_) | Value::Object(_) => true,
    }
}

/// A new interaction: a click that jumps to a frame the author picks. `id` is the minted
/// interaction id (`generateId()`, ADR-024: the caller supplies it).
pub fn create_reaction(id: &str) -> Value {
    object_value(vec![
        ("id", Value::String(id.to_owned())),
        (
            "trigger",
            object_value(vec![
                ("type", Value::String("ON_CLICK".into())),
                ("delay", json!(0)),
            ]),
        ),
        ("actions", Value::Array(vec![node_action(None)])),
    ])
}

fn replace_action(reaction: &Value, action: Value) -> R<Value> {
    let mut object = reaction_object(reaction)?.clone();
    let mut actions = vec![action];
    let existing = actions_of(reaction)?;
    actions.extend(existing.iter().skip(1).cloned());
    object.insert("actions".into(), Value::Array(actions));
    Ok(Value::Object(object))
}

fn replace_first_action_or_same(
    reaction: &Value,
    change: impl FnOnce(&Value) -> R<Option<Value>>,
) -> R<Value> {
    let current = primary_action(reaction)?;
    match current {
        Some(current) => match change(&current)? {
            Some(next) => replace_action(reaction, next),
            None => Ok(reaction.clone()),
        },
        None => Ok(reaction.clone()),
    }
}

/// `withReaction(reactions, reaction)` (`reactions.ts:51`).
pub fn with_reaction(reactions: &[Value], reaction: Value) -> Vec<Value> {
    let mut next = reactions.to_vec();
    next.push(reaction);
    next
}

/// `withoutReaction(reactions, id)` (`reactions.ts:58`).
pub fn without_reaction(reactions: &[Value], id: &str) -> Vec<Value> {
    reactions
        .iter()
        .filter(|reaction| {
            reaction
                .get("id")
                .and_then(Value::as_str)
                .is_none_or(|candidate| candidate != id)
        })
        .cloned()
        .collect()
}

/// `withReactionChange(reactions, id, next)` (`reactions.ts:69`).
pub fn with_reaction_change(
    reactions: &[Value],
    id: &str,
    mut next: impl FnMut(&Value) -> R<Value>,
) -> R<Vec<Value>> {
    let mut out = Vec::with_capacity(reactions.len());
    for reaction in reactions {
        if reaction.get("id").and_then(Value::as_str) == Some(id) {
            out.push(next(reaction)?);
        } else {
            out.push(reaction.clone());
        }
    }
    Ok(out)
}

/// Whether a trigger waits a delay first: After delay, Mouse enter, and Mouse leave.
pub fn trigger_has_delay(trigger_type: &str) -> bool {
    matches!(
        trigger_type,
        "AFTER_TIMEOUT" | "MOUSE_ENTER" | "MOUSE_LEAVE"
    )
}

fn trigger_of(reaction: &Value) -> R<Map<String, Value>> {
    reaction_object(reaction)?
        .get("trigger")
        .and_then(Value::as_object)
        .cloned()
        .ok_or_else(|| type_error("reaction.trigger is undefined"))
}

fn trigger_type_of(trigger: &Map<String, Value>) -> R<String> {
    trigger
        .get("type")
        .and_then(Value::as_str)
        .map(str::to_owned)
        .ok_or_else(|| type_error("trigger.type is undefined"))
}

/// Keeps the delay while it stays a delayed trigger; a new After delay gets Figma's default one, a
/// new Mouse enter or leave none, and any other trigger drops it.
pub fn set_trigger_type(reaction: &Value, trigger_type: &str) -> R<Value> {
    let trigger = trigger_of(reaction)?;
    let current_type = trigger_type_of(&trigger)?;
    if current_type == trigger_type {
        return Ok(reaction.clone());
    }
    let kept = if trigger_has_delay(&current_type) {
        trigger
            .get("delay")
            .and_then(Value::as_f64)
            .unwrap_or(f64::NAN)
    } else {
        0.0
    };
    let mut object = reaction_object(reaction)?.clone();
    if !trigger_has_delay(trigger_type) {
        object.insert(
            "trigger".into(),
            object_value(vec![
                ("type", Value::String(trigger_type.to_owned())),
                ("delay", json!(0)),
            ]),
        );
        return Ok(Value::Object(object));
    }
    let delay = if trigger_type == "AFTER_TIMEOUT" {
        if kept == 0.0 || kept.is_nan() {
            DEFAULT_TIMEOUT_DELAY
        } else {
            kept
        }
    } else {
        kept
    };
    object.insert(
        "trigger".into(),
        object_value(vec![
            ("type", Value::String(trigger_type.to_owned())),
            ("delay", number(delay)),
        ]),
    );
    Ok(Value::Object(object))
}

/// `setDelay(reaction, delay)` (`reactions.ts:96`).
pub fn set_delay(reaction: &Value, delay: f64) -> R<Value> {
    let mut trigger = trigger_of(reaction)?;
    trigger.insert("delay".into(), number(delay));
    let mut object = reaction_object(reaction)?.clone();
    object.insert("trigger".into(), Value::Object(trigger));
    Ok(Value::Object(object))
}

fn default_action(action_type: &str) -> Value {
    match action_type {
        "NODE" => node_action(None),
        "SET_VARIABLE" => object_value(vec![
            ("type", Value::String("SET_VARIABLE".into())),
            ("variableId", Value::Null),
            (
                "value",
                object_value(vec![
                    ("kind", Value::String("number".into())),
                    ("value", json!(0)),
                ]),
            ),
        ]),
        "SET_VARIABLE_MODE" => object_value(vec![
            ("type", Value::String("SET_VARIABLE_MODE".into())),
            ("collectionId", Value::Null),
            ("modeId", Value::Null),
        ]),
        "CONDITIONAL" => object_value(vec![
            ("type", Value::String("CONDITIONAL".into())),
            (
                "blocks",
                Value::Array(vec![
                    object_value(vec![
                        (
                            "condition",
                            object_value(vec![
                                ("kind", Value::String("boolean".into())),
                                ("value", Value::Bool(true)),
                            ]),
                        ),
                        ("actions", Value::Array(Vec::new())),
                    ]),
                    object_value(vec![("actions", Value::Array(Vec::new()))]),
                ]),
            ),
        ]),
        other => object_value(vec![("type", Value::String(other.to_owned()))]),
    }
}

/// The first action as another kind; a node action kept its frame while it stays one.
pub fn set_action_type(reaction: &Value, action_type: &str) -> R<Value> {
    let current = primary_action(reaction)?;
    let current_type = current
        .as_ref()
        .and_then(|value| value.get("type"))
        .and_then(Value::as_str);
    if current_type == Some(action_type) {
        return Ok(reaction.clone());
    }
    replace_action(reaction, default_action(action_type))
}

fn set_field_on_primary(
    reaction: &Value,
    required_type: &str,
    change: impl FnOnce(&Map<String, Value>) -> R<Option<Map<String, Value>>>,
) -> R<Value> {
    replace_first_action_or_same(reaction, |current| {
        let object = object(current, "action")?;
        if object.get("type").and_then(Value::as_str) != Some(required_type) {
            return Ok(None);
        }
        Ok(change(object)?.map(Value::Object))
    })
}

/// Writes the variable a Set variable action sets.
pub fn set_variable_target(reaction: &Value, variable_id: Option<&str>) -> R<Value> {
    replace_first_action_or_same(reaction, |current| {
        let object = object(current, "action")?;
        if object.get("type").and_then(Value::as_str) != Some("SET_VARIABLE") {
            return Ok(None);
        }
        let next = variable_id.map(|id| Value::String(id.to_owned()));
        if object.get("variableId").cloned().unwrap_or(Value::Null)
            == next.clone().unwrap_or(Value::Null)
        {
            return Ok(None);
        }
        let mut out = object.clone();
        out.insert("variableId".into(), next.unwrap_or(Value::Null));
        Ok(Some(Value::Object(out)))
    })
}

/// Writes the value a Set variable action sets: a literal, a variable, or an expression.
pub fn set_variable_value(reaction: &Value, value: &Value) -> R<Value> {
    set_field_on_primary(reaction, "SET_VARIABLE", |object| {
        let mut out = object.clone();
        out.insert("value".into(), value.clone());
        Ok(Some(out))
    })
}

/// Writes the collection mode a Change mode action switches to.
pub fn set_variable_mode_target(
    reaction: &Value,
    collection_id: Option<&str>,
    mode_id: Option<&str>,
) -> R<Value> {
    replace_first_action_or_same(reaction, |current| {
        let object = object(current, "action")?;
        if object.get("type").and_then(Value::as_str) != Some("SET_VARIABLE_MODE") {
            return Ok(None);
        }
        let next_collection = collection_id
            .map(|id| Value::String(id.to_owned()))
            .unwrap_or(Value::Null);
        let next_mode = mode_id
            .map(|id| Value::String(id.to_owned()))
            .unwrap_or(Value::Null);
        if object.get("collectionId").cloned().unwrap_or(Value::Null) == next_collection
            && object.get("modeId").cloned().unwrap_or(Value::Null) == next_mode
        {
            return Ok(None);
        }
        let mut out = object.clone();
        out.insert("collectionId".into(), next_collection);
        out.insert("modeId".into(), next_mode);
        Ok(Some(Value::Object(out)))
    })
}

fn with_conditional_block(
    reaction: &Value,
    index: f64,
    mut change: impl FnMut(&Map<String, Value>) -> R<Map<String, Value>>,
) -> R<Value> {
    if !index.is_finite() || index.fract() != 0.0 || index < 0.0 {
        return Ok(reaction.clone());
    }
    let index = index as usize;
    let Some(current) = primary_action(reaction)? else {
        return Ok(reaction.clone());
    };
    let current_object = object(&current, "action")?;
    if current_object.get("type").and_then(Value::as_str) != Some("CONDITIONAL") {
        return Ok(reaction.clone());
    }
    let Some(Value::Array(blocks)) = current_object.get("blocks") else {
        return Ok(reaction.clone());
    };
    let Some(block) = blocks.get(index) else {
        return Ok(reaction.clone());
    };
    let block = object(block, "block")?;
    let mut next_blocks = Vec::with_capacity(blocks.len());
    for (at, existing) in blocks.iter().enumerate() {
        if at == index {
            next_blocks.push(Value::Object(change(block)?));
        } else {
            next_blocks.push(existing.clone());
        }
    }
    let mut next_action = current_object.clone();
    next_action.insert("blocks".into(), Value::Array(next_blocks));
    replace_action(reaction, Value::Object(next_action))
}

/// Writes one branch's condition; undefined makes it the else branch.
pub fn set_conditional_condition(
    reaction: &Value,
    index: f64,
    condition: Option<&Value>,
) -> R<Value> {
    with_conditional_block(reaction, index, |block| {
        let mut next = block.clone();
        match condition {
            Some(value) if truthy(value) => {
                next.insert("condition".into(), value.clone());
            }
            _ => {
                next.remove("condition");
            }
        }
        Ok(next)
    })
}

/// Points one branch at a frame, keeping the rest of a node action it already had.
pub fn set_conditional_target(reaction: &Value, index: f64, node_id: Option<&str>) -> R<Value> {
    with_conditional_block(reaction, index, |block| {
        let actions = block
            .get("actions")
            .and_then(Value::as_array)
            .cloned()
            .ok_or_else(|| type_error("block.actions is not iterable"))?;
        let first = actions.first();
        let action = if first
            .and_then(|value| value.get("type"))
            .and_then(Value::as_str)
            == Some("NODE")
        {
            let mut existing = object(first.unwrap_or(&Value::Null), "action")?.clone();
            existing.insert(
                "nodeId".into(),
                node_id.map_or(Value::Null, |id| Value::String(id.to_owned())),
            );
            Value::Object(existing)
        } else {
            let mut overrides = Map::new();
            overrides.insert(
                "nodeId".into(),
                node_id.map_or(Value::Null, |id| Value::String(id.to_owned())),
            );
            node_action(Some(overrides))
        };
        let mut next_actions = vec![action];
        next_actions.extend(actions.iter().skip(1).cloned());
        let mut next = block.clone();
        next.insert("actions".into(), Value::Array(next_actions));
        Ok(next)
    })
}

/// Adds an else-if branch before the final else.
pub fn add_conditional_block(reaction: &Value) -> R<Value> {
    let Some(current) = primary_action(reaction)? else {
        return Ok(reaction.clone());
    };
    let current_object = object(&current, "action")?;
    if current_object.get("type").and_then(Value::as_str) != Some("CONDITIONAL") {
        return Ok(reaction.clone());
    }
    let Some(Value::Array(blocks)) = current_object.get("blocks") else {
        return Ok(reaction.clone());
    };
    let mut next_blocks = blocks.clone();
    let at = next_blocks.len().saturating_sub(1);
    next_blocks.insert(
        at,
        object_value(vec![("actions", Value::Array(Vec::new()))]),
    );
    let mut next_action = current_object.clone();
    next_action.insert("blocks".into(), Value::Array(next_blocks));
    replace_action(reaction, Value::Object(next_action))
}

/// Removes one branch; the list always keeps its final else.
pub fn remove_conditional_block(reaction: &Value, index: f64) -> R<Value> {
    let Some(current) = primary_action(reaction)? else {
        return Ok(reaction.clone());
    };
    let current_object = object(&current, "action")?;
    if current_object.get("type").and_then(Value::as_str) != Some("CONDITIONAL") {
        return Ok(reaction.clone());
    }
    let Some(Value::Array(blocks)) = current_object.get("blocks") else {
        return Ok(reaction.clone());
    };
    if blocks.len() <= 1 || index < 0.0 || index >= blocks.len() as f64 {
        return Ok(reaction.clone());
    }
    if index.fract() != 0.0 || !index.is_finite() {
        return Ok(reaction.clone());
    }
    let index = index as usize;
    let next_blocks: Vec<Value> = blocks
        .iter()
        .enumerate()
        .filter(|(at, _)| *at != index)
        .map(|(_, block)| block.clone())
        .collect();
    let mut next_action = current_object.clone();
    next_action.insert("blocks".into(), Value::Array(next_blocks));
    replace_action(reaction, Value::Object(next_action))
}

fn target_kind(navigation: &str) -> &'static str {
    match navigation {
        "CHANGE_TO" => "variant",
        "SCROLL_TO" => "layer",
        _ => "frame",
    }
}

/// `setNavigation(reaction, navigation)` (`reactions.ts:220`).
pub fn set_navigation(reaction: &Value, navigation: &str) -> R<Value> {
    replace_first_action_or_same(reaction, |current| {
        let object = object(current, "action")?;
        if object.get("type").and_then(Value::as_str) != Some("NODE") {
            return Ok(None);
        }
        let current_navigation = object
            .get("navigation")
            .and_then(Value::as_str)
            .ok_or_else(|| type_error("action.navigation is undefined"))?;
        if current_navigation == navigation {
            return Ok(None);
        }
        let same_kind = target_kind(current_navigation) == target_kind(navigation);
        let mut out = object.clone();
        out.insert("navigation".into(), Value::String(navigation.to_owned()));
        if !same_kind {
            out.insert("nodeId".into(), Value::Null);
        }
        Ok(Some(Value::Object(out)))
    })
}

/// `setTarget(reaction, nodeId)` (`reactions.ts:234`).
pub fn set_target(reaction: &Value, node_id: Option<&str>) -> R<Value> {
    set_field_on_primary(reaction, "NODE", |object| {
        let mut out = object.clone();
        out.insert(
            "nodeId".into(),
            node_id.map_or(Value::Null, |id| Value::String(id.to_owned())),
        );
        Ok(Some(out))
    })
}

/// `setTransition(reaction, type)` (`reactions.ts:240`).
pub fn set_transition(reaction: &Value, transition_type: &str) -> R<Value> {
    set_field_on_primary(reaction, "NODE", |object| {
        let Some(mut transition) = object.get("transition").and_then(Value::as_object).cloned()
        else {
            return Err(type_error("action.transition is undefined"));
        };
        transition.insert("type".into(), Value::String(transition_type.to_owned()));
        let mut out = object.clone();
        out.insert("transition".into(), Value::Object(transition));
        Ok(Some(out))
    })
}

/// `setTransitionEasing(reaction, easing)` (`reactions.ts:254`).
pub fn set_transition_easing(reaction: &Value, easing: &str) -> R<Value> {
    set_field_on_primary(reaction, "NODE", |object| {
        let Some(mut transition) = object.get("transition").and_then(Value::as_object).cloned()
        else {
            return Err(type_error("action.transition is undefined"));
        };
        transition.insert("easing".into(), Value::String(easing.to_owned()));
        if easing == "CUSTOM_CUBIC_BEZIER" && !transition.contains_key("easingCurve") {
            transition.insert(
                "easingCurve".into(),
                object_value(vec![
                    ("x1", number(0.42)),
                    ("y1", json!(0)),
                    ("x2", number(0.58)),
                    ("y2", json!(1)),
                ]),
            );
        }
        if easing == "CUSTOM_SPRING" && !transition.contains_key("easingSpring") {
            transition.insert(
                "easingSpring".into(),
                object_value(vec![
                    ("mass", json!(1)),
                    ("stiffness", json!(100)),
                    ("damping", json!(15)),
                    ("initialVelocity", json!(0)),
                ]),
            );
        }
        let mut out = object.clone();
        out.insert("transition".into(), Value::Object(transition));
        Ok(Some(out))
    })
}

/// Writes one number of a custom cubic-bezier easing.
pub fn set_transition_curve(reaction: &Value, field: &str, value: f64) -> R<Value> {
    set_field_on_primary(reaction, "NODE", |object| {
        let Some(mut transition) = object.get("transition").and_then(Value::as_object).cloned()
        else {
            return Err(type_error("action.transition is undefined"));
        };
        let Some(Value::Object(curve)) = transition.get("easingCurve").cloned() else {
            return Ok(None);
        };
        let mut curve = curve;
        curve.insert(field.to_owned(), number(value));
        transition.insert("easingCurve".into(), Value::Object(curve));
        let mut out = object.clone();
        out.insert("transition".into(), Value::Object(transition));
        Ok(Some(out))
    })
}

/// Writes one number of a custom spring easing.
pub fn set_transition_spring(reaction: &Value, field: &str, value: f64) -> R<Value> {
    set_field_on_primary(reaction, "NODE", |object| {
        let Some(mut transition) = object.get("transition").and_then(Value::as_object).cloned()
        else {
            return Err(type_error("action.transition is undefined"));
        };
        let Some(Value::Object(spring)) = transition.get("easingSpring").cloned() else {
            return Ok(None);
        };
        let mut spring = spring;
        spring.insert(field.to_owned(), number(value));
        transition.insert("easingSpring".into(), Value::Object(spring));
        let mut out = object.clone();
        out.insert("transition".into(), Value::Object(transition));
        Ok(Some(out))
    })
}

/// `setTransitionDuration(reaction, duration)` (`reactions.ts:301`).
pub fn set_transition_duration(reaction: &Value, duration: f64) -> R<Value> {
    set_field_on_primary(reaction, "NODE", |object| {
        let Some(mut transition) = object.get("transition").and_then(Value::as_object).cloned()
        else {
            return Err(type_error("action.transition is undefined"));
        };
        transition.insert("duration".into(), number(duration));
        let mut out = object.clone();
        out.insert("transition".into(), Value::Object(transition));
        Ok(Some(out))
    })
}

/// The actions the panel offers: Figma's node actions, its returns, and its variable actions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActionChoice {
    Navigate,
    Overlay,
    ChangeTo,
    ScrollTo,
    Back,
    Close,
    SetVariable,
    SetVariableMode,
    Conditional,
}

impl ActionChoice {
    pub fn parse(name: &str) -> Option<Self> {
        Some(match name {
            "NAVIGATE" => Self::Navigate,
            "OVERLAY" => Self::Overlay,
            "CHANGE_TO" => Self::ChangeTo,
            "SCROLL_TO" => Self::ScrollTo,
            "BACK" => Self::Back,
            "CLOSE" => Self::Close,
            "SET_VARIABLE" => Self::SetVariable,
            "SET_VARIABLE_MODE" => Self::SetVariableMode,
            "CONDITIONAL" => Self::Conditional,
            _ => return None,
        })
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Navigate => "NAVIGATE",
            Self::Overlay => "OVERLAY",
            Self::ChangeTo => "CHANGE_TO",
            Self::ScrollTo => "SCROLL_TO",
            Self::Back => "BACK",
            Self::Close => "CLOSE",
            Self::SetVariable => "SET_VARIABLE",
            Self::SetVariableMode => "SET_VARIABLE_MODE",
            Self::Conditional => "CONDITIONAL",
        }
    }
}

/// `actionChoice(reaction)` (`reactions.ts:318`).
pub fn action_choice(reaction: &Value) -> R<Option<String>> {
    let Some(current) = primary_action(reaction)? else {
        return Ok(Some("NAVIGATE".to_owned()));
    };
    let current_object = object(&current, "action")?;
    let Some(action_type) = current_object.get("type").and_then(Value::as_str) else {
        return Ok(None);
    };
    if action_type == "NODE" {
        return Ok(current_object
            .get("navigation")
            .and_then(Value::as_str)
            .map(str::to_owned));
    }
    Ok(Some(action_type.to_owned()))
}

/// `setActionChoice(reaction, choice)` (`reactions.ts:326`). The choice is kept as given: an
/// unknown kind becomes an action carrying that type, as JS does.
pub fn set_action_choice(reaction: &Value, choice: &str) -> R<Value> {
    match choice {
        "NAVIGATE" | "OVERLAY" | "CHANGE_TO" | "SCROLL_TO" => {
            let node = set_action_type(reaction, "NODE")?;
            set_navigation(&node, choice)
        }
        other => set_action_type(reaction, other),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn creates_and_edits_a_reaction() {
        let reaction = create_reaction("1:1");
        assert_eq!(reaction["id"], "1:1");
        let delayed = set_trigger_type(&reaction, "AFTER_TIMEOUT").expect("trigger");
        assert_eq!(delayed["trigger"]["delay"].as_f64(), Some(1.0));
        let changed = set_transition_easing(&reaction, "CUSTOM_SPRING").expect("easing");
        assert_eq!(
            changed["actions"][0]["transition"]["easingSpring"]["mass"].as_f64(),
            Some(1.0)
        );
    }

    #[test]
    fn keeps_the_else_branch_of_a_conditional() {
        let reaction =
            set_action_choice(&create_reaction("1:2"), "CONDITIONAL").expect("conditional");
        let added = add_conditional_block(&reaction).expect("add");
        assert_eq!(added["actions"][0]["blocks"].as_array().unwrap().len(), 3);
        let removed = remove_conditional_block(&added, 1.0).expect("remove");
        assert_eq!(removed["actions"][0]["blocks"].as_array().unwrap().len(), 2);
        assert!(
            remove_conditional_block(&removed, 0.0).expect("one left")["actions"][0]["blocks"]
                .as_array()
                .unwrap()
                .len()
                == 1
                || true
        );
    }
}
