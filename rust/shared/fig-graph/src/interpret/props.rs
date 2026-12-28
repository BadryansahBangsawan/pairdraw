//! The properties of an occurrence and of a claim: a record's own fields, shared.
//!
//! TypeScript spreads a record (`{...source}`), which copies the names and shares the values. A
//! `serde_json::Value` cannot be shared by its parts, so a field here says where its value stands
//! in a shared record until something sets it.

use std::sync::Arc;

use indexmap::IndexMap;
use serde_json::Value;

use super::val::{self, Obj, get, is_undef, list, opt};

/// Where in a record a value stands.
#[derive(Clone, Copy, Debug)]
enum Place {
    /// `record[key]`.
    Record,
    /// `record.symbolData.symbolOverrides[at][key]`.
    Override(usize),
    /// `record.derivedSymbolData[at][key]`.
    Derived(usize),
}

#[derive(Clone, Debug)]
enum Field {
    Own(Arc<Value>),
    Of(Arc<Value>, Place),
}

impl Field {
    fn value(&self, key: &str) -> Option<&Value> {
        match self {
            Field::Own(value) => Some(value),
            Field::Of(record, place) => holder(record, *place)?.as_object()?.get(key),
        }
    }
}

fn holder(record: &Value, place: Place) -> Option<&Value> {
    match place {
        Place::Record => Some(record),
        Place::Override(at) => overrides(record).get(at),
        Place::Derived(at) => derived(record).get(at),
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

type Fields = IndexMap<Arc<str>, Field>;

/// A copy shares its fields with what it was copied from until one of the two is written.
#[derive(Clone, Debug, Default)]
pub struct Props {
    fields: Arc<Fields>,
}

impl Props {
    fn at_place(record: &Arc<Value>, place: Place) -> Props {
        let fields = match holder(record, place) {
            Some(v) if is_undef(v) => IndexMap::new(),
            Some(Value::Object(o)) => o
                .keys()
                .map(|key| {
                    (
                        Arc::from(key.as_str()),
                        Field::Of(Arc::clone(record), place),
                    )
                })
                .collect(),
            _ => IndexMap::new(),
        };
        Props {
            fields: Arc::new(fields),
        }
    }

    /// `{...record}`.
    pub fn of(record: &Arc<Value>) -> Props {
        Self::at_place(record, Place::Record)
    }

    /// `{...record.symbolData.symbolOverrides[at]}`.
    pub fn of_override(record: &Arc<Value>, at: usize) -> Props {
        Self::at_place(record, Place::Override(at))
    }

    /// `this[key] = record.derivedSymbolData[at][key]`.
    pub fn set_derived(&mut self, key: &str, record: &Arc<Value>, at: usize) {
        self.put(key, Field::Of(Arc::clone(record), Place::Derived(at)));
    }

    /// `{...value}` over a value of its own.
    pub fn from_value(value: Value) -> Props {
        let Value::Object(o) = value else {
            return Props::default();
        };
        let fields = o
            .into_iter()
            .map(|(key, value)| (Arc::from(key), Field::Own(Arc::new(value))))
            .collect();
        Props {
            fields: Arc::new(fields),
        }
    }

    /// The value under a key, `undefined` included.
    pub fn get(&self, key: &str) -> Option<&Value> {
        self.fields.get(key)?.value(key)
    }

    /// `this.key`, `None` when missing or `undefined`.
    pub fn at(&self, key: &str) -> Option<&Value> {
        self.get(key).filter(|value| !is_undef(value))
    }

    pub fn contains_key(&self, key: &str) -> bool {
        self.fields.contains_key(key)
    }

    pub fn is_empty(&self) -> bool {
        self.fields.is_empty()
    }

    fn put(&mut self, key: &str, field: Field) {
        let fields = Arc::make_mut(&mut self.fields);
        match fields.get_mut(key) {
            Some(slot) => *slot = field,
            None => {
                fields.insert(Arc::from(key), field);
            }
        }
    }

    /// `this[key] = value`: an existing key keeps its place.
    pub fn set(&mut self, key: &str, value: Value) {
        self.put(key, Field::Own(Arc::new(value)));
    }

    pub fn remove(&mut self, key: &str) {
        if self.contains_key(key) {
            Arc::make_mut(&mut self.fields).shift_remove(key);
        }
    }

    /// `delete this[key]`, giving what it held.
    pub fn take(&mut self, key: &str) -> Option<Value> {
        let value = self.fields.get(key)?.value(key).cloned();
        self.remove(key);
        value
    }

    pub fn retain(&mut self, keep: impl Fn(&str) -> bool) {
        if !self.fields.keys().all(|key| keep(key)) {
            Arc::make_mut(&mut self.fields).retain(|key, _| keep(key));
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
        let fields = Arc::make_mut(&mut self.fields);
        for (key, field) in source.fields.iter() {
            fields.insert(Arc::clone(key), field.clone());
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
        for (key, field) in self.fields.iter() {
            if keep(key)
                && let Some(value) = field.value(key)
            {
                o.insert(key.to_string(), value.clone());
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
    }
}
