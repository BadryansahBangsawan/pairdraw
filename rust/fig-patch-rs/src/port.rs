//! Rust port of `rust/parity/core-engine/fig-patch.ts`.

use scene_graph::scene::Graph;
use sg_script::{Op, Script};

fn ops(
    script: &mut Script,
    _g: &mut Graph,
    name: &str,
    op: Op<'_>,
) -> Option<Result<String, String>> {
    Some(match name {
        "figFile" => core_fig_patch::io_util::store_file(op),
        "figOpenPatchable" => core_fig_patch::patch::open_patchable(op),
        "figPatchEdit" => core_fig_patch::patch::edit_patchable(script, op),
        "figPatchSave" => core_fig_patch::patch::save_patchable(script, op),
        "figRecordPatch" => core_fig_patch::patch::record_patch_op(op),
        _ => return None,
    })
}

pub fn run_fig_patch_script(script: String) -> Result<String, String> {
    core_fig_patch::io_util::reset_files();
    core_fig_patch::patch::reset_patchable();
    fig_session::reset_generated_ids();
    sg_script::run_graph_script_with(&script, ops)
}
