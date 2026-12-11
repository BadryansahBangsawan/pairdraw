//! JS bindings for `packages/kiwi/src/fig/`: generated from the signatures in `port.rs` by rust-anything.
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

/// `getSchemaBytes`.
#[napi(js_name = "getSchemaBytes")]
pub fn get_schema_bytes() -> napi::Result<String> {
    run(move || {
        let out = port::get_schema_bytes()?;
        crate::js::to_json(&out)
    })
}

/// `isCodecReady`.
#[napi(js_name = "isCodecReady")]
pub fn is_codec_ready() -> napi::Result<bool> {
    run(move || {
        let out = port::is_codec_ready()?;
        Ok(out)
    })
}

/// `compress`.
#[napi(js_name = "compress")]
pub fn compress(data: String) -> napi::Result<String> {
    run(move || {
        let data = crate::js::from_json(&data)?;
        let out = port::compress(data)?;
        crate::js::to_json(&out)
    })
}

/// `decompress`.
#[napi(js_name = "decompress")]
pub fn decompress(data: String) -> napi::Result<String> {
    run(move || {
        let data = crate::js::from_json(&data)?;
        let out = port::decompress(data)?;
        crate::js::to_json(&out)
    })
}

/// `encodeMessage`.
#[napi(js_name = "encodeMessage")]
pub fn encode_message(message: String) -> napi::Result<String> {
    run(move || {
        let message = crate::js::from_json(&message)?;
        let out = port::encode_message(message)?;
        crate::js::to_json(&out)
    })
}

/// `decodeMessage`.
#[napi(js_name = "decodeMessage")]
pub fn decode_message(data: String) -> napi::Result<String> {
    run(move || {
        let data = crate::js::from_json(&data)?;
        let out = port::decode_message(data)?;
        crate::js::to_json(&out)
    })
}

/// `peekMessageType`.
#[napi(js_name = "peekMessageType")]
pub fn peek_message_type(data: String) -> napi::Result<String> {
    run(move || {
        let data = crate::js::from_json(&data)?;
        let out = port::peek_message_type(data)?;
        crate::js::to_json(&out)
    })
}

/// `createNodeChangesMessage`.
#[napi(js_name = "createNodeChangesMessage")]
pub fn create_node_changes_message(
    session_id: f64,
    reconnect_sequence_number: f64,
    node_changes: String,
    ack_id: Option<f64>,
) -> napi::Result<String> {
    run(move || {
        let node_changes = crate::js::from_json(&node_changes)?;
        let out = port::create_node_changes_message(
            session_id,
            reconnect_sequence_number,
            node_changes,
            ack_id,
        )?;
        crate::js::to_json(&out)
    })
}

/// `createNodeChange`.
#[napi(js_name = "createNodeChange")]
pub fn create_node_change(opts: String) -> napi::Result<String> {
    run(move || {
        let opts = crate::js::from_json(&opts)?;
        let out = port::create_node_change(opts)?;
        crate::js::to_json(&out)
    })
}

/// `defaultFigDataCompressor`.
#[napi(js_name = "defaultFigDataCompressor")]
pub fn default_fig_data_compressor(data: String) -> napi::Result<String> {
    run(move || {
        let data = crate::js::from_json(&data)?;
        let out = port::default_fig_data_compressor(data)?;
        crate::js::to_json(&out)
    })
}

/// `parseFigKiwiChunks`.
#[napi(js_name = "parseFigKiwiChunks")]
pub fn parse_fig_kiwi_chunks(binary: String) -> napi::Result<String> {
    run(move || {
        let binary = crate::js::from_json(&binary)?;
        let out = port::parse_fig_kiwi_chunks(binary)?;
        crate::js::to_json(&out)
    })
}

/// `decompressFigKiwiData`.
#[napi(js_name = "decompressFigKiwiData")]
pub fn decompress_fig_kiwi_data(compressed: String, limits: String) -> napi::Result<String> {
    run(move || {
        let compressed = crate::js::from_json(&compressed)?;
        // Only `undefined` takes the default limits; `null` is passed on and fails where read.
        let limits: Option<serde_json::Value> = if limits == "{\"$undefined\":true}" {
            None
        } else {
            Some(crate::js::from_json(&limits)?)
        };
        let out = port::decompress_fig_kiwi_data(compressed, limits)?;
        crate::js::to_json(&out)
    })
}

/// `decompressFigKiwiDataAsync`.
#[napi(js_name = "decompressFigKiwiDataAsync")]
pub async fn decompress_fig_kiwi_data_async(compressed: String) -> napi::Result<String> {
    run_async(async move {
        let compressed = crate::js::from_json(&compressed)?;
        let out = port::decompress_fig_kiwi_data_async(compressed).await?;
        crate::js::to_json(&out)
    })
    .await
}

/// `isUnsetGuid`.
#[napi(js_name = "isUnsetGuid")]
pub fn is_unset_guid(guid: String) -> napi::Result<bool> {
    run(move || {
        let guid = crate::js::from_json(&guid)?;
        let out = port::is_unset_guid(guid)?;
        Ok(out)
    })
}

/// `guidToString`.
#[napi(js_name = "guidToString")]
pub fn guid_to_string(guid: String) -> napi::Result<String> {
    run(move || {
        let guid = crate::js::from_json(&guid)?;
        let out = port::guid_to_string(guid)?;
        Ok(out)
    })
}

/// `stringToGuid`.
#[napi(js_name = "stringToGuid")]
pub fn string_to_guid(str: String) -> napi::Result<String> {
    run(move || {
        let out = port::string_to_guid(str)?;
        crate::js::to_json(&out)
    })
}

/// `parseVarint`.
#[napi(js_name = "parseVarint")]
pub fn parse_varint(data: String, pos: f64) -> napi::Result<String> {
    run(move || {
        let data = crate::js::from_json(&data)?;
        let out = port::parse_varint(data, pos)?;
        crate::js::to_json(&out)
    })
}

/// `isKiwiMessage`.
#[napi(js_name = "isKiwiMessage")]
pub fn is_kiwi_message(data: String) -> napi::Result<bool> {
    run(move || {
        let data = crate::js::from_json(&data)?;
        let out = port::is_kiwi_message(data)?;
        Ok(out)
    })
}

/// `getKiwiMessageType`.
#[napi(js_name = "getKiwiMessageType")]
pub fn get_kiwi_message_type(data: String) -> napi::Result<String> {
    run(move || {
        let data = crate::js::from_json(&data)?;
        let out = port::get_kiwi_message_type(data)?;
        crate::js::to_json(&out)
    })
}

/// `isZstdCompressed`.
#[napi(js_name = "isZstdCompressed")]
pub fn is_zstd_compressed(data: String) -> napi::Result<bool> {
    run(move || {
        let data = crate::js::from_json(&data)?;
        let out = port::is_zstd_compressed(data)?;
        Ok(out)
    })
}

/// `hasFigWireHeader`.
#[napi(js_name = "hasFigWireHeader")]
pub fn has_fig_wire_header(data: String) -> napi::Result<bool> {
    run(move || {
        let data = crate::js::from_json(&data)?;
        let out = port::has_fig_wire_header(data)?;
        Ok(out)
    })
}

/// `skipFigWireHeader`.
#[napi(js_name = "skipFigWireHeader")]
pub fn skip_fig_wire_header(data: String) -> napi::Result<String> {
    run(move || {
        let data = crate::js::from_json(&data)?;
        let out = port::skip_fig_wire_header(data)?;
        crate::js::to_json(&out)
    })
}

/// `buildMultiplayerURL`.
#[napi(js_name = "buildMultiplayerURL")]
pub fn build_multiplayer_url(
    file_key: String,
    tracking_id: Option<String>,
) -> napi::Result<String> {
    run(move || {
        let out = port::build_multiplayer_url(file_key, tracking_id)?;
        Ok(out)
    })
}

/// `parseVariableId`.
#[napi(js_name = "parseVariableId")]
pub fn parse_variable_id(variable_id: String) -> napi::Result<String> {
    run(move || {
        let out = port::parse_variable_id(variable_id)?;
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

static S_GET_SCHEMA_BYTES_OUT: wire::Schema = wire::Schema::Dyn;

/// `getSchemaBytes` over the binary wire.
#[napi(js_name = "getSchemaBytesWire")]
pub fn get_schema_bytes_wire() -> napi::Result<f64> {
    wire_io(|_r, w| {
        let out = &port::get_schema_bytes()?;
        wire::write_value(w, out, &S_GET_SCHEMA_BYTES_OUT)?;
        Ok(())
    })
}

/// `isCodecReady` over the binary wire.
#[napi(js_name = "isCodecReadyWire")]
pub fn is_codec_ready_wire() -> napi::Result<f64> {
    wire_io(|_r, w| {
        let out = &port::is_codec_ready()?;
        w.bool(*out);
        Ok(())
    })
}

static S_COMPRESS_0: wire::Schema = wire::Schema::Dyn;
static S_COMPRESS_OUT: wire::Schema = wire::Schema::Dyn;

/// `compress` over the binary wire.
#[napi(js_name = "compressWire")]
pub fn compress_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let data: serde_json::Value = wire::read_value(r, &S_COMPRESS_0)?;
        let out = &port::compress(data)?;
        wire::write_value(w, out, &S_COMPRESS_OUT)?;
        Ok(())
    })
}

static S_DECOMPRESS_0: wire::Schema = wire::Schema::Dyn;
static S_DECOMPRESS_OUT: wire::Schema = wire::Schema::Dyn;

/// `decompress` over the binary wire.
#[napi(js_name = "decompressWire")]
pub fn decompress_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let data: serde_json::Value = wire::read_value(r, &S_DECOMPRESS_0)?;
        let out = &port::decompress(data)?;
        wire::write_value(w, out, &S_DECOMPRESS_OUT)?;
        Ok(())
    })
}

static S_ENCODE_MESSAGE_0: wire::Schema = wire::Schema::Dyn;
static S_ENCODE_MESSAGE_OUT: wire::Schema = wire::Schema::Dyn;

/// `encodeMessage` over the binary wire.
#[napi(js_name = "encodeMessageWire")]
pub fn encode_message_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let message: serde_json::Value = wire::read_value(r, &S_ENCODE_MESSAGE_0)?;
        let out = &port::encode_message(message)?;
        wire::write_value(w, out, &S_ENCODE_MESSAGE_OUT)?;
        Ok(())
    })
}

static S_DECODE_MESSAGE_0: wire::Schema = wire::Schema::Dyn;
static S_DECODE_MESSAGE_OUT: wire::Schema = wire::Schema::Obj(&[
    ("type", wire::Schema::Str16),
    ("sessionID", wire::Schema::OptJs(&wire::Schema::Num)),
    ("ackID", wire::Schema::OptJs(&wire::Schema::Num)),
    (
        "reconnectSequenceNumber",
        wire::Schema::OptJs(&wire::Schema::Num),
    ),
    (
        "nodeChanges",
        wire::Schema::OptJs(&wire::Schema::List(&wire::Schema::Dyn)),
    ),
    (
        "blobs",
        wire::Schema::OptJs(&wire::Schema::List(&wire::Schema::Obj(&[(
            "bytes",
            wire::Schema::Dyn,
        )]))),
    ),
]);

/// `decodeMessage` over the binary wire.
#[napi(js_name = "decodeMessageWire")]
pub fn decode_message_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let data: serde_json::Value = wire::read_value(r, &S_DECODE_MESSAGE_0)?;
        let out = &port::decode_message(data)?;
        wire::write_value(w, out, &S_DECODE_MESSAGE_OUT)?;
        Ok(())
    })
}

static S_PEEK_MESSAGE_TYPE_0: wire::Schema = wire::Schema::Dyn;
static S_PEEK_MESSAGE_TYPE_OUT: wire::Schema = wire::Schema::OptJs(&wire::Schema::Num);

/// `peekMessageType` over the binary wire.
#[napi(js_name = "peekMessageTypeWire")]
pub fn peek_message_type_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let data: serde_json::Value = wire::read_value(r, &S_PEEK_MESSAGE_TYPE_0)?;
        let out = &port::peek_message_type(data)?;
        wire::write_value(w, out, &S_PEEK_MESSAGE_TYPE_OUT)?;
        Ok(())
    })
}

static S_CREATE_NODE_CHANGES_MESSAGE_2: wire::Schema = wire::Schema::Dyn;
static S_CREATE_NODE_CHANGES_MESSAGE_OUT: wire::Schema = wire::Schema::Obj(&[
    ("type", wire::Schema::Str16),
    ("sessionID", wire::Schema::OptJs(&wire::Schema::Num)),
    ("ackID", wire::Schema::OptJs(&wire::Schema::Num)),
    (
        "reconnectSequenceNumber",
        wire::Schema::OptJs(&wire::Schema::Num),
    ),
    (
        "nodeChanges",
        wire::Schema::OptJs(&wire::Schema::List(&wire::Schema::Dyn)),
    ),
    (
        "blobs",
        wire::Schema::OptJs(&wire::Schema::List(&wire::Schema::Obj(&[(
            "bytes",
            wire::Schema::Dyn,
        )]))),
    ),
]);

/// `createNodeChangesMessage` over the binary wire.
#[napi(js_name = "createNodeChangesMessageWire")]
pub fn create_node_changes_message_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let session_id: f64 = r.f64()?;
        let reconnect_sequence_number: f64 = r.f64()?;
        let node_changes: serde_json::Value =
            wire::read_value(r, &S_CREATE_NODE_CHANGES_MESSAGE_2)?;
        let ack_id: Option<f64> = r.opt_js(|r| r.f64())?;
        let out = &port::create_node_changes_message(
            session_id,
            reconnect_sequence_number,
            node_changes,
            ack_id,
        )?;
        wire::write_value(w, out, &S_CREATE_NODE_CHANGES_MESSAGE_OUT)?;
        Ok(())
    })
}

static S_CREATE_NODE_CHANGE_0: wire::Schema = wire::Schema::Dyn;
static S_CREATE_NODE_CHANGE_OUT: wire::Schema = wire::Schema::Dyn;

/// `createNodeChange` over the binary wire.
#[napi(js_name = "createNodeChangeWire")]
pub fn create_node_change_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let opts: serde_json::Value = wire::read_value(r, &S_CREATE_NODE_CHANGE_0)?;
        let out = &port::create_node_change(opts)?;
        wire::write_value(w, out, &S_CREATE_NODE_CHANGE_OUT)?;
        Ok(())
    })
}

static S_DEFAULT_FIG_DATA_COMPRESSOR_0: wire::Schema = wire::Schema::Dyn;
static S_DEFAULT_FIG_DATA_COMPRESSOR_OUT: wire::Schema = wire::Schema::Dyn;

/// `defaultFigDataCompressor` over the binary wire.
#[napi(js_name = "defaultFigDataCompressorWire")]
pub fn default_fig_data_compressor_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let data: serde_json::Value = wire::read_value(r, &S_DEFAULT_FIG_DATA_COMPRESSOR_0)?;
        let out = &port::default_fig_data_compressor(data)?;
        wire::write_value(w, out, &S_DEFAULT_FIG_DATA_COMPRESSOR_OUT)?;
        Ok(())
    })
}

static S_PARSE_FIG_KIWI_CHUNKS_0: wire::Schema = wire::Schema::Dyn;
static S_PARSE_FIG_KIWI_CHUNKS_OUT: wire::Schema =
    wire::Schema::OptJs(&wire::Schema::List(&wire::Schema::Dyn));

/// `parseFigKiwiChunks` over the binary wire.
#[napi(js_name = "parseFigKiwiChunksWire")]
pub fn parse_fig_kiwi_chunks_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let binary: serde_json::Value = wire::read_value(r, &S_PARSE_FIG_KIWI_CHUNKS_0)?;
        let out = &port::parse_fig_kiwi_chunks(binary)?;
        match out {
            Some(x0) => {
                w.tag(1);
                w.tag(1);
                w.count(x0.len());
                for x1 in x0.iter() {
                    wire::write_value(w, x1, S_PARSE_FIG_KIWI_CHUNKS_OUT.inner().inner())?;
                }
            }
            None => w.tag(2),
        }
        Ok(())
    })
}

static S_DECOMPRESS_FIG_KIWI_DATA_0: wire::Schema = wire::Schema::Dyn;
static S_DECOMPRESS_FIG_KIWI_DATA_OUT: wire::Schema = wire::Schema::Dyn;

/// `decompressFigKiwiData` over the binary wire.
#[napi(js_name = "decompressFigKiwiDataWire")]
pub fn decompress_fig_kiwi_data_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let compressed: serde_json::Value = wire::read_value(r, &S_DECOMPRESS_FIG_KIWI_DATA_0)?;
        let limits: Option<serde_json::Value> = wire::read_dyn_undefined(r)?;
        let out = &port::decompress_fig_kiwi_data(compressed, limits)?;
        wire::write_value(w, out, &S_DECOMPRESS_FIG_KIWI_DATA_OUT)?;
        Ok(())
    })
}

static S_IS_UNSET_GUID_0: wire::Schema = wire::Schema::Dyn;

/// `isUnsetGuid` over the binary wire.
#[napi(js_name = "isUnsetGuidWire")]
pub fn is_unset_guid_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let guid: serde_json::Value = wire::read_value(r, &S_IS_UNSET_GUID_0)?;
        let out = &port::is_unset_guid(guid)?;
        w.bool(*out);
        Ok(())
    })
}

static S_GUID_TO_STRING_0: wire::Schema = wire::Schema::Dyn;

/// `guidToString` over the binary wire.
#[napi(js_name = "guidToStringWire")]
pub fn guid_to_string_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let guid: serde_json::Value = wire::read_value(r, &S_GUID_TO_STRING_0)?;
        let out = &port::guid_to_string(guid)?;
        w.string16(out);
        Ok(())
    })
}

static S_STRING_TO_GUID_OUT: wire::Schema = wire::Schema::Obj(&[
    ("sessionID", wire::Schema::Num),
    ("localID", wire::Schema::Num),
]);

/// `stringToGuid` over the binary wire.
#[napi(js_name = "stringToGuidWire")]
pub fn string_to_guid_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let str: String = r.string16()?;
        let out = &port::string_to_guid(str)?;
        wire::write_value(w, out, &S_STRING_TO_GUID_OUT)?;
        Ok(())
    })
}

static S_PARSE_VARINT_0: wire::Schema = wire::Schema::Dyn;
static S_PARSE_VARINT_OUT: wire::Schema = wire::Schema::Dyn;

/// `parseVarint` over the binary wire.
#[napi(js_name = "parseVarintWire")]
pub fn parse_varint_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let data: serde_json::Value = wire::read_value(r, &S_PARSE_VARINT_0)?;
        let pos: f64 = r.f64()?;
        let out = &port::parse_varint(data, pos)?;
        wire::write_value(w, out, &S_PARSE_VARINT_OUT)?;
        Ok(())
    })
}

static S_IS_KIWI_MESSAGE_0: wire::Schema = wire::Schema::Dyn;

/// `isKiwiMessage` over the binary wire.
#[napi(js_name = "isKiwiMessageWire")]
pub fn is_kiwi_message_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let data: serde_json::Value = wire::read_value(r, &S_IS_KIWI_MESSAGE_0)?;
        let out = &port::is_kiwi_message(data)?;
        w.bool(*out);
        Ok(())
    })
}

static S_GET_KIWI_MESSAGE_TYPE_0: wire::Schema = wire::Schema::Dyn;
static S_GET_KIWI_MESSAGE_TYPE_OUT: wire::Schema = wire::Schema::OptJs(&wire::Schema::Num);

/// `getKiwiMessageType` over the binary wire.
#[napi(js_name = "getKiwiMessageTypeWire")]
pub fn get_kiwi_message_type_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let data: serde_json::Value = wire::read_value(r, &S_GET_KIWI_MESSAGE_TYPE_0)?;
        let out = &port::get_kiwi_message_type(data)?;
        wire::write_value(w, out, &S_GET_KIWI_MESSAGE_TYPE_OUT)?;
        Ok(())
    })
}

static S_IS_ZSTD_COMPRESSED_0: wire::Schema = wire::Schema::Dyn;

/// `isZstdCompressed` over the binary wire.
#[napi(js_name = "isZstdCompressedWire")]
pub fn is_zstd_compressed_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let data: serde_json::Value = wire::read_value(r, &S_IS_ZSTD_COMPRESSED_0)?;
        let out = &port::is_zstd_compressed(data)?;
        w.bool(*out);
        Ok(())
    })
}

static S_HAS_FIG_WIRE_HEADER_0: wire::Schema = wire::Schema::Dyn;

/// `hasFigWireHeader` over the binary wire.
#[napi(js_name = "hasFigWireHeaderWire")]
pub fn has_fig_wire_header_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let data: serde_json::Value = wire::read_value(r, &S_HAS_FIG_WIRE_HEADER_0)?;
        let out = &port::has_fig_wire_header(data)?;
        w.bool(*out);
        Ok(())
    })
}

static S_SKIP_FIG_WIRE_HEADER_0: wire::Schema = wire::Schema::Dyn;
static S_SKIP_FIG_WIRE_HEADER_OUT: wire::Schema = wire::Schema::Dyn;

/// `skipFigWireHeader` over the binary wire.
#[napi(js_name = "skipFigWireHeaderWire")]
pub fn skip_fig_wire_header_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let data: serde_json::Value = wire::read_value(r, &S_SKIP_FIG_WIRE_HEADER_0)?;
        let out = &port::skip_fig_wire_header(data)?;
        wire::write_value(w, out, &S_SKIP_FIG_WIRE_HEADER_OUT)?;
        Ok(())
    })
}

/// `buildMultiplayerURL` over the binary wire.
#[napi(js_name = "buildMultiplayerURLWire")]
pub fn build_multiplayer_url_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let file_key: String = r.string16()?;
        let tracking_id: Option<String> = r.opt_js(|r| r.string16())?;
        let out = &port::build_multiplayer_url(file_key, tracking_id)?;
        w.string16(out);
        Ok(())
    })
}

static S_PARSE_VARIABLE_ID_OUT: wire::Schema = wire::Schema::OptJs(&wire::Schema::Obj(&[
    ("sessionID", wire::Schema::Num),
    ("localID", wire::Schema::Num),
]));

/// `parseVariableId` over the binary wire.
#[napi(js_name = "parseVariableIdWire")]
pub fn parse_variable_id_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let variable_id: String = r.string16()?;
        let out = &port::parse_variable_id(variable_id)?;
        match out {
            Some(x0) => {
                w.tag(1);
                wire::write_value(w, x0, S_PARSE_VARIABLE_ID_OUT.inner())?;
            }
            None => w.tag(2),
        }
        Ok(())
    })
}
