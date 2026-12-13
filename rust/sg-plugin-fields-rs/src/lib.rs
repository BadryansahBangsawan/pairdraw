//! JS bindings for the agent-note model and the script schema driver.
//! Regenerate with `rust-anything refresh` after changing the signatures in `port.rs`.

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

/// `readAgentNotesOf`.
#[napi(js_name = "readAgentNotesOf")]
pub fn read_agent_notes_of(plugin_data: String) -> napi::Result<String> {
    run(move || {
        let out = port::read_agent_notes_of(&value(&plugin_data)?)?;
        Ok(js_value::to_marker_json(&out))
    })
}

/// `clampAgentNoteText`.
#[napi(js_name = "clampAgentNoteText")]
pub fn clamp_agent_note_text(text: String) -> napi::Result<String> {
    run(move || {
        let out = port::clamp_agent_note_text(&value(&text)?)?;
        Ok(js_value::to_marker_json(&out))
    })
}

/// `agentNotesFromDraftOf`.
#[napi(js_name = "agentNotesFromDraftOf")]
pub fn agent_notes_from_draft_of(draft: String) -> napi::Result<String> {
    run(move || {
        let out = port::agent_notes_from_draft_of(&value(&draft)?)?;
        Ok(js_value::to_marker_json(&out))
    })
}

/// `withAgentNotesOf`.
#[napi(js_name = "withAgentNotesOf")]
pub fn with_agent_notes_of(plugin_data: String, draft: String) -> napi::Result<String> {
    run(move || {
        let out = port::with_agent_notes_of(&value(&plugin_data)?, &value(&draft)?)?;
        Ok(js_value::to_marker_json(&out))
    })
}

/// `parseScriptNode`.
#[napi(js_name = "parseScriptNode")]
pub fn parse_script_node(value_text: String) -> napi::Result<String> {
    run(move || {
        let out = port::parse_script_node(&value(&value_text)?)?;
        Ok(js_value::to_marker_json(&out))
    })
}

/// `resolveScriptInputsWith`.
#[napi(js_name = "resolveScriptInputsWith")]
pub fn resolve_script_inputs_with(data: String, table: String) -> napi::Result<String> {
    run(move || {
        let out = port::resolve_script_inputs_with(&value(&data)?, &value(&table)?)?;
        Ok(js_value::to_marker_json(&out))
    })
}

/// `scriptInputAcceptsKind`.
#[napi(js_name = "scriptInputAcceptsKind")]
pub fn script_input_accepts_kind(kind: String, value_text: String) -> napi::Result<String> {
    run(move || {
        let out = port::script_input_accepts_kind(&value(&kind)?, &value(&value_text)?)?;
        Ok(js_value::to_marker_json(&out))
    })
}
