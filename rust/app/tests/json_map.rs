//! serde_json is built from `rust/serde-json`, where a map is a list of fields and not an `IndexMap` (ADR-078). It has
//! to do what the published crate does, step for step.

use indexmap::IndexMap;
use serde_json::map::Entry;
use serde_json::{Map, Value, json};

struct Dice(u64);

impl Dice {
    fn below(&mut self, sides: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33) as usize % sides
    }
}

/// Names that maps share, ids that stay with their map, and long keys that begin and end alike.
fn key(at: usize) -> String {
    match at % 4 {
        0 => format!("name{at}"),
        1 => format!("{at}:{at}"),
        2 => format!("a longer key, that is no name {at}, and ends the same"),
        _ => format!("{}", char::from(b'a' + (at % 26) as u8)),
    }
}

/// One change of both, picked by the dice.
fn step(
    dice: &mut Dice,
    map: &mut Map<String, Value>,
    known: &mut IndexMap<String, Value>,
    names: usize,
    at: usize,
) {
    let key = key(dice.below(names));
    let value = Value::from(at);
    match dice.below(12) {
        0..=5 => assert_eq!(
            map.insert(key.clone(), value.clone()),
            known.insert(key, value)
        ),
        6 => assert_eq!(
            map.shift_remove(key.as_str()),
            known.shift_remove(key.as_str())
        ),
        7 => assert_eq!(map.swap_remove_entry(&key), known.swap_remove_entry(&key)),
        8 if !known.is_empty() => {
            let to = dice.below(known.len());
            let old = map.shift_insert(to, key.clone(), value.clone());
            assert_eq!(old, known.shift_insert(to, key, value));
        }
        9 => {
            let made = match map.entry(key.clone()) {
                Entry::Vacant(entry) => entry.insert(value.clone()).clone(),
                Entry::Occupied(entry) => entry.get().clone(),
            };
            assert_eq!(made, *known.entry(key).or_insert(value));
        }
        10 if at.is_multiple_of(50) => {
            map.sort_keys();
            known.sort_keys();
        }
        11 if at.is_multiple_of(40) => {
            let keep =
                |_: &String, value: &mut Value| !value.as_u64().unwrap_or(0).is_multiple_of(3);
            map.retain(keep);
            known.retain(keep);
        }
        _ => assert_eq!(map.get_key_value(&key), known.get_key_value(&key)),
    }
}

#[test]
fn a_map_does_what_an_index_map_does() {
    let mut dice = Dice(7);
    // The last has more keys than are looked for one after the other.
    for names in [3, 20, 400] {
        let mut map = Map::new();
        let mut known = IndexMap::new();
        for at in 0..6000 {
            step(&mut dice, &mut map, &mut known, names, at);
            assert_eq!(map.len(), known.len());
            if at % 25 > 0 {
                continue;
            }
            assert!(map.iter().eq(known.iter()));
            assert_eq!(format!("{map:?}"), format!("{known:?}"));
            let turned: Map<String, Value> = known
                .iter()
                .rev()
                .map(|(key, value)| (key.clone(), value.clone()))
                .collect();
            assert_eq!(map, turned);
            assert!(map.clone().into_iter().eq(known.clone()));
            assert!(known.keys().all(|key| map.contains_key(key)));
            let text = Value::Object(map.clone()).to_string();
            let read: Value = serde_json::from_str(&text).expect("what was written");
            assert_eq!(read.to_string(), text);
        }
    }
}

#[test]
fn a_map_differs_by_a_key_and_by_a_value() {
    assert_ne!(json!({ "a": 1 }), json!({ "b": 1 }));
    assert_ne!(json!({ "a": 1 }), json!({ "a": 2 }));
    assert_ne!(json!({ "a": 1 }), json!({}));
    assert_eq!(json!({ "a": 1, "b": 2 }), json!({ "b": 2, "a": 1 }));
}

/// What the copy is there for; the published crate takes 72 bytes, and its names one text each.
#[test]
fn a_value_is_small_and_a_name_is_kept_once() {
    assert_eq!(size_of::<Value>(), 32);
    let maps = [json!({ "sessionID": 1 }), json!({ "sessionID": 2 })];
    let names: Vec<*const u8> = maps
        .iter()
        .filter_map(|map| map.as_object()?.keys().next())
        .map(|name| name.as_ptr())
        .collect();
    assert_eq!(names.len(), 2);
    assert_eq!(names[0], names[1]);
}
