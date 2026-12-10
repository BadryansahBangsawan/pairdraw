//! The Rust port of `instances.ts` (slices S4 and S6): the shared S1 interpreter of
//! `rust/shared/sg-script` with the instance operations of `rust/shared/sg-instance-ops`, then the
//! variable operations of `rust/shared/sg-variable-ops`.

#![forbid(unsafe_code)]

use scene_graph::scene::Graph;
pub use sg_instance_ops::instance_ops;
use sg_script::{Op, Script};

/// The S4 and S6 operations, then S3; `None` leaves the op to S1.
fn ops(
    script: &mut Script,
    g: &mut Graph,
    name: &str,
    op: Op<'_>,
) -> Option<Result<String, String>> {
    instance_ops(script, g, name, op).or_else(|| sg_variable_ops::variable_ops(script, g, name, op))
}

/// Port of `runInstancesScript` (`instances.ts:485`).
pub fn run_instances_script(script: String) -> Result<String, String> {
    sg_script::run_graph_script_with(&script, ops)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn creates_and_syncs_an_instance() {
        let script = r#"[{"op":"createNode","type":"COMPONENT","parent":"0:2","overrides":{"name":"Btn"}},{"op":"createNode","type":"RECTANGLE","parent":"0:3"},{"op":"createInstance","componentId":"0:3","parent":"0:2"},{"op":"getInstances","componentId":"0:3"},{"op":"syncInstances","componentId":"0:3"}]"#;
        let out = run_instances_script(script.into()).unwrap_or_default();
        assert!(
            out.starts_with(r#"{"results":[{"ok":"0:3"},{"ok":"0:4"},{"ok":"0:5"},{"ok":["0:5"]},{"ok":{"$undefined":true}}]"#),
            "{out}"
        );
    }
}
