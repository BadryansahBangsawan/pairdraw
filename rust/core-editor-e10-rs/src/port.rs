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
fn shape_text(data: &[u8], text: &str) -> Option<Vec<u16>> {
    let units: Vec<u16> = text.encode_utf16().collect();
    let glyphs = core_font_host::shape_segment_data(
        data,
        &[],
        &units,
        &core_font_host::ShapingOptions::default(),
    )?;
    Some(glyphs.iter().map(|glyph| glyph.id).collect())
}

fn glyph_outline(
    data: &[u8],
    variations: &[(String, f64)],
    glyph: u16,
) -> Option<core_editor::e10::GlyphOutline> {
    let commands = core_font_host::glyph_outline_data(data, variations, glyph)?;
    Some(core_editor::e10::GlyphOutline {
        upem: core_font_host::font_units_per_em_data(data),
        commands: commands
            .into_iter()
            .map(|command| core_editor::e10::GlyphCommand {
                kind: command.kind,
                coords: command.coords,
                count: command.count,
            })
            .collect(),
    })
}

fn configure_icons() -> Result<(), String> {
    let root = std::env::var_os("PAIRDRAW_RUST_FONT_RESPONSES")
        .filter(|value| !value.is_empty())
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| {
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../parity/fonts/responses")
        });
    core_font_host::FontHost::configure_recorded_web_fonts(root)?;
    core_editor::e10::set_material_symbols_hooks(shape_text, glyph_outline);
    Ok(())
}

pub async fn run_editor_e10_script(script: String) -> Result<String, String> {
    configure_icons()?;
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

#[cfg(test)]
mod tests {
    use super::run_editor_e10_script;

    fn run(script: &'static str) -> String {
        futures::executor::block_on(run_editor_e10_script(script.to_owned())).expect("script runs")
    }

    /// Two scripts run on different OS threads keep the shared `fontManager` faces, as TS's
    /// process-wide manager does; the second reads the face the first loaded.
    #[test]
    fn shared_font_state_survives_threads() {
        let loader = run(
            r#"[{"op":"editorCreate"},{"op":"toolsCreate"},{"op":"createNode","type":"TEXT","parent":"0:2","overrides":{"name":"Loader","text":"Load Inter Regular","width":20,"height":10}},{"op":"toolRun","name":"set_text","args":{"id":"0:3","text":"Load Inter Regular"}}]"#,
        );
        assert!(
            loader.contains(r#""text":"Load Inter Regular""#),
            "{loader}"
        );
        let reader = std::thread::spawn(|| {
            run(
                r#"[{"op":"editorCreate"},{"op":"toolsCreate"},{"op":"createNode","type":"TEXT","parent":"0:2","overrides":{"name":"T","text":"Hi","fontFamily":"Inter","fontWeight":400,"width":80,"height":20}},{"op":"toolRun","name":"get_font_status"}]"#,
            )
        })
        .join()
        .expect("reader thread");
        assert!(
            reader.contains(r#""status":"available""#),
            "the loaded Inter face did not survive the thread: {reader}"
        );
    }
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
