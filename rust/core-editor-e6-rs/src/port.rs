//! The Rust port of `e6.ts` (slice E6 of the Core engine): the E1 parity driver of
//! `rust/shared/core-editor` (`driver.rs`) with the text editing operations of `core_editor::e6`
//! chained after E1's.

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
    editor_ops(script, g, name, op, Some(core_editor::e6::ops))
}

/// Port of `runEditorE6Script` (`e6.ts:158`).
pub fn run_editor_e6_script(script: String) -> Result<String, String> {
    sg_script::run_graph_script_with(&script, ops)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links_text_and_reads_the_link() {
        let script = r#"[{"op":"editorCreate"},{"op":"createNode","type":"TEXT","parent":"0:2","overrides":{"text":"Hello"}},{"op":"setTextHyperlink","id":"0:3","url":"a.com"},{"op":"getTextHyperlink","id":"0:3"}]"#;
        let out = run_editor_e6_script(script.into()).unwrap_or_default();
        assert!(
            out.contains(r#""link":{"type":"URL","value":"https://a.com"}"#),
            "{out}"
        );
    }

    #[test]
    fn edits_text_in_steps() {
        let script = r#"[{"op":"editorCreate"},{"op":"createNode","type":"TEXT","parent":"0:2","overrides":{"text":"a"}},{"op":"startTextEditing","id":"0:3"},{"op":"captureInEditSnapshot","text":"","cursor":0,"selectionAnchor":null},{"op":"updateTextEditNode","id":"0:3","changes":{"text":"ab"}},{"op":"captureInEditSnapshot","text":"","cursor":0,"selectionAnchor":null},{"op":"undoInEdit"},{"op":"editingTextId"}]"#;
        let out = run_editor_e6_script(script.into()).unwrap_or_default();
        assert!(out.contains(r#"{"ok":true},{"ok":"0:3"}"#), "{out}");
    }
}
