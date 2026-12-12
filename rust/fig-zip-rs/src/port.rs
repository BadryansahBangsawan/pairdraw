//! The Rust port of `packages/fig/src/zip.ts`.

use serde_json::Value;

fn bytes_of(value: &Value) -> Result<Vec<u8>, String> {
    let items = match value {
        Value::Array(items) => items,
        Value::Object(map) => match map.get("$bytes").or_else(|| map.get("$buffer")) {
            Some(Value::Array(items)) => items,
            _ => return Ok(Vec::new()),
        },
        _ => return Ok(Vec::new()),
    };
    Ok(items
        .iter()
        .filter_map(Value::as_u64)
        .map(|byte| byte as u8)
        .collect())
}

fn limits_of(value: Option<&Value>) -> fig_kiwi::zip::ArchiveLimits {
    let mut limits = fig_kiwi::zip::DEFAULT_ARCHIVE_LIMITS;
    let Some(map) = value.and_then(Value::as_object) else {
        return limits;
    };
    if let Some(number) = map.get("maxEntries").and_then(Value::as_f64) {
        limits.max_entries = number;
    }
    if let Some(number) = map.get("maxEntryBytes").and_then(Value::as_f64) {
        limits.max_entry_bytes = number;
    }
    if let Some(number) = map.get("maxTotalBytes").and_then(Value::as_f64) {
        limits.max_total_bytes = number;
    }
    limits.compression_ratio_from_bytes =
        map.get("compressionRatioFromBytes").and_then(Value::as_f64);
    limits.max_compression_ratio = map.get("maxCompressionRatio").and_then(Value::as_f64);
    limits
}

/// `readVerifiedArchive(bytes, limits)`.
pub fn read_verified_archive(bytes: Value, limits: Value) -> Result<Value, String> {
    match &bytes {
        Value::Null => {
            return Err(
                "TypeError: Cannot read properties of null (reading 'byteLength')".to_owned(),
            );
        }
        Value::Object(map) if map.contains_key("$undefined") => {
            return Err(
                "TypeError: Cannot read properties of undefined (reading 'byteLength')".to_owned(),
            );
        }
        _ => {}
    }
    let data = bytes_of(&bytes)?;
    if data.get(..4) != Some(&[0x50, 0x4b, 0x03, 0x04]) {
        return Err("Not a .fig file: it does not start with a ZIP signature".to_owned());
    }
    if matches!(limits, Value::Null) {
        return Err("TypeError: Cannot read properties of null (reading 'maxEntries')".to_owned());
    }
    let entries = fig_kiwi::zip::read_verified_archive(&data, &limits_of(Some(&limits)))?;
    Ok(Value::Object(
        entries
            .into_iter()
            .map(|(name, data)| (name, serde_json::json!({ "$bytes": data })))
            .collect(),
    ))
}
