//! `DecodedMap` (`packages/fig/src/document/decoded-map.ts`): a read-only, insertion-ordered map
//! whose values are decoded on read.

use std::hash::Hash;

/// A read-only view of a map whose values are transformed as they are read.
///
/// The TS class takes a `decode` callback; the Rust API takes a decode function as a generic
/// parameter, so callers can pass a closure, a function item, or a named type.
pub struct DecodedMap<K, V, W, F> {
    source: Vec<(K, V)>,
    decode: F,
    marker: std::marker::PhantomData<fn() -> W>,
}

impl<K, V, W, F> DecodedMap<K, V, W, F>
where
    K: PartialEq,
    F: Fn(&V) -> W,
{
    pub fn new(source: Vec<(K, V)>, decode: F) -> Self {
        Self {
            source,
            decode,
            marker: std::marker::PhantomData,
        }
    }

    /// `size`.
    pub fn size(&self) -> usize {
        self.source.len()
    }

    pub fn is_empty(&self) -> bool {
        self.source.is_empty()
    }

    /// `get(key)`, decoding the value once it is found.
    pub fn get(&self, key: &K) -> Option<W> {
        self.source
            .iter()
            .find(|(candidate, _)| candidate == key)
            .map(|(_, value)| (self.decode)(value))
    }

    /// `has(key)`.
    pub fn has(&self, key: &K) -> bool {
        self.source.iter().any(|(candidate, _)| candidate == key)
    }

    /// `keys()`.
    pub fn keys(&self) -> impl Iterator<Item = &K> {
        self.source.iter().map(|(key, _)| key)
    }

    /// `values()`.
    pub fn values(&self) -> impl Iterator<Item = W> + '_ {
        self.source.iter().map(|(_, value)| (self.decode)(value))
    }

    /// `entries()`.
    pub fn entries(&self) -> impl Iterator<Item = (&K, W)> + '_ {
        self.source
            .iter()
            .map(|(key, value)| (key, (self.decode)(value)))
    }
}

impl<K, V, W, F> DecodedMap<K, V, W, F>
where
    K: Clone + Eq + Hash,
    F: Fn(&V) -> W,
{
    /// Iteration through an unordered map, as TS `ReadonlyMap` does.
    pub fn from_map(source: std::collections::HashMap<K, V>, decode: F) -> Self {
        Self::new(source.into_iter().collect(), decode)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_on_read_and_keeps_order() {
        let map = DecodedMap::new(
            vec![("a".to_owned(), 1), ("b".to_owned(), 2)],
            |value: &i32| value * 10,
        );
        assert_eq!(map.size(), 2);
        assert_eq!(map.get(&"a".to_owned()), Some(10));
        assert_eq!(map.get(&"z".to_owned()), None);
        assert!(map.has(&"b".to_owned()));
        assert_eq!(map.keys().cloned().collect::<Vec<_>>(), vec!["a", "b"]);
        assert_eq!(map.values().collect::<Vec<_>>(), vec![10, 20]);
        assert_eq!(
            map.entries()
                .map(|(key, value)| (key.clone(), value))
                .collect::<Vec<_>>(),
            vec![("a".to_owned(), 10), ("b".to_owned(), 20)]
        );
    }
}
