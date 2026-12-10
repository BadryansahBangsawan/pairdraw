//! The Rust port of `core.ts`: `runGraphScript` is the shared interpreter of
//! `rust/shared/sg-script` with no extra ops, as `core.ts` runs `runGraphScriptWith` with none.

#![forbid(unsafe_code)]

/// Port of `runGraphScript` (`core.ts`).
pub fn run_graph_script(script: String) -> Result<String, String> {
    sg_script::run_graph_script(&script)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_a_script_that_is_not_a_list() {
        assert_eq!(
            run_graph_script("{}".into()),
            Ok(r#"{"error":"script is not a JSON list"}"#.to_owned())
        );
    }

    #[test]
    fn runs_an_empty_script() {
        let out = run_graph_script("[]".into()).unwrap_or_default();
        assert!(out.starts_with(
            r#"{"results":[],"events":[],"rootId":"0:1","state":{"positionPreviewVersion":0"#
        ));
    }

    #[test]
    fn records_a_created_node_and_its_parent_change() {
        let out = run_graph_script(
            r#"[{"op":"createNode","type":"FRAME","parent":"0:2","overrides":{"x":5}}]"#.into(),
        )
        .unwrap_or_default();
        assert!(out.contains(r#"{"ok":"0:3"}"#));
        assert!(out.contains(r#"["recorder","before","","#));
        assert!(out.contains(r#"["main","created","",{"#));
    }

    #[test]
    fn a_nested_error_ends_its_scope() {
        let out = run_graph_script(
            r#"[{"op":"withLayoutMutations","ops":[{"op":"throw","message":"stop"},{"op":"getPages"}]}]"#
                .into(),
        )
        .unwrap_or_default();
        assert!(out.starts_with(r#"{"results":[{"error":"Error: stop"},{"error":"Error: stop"}]"#));
    }
}
