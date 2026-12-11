//! `ResourceCache` (`packages/core/src/cache/resource.ts`): bounded, owning LRU storage. Hits
//! relink numeric slots; iteration follows the key index's insertion order and does not touch
//! recency. Weights and budgets are JS numbers, checked as safe integers the way the original
//! checks them. A value set twice is two owned values, so a replaced entry is always disposed
//! (`old.value !== value` holds for every owned value).

use indexmap::IndexMap;
use std::hash::Hash;

/// `CacheRemovalReason`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reason {
    Evict,
    Replace,
    Delete,
    Clear,
}

impl Reason {
    pub fn as_str(self) -> &'static str {
        match self {
            Reason::Evict => "evict",
            Reason::Replace => "replace",
            Reason::Delete => "delete",
            Reason::Clear => "clear",
        }
    }
}

pub type Weigh<K, V> = Box<dyn Fn(&V, &K) -> f64>;
type Dispose<K, V> = Box<dyn FnMut(&V, &K, Reason) -> Result<(), String>>;

/// `ResourceCacheOptions`.
pub struct Options<K, V> {
    pub max_entries: Option<f64>,
    pub max_weight: Option<f64>,
    pub weight: Option<Weigh<K, V>>,
    pub dispose: Option<Dispose<K, V>>,
}

struct Slot<K, V> {
    key: K,
    value: V,
    weight: f64,
    previous: isize,
    next: isize,
}

const MAX_SAFE: f64 = 9_007_199_254_740_991.0;

/// `Number.isSafeInteger(x)`.
fn safe_integer(x: f64) -> bool {
    x.is_finite() && x.trunc() == x && x.abs() <= MAX_SAFE
}

/// `ResourceCache<K, V>`.
pub struct ResourceCache<K, V> {
    index: IndexMap<K, usize>,
    slots: Vec<Option<Slot<K, V>>>,
    free: Vec<usize>,
    oldest: isize,
    newest: isize,
    total_weight: f64,
    max_entries: f64,
    max_weight: f64,
    weigh: Option<Weigh<K, V>>,
    on_dispose: Option<Dispose<K, V>>,
}

const AGGREGATE: &str = "AggregateError: ResourceCache cleanup failed";

#[expect(
    clippy::cast_possible_wrap,
    clippy::cast_sign_loss,
    reason = "slot indexes are small and -1 marks none, as in the original"
)]
impl<K: Clone + Eq + Hash, V> ResourceCache<K, V> {
    /// `new ResourceCache(options)`.
    pub fn new(options: Options<K, V>) -> Result<Self, String> {
        let max_entries = options.max_entries.unwrap_or(f64::INFINITY);
        let max_weight = options.max_weight.unwrap_or(f64::INFINITY);
        if !(max_entries == f64::INFINITY || (safe_integer(max_entries) && max_entries >= 0.0))
            || !(max_weight == f64::INFINITY || (safe_integer(max_weight) && max_weight >= 0.0))
            || (max_entries == f64::INFINITY && max_weight == f64::INFINITY)
        {
            return Err(
                "RangeError: ResourceCache requires a finite non-negative count or weight budget"
                    .into(),
            );
        }
        Ok(Self {
            index: IndexMap::new(),
            slots: Vec::new(),
            free: Vec::new(),
            oldest: -1,
            newest: -1,
            total_weight: 0.0,
            max_entries,
            max_weight: max_weight.min(MAX_SAFE),
            weigh: options.weight,
            on_dispose: options.dispose,
        })
    }

    pub fn size(&self) -> usize {
        self.index.len()
    }

    pub fn weight(&self) -> f64 {
        self.total_weight
    }

    /// `maxBytes`.
    pub fn max_bytes(&self) -> f64 {
        self.max_weight
    }

    /// `setMaxWeight(maxWeight)`.
    pub fn set_max_weight(&mut self, max_weight: f64) -> Result<(), String> {
        if !(max_weight == f64::INFINITY || (safe_integer(max_weight) && max_weight >= 0.0))
            || (self.max_entries == f64::INFINITY && max_weight == f64::INFINITY)
        {
            return Err(
                "RangeError: ResourceCache requires a finite non-negative weight budget".into(),
            );
        }
        self.max_weight = max_weight.min(MAX_SAFE);
        let mut removed = Vec::new();
        while self.total_weight > self.max_weight {
            removed.push((self.remove(self.oldest as usize)?, Reason::Evict));
        }
        self.dispose(removed)
    }

    pub fn has(&self, key: &K) -> bool {
        self.index.contains_key(key)
    }

    pub fn peek(&self, key: &K) -> Option<&V> {
        let index = *self.index.get(key)?;
        self.slots[index].as_ref().map(|s| &s.value)
    }

    /// `get(key)`: the value, made the newest.
    pub fn get(&mut self, key: &K) -> Result<Option<&V>, String> {
        let Some(&index) = self.index.get(key) else {
            return Ok(None);
        };
        if index as isize != self.newest {
            self.unlink(index)?;
            self.append(index)?;
        }
        Ok(self.slots[index].as_ref().map(|s| &s.value))
    }

    /// `set(key, value)`: `false` when the value cannot fit.
    pub fn set(&mut self, key: K, value: V) -> Result<bool, String> {
        let weight = self.weigh.as_ref().map_or(1.0, |w| w(&value, &key));
        if !safe_integer(weight)
            || weight < 0.0
            || (weight == 0.0 && self.max_entries == f64::INFINITY)
        {
            return Err("RangeError: ResourceCache requires safe-integer weights and a finite entry limit for zero weights".into());
        }
        if self.max_entries == 0.0 || weight > self.max_weight {
            return Ok(false);
        }
        let mut removed = Vec::new();
        if let Some(&existing) = self.index.get(&key) {
            removed.push((self.remove(existing)?, Reason::Replace));
        }
        #[expect(clippy::cast_precision_loss, reason = "an entry count")]
        while self.size() as f64 >= self.max_entries || weight > self.max_weight - self.total_weight
        {
            removed.push((self.remove(self.oldest as usize)?, Reason::Evict));
        }
        let index = self.free.pop().unwrap_or(self.slots.len());
        let slot = Slot {
            key: key.clone(),
            value,
            weight,
            previous: -1,
            next: -1,
        };
        if index == self.slots.len() {
            self.slots.push(Some(slot));
        } else {
            self.slots[index] = Some(slot);
        }
        self.index.insert(key, index);
        self.total_weight += weight;
        self.append(index)?;
        self.dispose(removed)?;
        Ok(true)
    }

    /// `delete(key)`; a throwing dispose throws as it is.
    pub fn delete(&mut self, key: &K) -> Result<bool, String> {
        let Some(&index) = self.index.get(key) else {
            return Ok(false);
        };
        let slot = self.remove(index)?;
        if let Some(dispose) = self.on_dispose.as_mut() {
            dispose(&slot.value, &slot.key, Reason::Delete)?;
        }
        Ok(true)
    }

    /// `deleteWhere(predicate)`.
    pub fn delete_where(
        &mut self,
        mut predicate: impl FnMut(&V, &K) -> bool,
    ) -> Result<(), String> {
        let mut selected = Vec::new();
        for (key, &index) in &self.index {
            if let Some(slot) = &self.slots[index]
                && predicate(&slot.value, key)
            {
                selected.push(index);
            }
        }
        let mut removed = Vec::new();
        for index in selected {
            removed.push((self.remove(index)?, Reason::Delete));
        }
        self.dispose(removed)
    }

    /// `clear()`: disposes in slot order.
    pub fn clear(&mut self) -> Result<(), String> {
        let slots = std::mem::take(&mut self.slots);
        self.index.clear();
        self.free.clear();
        self.oldest = -1;
        self.newest = -1;
        self.total_weight = 0.0;
        self.dispose(
            slots
                .into_iter()
                .flatten()
                .map(|slot| (slot, Reason::Clear))
                .collect(),
        )
    }

    /// `entries()`: in the key index's order.
    pub fn entries(&self) -> Vec<(&K, &V)> {
        self.index
            .iter()
            .filter_map(|(key, &index)| self.slots[index].as_ref().map(|s| (key, &s.value)))
            .collect()
    }

    fn slot_mut(&mut self, index: isize) -> Result<&mut Slot<K, V>, String> {
        usize::try_from(index)
            .ok()
            .and_then(|i| self.slots.get_mut(i))
            .and_then(Option::as_mut)
            .ok_or_else(|| "Error: Invalid ResourceCache link".to_owned())
    }

    fn unlink(&mut self, index: usize) -> Result<(), String> {
        let (previous, next) = {
            let slot = self.slot_mut(index as isize)?;
            (slot.previous, slot.next)
        };
        if previous == -1 {
            self.oldest = next;
        } else {
            self.slot_mut(previous)?.next = next;
        }
        if next == -1 {
            self.newest = previous;
        } else {
            self.slot_mut(next)?.previous = previous;
        }
        Ok(())
    }

    fn append(&mut self, index: usize) -> Result<(), String> {
        let newest = self.newest;
        {
            let slot = self.slot_mut(index as isize)?;
            slot.previous = newest;
            slot.next = -1;
        }
        if newest == -1 {
            self.oldest = index as isize;
        } else {
            self.slot_mut(newest)?.next = index as isize;
        }
        self.newest = index as isize;
        Ok(())
    }

    fn remove(&mut self, index: usize) -> Result<Slot<K, V>, String> {
        self.unlink(index)?;
        let slot = self.slots[index]
            .take()
            .ok_or_else(|| "Error: Invalid ResourceCache link".to_owned())?;
        self.index.shift_remove(&slot.key);
        self.free.push(index);
        self.total_weight -= slot.weight;
        if self.index.is_empty() {
            self.total_weight = 0.0;
        }
        Ok(slot)
    }

    fn dispose(&mut self, removed: Vec<(Slot<K, V>, Reason)>) -> Result<(), String> {
        let mut failed = false;
        if let Some(dispose) = self.on_dispose.as_mut() {
            for (slot, reason) in &removed {
                if dispose(&slot.value, &slot.key, *reason).is_err() {
                    failed = true;
                }
            }
        }
        if failed {
            Err(AGGREGATE.to_owned())
        } else {
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cache(max_entries: f64) -> ResourceCache<String, u32> {
        let options = Options {
            max_entries: Some(max_entries),
            max_weight: None,
            weight: None,
            dispose: None,
        };
        ResourceCache::new(options).unwrap_or_else(|e| unreachable!("{e}"))
    }

    #[test]
    fn evicts_the_least_recently_used() -> Result<(), String> {
        let mut c = cache(2.0);
        c.set("a".into(), 1)?;
        c.set("b".into(), 2)?;
        assert_eq!(c.get(&"a".into())?, Some(&1));
        c.set("c".into(), 3)?;
        assert!(c.has(&"a".into()));
        assert!(!c.has(&"b".into()));
        assert_eq!(c.size(), 2);
        Ok(())
    }

    #[test]
    fn refuses_an_unbounded_budget() {
        let options: Options<String, u32> = Options {
            max_entries: None,
            max_weight: None,
            weight: None,
            dispose: None,
        };
        assert!(ResourceCache::new(options).is_err());
    }
}
