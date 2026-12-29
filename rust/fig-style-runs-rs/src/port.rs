//! The Rust port of `rust/parity/fig/style/runs/driver.ts`: a thin layer over `rust/shared/fig-style-runs`.

#![forbid(unsafe_code)]

use serde_json::Value;

use crate::js;

/// Port of `importStyleRunsWith` (`rust/parity/fig/style/runs/driver.ts:14`).
pub fn import_style_runs_with(nc: Value, colors: Option<Value>) -> Result<Vec<Value>, String> {
    let colors = colors.unwrap_or_else(js::undefined);
    match fig_style_runs::import_style_runs(&nc, &colors)? {
        Value::Array(runs) => Ok(runs),
        other => Err(format!("importStyleRuns returned {other}")),
    }
}

/// Port of `textRunVariableBindingsOf` (`rust/parity/fig/style/runs/driver.ts:19`).
pub fn text_run_variable_bindings_of(r#override: Value) -> Result<Value, String> {
    fig_style_runs::text_run_variable_bindings(&r#override)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn runs_of_a_text_with_one_styled_range() {
        let nc = json!({ "textData": { "characters": "abc", "characterStyleIDs": [0, 1, 1],
            "styleOverrideTable": [{ "styleID": 1, "fontSize": 20 }] } });
        let runs = import_style_runs_with(nc, None);
        assert_eq!(
            runs,
            Ok(vec![
                json!({ "start": 1, "length": 2, "style": { "fontSize": 20 } })
            ])
        );
    }

    #[test]
    fn bindings_of_nothing_are_empty() {
        let out = text_run_variable_bindings_of(json!({}));
        assert_eq!(
            out,
            Ok(json!({ "boundVariables": {}, "variableBindingScales": {} }))
        );
    }
}
