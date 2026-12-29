//! `set_reactions` (`tools/modify/reactions.ts`) on `figma-api/reactions.ts`: Figma's plugin
//! shape checked against the prototype model, resolved to the layer's `prototypeReactions` and
//! written through the layer proxy, as the accessor does.
//!
//! The tool's argument layer already checks the value with the same Valibot schema
//! (`figmaReactionsSchema`), so the schema branch of `parseFigmaReactions` is what
//! `parseToolArgs` reports; what is left here is the semantic part: ids, conversion, the
//! destinations play can show, and the variant a Change to names.

use js_value::{JsValue, ops};
use scene_graph::scene::Graph;
use scene_graph::types::{JsString, SceneNode};

use super::args;
use super::host::Host;
use super::read::figma_reaction;
use super::shape::{
    Act, S, act, arr, desc, described, opt, opt_default, opt_default_text, opt_default_value, pipe,
};
use super::table::node_id;
use crate::e8::value::{V, obj, s, units};
use crate::{R, kind};

type Text = Vec<u16>;

fn member<'a>(value: &'a JsValue, key: &str) -> Option<&'a JsValue> {
    match value {
        JsValue::Object(object) => object.get(key),
        _ => None,
    }
}

fn text_of(value: Option<&JsValue>) -> Option<&Text> {
    match value {
        Some(JsValue::String(text)) => Some(text),
        _ => None,
    }
}

fn num_of(value: Option<&JsValue>) -> Option<f64> {
    match value {
        Some(JsValue::Number(n)) => Some(*n),
        _ => None,
    }
}

fn list_of(value: Option<&JsValue>) -> Vec<&JsValue> {
    match value {
        Some(JsValue::Array(items)) => items.iter().collect(),
        _ => Vec::new(),
    }
}

fn text(value: &[u16]) -> String {
    String::from_utf16_lossy(value)
}

fn js_string(value: &str) -> JsString {
    JsString(value.encode_utf16().collect())
}

fn failure(message: impl Into<String>) -> String {
    format!(
        "Property \"reactions\" failed validation: {}",
        message.into()
    )
}

/// Whether this is the driver's own error (`InvalidOp`, no API), which must not become a tool
/// result.
fn is_driver_error(message: &str) -> bool {
    message.starts_with("InvalidOp:")
        || message.starts_with("Unported:")
        || message == "no figma api"
}

/// `set_reactions` (`tools/modify/reactions.ts`).
pub fn set_reactions(host: &mut Host<'_>, input: &JsValue) -> R<V> {
    let units = args::text(input, "id").unwrap_or_default();
    let id = JsString(units.clone());
    let Some(node_id) = host.node_by_id(&id)? else {
        return Ok(obj(vec![(
            "error",
            s(&format!("Node \"{}\" not found", id.spelled())),
        )]));
    };
    let value = args::raw(input, "reactions")
        .cloned()
        .unwrap_or(JsValue::Array(Vec::new()));
    // `raw(this, internals).prototypeReactions`: the model shape, read off the layer. `figmaGet`
    // leaves `prototypeReactions` to slice E8, so the field goes through E8's node codec, as the
    // accessor's `raw` and `updateNode` do.
    let previous = reactions_of(host.g, &node_id);
    let page_id = host.g.page_of(&node_id).unwrap_or_default();
    let inherited = match host.g.node(&node_id).map(|node| kind(node).to_owned()) {
        Some(kind) if kind == "INSTANCE" => match host.g.instance_main_component(&node_id) {
            Some(main) => reactions_of(host.g, &main),
            None => Vec::new(),
        },
        _ => Vec::new(),
    };
    let parsed = match parse(
        &value,
        host.script,
        host.g,
        &node_id,
        &page_id,
        &previous,
        &inherited,
    ) {
        Ok(parsed) => parsed,
        Err(message) => {
            return Ok(obj(vec![(
                "error",
                s(crate::error::message_text(&message)),
            )]));
        }
    };
    let patch = match crate::e8::value::to_patch(&obj(vec![("prototypeReactions", V::Arr(parsed))]))
    {
        Ok(patch) => patch,
        Err(message) => {
            if is_driver_error(&message) {
                return Err(message);
            }
            return Ok(obj(vec![(
                "error",
                s(crate::error::message_text(&message)),
            )]));
        }
    };
    if let Err(message) = host.g.update_node(&node_id, patch) {
        if is_driver_error(&message) {
            return Err(message);
        }
        return Ok(obj(vec![(
            "error",
            s(crate::error::message_text(&message)),
        )]));
    }
    let reactions = reactions_of(host.g, &node_id);
    Ok(obj(vec![
        ("id", V::Str(units)),
        (
            "reactions",
            V::Arr(reactions.iter().map(figma_reaction).collect()),
        ),
    ]))
}

/// `parseFigmaReactions(value, context)`: the plugin shape's reactions with their ids kept by
/// position, and a copy of the main's reaction re-ided when the edit changed it.
fn parse(
    value: &JsValue,
    script: &mut sg_script::Script,
    g: &mut Graph,
    node_id: &JsString,
    page_id: &JsString,
    previous: &[V],
    inherited: &[V],
) -> Result<Vec<V>, String> {
    if let Some(reason) = unsupported_kind(value) {
        return Err(failure(reason));
    }
    let mut parsed = Vec::new();
    for (index, reaction) in list_of(Some(value)).into_iter().enumerate() {
        // `const id = context.previous?.[index]?.id ?? generateId()` comes first, so an action
        // the conversion refuses still numbers its reaction.
        let id = previous
            .get(index)
            .and_then(|held| match held.get("id") {
                V::Str(units) => Some(units.clone()),
                _ => None,
            })
            .unwrap_or_else(|| mint_id(script));
        let trigger = to_trigger(member(reaction, "trigger"));
        let mut actions = Vec::new();
        for action in list_of(member(reaction, "actions")) {
            actions.push(to_action(action, g, node_id, page_id, index)?);
        }
        let reaction = obj(vec![
            ("id", V::Str(id)),
            ("trigger", trigger),
            ("actions", V::Arr(actions)),
        ]);
        // One the layer already held unchanged stays as it was, a copy of the main's included.
        if previous
            .get(index)
            .is_some_and(|held| same_reaction(held, &reaction))
        {
            parsed.push(reaction);
            continue;
        }
        parsed.push(as_instance_edit(reaction, inherited, script));
    }
    Ok(parsed)
}

/// A layer's `prototypeReactions` in the model shape, as `raw(this, internals)` reads it.
fn reactions_of(g: &Graph, id: &JsString) -> Vec<V> {
    match g.node(id) {
        Some(node) => match crate::e8::value::node_object(node).get("prototypeReactions") {
            V::Arr(items) => items,
            _ => Vec::new(),
        },
        None => Vec::new(),
    }
}

/// `parseNestedAction(nested, reactionIndex)`: the schema keeps a conditional action's tree open
/// to `v.unknown()`, so each nested object is checked against `actionSchema` here.
fn parse_nested_action(nested: &JsValue, index: usize) -> Result<JsValue, String> {
    if !matches!(nested, JsValue::Object(_)) {
        return Err(failure(format!(
            "reactions[{index}] has a conditional action that is not an object"
        )));
    }
    let parsed = valibot::safe_parse(&action().schema(), nested.clone());
    if parsed.success {
        return Ok(parsed.output);
    }
    let Some(issue) = parsed.issues.unwrap_or_default().into_iter().next() else {
        return Err(failure(format!(
            "reactions[{index}] has a conditional action failing validation"
        )));
    };
    let path = issue_path(&issue);
    Err(failure(format!(
        "reactions[{index}] has a conditional action failing validation: {}{}",
        issue.message,
        if path.is_empty() {
            String::new()
        } else {
            format!(" at {path}")
        }
    )))
}

/// `issuePath(issue.path)`: `.key` for a name, `[index]` for a position.
fn issue_path(issue: &valibot::Issue) -> String {
    let mut path = String::new();
    for item in issue.path.iter().flatten() {
        match &item.key {
            JsValue::String(name) => {
                path.push('.');
                path.push_str(&String::from_utf16_lossy(name));
            }
            JsValue::Number(n) => {
                path.push('[');
                path.push_str(&js_json::number_to_string(*n));
                path.push(']');
            }
            _ => {}
        }
    }
    path
}

/// `generateId()`. A recording counts the ids of reactions apart from those of layers, from 1 in
/// each editor; an app that did would give the reactions of two documents the same ids.
fn mint_id(script: &mut sg_script::Script) -> Vec<u16> {
    if scene_graph::scene::uuid::random_uuid_bytes().is_some() {
        return pen::read::ids::generate_id().encode_utf16().collect();
    }
    let Ok(id) = crate::driver::with_editor(script, |e| {
        e.e10.reaction_ids += 1;
        Ok(format!(
            "{}:{}",
            pen::read::ids::session(),
            e.e10.reaction_ids
        ))
    }) else {
        return Vec::new();
    };
    id.encode_utf16().collect()
}

/// `asInstanceEdit(reaction, inherited)`: a reaction under one of the main's ids that the edit
/// changed becomes the instance's own, with an id of its own.
fn as_instance_edit(reaction: V, inherited: &[V], script: &mut sg_script::Script) -> V {
    let Some(main) = inherited.iter().find(|candidate| {
        matches!((candidate.get("id"), reaction.get("id")), (V::Str(a), V::Str(b)) if a == b)
    }) else {
        return reaction;
    };
    if same_reaction(main, &reaction) {
        return reaction;
    }
    let id = mint_id(script);
    match reaction {
        V::Obj(mut fields) => {
            for (key, value) in &mut fields {
                if key == &units("id") {
                    *value = V::Str(id.clone());
                }
            }
            V::Obj(fields)
        }
        other => other,
    }
}

/// `sameReaction`: the reactions equal but for their ids.
fn same_reaction(left: &V, right: &V) -> bool {
    let (V::Obj(left), V::Obj(right)) = (left, right) else {
        return false;
    };
    let fields = |value: &[(Text, V)]| -> Vec<(Text, V)> {
        value
            .iter()
            .filter(|(key, _)| key != &units("id"))
            .cloned()
            .collect()
    };
    let left = fields(left);
    let right = fields(right);
    left.len() == right.len()
        && left.iter().all(|(key, value)| {
            right
                .iter()
                .find(|(other, _)| other == key)
                .is_some_and(|(_, other)| same_value(value, other))
        })
}

fn same_value(left: &V, right: &V) -> bool {
    match (left, right) {
        (V::Undef, V::Undef)
        | (V::Null, V::Null)
        | (V::Other(_), V::Other(_))
        | (V::Func, V::Func)
        | (V::Mixed, V::Mixed) => true,
        (V::Bool(a), V::Bool(b)) => a == b,
        (V::Num(a), V::Num(b)) => a == b,
        (V::Str(a), V::Str(b)) => a == b,
        (V::Node(a), V::Node(b)) => a == b,
        (V::Bytes(a), V::Bytes(b)) => a == b,
        (V::Arr(a), V::Arr(b)) => {
            a.len() == b.len() && a.iter().zip(b).all(|(a, b)| same_value(a, b))
        }
        (V::Obj(a), V::Obj(b)) => {
            a.len() == b.len()
                && a.iter().all(|(key, value)| {
                    b.iter()
                        .find(|(other, _)| other == key)
                        .is_some_and(|(_, other)| same_value(value, other))
                })
        }
        _ => false,
    }
}

fn to_trigger(trigger: Option<&JsValue>) -> V {
    let kind = text_of(member(trigger.unwrap_or(&JsValue::Null), "type"))
        .map_or_else(String::new, |value| text(value));
    let delay = if kind == "AFTER_TIMEOUT" {
        num_of(member(trigger.unwrap_or(&JsValue::Null), "timeout")).unwrap_or(0.0)
    } else {
        num_of(member(trigger.unwrap_or(&JsValue::Null), "delay")).unwrap_or(0.0)
    };
    obj(vec![("type", s(&kind)), ("delay", V::Num(delay))])
}

fn to_action(
    action: &JsValue,
    g: &mut Graph,
    node_id: &JsString,
    page_id: &JsString,
    index: usize,
) -> Result<V, String> {
    let kind = text_of(member(action, "type")).map_or_else(String::new, |value| text(value));
    if kind == "BACK" || kind == "CLOSE" {
        return Ok(obj(vec![("type", s(&kind))]));
    }
    if kind == "SET_VARIABLE" {
        let variable_id = match text_of(member(action, "variableId")) {
            Some(id) => V::Str(id.clone()),
            None => V::Null,
        };
        let value = member(action, "variableValue")
            .cloned()
            .unwrap_or(JsValue::Null);
        return Ok(obj(vec![
            ("type", s("SET_VARIABLE")),
            ("variableId", variable_id),
            ("value", plain(&value)),
        ]));
    }
    if kind == "SET_VARIABLE_MODE" {
        let id = |key: &str| match text_of(member(action, key)) {
            Some(id) => V::Str(id.clone()),
            None => V::Null,
        };
        return Ok(obj(vec![
            ("type", s("SET_VARIABLE_MODE")),
            ("collectionId", id("variableCollectionId")),
            ("modeId", id("variableModeId")),
        ]));
    }
    if kind == "CONDITIONAL" {
        let mut blocks = Vec::new();
        for block in list_of(member(action, "conditionalBlocks")) {
            let mut fields = Vec::new();
            if let Some(condition) = member(block, "condition") {
                fields.push(("condition", plain(condition)));
            }
            let mut actions = Vec::new();
            for nested in list_of(member(block, "actions")) {
                let parsed = parse_nested_action(nested, index)?;
                actions.push(to_action(&parsed, g, node_id, page_id, index)?);
            }
            fields.push(("actions", V::Arr(actions)));
            blocks.push(obj(fields));
        }
        return Ok(obj(vec![
            ("type", s("CONDITIONAL")),
            ("blocks", V::Arr(blocks)),
        ]));
    }
    let destination_id = resolve_destination(action, g, node_id, index)?;
    assert_destination(&destination_id, action, g, node_id, page_id, index)?;
    let navigation =
        text_of(member(action, "navigation")).map_or_else(String::new, |value| text(value));
    let overlay = if navigation == "OVERLAY" {
        text_of(member(action, "overlayRelativePosition"))
            .map_or_else(|| "CENTER".to_owned(), |value| text(value))
    } else {
        "CENTER".to_owned()
    };
    Ok(obj(vec![
        ("type", s("NODE")),
        ("nodeId", V::Str(destination_id)),
        ("navigation", s(&navigation)),
        ("transition", model_transition(member(action, "transition"))),
        ("overlayPosition", s(&overlay)),
    ]))
}

fn model_transition(transition: Option<&JsValue>) -> V {
    let transition = transition.unwrap_or(&JsValue::Null);
    let kind = text_of(member(transition, "type")).map_or_else(String::new, |value| text(value));
    let duration = num_of(member(transition, "duration")).unwrap_or(0.0);
    let mut fields = vec![("type", s(&kind)), ("duration", V::Num(duration))];
    if let Some(easing) = text_of(member(
        member(transition, "easing").unwrap_or(&JsValue::Null),
        "type",
    )) {
        fields.push(("easing", s(&text(easing))));
    }
    obj(fields)
}

fn resolve_destination(
    action: &JsValue,
    g: &mut Graph,
    node_id: &JsString,
    index: usize,
) -> Result<Text, String> {
    let at = format!("reactions[{index}]");
    let destination = text_of(member(action, "destinationId"));
    let properties = member(action, "variantProperties");
    let navigation =
        text_of(member(action, "navigation")).map_or_else(String::new, |value| text(value));
    if destination.is_some() && properties.is_some() {
        return Err(failure(format!(
            "{at} names both destinationId and variantProperties; give one"
        )));
    }
    if let Some(properties) = properties {
        if navigation != "CHANGE_TO" {
            return Err(failure(format!(
                "{at}: variantProperties is for CHANGE_TO only, not {navigation}"
            )));
        }
        return variant_by_properties(properties, g, node_id, &at);
    }
    match destination {
        Some(destination) => Ok(destination.clone()),
        None => Err(failure(if navigation == "CHANGE_TO" {
            format!(
                "{at} must name the variant it Changes to, in destinationId or variantProperties"
            )
        } else {
            format!("{at} must name the layer it goes to, in destinationId")
        })),
    }
}

/// The id of the variant of the sets around the layer whose properties are `properties`.
fn variant_by_properties(
    properties: &JsValue,
    g: &mut Graph,
    node_id: &JsString,
    at: &str,
) -> Result<Text, String> {
    let sets = g.variant_sets_around(node_id);
    let Some(nearest) = sets.first().cloned() else {
        return Err(failure(format!(
            "{at}: only a variant, an instance of one, or a layer inside one can Change to another variant"
        )));
    };
    let wanted_pairs: Vec<(Text, Text)> = match properties {
        JsValue::Object(object) => object
            .iter()
            .filter_map(|(key, value)| match value {
                JsValue::String(value) => Some((key.to_vec(), value.clone())),
                _ => None,
            })
            .collect(),
        _ => Vec::new(),
    };
    let wanted = wanted_pairs
        .iter()
        .map(|(name, value)| format!("{}={}", text(name), text(value)))
        .collect::<Vec<_>>()
        .join(", ");
    for set in &sets {
        let mut matches: Vec<(JsString, String)> = Vec::new();
        for child in g.get_children(set) {
            let Some(node) = g.node(&child) else {
                continue;
            };
            if kind(node) != "COMPONENT" {
                continue;
            }
            let name = node
                .name
                .value()
                .map_or_else(Vec::new, |name| name.0.clone());
            let mut values: Vec<(Text, Text)> = parse_variant_name(&name);
            if let Some(record) = node.component_property_values.value() {
                for (key, value) in &record.0 {
                    match values.iter_mut().find(|(k, _)| k == &key.0) {
                        Some(entry) => entry.1 = value.0.clone(),
                        None => values.push((key.0.clone(), value.0.clone())),
                    }
                }
            }
            let matches_all = wanted_pairs
                .iter()
                .all(|(name, value)| values.iter().any(|(k, v)| k == name && v == value));
            if matches_all {
                matches.push((child.clone(), js_name(node)));
            }
        }
        if matches.len() == 1 {
            let (id, _) = &matches[0];
            return Ok(id.0.clone());
        }
        if matches.len() > 1 {
            let names = matches
                .iter()
                .map(|(_, name)| format!("\"{name}\""))
                .collect::<Vec<_>>()
                .join(", ");
            let set_name = g.node(set).map_or_else(String::new, js_name);
            return Err(failure(format!(
                "{at}: {wanted} matches {} variants of {set_name} ({names}); name every property of the variant",
                matches.len()
            )));
        }
    }
    let nearest_name = g.node(&nearest).map_or_else(String::new, js_name);
    Err(failure(format!(
        "{at}: no variant of {nearest_name} with {wanted}"
    )))
}

fn js_name(node: &SceneNode) -> String {
    node.name
        .value()
        .map_or_else(String::new, |name| text(&name.0))
}

/// `parseVariantName(name)`: `Property=Value` pairs, the later of a repeated key winning.
fn parse_variant_name(name: &[u16]) -> Vec<(Text, Text)> {
    let mut values: Vec<(Text, Text)> = Vec::new();
    for part in name.split(|u| *u == u16::from(b',')) {
        let part = trim(part);
        let Some(eq) = part.iter().position(|u| *u == u16::from(b'=')) else {
            continue;
        };
        let key = trim(&part[..eq]).to_vec();
        let value = trim(&part[eq + 1..]).to_vec();
        match values.iter_mut().find(|(k, _)| *k == key) {
            Some(entry) => entry.1 = value,
            None => values.push((key, value)),
        }
    }
    values
}

fn trim(text: &[u16]) -> &[u16] {
    let space = |u: &u16| ops::is_js_space(char::from_u32(u32::from(*u)).unwrap_or('\0'));
    let start = text.iter().position(|u| !space(u)).unwrap_or(text.len());
    let end = text
        .iter()
        .rposition(|u| !space(u))
        .map_or(start, |i| i + 1);
    &text[start..end]
}

fn assert_destination(
    destination_id: &[u16],
    action: &JsValue,
    g: &Graph,
    node_id: &JsString,
    page_id: &JsString,
    index: usize,
) -> Result<(), String> {
    let at = format!("reactions[{index}]");
    let id = JsString(destination_id.to_vec());
    let Some(destination) = g.node(&id) else {
        return Err(failure(format!(
            "no layer {} at {at}.actions[0].destinationId",
            js_string(&text(destination_id)).spelled()
        )));
    };
    let navigation =
        text_of(member(action, "navigation")).map_or_else(String::new, |value| text(value));
    if navigation == "CHANGE_TO" {
        return assert_variant(destination, g, node_id, &at);
    }
    if navigation == "SCROLL_TO" {
        return assert_scroll_target(destination, g, node_id, page_id, &at);
    }
    let parent = destination
        .parent_id
        .value()
        .and_then(|parent| parent.as_ref());
    if kind(destination) != "FRAME" || parent != Some(page_id) {
        return Err(failure(format!(
            "{at} must navigate to a top-level frame on the same page, not {} \"{}\"",
            kind(destination),
            js_name(destination)
        )));
    }
    Ok(())
}

fn assert_variant(
    destination: &SceneNode,
    g: &Graph,
    node_id: &JsString,
    at: &str,
) -> Result<(), String> {
    let sets = g.variant_sets_around(node_id);
    let Some(nearest) = sets.first().cloned() else {
        return Err(failure(format!(
            "{at}: only a variant, an instance of one, or a layer inside one can Change to another variant"
        )));
    };
    let in_set = destination
        .parent_id
        .value()
        .and_then(|parent| parent.as_ref())
        .is_some_and(|parent| sets.iter().any(|set| set == parent));
    if kind(destination) != "COMPONENT" || !in_set {
        let nearest_name = g.node(&nearest).map_or_else(String::new, js_name);
        return Err(failure(format!(
            "{at} must Change to a variant of {nearest_name}, not {} \"{}\"",
            kind(destination),
            js_name(destination)
        )));
    }
    Ok(())
}

fn assert_scroll_target(
    destination: &SceneNode,
    g: &Graph,
    node_id: &JsString,
    page_id: &JsString,
    at: &str,
) -> Result<(), String> {
    let top = g
        .closest(node_id, &mut |_, node| {
            Ok(node.parent_id.value().and_then(|parent| parent.as_ref()) == Some(page_id))
        })
        .ok()
        .flatten();
    let inside = match (top.as_ref(), destination.id.value()) {
        (Some(top), Some(id)) => id != top && g.is_descendant(id, top),
        _ => false,
    };
    if !inside {
        return Err(failure(format!(
            "{at} must Scroll to a layer inside the same top-level frame, not {} \"{}\"",
            kind(destination),
            js_name(destination)
        )));
    }
    Ok(())
}

/// `unsupportedKind(value)`: Figma's first unsupported trigger or action kind.
fn unsupported_kind(value: &JsValue) -> Option<String> {
    let JsValue::Array(reactions) = value else {
        return None;
    };
    for reaction in reactions {
        let trigger = member(reaction, "trigger");
        if let Some(kind) = text_of(member(trigger.unwrap_or(&JsValue::Null), "type")) {
            let kind = text(kind);
            if matches!(
                kind.as_str(),
                "ON_DRAG" | "MOUSE_UP" | "MOUSE_DOWN" | "ON_KEY_DOWN"
            ) {
                return Some(format!(
                    "a prototype starts from ON_CLICK, ON_HOVER, ON_PRESS, MOUSE_ENTER, MOUSE_LEAVE or AFTER_TIMEOUT, not {kind}"
                ));
            }
        }
        for action in list_of(member(reaction, "actions")) {
            if let Some(reason) = unsupported_action_reason(action) {
                return Some(reason);
            }
        }
    }
    None
}

fn unsupported_action_reason(action: &JsValue) -> Option<String> {
    let kind = text_of(member(action, "type"))?;
    let kind = text(kind);
    if kind == "URL" {
        return Some(format!("an action is NODE, BACK or CLOSE, not {kind}"));
    }
    if kind == "CONDITIONAL" {
        for block in list_of(member(action, "conditionalBlocks")) {
            for nested in list_of(member(block, "actions")) {
                if let Some(reason) = unsupported_action_reason(nested) {
                    return Some(reason);
                }
            }
        }
    }
    None
}

/// `set_reactions`'s input (`tools/modify/reactions.ts`): `{ id, reactions }`, the reactions in
/// Figma's plugin shape as `figmaReactionsSchema` reads them.
pub(super) fn input() -> S {
    S::Strict(vec![
        ("id", node_id()),
        (
            "reactions",
            described(arr(reaction()), REACTIONS_DESCRIPTION),
        ),
    ])
}

/// The `reactionsInputSchema` description (`tools/modify/reactions.ts`).
const REACTIONS_DESCRIPTION: &str = "Prototype connections in Figma's plugin shape: [{ trigger: { type: 'ON_CLICK' | 'ON_HOVER' | 'ON_PRESS' } | { type: 'MOUSE_ENTER' | 'MOUSE_LEAVE', delay?: seconds } | { type: 'AFTER_TIMEOUT', timeout: seconds }, actions: [{ type: 'NODE', destinationId, navigation: 'NAVIGATE' | 'OVERLAY' | 'CHANGE_TO' | 'SCROLL_TO', transition: { type: 'INSTANT' | 'DISSOLVE' | 'SMART_ANIMATE', duration: seconds, easing?: { type: 'EASE_OUT' | 'EASE_IN' | 'EASE_IN_AND_OUT' | 'LINEAR' } }, overlayRelativePosition?: 'CENTER' | ... } | { type: 'BACK' } | { type: 'CLOSE' }] }]. NAVIGATE and OVERLAY point at a top-level frame on the same page; CHANGE_TO at another variant of the set the layer is a variant of, an instance of, or inside (set it once on the main component variant and every instance gets it), named by destinationId or by variantProperties such as { State: \"Hover\" }; SCROLL_TO at a layer in the layer's top-level frame. ON_HOVER and ON_PRESS undo their action when the pointer leaves or lifts. SMART_ANIMATE moves the layers two frames or variants share by name and place, and fades the rest; easing defaults to EASE_OUT.";

/// `PROTOTYPE_EASINGS` (`scene-graph/src/constants.ts`).
const EASINGS: [&str; 13] = [
    "EASE_OUT",
    "EASE_IN",
    "EASE_IN_AND_OUT",
    "LINEAR",
    "EASE_IN_BACK",
    "EASE_OUT_BACK",
    "EASE_IN_AND_OUT_BACK",
    "GENTLE",
    "QUICK",
    "BOUNCY",
    "SLOW",
    "CUSTOM_CUBIC_BEZIER",
    "CUSTOM_SPRING",
];

/// `secondsSchema`: `v.pipe(v.number(), v.minValue(0))`.
fn seconds() -> S {
    pipe(S::Num, vec![act(Act::MinVal(0.0))])
}

/// `reactionSchema`.
fn reaction() -> S {
    S::Strict(vec![
        ("trigger", trigger()),
        ("actions", pipe(arr(action()), vec![act(Act::MinLen(1.0))])),
    ])
}

/// `triggerSchema`.
fn trigger() -> S {
    S::Variant(
        "type",
        vec![
            S::Strict(vec![(
                "type",
                S::Pick(vec!["ON_CLICK", "ON_HOVER", "ON_PRESS"]),
            )]),
            S::Strict(vec![
                ("type", S::Lit("AFTER_TIMEOUT")),
                ("timeout", seconds()),
            ]),
            S::Strict(vec![
                ("type", S::Pick(vec!["MOUSE_ENTER", "MOUSE_LEAVE"])),
                ("delay", opt_default(seconds(), 0.0)),
                ("deprecatedVersion", opt(S::Bool)),
            ]),
        ],
    )
}

/// `actionSchema`.
fn action() -> S {
    S::Variant(
        "type",
        vec![
            node_action(),
            S::Strict(vec![("type", S::Lit("BACK"))]),
            S::Strict(vec![("type", S::Lit("CLOSE"))]),
            S::Strict(vec![
                ("type", S::Lit("SET_VARIABLE")),
                ("variableId", opt(S::Str)),
                ("variableValue", S::VariableData),
            ]),
            S::Strict(vec![
                ("type", S::Lit("SET_VARIABLE_MODE")),
                ("variableCollectionId", opt(S::Str)),
                ("variableModeId", opt(S::Str)),
            ]),
            S::Strict(vec![
                ("type", S::Lit("CONDITIONAL")),
                (
                    "conditionalBlocks",
                    arr(S::Strict(vec![
                        ("condition", opt(S::VariableData)),
                        ("actions", arr(S::Unknown)),
                    ])),
                ),
            ]),
        ],
    )
}

/// `nodeActionSchema`.
fn node_action() -> S {
    S::Strict(vec![
        ("type", S::Lit("NODE")),
        (
            "destinationId",
            opt(pipe(
                S::Str,
                vec![
                    act(Act::MinLen(1.0)),
                    desc(
                        "NAVIGATE/OVERLAY: a top-level frame on the page; CHANGE_TO: a variant of the set the layer is a variant of, an instance of, or inside; SCROLL_TO: a layer in the layer's top-level frame. Omit only for CHANGE_TO, and name the variant with variantProperties.",
                    ),
                ],
            )),
        ),
        (
            "variantProperties",
            opt(pipe(
                S::Dict(Box::new(S::Str)),
                vec![
                    act(Act::MinEntries(1.0)),
                    desc(
                        "CHANGE_TO: the values of the variant to change to, in the layer's nearest component set, such as { State: \"Hover\" }. Name every property of a set whose variants share values, as a partial match is refused. Resolved to the variant, so get_reactions reads it back as a destinationId.",
                    ),
                ],
            )),
        ),
        (
            "navigation",
            S::Pick(vec!["NAVIGATE", "OVERLAY", "CHANGE_TO", "SCROLL_TO"]),
        ),
        (
            "transition",
            opt_default_value(transition(), {
                let mut object = js_value::JsObject::new();
                object.insert("type", JsValue::String("INSTANT".encode_utf16().collect()));
                object.insert("duration", JsValue::Number(0.0));
                JsValue::Object(object)
            }),
        ),
        (
            "overlayRelativePosition",
            opt_default_text(
                S::Pick(vec![
                    "CENTER",
                    "TOP_LEFT",
                    "TOP_CENTER",
                    "TOP_RIGHT",
                    "BOTTOM_LEFT",
                    "BOTTOM_CENTER",
                    "BOTTOM_RIGHT",
                ]),
                "CENTER",
            ),
        ),
    ])
}

/// `transitionSchema`.
fn transition() -> S {
    S::Strict(vec![
        (
            "type",
            S::Pick(vec!["INSTANT", "DISSOLVE", "SMART_ANIMATE"]),
        ),
        ("duration", seconds()),
        (
            "easing",
            opt(S::Strict(vec![("type", S::Pick(EASINGS.to_vec()))])),
        ),
    ])
}

/// A validated plugin-shape JSON value as a model `V` (no markers).
fn plain(value: &JsValue) -> V {
    match value {
        JsValue::Null => V::Null,
        JsValue::Undefined => V::Undef,
        JsValue::Bool(b) => V::Bool(*b),
        JsValue::Number(n) => V::Num(*n),
        JsValue::String(text) => V::Str(text.clone()),
        JsValue::Array(items) => V::Arr(items.iter().map(plain).collect()),
        JsValue::Object(object) => V::Obj(
            object
                .iter()
                .map(|(key, value)| (key.to_vec(), plain(value)))
                .collect(),
        ),
        _ => V::Undef,
    }
}
