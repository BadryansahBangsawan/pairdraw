//! The Rust port of `graph.ts`: the shared S1 interpreter of `rust/shared/sg-script` with the
//! variable operations of `rust/shared/sg-variable-ops` and the `.pen` operations of
//! `rust/shared/pen`.
//!
//! `readPen` and `writePen` are not ported yet: building a graph from a document writes layer
//! fields in place (`Object.assign(node, ...)` in `packages/pen/src/nodes.ts`), which the Rust
//! `Graph` has no command for. They fail with `Unported: ...` before the graph sees them.

#![forbid(unsafe_code)]

use scene_graph::scene::Graph;
use sg_script::{Op, Script, read};

fn pen_ops(
    script: &mut Script,
    g: &mut Graph,
    name: &str,
    op: Op<'_>,
) -> Option<Result<String, String>> {
    match name {
        "parsePen" => Some(
            read::text(op, "text")
                .and_then(|text| pen::parse_pen_document(&text.0))
                .map(|document| pen::encode(&document)),
        ),
        "readPen" | "writePen" => Some(Err(format!(
            "Unported: {name} needs in-place layer writes the Rust graph does not offer"
        ))),
        _ => sg_variable_ops::variable_ops(script, g, name, op),
    }
}

/// Port of `runPenScript` (`graph.ts:199`).
pub fn run_pen_script(script: String) -> Result<String, String> {
    sg_script::run_graph_script_with(&script, pen_ops)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_a_document_and_reports_a_bad_one() {
        let script =
            r#"[{"op":"parsePen","text":"{\"children\":[]}"},{"op":"parsePen","text":"[]"}]"#;
        let out = run_pen_script(script.into()).unwrap_or_default();
        assert!(
            out.starts_with(r#"{"results":[{"ok":{"children":[]}},{"error":"Error: Not a .pen document: × Invalid key: Expected \"children\" but received undefined\n  → at children"}]"#),
            "{out}"
        );
    }

    #[test]
    fn refuses_the_unported_graph_operations() {
        let out = run_pen_script(r#"[{"op":"writePen"}]"#.into()).unwrap_or_default();
        assert!(
            out.contains(r#"{"error":"Unported: writePen needs"#),
            "{out}"
        );
    }
}
