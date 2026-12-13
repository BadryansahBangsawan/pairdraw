//! `token_drift` (`tools/codegen/token-sync.ts`): linked code read into bundles, the document's
//! links, and the drift `planTokenSync` reports. `sync_tokens` waits on the resolution and apply
//! half in `tokens_sync`.

#![forbid(unsafe_code)]

use js_json::Json;
use js_value::JsValue;
use scene_graph::types::Val;

use super::args;
use super::host::Host;
use crate::R;
use crate::e7::lint::{LintOptions, lint as run_linter};
use crate::e8::value::V;
use crate::e9::tokens_sync;

fn to_v(value: &JsValue) -> V {
    match value {
        JsValue::Undefined => V::Undef,
        JsValue::Null => V::Null,
        JsValue::Bool(value) => V::Bool(*value),
        JsValue::Number(number) => V::Num(*number),
        JsValue::String(units) => V::Str(units.clone()),
        JsValue::Array(items) => V::Arr(items.iter().map(to_v).collect()),
        JsValue::Object(object) => V::Obj(
            object
                .iter()
                .map(|(key, value)| (key.to_vec(), to_v(value)))
                .collect(),
        ),
        _ => V::Other(crate::e8::value::OtherKind::Other),
    }
}

fn member<'a>(value: &'a JsValue, key: &str) -> Option<&'a JsValue> {
    match value {
        JsValue::Object(object) => object.get(key),
        _ => None,
    }
}

fn json_member<'a>(value: &'a Json, key: &str) -> Option<&'a Json> {
    match value {
        Json::Obj(entries) => entries
            .iter()
            .rev()
            .find(|(k, _)| k.iter().copied().eq(key.encode_utf16()))
            .map(|(_, v)| v),
        _ => None,
    }
}

fn json_text(value: Option<&Json>) -> Vec<u16> {
    match value {
        Some(Json::Str(units)) => units.clone(),
        _ => Vec::new(),
    }
}

fn json_to_js(value: &Json) -> JsValue {
    match value {
        Json::Null => JsValue::Null,
        Json::Bool(value) => JsValue::Bool(*value),
        Json::Num(number) => JsValue::Number(*number),
        Json::Str(units) => JsValue::String(units.clone()),
        Json::Arr(items) => JsValue::Array(items.iter().map(json_to_js).collect()),
        Json::Obj(entries) => {
            let mut object = js_value::JsObject::new();
            for (key, value) in entries {
                object.insert(key, json_to_js(value));
            }
            JsValue::Object(object)
        }
    }
}

/// `unboundLayers`: layers on the current page that hold a token's value without being bound.
fn unbound_layers(host: &mut Host<'_>, limit: f64) -> R<V> {
    host.fresh()?;
    let page = host.current_page()?;
    let mut options = LintOptions {
        rules: Some(vec![
            "no-hardcoded-colors".to_owned(),
            "no-unbound-token-values".to_owned(),
        ]),
        root_ids: vec![page],
        ..LintOptions::default()
    };
    let rules = Val::Obj(vec![
        (
            "no-hardcoded-colors".encode_utf16().collect(),
            Val::Str("info".encode_utf16().collect()),
        ),
        (
            "no-unbound-token-values".encode_utf16().collect(),
            Val::Str("info".encode_utf16().collect()),
        ),
    ]);
    crate::e7::lint::read_config(
        Val::Obj(vec![("rules".encode_utf16().collect(), rules)]),
        &mut options,
    )?;
    let encoded: Vec<u16> = run_linter(host.g, &options)?.encode_utf16().collect();
    let parsed =
        js_json::parse(&encoded).ok_or_else(|| "InvalidOp: unreadable lint result".to_owned())?;
    let messages = match json_member(&parsed, "messages") {
        Some(Json::Arr(items)) => items.clone(),
        _ => Vec::new(),
    };
    let mut layers = Vec::new();
    for message in messages.iter().take(limit.max(0.0) as usize) {
        let mut fields = vec![
            ("nodeId", V::Str(json_text(json_member(message, "nodeId")))),
            ("name", V::Str(json_text(json_member(message, "nodeName")))),
            ("rule", V::Str(json_text(json_member(message, "ruleId")))),
            (
                "message",
                V::Str(json_text(json_member(message, "message"))),
            ),
        ];
        if let Some(fix) = json_member(message, "fix") {
            fields.push(("fix", to_v(&json_to_js(fix))));
        }
        layers.push(V::Obj(
            fields
                .into_iter()
                .map(|(key, value)| (crate::e8::value::units(key), value))
                .collect(),
        ));
    }
    Ok(V::Arr(layers))
}

/// `token_drift` (`tools/codegen/token-sync.ts`).
pub fn token_drift(host: &mut Host<'_>, input: &JsValue) -> R<V> {
    let files = args::raw(input, "files")
        .and_then(|value| match value {
            JsValue::Array(items) => Some(items.clone()),
            _ => None,
        })
        .unwrap_or_default();
    let include_layers = args::boolean(input, "include_layers").unwrap_or(false);
    let limit = args::num(input, "limit").unwrap_or(30.0);
    let read = tokens_sync::read_token_source_files(host.g, &files)?;
    let bundles = match member(&read, "bundles") {
        Some(JsValue::Array(items)) => items.clone(),
        _ => Vec::new(),
    };
    let base = tokens_sync::token_source_for_files(host.g, &files, None);
    let drift = tokens_sync::plan_drift(host.g, &bundles, base.as_ref())?;
    let total = drift.len();
    let shown: Vec<V> = drift
        .iter()
        .take(limit.max(0.0) as usize)
        .map(to_v)
        .collect();
    let issues = member(&read, "issues")
        .map(to_v)
        .unwrap_or(V::Arr(Vec::new()));
    let mut fields = vec![
        (crate::e8::value::units("in_sync"), V::Bool(total == 0)),
        (crate::e8::value::units("total"), V::Num(total as f64)),
        (crate::e8::value::units("drift"), V::Arr(shown)),
        (crate::e8::value::units("issues"), issues),
    ];
    if include_layers {
        fields.push((
            crate::e8::value::units("layers"),
            unbound_layers(host, limit)?,
        ));
    }
    Ok(V::Obj(fields))
}

/// Seeds the token link's `crypto.getRandomValues` (see `e9::tokens_sync::set_random_seed`).
pub fn set_random_seed(seed: Option<u32>) {
    crate::e9::tokens_sync::set_random_seed(seed);
}

/// `sync_tokens` (`tools/codegen/token-sync.ts`).
pub fn sync_tokens(host: &mut Host<'_>, input: &JsValue) -> R<V> {
    let files = args::raw(input, "files")
        .and_then(|value| match value {
            JsValue::Array(items) => Some(items.clone()),
            _ => None,
        })
        .unwrap_or_default();
    let conflicts = args::text(input, "conflicts")
        .map(|units| String::from_utf16_lossy(&units))
        .filter(|choice| choice != "skip");
    let limit = args::num(input, "limit").unwrap_or(30.0);
    let mut count = crate::driver::with_editor(host.script, |editor| Ok(editor.e10.random_ids))?;
    let result = crate::driver::with_editor(host.script, |editor| {
        tokens_sync::sync_token_files(
            editor,
            host.g,
            &files,
            conflicts.as_deref(),
            None,
            &mut count,
        )
    })?;
    crate::driver::with_editor(host.script, |editor| {
        editor.e10.random_ids = count;
        Ok(())
    })?;
    let applied = member(&result, "applied").map(to_v).unwrap_or(V::Undef);
    let left = match member(&result, "left") {
        Some(JsValue::Array(items)) => V::Arr(
            items
                .iter()
                .take(limit.max(0.0) as usize)
                .map(to_v)
                .collect(),
        ),
        _ => V::Arr(Vec::new()),
    };
    let issues = member(&result, "issues")
        .map(to_v)
        .unwrap_or(V::Arr(Vec::new()));
    Ok(V::Obj(vec![
        (crate::e8::value::units("applied"), applied),
        (crate::e8::value::units("left"), left),
        (crate::e8::value::units("issues"), issues),
    ]))
}
