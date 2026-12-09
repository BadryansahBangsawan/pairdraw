//! The Rust port of `packages/dom-css/src/behaviours/`: `booleanOf`, `controlRoles` and
//! `groupOf`.
//!
//! The arguments arrive as structured JSON with `index.cjs` markers for values JSON cannot hold
//! (`undefined`, `Map`, `Set`, `Uint8Array`, ...). `view` decodes them into the JavaScript value
//! each stands for, so property reads, `Object.entries`, `.entries()` and `.values()` behave as
//! they do on the original's values, malformed ones included. `Map` keys follow SameValueZero:
//! objects are distinct references, NaN equals NaN, and -0 is stored as 0.

#![forbid(unsafe_code)]

use serde_json::{Map, Value, json};

use crate::js;

/// The JavaScript value a structured argument stands for.
enum V<'a> {
    Undef,
    Null,
    Bool(bool),
    Num(f64),
    BigInt(&'a str),
    Str(Vec<u16>),
    Arr(&'a [Value]),
    Obj(&'a Map<String, Value>),
    /// A `Map`'s `[key, value]` pairs.
    JsMap(&'a [Value]),
    Set(&'a [Value]),
    Bytes(&'a [Value]),
    /// A `Date` or `ArrayBuffer`: no own properties and no iteration these functions use.
    Opaque,
}

fn list(v: &Value) -> &[Value] {
    v.as_array().map_or(&[], Vec::as_slice)
}

fn view(v: &Value) -> V<'_> {
    match v {
        Value::Null => V::Null,
        Value::Bool(b) => V::Bool(*b),
        Value::Number(n) => V::Num(n.as_f64().unwrap_or(f64::NAN)),
        Value::String(s) => V::Str(s.encode_utf16().collect()),
        Value::Array(items) => V::Arr(items),
        Value::Object(o) => {
            let Some((key, inner)) = o.iter().next().filter(|_| o.len() == 1) else {
                return V::Obj(o);
            };
            match key.as_str() {
                "$undefined" => V::Undef,
                // `index.cjs` revives these with `Number(text)`: "NaN", "Infinity", "-0", ...
                "$num" => V::Num(
                    inner
                        .as_str()
                        .and_then(|t| t.parse().ok())
                        .unwrap_or(f64::NAN),
                ),
                "$utf16" => V::Str(js::string_units(v).unwrap_or_default()),
                "$bigint" => V::BigInt(inner.as_str().unwrap_or_default()),
                "$map" => V::JsMap(list(inner)),
                "$set" => V::Set(list(inner)),
                "$bytes" => V::Bytes(list(inner)),
                "$date" | "$buffer" => V::Opaque,
                "$object" => inner.as_object().map_or(V::Opaque, V::Obj),
                _ => V::Obj(o),
            }
        }
    }
}

fn type_error(message: &str) -> String {
    format!("TypeError: {message}")
}

/// `v[key]` for the property names these functions read, none of which a prototype supplies:
/// `None` is `undefined`.
fn get<'a>(v: &'a Value, key: &str) -> Result<Option<&'a Value>, String> {
    match view(v) {
        V::Undef => Err(type_error(&format!(
            "Cannot read properties of undefined (reading '{key}')"
        ))),
        V::Null => Err(type_error(&format!(
            "Cannot read properties of null (reading '{key}')"
        ))),
        V::Obj(o) => Ok(o.get(key).filter(|x| !js::is_undefined(x))),
        _ => Ok(None),
    }
}

/// The canonical array index a property key names (`"12"`, not `"012"`).
fn array_index(key: &str) -> Option<usize> {
    let canonical = !key.is_empty()
        && key.bytes().all(|b| b.is_ascii_digit())
        && (key.len() == 1 || !key.starts_with('0'));
    canonical
        .then(|| key.parse::<u64>().ok())
        .flatten()
        .filter(|&i| i < u64::from(u32::MAX))
        .and_then(|i| usize::try_from(i).ok())
}

fn index_key(i: usize) -> Value {
    Value::String(i.to_string())
}

/// `Object.entries(v)`: own enumerable string-keyed properties, array indexes first.
fn object_entries(v: Option<&Value>) -> Result<Vec<(Value, Value)>, String> {
    let Some(v) = v else {
        return Err(type_error("Cannot convert undefined or null to object"));
    };
    Ok(match view(v) {
        V::Undef | V::Null => return Err(type_error("Cannot convert undefined or null to object")),
        V::Obj(o) => {
            let mut keys: Vec<(&String, &Value)> = o.iter().collect();
            keys.sort_by_key(|(k, _)| array_index(k).map_or((1, 0), |i| (0, i)));
            keys.into_iter()
                .map(|(k, x)| (Value::String(k.clone()), x.clone()))
                .collect()
        }
        V::Str(units) => units
            .iter()
            .enumerate()
            .map(|(i, u)| (index_key(i), js::utf16_string(&[*u])))
            .collect(),
        V::Arr(items) | V::Bytes(items) => items
            .iter()
            .enumerate()
            .map(|(i, x)| (index_key(i), x.clone()))
            .collect(),
        _ => Vec::new(),
    })
}

/// What `v.entries()` yields, or the `TypeError` of calling a method that is not there.
fn method_entries(v: Option<&Value>, name: &str) -> Result<Vec<(Value, Value)>, String> {
    let missing = || type_error(&format!("{name}.entries is not a function"));
    let Some(v) = v else {
        return Err(missing());
    };
    Ok(match view(v) {
        V::Arr(items) | V::Bytes(items) => items
            .iter()
            .enumerate()
            .map(|(i, x)| (Value::from(i), x.clone()))
            .collect(),
        V::JsMap(pairs) => pairs
            .iter()
            .map(|pair| {
                let pair = list(pair);
                let at = |i: usize| pair.get(i).cloned().unwrap_or_else(js::undefined);
                (at(0), at(1))
            })
            .collect(),
        V::Set(items) => items.iter().map(|x| (x.clone(), x.clone())).collect(),
        _ => return Err(missing()),
    })
}

/// Identity of a `Map` key under SameValueZero.
#[derive(PartialEq)]
enum Key {
    Undef,
    Null,
    Bool(bool),
    /// NaN is held as one canonical NaN pattern below, so `==` on the bits is SameValueZero.
    Num(u64),
    BigInt(String),
    Str(Vec<u16>),
    /// Objects are keys by reference: every object read from the arguments is its own.
    Ref(usize),
}

/// `Map` with JavaScript key identity and insertion order.
struct JsMap {
    entries: Vec<(Key, Value, Value)>,
    refs: usize,
}

impl JsMap {
    fn new() -> Self {
        Self {
            entries: Vec::new(),
            refs: 0,
        }
    }

    /// The key's identity and the key as the `Map` stores it (-0 becomes 0).
    fn key(&mut self, v: Option<&Value>) -> (Key, Value) {
        let Some(v) = v else {
            return (Key::Undef, js::undefined());
        };
        let key = match view(v) {
            V::Undef => Key::Undef,
            V::Null => Key::Null,
            V::Bool(b) => Key::Bool(b),
            V::Num(n) => {
                let n = if n == 0.0 { 0.0 } else { n };
                let bits = if n.is_nan() {
                    f64::NAN.to_bits()
                } else {
                    n.to_bits()
                };
                return (Key::Num(bits), js::number(n));
            }
            V::BigInt(digits) => Key::BigInt(digits.to_owned()),
            V::Str(units) => Key::Str(units),
            _ => {
                self.refs += 1;
                Key::Ref(self.refs)
            }
        };
        (key, v.clone())
    }

    fn find(&self, key: &Key) -> Option<usize> {
        self.entries.iter().position(|(k, _, _)| k == key)
    }

    fn has(&mut self, v: Option<&Value>) -> bool {
        let (key, _) = self.key(v);
        self.find(&key).is_some()
    }

    fn set(&mut self, v: Option<&Value>, value: Value) {
        let (key, raw) = self.key(v);
        match self.find(&key) {
            Some(at) => self.entries[at].2 = value,
            None => self.entries.push((key, raw, value)),
        }
    }

    fn into_value(self) -> Value {
        let pairs = self.entries.into_iter().map(|(_, k, v)| json!([k, v]));
        json!({ "$map": pairs.collect::<Vec<_>>() })
    }
}

/// Port of `booleanOf` (`packages/dom-css/src/behaviours/controls.ts:240`).
pub fn boolean_of(control: Value, value_id: String) -> Result<Value, String> {
    let booleans = get(&control, "booleans")?
        .ok_or_else(|| type_error("Cannot convert undefined or null to object"))?;
    let index = array_index(&value_id);
    let found = match view(booleans) {
        V::Undef | V::Null => return Err(type_error("Cannot convert undefined or null to object")),
        V::Obj(o) => o.get(&value_id).cloned(),
        V::Arr(items) if value_id == "length" => Some(Value::from(items.len())),
        V::Arr(items) | V::Bytes(items) => index.and_then(|i| items.get(i)).cloned(),
        V::Str(units) if value_id == "length" => Some(Value::from(units.len())),
        V::Str(units) => index
            .and_then(|i| units.get(i))
            .map(|u| js::utf16_string(&[*u])),
        _ => None,
    };
    Ok(found.unwrap_or_else(js::undefined))
}

/// Port of `controlRoles` (`packages/dom-css/src/behaviours/roles.ts:17`).
pub fn control_roles(controls: Value) -> Result<Value, String> {
    let controls: Vec<Value> = match view(&controls) {
        V::Undef => {
            return Err(type_error(
                "Cannot read properties of undefined (reading 'values')",
            ));
        }
        V::Null => {
            return Err(type_error(
                "Cannot read properties of null (reading 'values')",
            ));
        }
        V::Arr(items) | V::Bytes(items) | V::Set(items) => items.to_vec(),
        V::JsMap(pairs) => pairs
            .iter()
            .map(|pair| list(pair).get(1).cloned().unwrap_or_else(js::undefined))
            .collect(),
        _ => return Err(type_error("controls.values is not a function")),
    };
    let mut roles = JsMap::new();
    for control in &controls {
        let path = get(control, "path")?;
        if !roles.has(path) {
            roles.set(path, json!({ "type": "root", "control": control }));
        }
        for (part, path) in object_entries(get(control, "parts")?)? {
            if !roles.has(Some(&path)) {
                let role = json!({ "type": "part", "control": control, "part": part });
                roles.set(Some(&path), role);
            }
        }
        for (value_id, text) in object_entries(get(control, "texts")?)? {
            let role = json!({ "type": "text", "control": control, "valueId": value_id });
            roles.set(get(&text, "path")?, role);
        }
        for (field, kind) in [("triggers", "trigger"), ("panels", "panel")] {
            let name = format!("control.{field}");
            for (index, path) in method_entries(get(control, field)?, &name)? {
                let role = json!({ "type": kind, "control": control, "index": index });
                roles.set(Some(&path), role);
            }
        }
        for (index, item) in method_entries(get(control, "items")?, "control.items")? {
            let role = json!({ "type": "item", "group": control, "control": item, "index": index });
            roles.set(get(&item, "path")?, role);
        }
    }
    Ok(roles.into_value())
}

/// Port of `groupOf` (`packages/dom-css/src/behaviours/roles.ts:38`).
pub fn group_of(roles: Value, control: Value) -> Result<Value, String> {
    let pairs = match view(&roles) {
        V::Undef => {
            return Err(type_error(
                "Cannot read properties of undefined (reading 'get')",
            ));
        }
        V::Null => return Err(type_error("Cannot read properties of null (reading 'get')")),
        V::JsMap(pairs) => Some(pairs),
        _ => None,
    };
    let path = get(&control, "path")?;
    let pairs = pairs.ok_or_else(|| type_error("roles.get is not a function"))?;
    let mut lookup = JsMap::new();
    let (wanted, _) = lookup.key(path);
    let role = pairs.iter().find_map(|pair| {
        let pair = list(pair);
        let (key, _) = lookup.key(pair.first());
        (key == wanted).then(|| pair.get(1))
    });
    let group = match role {
        Some(Some(role)) => match view(role) {
            V::Obj(role) if role.get("type").and_then(Value::as_str) == Some("item") => {
                role.get("group").cloned()
            }
            _ => None,
        },
        _ => None,
    };
    // `undefined` crosses as its marker on both bridges; `None` would arrive as `null` over JSON.
    Ok(group.unwrap_or_else(js::undefined))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn control(path: &str) -> Value {
        json!({ "path": path, "booleans": { "value": { "designed": true } }, "parts": { "b": "P", "1": "Q" },
            "texts": {}, "triggers": [], "panels": ["X", path], "items": [] })
    }

    #[test]
    fn roles_keep_first_position_and_last_value() {
        let roles = control_roles(json!({ "$map": [["a", control("A")]] })).unwrap_or_default();
        let keys: Vec<&Value> = roles["$map"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|p| &p[0])
            .collect();
        assert_eq!(keys, [&json!("A"), &json!("Q"), &json!("P"), &json!("X")]);
        assert_eq!(roles["$map"][0][1]["type"], json!("panel"));
        assert_eq!(roles["$map"][0][1]["index"], json!(1));
    }

    #[test]
    fn map_keys_are_same_value_zero() {
        let mut map = JsMap::new();
        map.set(Some(&json!({ "$num": "-0" })), json!(1));
        map.set(Some(&json!(0)), json!(2));
        map.set(Some(&json!({ "$num": "NaN" })), json!(3));
        map.set(Some(&json!({ "$num": "NaN" })), json!(4));
        map.set(Some(&json!({})), json!(5));
        map.set(Some(&json!({})), json!(6));
        assert_eq!(
            map.into_value(),
            json!({ "$map": [[0, 2], [{ "$num": "NaN" }, 4], [{}, 5], [{}, 6]] })
        );
    }

    #[test]
    fn boolean_of_reads_own_properties_only() {
        assert_eq!(
            boolean_of(control("A"), "value".into()),
            Ok(json!({ "designed": true }))
        );
        assert_eq!(
            boolean_of(control("A"), "toString".into()),
            Ok(js::undefined())
        );
        assert_eq!(
            boolean_of(json!({ "booleans": "ab" }), "length".into()),
            Ok(json!(2))
        );
        assert!(boolean_of(json!(true), "x".into()).is_err());
    }

    #[test]
    fn group_of_finds_item_roles() {
        let roles =
            json!({ "$map": [["A", { "type": "item", "group": "G" }], ["B", { "type": "root" }]] });
        assert_eq!(
            group_of(roles.clone(), json!({ "path": "A" })),
            Ok(json!("G"))
        );
        assert_eq!(
            group_of(roles.clone(), json!({ "path": "B" })),
            Ok(js::undefined())
        );
        assert!(group_of(json!({}), json!({ "path": "A" })).is_err());
    }
}
