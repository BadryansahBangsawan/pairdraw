//! The Rust port of `e2.ts` (slice E2 of the Core engine): auto layout on taffy
//! (`rust/shared/core-editor/src/layout`), its operations chained after the E1 editor operations
//! and before the S4/S6 and S3 ones on the shared S1 interpreter of `rust/shared/sg-script`.

#![forbid(unsafe_code)]

use scene_graph::scene::Graph;
use sg_script::{Op, Script};

fn ops(
    script: &mut Script,
    g: &mut Graph,
    name: &str,
    op: Op<'_>,
) -> Option<Result<String, String>> {
    core_editor::driver::editor_ops(script, g, name, op, Some(core_editor::layout::ops))
}

/// Port of `runEditorE2Script` (`e2.ts:64`).
pub fn run_editor_e2_script(script: String) -> Result<String, String> {
    sg_script::run_graph_script_with(&script, ops)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lays_out_a_row() {
        let script = r#"[{"op":"editorCreate"},{"op":"createNode","type":"FRAME","parent":"0:2","overrides":{"width":100,"height":50,"layoutMode":"HORIZONTAL","itemSpacing":10,"paddingLeft":5}},{"op":"createNode","type":"RECTANGLE","parent":"0:3","overrides":{"width":20,"height":10}},{"op":"createNode","type":"RECTANGLE","parent":"0:3","overrides":{"width":30,"height":15,"layoutGrow":1}},{"op":"runLayoutForNode","id":"0:3"},{"op":"getNode","id":"0:5"}]"#;
        let out = run_editor_e2_script(script.into()).unwrap_or_default();
        assert!(out.contains(r#""x":35"#), "{out}");
        assert!(out.contains(r#""width":65"#), "{out}");
    }
}
