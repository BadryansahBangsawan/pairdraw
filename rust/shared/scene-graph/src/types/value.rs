//! The hand-written support of the generated node types: field slots, UTF-16 strings, records in
//! JavaScript key order, the marker JSON values decoding reads, error paths and messages, and the
//! canonical text primitives. `generated.rs` builds on these only.

use std::borrow::Borrow;
use std::fmt::{self, Write as _};
use std::mem;
use std::sync::Arc;

use js_json::{Json, array_index, number_to_string, quote};
use js_value::{JsObject, JsValue};

/// A member that may be missing: absent, present holding `undefined`, or a value.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Field<T> {
    #[default]
    Absent,
    Undefined,
    Value(T),
}

impl<T> Field<T> {
    /// The value, when the member holds one.
    pub fn value(&self) -> Option<&T> {
        match self {
            Field::Value(value) => Some(value),
            Field::Absent | Field::Undefined => None,
        }
    }
}

/// A value position whose type admits `undefined` (a record value of `number | undefined`).
#[derive(Clone, Debug, PartialEq)]
pub enum Slot<T> {
    Undefined,
    Value(T),
}

/// A wide value that stands apart from the node that has it. Copies share it until one is written.
#[derive(Debug, Default, PartialEq)]
pub struct Shared<T>(Arc<T>);

impl<T> Clone for Shared<T> {
    fn clone(&self) -> Self {
        Shared(Arc::clone(&self.0))
    }
}

impl<T> From<T> for Shared<T> {
    fn from(value: T) -> Self {
        Shared(Arc::new(value))
    }
}

impl<T: Clone> Shared<T> {
    pub fn into_inner(self) -> T {
        Arc::unwrap_or_clone(self.0)
    }
}

impl<T> std::ops::Deref for Shared<T> {
    type Target = T;

    fn deref(&self) -> &T {
        &self.0
    }
}

impl<T: Clone> std::ops::DerefMut for Shared<T> {
    fn deref_mut(&mut self) -> &mut T {
        Arc::make_mut(&mut self.0)
    }
}

impl<T> Borrow<T> for Shared<T> {
    fn borrow(&self) -> &T {
        &self.0
    }
}

/// An `unknown` payload: any JavaScript value the bindings pass ([`JsValue`]), `undefined`, maps,
/// sets and bytes included (ADR-029's one shared value type).
pub type Unknown = JsValue;

/// A `Map`'s entries in insertion order.
pub type JsMap<K, V> = Vec<(K, V)>;

/// A JavaScript string: UTF-16 code units, lone surrogates included.
#[derive(Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct JsString(pub Vec<u16>);

/// Four code units at a time into one word, which is all the map's own hasher then has to take: a walk over a page
/// looks up every layer by its id, and hashing the ids was a large part of it.
impl std::hash::Hash for JsString {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        let mix = |hash: u64, word: u64| {
            let wide =
                u128::from(hash ^ word).wrapping_mul(0x9e37_79b9_7f4a_7c15_f39c_c060_5ced_c835);
            (wide as u64) ^ ((wide >> 64) as u64)
        };
        let mut hash = self.0.len() as u64 ^ 0xa076_1d64_78bd_642f;
        for units in self.0.chunks(4) {
            let word = units
                .iter()
                .fold(0_u64, |word, unit| (word << 16) | u64::from(*unit));
            hash = mix(hash, word);
        }
        state.write_u64(hash);
    }
}

impl JsString {
    /// The text, when it holds no lone surrogate.
    pub fn to_rust(&self) -> Option<String> {
        String::from_utf16(&self.0).ok()
    }
}

impl From<&str> for JsString {
    fn from(text: &str) -> Self {
        JsString(text.encode_utf16().collect())
    }
}

impl PartialEq<str> for JsString {
    fn eq(&self, other: &str) -> bool {
        self.0.iter().copied().eq(other.encode_utf16())
    }
}

/// The mark that spells one UTF-16 code unit in a Rust `String`: U+FDD0 (a noncharacter)
/// followed by the unit in four lowercase hex digits.
const UNIT_MARK: char = '\u{FDD0}';

/// UTF-16 code units as a Rust `String` that keeps every unit: a lone surrogate, which a
/// `String` cannot hold, and the mark itself are spelled with [`UNIT_MARK`]. Error messages that
/// quote JavaScript strings are built with it so the driver can encode them exactly
/// ([`read_spelled`]).
pub fn spell_units(units: &[u16]) -> String {
    let mut out = String::with_capacity(units.len());
    for item in char::decode_utf16(units.iter().copied()) {
        match item {
            Ok(UNIT_MARK) => out.push_str(&format!("{UNIT_MARK}{:04x}", UNIT_MARK as u32)),
            Ok(c) => out.push(c),
            Err(lone) => out.push_str(&format!("{UNIT_MARK}{:04x}", lone.unpaired_surrogate())),
        }
    }
    out
}

/// The UTF-16 code units of a `String` [`spell_units`] made, exactly. Text without the mark is
/// its plain UTF-16.
pub fn read_spelled(text: &str) -> Vec<u16> {
    if !text.contains(UNIT_MARK) {
        return text.encode_utf16().collect();
    }
    let mut out = Vec::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find(UNIT_MARK) {
        out.extend(rest[..at].encode_utf16());
        let after = &rest[at + UNIT_MARK.len_utf8()..];
        match after
            .get(..4)
            .and_then(|hex| u16::from_str_radix(hex, 16).ok())
        {
            Some(unit) => {
                out.push(unit);
                rest = &after[4..];
            }
            None => {
                out.extend(UNIT_MARK.encode_utf16(&mut [0; 2]).iter());
                rest = after;
            }
        }
    }
    out.extend(rest.encode_utf16());
    out
}

impl JsString {
    /// The string as [`spell_units`] spells it, for messages that quote it.
    pub fn spelled(&self) -> String {
        spell_units(&self.0)
    }
}

impl fmt::Display for JsString {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&String::from_utf16_lossy(&self.0))
    }
}

/// A `Record<string, T>` object: its entries in JavaScript key order (array-index keys first,
/// ascending, then insertion order).
/// The order a typed object's keys were stored in, for the few types TS serialises as stored
/// (ADR-029, update 2026-12-10). It takes no part in equality, as `isEqual` ignores key order,
/// nor in the canonical encoding.
#[derive(Clone, Debug, Default)]
pub struct KeyOrder(pub Vec<&'static str>);

impl KeyOrder {
    /// Records `key` the first time it is seen, as a repeated JSON key keeps its first place.
    pub fn saw(&mut self, key: &'static str) {
        if !self.0.contains(&key) {
            self.0.push(key);
        }
    }
}

impl PartialEq for KeyOrder {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

/// The key orders of a node's or style override's nested `lineHeight` and `letterSpacing` objects.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TextLengthOrders {
    pub line_height: KeyOrder,
    pub letter_spacing: KeyOrder,
}

/// A `TextLength` with the key order it was written in. Equality ignores the key order, as
/// JavaScript `isEqual` does (and as [`KeyOrder`] and [`TextLengthOrders`] do).
#[derive(Clone, Debug)]
pub struct OrderedLength {
    pub length: super::generated::TextLength,
    pub key_order: KeyOrder,
}

impl PartialEq for OrderedLength {
    fn eq(&self, other: &Self) -> bool {
        self.length == other.length
    }
}

/// The key order of the plain object `value` as a `TextLength`, when it is one.
pub fn text_length_order(value: &Val) -> Option<KeyOrder> {
    let Val::Obj(entries) = value else {
        return None;
    };
    let mut order = KeyOrder::default();
    for (key, _) in entries {
        match key_text(key).as_deref() {
            Some("unit") => order.saw("unit"),
            Some("value") => order.saw("value"),
            _ => {}
        }
    }
    Some(order)
}

#[cfg(test)]
mod tests {
    use super::{KeyOrder, OrderedLength};
    use crate::types::{NodeField, NodePatch, Slot, TextLength, TextLengthUnit};

    fn length(unit: TextLengthUnit) -> TextLength {
        TextLength { unit, value: 4.0 }
    }

    #[test]
    fn ordered_length_equality_ignores_key_order() {
        let one = OrderedLength {
            length: length(TextLengthUnit::Pixels),
            key_order: KeyOrder(vec!["unit", "value"]),
        };
        let two = OrderedLength {
            length: length(TextLengthUnit::Pixels),
            key_order: KeyOrder(vec!["value", "unit"]),
        };
        assert_eq!(one, two);
        assert_eq!(
            NodePatch(vec![NodeField::Letterspacing(Slot::Value(one))]),
            NodePatch(vec![NodeField::Letterspacing(Slot::Value(two))])
        );
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Record<T>(pub Vec<(JsString, T)>);

impl<T> Default for Record<T> {
    fn default() -> Self {
        Record(Vec::new())
    }
}

impl<T> Record<T> {
    /// The value under `key`.
    pub fn get(&self, key: &str) -> Option<&T> {
        self.0.iter().find(|(k, _)| k == key).map(|(_, v)| v)
    }

    /// `record[key] = value`, keeping JavaScript's key order.
    pub fn insert(&mut self, key: JsString, value: T) {
        if let Some(slot) = self.0.iter_mut().find(|(k, _)| *k == key) {
            slot.1 = value;
            return;
        }
        let at = match array_index(&key.0) {
            Some(index) => self
                .0
                .iter()
                .position(|(k, _)| array_index(&k.0).is_none_or(|other| other > index))
                .unwrap_or(self.0.len()),
            None => self.0.len(),
        };
        self.0.insert(at, (key, value));
    }
}

// --- Marker JSON values -------------------------------------------------------------------------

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

/// A value as marker JSON carries it, read as the bindings' `revive` reads it.
#[derive(Clone, Debug, PartialEq)]
pub enum Val {
    Undefined,
    Null,
    Bool(bool),
    Num(f64),
    Str(Vec<u16>),
    Arr(Vec<Val>),
    /// A plain object's own keys in JavaScript order.
    Obj(Vec<(Vec<u16>, Val)>),
    /// A `Uint8Array` or Node `Buffer`.
    Bytes(Vec<u8>),
    Map(Vec<(Val, Val)>),
    Set(Vec<Val>),
    /// A bigint as its marker spells it.
    BigInt(Vec<u16>),
    /// A `Date` as its marker spells it.
    Date(Vec<u16>),
}

fn marker_name(key: &[u16]) -> Option<&'static str> {
    MARKERS
        .iter()
        .copied()
        .find(|m| m.encode_utf16().eq(key.iter().copied()))
}

/// The four spellings `codec.ts` revives; any other `$num` string stays a plain object.
fn num_marker(units: &[u16]) -> Option<f64> {
    match String::from_utf16(units).ok()?.as_str() {
        "NaN" => Some(f64::NAN),
        "Infinity" => Some(f64::INFINITY),
        "-Infinity" => Some(f64::NEG_INFINITY),
        "-0" => Some(-0.0),
        _ => None,
    }
}

/// A `$bigint` string `codec.ts` revives (`^-?[0-9]+$`), as `String(BigInt(text))` spells it.
fn bigint_marker(units: &[u16]) -> Option<Vec<u16>> {
    let digits = units.strip_prefix(&[u16::from(b'-')]).unwrap_or(units);
    if digits.is_empty()
        || !digits
            .iter()
            .all(|u| (u16::from(b'0')..=u16::from(b'9')).contains(u))
    {
        return None;
    }
    let first = digits.iter().position(|u| *u != u16::from(b'0'));
    let Some(first) = first else {
        return Some(vec![u16::from(b'0')]);
    };
    let mut out = Vec::with_capacity(digits.len() - first + 1);
    if digits.len() != units.len() {
        out.push(u16::from(b'-'));
    }
    out.extend_from_slice(&digits[first..]);
    Some(out)
}

/// JS SameValueZero between freshly revived values: a decoded object is never another one.
fn same_value_zero(a: &Val, b: &Val) -> bool {
    match (a, b) {
        (Val::Undefined, Val::Undefined) | (Val::Null, Val::Null) => true,
        (Val::Bool(x), Val::Bool(y)) => x == y,
        (Val::Num(x), Val::Num(y)) => x == y || (x.is_nan() && y.is_nan()),
        (Val::Str(x), Val::Str(y)) | (Val::BigInt(x), Val::BigInt(y)) => x == y,
        _ => false,
    }
}

fn byte_list(json: &mut Json) -> Option<Vec<u8>> {
    let Json::Arr(items) = json else { return None };
    items
        .iter()
        .map(|item| match item {
            Json::Num(n) if (0.0..=255.0).contains(n) && n.fract() == 0.0 => Some(*n as u8),
            _ => None,
        })
        .collect()
}

fn unit_list(json: &mut Json) -> Option<Vec<u16>> {
    let Json::Arr(items) = json else { return None };
    items
        .iter()
        .map(|item| match item {
            Json::Num(n) if (0.0..=65535.0).contains(n) && n.fract() == 0.0 => Some(*n as u16),
            _ => None,
        })
        .collect()
}

impl Val {
    /// Marker JSON text as a value; `InvalidJson` where `JSON.parse` throws.
    pub fn parse(text: &str) -> Result<Val, String> {
        let units: Vec<u16> = text.encode_utf16().collect();
        js_json::parse(&units)
            .map(Val::revive)
            .ok_or_else(|| "InvalidJson: marker JSON did not parse".to_owned())
    }

    /// `revive` of the bindings: one-key marker objects become the values they stand for.
    pub fn revive(json: Json) -> Val {
        let mut json = json;
        match &mut json {
            Json::Null => Val::Null,
            Json::Bool(b) => Val::Bool(*b),
            Json::Num(n) => Val::Num(*n),
            Json::Str(s) => Val::Str(mem::take(s)),
            Json::Arr(items) => Val::Arr(mem::take(items).into_iter().map(Val::revive).collect()),
            Json::Obj(entries) => {
                let mut entries = mem::take(entries);
                if entries.len() == 1
                    && let Some(marker) = marker_name(&entries[0].0)
                    && let Some((_, mut inner)) = entries.pop()
                {
                    return Val::marker(marker, &mut inner).unwrap_or_else(|| {
                        Val::Obj(vec![(marker.encode_utf16().collect(), Val::revive(inner))])
                    });
                }
                Val::Obj(
                    entries
                        .into_iter()
                        .map(|(k, v)| (k, Val::revive(v)))
                        .collect(),
                )
            }
        }
    }

    fn marker(marker: &str, inner: &mut Json) -> Option<Val> {
        Some(match marker {
            "$object" => {
                let Json::Obj(entries) = inner else {
                    return None;
                };
                Val::Obj(
                    mem::take(entries)
                        .into_iter()
                        .map(|(k, v)| (k, Val::revive(v)))
                        .collect(),
                )
            }
            "$undefined" => match inner {
                Json::Bool(true) => Val::Undefined,
                _ => return None,
            },
            "$utf16" => Val::Str(unit_list(inner)?),
            "$num" => match inner {
                Json::Str(s) => Val::Num(num_marker(s)?),
                _ => return None,
            },
            "$bytes" | "$buffer" => Val::Bytes(byte_list(inner)?),
            "$map" => {
                let Json::Arr(items) = inner else { return None };
                // `codec.ts` reads the whole value as a plain object when any entry is not a pair.
                if !items
                    .iter()
                    .all(|item| matches!(item, Json::Arr(pair) if pair.len() == 2))
                {
                    return None;
                }
                let mut entries = Vec::new();
                for item in mem::take(items) {
                    let Val::Arr(pair) = Val::revive(item) else {
                        return None;
                    };
                    let Ok([k, v]) = <[Val; 2]>::try_from(pair) else {
                        return None;
                    };
                    // `new Map(entries)`: a repeated key keeps its first place and its last value.
                    match entries
                        .iter_mut()
                        .find(|(seen, _)| same_value_zero(seen, &k))
                    {
                        Some(entry) => entry.1 = v,
                        None => entries.push((k, v)),
                    }
                }
                Val::Map(entries)
            }
            "$set" => {
                let Json::Arr(items) = inner else { return None };
                // `new Set(items)` keeps the first of equal items.
                let mut set: Vec<Val> = Vec::new();
                for item in mem::take(items).into_iter().map(Val::revive) {
                    if !set.iter().any(|seen| same_value_zero(seen, &item)) {
                        set.push(item);
                    }
                }
                Val::Set(set)
            }
            "$bigint" => match inner {
                Json::Str(s) => Val::BigInt(bigint_marker(s)?),
                _ => return None,
            },
            _ => match inner {
                Json::Str(s) => Val::Date(mem::take(s)),
                _ => return None,
            },
        })
    }

    /// The JS kind `oneOf` members are told apart by.
    pub fn kind(&self) -> &'static str {
        match self {
            Val::Bool(_) => "boolean",
            Val::Num(_) => "number",
            Val::Str(_) => "string",
            Val::Arr(_) => "array",
            Val::Obj(_) => "object",
            Val::Bytes(_) => "bytes",
            Val::Map(_) => "map",
            Val::Undefined | Val::Null | Val::Set(_) | Val::BigInt(_) | Val::Date(_) => "other",
        }
    }
}

// --- Paths and errors ---------------------------------------------------------------------------

/// Where a value sits in the node, rendered only for an error.
pub enum Path<'a> {
    Root,
    /// A member named in the input (quoted unless an identifier).
    Member(&'a Path<'a>, &'a [u16]),
    /// A member named by the table.
    Field(&'a Path<'a>, &'static str),
    /// A record entry, always quoted.
    Entry(&'a Path<'a>, &'a [u16]),
    Index(&'a Path<'a>, usize),
    /// A map entry's key (0) or value (1).
    MapPart(&'a Path<'a>, usize, u8),
}

fn is_identifier(key: &[u16]) -> bool {
    let ok = |u: u16, first: bool| {
        u == u16::from(b'_')
            || u == u16::from(b'$')
            || (u16::from(b'A')..=u16::from(b'Z')).contains(&u)
            || (u16::from(b'a')..=u16::from(b'z')).contains(&u)
            || (!first && (u16::from(b'0')..=u16::from(b'9')).contains(&u))
    };
    !key.is_empty() && key.iter().enumerate().all(|(i, &u)| ok(u, i == 0))
}

fn quoted(key: &[u16]) -> String {
    let mut out = Vec::new();
    quote(key, &mut out);
    String::from_utf16_lossy(&out)
}

impl Path<'_> {
    fn write_prefix(&self, out: &mut String) {
        match self {
            Path::Root => {}
            Path::Member(parent, key) => member(parent, key, out),
            Path::Field(parent, name) => {
                let units: Vec<u16> = name.encode_utf16().collect();
                member(parent, &units, out);
            }
            Path::Entry(parent, key) => {
                parent.write_prefix(out);
                let _ = write!(out, "[{}]", quoted(key));
            }
            Path::Index(parent, i) => {
                parent.write_prefix(out);
                let _ = write!(out, "[{i}]");
            }
            Path::MapPart(parent, i, part) => {
                parent.write_prefix(out);
                let _ = write!(out, "[{i}][{part}]");
            }
        }
    }
}

fn member(parent: &Path<'_>, key: &[u16], out: &mut String) {
    parent.write_prefix(out);
    if !is_identifier(key) {
        let _ = write!(out, "[{}]", quoted(key));
    } else {
        if !matches!(parent, Path::Root) {
            out.push('.');
        }
        out.push_str(&String::from_utf16_lossy(key));
    }
}

impl fmt::Display for Path<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if matches!(self, Path::Root) {
            return f.write_str("(node)");
        }
        let mut out = String::new();
        self.write_prefix(&mut out);
        f.write_str(&out)
    }
}

pub fn expected(path: &Path<'_>, desc: &str) -> String {
    format!("InvalidField: {path}: expected {desc}")
}

pub fn unknown_field(path: &Path<'_>) -> String {
    format!("InvalidField: {path}: unknown field")
}

pub fn missing(path: &Path<'_>) -> String {
    format!("InvalidField: {path}: missing")
}

/// A member key as text, or `None` for a key no member has (one with a lone surrogate).
pub fn key_text(key: &[u16]) -> Option<String> {
    String::from_utf16(key).ok()
}

// --- Decoding primitives ------------------------------------------------------------------------

pub fn dec_num(v: Val, p: &Path<'_>, desc: &str) -> Result<f64, String> {
    match v {
        Val::Num(n) => Ok(n),
        _ => Err(expected(p, desc)),
    }
}

pub fn dec_str(v: Val, p: &Path<'_>, desc: &str) -> Result<JsString, String> {
    match v {
        Val::Str(s) => Ok(JsString(s)),
        _ => Err(expected(p, desc)),
    }
}

pub fn dec_bool(v: Val, p: &Path<'_>, desc: &str) -> Result<bool, String> {
    match v {
        Val::Bool(b) => Ok(b),
        _ => Err(expected(p, desc)),
    }
}

pub fn dec_bytes(v: Val, p: &Path<'_>, desc: &str) -> Result<Vec<u8>, String> {
    match v {
        Val::Bytes(b) => Ok(b),
        _ => Err(expected(p, desc)),
    }
}

/// An `unknown` payload: any value.
pub fn dec_unknown(v: Val, _p: &Path<'_>, _desc: &str) -> Result<Unknown, String> {
    Ok(to_js_value(v))
}

fn to_js_value(v: Val) -> JsValue {
    match v {
        Val::Undefined => JsValue::Undefined,
        Val::Null => JsValue::Null,
        Val::Bool(b) => JsValue::Bool(b),
        Val::Num(n) => JsValue::Number(n),
        Val::Str(s) => JsValue::String(s),
        Val::Arr(items) => JsValue::Array(items.into_iter().map(to_js_value).collect()),
        Val::Obj(entries) => {
            let mut object = JsObject::new();
            for (key, value) in entries {
                object.insert(&key, to_js_value(value));
            }
            JsValue::Object(object)
        }
        Val::Bytes(bytes) => JsValue::Bytes(bytes),
        Val::Map(entries) => JsValue::Map(
            entries
                .into_iter()
                .map(|(k, v)| (to_js_value(k), to_js_value(v)))
                .collect(),
        ),
        Val::Set(items) => JsValue::Set(items.into_iter().map(to_js_value).collect()),
        Val::BigInt(digits) => JsValue::BigInt(String::from_utf16_lossy(&digits)),
        Val::Date(text) => JsValue::Date(String::from_utf16_lossy(&text)),
    }
}

/// `Undefined` for `undefined`, else the value `f` decodes.
pub fn dec_slot<T>(
    v: Val,
    p: &Path<'_>,
    desc: &str,
    f: impl Fn(Val, &Path<'_>, &str) -> Result<T, String>,
) -> Result<Slot<T>, String> {
    match v {
        Val::Undefined => Ok(Slot::Undefined),
        v => f(v, p, desc).map(Slot::Value),
    }
}

/// `None` for `null`, else the value `f` decodes.
pub fn dec_opt<T>(
    v: Val,
    p: &Path<'_>,
    desc: &str,
    f: impl Fn(Val, &Path<'_>, &str) -> Result<T, String>,
) -> Result<Option<T>, String> {
    match v {
        Val::Null => Ok(None),
        v => f(v, p, desc).map(Some),
    }
}

/// A member that admits `undefined`: present `undefined`, or the value `f` decodes.
pub fn dec_field<T>(
    v: Val,
    p: &Path<'_>,
    desc: &str,
    f: impl Fn(Val, &Path<'_>, &str) -> Result<T, String>,
) -> Result<Field<T>, String> {
    match v {
        Val::Undefined => Ok(Field::Undefined),
        v => f(v, p, desc).map(Field::Value),
    }
}

/// An array whose items `f` decodes (each described as `item`).
pub fn dec_vec<T>(
    v: Val,
    p: &Path<'_>,
    desc: &str,
    item: &str,
    f: impl Fn(Val, &Path<'_>, &str) -> Result<T, String>,
) -> Result<Vec<T>, String> {
    let Val::Arr(items) = v else {
        return Err(expected(p, desc));
    };
    items
        .into_iter()
        .enumerate()
        .map(|(i, x)| f(x, &Path::Index(p, i), item))
        .collect()
}

/// A `Record<string, T>` whose values `f` decodes (each described as `item`).
pub fn dec_record<T>(
    v: Val,
    p: &Path<'_>,
    desc: &str,
    item: &str,
    f: impl Fn(Val, &Path<'_>, &str) -> Result<T, String>,
) -> Result<Record<T>, String> {
    let Val::Obj(entries) = v else {
        return Err(expected(p, desc));
    };
    let mut record = Vec::with_capacity(entries.len());
    for (key, x) in entries {
        let value = f(x, &Path::Entry(p, &key), item)?;
        record.push((JsString(key), value));
    }
    Ok(Record(record))
}

/// A `Map` whose keys and values decode with the described decoders.
pub fn dec_map<K, V>(
    v: Val,
    p: &Path<'_>,
    desc: &str,
    (kd, fk): (&str, impl Fn(Val, &Path<'_>, &str) -> Result<K, String>),
    (vd, fv): (&str, impl Fn(Val, &Path<'_>, &str) -> Result<V, String>),
) -> Result<JsMap<K, V>, String> {
    let Val::Map(entries) = v else {
        return Err(expected(p, desc));
    };
    let mut map = Vec::with_capacity(entries.len());
    for (i, (k, x)) in entries.into_iter().enumerate() {
        let key = fk(k, &Path::MapPart(p, i, 0), kd)?;
        let value = fv(x, &Path::MapPart(p, i, 1), vd)?;
        map.push((key, value));
    }
    Ok(map)
}

/// A string-literal union.
pub fn dec_enum<E: JsEnum>(v: Val, p: &Path<'_>, desc: &str) -> Result<E, String> {
    match v {
        Val::Str(s) => E::parse(&s).ok_or_else(|| expected(p, desc)),
        _ => Err(expected(p, desc)),
    }
}

/// A required member decoded into `slot`, or `missing`.
pub fn need<T>(slot: Option<T>, p: &Path<'_>, name: &'static str) -> Result<T, String> {
    slot.ok_or_else(|| missing(&Path::Field(p, name)))
}

/// A required member that admits `undefined`: present, or `missing`.
pub fn need_field<T>(slot: &Field<T>, p: &Path<'_>, name: &'static str) -> Result<(), String> {
    match slot {
        Field::Absent => Err(missing(&Path::Field(p, name))),
        Field::Undefined | Field::Value(_) => Ok(()),
    }
}

/// A string-literal union: its values and their text.
pub trait JsEnum: Sized + Copy {
    fn text(self) -> &'static str;
    fn parse(units: &[u16]) -> Option<Self>;
}

/// A string-literal union type: `js_enum!(Name { Variant = "TEXT", ... })` declares the enum
/// with `ALL`, `as_str` and `from_units`, and its [`JsEnum`] impl.
macro_rules! js_enum {
    ($name:ident { $($variant:ident = $text:literal),* $(,)? }) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum $name {
            $($variant),*
        }

        impl $name {
            pub const ALL: [$name; [$($text),*].len()] = [$($name::$variant),*];

            pub fn as_str(self) -> &'static str {
                match self {
                    $($name::$variant => $text),*
                }
            }

            pub fn from_units(units: &[u16]) -> Option<Self> {
                Self::ALL
                    .into_iter()
                    .find(|v| v.as_str().encode_utf16().eq(units.iter().copied()))
            }
        }

        impl JsEnum for $name {
            fn text(self) -> &'static str {
                self.as_str()
            }
            fn parse(units: &[u16]) -> Option<Self> {
                $name::from_units(units)
            }
        }
    };
}
pub(crate) use js_enum;

// --- Canonical text primitives ------------------------------------------------------------------

fn push(out: &mut Vec<u16>, text: &str) {
    out.extend(text.encode_utf16());
}

fn well_formed(s: &[u16]) -> bool {
    let mut i = 0;
    while i < s.len() {
        match s[i] {
            0xD800..=0xDBFF if s.get(i + 1).is_some_and(|n| (0xDC00..=0xDFFF).contains(n)) => {
                i += 2
            }
            0xD800..=0xDFFF => return false,
            _ => i += 1,
        }
    }
    true
}

pub fn enc_num(n: f64, out: &mut Vec<u16>) {
    if n.is_nan() {
        push(out, r#"{"$num":"NaN"}"#);
    } else if n == f64::INFINITY {
        push(out, r#"{"$num":"Infinity"}"#);
    } else if n == f64::NEG_INFINITY {
        push(out, r#"{"$num":"-Infinity"}"#);
    } else if n == 0.0 && n.is_sign_negative() {
        push(out, r#"{"$num":"-0"}"#);
    } else {
        push(out, &number_to_string(n));
    }
}

pub fn enc_units(s: &[u16], out: &mut Vec<u16>) {
    if well_formed(s) {
        quote(s, out);
    } else {
        push(out, r#"{"$utf16":["#);
        for (i, u) in s.iter().enumerate() {
            if i > 0 {
                out.push(u16::from(b','));
            }
            push(out, &u.to_string());
        }
        push(out, "]}");
    }
}

pub fn enc_str(s: &JsString, out: &mut Vec<u16>) {
    enc_units(&s.0, out);
}

pub fn enc_bool(b: bool, out: &mut Vec<u16>) {
    push(out, if b { "true" } else { "false" });
}

pub fn enc_bytes(bytes: &[u8], out: &mut Vec<u16>) {
    push(out, r#"{"$bytes":["#);
    for (i, b) in bytes.iter().enumerate() {
        if i > 0 {
            out.push(u16::from(b','));
        }
        push(out, &b.to_string());
    }
    push(out, "]}");
}

pub fn enc_undefined(out: &mut Vec<u16>) {
    push(out, r#"{"$undefined":true}"#);
}

pub fn enc_null(out: &mut Vec<u16>) {
    push(out, "null");
}

/// Literal text: punctuation and pre-quoted member keys.
pub fn enc_raw(text: &str, out: &mut Vec<u16>) {
    push(out, text);
}

/// The separator before an object member or array item.
pub fn enc_sep(first: &mut bool, out: &mut Vec<u16>) {
    if !mem::take(first) {
        out.push(u16::from(b','));
    }
}

/// A plain object's entries in their own order, under `$object` when it looks like a marker.
pub fn enc_entries<T: Borrow<U>, U: ?Sized>(
    entries: &[(JsString, T)],
    out: &mut Vec<u16>,
    item: impl Fn(&U, &mut Vec<u16>),
) {
    let escape = entries.len() == 1 && marker_name(&entries[0].0.0).is_some();
    if escape {
        push(out, r#"{"$object":"#);
    }
    out.push(u16::from(b'{'));
    for (i, (key, value)) in entries.iter().enumerate() {
        if i > 0 {
            out.push(u16::from(b','));
        }
        quote(&key.0, out);
        out.push(u16::from(b':'));
        item(value.borrow(), out);
    }
    out.push(u16::from(b'}'));
    if escape {
        out.push(u16::from(b'}'));
    }
}

/// Any value as `encodeValue` writes it, keeping JavaScript's key order: `unknown` payloads.
pub fn enc_unknown(value: &Unknown, out: &mut Vec<u16>) {
    match value {
        JsValue::Undefined => enc_undefined(out),
        JsValue::Null => enc_null(out),
        JsValue::Bool(b) => enc_bool(*b, out),
        JsValue::Number(n) => enc_num(*n, out),
        JsValue::String(s) => enc_units(s, out),
        JsValue::BigInt(digits) => {
            push(out, r#"{"$bigint":"#);
            quote(&digits.encode_utf16().collect::<Vec<u16>>(), out);
            out.push(u16::from(b'}'));
        }
        JsValue::Array(items) => enc_vec(items, out, enc_unknown),
        JsValue::Bytes(bytes) | JsValue::Buffer(bytes) => enc_bytes(bytes, out),
        JsValue::Map(entries) => enc_map(entries, out, enc_unknown, enc_unknown),
        JsValue::Set(items) => {
            push(out, r#"{"$set":"#);
            enc_vec(items, out, enc_unknown);
            out.push(u16::from(b'}'));
        }
        JsValue::Object(object) => enc_object(object, out),
        // A `Date` has no own enumerable keys, so `encodeValue` writes it as an empty object.
        JsValue::Date(_) => push(out, "{}"),
    }
}

fn enc_object(object: &JsObject, out: &mut Vec<u16>) {
    let escape = object.len() == 1 && object.keys().any(|k| marker_name(k).is_some());
    if escape {
        push(out, r#"{"$object":"#);
    }
    out.push(u16::from(b'{'));
    for (i, (key, value)) in object.iter().enumerate() {
        if i > 0 {
            out.push(u16::from(b','));
        }
        quote(key, out);
        out.push(u16::from(b':'));
        enc_unknown(value, out);
    }
    out.push(u16::from(b'}'));
    if escape {
        out.push(u16::from(b'}'));
    }
}

/// `{"$undefined":true}` for `undefined`, else the value `f` writes.
pub fn enc_slot<T: Borrow<U>, U: ?Sized>(
    x: &Slot<T>,
    out: &mut Vec<u16>,
    f: impl Fn(&U, &mut Vec<u16>),
) {
    match x {
        Slot::Undefined => enc_undefined(out),
        Slot::Value(x) => f(x.borrow(), out),
    }
}

/// `null` for `None`, else the value `f` writes.
pub fn enc_opt<T: Borrow<U>, U: ?Sized>(
    x: &Option<T>,
    out: &mut Vec<u16>,
    f: impl Fn(&U, &mut Vec<u16>),
) {
    match x {
        None => enc_null(out),
        Some(x) => f(x.borrow(), out),
    }
}

/// An array, each item written by `f`.
pub fn enc_vec<T: Borrow<U>, U: ?Sized>(
    x: &[T],
    out: &mut Vec<u16>,
    f: impl Fn(&U, &mut Vec<u16>),
) {
    out.push(u16::from(b'['));
    for (i, item) in x.iter().enumerate() {
        if i > 0 {
            out.push(u16::from(b','));
        }
        f(item.borrow(), out);
    }
    out.push(u16::from(b']'));
}

/// A `Map` as `{"$map":[[k,v],...]}`.
pub fn enc_map<K: Borrow<KU>, V: Borrow<VU>, KU: ?Sized, VU: ?Sized>(
    x: &[(K, V)],
    out: &mut Vec<u16>,
    fk: impl Fn(&KU, &mut Vec<u16>),
    fv: impl Fn(&VU, &mut Vec<u16>),
) {
    push(out, r#"{"$map":["#);
    for (i, (k, v)) in x.iter().enumerate() {
        if i > 0 {
            out.push(u16::from(b','));
        }
        out.push(u16::from(b'['));
        fk(k.borrow(), out);
        out.push(u16::from(b','));
        fv(v.borrow(), out);
        out.push(u16::from(b']'));
    }
    push(out, "]}");
}

/// A string-literal union's text.
pub fn enc_enum<E: JsEnum>(x: &E, out: &mut Vec<u16>) {
    quote(&x.text().encode_utf16().collect::<Vec<u16>>(), out);
}

/// A typed object's members, written in the order they are given.
pub struct ObjectWriter<'a> {
    out: &'a mut Vec<u16>,
    first: bool,
}

impl<'a> ObjectWriter<'a> {
    pub fn new(out: &'a mut Vec<u16>) -> Self {
        out.push(u16::from(b'{'));
        ObjectWriter { out, first: true }
    }

    fn key(&mut self, key: &str) {
        if !mem::take(&mut self.first) {
            self.out.push(u16::from(b','));
        }
        enc_units(&key.encode_utf16().collect::<Vec<u16>>(), self.out);
        self.out.push(u16::from(b':'));
    }

    /// A required member.
    pub fn member<T: Borrow<U> + ?Sized, U: ?Sized>(
        &mut self,
        key: &str,
        x: &T,
        f: impl Fn(&U, &mut Vec<u16>),
    ) {
        self.key(key);
        f(x.borrow(), self.out);
    }

    /// A member that may be absent or `undefined`.
    pub fn field<T: Borrow<U>, U: ?Sized>(
        &mut self,
        key: &str,
        x: &Field<T>,
        f: impl Fn(&U, &mut Vec<u16>),
    ) {
        match x {
            Field::Absent => {}
            Field::Undefined => {
                self.key(key);
                enc_undefined(self.out);
            }
            Field::Value(x) => {
                self.key(key);
                f(x.borrow(), self.out);
            }
        }
    }

    pub fn end(self) {
        self.out.push(u16::from(b'}'));
    }
}
