//! The Rust port of `packages/core/src/tools/`.
//!
//! Only the exports that take plain values: the rest of the unit (tool definitions, Valibot
//! schemas, Figma API helpers, text ranges) stays in TypeScript. Tool colours parse with the
//! shared `sg-color` crate.

#![forbid(unsafe_code)]

use std::collections::HashMap;

use js_json::Json;
use js_value::{JsObject, JsValue, ops};

fn to_js(value: &serde_json::Value) -> Result<JsValue, String> {
    js_value::from_marker_json(&value.to_string())
}

fn from_js(value: &JsValue) -> Result<serde_json::Value, String> {
    serde_json::from_str(&js_value::to_marker_json(value)).map_err(|e| e.to_string())
}

/// The value `JSON.stringify` serializes for `value`, or `None` where it skips it.
fn json_of(value: &JsValue) -> Result<Option<Json>, String> {
    Ok(Some(match value {
        JsValue::Undefined => return Ok(None),
        JsValue::Null => Json::Null,
        JsValue::Bool(b) => Json::Bool(*b),
        JsValue::Number(n) => Json::Num(*n),
        JsValue::String(s) => Json::Str(s.clone()),
        JsValue::BigInt(_) => {
            return Err("TypeError: Do not know how to serialize a BigInt".into());
        }
        JsValue::Array(items) => Json::Arr(
            items
                .iter()
                .map(|item| Ok(json_of(item)?.unwrap_or(Json::Null)))
                .collect::<Result<_, String>>()?,
        ),
        JsValue::Object(object) => {
            let mut entries = Vec::new();
            for (key, item) in object.iter() {
                if let Some(json) = json_of(item)? {
                    js_json::set_key(&mut entries, key.to_vec(), json);
                }
            }
            Json::Obj(entries)
        }
        JsValue::Map(_) | JsValue::Set(_) => Json::Obj(Vec::new()),
        JsValue::Bytes(bytes) => Json::Obj(
            bytes
                .iter()
                .enumerate()
                .map(|(i, b)| (js_value::units(&i.to_string()), Json::Num(f64::from(*b))))
                .collect(),
        ),
        JsValue::Buffer(bytes) => Json::Obj(vec![
            (
                js_value::units("type"),
                Json::Str(js_value::units("Buffer")),
            ),
            (
                js_value::units("data"),
                Json::Arr(bytes.iter().map(|b| Json::Num(f64::from(*b))).collect()),
            ),
        ]),
        JsValue::Date(text) if text == "Invalid" => Json::Null,
        JsValue::Date(text) => Json::Str(js_value::units(text)),
    }))
}

/// `JSON.stringify(value)`; `None` is `undefined`.
fn stringify(value: &JsValue) -> Result<Option<Vec<u16>>, String> {
    Ok(json_of(value)?.map(|json| js_json::stringify(&json)))
}

/// The items `for (const x of value)` visits, as places where an object item can be written back.
enum Items<'a> {
    Slots(&'a mut Vec<JsValue>),
    Values(Vec<JsValue>),
}

fn iterate(value: &mut JsValue) -> Result<Items<'_>, String> {
    Ok(match value {
        JsValue::Array(items) | JsValue::Set(items) => Items::Slots(items),
        JsValue::String(units) => {
            let mut out = Vec::new();
            let mut i = 0;
            while i < units.len() {
                let pair = (0xD800..0xDC00).contains(&units[i])
                    && units
                        .get(i + 1)
                        .is_some_and(|u| (0xDC00..0xE000).contains(u));
                let n = if pair { 2 } else { 1 };
                out.push(JsValue::String(units[i..i + n].to_vec()));
                i += n;
            }
            Items::Values(out)
        }
        JsValue::Map(entries) => Items::Values(
            entries
                .iter()
                .map(|(k, v)| JsValue::Array(vec![k.clone(), v.clone()]))
                .collect(),
        ),
        JsValue::Bytes(bytes) | JsValue::Buffer(bytes) => Items::Values(
            bytes
                .iter()
                .map(|b| JsValue::Number(f64::from(*b)))
                .collect(),
        ),
        _ => return Err("TypeError: entries is not iterable".into()),
    })
}

struct CallCount {
    key: Vec<u16>,
    args: JsValue,
    count: u32,
    mutates: JsValue,
}

/// Port of `buildDebugLog` (`packages/core/src/tools/ai-adapter.ts:311`).
pub fn build_debug_log(entries: &mut serde_json::Value) -> Result<serde_json::Value, String> {
    let mut list = to_js(entries)?;
    let mut calls: Vec<CallCount> = Vec::new();
    let mut index: HashMap<Vec<u16>, usize> = HashMap::new();
    let mut noop_mutations = Vec::new();
    let mut total_result_bytes = 0.0;

    let mut items = iterate(&mut list)?;
    let count = match &items {
        Items::Slots(slots) => slots.len(),
        Items::Values(values) => values.len(),
    };
    for i in 0..count {
        let entry = match &mut items {
            Items::Slots(slots) => &mut slots[i],
            Items::Values(values) => &mut values[i],
        };
        let mut result = ops::get(entry, "result")?;
        if ops::nullish(&result) {
            result = JsValue::string("");
        }
        total_result_bytes += stringify(&result)?.map_or(0, |s| s.len()) as f64;

        let mut key = ops::to_js_string(&ops::get(entry, "tool")?)?;
        key.push(u16::from(b':'));
        let args = ops::get(entry, "args")?;
        match stringify(&args)? {
            Some(text) => key.extend(text),
            None => key.extend(js_value::units("undefined")),
        }
        let mutates = ops::get(entry, "mutates")?;
        if let Some(&at) = index.get(&key) {
            calls[at].count += 1;
            if ops::truthy(&mutates) {
                match entry {
                    JsValue::Object(object) => {
                        object.insert("isDuplicate", JsValue::Bool(true));
                    }
                    _ => return Err("TypeError: Cannot create property 'isDuplicate'".into()),
                }
            }
        } else {
            index.insert(key.clone(), calls.len());
            calls.push(CallCount {
                key,
                args,
                count: 1,
                mutates: mutates.clone(),
            });
        }

        if ops::truthy(&mutates) && !ops::truthy(&ops::get(entry, "error")?) {
            let unchanged = ops::get(entry, "unchangedProps")?;
            if !ops::nullish(&unchanged) && ops::truthy(&ops::get(&unchanged, "length")?) {
                noop_mutations.push(entry.clone());
            }
        }
    }

    let mut duplicates = Vec::new();
    for call in calls {
        if call.count > 1 && ops::truthy(&call.mutates) {
            let colon = call.key.iter().position(|&u| u == u16::from(b':'));
            let tool = call.key[..colon.unwrap_or(call.key.len())].to_vec();
            let duplicate: JsObject = [
                ("tool", JsValue::String(tool)),
                ("args", call.args),
                ("count", JsValue::Number(f64::from(call.count))),
            ]
            .into_iter()
            .collect();
            duplicates.push(JsValue::Object(duplicate));
        }
    }

    *entries = from_js(&list)?;
    let log: JsObject = [
        ("entries", list),
        ("duplicates", JsValue::Array(duplicates)),
        ("noopMutations", JsValue::Array(noop_mutations)),
        ("totalResultBytes", JsValue::Number(total_result_bytes)),
    ]
    .into_iter()
    .collect();
    from_js(&JsValue::Object(log))
}

/// Port of `nodeNotFound` (`packages/core/src/tools/schema.ts:306`).
pub fn node_not_found(id: String) -> Result<serde_json::Value, String> {
    Ok(serde_json::json!({ "error": format!("Node \"{id}\" not found") }))
}

/// `parseToolColor` over a JS value: culori reads only strings, so anything else is no color.
fn tool_color(value: &JsValue, profile: Option<String>) -> Result<JsValue, String> {
    if let JsValue::String(units) = value
        && let Some(color) = sg_color::try_parse_color(String::from_utf16_lossy(units), profile)?
    {
        return to_js(&color);
    }
    let mut message = js_value::units("\"");
    message.extend(ops::to_js_string(value)?);
    message.extend(js_value::units(
        "\" is not a color; use a hex value, a color name, or a color function",
    ));
    Ok(JsValue::Object(
        [("error", JsValue::String(message))].into_iter().collect(),
    ))
}

/// Port of `parseToolColor` (`packages/core/src/tools/schema.ts:331`).
pub fn parse_tool_color(
    value: serde_json::Value,
    profile: Option<String>,
) -> Result<serde_json::Value, String> {
    from_js(&tool_color(&to_js(&value)?, profile)?)
}

/// Port of `parseOptionalToolColor` (`packages/core/src/tools/schema.ts:346`).
pub fn parse_optional_tool_color(
    value: serde_json::Value,
    profile: Option<String>,
) -> Result<serde_json::Value, String> {
    let value = to_js(&value)?;
    if value == JsValue::Undefined {
        return from_js(&JsValue::Object(
            [("color", JsValue::Undefined)].into_iter().collect(),
        ));
    }
    let parsed = tool_color(&value, profile)?;
    if matches!(&parsed, JsValue::Object(o) if o.contains_key("error")) {
        return from_js(&parsed);
    }
    from_js(&JsValue::Object([("color", parsed)].into_iter().collect()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marks_repeated_mutations() {
        let entry = serde_json::json!({"tool": "a:b", "args": {"x": 1}, "mutates": true});
        let mut entries = serde_json::json!([entry.clone(), entry]);
        let log = build_debug_log(&mut entries).unwrap_or_default();
        assert_eq!(entries[1]["isDuplicate"], serde_json::json!(true));
        assert_eq!(log["duplicates"][0]["tool"], serde_json::json!("a"));
        assert_eq!(log["duplicates"][0]["count"], serde_json::json!(2));
        assert_eq!(log["totalResultBytes"], serde_json::json!(4));
    }

    #[test]
    fn refuses_bigint_results() {
        let mut entries = serde_json::json!([{"result": {"$bigint": "1"}}]);
        let error = build_debug_log(&mut entries).err().unwrap_or_default();
        assert!(error.starts_with("TypeError"));
    }

    #[test]
    fn quotes_the_id() {
        assert_eq!(
            node_not_found("1:2".into()).unwrap_or_default(),
            serde_json::json!({"error": "Node \"1:2\" not found"})
        );
    }

    #[test]
    fn tool_colors_refuse_text_that_is_no_color() {
        let red = parse_tool_color(serde_json::json!("#f00"), None);
        assert_eq!(
            red,
            Ok(serde_json::json!({ "r": 1, "g": 0, "b": 0, "a": 1 }))
        );
        let bad = parse_optional_tool_color(serde_json::json!("#GGG"), None);
        let message = "\"#GGG\" is not a color; use a hex value, a color name, or a color function";
        assert_eq!(bad, Ok(serde_json::json!({ "error": message })));
        let missing = parse_optional_tool_color(serde_json::json!({ "$undefined": true }), None);
        assert_eq!(
            missing,
            Ok(serde_json::json!({ "color": { "$undefined": true } }))
        );
    }
}
