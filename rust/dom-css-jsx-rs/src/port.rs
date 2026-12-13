//! The Rust port of `jsx-runtime.ts`: the JSX runtime ops over the shared `dom-css-jsx` crate.

#![forbid(unsafe_code)]

use std::cell::RefCell;
use std::time::Duration;

use dom_css_jsx::{jsx, jsx_to_design_document, jsx_to_design_document_core, jsx_to_scene_graph};
use js_sandbox::{Limits, Sandbox};

thread_local! {
    static SANDBOX: RefCell<Option<Sandbox>> = const { RefCell::new(None) };
}

/// `compileTailwindCSS(candidates, { css })`, returned as its CSS text.
fn compiled_tailwind(candidates: &Value, css: &str) -> Result<String, String> {
    let classes: Vec<String> = match candidates {
        Value::String(text) => text.split_whitespace().map(str::to_owned).collect(),
        Value::Array(items) => items
            .iter()
            .filter_map(Value::as_str)
            .map(str::to_owned)
            .collect(),
        value => {
            let name = match value {
                Value::Null => "undefined".to_owned(),
                Value::Bool(flag) => flag.to_string(),
                Value::Number(number) => number.to_string(),
                Value::Object(_) => "object".to_owned(),
                other => serde_json::to_string(other).unwrap_or_default(),
            };
            return Err(format!(
                "{name} is not iterable (cannot read property Symbol(Symbol.iterator))"
            ));
        }
    };
    let compiler_css = dom_css_code_import::tailwind_compiler_css(css);
    let classes_json = serde_json::to_string(&classes).unwrap_or_else(|_| "[]".into());
    SANDBOX.with(|cell| {
        let mut slot = cell.borrow_mut();
        if slot.is_none() {
            *slot = Some(Sandbox::new(Limits::default()).map_err(|error| error.to_string())?);
        }
        let sandbox = slot.as_ref().ok_or_else(|| "no sandbox".to_owned())?;
        sandbox
            .compile_tailwind(&compiler_css, &classes_json, Some(Duration::from_secs(60)))
            .map_err(|error| {
                let text = error.to_string();
                let text = text.strip_prefix("engine: ").unwrap_or(&text);
                text.strip_prefix("Error: ").unwrap_or(text).to_owned()
            })
    })
}
use serde_json::{Value, json};

fn to_js_json(value: &Value) -> js_json::Json {
    match value {
        Value::Null => js_json::Json::Null,
        Value::Bool(flag) => js_json::Json::Bool(*flag),
        Value::Number(number) => js_json::Json::Num(number.as_f64().unwrap_or(f64::NAN)),
        Value::String(text) => js_json::Json::Str(text.encode_utf16().collect()),
        Value::Array(items) => js_json::Json::Arr(items.iter().map(to_js_json).collect()),
        Value::Object(map) if map.len() == 1 && map.contains_key("$utf16") => {
            let units = map
                .get("$utf16")
                .and_then(Value::as_array)
                .map(|items| {
                    items
                        .iter()
                        .filter_map(Value::as_u64)
                        .map(|unit| unit as u16)
                        .collect()
                })
                .unwrap_or_default();
            js_json::Json::Str(units)
        }
        Value::Object(map) => js_json::Json::Obj(
            map.iter()
                .map(|(key, value)| (key.encode_utf16().collect(), to_js_json(value)))
                .collect(),
        ),
    }
}

fn stringify(value: &Value) -> String {
    String::from_utf16_lossy(&js_json::stringify(&to_js_json(value)))
}

/// A JSX input spec (`{tag, props}` nested) as the transport nodes the core reads.
fn build(value: &Value) -> Result<Value, String> {
    match value {
        Value::Array(items) => Ok(Value::Array(
            items.iter().map(build).collect::<Result<Vec<_>, _>>()?,
        )),
        Value::Object(map) if map.contains_key("tag") => {
            let tag = map.get("tag").cloned().unwrap_or_default();
            let mut props = map.get("props").cloned().unwrap_or_else(|| json!({}));
            if let Some(children) = props.get("children").cloned() {
                props["children"] = build(&children)?;
            }
            let nodes = jsx(&tag, &props)?;
            Ok(if nodes.len() == 1 {
                nodes.into_iter().next().unwrap_or(Value::Null)
            } else {
                Value::Array(nodes)
            })
        }
        Value::Object(_) => Err("TypeError: invalid JSX input spec".to_owned()),
        other => Ok(other.clone()),
    }
}

/// The graph's generated ids renamed in first-appearance order (`"0:1"` → `"id1"`).
fn canonical_ids(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut names: std::collections::HashMap<String, String> = std::collections::HashMap::new();
    let mut index = 0;
    while index < chars.len() {
        let escaped = chars[index] == '\\' && chars.get(index + 1) == Some(&'"');
        let quote = if escaped { index + 1 } else { index };
        if (chars[index] == '"' || escaped)
            && let Some((end, id)) = id_at(&chars, quote)
        {
            let next = names.len() + 1;
            let name = names
                .entry(id)
                .or_insert_with(|| format!("id{next}"))
                .clone();
            if escaped {
                out.push('\\');
            }
            out.push('"');
            out.push_str(&name);
            if escaped {
                out.push('\\');
            }
            out.push('"');
            index = end;
            continue;
        }
        out.push(chars[index]);
        index += 1;
    }
    out
}

/// The end of a quoted `digits:digits` id starting at `start`, if it is one.
fn id_at(chars: &[char], start: usize) -> Option<(usize, String)> {
    let mut index = start + 1;
    let digits = |index: &mut usize| {
        let from = *index;
        while chars.get(*index).is_some_and(char::is_ascii_digit) {
            *index += 1;
        }
        *index > from
    };
    if !digits(&mut index) || chars.get(index) != Some(&':') {
        return None;
    }
    index += 1;
    if !digits(&mut index) {
        return None;
    }
    let id: String = chars[start + 1..index].iter().collect();
    match (chars.get(index), chars.get(index + 1)) {
        (Some('"'), _) => Some((index + 1, id)),
        (Some('\\'), Some('"')) => Some((index + 2, id)),
        _ => None,
    }
}

fn run(op: &Value) -> Result<String, String> {
    let name = op.get("op").and_then(Value::as_str).unwrap_or_default();
    match name {
        "jsx" | "jsxs" | "jsxDEV" => {
            let tag = op
                .get("tag")
                .cloned()
                .unwrap_or_else(|| json!({ "$undefined": true }));
            let props = op.get("props").cloned().unwrap_or_else(|| json!({}));
            let nodes = jsx(&tag, &props)?;
            Ok(stringify(
                &serde_json::json!({ "type": "document", "children": nodes }),
            ))
        }
        "jsxToDesignDocument" => {
            let raw = op.get("input").cloned().unwrap_or(Value::Null);
            let input = build(&raw)?;
            let css_text = op.get("cssText").and_then(Value::as_str);
            let document = jsx_to_design_document(&input, css_text)?;
            Ok(stringify(&document))
        }
        "jsxToSceneGraph" => {
            let raw = op.get("input").cloned().unwrap_or(Value::Null);
            let input = build(&raw)?;
            let css_text = op.get("cssText").and_then(Value::as_str);
            let page_name = op
                .get("pageName")
                .and_then(Value::as_str)
                .unwrap_or("DesignDOM");
            let graph = jsx_to_scene_graph(&input, css_text, page_name)?;
            let nodes: Vec<Value> = graph
                .nodes()
                .map(|node| {
                    Value::String(String::from_utf16_lossy(
                        &scene_graph::types::encode_node(node)
                            .encode_utf16()
                            .collect::<Vec<_>>(),
                    ))
                })
                .collect();
            Ok(canonical_ids(&stringify(&json!({ "nodes": nodes }))))
        }
        "tailwindJSXToDesignDocument" | "tailwindJSXToSceneGraph" => {
            let raw = op.get("input").cloned().unwrap_or(Value::Null);
            let input = build(&raw)?;
            // The wrapper compiles with the default stylesheet: its options type has no
            // `cssText` (the compiled text replaces it).
            let compiled = compiled_tailwind(op.get("candidates").unwrap_or(&Value::Null), "")?;
            if name == "tailwindJSXToDesignDocument" {
                let document = jsx_to_design_document(&input, Some(&compiled))?;
                return Ok(stringify(&document));
            }
            let page_name = op
                .get("pageName")
                .and_then(Value::as_str)
                .unwrap_or("DesignDOM");
            let graph = jsx_to_scene_graph(&input, Some(&compiled), page_name)?;
            let nodes: Vec<Value> = graph
                .nodes()
                .map(|node| {
                    Value::String(String::from_utf16_lossy(
                        &scene_graph::types::encode_node(node)
                            .encode_utf16()
                            .collect::<Vec<_>>(),
                    ))
                })
                .collect();
            Ok(canonical_ids(&stringify(&json!({ "nodes": nodes }))))
        }
        "jsxToDesignDocumentCore" => {
            let input = op.get("input").cloned().unwrap_or(Value::Null);
            let core = jsx_to_design_document_core(&input);
            Ok(stringify(&core))
        }
        _ => Ok(stringify(&json!({ "error": "invalid script" }))),
    }
}

/// Port of `runJsxRuntimeScript` (`jsx-runtime.ts`).
pub fn run_jsx_runtime_script(script: String) -> Result<String, String> {
    let Ok(op) = serde_json::from_str::<Value>(&script) else {
        return Ok(stringify(&json!({ "error": "invalid script" })));
    };
    match run(&op) {
        Ok(reply) => Ok(reply),
        Err(error) => {
            let message = if error == "TypeError: invalid JSX input spec" {
                error.as_str()
            } else {
                [
                    "TypeError",
                    "RangeError",
                    "SyntaxError",
                    "ReferenceError",
                    "URIError",
                    "EvalError",
                ]
                .iter()
                .find_map(|kind| error.strip_prefix(&format!("{kind}: ")))
                .unwrap_or(&error)
            };
            Ok(stringify(&json!({ "error": message })))
        }
    }
}
