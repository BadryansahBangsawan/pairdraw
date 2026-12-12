//! The Rust port of `thumbnail.ts`'s `extractFigThumbnailFromReader`, over a byte slice.

#![forbid(unsafe_code)]

use serde_json::Value;

const EOCD_SIGNATURE: u32 = 0x0605_4b50;
const CENTRAL_SIGNATURE: u32 = 0x0201_4b50;
const LOCAL_SIGNATURE: u32 = 0x0403_4b50;
const EOCD_MIN_SIZE: usize = 22;
const MAX_ZIP_COMMENT: usize = 65_535;
const DEFAULT_MAX_TAIL: f64 = (4 * 1024 * 1024) as f64;
const DEFAULT_MAX_COMPRESSED: f64 = (8 * 1024 * 1024) as f64;
const DEFAULT_MAX_OUTPUT: f64 = (16 * 1024 * 1024) as f64;
const THUMBNAIL_NAME: &[u8] = b"thumbnail.png";

struct ThumbnailEntry {
    method: u16,
    compressed_size: u32,
    output_size: u32,
    local_offset: u32,
}

fn bytes_of(value: &Value) -> Vec<u8> {
    let Some(object) = value.as_object() else {
        return Vec::new();
    };
    object
        .get("$bytes")
        .or_else(|| object.get("$buffer"))
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(Value::as_u64)
                .map(|byte| byte as u8)
                .collect()
        })
        .unwrap_or_default()
}

fn u16_at(bytes: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(bytes.get(at..at + 2)?.try_into().ok()?))
}

fn u32_at(bytes: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?))
}

fn find_eocd(bytes: &[u8]) -> Option<usize> {
    if bytes.len() < EOCD_MIN_SIZE {
        return None;
    }
    (0..=bytes.len() - EOCD_MIN_SIZE)
        .rev()
        .find(|offset| u32_at(bytes, *offset) == Some(EOCD_SIGNATURE))
}

fn bounded_limit(value: Option<f64>, fallback: f64) -> f64 {
    match value {
        Some(number) if number.is_finite() && number > 0.0 => number,
        _ => fallback,
    }
}

fn is_png(bytes: &[u8]) -> bool {
    bytes.get(1..8) == Some(b"PNG\r\n\x1a\n") && {
        let fried = bytes.get(12..16) == Some(b"CgBI");
        let chunk = if fried { 28..32 } else { 12..16 };
        bytes.get(chunk) == Some(b"IHDR")
    }
}

/// PNG width and height from the IHDR chunk, big-endian.
fn png_dimensions(bytes: &[u8]) -> Option<(u32, u32)> {
    if !is_png(bytes) {
        return None;
    }
    let width = u32::from_be_bytes(bytes.get(16..20)?.try_into().ok()?);
    let height = u32::from_be_bytes(bytes.get(20..24)?.try_into().ok()?);
    Some((width, height))
}

fn usable_png(bytes: &[u8]) -> bool {
    png_dimensions(bytes).is_some_and(|(width, height)| width > 1 && height > 1)
}

fn find_thumbnail_entry(
    central: &[u8],
    max_compressed: f64,
    max_output: f64,
) -> Option<ThumbnailEntry> {
    let mut offset = 0;
    while offset + 46 <= central.len() {
        if u32_at(central, offset) != Some(CENTRAL_SIGNATURE) {
            return None;
        }
        let method = u16_at(central, offset + 10)?;
        let compressed_size = u32_at(central, offset + 20)?;
        let output_size = u32_at(central, offset + 24)?;
        let name_length = u16_at(central, offset + 28)? as usize;
        let next = offset
            + 46
            + name_length
            + u16_at(central, offset + 30)? as usize
            + u16_at(central, offset + 32)? as usize;
        if next > central.len() {
            return None;
        }
        let name = central.get(offset + 46..offset + 46 + name_length)?;
        if name == THUMBNAIL_NAME {
            if f64::from(compressed_size) > max_compressed || f64::from(output_size) > max_output {
                return None;
            }
            return Some(ThumbnailEntry {
                method,
                compressed_size,
                output_size,
                local_offset: u32_at(central, offset + 42)?,
            });
        }
        offset = next;
    }
    None
}

fn read_entry_payload(data: &[u8], entry: &ThumbnailEntry, max_output: f64) -> Option<Vec<u8>> {
    let start = entry.local_offset as usize;
    let header = data.get(start..data.len().min(start + 30))?;
    if header.len() < 30 || u32_at(header, 0) != Some(LOCAL_SIGNATURE) {
        return None;
    }
    let data_start = start + 30 + u16_at(header, 26)? as usize + u16_at(header, 28)? as usize;
    let end = data_start + entry.compressed_size as usize;
    if end > data.len() {
        return None;
    }
    let compressed = &data[data_start..end];
    if entry.method == 0 {
        return (compressed.len() == entry.output_size as usize && usable_png(compressed))
            .then(|| compressed.to_vec());
    }
    if entry.method != 8 {
        return None;
    }
    let output = fflate::inflate_sync_into(compressed, max_output as usize + 1).ok()?;
    (output.len() == entry.output_size as usize && usable_png(&output)).then_some(output)
}

fn limit(limits: &Value, key: &str) -> Option<f64> {
    limits.get(key).and_then(|value| match value {
        Value::Number(number) => number.as_f64(),
        _ => None,
    })
}

/// `extractFigThumbnailFromReader(reader, limits)` over a byte slice.
pub async fn extract_fig_thumbnail_from_reader(
    bytes: Value,
    limits: Value,
) -> Result<Value, String> {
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
    let data = bytes_of(&bytes);
    let size = data.len();
    if size < EOCD_MIN_SIZE {
        return Ok(Value::Null);
    }
    let max_central = bounded_limit(limit(&limits, "maxTailBytes"), DEFAULT_MAX_TAIL);
    let max_compressed =
        bounded_limit(limit(&limits, "maxCompressedBytes"), DEFAULT_MAX_COMPRESSED);
    let max_output = bounded_limit(limit(&limits, "maxOutputBytes"), DEFAULT_MAX_OUTPUT);
    let tail_size = size.min(EOCD_MIN_SIZE + MAX_ZIP_COMMENT);
    let tail_start = size - tail_size;
    let tail = &data[tail_start..];
    let Some(eocd) = find_eocd(tail) else {
        return Ok(Value::Null);
    };
    let central_size = u32_at(tail, eocd + 12).unwrap_or_default();
    let central_offset = u32_at(tail, eocd + 16).unwrap_or_default();
    if f64::from(central_size) > max_central
        || central_offset.saturating_add(central_size) as usize > size
    {
        return Ok(Value::Null);
    }
    let central_start = central_offset as usize;
    let central_end = central_start + central_size as usize;
    let central = if central_start >= tail_start && central_end <= size {
        &tail[central_start - tail_start..central_end - tail_start]
    } else {
        &data[central_start..central_end]
    };
    let Some(entry) = find_thumbnail_entry(central, max_compressed, max_output) else {
        return Ok(Value::Null);
    };
    match read_entry_payload(&data, &entry, max_output) {
        None => Ok(Value::Null),
        Some(output) => Ok(serde_json::json!({ "$bytes": output })),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png(width: u32, height: u32) -> Vec<u8> {
        let mut out = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR".to_vec();
        out.extend(width.to_be_bytes());
        out.extend(height.to_be_bytes());
        out
    }

    #[test]
    fn png_dimensions_read_ihdr() {
        assert_eq!(png_dimensions(&png(512, 300)), Some((512, 300)));
    }
}
