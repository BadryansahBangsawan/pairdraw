//! `packages/fig/src/record-patch/record-pages.ts`: the page each record of an archive is on.

use std::collections::HashMap;

use js_json::number_to_string;
use js_value::JsValue;
use kiwi::{Compiled, Decoded, RecordScan, decode_binary_schema};

use crate::archive::read_fig_archive_parts;
use crate::container::{FIG_DATA_LIMITS, inflate_chunk};

/// A record's identity, place and type, as strings.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RecordHead {
    pub id: Option<String>,
    pub parent: Option<String>,
    pub kind: Option<String>,
}

/// `guid ? guidToString(guid) : undefined`: `${sessionID}:${localID}`.
fn guid_key(guid: Option<&Decoded>) -> Option<String> {
    let guid = guid.filter(|guid| truthy(guid))?;
    let part = |key: &str| match guid {
        Decoded::Object { entries, .. } => {
            let key: Vec<u16> = key.encode_utf16().collect();
            entries
                .iter()
                .find(|(k, _)| *k == key)
                .map_or_else(|| "undefined".to_owned(), |(_, v)| template_text(v))
        }
        _ => "undefined".to_owned(),
    };
    Some(format!("{}:{}", part("sessionID"), part("localID")))
}

/// JavaScript truthiness of a decoded value.
fn truthy(value: &Decoded) -> bool {
    match value {
        Decoded::Leaf(JsValue::Undefined | JsValue::Null) => false,
        Decoded::Leaf(JsValue::Bool(b)) => *b,
        Decoded::Leaf(JsValue::Number(n)) => *n != 0.0 && !n.is_nan(),
        Decoded::Leaf(JsValue::String(units)) => !units.is_empty(),
        Decoded::Leaf(JsValue::BigInt(text)) => text != "0",
        _ => true,
    }
}

/// A value as a template literal prints it.
fn template_text(value: &Decoded) -> String {
    match value {
        Decoded::Leaf(JsValue::Undefined) => "undefined".to_owned(),
        Decoded::Leaf(JsValue::Null) => "null".to_owned(),
        Decoded::Leaf(JsValue::Bool(b)) => b.to_string(),
        Decoded::Leaf(JsValue::Number(n)) => number_to_string(*n),
        Decoded::Leaf(JsValue::String(units)) => String::from_utf16_lossy(units),
        Decoded::Leaf(JsValue::BigInt(text)) => text.clone(),
        Decoded::Array(items) => items
            .iter()
            .map(|item| match item {
                Decoded::Leaf(JsValue::Undefined | JsValue::Null) => String::new(),
                other => template_text(other),
            })
            .collect::<Vec<_>>()
            .join(","),
        _ => "[object Object]".to_owned(),
    }
}

/// The head of a scanned record.
pub fn head_of(record: &RecordScan) -> RecordHead {
    let parent = match &record.parent_index {
        Some(Decoded::Object { entries, .. }) => {
            let key: Vec<u16> = "guid".encode_utf16().collect();
            entries.iter().find(|(k, _)| *k == key).map(|(_, v)| v)
        }
        _ => None,
    };
    RecordHead {
        id: guid_key(record.guid.as_ref()),
        parent: guid_key(parent),
        kind: record.kind.clone(),
    }
}

/// `recordsById` and `nearestOfType(.., 'CANVAS')` for each of `ids` (`figRecordPages`).
pub fn record_pages(records: &[RecordHead], ids: &[String]) -> Vec<Option<String>> {
    let mut by_id: HashMap<&str, &RecordHead> = HashMap::new();
    for record in records {
        if let Some(id) = &record.id {
            by_id.insert(id, record);
        }
    }
    ids.iter()
        .map(|id| {
            let mut seen: Vec<&str> = Vec::new();
            let mut current = by_id.get(id.as_str()).copied();
            while let Some(record) = current {
                let current_id = record.id.as_deref()?;
                if seen.contains(&current_id) {
                    return None;
                }
                seen.push(current_id);
                if record.kind.as_deref() == Some("CANVAS") {
                    return Some(current_id.to_owned());
                }
                current = record
                    .parent
                    .as_deref()
                    .and_then(|parent| by_id.get(parent).copied());
            }
            None
        })
        .collect()
}

/// `figArchiveRecordPages`: the records of an encoded archive scanned down to the fields the
/// lookup needs.
pub fn archive_record_pages(bytes: &[u8], ids: &[String]) -> Result<Vec<Option<String>>, String> {
    let parts = read_fig_archive_parts(bytes)?;
    let schema = decode_binary_schema(&inflate_chunk(&parts.schema_deflated, &FIG_DATA_LIMITS)?)?;
    let codec = Compiled::new(&schema, None)?;
    let message = codec.definition(&"Message".encode_utf16().collect::<Vec<u16>>())?;
    let records = codec.scan_record_heads(message, "nodeChanges", &parts.data_raw)?;
    if records.is_empty() {
        return Err("No nodes found in .fig file".to_owned());
    }
    let heads: Vec<RecordHead> = records.iter().map(head_of).collect();
    Ok(record_pages(&heads, ids))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn head(id: &str, parent: Option<&str>, kind: &str) -> RecordHead {
        RecordHead {
            id: Some(id.into()),
            parent: parent.map(str::to_owned),
            kind: Some(kind.into()),
        }
    }

    #[test]
    fn finds_the_page_through_parents_and_stops_on_a_cycle() {
        let records = [
            head("0:1", None, "CANVAS"),
            head("0:2", Some("0:1"), "FRAME"),
            head("0:3", Some("0:2"), "TEXT"),
            head("0:4", Some("0:5"), "FRAME"),
            head("0:5", Some("0:4"), "FRAME"),
        ];
        let ids = ["0:3", "0:1", "0:4", "9:9"].map(str::to_owned);
        assert_eq!(
            record_pages(&records, &ids),
            vec![Some("0:1".to_owned()), Some("0:1".to_owned()), None, None]
        );
    }
}
