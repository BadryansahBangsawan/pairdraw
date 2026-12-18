//! The Rust port of `e8.ts` (slice E8 of the Core engine): the E1 parity driver of
//! `rust/shared/core-editor` (`driver.rs`) with Figma's plugin API operations of
//! `core_editor::e8` chained after E1's.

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
    editor_ops(script, g, name, op, Some(core_editor::e8::ops))
}

fn run(script: String) -> Result<String, String> {
    core_editor::e8::share_e8_font_state();
    core_editor::e8::reset_e8_font_state();
    sg_script::run_graph_script_with(&script, ops)
}

/// Port of `runEditorE8Script` (`e8.ts`).
pub async fn run_editor_e8_script(script: String) -> Result<String, String> {
    run(script)
}

/// The synchronous entry the binary wire and the unit tests call.
pub fn run_editor_e8_script_sync(script: String) -> Result<String, String> {
    run(script)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn creates_a_rectangle_through_the_api() {
        let script = r#"[{"op":"editorCreate"},{"op":"figmaCreate"},{"op":"figmaCall","method":"createRectangle"},{"op":"figmaGet","node":"0:3","prop":"width"}]"#;
        let out = run_editor_e8_script_sync(script.into()).unwrap_or_default();
        assert!(
            out.contains(r#"{"ok":{"$node":"0:3"}},{"ok":100}"#),
            "{out}"
        );
    }

    #[test]
    fn needs_the_api_first() {
        let script = r#"[{"op":"editorCreate"},{"op":"figmaGet","prop":"root"}]"#;
        let out = run_editor_e8_script_sync(script.into()).unwrap_or_default();
        assert!(out.contains("no figma api"), "{out}");
    }
}
