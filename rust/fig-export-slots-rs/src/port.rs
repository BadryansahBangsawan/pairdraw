//! The Rust port of `packages/fig/src/node-change/export/slots.ts`.

#![forbid(unsafe_code)]

mod jsv;

use serde_json::{Map, Value, json};

use crate::js;
use jsv::{defined, prop, truthy};

/// Port of `slotDefinitionFields` (`packages/fig/src/node-change/export/slots.ts:18`).
pub fn slot_definition_fields(definition: serde_json::Value) -> Result<serde_json::Value, String> {
    let unset = json!({ "sessionID": 4_294_967_295_u32, "localID": 4_294_967_295_u32 });
    let mut fields = Map::new();
    fields.insert(
        "varValue".into(),
        json!({
            "value": { "slotContentIdValue": { "guid": unset } },
            "dataType": "SLOT_CONTENT_ID",
            "resolvedDataType": "SLOT_CONTENT_ID"
        }),
    );
    let settings = prop(defined(&definition), "slotSettings")?;
    if !truthy(settings.as_ref()) {
        return Ok(Value::Object(fields));
    }
    let settings = settings.as_ref();
    let read = |key: &str| -> Result<Value, String> {
        Ok(prop(settings, key)?.unwrap_or_else(js::undefined))
    };
    let mut config = Map::new();
    config.insert("stretchChildOnInsert".into(), read("stretchChildOnInsert")?);
    config.insert("displayByDefault".into(), read("displayEmptyByDefault")?);
    config.insert(
        "allowPreferredValuesOnly".into(),
        read("allowPreferredValuesOnly")?,
    );
    for key in ["minChildren", "maxChildren"] {
        if let Some(v) = prop(settings, key)? {
            config.insert(key.into(), v);
        }
    }
    fields.insert("slotPropConfig".into(), Value::Object(config));
    Ok(Value::Object(fields))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_become_the_slot_config() {
        let out = slot_definition_fields(json!({ "slotSettings": {
            "stretchChildOnInsert": true, "displayEmptyByDefault": false,
            "allowPreferredValuesOnly": true, "minChildren": 1
        } }))
        .unwrap_or_default();
        assert_eq!(out["slotPropConfig"]["displayByDefault"], false);
        assert_eq!(out["slotPropConfig"]["minChildren"], 1);
        assert!(out["slotPropConfig"].get("maxChildren").is_none());
        let bare = slot_definition_fields(json!({})).unwrap_or_default();
        assert!(bare.get("slotPropConfig").is_none());
        assert!(slot_definition_fields(json!(null)).is_err());
    }
}
