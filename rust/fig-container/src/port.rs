//! The Rust port of `packages/fig/src/index.ts` (the fig-kiwi container API).

#![forbid(unsafe_code)]

use serde_json::{Map, Value};

fn undefined() -> Value {
    serde_json::json!({ "$undefined": true })
}

/// The bytes of a `Uint8Array`, `ArrayBuffer` or Node `Buffer` argument.
fn bytes_of(value: &Value) -> Option<Vec<u8>> {
    let object = value.as_object()?;
    let items = object
        .get("$bytes")
        .or_else(|| object.get("$buffer"))
        .and_then(Value::as_array)?;
    Some(
        items
            .iter()
            .filter_map(Value::as_u64)
            .map(|byte| byte as u8)
            .collect(),
    )
}

/// `parseFigKiwiChunks`'s guards on a junk argument, then the chunks themselves.
fn chunks_of(bytes: &Value) -> Result<Option<Vec<Vec<u8>>>, String> {
    match bytes {
        Value::Null => {
            return Err("TypeError: Cannot read properties of null (reading 'slice')".to_owned());
        }
        Value::Object(map) if map.contains_key("$undefined") => {
            return Err(
                "TypeError: Cannot read properties of undefined (reading 'slice')".to_owned(),
            );
        }
        Value::String(_) | Value::Array(_) => {
            return Err(
                "TypeError: The \"list\" argument must be an instance of SharedArrayBuffer, ArrayBuffer or ArrayBufferView."
                    .to_owned(),
            );
        }
        _ => {}
    }
    let Some(data) = bytes_of(bytes) else {
        return Err("TypeError: binary.slice is not a function".to_owned());
    };
    Ok(fig_kiwi::container::parse_chunks(&data)?
        .map(|chunks| chunks.into_iter().map(<[u8]>::to_vec).collect()))
}

/// Port of `readFigContainer` (`packages/fig/src/index.ts:112`).
pub fn read_fig_container(bytes: Value, options: Value) -> Result<Value, String> {
    let Some(chunks) = chunks_of(&bytes)? else {
        return Err("Invalid fig-kiwi container".to_owned());
    };
    let [schema_deflated, data_deflated, ..] = chunks.as_slice() else {
        return Err("Invalid fig-kiwi container".to_owned());
    };
    let data_raw =
        fig_kiwi::container::decompress_data(data_deflated, &fig_kiwi::container::FIG_DATA_LIMITS)?;
    let file_name = match &options {
        Value::Object(map) if map.contains_key("$undefined") => undefined(),
        Value::Null => {
            return Err(
                "TypeError: Cannot read properties of null (reading 'fileName')".to_owned(),
            );
        }
        options => options.get("fileName").cloned().unwrap_or_else(undefined),
    };
    let bytes_value = match &bytes {
        Value::Object(map) if map.contains_key("$bytes") || map.contains_key("$buffer") => {
            bytes.clone()
        }
        _ => undefined(),
    };
    let mut source = Map::new();
    source.insert("bytes".to_owned(), bytes_value);
    source.insert("fileName".to_owned(), file_name);
    let mut out = Map::new();
    out.insert(
        "schemaDeflated".to_owned(),
        serde_json::json!({ "$bytes": schema_deflated }),
    );
    out.insert(
        "dataRaw".to_owned(),
        serde_json::json!({ "$bytes": data_raw }),
    );
    out.insert("source".to_owned(), Value::Object(source));
    Ok(Value::Object(out))
}

fn length_error(value: Option<&Value>) -> String {
    match value {
        Some(Value::Null) => {
            "TypeError: Cannot read properties of null (reading 'length')".to_owned()
        }
        _ => "TypeError: Cannot read properties of undefined (reading 'length')".to_owned(),
    }
}

fn js_number(value: &Value) -> Option<f64> {
    match value {
        Value::Number(number) => number.as_f64(),
        Value::Object(map) => {
            let text = map.get("$num")?.as_str()?;
            Some(match text {
                "NaN" => f64::NAN,
                "Infinity" => f64::INFINITY,
                "-Infinity" => f64::NEG_INFINITY,
                other => other.parse().ok()?,
            })
        }
        _ => None,
    }
}

/// Port of `writeFigContainer` (`packages/fig/src/index.ts:126`).
pub fn write_fig_container(document: Value, options: Value) -> Result<Value, String> {
    let document = match &document {
        Value::Object(map) if !map.contains_key("$undefined") => document.clone(),
        Value::Null => {
            return Err(
                "TypeError: Cannot read properties of null (reading 'schemaDeflated')".to_owned(),
            );
        }
        Value::Object(map) if map.contains_key("$undefined") => {
            return Err(
                "TypeError: Cannot read properties of undefined (reading 'schemaDeflated')"
                    .to_owned(),
            );
        }
        _ => {
            return Err(
                "TypeError: Cannot read properties of undefined (reading 'length')".to_owned(),
            );
        }
    };
    let version = match &options {
        Value::Object(map) if map.contains_key("$undefined") => None,
        Value::Null => {
            return Err("TypeError: Cannot read properties of null (reading 'version')".to_owned());
        }
        options => options.get("version").and_then(js_number),
    };
    let raw_field = document.get("dataRaw");
    let Some(raw) = raw_field.and_then(bytes_of) else {
        return Err(length_error(raw_field));
    };
    let schema_field = document.get("schemaDeflated");
    let Some(schema) = schema_field.and_then(bytes_of) else {
        return Err(length_error(schema_field));
    };
    let compressed = fflate::deflate_sync(&raw);
    let version = version.map_or(101, |version| {
        if version.is_finite() {
            version.trunc().rem_euclid(4_294_967_296.0) as u32
        } else {
            0
        }
    });
    let mut out = Vec::with_capacity(8 + 12 + schema.len() + compressed.len());
    out.extend_from_slice(b"fig-kiwi");
    out.extend_from_slice(&version.to_le_bytes());
    out.extend_from_slice(&(schema.len() as u32).to_le_bytes());
    out.extend_from_slice(&schema);
    out.extend_from_slice(&(compressed.len() as u32).to_le_bytes());
    out.extend_from_slice(&compressed);
    Ok(serde_json::json!({ "$bytes": out }))
}
