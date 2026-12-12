//! The Rust port of `e11.ts` (slice E11 of the Core engine): the assembled editor, every slice's
//! operations on one script's editor (`core_editor::e11::ops`), with the RPC commands and the
//! resource cache.

#![forbid(unsafe_code)]

use scene_graph::scene::Graph;
use sg_script::{Op, Script};

/// The id session the `.pen` reader's `generateId()` calls mint in (`e9.ts`).
const PEN_ID_SESSION: u64 = 2;

fn ops(
    script: &mut Script,
    g: &mut Graph,
    name: &str,
    op: Op<'_>,
) -> Option<Result<String, String>> {
    core_editor::e11::run_op(script, g, name, op)
}

/// Port of `runEditorE11Script` (`e11.ts`).
pub async fn run_editor_e11_script(script: String) -> Result<String, String> {
    pen::read::reset_script_state(PEN_ID_SESSION);
    core_editor::e9::reset_files();
    core_editor::e9::reset_deferred_reads();
    core_editor::e11::reset_script_state();
    sg_script::run_graph_script_settling(&script, ops, |script, _, out| {
        core_editor::e9::settle_deferred_reads(script, out)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(script: &str) -> String {
        futures::executor::block_on(run_editor_e11_script(script.into())).unwrap_or_default()
    }

    #[test]
    fn answers_an_rpc_command() {
        let out = run(r#"[{"op":"editorCreate"},{"op":"rpc","command":"pages"}]"#);
        assert!(out.contains(r#""name":"Page 1","nodes":0"#), "{out}");
    }

    #[test]
    fn evicts_from_the_cache() {
        let out = run(
            r#"[{"op":"cacheCreate","maxEntries":1},{"op":"cacheSet","key":"a","value":"x"},{"op":"cacheSet","key":"b","value":"y"},{"op":"cacheLog"}]"#,
        );
        assert!(out.contains(r#"[["a","x","evict"]]"#), "{out}");
    }
}
