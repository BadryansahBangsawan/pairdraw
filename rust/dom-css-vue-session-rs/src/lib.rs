//! JS bindings for `runVueScript` (`rust/parity/dom-css/vue.ts`).

use napi_derive::napi;

pub mod port;

/// `runVueScript`.
#[napi(js_name = "runVueScript")]
pub fn run_vue_script(script: String) -> napi::Result<String> {
    port::run_vue_script(script).map_err(napi::Error::from_reason)
}
