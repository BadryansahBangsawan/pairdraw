//! Slice E10 of the Core engine (`MAP.md` row 2.1): the tool layer (`packages/core/src/tools/`)
//! as the driver `rust/parity/core-engine/e10.ts` drives it. A tool is one op, `toolRun`: its name
//! and JSON arguments in, its JSON result or its error out, on the script's editor and Figma API
//! (`toolsCreate` makes the API, as slice E8's `figmaCreate` does).
//!
//! The slice keeps no state of its own, so `Editor` has no field for it. A tool the table does
//! not hold fails with `InvalidOp: unknown tool "<name>"`.

mod analyze;
mod args;
mod boolean;
mod calc;
mod components;
mod create;
mod css;
mod describe;
mod fill;
pub(crate) mod font_state;
pub(crate) mod font_tools;
pub mod fonts;
pub mod guard;
mod host;
pub mod icons;
mod json;
mod jsx;
mod lint;
mod modify;
mod reactions;
mod read;
mod render;
mod rescale;
pub mod shape;
mod slots;
mod structure;
mod style;
pub mod table;
mod table_c;
mod text;
pub(crate) mod text_edit;
mod token_sync;
mod update;
mod variables;
mod variations;
mod vector;
mod viewport;
mod xpath;

pub use fill::set_image_fill;
pub use font_state::FontData;

/// `fontManager.offersFace(family, weight, italic)` (`text/font/catalog.ts:83`) for the bundled
/// families: a family without known faces offers every face (`hasFamilyFace`, faces.ts:47).
pub fn offers_bundled_face(family: &str, weight: f64, italic: bool) -> bool {
    font_state::FontManager::default()
        .family_faces(family)
        .is_none_or(|faces| {
            faces
                .iter()
                .any(|f| f.weight == weight && f.italic == italic)
        })
}
pub use icons::{
    GlyphCommand, GlyphOutline, RenderArtworkHost, create_artwork, icon,
    set_material_symbols_hooks, svg,
};
pub use render::{render_design_jsx_reply, script_layers};
pub(crate) use xpath::query_ids;

use indexmap::IndexMap;
use js_json::Json;
use js_value::{JsObject, JsValue};
use scene_graph::scene::Graph;
use scene_graph::types::JsString;
use sg_script::encode::UNDEFINED;
use sg_script::read::{field, invalid, text, text_list};
use sg_script::{Op, Script};

use crate::R;
use crate::driver::with_editor;
use crate::e8::value::{V, encode};
pub use crate::error::JsRuntime;
pub use host::Host;
use table::{Tool, tools};
pub use token_sync::set_random_seed;

/// Slice E10's state: the reaction ids `set_reactions` mints, as `generateId()` numbers them
/// from 1 in each script (`packages/scene-graph/src/ids.ts`, pinned by the driver).
#[derive(Debug)]
pub struct State {
    pub reaction_ids: u64,
    /// The `crypto.getRandomValues` calls this script made, as the driver numbers them.
    pub random_ids: u64,
    /// `toolsCreate`'s `fetch`: the host `ImageFetch` answers the driver canned, by URL.
    pub image_fetch: IndexMap<JsString, FetchReply>,
    /// Bundled font faces `(family, load_style)` loaded during this session.
    pub loaded_fonts: Vec<(String, String)>,
    /// The session's font manager (the bundled faces, their variations and glyph advances).
    pub font_manager: Fonts,
}

/// The loaded faces an editor measures text with: the font manager its own state owns.
pub(crate) type Fonts = std::rc::Rc<std::cell::RefCell<font_state::FontManager>>;

#[derive(Default)]
struct SharedFonts {
    manager: font_state::SharedFontData,
    loaded: Vec<(String, String)>,
}

static SHARED_FONTS: std::sync::LazyLock<std::sync::Mutex<SharedFonts>> =
    std::sync::LazyLock::new(|| std::sync::Mutex::new(SharedFonts::default()));
static SHARE_FONTS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Registers the process's one estimate-face source, each binary at start: the faces the
/// process font host has loaded when an estimate reads them, as TS's module `fontManager` does.
pub fn set_process_face_source(
    source: impl Fn(&str, &str) -> Option<FontData> + Send + Sync + 'static,
) {
    font_state::set_process_face_source(source);
}

/// Clears the estimate's parsed face cache, for `reset_process_fonts` (a fresh process).
pub fn reset_parsed_font_cache() {
    font_state::reset_parsed_font_cache();
}

/// Whether the parity driver's scripts share one font manager, as the TS module's `fontManager`
/// is shared across `runEditorE10Script` calls in one process.
pub fn share_font_state() {
    SHARE_FONTS.store(true, std::sync::atomic::Ordering::SeqCst);
    set_process_face_source(|family, style| {
        let state = SHARED_FONTS
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        state.manager.loaded_data(family, style)
    });
}

/// Writes the editor's loaded faces back into the shared font manager, merging them so one
/// editor never drops faces another loaded.
fn sync_shared_fonts(script: &mut Script) {
    if !SHARE_FONTS.load(std::sync::atomic::Ordering::SeqCst) {
        return;
    }
    let state = with_editor(script, |e| {
        Ok((
            e.e10.font_manager.borrow().clone(),
            e.e10.loaded_fonts.clone(),
        ))
    });
    if let Ok((manager, loaded)) = state {
        let snapshot = manager.shared_snapshot();
        let mut shared = SHARED_FONTS
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        shared.manager = merge_shared(&shared.manager, &snapshot);
        for pair in loaded {
            if !shared.loaded.contains(&pair) {
                shared.loaded.push(pair);
            }
        }
    }
}

/// `measureTextWithFont` as `estimateTextSize` calls it: the faces the process face source has
/// loaded now (TS's one module `fontManager`), the only source an estimate consults.
pub(crate) fn estimate_measured(
    node: &scene_graph::types::SceneNode,
    max_width: Option<f64>,
) -> Option<(f64, f64)> {
    let source = font_state::process_face_source()?;
    font_state::estimate_text_size_with(node, max_width, source)
}

impl Default for State {
    fn default() -> Self {
        let shared = SHARE_FONTS.load(std::sync::atomic::Ordering::SeqCst);
        let (manager, loaded) = if shared {
            let state = SHARED_FONTS
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            (
                font_state::FontManager::from_shared(&state.manager),
                state.loaded.clone(),
            )
        } else {
            (font_state::FontManager::default(), Vec::new())
        };
        let font_manager: Fonts = std::rc::Rc::new(std::cell::RefCell::new(manager));
        State {
            reaction_ids: 0,
            random_ids: 0,
            image_fetch: IndexMap::new(),
            loaded_fonts: loaded,
            font_manager,
        }
    }
}

/// Merges two shared font snapshots, keeping the left one's face order and filling missing
/// sources/hosted families from the right.
fn merge_shared(
    left: &font_state::SharedFontData,
    right: &font_state::SharedFontData,
) -> font_state::SharedFontData {
    let mut merged = font_state::FontManager::from_shared(left);
    merged.apply_shared(right);
    merged.shared_snapshot()
}

/// One canned answer of `toolsCreate`'s `fetch` (`figma-api/images.ts` `ImageFetch`).
#[derive(Clone, Debug, Default)]
pub struct FetchReply {
    pub status: Option<f64>,
    pub bytes: Vec<u8>,
    pub content_length: Option<f64>,
    pub error: Option<String>,
}

/// `toolsCreate`'s `fetch` table: `{ "<url>": { status?, bytes?, contentLength?, error? } }`.
fn parse_fetch(value: Option<&Json>) -> R<IndexMap<JsString, FetchReply>> {
    let mut table = IndexMap::new();
    let value = match value {
        None => return Ok(table),
        Some(Json::Obj(entries)) => entries,
        Some(_) => return Err(invalid("\"fetch\" must be an object")),
    };
    for (url_key, reply) in value {
        let url = String::from_utf16_lossy(url_key);
        let Json::Obj(fields) = reply else {
            return Err(invalid(format!("\"fetch.{url}\" must be an object")));
        };
        let mut fetched = FetchReply::default();
        for (key, value) in fields {
            let key = String::from_utf16_lossy(key);
            match (key.as_str(), value) {
                ("status", Json::Num(n)) => fetched.status = Some(*n),
                ("status", _) => {
                    return Err(invalid(format!("\"fetch.{url}.status\" must be a number")));
                }
                ("bytes", Json::Arr(items)) => {
                    for item in items {
                        let Json::Num(n) = item else {
                            return Err(invalid(format!(
                                "\"fetch.{url}.bytes\" must be a list of bytes"
                            )));
                        };
                        if *n < 0.0 || *n > 255.0 || n.fract() != 0.0 {
                            return Err(invalid(format!(
                                "\"fetch.{url}.bytes\" must be a list of bytes"
                            )));
                        }
                        fetched.bytes.push(*n as u8);
                    }
                }
                ("bytes", _) => {
                    return Err(invalid(format!(
                        "\"fetch.{url}.bytes\" must be a list of bytes"
                    )));
                }
                ("contentLength", Json::Num(n)) => fetched.content_length = Some(*n),
                ("contentLength", _) => {
                    return Err(invalid(format!(
                        "\"fetch.{url}.contentLength\" must be a number"
                    )));
                }
                ("error", Json::Str(text)) => fetched.error = Some(String::from_utf16_lossy(text)),
                ("error", _) => {
                    return Err(invalid(format!("\"fetch.{url}.error\" must be a string")));
                }
                _ => {}
            }
        }
        table.insert(JsString(url_key.clone()), fetched);
    }
    Ok(table)
}

thread_local! {
    /// The JS runtime whose built-in message the surface reports: the CLI runs on Bun, the MCP
    /// recorder and parity drivers on Node.
    static JS_RUNTIME: std::cell::Cell<JsRuntime> = const { std::cell::Cell::new(JsRuntime::Node) };
}

/// Sets the JS runtime the current surface reports built-in messages for.
pub fn set_js_runtime(runtime: JsRuntime) {
    JS_RUNTIME.with(|slot| slot.set(runtime));
}

/// The JS runtime the current surface reports built-in messages for.
pub fn js_runtime() -> JsRuntime {
    JS_RUNTIME.with(std::cell::Cell::get)
}

/// The instant `new Date()` reads for the next scripts, so a parity run with the driver's fixed
/// clock records the same sync times.
pub fn set_now(millis: Option<i64>) {
    crate::e9::fig_write::set_pinned_now(millis);
    xpath::set_now(millis);
}

/// Collects `fn:trace` output for the next script, as the driver's `console.log` capture does.
pub fn start_trace() {
    xpath::start_trace();
}

/// The `fn:trace` output the script printed, when it was collecting.
pub fn take_trace() -> Option<String> {
    xpath::take_trace()
}

/// The CLI's `toolRun`: the tool runs as the driver runs it, but a thrown error is reported as
/// TS's `error.message`, as the CLI and MCP see it.
pub fn ops_cli(script: &mut Script, g: &mut Graph, name: &str, op: Op<'_>) -> Option<R<String>> {
    (name == "toolRunCli")
        .then(|| run(script, g, op).map_err(|error| crate::error::message_text(&error).to_owned()))
}

/// The E10 driver operations (`rust/parity/core-engine/e10.ts`).
pub fn ops(script: &mut Script, g: &mut Graph, name: &str, op: Op<'_>) -> Option<R<String>> {
    match name {
        // `run = editorOf(graph)` comes before the slice's own work in the driver, so a script
        // without an editor answers "no editor" before the fetch table is read.
        "toolsCreate" => Some((|| {
            with_editor(script, |e| {
                e.e10.image_fetch = parse_fetch(field(op, "fetch"))?;
                Ok(())
            })?;
            crate::e8::ops(script, g, "figmaCreate", op)
                .unwrap_or_else(|| Err(invalid("figmaCreate")))
        })()),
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
        "designMemorySet" => Some(with_editor(script, |e| {
            let memory = field(op, "memory").map(plain);
            e.set_design_memory(g, memory, None)?;
            Ok(UNDEFINED.to_owned())
        })),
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

/// `toolRun` of a tool in the registry.
fn run(script: &mut Script, g: &mut Graph, op: Op<'_>) -> R<String> {
    let has_api = with_editor(script, |e| Ok(e.e8.api.is_some())).unwrap_or(false);
    if !has_api {
        return Err(invalid("no figma api"));
    }
    let name = String::from_utf16_lossy(&text(op, "name")?.0);
    run_tool(script, g, op, &find(&name)?)
}

/// `toolRun`: `tool.loadFonts`, then `tool.execute` (`defineTool`), for a tool the caller defines
/// when it needs more than this crate has, such as the renderer.
pub fn run_tool(script: &mut Script, g: &mut Graph, op: Op<'_>, tool: &table::Tool) -> R<String> {
    let args = field(op, "args").map_or_else(|| JsValue::Object(JsObject::new()), plain);
    let parsed = shape::parse_tool_args(tool.name, &tool.input, args)?;
    let fonts = with_editor(script, |e| {
        let loaded = e.e10.loaded_fonts.clone();
        e.e10.font_manager.borrow_mut().sync_loaded(&loaded);
        Ok(e.e10.font_manager.clone())
    })?;
    let mut execute = || -> R<V> {
        let loaded_fonts = font_tools::load_tool_fonts(script, g, tool.name, &parsed);
        let loaded = with_editor(script, |e| Ok(e.e10.loaded_fonts.clone()));
        if let Ok(loaded) = loaded {
            fonts.borrow_mut().sync_loaded(&loaded);
        }
        sync_shared_fonts(script);
        loaded_fonts?;
        let body = |script: &mut Script, g: &mut Graph| -> R<V> {
            match field(op, "designMemory") {
                Some(Json::Str(units)) if String::from_utf16_lossy(units) == "warn" => {
                    guard::run(script, g, tool, &parsed, guard::Mode::Warn)
                }
                Some(_) => guard::run(script, g, tool, &parsed, guard::Mode::Refuse),
                None => (tool.run)(&mut Host { script, g }, &parsed),
            }
        };
        // `measureTextWithFont` lives inside `estimateTextSize`; no global measurer is installed,
        // so layout takes `configureTextLeafWithoutMeasurer` as TS does, and a host measurer
        // keeps the precedence TS gives it.
        body(script, g)
    };
    let result = execute();
    sync_shared_fonts(script);
    let result = result?;
    // The driver awaits `toolRun`: the microtask after the tool hands over its scheduled instance
    // sync and connector routes before the next operation; layout waits for the next read, as TS's
    // pending layout does.
    with_editor(script, |e| e.flush_routing(g))?;
    // `encodeResult` throws on a function in the result (`Cannot encode a function`), which the
    // driver reports as the call's error; `figma.viewport` carries `scrollAndZoomIntoView`.
    if contains_func(&result) {
        return Err("TypeError: Cannot encode a function".to_owned());
    }
    let ordered = matches!(field(op, "ordered"), Some(Json::Bool(true)));
    if ordered {
        return crate::e8::value::encode_ordered(&result);
    }
    Ok(match result {
        V::Undef => UNDEFINED.to_owned(),
        other => encode(&other),
    })
}

/// Whether the value holds a function anywhere (`typeof value === 'function'`).
fn contains_func(value: &V) -> bool {
    match value {
        V::Func => true,
        V::Arr(items) => items.iter().any(contains_func),
        V::Obj(fields) => {
            // A proxy's method, as slice E8's `figmaGet` encodes it before the host reads it back.
            (fields.len() == 1
                && fields[0].0.iter().copied().eq("$function".encode_utf16())
                && matches!(fields[0].1, V::Bool(true)))
                || fields.iter().any(|(_, item)| contains_func(item))
        }
        _ => false,
    }
}

/// Whether `name` is a ported tool in the E10 registry.
pub fn has_tool(name: &str) -> bool {
    find(name).is_ok()
}

/// Converts a `js_json::Json` value into a plain `JsValue` (no markers).
pub fn json_to_js(json: &Json) -> JsValue {
    plain(json)
}

/// Runs a ported E10 tool with its edit judged against the document's design memory, as an app's
/// tool call is: a refused edit is put back before the call answers.
pub fn execute_tool_guarded(
    script: &mut Script,
    g: &mut Graph,
    name: &str,
    parsed_args: &JsValue,
    mode: guard::Mode,
) -> R<V> {
    let has_api = with_editor(script, |e| Ok(e.e8.api.is_some())).unwrap_or(false);
    if !has_api {
        return Err(invalid("no figma api"));
    }
    with_editor(script, |e| {
        let loaded = e.e10.loaded_fonts.clone();
        e.e10.font_manager.borrow_mut().sync_loaded(&loaded);
        Ok(())
    })?;
    let tool = find(name)?;
    // `defineTool`'s `loadFonts` step runs before every tool, guarded or not.
    font_tools::load_tool_fonts(script, g, name, parsed_args)?;
    guard::run(script, g, &tool, parsed_args, mode)
}

/// Runs a ported E10 tool with already-validated `JsValue` arguments, returning its `V` result.
pub fn execute_tool_raw(
    script: &mut Script,
    g: &mut Graph,
    name: &str,
    parsed_args: &JsValue,
) -> R<V> {
    let has_api = with_editor(script, |e| Ok(e.e8.api.is_some())).unwrap_or(false);
    if !has_api {
        return Err(invalid("no figma api"));
    }
    with_editor(script, |e| {
        let loaded = e.e10.loaded_fonts.clone();
        e.e10.font_manager.borrow_mut().sync_loaded(&loaded);
        Ok(())
    })?;
    let tool = find(name)?;
    font_tools::load_tool_fonts(script, g, name, parsed_args)?;
    (tool.run)(&mut Host { script, g }, parsed_args)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn raw_tool_ops(
        script: &mut Script,
        g: &mut Graph,
        name: &str,
        op: Op<'_>,
    ) -> Option<R<String>> {
        if name == "orphan" {
            let parent = text(op, "parent").unwrap_or_default();
            let child = text(op, "child").unwrap_or_default();
            if let Some(node) = g.node_mut(&parent) {
                let kept: Vec<JsString> = node
                    .child_ids
                    .value()
                    .map(|ids| ids.iter().filter(|id| **id != child).cloned().collect())
                    .unwrap_or_default();
                node.child_ids = scene_graph::types::Field::Value(kept);
            }
            return Some(Ok(UNDEFINED.to_owned()));
        }
        if name != "rawTool" {
            return super::ops(script, g, name, op);
        }
        Some((|| {
            let tool_name = String::from_utf16_lossy(&text(op, "name")?.0);
            let args = field(op, "args")
                .map(plain)
                .unwrap_or_else(|| JsValue::Object(JsObject::new()));
            let tool = find(&tool_name)?;
            let result = (tool.run)(&mut Host { script, g }, &args)?;
            Ok(encode(&result))
        })())
    }

    fn chained(script: &mut Script, g: &mut Graph, name: &str, op: Op<'_>) -> Option<R<String>> {
        crate::driver::editor_ops(script, g, name, op, Some(raw_tool_ops))
    }

    /// TS checks every font a text edit draws in before laying it out again; the driver's
    /// `toolRun` calls `loadFonts`, so these refusal branches are reached only by a direct tool
    /// call (the MCP/CLI path before fonts load).
    #[test]
    fn unloaded_fonts_refuse_text_edits_with_the_ts_messages() {
        let script = r#"[{"op":"editorCreate"},{"op":"toolsCreate"},{"op":"createNode","type":"TEXT","parent":"0:2","overrides":{"name":"T","text":"Hi","width":80,"height":20}},{"op":"createNode","type":"FRAME","parent":"0:2","overrides":{"name":"F","width":40,"height":40}},{"op":"rawTool","name":"set_text","args":{"id":"0:4","text":"x"}},{"op":"rawTool","name":"set_text_resize","args":{"id":"0:4","mode":"HEIGHT"}},{"op":"rawTool","name":"set_font","args":{"id":"0:3","size":20}},{"op":"rawTool","name":"set_font_range","args":{"id":"0:3","start":0,"end":2,"size":12}},{"op":"rawTool","name":"set_font_range","args":{"id":"0:3","start":0,"end":2,"family":"Inter","style":"Bold"}},{"op":"rawTool","name":"set_text_range_style","args":{"id":"0:3","start":0,"end":2,"line_height":12}},{"op":"rawTool","name":"set_text_range_style","args":{"id":"0:3","start":0,"end":2,"letter_spacing":1}},{"op":"rawTool","name":"set_text_range_style","args":{"id":"0:3","start":0,"end":2,"text_case":"UPPER"}},{"op":"rawTool","name":"set_text_range_style","args":{"id":"0:3","start":0,"end":2,"text_decoration":"UNDERLINE"}},{"op":"rawTool","name":"set_text_properties","args":{"id":"0:3","align_horizontal":"CENTER"}},{"op":"rawTool","name":"set_text_properties","args":{"id":"0:3","align_vertical":"BOTTOM"}},{"op":"rawTool","name":"set_text_properties","args":{"id":"0:3","auto_resize":"HEIGHT"}},{"op":"rawTool","name":"set_text_properties","args":{"id":"0:3","text_decoration":"UNDERLINE"}}]"#;
        let out = sg_script::run_graph_script_with(script, chained).unwrap_or_default();
        for method in [
            "set_characters",
            "set_textAutoResize",
            "set_fontSize",
            "setRangeFontSize",
            "setRangeLineHeight",
            "setRangeLetterSpacing",
            "setRangeTextCase",
            "setRangeTextDecoration",
            "set_textAlignHorizontal",
            "set_textAlignVertical",
            "set_textDecoration",
        ] {
            assert!(
                out.contains(&format!(
                    "in {method}: Cannot write to node with unloaded font \\\"Inter Regular\\\""
                )),
                "missing {method}: {out}"
            );
        }
        assert!(
            out.contains(
                "in setRangeFontName: Cannot use unloaded font \\\"Inter Bold\\\". Please call figma.loadFontAsync({ family: \\\"Inter\\\", style: \\\"Bold\\\" }) and await the returned promise first."
            ),
            "{out}"
        );
        assert!(
            out.contains(
                "Please call figma.loadFontAsync({ family: \\\"Inter\\\", style: \\\"Regular\\\" }) and await the returned promise first."
            ),
            "{out}"
        );
    }

    #[test]
    fn replace_id_absent_from_parent_children_fails_insertion_index() {
        let script = r#"[{"op":"editorCreate"},{"op":"toolsCreate"},{"op":"createNode","type":"FRAME","parent":"0:2","overrides":{"name":"Box","width":100,"height":100}},{"op":"createNode","type":"RECTANGLE","parent":"0:3","overrides":{"name":"Old","width":20,"height":20}},{"op":"orphan","parent":"0:3","child":"0:4"},{"op":"toolRun","name":"render","args":{"replace_id":"0:4","jsx":"<Frame/>"}}]"#;
        let out = sg_script::run_graph_script_with(script, chained).unwrap_or_default();
        assert!(
            out.contains("Render insertion index must be a non-negative integer"),
            "{out}"
        );
    }

    #[test]
    fn estimate_fonts_come_from_the_process_face_source() {
        use std::rc::Rc;
        super::SHARE_FONTS.store(false, std::sync::atomic::Ordering::SeqCst);
        font_state::test_source::load_bundled("Inter", "Regular");
        let counter = Rc::new(std::cell::RefCell::new(0_u64));
        let ids: scene_graph::scene::IdGen = Rc::new(std::cell::RefCell::new(move |_: &Graph| {
            let mut next = counter.borrow_mut();
            *next += 1;
            format!("0:{next}")
        }));
        let mut g = Graph::new(ids).expect("graph");
        let page = g.get_pages(false).into_iter().next().expect("page");
        let props = scene_graph::types::decode_node_patch(
            r#"{"text":"","width":100,"height":100,"fontFamily":"Inter","fontSize":0}"#,
        )
        .expect("props");
        let id = g.create_node("TEXT", &page, &props).expect("text");
        let next = g
            .node(&page)
            .and_then(|node| node.child_ids.value().map(|ids| ids.len() as f64))
            .unwrap_or(0.0);
        g.insert_child_at(&id, &page, next).expect("insert");
        let mut editor = crate::Editor::new(&g).expect("editor");
        editor
            .update_node(
                &mut g,
                &id,
                &scene_graph::types::NodePatch(vec![scene_graph::types::NodeField::Fontsize(
                    scene_graph::types::Slot::Value(0.0),
                )]),
            )
            .expect("update");
        let height = g
            .node(&id)
            .and_then(|node| node.derived_text_height.value().copied().flatten());
        assert_eq!(height, Some(17.0));
    }

    #[test]
    fn lint_fix_applies_only_allowed_fixes_and_lays_out_changed_layers() {
        let script = r#"[{"op":"editorCreate"},{"op":"toolsCreate"},
{"op":"createNode","type":"FRAME","parent":"0:2","overrides":{"name":"Row","width":100,"height":20,"layoutMode":"HORIZONTAL"}},
{"op":"createNode","type":"RECTANGLE","parent":"0:3","overrides":{"name":"Hidden","width":10,"height":10,"visible":false}},
{"op":"createNode","type":"RECTANGLE","parent":"0:3","overrides":{"name":"Shown","width":10,"height":10,"x":50,"y":0}},
{"op":"createNode","type":"COMPONENT","parent":"0:2","overrides":{"name":"Comp","width":50,"height":50}},
{"op":"createNode","type":"RECTANGLE","parent":"0:6","overrides":{"name":"HiddenInComp","width":5,"height":5,"visible":false}},
{"op":"createNode","type":"RECTANGLE","parent":"0:2","overrides":{"name":"HiddenLocked","width":5,"height":5,"visible":false,"locked":true}},
{"op":"toolRun","name":"lint_fix","args":{"suggestions":true}},
{"op":"editorGetNode","id":"0:3"},
{"op":"editorGetNode","id":"0:4"},
{"op":"editorGetNode","id":"0:5"},
{"op":"editorGetNode","id":"0:7"},
{"op":"editorGetNode","id":"0:8"}]"#;
        let out = sg_script::run_graph_script_with(script, chained).unwrap_or_default();
        assert!(out.contains(r#""applied":1"#), "{out}");
        // The unlocked hidden layer is deleted; the locked and in-component ones stay.
        assert!(out.contains(r#""childIds":["0:5"]"#), "{out}");
        assert!(out.contains(r#""name":"HiddenInComp""#), "{out}");
        assert!(out.contains(r#""name":"HiddenLocked""#), "{out}");
        // `layout_after_direct_edits` lays the auto layout frame out again: the shown child
        // starts at 0 instead of the stale x it was authored at.
        let shown = out
            .split(r#""id":"0:5","independentCorners""#)
            .nth(1)
            .unwrap_or(out.as_str());
        assert!(shown.contains(r#""x":0"#), "{out}");
    }

    #[test]
    fn lint_fix_bind_variable_in_a_component_syncs_its_instance() {
        let script = r#"[{"op":"editorCreate"},{"op":"toolsCreate"},
{"op":"createCollection","name":"C"},
{"op":"createVariable","name":"radius","type":"FLOAT","collectionId":"0:3","value":8},
{"op":"createNode","type":"COMPONENT","parent":"0:2","overrides":{"name":"Comp","width":100,"height":100}},
{"op":"createNode","type":"RECTANGLE","parent":"0:6","overrides":{"name":"Part","width":20,"height":20,"cornerRadius":8}},
{"op":"createInstance","componentId":"0:6","parent":"0:2","overrides":{}},
{"op":"rawTool","name":"lint_fix","args":{"suggestions":true}},
{"op":"editorGetNode","id":"0:7"},
{"op":"editorGetNode","id":"0:9"}]"#;
        let out = sg_script::run_graph_script_with(script, chained).unwrap_or_default();
        assert!(out.contains(r#""applied":1"#), "{out}");
        let results = out.split("\"events\"").next().unwrap_or(&out);
        assert_eq!(
            results
                .matches(r#""boundVariables":{"cornerRadius":"0:5"}"#)
                .count(),
            2,
            "binding a variable in a component syncs both the component child and its instance child: {out}"
        );
    }

    #[test]
    fn refused_edit_reverts_without_relaying_out_the_page() {
        let script = r#"[{"op":"editorCreate"},{"op":"toolsCreate"},
{"op":"createNode","type":"FRAME","parent":"0:2","overrides":{"name":"Row","width":100,"height":40,"layoutMode":"HORIZONTAL"}},
{"op":"createNode","type":"TEXT","parent":"0:3","overrides":{"name":"T","text":"Hi","fontFamily":"Inter","fontSize":12,"width":40,"height":20,"x":50,"y":0}},
{"op":"designMemorySet","memory":{"version":1,"colors":{"fromSystem":false,"values":[],"enforce":"refuse"},"fonts":{"fromSystem":false,"values":[],"enforce":"refuse"},"fontSizes":{"fromSystem":false,"values":[12],"enforce":"refuse"},"spacing":{"fromSystem":false,"values":[],"enforce":"refuse"},"radius":{"fromSystem":false,"values":[],"enforce":"refuse"},"decisions":[],"examples":[]}},
{"op":"toolRun","name":"update_node","args":{"id":"0:4","font_size":13},"designMemory":"refuse"},
{"op":"editorGetNode","id":"0:4"}]"#;
        let out = sg_script::run_graph_script_with(script, chained).unwrap_or_default();
        assert!(out.contains("Refused by the document"), "{out}");
        assert!(
            out.contains(r#""x":50"#),
            "the revert puts the layer back without laying the page out: {out}"
        );
    }
}
