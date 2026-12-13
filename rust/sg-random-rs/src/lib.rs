//! JS bindings for the `random.ts` driver. Regenerate with `rust-anything refresh` after
//! changing the signatures in `port.rs`.

use napi_derive::napi;

pub mod js;
pub mod port;

fn panic_message(payload: &(dyn std::any::Any + Send)) -> String {
    payload
        .downcast_ref::<&str>()
        .map(|s| (*s).to_string())
        .or_else(|| payload.downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "unknown panic".into())
}

fn run<T>(f: impl FnOnce() -> Result<T, String>) -> napi::Result<T> {
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)) {
        Ok(result) => result.map_err(napi::Error::from_reason),
        Err(payload) => Err(napi::Error::from_reason(format!(
            "Rust panic: {}",
            panic_message(&*payload)
        ))),
    }
}

fn value(text: &str) -> Result<js_value::JsValue, String> {
    js_value::from_marker_json(text)
}

/// `randomHexWith`.
#[napi(js_name = "randomHexWith")]
pub fn random_hex_with(bytes_text: String, seed: f64) -> napi::Result<String> {
    run(move || {
        let out = port::random_hex_with(&value(&bytes_text)?, seed)?;
        Ok(js_value::to_marker_json(&out))
    })
}

/// `randomIntWith`.
#[napi(js_name = "randomIntWith")]
pub fn random_int_with(seed: f64) -> napi::Result<String> {
    run(move || Ok(js_value::to_marker_json(&port::random_int_with(seed))))
}

/// `randomIndexWith`.
#[napi(js_name = "randomIndexWith")]
pub fn random_index_with(length_text: String, seed: f64) -> napi::Result<String> {
    run(move || {
        let out = port::random_index_with(&value(&length_text)?, seed)?;
        Ok(js_value::to_marker_json(&out))
    })
}
