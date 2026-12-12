//! Rust port of `graph-async.ts`: `designDocumentToSceneGraph`, `htmlToSceneGraph` and
//! `tailwindHTMLToSceneGraph` on one fresh graph per script.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use core_html_import::{Options, design_document_to_scene_graph};
use dom_css_import::{DesignDocument, DesignElement, DesignNode, StyleMap};
use js_json::Json;
use js_sandbox::{Limits, Sandbox};
use scene_graph::scene::{Graph, IdGen};
use scene_graph::types::encode_node;
use serde_json::Value as Serde;

thread_local! {
    static SANDBOX: RefCell<Option<Sandbox>> = const { RefCell::new(None) };
}

fn get<'a>(entries: &'a [(Vec<u16>, Json)], key: &str) -> Option<&'a Json> {
    entries
        .iter()
        .find(|(name, _)| name.iter().copied().eq(key.encode_utf16()))
        .map(|(_, value)| value)
}

fn text(value: Option<&Json>) -> Option<String> {
    match value {
        Some(Json::Str(units)) => Some(String::from_utf16_lossy(units)),
        _ => None,
    }
}

fn serde_text(value: Option<&Serde>) -> Option<String> {
    match value {
        Some(Serde::String(text)) => Some(text.clone()),
        _ => None,
    }
}

fn style_map(value: Option<&Serde>) -> StyleMap {
    let mut map = StyleMap::new();
    if let Some(Serde::Object(entries)) = value {
        for (key, item) in entries {
            if let Some(value) = serde_text(Some(item)) {
                map.insert(key.clone(), value);
            }
        }
    }
    map
}

fn document_node(value: &Serde) -> Result<DesignNode, String> {
    let Serde::Object(entries) = value else {
        return Err("invalid document".to_owned());
    };
    match serde_text(entries.get("type")).as_deref() {
        Some("text") => Ok(DesignNode::Text(
            serde_text(entries.get("text")).unwrap_or_default(),
        )),
        Some("element") => {
            let mut children = Vec::new();
            if let Some(Serde::Array(items)) = entries.get("children") {
                for item in items {
                    children.push(document_node(item)?);
                }
            }
            Ok(DesignNode::Element(Box::new(DesignElement {
                tag_name: serde_text(entries.get("tagName")).unwrap_or_default(),
                attrs: style_map(entries.get("attrs")),
                children,
                inline_style: entries
                    .get("inlineStyle")
                    .map(|value| style_map(Some(value))),
                computed_style: entries
                    .get("computedStyle")
                    .map(|value| style_map(Some(value))),
            })))
        }
        _ => Err("invalid document".to_owned()),
    }
}

fn design_document(value: &Json) -> Result<DesignDocument, String> {
    let serde: Serde = serde_json::from_str(&String::from_utf16_lossy(&js_json::stringify(value)))
        .map_err(|error| error.to_string())?;
    let Serde::Object(entries) = serde else {
        return Err("invalid document".to_owned());
    };
    let Some(Serde::Array(items)) = entries.get("children") else {
        return Err("Cannot read properties of undefined (reading 'map')".to_owned());
    };
    let mut children = Vec::new();
    for item in items {
        children.push(document_node(item)?);
    }
    Ok(DesignDocument { children })
}

fn valid_document_node(value: &Json) -> bool {
    let Json::Obj(entries) = value else {
        return false;
    };
    match text(get(entries, "type")).as_deref() {
        Some("text") => matches!(get(entries, "text"), Some(Json::Str(_))),
        Some("element") => {
            if !matches!(get(entries, "tagName"), Some(Json::Str(_))) {
                return false;
            }
            let Some(Json::Obj(attrs)) = get(entries, "attrs") else {
                return false;
            };
            if !attrs.iter().all(|(_, value)| matches!(value, Json::Str(_))) {
                return false;
            }
            let Some(Json::Arr(children)) = get(entries, "children") else {
                return false;
            };
            if !children.iter().all(valid_document_node) {
                return false;
            }
            for key in ["inlineStyle", "computedStyle"] {
                if let Some(value) = get(entries, key) {
                    let Json::Obj(style) = value else {
                        return false;
                    };
                    if !style.iter().all(|(_, item)| matches!(item, Json::Str(_))) {
                        return false;
                    }
                }
            }
            true
        }
        _ => false,
    }
}

fn valid_document(value: &Json) -> bool {
    let Json::Obj(entries) = value else {
        return false;
    };
    matches!(get(entries, "children"), Some(Json::Arr(children)) if children.iter().all(valid_document_node))
}

fn valid_css(css: &str) -> bool {
    let without_comments = css
        .split("/*")
        .enumerate()
        .map(|(index, part)| {
            if index == 0 {
                part.to_owned()
            } else {
                part.split_once("*/")
                    .map_or(String::new(), |(_, rest)| rest.to_owned())
            }
        })
        .collect::<Vec<_>>()
        .join("");
    for line in without_comments.lines() {
        let mut text = line.trim();
        if text.is_empty() || text.starts_with('@') {
            continue;
        }
        if let Some(open) = text.find('{') {
            let close = text.rfind('}').unwrap_or(text.len());
            text = &text[open + 1..close.max(open + 1)];
        }
        for declaration in text.split(';') {
            let part = declaration.trim();
            if part.is_empty() || part.starts_with('@') {
                continue;
            }
            if !part.contains(':') && part.chars().any(char::is_whitespace) {
                return false;
            }
        }
    }
    true
}

fn candidates(value: Option<&Json>) -> Vec<String> {
    let mut out = Vec::new();
    let mut push = |text: &str| {
        for class in text.split_whitespace() {
            let class = class.trim();
            if !class.is_empty() {
                out.push(class.to_owned());
            }
        }
    };
    match value {
        Some(Json::Str(units)) => push(&String::from_utf16_lossy(units)),
        Some(Json::Arr(items)) => {
            for item in items {
                if let Some(class) = text(Some(item)) {
                    push(&class);
                }
            }
        }
        _ => {}
    }
    out
}

fn ids() -> IdGen {
    let next = Rc::new(RefCell::new(1u32));
    Rc::new(RefCell::new(move |_: &Graph| {
        let mut counter = next.borrow_mut();
        let id = format!("2:{}", *counter);
        *counter += 1;
        id
    }))
}

fn sandbox_css(candidates: &[String], css: &str) -> Result<String, String> {
    let compiler_css = dom_css_code_import::tailwind_compiler_css(css);
    let classes = String::from_utf16_lossy(&js_json::stringify(&Json::Arr(
        candidates
            .iter()
            .map(|class| Json::Str(class.encode_utf16().collect()))
            .collect(),
    )));
    SANDBOX.with(|cell| {
        let mut slot = cell.borrow_mut();
        if slot.is_none() {
            *slot = Some(Sandbox::new(Limits::default()).map_err(|error| error.to_string())?);
        }
        let sandbox = slot.as_ref().ok_or_else(|| "no sandbox".to_owned())?;
        sandbox
            .compile_tailwind(&compiler_css, &classes, Some(Duration::from_secs(60)))
            .map_err(|error| {
                // The driver returns the JS `Error.message`; `SandboxError` adds its own prefixes.
                let text = error.to_string();
                let text = text.strip_prefix("engine: ").unwrap_or(&text);
                text.strip_prefix("Error: ").unwrap_or(text).to_owned()
            })
    })
}

fn page_name(entries: &[(Vec<u16>, Json)]) -> Option<String> {
    let options = match get(entries, "options") {
        Some(Json::Obj(options)) => options,
        _ => return None,
    };
    text(get(options, "pageName"))
}

fn graph_dump(graph: &Graph) -> String {
    let nodes = Json::Arr(
        graph
            .nodes()
            .map(|node| Json::Str(encode_node(node).encode_utf16().collect()))
            .collect(),
    );
    String::from_utf16_lossy(&js_json::stringify(&Json::Obj(vec![(
        "ok".encode_utf16().collect(),
        Json::Obj(vec![("nodes".encode_utf16().collect(), nodes)]),
    )])))
}

fn run_script(script: &str) -> Result<String, String> {
    let units: Vec<u16> = script.encode_utf16().collect();
    let Some(Json::Obj(entries)) = &js_json::parse(&units) else {
        return Ok("{\"error\":\"invalid script\"}".to_owned());
    };
    let op = text(get(entries, "op")).unwrap_or_default();
    let (document, options) = match op.as_str() {
        "designDocument" => {
            let Some(document) = get(entries, "document") else {
                return Ok("{\"error\":\"invalid script\"}".to_owned());
            };
            if !valid_document(document) {
                return Ok("{\"error\":\"invalid script\"}".to_owned());
            }
            (design_document(document)?, page_name(entries))
        }
        "html" => {
            let Some(html) = text(get(entries, "html")) else {
                return Ok("{\"error\":\"invalid script\"}".to_owned());
            };
            let css = text(get(entries, "css"));
            (
                dom_css_import::html_to_design_document(&html, css.as_deref()),
                page_name(entries),
            )
        }
        "tailwind" => {
            let Some(html) = text(get(entries, "html")) else {
                return Ok("{\"error\":\"invalid script\"}".to_owned());
            };
            if !matches!(
                get(entries, "candidates"),
                Some(Json::Str(_)) | Some(Json::Arr(_))
            ) {
                return Ok("{\"error\":\"invalid script\"}".to_owned());
            }
            let css = text(get(entries, "css")).unwrap_or_default();
            if !valid_css(&css) {
                return Ok("{\"error\":\"invalid script\"}".to_owned());
            }
            if let Some(Json::Arr(items)) = get(entries, "candidates")
                && items.iter().any(|item| !matches!(item, Json::Str(_)))
            {
                return Ok("{\"error\":\"invalid script\"}".to_owned());
            }
            let classes = candidates(get(entries, "candidates"));
            let compiled = sandbox_css(&classes, &css)?;
            (
                dom_css_import::html_to_design_document(&html, Some(&compiled)),
                page_name(entries),
            )
        }
        _ => return Ok("{\"error\":\"invalid script\"}".to_owned()),
    };
    let graph = design_document_to_scene_graph(
        &document,
        &Options {
            page_name: options,
            available_families: None,
        },
        ids(),
    )?;
    Ok(graph_dump(&graph))
}

/// `runDomCssGraphAsyncScript`.
pub fn run_dom_css_graph_async_script(script: String) -> Result<String, String> {
    match run_script(&script) {
        Ok(reply) => Ok(reply),
        Err(error) => Ok(String::from_utf16_lossy(&js_json::stringify(&Json::Obj(
            vec![(
                "error".encode_utf16().collect(),
                Json::Str(error.encode_utf16().collect()),
            )],
        )))),
    }
}
