//! ADR-044 reply and written-file comparison shared by the host and stdio transcript replays.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use base64::Engine as _;
use serde_json::Value;

pub fn first_json_diff(expected: &Value, actual: &Value, path: &str) -> Option<String> {
    if expected == actual {
        return None;
    }
    match (expected, actual) {
        (Value::Object(eo), Value::Object(ao)) => {
            for (k, ev) in eo {
                let child_path = if path.is_empty() {
                    k.clone()
                } else {
                    format!("{path}.{k}")
                };
                match ao.get(k) {
                    Some(av) => {
                        if let Some(d) = first_json_diff(ev, av, &child_path) {
                            return Some(d);
                        }
                    }
                    None => return Some(format!("missing key at {child_path}: expected {ev}")),
                }
            }
            for (k, av) in ao {
                if !eo.contains_key(k) {
                    let child_path = if path.is_empty() {
                        k.clone()
                    } else {
                        format!("{path}.{k}")
                    };
                    return Some(format!("extra key at {child_path}: got {av}"));
                }
            }
            Some(format!("key order differs at {path}"))
        }
        (Value::Array(ea), Value::Array(aa)) => {
            if ea.len() != aa.len() {
                return Some(format!(
                    "array len differs at {path}: expected {}, got {}",
                    ea.len(),
                    aa.len()
                ));
            }
            for (i, (ev, av)) in ea.iter().zip(aa.iter()).enumerate() {
                let child_path = format!("{path}[{i}]");
                if let Some(d) = first_json_diff(ev, av, &child_path) {
                    return Some(d);
                }
            }
            None
        }
        _ => Some(format!("at {path}: expected {expected}, got {actual}")),
    }
}

const ADR040_MAX_CHANNEL_DIFF: u8 = 2;

/// Keys computed solely from the encoded image bytes (ADR-044).
fn is_encoded_bytes_key(key: &str) -> bool {
    matches!(key, "byteLength" | "sha256" | "hash" | "base64")
}

fn mime_matches_format(mime: &str, format: core_export::RasterFormat) -> bool {
    matches!(
        (mime, format),
        ("image/png", core_export::RasterFormat::Png)
            | ("image/jpeg", core_export::RasterFormat::Jpg)
            | ("image/webp", core_export::RasterFormat::Webp)
    )
}

fn decode_base64_raster(s: &str) -> Option<(Vec<u8>, core_export::RasterFormat)> {
    // Reject short or obviously non-base64 strings quickly.
    if s.len() < 16 {
        return None;
    }
    let bytes = base64::engine::general_purpose::STANDARD.decode(s).ok()?;
    let format = core_export::detect_raster_format(&bytes)?;
    Some((bytes, format))
}

fn strip_encoded_bytes_keys(
    obj: &serde_json::Map<String, Value>,
    other: &serde_json::Map<String, Value>,
) -> Value {
    let mut out = serde_json::Map::new();
    for (k, v) in obj {
        if is_encoded_bytes_key(k) && other.contains_key(k) {
            continue;
        }
        out.insert(k.clone(), v.clone());
    }
    Value::Object(out)
}

/// Compares a sibling text block next to a passing image block: e.g.
/// `Image from "export_image": {"mimeType":"image/png","byteLength":123,"width":10,...}`.
/// Only encoded-bytes keys (`byteLength`, `sha256`, `hash`, `base64`) are skipped; the prefix,
/// key order, and every other field stay exact.
fn compare_image_summary_text(expected: &str, actual: &str, path: &str) -> Result<(), String> {
    if expected == actual {
        return Ok(());
    }
    let (Some(exp_brace), Some(act_brace)) = (expected.find('{'), actual.find('{')) else {
        return Err(format!("at {path}: expected {expected:?}, got {actual:?}"));
    };
    if expected[..exp_brace] != actual[..act_brace] {
        return Err(format!("at {path}: expected {expected:?}, got {actual:?}"));
    }
    let (Ok(Value::Object(exp_obj)), Ok(Value::Object(act_obj))) = (
        serde_json::from_str::<Value>(&expected[exp_brace..]),
        serde_json::from_str::<Value>(&actual[act_brace..]),
    ) else {
        return Err(format!("at {path}: expected {expected:?}, got {actual:?}"));
    };
    let exp_clean = strip_encoded_bytes_keys(&exp_obj, &act_obj);
    let act_clean = strip_encoded_bytes_keys(&act_obj, &exp_obj);
    if serde_json::to_string(&exp_clean).unwrap() == serde_json::to_string(&act_clean).unwrap() {
        return Ok(());
    }
    Err(first_json_diff(&exp_clean, &act_clean, path)
        .unwrap_or_else(|| format!("at {path}: key order differs")))
}

/// Compares an MCP `{"type": "image", "data": "<b64>", "mimeType": "image/..."}` block under
/// ADR-044: same keys/order, same `mimeType`, decoded format matches `mimeType`, same dimensions,
/// every channel of every pixel within 2.
fn compare_mcp_image_block(
    eo: &serde_json::Map<String, Value>,
    ao: &serde_json::Map<String, Value>,
    path: &str,
) -> Result<(), String> {
    let e_keys: Vec<&str> = eo.keys().map(String::as_str).collect();
    let a_keys: Vec<&str> = ao.keys().map(String::as_str).collect();
    if e_keys != a_keys {
        return Err(
            first_json_diff(&Value::Object(eo.clone()), &Value::Object(ao.clone()), path)
                .unwrap_or_else(|| format!("key order differs at {path}")),
        );
    }
    for (k, ev) in eo {
        if k == "data" {
            continue;
        }
        let av = &ao[k];
        if serde_json::to_string(ev).unwrap() != serde_json::to_string(av).unwrap() {
            return Err(first_json_diff(ev, av, &format!("{path}.{k}"))
                .unwrap_or_else(|| format!("at {path}.{k} differs")));
        }
    }
    let mime = eo
        .get("mimeType")
        .and_then(Value::as_str)
        .ok_or_else(|| format!("at {path}.mimeType: missing string mimeType"))?;
    let exp_b64 = eo
        .get("data")
        .and_then(Value::as_str)
        .ok_or_else(|| format!("at {path}.data: missing base64 string"))?;
    let act_b64 = ao
        .get("data")
        .and_then(Value::as_str)
        .ok_or_else(|| format!("at {path}.data: missing base64 string"))?;
    let exp_bytes = base64::engine::general_purpose::STANDARD
        .decode(exp_b64)
        .map_err(|e| format!("at {path}.data: invalid expected base64: {e}"))?;
    let act_bytes = base64::engine::general_purpose::STANDARD
        .decode(act_b64)
        .map_err(|e| format!("at {path}.data: invalid actual base64: {e}"))?;
    let (exp_fmt, _) = core_export::decode_raster(&exp_bytes)
        .map_err(|e| format!("at {path}.data: expected {e}"))?;
    if !mime_matches_format(mime, exp_fmt) {
        return Err(format!(
            "at {path}.data: mimeType {mime} does not match decoded format {exp_fmt:?}"
        ));
    }
    core_export::compare_raster_bytes(&exp_bytes, &act_bytes, ADR040_MAX_CHANNEL_DIFF)
        .map_err(|e| format!("at {path}.data: {e}"))
}

/// Compares any JSON value (reply or dump) under ADR-044: base64 PNG/JPEG/WebP payloads are
/// compared by decoded pixels (within 2 per channel); sibling encoded-bytes-only fields are
/// skipped only when the decoded image(s) pass; every other field and key order stays exact.
pub fn compare_value_adr044(expected: &Value, actual: &Value, path: &str) -> Result<(), String> {
    if serde_json::to_string(expected).unwrap() == serde_json::to_string(actual).unwrap() {
        return Ok(());
    }
    match (expected, actual) {
        (Value::Object(eo), Value::Object(ao)) => {
            // MCP reply with a `content` array containing at least one `type: "image"` block.
            if let (Some(Value::Array(ec)), Some(Value::Array(ac))) =
                (eo.get("content"), ao.get("content"))
                && ec.len() == ac.len()
                && ec
                    .iter()
                    .any(|item| item.get("type").and_then(Value::as_str) == Some("image"))
            {
                let e_keys: Vec<&str> = eo.keys().map(String::as_str).collect();
                let a_keys: Vec<&str> = ao.keys().map(String::as_str).collect();
                if e_keys != a_keys {
                    return Err(first_json_diff(expected, actual, path)
                        .unwrap_or_else(|| format!("key order differs at {path}")));
                }
                for (k, ev) in eo {
                    if k == "content" {
                        continue;
                    }
                    compare_value_adr044(ev, &ao[k], &format!("{path}.{k}"))?;
                }
                // First verify every image block passes ADR-044.
                let mut is_image_idx = vec![false; ec.len()];
                for (i, (eb, ab)) in ec.iter().zip(ac.iter()).enumerate() {
                    let block_path = format!("{path}.content[{i}]");
                    let exp_is_img = eb.get("type").and_then(Value::as_str) == Some("image");
                    let act_is_img = ab.get("type").and_then(Value::as_str) == Some("image");
                    if exp_is_img || act_is_img {
                        let (Some(ebo), Some(abo)) = (eb.as_object(), ab.as_object()) else {
                            return Err(format!("at {block_path}: expected image block"));
                        };
                        compare_mcp_image_block(ebo, abo, &block_path)?;
                        is_image_idx[i] = true;
                    }
                }
                // Now verify every non-image block strictly (skipping only encoded-bytes keys in
                // the companion summary text).
                for (i, (eb, ab)) in ec.iter().zip(ac.iter()).enumerate() {
                    if is_image_idx[i] {
                        continue;
                    }
                    let block_path = format!("{path}.content[{i}]");
                    if let (Some(ebo), Some(abo)) = (eb.as_object(), ab.as_object())
                        && ebo.get("type").and_then(Value::as_str) == Some("text")
                        && abo.get("type").and_then(Value::as_str) == Some("text")
                    {
                        let e_keys: Vec<&str> = ebo.keys().map(String::as_str).collect();
                        let a_keys: Vec<&str> = abo.keys().map(String::as_str).collect();
                        if e_keys != a_keys {
                            return Err(first_json_diff(eb, ab, &block_path)
                                .unwrap_or_else(|| format!("key order differs at {block_path}")));
                        }
                        for (k, ev) in ebo {
                            if k == "text" {
                                let (Some(es), Some(as_)) = (ev.as_str(), abo[k].as_str()) else {
                                    return Err(format!("at {block_path}.text: expected string"));
                                };
                                compare_image_summary_text(es, as_, &format!("{block_path}.text"))?;
                            } else {
                                compare_value_adr044(ev, &abo[k], &format!("{block_path}.{k}"))?;
                            }
                        }
                    } else {
                        compare_value_adr044(eb, ab, &block_path)?;
                    }
                }
                return Ok(());
            }

            // Generic object: check for base64 raster image fields on both sides.
            let mut passed_image_keys: Vec<String> = Vec::new();
            for (k, ev) in eo {
                if let (Some(es), Some(Value::String(as_))) = (ev.as_str(), ao.get(k))
                    && let (Some((eb, _)), Some((ab, _))) =
                        (decode_base64_raster(es), decode_base64_raster(as_))
                {
                    let child_path = format!("{path}.{k}");
                    core_export::compare_raster_bytes(&eb, &ab, ADR040_MAX_CHANNEL_DIFF)
                        .map_err(|e| format!("at {child_path}: {e}"))?;
                    passed_image_keys.push(k.clone());
                }
            }
            let skip_encoded = !passed_image_keys.is_empty();
            let e_keys: Vec<&str> = eo
                .keys()
                .map(String::as_str)
                .filter(|k| {
                    !passed_image_keys.iter().any(|p| p == k)
                        && !(skip_encoded && is_encoded_bytes_key(k) && ao.contains_key(*k))
                })
                .collect();
            let a_keys: Vec<&str> = ao
                .keys()
                .map(String::as_str)
                .filter(|k| {
                    !passed_image_keys.iter().any(|p| p == k)
                        && !(skip_encoded && is_encoded_bytes_key(k) && eo.contains_key(*k))
                })
                .collect();
            for k in &e_keys {
                let child_path = format!("{path}.{k}");
                match ao.get(*k) {
                    Some(av) => compare_value_adr044(&eo[*k], av, &child_path)?,
                    None => {
                        return Err(format!("missing key at {child_path}: expected {}", eo[*k]));
                    }
                }
            }
            for k in &a_keys {
                if !eo.contains_key(*k) {
                    let child_path = format!("{path}.{k}");
                    return Err(format!("extra key at {child_path}: got {}", ao[*k]));
                }
            }
            if e_keys != a_keys {
                return Err(format!("key order differs at {path}"));
            }
            Ok(())
        }
        (Value::Array(ea), Value::Array(aa)) => {
            if ea.len() != aa.len() {
                return Err(format!(
                    "array len differs at {path}: expected {}, got {}",
                    ea.len(),
                    aa.len()
                ));
            }
            for (i, (ev, av)) in ea.iter().zip(aa.iter()).enumerate() {
                compare_value_adr044(ev, av, &format!("{path}[{i}]"))?;
            }
            Ok(())
        }
        (Value::String(es), Value::String(as_)) => {
            if let (Some((eb, _)), Some((ab, _))) =
                (decode_base64_raster(es), decode_base64_raster(as_))
            {
                return core_export::compare_raster_bytes(&eb, &ab, ADR040_MAX_CHANNEL_DIFF)
                    .map_err(|e| format!("at {path}: {e}"));
            }
            Err(format!("at {path}: expected {expected}, got {actual}"))
        }
        _ => Err(format!("at {path}: expected {expected}, got {actual}")),
    }
}

/// Verifies every recorded file in `written_files` against what the replay wrote under `mcp_root`.
/// Raster images (PNG/JPEG/WebP) are compared by decoded pixels under ADR-044 (each channel within
/// 2); non-raster files (SVG, PDF, TSX, etc.) are compared byte for byte.
/// Returns the set of absolute paths whose raster comparison passed ADR-044, so the companion
/// `{ "written", "byteLength" }` reply skips `byteLength` only when the decoded image passed.
pub fn verify_written_files(
    mcp_root: &str,
    written_files: &BTreeMap<String, String>,
) -> Result<BTreeSet<String>, String> {
    let mut verified_raster_paths = BTreeSet::new();
    for (rel_path, expected_b64) in written_files {
        let expected_bytes = base64::engine::general_purpose::STANDARD
            .decode(expected_b64)
            .map_err(|e| format!("writtenFiles[{rel_path:?}]: invalid expected base64: {e}"))?;
        // A recording writes `out/x.png`; the reply names the file with the system's own separators.
        let full_path: PathBuf = Path::new(mcp_root).join(rel_path).components().collect();
        let actual_bytes = fs::read(&full_path).map_err(|e| {
            format!(
                "writtenFiles[{rel_path:?}]: failed to read {}: {e}",
                full_path.display()
            )
        })?;
        if core_export::detect_raster_format(&expected_bytes).is_some() {
            core_export::compare_raster_bytes(
                &expected_bytes,
                &actual_bytes,
                ADR040_MAX_CHANNEL_DIFF,
            )
            .map_err(|e| format!("writtenFiles[{rel_path:?}]: {e}"))?;
            verified_raster_paths.insert(full_path.to_string_lossy().into_owned());
        } else if expected_bytes != actual_bytes {
            let first_diff = expected_bytes
                .iter()
                .zip(actual_bytes.iter())
                .position(|(a, b)| a != b)
                .unwrap_or_else(|| expected_bytes.len().min(actual_bytes.len()));
            return Err(format!(
                "writtenFiles[{rel_path:?}]: bytes differ at offset {first_diff} (expected {} bytes, got {} bytes)",
                expected_bytes.len(),
                actual_bytes.len()
            ));
        }
    }
    Ok(verified_raster_paths)
}

pub fn compare_reply_with_written_files(
    expected: &Value,
    actual: &Value,
    verified_raster_paths: &BTreeSet<String>,
    path: &str,
) -> Result<(), String> {
    if !verified_raster_paths.is_empty()
        && let (Some(eo), Some(ao)) = (expected.as_object(), actual.as_object())
        && eo.keys().eq(ao.keys())
        && let (Some(Value::Array(ec)), Some(Value::Array(ac))) =
            (eo.get("content"), ao.get("content"))
        && ec.len() == 1
        && ac.len() == 1
        && let (Some(eb), Some(ab)) = (ec[0].as_object(), ac[0].as_object())
        && eb.keys().eq(ab.keys())
        && eb.get("type").and_then(Value::as_str) == Some("text")
        && ab.get("type").and_then(Value::as_str) == Some("text")
        && let (Some(et), Some(at)) = (
            eb.get("text").and_then(Value::as_str),
            ab.get("text").and_then(Value::as_str),
        )
        && let Ok(Value::Object(parsed_exp)) = serde_json::from_str::<Value>(et)
        && let Some(written) = parsed_exp.get("written").and_then(Value::as_str)
        && verified_raster_paths.contains(written)
    {
        for (k, ev) in eo {
            if k != "content" {
                compare_value_adr044(ev, &ao[k], &format!("{path}.{k}"))?;
            }
        }
        for (k, ev) in eb {
            if k != "text" {
                compare_value_adr044(ev, &ab[k], &format!("{path}.content[0].{k}"))?;
            }
        }
        return compare_image_summary_text(et, at, &format!("{path}.content[0].text"));
    }
    compare_value_adr044(expected, actual, path)
}

/// The recorded text with the recorder's root folder turned into the replay's.
pub fn with_root(text: &str, recorded: &str, root: &str) -> String {
    if cfg!(windows) {
        with_windows_root(text, recorded, root)
    } else {
        text.replace(recorded, root)
    }
}

/// On Windows the path after the root has backslashes too, and a text that is JSON holds each of them twice.
fn with_windows_root(text: &str, recorded: &str, root: &str) -> String {
    let is_json = serde_json::from_str::<Value>(text).is_ok();
    let mut parts = text.split(recorded);
    let mut out = parts.next().unwrap_or_default().to_owned();
    for part in parts {
        let end = part.find(['"', '\n', ')']).unwrap_or(part.len());
        let path = format!("{root}{}", part[..end].replace('/', "\\"));
        if is_json {
            out.push_str(&path.replace('\\', "\\\\"));
        } else {
            out.push_str(&path);
        }
        out.push_str(&part[end..]);
    }
    out
}

/// Normalizes the recorded document reply's nondeterministic current page identity to the
/// constants the real-app recorder writes (`app-record.ts` `normaliseDocumentLine`). Replay
/// harnesses call this on replies; production replies keep the host's actual page.
pub fn normalize_recorded_document_target(reply: &mut Value) {
    let Some(items) = reply.get_mut("content").and_then(Value::as_array_mut) else {
        return;
    };
    for item in items {
        let Some(Value::String(text)) = item.get_mut("text") else {
            continue;
        };
        replace_quoted_field(text, "pageId", "0:1");
        replace_quoted_field(text, "pageName", "Page 1");
    }
}

fn replace_quoted_field(text: &mut String, key: &str, value: &str) {
    let needle = format!("\"{key}\": \"");
    let Some(at) = text.find(&needle) else {
        return;
    };
    let start = at + needle.len();
    let Some(end_offset) = text[start..].find('"') else {
        return;
    };
    text.replace_range(start..start + end_offset, value);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_recorded_path_is_spelled_the_windows_way() {
        let turned = |text: &str| with_windows_root(text, "/r/root", r"C:\a");
        assert_eq!(
            turned(r#"{"written":"/r/root/out/x.png","n":1}"#),
            r#"{"written":"C:\\a\\out\\x.png","n":1}"#
        );
        assert_eq!(turned("outside /r/root"), r"outside C:\a");
        assert_eq!(turned("a/b"), "a/b");
    }
}
