//! The Rust port of `rust/parity/core/design-tokens-css.ts`: `readCSSDesignTokens` on a graph the
//! slice interpreter seeded, and the three value exports of `css/values.ts`.

#![forbid(unsafe_code)]

use std::collections::HashMap;

use js_json::Json;
use scene_graph::scene::Graph;
use serde_json::{Map, Value, json};
use sg_script::{Op, Script};

use core_design_tokens_css::values::CssTokenValue;
use core_design_tokens_css::{
    ReadOptions, read_css_design_tokens, read_css_token_value, rewrite_css_token_value,
    same_css_token_value,
};

fn units_text(units: &[u16]) -> String {
    String::from_utf16_lossy(units)
}

fn string_member(op: Op<'_>, key: &str) -> Option<String> {
    match sg_script::read::field(op, key) {
        Some(Json::Str(units)) => Some(units_text(units)),
        _ => None,
    }
}

fn profile_of(value: Option<String>) -> Option<String> {
    match value.as_deref() {
        Some("srgb") | Some("display-p3") => value,
        _ => None,
    }
}

fn read_operation(graph: &mut Graph, op: Op<'_>) -> Result<String, String> {
    let css = sg_script::read::text(op, "css").map(|text| units_text(&text.0))?;
    let file = string_member(op, "file");
    let profile = profile_of(string_member(op, "profile"))
        .unwrap_or_else(|| units_text(&graph.document_color_space.0));
    let mut resolve = HashMap::new();
    if let Some(Json::Obj(entries)) = sg_script::read::field(op, "resolve") {
        for (key, value) in entries {
            if let Json::Num(number) = value {
                resolve.insert(units_text(key), *number);
            }
        }
    }
    let bundle = read_css_design_tokens(
        graph,
        &css,
        ReadOptions {
            file: file.unwrap_or_else(|| "stylesheet.css".into()),
            profile,
            resolve,
        },
    );
    let bundle = bundle?;
    serde_json::to_string(&bundle).map_err(|error| error.to_string())
}

fn tokens_ops(
    script: &mut Script,
    graph: &mut Graph,
    name: &str,
    op: Op<'_>,
) -> Option<Result<String, String>> {
    if name != "__readCSSDesignTokens" {
        return sg_variable_ops::variable_ops(script, graph, name, op);
    }
    Some(read_operation(graph, op))
}

/// Port of `readTokens` (`design-tokens-css.ts`).
pub fn read_tokens(input: Value) -> Result<Value, String> {
    let Value::Object(mut input) = input else {
        return Err("ops must be an array".into());
    };
    let ops = match input.remove("ops") {
        Some(Value::Array(ops)) => ops,
        _ => return Err("ops must be an array".into()),
    };
    let css = input.remove("css").unwrap_or(Value::Null);
    let mut read = Map::new();
    read.insert("op".into(), json!("__readCSSDesignTokens"));
    read.insert("css".into(), css);
    if let Some(file) = input.remove("file")
        && file.is_string()
    {
        read.insert("file".into(), file);
    }
    if let Some(profile) = input.remove("profile")
        && matches!(profile.as_str(), Some("srgb" | "display-p3"))
    {
        read.insert("profile".into(), profile);
    }
    if let Some(resolve) = input.remove("resolve")
        && resolve.is_object()
    {
        read.insert("resolve".into(), resolve);
    }
    let mut script = Value::Array(ops);
    if let Value::Array(list) = &mut script {
        list.push(Value::Object(read));
    }
    let script = serde_json::to_string(&script).map_err(|error| error.to_string())?;
    let output = sg_script::run_graph_script_with(&script, tokens_ops)?;
    let output: Value = serde_json::from_str(&output).map_err(|error| error.to_string())?;
    if let Some(error) = output.get("error").and_then(Value::as_str) {
        return Err(prefix_error(error));
    }
    let last = output
        .get("results")
        .and_then(Value::as_array)
        .and_then(|results| results.last())
        .cloned()
        .ok_or_else(|| "no result".to_string())?;
    if let Some(error) = last.get("error").and_then(Value::as_str) {
        return Err(prefix_error(error));
    }
    Ok(last.get("ok").cloned().unwrap_or(Value::Null))
}

/// A script error as the RPC returns it: thrown errors already carry their JS class, so only an
/// unclassified failure takes the `Error: ` prefix.
fn prefix_error(error: &str) -> String {
    if error.starts_with("TypeError: ") {
        // The RPC wraps a TypeError message in a plain Error; `index.cjs` rebuilds that class from
        // this marker, so `error_type` is `Error` with the message intact.
        return format!(
            "\u{1}{{\"name\":\"Error\",\"message\":{}}}",
            serde_json::to_string(error).unwrap_or_default()
        );
    }
    format!("Error: {error}")
}

fn value_json(value: CssTokenValue) -> Value {
    match value {
        CssTokenValue::Color { color, notation } => {
            json!({ "kind": "color", "color": color, "notation": notation })
        }
        CssTokenValue::Number { value, unit } => {
            json!({ "kind": "number", "value": value, "unit": unit })
        }
        CssTokenValue::String { value } => json!({ "kind": "string", "value": value }),
        CssTokenValue::Font { family } => json!({ "kind": "font", "family": family }),
        CssTokenValue::Reference { name } => json!({ "kind": "reference", "name": name }),
        CssTokenValue::Expression { css, unit } => json!({
            "kind": "expression",
            "css": css,
            "unit": unit.map_or_else(|| json!({ "$undefined": true }), Value::String),
        }),
        CssTokenValue::Other { css } => json!({ "kind": "other", "css": css }),
    }
}

/// Port of `readCSSTokenValue` (`design-tokens-css.ts`).
pub fn read_css_token_value_json(css: String, options: Value) -> Result<Value, String> {
    let font = options.get("font") == Some(&Value::Bool(true));
    let profile = options
        .get("profile")
        .and_then(Value::as_str)
        .filter(|profile| matches!(*profile, "srgb" | "display-p3"))
        .unwrap_or("srgb");
    Ok(value_json(read_css_token_value(&css, font, profile)?))
}

/// Port of `sameCSSTokenValue` (`design-tokens-css.ts`).
pub fn same_css_token_value_json(a: Value, b: Value) -> Result<bool, String> {
    same_css_token_value(&a, &b)
}

/// Port of `rewriteCSSTokenValue` (`design-tokens-css.ts`).
pub fn rewrite_css_token_value_json(
    previous: Value,
    next: Value,
    next_css: String,
    profile: Option<String>,
) -> Result<String, String> {
    rewrite_css_token_value(
        &previous,
        &next,
        &next_css,
        profile.as_deref().unwrap_or("srgb"),
    )
}
