//! Minimal file store and canonical archive dump (`parseBufferResult`) for `core-fig-patch`.

use std::cell::RefCell;

use fig_kiwi::canvas::parse_fig_buffer;
use js_json::Json;
use js_value::{JsObject, JsValue};
use sg_script::Op;
use sg_script::read::{field, invalid, text};
use sha2::{Digest, Sha256};

use crate::R;

thread_local! {
    static FILES: RefCell<Vec<(String, Vec<u8>)>> = const { RefCell::new(Vec::new()) };
}

pub fn reset_files() {
    FILES.with(|files| files.borrow_mut().clear());
}

pub fn object<const N: usize>(entries: [(&str, JsValue); N]) -> JsObject {
    entries.into_iter().collect()
}

pub fn script_error(error: String) -> String {
    let named = error.split_once(": ").is_some_and(|(name, _)| {
        (name == "InvalidOp" || name.ends_with("Error")) && name.chars().all(char::is_alphanumeric)
    });
    if named {
        error
    } else {
        format!("Error: {error}")
    }
}

fn base64_field(op: Op<'_>, key: &str) -> R<Vec<u8>> {
    match field(op, key) {
        Some(Json::Str(units)) => pen::images::decode_base64(units),
        _ => Err(invalid(format!("\"{key}\" must be a string"))),
    }
}

pub fn store_file(op: Op<'_>) -> R<String> {
    let name = text(op, "name")?.to_string();
    let data = base64_field(op, "data")?;
    FILES.with(|files| {
        let mut files = files.borrow_mut();
        files.retain(|(n, _)| *n != name);
        files.push((name, data));
    });
    Ok(pen::encode(&JsValue::Undefined))
}

pub fn file_of(op: Op<'_>) -> R<Vec<u8>> {
    if let Some(v) = field(op, "file") {
        let Json::Str(u) = v else {
            return Err(invalid("\"file\" must be a string"));
        };
        let name = String::from_utf16_lossy(u);
        FILES.with(|files| {
            files
                .borrow()
                .iter()
                .find(|(n, _)| *n == name)
                .map(|(_, d)| d.clone())
                .ok_or_else(|| invalid(format!("no stored file \"{name}\"")))
        })
    } else {
        base64_field(op, "data")
    }
}

fn describe(bytes: &[u8]) -> JsValue {
    JsValue::Object(object([
        ("size", JsValue::Number(bytes.len() as f64)),
        (
            "sha256",
            JsValue::string(&format!("{:x}", Sha256::digest(bytes))),
        ),
    ]))
}

fn describe_opt(bytes: Option<&[u8]>) -> JsValue {
    bytes.map_or(JsValue::Null, describe)
}

fn entries(list: &[(String, Vec<u8>)]) -> JsValue {
    JsValue::Array(
        list.iter()
            .map(|(name, data)| {
                JsValue::Object(object([
                    ("name", JsValue::string(name)),
                    ("size", JsValue::Number(data.len() as f64)),
                    (
                        "sha256",
                        JsValue::string(&format!("{:x}", Sha256::digest(data))),
                    ),
                ]))
            })
            .collect(),
    )
}

fn short_hash(value: &JsValue) -> JsValue {
    let encoded = pen::encode(value);
    let hex = format!("{:x}", Sha256::digest(encoded.as_bytes()));
    JsValue::string(&hex[..12])
}

fn strip_exported_at(meta: &str) -> String {
    let needle = ",\"exported_at\":\"";
    let Some(start) = meta.find(needle) else {
        return meta.to_owned();
    };
    let rest = &meta[start + needle.len()..];
    let Some(end) = rest.find('"') else {
        return meta.to_owned();
    };
    format!("{}{}", &meta[..start], &rest[end + 1..])
}

pub fn parse_buffer_result(bytes: &[u8], _headers: bool, inflated_schema: bool) -> R<String> {
    let parsed = parse_fig_buffer(bytes, None).map_err(script_error)?;
    let node_values: Vec<JsValue> = parsed
        .canvas
        .node_changes
        .iter()
        .map(kiwi::Decoded::to_js)
        .collect();
    let node_hashes: Vec<JsValue> = node_values.iter().map(short_hash).collect();
    let all_nodes = JsValue::Array(node_values);
    let node_digest = format!("{:x}", Sha256::digest(pen::encode(&all_nodes).as_bytes()));
    let schema_bytes = if inflated_schema {
        fig_kiwi::container::inflate_chunk(
            &parsed.canvas.fig_schema_deflated,
            &fig_kiwi::container::FIG_DATA_LIMITS,
        )
        .map_err(script_error)?
    } else {
        parsed.canvas.fig_schema_deflated.clone()
    };
    let meta = match &parsed.meta_json {
        None => JsValue::Null,
        Some(m) if inflated_schema => JsValue::string(&strip_exported_at(m)),
        Some(m) => JsValue::string(m),
    };
    let out = object([
        (
            "nodeCount",
            JsValue::Number(parsed.canvas.node_changes.len() as f64),
        ),
        ("nodeDigest", JsValue::string(&node_digest)),
        ("nodeHashes", JsValue::Array(node_hashes)),
        (
            "blobs",
            JsValue::Array(parsed.canvas.blobs.iter().map(|b| describe(b)).collect()),
        ),
        ("images", entries(&parsed.images)),
        ("fonts", entries(&parsed.fonts)),
        (
            "fontsJSON",
            parsed
                .fonts_json
                .as_deref()
                .map_or(JsValue::Null, JsValue::string),
        ),
        (
            "figKiwiVersion",
            JsValue::Number(f64::from(parsed.canvas.fig_kiwi_version)),
        ),
        ("figSchemaDeflated", describe(&schema_bytes)),
        ("kind", JsValue::string(parsed.canvas.kind.name())),
        (
            "thumbnailPNG",
            describe_opt(parsed.thumbnail_png.as_deref()),
        ),
        ("metaJSON", meta),
    ]);
    Ok(pen::encode(&JsValue::Object(out)))
}
