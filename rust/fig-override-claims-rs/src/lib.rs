//! JS bindings for `packages/fig/src/node-change/export/override-claims.ts`: generated from the signatures in `port.rs` by rust-anything.
//! Regenerate with `rust-anything refresh` after changing them.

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

/// `mergeOverrides`.
#[napi(js_name = "mergeOverrides")]
pub fn merge_overrides(symbol_overrides: String, new_overrides: String) -> napi::Result<String> {
    run(move || {
        let mut symbol_overrides = crate::js::from_json(&symbol_overrides)?;
        let new_overrides = crate::js::from_json(&new_overrides)?;
        let (ret, error): (serde_json::Value, Option<String>) =
            match port::merge_overrides(&mut symbol_overrides, new_overrides) {
                Ok(_) => (crate::js::undefined(), None),
                Err(e) => (crate::js::undefined(), Some(e)),
            };
        let mut after = serde_json::Map::new();
        after.insert(
            "0".to_string(),
            serde_json::to_value(&symbol_overrides).map_err(|e| e.to_string())?,
        );
        crate::js::to_json(
            &serde_json::json!({ "ret": ret, "after": after, "error": error, "stdout": String::new() }),
        )
    })
}
