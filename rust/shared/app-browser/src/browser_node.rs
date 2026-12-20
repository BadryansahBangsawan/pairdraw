//! Browser snapshot records (`packages/scene-graph/src/browser-node/*` and the `browserNode`
//! plugin-data field) that the browser panel and snapshot commands read and write.

use chrono::{DateTime, NaiveDateTime, SecondsFormat, Utc};
use js_json::Json;
use serde_json::{Map, Value};
use url::Url;

use crate::js::{parse_json, utf16_len};

/// The longest page address a browser node stores. A longer one is not a page address.
pub const BROWSER_NODE_URL_LIMIT: usize = 2000;
/// The largest viewport, in pixels, a browser node stores for either side.
pub const BROWSER_NODE_SIZE_LIMIT: f64 = 8192.0;
/// The longest preset id a browser node stores.
pub const BROWSER_NODE_PRESET_LIMIT: usize = 40;

pub const PAIRDRAW_PLUGIN_ID: &str = "pairdraw";
const LEGACY_PLUGIN_ID: &str = "open-pencil";
pub const BROWSER_NODE_KEY: &str = "browserNode";

/// One node `pluginData` entry, as the editor stores it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PluginDataEntry {
    pub plugin_id: String,
    pub key: String,
    pub value: String,
}

/// What a browser snapshot node remembers besides its image fill: the page address, the viewport
/// it was shot at, which toolbar preset that size came from, and when it was last refreshed.
#[derive(Clone, Debug, PartialEq)]
pub struct BrowserNodeRecord {
    pub url: String,
    pub width: f64,
    pub height: f64,
    pub preset: String,
    pub refreshed_at: String,
}

/// A stored page address: the canonical `href` of an `http` or `https` URL that has a host.
fn is_stored_page_url(value: &str) -> bool {
    let Ok(url) = Url::parse(value) else {
        return false;
    };
    matches!(url.scheme(), "http" | "https")
        && url.host_str().is_some_and(|host| !host.is_empty())
        && url.as_str() == value
}

/// `Date.toISOString()`, so a stored instant is not a sliced or local clock reading.
fn is_iso_instant(value: &str) -> bool {
    let bytes = value.as_bytes();
    // /^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}\.\d{3}Z$/
    if bytes.len() != 24 {
        return false;
    }
    let digits = |range: std::ops::Range<usize>| bytes[range].iter().all(u8::is_ascii_digit);
    let shape = digits(0..4)
        && bytes[4] == b'-'
        && digits(5..7)
        && bytes[7] == b'-'
        && digits(8..10)
        && bytes[10] == b'T'
        && digits(11..13)
        && bytes[13] == b':'
        && digits(14..16)
        && bytes[16] == b':'
        && digits(17..19)
        && bytes[19] == b'.'
        && digits(20..23)
        && bytes[23] == b'Z';
    if !shape {
        return false;
    }
    let Ok(parsed) = NaiveDateTime::parse_from_str(value, "%Y-%m-%dT%H:%M:%S%.3fZ") else {
        return false;
    };
    parsed.format("%Y-%m-%dT%H:%M:%S%.3fZ").to_string() == value
}

fn string_max(value: Option<&Value>, min: usize, max: usize) -> Option<String> {
    let Value::String(text) = value? else {
        return None;
    };
    let len = utf16_len(text);
    if len < min || len > max {
        return None;
    }
    Some(text.clone())
}

fn stored_size(value: Option<&Value>) -> Option<f64> {
    let number = value?.as_f64()?;
    if !number.is_finite()
        || number.fract() != 0.0
        || number < 1.0
        || number > BROWSER_NODE_SIZE_LIMIT
    {
        return None;
    }
    Some(number)
}

impl BrowserNodeRecord {
    /// `v.safeParse(browserNodeSchema, value).output`, in the schema's key order.
    pub fn from_value(value: &Value) -> Option<Self> {
        let object = value.as_object()?;
        let url = string_max(object.get("url"), 1, BROWSER_NODE_URL_LIMIT)?;
        if !is_stored_page_url(&url) {
            return None;
        }
        let width = stored_size(object.get("width"))?;
        let height = stored_size(object.get("height"))?;
        let preset = string_max(object.get("preset"), 1, BROWSER_NODE_PRESET_LIMIT)?;
        let refreshed_at = string_max(object.get("refreshedAt"), 0, usize::MAX)?;
        if !is_iso_instant(&refreshed_at) {
            return None;
        }
        Some(Self {
            url,
            width,
            height,
            preset,
            refreshed_at,
        })
    }

    /// The record as the schema's output object (`url`, `width`, `height`, `preset`, `refreshedAt`).
    pub fn to_json(&self) -> Value {
        let mut map = Map::new();
        map.insert("url".into(), Value::String(self.url.clone()));
        map.insert("width".into(), crate::js::number_json(self.width));
        map.insert("height".into(), crate::js::number_json(self.height));
        map.insert("preset".into(), Value::String(self.preset.clone()));
        map.insert(
            "refreshedAt".into(),
            Value::String(self.refreshed_at.clone()),
        );
        Value::Object(map)
    }

    /// `JSON.stringify(output)`.
    pub fn to_json_text(&self) -> String {
        let entries = vec![
            (utf16("url"), Json::Str(utf16(&self.url))),
            (utf16("width"), Json::Num(self.width)),
            (utf16("height"), Json::Num(self.height)),
            (utf16("preset"), Json::Str(utf16(&self.preset))),
            (utf16("refreshedAt"), Json::Str(utf16(&self.refreshed_at))),
        ];
        let bytes = js_json::stringify(&Json::Obj(entries));
        String::from_utf16_lossy(&bytes)
    }
}

fn utf16(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

/// The largest absolute time value a JS `Date` holds (`8.64e15` ms).
const JS_MAX_DATE_MS: f64 = 8_640_000_000_000_000.0;

/// `new Date(ms).toISOString()`: an out-of-range time throws `RangeError: Invalid time value`.
pub fn try_iso_from_ms(ms: f64) -> Result<String, String> {
    if !ms.is_finite() || ms.abs() > JS_MAX_DATE_MS {
        return Err("Invalid time value".to_owned());
    }
    #[expect(
        clippy::cast_possible_truncation,
        reason = "Date time values are whole milliseconds within the Date range"
    )]
    let millis = ms.trunc() as i64;
    match DateTime::<Utc>::from_timestamp_millis(millis) {
        Some(instant) => Ok(instant.to_rfc3339_opts(SecondsFormat::Millis, true)),
        None => Err("Invalid time value".to_owned()),
    }
}

fn is_browser_node_entry(entry: &PluginDataEntry) -> bool {
    (entry.plugin_id == PAIRDRAW_PLUGIN_ID || entry.plugin_id == LEGACY_PLUGIN_ID)
        && entry.key == BROWSER_NODE_KEY
}

/// `readBrowserNode`: the snapshot a layer stores, or `None` when it has none or the address is
/// not a page.
pub fn read_browser_node(entries: &[PluginDataEntry]) -> Option<BrowserNodeRecord> {
    let entry = entries.iter().find(|entry| is_browser_node_entry(entry))?;
    let parsed = parse_json(&entry.value)?;
    BrowserNodeRecord::from_value(&parsed)
}

/// `withBrowserNode(node, record)`: plugin data with this snapshot, or without it when `record`
/// is `None` or not a page snapshot. The picture stays in the layer's image fill either way.
pub fn with_browser_node(
    entries: &[PluginDataEntry],
    record: Option<&Value>,
) -> Vec<PluginDataEntry> {
    let parsed = record.and_then(BrowserNodeRecord::from_value);
    let mut out: Vec<PluginDataEntry> = entries
        .iter()
        .filter(|entry| !is_browser_node_entry(entry))
        .cloned()
        .collect();
    if let Some(record) = parsed {
        out.push(PluginDataEntry {
            plugin_id: PAIRDRAW_PLUGIN_ID.to_owned(),
            key: BROWSER_NODE_KEY.to_owned(),
            value: record.to_json_text(),
        });
    }
    out
}

/// Plugin data entry JSON as the editor logs it.
pub fn entries_json(entries: &[PluginDataEntry]) -> Value {
    Value::Array(
        entries
            .iter()
            .map(|entry| {
                let mut map = Map::new();
                map.insert("pluginId".into(), Value::String(entry.plugin_id.clone()));
                map.insert("key".into(), Value::String(entry.key.clone()));
                map.insert("value".into(), Value::String(entry.value.clone()));
                Value::Object(map)
            })
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_record_round_trips_and_rejects_other_addresses() {
        let record = BrowserNodeRecord {
            url: "https://example.com/docs".into(),
            width: 390.0,
            height: 844.0,
            preset: "iphone-14".into(),
            refreshed_at: "2026-11-13T00:00:00.000Z".into(),
        };
        let entries = with_browser_node(&[], Some(&record.to_json()));
        assert_eq!(read_browser_node(&entries), Some(record.clone()));
        assert_eq!(
            entries.first().map(|entry| entry.value.as_str()),
            Some(
                r#"{"url":"https://example.com/docs","width":390,"height":844,"preset":"iphone-14","refreshedAt":"2026-11-13T00:00:00.000Z"}"#
            )
        );
        let bad = serde_json::json!({ "url": "file:///etc/passwd", "width": 1, "height": 1, "preset": "desktop", "refreshedAt": "2026-11-13T00:00:00.000Z" });
        assert!(with_browser_node(&entries, Some(&bad)).is_empty());
    }

    #[test]
    fn legacy_entries_are_read_and_replaced() {
        let legacy = PluginDataEntry {
            plugin_id: "open-pencil".into(),
            key: BROWSER_NODE_KEY.into(),
            value: r#"{"url":"https://example.com/","width":1,"height":1,"preset":"desktop","refreshedAt":"2026-11-13T00:00:00.000Z"}"#.into(),
        };
        assert!(read_browser_node(std::slice::from_ref(&legacy)).is_some());
        let replaced = with_browser_node(&[legacy], None);
        assert!(replaced.is_empty());
    }

    #[test]
    fn iso_from_ms_formats_like_to_iso_string() {
        assert_eq!(try_iso_from_ms(0.0), Ok("1970-01-01T00:00:00.000Z".into()));
        assert_eq!(
            try_iso_from_ms(1_794_528_000_000.0),
            Ok("2026-11-13T00:00:00.000Z".into())
        );
        assert_eq!(try_iso_from_ms(f64::MAX), Err("Invalid time value".into()));
    }
}
