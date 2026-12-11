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
pub async fn run_editor_e10_script(script: String) -> Result<String, String> {
    core_editor::e10::set_now(Some(0));
    let out = sg_script::run_graph_script_with(&script, ops);
    core_editor::e10::set_now(None);
    out
}
