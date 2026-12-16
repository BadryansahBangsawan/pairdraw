//! The Rust port of `e10.ts` (slice E10 of the Core engine): the E1 parity driver of
//! `rust/shared/core-editor` (`driver.rs`) with the tool layer's operations of
//! `core_editor::e10` chained after E1's. The TS driver is async because tool bodies are; the
//! tools here run to the end at once.

#![forbid(unsafe_code)]

use core_editor::driver::editor_ops;
use scene_graph::scene::Graph;
use sg_script::{Op, Script};

fn ops(
    script: &mut Script,
    g: &mut Graph,
    name: &str,
    op: Op<'_>,
) -> Option<Result<String, String>> {
    editor_ops(script, g, name, op, Some(core_editor::e10::ops))
}

/// Port of `runEditorE10Script` (`e10.ts`).
///
/// TS's `e10-body.ts` never resets the module-level `fontManager` (`manager.ts:1125`,
/// `export const fontManager = new FontManager()`), so the recorder shares loaded face state
/// across cases in one process; `share_font_state` mirrors that deliberately. Every recorded
/// input that depends on a loaded face loads it inside its own script (a font-loading op first),
/// so a case replays identically alone and in recorded order, and `sync_shared_fonts` merges.
pub async fn run_editor_e10_script(script: String) -> Result<String, String> {
    core_editor::e10::share_font_state();
    core_editor::e10::set_now(Some(0));
    core_editor::e10::start_trace();
    let out = sg_script::run_graph_script_with(&script, ops);
    core_editor::e10::set_now(None);
    out.map(|output| match core_editor::e10::take_trace() {
        Some(trace) if !trace.is_empty() => with_trace(output, &trace),
        _ => output,
    })
}

/// `JSON.stringify` for the trace text.
fn json_quote(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for character in text.chars() {
        match character {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            control if (control as u32) < 0x20 => {
                out.push_str(&format!("\\u{:04x}", control as u32));
            }
            other => out.push(other),
        }
    }
    out.push('"');
    out
}

/// Appends the script's `fn:trace` output as `"trace"`, as the TS driver does.
fn with_trace(output: String, trace: &str) -> String {
    match output.rfind('}') {
        Some(at) => format!(
            "{},\"trace\":{}{}",
            &output[..at],
            json_quote(trace),
            &output[at..]
        ),
        None => output,
    }
}
