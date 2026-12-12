//! The Rust port of `e9.ts` (slice E9a of the Core engine): the E1 parity driver of
//! `rust/shared/core-editor` (`driver.rs`) with the document IO operations of `core_editor::e9`
//! chained after E1's.

#![forbid(unsafe_code)]

use core_editor::driver::editor_ops;
use scene_graph::scene::Graph;
use sg_script::{Op, Script};

/// The id session the reader's `generateId()` calls mint in (`e9.ts`).
const PEN_ID_SESSION: u64 = 2;

fn ops(
    script: &mut Script,
    g: &mut Graph,
    name: &str,
    op: Op<'_>,
) -> Option<Result<String, String>> {
    editor_ops(script, g, name, op, Some(core_editor::e9::ops))
}

/// Port of `runEditorE9Script` (`e9.ts`).
pub fn run_editor_e9_script(script: String) -> Result<String, String> {
    pen::read::reset_script_state(PEN_ID_SESSION);
    core_editor::e9::reset_files();
    core_editor::e9::reset_deferred_reads();
    sg_script::run_graph_script_settling(&script, ops, |script, _, out| {
        core_editor::e9::settle_deferred_reads(script, out)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_a_reader_by_extension() {
        let script = r#"[{"op":"editorCreate"},{"op":"ioFind","kind":"reader","name":"a.FIG"}]"#;
        let out = run_editor_e9_script(script.into()).unwrap_or_default();
        assert!(out.contains(r#"{"ok":"fig"}"#), "{out}");
    }
}
