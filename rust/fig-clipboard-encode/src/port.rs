//! The Rust port of `packages/fig/src/clipboard/encode.ts`.

#![forbid(unsafe_code)]

use serde_json::{Map, Value};

fn base64(data: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for chunk in data.chunks(3) {
        let b0 = u32::from(chunk[0]);
        let b1 = chunk.get(1).map_or(0, |b| u32::from(*b));
        let b2 = chunk.get(2).map_or(0, |b| u32::from(*b));
        let value = (b0 << 16) | (b1 << 8) | b2;
        out.push(char::from(ALPHABET[(value >> 18) as usize & 63]));
        out.push(char::from(ALPHABET[(value >> 12) as usize & 63]));
        out.push(if chunk.len() > 1 {
            char::from(ALPHABET[(value >> 6) as usize & 63])
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            char::from(ALPHABET[value as usize & 63])
        } else {
            '='
        });
    }
    out
}

/// Port of `encodeFigmaClipboard` (`packages/fig/src/clipboard/encode.ts:9`).
pub fn encode_figma_clipboard(
    node_changes: Value,
    blobs: Value,
    paste_id: Value,
    asset_type: Value,
) -> Result<Value, String> {
    let asset_type = match &asset_type {
        Value::Object(map) if map.contains_key("$undefined") => Value::from("UNKNOWN"),
        other => other.clone(),
    };
    let blobs_message = match &blobs {
        Value::Array(items) => Value::Array(
            items
                .iter()
                .map(|bytes| {
                    let mut entry = Map::new();
                    entry.insert("bytes".to_owned(), bytes.clone());
                    Value::Object(entry)
                })
                .collect(),
        ),
        other => other.clone(),
    };
    let mut message = Map::new();
    message.insert("type".to_owned(), Value::from("NODE_CHANGES"));
    message.insert("sessionID".to_owned(), Value::from(0));
    message.insert("ackID".to_owned(), Value::from(0));
    message.insert("pasteID".to_owned(), paste_id.clone());
    message.insert("pasteFileKey".to_owned(), Value::from("pairdraw"));
    message.insert("pasteAssetType".to_owned(), asset_type);
    message.insert("nodeChanges".to_owned(), node_changes);
    message.insert("blobs".to_owned(), blobs_message);
    let schema = fig_kiwi::write::default_schema()?;
    let encoder = kiwi::Encoder::new(&schema)?;
    let message_text =
        serde_json::to_string(&Value::Object(message)).map_err(|error| error.to_string())?;
    let message_js = js_value::from_marker_json(&message_text)?;
    let binary = encoder
        .encode("Message", &message_js)
        .map_err(|error| error.strip_prefix("Error: ").unwrap_or(&error).to_owned())?;
    let schema_deflated = fflate::deflate_sync(fig_kiwi::write::default_schema_bytes());
    let data_compressed = fflate::deflate_sync(&binary);
    let mut canvas = Vec::with_capacity(8 + 12 + schema_deflated.len() + data_compressed.len());
    canvas.extend_from_slice(b"fig-kiwi");
    canvas.extend_from_slice(&101u32.to_le_bytes());
    canvas.extend_from_slice(&(schema_deflated.len() as u32).to_le_bytes());
    canvas.extend_from_slice(&schema_deflated);
    canvas.extend_from_slice(&(data_compressed.len() as u32).to_le_bytes());
    canvas.extend_from_slice(&data_compressed);
    let mut meta = String::from("{");
    meta.push_str("\"fileKey\":\"pairdraw\",");
    meta.push_str("\"pasteID\":");
    meta.push_str(&js_number_text(&paste_id));
    meta.push_str(",\"dataType\":\"scene\"}");
    let meta64 = base64(meta.as_bytes());
    let data64 = base64(&canvas);
    Ok(Value::from(format!(
        "<meta charset='utf-8'><span data-metadata=\"<!--(figmeta){meta64}(/figmeta)-->\"></span><span data-buffer=\"<!--(figma){data64}(/figma)-->\"></span>"
    )))
}

fn js_number_text(value: &Value) -> String {
    let number = match value {
        Value::Number(number) => number.as_f64(),
        Value::Object(map) => match map.get("$num").and_then(Value::as_str) {
            Some("NaN") => Some(f64::NAN),
            Some("Infinity") => Some(f64::INFINITY),
            Some("-Infinity") => Some(f64::NEG_INFINITY),
            Some(text) => text.parse().ok(),
            None => None,
        },
        _ => None,
    };
    match number {
        Some(number) if number.is_finite() => js_json::number_to_string(number),
        _ => "null".to_owned(),
    }
}
