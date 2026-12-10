//! The Rust port of `variables.ts` (slice S3): the shared S1 interpreter of `rust/shared/sg-script`
//! with the variable operations of `rust/shared/sg-variable-ops`, on the graph's variable tables in
//! `rust/shared/scene-graph`.

#![forbid(unsafe_code)]

pub use sg_variable_ops::variable_ops;

/// Port of `runVariablesScript` (`variables.ts:338`).
pub fn run_variables_script(script: String) -> Result<String, String> {
    sg_script::run_graph_script_with(&script, variable_ops)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn creates_and_binds_a_color_variable() {
        let script = r#"[{"op":"createCollection","name":"C"},{"op":"createVariable","name":"red","type":"COLOR","collectionId":"0:3","value":{"r":1,"g":0,"b":0,"a":0.5}},{"op":"createNode","type":"RECTANGLE","parent":"0:2","overrides":{"fills":[{"type":"SOLID","color":{"r":0,"g":0,"b":1,"a":1},"opacity":1,"visible":true}]}},{"op":"bindVariable","nodeId":"0:6","field":"fills/0/color","variableId":"0:5"},{"op":"resolveVariable","variableId":"0:5"},{"op":"variablesState"}]"#;
        let out = run_variables_script(script.into()).unwrap_or_default();
        assert!(out.starts_with(r#"{"results":[{"ok":"0:3"},{"ok":"0:5"},{"ok":"0:6"},{"ok":{"$undefined":true}},{"ok":{"a":0.5,"b":0,"g":0,"r":1}}"#), "{out}");
        assert!(
            out.contains(r#""applied":[["0:6",["fills/0/color"]]]"#),
            "{out}"
        );
    }

    #[test]
    fn refuses_an_expression_value() {
        let script = r#"[{"op":"createCollection","name":"C"},{"op":"createVariable","name":"x","type":"FLOAT","collectionId":"0:3","value":{"expression":"FORMULA"}},{"op":"nope"}]"#;
        let out = run_variables_script(script.into()).unwrap_or_default();
        assert!(out.starts_with(r#"{"results":[{"ok":"0:3"},{"error":"InvalidVariable: (value): expected VariableValue"},{"error":"InvalidOp: unknown operation"}]"#), "{out}");
    }
}
