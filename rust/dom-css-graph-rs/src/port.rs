//! The Rust port of `graph.ts`: the shared S1 interpreter of `rust/shared/sg-script` with the
//! dom-css export ops of `rust/shared/dom-css-graph`, chained with the S4 and S6 operations of
//! `rust/shared/sg-instance-ops` and the variable operations of `rust/shared/sg-variable-ops`.

#![forbid(unsafe_code)]

use scene_graph::scene::Graph;
use sg_script::{Op, Script};

fn ops(
    script: &mut Script,
    g: &mut Graph,
    name: &str,
    op: Op<'_>,
) -> Option<Result<String, String>> {
    dom_css_graph::dom_css_ops(script, g, name, op)
        .or_else(|| {
            (name == "backgroundPaint").then(|| crate::background::background_paint_op(g, op))
        })
        .or_else(|| sg_instance_ops::instance_ops(script, g, name, op))
        .or_else(|| sg_variable_ops::variable_ops(script, g, name, op))
}

/// Port of `runDomCssScript` (`graph.ts`).
pub fn run_dom_css_script(script: String) -> Result<String, String> {
    sg_script::run_graph_script_with(&script, ops)
}
