//! The Rust port of `transform.ts`: the script's JSON is validated here, then the JSX source goes
//! to the shared QuickJS sandbox (`js-sandbox`), which runs the vendored real `transform.ts` and
//! answers with the driver's JSON. Only strings cross: the script in, its `{"ok"| "error"}` out.
//!
//! The validation mirrors the TS driver's Valibot schema: an object with a string `source` and an
//! optional `mode` of `"expression"` or `"program"`; anything else is `{"error":"invalid script"}`.

#![forbid(unsafe_code)]

use std::cell::RefCell;
use std::time::Duration;

use js_json::Json;
use js_sandbox::{Limits, Sandbox, SandboxError};

const TIMEOUT: Duration = Duration::from_secs(60);

thread_local! {
    static SANDBOX: RefCell<Option<Sandbox>> = const { RefCell::new(None) };
}

/// Port of `runTransformScript` (`transform.ts:30`).
pub fn run_transform_script(script: String) -> Result<String, String> {
    let Some(parsed) = js_json::parse(&utf16(&script)) else {
        return Ok(json_to_string(&error_object("invalid script")));
    };
    let Some(source) = parsed.get("source").and_then(string_of) else {
        return Ok(json_to_string(&error_object("invalid script")));
    };
    let program = match parsed.get("mode") {
        None => false,
        Some(Json::Str(units)) => match String::from_utf16(units).ok().as_deref() {
            Some("expression") => false,
            Some("program") => true,
            _ => return Ok(json_to_string(&error_object("invalid script"))),
        },
        Some(_) => return Ok(json_to_string(&error_object("invalid script"))),
    };
    let reply = with_sandbox(|sandbox| {
        if program {
            sandbox.transform_design_jsx_program(&source, Some(TIMEOUT))
        } else {
            sandbox.transform_design_jsx_expression(&source, Some(TIMEOUT))
        }
    })?;
    reply_to_output(&reply, program)
}

/// The sandbox's `{"ok": code}` (or `{"ok": {"code", "lineOffset"}}`) as the driver's, or its
/// `{"error": message}`.
fn reply_to_output(reply: &str, program: bool) -> Result<String, String> {
    let Some(parsed) = js_json::parse(&utf16(reply)) else {
        return Err("invalid engine reply".to_owned());
    };
    if let Some(error) = parsed.get("error") {
        return Ok(json_to_string(&object(vec![("error", error.clone())])));
    }
    let Some(ok) = parsed.get("ok") else {
        return Err("invalid engine reply".to_owned());
    };
    let value = if program {
        ok.clone()
    } else {
        object(vec![("code", ok.clone())])
    };
    Ok(json_to_string(&object(vec![("ok", value)])))
}

fn with_sandbox<T>(run: impl FnOnce(&Sandbox) -> Result<T, SandboxError>) -> Result<T, String> {
    SANDBOX.with(|cell| {
        let mut slot = cell.borrow_mut();
        if slot.is_none() {
            *slot = Some(Sandbox::new(Limits::default()).map_err(|error| error.to_string())?);
        }
        match slot.as_ref() {
            Some(sandbox) => run(sandbox).map_err(|error| error.to_string()),
            None => Err("sandbox did not start".to_owned()),
        }
    })
}

fn error_object(message: &str) -> Json {
    object(vec![("error", text(message))])
}

fn object(entries: Vec<(&str, Json)>) -> Json {
    Json::Obj(
        entries
            .into_iter()
            .map(|(key, value)| (utf16(key), value))
            .collect(),
    )
}

fn text(value: &str) -> Json {
    Json::Str(utf16(value))
}

fn utf16(value: &str) -> Vec<u16> {
    value.encode_utf16().collect()
}

fn string_of(value: &Json) -> Option<String> {
    match value {
        Json::Str(units) => String::from_utf16(units).ok(),
        _ => None,
    }
}

fn json_to_string(value: &Json) -> String {
    String::from_utf16_lossy(&js_json::stringify(value))
}
