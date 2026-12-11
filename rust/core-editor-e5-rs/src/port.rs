//! The Rust port of `e5.ts` (slice E5 of the Core engine): the E1 parity driver of
//! `rust/shared/core-editor` (`driver.rs`) with the variable and design memory operations of
//! `core_editor::e5` chained after E1's.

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
    editor_ops(script, g, name, op, Some(core_editor::e5::e5_ops))
}

/// Port of `runEditorE5Script` (`e5.ts:257`).
pub fn run_editor_e5_script(script: String) -> Result<String, String> {
    sg_script::run_graph_script_with(&script, ops)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn makes_a_component_of_a_frame() {
        let script = r#"[{"op":"createNode","type":"FRAME","parent":"0:2"},{"op":"editorCreate"}]"#;
        let out = run_editor_e5_script(script.into()).unwrap_or_default();
        assert!(out.contains("results"), "{out}");
    }
}
