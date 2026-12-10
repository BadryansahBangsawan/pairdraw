//! The Rust port of `packages/fig/src/node-change/variable/`: variable consumption entries,
//! linear variable expressions, and the check of a kept unsupported expression.
//!
//! Arguments arrive as structured values of any shape; [`jsv`] does what property reads,
//! spreads and `for...of` do to them, so a malformed record fails, or passes through, where the
//! original does. Lookup tables read own keys only.

#![forbid(unsafe_code)]

// The port lives in the shared `fig-import` crate, where `nodeChangeToProps` calls it too.
pub use fig_import::variable::*;

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn multiplies_one_alias() {
        let alias = json!({ "guid": { "sessionID": 1, "localID": 2 } });
        let data = json!({
            "dataType": "EXPRESSION",
            "value": { "expressionValue": { "expressionFunction": "MULTIPLY", "expressionArguments": [
                { "value": { "floatValue": 2 } },
                { "value": { "alias": alias } }
            ] } }
        });
        assert_eq!(
            linear_variable_expression(Some(data), None),
            Ok(Some(json!({ "multiplier": 2, "reference": alias })))
        );
        let deep = linear_variable_expression(None, Some(65.0));
        assert!(deep.is_err());
    }

    #[test]
    fn keeps_the_last_entry_per_field() {
        let node = json!({
            "variableConsumptionMap": { "entries": [{ "variableField": "WIDTH", "a": 1 }, { "b": 2 }] },
            "parameterConsumptionMap": { "entries": [{ "variableField": "WIDTH", "a": 3 }] }
        });
        assert_eq!(
            variable_consumption_entries(node),
            Ok(vec![
                json!({ "b": 2 }),
                json!({ "variableField": "WIDTH", "a": 3 })
            ])
        );
        assert!(variable_consumption_entries(json!({ "parameterConsumptionMap": [] })).is_err());
    }

    #[test]
    fn checks_unsupported_expressions() {
        let raw = json!({ "dataType": "EXPRESSION", "x": 1, "value": { "expressionValue": { "expressionFunction": "K" } } });
        assert_eq!(unsupported_expression_data(raw.clone()), Ok(raw));
        assert!(unsupported_expression_data(json!({ "dataType": "FLOAT" })).is_err());
        assert!(unsupported_expression_data(json!(0)).is_err());
    }
}
