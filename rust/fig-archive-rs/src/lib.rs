//! JS bindings for `packages/fig/src/archive.ts`: generated from the signatures in `port.rs` by rust-anything.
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

/// `figArchiveMetaJSON`.
#[napi(js_name = "figArchiveMetaJSON")]
pub fn fig_archive_meta_json(meta: String) -> napi::Result<String> {
    run(move || {
        let meta = crate::js::from_json(&meta)?;
        let out = port::fig_archive_meta_json(meta)?;
        Ok(out)
    })
}

/// `readFigArchiveParts`.
#[napi(js_name = "readFigArchiveParts")]
pub fn read_fig_archive_parts(buffer: String) -> napi::Result<String> {
    run(move || {
        let buffer = crate::js::from_json(&buffer)?;
        let out = port::read_fig_archive_parts(buffer)?;
        crate::js::to_json(&out)
    })
}

/// `parseFigBuffer`.
#[napi(js_name = "parseFigBuffer")]
pub fn parse_fig_buffer(
    buffer: String,
    _on_pages: String,
    headers: String,
) -> napi::Result<String> {
    run(move || {
        let buffer = crate::js::from_json(&buffer)?;
        let _on_pages = crate::js::from_json(&_on_pages)?;
        let headers = crate::js::from_json(&headers)?;
        let out = port::parse_fig_buffer(buffer, _on_pages, headers)?;
        crate::js::to_json(&out)
    })
}

/// `writeFigArchive`.
#[napi(js_name = "writeFigArchive")]
pub fn write_fig_archive(input: String) -> napi::Result<String> {
    run(move || {
        let input = crate::js::from_json(&input)?;
        let out = port::write_fig_archive(input)?;
        crate::js::to_json(&out)
    })
}

/// `compressFigDataSync`.
#[napi(js_name = "compressFigDataSync")]
pub fn compress_fig_data_sync(
    schema_deflated: String,
    kiwi_data: String,
    thumbnail_png: String,
    meta_json: String,
    image_entries: String,
    fig_kiwi_version: String,
    compress: String,
    kind: String,
    fonts: String,
    fonts_json: String,
) -> napi::Result<String> {
    run(move || {
        let schema_deflated = crate::js::from_json(&schema_deflated)?;
        let kiwi_data = crate::js::from_json(&kiwi_data)?;
        let thumbnail_png = crate::js::from_json(&thumbnail_png)?;
        let meta_json = crate::js::from_json(&meta_json)?;
        let image_entries = crate::js::from_json(&image_entries)?;
        let fig_kiwi_version = crate::js::from_json(&fig_kiwi_version)?;
        let compress = crate::js::from_json(&compress)?;
        let kind = crate::js::from_json(&kind)?;
        let fonts = crate::js::from_json(&fonts)?;
        let fonts_json = crate::js::from_json(&fonts_json)?;
        let out = port::compress_fig_data_sync(
            schema_deflated,
            kiwi_data,
            thumbnail_png,
            meta_json,
            image_entries,
            fig_kiwi_version,
            compress,
            kind,
            fonts,
            fonts_json,
        )?;
        crate::js::to_json(&out)
    })
}

/// `renameFigArchive`.
#[napi(js_name = "renameFigArchive")]
pub fn rename_fig_archive(bytes: String, file_name: String) -> napi::Result<String> {
    run(move || {
        let bytes = crate::js::from_json(&bytes)?;
        let out = port::rename_fig_archive(bytes, file_name)?;
        crate::js::to_json(&out)
    })
}

/// `readFigArchiveMeta`.
#[napi(js_name = "readFigArchiveMeta")]
pub fn read_fig_archive_meta(text: String) -> napi::Result<String> {
    run(move || {
        let out = port::read_fig_archive_meta(text)?;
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

static S_FIG_ARCHIVE_META_JSON_0: wire::Schema = wire::Schema::Dyn;

/// `figArchiveMetaJSON` over the binary wire.
#[napi(js_name = "figArchiveMetaJSONWire")]
pub fn fig_archive_meta_json_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let meta: serde_json::Value = wire::read_value(r, &S_FIG_ARCHIVE_META_JSON_0)?;
        let out = &port::fig_archive_meta_json(meta)?;
        w.string16(out);
        Ok(())
    })
}

static S_READ_FIG_ARCHIVE_PARTS_0: wire::Schema = wire::Schema::Dyn;
static S_READ_FIG_ARCHIVE_PARTS_OUT: wire::Schema = wire::Schema::Obj(&[
    ("schemaDeflated", wire::Schema::Dyn),
    ("dataRaw", wire::Schema::Dyn),
    ("figKiwiVersion", wire::Schema::Num),
    ("kind", wire::Schema::Dyn),
    ("images", wire::Schema::List(&wire::Schema::Dyn)),
    ("fonts", wire::Schema::List(&wire::Schema::Dyn)),
    ("fontsJSON", wire::Schema::OptJs(&wire::Schema::Str16)),
    ("thumbnailPNG", wire::Schema::Dyn),
    ("metaJSON", wire::Schema::OptJs(&wire::Schema::Str16)),
]);

/// `readFigArchiveParts` over the binary wire.
#[napi(js_name = "readFigArchivePartsWire")]
pub fn read_fig_archive_parts_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let buffer: serde_json::Value = wire::read_value(r, &S_READ_FIG_ARCHIVE_PARTS_0)?;
        let out = &port::read_fig_archive_parts(buffer)?;
        wire::write_value(w, out, &S_READ_FIG_ARCHIVE_PARTS_OUT)?;
        Ok(())
    })
}

static S_PARSE_FIG_BUFFER_0: wire::Schema = wire::Schema::Dyn;
static S_PARSE_FIG_BUFFER_OUT: wire::Schema = wire::Schema::Obj(&[
    ("nodeChanges", wire::Schema::List(&wire::Schema::Dyn)),
    ("blobs", wire::Schema::List(&wire::Schema::Dyn)),
    ("images", wire::Schema::List(&wire::Schema::Dyn)),
    ("fonts", wire::Schema::List(&wire::Schema::Dyn)),
    ("fontsJSON", wire::Schema::OptJs(&wire::Schema::Str16)),
    ("figKiwiVersion", wire::Schema::Num),
    ("figSchemaDeflated", wire::Schema::Dyn),
    ("kind", wire::Schema::Dyn),
    ("thumbnailPNG", wire::Schema::Dyn),
    ("metaJSON", wire::Schema::OptJs(&wire::Schema::Str16)),
]);

/// `parseFigBuffer` over the binary wire.
#[napi(js_name = "parseFigBufferWire")]
pub fn parse_fig_buffer_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let buffer: serde_json::Value = wire::read_value(r, &S_PARSE_FIG_BUFFER_0)?;
        let _on_pages: Option<serde_json::Value> = wire::read_dyn_opt(r)?;
        let headers: Option<serde_json::Value> = wire::read_dyn_opt(r)?;
        let out = &port::parse_fig_buffer(buffer, _on_pages, headers)?;
        wire::write_value(w, out, &S_PARSE_FIG_BUFFER_OUT)?;
        Ok(())
    })
}

static S_WRITE_FIG_ARCHIVE_0: wire::Schema = wire::Schema::Dyn;
static S_WRITE_FIG_ARCHIVE_OUT: wire::Schema = wire::Schema::Dyn;

/// `writeFigArchive` over the binary wire.
#[napi(js_name = "writeFigArchiveWire")]
pub fn write_fig_archive_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let input: serde_json::Value = wire::read_value(r, &S_WRITE_FIG_ARCHIVE_0)?;
        let out = &port::write_fig_archive(input)?;
        wire::write_value(w, out, &S_WRITE_FIG_ARCHIVE_OUT)?;
        Ok(())
    })
}

static S_COMPRESS_FIG_DATA_SYNC_0: wire::Schema = wire::Schema::Dyn;
static S_COMPRESS_FIG_DATA_SYNC_1: wire::Schema = wire::Schema::Dyn;
static S_COMPRESS_FIG_DATA_SYNC_2: wire::Schema = wire::Schema::Dyn;
static S_COMPRESS_FIG_DATA_SYNC_3: wire::Schema = wire::Schema::Dyn;
static S_COMPRESS_FIG_DATA_SYNC_4: wire::Schema = wire::Schema::Dyn;
static S_COMPRESS_FIG_DATA_SYNC_5: wire::Schema = wire::Schema::Dyn;
static S_COMPRESS_FIG_DATA_SYNC_6: wire::Schema = wire::Schema::Dyn;
static S_COMPRESS_FIG_DATA_SYNC_7: wire::Schema = wire::Schema::Dyn;
static S_COMPRESS_FIG_DATA_SYNC_8: wire::Schema = wire::Schema::Dyn;
static S_COMPRESS_FIG_DATA_SYNC_9: wire::Schema = wire::Schema::Dyn;
static S_COMPRESS_FIG_DATA_SYNC_OUT: wire::Schema = wire::Schema::Dyn;

/// `compressFigDataSync` over the binary wire.
#[napi(js_name = "compressFigDataSyncWire")]
pub fn compress_fig_data_sync_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let schema_deflated: serde_json::Value = wire::read_value(r, &S_COMPRESS_FIG_DATA_SYNC_0)?;
        let kiwi_data: serde_json::Value = wire::read_value(r, &S_COMPRESS_FIG_DATA_SYNC_1)?;
        let thumbnail_png: serde_json::Value = wire::read_value(r, &S_COMPRESS_FIG_DATA_SYNC_2)?;
        let meta_json: serde_json::Value = wire::read_value(r, &S_COMPRESS_FIG_DATA_SYNC_3)?;
        let image_entries: serde_json::Value = wire::read_value(r, &S_COMPRESS_FIG_DATA_SYNC_4)?;
        let fig_kiwi_version: serde_json::Value = wire::read_value(r, &S_COMPRESS_FIG_DATA_SYNC_5)?;
        let compress: serde_json::Value = wire::read_value(r, &S_COMPRESS_FIG_DATA_SYNC_6)?;
        let kind: serde_json::Value = wire::read_value(r, &S_COMPRESS_FIG_DATA_SYNC_7)?;
        let fonts: serde_json::Value = wire::read_value(r, &S_COMPRESS_FIG_DATA_SYNC_8)?;
        let fonts_json: serde_json::Value = wire::read_value(r, &S_COMPRESS_FIG_DATA_SYNC_9)?;
        let out = &port::compress_fig_data_sync(
            schema_deflated,
            kiwi_data,
            thumbnail_png,
            meta_json,
            image_entries,
            fig_kiwi_version,
            compress,
            kind,
            fonts,
            fonts_json,
        )?;
        wire::write_value(w, out, &S_COMPRESS_FIG_DATA_SYNC_OUT)?;
        Ok(())
    })
}

static S_RENAME_FIG_ARCHIVE_0: wire::Schema = wire::Schema::Dyn;

/// `renameFigArchive` over the binary wire.
#[napi(js_name = "renameFigArchiveWire")]
pub fn rename_fig_archive_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let bytes: serde_json::Value = wire::read_value(r, &S_RENAME_FIG_ARCHIVE_0)?;
        let file_name: String = r.string16()?;
        let out = &port::rename_fig_archive(bytes, file_name)?;
        wire::write_dyn(w, &serde_json::to_value(out).map_err(|e| e.to_string())?);
        Ok(())
    })
}

static S_READ_FIG_ARCHIVE_META_OUT: wire::Schema = wire::Schema::Dyn;

/// `readFigArchiveMeta` over the binary wire.
#[napi(js_name = "readFigArchiveMetaWire")]
pub fn read_fig_archive_meta_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let text: String = r.string16()?;
        let out = &port::read_fig_archive_meta(text)?;
        wire::write_value(w, out, &S_READ_FIG_ARCHIVE_META_OUT)?;
        Ok(())
    })
}
