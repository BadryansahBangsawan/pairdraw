//! The variables tools of `tools/variables/` (`read.ts`, `collections.ts`, `values.ts`,
//! `bindings.ts`, `unbind.ts`): each reads the document's variables through `figma.variables`
//! (slice E8's `figma_variables.rs`) and its records through `figma.graph`.

use js_value::JsValue;
use scene_graph::scene::variables::{VarType, VarValue, Variable};
use scene_graph::types::JsString;

use super::args;
use super::components::failure;
use super::host::Host;
use super::json::not_found;
use crate::R;
use crate::driver::with_editor;
use crate::e7::Scope;
use crate::e8::figma_variables::color_value;
use crate::e8::value::{self, V, obj, units};

fn text_error(parts: &[&[u16]]) -> V {
    obj(vec![("error", V::Str(parts.concat()))])
}

fn arg_text(input: &JsValue, key: &str) -> JsString {
    JsString(args::text(input, key).unwrap_or_default())
}

fn arg_type(input: &JsValue) -> Option<VarType> {
    args::text(input, "type").and_then(|t| VarType::parse(&t))
}

/// A stored variable as `JSON.stringify` writes it, read back as a tool value.
fn variable_value(variable: &Variable) -> V {
    let mut text = Vec::new();
    scene_graph::scene::variables::model::enc_variable(variable, &mut text);
    decode(&text)
}

fn decode(text: &[u16]) -> V {
    match js_json::parse(text) {
        Some(json) => value::decode(&json, true),
        None => V::Undef,
    }
}

fn record(host: &mut Host<'_>, id: &JsString) -> R<Option<V>> {
    Ok(host.g.vars().variables().get(id).map(variable_value))
}

fn collection_value(host: &mut Host<'_>, id: &JsString) -> R<Option<V>> {
    Ok(host.g.vars().collections().get(id).map(|c| {
        let mut text = Vec::new();
        scene_graph::scene::variables::model::enc_collection(c, &mut text);
        decode(&text)
    }))
}

/// `documentVariables(figma, type)`.
fn document_variables(host: &mut Host<'_>, type_: Option<VarType>) -> R<Vec<V>> {
    let ids = crate::Editor::fv_local_variables(host.g, type_);
    let mut out = Vec::new();
    for id in ids {
        if let Some(found) = record(host, &id)? {
            out.push(found);
        }
    }
    Ok(out)
}

fn listing(key: &str, items: Vec<V>) -> V {
    obj(vec![
        ("count", V::Num(items.len() as f64)),
        (key, V::Arr(items)),
    ])
}

pub fn list_variables(host: &mut Host<'_>, input: &JsValue) -> R<V> {
    let found = document_variables(host, arg_type(input))?;
    Ok(listing("variables", found))
}

pub fn get_variable(host: &mut Host<'_>, input: &JsValue) -> R<V> {
    let id = arg_text(input, "id");
    Ok(match record(host, &id)? {
        Some(found) => found,
        None => text_error(&[&units("Variable \""), &id.0, &units("\" not found")]),
    })
}

/// `String.prototype.toLowerCase` over UTF-16 text.
fn lower(text: &[u16]) -> String {
    String::from_utf16_lossy(text).to_lowercase()
}

pub fn find_variables(host: &mut Host<'_>, input: &JsValue) -> R<V> {
    let query = lower(&args::text(input, "query").unwrap_or_default());
    let found = document_variables(host, arg_type(input))?;
    let kept: Vec<V> = found
        .into_iter()
        .filter(|variable| match variable.get("name") {
            V::Str(name) => lower(&name).contains(&query),
            _ => false,
        })
        .collect();
    Ok(listing("variables", kept))
}

pub fn list_collections(host: &mut Host<'_>, _input: &JsValue) -> R<V> {
    let ids = host.g.live_collections();
    let mut items = Vec::new();
    for id in ids {
        if let Some(found) = collection_value(host, &id)? {
            items.push(found);
        }
    }
    Ok(listing("collections", items))
}

pub fn get_collection(host: &mut Host<'_>, input: &JsValue) -> R<V> {
    let id = arg_text(input, "id");
    let Some(V::Obj(mut fields)) = collection_value(host, &id)? else {
        return Ok(text_error(&[
            &units("Collection \""),
            &id.0,
            &units("\" not found"),
        ]));
    };
    let mode = host.g.get_active_mode_id(&id);
    value::assign(&mut fields, &obj(vec![("activeModeId", V::Str(mode.0))]));
    Ok(V::Obj(fields))
}

pub fn create_collection(host: &mut Host<'_>, input: &JsValue) -> R<V> {
    let name = arg_text(input, "name");
    let g = &mut *host.g;
    let id = with_editor(host.script, |e| e.fv_create_collection(g, &name))?;
    Ok(collection_value(host, &id)?.unwrap_or(V::Undef))
}

pub fn delete_collection(host: &mut Host<'_>, input: &JsValue) -> R<V> {
    let id = arg_text(input, "id");
    if !host.g.vars().collections().contains_key(&id) {
        return Ok(text_error(&[
            &units("Collection \""),
            &id.0,
            &units("\" not found"),
        ]));
    }
    let g = &mut *host.g;
    with_editor(host.script, |e| e.fv_remove_collection(g, &id))?;
    Ok(obj(vec![("deleted", V::Str(id.0))]))
}

/// `parseVariableValue(type, value, profile)`: `None` for a colour that does not parse.
fn parse_value(host: &Host<'_>, type_: VarType, text: &[u16]) -> R<Option<VarValue>> {
    Ok(match type_ {
        VarType::Color => {
            let profile = String::from_utf16_lossy(&host.g.document_color_space.0);
            let parsed =
                core_tool_color::tool_color(&JsValue::String(text.to_vec()), Some(profile))?;
            let JsValue::Object(fields) = &parsed else {
                return Ok(None);
            };
            if fields.contains_key("error") {
                return Ok(None);
            }
            let channel = |key: &str| match fields.get(key) {
                Some(JsValue::Number(n)) => Some(*n),
                _ => None,
            };
            Some(color_value(
                channel("r").unwrap_or(0.0),
                channel("g").unwrap_or(0.0),
                channel("b").unwrap_or(0.0),
                channel("a"),
            ))
        }
        VarType::Float => Some(VarValue::Num(js_value::ops::string_to_number(text))),
        VarType::Boolean => Some(VarValue::Bool(text == units("true").as_slice())),
        VarType::String => Some(VarValue::Str(JsString(text.to_vec()))),
    })
}

/// A parsed value as the tool echoes it.
fn echo(value: &VarValue) -> V {
    match value {
        VarValue::Num(n) => V::Num(*n),
        VarValue::Bool(b) => V::Bool(*b),
        VarValue::Str(text) => V::Str(text.0.clone()),
        VarValue::Color(c) => obj(vec![
            ("r", V::Num(c.r)),
            ("g", V::Num(c.g)),
            ("b", V::Num(c.b)),
            ("a", V::Num(c.a)),
        ]),
        _ => V::Undef,
    }
}

pub fn create_variable(host: &mut Host<'_>, input: &JsValue) -> R<V> {
    let type_ = arg_type(input).unwrap_or(VarType::String);
    let given = args::text(input, "value");
    let mut value = None;
    if let Some(text) = &given {
        value = parse_value(host, type_, text)?;
        if value.is_none() {
            return Ok(text_error(&[
                &units("\""),
                text,
                &units("\" is not a "),
                &units(type_.as_str()),
                &units(" value"),
            ]));
        }
        if matches!(value, Some(VarValue::Num(n)) if !n.is_finite()) {
            return Ok(text_error(&[
                &units("\""),
                text,
                &units("\" is not a number"),
            ]));
        }
    }
    let name = arg_text(input, "name");
    let collection = arg_text(input, "collection_id");
    let g = &mut *host.g;
    let id = with_editor(host.script, |e| {
        let id = e.fv_create_variable(g, &name, &collection, type_)?;
        if let Some(value) = &value {
            let modes: Vec<JsString> = g
                .vars()
                .variables()
                .get(&id)
                .map(|v| v.values_by_mode.0.iter().map(|(m, _)| m.clone()).collect())
                .unwrap_or_default();
            for mode in modes {
                e.fv_set_value_for_mode(g, &id, &mode, value.clone())?;
            }
        }
        Ok(id)
    })?;
    Ok(record(host, &id)?.unwrap_or(V::Undef))
}

pub fn set_variable(host: &mut Host<'_>, input: &JsValue) -> R<V> {
    let id = arg_text(input, "id");
    let mode = arg_text(input, "mode");
    let text = args::text(input, "value").unwrap_or_default();
    let Some(type_) = host.g.vars().variables().get(&id).map(|v| v.type_) else {
        return Ok(text_error(&[
            &units("Variable \""),
            &id.0,
            &units("\" not found"),
        ]));
    };
    let Some(parsed) = parse_value(host, type_, &text)? else {
        return Ok(text_error(&[
            &units("\""),
            &text,
            &units("\" is not a "),
            &units(type_.as_str()),
            &units(" value"),
        ]));
    };
    let g = &mut *host.g;
    with_editor(host.script, |e| {
        e.fv_set_value_for_mode(g, &id, &mode, parsed.clone())
    })?;
    Ok(obj(vec![
        ("id", V::Str(id.0)),
        ("mode", V::Str(mode.0)),
        ("value", echo(&parsed)),
    ]))
}

pub fn delete_variable(host: &mut Host<'_>, input: &JsValue) -> R<V> {
    let id = arg_text(input, "id");
    if !host.g.vars().variables().contains_key(&id) {
        return Ok(text_error(&[
            &units("Variable \""),
            &id.0,
            &units("\" not found"),
        ]));
    }
    let g = &mut *host.g;
    with_editor(host.script, |e| e.fv_remove_variable(g, &id))?;
    Ok(obj(vec![("deleted", V::Str(id.0))]))
}

/// The members every plain object inherits.
const PROTOTYPE_KEYS: [&str; 12] = [
    "constructor",
    "toString",
    "valueOf",
    "hasOwnProperty",
    "isPrototypeOf",
    "propertyIsEnumerable",
    "toLocaleString",
    "__proto__",
    "__defineGetter__",
    "__defineSetter__",
    "__lookupGetter__",
    "__lookupSetter__",
];

/// A thrown `Unported` or `InvalidOp` error is not a JavaScript error: it ends the tool run.
fn is_driver_error(error: &str) -> bool {
    error.starts_with("Unported:") || error.starts_with("InvalidOp:")
}

pub fn bind_variable(host: &mut Host<'_>, input: &JsValue) -> R<V> {
    let node_id = arg_text(input, "node_id");
    let field = args::text(input, "field").unwrap_or_default();
    let variable_id = arg_text(input, "variable_id");
    if host.node_by_id(&node_id)?.is_none() {
        return Ok(text_error(&[
            &units("Node \""),
            &node_id.0,
            &units("\" not found"),
        ]));
    }
    if !host.g.vars().variables().contains_key(&variable_id) {
        return Ok(text_error(&[
            &units("Variable \""),
            &variable_id.0,
            &units("\" not found"),
        ]));
    }
    host.fresh()?;
    let g = &mut *host.g;
    let field_text = String::from_utf16_lossy(&field);
    let bound = with_editor(host.script, |e| {
        if g.node(&node_id).is_none() {
            return Err(format!("Error: No node {}", node_id.spelled()));
        }
        g.bind_variable(&node_id, &field_text, &variable_id)?;
        // `reconcileVariableLayouts` reads the graph through `figma.graph`, which lays out first.
        e.flush_pending_layout(g)?;
        e.reconcile_variable_layouts(g, &Scope::Subtrees(vec![node_id.clone()]))?;
        Ok(())
    });
    if let Err(message) = bound {
        if is_driver_error(&message) {
            return Err(message);
        }
        return Ok(failure(&message));
    }
    Ok(obj(vec![
        ("node_id", V::Str(node_id.0)),
        ("field", V::Str(field)),
        ("variable_id", V::Str(variable_id.0)),
    ]))
}

pub fn unbind_variable(host: &mut Host<'_>, input: &JsValue) -> R<V> {
    let node_id = arg_text(input, "node_id");
    let field = args::text(input, "field").unwrap_or_default();
    host.fresh()?;
    let field_text = String::from_utf16_lossy(&field);
    let Some(node) = host.g.node(&node_id) else {
        return Ok(not_found(&node_id));
    };
    // `rawNode.boundVariables[field]` reads a name `Object.prototype` has as a bound function,
    // and the graph then records the layer as edited; that path is not ported.
    if PROTOTYPE_KEYS.iter().any(|k| units(k) == field) {
        return Err(crate::e8::unported(
            "unbinding a name every object inherits (slice E10)",
        ));
    }
    let bound = node
        .bound_variables
        .value()
        .and_then(|b| b.0.iter().find(|(k, _)| k.0 == field))
        .is_some_and(|(_, id)| !id.0.is_empty());
    if !bound {
        return Ok(text_error(&[
            &units("No binding found for field \""),
            &field,
            &units("\" on node \""),
            &node_id.0,
            &units("\""),
        ]));
    }
    let g = &mut *host.g;
    with_editor(host.script, |e| {
        let name = g.node(&node_id).map(|n| n.name.clone());
        let present = g
            .node(&node_id)
            .and_then(|n| n.bound_variables.value())
            .is_some_and(|b| b.0.iter().any(|(k, _)| k.0 == field));
        if !present {
            let name = name
                .as_ref()
                .and_then(|n| n.value())
                .map(JsString::spelled)
                .unwrap_or_default();
            return Err(format!(
                "Error: {name} has no variable bound to {field_text}"
            ));
        }
        g.unbind_variable(&node_id, &field_text)?;
        e.flush_pending_layout(g)?;
        e.reconcile_variable_layouts(g, &Scope::Subtrees(vec![node_id.clone()]))?;
        Ok(())
    })?;
    Ok(obj(vec![
        ("unbound", V::Bool(true)),
        ("node_id", V::Str(node_id.0)),
        ("field", V::Str(field)),
    ]))
}
