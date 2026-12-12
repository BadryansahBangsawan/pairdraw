//! The Rust port of `e3.ts` (slice E3 of the Core engine): the E1 parity driver of
//! `rust/shared/core-editor` (`driver.rs`) with the delete, duplicate, page, viewport, compression
//! and page snapshot operations of `core_editor::e3` chained after E1's.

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
    editor_ops(script, g, name, op, Some(core_editor::e3::ops))
}

/// The id session the `.pen` reader and a staged HTML paste mint in (`pen/graph.ts`).
const PEN_ID_SESSION: u64 = 2;

/// Port of `runEditorE3Script` (`e3.ts:251`).
pub fn run_editor_e3_script(script: String) -> Result<String, String> {
    pen::read::reset_script_state(PEN_ID_SESSION);
    core_editor::e3::reset_canonical_unknown_key();
    let out = sg_script::run_graph_script_with(&script, ops)?;
    // `runGraphScriptWith` throws while it encodes the final graph, past its per-op catch.
    if core_editor::e3::take_canonical_unknown_key() {
        return Err("canonical: unknown key".to_owned());
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adds_a_page_and_undoes_it() {
        let script =
            r#"[{"op":"editorCreate"},{"op":"addPage"},{"op":"undoAction"},{"op":"editorState"}]"#;
        let out = run_editor_e3_script(script.into()).unwrap_or_default();
        assert!(out.contains(r#""currentPageId":"0:2""#), "{out}");
        assert!(out.contains(r#""redoLabel":"Add page""#), "{out}");
    }
}
