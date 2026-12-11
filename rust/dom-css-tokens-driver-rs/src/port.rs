//! The Rust port of `rust/parity/dom-css/tokens.ts`: the four css-tree exports of
//! `packages/dom-css/src/tokens/` that an earlier lane kept in TypeScript. The css-tree subset
//! lives in `shared/dom-css-tokens`.

#![forbid(unsafe_code)]

use serde_json::Value;

use dom_css_tokens::{
    mode_condition_key, mode_condition_name, parse_feature_condition, read_custom_properties,
};

/// Port of `parseFeatureCondition` (`tokens.ts`), with `undefined` as JSON null.
pub fn parse_feature_condition_json(css: String) -> Result<Value, String> {
    match parse_feature_condition(&css) {
        Some(feature) => serde_json::to_value(feature).map_err(|error| error.to_string()),
        None => Ok(Value::Null),
    }
}

/// Port of `readCustomProperties` (`tokens.ts`).
pub fn read_custom_properties_json(css: String) -> Result<Value, String> {
    serde_json::to_value(read_custom_properties(&css)).map_err(|error| error.to_string())
}

/// JavaScript truthiness of a JSON value.
fn truthy(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(value) => *value,
        Value::Number(number) => number.as_f64().is_some_and(|number| number != 0.0),
        Value::String(text) => !text.is_empty(),
        Value::Array(_) | Value::Object(_) => true,
    }
}

/// `value.name` (`undefined` for anything that is not an object with that own property).
fn member(value: &Value, key: &str) -> Value {
    match value {
        Value::Object(object) => object.get(key).cloned().unwrap_or(Value::Null),
        _ => Value::Null,
    }
}

/// Port of `modeConditionName` (`tokens.ts`), with `undefined` as JSON null. The source returns
/// `attribute.value` for any truthy attribute, whatever its type; only a falsy one reads a
/// condition.
pub fn mode_condition_name_json(
    condition: String,
    attribute: Option<Value>,
) -> Result<Value, String> {
    let attribute = attribute.unwrap_or(Value::Null);
    if truthy(&attribute) {
        return Ok(member(&attribute, "value"));
    }
    Ok(mode_condition_name(&condition, None).map_or(Value::Null, Value::String))
}

/// Port of `modeConditionKey` (`tokens.ts`).
pub fn mode_condition_key_json(condition: String) -> Result<String, String> {
    Ok(mode_condition_key(&condition))
}
