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

pub fn type_error() -> String {
    "TypeError: Cannot read properties of undefined".into()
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

/// `Object.entries(v)` for a value that is not `null` or `undefined`.
impl J {
    pub fn entries(&self) -> Vec<(String, J)> {
        self.spread()
    }
}

/// `a === b`: objects and arrays read from different places are different objects.
pub fn strict_eq(a: &J, b: &J) -> bool {
    match (a, b) {
        (J::Undef, J::Undef) | (J::Null, J::Null) => true,
        (J::Bool(x), J::Bool(y)) => x == y,
        (J::Num(x), J::Num(y)) => x == y,
        (J::Str(x), J::Str(y)) => x == y,
        _ => false,
    }
}

/// `a < b`: strings compare by UTF-16 code units, anything else as numbers.
pub fn less_than(a: &J, b: &J) -> bool {
    let primitive = |v: &J| match v {
        J::Arr(_) | J::Obj(_) => J::Str(v.to_string16()),
        _ => v.clone(),
    };
    match (primitive(a), primitive(b)) {
        (J::Str(x), J::Str(y)) => x < y,
        (x, y) => x.num() < y.num(),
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

pub fn s(text: &str) -> J {
    J::Str(units(text))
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
    fn numbers_from_strings() {
        assert_eq!(s(" 12 ").num(), 12.0);
        assert_eq!(s("").num(), 0.0);
        assert!(s("inf").num().is_nan());
        assert_eq!(s("0x10").num(), 16.0);
        assert_eq!(J::Arr(vec![J::Num(5.0)]).num(), 5.0);
    }
}
