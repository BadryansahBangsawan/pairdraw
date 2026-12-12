//! The Rust port of `packages/kiwi/src/fig/`.
//!
//! The originals are typed but run as plain JavaScript, so every argument arrives as a
//! JavaScript value (`port/jsv.rs`) and is read the way the original reads it.

#![forbid(unsafe_code)]

mod container;
mod jsv;
mod kiwi;
mod pinned;

use std::sync::atomic::{AtomicBool, Ordering};

use serde_json::{Value, json};

use jsv::{Js, JsObject};

/// `compiledSchema !== null`: set the first time a message is encoded or decoded.
static COMPILED: AtomicBool = AtomicBool::new(false);

fn compiled_schema() -> &'static kiwi::Schema {
    COMPILED.store(true, Ordering::Relaxed);
    kiwi::schema()
}

fn bytes(data: &[u8]) -> Value {
    jsv::bytes_value(data)
}

/// Port of `getSchemaBytes` (`packages/kiwi/src/fig/codec.ts:42`).
pub fn get_schema_bytes() -> Result<serde_json::Value, String> {
    Ok(bytes(&kiwi::schema().binary()))
}

/// Port of `isCodecReady` (`packages/kiwi/src/fig/codec.ts:49`).
pub fn is_codec_ready() -> Result<bool, String> {
    Ok(COMPILED.load(Ordering::Relaxed))
}

/// Port of `compress` (`packages/kiwi/src/fig/codec.ts:56`).
pub fn compress(data: serde_json::Value) -> Result<serde_json::Value, String> {
    Ok(data)
}

/// `decompress`, on a JavaScript value: the value itself unless it is zstd data.
fn decompress_js(data: Js) -> Result<Js, String> {
    if !container::is_zstd(&data)? {
        return Ok(data);
    }
    Ok(Js::Bytes(container::decompress_data(
        &data,
        &Js::Undefined,
    )?))
}

/// Port of `decompress` (`packages/kiwi/src/fig/codec.ts:63`).
pub fn decompress(data: serde_json::Value) -> Result<serde_json::Value, String> {
    let js = jsv::from_value(&data)?;
    if !container::is_zstd(&js)? {
        return Ok(data);
    }
    jsv::to_value(&decompress_js(js)?)
}

/// Port of `encodeMessage` (`packages/kiwi/src/fig/codec.ts:72`).
pub fn encode_message(message: serde_json::Value) -> Result<serde_json::Value, String> {
    let out = compiled_schema().encode_message(&jsv::from_value(&message)?)?;
    Ok(bytes(&out))
}

/// JS truthiness of a value.
fn truthy(value: &Js) -> bool {
    match value {
        Js::Null | Js::Undefined => false,
        Js::Bool(flag) => *flag,
        Js::Number(number) => *number != 0.0 && !number.is_nan(),
        Js::String(units) => !units.is_empty(),
        _ => true,
    }
}

/// Port of `decodeMessage` (`packages/kiwi/src/fig/codec.ts:79`).
pub fn decode_message(data: serde_json::Value) -> Result<serde_json::Value, String> {
    let schema = compiled_schema();
    let data = decompress_js(jsv::from_value(&data)?)?;
    let bytes = match data {
        Js::Bytes(data) | Js::Buffer(data) => data,
        other if !truthy(&other) => Vec::new(),
        _ => return Err("Must initialize a ByteBuffer with a Uint8Array".into()),
    };
    schema.decode_message(&bytes)
}

/// Port of `peekMessageType` (`packages/kiwi/src/fig/codec.ts:86`).
pub fn peek_message_type(data: serde_json::Value) -> Result<serde_json::Value, String> {
    let peek = || kiwi_message_type(&decompress_js(jsv::from_value(&data)?)?);
    Ok(peek().unwrap_or(Value::Null))
}

/// Port of `createNodeChangesMessage` (`packages/kiwi/src/fig/codec.ts:506`).
pub fn create_node_changes_message(
    session_id: f64,
    reconnect_sequence_number: f64,
    node_changes: serde_json::Value,
    ack_id: Option<f64>,
) -> Result<serde_json::Value, String> {
    Ok(json!({
        "type": "NODE_CHANGES",
        "sessionID": crate::js::number(session_id),
        "ackID": crate::js::number(ack_id.unwrap_or(1.0)),
        "reconnectSequenceNumber": crate::js::number(reconnect_sequence_number),
        "nodeChanges": node_changes,
    }))
}

fn solid(color: Js) -> Js {
    Js::Array(vec![jsv::object([
        ("type", Js::string("SOLID")),
        ("color", color),
        ("opacity", Js::Number(1.0)),
        ("visible", Js::Bool(true)),
        ("blendMode", Js::string("NORMAL")),
    ])])
}

/// Port of `createNodeChange` (`packages/kiwi/src/fig/codec.ts:524`).
pub fn create_node_change(opts: serde_json::Value) -> Result<serde_json::Value, String> {
    let opts = jsv::from_value(&opts)?;
    let get = |key: &str| jsv::get(&opts, key);
    let guid = |session: &str, local: &str| -> Result<Js, String> {
        Ok(jsv::object([
            ("sessionID", get(session)?),
            ("localID", get(local)?),
        ]))
    };
    let or_default = |v: Js, default: Js| if jsv::nullish(&v) { default } else { v };
    let guid_value = guid("sessionID", "localID")?;
    let parent = guid("parentSessionID", "parentLocalID")?;
    let position = get("position")?;
    let position = if jsv::truthy(&position) {
        position
    } else {
        Js::string("!")
    };
    let mut change: JsObject = [
        ("guid", guid_value),
        ("phase", Js::string("CREATED")),
        (
            "parentIndex",
            jsv::object([("guid", parent), ("position", position)]),
        ),
        ("type", get("type")?),
        ("name", get("name")?),
        ("visible", Js::Bool(true)),
        ("opacity", or_default(get("opacity")?, Js::Number(1.0))),
        (
            "size",
            jsv::object([("x", get("width")?), ("y", get("height")?)]),
        ),
    ]
    .into_iter()
    .collect();
    let transform = jsv::object([
        ("m00", Js::Number(1.0)),
        ("m01", Js::Number(0.0)),
        ("m02", get("x")?),
        ("m10", Js::Number(0.0)),
        ("m11", Js::Number(1.0)),
        ("m12", get("y")?),
    ]);
    change.insert("transform", transform);
    // Arrays and typed arrays have a `fill` method, which is truthy.
    let fill = match opts {
        Js::Array(_) | Js::Bytes(_) | Js::Buffer(_) => {
            jsv::object([("$function", Js::string("fill"))])
        }
        _ => get("fill")?,
    };
    if jsv::truthy(&fill) {
        change.insert("fillPaints", solid(fill));
    }
    let stroke = get("stroke")?;
    if jsv::truthy(&stroke) {
        change.insert("strokePaints", solid(stroke));
        change.insert(
            "strokeWeight",
            or_default(get("strokeWeight")?, Js::Number(1.0)),
        );
    }
    let corner = get("cornerRadius")?;
    if !matches!(corner, Js::Undefined) {
        change.insert("cornerRadius", corner);
    }
    jsv::to_value(&Js::Object(change))
}

/// The bytes fflate's `deflateSync` reads from `data`: its `length`, and each item as an
/// `Int32Array` store sees it;
/// `None` when it has no numeric length: the output buffer is then sized `NaN`, so empty.
fn deflate_input(data: &Js) -> Result<Option<Vec<u8>>, String> {
    let length = jsv::get(data, "length")?;
    let Js::Number(n) = length else {
        return Ok(None);
    };
    if let Js::Bytes(data) | Js::Buffer(data) = data {
        return Ok(Some(data.clone()));
    }
    let n = if n.is_finite() && n > 0.0 {
        n as usize
    } else {
        0
    };
    (0..n)
        .map(|i| jsv::to_uint8(&jsv::get_at(data, i as f64)?))
        .collect::<Result<Vec<u8>, String>>()
        .map(Some)
}

/// Port of `defaultFigDataCompressor` (`packages/kiwi/src/fig/container.ts:59`).
pub fn default_fig_data_compressor(data: serde_json::Value) -> Result<serde_json::Value, String> {
    let input = deflate_input(&jsv::from_value(&data)?)?;
    Ok(bytes(
        &input.map(|i| fflate::deflate_sync(&i)).unwrap_or_default(),
    ))
}

/// Port of `parseFigKiwiChunks` (`packages/kiwi/src/fig/container.ts:337`).
pub fn parse_fig_kiwi_chunks(
    binary: serde_json::Value,
) -> Result<Option<Vec<serde_json::Value>>, String> {
    let chunks = container::parse_chunks(&jsv::from_value(&binary)?)?;
    Ok(chunks.map(|chunks| chunks.iter().map(|c| bytes(c)).collect()))
}

/// Port of `decompressFigKiwiData` (`packages/kiwi/src/fig/container.ts:361`).
pub fn decompress_fig_kiwi_data(
    compressed: serde_json::Value,
    limits: Option<serde_json::Value>,
) -> Result<serde_json::Value, String> {
    let limits = match &limits {
        Some(limits) => jsv::from_value(limits)?,
        None => Js::Undefined,
    };
    let out = container::decompress_data(&jsv::from_value(&compressed)?, &limits)?;
    Ok(bytes(&out))
}

/// Port of `decompressFigKiwiDataAsync` (`packages/kiwi/src/fig/container.ts:370`).
pub async fn decompress_fig_kiwi_data_async(
    compressed: serde_json::Value,
) -> Result<serde_json::Value, String> {
    decompress_fig_kiwi_data(compressed, None)
}

/// Port of `isUnsetGuid` (`packages/kiwi/src/fig/guid.ts:9`).
pub fn is_unset_guid(guid: serde_json::Value) -> Result<bool, String> {
    let guid = jsv::from_value(&guid)?;
    let unset = f64::from(u32::MAX);
    Ok(jsv::is_number(&jsv::get(&guid, "sessionID")?, unset)
        && jsv::is_number(&jsv::get(&guid, "localID")?, unset))
}

/// Port of `guidToString` (`packages/kiwi/src/fig/guid.ts:13`).
pub fn guid_to_string(guid: serde_json::Value) -> Result<String, String> {
    let guid = jsv::from_value(&guid)?;
    let session = jsv::to_string(&jsv::get(&guid, "sessionID")?)?;
    let local = jsv::to_string(&jsv::get(&guid, "localID")?)?;
    Ok(format!("{session}:{local}"))
}

fn guid_of(session: &str, local: Option<&str>) -> Value {
    let parse = |s: Option<&str>| s.map_or(f64::NAN, |s| jsv::parse_int10(&jsv::units(s)));
    json!({
        "sessionID": crate::js::number(parse(Some(session))),
        "localID": crate::js::number(parse(local)),
    })
}

/// The leading run of ASCII digits in `s`, when there is one.
fn digits(s: &str) -> Option<(&str, &str)> {
    let end = s
        .bytes()
        .position(|b| !b.is_ascii_digit())
        .unwrap_or(s.len());
    (end > 0).then(|| s.split_at(end))
}

/// `(\d+):(\d+)` at the start of `s`, with the rest after it.
fn digit_pair(s: &str) -> Option<(&str, &str, &str)> {
    let (session, rest) = digits(s)?;
    let (local, rest) = digits(rest.strip_prefix(':')?)?;
    Some((session, local, rest))
}

/// Port of `stringToGuid` (`packages/kiwi/src/fig/guid.ts:17`).
pub fn string_to_guid(str: String) -> Result<serde_json::Value, String> {
    fn anchored(s: &str) -> Option<(&str, &str, &str)> {
        digit_pair(s).filter(|(_, _, rest)| rest.is_empty())
    }
    let matched = anchored(&str)
        .or_else(|| str.strip_prefix("VariableID:").and_then(anchored))
        .or_else(|| str.strip_prefix("VariableCollectionId:").and_then(anchored));
    if let Some((session, local, _)) = matched {
        return Ok(guid_of(session, Some(local)));
    }
    let mut parts = str.split(':');
    let session = parts.next().unwrap_or_default();
    Ok(guid_of(session, parts.next()))
}

/// Port of `parseVarint` (`packages/kiwi/src/fig/protocol.ts:155`).
pub fn parse_varint(data: serde_json::Value, pos: f64) -> Result<serde_json::Value, String> {
    let data = jsv::from_value(&data)?;
    let length = jsv::compare_number(&jsv::get(&data, "length")?);
    let mut pos = pos;
    let mut value = 0.0;
    let mut shift = 0.0;
    while pos < length {
        let byte = jsv::to_int32(jsv::compare_number(&jsv::get_at(&data, pos)?));
        pos += 1.0;
        value += f64::from(byte & 0x7f) * 2f64.powf(shift);
        if byte & 0x80 == 0 {
            break;
        }
        shift += 7.0;
    }
    Ok(json!([crate::js::number(value), crate::js::number(pos)]))
}

fn is_kiwi(data: &Js) -> Result<bool, String> {
    Ok(jsv::compare_number(&jsv::get(data, "length")?) >= 2.0
        && jsv::is_number(&jsv::get(data, "0")?, 1.0))
}

/// Port of `isKiwiMessage` (`packages/kiwi/src/fig/protocol.ts:177`).
pub fn is_kiwi_message(data: serde_json::Value) -> Result<bool, String> {
    is_kiwi(&jsv::from_value(&data)?)
}

/// `getKiwiMessageType`: `data.at(1) ?? null` for a Kiwi message.
fn kiwi_message_type(data: &Js) -> Result<Value, String> {
    if !is_kiwi(data)? {
        return Ok(Value::Null);
    }
    let second = match data {
        Js::Bytes(_) | Js::Buffer(_) | Js::Array(_) | Js::String(_) => jsv::get(data, "1")?,
        _ => return Err("TypeError: data.at is not a function".into()),
    };
    Ok(if jsv::nullish(&second) {
        Value::Null
    } else {
        jsv::to_value(&second)?
    })
}

/// Port of `getKiwiMessageType` (`packages/kiwi/src/fig/protocol.ts:184`).
pub fn get_kiwi_message_type(data: serde_json::Value) -> Result<serde_json::Value, String> {
    kiwi_message_type(&jsv::from_value(&data)?)
}

/// Port of `isZstdCompressed` (`packages/kiwi/src/fig/protocol.ts:197`).
pub fn is_zstd_compressed(data: serde_json::Value) -> Result<bool, String> {
    container::is_zstd(&jsv::from_value(&data)?)
}

fn has_wire_header(data: &Js) -> Result<bool, String> {
    if jsv::compare_number(&jsv::get(data, "length")?) < 8.0 {
        return Ok(false);
    }
    let header = jsv::slice_of(data, 0, Some(8), "data")?;
    Ok(jsv::utf8_decode(jsv::buffer_source(&header)?) == "fig-wire")
}

/// Port of `hasFigWireHeader` (`packages/kiwi/src/fig/protocol.ts:206`).
pub fn has_fig_wire_header(data: serde_json::Value) -> Result<bool, String> {
    has_wire_header(&jsv::from_value(&data)?)
}

/// Port of `skipFigWireHeader` (`packages/kiwi/src/fig/protocol.ts:216`).
pub fn skip_fig_wire_header(data: serde_json::Value) -> Result<serde_json::Value, String> {
    let js = jsv::from_value(&data)?;
    if !has_wire_header(&js)? {
        return Ok(data);
    }
    jsv::to_value(&jsv::slice_of(&js, 12, None, "data")?)
}

/// `application/x-www-form-urlencoded` serialization of one name or value.
fn form_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        match b {
            b' ' => out.push('+'),
            b'*' | b'-' | b'.' | b'_' => out.push(char::from(b)),
            _ if b.is_ascii_alphanumeric() => out.push(char::from(b)),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

/// Port of `buildMultiplayerURL` (`packages/kiwi/src/fig/protocol.ts:230`).
pub fn build_multiplayer_url(
    file_key: String,
    tracking_id: Option<String>,
) -> Result<String, String> {
    let tracking = tracking_id
        .filter(|t| !t.is_empty())
        .unwrap_or_else(|| format!("ws-{}", crate::js::number_to_string(pinned::now_ms())));
    Ok(format!(
        "wss://www.figma.com/api/multiplayer/{file_key}?role=editor&version=151&recentReload=0&tracking_session_id={}",
        form_encode(&tracking)
    ))
}

/// Port of `parseVariableId` (`packages/kiwi/src/fig/variable-bindings.ts:4`).
pub fn parse_variable_id(variable_id: String) -> Result<Option<serde_json::Value>, String> {
    let found = variable_id
        .match_indices("VariableID:")
        .find_map(|(at, tag)| digit_pair(&variable_id[at + tag.len()..]));
    Ok(found.map(|(session, local, _)| guid_of(session, Some(local))))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guids_parse_both_forms() {
        assert_eq!(
            string_to_guid("VariableID:12:34".into()).ok(),
            Some(json!({"sessionID": 12, "localID": 34}))
        );
        assert_eq!(
            parse_variable_id("x VariableID:1:2y".into()).ok(),
            Some(Some(json!({"sessionID": 1, "localID": 2})))
        );
        assert_eq!(parse_variable_id("VariableID:a".into()).ok(), Some(None));
    }

    #[test]
    fn form_encoding_matches_url_search_params() {
        assert_eq!(form_encode("a b:é*"), "a+b%3A%C3%A9*");
    }

    #[test]
    fn varint_reads_past_32_bits() {
        let out = parse_varint(json!({"$bytes": [255, 255, 255, 255, 15]}), 0.0).ok();
        assert_eq!(out, Some(json!([4_294_967_295_u64, 5])));
    }
}
