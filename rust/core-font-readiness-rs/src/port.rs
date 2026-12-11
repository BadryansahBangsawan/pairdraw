//! The Rust port of `font-readiness.ts`: the S1 interpreter of `rust/shared/sg-script` with the
//! `fontReadiness` operation, a call into `rust/shared/core-font-readiness`. The TS awaits the
//! font loads; here the headless loading is bookkeeping, so the port runs synchronously.

#![forbid(unsafe_code)]

use core_font_readiness::font_readiness;
use scene_graph::scene::Graph;
use scene_graph::types::JsString;
use sg_script::read::text_list;
use sg_script::{Op, Script};

fn ops(_: &mut Script, g: &mut Graph, name: &str, op: Op<'_>) -> Option<Result<String, String>> {
    (name == "fontReadiness").then(|| {
        let root_ids: Vec<JsString> = text_list(op, "rootIds")?
            .into_iter()
            .map(|id| JsString(id.encode_utf16().collect()))
            .collect();
        Ok(font_readiness(g, &root_ids)?.codec())
    })
}

/// Port of `runFontReadinessScript` (`font-readiness.ts:44`).
pub async fn run_font_readiness_script(script: String) -> Result<String, String> {
    sg_script::run_graph_script_with(&script, ops)
}
