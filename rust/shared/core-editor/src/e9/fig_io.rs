//! The `.fig` file operations of the E9 driver (`rust/parity/core-engine/e9/fig-io.ts`): the
//! verified ZIP reader, the archive's parts, the canvas decoded to records and the page of a
//! record, on `rust/shared/fig-kiwi`. Bytes cross as data (`figFile`, `file`, `data`, `edits`);
//! results hold bytes as `{size, sha256}`.

use std::cell::RefCell;

use fig_kiwi::archive::{Entry, read_fig_archive_parts};
use fig_kiwi::canvas::{Parsed, parse_fig_buffer};
use fig_kiwi::pages::archive_record_pages;
use fig_kiwi::zip::{ArchiveLimits, DEFAULT_ARCHIVE_LIMITS, read_verified_archive};
use js_json::Json;
use js_value::{JsObject, JsValue};
use kiwi::{HeaderValue, Headers};
use sg_script::Op;
use sg_script::read::{field, invalid, text};
use sha2::{Digest, Sha256};

use crate::R;

thread_local! {
    /// `files` of `fig-io.ts`: the files `figFile` stored in this script.
    static FILES: RefCell<Vec<(String, Vec<u8>)>> = const { RefCell::new(Vec::new()) };
}

/// Forgets every stored file: each script starts with none (`resetFigFiles`).
pub fn reset_files() {
    FILES.with(|files| files.borrow_mut().clear());
}

/// `RECORD_HEADER_FIELDS` of `packages/fig/src/document/read.ts`.
const RECORD_HEADER_FIELDS: [&str; 10] = [
    "guid",
    "parentIndex",
    "type",
    "phase",
    "name",
    "internalOnly",
    "key",
    "version",
    "styleType",
    "overrideKey",
];

/// An error as the script reports it: `Name: message`, a plain message being an `Error`.
pub(super) fn script_error(error: String) -> String {
    let named = ["RangeError: ", "TypeError: ", "SyntaxError: ", "Error: "]
        .iter()
        .any(|prefix| error.starts_with(prefix));
    if named {
        error
    } else {
        format!("Error: {error}")
    }
}

fn base64(op: Op<'_>, key: &str) -> R<Vec<u8>> {
    match field(op, key) {
        Some(Json::Str(units)) => pen::images::decode_base64(units),
        _ => Err(invalid(format!("\"{key}\" must be a string"))),
    }
}

fn edit_at(edit: Op<'_>, size: usize, span: usize) -> R<usize> {
    let bad = || invalid("an edit \"at\" must be an integer inside the file");
    match field(edit, "at") {
        Some(Json::Num(n)) if n.fract() == 0.0 && *n >= 0.0 && n + span as f64 <= size as f64 => {
            Ok(*n as usize)
        }
        _ => Err(bad()),
    }
}

fn apply_edit(mut bytes: Vec<u8>, edit: &Json) -> R<Vec<u8>> {
    let Json::Obj(edit) = edit else {
        return Err(invalid("an edit must be an object"));
    };
    let kind = match field(edit, "edit") {
        Some(Json::Str(units)) => String::from_utf16_lossy(units),
        _ => String::new(),
    };
    match kind.as_str() {
        "flip" => {
            let at = edit_at(edit, bytes.len(), 1)?;
            bytes[at] ^= 0xff;
            Ok(bytes)
        }
        "set" => {
            let data = base64(edit, "bytes")?;
            let at = edit_at(edit, bytes.len(), data.len())?;
            bytes[at..at + data.len()].copy_from_slice(&data);
            Ok(bytes)
        }
        "truncate" => {
            let at = edit_at(edit, bytes.len(), 0)?;
            bytes.truncate(at);
            Ok(bytes)
        }
        "append" => {
            bytes.extend(base64(edit, "bytes")?);
            Ok(bytes)
        }
        "cut" => {
            let length = match field(edit, "length") {
                Some(Json::Num(n)) if n.fract() == 0.0 && *n >= 0.0 => *n as usize,
                _ => {
                    return Err(invalid("an edit \"length\" must be a non-negative integer"));
                }
            };
            let at = edit_at(edit, bytes.len(), length)?;
            bytes.drain(at..at + length);
            Ok(bytes)
        }
        _ => Err(invalid(
            "an edit must be flip, set, truncate, append or cut",
        )),
    }
}

/// `fileOf(op)`: the file an operation reads, stored by `figFile` or given as `data`, with its
/// `edits` applied.
pub(super) fn file_of(op: Op<'_>) -> R<Vec<u8>> {
    let mut bytes = if field(op, "file").is_some() {
        let name = String::from_utf16_lossy(&text(op, "file")?.0);
        let stored = FILES.with(|files| {
            files
                .borrow()
                .iter()
                .find(|(n, _)| *n == name)
                .map(|(_, b)| b.clone())
        });
        stored.ok_or_else(|| invalid(format!("no stored file \"{name}\"")))?
    } else {
        base64(op, "data")?
    };
    match field(op, "edits") {
        None => {}
        Some(Json::Arr(edits)) => {
            for edit in edits {
                bytes = apply_edit(bytes, edit)?;
            }
        }
        Some(_) => return Err(invalid("\"edits\" must be a list")),
    }
    Ok(bytes)
}

fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write;
    bytes.iter().fold(String::new(), |mut out, byte| {
        let _ = write!(out, "{byte:02x}");
        out
    })
}

pub(super) fn sha256(bytes: &[u8]) -> String {
    hex(&Sha256::digest(bytes))
}

pub(super) fn object<const N: usize>(entries: [(&str, JsValue); N]) -> JsObject {
    let mut o = JsObject::new();
    for (key, value) in entries {
        o.insert(key, value);
    }
    o
}

/// `describe(bytes)`.
fn describe_fields(bytes: &[u8]) -> Vec<(&'static str, JsValue)> {
    vec![
        ("size", JsValue::Number(bytes.len() as f64)),
        ("sha256", JsValue::string(&sha256(bytes))),
    ]
}

fn describe(bytes: &[u8]) -> JsValue {
    let mut o = JsObject::new();
    for (key, value) in describe_fields(bytes) {
        o.insert(key, value);
    }
    JsValue::Object(o)
}

fn describe_or_null(bytes: Option<&Vec<u8>>) -> JsValue {
    bytes.map_or(JsValue::Null, |b| describe(b))
}

/// `{name, ...describe(data)}` for each entry.
fn entries(list: &[Entry]) -> JsValue {
    JsValue::Array(
        list.iter()
            .map(|(name, data)| {
                let mut o = JsObject::new();
                o.insert("name", JsValue::string(name));
                for (key, value) in describe_fields(data) {
                    o.insert(key, value);
                }
                JsValue::Object(o)
            })
            .collect(),
    )
}

fn optional_string(value: Option<&String>) -> JsValue {
    value.map_or(JsValue::Null, |s| JsValue::string(s))
}

/// `archiveLimits(op)`: `DEFAULT_ARCHIVE_LIMITS` with the op's overrides.
fn archive_limits(op: Op<'_>) -> R<ArchiveLimits> {
    let mut limits = DEFAULT_ARCHIVE_LIMITS;
    let overrides = match field(op, "limits") {
        None => return Ok(limits),
        Some(Json::Obj(overrides)) => overrides,
        Some(_) => return Err(invalid("\"limits\" must be an object")),
    };
    for key in [
        "maxEntries",
        "maxEntryBytes",
        "maxTotalBytes",
        "compressionRatioFromBytes",
        "maxCompressionRatio",
    ] {
        let optional = key == "compressionRatioFromBytes" || key == "maxCompressionRatio";
        let value = match field(overrides, key) {
            None => continue,
            Some(Json::Null) if optional => None,
            Some(Json::Num(n)) => Some(*n),
            Some(_) => return Err(invalid(format!("\"limits.{key}\" must be a number"))),
        };
        match (key, value) {
            ("maxEntries", Some(n)) => limits.max_entries = n,
            ("maxEntryBytes", Some(n)) => limits.max_entry_bytes = n,
            ("maxTotalBytes", Some(n)) => limits.max_total_bytes = n,
            ("compressionRatioFromBytes", v) => limits.compression_ratio_from_bytes = v,
            ("maxCompressionRatio", v) => limits.max_compression_ratio = v,
            _ => {}
        }
    }
    Ok(limits)
}

pub(super) fn short_hash(value: &JsValue) -> String {
    sha256(pen::encode(value).as_bytes())[..12].to_owned()
}

fn header_fields() -> Headers {
    vec![(
        "NodeChange".encode_utf16().collect(),
        HeaderValue::Names(
            RECORD_HEADER_FIELDS
                .iter()
                .map(|name| name.encode_utf16().collect())
                .collect(),
        ),
    )]
}

fn parse_buffer(op: Op<'_>) -> R<String> {
    let headers = matches!(field(op, "headers"), Some(Json::Bool(true)));
    parse_buffer_result(&file_of(op)?, headers, false)
}

/// `parseBufferResult(bytes, headers, inflatedSchema)` of `fig-io.ts`: `parseFigBuffer` as
/// digests; with `inflated_schema` the schema is digested inflated and `meta.json` loses its
/// `exported_at`, so a written archive compares by what it decodes to.
pub(super) fn parse_buffer_result(bytes: &[u8], headers: bool, inflated_schema: bool) -> R<String> {
    let kept = header_fields();
    let Parsed {
        canvas,
        images,
        fonts,
        fonts_json,
        thumbnail_png,
        meta_json,
    } = parse_fig_buffer(bytes, headers.then_some(&kept)).map_err(script_error)?;
    let nodes: Vec<JsValue> = canvas
        .node_changes
        .iter()
        .map(kiwi::Decoded::to_js)
        .collect();
    let mut result = JsObject::new();
    result.insert("nodeCount", JsValue::Number(nodes.len() as f64));
    result.insert(
        "nodeDigest",
        JsValue::string(&sha256(
            pen::encode(&JsValue::Array(nodes.clone())).as_bytes(),
        )),
    );
    result.insert(
        "nodeHashes",
        JsValue::Array(
            nodes
                .iter()
                .map(|n| JsValue::string(&short_hash(n)))
                .collect(),
        ),
    );
    if headers {
        let compiled = kiwi::Compiled::new(&canvas.schema, Some(&kept)).map_err(script_error)?;
        let mut wholes = Vec::new();
        for record in &canvas.node_changes {
            let whole = compiled
                .wholes(record, &canvas.data_raw)
                .map_err(script_error)?;
            wholes.push(match whole.into_iter().next() {
                None => JsValue::Null,
                Some(whole) => {
                    let mut one = vec![whole];
                    fig_kiwi::canvas::deduplicate_plugin_data(&mut one).map_err(script_error)?;
                    JsValue::string(&short_hash(&one[0].to_js()))
                }
            });
        }
        result.insert("wholeHashes", JsValue::Array(wholes));
    }
    result.insert(
        "blobs",
        JsValue::Array(canvas.blobs.iter().map(|b| describe(b)).collect()),
    );
    result.insert("images", entries(&images));
    result.insert("fonts", entries(&fonts));
    result.insert("fontsJSON", optional_string(fonts_json.as_ref()));
    result.insert(
        "figKiwiVersion",
        JsValue::Number(f64::from(canvas.fig_kiwi_version)),
    );
    if inflated_schema {
        let inflated = fig_kiwi::container::inflate_chunk(
            &canvas.fig_schema_deflated,
            &fig_kiwi::container::FIG_DATA_LIMITS,
        )
        .map_err(script_error)?;
        result.insert("figSchemaDeflated", describe(&inflated));
    } else {
        result.insert("figSchemaDeflated", describe(&canvas.fig_schema_deflated));
    }
    result.insert("kind", JsValue::string(canvas.kind.name()));
    result.insert("thumbnailPNG", describe_or_null(thumbnail_png.as_ref()));
    let meta_json = if inflated_schema {
        meta_json.map(|text| without_exported_at(&text))
    } else {
        meta_json
    };
    result.insert("metaJSON", optional_string(meta_json.as_ref()));
    Ok(pen::encode(&JsValue::Object(result)))
}

/// `text.replace(/,"exported_at":"[^"]*"/, '')`.
fn without_exported_at(text: &str) -> String {
    const START: &str = ",\"exported_at\":\"";
    let Some(at) = text.find(START) else {
        return text.to_owned();
    };
    let after = at + START.len();
    match text[after..].find('"') {
        Some(end) => format!("{}{}", &text[..at], &text[after + end + 1..]),
        None => text.to_owned(),
    }
}

/// The `.fig` file operations; `None` for any other op name.
pub fn ops(name: &str, op: Op<'_>) -> Option<R<String>> {
    Some(match name {
        "figFile" => (|| {
            let key = String::from_utf16_lossy(&text(op, "name")?.0);
            let data = base64(op, "data")?;
            FILES.with(|files| {
                let mut files = files.borrow_mut();
                match files.iter_mut().find(|(n, _)| *n == key) {
                    Some(slot) => slot.1 = data,
                    None => files.push((key, data)),
                }
            });
            Ok(pen::encode(&JsValue::Undefined))
        })(),
        "figReadVerifiedArchive" => (|| {
            let bytes = file_of(op)?;
            let archive =
                read_verified_archive(&bytes, &archive_limits(op)?).map_err(script_error)?;
            Ok(pen::encode(&entries(&archive)))
        })(),
        "figReadArchiveParts" => (|| {
            let parts = read_fig_archive_parts(&file_of(op)?).map_err(script_error)?;
            let result = object([
                ("schemaDeflated", describe(&parts.schema_deflated)),
                ("dataRaw", describe(&parts.data_raw)),
                (
                    "figKiwiVersion",
                    JsValue::Number(f64::from(parts.fig_kiwi_version)),
                ),
                ("kind", JsValue::string(parts.kind.name())),
                ("images", entries(&parts.images)),
                ("fonts", entries(&parts.fonts)),
                ("fontsJSON", optional_string(parts.fonts_json.as_ref())),
                (
                    "thumbnailPNG",
                    describe_or_null(parts.thumbnail_png.as_ref()),
                ),
                ("metaJSON", optional_string(parts.meta_json.as_ref())),
            ]);
            Ok(pen::encode(&JsValue::Object(result)))
        })(),
        "figParseBuffer" => parse_buffer(op),
        "figRecordPages" => (|| {
            let ids = match field(op, "ids") {
                Some(Json::Arr(items)) => items
                    .iter()
                    .map(|item| match item {
                        Json::Str(units) => Ok(String::from_utf16_lossy(units)),
                        _ => Err(invalid("\"ids\" must be a list of strings")),
                    })
                    .collect::<R<Vec<_>>>()?,
                _ => return Err(invalid("\"ids\" must be a list of strings")),
            };
            let pages = archive_record_pages(&file_of(op)?, &ids).map_err(script_error)?;
            Ok(pen::encode(&JsValue::Array(
                pages
                    .into_iter()
                    .map(|page| page.map_or(JsValue::Undefined, |p| JsValue::string(&p)))
                    .collect(),
            )))
        })(),
        _ => return None,
    })
}
