//! The Rust port of `packages/fig/src/node-change/variable/`: variable consumption entries,
//! linear variable expressions, and the check of a kept unsupported expression.
//!
//! Arguments arrive as structured values of any shape; [`jsv`] does what property reads,
//! spreads and `for...of` do to them, so a malformed record fails, or passes through, where the
//! original does. Lookup tables read own keys only.

#![forbid(unsafe_code)]

// The port lives in the shared `fig-import` crate, where `nodeChangeToProps` calls it too.
use serde_json::Value;

use crate::js;

pub fn references_variable(data_type: Option<String>) -> Result<bool, String> {
    fig_import::variable::references_variable(data_type)
}

pub fn variable_consumption_entries(node: Value) -> Result<Vec<Value>, String> {
    fig_import::variable::variable_consumption_entries(&node)
}

pub fn merge_variable_consumption_maps(base: Value, patch: Value) -> Result<Value, String> {
    fig_import::variable::merge_variable_consumption_maps(&base, &patch)
}

pub fn linear_variable_expression(
    data: Option<Value>,
    depth: Option<f64>,
) -> Result<Option<Value>, String> {
    fig_import::variable::linear_variable_expression(data, depth)
}

pub fn resolve_variable_consumption_entry(entry: Value) -> Result<Option<Value>, String> {
    fig_import::variable::resolve_variable_consumption_entry(entry)
}

pub fn unsupported_expression_data(raw: Value) -> Result<Value, String> {
    fig_import::variable::unsupported_expression_data(raw)
}

/// Port of `numericVariableAssignmentScales` (`packages/fig/src/node-change/variable/bindings.ts:353`).
pub fn numeric_variable_assignment_scales(layout_scale: Option<f64>) -> Result<Value, String> {
    let scale = layout_scale.unwrap_or(1.0);
    Ok(Value::Object(
        fig_import::scales::numeric_variable_assignment_scales(scale),
    ))
}

/// Port of `numericVariableBindingScales` (`packages/fig/src/node-change/variable/bindings.ts:363`).
pub fn numeric_variable_binding_scales(
    bindings: Value,
    layout_scale: f64,
    declaration_scales: Value,
) -> Result<Value, String> {
    if bindings.is_null() || js::is_undefined(&bindings) {
        return Err("TypeError: Cannot convert undefined or null to object".into());
    }
    let decl_ref = if js::is_undefined(&declaration_scales) {
        None
    } else {
        Some(&declaration_scales)
    };
    let out = fig_import::scales::numeric_variable_binding_scales(
        Some(&bindings),
        layout_scale,
        decl_ref,
    );
    if declaration_scales.is_null()
        && let Some(field) = out.keys().next()
    {
        return Err(format!(
            "TypeError: Cannot read properties of null (reading '{field}')"
        ));
    }
    Ok(Value::Object(out))
}

/// Port of `sourceVariableBindingScales` (`packages/fig/src/node-change/variable/bindings.ts:338`).
pub fn source_variable_binding_scales(source: Value) -> Result<Value, String> {
    fig_import::plugin_data_keep::source_variable_binding_scales(source)
}

/// Port of `pluginDataNodeChange` (`packages/fig/src/node-change/variable/metadata.ts:100`).
pub fn plugin_data_node_change(plugin_data: Option<Value>) -> Result<Value, String> {
    fig_import::plugin_data_keep::plugin_data_node_change(plugin_data)
}

/// Port of `withoutTokenPluginData` (`packages/fig/src/node-change/variable/token.ts:24`).
pub fn without_token_plugin_data(plugin_data: Value) -> Result<Vec<Value>, String> {
    fig_import::plugin_data_keep::without_token_plugin_data(plugin_data)
}

/// Port of `readModeConditions` (`packages/fig/src/node-change/variable/token.ts:55`).
pub fn read_mode_conditions(nc: Value) -> Result<Value, String> {
    fig_import::plugin_data_keep::read_mode_conditions(nc)
}

/// Port of `readModeAttribute` (`packages/fig/src/node-change/variable/token.ts:59`).
pub fn read_mode_attribute(nc: Value) -> Result<Value, String> {
    fig_import::plugin_data_keep::read_mode_attribute(nc)
}

/// Port of `modeAttributePluginData` (`packages/fig/src/node-change/variable/token.ts:63`).
pub fn mode_attribute_plugin_data(collection: Value) -> Result<Value, String> {
    fig_import::plugin_data_keep::mode_attribute_plugin_data(collection)
}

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
