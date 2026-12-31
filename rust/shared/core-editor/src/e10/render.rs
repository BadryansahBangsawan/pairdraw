//! The `render` tool (`packages/core/src/tools/create/render.ts`): `resolveRenderPlacement` ->
//! `prepareSlotInsertion` -> the QuickJS design-JSX tree -> `render_roots` with layout deferred ->
//! `finishRenderPlacement` (order, replacement, layout).

use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use design_jsx::renderer::{
    RenderOptions, TreeChild, TreeNode, render_roots_fresh, tree_from_json,
};
use js_value::JsValue;
use scene_graph::scene::Graph;
use scene_graph::types::JsString;

use super::args;
use super::host::Host;
use crate::e8::value::{V, obj, s, units};
use crate::{R, nesting};

/// The QuickJS sandbox the design-JSX render step runs in (ADR-019), while no script does.
static JSX_SANDBOX: Mutex<Option<js_sandbox::Sandbox>> = Mutex::new(None);

/// How long the script of an agent may run. A design of 10,000 layers takes about a second.
const SCRIPT_TIME: Duration = Duration::from_secs(10);

/// The reader of a script's layers calls itself once per level.
const READER_STACK: usize = 64 << 20;

/// The layers a script made, and what its helpers warn of.
pub struct ScriptLayers {
    pub tree: TreeNode,
    pub warnings: Vec<String>,
    levels: usize,
}

/// Runs the Design JSX of a `render` into `parent` and reads its layers, beside the thread that asks when that one
/// must not wait ([`crate::later`]). Refuses layers that would nest too deep there. The error is as the engine words it.
pub fn script_layers(g: &Graph, parent: &JsString, jsx: &str) -> Result<Arc<ScriptLayers>, String> {
    let script = jsx.to_owned();
    let made = crate::later::need(format!("layers {jsx}"), move || {
        std::thread::Builder::new()
            .name("pairdraw-layers".to_owned())
            .stack_size(READER_STACK)
            .spawn(move || run_script(&script))
            .map_err(|error| error.to_string())
            .and_then(|thread| {
                thread
                    .join()
                    .unwrap_or_else(|_| Err("Error: the script engine stopped".to_owned()))
            })
    })
    .unwrap_or_else(|| Err("Error: the script did not end in time".to_owned()))?;
    let levels = nesting::level_of(parent, |id| g.node(id)) + made.levels;
    nesting::too_deep(levels).map_or(Ok(made), Err)
}

fn run_script(jsx: &str) -> Result<Arc<ScriptLayers>, String> {
    let kept = JSX_SANDBOX
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .take();
    let sandbox = match kept {
        Some(sandbox) => sandbox,
        None => js_sandbox::Sandbox::new(js_sandbox::Limits::default())
            .map_err(|error| js_error_text(&error.to_string()))?,
    };
    let reply = render_design_jsx_reply(&sandbox, jsx, SCRIPT_TIME);
    *JSX_SANDBOX.lock().unwrap_or_else(PoisonError::into_inner) = Some(sandbox);
    let invalid = || "Error: invalid engine reply".to_owned();
    let parsed = js_json::parse(&reply?.encode_utf16().collect::<Vec<_>>()).ok_or_else(invalid)?;
    let made = parsed.get("ok").ok_or_else(invalid)?;
    let tree = made
        .get("tree")
        .and_then(tree_from_json)
        .ok_or_else(invalid)?;
    let warnings = match made.get("warnings") {
        Some(js_json::Json::Arr(items)) => items
            .iter()
            .filter_map(|item| match item {
                js_json::Json::Str(units) => Some(String::from_utf16_lossy(units)),
                _ => None,
            })
            .collect(),
        _ => Vec::new(),
    };
    let levels = levels_of(&tree);
    // Here, where it can be let go of safely.
    if let Some(refused) = nesting::too_deep(levels) {
        return Err(refused);
    }
    Ok(Arc::new(ScriptLayers {
        tree,
        warnings,
        levels,
    }))
}

fn levels_of(tree: &TreeNode) -> usize {
    let mut deepest = 0;
    let mut left = vec![(tree, 0)];
    while let Some((node, above)) = left.pop() {
        // A fragment is no layer of its own.
        let level = above + usize::from(!node.kind.is_empty());
        deepest = deepest.max(level);
        left.extend(node.children.iter().filter_map(|child| match child {
            TreeChild::Node(child) => Some((&**child, level)),
            _ => None,
        }));
    }
    deepest
}

/// `errorText(error)` (`e10-body.ts:271`): a JS error keeps the name it has.
fn js_error_text(error: &str) -> String {
    if crate::error::is_structured(error) {
        return crate::error::driver_text(error);
    }
    for prefix in [
        "Error: ",
        "TypeError: ",
        "ReferenceError: ",
        "RangeError: ",
        "SyntaxError: ",
        "URIError: ",
        "EvalError: ",
    ] {
        if let Some(message) = error.strip_prefix(prefix) {
            let lower = message.to_ascii_lowercase();
            if prefix == "TypeError: "
                && (lower.starts_with("cannot read propert")
                    || lower.starts_with("cannot set propert"))
            {
                let mut chars = message.chars();
                let capitalized = chars.next().map_or_else(String::new, |first| {
                    first.to_uppercase().collect::<String>() + chars.as_str()
                });
                return format!("TypeError: {capitalized}");
            }
            return error.to_owned();
        }
    }
    // Code that does not compile: the transform's own refusals start with its rule instead.
    if [
        "Unexpected token '",
        "Unexpected identifier '",
        "Unexpected end of input",
        "Invalid or unexpected token",
        "Invalid left-hand side",
        "Invalid regular expression: ",
        "missing ) after argument list",
    ]
    .iter()
    .any(|start| error.starts_with(start))
    {
        return format!("SyntaxError: {error}");
    }
    if error.ends_with(" is not defined")
        || error.ends_with(" is not initialized")
        || error.contains(" before initialization")
    {
        return format!("ReferenceError: {error}");
    }
    let lower = error.to_ascii_lowercase();
    if lower.starts_with("cannot read propert") || lower.starts_with("cannot set propert") {
        let mut chars = error.chars();
        let capitalized = chars.next().map_or_else(String::new, |first| {
            first.to_uppercase().collect::<String>() + chars.as_str()
        });
        return format!("TypeError: {capitalized}");
    }
    if error.starts_with("Cannot convert")
        || error.ends_with(" is not a function")
        || error.ends_with(" is not iterable")
    {
        return format!("TypeError: {error}");
    }
    format!("Error: {error}")
}

/// The thrown-value marker the render wrapper's message carries (`0xFDD4`).
const THROWN_MARK: char = '\u{FDD4}';

/// Decodes the `name`/`message` a wrapped render rethrew, keeping the class separate from the
/// message.
fn decode_wrapped_error(error: &str) -> Option<String> {
    let rest = error.strip_prefix(THROWN_MARK)?;
    let mut parts = rest.splitn(3, '|');
    let is_error = parts.next()?;
    let name = String::from_utf16_lossy(&decode_hex_utf16(parts.next()?)?);
    let message = String::from_utf16_lossy(&decode_hex_utf16(parts.next()?)?);
    Some(if is_error == "1" {
        crate::error::classed(&name, &message)
    } else {
        crate::error::unclassed(&message)
    })
}

fn decode_hex_utf16(hex: &str) -> Option<Vec<u16>> {
    if !hex.is_ascii() || !hex.len().is_multiple_of(4) {
        return None;
    }
    (0..hex.len())
        .step_by(4)
        .map(|at| u16::from_str_radix(&hex[at..at + 4], 16).ok())
        .collect()
}

fn json_text(value: &js_json::Json, key: &str) -> Option<String> {
    value.get(key).and_then(|item| match item {
        js_json::Json::Str(units) => Some(String::from_utf16_lossy(units)),
        _ => None,
    })
}

fn script_error(error: js_sandbox::SandboxError, limit: Duration) -> String {
    if error == js_sandbox::SandboxError::Timeout {
        return format!(
            "The script reached its time limit of {} seconds. Nothing was changed. Make fewer layers in one call, and check its loops.",
            limit.as_secs()
        );
    }
    js_error_text(&error.to_string())
}

/// Renders Design JSX in `sandbox`, keeping a thrown JS error's class beside its message. A
/// transform error returns its message as [`js_error_text`] reads it; an error thrown while the
/// component runs is caught in JS and rethrown with its `name` and `message` encoded, because
/// the sandbox's own error text drops the name and strips class-looking prefixes from the
/// message. Returns the sandbox's `{"ok": ...}` reply.
pub fn render_design_jsx_reply(
    sandbox: &js_sandbox::Sandbox,
    jsx: &str,
    timeout: Duration,
) -> Result<String, String> {
    let probe = sandbox
        .transform_design_jsx_expression(jsx, Some(timeout))
        .map_err(|error| script_error(error, timeout))?;
    let probe_units: Vec<u16> = probe.encode_utf16().collect();
    let Some(parsed) = js_json::parse(&probe_units) else {
        return Err("Error: invalid engine reply".to_owned());
    };
    if let Some(error) = json_text(&parsed, "error") {
        return Err(js_error_text(&error));
    }
    let Some(code) = json_text(&parsed, "ok") else {
        return Err("Error: invalid engine reply".to_owned());
    };
    // The sandbox's JSON drops the symbol that marks a `defineVars`/`designVar` handle, so the
    // wrapper writes the `$var`/`$mode` the renderer reads. The walk keeps its own stack, so
    // deep trees cost no recursion here.
    let wrapped = format!(
        "(() => {{ const __pdMark = (tree) => {{ const open = [tree]; const seen = new Set(); while (open.length) {{ const value = open.pop(); if (value === null || typeof value !== \"object\" || seen.has(value)) continue; seen.add(value); if (value[Symbol.for(\"pairdraw.variable\")]) value.$var = value.name; if (value[Symbol.for(\"pairdraw.variable-mode\")]) value.$mode = value.name; for (const key in value) open.push(value[key]); }} return tree; }}; const __pdHex = (s) => {{ let h = \"\"; for (let i = 0; i < s.length; i++) {{ const v = s.charCodeAt(i).toString(16); h += \"0000\".slice(v.length) + v; }} return h; }}; try {{ return __pdMark((() => {{ {code} }})()); }} catch (e) {{ let isErr = 0; let name = \"\"; let message = \"\"; if (e instanceof Error) {{ isErr = 1; name = String(e.name == null ? \"\" : e.name); message = String(e.message == null ? \"\" : e.message); if (typeof __jsx_v8_message === \"function\") {{ try {{ message = __jsx_v8_message(e, message); }} catch (_) {{}} }} }} else {{ message = String(e); }} throw new Error(String.fromCharCode(0xFDD4) + isErr + \"|\" + __pdHex(name) + \"|\" + __pdHex(message)); }} }})()"
    );
    let reply = sandbox
        .render_design_jsx(&wrapped, None, Some(timeout))
        .map_err(|error| script_error(error, timeout))?;
    let reply_units: Vec<u16> = reply.encode_utf16().collect();
    let Some(parsed) = js_json::parse(&reply_units) else {
        return Err("Error: invalid engine reply".to_owned());
    };
    if let Some(error) = json_text(&parsed, "error") {
        if let Some(decoded) = decode_wrapped_error(&error) {
            return Err(decoded);
        }
        return Err(js_error_text(&error));
    }
    Ok(reply)
}

/// `findPageId(graph, nodeId)` (host.rs) over the Rust graph.
fn find_page_id(g: &Graph, id: &JsString) -> Option<JsString> {
    let mut current = g.node(id);
    while let Some(node) = current {
        match node.parent_id.value().cloned().flatten() {
            Some(parent) => {
                let parent_node = g.node(&parent)?;
                if parent_node.type_.value().map(|t| t.as_str()) == Some("CANVAS") {
                    return Some(parent);
                }
                current = Some(parent_node);
            }
            None => {
                return (node.type_.value().map(|t| t.as_str()) == Some("CANVAS"))
                    .then(|| id.clone());
            }
        }
    }
    None
}

/// `render` (`tools/create/render.ts:7`).
pub fn render(host: &mut Host<'_>, input: &JsValue) -> R<V> {
    host.fresh()?;
    let jsx = args::text(input, "jsx").unwrap_or_default();
    let jsx = String::from_utf16_lossy(&jsx);
    let replace_text = args::text(input, "replace_id").map(|u| String::from_utf16_lossy(&u));
    let replace_id = replace_text
        .as_deref()
        .filter(|id| !id.is_empty())
        .map(JsString::from);
    let replacement = match &replace_id {
        Some(id) => match host.g.node(id) {
            Some(node) => {
                if node
                    .parent_id
                    .value()
                    .and_then(|id| id.as_ref())
                    .is_none_or(|id| id.0.is_empty())
                {
                    return Err("Error: Render replacement target does not exist".to_owned());
                }
                Some(node.clone())
            }
            None => return Err("Error: Render replacement target does not exist".to_owned()),
        },
        None => None,
    };
    let request_parent = args::text(input, "parent_id").map(JsString);
    let default_page = host.current_page()?;
    let parent = replacement
        .as_ref()
        .and_then(|node| node.parent_id.value().cloned().flatten())
        .or(request_parent)
        .or(Some(default_page));
    let Some(parent) = parent else {
        return Err("Error: Render parent does not belong to a page".to_owned());
    };
    let Some(parent_node) = host.g.node(&parent) else {
        return Err("Error: Render parent does not belong to a page".to_owned());
    };
    let is_canvas = parent_node.type_.value().map(|t| t.as_str()) == Some("CANVAS");
    if !is_canvas && find_page_id(host.g, &parent).is_none() {
        return Err("Error: Render parent does not belong to a page".to_owned());
    }
    let insert_index = match &replacement {
        Some(node) => {
            let id = node.id.value();
            let index = parent_node
                .child_ids
                .value()
                .and_then(|ids| ids.iter().position(|child| Some(child) == id))
                .map_or(-1.0, |index| index as f64);
            Some(index)
        }
        None => args::num(input, "insert_index"),
    };
    if let Some(index) = insert_index
        && (index < 0.0 || index.fract() != 0.0)
    {
        return Err("Error: Render insertion index must be a non-negative integer".to_owned());
    }
    let x = match args::num(input, "x") {
        Some(x) => Some(x),
        None => replacement
            .as_ref()
            .and_then(|node| node.x.value().copied()),
    };
    let y = match args::num(input, "y") {
        Some(y) => Some(y),
        None => replacement
            .as_ref()
            .and_then(|node| node.y.value().copied()),
    };
    if let Err(error) = host.g.assert_child_placement(&parent, "render") {
        return Err(js_error_text(&error));
    }
    let made = script_layers(host.g, &parent, &jsx)?;
    let counter = std::rc::Rc::new(std::cell::Cell::new(crate::driver::with_editor(
        host.script,
        |e| Ok(e.e10.random_ids),
    )?));
    let options = RenderOptions {
        parent_id: Some(parent.clone()),
        x,
        y,
        positions: Vec::new(),
        defer_layout: true,
        property_seed: None,
        property_counter: Some(counter.clone()),
    };
    let render_result = {
        let Host { script, g } = &mut *host;
        let mut fresh = |graph: &mut Graph| -> Result<(), String> {
            crate::driver::with_editor(script, |e| e.flush_pending_layout(graph))
        };
        render_roots_fresh(
            &super::icons::RenderArtworkHost,
            g,
            &made.tree,
            &options,
            &mut fresh,
        )
    };
    let _ = crate::driver::with_editor(host.script, |e| {
        e.e10.random_ids = counter.get();
        Ok(())
    });
    let results = match render_result {
        Ok(results) => results,
        Err(error) => return Err(js_error_text(&error)),
    };
    host.fresh()?;
    // `renderJSX` collects prop warnings on the graph as it renders, before `finishRenderPlacement`
    // inserts the roots and deletes the replaced layer.
    let mut warnings: Vec<String> =
        design_jsx::warnings::unsupported_prop_warnings(host.g, &made.tree)?;
    if let Some(index) = insert_index {
        for (offset, result) in results.iter().enumerate() {
            let id = JsString::from(result.id.as_str());
            if let Err(error) = host.g.insert_child_at(&id, &parent, index + offset as f64) {
                return Err(js_error_text(&error));
            }
        }
    }
    if let Some(replace) = &replace_id
        && let Err(error) = host.g.delete_node(replace)
    {
        return Err(js_error_text(&error));
    }
    let ids: Vec<JsString> = results
        .iter()
        .map(|result| JsString::from(result.id.as_str()))
        .collect();
    host.fresh()?;
    if let Err(error) = crate::e9::layout_authored_nodes(host.g, &ids) {
        return Err(js_error_text(&error));
    }
    let Some(first) = results.first() else {
        return Err("Error: JSX must return a Figma element (Frame, Text, etc)".to_owned());
    };
    for warning in &made.warnings {
        if !warnings.contains(warning) {
            warnings.push(warning.clone());
        }
    }
    for warning in &first.warnings {
        if !warnings.contains(warning) {
            warnings.push(warning.clone());
        }
    }
    let mut fields: Vec<(Vec<u16>, V)> = vec![
        (units("id"), s(&first.id)),
        (units("name"), s(&first.name)),
        (units("type"), s(&first.node_type)),
        (
            units("children"),
            V::Arr(first.child_ids.iter().map(|id| s(id)).collect()),
        ),
    ];
    if !warnings.is_empty() {
        fields.push((
            units("warnings"),
            V::Arr(warnings.iter().map(|warning| s(warning)).collect()),
        ));
    }
    if results.len() > 1 {
        let siblings: Vec<V> = results[1..]
            .iter()
            .map(|result| {
                obj(vec![
                    ("id", s(&result.id)),
                    ("name", s(&result.name)),
                    ("type", s(&result.node_type)),
                ])
            })
            .collect();
        fields.push(("siblings".encode_utf16().collect(), V::Arr(siblings)));
    }
    Ok(V::Obj(fields))
}
