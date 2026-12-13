//! JavaScript values as the connector functions see them.
//!
//! The originals take typed arguments but run as plain JavaScript, so an argument of any shape
//! reaches them. [`J`] models the value, and the helpers do what property reads, `ToNumber`,
//! truthiness, iteration, spreading and `Math.min`/`Math.max` do to it, so a malformed argument
//! fails, or quietly turns into `NaN`, where the original does.

use serde_json::{Map, Value};

use crate::js;

pub type R<T> = Result<T, String>;

#[derive(Clone, Debug)]
pub enum J {
    Undef,
    Null,
    Bool(bool),
    Num(f64),
    Str(Vec<u16>),
    Arr(Vec<J>),
    Obj(Vec<(String, J)>),
}

/// The spread of a value with no iterator: V8 names the kind, and its `null` reads as an
/// `object`.
fn kind_of(value: &J) -> String {
    let kind = match value {
        J::Undef => "undefined".to_owned(),
        J::Null => "object null".to_owned(),
        J::Bool(b) => format!("boolean {b}"),
        J::Num(n) => format!("number {}", crate::js::number_to_string(*n)),
        _ => "object".to_owned(),
    };
    format!("TypeError: {kind} is not iterable (cannot read property Symbol(Symbol.iterator))")
}

fn units(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

/// The canonical array index a property key names, as `"0"` or `"12"` (not `"01"`).
fn array_index(key: &str) -> Option<usize> {
    if key.is_empty() || (key.len() > 1 && key.starts_with('0')) {
        return None;
    }
    if !key.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    key.parse().ok()
}

fn object_of(o: &Map<String, Value>) -> J {
    J::Obj(o.iter().map(|(k, v)| (k.clone(), J::from(v))).collect())
}

impl J {
    /// The JavaScript value a structured argument stands for, markers decoded.
    pub fn from(v: &Value) -> J {
        match v {
            Value::Null => J::Null,
            Value::Bool(b) => J::Bool(*b),
            Value::Number(n) => J::Num(n.as_f64().unwrap_or(f64::NAN)),
            Value::String(s) => J::Str(units(s)),
            Value::Array(items) => J::Arr(items.iter().map(J::from).collect()),
            Value::Object(o) => {
                if js::is_undefined(v) {
                    return J::Undef;
                }
                if let Some(n) = js::as_number(v) {
                    return J::Num(n);
                }
                if let Some(u) = js::string_units(v) {
                    return J::Str(u);
                }
                if o.len() == 1
                    && let Some(Value::Object(inner)) = o.get("$object")
                {
                    return object_of(inner);
                }
                object_of(o)
            }
        }
    }

    /// The structured value `index.cjs` turns back into this JavaScript value.
    pub fn to_value(&self) -> Value {
        match self {
            J::Undef => js::undefined(),
            J::Null => Value::Null,
            J::Bool(b) => Value::Bool(*b),
            J::Num(n) => js::number(*n),
            J::Str(u) => js::utf16_string(u),
            J::Arr(items) => Value::Array(items.iter().map(J::to_value).collect()),
            J::Obj(entries) => {
                // V8 lists integer-like keys first, in numeric order.
                let mut ints: Vec<(usize, &String, &J)> = entries
                    .iter()
                    .filter_map(|(k, v)| array_index(k).map(|i| (i, k, v)))
                    .collect();
                ints.sort_by_key(|(i, _, _)| *i);
                let mut out = Map::new();
                for (_, k, v) in ints {
                    out.insert(k.clone(), v.to_value());
                }
                for (k, v) in entries.iter().filter(|(k, _)| array_index(k).is_none()) {
                    out.insert(k.clone(), v.to_value());
                }
                Value::Object(out)
            }
        }
    }

    pub fn nullish(&self) -> bool {
        matches!(self, J::Undef | J::Null)
    }

    /// `v[key]`.
    pub fn get(&self, key: &str) -> R<J> {
        Ok(match self {
            J::Undef => {
                return Err(format!(
                    "TypeError: Cannot read properties of undefined (reading '{key}')"
                ));
            }
            J::Null => {
                return Err(format!(
                    "TypeError: Cannot read properties of null (reading '{key}')"
                ));
            }
            J::Str(u) if key == "length" => J::Num(u.len() as f64),
            J::Str(u) => array_index(key)
                .and_then(|i| u.get(i))
                .map_or(J::Undef, |c| J::Str(vec![*c])),
            J::Arr(items) if key == "length" => J::Num(items.len() as f64),
            J::Arr(items) => array_index(key)
                .and_then(|i| items.get(i))
                .cloned()
                .unwrap_or(J::Undef),
            J::Obj(entries) => entries
                .iter()
                .find(|(k, _)| k == key)
                .map_or(J::Undef, |(_, v)| v.clone()),
            _ => J::Undef,
        })
    }

    pub fn at(&self, i: usize) -> R<J> {
        self.get(&i.to_string())
    }

    /// `Number(v[key])`.
    pub fn n(&self, key: &str) -> R<f64> {
        Ok(self.get(key)?.num())
    }

    pub fn x(&self) -> R<f64> {
        self.n("x")
    }

    pub fn y(&self) -> R<f64> {
        self.n("y")
    }

    /// `Number(v)`.
    pub fn num(&self) -> f64 {
        match self {
            J::Undef | J::Obj(_) => f64::NAN,
            J::Null => 0.0,
            J::Bool(b) => f64::from(u8::from(*b)),
            J::Num(n) => *n,
            J::Str(u) => string_to_number(u),
            J::Arr(_) => string_to_number(&self.to_string16()),
        }
    }

    pub fn truthy(&self) -> bool {
        match self {
            J::Undef | J::Null => false,
            J::Bool(b) => *b,
            J::Num(n) => *n != 0.0 && !n.is_nan(),
            J::Str(u) => !u.is_empty(),
            J::Arr(_) | J::Obj(_) => true,
        }
    }

    /// `v === s` for a string constant.
    pub fn is(&self, s: &str) -> bool {
        matches!(self, J::Str(u) if *u == units(s))
    }

    /// `String(v)`, as property keys convert a value.
    pub fn to_string16(&self) -> Vec<u16> {
        match self {
            J::Undef => units("undefined"),
            J::Null => units("null"),
            J::Bool(b) => units(if *b { "true" } else { "false" }),
            J::Num(n) => units(&js::number_to_string(*n)),
            J::Str(u) => u.clone(),
            J::Obj(_) => units("[object Object]"),
            J::Arr(items) => {
                let mut out = Vec::new();
                for (i, item) in items.iter().enumerate() {
                    if i > 0 {
                        out.push(u16::from(b','));
                    }
                    if !item.nullish() {
                        out.extend(item.to_string16());
                    }
                }
                out
            }
        }
    }

    /// The property key `v` names.
    pub fn key(&self) -> String {
        String::from_utf16_lossy(&self.to_string16())
    }

    /// The values `for (const item of v)` visits: an array's items or a string's code points.
    pub fn iter(&self) -> R<Vec<J>> {
        match self {
            J::Arr(items) => Ok(items.clone()),
            J::Str(u) => Ok(char::decode_utf16(u.iter().copied())
                .map(|c| match c {
                    Ok(c) => J::Str(units(&c.to_string())),
                    Err(e) => J::Str(vec![e.unpaired_surrogate()]),
                })
                .collect()),
            other => Err(kind_of(other)),
        }
    }

    /// `for (const item of value)` on the variable `name`.
    pub fn iter_named(&self, name: &str) -> R<Vec<J>> {
        match self {
            J::Arr(_) | J::Str(_) => self.iter(),
            _ => Err(format!("TypeError: {name} is not iterable")),
        }
    }

    /// A two-element destructure `const [a, b] = value` on the variable `name`.
    pub fn pair_named(&self, name: &str) -> R<(J, J)> {
        match self {
            J::Arr(items) => Ok((
                items.first().cloned().unwrap_or(J::Undef),
                items.get(1).cloned().unwrap_or(J::Undef),
            )),
            J::Str(_) => {
                let items = self.iter()?;
                Ok((
                    items.first().cloned().unwrap_or(J::Undef),
                    items.get(1).cloned().unwrap_or(J::Undef),
                ))
            }
            _ => Err(format!("TypeError: {name} is not iterable")),
        }
    }

    /// `value.at(...)` on the variable `name`, read as the call V8 names.
    pub fn at_list(&self, name: &str) -> R<Vec<J>> {
        match self {
            J::Arr(items) => Ok(items.clone()),
            J::Str(_) => self.iter(),
            J::Null => Err("TypeError: Cannot read properties of null (reading 'at')".into()),
            J::Undef => Err("TypeError: Cannot read properties of undefined (reading 'at')".into()),
            _ => Err(format!("TypeError: {name}.at is not a function")),
        }
    }

    /// `value.forEach(...)` on the variable `name`, read as the call V8 names.
    pub fn each_list(&self, name: &str) -> R<Vec<J>> {
        match self {
            J::Arr(items) => Ok(items.clone()),
            J::Null => Err("TypeError: Cannot read properties of null (reading 'forEach')".into()),
            J::Undef => {
                Err("TypeError: Cannot read properties of undefined (reading 'forEach')".into())
            }
            _ => Err(format!("TypeError: {name}.forEach is not a function")),
        }
    }

    /// `const [a, b] = v`.
    pub fn pair(&self) -> R<(J, J)> {
        let mut items = self.iter()?.into_iter();
        Ok((
            items.next().unwrap_or(J::Undef),
            items.next().unwrap_or(J::Undef),
        ))
    }

    /// The own enumerable properties `{ ...v }` copies.
    pub fn spread(&self) -> Vec<(String, J)> {
        match self {
            J::Obj(entries) => entries.clone(),
            J::Arr(items) => items
                .iter()
                .enumerate()
                .map(|(i, v)| (i.to_string(), v.clone()))
                .collect(),
            J::Str(u) => u
                .iter()
                .enumerate()
                .map(|(i, c)| (i.to_string(), J::Str(vec![*c])))
                .collect(),
            _ => Vec::new(),
        }
    }

    /// `a ?? b`.
    pub fn or(self, other: J) -> J {
        if self.nullish() { other } else { self }
    }
}

/// An object literal.
pub fn obj(entries: Vec<(&str, J)>) -> J {
    J::Obj(
        entries
            .into_iter()
            .map(|(k, v)| (k.to_string(), v))
            .collect(),
    )
}

/// `{ ...base, ...more }`: a later key keeps its first place and takes the later value.
pub fn merge(mut base: Vec<(String, J)>, more: Vec<(String, J)>) -> J {
    for (k, v) in more {
        match base.iter_mut().find(|(key, _)| *key == k) {
            Some(slot) => slot.1 = v,
            None => base.push((k, v)),
        }
    }
    J::Obj(base)
}

pub fn s(text: &str) -> J {
    J::Str(units(text))
}

/// A `{ x, y }` point.
pub fn pt(x: f64, y: f64) -> J {
    obj(vec![("x", J::Num(x)), ("y", J::Num(y))])
}

/// `Math.min` of two numbers: NaN wins, and -0 is below 0.
pub fn min(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else if a == b {
        if a.is_sign_negative() { a } else { b }
    } else if a < b {
        a
    } else {
        b
    }
}

/// `Math.max` of two numbers: NaN wins, and 0 is above -0.
pub fn max(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else if a == b {
        if a.is_sign_negative() { b } else { a }
    } else if a > b {
        a
    } else {
        b
    }
}

/// `Math.sign`.
pub fn sign(x: f64) -> f64 {
    if x.is_nan() || x == 0.0 {
        x
    } else if x > 0.0 {
        1.0
    } else {
        -1.0
    }
}

/// `Math.hypot` of two numbers, as V8 computes it.
pub fn hypot(a: f64, b: f64) -> f64 {
    ferrigura_jsmath::hypot(a, b)
}

/// `ToIntegerOrInfinity`.
pub fn integer(n: f64) -> f64 {
    if n.is_nan() { 0.0 } else { n.trunc() }
}

/// A relative index as `at` and `slice` resolve it against `len`.
pub fn relative(n: f64, len: usize) -> f64 {
    let i = integer(n);
    if i < 0.0 { i + len as f64 } else { i }
}

/// `items.slice(start, end)`.
pub fn slice(items: &[J], start: f64, end: Option<f64>) -> Vec<J> {
    let len = items.len();
    let clamp = |n: f64| relative(n, len).clamp(0.0, len as f64) as usize;
    let from = clamp(start);
    let to = end.map_or(len, clamp);
    if from >= to {
        Vec::new()
    } else {
        items[from..to].to_vec()
    }
}

fn is_js_space(c: char) -> bool {
    matches!(
        c,
        '\u{9}'..='\u{d}'
            | ' '
            | '\u{a0}'
            | '\u{1680}'
            | '\u{2000}'..='\u{200a}'
            | '\u{2028}'
            | '\u{2029}'
            | '\u{202f}'
            | '\u{205f}'
            | '\u{3000}'
            | '\u{feff}'
    )
}

fn radix_number(digits: &str, radix: u32) -> f64 {
    if digits.is_empty() || !digits.chars().all(|c| c.is_digit(radix)) {
        return f64::NAN;
    }
    digits.chars().fold(0.0, |acc, c| {
        acc * f64::from(radix) + f64::from(c.to_digit(radix).unwrap_or(0))
    })
}

/// `Number(string)`.
fn string_to_number(u: &[u16]) -> f64 {
    let text = String::from_utf16_lossy(u);
    let s = text.trim_matches(is_js_space);
    if s.is_empty() {
        return 0.0;
    }
    for (prefix, radix) in [
        ("0x", 16),
        ("0X", 16),
        ("0o", 8),
        ("0O", 8),
        ("0b", 2),
        ("0B", 2),
    ] {
        if let Some(rest) = s.strip_prefix(prefix) {
            return radix_number(rest, radix);
        }
    }
    let (sign, body) = match s.as_bytes()[0] {
        b'-' => (-1.0, &s[1..]),
        b'+' => (1.0, &s[1..]),
        _ => (1.0, s),
    };
    if body == "Infinity" {
        return sign * f64::INFINITY;
    }
    let (mantissa, exponent) = match body.find(['e', 'E']) {
        Some(at) => (&body[..at], Some(&body[at + 1..])),
        None => (body, None),
    };
    let (int, frac) = mantissa.split_once('.').unwrap_or((mantissa, ""));
    let digits = |t: &str| t.bytes().all(|b| b.is_ascii_digit());
    if (int.is_empty() && frac.is_empty()) || !digits(int) || !digits(frac) {
        return f64::NAN;
    }
    let exponent = match exponent {
        None => "0",
        Some(e) => {
            let unsigned = e.strip_prefix(['+', '-']).unwrap_or(e);
            if unsigned.is_empty() || !digits(unsigned) {
                return f64::NAN;
            }
            e
        }
    };
    let int = if int.is_empty() { "0" } else { int };
    let frac = if frac.is_empty() { "0" } else { frac };
    format!("{int}.{frac}e{exponent}")
        .parse::<f64>()
        .map_or(f64::NAN, |n| sign * n)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn min_and_max_follow_js() {
        assert!(min(f64::NAN, 1.0).is_nan());
        assert!(min(0.0, -0.0).is_sign_negative());
        assert!(!max(0.0, -0.0).is_sign_negative());
        assert_eq!(max(0.0, 3.0), 3.0);
    }

    #[test]
    fn numbers_from_strings() {
        assert_eq!(s(" 12 ").num(), 12.0);
        assert_eq!(s("").num(), 0.0);
        assert!(s("inf").num().is_nan());
        assert_eq!(s("0x10").num(), 16.0);
        assert_eq!(J::Arr(vec![J::Num(5.0)]).num(), 5.0);
    }

    #[test]
    fn slices_like_js() {
        let items: Vec<J> = (0..4).map(|i| J::Num(f64::from(i))).collect();
        assert_eq!(slice(&items, 1.0, Some(-1.0)).len(), 2);
        assert_eq!(slice(&items, f64::NAN, None).len(), 4);
        assert_eq!(slice(&items, 0.0, Some(2.5)).len(), 2);
    }
}
