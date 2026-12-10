//! The Rust port of `connectorRefDeclarations` from `packages/design-jsx/src/connectors.ts`.

#![forbid(unsafe_code)]

use js_value::{JsValue, ops};

/// What `refs.values()` gives, for every value that has a `values` method.
fn values(refs: &JsValue) -> Result<Vec<JsValue>, String> {
    Ok(match refs {
        JsValue::Map(entries) => entries.iter().map(|(_, v)| v.clone()).collect(),
        JsValue::Array(items) | JsValue::Set(items) => items.clone(),
        JsValue::Bytes(bytes) | JsValue::Buffer(bytes) => bytes
            .iter()
            .map(|&b| JsValue::Number(f64::from(b)))
            .collect(),
        other => {
            ops::check_readable(other, "values")?;
            return Err(
                "TypeError: scope.refs.values is not a function or its return value is not iterable"
                    .to_string(),
            );
        }
    })
}

/// Port of `connectorRefDeclarations` (`packages/design-jsx/src/connectors.ts:227`).
pub fn connector_ref_declarations(scope: serde_json::Value) -> Result<String, String> {
    let scope = js_value::from_marker_json(&scope.to_string())?;
    let refs = ops::get(&scope, "refs")?;
    let lines = values(&refs)?
        .iter()
        .filter(|name| ops::truthy(name))
        .map(|name| {
            let name = String::from_utf16_lossy(&ops::to_js_string(name)?);
            Ok(format!("const {name} = ref()"))
        })
        .collect::<Result<Vec<_>, String>>()?;
    Ok(lines.join("\n"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn declares_each_ref() {
        let scope = serde_json::json!({
            "roots": {"$set": []},
            "refs": {"$map": [["1", "card1"], ["2", null], ["3", "card2"]]}
        });
        assert_eq!(
            connector_ref_declarations(scope),
            Ok("const card1 = ref()\nconst card2 = ref()".to_string())
        );
    }

    #[test]
    fn refuses_refs_without_values() {
        let scope = serde_json::json!({"refs": {"a": "b"}});
        assert!(connector_ref_declarations(scope).is_err_and(|e| e.starts_with("TypeError")));
    }
}
