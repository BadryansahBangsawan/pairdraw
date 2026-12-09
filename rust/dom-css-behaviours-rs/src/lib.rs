//! JS bindings for `packages/dom-css/src/behaviours/`: generated from the signatures in `port.rs` by rust-anything.
//! Regenerate with `rust-anything refresh` after changing them.

use napi_derive::napi;

pub mod js;
pub mod port;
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

/// `booleanOf`.
#[napi(js_name = "booleanOf")]
pub fn boolean_of(control: String, value_id: String) -> napi::Result<String> {
    run(move || {
        let control = crate::js::from_json(&control)?;
        let out = port::boolean_of(control, value_id)?;
        crate::js::to_json(&out)
    })
}

/// `controlRoles`.
#[napi(js_name = "controlRoles")]
pub fn control_roles(controls: String) -> napi::Result<String> {
    run(move || {
        let controls = crate::js::from_json(&controls)?;
        let out = port::control_roles(controls)?;
        crate::js::to_json(&out)
    })
}

/// `groupOf`.
#[napi(js_name = "groupOf")]
pub fn group_of(roles: String, control: String) -> napi::Result<String> {
    run(move || {
        let roles = crate::js::from_json(&roles)?;
        let control = crate::js::from_json(&control)?;
        let out = port::group_of(roles, control)?;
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

static S_BOOLEAN_OF_0: wire::Schema = wire::Schema::Dyn;
static S_BOOLEAN_OF_OUT: wire::Schema = wire::Schema::OptJs(&wire::Schema::Obj(&[
    (
        "definition",
        wire::Schema::Obj(&[
            ("id", wire::Schema::Str16),
            ("name", wire::Schema::Str16),
            ("type", wire::Schema::Str16),
            ("defaultValue", wire::Schema::Str16),
            (
                "variantOptions",
                wire::Schema::OptJs(&wire::Schema::List(&wire::Schema::Str16)),
            ),
            (
                "preferredValues",
                wire::Schema::OptJs(&wire::Schema::List(&wire::Schema::Str16)),
            ),
            ("description", wire::Schema::OptJs(&wire::Schema::Str16)),
            (
                "slotSettings",
                wire::Schema::OptJs(&wire::Schema::Obj(&[
                    ("minChildren", wire::Schema::Dyn),
                    ("maxChildren", wire::Schema::Dyn),
                    ("allowPreferredValuesOnly", wire::Schema::Dyn),
                    ("displayEmptyByDefault", wire::Schema::Dyn),
                    ("stretchChildOnInsert", wire::Schema::Dyn),
                ])),
            ),
        ]),
    ),
    ("on", wire::Schema::OptJs(&wire::Schema::Str16)),
    ("off", wire::Schema::OptJs(&wire::Schema::Str16)),
    ("designed", wire::Schema::Bool),
]));

/// `booleanOf` over the binary wire.
#[napi(js_name = "booleanOfWire")]
pub fn boolean_of_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let control: serde_json::Value = wire::read_value(r, &S_BOOLEAN_OF_0)?;
        let value_id: String = r.string16()?;
        let out = &port::boolean_of(control, value_id)?;
        wire::write_value(w, out, &S_BOOLEAN_OF_OUT)?;
        Ok(())
    })
}

static S_CONTROL_ROLES_0: wire::Schema = wire::Schema::Dyn;
static S_CONTROL_ROLES_OUT: wire::Schema = wire::Schema::Dyn;

/// `controlRoles` over the binary wire.
#[napi(js_name = "controlRolesWire")]
pub fn control_roles_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let controls: serde_json::Value = wire::read_value(r, &S_CONTROL_ROLES_0)?;
        let out = &port::control_roles(controls)?;
        wire::write_value(w, out, &S_CONTROL_ROLES_OUT)?;
        Ok(())
    })
}

static S_GROUP_OF_0: wire::Schema = wire::Schema::Dyn;
static S_GROUP_OF_1: wire::Schema = wire::Schema::Dyn;
static S_GROUP_OF_OUT: wire::Schema = wire::Schema::OptJs(&wire::Schema::Obj(&[
    ("path", wire::Schema::Str16),
    ("kind", wire::Schema::Dyn),
    ("behaviour", wire::Schema::Dyn),
    (
        "booleans",
        wire::Schema::Map16(&wire::Schema::Obj(&[
            ("definition", wire::Schema::Dyn),
            ("on", wire::Schema::Dyn),
            ("off", wire::Schema::Dyn),
            ("designed", wire::Schema::Dyn),
        ])),
    ),
    (
        "choice",
        wire::Schema::OptJs(&wire::Schema::Obj(&[
            ("definition", wire::Schema::Dyn),
            ("options", wire::Schema::List(&wire::Schema::Dyn)),
            ("designed", wire::Schema::Num),
        ])),
    ),
    (
        "states",
        wire::Schema::OptJs(&wire::Schema::Obj(&[
            ("name", wire::Schema::Str16),
            ("values", wire::Schema::Dyn),
            ("rest", wire::Schema::OptJs(&wire::Schema::Str16)),
            ("designedDisabled", wire::Schema::Bool),
        ])),
    ),
    ("parts", wire::Schema::Map16(&wire::Schema::Str16)),
    (
        "texts",
        wire::Schema::Map16(&wire::Schema::Obj(&[
            ("path", wire::Schema::Str16),
            ("designed", wire::Schema::Str16),
        ])),
    ),
    (
        "items",
        wire::Schema::List(&wire::Schema::Obj(&[
            ("path", wire::Schema::Str16),
            ("kind", wire::Schema::Dyn),
            ("behaviour", wire::Schema::Dyn),
            ("booleans", wire::Schema::Dyn),
            ("choice", wire::Schema::Dyn),
            ("states", wire::Schema::Dyn),
            ("parts", wire::Schema::Dyn),
            ("texts", wire::Schema::Dyn),
            ("items", wire::Schema::List(&wire::Schema::Dyn)),
            ("reveal", wire::Schema::List(&wire::Schema::Dyn)),
            ("panels", wire::Schema::List(&wire::Schema::Dyn)),
            ("triggers", wire::Schema::List(&wire::Schema::Dyn)),
        ])),
    ),
    ("reveal", wire::Schema::List(&wire::Schema::Str16)),
    ("panels", wire::Schema::List(&wire::Schema::Str16)),
    ("triggers", wire::Schema::List(&wire::Schema::Str16)),
]));

/// `groupOf` over the binary wire.
#[napi(js_name = "groupOfWire")]
pub fn group_of_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let roles: serde_json::Value = wire::read_value(r, &S_GROUP_OF_0)?;
        let control: serde_json::Value = wire::read_value(r, &S_GROUP_OF_1)?;
        let out = &port::group_of(roles, control)?;
        wire::write_value(w, out, &S_GROUP_OF_OUT)?;
        Ok(())
    })
}
