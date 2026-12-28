//! What a [`Map`](crate::Map) holds when it keeps the order of its keys: a list of fields.
//!
//! The published crate holds an `IndexMap`: 72 bytes for the map, and for each field its hash, a
//! key of its own and a value of 72 bytes, beside a table of places. A document has millions of
//! maps of two or three fields, and the same few hundred names in all of them. Here a map is one
//! list, a name that many maps have is kept once, and a value takes 32 bytes.

use crate::value::Value;
use alloc::boxed::Box;
use alloc::string::String;
use alloc::vec::{self, Vec};
use core::borrow::Borrow;
use core::fmt::{self, Debug};
use core::hash::{Hash, Hasher};
use core::iter::FusedIterator;
use core::mem;
use core::slice;
use indexmap::IndexMap;

#[cfg(feature = "std")]
type Places = IndexMap<String, (), std::collections::hash_map::RandomState>;
#[cfg(not(feature = "std"))]
type Places = IndexMap<String, (), foldhash::fast::RandomState>;

/// A map of more fields than this finds them by a table, as looking through all of them takes too long.
const FEW: usize = 128;

/// A few bits of a key, to tell most keys apart without reading them.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Print(u32);

impl Print {
    #[inline]
    fn of<Q: ?Sized + Hash>(key: &Q) -> Print {
        let mut printer = Printer(0);
        key.hash(&mut printer);
        Print((printer.0 >> 32) as u32 ^ printer.0 as u32)
    }
}

struct Printer(u64);

impl Hasher for Printer {
    #[inline]
    fn write(&mut self, bytes: &[u8]) {
        let (first, last) = if let (Some(first), Some(last)) =
            (bytes.first_chunk::<8>(), bytes.last_chunk::<8>())
        {
            (u64::from_le_bytes(*first), u64::from_le_bytes(*last))
        } else if let (Some(first), Some(last)) =
            (bytes.first_chunk::<4>(), bytes.last_chunk::<4>())
        {
            (
                u64::from(u32::from_le_bytes(*first)),
                u64::from(u32::from_le_bytes(*last)),
            )
        } else {
            let all = bytes
                .iter()
                .fold(0, |all, byte| all << 8 | u64::from(*byte));
            (all, 0)
        };
        let first = first ^ 0x9e37_79b9_7f4a_7c15 ^ self.0 ^ bytes.len() as u64;
        let wide = u128::from(first).wrapping_mul(u128::from(last ^ 0xa076_1d64_78bd_642f));
        self.0 = wide as u64 ^ (wide >> 64) as u64;
    }

    /// What ends a text: every key has it.
    #[inline]
    fn write_u8(&mut self, _: u8) {}

    #[inline]
    fn finish(&self) -> u64 {
        self.0
    }
}

/// The names that maps share. There is room for so many; a name that finds none stays with its map.
#[cfg(feature = "std")]
mod names {
    use super::Print;
    use alloc::string::String;
    use std::sync::OnceLock;

    const ROOM: usize = 4096;
    const TRIES: usize = 8;
    const LONGEST: usize = 48;

    static NAMES: [OnceLock<(u32, String)>; ROOM] = [const { OnceLock::new() }; ROOM];

    /// Whether a key looks like the name of a field, not like an id or a text of a document.
    fn is_name(key: &str) -> bool {
        let mut bytes = key.bytes();
        key.len() <= LONGEST
            && bytes
                .next()
                .is_some_and(|first| first.is_ascii_alphabetic() || first == b'$')
            && bytes.all(|byte| byte.is_ascii_alphanumeric())
    }

    #[inline]
    pub fn shared(print: Print, key: &str) -> Option<&'static String> {
        for at in 0..TRIES {
            let place = &NAMES[(print.0 as usize).wrapping_add(at) % ROOM];
            if let Some((known, name)) = place.get() {
                if *known == print.0 && name == key {
                    return Some(name);
                }
                continue;
            }
            if !is_name(key) {
                return None;
            }
            // Another thread may put a name here first.
            let (known, name) = place.get_or_init(|| (print.0, String::from(key)));
            if *known == print.0 && name == key {
                return Some(name);
            }
        }
        None
    }
}

#[cfg(not(feature = "std"))]
mod names {
    pub fn shared(_: super::Print, _: &str) -> Option<&'static alloc::string::String> {
        None
    }
}

#[derive(Clone)]
enum Key {
    Shared(Print, &'static String),
    Own(Print, Box<String>),
}

impl Key {
    #[inline]
    fn new(print: Print, key: String) -> Key {
        match names::shared(print, &key) {
            Some(name) => Key::Shared(print, name),
            None => Key::Own(print, Box::new(key)),
        }
    }

    #[inline]
    fn print(&self) -> Print {
        match self {
            Key::Shared(print, _) | Key::Own(print, _) => *print,
        }
    }

    #[inline]
    fn text(&self) -> &String {
        match self {
            Key::Shared(_, name) => name,
            Key::Own(_, key) => key,
        }
    }

    #[inline]
    fn into_text(self) -> String {
        match self {
            Key::Shared(_, name) => name.clone(),
            Key::Own(_, key) => *key,
        }
    }

    #[inline]
    fn same(&self, other: &Key) -> bool {
        match (self, other) {
            (Key::Shared(_, a), Key::Shared(_, b)) => core::ptr::eq(*a, *b) || a == b,
            _ => self.print() == other.print() && self.text() == other.text(),
        }
    }
}

#[derive(Clone)]
pub struct Field {
    key: Key,
    value: Value,
}

/// The fields of a map in their order.
#[derive(Clone)]
pub enum Fields {
    Few(Vec<Field>),
    Many(Box<Many>),
}

#[derive(Clone)]
pub struct Many {
    fields: Vec<Field>,
    /// The key of each field, in the same order.
    places: Places,
}

impl Default for Fields {
    #[inline]
    fn default() -> Self {
        Fields::Few(Vec::new())
    }
}

impl Fields {
    #[inline]
    pub fn with_capacity(capacity: usize) -> Self {
        Fields::Few(Vec::with_capacity(capacity))
    }

    #[inline]
    fn list(&self) -> &[Field] {
        match self {
            Fields::Few(fields) => fields,
            Fields::Many(many) => &many.fields,
        }
    }

    #[inline]
    fn list_mut(&mut self) -> &mut [Field] {
        match self {
            Fields::Few(fields) => fields,
            Fields::Many(many) => &mut many.fields,
        }
    }

    fn into_list(self) -> Vec<Field> {
        match self {
            Fields::Few(fields) => fields,
            Fields::Many(many) => many.fields,
        }
    }

    #[inline]
    fn place_of<Q>(&self, print: Print, key: &Q) -> Option<usize>
    where
        String: Borrow<Q>,
        Q: ?Sized + Eq + Hash,
    {
        match self {
            Fields::Few(fields) => fields
                .iter()
                .position(|field| field.key.print() == print && field.key.text().borrow() == key),
            Fields::Many(many) => many.places.get_index_of(&ByKey(key)),
        }
    }

    #[inline]
    fn place<Q>(&self, key: &Q) -> Option<usize>
    where
        String: Borrow<Q>,
        Q: ?Sized + Eq + Hash,
    {
        self.place_of(Print::of(key), key)
    }

    #[inline]
    fn put_last(&mut self, print: Print, key: String, value: Value) {
        if let Fields::Few(fields) = self {
            if fields.len() < FEW {
                fields.push(Field {
                    key: Key::new(print, key),
                    value,
                });
                return;
            }
            self.make_many();
        }
        self.put_at(self.len(), print, key, value);
    }

    #[cold]
    fn make_many(&mut self) {
        let fields = mem::take(self).into_list();
        let places = fields
            .iter()
            .map(|field| (field.key.text().clone(), ()))
            .collect();
        *self = Fields::Many(Box::new(Many { fields, places }));
    }

    /// Puts a field that the map does not have at a place.
    fn put_at(&mut self, at: usize, print: Print, key: String, value: Value) {
        let field = Field {
            key: Key::new(print, key),
            value,
        };
        match self {
            Fields::Few(fields) => fields.insert(at, field),
            Fields::Many(many) => {
                many.places.shift_insert(at, field.key.text().clone(), ());
                many.fields.insert(at, field);
            }
        }
    }

    fn take_shift(&mut self, at: usize) -> Field {
        match self {
            Fields::Few(fields) => fields.remove(at),
            Fields::Many(many) => {
                many.places.shift_remove_index(at);
                many.fields.remove(at)
            }
        }
    }

    fn take_swap(&mut self, at: usize) -> Field {
        match self {
            Fields::Few(fields) => fields.swap_remove(at),
            Fields::Many(many) => {
                many.places.swap_remove_index(at);
                many.fields.swap_remove(at)
            }
        }
    }

    pub fn clear(&mut self) {
        match self {
            Fields::Few(fields) => fields.clear(),
            Fields::Many(_) => *self = Fields::default(),
        }
    }

    #[inline]
    pub fn get<Q>(&self, key: &Q) -> Option<&Value>
    where
        String: Borrow<Q>,
        Q: ?Sized + Eq + Hash,
    {
        let at = self.place(key)?;
        Some(&self.list()[at].value)
    }

    #[inline]
    pub fn contains_key<Q>(&self, key: &Q) -> bool
    where
        String: Borrow<Q>,
        Q: ?Sized + Eq + Hash,
    {
        self.place(key).is_some()
    }

    #[inline]
    pub fn get_mut<Q>(&mut self, key: &Q) -> Option<&mut Value>
    where
        String: Borrow<Q>,
        Q: ?Sized + Eq + Hash,
    {
        let at = self.place(key)?;
        Some(&mut self.list_mut()[at].value)
    }

    pub fn get_key_value<Q>(&self, key: &Q) -> Option<(&String, &Value)>
    where
        String: Borrow<Q>,
        Q: ?Sized + Eq + Hash,
    {
        let field = &self.list()[self.place(key)?];
        Some((field.key.text(), &field.value))
    }

    #[inline]
    pub fn insert(&mut self, key: String, value: Value) -> Option<Value> {
        let print = Print::of(key.as_str());
        match self.place_of(print, key.as_str()) {
            Some(at) => Some(mem::replace(&mut self.list_mut()[at].value, value)),
            None => {
                self.put_last(print, key, value);
                None
            }
        }
    }

    pub fn shift_insert(&mut self, at: usize, key: String, value: Value) -> Option<Value> {
        let print = Print::of(key.as_str());
        let Some(from) = self.place_of(print, key.as_str()) else {
            if self.len() == FEW {
                self.make_many();
            }
            self.put_at(at, print, key, value);
            return None;
        };
        let len = self.len();
        assert!(
            at < len,
            "index out of bounds: the len is {len} but the index is {at}"
        );
        let Field { key, value: old } = self.take_shift(from);
        self.put_at(at, print, key.into_text(), value);
        Some(old)
    }

    pub fn swap_remove<Q>(&mut self, key: &Q) -> Option<Value>
    where
        String: Borrow<Q>,
        Q: ?Sized + Eq + Hash,
    {
        let at = self.place(key)?;
        Some(self.take_swap(at).value)
    }

    pub fn swap_remove_entry<Q>(&mut self, key: &Q) -> Option<(String, Value)>
    where
        String: Borrow<Q>,
        Q: ?Sized + Eq + Hash,
    {
        let at = self.place(key)?;
        Some(self.take_swap(at).into_pair())
    }

    pub fn shift_remove<Q>(&mut self, key: &Q) -> Option<Value>
    where
        String: Borrow<Q>,
        Q: ?Sized + Eq + Hash,
    {
        let at = self.place(key)?;
        Some(self.take_shift(at).value)
    }

    pub fn shift_remove_entry<Q>(&mut self, key: &Q) -> Option<(String, Value)>
    where
        String: Borrow<Q>,
        Q: ?Sized + Eq + Hash,
    {
        let at = self.place(key)?;
        Some(self.take_shift(at).into_pair())
    }

    pub fn entry(&mut self, key: String) -> Entry<'_> {
        let print = Print::of(key.as_str());
        match self.place_of(print, key.as_str()) {
            Some(at) => Entry::Occupied(OccupiedEntry { fields: self, at }),
            None => Entry::Vacant(VacantEntry {
                fields: self,
                print,
                key,
            }),
        }
    }

    #[inline]
    pub fn len(&self) -> usize {
        self.list().len()
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.list().is_empty()
    }

    #[inline]
    pub fn iter(&self) -> Iter<'_> {
        Iter(self.list().iter())
    }

    #[inline]
    pub fn iter_mut(&mut self) -> IterMut<'_> {
        IterMut(self.list_mut().iter_mut())
    }

    #[inline]
    pub fn keys(&self) -> Keys<'_> {
        Keys(self.list().iter())
    }

    #[inline]
    pub fn values(&self) -> Values<'_> {
        Values(self.list().iter())
    }

    #[inline]
    pub fn values_mut(&mut self) -> ValuesMut<'_> {
        ValuesMut(self.list_mut().iter_mut())
    }

    pub fn into_values(self) -> IntoValues {
        IntoValues(self.into_list().into_iter())
    }

    pub fn retain(&mut self, mut keep: impl FnMut(&String, &mut Value) -> bool) {
        match self {
            Fields::Few(fields) => {
                fields.retain_mut(|field| keep(field.key.text(), &mut field.value));
            }
            Fields::Many(many) => {
                many.fields
                    .retain_mut(|field| keep(field.key.text(), &mut field.value));
                self.find_places();
            }
        }
    }

    pub fn sort_unstable_keys(&mut self) {
        self.list_mut()
            .sort_unstable_by(|a, b| a.key.text().cmp(b.key.text()));
        self.find_places();
    }

    /// Makes the table again once the fields stand elsewhere.
    fn find_places(&mut self) {
        if let Fields::Many(many) = self {
            many.places.clear();
            let keys = many.fields.iter().map(|field| field.key.text().clone());
            many.places.extend(keys.map(|key| (key, ())));
        }
    }
}

impl Field {
    #[inline]
    fn into_pair(self) -> (String, Value) {
        (self.key.into_text(), self.value)
    }
}

/// A key to look up in the table of places.
struct ByKey<'a, Q: ?Sized>(&'a Q);

impl<Q: ?Sized + Hash> Hash for ByKey<'_, Q> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.0.hash(state);
    }
}

impl<Q: ?Sized + Eq> indexmap::Equivalent<String> for ByKey<'_, Q>
where
    String: Borrow<Q>,
{
    fn equivalent(&self, key: &String) -> bool {
        self.0 == key.borrow()
    }
}

impl PartialEq for Fields {
    /// Two maps are the same whatever the order of their fields.
    fn eq(&self, other: &Self) -> bool {
        let (mine, others) = (self.list(), other.list());
        mine.len() == others.len()
            && mine.iter().zip(others).all(|(mine, beside)| {
                if mine.key.same(&beside.key) {
                    return mine.value == beside.value;
                }
                let at = other.place_of(mine.key.print(), mine.key.text().as_str());
                at.is_some_and(|at| mine.value == others[at].value)
            })
    }
}

impl Debug for Fields {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_map().entries(self.iter()).finish()
    }
}

impl Extend<(String, Value)> for Fields {
    fn extend<T: IntoIterator<Item = (String, Value)>>(&mut self, iter: T) {
        let iter = iter.into_iter();
        if let Fields::Few(fields) = self {
            // Keys may come that the map has.
            let more = iter.size_hint().0;
            fields.reserve(if fields.is_empty() {
                more.min(FEW)
            } else {
                more.div_ceil(2).min(FEW)
            });
        }
        iter.for_each(|(key, value)| {
            self.insert(key, value);
        });
    }
}

impl FromIterator<(String, Value)> for Fields {
    fn from_iter<T: IntoIterator<Item = (String, Value)>>(iter: T) -> Self {
        let mut fields = Fields::default();
        fields.extend(iter);
        fields
    }
}

impl IntoIterator for Fields {
    type Item = (String, Value);
    type IntoIter = IntoIter;

    #[inline]
    fn into_iter(self) -> IntoIter {
        IntoIter(self.into_list().into_iter())
    }
}

pub enum Entry<'a> {
    Occupied(OccupiedEntry<'a>),
    Vacant(VacantEntry<'a>),
}

pub struct VacantEntry<'a> {
    fields: &'a mut Fields,
    print: Print,
    key: String,
}

impl<'a> VacantEntry<'a> {
    pub fn key(&self) -> &String {
        &self.key
    }

    pub fn insert(self, value: Value) -> &'a mut Value {
        let at = self.fields.len();
        self.fields.put_last(self.print, self.key, value);
        &mut self.fields.list_mut()[at].value
    }
}

pub struct OccupiedEntry<'a> {
    fields: &'a mut Fields,
    at: usize,
}

impl<'a> OccupiedEntry<'a> {
    pub fn key(&self) -> &String {
        self.fields.list()[self.at].key.text()
    }

    pub fn get(&self) -> &Value {
        &self.fields.list()[self.at].value
    }

    pub fn get_mut(&mut self) -> &mut Value {
        &mut self.fields.list_mut()[self.at].value
    }

    pub fn into_mut(self) -> &'a mut Value {
        &mut self.fields.list_mut()[self.at].value
    }

    pub fn insert(&mut self, value: Value) -> Value {
        mem::replace(self.get_mut(), value)
    }

    pub fn swap_remove(self) -> Value {
        self.fields.take_swap(self.at).value
    }

    pub fn shift_remove(self) -> Value {
        self.fields.take_shift(self.at).value
    }

    pub fn swap_remove_entry(self) -> (String, Value) {
        self.fields.take_swap(self.at).into_pair()
    }

    pub fn shift_remove_entry(self) -> (String, Value) {
        self.fields.take_shift(self.at).into_pair()
    }
}

macro_rules! iterator {
    ($name:ident $(<$life:lifetime>)?, $list:ty, $item:ty, $field:ident => $made:expr) => {
        pub struct $name $(<$life>)? ($list);

        impl $(<$life>)? Iterator for $name $(<$life>)? {
            type Item = $item;

            #[inline]
            fn next(&mut self) -> Option<Self::Item> {
                self.0.next().map(|$field| $made)
            }

            #[inline]
            fn size_hint(&self) -> (usize, Option<usize>) {
                self.0.size_hint()
            }
        }

        impl $(<$life>)? DoubleEndedIterator for $name $(<$life>)? {
            #[inline]
            fn next_back(&mut self) -> Option<Self::Item> {
                self.0.next_back().map(|$field| $made)
            }
        }

        impl $(<$life>)? ExactSizeIterator for $name $(<$life>)? {}
        impl $(<$life>)? FusedIterator for $name $(<$life>)? {}
    };
}

iterator!(Iter<'a>, slice::Iter<'a, Field>, (&'a String, &'a Value), field => (field.key.text(), &field.value));
iterator!(IterMut<'a>, slice::IterMut<'a, Field>, (&'a String, &'a mut Value), field => {
    let Field { key, value } = field;
    (key.text(), value)
});
iterator!(Keys<'a>, slice::Iter<'a, Field>, &'a String, field => field.key.text());
iterator!(Values<'a>, slice::Iter<'a, Field>, &'a Value, field => &field.value);
iterator!(ValuesMut<'a>, slice::IterMut<'a, Field>, &'a mut Value, field => &mut field.value);
iterator!(IntoIter, vec::IntoIter<Field>, (String, Value), field => field.into_pair());
iterator!(IntoValues, vec::IntoIter<Field>, Value, field => field.value);

impl Clone for Iter<'_> {
    #[inline]
    fn clone(&self) -> Self {
        Iter(self.0.clone())
    }
}

impl Clone for Keys<'_> {
    #[inline]
    fn clone(&self) -> Self {
        Keys(self.0.clone())
    }
}

impl Clone for Values<'_> {
    #[inline]
    fn clone(&self) -> Self {
        Values(self.0.clone())
    }
}

impl Debug for Iter<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_list().entries(self.clone()).finish()
    }
}

impl Debug for Keys<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_list().entries(self.clone()).finish()
    }
}

impl Debug for Values<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_list().entries(self.clone()).finish()
    }
}

macro_rules! debug_rest {
    ($($name:ty, $field:ident => $made:expr;)*) => {$(
        impl Debug for $name {
            fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                let rest = self.0.as_slice().iter().map(|$field| $made);
                formatter.debug_list().entries(rest).finish()
            }
        }
    )*};
}

debug_rest! {
    IterMut<'_>, field => (field.key.text(), &field.value);
    IntoIter, field => (field.key.text(), &field.value);
    ValuesMut<'_>, field => &field.value;
    IntoValues, field => &field.value;
}
