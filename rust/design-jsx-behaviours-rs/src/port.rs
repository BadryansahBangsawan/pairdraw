//! The Rust port of the plain helpers in `packages/design-jsx/src/behaviours/`: the container
//! part a `reka-container:` type names, and whether props name a component.

#![forbid(unsafe_code)]

use js_value::{JsValue, ops};
use serde_json::Value;

use crate::js;

const CONTAINER_PREFIX: &str = "reka-container:";

/// Port of `containerPart` (`packages/design-jsx/src/behaviours/index.ts:96`).
pub fn container_part(r#type: String) -> Result<Value, String> {
    Ok(r#type
        .strip_prefix(CONTAINER_PREFIX)
        .map_or_else(js::undefined, Value::from))
}

/// Port of `namesComponent` (`packages/design-jsx/src/behaviours/index.ts:101`).
pub fn names_component(props: Value) -> Result<bool, String> {
    let props = js_value::from_marker_json(&props.to_string())?;
    for key in ["of", "component", "componentId"] {
        if ops::get(&props, key)? != JsValue::Undefined {
            return Ok(true);
        }
    }
    Ok(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn container_parts() {
        assert_eq!(
            container_part("reka-container:items".into()),
            Ok(Value::from("items"))
        );
        assert_eq!(container_part("Tabs.Root".into()), Ok(js::undefined()));
    }

    #[test]
    fn names_a_component() {
        assert_eq!(names_component(serde_json::json!({"of": null})), Ok(true));
        assert_eq!(names_component(serde_json::json!({"name": "x"})), Ok(false));
        assert!(names_component(Value::Null).is_err());
    }
}
