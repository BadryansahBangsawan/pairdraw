//! JavaScript values as the TS functions see their arguments: property reads that throw on
//! `null` and `undefined`, `ToNumber`, `ToString` and `+`.

use serde_json::Value;

use crate::js;

/// A JavaScript value decoded from the bridge's JSON.
#[derive(Clone, Debug)]
pub enum J {
    Undef,
    Null,
    Bool(bool),
    Num(f64),
    Str(String),
    /// An object or an array, as sent.
    Obj(Value),
}

impl J {
    pub fn from(v: &Value) -> J {
        match v {
            Value::Null => J::Null,
            Value::Bool(b) => J::Bool(*b),
            Value::Number(n) => J::Num(n.as_f64().unwrap_or(f64::NAN)),
            Value::String(s) => J::Str(s.clone()),
            _ if js::is_undefined(v) => J::Undef,
            _ => match (js::as_number(v), js::string_units(v)) {
                (Some(n), _) => J::Num(n),
                (_, Some(u)) => J::Str(String::from_utf16_lossy(&u)),
                _ => J::Obj(v.clone()),
            },
        }
    }

    pub fn to_value(&self) -> Value {
        match self {
            J::Undef => js::undefined(),
            J::Null => Value::Null,
            J::Bool(b) => Value::Bool(*b),
            J::Num(n) => js::number(*n),
            J::Str(s) => Value::String(s.clone()),
            J::Obj(v) => v.clone(),
        }
    }

    /// `value[key]`, throwing as V8 does on `null` and `undefined`.
    pub fn get(&self, key: &str) -> Result<J, String> {
        match self {
            J::Undef | J::Null => {
                let what = if matches!(self, J::Null) {
                    "null"
                } else {
                    "undefined"
                };
                Err(format!(
                    "TypeError: Cannot read properties of {what} (reading '{key}')"
                ))
            }
            J::Obj(Value::Object(o)) => Ok(o.get(key).map_or(J::Undef, J::from)),
            J::Obj(Value::Array(a)) if key == "length" => Ok(J::Num(a.len() as f64)),
            J::Obj(Value::Array(a)) => Ok(key
                .parse::<usize>()
                .ok()
                .and_then(|i| a.get(i))
                .map_or(J::Undef, J::from)),
            J::Str(s) if key == "length" => Ok(J::Num(s.encode_utf16().count() as f64)),
            J::Str(s) => {
                let unit = key
                    .parse::<usize>()
                    .ok()
                    .and_then(|i| s.encode_utf16().nth(i));
                Ok(unit.map_or(J::Undef, |u| J::from(&js::utf16_string(&[u]))))
            }
            _ => Ok(J::Undef),
        }
    }

    /// `value[key]` read as a number, as an arithmetic operator reads it.
    pub fn num(&self, key: &str) -> Result<f64, String> {
        Ok(self.get(key)?.to_num())
    }

    /// The `ToPrimitive` string of an object or array, as `+` and `ToNumber` see it.
    fn primitive(&self) -> J {
        match self {
            J::Obj(Value::Array(a)) => J::Str(
                a.iter()
                    .map(|e| match J::from(e) {
                        J::Undef | J::Null => String::new(),
                        other => other.to_str(),
                    })
                    .collect::<Vec<_>>()
                    .join(","),
            ),
            J::Obj(_) => J::Str("[object Object]".into()),
            other => other.clone(),
        }
    }

    /// JS `ToString`.
    pub fn to_str(&self) -> String {
        match self.primitive() {
            J::Undef => "undefined".into(),
            J::Null => "null".into(),
            J::Bool(b) => b.to_string(),
            J::Num(n) => js::number_to_string(n),
            J::Str(s) => s,
            J::Obj(_) => String::new(),
        }
    }

    /// JS `ToNumber`.
    pub fn to_num(&self) -> f64 {
        match self.primitive() {
            J::Undef | J::Obj(_) => f64::NAN,
            J::Null => 0.0,
            J::Bool(b) => f64::from(u8::from(b)),
            J::Num(n) => n,
            J::Str(s) => string_to_number(&s),
        }
    }
}

fn is_js_space(c: char) -> bool {
    matches!(
        c,
        '\u{9}'
            | '\u{a}'
            | '\u{b}'
            | '\u{c}'
            | '\u{d}'
            | ' '
            | '\u{a0}'
            | '\u{1680}'
            | '\u{2028}'
            | '\u{2029}'
            | '\u{202f}'
            | '\u{205f}'
            | '\u{3000}'
            | '\u{feff}'
    ) || ('\u{2000}'..='\u{200a}').contains(&c)
}

/// JS `StringToNumber`.
pub fn string_to_number(s: &str) -> f64 {
    let t = s.trim_matches(is_js_space);
    if t.is_empty() {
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
        if let Some(digits) = t.strip_prefix(prefix) {
            if digits.is_empty() || !digits.chars().all(|c| c.is_digit(radix)) {
                return f64::NAN;
            }
            return digits.chars().fold(0.0, |acc, c| {
                acc * f64::from(radix) + f64::from(c.to_digit(radix).unwrap_or(0))
            });
        }
    }
    let body = t.strip_prefix(['+', '-']).unwrap_or(t);
    if body == "Infinity" {
        return if t.starts_with('-') {
            f64::NEG_INFINITY
        } else {
            f64::INFINITY
        };
    }
    let decimal = body
        .chars()
        .all(|c| c.is_ascii_digit() || matches!(c, '.' | 'e' | 'E' | '+' | '-'))
        && body.starts_with(|c: char| c.is_ascii_digit() || c == '.');
    if decimal {
        t.parse::<f64>().unwrap_or(f64::NAN)
    } else {
        f64::NAN
    }
}

/// `a + b` for any two values: a string on either side concatenates.
pub fn add_j(a: &J, b: &J) -> J {
    match (a.primitive(), b.primitive()) {
        (J::Str(s), other) => J::Str(s + &other.to_str()),
        (other, J::Str(s)) => J::Str(other.to_str() + &s),
        (x, y) => J::Num(x.to_num() + y.to_num()),
    }
}

/// `value.length`, as a loop bound reads it.
pub fn length(value: &J) -> Result<f64, String> {
    Ok(value.get("length")?.to_num())
}

/// `value[0]`, `value[1]`, ... while the index is below `value.length`.
pub fn indexed(value: &J) -> Result<Vec<J>, String> {
    let n = length(value)?;
    let mut out = Vec::new();
    let mut i = 0usize;
    while (i as f64) < n {
        out.push(value.get(&i.to_string())?);
        i += 1;
    }
    Ok(out)
}

/// `for (const item of value)`: arrays by element, strings by code point.
pub fn iterate(value: &J) -> Result<Vec<J>, String> {
    match value {
        J::Obj(Value::Array(a)) => Ok(a.iter().map(J::from).collect()),
        J::Str(s) => Ok(s.chars().map(|c| J::Str(c.to_string())).collect()),
        _ => Err("TypeError: clipCorners is not iterable".into()),
    }
}
