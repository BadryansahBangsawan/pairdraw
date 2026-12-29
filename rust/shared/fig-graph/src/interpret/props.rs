//! The properties of an occurrence and of a claim: a record's own fields, shared.
//!
//! TypeScript spreads a record (`{...source}`), which copies the names and shares the values. A
//! `serde_json::Value` cannot be shared by its parts, so a field here says where its value stands
//! in a shared record until something sets it.

use std::collections::HashMap;
use std::sync::Arc;

use serde_json::Value;

use super::names::Name;
use super::val::{self, Obj, get, is_undef, list, opt};

/// Where in a record a value stands.
#[derive(Clone, Copy, Debug)]
enum Place {
    /// It is the record.
    Own,
    /// `record[key]`.
    Record,
    /// `record.symbolData.symbolOverrides[at][key]`.
    Override,
    /// `record.derivedSymbolData[at][key]`.
    Derived,
}

/// A layer of a large file has several lists of some sixty of these, so one takes no more than
/// four words.
#[derive(Clone, Debug)]
struct Field {
    name: Name,
    record: Arc<Value>,
    at: u32,
    place: Place,
    /// [`Name::print`] of the name.
    print: u16,
}

impl Field {
    fn new(key: &str, record: Arc<Value>, place: Place, at: u32) -> Field {
        let (name, print) = Name::of(key);
        Field {
            name,
            record,
            at,
            place,
            print,
        }
    }

    fn key(&self) -> &str {
        self.name.text()
    }

    fn value(&self) -> Option<&Value> {
        if matches!(self.place, Place::Own) {
            return Some(&self.record);
        }
        holder(&self.record, self.place, self.at)?
            .as_object()?
            .get(self.key())
    }

    /// The value from now on is that of `other`.
    fn take_value(&mut self, other: &Field) {
        self.record = Arc::clone(&other.record);
        self.at = other.at;
        self.place = other.place;
    }
}

fn holder(record: &Value, place: Place, at: u32) -> Option<&Value> {
    match place {
        Place::Own | Place::Record => Some(record),
        Place::Override => overrides(record).get(at as usize),
        Place::Derived => derived(record).get(at as usize),
    }
}

/// `record.symbolData?.symbolOverrides ?? []`.
pub fn overrides(record: &Value) -> &[Value] {
    list(opt(get(record, "symbolData"), "symbolOverrides"))
}

/// `record.derivedSymbolData ?? []`.
pub fn derived(record: &Value) -> &[Value] {
    list(get(record, "derivedSymbolData"))
}

/// Two lists longer than this are put together through a table.
const LONG: usize = 256;

/// A copy shares its fields with what it was copied from until one of the two is written.
#[derive(Clone, Debug, Default)]
pub struct Props {
    fields: Arc<Vec<Field>>,
}

impl Props {
    fn at_place(record: &Arc<Value>, place: Place, at: u32) -> Props {
        let fields = match holder(record, place, at) {
            Some(v) if is_undef(v) => Vec::new(),
            Some(Value::Object(o)) => o
                .keys()
                .map(|key| Field::new(key, Arc::clone(record), place, at))
                .collect(),
            _ => Vec::new(),
        };
        Props {
            fields: Arc::new(fields),
        }
    }

    fn position(&self, key: &str) -> Option<usize> {
        let print = Name::print(key);
        self.fields
            .iter()
            .position(|field| field.print == print && field.key() == key)
    }

    fn field(&self, key: &str) -> Option<&Field> {
        self.fields.get(self.position(key)?)
    }

    /// `{...record}`.
    pub fn of(record: &Arc<Value>) -> Props {
        Self::at_place(record, Place::Record, 0)
    }

    /// `{...record.symbolData.symbolOverrides[at]}`.
    pub fn of_override(record: &Arc<Value>, at: usize) -> Props {
        match u32::try_from(at) {
            Ok(at) => Self::at_place(record, Place::Override, at),
            Err(_) => Props::default(),
        }
    }

    /// `this[key] = record.derivedSymbolData[at][key]`.
    pub fn set_derived(&mut self, key: &str, record: &Arc<Value>, at: usize) {
        if let Ok(at) = u32::try_from(at) {
            self.put(Field::new(key, Arc::clone(record), Place::Derived, at));
        }
    }

    /// `{...value}` over a value of its own.
    pub fn from_value(value: Value) -> Props {
        let Value::Object(o) = value else {
            return Props::default();
        };
        let fields = o
            .into_iter()
            .map(|(key, value)| Field::new(&key, Arc::new(value), Place::Own, 0))
            .collect();
        Props {
            fields: Arc::new(fields),
        }
    }

    /// The value under a key, `undefined` included.
    pub fn get(&self, key: &str) -> Option<&Value> {
        self.field(key)?.value()
    }

    /// `this.key`, `None` when missing or `undefined`.
    pub fn at(&self, key: &str) -> Option<&Value> {
        self.get(key).filter(|value| !is_undef(value))
    }

    pub fn contains_key(&self, key: &str) -> bool {
        self.position(key).is_some()
    }

    pub fn is_empty(&self) -> bool {
        self.fields.is_empty()
    }

    fn put(&mut self, field: Field) {
        let at = self.position(field.key());
        let fields = Arc::make_mut(&mut self.fields);
        match at.and_then(|at| fields.get_mut(at)) {
            Some(slot) => slot.take_value(&field),
            None => fields.push(field),
        }
    }

    /// `this[key] = value`: an existing key keeps its place.
    pub fn set(&mut self, key: &str, value: Value) {
        self.put(Field::new(key, Arc::new(value), Place::Own, 0));
    }

    pub fn remove(&mut self, key: &str) {
        if let Some(at) = self.position(key) {
            Arc::make_mut(&mut self.fields).remove(at);
        }
    }

    /// `delete this[key]`, giving what it held.
    pub fn take(&mut self, key: &str) -> Option<Value> {
        let value = self.get(key).cloned();
        self.remove(key);
        value
    }

    pub fn retain(&mut self, keep: impl Fn(&str) -> bool) {
        if self.fields.iter().all(|field| keep(field.key())) {
            return;
        }
        match Arc::get_mut(&mut self.fields) {
            Some(fields) => fields.retain(|field| keep(field.key())),
            None => {
                let kept = self.fields.iter().filter(|field| keep(field.key()));
                self.fields = Arc::new(kept.cloned().collect());
            }
        }
    }

    /// `Object.assign(this, source)`.
    pub fn assign(&mut self, source: &Props) {
        if self.fields.is_empty() {
            *self = source.clone();
            return;
        }
        if source.fields.is_empty() {
            return;
        }
        if self.fields.len().min(source.fields.len()) > LONG {
            self.assign_many(source);
            return;
        }
        for field in source.fields.iter() {
            self.put(field.clone());
        }
    }

    fn assign_many(&mut self, source: &Props) {
        let fields = Arc::make_mut(&mut self.fields);
        let known: HashMap<String, usize> = fields
            .iter()
            .enumerate()
            .map(|(at, field)| (field.key().to_owned(), at))
            .collect();
        for field in source.fields.iter() {
            match known.get(field.key()).and_then(|at| fields.get_mut(*at)) {
                Some(slot) => slot.take_value(field),
                None => fields.push(field.clone()),
            }
        }
    }

    /// `Object.assign(this, source)` over a value of its own. What this holds already stays shared.
    pub fn assign_value(&mut self, source: Value) {
        if let Value::Object(o) = source {
            for (key, value) in o {
                if self.get(&key) != Some(&value) {
                    self.set(&key, value);
                }
            }
        }
    }

    /// A copy that owns everything, for what reads a whole record.
    pub fn to_value(&self) -> Value {
        self.pick(|_| true)
    }

    /// What `variableConsumptionEntries` reads of this.
    pub fn consumption(&self) -> Value {
        self.pick(|key| val::CONSUMPTION_MAPS.contains(&key))
    }

    /// A copy of the fields named.
    pub fn pick(&self, keep: impl Fn(&str) -> bool) -> Value {
        let mut o = Obj::new();
        for field in self.fields.iter() {
            if keep(field.key())
                && let Some(value) = field.value()
            {
                o.insert(field.key().to_owned(), value.clone());
            }
        }
        Value::Object(o)
    }
}

/// `gridPositionFromAnchors(child, parent)`.
pub fn grid_position(child: &Props, parent: &Props) -> Result<Option<Value>, String> {
    if parent.at("stackMode").and_then(Value::as_str) != Some("GRID") {
        return Ok(None);
    }
    fig_import::convert::grid_position_from_anchors(&child.to_value(), &parent.to_value())
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn a_spread_record_reads_as_the_record_does() {
        let record = Arc::new(json!({
            "type": "INSTANCE",
            "name": { "$undefined": true },
            "symbolData": { "symbolOverrides": [{ "opacity": 0.5 }, { "name": "Second" }] },
            "derivedSymbolData": [{ "size": { "x": 1, "y": 2 } }],
        }));
        let mut props = Props::of(&record);
        assert_eq!(props.to_value(), *record);
        assert_eq!(props.at("name"), None);
        assert!(props.contains_key("name"));
        assert_eq!(
            Props::of_override(&record, 1).to_value(),
            json!({ "name": "Second" })
        );
        assert!(Props::of_override(&record, 2).is_empty());

        props.set("type", json!("FRAME"));
        props.remove("symbolData");
        props.set_derived("size", &record, 0);
        assert_eq!(
            serde_json::to_string(&props.to_value()).expect("JSON"),
            json!({
                "type": "FRAME",
                "name": { "$undefined": true },
                "derivedSymbolData": [{ "size": { "x": 1, "y": 2 } }],
                "size": { "x": 1, "y": 2 },
            })
            .to_string()
        );
        assert_eq!(record["type"], "INSTANCE");
        assert_eq!(size_of::<Field>(), 32);
    }

    /// `{...a, ...b}` and what follows it, against a plain map.
    #[test]
    fn long_and_short_lists_are_put_together_as_objects_are() {
        let object = |from: usize, to: usize, by: i64| -> Value {
            let fields = (from..to).map(|at| (format!("field{at}"), json!(at as i64 * by)));
            Value::Object(fields.collect())
        };
        for (first, second) in [
            (object(0, 9, 1), object(5, 12, -1)),
            (object(0, 700, 1), object(300, 900, -1)),
            (object(0, 700, 1), object(3, 5, -1)),
            (object(0, 0, 1), object(3, 5, -1)),
        ] {
            let mut props = Props::from_value(first.clone());
            let before = props.clone();
            props.assign(&Props::of(&Arc::new(second.clone())));
            let mut plain = first.as_object().cloned().expect("an object");
            plain.extend(second.as_object().cloned().expect("an object"));
            assert!(props.to_value().as_object().expect("one").iter().eq(&plain));
            assert_eq!(before.to_value(), first);

            let kept = |key: &str| !key.ends_with('4');
            let shared = props.clone();
            props.retain(kept);
            assert!(!props.contains_key("field4"));
            assert_eq!(shared.to_value(), Value::Object(plain.clone()));
            plain.retain(|key, _| kept(key));
            assert_eq!(props.take("field6"), plain.shift_remove("field6"));
            assert!(props.to_value().as_object().expect("one").iter().eq(&plain));
        }
    }
}
