//! JS bindings for `packages/core/src/prototype/`: generated from the signatures in `port.rs` by rust-anything.
//! Regenerate with `rust-anything refresh` after changing them.

use napi_derive::napi;

pub mod js;
pub mod port;
pub mod script;
pub mod wire;

#[allow(unused_imports)]
use serde_json::Value;
pub mod utf16;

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

/// `easingAt`.
#[napi(js_name = "easingAt")]
pub fn easing_at(easing: String, progress: String, playback: String) -> napi::Result<String> {
    run(move || {
        let easing = crate::js::from_json(&easing)?;
        let progress = crate::js::from_json(&progress)?;
        let playback = crate::js::from_json(&playback)?;
        let out = port::easing_at(easing, progress, playback)?;
        crate::js::to_json(&out)
    })
}

/// `easingCSS`.
#[napi(js_name = "easingCSS")]
pub fn easing_css(easing: String, curve: String) -> napi::Result<String> {
    run(move || {
        let easing = crate::js::from_json(&easing)?;
        let curve = crate::js::from_json(&curve)?;
        let out = port::easing_css(easing, curve)?;
        crate::js::to_json(&out)
    })
}

/// `pathChanges`.
#[napi(js_name = "pathChanges")]
pub fn path_changes(before: String, after: String) -> napi::Result<String> {
    run(move || {
        let before = crate::js::from_json(&before)?;
        let after = crate::js::from_json(&after)?;
        let out = port::path_changes(before, after)?;
        crate::js::to_json(&out)
    })
}

/// `pointerLeftTrigger`.
#[napi(js_name = "pointerLeftTrigger")]
pub fn pointer_left_trigger(base_path: String, trigger_id: String) -> napi::Result<String> {
    run(move || {
        let base_path = crate::js::from_json(&base_path)?;
        let trigger_id = crate::js::from_json(&trigger_id)?;
        let out = port::pointer_left_trigger(base_path, trigger_id)?;
        crate::js::to_json(&out)
    })
}

/// `sameReaction`.
#[napi(js_name = "sameReaction")]
pub fn same_reaction(a: String, b: String) -> napi::Result<String> {
    run(move || {
        let a = crate::js::from_json(&a)?;
        let b = crate::js::from_json(&b)?;
        let out = port::same_reaction(a, b)?;
        crate::js::to_json(&out)
    })
}

/// `primaryAction`.
#[napi(js_name = "primaryAction")]
pub fn primary_action(reaction: String) -> napi::Result<String> {
    run(move || {
        let reaction = crate::js::from_json(&reaction)?;
        let out = port::primary_action(reaction)?;
        crate::js::to_json(&out)
    })
}

/// `startSession`.
#[napi(js_name = "startSession")]
pub fn start_session(frame_id: String) -> napi::Result<String> {
    run(move || {
        let frame_id = crate::js::from_json(&frame_id)?;
        let out = port::start_session(frame_id)?;
        crate::js::to_json(&out)
    })
}

/// `shownFrame`.
#[napi(js_name = "shownFrame")]
pub fn shown_frame(session: String) -> napi::Result<String> {
    run(move || {
        let session = crate::js::from_json(&session)?;
        let out = port::shown_frame(session)?;
        crate::js::to_json(&out)
    })
}

/// `restartSession`.
#[napi(js_name = "restartSession")]
pub fn restart_session(session: String) -> napi::Result<String> {
    run(move || {
        let session = crate::js::from_json(&session)?;
        let out = port::restart_session(session)?;
        crate::js::to_json(&out)
    })
}

/// `transitionMs`.
#[napi(js_name = "transitionMs")]
pub fn transition_ms(action: String) -> napi::Result<String> {
    run(move || {
        let action = crate::js::from_json(&action)?;
        let out = port::transition_ms(action)?;
        crate::js::to_json(&out)
    })
}

/// `animationFor`.
#[napi(js_name = "animationFor")]
pub fn animation_for(session: String, action: String) -> napi::Result<String> {
    run(move || {
        let session = crate::js::from_json(&session)?;
        let action = crate::js::from_json(&action)?;
        let out = port::animation_for(session, action)?;
        crate::js::to_json(&out)
    })
}

/// `dissolveEasing`.
#[napi(js_name = "dissolveEasing")]
pub fn dissolve_easing(progress: String) -> napi::Result<String> {
    run(move || {
        let progress = crate::js::from_json(&progress)?;
        let out = port::dissolve_easing(progress)?;
        crate::js::to_json(&out)
    })
}

/// `sessionDrawKey`.
#[napi(js_name = "sessionDrawKey")]
pub fn session_draw_key(session: String) -> napi::Result<String> {
    run(move || {
        let session = crate::js::from_json(&session)?;
        let out = port::session_draw_key(session)?;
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

static S_EASING_AT_0: wire::Schema = wire::Schema::Dyn;
static S_EASING_AT_1: wire::Schema = wire::Schema::Dyn;
static S_EASING_AT_2: wire::Schema = wire::Schema::Dyn;
static S_EASING_AT_OUT: wire::Schema = wire::Schema::Num;

/// `easingAt` over the binary wire.
#[napi(js_name = "easingAtWire")]
pub fn easing_at_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let easing: serde_json::Value = wire::read_value(r, &S_EASING_AT_0)?;
        let progress: serde_json::Value = wire::read_value(r, &S_EASING_AT_1)?;
        let playback: serde_json::Value = wire::read_value(r, &S_EASING_AT_2)?;
        let out = &port::easing_at(easing, progress, playback)?;
        wire::write_value(w, out, &S_EASING_AT_OUT)?;
        Ok(())
    })
}

static S_EASING_CSS_0: wire::Schema = wire::Schema::Dyn;
static S_EASING_CSS_1: wire::Schema = wire::Schema::Dyn;
static S_EASING_CSS_OUT: wire::Schema = wire::Schema::Str16;

/// `easingCSS` over the binary wire.
#[napi(js_name = "easingCSSWire")]
pub fn easing_css_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let easing: serde_json::Value = wire::read_value(r, &S_EASING_CSS_0)?;
        let curve: serde_json::Value = wire::read_value(r, &S_EASING_CSS_1)?;
        let out = &port::easing_css(easing, curve)?;
        wire::write_value(w, out, &S_EASING_CSS_OUT)?;
        Ok(())
    })
}

static S_PATH_CHANGES_0: wire::Schema = wire::Schema::Dyn;
static S_PATH_CHANGES_1: wire::Schema = wire::Schema::Dyn;
static S_PATH_CHANGES_OUT: wire::Schema = wire::Schema::Obj(&[
    ("left", wire::Schema::List(&wire::Schema::Str16)),
    ("entered", wire::Schema::List(&wire::Schema::Str16)),
]);

/// `pathChanges` over the binary wire.
#[napi(js_name = "pathChangesWire")]
pub fn path_changes_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let before: serde_json::Value = wire::read_value(r, &S_PATH_CHANGES_0)?;
        let after: serde_json::Value = wire::read_value(r, &S_PATH_CHANGES_1)?;
        let out = &port::path_changes(before, after)?;
        wire::write_value(w, out, &S_PATH_CHANGES_OUT)?;
        Ok(())
    })
}

static S_POINTER_LEFT_TRIGGER_0: wire::Schema = wire::Schema::Dyn;
static S_POINTER_LEFT_TRIGGER_1: wire::Schema = wire::Schema::Dyn;
static S_POINTER_LEFT_TRIGGER_OUT: wire::Schema = wire::Schema::Bool;

/// `pointerLeftTrigger` over the binary wire.
#[napi(js_name = "pointerLeftTriggerWire")]
pub fn pointer_left_trigger_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let base_path: serde_json::Value = wire::read_value(r, &S_POINTER_LEFT_TRIGGER_0)?;
        let trigger_id: serde_json::Value = wire::read_value(r, &S_POINTER_LEFT_TRIGGER_1)?;
        let out = &port::pointer_left_trigger(base_path, trigger_id)?;
        wire::write_value(w, out, &S_POINTER_LEFT_TRIGGER_OUT)?;
        Ok(())
    })
}

static S_SAME_REACTION_0: wire::Schema = wire::Schema::Dyn;
static S_SAME_REACTION_1: wire::Schema = wire::Schema::Dyn;
static S_SAME_REACTION_OUT: wire::Schema = wire::Schema::Bool;

/// `sameReaction` over the binary wire.
#[napi(js_name = "sameReactionWire")]
pub fn same_reaction_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let a: serde_json::Value = wire::read_value(r, &S_SAME_REACTION_0)?;
        let b: serde_json::Value = wire::read_value(r, &S_SAME_REACTION_1)?;
        let out = &port::same_reaction(a, b)?;
        wire::write_value(w, out, &S_SAME_REACTION_OUT)?;
        Ok(())
    })
}

static S_PRIMARY_ACTION_0: wire::Schema = wire::Schema::Dyn;
static S_PRIMARY_ACTION_OUT: wire::Schema = wire::Schema::Dyn;

/// `primaryAction` over the binary wire.
#[napi(js_name = "primaryActionWire")]
pub fn primary_action_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let reaction: serde_json::Value = wire::read_value(r, &S_PRIMARY_ACTION_0)?;
        let out = &port::primary_action(reaction)?;
        wire::write_value(w, out, &S_PRIMARY_ACTION_OUT)?;
        Ok(())
    })
}

static S_START_SESSION_0: wire::Schema = wire::Schema::Dyn;
static S_START_SESSION_OUT: wire::Schema = wire::Schema::Obj(&[
    ("frameId", wire::Schema::Str16),
    ("startFrameId", wire::Schema::Str16),
    ("history", wire::Schema::List(&wire::Schema::Str16)),
    ("overlays", wire::Schema::List(&wire::Schema::Str16)),
]);

/// `startSession` over the binary wire.
#[napi(js_name = "startSessionWire")]
pub fn start_session_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let frame_id: serde_json::Value = wire::read_value(r, &S_START_SESSION_0)?;
        let out = &port::start_session(frame_id)?;
        wire::write_value(w, out, &S_START_SESSION_OUT)?;
        Ok(())
    })
}

static S_SHOWN_FRAME_0: wire::Schema = wire::Schema::Dyn;
static S_SHOWN_FRAME_OUT: wire::Schema = wire::Schema::Str16;

/// `shownFrame` over the binary wire.
#[napi(js_name = "shownFrameWire")]
pub fn shown_frame_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let session: serde_json::Value = wire::read_value(r, &S_SHOWN_FRAME_0)?;
        let out = &port::shown_frame(session)?;
        wire::write_value(w, out, &S_SHOWN_FRAME_OUT)?;
        Ok(())
    })
}

static S_RESTART_SESSION_0: wire::Schema = wire::Schema::Dyn;
static S_RESTART_SESSION_OUT: wire::Schema = wire::Schema::Obj(&[
    ("frameId", wire::Schema::Str16),
    ("startFrameId", wire::Schema::Str16),
    ("history", wire::Schema::List(&wire::Schema::Str16)),
    ("overlays", wire::Schema::List(&wire::Schema::Str16)),
]);

/// `restartSession` over the binary wire.
#[napi(js_name = "restartSessionWire")]
pub fn restart_session_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let session: serde_json::Value = wire::read_value(r, &S_RESTART_SESSION_0)?;
        let out = &port::restart_session(session)?;
        wire::write_value(w, out, &S_RESTART_SESSION_OUT)?;
        Ok(())
    })
}

static S_TRANSITION_MS_0: wire::Schema = wire::Schema::Dyn;
static S_TRANSITION_MS_OUT: wire::Schema = wire::Schema::Num;

/// `transitionMs` over the binary wire.
#[napi(js_name = "transitionMsWire")]
pub fn transition_ms_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let action: serde_json::Value = wire::read_value(r, &S_TRANSITION_MS_0)?;
        let out = &port::transition_ms(action)?;
        wire::write_value(w, out, &S_TRANSITION_MS_OUT)?;
        Ok(())
    })
}

static S_ANIMATION_FOR_0: wire::Schema = wire::Schema::Dyn;
static S_ANIMATION_FOR_1: wire::Schema = wire::Schema::Dyn;
static S_ANIMATION_FOR_OUT: wire::Schema = wire::Schema::Str16;

/// `animationFor` over the binary wire.
#[napi(js_name = "animationForWire")]
pub fn animation_for_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let session: serde_json::Value = wire::read_value(r, &S_ANIMATION_FOR_0)?;
        let action: serde_json::Value = wire::read_value(r, &S_ANIMATION_FOR_1)?;
        let out = &port::animation_for(session, action)?;
        wire::write_value(w, out, &S_ANIMATION_FOR_OUT)?;
        Ok(())
    })
}

static S_DISSOLVE_EASING_0: wire::Schema = wire::Schema::Dyn;
static S_DISSOLVE_EASING_OUT: wire::Schema = wire::Schema::Num;

/// `dissolveEasing` over the binary wire.
#[napi(js_name = "dissolveEasingWire")]
pub fn dissolve_easing_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let progress: serde_json::Value = wire::read_value(r, &S_DISSOLVE_EASING_0)?;
        let out = &port::dissolve_easing(progress)?;
        wire::write_value(w, out, &S_DISSOLVE_EASING_OUT)?;
        Ok(())
    })
}

static S_SESSION_DRAW_KEY_0: wire::Schema = wire::Schema::Dyn;
static S_SESSION_DRAW_KEY_OUT: wire::Schema = wire::Schema::Str16;

/// `sessionDrawKey` over the binary wire.
#[napi(js_name = "sessionDrawKeyWire")]
pub fn session_draw_key_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let session: serde_json::Value = wire::read_value(r, &S_SESSION_DRAW_KEY_0)?;
        let out = &port::session_draw_key(session)?;
        wire::write_value(w, out, &S_SESSION_DRAW_KEY_OUT)?;
        Ok(())
    })
}

/// `runCorePrototypeScript(script)`: the parity driver's ops over `core-prototype`, answering
/// `{"ok": ...}` or `{"error": "..."}` as JSON text.
#[napi(js_name = "runCorePrototypeScript")]
pub fn run_core_prototype_script(script: String) -> String {
    script::run_script(&script)
}
