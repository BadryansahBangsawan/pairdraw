//! The Rust port of `state-css.ts`: `stateStylesToCSS` over a graph script's last op.

#![forbid(unsafe_code)]

use dom_css_states::css::state_styles_to_css;
use dom_css_states::model::state_styles;
use js_json::Json;
use scene_graph::scene::Graph;
use scene_graph::types::{JsString, spell_units};
use serde_json::Value;
use sg_script::{Op, Script};

fn key(name: &str) -> Vec<u16> {
    name.encode_utf16().collect()
}

fn text_value(text: &str) -> Json {
    Json::Str(text.encode_utf16().collect())
}

fn error_json(message: &str) -> String {
    String::from_utf16_lossy(&js_json::stringify(&Json::Obj(vec![(
        key("error"),
        text_value(message),
    )])))
}

fn serde_to_json(value: &Value) -> Json {
    match value {
        Value::Null => Json::Null,
        Value::Bool(flag) => Json::Bool(*flag),
        Value::Number(number) => Json::Num(number.as_f64().unwrap_or(f64::NAN)),
        Value::String(text) => text_value(text),
        Value::Array(items) => Json::Arr(items.iter().map(serde_to_json).collect()),
        Value::Object(object) => Json::Obj(
            object
                .iter()
                .map(|(name, value)| (key(name), serde_to_json(value)))
                .collect(),
        ),
    }
}

fn ops(
    script: &mut Script,
    g: &mut Graph,
    name: &str,
    op: Op<'_>,
) -> Option<Result<String, String>> {
    if name == "stateStylesToCSS" {
        return Some(Ok("null".to_owned()));
    }
    dom_css_graph::dom_css_ops(script, g, name, op)
        .or_else(|| sg_instance_ops::instance_ops(script, g, name, op))
        .or_else(|| sg_variable_ops::variable_ops(script, g, name, op))
}

/// Port of `runStateStylesCssScript` (`state-css.ts`).
pub async fn run_state_styles_css_script(script: String) -> Result<String, String> {
    let units: Vec<u16> = script.encode_utf16().collect();
    let parsed = js_json::parse(&units);
    let Some(Json::Arr(list)) = &parsed else {
        return Ok(error_json("script is not a JSON list"));
    };
    let Some(Json::Obj(final_members)) = list.last() else {
        return Ok(error_json(
            "the last op must be stateStylesToCSS with an id",
        ));
    };
    let member = |name: &str| {
        final_members
            .iter()
            .find(|(field, _)| *field == key(name))
            .map(|(_, value)| value)
    };
    let is_css_op =
        matches!(member("op"), Some(Json::Str(units)) if *units == key("stateStylesToCSS"));
    let id = match member("id") {
        Some(Json::Str(units)) => units.clone(),
        _ => {
            return Ok(error_json(
                "the last op must be stateStylesToCSS with an id",
            ));
        }
    };
    if !is_css_op {
        return Ok(error_json(
            "the last op must be stateStylesToCSS with an id",
        ));
    }
    let id = JsString(id);
    let output = sg_script::run_graph_script_settling(&script, ops, |_script, graph, _out| {
        let Some(set) = graph.node(&id) else {
            return error_json(&format!(
                "InvalidOp: unknown node \"{}\"",
                spell_units(&id.0)
            ));
        };
        match state_styles(graph, set) {
            Ok(Some(styles)) => {
                let sheet = state_styles_to_css(&styles);
                String::from_utf16_lossy(&js_json::stringify(&Json::Obj(vec![
                    (key("css"), text_value(&sheet.css)),
                    (key("document"), serde_to_json(&sheet.document)),
                ])))
            }
            Ok(None) => "null".to_owned(),
            Err(error) => error_json(&error),
        }
    })?;
    Ok(output)
}
