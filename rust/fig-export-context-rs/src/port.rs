//! The Rust port of `packages/fig/src/node-change/export/context.ts`.

#![forbid(unsafe_code)]

mod jsv;

use serde_json::{Value, json};

use crate::js;

const MAX_FIGMA_GUID_PART: f64 = 2_147_483_647.0;

/// `/^\d+:\d+$/`: ASCII digits on both sides of one colon.
fn spells_guid(text: &str) -> bool {
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    text.split_once(':')
        .is_some_and(|(a, b)| digits(a) && digits(b))
}

/// Port of `parseGuidOrNull` (`packages/fig/src/node-change/export/context.ts:152`).
pub fn parse_guid_or_null(value: serde_json::Value) -> Result<serde_json::Value, String> {
    let text = jsv::to_js_string(jsv::defined(&value));
    if !spells_guid(&text) {
        return Ok(Value::Null);
    }
    if !value.is_string() {
        return Err("TypeError: str.match is not a function".into());
    }
    let (session, local) = text.split_once(':').unwrap_or_default();
    let session = session.parse::<f64>().unwrap_or(f64::NAN);
    let local = local.parse::<f64>().unwrap_or(f64::NAN);
    if session <= MAX_FIGMA_GUID_PART && local <= MAX_FIGMA_GUID_PART {
        Ok(json!({ "sessionID": js::number(session), "localID": js::number(local) }))
    } else {
        Ok(Value::Null)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_figma_guids_only() {
        let guid = json!({ "sessionID": 1, "localID": 94 });
        assert_eq!(parse_guid_or_null(json!("1:94")), Ok(guid));
        assert_eq!(parse_guid_or_null(json!("1:2147483648")), Ok(Value::Null));
        assert_eq!(parse_guid_or_null(json!("a:1")), Ok(Value::Null));
        assert_eq!(parse_guid_or_null(json!("1:2:3")), Ok(Value::Null));
        assert!(parse_guid_or_null(json!(["1:2"])).is_err());
    }
}
