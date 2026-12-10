//! JS bindings for `packages/core/src/library/`: generated from the signatures in `port.rs` by rust-anything.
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

#[allow(dead_code)]
async fn run_async<T>(f: impl std::future::Future<Output = Result<T, String>>) -> napi::Result<T> {
    use futures::FutureExt as _;
    match std::panic::AssertUnwindSafe(f).catch_unwind().await {
        Ok(result) => result.map_err(napi::Error::from_reason),
        Err(payload) => Err(napi::Error::from_reason(format!(
            "Rust panic: {}",
            panic_message(&*payload)
        ))),
    }
}

/// `canonicalJSONString`.
#[napi(js_name = "canonicalJSONString")]
pub fn canonical_json_string(value: String) -> napi::Result<String> {
    run(move || {
        let value = crate::js::from_json(&value)?;
        let out = port::canonical_json_string(value)?;
        crate::js::to_json(&out)
    })
}

/// `contentHash`.
#[napi(js_name = "contentHash")]
pub async fn content_hash(value: String) -> napi::Result<String> {
    run_async(async move {
        let value = crate::js::from_json(&value)?;
        let out = port::content_hash(value).await?;
        Ok(out)
    })
    .await
}

/// `isValidLibraryId`.
#[napi(js_name = "isValidLibraryId")]
pub fn is_valid_library_id(value: String) -> napi::Result<bool> {
    run(move || {
        let out = port::is_valid_library_id(value)?;
        Ok(out)
    })
}

/// `isValidLibraryAssetKey`.
#[napi(js_name = "isValidLibraryAssetKey")]
pub fn is_valid_library_asset_key(value: String) -> napi::Result<bool> {
    run(move || {
        let out = port::is_valid_library_asset_key(value)?;
        Ok(out)
    })
}

/// `libraryAssetIdentityKey`.
#[napi(js_name = "libraryAssetIdentityKey")]
pub fn library_asset_identity_key(library_id: String, asset_key: String) -> napi::Result<String> {
    run(move || {
        let out = port::library_asset_identity_key(library_id, asset_key)?;
        Ok(out)
    })
}

/// `decodeStoredLibraryValue`.
#[napi(js_name = "decodeStoredLibraryValue")]
pub fn decode_stored_library_value(value: String) -> napi::Result<String> {
    run(move || {
        let value = crate::js::from_json(&value)?;
        let out = port::decode_stored_library_value(value)?;
        crate::js::to_json(&out)
    })
}

/// `libraryUpdateImpact`.
#[napi(js_name = "libraryUpdateImpact")]
pub fn library_update_impact(updates: String) -> napi::Result<String> {
    run(move || {
        let updates = crate::js::from_json(&updates)?;
        let out = port::library_update_impact(updates)?;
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

static S_CANONICAL_JSON_STRING_0: wire::Schema = wire::Schema::Dyn;
static S_CANONICAL_JSON_STRING_OUT: wire::Schema = wire::Schema::Str16;

/// `canonicalJSONString` over the binary wire.
#[napi(js_name = "canonicalJSONStringWire")]
pub fn canonical_json_string_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let value: serde_json::Value = wire::read_value(r, &S_CANONICAL_JSON_STRING_0)?;
        let out = &port::canonical_json_string(value)?;
        wire::write_value(w, out, &S_CANONICAL_JSON_STRING_OUT)?;
        Ok(())
    })
}

/// `isValidLibraryId` over the binary wire.
#[napi(js_name = "isValidLibraryIdWire")]
pub fn is_valid_library_id_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let value: String = r.string16()?;
        let out = &port::is_valid_library_id(value)?;
        w.bool(*out);
        Ok(())
    })
}

/// `isValidLibraryAssetKey` over the binary wire.
#[napi(js_name = "isValidLibraryAssetKeyWire")]
pub fn is_valid_library_asset_key_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let value: String = r.string16()?;
        let out = &port::is_valid_library_asset_key(value)?;
        w.bool(*out);
        Ok(())
    })
}

/// `libraryAssetIdentityKey` over the binary wire.
#[napi(js_name = "libraryAssetIdentityKeyWire")]
pub fn library_asset_identity_key_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let library_id: String = r.string16()?;
        let asset_key: String = r.string16()?;
        let out = &port::library_asset_identity_key(library_id, asset_key)?;
        w.string16(out);
        Ok(())
    })
}

static S_DECODE_STORED_LIBRARY_VALUE_0: wire::Schema = wire::Schema::Dyn;
static S_DECODE_STORED_LIBRARY_VALUE_OUT: wire::Schema = wire::Schema::Dyn;

/// `decodeStoredLibraryValue` over the binary wire.
#[napi(js_name = "decodeStoredLibraryValueWire")]
pub fn decode_stored_library_value_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let value: serde_json::Value = wire::read_value(r, &S_DECODE_STORED_LIBRARY_VALUE_0)?;
        let out = &port::decode_stored_library_value(value)?;
        wire::write_value(w, out, &S_DECODE_STORED_LIBRARY_VALUE_OUT)?;
        Ok(())
    })
}

static S_LIBRARY_UPDATE_IMPACT_0: wire::Schema = wire::Schema::Dyn;
static S_LIBRARY_UPDATE_IMPACT_OUT: wire::Schema = wire::Schema::Obj(&[
    ("affectedInstanceCount", wire::Schema::Num),
    ("fallbackInstanceCount", wire::Schema::Num),
]);

/// `libraryUpdateImpact` over the binary wire.
#[napi(js_name = "libraryUpdateImpactWire")]
pub fn library_update_impact_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let updates: serde_json::Value = wire::read_value(r, &S_LIBRARY_UPDATE_IMPACT_0)?;
        let out = &port::library_update_impact(updates)?;
        wire::write_value(w, out, &S_LIBRARY_UPDATE_IMPACT_OUT)?;
        Ok(())
    })
}
