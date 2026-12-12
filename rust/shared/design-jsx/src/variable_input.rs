//! `isVariableInput` from `packages/design-jsx/src/variables/index.ts`: whether a value can be a
//! variable's value. The TS check also accepts a `designVar()` handle, an object keyed by a
//! symbol; the wire cannot carry symbols, and the native app holds a handle as its own Rust type,
//! so [`VariableInput::Handle`] is that check and [`VariableInput::Literal`] covers everything a
//! script's literal data reaches: a string, number or boolean, or a plain `{ r, g, b, a }` colour.

#![forbid(unsafe_code)]

use js_value::JsValue;

/// A value in a variable's place: a handle the app holds, or a literal the wire carries.
pub enum VariableInput<'a> {
    /// A `designVar()`/`designMode()` handle, which the app keeps as its own type.
    Handle,
    /// A literal value, as the bindings decode one.
    Literal(&'a JsValue),
}

/// The colour channels a literal colour has, each a number as `typeof` reads it.
const CHANNELS: [&str; 4] = ["r", "g", "b", "a"];

/// Whether the value can be a variable's value.
#[must_use]
pub fn is_variable_input(input: VariableInput<'_>) -> bool {
    match input {
        VariableInput::Handle => true,
        VariableInput::Literal(value) => match value {
            JsValue::String(_) | JsValue::Number(_) | JsValue::Bool(_) => true,
            JsValue::Object(object) => CHANNELS.iter().all(|channel| {
                object
                    .get(*channel)
                    .is_some_and(|value| matches!(value, JsValue::Number(_)))
            }),
            _ => false,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use js_value::from_marker_json;

    fn literal(text: &str) -> JsValue {
        from_marker_json(text).expect("a value")
    }

    #[test]
    fn takes_scalars_and_colours() {
        for text in [
            "\"red\"",
            "0",
            "1.5",
            "true",
            "false",
            "{\"r\":0,\"g\":1,\"b\":0,\"a\":1}",
            "{\"r\":0.5,\"g\":0,\"b\":1,\"a\":1,\"extra\":true}",
        ] {
            assert!(
                is_variable_input(VariableInput::Literal(&literal(text))),
                "{text}"
            );
        }
        assert!(is_variable_input(VariableInput::Handle));
    }

    #[test]
    fn refuses_the_rest() {
        for text in [
            "{\"$undefined\":true}",
            "null",
            "[]",
            "{}",
            "{\"r\":0,\"g\":0,\"b\":0}",
            "{\"r\":0,\"g\":0,\"b\":0,\"a\":\"1\"}",
            "{\"name\":\"x\"}",
            "{\"$date\":\"1970-01-01T00:00:00.000Z\"}",
        ] {
            assert!(
                !is_variable_input(VariableInput::Literal(&literal(text))),
                "{text}"
            );
        }
        // A NaN number still counts: `typeof NaN` is `number`.
        assert!(is_variable_input(VariableInput::Literal(&literal(
            "{\"$num\":\"NaN\"}"
        ))));
    }
}
