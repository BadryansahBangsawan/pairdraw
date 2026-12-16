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
mod font_state;
mod font_tools;
pub mod fonts;
pub mod guard;
mod host;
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
mod text_edit;
mod token_sync;
mod update;
mod variables;
mod variations;
mod vector;
mod viewport;
mod xpath;

pub use fill::set_image_fill;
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
    pub font_manager: std::rc::Rc<std::cell::RefCell<font_state::FontManager>>,
}

#[derive(Default)]
struct SharedFonts {
    manager: font_state::FontManager,
    loaded: Vec<(String, String)>,
}

static SHARED_FONTS: std::sync::LazyLock<std::sync::Mutex<SharedFonts>> =
    std::sync::LazyLock::new(|| std::sync::Mutex::new(SharedFonts::default()));
static SHARE_FONTS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn shared_fonts() -> &'static std::sync::Mutex<SharedFonts> {
    &SHARED_FONTS
}

/// Whether the parity driver's scripts share one font manager, as the TS module's `fontManager`
/// is shared across `runEditorE10Script` calls in one process.
pub fn share_font_state() {
    SHARE_FONTS.store(true, std::sync::atomic::Ordering::SeqCst);
}

/// Writes the editor's loaded faces back into the shared font manager.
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
    if let Ok((manager, loaded)) = state
        && let Ok(mut shared) = shared_fonts().lock()
    {
        shared.manager = manager;
        shared.loaded = loaded;
    }
}

impl Default for State {
    fn default() -> Self {
        let shared = SHARE_FONTS.load(std::sync::atomic::Ordering::SeqCst);
        let (manager, loaded) = if shared {
            match shared_fonts().lock() {
                Ok(state) => (state.manager.clone(), state.loaded.clone()),
                Err(poisoned) => {
                    let state = poisoned.into_inner();
                    (state.manager.clone(), state.loaded.clone())
                }
            }
        } else {
            (font_state::FontManager::default(), Vec::new())
        };
        State {
            reaction_ids: 0,
            random_ids: 0,
            image_fetch: IndexMap::new(),
            loaded_fonts: loaded,
            font_manager: std::rc::Rc::new(std::cell::RefCell::new(manager)),
        }
    }
}

/// The layout text measurer the E10 driver runs under: `estimateTextSize`'s
/// `measureTextWithFont` over the session's loaded fonts, else the glyph-width estimate.
struct E10Measurer {
    fonts: std::rc::Rc<std::cell::RefCell<font_state::FontManager>>,
}

impl core_text::measure::TextMeasurer for E10Measurer {
    fn measure(
        &self,
        node: &scene_graph::types::SceneNode,
        max_width: Option<f64>,
    ) -> Option<core_text::measure::TextSize> {
        if crate::kind(node) == "TEXT" {
            let raw_size = node.font_size.value().copied().unwrap_or(0.0);
            let font_size = if raw_size == 0.0 || raw_size.is_nan() {
                14.0
            } else {
                raw_size
            };
            let (family, style) = font_state::text_font_face(node, &Default::default());
            let own_line_h = match node.line_height.value() {
                Some(Some(length)) if length.unit.as_str() == "PIXELS" => length.value,
                Some(Some(length)) => {
                    let value = length.value / 100.0 * font_size;
                    let floor = value.floor();
                    if value - floor >= 0.5 {
                        floor + 1.0
                    } else {
                        floor
                    }
                }
                _ => 0.0,
            };
            let explicit = (own_line_h > 0.0).then_some(own_line_h);
            let text = node
                .text
                .value()
                .map_or_else(String::new, |t| String::from_utf16_lossy(&t.0));
            if let Some((width, height)) = self
                .fonts
                .borrow()
                .measure_text_with_font(&text, font_size, &family, &style, max_width, explicit)
            {
                return Some(core_text::measure::TextSize { width, height });
            }
        }
        let (width, height) = crate::e6::text_size(node, max_width);
        Some(core_text::measure::TextSize { width, height })
    }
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
                    guard::run(script, g, &tool, &parsed, guard::Mode::Warn)
                }
                Some(_) => guard::run(script, g, &tool, &parsed, guard::Mode::Refuse),
                None => (tool.run)(&mut Host { script, g }, &parsed),
            }
        };
        let empty = fonts.borrow().is_empty();
        if empty || core_text::measure::current().is_some() {
            // A host's measurer (the font host's Skia paragraphs) takes precedence, as it does
            // over `measureTextWithFont` in the TS layout.
            body(script, g)
        } else {
            let measurer = std::rc::Rc::new(E10Measurer {
                fonts: fonts.clone(),
            });
            core_text::measure::with(measurer, || body(script, g))
        }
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
    (tool.run)(&mut Host { script, g }, parsed_args)
}
