//! `guidToString` and `stringToGuid` (`packages/kiwi/src/fig/guid.ts`) over structured values.

#![allow(dead_code)]

use serde_json::{Value, json};

use super::jsv;
use crate::js;

/// `${guid.sessionID}:${guid.localID}`.
pub fn guid_to_string(guid: &Value) -> Result<Value, String> {
    let g = Some(guid);
    let mut out = jsv::to_js_string(&jsv::get_value(g, "sessionID")?);
    out.push(u16::from(b':'));
    out.extend(jsv::to_js_string(&jsv::get_value(g, "localID")?));
    Ok(js::utf16_string(&out))
}

/// Whether `units` is `\d+:\d+` with ASCII digits.
fn is_digit_pair(units: &[u16]) -> bool {
    let digits = |s: &[u16]| !s.is_empty() && s.iter().all(|&u| (0x30..=0x39).contains(&u));
    let mut parts = units.splitn(2, |&u| u == u16::from(b':'));
    matches!((parts.next(), parts.next()), (Some(a), Some(b)) if digits(a) && digits(b))
}

/// `stringToGuid(str)`.
pub fn string_to_guid(value: &Value) -> Result<Value, String> {
    if jsv::is_nullish(Some(value)) {
        return Err(jsv::read_error(Some(value), "match"));
    }
    let Some(units) = js::string_units(value) else {
        return Err("TypeError: str.match is not a function".to_owned());
    };
    let colon = u16::from(b':');
    let prefixes =
        ["VariableID:", "VariableCollectionId:"].map(|p| p.encode_utf16().collect::<Vec<_>>());
    let rest = prefixes
        .iter()
        .find_map(|p| {
            units
                .strip_prefix(p.as_slice())
                .filter(|r| is_digit_pair(r))
        })
        .or_else(|| is_digit_pair(&units).then_some(units.as_slice()));
    let mut parts = match rest {
        Some(rest) => rest.splitn(2, |&u| u == colon).collect::<Vec<_>>(),
        None => units.split(|&u| u == colon).take(2).collect::<Vec<_>>(),
    }
    .into_iter()
    .map(|part| jsv::parse_int(part, 10));
    let session = parts.next().unwrap_or(f64::NAN);
    let local = parts.next().unwrap_or(f64::NAN);
    Ok(json!({ "sessionID": js::number(session), "localID": js::number(local) }))
}
