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

/// `ToUint8(v)`: the byte `new Uint8Array` stores for an element.
fn to_uint8(value: &Value) -> Result<u8, String> {
    let number = to_number(value)?;
    if !number.is_finite() {
        return Ok(0);
    }
    Ok(number.trunc().rem_euclid(256.0) as u8)
}

/// `ToLength(v)` for an array-like length, bounded so a hostile number cannot allocate forever.
fn to_length(value: &Value) -> usize {
    match js::as_number(value) {
        Some(number) if number.is_finite() && number > 0.0 => number.min(1e8) as usize,
        _ => 0,
    }
}

/// `new Uint8Array(value)` over the values a call may pass: bytes, buffers, arrays, array-likes,
/// strings, numbers (a zero-filled length) and anything else (empty).
fn bytes_of(value: &Value) -> Result<Vec<u8>, String> {
    match value {
        Value::Array(items) => items.iter().map(to_uint8).collect(),
        Value::Object(map) => {
            if let Some(Value::Array(items)) = map.get("$bytes").or_else(|| map.get("$buffer")) {
                return items.iter().map(to_uint8).collect();
            }
            if let Some(Value::Array(items)) = map
                .get("$typed")
                .and_then(|typed| typed.get("values"))
                .filter(|values| values.is_array())
            {
                return items.iter().map(to_uint8).collect();
            }
            Ok(vec![0; map.get("length").map_or(0, to_length)])
        }
        Value::Number(_) => Ok(vec![0; to_length(value)]),
        Value::String(_) => Ok(js::string_units(value)
            .unwrap_or_default()
            .into_iter()
            .map(|unit| match u8::try_from(unit) {
                Ok(digit @ b'0'..=b'9') => digit - b'0',
                _ => 0,
            })
            .collect()),
        _ => Ok(Vec::new()),
    }
}

fn bytes_json(data: &[u8]) -> Value {
    serde_json::json!({ "$bytes": data })
}

/// `String(v)` as `TextEncoder.encode` coerces its argument.
fn js_string(value: &Value) -> String {
    match jsv::kind(value) {
        Kind::Str => js::string_units(value)
            .map(|units| String::from_utf16_lossy(&units))
            .unwrap_or_default(),
        Kind::Num => js::number_to_string(js::as_number(value).unwrap_or(f64::NAN)),
        Kind::Bool => (value.as_bool() == Some(true)).to_string(),
        Kind::Null => "null".to_owned(),
        Kind::Undefined => "undefined".to_owned(),
        Kind::Arr => value
            .as_array()
            .map(|items| items.iter().map(js_string).collect::<Vec<_>>().join(","))
            .unwrap_or_default(),
        _ => match value.get("$object") {
            Some(inner) => js_string(inner),
            None => "[object Object]".to_owned(),
        },
    }
}

fn text_bytes(value: &Value) -> Vec<u8> {
    js_string(value).into_bytes()
}

fn string_of(value: &Value) -> String {
    match js::string_units(value) {
        Some(units) => String::from_utf16_lossy(&units),
        None => String::new(),
    }
}

fn number_of(value: &Value) -> f64 {
    js::as_number(value).unwrap_or(f64::NAN)
}

/// A `js_json` value as the serde value the bindings carry.
fn json_value(value: &js_json::Json) -> Result<Value, String> {
    let text: String = js_json::stringify(value)
        .into_iter()
        .map(|unit| char::from_u32(u32::from(unit)).unwrap_or('\u{FFFD}'))
        .collect();
    serde_json::from_str(&text).map_err(|error| error.to_string())
}

fn kind_of(value: Option<&Value>) -> Option<fig_kiwi::container::Kind> {
    if value.is_none_or(js::is_undefined) {
        return Some(fig_kiwi::container::Kind::Design);
    }
    match value.and_then(js::string_units) {
        Some(units) if String::from_utf16_lossy(&units) == "design" => {
            Some(fig_kiwi::container::Kind::Design)
        }
        Some(units) if String::from_utf16_lossy(&units) == "board" => {
            Some(fig_kiwi::container::Kind::Board)
        }
        _ => None,
    }
}

/// Bun's `TypeError` for `for (const … of value)` on a value that has no iterator.
fn not_iterable(value: &Value) -> String {
    let described = match jsv::kind(value) {
        Kind::Bool => format!("boolean {}", value.as_bool() == Some(true)),
        Kind::Num => format!(
            "number {}",
            js::number_to_string(js::as_number(value).unwrap_or(f64::NAN))
        ),
        Kind::Null => "null".to_owned(),
        Kind::Undefined => "undefined".to_owned(),
        _ => "object".to_owned(),
    };
    format!("TypeError: {described} is not iterable (cannot read property Symbol(Symbol.iterator))")
}

/// Whether `fflate`'s `fltn` stores a value as a file: only `ArrayBuffer` views are files; every
/// other value becomes a directory, recursively for objects.
fn is_file(value: &Value) -> bool {
    value.get("$bytes").is_some() || value.get("$buffer").is_some() || value.get("$typed").is_some()
}

/// `fltn` for one value: a view is a file, a string recurses over itself until the stack ends,
/// and every other value becomes a directory named after it. Returns whether a string was
/// reached, which the original reports as a stack overflow when it later writes the archive.
fn push_data(entries: &mut ZipEntries, name: &str, value: &Value, overflow: &mut bool) {
    let value = match value {
        Value::Array(items) => items.first().unwrap_or(&Value::Null),
        other => other,
    };
    if is_file(value) {
        entries.push((name.to_owned(), bytes_of(value).unwrap_or_default(), true));
        return;
    }
    if matches!(jsv::kind(value), Kind::Str) {
        *overflow = true;
    }
    let directory = format!("{name}/");
    entries.push((directory.clone(), Vec::new(), true));
    if let Some(object) = value.as_object() {
        for (key, child) in object {
            push_data(entries, &format!("{directory}{key}"), child, overflow);
        }
    }
}

fn entries_of(value: Option<&Value>) -> Result<(ZipEntries, bool), String> {
    let Some(value) = value else {
        return Ok((Vec::new(), false));
    };
    if js::is_undefined(value) || value.is_null() {
        return Ok((Vec::new(), false));
    }
    if matches!(jsv::kind(value), Kind::Str) {
        let text = js::string_units(value)
            .map(|units| String::from_utf16_lossy(&units))
            .unwrap_or_default();
        return Ok((
            text.chars()
                .map(|_| ("undefined/".to_owned(), Vec::new(), true))
                .collect(),
            false,
        ));
    }
    let Value::Array(items) = value else {
        return Err(not_iterable(value));
    };
    let mut out = Vec::with_capacity(items.len());
    let mut overflow = false;
    for item in items {
        match jsv::kind(item) {
            Kind::Null => {
                return Err("TypeError: Cannot read properties of null (reading 'name')".to_owned());
            }
            Kind::Undefined => {
                return Err(
                    "TypeError: Cannot read properties of undefined (reading 'name')".to_owned(),
                );
            }
            Kind::Obj => {
                let name = string_of(&jsv::get_value(Some(item), "name")?);
                let data = jsv::get_value(Some(item), "data")?;
                push_data(&mut out, &name, &data, &mut overflow);
            }
            _ => out.push(("undefined/".to_owned(), Vec::new(), true)),
        }
    }
    Ok((out, overflow))
}

type ZipEntries = Vec<(String, Vec<u8>, bool)>;

fn entries_json(entries: &[(String, Vec<u8>)]) -> Value {
    Value::Array(
        entries
            .iter()
            .map(|(name, data)| Value::Array(vec![Value::from(name.as_str()), bytes_json(data)]))
            .collect(),
    )
}

/// JS `ToUint32`, as `DataView.setUint32` converts the canvas version.
fn to_uint32(number: f64) -> u32 {
    if !number.is_finite() {
        return 0;
    }
    number.trunc().rem_euclid(4_294_967_296.0) as u32
}

/// `deflateSync(data)` as `fflate` runs it: anything that is not bytes or an array has no
/// `length`, so the compressor writes no blocks and returns an empty array.
fn compress_data(value: &Value) -> Result<Vec<u8>, String> {
    match jsv::kind(value) {
        Kind::Null => {
            return Err("TypeError: Cannot read properties of null (reading 'length')".to_owned());
        }
        Kind::Undefined => {
            return Err(
                "TypeError: Cannot read properties of undefined (reading 'length')".to_owned(),
            );
        }
        _ => {}
    }
    let bytes_like = matches!(jsv::kind(value), Kind::Arr | Kind::Str)
        || value.get("$bytes").is_some()
        || value.get("$buffer").is_some()
        || value.get("$typed").is_some();
    if !bytes_like {
        return Ok(Vec::new());
    }
    Ok(bytes_of(value).map_or_else(|_| Vec::new(), |bytes| fflate::deflate_sync(&bytes)))
}

/// `buildFigKiwi` as the original runs under Node: the fflate deflate compressor.
fn build_fig_kiwi(
    schema_deflated: &[u8],
    compressed: &[u8],
    version: u32,
    kind: Option<fig_kiwi::container::Kind>,
) -> Vec<u8> {
    let header: &[u8] = match kind {
        Some(fig_kiwi::container::Kind::Design) => b"fig-kiwi",
        Some(fig_kiwi::container::Kind::Board) => b"fig-jam.",
        None => &[0u8; 8],
    };
    let mut out = Vec::with_capacity(8 + 12 + schema_deflated.len() + compressed.len());
    out.extend_from_slice(header);
    out.extend_from_slice(&version.to_le_bytes());
    out.extend_from_slice(&(schema_deflated.len() as u32).to_le_bytes());
    out.extend_from_slice(schema_deflated);
    out.extend_from_slice(&(compressed.len() as u32).to_le_bytes());
    out.extend_from_slice(compressed);
    out
}

/// `zipSync(entries)` with the files in the order the JavaScript object first holds them.
fn zip_of<'a>(entries: impl IntoIterator<Item = (&'a str, Vec<u8>, bool)>) -> Vec<u8> {
    let mut files: Vec<fig_kiwi::write::ZipFile> = Vec::new();
    for (name, data, stored) in entries {
        match files.iter_mut().find(|file| file.name == name) {
            Some(file) => {
                file.data = data;
                file.stored = stored;
            }
            None => files.push(fig_kiwi::write::ZipFile {
                name: name.to_owned(),
                data,
                stored,
            }),
        }
    }
    let (time, date) = dos_stamp();
    fig_kiwi::write::write_zip_at(&files, time, date)
}

/// `(year, month, day)` of a count of days since 1970-01-01 (Howard Hinnant's algorithm).
fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// The DOS time and date `fflate`'s `zipSync` derives from its clock, from the pinned clock.
fn dos_stamp() -> (u16, u16) {
    let seconds = (pinned::now_ms() / 1000.0).floor() as i64;
    let days = seconds.div_euclid(86_400);
    let of_day = seconds.rem_euclid(86_400);
    let (year, month, day) = civil_from_days(days);
    let time = ((of_day / 3600) as u16) << 11
        | (((of_day % 3600) / 60) as u16) << 5
        | ((of_day % 60) as u16) >> 1;
    let date = (((year - 1980) as u16) << 9) | ((month as u16) << 5) | day as u16;
    (time, date)
}

/// `readFigArchiveParts(buffer)`.
pub fn read_fig_archive_parts(buffer: Value) -> Result<Value, String> {
    let bytes = bytes_of(&buffer)?;
    let parts = fig_kiwi::archive::read_fig_archive_parts(&bytes)?;
    let mut out = serde_json::Map::new();
    out.insert("schemaDeflated".into(), bytes_json(&parts.schema_deflated));
    out.insert("dataRaw".into(), bytes_json(&parts.data_raw));
    out.insert("figKiwiVersion".into(), Value::from(parts.fig_kiwi_version));
    out.insert("kind".into(), Value::from(parts.kind.name()));
    out.insert("images".into(), entries_json(&parts.images));
    out.insert("fonts".into(), entries_json(&parts.fonts));
    out.insert(
        "fontsJSON".into(),
        parts.fonts_json.map_or(Value::Null, Value::from),
    );
    out.insert(
        "thumbnailPNG".into(),
        parts
            .thumbnail_png
            .as_deref()
            .map_or(Value::Null, bytes_json),
    );
    out.insert(
        "metaJSON".into(),
        parts.meta_json.map_or(Value::Null, Value::from),
    );
    Ok(Value::Object(out))
}

/// `parseFigBuffer(buffer, onPages, headers)`; a page callback is not callable from Rust.
pub fn parse_fig_buffer(
    buffer: Value,
    _on_pages: Option<Value>,
    headers: Option<Value>,
) -> Result<Value, String> {
    let bytes = bytes_of(&buffer)?;
    let kept: Option<kiwi::Headers> = match headers.as_ref() {
        None => None,
        Some(value) if js::is_undefined(value) || value.is_null() => None,
        Some(Value::Object(map)) => {
            let mut list: kiwi::Headers = Vec::new();
            for (key, names) in map {
                let value = match names {
                    Value::Array(names) => {
                        let mut units = Vec::with_capacity(names.len());
                        for name in names {
                            units.push(js::string_units(name).unwrap_or_default());
                        }
                        kiwi::HeaderValue::Names(units)
                    }
                    Value::String(_) => {
                        kiwi::HeaderValue::Text(js::string_units(names).unwrap_or_default())
                    }
                    _ => continue,
                };
                list.push((key.encode_utf16().collect(), value));
            }
            Some(list)
        }
        Some(_) => None,
    };
    let parsed = fig_kiwi::canvas::parse_fig_buffer(&bytes, kept.as_ref())?;
    let mut out = serde_json::Map::new();
    out.insert(
        "nodeChanges".into(),
        Value::Array(
            parsed
                .canvas
                .node_changes
                .iter()
                .map(|record| json_value(&js_value::to_json(&kiwi::Decoded::to_js(record))))
                .collect::<Result<Vec<_>, String>>()?,
        ),
    );
    out.insert(
        "blobs".into(),
        Value::Array(
            parsed
                .canvas
                .blobs
                .iter()
                .map(|blob| bytes_json(blob))
                .collect(),
        ),
    );
    out.insert(
        "figKiwiVersion".into(),
        Value::from(parsed.canvas.fig_kiwi_version),
    );
    out.insert(
        "figSchemaDeflated".into(),
        bytes_json(&parsed.canvas.fig_schema_deflated),
    );
    out.insert("kind".into(), Value::from(parsed.canvas.kind.name()));
    out.insert("images".into(), entries_json(&parsed.images));
    out.insert("fonts".into(), entries_json(&parsed.fonts));
    out.insert(
        "fontsJSON".into(),
        parsed.fonts_json.map_or(Value::Null, Value::from),
    );
    out.insert(
        "thumbnailPNG".into(),
        parsed
            .thumbnail_png
            .as_deref()
            .map_or(Value::Null, bytes_json),
    );
    out.insert(
        "metaJSON".into(),
        parsed.meta_json.map_or(Value::Null, Value::from),
    );
    Ok(Value::Object(out))
}

#[allow(clippy::too_many_arguments)]
fn archive_bytes(
    schema_deflated: &[u8],
    compressed_data: &[u8],
    thumbnail_entries: &ZipEntries,
    meta_json: &[u8],
    images: &ZipEntries,
    fonts: &ZipEntries,
    fonts_json: Option<&[u8]>,
    version: f64,
    kind: Option<fig_kiwi::container::Kind>,
) -> Vec<u8> {
    let canvas = build_fig_kiwi(schema_deflated, compressed_data, to_uint32(version), kind);
    let mut entries: Vec<(String, Vec<u8>, bool)> = vec![("canvas.fig".to_owned(), canvas, true)];
    entries.extend(thumbnail_entries.iter().cloned());
    entries.push(("meta.json".to_owned(), meta_json.to_vec(), false));
    entries.extend(images.iter().chain(fonts).cloned());
    if let Some(json) = fonts_json {
        entries.push(("fonts.json".to_owned(), json.to_vec(), false));
    }
    zip_of(
        entries
            .iter()
            .map(|(name, data, stored)| (name.as_str(), data.clone(), *stored)),
    )
}

/// `writeFigArchive(input)`.
pub fn write_fig_archive(input: Value) -> Result<Value, String> {
    match jsv::kind(&input) {
        Kind::Null => {
            return Err(
                "TypeError: Cannot read properties of null (reading 'schemaDeflated')".to_owned(),
            );
        }
        Kind::Undefined => {
            return Err(
                "TypeError: Cannot read properties of undefined (reading 'schemaDeflated')"
                    .to_owned(),
            );
        }
        Kind::Obj => {
            if jsv::get(Some(&input), "compress")?.is_some_and(|value| !js::is_undefined(value)) {
                return Err("TypeError: compress is not a function".to_owned());
            }
        }
        _ => {
            return Err(
                "TypeError: Cannot read properties of undefined (reading 'length')".to_owned(),
            );
        }
    }
    let Some(schema_field) = jsv::get(Some(&input), "schemaDeflated")? else {
        return Err("TypeError: Cannot read properties of undefined (reading 'length')".to_owned());
    };
    let compressed_data = match jsv::get(Some(&input), "kiwiData")? {
        Some(value) => compress_data(value)?,
        None => {
            return Err(
                "TypeError: Cannot read properties of undefined (reading 'length')".to_owned(),
            );
        }
    };
    let bytes_like = matches!(jsv::kind(schema_field), Kind::Arr)
        || schema_field.get("$bytes").is_some()
        || schema_field.get("$buffer").is_some()
        || schema_field.get("$typed").is_some();
    if !bytes_like {
        match jsv::kind(schema_field) {
            Kind::Null => {
                return Err(
                    "TypeError: Cannot read properties of null (reading 'length')".to_owned(),
                );
            }
            Kind::Undefined => {
                return Err(
                    "TypeError: Cannot read properties of undefined (reading 'length')".to_owned(),
                );
            }
            _ => {}
        }
        // `Uint8Array.set` throws from the header write when the header has bytes, and the
        // `DataView` write throws first when an unknown kind made the header empty.
        return Err(if kind_of(jsv::get(Some(&input), "kind")?).is_some() {
            "RangeError: offset is out of bounds"
        } else {
            "RangeError: Offset is outside the bounds of the DataView"
        }
        .to_owned());
    }
    let schema = bytes_of(schema_field)?;
    let thumbnail_field = jsv::get_value(Some(&input), "thumbnailPNG")?;
    let mut thumbnail_entries: ZipEntries = Vec::new();
    let mut overflow = false;
    push_data(
        &mut thumbnail_entries,
        "thumbnail.png",
        &thumbnail_field,
        &mut overflow,
    );
    let meta = match jsv::get(Some(&input), "metaJSON")? {
        Some(value) => text_bytes(value),
        None => b"undefined".to_vec(),
    };
    let (images, images_overflow) = entries_of(jsv::get(Some(&input), "images")?)?;
    let (fonts, fonts_overflow) = entries_of(jsv::get(Some(&input), "fonts")?)?;
    overflow = overflow || images_overflow || fonts_overflow;
    let fonts_json = jsv::get(Some(&input), "fontsJSON")?;
    let fonts_json_bytes = match fonts_json {
        None => None,
        Some(value) if js::is_undefined(value) => None,
        Some(value) => Some(text_bytes(value)),
    };
    let version = match jsv::get(Some(&input), "figKiwiVersion")? {
        None => 101.0,
        Some(value) if js::is_undefined(value) => 101.0,
        Some(value) => number_of(value),
    };
    if overflow {
        return Err("RangeError: Maximum call stack size exceeded".to_owned());
    }
    let kind = kind_of(jsv::get(Some(&input), "kind")?);
    Ok(bytes_json(&archive_bytes(
        &schema,
        &compressed_data,
        &thumbnail_entries,
        &meta,
        &images,
        &fonts,
        fonts_json_bytes.as_deref(),
        version,
        kind,
    )))
}

/// `compressFigDataSync(...)`.
#[allow(clippy::too_many_arguments)]
pub fn compress_fig_data_sync(
    schema_deflated: Value,
    kiwi_data: Value,
    thumbnail_png: Value,
    meta_json: Value,
    image_entries: Value,
    fig_kiwi_version: Value,
    compress: Value,
    kind: Value,
    fonts: Value,
    fonts_json: Value,
) -> Result<Value, String> {
    if !js::is_undefined(&compress) {
        return Err("TypeError: compress is not a function".to_owned());
    }
    let kind = kind_of(Some(&kind));
    let compressed_data = compress_data(&kiwi_data)?;
    let schema_like = matches!(jsv::kind(&schema_deflated), Kind::Arr | Kind::Str)
        || schema_deflated.get("$bytes").is_some()
        || schema_deflated.get("$buffer").is_some()
        || schema_deflated.get("$typed").is_some();
    if !schema_like {
        match jsv::kind(&schema_deflated) {
            Kind::Null => {
                return Err(
                    "TypeError: Cannot read properties of null (reading 'length')".to_owned(),
                );
            }
            Kind::Undefined => {
                return Err(
                    "TypeError: Cannot read properties of undefined (reading 'length')".to_owned(),
                );
            }
            _ => {}
        }
        return Err(if kind.is_some() {
            "RangeError: offset is out of bounds"
        } else {
            "RangeError: Offset is outside the bounds of the DataView"
        }
        .to_owned());
    }
    let schema = bytes_of(&schema_deflated)?;
    let mut thumbnail_entries: ZipEntries = Vec::new();
    let mut overflow = false;
    push_data(
        &mut thumbnail_entries,
        "thumbnail.png",
        &thumbnail_png,
        &mut overflow,
    );
    let meta = text_bytes(&meta_json);
    let (images, images_overflow) = entries_of(Some(&image_entries))?;
    let (font_entries, fonts_overflow) = entries_of(Some(&fonts))?;
    overflow = overflow || images_overflow || fonts_overflow;
    let fonts_json_bytes = if js::is_undefined(&fonts_json) {
        None
    } else {
        Some(text_bytes(&fonts_json))
    };
    let version = if js::is_undefined(&fig_kiwi_version) {
        101.0
    } else {
        number_of(&fig_kiwi_version)
    };
    if overflow {
        return Err("RangeError: Maximum call stack size exceeded".to_owned());
    }
    Ok(bytes_json(&archive_bytes(
        &schema,
        &compressed_data,
        &thumbnail_entries,
        &meta,
        &images,
        &font_entries,
        fonts_json_bytes.as_deref(),
        version,
        kind,
    )))
}

/// `renameFigArchive(bytes, fileName)`.
pub fn rename_fig_archive(bytes: Value, file_name: String) -> Result<Option<Value>, String> {
    let data = match &bytes {
        Value::String(_) => {
            return Err(
                "TypeError: The \"list\" argument must be an instance of SharedArrayBuffer, ArrayBuffer or ArrayBufferView."
                    .to_owned(),
            );
        }
        Value::Null => {
            return Err("TypeError: Cannot read properties of null (reading 'slice')".to_owned());
        }
        Value::Array(_) => {
            return Err(
                "TypeError: The \"list\" argument must be an instance of SharedArrayBuffer, ArrayBuffer or ArrayBufferView."
                    .to_owned(),
            );
        }
        Value::Object(map) if map.contains_key("$undefined") => {
            return Err(
                "TypeError: Cannot read properties of undefined (reading 'slice')".to_owned(),
            );
        }
        Value::Object(map)
            if map.contains_key("$bytes")
                || map.contains_key("$buffer")
                || map.contains_key("$typed") =>
        {
            bytes_of(&bytes)?
        }
        _ => return Err("TypeError: binary.slice is not a function".to_owned()),
    };
    let (time, date) = dos_stamp();
    match fig_patch::archive_extra::rename_fig_archive_at(&data, &file_name, time, date)? {
        None => Ok(None),
        Some(renamed) => Ok(Some(bytes_json(&renamed))),
    }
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

/// `readFigArchiveMeta(text)` (`packages/fig/src/archive.ts:253`).
pub fn read_fig_archive_meta(text: String) -> Result<Value, String> {
    let input = Value::String(text.clone());
    let parsed = match serde_json::from_str::<Value>(&text) {
        Ok(parsed) => parsed,
        Err(_) => {
            let units = js::string_units(&input).unwrap_or_default();
            let error_units = js_json::parse_error_units(&units)
                .unwrap_or_else(|| "Unexpected end of JSON input".encode_utf16().collect());
            let mut received_units: Vec<u16> = vec![u16::from(b'"')];
            received_units.extend_from_slice(&error_units);
            received_units.push(u16::from(b'"'));
            let mut message_units: Vec<u16> = "Invalid JSON: Received ".encode_utf16().collect();
            message_units.extend_from_slice(&received_units);
            let issue = meta_issue(
                valibot::KIND_TRANSFORMATION,
                valibot::TYPE_PARSE_JSON,
                input.clone(),
                Value::Null,
                js_text_value(&received_units),
                js_text_value(&message_units),
                undefined_value(),
                &[],
            );
            return Ok(meta_result(input, vec![issue], false));
        }
    };
    let mut issues = Vec::new();
    let output = meta_validate_object(&parsed, meta_fields(), &[], &mut issues);
    let typed = !issues.iter().any(|issue| {
        issue
            .get("kind")
            .and_then(Value::as_str)
            .is_some_and(|kind| kind == valibot::KIND_SCHEMA)
    });
    if issues.is_empty() {
        Ok(serde_json::json!({
            "typed": true,
            "success": true,
            "output": output,
            "issues": undefined_value(),
        }))
    } else {
        Ok(meta_result(output, issues, typed))
    }
}

fn meta_result(output: Value, issues: Vec<Value>, typed: bool) -> Value {
    serde_json::json!({
        "typed": typed,
        "success": false,
        "output": output,
        "issues": Value::Array(issues),
    })
}

fn undefined_value() -> Value {
    serde_json::json!({ "$undefined": true })
}

/// A JS string: a plain string when it is well formed, explicit code units when a lone surrogate
/// came from V8's JSON error text.
fn js_text_value(units: &[u16]) -> Value {
    match String::from_utf16(units) {
        Ok(text) => Value::from(text),
        Err(_) => serde_json::json!({ "$utf16": units }),
    }
}

/// Valibot's `_stringify`: a string raw in quotes, an object by its constructor name.
fn meta_stringify(value: &Value) -> String {
    match value {
        Value::Null => "null".to_owned(),
        Value::Bool(flag) => flag.to_string(),
        Value::Number(number) => js::number_to_string(number.as_f64().unwrap_or(f64::NAN)),
        Value::String(text) => valibot::quote_string(text),
        Value::Array(_) => "Array".to_owned(),
        Value::Object(map) if map.contains_key("$undefined") => "undefined".to_owned(),
        Value::Object(_) => "Object".to_owned(),
    }
}

#[derive(Clone, Copy)]
enum MetaField {
    Object(&'static [(&'static str, MetaField)]),
    String,
    Number,
    UnknownArray,
    IsoTimestamp,
}

fn meta_fields() -> &'static [(&'static str, MetaField)] {
    const BACKGROUND: &[(&str, MetaField)] = &[
        ("r", MetaField::Number),
        ("g", MetaField::Number),
        ("b", MetaField::Number),
        ("a", MetaField::Number),
    ];
    const THUMBNAIL: &[(&str, MetaField)] =
        &[("width", MetaField::Number), ("height", MetaField::Number)];
    const COORDINATES: &[(&str, MetaField)] = &[
        ("x", MetaField::Number),
        ("y", MetaField::Number),
        ("width", MetaField::Number),
        ("height", MetaField::Number),
    ];
    const CLIENT: &[(&str, MetaField)] = &[
        ("background_color", MetaField::Object(BACKGROUND)),
        ("thumbnail_size", MetaField::Object(THUMBNAIL)),
        ("render_coordinates", MetaField::Object(COORDINATES)),
    ];
    const META: &[(&str, MetaField)] = &[
        ("client_meta", MetaField::Object(CLIENT)),
        ("file_name", MetaField::String),
        ("developer_related_links", MetaField::UnknownArray),
        ("exported_at", MetaField::IsoTimestamp),
    ];
    META
}

#[derive(Clone)]
struct PathItem {
    origin: &'static str,
    input: Value,
    key: String,
    value: Value,
}

impl PathItem {
    fn json(&self) -> Value {
        serde_json::json!({
            "type": "object",
            "origin": self.origin,
            "input": self.input,
            "key": self.key,
            "value": self.value,
        })
    }
}

#[allow(clippy::too_many_arguments)]
fn meta_issue(
    kind: &str,
    issue_type: &str,
    input: Value,
    expected: Value,
    received: Value,
    message: Value,
    requirement: Value,
    path: &[PathItem],
) -> Value {
    let path_value = if path.is_empty() {
        undefined_value()
    } else {
        Value::Array(path.iter().map(PathItem::json).collect())
    };
    serde_json::json!({
        "kind": kind,
        "type": issue_type,
        "input": input,
        "expected": expected,
        "received": received,
        "message": message,
        "requirement": requirement,
        "path": path_value,
        "issues": undefined_value(),
        "lang": undefined_value(),
        "abortEarly": undefined_value(),
        "abortPipeEarly": undefined_value(),
    })
}

fn is_object_like(value: &Value) -> bool {
    matches!(value, Value::Object(_) | Value::Array(_))
}

fn meta_type_issue(
    value: &Value,
    issue_type: &str,
    expected: &str,
    path: &[PathItem],
    issues: &mut Vec<Value>,
) {
    let received = meta_stringify(value);
    issues.push(meta_issue(
        valibot::KIND_SCHEMA,
        issue_type,
        value.clone(),
        Value::from(expected.to_owned()),
        Value::from(received.clone()),
        Value::from(valibot::invalid_type(expected, &received)),
        undefined_value(),
        path,
    ));
}

fn meta_key_issue(
    input: &Value,
    key: &str,
    expected: Value,
    received: String,
    message: String,
    value: Value,
    path: &[PathItem],
    issues: &mut Vec<Value>,
) {
    let mut full = path.to_vec();
    full.push(PathItem {
        origin: "key",
        input: input.clone(),
        key: key.to_owned(),
        value,
    });
    let issue_input = if expected.as_str() == Some(valibot::EXPECTED_NEVER) {
        Value::from(key.to_owned())
    } else {
        undefined_value()
    };
    issues.push(meta_issue(
        valibot::KIND_SCHEMA,
        valibot::TYPE_STRICT_OBJECT,
        issue_input,
        expected,
        Value::from(received),
        Value::from(message),
        undefined_value(),
        &full,
    ));
}

/// Valibot's `strictObject`: copies every present key into the output and collects every issue.
fn meta_validate_object(
    input: &Value,
    fields: &'static [(&'static str, MetaField)],
    path: &[PathItem],
    issues: &mut Vec<Value>,
) -> Value {
    if !is_object_like(input) {
        meta_type_issue(
            input,
            valibot::TYPE_STRICT_OBJECT,
            valibot::EXPECTED_OBJECT,
            path,
            issues,
        );
        return input.clone();
    }
    let empty = serde_json::Map::new();
    let map = match input {
        Value::Object(map) => map,
        _ => &empty,
    };
    let mut output = serde_json::Map::new();
    for (key, field) in fields {
        match map.get(*key) {
            None => {
                let expected = valibot::quote_string(key);
                meta_key_issue(
                    input,
                    key,
                    Value::from(expected.clone()),
                    valibot::RECEIVED_UNDEFINED.to_owned(),
                    valibot::invalid_key(&expected, valibot::RECEIVED_UNDEFINED),
                    undefined_value(),
                    path,
                    issues,
                );
            }
            Some(value) => {
                let mut next = path.to_vec();
                next.push(PathItem {
                    origin: "value",
                    input: input.clone(),
                    key: (*key).to_owned(),
                    value: value.clone(),
                });
                let result = meta_validate_field(value, *field, &next, issues);
                output.insert((*key).to_owned(), result);
            }
        }
    }
    let unknown_keys: Vec<(String, Value)> = match input {
        Value::Object(object) => object
            .iter()
            .map(|(key, value)| (key.clone(), value.clone()))
            .collect(),
        Value::Array(items) => items
            .iter()
            .enumerate()
            .map(|(index, value)| (index.to_string(), value.clone()))
            .collect(),
        _ => Vec::new(),
    };
    for (key, value) in unknown_keys {
        if !fields.iter().any(|(name, _)| name == &key) {
            let received = valibot::quote_string(&key);
            meta_key_issue(
                input,
                &key,
                Value::from(valibot::EXPECTED_NEVER),
                received.clone(),
                valibot::invalid_key(valibot::EXPECTED_NEVER, &received),
                value,
                path,
                issues,
            );
            break;
        }
    }
    Value::Object(output)
}

fn meta_validate_field(
    value: &Value,
    field: MetaField,
    path: &[PathItem],
    issues: &mut Vec<Value>,
) -> Value {
    match field {
        MetaField::Object(inner) => meta_validate_object(value, inner, path, issues),
        MetaField::String | MetaField::IsoTimestamp => match value {
            Value::String(text) => {
                if matches!(field, MetaField::IsoTimestamp) && !is_iso_timestamp(text) {
                    let received = meta_stringify(value);
                    issues.push(meta_issue(
                        valibot::KIND_VALIDATION,
                        valibot::TYPE_ISO_TIMESTAMP,
                        value.clone(),
                        Value::Null,
                        Value::from(received.clone()),
                        Value::from(valibot::invalid_timestamp(&received)),
                        serde_json::json!({ "$regexp": valibot::ISO_TIMESTAMP_REGEXP }),
                        path,
                    ));
                }
                value.clone()
            }
            _ => {
                meta_type_issue(
                    value,
                    valibot::TYPE_STRING,
                    valibot::EXPECTED_STRING,
                    path,
                    issues,
                );
                value.clone()
            }
        },
        MetaField::Number => {
            if !matches!(value, Value::Number(_)) {
                meta_type_issue(
                    value,
                    valibot::TYPE_NUMBER,
                    valibot::EXPECTED_NUMBER,
                    path,
                    issues,
                );
            }
            value.clone()
        }
        MetaField::UnknownArray => {
            if !matches!(value, Value::Array(_)) {
                meta_type_issue(
                    value,
                    valibot::TYPE_ARRAY,
                    valibot::EXPECTED_ARRAY,
                    path,
                    issues,
                );
            }
            value.clone()
        }
    }
}

/// Valibot's `isoTimestamp` pattern.
fn is_iso_timestamp(text: &str) -> bool {
    let bytes = text.as_bytes();
    let digits = |at: usize, count: usize| -> Option<u32> {
        if at + count > bytes.len() {
            return None;
        }
        let mut value = 0u32;
        for byte in &bytes[at..at + count] {
            if !byte.is_ascii_digit() {
                return None;
            }
            value = value * 10 + u32::from(byte - b'0');
        }
        Some(value)
    };
    if digits(0, 4).is_none() || bytes.get(4) != Some(&b'-') {
        return false;
    }
    if !digits(5, 2).is_some_and(|month| (1..=12).contains(&month)) {
        return false;
    }
    if bytes.get(7) != Some(&b'-') {
        return false;
    }
    if !digits(8, 2).is_some_and(|day| (1..=31).contains(&day)) {
        return false;
    }
    if !matches!(bytes.get(10), Some(b'T') | Some(b' ')) {
        return false;
    }
    if !digits(11, 2).is_some_and(|hour| hour <= 23) {
        return false;
    }
    if bytes.get(13) != Some(&b':') || !digits(14, 2).is_some_and(|minute| minute <= 59) {
        return false;
    }
    if bytes.get(16) != Some(&b':') || !digits(17, 2).is_some_and(|second| second <= 59) {
        return false;
    }
    let mut at = 19;
    if bytes.get(at) == Some(&b'.') {
        at += 1;
        let start = at;
        while bytes.get(at).is_some_and(u8::is_ascii_digit) {
            at += 1;
        }
        if at == start || at - start > 9 {
            return false;
        }
    }
    if bytes.get(at) == Some(&b'Z') {
        return at + 1 == bytes.len();
    }
    if bytes.get(at) == Some(&b' ') {
        at += 1;
    }
    if !matches!(bytes.get(at), Some(b'+') | Some(b'-')) {
        return false;
    }
    at += 1;
    if !digits(at, 2).is_some_and(|hour| hour <= 23) {
        return false;
    }
    at += 2;
    if bytes.get(at) == Some(&b':') {
        at += 1;
    }
    if at < bytes.len() {
        if !digits(at, 2).is_some_and(|minute| minute <= 59) {
            return false;
        }
        at += 2;
    }
    at == bytes.len()
}
