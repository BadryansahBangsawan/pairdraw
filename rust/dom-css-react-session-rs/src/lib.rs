//! JS bindings for `runReactScript` (`rust/parity/dom-css/react.ts`).

use napi_derive::napi;

pub mod port;

/// `runReactScript`.
#[napi(js_name = "runReactScript")]
pub fn run_react_script(script: String) -> napi::Result<String> {
    port::run_react_script(script).map_err(napi::Error::from_reason)
}
