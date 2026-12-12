//! JS bindings for `packages/kiwi/src/schema-runtime/`: generated from the signatures in `port.rs` by rust-anything.
//! Regenerate with `rust-anything refresh` after changing them.

use napi_derive::napi;

pub use kiwi_text_schema::js;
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

/// `encodeBinarySchema`.
#[napi(js_name = "encodeBinarySchema")]
pub fn encode_binary_schema(schema: String) -> napi::Result<String> {
    run(move || {
        let schema = crate::js::from_json(&schema)?;
        let out = port::encode_binary_schema(schema)?;
        crate::js::to_json(&out)
    })
}

/// `findDefinition`.
#[napi(js_name = "findDefinition")]
pub fn find_definition(schema: String, name: String) -> napi::Result<String> {
    run(move || {
        let schema = crate::js::from_json(&schema)?;
        let out = port::find_definition(schema, name)?;
        crate::js::to_json(&out)
    })
}

/// `findField`.
#[napi(js_name = "findField")]
pub fn find_field(
    schema: String,
    definition_name: String,
    field_name: String,
) -> napi::Result<String> {
    run(move || {
        let schema = crate::js::from_json(&schema)?;
        let out = port::find_field(schema, definition_name, field_name)?;
        crate::js::to_json(&out)
    })
}

/// `quote`.
#[napi(js_name = "quote")]
pub fn quote(text: String) -> napi::Result<String> {
    run(move || {
        let out = port::quote(text)?;
        Ok(out)
    })
}

/// `validateSchema`.
#[napi(js_name = "validateSchema")]
pub fn validate_schema(schema: String) -> napi::Result<String> {
    run(move || {
        let schema = crate::js::from_json(&schema)?;
        port::validate_schema(schema)?;
        crate::js::to_json(&crate::js::undefined())
    })
}

/// `expectFieldNumber`.
#[napi(js_name = "expectFieldNumber")]
pub fn expect_field_number(
    schema: String,
    definition_name: String,
    field_name: String,
    expected_value: f64,
) -> napi::Result<String> {
    run(move || {
        let schema = crate::js::from_json(&schema)?;
        port::expect_field_number(schema, definition_name, field_name, expected_value)?;
        crate::js::to_json(&crate::js::undefined())
    })
}

/// `expectEnumValue`.
#[napi(js_name = "expectEnumValue")]
pub fn expect_enum_value(
    schema: String,
    enum_name: String,
    member_name: String,
    expected_value: f64,
) -> napi::Result<String> {
    run(move || {
        let schema = crate::js::from_json(&schema)?;
        port::expect_enum_value(schema, enum_name, member_name, expected_value)?;
        crate::js::to_json(&crate::js::undefined())
    })
}

/// `parseSchema`.
#[napi(js_name = "parseSchema")]
pub fn parse_schema(text: String) -> napi::Result<String> {
    run(move || {
        let out = port::parse_schema(text)?;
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

static S_ENCODE_BINARY_SCHEMA_0: wire::Schema = wire::Schema::Dyn;
static S_ENCODE_BINARY_SCHEMA_OUT: wire::Schema = wire::Schema::Dyn;

/// `encodeBinarySchema` over the binary wire.
#[napi(js_name = "encodeBinarySchemaWire")]
pub fn encode_binary_schema_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let schema: serde_json::Value = wire::read_value(r, &S_ENCODE_BINARY_SCHEMA_0)?;
        let out = &port::encode_binary_schema(schema)?;
        wire::write_value(w, out, &S_ENCODE_BINARY_SCHEMA_OUT)?;
        Ok(())
    })
}

static S_FIND_DEFINITION_0: wire::Schema = wire::Schema::Dyn;
static S_FIND_DEFINITION_OUT: wire::Schema = wire::Schema::OptJs(&wire::Schema::Obj(&[
    ("name", wire::Schema::Str16),
    ("line", wire::Schema::Num),
    ("column", wire::Schema::Num),
    ("kind", wire::Schema::Str16),
    (
        "fields",
        wire::Schema::List(&wire::Schema::Obj(&[
            ("name", wire::Schema::Str16),
            ("line", wire::Schema::Num),
            ("column", wire::Schema::Num),
            ("type", wire::Schema::OptJs(&wire::Schema::Str16)),
            ("isArray", wire::Schema::Bool),
            ("isDeprecated", wire::Schema::Bool),
            ("value", wire::Schema::Num),
        ])),
    ),
]));

/// `findDefinition` over the binary wire.
#[napi(js_name = "findDefinitionWire")]
pub fn find_definition_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let schema: serde_json::Value = wire::read_value(r, &S_FIND_DEFINITION_0)?;
        let name: String = r.string16()?;
        let out = &port::find_definition(schema, name)?;
        match out {
            Some(x0) => {
                w.tag(1);
                wire::write_value(w, x0, S_FIND_DEFINITION_OUT.inner())?;
            }
            None => w.tag(2),
        }
        Ok(())
    })
}

static S_FIND_FIELD_0: wire::Schema = wire::Schema::Dyn;
static S_FIND_FIELD_OUT: wire::Schema = wire::Schema::OptJs(&wire::Schema::Obj(&[
    ("name", wire::Schema::Str16),
    ("line", wire::Schema::Num),
    ("column", wire::Schema::Num),
    ("type", wire::Schema::OptJs(&wire::Schema::Str16)),
    ("isArray", wire::Schema::Bool),
    ("isDeprecated", wire::Schema::Bool),
    ("value", wire::Schema::Num),
]));

/// `findField` over the binary wire.
#[napi(js_name = "findFieldWire")]
pub fn find_field_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let schema: serde_json::Value = wire::read_value(r, &S_FIND_FIELD_0)?;
        let definition_name: String = r.string16()?;
        let field_name: String = r.string16()?;
        let out = &port::find_field(schema, definition_name, field_name)?;
        match out {
            Some(x0) => {
                w.tag(1);
                wire::write_value(w, x0, S_FIND_FIELD_OUT.inner())?;
            }
            None => w.tag(2),
        }
        Ok(())
    })
}

/// `quote` over the binary wire.
#[napi(js_name = "quoteWire")]
pub fn quote_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let text: String = r.string16()?;
        let out = &port::quote(text)?;
        w.string16(out);
        Ok(())
    })
}

static S_PARSE_SCHEMA_OUT: wire::Schema = wire::Schema::Obj(&[
    ("package", wire::Schema::OptJs(&wire::Schema::Str16)),
    (
        "definitions",
        wire::Schema::List(&wire::Schema::Obj(&[
            ("name", wire::Schema::Str16),
            ("line", wire::Schema::Num),
            ("column", wire::Schema::Num),
            ("kind", wire::Schema::Str16),
            ("fields", wire::Schema::List(&wire::Schema::Dyn)),
        ])),
    ),
]);

/// `parseSchema` over the binary wire.
#[napi(js_name = "parseSchemaWire")]
pub fn parse_schema_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let text: String = r.string16()?;
        let out = &port::parse_schema(text)?;
        wire::write_value(w, out, &S_PARSE_SCHEMA_OUT)?;
        Ok(())
    })
}
