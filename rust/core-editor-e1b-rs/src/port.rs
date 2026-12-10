//! The Rust port of `e1b.ts` (slice E1b of the Core engine): the E1 parity driver of
//! `rust/shared/core-editor` (`driver.rs`), the editor operations chained before the S4/S6 and S3
//! operations on the shared S1 interpreter of `rust/shared/sg-script`.

#![forbid(unsafe_code)]

/// Port of `runEditorE1bScript` (`e1b.ts:10`).
pub fn run_editor_e1b_script(script: String) -> Result<String, String> {
    core_editor::driver::run_editor_script(&script)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plays_and_reads_the_view() {
        let script = r#"[{"op":"editorCreate"},{"op":"setTool","tool":"PEN"},{"op":"startPlay"},{"op":"editorView"}]"#;
        let out = run_editor_e1b_script(script.into()).unwrap_or_default();
        assert!(out.contains(r#""activeTool":"PEN""#), "{out}");
        assert!(
            out.contains(r#""canvasView":{"id":"play","revision":0"#),
            "{out}"
        );
    }
}
