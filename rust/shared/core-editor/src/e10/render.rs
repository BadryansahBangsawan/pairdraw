//! The `render` tool (`packages/core/src/tools/create/render.ts`): `resolveRenderPlacement` ->
//! `prepareSlotInsertion` -> the QuickJS design-JSX tree -> `render_roots` with layout deferred ->
//! `finishRenderPlacement` (order, replacement, layout).

use std::cell::RefCell;

use design_jsx::renderer::{RenderOptions, render_roots_fresh, tree_from_json};
use js_value::JsValue;
use scene_graph::scene::Graph;
use scene_graph::types::JsString;

use super::args;
use super::host::Host;
use crate::R;
use crate::e8::value::{V, obj, s, units};

thread_local! {
    /// The QuickJS sandbox the design-JSX render step runs in (ADR-019).
    static JSX_SANDBOX: RefCell<Option<js_sandbox::Sandbox>> = const { RefCell::new(None) };
}

/// `errorText(error)` (`e10-body.ts:271`): a JS error keeps the name it has.
fn js_error_text(error: &str) -> String {
    for prefix in [
        "Error: ",
        "TypeError: ",
        "ReferenceError: ",
        "RangeError: ",
        "SyntaxError: ",
        "URIError: ",
        "EvalError: ",
    ] {
        if error.starts_with(prefix) {
            return error.to_owned();
        }
    }
    if error.ends_with(" is not defined")
        || error.ends_with(" is not initialized")
        || error.contains(" before initialization")
    {
        return format!("ReferenceError: {error}");
    }
    let lower = error.to_ascii_lowercase();
    if lower.starts_with("cannot read propert")
        || lower.starts_with("cannot set propert")
        || error.starts_with("Cannot convert")
        || error.ends_with(" is not a function")
        || error.ends_with(" is not iterable")
    {
        return format!("TypeError: {error}");
    }
    format!("Error: {error}")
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
    let reply: Result<String, String> = JSX_SANDBOX.with(|cell| {
        let mut slot = cell.borrow_mut();
        if slot.is_none() {
            match js_sandbox::Sandbox::new(js_sandbox::Limits::default()) {
                Ok(sandbox) => *slot = Some(sandbox),
                Err(error) => return Err(error.to_string()),
            }
        }
        match slot.as_ref() {
            Some(sandbox) => sandbox
                .render_design_jsx(&jsx, None, Some(std::time::Duration::from_secs(60)))
                .map_err(|error| error.to_string()),
            None => Err("sandbox did not start".to_owned()),
        }
    });
    let reply = match reply {
        Ok(reply) => reply,
        Err(error) => return Err(js_error_text(&error.to_string())),
    };
    let Some(parsed) = js_json::parse(&reply.encode_utf16().collect::<Vec<_>>()) else {
        return Err("Error: invalid engine reply".to_owned());
    };
    if let Some(error) = parsed.get("error").and_then(|value| match value {
        js_json::Json::Str(units) => Some(String::from_utf16_lossy(units)),
        _ => None,
    }) {
        return Err(js_error_text(&error));
    }
    let Some(tree) = parsed
        .get("ok")
        .and_then(|ok| ok.get("tree"))
        .and_then(tree_from_json)
    else {
        return Err("Error: invalid engine reply".to_owned());
    };
    let helper_warnings: Vec<String> = parsed
        .get("ok")
        .and_then(|ok| ok.get("warnings"))
        .and_then(|warnings| match warnings {
            js_json::Json::Arr(items) => Some(
                items
                    .iter()
                    .filter_map(|item| match item {
                        js_json::Json::Str(units) => Some(String::from_utf16_lossy(units)),
                        _ => None,
                    })
                    .collect(),
            ),
            _ => None,
        })
        .unwrap_or_default();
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
            &tree,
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
    // `renderJSX` collects prop warnings on the graph as it renders, before `finishRenderPlacement`
    // inserts the roots and deletes the replaced layer.
    let mut warnings: Vec<String> = design_jsx::warnings::unsupported_prop_warnings(host.g, &tree)?;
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
    let fonts = crate::driver::with_editor(host.script, |e| Ok(e.e10.font_manager.clone()))?;
    if let Err(error) = crate::e9::layout_authored_nodes_with(host.g, &ids, Some(&fonts)) {
        return Err(js_error_text(&error));
    }
    let Some(first) = results.first() else {
        return Err("Error: JSX must return a Figma element (Frame, Text, etc)".to_owned());
    };
    for warning in &helper_warnings {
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
