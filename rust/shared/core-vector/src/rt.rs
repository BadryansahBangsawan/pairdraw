//! The JavaScript semantics the vector helpers rely on, over [`js_value::JsValue`]: property
//! reads and writes, `for...of`, spreads, `+` and the numeric operators, `Set` and `Map` with
//! SameValueZero keys, so malformed networks fail or compute as the original does.

pub use js_value::{JsObject, JsValue as V};
use js_value::{ops, units};
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::ops::Deref;

pub type R<T> = Result<T, String>;

/// A value from the bindings' marker JSON.
pub fn from_wire(value: &serde_json::Value) -> R<V> {
    js_value::from_marker_json(&value.to_string())
}

/// A value as the bindings' marker JSON.
pub fn to_wire(value: &V) -> R<serde_json::Value> {
    serde_json::from_str(&js_value::to_marker_json(value)).map_err(|e| e.to_string())
}

pub fn num(n: f64) -> V {
    V::Number(n)
}

pub fn s(text: &str) -> V {
    V::string(text)
}

/// `Number(value)` as arithmetic converts it.
pub fn n(value: &V) -> R<f64> {
    ops::to_number(value)
}

pub fn truthy(value: &V) -> bool {
    ops::truthy(value)
}

pub fn nullish(value: &V) -> bool {
    ops::nullish(value)
}

pub fn eq(a: &V, b: &V) -> bool {
    ops::strict_equals(a, b)
}

pub fn same(a: &V, b: &V) -> bool {
    ops::same_value_zero(a, b)
}

/// The property key a value stands for.
pub fn key_of(key: &V) -> R<String> {
    Ok(String::from_utf16_lossy(&ops::to_js_string(key)?))
}

/// `value.key`.
pub fn get(value: &V, key: &str) -> R<V> {
    ops::get(value, key)
}

/// A property read that borrows from the input when it can.
pub enum Ref<'a> {
    Borrowed(&'a V),
    Owned(V),
}

impl Ref<'_> {
    pub fn as_v(&self) -> &V {
        match self {
            Ref::Borrowed(value) => value,
            Ref::Owned(value) => value,
        }
    }

    pub fn cloned(&self) -> V {
        self.as_v().clone()
    }
}

impl Deref for Ref<'_> {
    type Target = V;

    fn deref(&self) -> &V {
        self.as_v()
    }
}

/// `value[key]`, borrowing an object property or an array element instead of cloning it.
pub fn get_ref<'a>(value: &'a V, key: &str) -> R<Ref<'a>> {
    match value {
        V::Object(object) => Ok(match object.get(key) {
            Some(found) => Ref::Borrowed(found),
            None => Ref::Owned(V::Undefined),
        }),
        V::Array(items) => {
            if key == "length" {
                return Ok(Ref::Owned(num(items.len() as f64)));
            }
            Ok(
                match js_json::array_index(&units(key))
                    .and_then(|i| usize::try_from(i).ok())
                    .and_then(|i| items.get(i))
                {
                    Some(found) => Ref::Borrowed(found),
                    None => Ref::Owned(V::Undefined),
                },
            )
        }
        V::Undefined | V::Null => Err(ops::check_readable(value, key).err().unwrap_or_default()),
        _ => Ok(Ref::Owned(get(value, key)?)),
    }
}

/// `value[key]` for a value key, borrowing when possible.
pub fn at_ref<'a>(value: &'a V, key: &V) -> R<Ref<'a>> {
    get_ref(value, &key_of(key)?)
}

/// `value[key]`.
pub fn at(value: &V, key: &V) -> R<V> {
    get(value, &key_of(key)?)
}

/// `value[i]` for a Rust index.
pub fn ati(value: &V, i: usize) -> R<V> {
    get(value, &i.to_string())
}

/// `value.length` as a number.
pub fn len(value: &V) -> R<f64> {
    n(&get(value, "length")?)
}

/// An object literal.
pub fn obj(fields: Vec<(&str, V)>) -> V {
    V::Object(fields.into_iter().collect())
}

/// `{ ...value }`.
pub fn spread(value: &V) -> JsObject {
    match value {
        V::Object(o) => o.clone(),
        V::Array(items) => items
            .iter()
            .enumerate()
            .map(|(i, v)| (i.to_string(), v.clone()))
            .fold(JsObject::new(), |mut o, (k, v)| {
                o.insert(&k, v);
                o
            }),
        V::String(u) => {
            let mut o = JsObject::new();
            for (i, c) in u.iter().enumerate() {
                o.insert(&i.to_string(), V::String(vec![*c]));
            }
            o
        }
        V::Bytes(b) | V::Buffer(b) => {
            let mut o = JsObject::new();
            for (i, c) in b.iter().enumerate() {
                o.insert(&i.to_string(), num(f64::from(*c)));
            }
            o
        }
        _ => JsObject::new(),
    }
}

/// `{ ...value, key: v, ... }`.
pub fn spread_with(value: &V, fields: Vec<(&str, V)>) -> V {
    let mut o = spread(value);
    for (k, v) in fields {
        o.insert(k, v);
    }
    V::Object(o)
}

fn not_iterable(_value: &V, label: &str) -> String {
    format!("TypeError: {label} is not iterable")
}

fn number(x: f64) -> String {
    js_json::number_to_string(x)
}

/// The values `for (const item of value)` and `[...value]` visit.
pub fn iterate(value: &V, label: &str) -> R<Vec<V>> {
    Ok(match value {
        V::Array(items) => items.clone(),
        V::String(u) => String::from_utf16_lossy(u)
            .chars()
            .map(|c| s(&c.to_string()))
            .collect(),
        V::Set(items) => items.clone(),
        V::Map(entries) => entries
            .iter()
            .map(|(k, v)| V::Array(vec![k.clone(), v.clone()]))
            .collect(),
        V::Bytes(b) | V::Buffer(b) => b.iter().map(|c| num(f64::from(*c))).collect(),
        _ => return Err(not_iterable(value, label)),
    })
}

/// The items an array method such as `map` runs over, or the error calling it throws.
pub fn array(value: &V, method: &str, label: &str) -> R<Vec<V>> {
    match value {
        V::Array(items) => Ok(items.clone()),
        V::Undefined | V::Null => Err(ops::check_readable(value, method)
            .err()
            .unwrap_or_else(|| format!("TypeError: {label}.{method} is not a function"))),
        _ => Err(format!("TypeError: {label}.{method} is not a function")),
    }
}

/// `value.at(i)`.
pub fn at_method(value: &V, i: &V, label: &str) -> R<V> {
    let items = match value {
        V::Array(items) => items,
        V::String(_) => {
            let len = len(value)?;
            let k = relative(n(i)?, len);
            return if k < 0.0 || k >= len {
                Ok(V::Undefined)
            } else {
                get(value, &number(k))
            };
        }
        _ => return array(value, "at", label).map(|_| V::Undefined),
    };
    let k = relative(n(i)?, items.len() as f64);
    Ok(if k < 0.0 || k >= items.len() as f64 {
        V::Undefined
    } else {
        items[k as usize].clone()
    })
}

/// `value.at(i)`, borrowing an array element instead of cloning it.
pub fn at_method_ref<'a>(value: &'a V, i: &V, label: &str) -> R<Ref<'a>> {
    match value {
        V::Array(items) => {
            let k = relative(n(i)?, items.len() as f64);
            Ok(if k < 0.0 || k >= items.len() as f64 {
                Ref::Owned(V::Undefined)
            } else {
                Ref::Borrowed(&items[k as usize])
            })
        }
        V::String(_) => at_method(value, i, label).map(Ref::Owned),
        _ => array(value, "at", label).map(|_| Ref::Owned(V::Undefined)),
    }
}

/// An array's items borrowed when the value is an array, else the snapshot `array()` reads.
pub enum ArrItems<'a> {
    Borrowed(&'a [V]),
    Owned(Vec<V>),
}

impl<'a> ArrItems<'a> {
    pub fn as_slice(&self) -> &[V] {
        match self {
            ArrItems::Borrowed(items) => items,
            ArrItems::Owned(items) => items,
        }
    }

    pub fn iter(&self) -> std::slice::Iter<'_, V> {
        self.as_slice().iter()
    }
}

/// `value.<method>` items: borrowed for a JS array, else the error or snapshot `array()` gives.
pub fn array_items<'a>(value: &'a V, method: &str, label: &str) -> R<ArrItems<'a>> {
    match value {
        V::Array(items) => Ok(ArrItems::Borrowed(items)),
        _ => array(value, method, label).map(ArrItems::Owned),
    }
}

/// The values a `for...of` or spread visits, borrowed when the value is an array.
pub enum Items<'a> {
    Borrowed(&'a [V]),
    Owned(Vec<V>),
}

impl<'a> Items<'a> {
    pub fn as_slice(&self) -> &[V] {
        match self {
            Items::Borrowed(items) => items,
            Items::Owned(items) => items,
        }
    }

    pub fn iter(&self) -> std::slice::Iter<'_, V> {
        self.as_slice().iter()
    }
}

/// The values `iterate` visits, borrowed when the value is an array.
pub fn items_ref<'a>(value: &'a V, label: &str) -> R<Items<'a>> {
    match value {
        V::Array(items) => Ok(Items::Borrowed(items)),
        _ => iterate(value, label).map(Items::Owned),
    }
}

fn relative(i: f64, len: f64) -> f64 {
    let i = if i.is_nan() { 0.0 } else { i.trunc() };
    if i < 0.0 { len + i } else { i }
}

/// `target[key] = value` on an array or plain object; other targets keep nothing visible.
pub fn set(target: &mut V, key: &V, value: V) -> R<()> {
    let k = key_of(key)?;
    set_key(target, &k, value)
}

pub fn set_key(target: &mut V, k: &str, value: V) -> R<()> {
    match target {
        V::Undefined | V::Null => {
            let what = if matches!(target, V::Null) {
                "null"
            } else {
                "undefined"
            };
            Err(format!(
                "TypeError: Cannot set properties of {what} (setting '{k}')"
            ))
        }
        V::Object(o) => {
            o.insert(k, value);
            Ok(())
        }
        V::Array(items) => {
            if let Some(i) = js_json::array_index(&units(k)).and_then(|i| usize::try_from(i).ok()) {
                if i < items.len() {
                    items[i] = value;
                } else {
                    items.resize(i, V::Null);
                    items.push(value);
                }
            } else if k == "length" {
                let l = n(&value)?;
                if l >= 0.0 && l.fract() == 0.0 && (l as usize) <= items.len() {
                    items.truncate(l as usize);
                }
            }
            Ok(())
        }
        _ => Ok(()),
    }
}

/// `target.key` borrowed for in-place writes (arrays and objects only).
pub fn slot<'a>(target: &'a mut V, k: &str) -> Option<&'a mut V> {
    match target {
        V::Object(o) => o.get_mut(k),
        V::Array(items) => js_json::array_index(&units(k))
            .and_then(|i| usize::try_from(i).ok())
            .and_then(|i| items.get_mut(i)),
        _ => None,
    }
}

/// `a + b`.
pub fn add(a: &V, b: &V) -> R<V> {
    let prim = |v: &V| -> R<V> {
        Ok(match v {
            V::Object(_)
            | V::Array(_)
            | V::Map(_)
            | V::Set(_)
            | V::Bytes(_)
            | V::Buffer(_)
            | V::Date(_) => V::String(ops::to_js_string(v)?),
            other => other.clone(),
        })
    };
    let (a, b) = (prim(a)?, prim(b)?);
    if matches!(a, V::String(_)) || matches!(b, V::String(_)) {
        let mut out = ops::to_js_string(&a)?;
        out.extend(ops::to_js_string(&b)?);
        return Ok(V::String(out));
    }
    if matches!(a, V::BigInt(_)) || matches!(b, V::BigInt(_)) {
        return Err(
            "TypeError: Cannot mix BigInt and other types, use explicit conversions".into(),
        );
    }
    Ok(num(n(&a)? + n(&b)?))
}

/// A numeric operand of `-`, `*`, `/`, `%` or a comparison with a number.
pub fn arith(v: &V) -> R<f64> {
    if matches!(v, V::BigInt(_)) {
        return Err(
            "TypeError: Cannot mix BigInt and other types, use explicit conversions".into(),
        );
    }
    n(v)
}

/// `a < b`.
pub fn lt(a: &V, b: &V) -> R<bool> {
    if let (V::String(x), V::String(y)) = (a, b) {
        return Ok(x < y);
    }
    let prim = |v: &V| -> R<V> {
        Ok(match v {
            V::Object(_) | V::Array(_) | V::Map(_) | V::Set(_) | V::Bytes(_) | V::Buffer(_) => {
                V::String(ops::to_js_string(v)?)
            }
            other => other.clone(),
        })
    };
    let (pa, pb) = (prim(a)?, prim(b)?);
    if let (V::String(x), V::String(y)) = (&pa, &pb) {
        return Ok(x < y);
    }
    Ok(n(&pa)? < n(&pb)?)
}

/// The hash bucket of a scalar SameValueZero key; objects and other kinds hash by scan.
fn scalar_hash(value: &V) -> Option<u64> {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    match value {
        V::Number(n) => {
            let bits = if n.is_nan() {
                f64::NAN.to_bits()
            } else if *n == 0.0 {
                0.0f64.to_bits()
            } else {
                n.to_bits()
            };
            0u8.hash(&mut hasher);
            bits.hash(&mut hasher);
        }
        V::String(units) => {
            1u8.hash(&mut hasher);
            units.hash(&mut hasher);
        }
        V::Bool(b) => {
            2u8.hash(&mut hasher);
            b.hash(&mut hasher);
        }
        V::BigInt(digits) => {
            3u8.hash(&mut hasher);
            digits.hash(&mut hasher);
        }
        V::Null => 4u8.hash(&mut hasher),
        V::Undefined => 5u8.hash(&mut hasher),
        _ => return None,
    }
    Some(hasher.finish())
}

/// A `Set` or `Map` keyed by SameValueZero, in insertion order.
#[derive(Clone, Default)]
pub struct Table<T> {
    pub entries: Vec<(V, T)>,
    buckets: HashMap<u64, Vec<usize>>,
}

impl<T: Clone> Table<T> {
    pub fn new() -> Self {
        Table {
            entries: Vec::new(),
            buckets: HashMap::new(),
        }
    }
    fn pos(&self, k: &V) -> Option<usize> {
        let hash = scalar_hash(k)?;
        self.buckets.get(&hash).and_then(|candidates| {
            candidates
                .iter()
                .copied()
                .find(|&i| same(&self.entries[i].0, k))
        })
    }
    pub fn has(&self, k: &V) -> bool {
        self.pos(k).is_some()
    }
    pub fn get(&self, k: &V) -> Option<&T> {
        self.pos(k).map(|i| &self.entries[i].1)
    }
    pub fn get_mut(&mut self, k: &V) -> Option<&mut T> {
        self.pos(k).map(|i| &mut self.entries[i].1)
    }
    pub fn set(&mut self, k: V, v: T) {
        let k = match k {
            V::Number(0.0) => num(0.0),
            other => other,
        };
        match self.pos(&k) {
            Some(i) => self.entries[i].1 = v,
            None => {
                if let Some(hash) = scalar_hash(&k) {
                    self.buckets
                        .entry(hash)
                        .or_default()
                        .push(self.entries.len());
                }
                self.entries.push((k, v));
            }
        }
    }
    pub fn len(&self) -> usize {
        self.entries.len()
    }
}

/// A `Set` of values.
pub type VSet = Table<()>;

impl VSet {
    pub fn add(&mut self, k: V) {
        self.set(k, ());
    }
    pub fn from_items(items: Vec<V>) -> Self {
        let mut set = VSet::new();
        for item in items {
            set.add(item);
        }
        set
    }
    pub fn items(&self) -> Vec<V> {
        self.entries.iter().map(|(k, _)| k.clone()).collect()
    }
}

/// `Math.hypot(a, b)` as V8 computes it.
pub fn hypot(a: f64, b: f64) -> f64 {
    ferrigura_jsmath::node::hypot(a, b)
}

/// `Math.max(a, b)`.
pub fn max(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else if a == b {
        if a.is_sign_negative() { b } else { a }
    } else {
        a.max(b)
    }
}

/// `Math.min(a, b)`.
pub fn min(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else if a == b {
        if a.is_sign_negative() { a } else { b }
    } else {
        a.min(b)
    }
}

/// An array of numbers.
pub fn nums(items: &[f64]) -> V {
    V::Array(items.iter().map(|x| num(*x)).collect())
}

/// Argument `i`, `undefined` when the caller passed fewer.
pub fn arg(a: &[V], i: usize) -> V {
    a.get(i).cloned().unwrap_or(V::Undefined)
}

/// A default parameter: `undefined` takes `default`.
pub fn arg_or(a: &[V], i: usize, default: V) -> V {
    match a.get(i) {
        None | Some(V::Undefined) => default,
        Some(v) => v.clone(),
    }
}

/// `{ x, y }` of a point, read in that order.
pub fn xy(p: &V) -> R<(V, V)> {
    Ok((get(p, "x")?, get(p, "y")?))
}

/// `{ x, y }` as numbers.
pub fn nxy(p: &V) -> R<(f64, f64)> {
    let (x, y) = xy(p)?;
    Ok((n(&x)?, n(&y)?))
}

/// A point object.
pub fn pt(x: V, y: V) -> V {
    obj(vec![("x", x), ("y", y)])
}

/// A point object from numbers.
pub fn ptn(x: f64, y: f64) -> V {
    pt(num(x), num(y))
}

pub fn ops_readable(value: &V, key: &str) -> String {
    ops::check_readable(value, key).err().unwrap_or_default()
}

/// The array of a `Table`'s values.
pub fn arr(items: Vec<V>) -> V {
    V::Array(items)
}

/// `a <= b` for numbers.
pub fn le(a: &V, b: &V) -> R<bool> {
    if let (V::String(x), V::String(y)) = (a, b) {
        return Ok(x <= y);
    }
    let (x, y) = (n(a)?, n(b)?);
    Ok(x <= y)
}

/// `-value`.
pub fn neg(v: &V) -> R<f64> {
    Ok(-arith(v)?)
}

/// `root[path[0]]...[path[n-1]] = value`, where every step but the last is read.
pub fn set_in(root: &mut V, path: &[&V], value: V) -> R<()> {
    let (last, steps) = path.split_last().ok_or("empty path")?;
    let mut target = root;
    for step in steps {
        let k = key_of(step)?;
        let found = get(target, &k)?;
        match slot(target, &k) {
            Some(next) => target = next,
            None => {
                let what = if matches!(found, V::Null) {
                    "null"
                } else {
                    "undefined"
                };
                let last = key_of(last)?;
                return Err(format!(
                    "TypeError: Cannot set properties of {what} (setting '{last}')"
                ));
            }
        }
    }
    set(target, last, value)
}
