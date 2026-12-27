//! Slice E11 of the Core engine (`MAP.md` row 2.1), as the driver
//! `rust/parity/core-engine/e11.ts` drives it: the RPC commands (`rpc/`), the resource cache
//! (`cache/resource.ts`), and the assembled editor, where one script runs the operations of every
//! slice on one editor ([`ops`] chains them in slice order after E1's, as `createEditor` wires
//! every domain into one `EditorContext`).
//!
//! The slice keeps no editor state of its own; the script's cache lives in a thread-local that
//! the driver resets before each script.

pub mod cache;
pub mod profiler;
pub mod rpc;

use std::cell::RefCell;
use std::rc::Rc;

use js_json::Json;
use scene_graph::scene::Graph;
use scene_graph::types::encode_node;
use sg_script::encode::{UNDEFINED, enc_num, enc_units};
use sg_script::read::{field, invalid, num, optional_bool, optional_num, optional_text, text};
use sg_script::{Op, Script};
use sha2::{Digest, Sha256};

use crate::R;
use crate::driver::{SliceOps, editor_ops};
use crate::e8::value::encode;
use cache::{Options, Reason, ResourceCache, Weigh};

/// The slices' own operations, in the order the assembled driver tries them.
const SLICES: [SliceOps; 8] = [
    crate::layout::ops,
    crate::e3::ops,
    crate::e4::e4_ops,
    crate::e5::e5_ops,
    crate::e6::ops,
    crate::e7::ops,
    crate::e8::ops,
    crate::e9::ops,
];

/// The E10 tool operations, run before the slices as `e11.ts` runs its copies of them.
const TOOL_OPS: [&str; 5] = [
    "toolsCreate",
    "toolRun",
    "toolTable",
    "toolSchema",
    "toolEvents",
];

/// Every operation of the assembled editor: E11's own, E10's tools, then E2-E9's.
pub fn ops(script: &mut Script, g: &mut Graph, name: &str, op: Op<'_>) -> Option<R<String>> {
    match name {
        "e11State" => return Some(state(script, g, op)),
        "phaseTimer" => return Some(phase_timer(op)),
        "captureReset" => return Some(capture_reset(op)),
        "captureBegin" => return Some(capture_begin(op)),
        "captureEnd" => return Some(capture_end(op)),
        "captureState" => return Some(capture_state()),
        "frameCapture" => return Some(frame_capture(op)),
        "readerSession" => return Some(reader_session(op)),
        "rpc" => {
            let result = rpc_op(g, op);
            // Only the async commands await; the driver takes a plain value as it is.
            if rpc_awaits(op) {
                drain_microtasks(script, g);
            }
            return Some(result);
        }
        "toolRun" => {
            drain_microtasks(script, g);
            let result = crate::e10::ops(script, g, name, op);
            drain_microtasks(script, g);
            return result;
        }
        _ => {}
    }
    if let Some(result) = cache_ops(script, name, op) {
        return Some(result);
    }
    if TOOL_OPS.contains(&name) {
        return crate::e10::ops(script, g, name, op);
    }
    // `editorArrangeNodes` renders inside E5's op (`alignment/arrange.ts` `finally`), which the
    // driver's await drains; the read-only wrapper throws before the op runs and skips it.
    SLICES.iter().find_map(|slice| slice(script, g, name, op))
}

/// What the TS driver's `await` lets run: the microtasks queued so far, in order. Those an
/// editor queues are the batched render after a layout pass (graph-events.ts:97) and the
/// component sync (component-sync.ts:131); the events a sync delivers settle as TS handles them,
/// within the same drain.
fn drain_microtasks(script: &mut Script, g: &mut Graph) {
    crate::driver::settle(script, g);
    // `loadBoundIcons` redraws queued by a refresh land here, where TS's awaits let them.
    let _ = crate::driver::with_editor(script, |e| {
        e.drain_icon_redraws(g);
        Ok(())
    });
    let flush = |script: &mut Script| {
        let _ = crate::driver::with_editor(script, |e| {
            if e.view.batch_render_pending {
                e.view.batch_render_pending = false;
                e.request_render();
            }
            Ok(())
        });
    };
    flush(script);
    let synced = crate::driver::with_editor(script, |e| {
        // A sync that throws in a microtask is the host's uncaught error; its edits stay
        // scheduled, as `flushComponentSync` leaves them.
        Ok(e.follow_edits(g).unwrap_or(true))
    });
    if synced.unwrap_or(false) {
        crate::driver::settle(script, g);
        flush(script);
    }
}

/// One step of the assembled editor: the E1 operations, then [`ops`], then S4/S6/S3's.
pub fn run_op(script: &mut Script, g: &mut Graph, name: &str, op: Op<'_>) -> Option<R<String>> {
    editor_ops(script, g, name, op, Some(ops))
}

// --- state ---------------------------------------------------------------------------------------

/// `e11State`: every node, the editor's state and view, and the variables; as a SHA-256 prefix
/// of that text unless `full` is set.
fn state(script: &mut Script, g: &mut Graph, op: Op<'_>) -> R<String> {
    let full = optional_bool(op, "full")?.unwrap_or(false);
    let mut read = |name: &str| -> R<String> {
        run_op(script, g, name, &[]).unwrap_or_else(|| Err(invalid(format!("no {name}"))))
    };
    let editor = read("editorState")?;
    let view = read("editorView")?;
    let variables = read("variablesState")?;
    let nodes: Vec<String> = g.nodes().map(encode_node).collect();
    let text = format!(
        "{{\"nodes\":[{}],\"editor\":{editor},\"view\":{view},\"variables\":{variables}}}",
        nodes.join(",")
    );
    if full {
        return Ok(text);
    }
    let digest = Sha256::digest(text.as_bytes());
    let hex: String = digest.iter().take(8).map(|b| format!("{b:02x}")).collect();
    Ok(format!("{{\"hash\":\"{hex}\",\"nodes\":{}}}", nodes.len()))
}

// --- capture session -----------------------------------------------------------------------------

/// `createCaptureSession(frameStart)`: a fresh session the later ops use.
fn capture_reset(op: Op<'_>) -> R<String> {
    let frame_start = num(op, "frameStart")?;
    CAPTURE.with(|c| *c.borrow_mut() = Some(profiler::create_capture_session(frame_start)));
    Ok("null".to_owned())
}

/// `stack.begin(nodeId, name, type, culled)` at the driver's clock `now`.
fn capture_begin(op: Op<'_>) -> R<String> {
    let node_id = String::from_utf16_lossy(&text(op, "nodeId")?.0);
    let name = String::from_utf16_lossy(&text(op, "name")?.0);
    let kind = String::from_utf16_lossy(&text(op, "type")?.0);
    let culled = optional_bool(op, "culled")?.unwrap_or(false);
    let now = num(op, "now")?;
    CAPTURE.with(|c| {
        let mut slot = c.borrow_mut();
        let session = slot.as_mut().ok_or_else(|| invalid("captureReset first"))?;
        session.stack.begin(node_id, name, kind, culled, now);
        Ok("null".to_owned())
    })
}

/// `stack.end(drawCallsDelta)` at the driver's clock `now`; an empty stack does nothing.
fn capture_end(op: Op<'_>) -> R<String> {
    let draw_calls = num(op, "drawCalls")?;
    let now = num(op, "now")?;
    CAPTURE.with(|c| {
        let mut slot = c.borrow_mut();
        let session = slot.as_mut().ok_or_else(|| invalid("captureReset first"))?;
        session.stack.end(draw_calls, now);
        Ok("null".to_owned())
    })
}

/// `stack.getRootProfiles()`.
fn capture_state() -> R<String> {
    CAPTURE.with(|c| {
        let slot = c.borrow();
        let session = slot.as_ref().ok_or_else(|| invalid("captureReset first"))?;
        let roots: Vec<String> = session
            .stack
            .root_profiles()
            .iter()
            .map(profiler::NodeProfile::to_json)
            .collect();
        Ok(format!("[{}]", roots.join(",")))
    })
}

/// `createFrameCapture(session, stats, gpuTimer, now)` (`stats` is its fields as an object).
fn frame_capture(op: Op<'_>) -> R<String> {
    let now = num(op, "now")?;
    let gpu_time = num(op, "gpuTimeMs")?;
    let stats = field(op, "stats").ok_or_else(|| invalid("\"stats\" must be an object"))?;
    let number = |key: &str| -> R<f64> {
        match stats.get(key) {
            Some(Json::Num(n)) => Ok(*n),
            _ => Err(invalid(format!("\"stats.{key}\" must be a number"))),
        }
    };
    let string = |key: &str| -> String {
        match stats.get(key) {
            Some(Json::Str(u)) => String::from_utf16_lossy(u),
            _ => String::new(),
        }
    };
    let flag = |key: &str| -> bool { matches!(stats.get(key), Some(Json::Bool(true))) };
    let stats = profiler::FrameStats {
        cpu_time: number("cpuTime")?,
        total_nodes: number("totalNodes")?,
        culled_nodes: number("culledNodes")?,
        draw_calls: number("drawCalls")?,
        scene_picture_cache_hit: flag("scenePictureCacheHit"),
        scene_picture_mode: string("scenePictureMode"),
        scene_picture_miss_reason: string("scenePictureMissReason"),
        scene_picture_draw_time: number("scenePictureDrawTime")?,
        scene_picture_record_time: number("scenePictureRecordTime")?,
        flush_time: number("flushTime")?,
    };
    CAPTURE.with(|c| {
        let slot = c.borrow();
        let session = slot.as_ref().ok_or_else(|| invalid("captureReset first"))?;
        Ok(profiler::create_frame_capture(
            session, &stats, gpu_time, now,
        ))
    })
}

// --- reader session ------------------------------------------------------------------------------

/// `registerReaderSession(bytes, session, diagnostics)` as the driver registers it: the
/// diagnostics `info` counts for this graph.
fn reader_session(op: Op<'_>) -> R<String> {
    let diagnostics = match field(op, "diagnostics") {
        None | Some(Json::Null) => Vec::new(),
        Some(Json::Arr(items)) => items.clone(),
        Some(_) => return Err(invalid("\"diagnostics\" must be a list")),
    };
    READER_DIAGNOSTICS.with(|d| *d.borrow_mut() = Some(diagnostics));
    Ok("null".to_owned())
}

// --- profiler ------------------------------------------------------------------------------------

/// `phaseTimer`: a fresh [`profiler::PhaseTimer`] runs the steps; its phases in the order first
/// timed and the measures it made, without their times.
fn phase_timer(op: Op<'_>) -> R<String> {
    let colon = u16::from(b':');
    let mut timer = profiler::PhaseTimer::default();
    for step in units_list(op, "steps")? {
        let (action, phase) = match step.iter().position(|&u| u == colon) {
            Some(at) => (&step[..at], &step[at + 1..]),
            None => (step.as_slice(), &[][..]),
        };
        match String::from_utf16_lossy(action).as_str() {
            "enable" => timer.enabled = true,
            "disable" => timer.enabled = false,
            "clear" => timer.clear_phases(),
            "begin" => timer.begin_phase(phase),
            "end" => timer.end_phase(phase),
            _ => {
                return Err(invalid(format!("unknown phase step {}", enc_units(&step))));
            }
        }
    }
    let measures: Vec<String> = timer
        .measures
        .iter()
        .map(|m| {
            format!(
                "[{},\"track-entry\",\"Renderer\",\"Pairdraw\",\"{}\"]",
                enc_units(&m.name),
                m.color
            )
        })
        .collect();
    let phases: Vec<String> = timer.averages.keys().map(|k| enc_units(k)).collect();
    Ok(format!(
        "{{\"measures\":[{}],\"phases\":[{}]}}",
        measures.join(","),
        phases.join(",")
    ))
}

// --- rpc -------------------------------------------------------------------------------------------

const RPC_TEXT: [&str; 11] = [
    "page",
    "page_id",
    "name",
    "type",
    "selector",
    "id",
    "collection",
    "format",
    "scope",
    "category",
    "severity",
];
const RPC_NUMBERS: [&str; 7] = [
    "depth",
    "limit",
    "threshold",
    "minSize",
    "minCount",
    "min_area",
    "min_ratio",
];
const RPC_FLAGS: [&str; 4] = [
    "similar",
    "include_hidden",
    "include_locked",
    "include_absolute",
];

/// `rpcArgs(op)`: the app passes `args ?? {}`; each key the commands read keeps its type.
fn rpc_args(op: Op<'_>) -> R<rpc::Args> {
    let given: Op<'_> = match field(op, "args") {
        None | Some(Json::Null) => return Ok(rpc::Args::default()),
        Some(Json::Obj(entries)) => entries,
        Some(_) => return Err(invalid("\"args\" must be an object")),
    };
    let mut args = rpc::Args::default();
    for key in RPC_TEXT {
        if let Some(value) = optional_text(given, key)? {
            args.text.push((key, value));
        }
    }
    for key in RPC_NUMBERS {
        if let Some(value) = optional_num(given, key)? {
            args.nums.push((key, value));
        }
    }
    for key in RPC_FLAGS {
        if let Some(value) = optional_bool(given, key)? {
            args.flags.push((key, value));
        }
    }
    Ok(args)
}

fn rpc_op(g: &Graph, op: Op<'_>) -> R<String> {
    let command = text(op, "command")?;
    let args = rpc_args(op)?;
    let name = String::from_utf16_lossy(&command.0);
    rpc::execute(g, &name, &args).map(|v| encode(&v))
}

/// Whether the TS command returns a promise the driver awaits: `font-status`, `query` and
/// `tokens` (`exportTokenStylesheet` is async). Arguments the driver refuses never reach the
/// command.
fn rpc_awaits(op: Op<'_>) -> bool {
    let (Ok(command), Ok(args)) = (text(op, "command"), rpc_args(op)) else {
        return false;
    };
    match String::from_utf16_lossy(&command.0).as_str() {
        "font-status" | "query" => true,
        // Every format but an unknown one, which the command refuses before it awaits.
        "tokens" => args.text("format").is_none_or(|f| {
            matches!(
                String::from_utf16_lossy(&f.0).as_str(),
                "" | "css" | "tailwind" | "dtcg"
            )
        }),
        _ => false,
    }
}

// --- resource cache ------------------------------------------------------------------------------

struct Entry {
    value: Vec<u16>,
    weight: f64,
}

type Log = Rc<RefCell<Vec<(Vec<u16>, Vec<u16>, Reason)>>>;

type Cache = (ResourceCache<Vec<u16>, Entry>, Log);

thread_local! {
    /// The script's cache, as the TS driver keeps one per graph. It cannot live in the script's
    /// slice state: `Script` holds one value there, the E1 driver's editor slot.
    static CACHE: RefCell<Option<Cache>> = const { RefCell::new(None) };
    /// The script's capture session (`createCaptureSession`), started by `captureReset`.
    static CAPTURE: RefCell<Option<profiler::CaptureSession>> = const { RefCell::new(None) };
    /// The reader diagnostics the driver registered for the script's graph
    /// (`registerReaderSession`); `info` counts them. A graph built by ops has none.
    static READER_DIAGNOSTICS: RefCell<Option<Vec<Json>>> = const { RefCell::new(None) };
}

/// Forgets the cache and the capture session of the last script; the driver calls it before each
/// script.
pub fn reset_script_state() {
    CACHE.with(|c| c.borrow_mut().take());
    CAPTURE.with(|c| c.borrow_mut().take());
    READER_DIAGNOSTICS.with(|d| d.borrow_mut().take());
}

/// Runs `read` with `diagnostics` as the reader diagnostics `info` counts: the entries TS keeps
/// for the graph (`readerDiagnostics`), `{ kind, diagnostic }` each.
pub fn with_reader_diagnostics<T>(diagnostics: Vec<Json>, read: impl FnOnce() -> T) -> T {
    let before = READER_DIAGNOSTICS.with(|d| d.borrow_mut().replace(diagnostics));
    let result = read();
    READER_DIAGNOSTICS.with(|d| *d.borrow_mut() = before);
    result
}

/// The reader diagnostics registered for this script, in order (`readerDiagnostics` order).
pub(crate) fn registered_reader_diagnostics() -> Vec<Json> {
    READER_DIAGNOSTICS.with(|d| d.borrow().clone().unwrap_or_default())
}

/// `textList(op, key)`, keeping every UTF-16 unit.
fn units_list(op: Op<'_>, key: &str) -> R<Vec<Vec<u16>>> {
    let bad = || invalid(format!("\"{key}\" must be a list of strings"));
    match field(op, key) {
        None | Some(Json::Null) => Ok(Vec::new()),
        Some(Json::Arr(items)) => items
            .iter()
            .map(|item| match item {
                Json::Str(u) => Ok(u.clone()),
                _ => Err(bad()),
            })
            .collect(),
        Some(_) => Err(bad()),
    }
}

fn with_cache<T>(
    _script: &mut Script,
    f: impl FnOnce(&mut ResourceCache<Vec<u16>, Entry>, &Log) -> R<T>,
) -> R<T> {
    // A dispose callback never reaches the cache again, so the borrow is not re-entered.
    let taken = CACHE.with(|c| c.borrow_mut().take());
    let Some((mut cache, log)) = taken else {
        return Err(invalid("no cache"));
    };
    let result = f(&mut cache, &log);
    CACHE.with(|c| *c.borrow_mut() = Some((cache, log)));
    result
}

fn create_cache(script: &mut Script, op: Op<'_>) -> R<String> {
    let _ = script;
    if CACHE.with(|c| c.borrow().is_some()) {
        return Err(invalid("cache already exists"));
    }
    let max_entries = optional_num(op, "maxEntries")?;
    let max_weight = optional_num(op, "maxWeight")?;
    let weighted = optional_bool(op, "weighted")?.unwrap_or(false);
    let failing = units_list(op, "failDispose")?;
    let log: Log = Rc::default();
    let sink = Rc::clone(&log);
    let weight: Option<Weigh<Vec<u16>, Entry>> = if weighted {
        Some(Box::new(|entry: &Entry, _: &Vec<u16>| entry.weight))
    } else {
        None
    };
    let cache = ResourceCache::new(Options {
        max_entries,
        max_weight,
        weight,
        dispose: Some(Box::new(move |entry: &Entry, key: &Vec<u16>, reason| {
            sink.borrow_mut()
                .push((key.clone(), entry.value.clone(), reason));
            if failing.contains(key) {
                return Err(format!(
                    "Error: dispose failed: {}",
                    String::from_utf16_lossy(key)
                ));
            }
            Ok(())
        })),
    })?;
    CACHE.with(|c| *c.borrow_mut() = Some((cache, log)));
    Ok(UNDEFINED.to_owned())
}

fn value_or_undefined(value: Option<&Entry>) -> String {
    value.map_or_else(|| UNDEFINED.to_owned(), |e| enc_units(&e.value))
}

fn cache_ops(script: &mut Script, name: &str, op: Op<'_>) -> Option<R<String>> {
    let result = match name {
        "cacheCreate" => create_cache(script, op),
        "cacheSet" => with_cache(script, |cache, _| {
            let key = text(op, "key")?.0;
            let value = text(op, "value")?.0;
            let weight = optional_num(op, "weight")?.unwrap_or(1.0);
            cache
                .set(key, Entry { value, weight })
                .map(|b| b.to_string())
        }),
        "cacheGet" => with_cache(script, |cache, _| {
            let key = text(op, "key")?.0;
            cache.get(&key).map(value_or_undefined)
        }),
        "cachePeek" => with_cache(script, |cache, _| {
            let key = text(op, "key")?.0;
            Ok(value_or_undefined(cache.peek(&key)))
        }),
        "cacheHas" => with_cache(script, |cache, _| {
            Ok(cache.has(&text(op, "key")?.0).to_string())
        }),
        "cacheDelete" => with_cache(script, |cache, _| {
            let key = text(op, "key")?.0;
            cache.delete(&key).map(|b| b.to_string())
        }),
        "cacheDeleteWhere" => with_cache(script, |cache, _| {
            let keys = units_list(op, "keys")?;
            cache.delete_where(|_, key| keys.contains(key))?;
            Ok(UNDEFINED.to_owned())
        }),
        "cacheClear" => with_cache(script, |cache, _| {
            cache.clear()?;
            Ok(UNDEFINED.to_owned())
        }),
        "cacheSetMaxWeight" => with_cache(script, |cache, _| {
            let max_weight = num(op, "maxWeight")?;
            cache.set_max_weight(max_weight)?;
            Ok(UNDEFINED.to_owned())
        }),
        "cacheState" => with_cache(script, |cache, _| {
            let entries: Vec<String> = cache
                .entries()
                .into_iter()
                .map(|(k, e)| format!("[{},{}]", enc_units(k), enc_units(&e.value)))
                .collect();
            let values: Vec<String> = cache
                .entries()
                .into_iter()
                .map(|(_, e)| enc_units(&e.value))
                .collect();
            #[expect(clippy::cast_precision_loss, reason = "an entry count")]
            let size = cache.size() as f64;
            Ok(format!(
                "{{\"size\":{},\"weight\":{},\"maxBytes\":{},\"entries\":[{}],\"values\":[{}]}}",
                enc_num(size),
                enc_num(cache.weight()),
                enc_num(cache.max_bytes()),
                entries.join(","),
                values.join(",")
            ))
        }),
        "cacheLog" => with_cache(script, |_, log| {
            let drained: Vec<String> = log
                .borrow_mut()
                .drain(..)
                .map(|(k, v, reason)| {
                    format!(
                        "[{},{},\"{}\"]",
                        enc_units(&k),
                        enc_units(&v),
                        reason.as_str()
                    )
                })
                .collect();
            Ok(format!("[{}]", drained.join(",")))
        }),
        _ => return None,
    };
    Some(result)
}
