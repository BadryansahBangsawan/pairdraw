//! Slice E10 of the Core engine (`MAP.md` row 2.1): the tool layer (`packages/core/src/tools/`)
//! as the driver `rust/parity/core-engine/e10.ts` drives it. A tool is one op, `toolRun`: its name
//! and JSON arguments in, its JSON result or its error out, on the script's editor and Figma API
//! (`toolsCreate` makes the API, as slice E8's `figmaCreate` does).
//!
//! The slice keeps no state of its own, so `Editor` has no field for it. A tool not ported here
//! fails with `InvalidOp: unknown tool "<name>"`; `UNPORTED` lists them.

mod args;
mod boolean;
mod calc;
mod components;
mod create;
mod css;
mod describe;
mod fill;
mod host;
mod json;
mod jsx;
mod modify;
mod read;
mod rescale;
mod shape;
mod slots;
mod structure;
mod style;
mod table;
mod table_c;
mod update;
mod variables;
mod variations;
mod vector;
mod xpath;

use js_json::Json;
use js_value::{JsObject, JsValue};
use scene_graph::scene::Graph;
use sg_script::encode::UNDEFINED;
use sg_script::read::{field, invalid, text, text_list};
use sg_script::{Op, Script};

use crate::R;
use crate::driver::with_editor;
use crate::e8::value::{V, encode};
use host::Host;
use table::{Tool, tools};

/// The E10 driver operations (`rust/parity/core-engine/e10.ts`).
pub fn ops(script: &mut Script, g: &mut Graph, name: &str, op: Op<'_>) -> Option<R<String>> {
    match name {
        "toolsCreate" => crate::e8::ops(script, g, "figmaCreate", op),
        "toolEvents" => Some(
            with_editor(script, |e| Ok(e.e8.api.is_some()))
                .ok()
                .filter(|has| *has)
                .map_or_else(
                    || Err(invalid("no figma api")),
                    |_| {
                        crate::e8::ops(script, g, "figmaEvents", op)
                            .unwrap_or_else(|| Err(invalid("no figma api")))
                    },
                ),
        ),
        "toolRun" => Some(run(script, g, op)),
        "toolTable" => Some(table(op)),
        "toolSchema" => Some(schema(op)),
        _ => None,
    }
}

fn find(name: &str) -> R<Tool> {
    tools()
        .into_iter()
        .find(|tool| tool.name == name)
        .ok_or_else(|| invalid(format!("unknown tool \"{name}\"")))
}

fn table(op: Op<'_>) -> R<String> {
    let names: Vec<String> = match field(op, "names") {
        None => tools().iter().map(|tool| tool.name.to_owned()).collect(),
        Some(_) => text_list(op, "names")?,
    };
    let mut rows = Vec::new();
    for name in names {
        rows.push(find(&name)?.metadata());
    }
    Ok(encode(&V::Arr(rows)))
}

fn schema(op: Op<'_>) -> R<String> {
    let name = text(op, "name")?;
    Ok(encode(
        &find(&String::from_utf16_lossy(&name.0))?.input.describe(),
    ))
}

/// `JSON.parse`'s value as a plain JavaScript value (no markers).
fn plain(json: &Json) -> JsValue {
    match json {
        Json::Null => JsValue::Null,
        Json::Bool(b) => JsValue::Bool(*b),
        Json::Num(n) => JsValue::Number(*n),
        Json::Str(u) => JsValue::String(u.clone()),
        Json::Arr(items) => JsValue::Array(items.iter().map(plain).collect()),
        Json::Obj(entries) => {
            let mut object = JsObject::new();
            for (key, value) in entries {
                object.insert(key, plain(value));
            }
            JsValue::Object(object)
        }
    }
}

/// `toolRun`: `tool.loadFonts`, then `tool.execute` (`defineTool`).
fn run(script: &mut Script, g: &mut Graph, op: Op<'_>) -> R<String> {
    let has_api = with_editor(script, |e| Ok(e.e8.api.is_some())).unwrap_or(false);
    if !has_api {
        return Err(invalid("no figma api"));
    }
    let name = String::from_utf16_lossy(&text(op, "name")?.0);
    let tool = find(&name)?;
    let args = field(op, "args").map_or_else(|| JsValue::Object(JsObject::new()), plain);
    let parsed = shape::parse_tool_args(tool.name, &tool.input, args)?;
    let result = (tool.run)(&mut Host { script, g }, &parsed)?;
    Ok(match result {
        V::Undef => UNDEFINED.to_owned(),
        other => encode(&other),
    })
}
