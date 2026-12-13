//! The Rust port of `bundle.ts`: S1 ops build the graph, `sceneNodesToDesignDocument` projects it,
//! and `exportHTMLBundle` turns that projection into a page (`rust/shared/dom-css-bundle`).

#![forbid(unsafe_code)]

use std::cell::RefCell;

use dom_css_bundle::{AssetMode, Bundle, CssStyle, HtmlMode, Options};
use dom_css_project::{
    DesignNode, Document, ProjectOptions, VectorElementRenderer, scene_nodes_to_design_document,
};
use js_json::Json;
use scene_graph::scene::Graph;
use scene_graph::types::JsString;
use sg_script::read::{field, optional_bool, optional_text, text_list};
use sg_script::{Op, Script};

thread_local! {
    /// The document the projection op built, for the bundle after the script run.
    static DOCUMENT: RefCell<Option<Document>> = const { RefCell::new(None) };
}

fn invalid(message: impl Into<String>) -> String {
    format!("InvalidOpError: {}", message.into())
}

fn invalid_op(message: impl Into<String>) -> String {
    format!("InvalidOp: {}", message.into())
}

fn key(name: &str) -> Vec<u16> {
    name.encode_utf16().collect()
}

fn text_value(value: &str) -> Json {
    Json::Str(value.encode_utf16().collect())
}

fn style_value(style: &indexmap::IndexMap<String, String>) -> Json {
    Json::Obj(
        style
            .iter()
            .map(|(key, value)| (key.encode_utf16().collect(), text_value(value)))
            .collect(),
    )
}

fn node_value(node: &DesignNode) -> Json {
    match node {
        DesignNode::Text(text) => Json::Obj(vec![
            (key("type"), text_value("text")),
            (key("text"), text_value(text)),
        ]),
        DesignNode::Element(element) => element_value(element),
    }
}

fn element_value(element: &dom_css_project::Element) -> Json {
    let mut members = vec![
        (key("type"), text_value("element")),
        (key("tagName"), text_value(&element.tag_name)),
        (key("attrs"), style_value(&element.attrs)),
    ];
    if let Some(style) = &element.inline_style {
        members.push((key("inlineStyle"), style_value(style)));
    }
    members.push((
        key("children"),
        Json::Arr(element.children.iter().map(node_value).collect()),
    ));
    if !element.source_id.is_empty() {
        members.push((key("sourceSceneNodeId"), text_value(&element.source_id)));
    }
    Json::Obj(members)
}

fn document_value(document: &Document) -> Json {
    Json::Obj(vec![
        (key("type"), text_value("document")),
        (
            key("children"),
            Json::Arr(document.children.iter().map(node_value).collect()),
        ),
    ])
}

/// `sceneNodesToDesignDocument`: stores the document and returns the reduced one.
fn project_op(graph: &mut Graph, op: Op<'_>) -> Result<String, String> {
    let tokens = match field(op, "tokens") {
        None => true,
        Some(Json::Bool(tokens)) => *tokens,
        Some(_) => return Err(invalid_op("\"tokens\" must be a boolean")),
    };
    let vector_element: Option<VectorElementRenderer<'_>> =
        match optional_bool(op, "vectorElement")? {
            Some(true) => Some(&dom_css_project::vector::vector_element),
            _ => None,
        };
    let options = ProjectOptions {
        include_source_ids: optional_bool(op, "includeSourceIds")?.unwrap_or(true),
        include_layer_names: optional_bool(op, "includeLayerNames")?.unwrap_or(false),
        vector_element,
        tokens,
        shown: None,
    };
    let node_ids = text_list(op, "nodeIds")?
        .into_iter()
        .map(|id| JsString::from(id.as_str()))
        .collect::<Vec<_>>();
    let document = scene_nodes_to_design_document(graph, &node_ids, &options)?;
    let encoded = document_value(&document);
    DOCUMENT.with(|slot| *slot.borrow_mut() = Some(document));
    Ok(String::from_utf16_lossy(&js_json::stringify(&encoded)))
}

fn option_text(op: Op<'_>, name: &str) -> Result<Option<String>, String> {
    Ok(optional_text(op, name)?.map(|value| String::from_utf16_lossy(&value.0)))
}

/// The bundle op's options; the loader and fonts are refused, as the port declines them.
fn bundle_options(op: Op<'_>) -> Result<Options, String> {
    if let Some(fonts) = option_text(op, "fonts")?
        && fonts != "none"
        && fonts != "fixture"
    {
        return Err(invalid("unknown fonts option"));
    }
    let _loader = field(op, "loadTailwindStylesheet").is_some();
    let html = option_text(op, "html")?;
    let style = option_text(op, "style")?;
    let assets = option_text(op, "assets")?;
    Ok(Options {
        html: if html.as_deref() == Some("standalone") {
            HtmlMode::Standalone
        } else {
            HtmlMode::Fragment
        },
        style: if style.as_deref() == Some("tailwind") {
            CssStyle::Tailwind
        } else {
            CssStyle::Inline
        },
        assets: if assets.as_deref() == Some("external") {
            AssetMode::External
        } else {
            AssetMode::Inline
        },
        asset_base_path: option_text(op, "assetBasePath")?.unwrap_or_else(|| "assets".to_owned()),
        token_css: String::new(),
    })
}

fn bundle_json(bundle: &Bundle) -> Result<Json, String> {
    let mut files = Vec::new();
    for file in &bundle.files {
        let content = match String::from_utf8(file.content.clone()) {
            Ok(content) => text_value(&content),
            Err(_) => Json::Obj(vec![(
                key("$bytes"),
                Json::Arr(
                    file.content
                        .iter()
                        .map(|b| Json::Num(f64::from(*b)))
                        .collect(),
                ),
            )]),
        };
        files.push(Json::Obj(vec![
            (key("path"), text_value(&file.path)),
            (key("content"), content),
        ]));
    }
    Ok(Json::Obj(vec![
        (key("entrypoint"), text_value(&bundle.entrypoint)),
        (key("files"), Json::Arr(files)),
    ]))
}

fn ops(
    _: &mut Script,
    graph: &mut Graph,
    name: &str,
    op: Op<'_>,
) -> Option<Result<String, String>> {
    (name == "sceneNodesToDesignDocument").then(|| project_op(graph, op))
}

/// Port of `runBundleScript` (`bundle.ts`).
pub async fn run_bundle_script(script: String) -> Result<String, String> {
    let units: Vec<u16> = script.encode_utf16().collect();
    let parsed = js_json::parse(&units);
    let Some(Json::Arr(ref list)) = parsed else {
        return sg_script::run_graph_script_with(&script, ops);
    };
    let Some((last, head)) = list.split_last() else {
        return Err(invalid("the last op must be exportHTMLBundle"));
    };
    let Json::Obj(entries) = last else {
        return Err(invalid("the last op must be exportHTMLBundle"));
    };
    if last.get("op") != Some(&Json::Str(key("exportHTMLBundle"))) {
        return Err(invalid("the last op must be exportHTMLBundle"));
    }
    let options = bundle_options(entries.as_slice())?;
    let head_text = String::from_utf16_lossy(&js_json::stringify(&Json::Arr(head.to_vec())));
    DOCUMENT.with(|slot| *slot.borrow_mut() = None);
    let head_text = sg_script::run_graph_script_with(&head_text, ops)?;
    let head_json =
        js_json::parse(&head_text.encode_utf16().collect::<Vec<_>>()).unwrap_or(Json::Null);
    let document = DOCUMENT.with(|slot| slot.borrow_mut().take());
    let Some(document) = document else {
        let result = Json::Obj(vec![(key("head"), head_json), (key("bundle"), Json::Null)]);
        return Ok(String::from_utf16_lossy(&js_json::stringify(&result)));
    };
    let bundle = if options.html == dom_css_bundle::HtmlMode::Standalone
        && options.style == dom_css_bundle::CssStyle::Tailwind
    {
        let (body, classes) = dom_css_bundle::standalone_tailwind_body(&document);
        let base_css = dom_css_bundle::standalone_tailwind_base(&document);
        let compiled = if classes.is_empty() {
            String::new()
        } else {
            let classes_json =
                serde_json::to_string(&classes).map_err(|error| error.to_string())?;
            let sandbox = js_sandbox::Sandbox::new(js_sandbox::Limits::default())
                .map_err(|error| error.to_string())?;
            sandbox
                .compile_tailwind_standalone(
                    &options.token_css,
                    &classes_json,
                    Some(std::time::Duration::from_secs(60)),
                )
                .map_err(|error| {
                    let text = error.to_string();
                    let text = text.strip_prefix("engine: ").unwrap_or(&text);
                    text.strip_prefix("Error: ").unwrap_or(text).to_owned()
                })?
        };
        dom_css_bundle::assemble_standalone_tailwind(&body, &base_css, &compiled, &options)
    } else {
        dom_css_bundle::export_html_bundle(&document, &options).map_err(invalid)?
    };
    let result = Json::Obj(vec![
        (key("head"), head_json),
        (key("bundle"), bundle_json(&bundle)?),
    ]);
    Ok(String::from_utf16_lossy(&js_json::stringify(&result)))
}
