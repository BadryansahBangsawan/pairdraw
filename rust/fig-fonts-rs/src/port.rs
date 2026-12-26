//! The Rust port of `packages/fig/src/fonts.ts`.
//!
//! `figFontsManifest` runs on entries of any shape, as plain JavaScript does: destructuring,
//! `JSON.stringify` and its omissions follow JavaScript here.

#![forbid(unsafe_code)]

use serde_json::{Map, Value, json};

use crate::js;

fn marker(o: &Map<String, Value>) -> Option<(&str, &Value)> {
    if o.len() != 1 {
        return None;
    }
    let (key, value) = o.iter().next()?;
    key.starts_with('$').then_some((key.as_str(), value))
}

fn bytes_of(v: &Value) -> Option<Vec<u8>> {
    let (kind, items) = v.as_object().and_then(marker)?;
    if kind != "$bytes" && kind != "$buffer" {
        return None;
    }
    items
        .as_array()?
        .iter()
        .map(|b| b.as_u64().and_then(|b| u8::try_from(b).ok()))
        .collect()
}

fn quote(s: &str) -> String {
    serde_json::to_string(s).unwrap_or_default()
}

/// `JSON.stringify(v)`, or `None` where it gives `undefined`.
fn stringify(v: &Value) -> Result<Option<String>, String> {
    if js::is_undefined(v) {
        return Ok(None);
    }
    if let Some(n) = js::as_number(v) {
        return Ok(Some(if n.is_finite() {
            js::number_to_string(n)
        } else {
            "null".into()
        }));
    }
    let object = |entries: Vec<(String, &Value)>| -> Result<String, String> {
        let mut parts = Vec::new();
        for (k, x) in entries {
            if let Some(text) = stringify(x)? {
                parts.push(format!("{}:{text}", quote(&k)));
            }
        }
        Ok(format!("{{{}}}", parts.join(",")))
    };
    Ok(Some(match v {
        Value::Null => "null".into(),
        Value::Bool(b) => b.to_string(),
        Value::String(s) => quote(s),
        Value::Array(items) => {
            let parts: Result<Vec<String>, String> = items
                .iter()
                .map(|x| Ok(stringify(x)?.unwrap_or_else(|| "null".into())))
                .collect();
            format!("[{}]", parts?.join(","))
        }
        Value::Object(o) => match marker(o) {
            Some(("$bigint", _)) => {
                return Err("TypeError: Do not know how to serialize a BigInt".into());
            }
            Some(("$bytes" | "$buffer", _)) => {
                let bytes = bytes_of(v).unwrap_or_default();
                let numbers: Vec<Value> = bytes.iter().map(|b| json!(b)).collect();
                let keys: Vec<String> = (0..bytes.len()).map(|i| i.to_string()).collect();
                object(keys.into_iter().zip(numbers.iter()).collect())?
            }
            Some(("$object", inner)) => match inner.as_object() {
                Some(inner) => object(inner.iter().map(|(k, x)| (k.clone(), x)).collect())?,
                None => "{}".into(),
            },
            Some(_) => "{}".into(),
            None => object(o.iter().map(|(k, x)| (k.clone(), x)).collect())?,
        },
        Value::Number(_) => "null".into(),
    }))
}

/// `entry.key` after destructuring, which throws on `null` and `undefined`.
fn read(entry: &Value, key: &str) -> Result<Value, String> {
    let nothing = |what: &str, is: &str| {
        Err(format!(
            "TypeError: Cannot destructure property '{key}' of '{what}' as it is {is}."
        ))
    };
    if entry.is_null() {
        return nothing("object null", "null");
    }
    if js::is_undefined(entry) {
        return nothing("undefined", "undefined");
    }
    let own = match entry.as_object() {
        Some(o) => match marker(o) {
            None => o.get(key),
            Some(("$object", inner)) => inner.get(key),
            Some(_) => None,
        },
        None => None,
    };
    Ok(own.cloned().unwrap_or_else(js::undefined))
}

/// Port of `figFontsManifest` (`packages/fig/src/fonts.ts:62`).
pub fn fig_fonts_manifest(entries: Value) -> Result<String, String> {
    let entries = match &entries {
        Value::Array(items) => items,
        Value::Null => {
            return Err("TypeError: Cannot read properties of null (reading 'map')".into());
        }
        value if js::is_undefined(value) => {
            return Err("TypeError: Cannot read properties of undefined (reading 'map')".into());
        }
        _ => return Err("TypeError: entries.map is not a function".into()),
    };
    let mut items = Vec::new();
    for entry in entries {
        let mut item = Map::new();
        item.insert("file".into(), read(entry, "name")?);
        item.insert("family".into(), read(entry, "family")?);
        item.insert("style".into(), read(entry, "style")?);
        items.push(Value::Object(item));
    }
    stringify(&Value::Array(items)).map(Option::unwrap_or_default)
}

/// The font format of a font file's signature (`fontFileExtension`, `packages/fig/src/fonts.ts:27`).
fn font_file_extension(data: &[u8]) -> Option<&'static str> {
    let signature = u32::from_be_bytes(data.get(..4)?.try_into().ok()?);
    match signature {
        0x0001_0000 | 0x7472_7565 => Some("ttf"),
        0x4f54_544f => Some("otf"),
        0x774f_4646 => Some("woff"),
        0x774f_4632 => Some("woff2"),
        _ => None,
    }
}

/// The `figFontsManifestSchema` entry check (`packages/fig/src/schema.ts:27`): the file name,
/// and a family and style of 1 to 200 UTF-16 units.
fn valid_entry(item: &Value) -> Option<(&str, &str, &str)> {
    let text = |key: &str| item.get(key)?.as_str();
    let (file, family, style) = (text("file")?, text("family")?, text("style")?);
    let digits = file.strip_prefix("fonts/")?.split_once('.')?;
    let file_ok = !digits.0.is_empty()
        && digits.0.bytes().all(|b| b.is_ascii_digit())
        && ["ttf", "otf", "woff", "woff2"].contains(&digits.1);
    let sized = |s: &str| (1..=200).contains(&s.encode_utf16().count());
    (file_ok && sized(family) && sized(style)).then_some((file, family, style))
}

/// `files.get(key)` on a `Map`; a `TypeError` for any other value.
fn map_get<'a>(files: &'a Value, key: &str) -> Result<Option<&'a Value>, String> {
    if files.is_null() || js::is_undefined(files) {
        let is = if files.is_null() { "null" } else { "undefined" };
        return Err(format!(
            "TypeError: Cannot read properties of {is} (reading 'get')"
        ));
    }
    let entries = match files.as_object().and_then(marker) {
        Some(("$map", entries)) => entries.as_array(),
        _ => return Err("TypeError: files.get is not a function".into()),
    };
    Ok(entries.into_iter().flatten().find_map(|pair| {
        let pair = pair.as_array()?;
        (pair.first()?.as_str() == Some(key)).then(|| pair.get(1))?
    }))
}

fn truthy(v: &Value) -> bool {
    if js::is_undefined(v) {
        return false;
    }
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::String(s) => !s.is_empty(),
        _ => js::as_number(v).is_none_or(|n| n != 0.0 && !n.is_nan()),
    }
}

/// `JSON.parse(manifestText)`: JavaScript reads a number past `f64` as an infinity, so
/// `serde_json`'s own parser would refuse text V8 accepts; `js-json` parses as V8 does.
fn json_parse(text: &str) -> Option<Value> {
    let units: Vec<u16> = text.encode_utf16().collect();
    js_json::parse(&units).as_ref().map(serde_value)
}

fn serde_value(value: &js_json::Json) -> Value {
    match value {
        js_json::Json::Null => Value::Null,
        js_json::Json::Bool(b) => Value::Bool(*b),
        js_json::Json::Num(n) => match serde_json::Number::from_f64(*n) {
            Some(number) => Value::Number(number),
            None => Value::String(js::number_to_string(*n)),
        },
        js_json::Json::Str(units) => js::utf16_string(units),
        js_json::Json::Arr(items) => Value::Array(items.iter().map(serde_value).collect()),
        js_json::Json::Obj(entries) => Value::Object(
            entries
                .iter()
                .map(|(key, value)| (String::from_utf16_lossy(key), serde_value(value)))
                .collect(),
        ),
    }
}

/// Port of `resolveFigFonts` (`packages/fig/src/fonts.ts:73`).
pub fn resolve_fig_fonts(manifest_text: String, files: Value) -> Result<Vec<Value>, String> {
    let Some(Value::Array(items)) = json_parse(&manifest_text) else {
        return Ok(Vec::new());
    };
    let mut fonts = Vec::new();
    for item in &items {
        let Some((file, family, style)) = valid_entry(item) else {
            continue;
        };
        let Some(data) = map_get(&files, file)?.filter(|d| truthy(d)) else {
            continue;
        };
        let extension = bytes_of(data).and_then(|b| font_file_extension(&b));
        if extension != file.rsplit('.').next() {
            continue;
        }
        fonts.push(json!({ "family": family, "style": style, "data": data }));
    }
    Ok(fonts)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manifest_and_resolve() {
        let entries = json!([{ "name": "fonts/0.ttf", "family": "A", "style": "B", "data": 1 }]);
        let text = fig_fonts_manifest(entries).unwrap_or_default();
        assert_eq!(text, r#"[{"file":"fonts/0.ttf","family":"A","style":"B"}]"#);
        let files = json!({ "$map": [["fonts/0.ttf", { "$bytes": [0, 1, 0, 0] }]] });
        let fonts = resolve_fig_fonts(text, files).unwrap_or_default();
        assert_eq!(fonts.len(), 1);
        assert_eq!(
            font_file_extension(&[0x77, 0x4f, 0x46, 0x32]),
            Some("woff2")
        );
        assert_eq!(font_file_extension(&[0, 1, 0]), None);
    }
}
