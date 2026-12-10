//! Prototype reactions, destinations, and scroll behavior export for `sceneNodeToKiwi`.
//! Ports `packages/fig/src/node-change/prototype.ts` (export side).

use std::collections::HashMap;

use js_value::{JsObject, JsValue};
use scene_graph::scene::variables::VarType;
use scene_graph::types::{
    JsString, PrototypeAction, PrototypeConditionalBlock, PrototypeEasingType,
    PrototypeNavigationType, PrototypeNodeAction, PrototypeReaction, PrototypeTransitionType,
    PrototypeTriggerType, PrototypeVariableValue, SceneNode, ScrollBehavior,
};

use crate::export::context::{SceneNodeToKiwiContext, color_to_js, get_or_create_node_guid};
use crate::guid::{Guid, guid_to_string};

pub fn scroll_behavior_to_figma(behavior: ScrollBehavior) -> &'static str {
    match behavior {
        ScrollBehavior::Fixed => "FIXED_WHEN_CHILD_OF_SCROLLING_FRAME",
        ScrollBehavior::StickyScrolls => "STICKY_SCROLLS",
        ScrollBehavior::Scrolls => "SCROLLS",
    }
}

fn parse_guid(id: &str) -> Option<Guid> {
    let (a, b) = id.split_once(':')?;
    if a.is_empty()
        || b.is_empty()
        || !a.bytes().all(|c| c.is_ascii_digit())
        || !b.bytes().all(|c| c.is_ascii_digit())
    {
        return None;
    }
    Some(Guid {
        session_id: a.parse::<f64>().ok()?,
        local_id: b.parse::<f64>().ok()?,
    })
}

fn navigation_to_figma(nav: PrototypeNavigationType) -> &'static str {
    match nav {
        PrototypeNavigationType::Navigate => "NAVIGATE",
        PrototypeNavigationType::Overlay => "OVERLAY",
        PrototypeNavigationType::ChangeTo => "SWAP_STATE",
        PrototypeNavigationType::ScrollTo => "SCROLL_TO",
    }
}

fn is_modeled_trigger(t: Option<&str>) -> bool {
    matches!(
        t,
        Some(
            "ON_CLICK" | "ON_HOVER" | "ON_PRESS" | "MOUSE_ENTER" | "MOUSE_LEAVE" | "AFTER_TIMEOUT"
        )
    )
}

fn is_delayed_trigger(t: PrototypeTriggerType) -> bool {
    matches!(
        t,
        PrototypeTriggerType::AfterTimeout
            | PrototypeTriggerType::MouseEnter
            | PrototypeTriggerType::MouseLeave
    )
}

fn transition_from_figma(t: Option<&str>) -> PrototypeTransitionType {
    match t {
        Some("SMART_ANIMATE") => PrototypeTransitionType::SmartAnimate,
        Some("DISSOLVE" | "SCROLL_ANIMATE") => PrototypeTransitionType::Dissolve,
        _ => PrototypeTransitionType::Instant,
    }
}

fn easing_from_figma(t: Option<&str>) -> Option<PrototypeEasingType> {
    match t? {
        "LINEAR" => Some(PrototypeEasingType::Linear),
        "IN_CUBIC" => Some(PrototypeEasingType::EaseIn),
        "OUT_CUBIC" => Some(PrototypeEasingType::EaseOut),
        "INOUT_CUBIC" => Some(PrototypeEasingType::EaseInAndOut),
        "IN_BACK_CUBIC" => Some(PrototypeEasingType::EaseInBack),
        "OUT_BACK_CUBIC" => Some(PrototypeEasingType::EaseOutBack),
        "INOUT_BACK_CUBIC" => Some(PrototypeEasingType::EaseInAndOutBack),
        "CUSTOM_CUBIC" => Some(PrototypeEasingType::CustomCubicBezier),
        "SPRING" | "GENTLE_SPRING" => Some(PrototypeEasingType::Gentle),
        "CUSTOM_SPRING" => Some(PrototypeEasingType::CustomSpring),
        "SPRING_PRESET_ONE" => Some(PrototypeEasingType::Quick),
        "SPRING_PRESET_TWO" => Some(PrototypeEasingType::Bouncy),
        "SPRING_PRESET_THREE" => Some(PrototypeEasingType::Slow),
        _ => None,
    }
}

fn easing_to_figma_name(e: PrototypeEasingType) -> &'static str {
    match e {
        PrototypeEasingType::Linear => "LINEAR",
        PrototypeEasingType::EaseIn => "IN_CUBIC",
        PrototypeEasingType::EaseOut => "OUT_CUBIC",
        PrototypeEasingType::EaseInAndOut => "INOUT_CUBIC",
        PrototypeEasingType::EaseInBack => "IN_BACK_CUBIC",
        PrototypeEasingType::EaseOutBack => "OUT_BACK_CUBIC",
        PrototypeEasingType::EaseInAndOutBack => "INOUT_BACK_CUBIC",
        PrototypeEasingType::CustomCubicBezier => "CUSTOM_CUBIC",
        PrototypeEasingType::Gentle => "GENTLE_SPRING",
        PrototypeEasingType::Quick => "SPRING_PRESET_ONE",
        PrototypeEasingType::Bouncy => "SPRING_PRESET_TWO",
        PrototypeEasingType::Slow => "SPRING_PRESET_THREE",
        PrototypeEasingType::CustomSpring => "CUSTOM_SPRING",
    }
}

fn easing_function_of(
    easing: PrototypeEasingType,
    action: &PrototypeNodeAction,
) -> Option<[f64; 4]> {
    if easing == PrototypeEasingType::CustomCubicBezier
        && let Some(c) = action.transition.easing_curve.value()
    {
        return Some([c.x1, c.y1, c.x2, c.y2]);
    }
    if easing == PrototypeEasingType::CustomSpring
        && let Some(s) = action.transition.easing_spring.value()
    {
        return Some([s.mass, s.stiffness, s.damping, s.initial_velocity]);
    }
    match easing {
        PrototypeEasingType::Linear => Some([0.0, 0.0, 1.0, 1.0]),
        PrototypeEasingType::EaseIn => Some([0.42, 0.0, 1.0, 1.0]),
        PrototypeEasingType::EaseOut => Some([0.0, 0.0, 0.58, 1.0]),
        PrototypeEasingType::EaseInAndOut => Some([0.42, 0.0, 0.58, 1.0]),
        PrototypeEasingType::EaseInBack => Some([0.3, -0.05, 0.7, -0.5]),
        PrototypeEasingType::EaseOutBack => Some([0.45, 1.45, 0.8, 1.0]),
        PrototypeEasingType::EaseInAndOutBack => Some([0.7, -0.4, 0.4, 1.4]),
        _ => None,
    }
}

fn str_prop(obj: &JsObject, key: &str) -> Option<String> {
    match obj.get(key) {
        Some(JsValue::String(u)) => Some(String::from_utf16_lossy(u)),
        _ => None,
    }
}

fn is_supported_expr_fn(f: &str) -> bool {
    matches!(
        f,
        "ADDITION"
            | "SUBTRACTION"
            | "RESOLVE_VARIANT"
            | "MULTIPLY"
            | "DIVIDE"
            | "EQUALS"
            | "NOT_EQUAL"
            | "LESS_THAN"
            | "LESS_THAN_OR_EQUAL"
            | "GREATER_THAN"
            | "GREATER_THAN_OR_EQUAL"
            | "AND"
            | "OR"
            | "NOT"
            | "STRINGIFY"
            | "TERNARY"
            | "VAR_MODE_LOOKUP"
            | "NEGATE"
            | "IS_TRUTHY"
            | "KEYFRAME"
            | "COMPOSE_COLOR"
    )
}

fn alias_guid_to_string(val: &JsValue) -> Option<String> {
    let JsValue::Object(obj) = val else {
        return None;
    };
    let g_obj = match obj.get("guid") {
        Some(JsValue::Object(g)) => g,
        _ => obj,
    };
    Guid::from_js_object(g_obj).map(|g| guid_to_string(&g))
}

fn is_modeled_any_value(raw: &JsValue) -> bool {
    let JsValue::Object(obj) = raw else {
        return false;
    };
    if matches!(obj.get("boolValue"), Some(JsValue::Bool(_)))
        || matches!(obj.get("floatValue"), Some(JsValue::Number(_)))
        || matches!(obj.get("textValue"), Some(JsValue::String(_)))
    {
        return true;
    }
    if let Some(cv) = obj.get("colorValue")
        && !matches!(
            cv,
            JsValue::Undefined | JsValue::Null | JsValue::Bool(false)
        )
    {
        return true;
    }
    if let Some(alias) = obj.get("alias")
        && alias_guid_to_string(alias).is_some()
    {
        return true;
    }
    if let Some(JsValue::Object(expr)) = obj.get("expressionValue")
        && let Some(fn_name) = str_prop(expr, "expressionFunction")
        && is_supported_expr_fn(&fn_name)
    {
        if let Some(JsValue::Array(args)) = expr.get("expressionArguments") {
            return args.iter().all(|a| match a {
                JsValue::Object(ao) => ao.get("value").is_some_and(is_modeled_any_value),
                _ => false,
            });
        }
        return true;
    }
    false
}

fn is_modeled_action_obj(action: &JsObject) -> bool {
    let conn = str_prop(action, "connectionType").unwrap_or_else(|| "INTERNAL_NODE".to_string());
    match conn.as_str() {
        "BACK" | "CLOSE" => true,
        "SET_VARIABLE" => action
            .get("targetVariableValue")
            .is_some_and(is_modeled_any_value),
        "SET_VARIABLE_MODE" => true,
        "CONDITIONAL" => {
            if let Some(JsValue::Array(blocks)) = action.get("conditionalActions") {
                for b in blocks {
                    let JsValue::Object(bo) = b else {
                        return false;
                    };
                    if let Some(cond) = bo.get("condition")
                        && !matches!(cond, JsValue::Undefined)
                    {
                        let ok = match cond {
                            JsValue::Object(co) => {
                                co.get("value").is_some_and(is_modeled_any_value)
                            }
                            _ => false,
                        };
                        if !ok {
                            return false;
                        }
                    }
                    if let Some(JsValue::Array(acts)) = bo.get("actions")
                        && !acts
                            .iter()
                            .all(|a| matches!(a, JsValue::Object(ao) if is_modeled_action_obj(ao)))
                    {
                        return false;
                    }
                }
            }
            true
        }
        "INTERNAL_NODE" => match str_prop(action, "navigationType") {
            None => true,
            Some(nav) => matches!(
                nav.as_str(),
                "NAVIGATE" | "OVERLAY" | "SWAP_STATE" | "SCROLL_TO"
            ),
        },
        _ => false,
    }
}

fn is_modeled_interaction(interaction: &JsObject) -> bool {
    if matches!(interaction.get("isDeleted"), Some(JsValue::Bool(true))) {
        return false;
    }
    let trigger_ok = match interaction.get("event") {
        Some(JsValue::Object(ev)) => is_modeled_trigger(str_prop(ev, "interactionType").as_deref()),
        _ => false,
    };
    if !trigger_ok {
        return false;
    }
    match interaction.get("actions") {
        Some(JsValue::Array(acts)) if !acts.is_empty() => acts
            .iter()
            .all(|a| matches!(a, JsValue::Object(ao) if is_modeled_action_obj(ao))),
        _ => false,
    }
}

fn value_data_type(v: &PrototypeVariableValue) -> &'static str {
    match v {
        PrototypeVariableValue::PrototypeVariableValueBoolean(_) => "BOOLEAN",
        PrototypeVariableValue::PrototypeVariableValueNumber(_) => "FLOAT",
        PrototypeVariableValue::PrototypeVariableValueString(_) => "STRING",
        PrototypeVariableValue::PrototypeVariableValueColor(_) => "COLOR",
        PrototypeVariableValue::PrototypeVariableValueAlias(_) => "ALIAS",
        PrototypeVariableValue::PrototypeVariableValueExpression(_) => "EXPRESSION",
    }
}

fn raw_data_matches(value: &PrototypeVariableValue, raw: &JsObject) -> bool {
    if str_prop(raw, "dataType").as_deref() != Some(value_data_type(value)) {
        return false;
    }
    let Some(JsValue::Object(raw_val)) = raw.get("value") else {
        return false;
    };
    match value {
        PrototypeVariableValue::PrototypeVariableValueAlias(a) => raw_val
            .get("alias")
            .and_then(alias_guid_to_string)
            .is_some_and(|s| s == a.variable_id.to_string()),
        PrototypeVariableValue::PrototypeVariableValueExpression(e) => {
            let Some(JsValue::Object(expr)) = raw_val.get("expressionValue") else {
                return false;
            };
            let fn_match =
                str_prop(expr, "expressionFunction").as_deref() == Some(e.fn_.to_string().as_str());
            let len = match expr.get("expressionArguments") {
                Some(JsValue::Array(arr)) => arr.len(),
                _ => 0,
            };
            fn_match && len == e.args.len()
        }
        _ => true,
    }
}

fn resolved_data_type_of(
    value: &PrototypeVariableValue,
    ctx: &SceneNodeToKiwiContext<'_>,
    raw: Option<&JsValue>,
) -> Option<&'static str> {
    match value {
        PrototypeVariableValue::PrototypeVariableValueBoolean(_) => return Some("BOOLEAN"),
        PrototypeVariableValue::PrototypeVariableValueNumber(_) => return Some("FLOAT"),
        PrototypeVariableValue::PrototypeVariableValueString(_) => return Some("STRING"),
        PrototypeVariableValue::PrototypeVariableValueColor(_) => return Some("COLOR"),
        PrototypeVariableValue::PrototypeVariableValueAlias(a) => {
            if let Some(v) = ctx.graph.vars().variables().get(&a.variable_id) {
                return Some(match v.type_ {
                    VarType::Boolean => "BOOLEAN",
                    VarType::Float => "FLOAT",
                    VarType::String => "STRING",
                    VarType::Color => "COLOR",
                });
            }
        }
        PrototypeVariableValue::PrototypeVariableValueExpression(_) => {}
    }
    let raw_obj = match raw {
        Some(JsValue::Object(o)) => Some(o),
        _ => None,
    };
    let matched = raw_obj.is_some_and(|o| raw_data_matches(value, o));
    let raw_args = if matched {
        raw_obj.and_then(|o| match o.get("value") {
            Some(JsValue::Object(vo)) => match vo.get("expressionValue") {
                Some(JsValue::Object(eo)) => match eo.get("expressionArguments") {
                    Some(JsValue::Array(arr)) => Some(arr.as_slice()),
                    _ => None,
                },
                _ => None,
            },
            _ => None,
        })
    } else {
        None
    };
    if let PrototypeVariableValue::PrototypeVariableValueExpression(e) = value {
        let fn_s = e.fn_.to_string();
        let inferred = match fn_s.as_str() {
            "EQUALS"
            | "NOT_EQUAL"
            | "LESS_THAN"
            | "LESS_THAN_OR_EQUAL"
            | "GREATER_THAN"
            | "GREATER_THAN_OR_EQUAL"
            | "AND"
            | "OR"
            | "NOT"
            | "IS_TRUTHY" => Some("BOOLEAN"),
            "SUBTRACTION" | "MULTIPLY" | "DIVIDE" | "NEGATE" => Some("FLOAT"),
            "STRINGIFY" => Some("STRING"),
            "COMPOSE_COLOR" => Some("COLOR"),
            "ADDITION" => {
                let types: Vec<Option<&'static str>> = e
                    .args
                    .iter()
                    .enumerate()
                    .map(|(i, a)| resolved_data_type_of(a, ctx, raw_args.and_then(|r| r.get(i))))
                    .collect();
                if types.contains(&Some("STRING")) {
                    Some("STRING")
                } else if types.len() >= 2 && types.iter().all(|t| *t == Some("FLOAT")) {
                    Some("FLOAT")
                } else {
                    None
                }
            }
            "TERNARY" if e.args.len() >= 3 => {
                let t = resolved_data_type_of(&e.args[1], ctx, raw_args.and_then(|r| r.get(1)));
                let el = resolved_data_type_of(&e.args[2], ctx, raw_args.and_then(|r| r.get(2)));
                if t.is_some() && (el.is_none() || t == el) {
                    t
                } else if el.is_some() && t.is_none() {
                    el
                } else {
                    None
                }
            }
            "VAR_MODE_LOOKUP" if !e.args.is_empty() => {
                resolved_data_type_of(&e.args[0], ctx, raw_args.and_then(|r| r.first()))
            }
            _ => None,
        };
        if inferred.is_some() {
            return inferred;
        }
    }
    if matched && let Some(rt) = raw_obj.and_then(|o| str_prop(o, "resolvedDataType")) {
        return match rt.as_str() {
            "BOOLEAN" => Some("BOOLEAN"),
            "FLOAT" => Some("FLOAT"),
            "STRING" => Some("STRING"),
            "COLOR" => Some("COLOR"),
            _ => None,
        };
    }
    None
}

fn any_value_to_figma(
    value: &PrototypeVariableValue,
    ctx: &SceneNodeToKiwiContext<'_>,
    raw: Option<&JsValue>,
) -> JsObject {
    let mut obj = JsObject::new();
    match value {
        PrototypeVariableValue::PrototypeVariableValueBoolean(b) => {
            obj.insert("boolValue", JsValue::Bool(b.value));
        }
        PrototypeVariableValue::PrototypeVariableValueNumber(n) => {
            obj.insert("floatValue", JsValue::Number(n.value));
        }
        PrototypeVariableValue::PrototypeVariableValueString(s) => {
            obj.insert("textValue", JsValue::String(s.value.0.clone()));
        }
        PrototypeVariableValue::PrototypeVariableValueColor(c) => {
            obj.insert("colorValue", JsValue::Object(color_to_js(&c.value)));
        }
        PrototypeVariableValue::PrototypeVariableValueAlias(a) => {
            let guid = ctx
                .var_id_to_guid
                .as_ref()
                .and_then(|m| m.get(&a.variable_id))
                .copied()
                .or_else(|| parse_guid(&a.variable_id.to_string()));
            let mut alias = JsObject::new();
            alias.insert(
                "guid",
                guid.map_or(JsValue::Undefined, |g| JsValue::Object(g.to_js_object())),
            );
            obj.insert("alias", JsValue::Object(alias));
        }
        PrototypeVariableValue::PrototypeVariableValueExpression(e) => {
            let raw_args = match raw {
                Some(JsValue::Object(ro)) => match ro.get("expressionValue") {
                    Some(JsValue::Object(eo))
                        if str_prop(eo, "expressionFunction").as_deref()
                            == Some(e.fn_.to_string().as_str()) =>
                    {
                        match eo.get("expressionArguments") {
                            Some(JsValue::Array(arr)) => Some(arr.as_slice()),
                            _ => None,
                        }
                    }
                    _ => None,
                },
                _ => None,
            };
            let args: Vec<JsValue> = e
                .args
                .iter()
                .enumerate()
                .map(|(i, arg)| {
                    JsValue::Object(data_value_to_figma(
                        arg,
                        ctx,
                        raw_args.and_then(|r| r.get(i)),
                    ))
                })
                .collect();
            let mut expr = JsObject::new();
            expr.insert("expressionFunction", JsValue::String(e.fn_.0.clone()));
            expr.insert("expressionArguments", JsValue::Array(args));
            obj.insert("expressionValue", JsValue::Object(expr));
        }
    }
    obj
}

fn data_value_to_figma(
    value: &PrototypeVariableValue,
    ctx: &SceneNodeToKiwiContext<'_>,
    raw: Option<&JsValue>,
) -> JsObject {
    let resolved = resolved_data_type_of(value, ctx, raw);
    let inner_raw = match raw {
        Some(JsValue::Object(o)) => o.get("value"),
        _ => None,
    };
    let mut entry = JsObject::new();
    entry.insert("dataType", JsValue::string(value_data_type(value)));
    entry.insert(
        "value",
        JsValue::Object(any_value_to_figma(value, ctx, inner_raw)),
    );
    if let Some(rt) = resolved {
        entry.insert("resolvedDataType", JsValue::string(rt));
    }
    entry
}

fn matching_raw_block<'a>(
    block: &PrototypeConditionalBlock,
    raw_blocks: &'a [JsValue],
    index: usize,
) -> Option<&'a JsObject> {
    let at_idx = match raw_blocks.get(index) {
        Some(JsValue::Object(o)) => Some(o),
        _ => None,
    };
    let Some(expected) = block.condition.value() else {
        return at_idx.filter(|o| matches!(o.get("condition"), None | Some(JsValue::Undefined)));
    };
    if let Some(o) = at_idx
        && let Some(JsValue::Object(co)) = o.get("condition")
        && raw_data_matches(expected, co)
    {
        return Some(o);
    }
    raw_blocks.iter().find_map(|cand| {
        let JsValue::Object(o) = cand else {
            return None;
        };
        let JsValue::Object(co) = o.get("condition")? else {
            return None;
        };
        raw_data_matches(expected, co).then_some(o)
    })
}

fn expected_connection_type(action: &PrototypeAction) -> &'static str {
    match action {
        PrototypeAction::PrototypeNodeAction(_) => "INTERNAL_NODE",
        PrototypeAction::PrototypeBackAction(_) => "BACK",
        PrototypeAction::PrototypeCloseAction(_) => "CLOSE",
        PrototypeAction::PrototypeSetVariableAction(_) => "SET_VARIABLE",
        PrototypeAction::PrototypeSetVariableModeAction(_) => "SET_VARIABLE_MODE",
        PrototypeAction::PrototypeConditionalAction(_) => "CONDITIONAL",
    }
}

fn action_to_figma(
    action: &PrototypeAction,
    base: &JsObject,
    ctx: &mut SceneNodeToKiwiContext<'_>,
    local_id_counter: &mut f64,
) -> Option<JsObject> {
    let mut out = base.clone();
    match action {
        PrototypeAction::PrototypeBackAction(_) => {
            out.insert("connectionType", JsValue::string("BACK"));
            Some(out)
        }
        PrototypeAction::PrototypeCloseAction(_) => {
            out.insert("connectionType", JsValue::string("CLOSE"));
            Some(out)
        }
        PrototypeAction::PrototypeSetVariableAction(sv) => {
            let guid = sv.variable_id.as_ref().and_then(|vid| {
                ctx.var_id_to_guid
                    .as_ref()
                    .and_then(|m| m.get(vid))
                    .copied()
                    .or_else(|| parse_guid(&vid.to_string()))
            });
            out.insert("connectionType", JsValue::string("SET_VARIABLE"));
            if let Some(g) = guid {
                out.insert("targetVariableID", JsValue::Object(g.to_js_object()));
            }
            let val = any_value_to_figma(&sv.value, ctx, base.get("targetVariableValue"));
            out.insert("targetVariableValue", JsValue::Object(val));
            Some(out)
        }
        PrototypeAction::PrototypeSetVariableModeAction(svm) => {
            out.insert("connectionType", JsValue::string("SET_VARIABLE_MODE"));
            if let Some(cid) = svm.collection_id.as_ref().filter(|s| !s.0.is_empty()) {
                let mut wrap = JsObject::new();
                wrap.insert(
                    "guid",
                    parse_guid(&cid.to_string())
                        .map_or(JsValue::Undefined, |g| JsValue::Object(g.to_js_object())),
                );
                out.insert("targetVariableSetID", JsValue::Object(wrap));
            }
            if let Some(mid) = svm.mode_id.as_ref().filter(|s| !s.0.is_empty()) {
                out.insert(
                    "targetVariableModeID",
                    parse_guid(&mid.to_string())
                        .map_or(JsValue::Undefined, |g| JsValue::Object(g.to_js_object())),
                );
            }
            Some(out)
        }
        PrototypeAction::PrototypeConditionalAction(cond) => {
            let raw_blocks = match base.get("conditionalActions") {
                Some(JsValue::Array(arr)) => arr.as_slice(),
                _ => &[],
            };
            let mut written_blocks = Vec::with_capacity(cond.blocks.len());
            for (bi, block) in cond.blocks.iter().enumerate() {
                let raw_block = matching_raw_block(block, raw_blocks, bi);
                let raw_nested_acts = raw_block.and_then(|rb| match rb.get("actions") {
                    Some(JsValue::Array(a)) => Some(a.as_slice()),
                    _ => None,
                });
                let mut acts = Vec::new();
                for (ni, nested) in block.actions.iter().enumerate() {
                    let cand = raw_nested_acts.and_then(|arr| arr.get(ni));
                    let raw_nested = match cand {
                        Some(JsValue::Object(co))
                            if str_prop(co, "connectionType")
                                .as_deref()
                                .unwrap_or("INTERNAL_NODE")
                                == expected_connection_type(nested) =>
                        {
                            co.clone()
                        }
                        _ => JsObject::new(),
                    };
                    if let Some(w) = action_to_figma(nested, &raw_nested, ctx, local_id_counter) {
                        acts.push(JsValue::Object(w));
                    }
                }
                let mut wb = JsObject::new();
                wb.insert("actions", JsValue::Array(acts));
                if let Some(c) = block.condition.value() {
                    wb.insert(
                        "condition",
                        JsValue::Object(data_value_to_figma(
                            c,
                            ctx,
                            raw_block.and_then(|rb| rb.get("condition")),
                        )),
                    );
                }
                written_blocks.push(JsValue::Object(wb));
            }
            out.insert("connectionType", JsValue::string("CONDITIONAL"));
            out.insert("conditionalActions", JsValue::Array(written_blocks));
            Some(out)
        }
        PrototypeAction::PrototypeNodeAction(na) => {
            let target_id = na.node_id.as_ref().filter(|s| !s.0.is_empty())?;
            let target = get_or_create_node_guid(ctx, target_id, local_id_counter)?;
            out.insert("transitionNodeID", JsValue::Object(target.to_js_object()));
            out.insert("connectionType", JsValue::string("INTERNAL_NODE"));
            out.insert(
                "navigationType",
                JsValue::string(navigation_to_figma(na.navigation)),
            );
            let raw_tt = str_prop(base, "transitionType");
            let tt = if let Some(ref rtt) = raw_tt
                && transition_from_figma(Some(rtt.as_str())) == na.transition.type_
            {
                rtt.clone()
            } else if na.navigation == PrototypeNavigationType::ScrollTo
                || na.transition.type_ == PrototypeTransitionType::Instant
            {
                "INSTANT_TRANSITION".to_string()
            } else {
                na.transition.type_.as_str().to_string()
            };
            out.insert("transitionType", JsValue::string(&tt));
            out.insert(
                "transitionDuration",
                JsValue::Number(na.transition.duration),
            );

            let raw_et = str_prop(base, "easingType");
            let typed_here =
                raw_tt.is_none() || transition_from_figma(raw_tt.as_deref()) != na.transition.type_;
            let fallback = typed_here
                && raw_et.is_none()
                && na.transition.type_ != PrototypeTransitionType::Instant
                && na.navigation != PrototypeNavigationType::ScrollTo;
            let written_easing = na.transition.easing.value().copied().or(if fallback {
                Some(PrototypeEasingType::EaseOut)
            } else {
                None
            });
            if let Some(we) = written_easing {
                let custom = matches!(
                    we,
                    PrototypeEasingType::CustomCubicBezier | PrototypeEasingType::CustomSpring
                );
                if custom || easing_from_figma(raw_et.as_deref()) != Some(we) {
                    out.insert("easingType", JsValue::string(easing_to_figma_name(we)));
                    if let Some(curve) = easing_function_of(we, na) {
                        out.insert(
                            "easingFunction",
                            JsValue::Array(curve.into_iter().map(JsValue::Number).collect()),
                        );
                    }
                }
            }
            Some(out)
        }
    }
}

fn interaction_to_figma(
    reaction: &PrototypeReaction,
    raw: Option<&JsObject>,
    ctx: &mut SceneNodeToKiwiContext<'_>,
    local_id_counter: &mut f64,
) -> Option<JsObject> {
    let id = parse_guid(&reaction.id.to_string())?;
    let mut event = match raw.and_then(|r| r.get("event")) {
        Some(JsValue::Object(e)) => e.clone(),
        _ => JsObject::new(),
    };
    event.insert(
        "interactionType",
        JsValue::string(reaction.trigger.type_.as_str()),
    );
    if is_delayed_trigger(reaction.trigger.type_) {
        if reaction.trigger.delay > 0.0 {
            event.insert("transitionTimeout", JsValue::Number(reaction.trigger.delay));
        } else {
            event.remove("transitionTimeout");
        }
    }
    let raw_actions = match raw.and_then(|r| r.get("actions")) {
        Some(JsValue::Array(arr)) => arr.as_slice(),
        _ => &[],
    };
    let mut actions = Vec::new();
    for (idx, act) in reaction.actions.iter().enumerate() {
        let base = match raw_actions.get(idx) {
            Some(JsValue::Object(o)) => o.clone(),
            _ => JsObject::new(),
        };
        if let Some(w) = action_to_figma(act, &base, ctx, local_id_counter) {
            actions.push(JsValue::Object(w));
        }
    }
    if actions.is_empty() {
        return None;
    }
    let mut out = raw.cloned().unwrap_or_default();
    out.insert("id", JsValue::Object(id.to_js_object()));
    out.insert("event", JsValue::Object(event));
    out.insert("actions", JsValue::Array(actions));
    Some(out)
}

pub fn apply_prototype_reactions(
    ctx: &mut SceneNodeToKiwiContext<'_>,
    node: &SceneNode,
    nc: &mut JsObject,
    local_id_counter: &mut f64,
) {
    let raw: Vec<JsObject> = node
        .source
        .value()
        .and_then(|s| {
            s.fig
                .raw_node_fields
                .0
                .iter()
                .find(|(k, _)| k == "prototypeInteractions")
                .map(|(_, v)| v)
        })
        .and_then(|v| match v {
            JsValue::Array(arr) => {
                if arr.iter().all(|i| matches!(i, JsValue::Object(_))) {
                    Some(
                        arr.iter()
                            .filter_map(|i| match i {
                                JsValue::Object(o) => Some(o.clone()),
                                _ => None,
                            })
                            .collect(),
                    )
                } else {
                    None
                }
            }
            _ => None,
        })
        .unwrap_or_default();

    let edited = node
        .source
        .value()
        .is_some_and(|s| s.edited_fields.iter().any(|f| f == "prototypeReactions"));
    let reactions = node
        .prototype_reactions
        .value()
        .map_or(&[][..], Vec::as_slice);
    if !edited && (!raw.is_empty() || reactions.is_empty()) {
        return;
    }

    let mut raw_by_id: HashMap<String, &JsObject> = HashMap::new();
    for inter in &raw {
        if let Some(JsValue::Object(id_obj)) = inter.get("id")
            && let Some(g) = Guid::from_js_object(id_obj)
        {
            raw_by_id.insert(guid_to_string(&g), inter);
        }
    }
    let mut written = Vec::new();
    for r in reactions {
        let raw_match = raw_by_id.get(&r.id.to_string()).copied();
        if let Some(inter) = interaction_to_figma(r, raw_match, ctx, local_id_counter) {
            written.push(JsValue::Object(inter));
        }
    }
    let preserved: Vec<JsValue> = raw
        .iter()
        .filter(|i| !is_modeled_interaction(i))
        .cloned()
        .map(JsValue::Object)
        .collect();
    if written.is_empty() && preserved.is_empty() {
        return;
    }
    written.extend(preserved);
    nc.insert("prototypeInteractions", JsValue::Array(written));
}

pub fn apply_prototype_destination(
    ctx: &mut SceneNodeToKiwiContext<'_>,
    node: &SceneNode,
    nc: &mut JsObject,
) {
    if ctx.overlay_placements.is_none() {
        let mut placements: HashMap<JsString, &'static str> = HashMap::new();
        for layer in ctx.graph.nodes() {
            if let Some(reactions) = layer.prototype_reactions.value() {
                for r in reactions {
                    for a in &r.actions {
                        if let PrototypeAction::PrototypeNodeAction(na) = a
                            && na.navigation == PrototypeNavigationType::Overlay
                            && let Some(nid) = na.node_id.as_ref().filter(|s| !s.0.is_empty())
                        {
                            placements.insert(nid.clone(), na.overlay_position.as_str());
                        }
                    }
                }
            }
        }
        ctx.overlay_placements = Some(placements);
    }
    let Some(node_id) = node.id.value() else {
        return;
    };
    let Some(&placement) = ctx.overlay_placements.as_ref().and_then(|m| m.get(node_id)) else {
        return;
    };
    nc.insert("navigationType", JsValue::string("OVERLAY"));
    let has_raw = node.source.value().is_some_and(|s| {
        s.fig
            .raw_node_fields
            .0
            .iter()
            .any(|(k, _)| k == "overlayPositionType")
    });
    if !has_raw {
        nc.insert("overlayPositionType", JsValue::string(placement));
    }
}
