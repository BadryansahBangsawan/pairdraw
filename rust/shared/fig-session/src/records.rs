//! `createArchiveDocumentReader` (`packages/fig/src/document/read.ts`) as far as it reads records:
//! an archive's records kept as headers over its inflated message, each decoded whole when a
//! reader asks for it.

use std::sync::mpsc::{Receiver, sync_channel};
use std::sync::{Arc, PoisonError, RwLock};

use fig_document::reader::{ReadAll, ReadWhole, Records};
use fig_graph::interpret::E;
use fig_kiwi::canvas::{Canvas, inflate_message, parse_fig_buffer_with};
use indexmap::IndexMap;
use js_value::JsValue;
use kiwi::{Build, Compiled, Decoded, HeaderValue, Headers};
use serde_json::{Map, Number, Value};

use crate::R;
use crate::session::Archive;

/// `RECORD_HEADER_FIELDS` of `packages/fig/src/document/read.ts`.
pub const RECORD_HEADER_FIELDS: [&str; 10] = [
    "guid",
    "parentIndex",
    "type",
    "phase",
    "name",
    "internalOnly",
    "key",
    "version",
    "styleType",
    "overrideKey",
];

/// `{ NodeChange: RECORD_HEADER_FIELDS }`: what `parseFigBuffer` keeps of each record.
pub fn record_headers() -> Headers {
    vec![(
        "NodeChange".encode_utf16().collect(),
        HeaderValue::Names(
            RECORD_HEADER_FIELDS
                .iter()
                .map(|name| name.encode_utf16().collect())
                .collect(),
        ),
    )]
}

/// The message of an archive, and where each of its records stands in it.
pub struct Contents {
    codec: Compiled<'static>,
    /// The inflated message while records are read. It is several times what the file holds of it,
    /// so it goes in between and is inflated again for the next record.
    message: RwLock<Option<Arc<Vec<u8>>>>,
    packed: Vec<u8>,
    headers: Vec<Option<(usize, usize)>>,
}

impl Contents {
    fn message(&self) -> R<Arc<Vec<u8>>> {
        let here = self
            .message
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        if let Some(message) = here {
            return Ok(message);
        }
        let mut place = self.message.write().unwrap_or_else(PoisonError::into_inner);
        if let Some(message) = &*place {
            return Ok(Arc::clone(message));
        }
        let message = Arc::new(inflate_message(&self.packed)?);
        *place = Some(Arc::clone(&message));
        Ok(message)
    }

    /// Lets the inflated message go until a record is read.
    pub fn rest(&self) {
        *self.message.write().unwrap_or_else(PoisonError::into_inner) = None;
    }

    /// `decodeRecord(header)`: record `at` read again from the archive's bytes, its plugin data
    /// deduplicated.
    pub fn whole(&self, at: usize) -> R<Value> {
        let Some(header) = self.headers[at] else {
            return Err("Record header has no archive bytes to read it whole".to_owned());
        };
        let Marker(mut record) = self.codec.whole_at(header, &self.message()?)?;
        deduplicate_plugin_data(&mut record);
        Ok(record)
    }
}

/// How many records a thread reads before it hands them over.
const AT_ONCE: usize = 128;
/// How many of these wait for the reader, for each thread.
const WAITING: usize = 2;
const THREADS: usize = 4;
/// Records are as deep as a file makes them; a thread has less room than the app's own by itself.
const STACK: usize = 64 << 20;

/// What is made of the records at some places, on threads of their own, taken in order.
struct SideBySide<T> {
    make: Arc<dyn Fn(usize) -> T + Send + Sync>,
    places: Arc<Vec<usize>>,
    /// Thread `n` of `t` reads the parts `n`, `n + t`, and so on.
    threads: Vec<Receiver<Vec<T>>>,
    part: usize,
    ready: std::vec::IntoIter<T>,
}

impl<T: Send + 'static> SideBySide<T> {
    fn new(places: Vec<usize>, make: impl Fn(usize) -> T + Send + Sync + 'static) -> Self {
        let make: Arc<dyn Fn(usize) -> T + Send + Sync> = Arc::new(make);
        let places = Arc::new(places);
        let parts = places.len().div_ceil(AT_ONCE);
        let threads = std::thread::available_parallelism()
            .map_or(1, |cores| cores.get().min(THREADS))
            .min(parts);
        let read = |thread: usize| {
            let (sender, receiver) = sync_channel(WAITING);
            let (make, places) = (Arc::clone(&make), Arc::clone(&places));
            // Without a thread the receiver has no sender, and its parts are read where they are taken.
            let _ = std::thread::Builder::new()
                .stack_size(STACK)
                .spawn(move || {
                    for part in places.chunks(AT_ONCE).skip(thread).step_by(threads) {
                        let made = part.iter().map(|at| make(*at)).collect();
                        if sender.send(made).is_err() {
                            return;
                        }
                    }
                });
            receiver
        };
        SideBySide {
            threads: if threads > 1 {
                (0..threads).map(read).collect()
            } else {
                Vec::new()
            },
            make,
            places,
            part: 0,
            ready: Vec::new().into_iter(),
        }
    }
}

impl<T> Iterator for SideBySide<T> {
    type Item = T;

    fn next(&mut self) -> Option<T> {
        if let Some(made) = self.ready.next() {
            return Some(made);
        }
        let part = self.places.chunks(AT_ONCE).nth(self.part)?;
        let from = self
            .threads
            .get(self.part % self.threads.len().max(1))
            .and_then(|thread| thread.recv().ok());
        self.ready = from
            .unwrap_or_else(|| part.iter().map(|at| (self.make)(*at)).collect())
            .into_iter();
        self.part += 1;
        self.ready.next()
    }
}

/// An archive whose records are read on demand, and what they are read from.
pub struct Opened {
    pub archive: Archive,
    pub contents: Arc<Contents>,
    pub fonts: Vec<(String, Vec<u8>)>,
    pub fonts_json: Option<String>,
}

/// Parses a `.fig` file, keeping its records' headers. `each` sees every record that is read
/// whole, on whichever thread read it and in any order; opening a session reads each live one once.
pub fn read_archive(bytes: &[u8], each: impl Fn(&Value) + Send + Sync + 'static) -> R<Opened> {
    let parsed = parse_fig_buffer_with(bytes, Some(&record_headers()), |record| {
        let header = match &record {
            Decoded::Object { header, .. } => *header,
            _ => None,
        };
        (header, marker_value(&record))
    })?;
    let Canvas {
        node_changes,
        blobs,
        fig_kiwi_version,
        fig_schema_deflated,
        kind,
        schema,
        data_raw,
        data_packed,
    } = parsed.canvas;
    let (headers, heads): (Vec<_>, Vec<_>) = node_changes.into_iter().unzip();
    let contents = Arc::new(Contents {
        codec: Compiled::new(&schema, None)?.into_owned(),
        message: RwLock::new(Some(Arc::new(data_raw))),
        packed: data_packed,
        headers,
    });
    let each = Arc::new(each);
    let (source, see) = (Arc::clone(&contents), Arc::clone(&each));
    let whole: ReadWhole = Box::new(move |at| {
        let record = source.whole(at).map_err(E::Err)?;
        see(&record);
        Ok(record)
    });
    let source = Arc::clone(&contents);
    let all: ReadAll = Box::new(move |places, check| {
        Box::new(SideBySide::new(places, move |at| {
            let record = source.whole(at).map_err(E::Err)?;
            each(&record);
            check(record)
        }))
    });
    let source = Arc::clone(&contents);
    let archive = Archive {
        records: Records {
            heads,
            whole: Some(whole),
            all: Some(all),
            rest: Some(Box::new(move || source.rest())),
        },
        blobs: blobs.into(),
        images: parsed.images,
        fig_kiwi_version: f64::from(fig_kiwi_version),
        fig_schema_deflated,
        kind: kind.name().to_owned(),
    };
    Ok(Opened {
        archive,
        contents,
        fonts: parsed.fonts,
        fonts_json: parsed.fonts_json,
    })
}

fn marked(key: &str, value: Value) -> Value {
    Value::Object(Map::from_iter([(key.to_owned(), value)]))
}

/// A number as JSON text reads back: whole ones as integers, `-0` and the ones JSON has no text
/// for as `$num` markers.
fn number(n: f64) -> Value {
    // Past this, JS prints fewer digits than the integer has.
    const PRINTED_EXACTLY: f64 = 9e15;
    if n == 0.0 && n.is_sign_negative() {
        marked("$num", "-0".into())
    } else if n.is_nan() {
        marked("$num", "NaN".into())
    } else if n.is_infinite() {
        marked(
            "$num",
            if n > 0.0 { "Infinity" } else { "-Infinity" }.into(),
        )
    } else if n.fract() != 0.0 {
        Number::from_f64(n).map_or(Value::Null, Value::Number)
    } else if n.abs() < PRINTED_EXACTLY {
        if n < 0.0 {
            Value::from(n as i64)
        } else {
            Value::from(n as u64)
        }
    } else {
        js_value::ops::to_js_string(&JsValue::Number(n))
            .ok()
            .and_then(|units| serde_json::from_str(&String::from_utf16_lossy(&units)).ok())
            .unwrap_or(Value::Null)
    }
}

/// A leaf a codec read, as its marker JSON reads back.
fn leaf(value: &JsValue) -> Value {
    match value {
        JsValue::Null => Value::Null,
        JsValue::Bool(b) => Value::Bool(*b),
        JsValue::Number(n) => number(*n),
        JsValue::String(units) => Value::String(String::from_utf16_lossy(units)),
        JsValue::Bytes(bytes) | JsValue::Buffer(bytes) => marked(
            "$bytes",
            Value::Array(bytes.iter().map(|b| Value::from(*b)).collect()),
        ),
        JsValue::BigInt(digits) => marked("$bigint", Value::from(digits.to_string())),
        // A codec reads nothing else.
        _ => marked("$undefined", Value::Bool(true)),
    }
}

/// The marker JSON the reader reads, straight from a codec.
struct Marker(Value);

impl Build for Marker {
    type Fields = Vec<(String, Value)>;

    fn leaf(value: JsValue) -> Self {
        Marker(leaf(&value))
    }

    fn text(value: &str) -> Self {
        Marker(Value::from(value))
    }

    fn array(items: Vec<Self>) -> Self {
        Marker(Value::Array(
            items.into_iter().map(|Marker(value)| value).collect(),
        ))
    }

    fn assign(fields: &mut Self::Fields, key: &str, Marker(value): Self) {
        fields.push((key.to_owned(), value));
    }

    /// As on a plain object: integer keys stand first, ascending, a key set again keeps its
    /// place, and `__proto__` adds no property. The map gets the size of its fields: a file has
    /// millions of maps of two fields, and one that grows takes four.
    fn object(mut fields: Self::Fields, _: Option<(usize, usize)>) -> Self {
        if fields.iter().any(|(key, _)| array_index(key).is_some()) {
            fields.sort_by_key(|(key, _)| array_index(key).unwrap_or(u32::MAX));
        }
        let mut object = Map::with_capacity(fields.len());
        for (key, value) in fields {
            if key != "__proto__" {
                object.insert(key, value);
            }
        }
        Marker(Value::Object(object))
    }
}

/// The array index a property key spells; no key spells `u32::MAX`.
fn array_index(key: &str) -> Option<u32> {
    key.starts_with(|c: char| c.is_ascii_digit())
        .then(|| key.parse::<u32>().ok())
        .flatten()
        .filter(|index| *index != u32::MAX && index.to_string() == key)
}

/// `deduplicateNodeChangePluginData` of one record.
fn deduplicate_plugin_data(record: &mut Value) {
    for (name, parts) in [
        ("pluginData", &["pluginID", "key", "value"][..]),
        (
            "pluginRelaunchData",
            &["pluginID", "command", "message", "isDeleted"][..],
        ),
    ] {
        let Some(Value::Array(items)) = record.get_mut(name) else {
            continue;
        };
        if items.len() < 2 {
            continue;
        }
        let mut last: IndexMap<String, usize> = IndexMap::new();
        for (at, item) in items.iter().enumerate() {
            let id: Vec<String> = parts.iter().map(|part| text_of(item.get(part))).collect();
            last.insert(id.join("\0"), at);
        }
        if last.len() < items.len() {
            *items = last.values().map(|at| items[*at].take()).collect();
        }
    }
}

/// `String(value)` of a plugin entry's field, as a template literal reads it.
fn text_of(value: Option<&Value>) -> String {
    match value {
        None => "undefined".to_owned(),
        Some(Value::String(text)) => text.clone(),
        Some(value) => match js_value::from_marker_json(&value.to_string())
            .and_then(|value| js_value::ops::to_js_string(&value))
        {
            Ok(units) => String::from_utf16_lossy(&units),
            Err(_) => String::new(),
        },
    }
}

/// A decoded value as the marker JSON the reader reads.
pub fn marker_value(value: &Decoded) -> Value {
    match value {
        Decoded::Leaf(value) => leaf(value),
        Decoded::Array(items) => Value::Array(items.iter().map(marker_value).collect()),
        Decoded::Object { entries, .. } => Value::Object(
            entries
                .iter()
                .map(|(key, value)| (String::from_utf16_lossy(key), marker_value(value)))
                .collect(),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The values a codec reads come out as their marker JSON text reads back.
    #[test]
    fn a_decoded_value_reads_as_its_text_does() {
        let numbers = [
            0.0,
            -0.0,
            1.0,
            -5.0,
            0.1_f32.into(),
            1.5e-7,
            4_294_967_295.0,
            9_007_199_254_740_993.0,
            1_152_921_504_606_846_976.0,
            -1_152_921_504_606_846_976.0,
            1e21,
            f64::from(f32::MAX),
            f64::NAN,
            f64::INFINITY,
            f64::NEG_INFINITY,
        ];
        let mut leaves: Vec<JsValue> = numbers.into_iter().map(JsValue::Number).collect();
        leaves.extend([
            JsValue::Bool(true),
            JsValue::string("a \"b\"\n\u{2028} é 😀"),
            JsValue::Bytes(vec![0, 7, 255]),
            JsValue::BigInt("-18446744073709551615".into()),
        ]);
        for leaf in leaves {
            let decoded = Decoded::Object {
                entries: vec![(
                    "a".encode_utf16().collect(),
                    Decoded::Array(vec![Decoded::Leaf(leaf)]),
                )],
                header: None,
                proto: None,
            };
            let text = js_value::to_marker_json(&decoded.to_js());
            let read: Value = serde_json::from_str(&text).expect("marker JSON");
            assert_eq!(marker_value(&decoded), read, "{text}");
        }
    }

    /// An object read straight into marker JSON is the one that [`Decoded`] holds.
    #[test]
    fn an_object_has_its_keys_in_the_order_of_a_plain_object() {
        fn object<B: Build>(keys: &[&str]) -> B {
            let mut fields = B::Fields::default();
            for (at, key) in keys.iter().enumerate() {
                B::assign(&mut fields, key, B::text(&at.to_string()));
            }
            B::object(fields, None)
        }
        for keys in [
            &["sessionID", "localID"][..],
            &["b", "10", "a", "9", "b", "01", "4294967295", "9"],
            &["a", "__proto__", "4294967294", "0"],
        ] {
            let Marker(read) = object(keys);
            let decoded: Decoded = object(keys);
            assert_eq!(read.to_string(), marker_value(&decoded).to_string());
        }
    }

    /// Threads change nothing of what is read, its order, or the record that cannot be read.
    #[test]
    fn records_read_side_by_side_come_in_their_order() {
        let fixture = "/../../../tests/fixtures/circle-text.fig";
        let bytes = std::fs::read(format!("{}{fixture}", env!("CARGO_MANIFEST_DIR")))
            .expect("the document");
        let opened = read_archive(&bytes, |_| ()).expect("the archive");
        let count = opened.contents.headers.len();
        // Over and over, as the document has few.
        let places: Vec<usize> = (0..count).cycle().take(20 * AT_ONCE + 7).collect();
        let one_by_one: Vec<R<Value>> =
            places.iter().map(|at| opened.contents.whole(*at)).collect();
        let contents = opened.contents;
        let contents_at_rest = Arc::clone(&contents);
        let whole = move |at| contents.whole(at);
        let read: Vec<R<Value>> = SideBySide::new(places.clone(), whole.clone()).collect();
        assert_eq!(read, one_by_one);
        // The message goes and comes back.
        let contents = Arc::clone(&contents_at_rest);
        contents.rest();
        assert!(contents.message.read().expect("no thread panics").is_none());
        let read: Vec<R<Value>> = SideBySide::new(places, whole.clone()).collect();
        assert_eq!(read, one_by_one);
        assert!(contents.message.read().expect("no thread panics").is_some());
        assert_eq!(SideBySide::new(Vec::new(), whole).count(), 0);
    }

    #[test]
    fn a_record_that_cannot_be_read_stays_in_its_place() {
        let fixture = "/../../../tests/fixtures/circle-text.fig";
        let bytes = std::fs::read(format!("{}{fixture}", env!("CARGO_MANIFEST_DIR")))
            .expect("the document");
        let Opened {
            archive, contents, ..
        } = read_archive(&bytes, |_| ()).expect("the archive");
        drop(archive);
        let mut contents = Arc::into_inner(contents).expect("nobody else reads it");
        let count = contents.headers.len();
        contents.headers[count - 1] = None;
        let mut places = vec![0; 5 * AT_ONCE];
        places[3 * AT_ONCE + 2] = count - 1;
        let failed: Vec<usize> = SideBySide::new(places, move |at| contents.whole(at))
            .enumerate()
            .filter_map(|(at, record)| record.is_err().then_some(at))
            .collect();
        assert_eq!(failed, [3 * AT_ONCE + 2]);
    }
}
