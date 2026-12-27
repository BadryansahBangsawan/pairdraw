//! `cache/resource.ts`: a cache that lets go of what was used longest ago once it holds more than
//! its budget. What it lets go of is made again from the same input, so a budget decides how much
//! memory is held and never what is drawn.

use std::collections::HashMap;
use std::hash::Hash;
use std::time::{Duration, Instant};

const NONE: usize = usize::MAX;

struct Slot<K, V> {
    key: K,
    value: V,
    weight: usize,
    used: Option<Instant>,
    previous: usize,
    next: usize,
}

/// The entries in the order they were used, linked by slot number.
pub struct ResourceCache<K, V> {
    index: HashMap<K, usize>,
    slots: Vec<Option<Slot<K, V>>>,
    free: Vec<usize>,
    oldest: usize,
    newest: usize,
    held: usize,
    max_entries: usize,
    max_weight: usize,
    weight: fn(&V) -> usize,
    /// How long an entry stays after its last use, over the budget or not.
    keep: Option<Duration>,
}

impl<K: Clone + Eq + Hash, V> ResourceCache<K, V> {
    /// Holds up to `max_entries`.
    pub fn of_entries(max_entries: usize) -> Self {
        Self::new(max_entries, usize::MAX, |_| 1)
    }

    /// Holds up to `max_entries` that weigh up to `max_weight` together.
    pub fn new(max_entries: usize, max_weight: usize, weight: fn(&V) -> usize) -> Self {
        Self {
            index: HashMap::new(),
            slots: Vec::new(),
            free: Vec::new(),
            oldest: NONE,
            newest: NONE,
            held: 0,
            max_entries,
            max_weight,
            weight,
            keep: None,
        }
    }

    /// Keeps what was used less than `time` ago even over the budget: a picture that needs more
    /// than the budget at once would otherwise make every entry again each time it is drawn.
    pub fn keeping(mut self, time: Duration) -> Self {
        self.keep = Some(time);
        self
    }

    pub fn len(&self) -> usize {
        self.index.len()
    }

    pub fn is_empty(&self) -> bool {
        self.index.is_empty()
    }

    pub fn get<Q>(&mut self, key: &Q) -> Option<&V>
    where
        K: std::borrow::Borrow<Q>,
        Q: Eq + Hash + ?Sized,
    {
        let at = *self.index.get(key)?;
        if at != self.newest {
            self.unlink(at);
            self.append(at);
        }
        let now = self.now();
        let slot = self.slots[at].as_mut()?;
        slot.used = now;
        Some(&slot.value)
    }

    /// Keeps `value`, unless it weighs more than the whole budget.
    pub fn insert(&mut self, key: K, value: V) {
        self.remove(&key);
        let weight = (self.weight)(&value);
        let now = self.now();
        if self.keep.is_none() && weight > self.max_weight {
            return;
        }
        while self.oldest != NONE
            && (self.index.len() >= self.max_entries
                || self.held.saturating_add(weight) > self.max_weight)
            && self.may_go(self.oldest, now)
        {
            self.take(self.oldest);
        }
        let slot = Slot {
            key: key.clone(),
            value,
            weight,
            used: now,
            previous: NONE,
            next: NONE,
        };
        let at = match self.free.pop() {
            Some(at) => {
                self.slots[at] = Some(slot);
                at
            }
            None => {
                self.slots.push(Some(slot));
                self.slots.len() - 1
            }
        };
        self.index.insert(key, at);
        self.held += weight;
        self.append(at);
    }

    pub fn remove<Q>(&mut self, key: &Q)
    where
        K: std::borrow::Borrow<Q>,
        Q: Eq + Hash + ?Sized,
    {
        if let Some(&at) = self.index.get(key) {
            self.take(at);
        }
    }

    /// Drops the entries whose key `keep` turns down.
    pub fn retain(&mut self, keep: impl Fn(&K) -> bool) {
        let dropped: Vec<usize> = self
            .index
            .iter()
            .filter(|(key, _)| !keep(key))
            .map(|(_, &at)| at)
            .collect();
        for at in dropped {
            self.take(at);
        }
    }

    pub fn clear(&mut self) {
        self.index.clear();
        self.slots.clear();
        self.free.clear();
        self.oldest = NONE;
        self.newest = NONE;
        self.held = 0;
    }

    fn now(&self) -> Option<Instant> {
        self.keep.map(|_| Instant::now())
    }

    fn may_go(&self, at: usize, now: Option<Instant>) -> bool {
        match (self.keep, now, self.slots[at].as_ref()) {
            (Some(keep), Some(now), Some(slot)) => slot
                .used
                .is_none_or(|used| now.saturating_duration_since(used) >= keep),
            _ => true,
        }
    }

    fn take(&mut self, at: usize) {
        self.unlink(at);
        if let Some(slot) = self.slots[at].take() {
            self.index.remove(&slot.key);
            self.held -= slot.weight;
            self.free.push(at);
        }
    }

    fn unlink(&mut self, at: usize) {
        let Some((previous, next)) = self.slots[at].as_ref().map(|s| (s.previous, s.next)) else {
            return;
        };
        match self.slots.get_mut(previous).and_then(Option::as_mut) {
            Some(slot) => slot.next = next,
            None => self.oldest = next,
        }
        match self.slots.get_mut(next).and_then(Option::as_mut) {
            Some(slot) => slot.previous = previous,
            None => self.newest = previous,
        }
    }

    fn append(&mut self, at: usize) {
        let last = self.newest;
        if let Some(slot) = self.slots[at].as_mut() {
            slot.previous = last;
            slot.next = NONE;
        }
        match self.slots.get_mut(last).and_then(Option::as_mut) {
            Some(slot) => slot.next = at,
            None => self.oldest = at,
        }
        self.newest = at;
    }
}

impl<K, V> std::fmt::Debug for ResourceCache<K, V> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ResourceCache")
            .field("entries", &self.index.len())
            .field("weight", &self.held)
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn held(cache: &mut ResourceCache<&'static str, usize>) -> Vec<&'static str> {
        ["a", "b", "c", "d"]
            .into_iter()
            .filter(|key| cache.index.contains_key(key))
            .collect()
    }

    #[test]
    fn lets_go_of_what_was_used_longest_ago() {
        let mut cache = ResourceCache::of_entries(2);
        cache.insert("a", 1);
        cache.insert("b", 2);
        assert_eq!(cache.get("a"), Some(&1));
        cache.insert("c", 3);
        assert_eq!(held(&mut cache), ["a", "c"]);
        cache.insert("a", 4);
        assert_eq!((cache.len(), cache.get("a")), (2, Some(&4)));
        cache.insert("d", 5);
        assert_eq!(held(&mut cache), ["a", "d"]);
    }

    #[test]
    fn stays_within_its_weight() {
        let mut cache = ResourceCache::new(9, 10, |value: &usize| *value);
        cache.insert("a", 4);
        cache.insert("b", 4);
        cache.insert("c", 6);
        assert_eq!((held(&mut cache), cache.held), (vec!["b", "c"], 10));
        cache.insert("d", 11);
        assert_eq!(held(&mut cache), ["b", "c"], "too heavy to keep");
        cache.remove("b");
        cache.retain(|key| *key != "c");
        assert_eq!((cache.is_empty(), cache.held), (true, 0));
        cache.insert("a", 10);
        cache.clear();
        cache.insert("b", 10);
        assert_eq!(held(&mut cache), ["b"]);
    }

    #[test]
    fn keeps_what_is_in_use_over_the_budget() {
        let mut cache =
            ResourceCache::new(9, 10, |value: &usize| *value).keeping(Duration::from_secs(3600));
        cache.insert("a", 8);
        cache.insert("b", 20);
        assert_eq!(held(&mut cache), ["a", "b"]);
        cache.keep = Some(Duration::ZERO);
        cache.insert("c", 1);
        assert_eq!(held(&mut cache), ["c"]);
    }
}
