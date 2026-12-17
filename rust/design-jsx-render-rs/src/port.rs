//! The Rust port of `render.ts`: the script's JSON is validated here, then the JSX source goes to
//! the shared QuickJS sandbox (`js-sandbox`), which runs the vendored real `buildComponent`,
//! mini-react and `resolveToTree` and answers with the driver's JSON. Only strings cross: the
//! script in, its `{"ok": {"tree", "warnings"}}` out.
//!
//! The validation mirrors the TS driver's Valibot schema: an object with a string `source`;
//! anything else is `{"error":"invalid script"}`.

#![forbid(unsafe_code)]

use std::cell::RefCell;
use std::time::Duration;

use js_json::Json;
use js_sandbox::{Limits, Sandbox, SandboxError};

const TIMEOUT: Duration = Duration::from_secs(60);

thread_local! {
    static SANDBOX: RefCell<Option<Sandbox>> = const { RefCell::new(None) };
}

/// Port of `runRenderScript` (`render.ts:33`).
pub fn run_render_script(script: String) -> Result<String, String> {
    let Some(parsed) = js_json::parse(&utf16(&script)) else {
        return Ok(json_to_string(&error_object("invalid script")));
    };
    let Some(source) = parsed.get("source").and_then(string_of) else {
        return Ok(json_to_string(&error_object("invalid script")));
    };
    // The driver pins every render with the fixture seed (ADR-024); a script that names none
    // renders with it rather than from an unpinned RNG.
    let seed = match parsed.get("seed") {
        None => Some(20261212.0),
        Some(Json::Num(seed)) => Some(*seed),
        Some(_) => return Ok(json_to_string(&error_object("invalid script"))),
    };
    let reply = with_sandbox(|sandbox| sandbox.render_design_jsx(&source, seed, Some(TIMEOUT)))?;
    reply_to_output(&reply)
}

/// The sandbox's `{"ok": {"tree", "warnings"}}` or `{"error": message}`, unchanged.
fn reply_to_output(reply: &str) -> Result<String, String> {
    let Some(parsed) = js_json::parse(&utf16(reply)) else {
        return Err("invalid engine reply".to_owned());
    };
    if parsed.get("error").is_some() {
        return Ok(json_to_string(&object(vec![(
            "error",
            parsed.get("error").cloned().unwrap_or(Json::Null),
        )])));
    }
    let Some(ok) = parsed.get("ok") else {
        return Err("invalid engine reply".to_owned());
    };
    let ok = without_property_markers(ok);
    Ok(json_to_string(&object(vec![("ok", ok)])))
}

/// TS's tree carries `property()` handles as objects with a symbol key, which `JSON.stringify`
/// drops to `{name, defaultValue}`; the sandbox marks them as `{"$property": {…}}` so the graph
/// renderer can tell them from plain objects, so this driver's tree output drops the marker again.
fn without_property_markers(value: &Json) -> Json {
    match value {
        Json::Arr(items) => Json::Arr(items.iter().map(without_property_markers).collect()),
        Json::Obj(entries) => {
            if entries.len() == 1
                && entries[0].0 == utf16("$property")
                && matches!(entries[0].1, Json::Obj(_))
            {
                return without_property_markers(&entries[0].1);
            }
            Json::Obj(
                entries
                    .iter()
                    .map(|(key, item)| (key.clone(), without_property_markers(item)))
                    .collect(),
            )
        }
        other => other.clone(),
    }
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
