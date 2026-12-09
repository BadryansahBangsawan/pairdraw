//! JS bindings for `packages/fig/src/instance-overrides/source-index.ts`: generated from the signatures in `port.rs` by rust-anything.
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

/// `idOf`.
#[napi(js_name = "idOf")]
pub fn id_of(record: String) -> napi::Result<napi::bindgen_prelude::Either<String, ()>> {
    run(move || {
        let record = crate::js::from_json(&record)?;
        let out = port::id_of(record)?;
        Ok(out.map_or(
            napi::bindgen_prelude::Either::B(()),
            napi::bindgen_prelude::Either::A,
        ))
    })
}

/// `parentIdOf`.
#[napi(js_name = "parentIdOf")]
pub fn parent_id_of(record: String) -> napi::Result<napi::bindgen_prelude::Either<String, ()>> {
    run(move || {
        let record = crate::js::from_json(&record)?;
        let out = port::parent_id_of(record)?;
        Ok(out.map_or(
            napi::bindgen_prelude::Either::B(()),
            napi::bindgen_prelude::Either::A,
        ))
    })
}

/// `indexRecords`.
#[napi(js_name = "indexRecords")]
pub fn index_records(changes: String) -> napi::Result<String> {
    run(move || {
        let changes = crate::js::from_json(&changes)?;
        let out = port::index_records(changes)?;
        crate::js::to_json(&out)
    })
}

/// `bySavedPosition`.
#[napi(js_name = "bySavedPosition")]
pub fn by_saved_position(a: String, b: String) -> napi::Result<f64> {
    run(move || {
        let a = crate::js::from_json(&a)?;
        let b = crate::js::from_json(&b)?;
        let out = port::by_saved_position(a, b)?;
        Ok(out)
    })
}

/// `isActiveRecord`.
#[napi(js_name = "isActiveRecord")]
pub fn is_active_record(record: String) -> napi::Result<bool> {
    run(move || {
        let record = crate::js::from_json(&record)?;
        let out = port::is_active_record(record)?;
        Ok(out)
    })
}

/// `sameGuid`.
#[napi(js_name = "sameGuid")]
pub fn same_guid(left: String, right: String) -> napi::Result<bool> {
    run(move || {
        let left = crate::js::from_json(&left)?;
        let right = crate::js::from_json(&right)?;
        let out = port::same_guid(left, right)?;
        Ok(out)
    })
}

/// `readOverrideKey`.
#[napi(js_name = "readOverrideKey")]
pub fn read_override_key(value: String) -> napi::Result<String> {
    run(move || {
        let value = crate::js::from_json(&value)?;
        let out = port::read_override_key(value)?;
        crate::js::to_json(&out)
    })
}

/// `recordMatches`.
#[napi(js_name = "recordMatches")]
pub fn record_matches(record: String, guid: String) -> napi::Result<bool> {
    run(move || {
        let record = crate::js::from_json(&record)?;
        let guid = crate::js::from_json(&guid)?;
        let out = port::record_matches(record, guid)?;
        Ok(out)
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

static S_ID_OF_0: wire::Schema = wire::Schema::Dyn;

/// `idOf` over the binary wire.
#[napi(js_name = "idOfWire")]
pub fn id_of_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let record: serde_json::Value = wire::read_value(r, &S_ID_OF_0)?;
        let out = &port::id_of(record)?;
        match out {
            Some(x0) => {
                w.tag(1);
                w.string16(x0);
            }
            None => w.tag(0),
        }
        Ok(())
    })
}

static S_PARENT_ID_OF_0: wire::Schema = wire::Schema::Dyn;

/// `parentIdOf` over the binary wire.
#[napi(js_name = "parentIdOfWire")]
pub fn parent_id_of_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let record: serde_json::Value = wire::read_value(r, &S_PARENT_ID_OF_0)?;
        let out = &port::parent_id_of(record)?;
        match out {
            Some(x0) => {
                w.tag(1);
                w.string16(x0);
            }
            None => w.tag(0),
        }
        Ok(())
    })
}

static S_INDEX_RECORDS_0: wire::Schema = wire::Schema::Dyn;
static S_INDEX_RECORDS_OUT: wire::Schema = wire::Schema::Dyn;

/// `indexRecords` over the binary wire.
#[napi(js_name = "indexRecordsWire")]
pub fn index_records_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let changes: serde_json::Value = wire::read_value(r, &S_INDEX_RECORDS_0)?;
        let out = &port::index_records(changes)?;
        wire::write_value(w, out, &S_INDEX_RECORDS_OUT)?;
        Ok(())
    })
}

static S_BY_SAVED_POSITION_0: wire::Schema = wire::Schema::Dyn;
static S_BY_SAVED_POSITION_1: wire::Schema = wire::Schema::Dyn;

/// `bySavedPosition` over the binary wire.
#[napi(js_name = "bySavedPositionWire")]
pub fn by_saved_position_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let a: serde_json::Value = wire::read_value(r, &S_BY_SAVED_POSITION_0)?;
        let b: serde_json::Value = wire::read_value(r, &S_BY_SAVED_POSITION_1)?;
        let out = &port::by_saved_position(a, b)?;
        w.f64(*out);
        Ok(())
    })
}

static S_IS_ACTIVE_RECORD_0: wire::Schema = wire::Schema::Dyn;

/// `isActiveRecord` over the binary wire.
#[napi(js_name = "isActiveRecordWire")]
pub fn is_active_record_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let record: serde_json::Value = wire::read_value(r, &S_IS_ACTIVE_RECORD_0)?;
        let out = &port::is_active_record(record)?;
        w.bool(*out);
        Ok(())
    })
}

static S_SAME_GUID_0: wire::Schema = wire::Schema::Dyn;
static S_SAME_GUID_1: wire::Schema = wire::Schema::Dyn;

/// `sameGuid` over the binary wire.
#[napi(js_name = "sameGuidWire")]
pub fn same_guid_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let left: serde_json::Value = wire::read_value(r, &S_SAME_GUID_0)?;
        let right: serde_json::Value = wire::read_value(r, &S_SAME_GUID_1)?;
        let out = &port::same_guid(left, right)?;
        w.bool(*out);
        Ok(())
    })
}

static S_READ_OVERRIDE_KEY_0: wire::Schema = wire::Schema::Dyn;
static S_READ_OVERRIDE_KEY_OUT: wire::Schema = wire::Schema::OptJs(&wire::Schema::Obj(&[
    ("sessionID", wire::Schema::Num),
    ("localID", wire::Schema::Num),
]));

/// `readOverrideKey` over the binary wire.
#[napi(js_name = "readOverrideKeyWire")]
pub fn read_override_key_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let value: serde_json::Value = wire::read_value(r, &S_READ_OVERRIDE_KEY_0)?;
        let out = &port::read_override_key(value)?;
        match out {
            Some(x0) => {
                w.tag(1);
                wire::write_value(w, x0, S_READ_OVERRIDE_KEY_OUT.inner())?;
            }
            None => w.tag(0),
        }
        Ok(())
    })
}

static S_RECORD_MATCHES_0: wire::Schema = wire::Schema::Dyn;
static S_RECORD_MATCHES_1: wire::Schema = wire::Schema::Dyn;

/// `recordMatches` over the binary wire.
#[napi(js_name = "recordMatchesWire")]
pub fn record_matches_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let record: serde_json::Value = wire::read_value(r, &S_RECORD_MATCHES_0)?;
        let guid: serde_json::Value = wire::read_value(r, &S_RECORD_MATCHES_1)?;
        let out = &port::record_matches(record, guid)?;
        w.bool(*out);
        Ok(())
    })
}
