//! JS bindings for `packages/scene-graph/src/comments/`: generated from the signatures in `port.rs` by rust-anything.
//! Regenerate with `rust-anything refresh` after changing them.

use napi_derive::napi;

pub mod js;
pub mod port;
pub mod wire;

#[allow(unused_imports)]
use serde_json::Value;

fn panic_message(payload: &(dyn std::any::Any + Send)) -> String {
    payload
        .downcast_ref::<&str>()
        .map(|s| (*s).to_string())
        .or_else(|| payload.downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "unknown panic".into())
}

#[allow(dead_code)]
fn run<T>(f: impl FnOnce() -> Result<T, String>) -> napi::Result<T> {
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)) {
        Ok(result) => result.map_err(napi::Error::from_reason),
        Err(payload) => Err(napi::Error::from_reason(format!(
            "Rust panic: {}",
            panic_message(&*payload)
        ))),
    }
}

/// `commentTimestamp`.
#[napi(js_name = "commentTimestamp")]
pub fn comment_timestamp() -> napi::Result<String> {
    run(move || {
        let out = port::comment_timestamp()?;
        Ok(out)
    })
}

/// `withLiveComments`.
#[napi(js_name = "withLiveComments")]
pub fn with_live_comments(entries: String, live: String) -> napi::Result<String> {
    run(move || {
        let entries = crate::js::from_json(&entries)?;
        let live = crate::js::from_json(&live)?;
        let out = port::with_live_comments(entries, live)?;
        crate::js::to_json(&out)
    })
}

/// `commentThreadNumbers`.
#[napi(js_name = "commentThreadNumbers")]
pub fn comment_thread_numbers(threads: String) -> napi::Result<String> {
    run(move || {
        let threads = crate::js::from_json(&threads)?;
        let out = port::comment_thread_numbers(threads)?;
        crate::js::to_json(&out)
    })
}

/// `mergeCommentThreads`.
#[napi(js_name = "mergeCommentThreads")]
pub fn merge_comment_threads(local: String, remote: String) -> napi::Result<String> {
    run(move || {
        let local = crate::js::from_json(&local)?;
        let remote = crate::js::from_json(&remote)?;
        let out = port::merge_comment_threads(local, remote)?;
        crate::js::to_json(&out)
    })
}

/// `hasNewerComments`.
#[napi(js_name = "hasNewerComments")]
pub fn has_newer_comments(local: String, remote: String) -> napi::Result<bool> {
    run(move || {
        let local = crate::js::from_json(&local)?;
        let remote = crate::js::from_json(&remote)?;
        let out = port::has_newer_comments(local, remote)?;
        Ok(out)
    })
}

/// `byCreatedAt`.
#[napi(js_name = "byCreatedAt")]
pub fn by_created_at(a: String, b: String) -> napi::Result<f64> {
    run(move || {
        let a = crate::js::from_json(&a)?;
        let b = crate::js::from_json(&b)?;
        let out = port::by_created_at(a, b)?;
        Ok(out)
    })
}

/// `liveReplies`.
#[napi(js_name = "liveReplies")]
pub fn live_replies(thread: String) -> napi::Result<String> {
    run(move || {
        let thread = crate::js::from_json(&thread)?;
        let out = port::live_replies(thread)?;
        crate::js::to_json(&out)
    })
}

/// `takesPartInThread`.
#[napi(js_name = "takesPartInThread")]
pub fn takes_part_in_thread(thread: String, author: String) -> napi::Result<bool> {
    run(move || {
        let thread = crate::js::from_json(&thread)?;
        let author = crate::js::from_json(&author)?;
        let out = port::takes_part_in_thread(thread, author)?;
        Ok(out)
    })
}

/// `findLiveCommentThread`.
#[napi(js_name = "findLiveCommentThread")]
pub fn find_live_comment_thread(threads: String, id: String) -> napi::Result<String> {
    run(move || {
        let threads = crate::js::from_json(&threads)?;
        let id = crate::js::from_json(&id)?;
        let out = port::find_live_comment_thread(threads, id)?;
        crate::js::to_json(&out)
    })
}

/// `replyToCommentThread`.
#[napi(js_name = "replyToCommentThread")]
pub fn reply_to_comment_thread(thread: String, reply: String) -> napi::Result<String> {
    run(move || {
        let thread = crate::js::from_json(&thread)?;
        let reply = crate::js::from_json(&reply)?;
        let out = port::reply_to_comment_thread(thread, reply)?;
        crate::js::to_json(&out)
    })
}

/// `resolveCommentThread`.
#[napi(js_name = "resolveCommentThread")]
pub fn resolve_comment_thread(
    thread: String,
    resolved: String,
    now: String,
) -> napi::Result<String> {
    run(move || {
        let thread = crate::js::from_json(&thread)?;
        let resolved = crate::js::from_json(&resolved)?;
        let now = crate::js::from_json(&now)?;
        let out = port::resolve_comment_thread(thread, resolved, now)?;
        crate::js::to_json(&out)
    })
}

/// `deleteCommentThread`.
#[napi(js_name = "deleteCommentThread")]
pub fn delete_comment_thread(thread: String) -> napi::Result<String> {
    run(move || {
        let thread = crate::js::from_json(&thread)?;
        let out = port::delete_comment_thread(thread)?;
        crate::js::to_json(&out)
    })
}

/// `deleteCommentReply`.
#[napi(js_name = "deleteCommentReply")]
pub fn delete_comment_reply(thread: String, reply_id: String) -> napi::Result<String> {
    run(move || {
        let thread = crate::js::from_json(&thread)?;
        let reply_id = crate::js::from_json(&reply_id)?;
        let out = port::delete_comment_reply(thread, reply_id)?;
        crate::js::to_json(&out)
    })
}

/// `createCommentReply`.
#[napi(js_name = "createCommentReply")]
pub fn create_comment_reply(author: String, text: String, now: String) -> napi::Result<String> {
    run(move || {
        let author = crate::js::from_json(&author)?;
        let out = port::create_comment_reply(author, text, now)?;
        crate::js::to_json(&out)
    })
}

// ---- the binary wire ------------------------------------------------------------------------

type WireBuffers = (
    napi::bindgen_prelude::Uint8Array,
    napi::bindgen_prelude::Uint8Array,
    napi::bindgen_prelude::Uint32Array,
);

thread_local! {
    static WIRE: std::cell::RefCell<Option<WireBuffers>> = const { std::cell::RefCell::new(None) };
    static PENDING: std::cell::RefCell<Vec<u8>> = const { std::cell::RefCell::new(Vec::new()) };
    static SCRATCH: std::cell::RefCell<Vec<u8>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Registers the argument, result and argument-length buffers `index.cjs` uses.
#[napi(js_name = "rustAnythingWireInit")]
pub fn rust_anything_wire_init(
    input: napi::bindgen_prelude::Uint8Array,
    output: napi::bindgen_prelude::Uint8Array,
    mut len: napi::bindgen_prelude::Uint32Array,
) {
    WIRE.with(|w| {
        let mut w = w.borrow_mut();
        if let Some((_, _, old)) = w.as_mut() {
            // SAFETY: the call is synchronous; JS does not touch `wLen` until it returns.
            let old = unsafe { old.as_mut() };
            if let Some(owner) = old.get_mut(1) {
                *owner = 0;
            }
        }
        // SAFETY: the call is synchronous; JS does not touch `wLen` until it returns.
        if let Some(owner) = unsafe { len.as_mut() }.get_mut(1) {
            *owner = 1;
        }
        *w = Some((input, output, len));
    });
}

/// Copies a result that did not fit into the (now larger) result buffer.
#[napi(js_name = "rustAnythingWireFlush")]
pub fn rust_anything_wire_flush() -> f64 {
    let bytes = PENDING.with(|p| std::mem::take(&mut *p.borrow_mut()));
    WIRE.with(|w| {
        let mut w = w.borrow_mut();
        let Some((_, output, _)) = w.as_mut() else {
            return -1.0;
        };
        // SAFETY: the call is synchronous; JS does not touch `output` until it returns.
        let out = unsafe { output.as_mut() };
        let n = bytes.len().min(out.len());
        out[..n].copy_from_slice(&bytes[..n]);
        n as f64
    })
}

/// Reads the argument bytes (`wLen[0]` of them), runs `f`, and writes its result; a negative
/// return is the size of a result that did not fit, kept for `rustAnythingWireFlush`.
fn wire_io(
    f: impl FnOnce(&mut wire::Reader, &mut wire::Writer) -> Result<(), String>,
) -> napi::Result<f64> {
    WIRE.with(|cell| {
        let mut guard = cell.borrow_mut();
        let Some((input, output, len)) = guard.as_mut() else {
            return Err(napi::Error::from_reason(
                "rust-anything: the wire buffers are not registered",
            ));
        };
        let len = (len.first().copied().unwrap_or(0) as usize).min(input.len());
        let mut w = wire::Writer(SCRATCH.with(|s| std::mem::take(&mut *s.borrow_mut())));
        w.0.clear();
        let result = run(|| f(&mut wire::Reader::new(&input[..len]), &mut w));
        let keep = |w: wire::Writer| SCRATCH.with(|s| *s.borrow_mut() = w.0);
        match result {
            // A result of another shape than the TS type: JS runs the call through JSON.
            Err(e) if e.reason.starts_with(wire::MISMATCH) => {
                keep(w);
                return Ok(f64::NAN);
            }
            Err(e) => {
                keep(w);
                let mut m = wire::Writer::default();
                m.string16(&e.reason);
                // SAFETY: the call is synchronous; JS does not touch `output` until it returns.
                let out = unsafe { output.as_mut() };
                if m.0.len() > out.len() {
                    return Err(e);
                }
                out[..m.0.len()].copy_from_slice(&m.0);
                return Ok(f64::INFINITY);
            }
            Ok(()) => {}
        }
        // SAFETY: the call is synchronous; JS does not touch `output` until it returns.
        let out = unsafe { output.as_mut() };
        let n = w.0.len();
        if n > out.len() {
            PENDING.with(|p| *p.borrow_mut() = w.0);
            return Ok(-(n as f64));
        }
        out[..n].copy_from_slice(&w.0);
        keep(w);
        Ok(n as f64)
    })
}

/// `commentTimestamp` over the binary wire.
#[napi(js_name = "commentTimestampWire")]
pub fn comment_timestamp_wire() -> napi::Result<f64> {
    wire_io(|_r, w| {
        let out = &port::comment_timestamp()?;
        w.string16(out);
        Ok(())
    })
}

static S_WITH_LIVE_COMMENTS_0: wire::Schema = wire::Schema::Dyn;
static S_WITH_LIVE_COMMENTS_1: wire::Schema = wire::Schema::Dyn;
static S_WITH_LIVE_COMMENTS_OUT: wire::Schema = wire::Schema::List(&wire::Schema::Obj(&[
    ("pluginId", wire::Schema::Str16),
    ("key", wire::Schema::Str16),
    ("value", wire::Schema::Str16),
]));

/// `withLiveComments` over the binary wire.
#[napi(js_name = "withLiveCommentsWire")]
pub fn with_live_comments_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let entries: serde_json::Value = wire::read_value(r, &S_WITH_LIVE_COMMENTS_0)?;
        let live: serde_json::Value = wire::read_value(r, &S_WITH_LIVE_COMMENTS_1)?;
        let out = &port::with_live_comments(entries, live)?;
        wire::write_value(w, out, &S_WITH_LIVE_COMMENTS_OUT)?;
        Ok(())
    })
}

static S_COMMENT_THREAD_NUMBERS_0: wire::Schema = wire::Schema::Dyn;
static S_COMMENT_THREAD_NUMBERS_OUT: wire::Schema = wire::Schema::Dyn;

/// `commentThreadNumbers` over the binary wire.
#[napi(js_name = "commentThreadNumbersWire")]
pub fn comment_thread_numbers_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let threads: serde_json::Value = wire::read_value(r, &S_COMMENT_THREAD_NUMBERS_0)?;
        let out = &port::comment_thread_numbers(threads)?;
        wire::write_value(w, out, &S_COMMENT_THREAD_NUMBERS_OUT)?;
        Ok(())
    })
}

static S_MERGE_COMMENT_THREADS_0: wire::Schema = wire::Schema::Dyn;
static S_MERGE_COMMENT_THREADS_1: wire::Schema = wire::Schema::Dyn;
static S_MERGE_COMMENT_THREADS_OUT: wire::Schema = wire::Schema::List(&wire::Schema::Obj(&[
    ("id", wire::Schema::Str16),
    ("pageId", wire::Schema::Str16),
    ("pageName", wire::Schema::OptJs(&wire::Schema::Str16)),
    ("nodeId", wire::Schema::OptJs(&wire::Schema::Str16)),
    ("nodeName", wire::Schema::OptJs(&wire::Schema::Str16)),
    ("offsetX", wire::Schema::OptJs(&wire::Schema::Num)),
    ("offsetY", wire::Schema::OptJs(&wire::Schema::Num)),
    ("x", wire::Schema::Num),
    ("y", wire::Schema::Num),
    ("author", wire::Schema::Str16),
    (
        "authorColor",
        wire::Schema::OptJs(&wire::Schema::Obj(&[
            ("r", wire::Schema::Num),
            ("g", wire::Schema::Num),
            ("b", wire::Schema::Num),
            ("a", wire::Schema::Num),
        ])),
    ),
    ("text", wire::Schema::Str16),
    ("createdAt", wire::Schema::Str16),
    ("updatedAt", wire::Schema::Str16),
    ("resolved", wire::Schema::Bool),
    ("resolvedAt", wire::Schema::OptJs(&wire::Schema::Str16)),
    ("deleted", wire::Schema::OptJs(&wire::Schema::Bool)),
    (
        "region",
        wire::Schema::OptJs(&wire::Schema::Obj(&[
            ("points", wire::Schema::List(&wire::Schema::Dyn)),
            ("width", wire::Schema::Num),
            (
                "bounds",
                wire::Schema::Obj(&[
                    ("minX", wire::Schema::Dyn),
                    ("minY", wire::Schema::Dyn),
                    ("maxX", wire::Schema::Dyn),
                    ("maxY", wire::Schema::Dyn),
                ]),
            ),
        ])),
    ),
    (
        "replies",
        wire::Schema::List(&wire::Schema::Obj(&[
            ("id", wire::Schema::Str16),
            ("author", wire::Schema::Str16),
            ("authorColor", wire::Schema::Dyn),
            ("text", wire::Schema::Str16),
            ("createdAt", wire::Schema::Str16),
            ("deleted", wire::Schema::OptJs(&wire::Schema::Bool)),
        ])),
    ),
]));

/// `mergeCommentThreads` over the binary wire.
#[napi(js_name = "mergeCommentThreadsWire")]
pub fn merge_comment_threads_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let local: serde_json::Value = wire::read_value(r, &S_MERGE_COMMENT_THREADS_0)?;
        let remote: serde_json::Value = wire::read_value(r, &S_MERGE_COMMENT_THREADS_1)?;
        let out = &port::merge_comment_threads(local, remote)?;
        wire::write_value(w, out, &S_MERGE_COMMENT_THREADS_OUT)?;
        Ok(())
    })
}

static S_HAS_NEWER_COMMENTS_0: wire::Schema = wire::Schema::Dyn;
static S_HAS_NEWER_COMMENTS_1: wire::Schema = wire::Schema::Dyn;

/// `hasNewerComments` over the binary wire.
#[napi(js_name = "hasNewerCommentsWire")]
pub fn has_newer_comments_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let local: serde_json::Value = wire::read_value(r, &S_HAS_NEWER_COMMENTS_0)?;
        let remote: serde_json::Value = wire::read_value(r, &S_HAS_NEWER_COMMENTS_1)?;
        let out = &port::has_newer_comments(local, remote)?;
        w.bool(*out);
        Ok(())
    })
}

static S_BY_CREATED_AT_0: wire::Schema = wire::Schema::Dyn;
static S_BY_CREATED_AT_1: wire::Schema = wire::Schema::Dyn;

/// `byCreatedAt` over the binary wire.
#[napi(js_name = "byCreatedAtWire")]
pub fn by_created_at_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let a: serde_json::Value = wire::read_value(r, &S_BY_CREATED_AT_0)?;
        let b: serde_json::Value = wire::read_value(r, &S_BY_CREATED_AT_1)?;
        let out = &port::by_created_at(a, b)?;
        w.f64(*out);
        Ok(())
    })
}

static S_LIVE_REPLIES_0: wire::Schema = wire::Schema::Dyn;
static S_LIVE_REPLIES_OUT: wire::Schema = wire::Schema::List(&wire::Schema::Obj(&[
    ("id", wire::Schema::Str16),
    ("author", wire::Schema::Str16),
    (
        "authorColor",
        wire::Schema::OptJs(&wire::Schema::Obj(&[
            ("r", wire::Schema::Num),
            ("g", wire::Schema::Num),
            ("b", wire::Schema::Num),
            ("a", wire::Schema::Num),
        ])),
    ),
    ("text", wire::Schema::Str16),
    ("createdAt", wire::Schema::Str16),
    ("deleted", wire::Schema::OptJs(&wire::Schema::Bool)),
]));

/// `liveReplies` over the binary wire.
#[napi(js_name = "liveRepliesWire")]
pub fn live_replies_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let thread: serde_json::Value = wire::read_value(r, &S_LIVE_REPLIES_0)?;
        let out = &port::live_replies(thread)?;
        wire::write_value(w, out, &S_LIVE_REPLIES_OUT)?;
        Ok(())
    })
}

static S_TAKES_PART_IN_THREAD_0: wire::Schema = wire::Schema::Dyn;
static S_TAKES_PART_IN_THREAD_1: wire::Schema = wire::Schema::Dyn;

/// `takesPartInThread` over the binary wire.
#[napi(js_name = "takesPartInThreadWire")]
pub fn takes_part_in_thread_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let thread: serde_json::Value = wire::read_value(r, &S_TAKES_PART_IN_THREAD_0)?;
        let author: serde_json::Value = wire::read_value(r, &S_TAKES_PART_IN_THREAD_1)?;
        let out = &port::takes_part_in_thread(thread, author)?;
        w.bool(*out);
        Ok(())
    })
}

static S_FIND_LIVE_COMMENT_THREAD_0: wire::Schema = wire::Schema::Dyn;
static S_FIND_LIVE_COMMENT_THREAD_1: wire::Schema = wire::Schema::Dyn;
static S_FIND_LIVE_COMMENT_THREAD_OUT: wire::Schema = wire::Schema::OptJs(&wire::Schema::Obj(&[
    ("id", wire::Schema::Str16),
    ("pageId", wire::Schema::Str16),
    ("pageName", wire::Schema::OptJs(&wire::Schema::Str16)),
    ("nodeId", wire::Schema::OptJs(&wire::Schema::Str16)),
    ("nodeName", wire::Schema::OptJs(&wire::Schema::Str16)),
    ("offsetX", wire::Schema::OptJs(&wire::Schema::Num)),
    ("offsetY", wire::Schema::OptJs(&wire::Schema::Num)),
    ("x", wire::Schema::Num),
    ("y", wire::Schema::Num),
    ("author", wire::Schema::Str16),
    (
        "authorColor",
        wire::Schema::OptJs(&wire::Schema::Obj(&[
            ("r", wire::Schema::Num),
            ("g", wire::Schema::Num),
            ("b", wire::Schema::Num),
            ("a", wire::Schema::Num),
        ])),
    ),
    ("text", wire::Schema::Str16),
    ("createdAt", wire::Schema::Str16),
    ("updatedAt", wire::Schema::Str16),
    ("resolved", wire::Schema::Bool),
    ("resolvedAt", wire::Schema::OptJs(&wire::Schema::Str16)),
    ("deleted", wire::Schema::OptJs(&wire::Schema::Bool)),
    (
        "region",
        wire::Schema::OptJs(&wire::Schema::Obj(&[
            ("points", wire::Schema::List(&wire::Schema::Dyn)),
            ("width", wire::Schema::Num),
            (
                "bounds",
                wire::Schema::Obj(&[
                    ("minX", wire::Schema::Dyn),
                    ("minY", wire::Schema::Dyn),
                    ("maxX", wire::Schema::Dyn),
                    ("maxY", wire::Schema::Dyn),
                ]),
            ),
        ])),
    ),
    (
        "replies",
        wire::Schema::List(&wire::Schema::Obj(&[
            ("id", wire::Schema::Str16),
            ("author", wire::Schema::Str16),
            ("authorColor", wire::Schema::Dyn),
            ("text", wire::Schema::Str16),
            ("createdAt", wire::Schema::Str16),
            ("deleted", wire::Schema::OptJs(&wire::Schema::Bool)),
        ])),
    ),
]));

/// `findLiveCommentThread` over the binary wire.
#[napi(js_name = "findLiveCommentThreadWire")]
pub fn find_live_comment_thread_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let threads: serde_json::Value = wire::read_value(r, &S_FIND_LIVE_COMMENT_THREAD_0)?;
        let id: serde_json::Value = wire::read_value(r, &S_FIND_LIVE_COMMENT_THREAD_1)?;
        let out = &port::find_live_comment_thread(threads, id)?;
        wire::write_value(w, out, &S_FIND_LIVE_COMMENT_THREAD_OUT)?;
        Ok(())
    })
}

static S_REPLY_TO_COMMENT_THREAD_0: wire::Schema = wire::Schema::Dyn;
static S_REPLY_TO_COMMENT_THREAD_1: wire::Schema = wire::Schema::Dyn;
static S_REPLY_TO_COMMENT_THREAD_OUT: wire::Schema = wire::Schema::Obj(&[
    ("id", wire::Schema::Str16),
    ("pageId", wire::Schema::Str16),
    ("pageName", wire::Schema::OptJs(&wire::Schema::Str16)),
    ("nodeId", wire::Schema::OptJs(&wire::Schema::Str16)),
    ("nodeName", wire::Schema::OptJs(&wire::Schema::Str16)),
    ("offsetX", wire::Schema::OptJs(&wire::Schema::Num)),
    ("offsetY", wire::Schema::OptJs(&wire::Schema::Num)),
    ("x", wire::Schema::Num),
    ("y", wire::Schema::Num),
    ("author", wire::Schema::Str16),
    (
        "authorColor",
        wire::Schema::OptJs(&wire::Schema::Obj(&[
            ("r", wire::Schema::Num),
            ("g", wire::Schema::Num),
            ("b", wire::Schema::Num),
            ("a", wire::Schema::Num),
        ])),
    ),
    ("text", wire::Schema::Str16),
    ("createdAt", wire::Schema::Str16),
    ("updatedAt", wire::Schema::Str16),
    ("resolved", wire::Schema::Bool),
    ("resolvedAt", wire::Schema::OptJs(&wire::Schema::Str16)),
    ("deleted", wire::Schema::OptJs(&wire::Schema::Bool)),
    (
        "region",
        wire::Schema::OptJs(&wire::Schema::Obj(&[
            ("points", wire::Schema::List(&wire::Schema::Dyn)),
            ("width", wire::Schema::Num),
            (
                "bounds",
                wire::Schema::Obj(&[
                    ("minX", wire::Schema::Num),
                    ("minY", wire::Schema::Num),
                    ("maxX", wire::Schema::Num),
                    ("maxY", wire::Schema::Num),
                ]),
            ),
        ])),
    ),
    (
        "replies",
        wire::Schema::List(&wire::Schema::Obj(&[
            ("id", wire::Schema::Str16),
            ("author", wire::Schema::Str16),
            (
                "authorColor",
                wire::Schema::OptJs(&wire::Schema::Obj(&[
                    ("r", wire::Schema::Dyn),
                    ("g", wire::Schema::Dyn),
                    ("b", wire::Schema::Dyn),
                    ("a", wire::Schema::Dyn),
                ])),
            ),
            ("text", wire::Schema::Str16),
            ("createdAt", wire::Schema::Str16),
            ("deleted", wire::Schema::OptJs(&wire::Schema::Bool)),
        ])),
    ),
]);

/// `replyToCommentThread` over the binary wire.
#[napi(js_name = "replyToCommentThreadWire")]
pub fn reply_to_comment_thread_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let thread: serde_json::Value = wire::read_value(r, &S_REPLY_TO_COMMENT_THREAD_0)?;
        let reply: serde_json::Value = wire::read_value(r, &S_REPLY_TO_COMMENT_THREAD_1)?;
        let out = &port::reply_to_comment_thread(thread, reply)?;
        wire::write_value(w, out, &S_REPLY_TO_COMMENT_THREAD_OUT)?;
        Ok(())
    })
}

static S_RESOLVE_COMMENT_THREAD_0: wire::Schema = wire::Schema::Dyn;
static S_RESOLVE_COMMENT_THREAD_1: wire::Schema = wire::Schema::Dyn;
static S_RESOLVE_COMMENT_THREAD_2: wire::Schema = wire::Schema::Dyn;
static S_RESOLVE_COMMENT_THREAD_OUT: wire::Schema = wire::Schema::Obj(&[
    ("id", wire::Schema::Str16),
    ("pageId", wire::Schema::Str16),
    ("pageName", wire::Schema::OptJs(&wire::Schema::Str16)),
    ("nodeId", wire::Schema::OptJs(&wire::Schema::Str16)),
    ("nodeName", wire::Schema::OptJs(&wire::Schema::Str16)),
    ("offsetX", wire::Schema::OptJs(&wire::Schema::Num)),
    ("offsetY", wire::Schema::OptJs(&wire::Schema::Num)),
    ("x", wire::Schema::Num),
    ("y", wire::Schema::Num),
    ("author", wire::Schema::Str16),
    (
        "authorColor",
        wire::Schema::OptJs(&wire::Schema::Obj(&[
            ("r", wire::Schema::Num),
            ("g", wire::Schema::Num),
            ("b", wire::Schema::Num),
            ("a", wire::Schema::Num),
        ])),
    ),
    ("text", wire::Schema::Str16),
    ("createdAt", wire::Schema::Str16),
    ("updatedAt", wire::Schema::Str16),
    ("resolved", wire::Schema::Bool),
    ("resolvedAt", wire::Schema::OptJs(&wire::Schema::Str16)),
    ("deleted", wire::Schema::OptJs(&wire::Schema::Bool)),
    (
        "region",
        wire::Schema::OptJs(&wire::Schema::Obj(&[
            ("points", wire::Schema::List(&wire::Schema::Dyn)),
            ("width", wire::Schema::Num),
            (
                "bounds",
                wire::Schema::Obj(&[
                    ("minX", wire::Schema::Num),
                    ("minY", wire::Schema::Num),
                    ("maxX", wire::Schema::Num),
                    ("maxY", wire::Schema::Num),
                ]),
            ),
        ])),
    ),
    (
        "replies",
        wire::Schema::List(&wire::Schema::Obj(&[
            ("id", wire::Schema::Str16),
            ("author", wire::Schema::Str16),
            (
                "authorColor",
                wire::Schema::OptJs(&wire::Schema::Obj(&[
                    ("r", wire::Schema::Dyn),
                    ("g", wire::Schema::Dyn),
                    ("b", wire::Schema::Dyn),
                    ("a", wire::Schema::Dyn),
                ])),
            ),
            ("text", wire::Schema::Str16),
            ("createdAt", wire::Schema::Str16),
            ("deleted", wire::Schema::OptJs(&wire::Schema::Bool)),
        ])),
    ),
]);

/// `resolveCommentThread` over the binary wire.
#[napi(js_name = "resolveCommentThreadWire")]
pub fn resolve_comment_thread_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let thread: serde_json::Value = wire::read_value(r, &S_RESOLVE_COMMENT_THREAD_0)?;
        let resolved: serde_json::Value = wire::read_value(r, &S_RESOLVE_COMMENT_THREAD_1)?;
        let now: serde_json::Value = wire::read_value(r, &S_RESOLVE_COMMENT_THREAD_2)?;
        let out = &port::resolve_comment_thread(thread, resolved, now)?;
        wire::write_value(w, out, &S_RESOLVE_COMMENT_THREAD_OUT)?;
        Ok(())
    })
}

static S_DELETE_COMMENT_THREAD_0: wire::Schema = wire::Schema::Dyn;
static S_DELETE_COMMENT_THREAD_OUT: wire::Schema = wire::Schema::Obj(&[
    ("id", wire::Schema::Str16),
    ("pageId", wire::Schema::Str16),
    ("pageName", wire::Schema::OptJs(&wire::Schema::Str16)),
    ("nodeId", wire::Schema::OptJs(&wire::Schema::Str16)),
    ("nodeName", wire::Schema::OptJs(&wire::Schema::Str16)),
    ("offsetX", wire::Schema::OptJs(&wire::Schema::Num)),
    ("offsetY", wire::Schema::OptJs(&wire::Schema::Num)),
    ("x", wire::Schema::Num),
    ("y", wire::Schema::Num),
    ("author", wire::Schema::Str16),
    (
        "authorColor",
        wire::Schema::OptJs(&wire::Schema::Obj(&[
            ("r", wire::Schema::Num),
            ("g", wire::Schema::Num),
            ("b", wire::Schema::Num),
            ("a", wire::Schema::Num),
        ])),
    ),
    ("text", wire::Schema::Str16),
    ("createdAt", wire::Schema::Str16),
    ("updatedAt", wire::Schema::Str16),
    ("resolved", wire::Schema::Bool),
    ("resolvedAt", wire::Schema::OptJs(&wire::Schema::Str16)),
    ("deleted", wire::Schema::OptJs(&wire::Schema::Bool)),
    (
        "region",
        wire::Schema::OptJs(&wire::Schema::Obj(&[
            ("points", wire::Schema::List(&wire::Schema::Dyn)),
            ("width", wire::Schema::Num),
            (
                "bounds",
                wire::Schema::Obj(&[
                    ("minX", wire::Schema::Num),
                    ("minY", wire::Schema::Num),
                    ("maxX", wire::Schema::Num),
                    ("maxY", wire::Schema::Num),
                ]),
            ),
        ])),
    ),
    (
        "replies",
        wire::Schema::List(&wire::Schema::Obj(&[
            ("id", wire::Schema::Str16),
            ("author", wire::Schema::Str16),
            (
                "authorColor",
                wire::Schema::OptJs(&wire::Schema::Obj(&[
                    ("r", wire::Schema::Dyn),
                    ("g", wire::Schema::Dyn),
                    ("b", wire::Schema::Dyn),
                    ("a", wire::Schema::Dyn),
                ])),
            ),
            ("text", wire::Schema::Str16),
            ("createdAt", wire::Schema::Str16),
            ("deleted", wire::Schema::OptJs(&wire::Schema::Bool)),
        ])),
    ),
]);

/// `deleteCommentThread` over the binary wire.
#[napi(js_name = "deleteCommentThreadWire")]
pub fn delete_comment_thread_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let thread: serde_json::Value = wire::read_value(r, &S_DELETE_COMMENT_THREAD_0)?;
        let out = &port::delete_comment_thread(thread)?;
        wire::write_value(w, out, &S_DELETE_COMMENT_THREAD_OUT)?;
        Ok(())
    })
}

static S_DELETE_COMMENT_REPLY_0: wire::Schema = wire::Schema::Dyn;
static S_DELETE_COMMENT_REPLY_1: wire::Schema = wire::Schema::Dyn;
static S_DELETE_COMMENT_REPLY_OUT: wire::Schema = wire::Schema::Obj(&[
    ("id", wire::Schema::Str16),
    ("pageId", wire::Schema::Str16),
    ("pageName", wire::Schema::OptJs(&wire::Schema::Str16)),
    ("nodeId", wire::Schema::OptJs(&wire::Schema::Str16)),
    ("nodeName", wire::Schema::OptJs(&wire::Schema::Str16)),
    ("offsetX", wire::Schema::OptJs(&wire::Schema::Num)),
    ("offsetY", wire::Schema::OptJs(&wire::Schema::Num)),
    ("x", wire::Schema::Num),
    ("y", wire::Schema::Num),
    ("author", wire::Schema::Str16),
    (
        "authorColor",
        wire::Schema::OptJs(&wire::Schema::Obj(&[
            ("r", wire::Schema::Num),
            ("g", wire::Schema::Num),
            ("b", wire::Schema::Num),
            ("a", wire::Schema::Num),
        ])),
    ),
    ("text", wire::Schema::Str16),
    ("createdAt", wire::Schema::Str16),
    ("updatedAt", wire::Schema::Str16),
    ("resolved", wire::Schema::Bool),
    ("resolvedAt", wire::Schema::OptJs(&wire::Schema::Str16)),
    ("deleted", wire::Schema::OptJs(&wire::Schema::Bool)),
    (
        "region",
        wire::Schema::OptJs(&wire::Schema::Obj(&[
            ("points", wire::Schema::List(&wire::Schema::Dyn)),
            ("width", wire::Schema::Num),
            (
                "bounds",
                wire::Schema::Obj(&[
                    ("minX", wire::Schema::Num),
                    ("minY", wire::Schema::Num),
                    ("maxX", wire::Schema::Num),
                    ("maxY", wire::Schema::Num),
                ]),
            ),
        ])),
    ),
    (
        "replies",
        wire::Schema::List(&wire::Schema::Obj(&[
            ("id", wire::Schema::Str16),
            ("author", wire::Schema::Str16),
            (
                "authorColor",
                wire::Schema::OptJs(&wire::Schema::Obj(&[
                    ("r", wire::Schema::Dyn),
                    ("g", wire::Schema::Dyn),
                    ("b", wire::Schema::Dyn),
                    ("a", wire::Schema::Dyn),
                ])),
            ),
            ("text", wire::Schema::Str16),
            ("createdAt", wire::Schema::Str16),
            ("deleted", wire::Schema::OptJs(&wire::Schema::Bool)),
        ])),
    ),
]);

/// `deleteCommentReply` over the binary wire.
#[napi(js_name = "deleteCommentReplyWire")]
pub fn delete_comment_reply_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let thread: serde_json::Value = wire::read_value(r, &S_DELETE_COMMENT_REPLY_0)?;
        let reply_id: serde_json::Value = wire::read_value(r, &S_DELETE_COMMENT_REPLY_1)?;
        let out = &port::delete_comment_reply(thread, reply_id)?;
        wire::write_value(w, out, &S_DELETE_COMMENT_REPLY_OUT)?;
        Ok(())
    })
}

static S_CREATE_COMMENT_REPLY_0: wire::Schema = wire::Schema::Dyn;
static S_CREATE_COMMENT_REPLY_OUT: wire::Schema = wire::Schema::Obj(&[
    ("id", wire::Schema::Str16),
    ("author", wire::Schema::Str16),
    (
        "authorColor",
        wire::Schema::OptJs(&wire::Schema::Obj(&[
            ("r", wire::Schema::Num),
            ("g", wire::Schema::Num),
            ("b", wire::Schema::Num),
            ("a", wire::Schema::Num),
        ])),
    ),
    ("text", wire::Schema::Str16),
    ("createdAt", wire::Schema::Str16),
    ("deleted", wire::Schema::OptJs(&wire::Schema::Bool)),
]);

/// `createCommentReply` over the binary wire.
#[napi(js_name = "createCommentReplyWire")]
pub fn create_comment_reply_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let author: serde_json::Value = wire::read_value(r, &S_CREATE_COMMENT_REPLY_0)?;
        let text: String = r.string16()?;
        let now: String = r.string16()?;
        let out = &port::create_comment_reply(author, text, now)?;
        wire::write_value(w, out, &S_CREATE_COMMENT_REPLY_OUT)?;
        Ok(())
    })
}
