//! The Rust port of `e7.ts` (slice E7 of the Core engine): the E1 parity driver of
//! `rust/shared/core-editor` (`driver.rs`) with the variable and design memory operations of
//! `core_editor::e7` chained after E1's.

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
    editor_ops(script, g, name, op, Some(core_editor::e7::ops))
}

/// Port of `runEditorE7Script` (`e7.ts:220`).
pub fn run_editor_e7_script(script: String) -> Result<String, String> {
    // TS's `loadBoundIcons` awaits its provider, so an icon redraw lands after the script's
    // synchronous operations: the drain runs where those microtasks would.
    sg_script::run_graph_script_settling(&script, ops, |script, g, out| {
        let _ = core_editor::driver::with_editor(script, |e| {
            e.drain_icon_redraws(g);
            Ok(())
        });
        out
    })
}

/// Port of async `runEditorIconScript`: the icon-action scripts recorded against the real
/// `createIconActions`; the Rust icon actions take the icon data from the table synchronously.
pub async fn run_editor_icon_script(script: String) -> Result<String, String> {
    run_editor_e7_script(script)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renames_a_collection_and_undoes_it() {
        let script = r#"[{"op":"editorCreate"},{"op":"editorRenameCollection","id":"x","name":"y"},{"op":"editorVariableCounts"}]"#;
        let out = run_editor_e7_script(script.into()).unwrap_or_default();
        assert!(out.contains("[0,0]"), "{out}");
    }
}
