//! Slice E9a of the Core engine (`MAP.md` row 2.1): the editor-side document IO of `.fig`, `.pen`
//! and design tokens, and the parity driver's operations for it
//! (`rust/parity/core-engine/e9.ts`).

mod drawio;
mod drawio_write;
mod fig;
mod fig_document;
mod fig_io;
mod fig_open;
mod fig_patch;
pub(crate) mod fig_write;
pub use fig_write::{HeadlessThumbnail, PreviewFn, png_with_size};
mod code;
mod html;
mod layout;
mod pen_io;
mod registry;
pub mod subgraph;
pub mod svg;
pub use svg::{SvgVectorizeResult, svg_to_vector_paths};
pub mod tokens;
mod tokens_project;
pub mod tokens_sync;

pub use fig_graph::fonts::FontInput;
pub use fig_patch::{
    ArchiveTracker, export_fig_file_with_archive_with_provider, open_session_with_fonts,
    open_session_with_info,
};
pub use fig_write::{Options as FigWriteOptions, export_fig_file};
pub use layout::{
    layout_authored_nodes, layout_for_impact, layout_for_impact_parts, size_auto_resizing_text,
};
pub use pen_io::{
    OpenImport, fresh_pen_graph, read_pen_document, write_document as write_pen_document,
};
pub use tokens_sync::{plan_drift, read_token_source_files, token_source_for_files};

/// The glyph data a `.fig` write stores for text it shaped (`derived-text/build.ts`).
pub use fig_graph::export::text::{ShapeCommand, ShapedBaseline, ShapedGlyph, ShapedText};
/// `withFigExportRuntime`'s `shapeText`: the shaper a `.fig` write installs for text with no
/// saved glyphs.
pub type ShapeTextFn<'a> = fig_graph::export::context::ShapeTextFn<'a>;

/// `settleFontDigestMap(graph)`: the digests of the font files the document's text uses, by
/// `family|style`.
pub type FontDigestMap = indexmap::IndexMap<scene_graph::types::JsString, Vec<u8>>;
/// A provider that computes [`FontDigestMap`] for a graph.
pub type FontDigestProvider = dyn Fn(&scene_graph::scene::Graph) -> FontDigestMap;

/// The font runtime a `.fig` patched save reads, as TS's module `fontManager` and
/// `getCanvasKit` supply it: `shapeText` for text with no saved glyphs, and
/// `settleFontDigestMap`'s digests by `family|style`.
pub struct FigExportRuntime {
    /// `withFigExportRuntime`'s `shapeText`.
    pub shape_text: Box<ShapeTextFn<'static>>,
    /// `settleFontDigestMap(graph)`.
    pub font_digest_map: Box<FontDigestProvider>,
}

thread_local! {
    static FIG_EXPORT_RUNTIME: std::cell::RefCell<Option<std::rc::Rc<FigExportRuntime>>> =
        const { std::cell::RefCell::new(None) };
}

/// Installs (or clears) the font runtime the `figPatchSave` E9 op reads, standing in for the
/// module `fontManager` and `getCanvasKit` that `savePatchable` reaches in TS.
pub fn set_fig_export_runtime(runtime: Option<std::rc::Rc<FigExportRuntime>>) {
    FIG_EXPORT_RUNTIME.with(|slot| *slot.borrow_mut() = runtime);
}

pub(crate) fn fig_export_runtime() -> Option<std::rc::Rc<FigExportRuntime>> {
    FIG_EXPORT_RUNTIME.with(|slot| slot.borrow().clone())
}

/// `writeDocument` for the CLI: the bytes a document format writes, and the warnings it prints.
/// `document_name` is the archive's file name (the export path's, when it is named after one).
pub fn write_document_bytes(
    g: &mut Graph,
    format: &str,
    document_name: Option<&str>,
) -> R<(Vec<u8>, Vec<String>)> {
    write_document_bytes_with_thumbnail(g, format, document_name, None)
}

/// `writeDocument` with a headless thumbnail (see [`fig_write::HeadlessThumbnail`]).
pub fn write_document_bytes_with_thumbnail(
    g: &mut Graph,
    format: &str,
    document_name: Option<&str>,
    headless_thumbnail: Option<fig_write::HeadlessThumbnail>,
) -> R<(Vec<u8>, Vec<String>)> {
    write_document_bytes_with_shaper(g, format, document_name, headless_thumbnail, None)
}

/// `writeDocument` of a `.fig` that carries `fonts` (`documentFontsOf(graph)`), so its text draws
/// in them wherever it opens.
pub fn write_fig_bytes_with_fonts(
    g: &Graph,
    document_name: &str,
    headless_thumbnail: Option<fig_write::HeadlessThumbnail>,
    fonts: &[FontInput],
) -> R<Vec<u8>> {
    let options = fig_write::Options {
        document_name: Some(JsString(document_name.encode_utf16().collect())),
        thumbnail_page_id: None,
        headless_thumbnail,
        font_digest_map: None,
    };
    fig_write::export_fig_file_with_fonts(g, &options, fonts).map(|(bytes, _)| bytes)
}

/// `writeDocument` with `withFigExportRuntime`'s `shapeText` for a `.fig` whose text has no saved
/// glyphs (`shape_text`), and a headless thumbnail (see [`fig_write::HeadlessThumbnail`]).
pub fn write_document_bytes_with_shaper<'a>(
    g: &'a mut Graph,
    format: &str,
    document_name: Option<&str>,
    headless_thumbnail: Option<fig_write::HeadlessThumbnail>,
    shape_text: Option<&'a ShapeTextFn<'a>>,
) -> R<(Vec<u8>, Vec<String>)> {
    write_document_bytes_with_preview(
        g,
        format,
        document_name,
        headless_thumbnail,
        shape_text,
        None,
        None,
    )
}

/// `writeDocument` with a `.fig` preview that draws after the records are encoded
/// (`figFileExtras` after `encodeMessage`), so its layout pass never reaches them.
pub fn write_document_bytes_with_preview<'a>(
    g: &'a mut Graph,
    format: &str,
    document_name: Option<&str>,
    headless_thumbnail: Option<fig_write::HeadlessThumbnail>,
    shape_text: Option<&'a ShapeTextFn<'a>>,
    preview: Option<&mut fig_write::PreviewFn<'_>>,
    font_digest_map: Option<indexmap::IndexMap<scene_graph::types::JsString, Vec<u8>>>,
) -> R<(Vec<u8>, Vec<String>)> {
    match format {
        "fig" => {
            let options = fig_write::Options {
                document_name: document_name.map(|name| JsString(name.encode_utf16().collect())),
                thumbnail_page_id: None,
                headless_thumbnail,
                font_digest_map: font_digest_map.clone(),
            };
            let (bytes, _) = match preview {
                Some(preview) => {
                    fig_write::export_fig_file_with_preview(g, &options, shape_text, preview)?
                }
                None => fig_write::export_fig_file_with_shaper(g, &options, shape_text)?,
            };
            Ok((bytes, Vec::new()))
        }
        "pen" => {
            let written = pen_io::write_document(g)?;
            let JsValue::Object(object) = written else {
                return Err("Error: the .pen writer returned no document".to_owned());
            };
            let text = match object.get("data") {
                Some(JsValue::String(units)) => String::from_utf16_lossy(units),
                _ => String::new(),
            };
            let warnings = match object.get("warnings") {
                Some(JsValue::Array(items)) => items
                    .iter()
                    .filter_map(|item| match item {
                        JsValue::String(units) => Some(String::from_utf16_lossy(units)),
                        _ => None,
                    })
                    .collect(),
                _ => Vec::new(),
            };
            Ok((text.into_bytes(), warnings))
        }
        "drawio" => drawio_write::document_bytes(g),
        _ => Err(format!(
            "Error: Format does not support writeDocument: {format}"
        )),
    }
}

/// `drawioFormat.readDocument`: a draw.io text file, or a PNG/SVG export that embeds one, as the
/// layers it describes.
pub fn read_drawio_document(bytes: &[u8]) -> R<Graph> {
    let file = match std::str::from_utf8(bytes) {
        Ok(source) if source.trim_start().starts_with('<') => {
            let mut budget = serde_json::json!({ "remaining": 32.0 * 1024.0 * 1024.0 });
            drawio_read::parse_draw_io_file(source.to_owned(), &mut budget)?
        }
        _ => drawio_read::embedded::read_draw_io_bytes(bytes)?,
    };
    if file.is_null() {
        return Err("Error: the file is not a draw.io diagram".to_owned());
    }
    let mut graph = drawio::drawio_to_scene_graph(&file)?;
    let pages: Vec<JsString> = graph.get_pages(false);
    layout::layout_authored_nodes(&mut graph, &pages)?;
    Ok(graph)
}

/// `readHTMLDocument`'s layers on a fresh graph, with the styled document they were built from.
/// The ids come from `generateId()`, as the TS read draws them.
pub fn read_html_document(
    html: &str,
    css_text: Option<&str>,
    page_name: Option<String>,
) -> R<(Graph, dom_css_import::DesignDocument)> {
    let ids: IdGen = Rc::new(RefCell::new(|_: &Graph| pen::read::ids::generate_id()));
    read_html_document_with_ids(html, css_text, page_name, ids)
}

/// `readHTMLDocument` with a caller-chosen node id generator (for example a non-zero session id in
/// the CLI, matching `packages/scene-graph/src/ids.ts`).
pub fn read_html_document_with_ids(
    html: &str,
    css_text: Option<&str>,
    page_name: Option<String>,
    ids: IdGen,
) -> R<(Graph, dom_css_import::DesignDocument)> {
    let styled = dom_css_import::html_to_design_document(html, css_text);
    let mut graph = core_html_import::design_document_to_scene_graph(
        &styled,
        &core_html_import::Options {
            page_name,
            available_families: None,
        },
        ids,
    )?;
    let pages = graph.get_pages(false);
    let empty = pages.iter().all(|page| {
        graph
            .node(page)
            .is_none_or(|node| node.child_ids.value().is_none_or(|ids| ids.is_empty()))
    });
    if empty {
        return Err(
            "Error: No layers found in this HTML document; check that it is HTML with visible content."
                .to_owned(),
        );
    }
    layout::layout_authored_nodes(&mut graph, &pages)?;
    Ok((graph, styled))
}

/// Forgets the files `figFile` stored and the documents opened: each script starts with none.
pub fn reset_files() {
    tokens::reset_style_ids();
    fig_io::reset_files();
    fig_open::reset_opened();
    fig_patch::reset_patchable();
}

use std::cell::RefCell;
use std::rc::Rc;

use js_json::Json;
use js_value::JsValue;
use scene_graph::scene::{Graph, IdGen};
use scene_graph::types::JsString;
use sg_script::read::{field, invalid, optional_text, text};
use sg_script::{Op, Script};

use crate::R;

use self::registry::{Registry, Scope, adapter_data};

fn enc(value: &JsValue) -> String {
    pen::encode(value)
}

fn strings(items: impl IntoIterator<Item = String>) -> JsValue {
    JsValue::Array(items.into_iter().map(|s| JsValue::string(&s)).collect())
}

/// `registryOf(op)`: the adapters `ids` names, or every built-in one.
fn registry_of(op: Op<'_>) -> R<Registry> {
    match field(op, "ids") {
        None => Ok(Registry::builtin()),
        Some(Json::Arr(items)) => {
            let mut ids = Vec::new();
            for item in items {
                match item {
                    Json::Str(units) => ids.push(String::from_utf16_lossy(units)),
                    _ => return Err(invalid("\"ids\" must be a list of strings")),
                }
            }
            Registry::of_ids(&ids)
        }
        Some(_) => Err(invalid("\"ids\" must be a list of strings")),
    }
}

fn ids(adapters: Vec<&'static registry::Adapter>) -> JsValue {
    strings(adapters.into_iter().map(|a| a.name.to_owned()))
}

fn io_find(op: Op<'_>) -> R<String> {
    let registry = registry_of(op)?;
    let kind = text(op, "kind")?.to_string();
    let name = |op: Op<'_>| text(op, "name").map(|t| String::from_utf16_lossy(&t.0));
    let found = |a: Option<&'static registry::Adapter>| {
        a.map_or(JsValue::Null, |a| JsValue::string(a.name))
    };
    Ok(enc(&match kind.as_str() {
        "reader" => {
            let file = name(op)?;
            let mime = optional_text(op, "mime")?.map(|t| String::from_utf16_lossy(&t.0));
            found(registry.find_reader(&file, mime.as_deref()))
        }
        "writer" => found(registry.find_writer(&name(op)?)),
        "readable" => ids(registry.list_readable()),
        "writable" => ids(registry.list_writable()),
        "export" => {
            let scope = match text(op, "scope")?.to_string().as_str() {
                "document" => Scope::Document,
                "page" => Scope::Page,
                "selection" => Scope::Selection,
                "node" => Scope::Node,
                _ => {
                    return Err(invalid(
                        "\"scope\" must be document, page, selection or node",
                    ));
                }
            };
            ids(registry.list_export(scope))
        }
        _ => {
            return Err(invalid(
                "\"kind\" must be reader, writer, readable, writable or export",
            ));
        }
    }))
}

/// `figThumbnailPageId`'s `pages`: a list of `{id, name}` strings.
fn pages(op: Op<'_>) -> R<Vec<(scene_graph::types::JsString, scene_graph::types::JsString)>> {
    let bad = || invalid("\"pages\" must be a list of {id, name}");
    let Some(Json::Arr(items)) = field(op, "pages") else {
        return Err(bad());
    };
    items
        .iter()
        .map(|item| match (item.get("id"), item.get("name")) {
            (Some(Json::Str(id)), Some(Json::Str(name))) => Ok((
                scene_graph::types::JsString(id.clone()),
                scene_graph::types::JsString(name.clone()),
            )),
            _ => Err(bad()),
        })
        .collect()
}

/// `findPageId` and `findPageChildId` (`io/subgraph.ts:238`): the page holding a node, or the page
/// child that does.
fn find_page(g: &Graph, op: Op<'_>, child: bool) -> R<Option<scene_graph::types::JsString>> {
    let id = text(op, "id")?;
    let kind = |id: &scene_graph::types::JsString| g.node(id).map(crate::kind);
    let parent_of = |id: &scene_graph::types::JsString| match g.node(id).map(|n| &n.parent_id) {
        Some(scene_graph::types::Field::Value(Some(p))) if !p.0.is_empty() => Some(p.clone()),
        _ => None,
    };
    let mut current = id;
    if g.node(&current).is_none() {
        return Ok(None);
    }
    while let Some(parent_id) = parent_of(&current) {
        if g.node(&parent_id).is_none() {
            return Ok(None);
        }
        if kind(&parent_id) == Some("CANVAS") {
            return Ok(Some(if child { current } else { parent_id }));
        }
        current = parent_id;
    }
    Ok(if !child && kind(&current) == Some("CANVAS") {
        Some(current)
    } else {
        None
    })
}

fn string_list(value: Option<&Json>, at: &str) -> R<Vec<scene_graph::types::JsString>> {
    let bad = || invalid(format!("{at} must be a list of strings"));
    let Some(Json::Arr(items)) = value else {
        return Err(bad());
    };
    items
        .iter()
        .map(|item| match item {
            Json::Str(units) => Ok(scene_graph::types::JsString(units.clone())),
            _ => Err(bad()),
        })
        .collect()
}

fn target_string(fields: &[(Vec<u16>, Json)], key: &str) -> R<scene_graph::types::JsString> {
    match field(fields, key) {
        Some(Json::Str(units)) => Ok(scene_graph::types::JsString(units.clone())),
        _ => Err(invalid(format!("\"target.{key}\" must be a string"))),
    }
}

/// `exportTarget(op)` of `e9.ts`.
fn export_target(op: Op<'_>) -> R<subgraph::Target> {
    let Some(Json::Obj(target)) = field(op, "target") else {
        return Err(invalid("\"target\" must be an object"));
    };
    let Some(Json::Str(scope)) = field(target, "scope") else {
        return Err(invalid("\"target.scope\" must be a string"));
    };
    Ok(match String::from_utf16_lossy(scope).as_str() {
        "page" => subgraph::Target::Page(target_string(target, "pageId")?),
        "selection" => subgraph::Target::Selection(string_list(
            field(target, "nodeIds"),
            "\"target.nodeIds\"",
        )?),
        "node" => subgraph::Target::Node(target_string(target, "nodeId")?),
        _ => subgraph::Target::Document,
    })
}

fn flag(op: Op<'_>, key: &str) -> bool {
    matches!(field(op, key), Some(Json::Bool(true)))
}

/// `graphDump(graph, run)` of `e9.ts`: an extracted graph as data.
pub(crate) fn graph_dump(script: &mut Script, graph: &mut Graph) -> R<String> {
    let tables = sg_variable_ops::variable_ops(script, graph, "variablesState", &[])
        .unwrap_or_else(|| Err("variablesState".to_owned()))?;
    let nodes: Vec<String> = graph.nodes().map(scene_graph::types::encode_node).collect();
    let index = JsValue::Map(
        graph
            .instance_index()
            .iter()
            .map(|(component, set)| {
                (
                    JsValue::String(component.0.clone()),
                    JsValue::Set(set.iter().map(|i| JsValue::String(i.0.clone())).collect()),
                )
            })
            .collect(),
    );
    let images = JsValue::Map(
        graph
            .images
            .iter()
            .map(|(hash, bytes)| {
                (
                    JsValue::String(hash.0.clone()),
                    JsValue::Bytes(bytes.clone()),
                )
            })
            .collect(),
    );
    let mut state = js_value::JsObject::new();
    state.insert("instanceIndex", index);
    state.insert(
        "connectorIds",
        JsValue::Set(
            graph
                .connector_ids()
                .iter()
                .map(|i| JsValue::String(i.0.clone()))
                .collect(),
        ),
    );
    state.insert("images", images);
    state.insert(
        "figKiwiVersion",
        graph
            .fig_kiwi_version
            .map_or(JsValue::Null, JsValue::Number),
    );
    state.insert(
        "figSchemaDeflated",
        graph
            .fig_schema_deflated
            .clone()
            .map_or(JsValue::Null, JsValue::Bytes),
    );
    state.insert(
        "documentColorSpace",
        JsValue::String(graph.document_color_space.0.clone()),
    );
    state.insert(
        "documentKind",
        JsValue::String(graph.document_kind.0.clone()),
    );
    Ok(format!(
        "{{\"rootId\":{},\"nodes\":[{}],\"tables\":{},\"state\":{}}}",
        enc(&JsValue::String(graph.root_id().0.clone())),
        nodes.join(","),
        tables,
        enc(&JsValue::Object(state))
    ))
}

fn id_value(id: &Option<scene_graph::types::JsString>) -> JsValue {
    id.as_ref()
        .map_or(JsValue::Null, |id| JsValue::String(id.0.clone()))
}

fn ids_value(ids: &[scene_graph::types::JsString]) -> JsValue {
    JsValue::Array(ids.iter().map(|id| JsValue::String(id.0.clone())).collect())
}

/// `ioExtractExportGraph`.
fn io_extract_export_graph(script: &mut Script, g: &Graph, op: Op<'_>) -> R<String> {
    let target = export_target(op)?;
    let mut extracted = subgraph::extract_export_graph(g, &target)?;
    let dump = graph_dump(script, &mut extracted.graph)?;
    Ok(format!(
        "{{\"pageId\":{},\"nodeIds\":{},\"graph\":{}}}",
        enc(&id_value(&extracted.page_id)),
        enc(&ids_value(&extracted.node_ids)),
        dump
    ))
}

/// `ioExtractPageContext`.
fn io_extract_page_context(script: &mut Script, g: &Graph, op: Op<'_>) -> R<String> {
    let pages = match field(op, "pageId") {
        Some(Json::Arr(_)) => string_list(field(op, "pageId"), "\"pageId\"")?,
        _ => vec![text(op, "pageId")?],
    };
    let node_ids = string_list(field(op, "nodeIds"), "\"nodeIds\"")?;
    let options = subgraph::Options {
        component_sets: flag(op, "componentSets"),
        share_tables: flag(op, "shareTables"),
    };
    let mut graph = subgraph::extract_page_context(g, &pages, &node_ids, options)?;
    graph_dump(script, &mut graph)
}

/// The `bundle` and `options` of a token import op, as JavaScript values the planner can trust.
fn token_args(op: Op<'_>, options: bool) -> R<(JsValue, JsValue)> {
    let read = |key: &str, valid: fn(&JsValue) -> bool, what: &str| {
        let value = match field(op, key) {
            Some(json) => js_value::from_json(json)?,
            None => JsValue::Undefined,
        };
        if valid(&value) {
            Ok(value)
        } else {
            Err(invalid(format!("\"{key}\" is not a design token {what}")))
        }
    };
    let bundle = read("bundle", tokens::is_bundle, "bundle")?;
    let options = if options {
        let mut value = read(
            "options",
            tokens::is_import_options,
            "import options object",
        )?;
        if let JsValue::Object(object) = &mut value {
            let options_style = field(op, "options")
                .and_then(|value| value.get("styles"))
                .and_then(|value| match value {
                    Json::Bool(value) => Some(*value),
                    _ => None,
                });
            let styles = matches!(field(op, "styles"), Some(Json::Bool(true)))
                && options_style != Some(false);
            object.insert("styles", JsValue::Bool(styles));
        }
        value
    } else {
        JsValue::Undefined
    };
    Ok((bundle, options))
}

/// `ioDecodeVariableToken`.
fn io_decode_variable_token(op: Op<'_>) -> R<String> {
    let read = |key: &str| match field(op, key) {
        Some(value) => js_value::from_json(value),
        None => Ok(JsValue::Undefined),
    };
    let (token, profile) = (read("token")?, read("profile")?);
    Ok(enc(
        &match design_tokens::decode::decode_variable_token(&token, &profile)? {
            Ok(decoded) => design_tokens::decode::decoded_to_js(&decoded),
            Err(failure) => JsValue::string(failure.as_str()),
        },
    ))
}

/// `ioApplyTokenImport`: plan, then apply the plan to the graph (`styles: false`; a plan never
/// A fresh read the driver settles after its last op, as TS's `deferHtml` does: the read runs
/// once every op is done, so the ids it mints draw after the ids later ops minted.
type DeferredRead = Box<dyn FnOnce(&mut Script) -> R<String>>;

thread_local! {
    static DEFERRED_READS: std::cell::RefCell<Vec<DeferredRead>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

/// Runs `read` later and answers with the quoted placeholder `settle_deferred_reads` replaces.
pub(crate) fn defer_read(op: Op<'_>, read: fn(&mut Script, Op<'_>) -> R<String>) -> String {
    let fields: Vec<(Vec<u16>, Json)> = op.to_vec();
    defer_task(move |script: &mut Script| read(script, &fields))
}

/// Runs `task` later and answers with the quoted placeholder `settle_deferred_reads` replaces.
pub(crate) fn defer_task(task: impl FnOnce(&mut Script) -> R<String> + 'static) -> String {
    DEFERRED_READS.with(|queue| {
        let mut queue = queue.borrow_mut();
        let index = queue.len();
        queue.push(Box::new(task));
        format!("\"@@read-{index}@@\"")
    })
}

/// Starts a script: no read is left from the previous one.
pub fn reset_deferred_reads() {
    DEFERRED_READS.with(|queue| queue.borrow_mut().clear());
}

/// `settleHtml`: every placeholder in `out` replaced by its read's result, failures included.
pub fn settle_deferred_reads(script: &mut Script, out: String) -> String {
    let tasks: Vec<DeferredRead> =
        DEFERRED_READS.with(|queue| std::mem::take(&mut *queue.borrow_mut()));
    let mut result = out;
    for (index, task) in tasks.into_iter().enumerate() {
        let value = match task(script) {
            Ok(value) => value,
            Err(error) => format!("{{\"error\":{}}}", pen::encode(&JsValue::string(&error))),
        };
        result = result.replace(&format!("\"@@read-{index}@@\""), &value);
    }
    result
}

/// carries styles because `planStyles` is not ported, so the style path is unreached).
fn io_apply_token_import(g: &mut Graph, op: Op<'_>) -> R<String> {
    let (bundle, options) = token_args(op, true)?;
    let plan = tokens::plan_token_import(g, &bundle, &options)?;
    let result = tokens::apply_token_import(g, &plan)?;
    Ok(js_value::to_marker_json(&result))
}

/// `ioImportTokensIntoGraph`: plan, apply, and lay out the bound layers whose values changed.
fn io_import_tokens_into_graph(script: &mut Script, g: &mut Graph, op: Op<'_>) -> R<String> {
    let (bundle, options) = token_args(op, true)?;
    let plan = tokens::plan_token_import(g, &bundle, &options)?;
    let (result, changed) = tokens::apply_token_import_changed(g, &plan)?;
    if !changed.is_empty() {
        crate::driver::with_editor(script, |editor| {
            editor.reconcile_variable_layouts(g, &crate::e7::Scope::Variables(changed.clone()))
        })?;
    }
    Ok(js_value::to_marker_json(&result))
}

/// `ioImportDesignSystemFiles`: a project folder imported into the graph.
fn io_import_design_system_files(script: &mut Script, g: &mut Graph, op: Op<'_>) -> R<String> {
    let folder = match field(op, "folder") {
        Some(json) => js_value::from_json(json)?,
        None => JsValue::Undefined,
    };
    if !matches!(folder, JsValue::Object(_)) {
        return Err(invalid("\"folder\" must be an object with files"));
    }
    let files = js_value::ops::get(&folder, "files")?;
    if !matches!(files, JsValue::Array(_)) {
        return Err(invalid("\"folder\" must be an object with files"));
    }
    crate::driver::with_editor_or_transient(script, g, |editor, g| {
        tokens_project::import_design_system_files(editor, g, &folder)
            .map(|result| js_value::to_marker_json(&result))
    })
}

/// `ioDesignSystemStylesheets`: the stylesheets a folder import reads.
fn io_design_system_stylesheets(op: Op<'_>) -> R<String> {
    let folder = match field(op, "folder") {
        Some(json) => js_value::from_json(json)?,
        None => JsValue::Undefined,
    };
    if !matches!(folder, JsValue::Object(_)) {
        return Err(invalid("\"folder\" must be an object with files"));
    }
    let files = js_value::ops::get(&folder, "files")?;
    if !matches!(files, JsValue::Array(_)) {
        return Err(invalid("\"folder\" must be an object with files"));
    }
    Ok(enc(&tokens_project::design_system_stylesheets(&folder)?))
}

/// `ioReadDesignSystemStylesheet`: one stylesheet as a bundle, with its issues.
fn io_read_design_system_stylesheet(g: &Graph, op: Op<'_>) -> R<String> {
    let file = match field(op, "file") {
        Some(json) => js_value::from_json(json)?,
        None => JsValue::Undefined,
    };
    if !matches!(file, JsValue::Object(_)) {
        return Err(invalid("\"file\" must be an object with path and text"));
    }
    let path = js_value::ops::get(&file, "path")?;
    let text = js_value::ops::get(&file, "text")?;
    if !matches!(path, JsValue::String(_)) || !matches!(text, JsValue::String(_)) {
        return Err(invalid("\"file\" must be an object with path and text"));
    }
    let issues = match field(op, "issues") {
        Some(js_json::Json::Arr(items)) => items
            .iter()
            .map(js_value::from_json)
            .collect::<R<Vec<JsValue>>>()?,
        _ => Vec::new(),
    };
    let (bundle, issues) = tokens_project::read_design_system_stylesheet(g, &file, issues)?;
    Ok(enc(&obj_result(bundle, issues)))
}

fn obj_result(bundle: JsValue, issues: Vec<JsValue>) -> JsValue {
    let mut out = js_value::JsObject::new();
    out.insert("bundle", bundle);
    out.insert("issues", JsValue::Array(issues));
    JsValue::Object(out)
}

/// `ioPlanTokenImport` (styles are never planned) and `ioCountTokenImportChanges`.
fn io_token_plan(g: &Graph, op: Op<'_>, count: bool) -> R<String> {
    let (bundle, options) = token_args(op, true)?;
    let plan = tokens::plan_token_import(g, &bundle, &options)?;
    Ok(enc(&if count {
        JsValue::Number(tokens::count_changes(g, &plan)? as f64)
    } else {
        tokens::plan_js(&plan)
    }))
}

/// `ioSetImage`.
fn io_set_image(g: &mut Graph, op: Op<'_>) -> R<String> {
    let Some(Json::Arr(items)) = field(op, "bytes") else {
        return Err(invalid("\"bytes\" must be a list of numbers"));
    };
    let mut bytes = Vec::with_capacity(items.len());
    for item in items {
        let Json::Num(n) = item else {
            return Err(invalid("\"bytes\" must be a list of numbers"));
        };
        // `Uint8Array.from` keeps the low eight bits of the integer part.
        bytes.push((n.trunc().rem_euclid(256.0)) as u8);
    }
    let hash = text(op, "hash")?;
    g.images.insert(hash, bytes);
    Ok(enc(&JsValue::Undefined))
}

/// `ioSetAnnotationCategories`.
fn io_set_annotation_categories(g: &mut Graph, op: Op<'_>) -> R<String> {
    let Some(Json::Arr(items)) = field(op, "categories") else {
        return Err(invalid("\"categories\" must be a list"));
    };
    let mut categories = indexmap::IndexMap::new();
    for item in items {
        let Json::Obj(entries) = item else {
            return Err(invalid("\"categories\" must be a list of categories"));
        };
        let Some(Json::Str(units)) = field(entries, "id") else {
            return Err(invalid("\"categories\" must be a list of categories"));
        };
        categories.insert(
            JsString(units.clone()),
            js_value::from_json(item).map_err(invalid)?,
        );
    }
    g.annotation_categories = categories;
    Ok(enc(&JsValue::Undefined))
}

/// `ioSetDocumentFields`.
fn io_set_document_fields(g: &mut Graph, op: Op<'_>) -> R<String> {
    if let Some(Json::Num(n)) = field(op, "figKiwiVersion") {
        g.fig_kiwi_version = Some(*n);
    }
    if let Some(Json::Arr(items)) = field(op, "figSchemaDeflated") {
        g.fig_schema_deflated = Some(
            items
                .iter()
                .map(|i| match i {
                    Json::Num(n) => n.trunc().rem_euclid(256.0) as u8,
                    _ => 0,
                })
                .collect(),
        );
    }
    if let Some(Json::Str(units)) = field(op, "documentColorSpace") {
        g.document_color_space = scene_graph::types::JsString(units.clone());
    }
    if let Some(Json::Str(units)) = field(op, "documentKind") {
        g.document_kind = scene_graph::types::JsString(units.clone());
    }
    Ok(enc(&JsValue::Undefined))
}

/// `ioReadDocument`: `Registry.readDocument` over what the op's host tables give.
fn io_read_document(script: &mut Script, g: &mut Graph, op: Op<'_>) -> R<String> {
    let name = optional_text(op, "name")?.map(|t| String::from_utf16_lossy(&t.0));
    let mime = optional_text(op, "mime")?.map(|t| String::from_utf16_lossy(&t.0));
    let registry = registry_of(op)?;
    let reader = registry.find_reader(name.as_deref().unwrap_or(""), mime.as_deref());
    let Some(reader) = reader.filter(|r| r.support.read) else {
        return Err(format!(
            "Error: Unsupported document format: {}",
            name.as_deref().unwrap_or("unknown")
        ));
    };
    if reader.id == registry::Id::Fig {
        return fig_open::read_document(script, op);
    }
    if reader.id != registry::Id::Pen {
        return Err(invalid(format!(
            "the driver reads .pen and .fig only, not {}",
            reader.name
        )));
    }
    let host = pen_io::host_input(&Json::Obj(op.to_vec()), name, "\"input\"")?;
    let warnings = pen_io::read_document(g, &host)?;
    let mut o = js_value::JsObject::new();
    o.insert("sourceFormat", JsValue::string("pen"));
    if !warnings.is_empty() {
        o.insert("warnings", JsValue::Array(warnings));
    }
    Ok(enc(&JsValue::Object(o)))
}

/// `ioReadPenFresh`: `penFormat.readDocument` on a new graph whose ids come from the one counter.
fn io_read_pen_fresh(script: &mut Script, op: Op<'_>) -> R<String> {
    let name = optional_text(op, "name")?.map(|t| String::from_utf16_lossy(&t.0));
    let host = pen_io::host_input(&Json::Obj(op.to_vec()), name, "\"input\"")?;
    let mut graph = pen_io::fresh_pen_graph()?;
    let warnings = pen_io::read_document(&mut graph, &host)?;
    let dump = graph_dump(script, &mut graph)?;
    Ok(format!(
        "{{\"warnings\":{},\"graph\":{}}}",
        enc(&JsValue::Array(warnings)),
        dump
    ))
}

/// Whether `prepareSVGImport` (`tools/create/svg.ts`) returns data for this markup: the TS tool
/// calls `prepareSlotInsertion` (a fresh graph read) and creates layers only then.
pub fn svg_import_has_data(source: &str, default_color: Option<&str>) -> R<bool> {
    let options = svg::Options {
        name: None,
        default_color: default_color.map(str::to_owned),
        profile: None,
        x: None,
        y: None,
        keep_empty: false,
    };
    svg::has_import_data(source, &options)
}

/// `svgImport`: `createSVGNodes(graph, parentId, source, options)` on the script's graph.
fn svg_import(g: &mut Graph, op: Op<'_>) -> R<String> {
    let source = String::from_utf16_lossy(&text(op, "source")?.0);
    let option =
        |key: &str| optional_text(op, key).map(|t| t.map(|t| String::from_utf16_lossy(&t.0)));
    let number = |key: &str| match field(op, key) {
        Some(Json::Num(n)) => Some(*n),
        _ => None,
    };
    let options = svg::Options {
        name: option("name")?,
        default_color: option("defaultColor")?,
        profile: option("profile")?,
        x: number("x"),
        y: number("y"),
        keep_empty: flag(op, "keepEmpty"),
    };
    let parent = match optional_text(op, "parentId")? {
        Some(parent) => parent,
        None => g.get_pages(false).first().cloned().unwrap_or_default(),
    };
    let created = svg::create_svg_nodes(g, &parent, &source, &options)?;
    Ok(enc(
        &created.map_or(JsValue::Null, |id| JsValue::String(id.0))
    ))
}

/// `svgToVectorPaths`: `svgToVectorPaths(svgText, bounds, options)` on the markup.
fn svg_to_vector_paths_op(op: Op<'_>) -> R<String> {
    let source = String::from_utf16_lossy(&text(op, "source")?.0);
    let number = |key: &str| match field(op, key) {
        Some(Json::Num(n)) => *n,
        _ => f64::NAN,
    };
    let option =
        |key: &str| optional_text(op, key).map(|t| t.map(|t| String::from_utf16_lossy(&t.0)));
    let value = svg::svg_to_vector_paths_value(
        &source,
        number("width"),
        number("height"),
        option("defaultColor")?.as_deref(),
        flag(op, "preserveAspectRatio"),
        option("profile")?.as_deref(),
    )?;
    Ok(enc(&value))
}

/// `ioWriteDocument` and `ioExportContent`: the registry's dispatch to an adapter.
fn io_write(g: &mut Graph, op: Op<'_>, export: bool) -> R<String> {
    let registry = registry_of(op)?;
    let format = String::from_utf16_lossy(&text(op, "format")?.0);
    let adapter = registry.get_format(&format);
    let (verb, supported) = if export {
        (
            "exportContent",
            adapter.is_some_and(|a| a.has_export_content()),
        )
    } else {
        ("writeDocument", adapter.is_some_and(|a| a.support.write))
    };
    if !supported {
        return Err(format!("Error: Format does not support {verb}: {format}"));
    }
    if export {
        return Err(invalid(format!(
            "the driver exports no format, not {format}"
        )));
    }
    if format == "fig" {
        return fig_write_result(g, op);
    }
    if format == "drawio" {
        return drawio_write::write_result(g);
    }
    if format != "pen" {
        return Err(invalid(format!(
            "the driver writes .pen and .fig only, not {format}"
        )));
    }
    Ok(enc(&pen_io::write_document(g)?))
}

/// `ioWriteDocument` of a `.fig` (`fig-write.ts`): the archive's media type, extension and what it
/// decodes to, or the error text of a write that throws.
fn fig_write_result(g: &Graph, op: Op<'_>) -> R<String> {
    let document_name = optional_text(op, "documentName")?;
    let thumbnail_page_id = optional_text(op, "thumbnailPageId")?;
    let runtime = fig_export_runtime();
    let write = |graph: &Graph| {
        let options = fig_write::Options {
            document_name: document_name.clone(),
            thumbnail_page_id: thumbnail_page_id.clone(),
            headless_thumbnail: None,
            font_digest_map: runtime
                .as_ref()
                .map(|runtime| (runtime.font_digest_map)(graph)),
        };
        fig_write::export_fig_file_with_shaper(
            graph,
            &options,
            runtime.as_ref().map(|runtime| &*runtime.shape_text),
        )
    };
    let written = match optional_text(op, "opened")? {
        Some(name) => {
            fig_open::with_opened(&String::from_utf16_lossy(&name.0), |graph| Ok(write(graph)))
        }
        None => Ok(write(g)),
    }?;
    let result = written.and_then(|(bytes, extension)| {
        let archive = fig_io::parse_buffer_result(&bytes, false, true)?;
        Ok(format!(
            "{{\"mimeType\":\"application/octet-stream\",\"extension\":\"{extension}\",\"archive\":{archive}}}"
        ))
    });
    Ok(result.unwrap_or_else(|error| {
        format!(
            "{{\"error\":{}}}",
            enc(&JsValue::string(&fig_io::script_error(error)))
        )
    }))
}

/// The slice's operations, chained after E1's (`core_editor::driver::editor_ops`).
pub fn ops(script: &mut Script, g: &mut Graph, name: &str, op: Op<'_>) -> Option<R<String>> {
    Some(match name {
        "ioFormats" => registry_of(op).map(|r| {
            enc(&JsValue::Array(
                r.0.iter().map(|a| adapter_data(a)).collect(),
            ))
        }),
        "ioGetFormat" => registry_of(op).and_then(|registry| {
            let id = text(op, "id")?;
            Ok(enc(&registry
                .get_format(&String::from_utf16_lossy(&id.0))
                .map_or(JsValue::Null, adapter_data)))
        }),
        "ioFind" => io_find(op),
        "ioReadDocument" => io_read_document(script, g, op),
        "htmlRead" => html::html_read(script, op),
        "codeRead" => code::code_read(script, op),
        "drawioRead" => drawio::drawio_read(script, op),
        "drawioWrite" => drawio_write::drawio_write(script, g, op),
        "svgImport" => svg_import(g, op),
        "svgToVectorPaths" => svg_to_vector_paths_op(op),
        "ioReadPenFresh" => io_read_pen_fresh(script, op),
        "figOpenDocument" => fig_open::open_document(script, op, fig_session::Populate::All),
        "figPopulatePage" => fig_open::populate_page(script, op),
        "figOpenPatchable" => fig_patch::open_patchable(op),
        "figPatchEdit" => fig_patch::edit_patchable(script, op),
        "figPatchSave" => fig_patch::save_patchable(script, op),
        "figRecordPatch" => fig_patch::record_patch_op(op),
        "ioWriteDocument" => io_write(g, op, false),
        "ioExportContent" => io_write(g, op, true),
        "ioDecodeVariableToken" => io_decode_variable_token(op),
        "ioDefaultTokenImportOptions" => token_args(op, false)
            .and_then(|(bundle, _)| tokens::default_options(g, &bundle))
            .map(|options| enc(&options)),
        "ioPlanTokenImport" => io_token_plan(g, op, false),
        "ioCountTokenImportChanges" => io_token_plan(g, op, true),
        "ioApplyTokenImport" => io_apply_token_import(g, op),
        "ioDesignSystemStylesheets" => io_design_system_stylesheets(op),
        "ioReadDesignSystemStylesheet" => io_read_design_system_stylesheet(g, op),
        "ioImportTokensIntoGraph" => io_import_tokens_into_graph(script, g, op),
        "ioImportDesignSystemFiles" => io_import_design_system_files(script, g, op),
        "ioSetImage" => io_set_image(g, op),
        "ioSetAnnotationCategories" => io_set_annotation_categories(g, op),
        "ioSetDocumentFields" => io_set_document_fields(g, op),
        "ioExtractExportGraph" => io_extract_export_graph(script, g, op),
        "ioExtractPageContext" => io_extract_page_context(script, g, op),
        "ioFindPageId" => find_page(g, op, false)
            .map(|id| enc(&id.map_or(JsValue::Null, |id| JsValue::String(id.0)))),
        "ioFindPageChildId" => find_page(g, op, true)
            .map(|id| enc(&id.map_or(JsValue::Null, |id| JsValue::String(id.0)))),
        "figThumbnailPageId" => pages(op).map(|pages| {
            enc(&fig::thumbnail_page_id(&pages)
                .map_or(JsValue::Undefined, |id| JsValue::String(id.0)))
        }),
        "figCompression" => Ok(enc(&JsValue::string(&fig::compression_of(g)))),
        "figCompressionLevel" => Ok(enc(&JsValue::Number(fig::compression_level(g)))),
        "figApplyDocumentPluginData" => {
            fig::document_plugin_data(g).map(|entries| enc(&JsValue::Array(entries)))
        }
        _ => {
            return html::ops(name, op)
                .or_else(|| fig_document::ops(name, op))
                .or_else(|| fig_io::ops(name, op));
        }
    })
}
