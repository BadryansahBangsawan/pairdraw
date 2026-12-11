//! The Rust port of `overlaps.ts`: the S1 interpreter of `rust/shared/sg-script` with the
//! `computeOverlaps` operation, a call into `rust/shared/core-overlaps-graph`.

#![forbid(unsafe_code)]

use core_overlaps_graph::{OverlapArgs, compute_overlaps};
use scene_graph::scene::Graph;
use sg_script::read::{optional_bool, optional_num, optional_text};
use sg_script::{Op, Script};

/// `overlapArgs(op)`: the strings, then the numbers, then the booleans, as the TS reads them.
fn overlap_args(op: Op<'_>) -> Result<OverlapArgs, String> {
    let scope = optional_text(op, "scope")?;
    let category = optional_text(op, "category")?;
    let severity = optional_text(op, "severity")?;
    let page = optional_text(op, "page")?;
    let page_id = optional_text(op, "page_id")?;
    let type_ = optional_text(op, "type")?;
    let min_area = optional_num(op, "min_area")?;
    let min_ratio = optional_num(op, "min_ratio")?;
    let limit = optional_num(op, "limit")?;
    let include_hidden = optional_bool(op, "include_hidden")?;
    let include_locked = optional_bool(op, "include_locked")?;
    let include_absolute = optional_bool(op, "include_absolute")?;
    Ok(OverlapArgs {
        scope,
        category,
        severity,
        min_area,
        min_ratio,
        include_hidden,
        include_locked,
        include_absolute,
        limit,
        page,
        page_id,
        type_,
    })
}

fn ops(_: &mut Script, g: &mut Graph, name: &str, op: Op<'_>) -> Option<Result<String, String>> {
    (name == "computeOverlaps").then(|| {
        let args = overlap_args(op)?;
        Ok(compute_overlaps(g, &args)?.codec())
    })
}

/// Port of `runOverlapsScript` (`overlaps.ts:52`).
pub fn run_overlaps_script(script: String) -> Result<String, String> {
    sg_script::run_graph_script_with(&script, ops)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_an_overlap() {
        let script = r#"[{"op":"createNode","type":"RECTANGLE","parent":"0:2","overrides":{"x":0,"y":0,"width":10,"height":10}},{"op":"createNode","type":"RECTANGLE","parent":"0:2","overrides":{"x":5,"y":5,"width":10,"height":10}},{"op":"computeOverlaps"}]"#;
        let out = run_overlaps_script(script.into()).unwrap_or_default();
        assert!(out.contains(r#""overlapCount":1"#), "{out}");
        assert!(out.contains(r#""area":25"#), "{out}");
    }
}
