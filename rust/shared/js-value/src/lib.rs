//! The JavaScript value a generated binding passes to a port, and the V8 conversions ports apply
//! to it.
//!
//! - [`JsValue`] holds what `index.cjs` can send: primitives with UTF-16 strings, arrays, plain
//!   objects in JavaScript's own key order ([`JsObject`]), `Map`, `Set`, `Uint8Array`, Node
//!   `Buffer`, `Date` and bigint.
//! - [`from_marker_json`] and [`to_marker_json`] read and write the bindings' marker JSON
//!   (`{"$undefined": true}`, `{"$num": "NaN"}`, `{"$utf16": [...]}`, `{"$bigint": "1"}`,
//!   `{"$date": "..."}`, `{"$bytes": [...]}`, `{"$buffer": [...]}`, `{"$map": [[k, v]]}`,
//!   `{"$set": [...]}`, and `{"$object": {...}}` for a plain object that looks like a marker),
//!   exactly as `enc` and `revive` in a generated `index.cjs` do; [`from_json`] and [`to_json`]
//!   do the same over [`js_json::Json`].
//! - [`ops`] holds the conversions the migrated ports need (`typeof`, truthiness, `String(x)`,
//!   `ToNumber`, `===`, SameValueZero, property reads, `parseInt`, `BigInt(string)`), each as V8
//!   runs it. `tests/fixtures/generate.mjs` writes Node's answers, which `tests/fixtures.rs`
//!   checks.
//!
//! Values never share identity: two objects are never `===`, as two values decoded from one
//! argument list are distinct unless the caller passed the same object twice. Conversion
//! recurses, so nesting is bounded by the stack (thousands of levels), unlike [`js_json`].

#![cfg_attr(not(windows), forbid(unsafe_code))]
#![cfg_attr(windows, deny(unsafe_code))]

pub mod date_text;
pub mod ops;
#[cfg(windows)]
#[expect(unsafe_code)]
mod windows_zone;

use js_json::Json;

/// A JavaScript value as the bindings pass it.
#[derive(Clone, Debug, PartialEq)]
pub enum JsValue {
    Undefined,
    Null,
    Bool(bool),
    Number(f64),
    /// UTF-16 code units, lone surrogates included.
    String(Vec<u16>),
    Array(Vec<JsValue>),
    Object(JsObject),
    /// A `Map`'s entries in insertion order.
    Map(Vec<(JsValue, JsValue)>),
    /// A `Set`'s items in insertion order.
    Set(Vec<JsValue>),
    /// A `Uint8Array` (`$bytes`).
    Bytes(Vec<u8>),
    /// A bigint in canonical decimal (`-12`, `0`).
    BigInt(String),
    /// A Node `Buffer` (`$buffer`): a `Uint8Array` whose `String()` decodes UTF-8.
    Buffer(Vec<u8>),
    /// A `Date` as its marker holds it: `toISOString()`, or `Invalid` for an invalid date.
    Date(String),
}

impl JsValue {
    /// A string value from Rust text.
    pub fn string(s: &str) -> JsValue {
        JsValue::String(units(s))
    }
}

/// The UTF-16 code units of Rust text.
pub fn units(s: &str) -> Vec<u16> {
    if s.is_ascii() {
        // The length is known, so it takes one allocation.
        s.bytes().map(u16::from).collect()
    } else {
        s.encode_utf16().collect()
    }
}

/// A property key: Rust text or UTF-16 code units.
pub trait Key {
    fn is_key(&self, units: &[u16]) -> bool;
    fn to_units(&self) -> Vec<u16>;
}

impl Key for str {
    fn is_key(&self, units: &[u16]) -> bool {
        // UTF-8 takes one to three bytes for a UTF-16 unit.
        (units.len()..=units.len() * 3).contains(&self.len())
            && self.encode_utf16().eq(units.iter().copied())
    }
    fn to_units(&self) -> Vec<u16> {
        units(self)
    }
}

impl Key for String {
    fn is_key(&self, units: &[u16]) -> bool {
        self.as_str().is_key(units)
    }
    fn to_units(&self) -> Vec<u16> {
        units(self)
    }
}

impl Key for [u16] {
    fn is_key(&self, units: &[u16]) -> bool {
        js_json::same_key(self, units)
    }
    fn to_units(&self) -> Vec<u16> {
        self.to_vec()
    }
}

impl Key for Vec<u16> {
    fn is_key(&self, units: &[u16]) -> bool {
        js_json::same_key(self, units)
    }
    fn to_units(&self) -> Vec<u16> {
        self.clone()
    }
}

/// A plain object's own properties in JavaScript's order: array-index keys (`"0"` to
/// `"4294967294"`) first, ascending, then the rest in insertion order.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct JsObject {
    entries: Vec<(Vec<u16>, JsValue)>,
}

impl JsObject {
    pub fn new() -> Self {
        Self::default()
    }

    fn position<K: Key + ?Sized>(&self, key: &K) -> Option<usize> {
        self.entries.iter().position(|(k, _)| key.is_key(k))
    }

    pub fn get<K: Key + ?Sized>(&self, key: &K) -> Option<&JsValue> {
        self.position(key).map(|i| &self.entries[i].1)
    }

    pub fn get_mut<K: Key + ?Sized>(&mut self, key: &K) -> Option<&mut JsValue> {
        self.position(key).map(|i| &mut self.entries[i].1)
    }

    pub fn contains_key<K: Key + ?Sized>(&self, key: &K) -> bool {
        self.position(key).is_some()
    }

    /// `object[key] = value`: a key already there keeps its place; returns the old value.
    pub fn insert<K: Key + ?Sized>(&mut self, key: &K, value: JsValue) -> Option<JsValue> {
        if let Some(i) = self.position(key) {
            return Some(std::mem::replace(&mut self.entries[i].1, value));
        }
        let key = key.to_units();
        let at = match js_json::array_index(&key) {
            Some(index) => self
                .entries
                .iter()
                .position(|(k, _)| js_json::array_index(k).is_none_or(|other| other > index))
                .unwrap_or(self.entries.len()),
            None => self.entries.len(),
        };
        self.entries.insert(at, (key, value));
        None
    }

    /// `delete object[key]`; returns the removed value.
    pub fn remove<K: Key + ?Sized>(&mut self, key: &K) -> Option<JsValue> {
        self.position(key).map(|i| self.entries.remove(i).1)
    }

    /// `Object.keys(object)`.
    pub fn keys(&self) -> impl Iterator<Item = &[u16]> {
        self.entries.iter().map(|(k, _)| k.as_slice())
    }

    pub fn iter(&self) -> impl Iterator<Item = (&[u16], &JsValue)> {
        self.entries.iter().map(|(k, v)| (k.as_slice(), v))
    }

    pub fn values_mut(&mut self) -> impl Iterator<Item = &mut JsValue> {
        self.entries.iter_mut().map(|(_, v)| v)
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

impl<'a> FromIterator<(&'a str, JsValue)> for JsObject {
    fn from_iter<I: IntoIterator<Item = (&'a str, JsValue)>>(items: I) -> Self {
        let mut object = JsObject::new();
        for (key, value) in items {
            object.insert(key, value);
        }
        object
    }
}

/// The keys `enc` escapes under `$object` when a plain object has one of them as its only key.
const MARKERS: [&str; 10] = [
    "$undefined",
    "$utf16",
    "$num",
    "$bigint",
    "$date",
    "$bytes",
    "$buffer",
    "$map",
    "$set",
    "$object",
];

/// Reads a value the bindings wrote as marker JSON.
pub fn from_marker_json(text: &str) -> Result<JsValue, String> {
    let json = js_json::parse(&units(text)).ok_or("SyntaxError: invalid marker JSON")?;
    from_json(&json)
}

/// Writes a value as the marker JSON the bindings read.
pub fn to_marker_json(value: &JsValue) -> String {
    String::from_utf16_lossy(&js_json::stringify(&to_json(value)))
}

fn marker(entries: &[(Vec<u16>, Json)]) -> Option<(String, &Json)> {
    let [(key, payload)] = entries else {
        return None;
    };
    let key = String::from_utf16(key).ok()?;
    MARKERS.contains(&key.as_str()).then_some((key, payload))
}

fn byte_list(payload: &Json) -> Result<Vec<u8>, String> {
    let Json::Arr(items) = payload else {
        return Err("TypeError: byte marker without an array".into());
    };
    items
        .iter()
        .map(|item| match item {
            Json::Num(n) => Ok(ops::to_uint8(*n)),
            _ => Err("TypeError: byte marker with a non-number".into()),
        })
        .collect()
}

fn plain_object(entries: &[(Vec<u16>, Json)]) -> Result<JsValue, String> {
    let mut object = JsObject::new();
    for (key, value) in entries {
        object.insert(key, from_json(value)?);
    }
    Ok(JsValue::Object(object))
}

/// The value marker JSON (already parsed) stands for, as `revive` decodes it.
pub fn from_json(json: &Json) -> Result<JsValue, String> {
    Ok(match json {
        Json::Null => JsValue::Null,
        Json::Bool(b) => JsValue::Bool(*b),
        Json::Num(n) => JsValue::Number(*n),
        Json::Str(s) => JsValue::String(s.clone()),
        Json::Arr(items) => JsValue::Array(items.iter().map(from_json).collect::<Result<_, _>>()?),
        Json::Obj(entries) => match marker(entries) {
            None => plain_object(entries)?,
            Some((key, payload)) => marker_value(&key, payload, entries)?,
        },
    })
}

fn marker_value<'a>(
    key: &str,
    payload: &'a Json,
    entries: &[(Vec<u16>, Json)],
) -> Result<JsValue, String> {
    let bad = || format!("TypeError: malformed {key} marker");
    let list = |p: &'a Json| -> Result<&'a [Json], String> {
        match p {
            Json::Arr(items) => Ok(items.as_slice()),
            _ => Err(bad()),
        }
    };
    Ok(match key {
        "$object" => match payload {
            Json::Obj(inner) => plain_object(inner)?,
            _ => plain_object(entries)?,
        },
        "$undefined" => JsValue::Undefined,
        "$utf16" => JsValue::String(
            list(payload)?
                .iter()
                .map(|u| match u {
                    Json::Num(n) => Ok(ops::to_uint32(*n) as u16),
                    _ => Err(bad()),
                })
                .collect::<Result<_, _>>()?,
        ),
        "$num" => JsValue::Number(match payload {
            Json::Num(n) => *n,
            Json::Str(s) => ops::string_to_number(s),
            _ => return Err(bad()),
        }),
        "$bigint" => match payload {
            Json::Str(s) => JsValue::BigInt(ops::string_to_bigint(s)?),
            _ => return Err(bad()),
        },
        "$date" => match payload {
            Json::Str(s) => JsValue::Date(String::from_utf16_lossy(s)),
            _ => return Err(bad()),
        },
        "$bytes" => JsValue::Bytes(byte_list(payload)?),
        "$buffer" => JsValue::Buffer(byte_list(payload)?),
        "$map" => JsValue::Map(
            list(payload)?
                .iter()
                .map(|pair| match pair {
                    Json::Arr(kv) => Ok((
                        kv.first().map_or(Ok(JsValue::Undefined), from_json)?,
                        kv.get(1).map_or(Ok(JsValue::Undefined), from_json)?,
                    )),
                    _ => Err(bad()),
                })
                .collect::<Result<_, _>>()?,
        ),
        _ => JsValue::Set(
            list(payload)?
                .iter()
                .map(from_json)
                .collect::<Result<_, _>>()?,
        ),
    })
}

fn tagged(key: &str, payload: Json) -> Json {
    Json::Obj(vec![(units(key), payload)])
}

fn byte_json(key: &str, bytes: &[u8]) -> Json {
    tagged(
        key,
        Json::Arr(bytes.iter().map(|b| Json::Num(f64::from(*b))).collect()),
    )
}

/// The marker JSON (before printing) `enc` writes for a value.
pub fn to_json(value: &JsValue) -> Json {
    match value {
        JsValue::Undefined => tagged("$undefined", Json::Bool(true)),
        JsValue::Null => Json::Null,
        JsValue::Bool(b) => Json::Bool(*b),
        JsValue::Number(n) if n.is_finite() && !(*n == 0.0 && n.is_sign_negative()) => {
            Json::Num(*n)
        }
        JsValue::Number(n) => {
            let text = if *n == 0.0 {
                "-0".to_owned()
            } else {
                js_json::number_to_string(*n)
            };
            tagged("$num", Json::Str(units(&text)))
        }
        JsValue::String(s) => {
            if char::decode_utf16(s.iter().copied()).all(|c| c.is_ok()) {
                Json::Str(s.clone())
            } else {
                tagged(
                    "$utf16",
                    Json::Arr(s.iter().map(|u| Json::Num(f64::from(*u))).collect()),
                )
            }
        }
        JsValue::Array(items) => Json::Arr(items.iter().map(to_json).collect()),
        JsValue::Object(object) => {
            let entries: Vec<(Vec<u16>, Json)> = object
                .iter()
                .map(|(k, v)| (k.to_vec(), to_json(v)))
                .collect();
            let plain = Json::Obj(entries);
            match &plain {
                Json::Obj(entries) if marker(entries).is_some() => tagged("$object", plain),
                _ => plain,
            }
        }
        JsValue::Map(entries) => tagged(
            "$map",
            Json::Arr(
                entries
                    .iter()
                    .map(|(k, v)| Json::Arr(vec![to_json(k), to_json(v)]))
                    .collect(),
            ),
        ),
        JsValue::Set(items) => tagged("$set", Json::Arr(items.iter().map(to_json).collect())),
        JsValue::Bytes(bytes) => byte_json("$bytes", bytes),
        JsValue::Buffer(bytes) => byte_json("$buffer", bytes),
        JsValue::BigInt(digits) => tagged("$bigint", Json::Str(units(digits))),
        JsValue::Date(text) => tagged("$date", Json::Str(units(text))),
    }
}
