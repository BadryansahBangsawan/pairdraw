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
    if entry.is_null() || js::is_undefined(entry) {
        return Err("TypeError: Cannot destructure an entry of null or undefined".into());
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
    let Value::Array(entries) = entries else {
        return Err("TypeError: entries.map is not a function".into());
    };
    let mut items = Vec::new();
    for entry in &entries {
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
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::String(s) => !s.is_empty(),
        _ => match js::as_number(v) {
            Some(n) => n != 0.0 && !n.is_nan(),
            None => !js::is_undefined(v),
        },
    }
}

/// `JSON.parse`: serde_json refuses numbers past `f64`, which JavaScript reads as infinities.
struct JsonParser<'a> {
    text: &'a [u8],
    at: usize,
}

impl JsonParser<'_> {
    fn space(&mut self) {
        while matches!(self.text.get(self.at), Some(b' ' | b'\t' | b'\n' | b'\r')) {
            self.at += 1;
        }
    }

    fn eat(&mut self, b: u8) -> bool {
        self.space();
        let found = self.text.get(self.at) == Some(&b);
        self.at += usize::from(found);
        found
    }

    fn value(&mut self, depth: usize) -> Option<Value> {
        self.space();
        if depth > 4096 {
            return None;
        }
        let rest = &self.text[self.at..];
        for (word, value) in [
            ("true", json!(true)),
            ("false", json!(false)),
            ("null", Value::Null),
        ] {
            if rest.starts_with(word.as_bytes()) {
                self.at += word.len();
                return Some(value);
            }
        }
        match rest.first()? {
            b'"' => self.string().map(Value::String),
            b'[' => {
                self.at += 1;
                let mut items = Vec::new();
                if !self.eat(b']') {
                    loop {
                        items.push(self.value(depth + 1)?);
                        if self.eat(b']') {
                            break;
                        }
                        self.eat(b',').then_some(())?;
                    }
                }
                Some(Value::Array(items))
            }
            b'{' => {
                self.at += 1;
                let mut map = Map::new();
                if !self.eat(b'}') {
                    loop {
                        self.space();
                        let key = self.string()?;
                        self.eat(b':').then_some(())?;
                        map.insert(key, self.value(depth + 1)?);
                        if self.eat(b'}') {
                            break;
                        }
                        self.eat(b',').then_some(())?;
                    }
                }
                Some(Value::Object(map))
            }
            _ => self.number(),
        }
    }

    fn number(&mut self) -> Option<Value> {
        let start = self.at;
        let digits = |p: &mut Self| {
            let from = p.at;
            while p.text.get(p.at).is_some_and(u8::is_ascii_digit) {
                p.at += 1;
            }
            p.at > from
        };
        self.at += usize::from(self.text.get(self.at) == Some(&b'-'));
        if self.text.get(self.at) == Some(&b'0') {
            self.at += 1;
        } else {
            digits(self).then_some(())?;
        }
        if self.text.get(self.at) == Some(&b'.') {
            self.at += 1;
            digits(self).then_some(())?;
        }
        if matches!(self.text.get(self.at), Some(b'e' | b'E')) {
            self.at += 1;
            self.at += usize::from(matches!(self.text.get(self.at), Some(b'+' | b'-')));
            digits(self).then_some(())?;
        }
        let text = std::str::from_utf8(&self.text[start..self.at]).ok()?;
        Some(js::number(text.parse().ok()?))
    }

    fn string(&mut self) -> Option<String> {
        (self.text.get(self.at) == Some(&b'"')).then_some(())?;
        self.at += 1;
        let mut units: Vec<u16> = Vec::new();
        loop {
            let b = *self.text.get(self.at)?;
            self.at += 1;
            match b {
                b'"' => return Some(String::from_utf16_lossy(&units)),
                0..0x20 => return None,
                b'\\' => {
                    let e = *self.text.get(self.at)?;
                    self.at += 1;
                    let unit = match e {
                        b'"' | b'\\' | b'/' => u16::from(e),
                        b'b' => 8,
                        b'f' => 12,
                        b'n' => 10,
                        b'r' => 13,
                        b't' => 9,
                        b'u' => {
                            let hex =
                                std::str::from_utf8(self.text.get(self.at..self.at + 4)?).ok()?;
                            self.at += 4;
                            hex.bytes().all(|h| h.is_ascii_hexdigit()).then_some(())?;
                            u16::from_str_radix(hex, 16).ok()?
                        }
                        _ => return None,
                    };
                    units.push(unit);
                }
                _ => {
                    let len = match b {
                        0xf0.. => 4,
                        0xe0.. => 3,
                        0xc0.. => 2,
                        _ => 1,
                    };
                    let ch =
                        std::str::from_utf8(self.text.get(self.at - 1..self.at - 1 + len)?).ok()?;
                    units.extend(ch.encode_utf16());
                    self.at += len - 1;
                }
            }
        }
    }
}

fn json_parse(text: &str) -> Option<Value> {
    let mut parser = JsonParser {
        text: text.as_bytes(),
        at: 0,
    };
    let value = parser.value(0)?;
    parser.space();
    (parser.at == text.len()).then_some(value)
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
