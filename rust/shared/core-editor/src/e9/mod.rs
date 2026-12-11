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
mod fig_write;
mod html;
mod layout;
mod pen_io;
mod registry;
pub(crate) mod subgraph;
mod svg;
mod tokens;

pub(crate) use layout::{layout_authored_nodes, size_auto_resizing_text};
pub use pen_io::{OpenImport, fresh_pen_graph, read_pen_document};

/// Forgets the files `figFile` stored and the documents opened: each script starts with none.
pub fn reset_files() {
    fig_io::reset_files();
    fig_open::reset_opened();
    fig_patch::reset_patchable();
}

use js_json::Json;
use js_value::JsValue;
use scene_graph::scene::Graph;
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
        read(
            "options",
            tokens::is_import_options,
            "import options object",
        )?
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
    let options = fig_write::Options {
        document_name: optional_text(op, "documentName")?,
        thumbnail_page_id: optional_text(op, "thumbnailPageId")?,
    };
    let write = |graph: &Graph| fig_write::export_fig_file(graph, &options);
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
        "drawioRead" => drawio::drawio_read(script, op),
        "drawioWrite" => drawio_write::drawio_write(script, g, op),
        "svgImport" => svg_import(g, op),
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
        "ioSetImage" => io_set_image(g, op),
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
