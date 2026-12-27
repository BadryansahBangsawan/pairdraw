//! Reads and writes of `.fig` records as JavaScript does them, over marker JSON where
//! `{"$undefined":true}` stands for `undefined`. Records are well-typed Kiwi data.

use serde_json::{Map, Value};

use fig_import::{js, rec};

pub type Obj = Map<String, Value>;

/// The fields `variableConsumptionEntries` reads.
pub const CONSUMPTION_MAPS: [&str; 2] = ["parameterConsumptionMap", "variableConsumptionMap"];

/// What `variableConsumptionEntries` reads of a record.
pub fn consumption(record: &Value) -> Value {
    let mut o = Obj::new();
    for key in CONSUMPTION_MAPS {
        if let Some(value) = record.as_object().and_then(|r| r.get(key)) {
            o.insert(key.to_owned(), value.clone());
        }
    }
    Value::Object(o)
}

pub fn undef() -> Value {
    js::undefined()
}

pub fn is_undef(v: &Value) -> bool {
    js::is_undefined(v)
}

pub fn num(x: f64) -> Value {
    js::number(x)
}

/// `v.key`, `None` when missing or `undefined`.
pub fn get<'a>(v: &'a Value, key: &str) -> Option<&'a Value> {
    rec::get(v, key)
}

/// `v?.key` over a possibly missing value.
pub fn opt<'a>(v: Option<&'a Value>, key: &str) -> Option<&'a Value> {
    let v = v.filter(|x| !x.is_null() && !is_undef(x))?;
    rec::get(v, key)
}

/// `v.key ?? undefined` read as a possibly nullish step: `None` for null too.
pub fn gn<'a>(v: &'a Value, key: &str) -> Option<&'a Value> {
    rec::gn(v, key)
}

pub fn truthy(v: Option<&Value>) -> bool {
    v.is_some_and(rec::truthy)
}

/// `'key' in v`: an own key, whatever its value.
pub fn has(v: &Value, key: &str) -> bool {
    v.as_object().is_some_and(|o| o.contains_key(key))
}

/// `typeof v === 'number'`.
pub fn as_num(v: Option<&Value>) -> Option<f64> {
    v.and_then(rec::num)
}

/// ECMAScript `StringToNumber`: JS whitespace, `Infinity`, `0x`/`0o`/`0b`, no `inf`/`nan`.
fn text_to_number(text: &str) -> f64 {
    let units: Vec<u16> = text.encode_utf16().collect();
    js_value::ops::string_to_number(&units)
}

/// JS `a + b` where `b` is a number: a string, or an array or object whose primitive is a
/// string, concatenates; every other value adds numerically.
pub fn add_number(value: Option<&Value>, b: f64) -> Value {
    match value {
        Some(Value::String(s)) => Value::String(format!("{s}{}", js::number_to_string(b))),
        Some(Value::Array(items)) => {
            Value::String(format!("{}{}", join_array(items), js::number_to_string(b)))
        }
        Some(v) if is_undef(v) => num(f64::NAN),
        Some(v) if v.is_object() => match js::as_number(v) {
            Some(n) => num(n + b),
            None => Value::String(format!("[object Object]{}", js::number_to_string(b))),
        },
        _ => num(to_number(value) + b),
    }
}

/// `Array.prototype.join(',')`, as `Number(array)` reads it through `ToPrimitive`.
fn join_array(items: &[Value]) -> String {
    let mut joined = String::new();
    for (i, item) in items.iter().enumerate() {
        if i > 0 {
            joined.push(',');
        }
        match item {
            Value::Null => {}
            Value::Bool(b) => joined.push_str(if *b { "true" } else { "false" }),
            Value::Number(n) => {
                joined.push_str(&js::number_to_string(n.as_f64().unwrap_or(f64::NAN)));
            }
            Value::String(s) => joined.push_str(s),
            Value::Array(inner) => joined.push_str(&join_array(inner)),
            x if is_undef(x) => {}
            Value::Object(_) => match js::as_number(item) {
                Some(n) => joined.push_str(&js::number_to_string(n)),
                None => joined.push_str("[object Object]"),
            },
        }
    }
    joined
}

/// JavaScript's `Number(v)` for the values a record holds.
pub fn to_number(v: Option<&Value>) -> f64 {
    match v {
        None => f64::NAN,
        Some(Value::Null) => 0.0,
        Some(Value::Bool(b)) => f64::from(u8::from(*b)),
        Some(Value::String(s)) => text_to_number(s),
        Some(Value::Array(items)) => text_to_number(&join_array(items)),
        Some(x) => rec::num(x).unwrap_or(f64::NAN),
    }
}

/// `String(v)` for a guid part.
fn part(v: Option<&Value>) -> String {
    match v {
        None => "undefined".to_owned(),
        Some(Value::Null) => "null".to_owned(),
        Some(Value::String(s)) => s.clone(),
        Some(x) => match rec::num(x) {
            Some(n) => js::number_to_string(n),
            None => "[object Object]".to_owned(),
        },
    }
}

/// `guidToString`.
pub fn guid_string(g: &Value) -> String {
    format!("{}:{}", part(get(g, "sessionID")), part(get(g, "localID")))
}

pub fn gpair(g: &Value) -> Option<(f64, f64)> {
    Some((as_num(get(g, "sessionID"))?, as_num(get(g, "localID"))?))
}

/// `sameGuid(left, right)`.
pub fn same_guid(left: Option<&Value>, right: &Value) -> bool {
    match (left.and_then(gpair), gpair(right)) {
        (Some(a), Some(b)) => a.0 == b.0 && a.1 == b.1,
        _ => false,
    }
}

/// `isUnsetGuid`.
pub fn is_unset(g: &Value) -> bool {
    gpair(g).is_some_and(|(s, l)| s == 4_294_967_295.0 && l == 4_294_967_295.0)
}

/// `readOverrideKey`.
pub fn read_override_key(v: Option<&Value>) -> Option<Value> {
    let v = v?;
    if !v.is_object() {
        return None;
    }
    let (s, l) = gpair(v)?;
    if s == 4_294_967_295.0 && l == 4_294_967_295.0 {
        return None;
    }
    let mut o = Obj::new();
    o.insert("sessionID".into(), num(s));
    o.insert("localID".into(), num(l));
    Some(Value::Object(o))
}

pub fn str_of(v: Option<&Value>) -> Option<&str> {
    v.and_then(Value::as_str)
}

/// `Array.isArray(v) ? v : []` on a possibly missing value.
pub fn list(v: Option<&Value>) -> &[Value] {
    rec::list(v)
}

/// An object's entries with a key set: `obj[key] = value` keeps an existing key's place.
pub fn set(o: &mut Obj, key: &str, value: Value) {
    o.insert(key.to_owned(), value);
}

pub fn remove(o: &mut Obj, key: &str) {
    o.shift_remove(key);
}

/// `{...a}` over a value: own keys of an object, nothing for anything else.
pub fn spread(v: Option<&Value>) -> Obj {
    match v {
        Some(x) if is_undef(x) => Obj::new(),
        Some(Value::Object(o)) => o.clone(),
        _ => Obj::new(),
    }
}

/// `Object.assign(target, source)`.
pub fn assign(target: &mut Obj, source: &Obj) {
    for (k, v) in source {
        target.insert(k.clone(), v.clone());
    }
}

/// es-toolkit `isEqual`.
pub fn is_equal(a: Option<&Value>, b: Option<&Value>) -> bool {
    match (a.filter(|v| !is_undef(v)), b.filter(|v| !is_undef(v))) {
        (None, None) => true,
        (Some(a), Some(b)) => deep_equal(a, b),
        _ => false,
    }
}

fn deep_equal(a: &Value, b: &Value) -> bool {
    if is_undef(a) || is_undef(b) {
        return is_undef(a) && is_undef(b);
    }
    if let (Some(x), Some(y)) = (rec::num(a), rec::num(b)) {
        return x == y || (x.is_nan() && y.is_nan());
    }
    match (a, b) {
        (Value::Null, Value::Null) => true,
        (Value::Bool(x), Value::Bool(y)) => x == y,
        (Value::String(x), Value::String(y)) => x == y,
        (Value::Array(x), Value::Array(y)) => {
            x.len() == y.len() && x.iter().zip(y).all(|(p, q)| deep_equal(p, q))
        }
        (Value::Object(x), Value::Object(y)) => {
            x.len() == y.len()
                && x.iter()
                    .all(|(k, v)| y.get(k).is_some_and(|w| deep_equal(v, w)))
        }
        _ => false,
    }
}
