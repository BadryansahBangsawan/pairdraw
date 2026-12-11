//! The Rust port of `twirl.ts`: `twirl` and `convert` over `rust/shared/twirlwind`.

#![forbid(unsafe_code)]

use js_out::V;
use serde_json::Value;
use twirlwind::{
    ColorMatch, Compression, Converted, Declaration, Multipliers, Options, Sort, convert, twirl,
};

/// `String(value)` for the values a script's `fn` can hold.
fn js_string(value: Option<&Value>) -> String {
    match value {
        None => "undefined".to_owned(),
        Some(Value::String(text)) => text.clone(),
        Some(Value::Number(number)) => number
            .as_f64()
            .map(js_json::number_to_string)
            .unwrap_or_else(|| number.to_string()),
        Some(Value::Bool(true)) => "true".to_owned(),
        Some(Value::Bool(false)) => "false".to_owned(),
        Some(Value::Null) => "null".to_owned(),
        Some(Value::Array(items)) => items
            .iter()
            .map(|item| js_string(Some(item)))
            .collect::<Vec<_>>()
            .join(","),
        Some(Value::Object(_)) => "[object Object]".to_owned(),
    }
}

fn invalid(message: impl Into<String>) -> String {
    format!("InvalidOp: {}", message.into())
}

fn object<'a>(value: &'a Value, what: &str) -> Result<&'a serde_json::Map<String, Value>, String> {
    value
        .as_object()
        .ok_or_else(|| invalid(format!("{what} must be an object")))
}

fn text_member(value: &serde_json::Map<String, Value>, key: &str) -> Result<String, String> {
    value
        .get(key)
        .and_then(Value::as_str)
        .map(str::to_owned)
        .ok_or_else(|| invalid(format!("\"{key}\" must be a string")))
}

fn bool_member(value: &serde_json::Map<String, Value>, key: &str) -> Result<bool, String> {
    value
        .get(key)
        .and_then(Value::as_bool)
        .ok_or_else(|| invalid(format!("\"{key}\" must be a boolean")))
}

fn enum_member<T: Copy>(
    value: &serde_json::Map<String, Value>,
    key: &str,
    choices: &[(&str, T)],
) -> Result<Option<T>, String> {
    let Some(item) = value.get(key) else {
        return Ok(None);
    };
    let Some(text) = item.as_str() else {
        return Err(invalid(choices_text(key, choices)));
    };
    choices
        .iter()
        .find(|(name, _)| *name == text)
        .map(|(_, choice)| Some(*choice))
        .ok_or_else(|| invalid(choices_text(key, choices)))
}

fn choices_text<T>(key: &str, choices: &[(&str, T)]) -> String {
    let names: Vec<&str> = choices.iter().map(|(name, _)| *name).collect();
    format!("\"{key}\" must be {}", names.join(" or "))
}

fn options_of(op: &serde_json::Map<String, Value>) -> Result<Options, String> {
    let mut options = Options::default();
    let Some(raw) = op.get("options") else {
        return Ok(options);
    };
    let value = object(raw, "\"options\"")?;
    if let Some(theme_value) = value.get("theme") {
        let theme = object(theme_value, "\"theme\"")?;
        if let Some(colors_value) = theme.get("colors") {
            let colors = object(colors_value, "\"colors\"")?;
            for (key, color) in colors {
                let Some(color) = color.as_str() else {
                    return Err(invalid("\"colors\" values must be text"));
                };
                options.theme_colors.push((key.clone(), color.to_owned()));
            }
        }
        if let Some(variables_value) = theme.get("variables") {
            let Some(variables) = variables_value.as_array() else {
                return Err(invalid("\"variables\" must be a list of strings"));
            };
            for variable in variables {
                let Some(variable) = variable.as_str() else {
                    return Err(invalid("\"variables\" must be a list of strings"));
                };
                options.theme_variables.push(variable.to_owned());
            }
        }
    }
    if value.contains_key("allowArbitraryValues") {
        options.allow_arbitrary_values = Some(bool_member(value, "allowArbitraryValues")?);
    }
    if value.contains_key("allowArbitraryProperties") {
        options.allow_arbitrary_properties = Some(bool_member(value, "allowArbitraryProperties")?);
    }
    if value.contains_key("compression") {
        options.compression = enum_member(
            value,
            "compression",
            &[("safe", Compression::Safe), ("none", Compression::None)],
        )?;
    }
    if value.contains_key("sort") {
        options.sort = enum_member(
            value,
            "sort",
            &[("grouped", Sort::Grouped), ("input", Sort::Input)],
        )?;
    }
    if value.contains_key("colorMatch") {
        options.color_match = enum_member(
            value,
            "colorMatch",
            &[("exact", ColorMatch::Exact), ("none", ColorMatch::None)],
        )?;
    }
    if value.contains_key("numericMultipliers") {
        options.numeric_multipliers = enum_member(
            value,
            "numericMultipliers",
            &[("integer", Multipliers::Integer), ("all", Multipliers::All)],
        )?;
    }
    Ok(options)
}

fn str_value(text: &str) -> V {
    V::Str(text.encode_utf16().collect())
}

fn declaration_value(declaration: &Declaration) -> V {
    V::Obj(vec![
        ("property", str_value(&declaration.property)),
        ("value", str_value(&declaration.value)),
        ("important", V::Bool(declaration.important)),
        (
            "variants",
            V::Arr(
                declaration
                    .variants
                    .iter()
                    .map(|variant| str_value(variant))
                    .collect(),
            ),
        ),
    ])
}

fn converted_value(converted: &Converted) -> V {
    V::Obj(vec![
        ("property", str_value(&converted.property)),
        ("value", str_value(&converted.value)),
        ("important", V::Bool(converted.important)),
        (
            "variants",
            V::Arr(
                converted
                    .variants
                    .iter()
                    .map(|variant| str_value(variant))
                    .collect(),
            ),
        ),
        ("className", str_value(&converted.class_name)),
        ("kind", str_value(converted.kind.as_str())),
    ])
}

fn converted_list(items: &[Converted]) -> V {
    V::Arr(items.iter().map(converted_value).collect())
}

pub fn run_twirl_script(script: String) -> Result<String, String> {
    let value: Value =
        serde_json::from_str(&script).map_err(|_| invalid("the script must be an object"))?;
    let op = object(&value, "the script")?;
    let css = text_member(op, "css")?;
    let options = options_of(op)?;
    let name = match op.get("fn").and_then(Value::as_str) {
        Some(name) => name,
        None => {
            return Err(invalid(format!(
                "unknown fn \"{}\"",
                js_string(op.get("fn"))
            )));
        }
    };
    match name {
        "twirl" => Ok(str_value(&twirl(&css, &options)).json()),
        "convert" => {
            let result = convert(&css, &options);
            Ok(V::Obj(vec![
                ("className", str_value(&result.class_name)),
                (
                    "classes",
                    V::Arr(
                        result
                            .classes
                            .iter()
                            .map(|item| str_value(&item.class_name))
                            .collect(),
                    ),
                ),
                ("exact", converted_list(&result.exact)),
                ("arbitrary", converted_list(&result.arbitrary)),
                (
                    "unmatched",
                    V::Arr(result.unmatched.iter().map(declaration_value).collect()),
                ),
            ])
            .json())
        }
        other => Err(invalid(format!("unknown fn \"{other}\""))),
    }
}
