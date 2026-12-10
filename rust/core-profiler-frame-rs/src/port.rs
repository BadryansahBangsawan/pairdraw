//! The Rust port of `packages/core/src/profiler/frame/`.
//!
//! `toSpeedscopeJSON` walks `capture.rootProfiles` with JavaScript's iteration and property
//! reads, then prints the result as `JSON.stringify(value, null, 2)` does.

#![forbid(unsafe_code)]

use js_json::Json;
use js_value::{JsValue as V, ops, units};
use std::collections::HashMap;

/// `for (const x of value)`: the values a `for...of` loop visits.
fn iterate(value: &V, what: &str) -> Result<Vec<V>, String> {
    Ok(match value {
        V::Array(items) | V::Set(items) => items.clone(),
        V::String(s) => char::decode_utf16(s.iter().copied())
            .map(|c| match c {
                Ok(c) => V::String(c.encode_utf16(&mut [0; 2]).to_vec()),
                Err(lone) => V::String(vec![lone.unpaired_surrogate()]),
            })
            .collect(),
        V::Map(entries) => entries
            .iter()
            .map(|(k, v)| V::Array(vec![k.clone(), v.clone()]))
            .collect(),
        V::Bytes(bytes) | V::Buffer(bytes) => {
            bytes.iter().map(|b| V::Number(f64::from(*b))).collect()
        }
        _ => return Err(format!("TypeError: {what} is not iterable")),
    })
}

/// The JSON a property value prints as, or `None` where `JSON.stringify` leaves the key out.
fn json_of(value: &V) -> Result<Option<Json>, String> {
    Ok(Some(match value {
        V::Undefined => return Ok(None),
        V::Null => Json::Null,
        V::Bool(b) => Json::Bool(*b),
        V::Number(n) => Json::Num(*n),
        V::String(s) => Json::Str(s.clone()),
        V::Array(items) => Json::Arr(
            items
                .iter()
                .map(|item| Ok(json_of(item)?.unwrap_or(Json::Null)))
                .collect::<Result<_, String>>()?,
        ),
        V::Object(object) => {
            let mut entries = Vec::new();
            for (key, item) in object.iter() {
                if let Some(json) = json_of(item)? {
                    entries.push((key.to_vec(), json));
                }
            }
            Json::Obj(entries)
        }
        V::Map(_) | V::Set(_) => Json::Obj(Vec::new()),
        V::Bytes(bytes) => Json::Obj(
            bytes
                .iter()
                .enumerate()
                .map(|(i, b)| (units(&i.to_string()), Json::Num(f64::from(*b))))
                .collect(),
        ),
        V::Buffer(bytes) => Json::Obj(vec![
            (units("type"), Json::Str(units("Buffer"))),
            (
                units("data"),
                Json::Arr(bytes.iter().map(|b| Json::Num(f64::from(*b))).collect()),
            ),
        ]),
        V::Date(text) if text == "Invalid" => Json::Null,
        V::Date(text) => Json::Str(units(text)),
        V::BigInt(_) => return Err("TypeError: Do not know how to serialize a BigInt".into()),
    }))
}

/// `JSON.stringify(value, null, 2)` for a value already in JSON form.
fn pretty(value: &Json, depth: usize, out: &mut Vec<u16>) {
    let indent = |out: &mut Vec<u16>, depth: usize| {
        out.push(u16::from(b'\n'));
        out.extend(std::iter::repeat_n(u16::from(b' '), depth * 2));
    };
    match value {
        Json::Arr(items) if !items.is_empty() => {
            out.push(u16::from(b'['));
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push(u16::from(b','));
                }
                indent(out, depth + 1);
                pretty(item, depth + 1, out);
            }
            indent(out, depth);
            out.push(u16::from(b']'));
        }
        Json::Obj(entries) if !entries.is_empty() => {
            out.push(u16::from(b'{'));
            for (i, (key, item)) in entries.iter().enumerate() {
                if i > 0 {
                    out.push(u16::from(b','));
                }
                indent(out, depth + 1);
                js_json::quote(key, out);
                out.extend(units(": "));
                pretty(item, depth + 1, out);
            }
            indent(out, depth);
            out.push(u16::from(b'}'));
        }
        other => out.extend(js_json::stringify(other)),
    }
}

struct Walk {
    frames: Vec<Json>,
    index: HashMap<Vec<u16>, usize>,
    events: Vec<(&'static str, V, usize)>,
}

impl Walk {
    fn frame(&mut self, node_id: &V, name: &V) -> Result<usize, String> {
        let node_id = ops::to_js_string(node_id)?;
        let name = ops::to_js_string(name)?;
        let key = [node_id.as_slice(), &[0], name.as_slice()].concat();
        if let Some(&idx) = self.index.get(&key) {
            return Ok(idx);
        }
        let idx = self.frames.len();
        let label = [
            name.as_slice(),
            &units(" ("),
            node_id.as_slice(),
            &units(")"),
        ]
        .concat();
        self.frames
            .push(Json::Obj(vec![(units("name"), Json::Str(label))]));
        self.index.insert(key, idx);
        Ok(idx)
    }

    fn walk(&mut self, profile: &V) -> Result<(), String> {
        let node_id = ops::get(profile, "nodeId")?;
        let idx = self.frame(&node_id, &ops::get(profile, "name")?)?;
        self.events
            .push(("O", ops::get(profile, "startTime")?, idx));
        for child in iterate(&ops::get(profile, "children")?, "profile.children")? {
            self.walk(&child)?;
        }
        self.events.push(("C", ops::get(profile, "endTime")?, idx));
        Ok(())
    }
}

fn object(entries: Vec<(&str, Option<Json>)>) -> Json {
    Json::Obj(
        entries
            .into_iter()
            .filter_map(|(k, v)| v.map(|v| (units(k), v)))
            .collect(),
    )
}

fn speedscope(capture: &V) -> Result<Vec<u16>, String> {
    let roots = ops::get(capture, "rootProfiles")?;
    let mut walk = Walk {
        frames: Vec::new(),
        index: HashMap::new(),
        events: Vec::new(),
    };
    for root in iterate(&roots, "capture.rootProfiles")? {
        walk.walk(&root)?;
    }
    let end_value = json_of(&ops::get(capture, "totalTimeMs")?)?;
    let mut events = Vec::new();
    for (kind, at, frame) in &walk.events {
        events.push(object(vec![
            ("type", Some(Json::Str(units(kind)))),
            ("at", json_of(at)?),
            ("frame", Some(Json::Num(*frame as f64))),
        ]));
    }
    let profile = object(vec![
        ("type", Some(Json::Str(units("evented")))),
        ("name", Some(Json::Str(units("Frame Render")))),
        ("unit", Some(Json::Str(units("milliseconds")))),
        ("startValue", Some(Json::Num(0.0))),
        ("endValue", end_value),
        ("events", Some(Json::Arr(events))),
    ]);
    let file = object(vec![
        (
            "$schema",
            Some(Json::Str(units(
                "https://www.speedscope.app/file-format-schema.json",
            ))),
        ),
        (
            "shared",
            Some(object(vec![("frames", Some(Json::Arr(walk.frames)))])),
        ),
        ("profiles", Some(Json::Arr(vec![profile]))),
    ]);
    let mut out = Vec::new();
    pretty(&file, 0, &mut out);
    Ok(out)
}

/// Port of `toSpeedscopeJSON` (`packages/core/src/profiler/frame/capture.ts:97`).
pub fn to_speedscope_json(capture: serde_json::Value) -> Result<String, String> {
    let capture = js_value::from_marker_json(&capture.to_string())?;
    let out = speedscope(&capture)?;
    // `quote` escapes every lone surrogate, so the text is valid UTF-16.
    String::from_utf16(&out).map_err(|e| format!("TypeError: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(text: &str) -> Result<String, String> {
        to_speedscope_json(serde_json::from_str(text).map_err(|e| e.to_string())?)
    }

    #[test]
    fn nests_events_and_reuses_frames() {
        let out = run(r#"{"totalTimeMs":5,"rootProfiles":[{"nodeId":"1","name":"a","startTime":0,"endTime":4,"children":[{"nodeId":"1","name":"a","startTime":1,"endTime":2,"children":[]}]}]}"#).unwrap_or_default();
        assert!(out.contains("\"name\": \"a (1)\""));
        assert_eq!(out.matches("\"frame\": 0").count(), 4);
        assert!(out.contains("\"endValue\": 5,"));
    }

    #[test]
    fn rejects_missing_profiles() {
        assert_eq!(
            run("{}"),
            Err("TypeError: capture.rootProfiles is not iterable".into())
        );
        assert!(run("null").is_err_and(|e| e.starts_with("TypeError")));
    }

    #[test]
    fn leaves_out_undefined_and_empties_print_short() {
        let out = run(r#"{"rootProfiles":[]}"#).unwrap_or_default();
        assert!(!out.contains("endValue"));
        assert!(out.contains("\"frames\": []"));
    }
}
