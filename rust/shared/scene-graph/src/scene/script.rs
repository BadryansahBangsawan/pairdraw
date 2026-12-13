//! A SCRIPT node's program: `script/schema.ts` (the stored source and its `@input` values).

use js_value::{JsObject, JsValue};

use super::plugin_data::schema::{self, Obj};

/// `SCRIPT_MAX_SOURCE_LENGTH` (`schema.ts:7`).
pub const SCRIPT_MAX_SOURCE_LENGTH: usize = 256_000;

/// `finiteChannelSchema` (`schema.ts:13`): `v.pipe(v.number(), v.finite())`.
fn finite_channel(value: &JsValue) -> Option<JsValue> {
    schema::finite(value).map(|_| value.clone())
}

/// `scriptInputValueSchema` (`schema.ts:15`): text, a finite number, a switch, or a color.
fn input_value(value: &JsValue) -> Option<JsValue> {
    match value {
        JsValue::String(_) | JsValue::Bool(_) => Some(value.clone()),
        JsValue::Number(number) if number.is_finite() => Some(value.clone()),
        JsValue::Object(_) => Obj::new(value)?
            .req("r", finite_channel)?
            .req("g", finite_channel)?
            .req("b", finite_channel)?
            .req("a", finite_channel)?
            .end(),
        _ => None,
    }
}

fn source(value: &JsValue) -> Option<JsValue> {
    let text = schema::string(value)?;
    (!text.is_empty() && text.len() <= SCRIPT_MAX_SOURCE_LENGTH).then(|| value.clone())
}

fn non_empty_text(value: &JsValue) -> Option<JsValue> {
    schema::non_empty(value)
}

/// `scriptNodeSchema` (`schema.ts:27`): the program a SCRIPT node carries.
pub fn script_node_schema(value: &JsValue) -> Option<JsValue> {
    Obj::new(value)?
        .req("version", |v| {
            matches!(v, JsValue::Number(n) if *n == 1.0).then(|| v.clone())
        })?
        .req("source", source)?
        .opt("inputs", |v| schema::record(v, input_value))?
        .opt("bindings", |v| schema::record(v, non_empty_text))?
        .end()
}

/// The entries an object spread copies: own enumerable properties in JavaScript's order.
fn entries(value: &JsValue) -> Vec<(Vec<u16>, JsValue)> {
    match value {
        JsValue::Object(object) => object
            .iter()
            .map(|(key, value)| (key.to_vec(), value.clone()))
            .collect(),
        JsValue::Array(items) => items
            .iter()
            .enumerate()
            .map(|(index, value)| (index.to_string().encode_utf16().collect(), value.clone()))
            .collect(),
        JsValue::String(units) => units
            .iter()
            .enumerate()
            .map(|(index, unit)| {
                (
                    index.to_string().encode_utf16().collect(),
                    JsValue::String(vec![*unit]),
                )
            })
            .collect(),
        _ => Vec::new(),
    }
}

/// `resolveScriptInputs(data, resolve)` (`schema.ts:45`): `{...data.inputs}` with each bound
/// input's resolved value written over it.
pub fn resolve_script_inputs(
    data: &JsValue,
    resolve: &mut dyn FnMut(&[u16]) -> Option<JsValue>,
) -> JsValue {
    let mut values = JsObject::new();
    if let Some(inputs) = schema::member(data, "inputs") {
        for (key, value) in entries(inputs) {
            values.insert(&key, value);
        }
    }
    if let Some(bindings) = schema::member(data, "bindings") {
        for (name, variable) in entries(bindings) {
            let JsValue::String(variable) = variable else {
                continue;
            };
            if let Some(resolved) = resolve(&variable) {
                values.insert(&name, resolved);
            }
        }
    }
    JsValue::Object(values)
}

/// `scriptInputAccepts(kind, value)` (`schema.ts:59`): whether a variable's value fills the
/// input control of `kind`.
pub fn script_input_accepts(kind: &JsValue, value: &JsValue) -> Result<bool, String> {
    let kind = schema::string(kind).unwrap_or_default();
    let is = |name: &str| kind == name.encode_utf16().collect::<Vec<_>>();
    Ok(if is("number") {
        matches!(value, JsValue::Number(_))
    } else if is("string") {
        matches!(value, JsValue::String(_))
    } else if is("boolean") {
        matches!(value, JsValue::Bool(_))
    } else if is("color") {
        match value {
            JsValue::Null => {
                return Err(
                    "TypeError: Cannot use 'in' operator to search for 'r' in null".to_owned(),
                );
            }
            JsValue::Object(object) => object.get("r").is_some(),
            _ => false,
        }
    } else {
        false
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use js_value::JsObject;

    fn text(s: &str) -> JsValue {
        JsValue::string(s)
    }

    #[test]
    fn a_program_needs_version_and_source() {
        let mut node = JsObject::new();
        node.insert("version", JsValue::Number(1.0));
        node.insert("source", text("return <Frame />"));
        let mut out = JsObject::new();
        out.insert("version", JsValue::Number(1.0));
        out.insert("source", text("return <Frame />"));
        assert_eq!(
            script_node_schema(&JsValue::Object(node)),
            Some(JsValue::Object(out))
        );
        let mut bad = JsObject::new();
        bad.insert("version", JsValue::Number(2.0));
        bad.insert("source", text("x"));
        assert_eq!(script_node_schema(&JsValue::Object(bad)), None);
    }

    #[test]
    fn colors_keep_four_finite_channels() {
        let mut input = JsObject::new();
        input.insert("r", JsValue::Number(0.0));
        input.insert("g", JsValue::Number(0.5));
        input.insert("b", JsValue::Number(1.0));
        input.insert("a", JsValue::Number(1.0));
        input.insert("extra", JsValue::Number(2.0));
        let mut expected = JsObject::new();
        expected.insert("r", JsValue::Number(0.0));
        expected.insert("g", JsValue::Number(0.5));
        expected.insert("b", JsValue::Number(1.0));
        expected.insert("a", JsValue::Number(1.0));
        assert_eq!(
            input_value(&JsValue::Object(input)),
            Some(JsValue::Object(expected))
        );
    }

    #[test]
    fn bound_inputs_win() {
        let mut inputs = JsObject::new();
        inputs.insert("gap", JsValue::Number(8.0));
        let mut bindings = JsObject::new();
        bindings.insert("gap", text("v1"));
        let mut data = JsObject::new();
        data.insert("inputs", JsValue::Object(inputs));
        data.insert("bindings", JsValue::Object(bindings));
        let mut resolve = |id: &[u16]| {
            (id == "v1".encode_utf16().collect::<Vec<_>>()).then_some(JsValue::Number(12.0))
        };
        let values = resolve_script_inputs(&JsValue::Object(data), &mut resolve);
        assert_eq!(schema::member(&values, "gap"), Some(&JsValue::Number(12.0)));
    }

    #[test]
    fn a_null_color_throws_as_in_js() {
        assert_eq!(
            script_input_accepts(&text("color"), &JsValue::Null),
            Err("TypeError: Cannot use 'in' operator to search for 'r' in null".to_owned())
        );
        assert_eq!(script_input_accepts(&text("number"), &text("8")), Ok(false));
    }
}
