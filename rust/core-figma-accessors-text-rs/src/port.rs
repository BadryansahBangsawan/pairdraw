//! The Rust port of `packages/core/src/figma-api/accessors/text/`.
//!
//! Only `messages.ts` takes plain values; every other export takes a `SceneGraph`, a `SceneNode`
//! or proxy internals and stays in TypeScript.

#![forbid(unsafe_code)]

use js_value::{JsValue as V, ops};

fn arg(value: &serde_json::Value) -> Result<V, String> {
    js_value::from_marker_json(&value.to_string())
}

/// Port of `invalid` (`messages.ts:2`): the returned `Error`, as the recording writes it.
pub fn invalid(
    method: String,
    problem: String,
    property: Option<String>,
) -> Result<serde_json::Value, String> {
    let property = property.unwrap_or_else(|| "value".into());
    let message = format!("in {method}: Property \"{property}\" failed validation: {problem}");
    Ok(serde_json::json!({ "$error": message }))
}

fn received_of(value: &V) -> &'static str {
    match value {
        V::Number(n) if n.is_nan() => "nan",
        V::Array(_) => "array",
        V::Null => "null",
        _ => ops::type_of(value),
    }
}

/// Port of `received` (`messages.ts:6`).
pub fn received(value: serde_json::Value) -> Result<String, String> {
    Ok(received_of(&arg(&value)?).into())
}

/// Port of `numberProblem` (`messages.ts:13`).
pub fn number_problem(
    value: serde_json::Value,
    at: Option<String>,
) -> Result<Option<String>, String> {
    let value = arg(&value)?;
    let at = at.unwrap_or_default();
    Ok(match value {
        V::Number(n) if !n.is_nan() => None,
        V::Undefined => Some(format!("Required value missing{at}")),
        _ => {
            // Shape and size setters spell NaN as JavaScript does.
            let kind = if matches!(value, V::Number(_)) {
                "NaN"
            } else {
                received_of(&value)
            };
            Some(format!("Expected number, received {kind}{at}"))
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn number_problem_spells_nan_as_javascript() {
        let nan = serde_json::json!({ "$num": "NaN" });
        assert_eq!(
            number_problem(nan.clone(), None),
            Ok(Some("Expected number, received NaN".into()))
        );
        assert_eq!(received(nan), Ok("nan".into()));
        assert_eq!(number_problem(serde_json::json!(2), None), Ok(None));
    }
}
