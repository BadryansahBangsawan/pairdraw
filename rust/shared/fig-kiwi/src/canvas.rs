//! `decodeFigKiwiCanvas` (`packages/kiwi/src/fig/parse.ts`) and `parseFigBuffer`
//! (`packages/fig/src/archive.ts`): a canvas's records and blobs decoded with the Kiwi schema the
//! file carries.

use js_value::JsValue;
use kiwi::{Compiled, Decoded, Headers, Schema, decode_binary_schema};

use crate::archive::{Entry, Payload, find_canvas_data, is_png, parse_container, without_canvas};
use crate::container::{FIG_DATA_LIMITS, Kind, inflate_chunk, parse_chunks};
use crate::text::decode_utf8;
use crate::zip::{DEFAULT_ARCHIVE_LIMITS, read_verified_archive};

/// `FigKiwiDecodeResult`, with what a header record needs to be read whole later.
pub struct Canvas {
    pub node_changes: Vec<Decoded>,
    pub blobs: Vec<Vec<u8>>,
    pub fig_kiwi_version: u32,
    /// The deflated Kiwi schema bytes of the file, kept for round-trip fidelity.
    pub fig_schema_deflated: Vec<u8>,
    pub kind: Kind,
    /// The file's own schema and the inflated message, which `decodeWhole` reads headers from.
    pub schema: Schema,
    pub data_raw: Vec<u8>,
}

/// `FigParseResult`.
pub struct Parsed {
    pub canvas: Canvas,
    pub images: Vec<Entry>,
    pub fonts: Vec<Entry>,
    pub fonts_json: Option<String>,
    pub thumbnail_png: Option<Vec<u8>>,
    pub meta_json: Option<String>,
}

fn key(name: &str) -> Vec<u16> {
    name.encode_utf16().collect()
}

fn field<'a>(value: &'a Decoded, name: &str) -> Option<&'a Decoded> {
    match value {
        Decoded::Object { entries, .. } => {
            let name = key(name);
            entries.iter().find(|(k, _)| *k == name).map(|(_, v)| v)
        }
        _ => None,
    }
}

/// `String(value)` of a decoded leaf, as a template literal reads it.
fn text_of(value: Option<&Decoded>) -> Vec<u16> {
    match value {
        None => key("undefined"),
        Some(Decoded::Leaf(leaf)) => js_value::ops::to_js_string(leaf).unwrap_or_default(),
        Some(other) => js_value::ops::to_js_string(&other.to_js()).unwrap_or_default(),
    }
}

/// The items of `array` that stay once the ones with an equal `key` are folded into the first
/// one's place with the last one's value, as a `Map` keeps them.
fn unique_by(items: &[Decoded], names: &[&str]) -> Option<Vec<Decoded>> {
    let mut kept: Vec<(Vec<u16>, &Decoded)> = Vec::new();
    for item in items {
        let mut id = Vec::new();
        for (at, name) in names.iter().enumerate() {
            if at > 0 {
                id.push(0);
            }
            id.extend(text_of(field(item, name)));
        }
        match kept.iter_mut().find(|(k, _)| *k == id) {
            Some(slot) => slot.1 = item,
            None => kept.push((id, item)),
        }
    }
    (kept.len() < items.len()).then(|| kept.into_iter().map(|(_, v)| clone(v)).collect())
}

fn clone(value: &Decoded) -> Decoded {
    match value {
        Decoded::Leaf(leaf) => Decoded::Leaf(leaf.clone()),
        Decoded::Array(items) => Decoded::Array(items.iter().map(clone).collect()),
        Decoded::Object {
            entries,
            header,
            proto,
        } => Decoded::Object {
            entries: entries.iter().map(|(k, v)| (k.clone(), clone(v))).collect(),
            header: *header,
            proto: proto.as_deref().map(|value| Box::new(clone(value))),
        },
    }
}

/// `deduplicateNodeChangePluginData`: entries repeated in full (id, key and value) are kept once.
///
/// A hole or `null` among the records is the `TypeError` reading its `pluginData` throws.
pub fn deduplicate_plugin_data(node_changes: &mut [Decoded]) -> Result<(), String> {
    for node in node_changes {
        if let Decoded::Leaf(hole @ (JsValue::Undefined | JsValue::Null)) = node {
            let what = if matches!(hole, JsValue::Null) {
                "null"
            } else {
                "undefined"
            };
            return Err(format!(
                "TypeError: Cannot read properties of {what} (reading 'pluginData')"
            ));
        }
        let Decoded::Object { entries, .. } = node else {
            continue;
        };
        for (name, parts) in [
            ("pluginData", &["pluginID", "key", "value"][..]),
            (
                "pluginRelaunchData",
                &["pluginID", "command", "message", "isDeleted"][..],
            ),
        ] {
            let name = key(name);
            if let Some((_, Decoded::Array(items))) = entries.iter_mut().find(|(k, _)| *k == name)
                && items.len() > 1
                && let Some(unique) = unique_by(items, parts)
            {
                *items = unique;
            }
        }
    }
    Ok(())
}

/// The bytes of one `blobs` item: its `bytes` field, as `Uint8Array(Object.values(...))` makes
/// them when that is not already a byte array.
fn blob_bytes(blob: &Decoded) -> Vec<u8> {
    let Decoded::Object { .. } = blob else {
        return Vec::new();
    };
    match field(blob, "bytes") {
        Some(Decoded::Leaf(JsValue::Bytes(bytes))) => bytes.clone(),
        Some(Decoded::Array(items)) => items
            .iter()
            .map(|item| match item {
                Decoded::Leaf(leaf) => to_uint8(leaf),
                _ => 0,
            })
            .collect(),
        Some(Decoded::Leaf(JsValue::String(units))) => units
            .chunks(1)
            .map(|unit| to_uint8(&JsValue::String(unit.to_vec())))
            .collect(),
        _ => Vec::new(),
    }
}

fn to_uint8(value: &JsValue) -> u8 {
    js_value::ops::to_number(value).map_or(0, js_value::ops::to_uint8)
}

/// A message's `nodeChanges` and `blobs` read with the schema in `schema_bytes`; `no_message` is
/// the error of a schema with no `Message` (`None` for the plain `Invalid type "Message"`).
fn read_message(
    schema: &Schema,
    data_raw: &[u8],
    headers: Option<&Headers>,
    no_message: Option<&str>,
) -> Result<(Vec<Decoded>, Vec<Vec<u8>>), String> {
    let compiled = Compiled::new(schema, headers)?;
    let message_type = compiled
        .definition(&key("Message"))
        .map_err(|error| no_message.map_or(error, str::to_owned))?;
    let Decoded::Object { mut entries, .. } = compiled.decode(message_type, data_raw)? else {
        return Err("No nodes found in .fig file".into());
    };
    let mut remove = |name: &str| {
        let name = key(name);
        let at = entries.iter().position(|(k, _)| *k == name)?;
        Some(entries.remove(at).1)
    };
    let (nodes, blobs) = (remove("nodeChanges"), remove("blobs"));
    let node_changes = match nodes {
        Some(Decoded::Array(items)) if !items.is_empty() => items,
        _ => return Err("No nodes found in .fig file".into()),
    };
    let blobs = match blobs {
        Some(Decoded::Array(items)) => items.iter().map(blob_bytes).collect(),
        _ => Vec::new(),
    };
    Ok((node_changes, blobs))
}

/// `decodeFigKiwiCanvas`: one raw `fig-kiwi` canvas payload. `headers` keeps only the named
/// fields of the records it names, as `compileSchema(schema, headers)` does.
pub fn decode_canvas(data: &[u8], headers: Option<&Headers>) -> Result<Canvas, String> {
    let Payload {
        schema_deflated,
        data_raw,
        version,
        kind,
    } = parse_container(data)?.ok_or_else(|| "Invalid fig-kiwi container".to_owned())?;
    let schema_bytes = inflate_chunk(&schema_deflated, &FIG_DATA_LIMITS)?;
    let schema = decode_binary_schema(&schema_bytes)?;
    let (mut node_changes, blobs) = read_message(
        &schema,
        &data_raw,
        headers,
        Some("The fig-kiwi schema has no Message"),
    )?;
    deduplicate_plugin_data(&mut node_changes)?;
    Ok(Canvas {
        node_changes,
        blobs,
        fig_kiwi_version: version,
        fig_schema_deflated: schema_deflated,
        kind,
        schema,
        data_raw,
    })
}

fn prefixed(archive: &[Entry], prefix: &str) -> Vec<Entry> {
    archive
        .iter()
        .filter(|(name, _)| name.starts_with(prefix) && name != prefix)
        .map(|(name, data)| (name[prefix.len()..].to_owned(), data.clone()))
        .collect()
}

fn entry<'a>(archive: &'a [Entry], name: &str) -> Option<&'a Vec<u8>> {
    archive.iter().find(|(n, _)| n == name).map(|(_, d)| d)
}

/// `parseFigBuffer` without `onPages`: a zipped or legacy raw `.fig` file.
pub fn parse_fig_buffer(bytes: &[u8], headers: Option<&Headers>) -> Result<Parsed, String> {
    if let Some(chunks) = parse_chunks(bytes)? {
        let canvas = decode_canvas(bytes, headers)?;
        let thumbnail_png = chunks[2..]
            .iter()
            .find(|chunk| is_png(chunk))
            .map(|chunk| chunk.to_vec());
        return Ok(Parsed {
            canvas,
            images: Vec::new(),
            fonts: Vec::new(),
            fonts_json: None,
            thumbnail_png,
            meta_json: None,
        });
    }
    let entries = read_verified_archive(bytes, &DEFAULT_ARCHIVE_LIMITS)?;
    let Some(canvas_data) = find_canvas_data(&entries) else {
        return Err(format!(
            "No canvas data found in .fig file. Entries: {}",
            entries
                .iter()
                .map(|(name, _)| name.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        ));
    };
    let canvas = decode_canvas(canvas_data, headers)?;
    let archive = without_canvas(&entries);
    Ok(Parsed {
        canvas,
        images: prefixed(&archive, "images/"),
        fonts: prefixed(&archive, "fonts/"),
        fonts_json: entry(&archive, "fonts.json").map(|d| decode_utf8(d)),
        thumbnail_png: entry(&archive, "thumbnail.png").cloned(),
        meta_json: entry(&archive, "meta.json").map(|d| decode_utf8(d)),
    })
}
