//! The clipboard writer of `packages/fig/src/clipboard/encode.ts`: what Copy puts on the system
//! clipboard, read by Figma, the web app and every window of the desktop app.

use js_value::{JsObject, JsValue};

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
    node_changes: JsValue,
    blobs: JsValue,
    paste_id: &JsValue,
    asset_type: JsValue,
) -> Result<String, String> {
    let blobs = match blobs {
        JsValue::Array(items) => JsValue::Array(
            items
                .into_iter()
                .map(|bytes| {
                    let mut entry = JsObject::new();
                    entry.insert("bytes", bytes);
                    JsValue::Object(entry)
                })
                .collect(),
        ),
        other => other,
    };
    let mut message = JsObject::new();
    message.insert("type", JsValue::string("NODE_CHANGES"));
    message.insert("sessionID", JsValue::Number(0.0));
    message.insert("ackID", JsValue::Number(0.0));
    message.insert("pasteID", paste_id.clone());
    message.insert("pasteFileKey", JsValue::string("pairdraw"));
    message.insert(
        "pasteAssetType",
        match asset_type {
            JsValue::Undefined => JsValue::string("UNKNOWN"),
            other => other,
        },
    );
    message.insert("nodeChanges", node_changes);
    message.insert("blobs", blobs);
    let schema = fig_kiwi::write::default_schema()?;
    let binary = kiwi::Encoder::new(&schema)?
        .encode("Message", &JsValue::Object(message))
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
    let paste_id = match paste_id {
        JsValue::Number(number) if number.is_finite() => js_json::number_to_string(*number),
        _ => "null".to_owned(),
    };
    let meta64 = base64(
        format!("{{\"fileKey\":\"pairdraw\",\"pasteID\":{paste_id},\"dataType\":\"scene\"}}")
            .as_bytes(),
    );
    let data64 = base64(&canvas);
    Ok(format!(
        "<meta charset='utf-8'><span data-metadata=\"<!--(figmeta){meta64}(/figmeta)-->\"></span><span data-buffer=\"<!--(figma){data64}(/figma)-->\"></span>"
    ))
}
