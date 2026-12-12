//! The Rust port of `packages/fig/src/archive.ts`: the `meta.json` Figma's "Save local copy…"
//! writes. Reading and renaming archives stay in TypeScript (see the crate's README).
//!
//! The argument arrives as a structured value of any shape; [`jsv`] does what destructuring and
//! property reads do to it, and [`jsjson`] writes the result as `JSON.stringify` does.

#![forbid(unsafe_code)]

mod jsjson;
mod jsv;
mod pinned;

use serde_json::Value;

use crate::js;
use jsjson::J;
use jsv::Kind;

/// `Number(v)` for the values a colour channel may hold.
fn to_number(v: &Value) -> Result<f64, String> {
    Ok(match jsv::kind(v) {
        Kind::Num => js::as_number(v).unwrap_or(f64::NAN),
        Kind::Bool => f64::from(u8::from(v.as_bool() == Some(true))),
        Kind::Null => 0.0,
        Kind::Str | Kind::Arr => {
            let text = String::from_utf16_lossy(&jsv::to_js_string(v));
            let text =
                text.trim_matches(|c: char| c.len_utf16() == 1 && jsv::is_js_space(c as u16));
            match text {
                "" => 0.0,
                "Infinity" | "+Infinity" => f64::INFINITY, // recorded-literal: Valibot's wording; the original gets it from the library.
                "-Infinity" => f64::NEG_INFINITY, // recorded-literal: Valibot's wording; the original gets it from the library.
                t if t.starts_with(['0'])
                    && t.len() > 2
                    && matches!(&t[1..2], "x" | "X" | "o" | "O" | "b" | "B") =>
                {
                    let radix = match &t[1..2] {
                        "x" | "X" => 16,
                        "o" | "O" => 8,
                        _ => 2,
                    };
                    let digits = &t[2..];
                    if digits.chars().all(|c| c.is_digit(radix)) {
                        digits.chars().fold(0.0, |n, c| {
                            n * f64::from(radix) + f64::from(c.to_digit(radix).unwrap_or(0))
                        })
                    } else {
                        f64::NAN
                    }
                }
                t if t
                    .bytes()
                    .all(|b| b.is_ascii_digit() || b"+-.eE".contains(&b))
                    && !t.contains("inf") =>
                {
                    t.parse::<f64>().unwrap_or(f64::NAN)
                }
                _ => f64::NAN,
            }
        }
        _ if v.get("$bigint").is_some() => {
            return Err("TypeError: Cannot convert a BigInt value to a number".to_owned());
        }
        _ => f64::NAN,
    })
}

/// `Math.fround(v)`.
fn fround(v: &Value) -> Result<J, String> {
    Ok(J::Num(f64::from(to_number(v)? as f32)))
}

/// What `JSON.stringify` writes for a value; `None` where it leaves the value out.
fn to_json(v: &Value) -> Result<Option<J>, String> {
    Ok(Some(match jsv::kind(v) {
        Kind::Undefined => return Ok(None),
        Kind::Null => J::Null,
        Kind::Bool => J::Bool(v.as_bool() == Some(true)),
        Kind::Num => J::Num(js::as_number(v).unwrap_or(f64::NAN)),
        Kind::Str => J::Str(js::string_units(v).unwrap_or_default()),
        Kind::Arr => {
            let mut items = Vec::new();
            for item in v.as_array().into_iter().flatten() {
                items.push(to_json(item)?.unwrap_or(J::Null));
            }
            J::Arr(items)
        }
        Kind::Obj => object(v.as_object().into_iter().flatten())?,
        Kind::Other => {
            let o = v.as_object();
            let marker = |k: &str| o.and_then(|o| o.get(k));
            if let Some(iso) = marker("$date").and_then(Value::as_str) {
                if iso == "Invalid" {
                    J::Null
                } else {
                    J::Str(iso.encode_utf16().collect())
                }
            } else if let Some(bytes) = marker("$bytes").and_then(Value::as_array) {
                let keys: Vec<String> = (0..bytes.len()).map(|i| i.to_string()).collect();
                object(keys.iter().zip(bytes))?
            } else if marker("$bigint").is_some() {
                return Err("TypeError: Do not know how to serialize a BigInt".to_owned());
            } else {
                J::Obj(Vec::new())
            }
        }
    }))
}

fn object<'a, K: AsRef<str>>(entries: impl Iterator<Item = (K, &'a Value)>) -> Result<J, String> {
    let mut out = Vec::new();
    for (key, item) in entries {
        if let Some(j) = to_json(item)? {
            jsjson::set_key(&mut out, key.as_ref().encode_utf16().collect(), j);
        }
    }
    Ok(J::Obj(out))
}

/// `const { ...keys } = value`: throws for `null` and `undefined`.
fn destructure<'a>(meta: &'a Value, field: &str, first: &str) -> Result<&'a Value, String> {
    let value = jsv::get(Some(meta), field)?;
    match value {
        Some(v) if !jsv::is_nullish(Some(v)) => Ok(v),
        _ => Err(format!(
            "TypeError: Cannot destructure property '{first}' of 'meta.{field}' as it is {}.",
            jsv::to_display(value)
        )),
    }
}

fn entry(key: &str, value: J) -> (Vec<u16>, J) {
    (key.encode_utf16().collect(), value)
}

/// `{ key: source[key], ... }` for the keys given, leaving out those `JSON.stringify` omits.
fn copy(source: &Value, keys: &[&str]) -> Result<J, String> {
    let mut out = Vec::new();
    for key in keys {
        if let Some(j) = to_json(&jsv::get_value(Some(source), key)?)? {
            out.push(entry(key, j));
        }
    }
    Ok(J::Obj(out))
}

/// Port of `figArchiveMetaJSON` (`packages/fig/src/archive.ts:251`).
pub fn fig_archive_meta_json(meta: Value) -> Result<String, String> {
    let color = destructure(&meta, "backgroundColor", "r")?;
    let coordinates = destructure(&meta, "renderCoordinates", "x")?;
    let mut background = Vec::new();
    for channel in ["r", "g", "b", "a"] {
        background.push(entry(
            channel,
            fround(&jsv::get_value(Some(color), channel)?)?,
        ));
    }
    let thumbnail = jsv::get_value(Some(&meta), "thumbnailSize")?;
    let size = copy(&thumbnail, &["width", "height"])?;
    let client = J::Obj(vec![
        entry("background_color", J::Obj(background)),
        entry("thumbnail_size", size),
        entry(
            "render_coordinates",
            copy(coordinates, &["x", "y", "width", "height"])?,
        ),
    ]);
    let file_name = to_json(&jsv::get_value(Some(&meta), "fileName")?)?;
    let exported = jsv::get_value(Some(&meta), "exportedAt")?;
    let iso = match exported.get("$date").and_then(Value::as_str) {
        Some("Invalid") => return Err("RangeError: Invalid time value".to_owned()),
        Some(iso) => iso.encode_utf16().collect(),
        None if jsv::is_nullish(Some(&exported)) => {
            return Err(jsv::read_error(Some(&exported), "toISOString"));
        }
        None => return Err("TypeError: meta.exportedAt.toISOString is not a function".to_owned()),
    };
    let mut json = vec![entry("client_meta", client)];
    if let Some(name) = file_name {
        json.push(entry("file_name", name));
    }
    json.push(entry("developer_related_links", J::Arr(Vec::new())));
    json.push(entry("exported_at", J::Str(iso)));
    Ok(String::from_utf16_lossy(&jsjson::stringify(&J::Obj(json))))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn writes_figma_meta_json() {
        let meta = json!({
            "fileName": "a",
            "backgroundColor": { "r": 0.1, "g": 0, "b": 0, "a": 1 },
            "thumbnailSize": { "width": 4, "height": 3 },
            "renderCoordinates": { "x": -0.0, "y": 1, "width": 2, "height": 3 },
            "exportedAt": { "$date": "2026-10-13T06:25:07.134Z" }
        });
        assert_eq!(
            fig_archive_meta_json(meta).as_deref(),
            Ok(concat!(
                r#"{"client_meta":{"background_color":{"r":0.10000000149011612,"g":0,"b":0,"a":1},"#,
                r#""thumbnail_size":{"width":4,"height":3},"render_coordinates":{"x":0,"y":1,"width":2,"height":3}},"#,
                r#""file_name":"a","developer_related_links":[],"exported_at":"2026-10-13T06:25:07.134Z"}"#
            ))
        );
        assert!(fig_archive_meta_json(json!(true)).is_err());
    }
}
