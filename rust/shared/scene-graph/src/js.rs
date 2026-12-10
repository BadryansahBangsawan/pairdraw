//! JavaScript values as the TypeScript SceneGraph holds them: node fields keep whatever a caller
//! wrote, so reads coerce as JavaScript does (`*` with `ToNumber`, `+=` concatenating a string).

use indexmap::IndexMap;

/// An object's own properties in insertion order; `encode` puts integer-like keys first, as V8
/// enumerates them.
pub type Obj = IndexMap<String, Js>;

#[derive(Clone, Debug, PartialEq)]
pub enum Js {
    Undefined,
    Null,
    Bool(bool),
    Num(f64),
    Str(String),
    Arr(Vec<Js>),
    Obj(Obj),
    /// A `Map`, entries in insertion order.
    Map(Vec<(Js, Js)>),
}

impl Js {
    pub fn str(text: &str) -> Js {
        Js::Str(text.to_owned())
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            Js::Str(text) => Some(text),
            _ => None,
        }
    }

    /// `!!value`.
    pub fn truthy(&self) -> bool {
        match self {
            Js::Undefined | Js::Null => false,
            Js::Bool(value) => *value,
            Js::Num(value) => *value != 0.0 && !value.is_nan(),
            Js::Str(text) => !text.is_empty(),
            Js::Arr(_) | Js::Obj(_) | Js::Map(_) => true,
        }
    }

    /// `ToNumber`, as `*`, `/` and `-` apply it.
    pub fn to_number(&self) -> f64 {
        match self {
            Js::Undefined | Js::Obj(_) | Js::Map(_) => f64::NAN,
            Js::Null => 0.0,
            Js::Bool(value) => f64::from(u8::from(*value)),
            Js::Num(value) => *value,
            Js::Str(text) => string_to_number(text),
            Js::Arr(_) => string_to_number(&self.to_js_string()),
        }
    }

    /// `String(value)` for the values a node field can hold.
    pub fn to_js_string(&self) -> String {
        match self {
            Js::Undefined => "undefined".into(),
            Js::Null => "null".into(),
            Js::Bool(value) => value.to_string(),
            Js::Num(value) => number_to_string(*value),
            Js::Str(text) => text.clone(),
            Js::Arr(items) => items
                .iter()
                .map(|item| match item {
                    Js::Undefined | Js::Null => String::new(),
                    other => other.to_js_string(),
                })
                .collect::<Vec<_>>()
                .join(","),
            Js::Obj(_) => "[object Object]".into(),
            Js::Map(_) => "[object Map]".into(),
        }
    }

    /// `value + n`: concatenation when `value` is or turns into a string, addition otherwise.
    pub fn plus_number(&self, n: f64) -> Js {
        match self {
            Js::Str(_) | Js::Arr(_) | Js::Obj(_) | Js::Map(_) => {
                Js::Str(format!("{}{}", self.to_js_string(), number_to_string(n)))
            }
            other => Js::Num(other.to_number() + n),
        }
    }

    /// `a === b`. Objects compare by content: the graph only compares a field with the value it
    /// held before, which is the same object unless replaced by a primitive.
    pub fn strict_eq(&self, other: &Js) -> bool {
        match (self, other) {
            (Js::Num(a), Js::Num(b)) => a == b,
            _ => self == other,
        }
    }

    /// `Object.is`-like SameValueZero, as `Set` and `includes` compare.
    pub fn same_value_zero(&self, other: &Js) -> bool {
        match (self, other) {
            (Js::Num(a), Js::Num(b)) => a == b || (a.is_nan() && b.is_nan()),
            _ => self == other,
        }
    }
}

/// JavaScript's `StringToNumber`.
pub fn string_to_number(text: &str) -> f64 {
    let trimmed =
        text.trim_matches(|c: char| c != '\u{85}' && (c.is_whitespace() || c == '\u{feff}'));
    if trimmed.is_empty() {
        return 0.0;
    }
    match trimmed {
        "Infinity" | "+Infinity" => return f64::INFINITY,
        "-Infinity" => return f64::NEG_INFINITY,
        _ => {}
    }
    let lower = trimmed.get(..2).map(str::to_ascii_lowercase);
    let radix = match lower.as_deref() {
        Some("0x") => 16,
        Some("0o") => 8,
        Some("0b") => 2,
        _ => 10,
    };
    if radix != 10 {
        let digits = &trimmed[2..];
        if digits.is_empty() {
            return f64::NAN;
        }
        let mut value = 0.0;
        for c in digits.chars() {
            let Some(digit) = c.to_digit(radix) else {
                return f64::NAN;
            };
            value = value * f64::from(radix) + f64::from(digit);
        }
        return value;
    }
    if !is_decimal_literal(trimmed) {
        return f64::NAN;
    }
    trimmed.parse().unwrap_or(f64::NAN)
}

/// `[+-]? (digits [. digits?] | . digits) ([eE] [+-]? digits)?`
fn is_decimal_literal(text: &str) -> bool {
    let bytes = text.as_bytes();
    let mut i = usize::from(matches!(bytes.first(), Some(b'+' | b'-')));
    let digits = |i: &mut usize| {
        let start = *i;
        while bytes.get(*i).is_some_and(u8::is_ascii_digit) {
            *i += 1;
        }
        *i - start
    };
    let mut count = digits(&mut i);
    if bytes.get(i) == Some(&b'.') {
        i += 1;
        count += digits(&mut i);
    }
    if count == 0 {
        return false;
    }
    if matches!(bytes.get(i), Some(b'e' | b'E')) {
        i += 1;
        if matches!(bytes.get(i), Some(b'+' | b'-')) {
            i += 1;
        }
        if digits(&mut i) == 0 {
            return false;
        }
    }
    i == bytes.len()
}

/// `Number.prototype.toString()`.
pub fn number_to_string(value: f64) -> String {
    if value == 0.0 {
        return "0".into();
    }
    ryu_js::Buffer::new().format(value).to_owned()
}

/// `Math.min(a, b)`.
pub fn math_min(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else if a == b {
        if a.is_sign_negative() { a } else { b }
    } else {
        a.min(b)
    }
}

/// Whether V8 enumerates `key` as an array index: before every other key, in numeric order.
fn array_index(key: &str) -> Option<u32> {
    if key != "0" && (key.starts_with('0') || key.is_empty()) {
        return None;
    }
    if !key.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    key.parse::<u32>().ok().filter(|&index| index != u32::MAX)
}

/// `JSON.stringify` of a string.
pub fn quote(text: &str, out: &mut String) {
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if u32::from(c) < 0x20 => out.push_str(&format!("\\u{:04x}", u32::from(c))),
            c => out.push(c),
        }
    }
    out.push('"');
}

/// The parity encoding (see `rust/parity/scene-graph/driver.ts`): JSON with markers for
/// `undefined`, non-finite numbers, -0 and `Map`, object keys in V8 order.
pub fn encode(value: &Js, out: &mut String) {
    match value {
        Js::Undefined => out.push_str("{\"$undefined\":true}"),
        Js::Null => out.push_str("null"),
        Js::Bool(flag) => out.push_str(if *flag { "true" } else { "false" }),
        Js::Num(n) => encode_number(*n, out),
        Js::Str(text) => quote(text, out),
        Js::Arr(items) => {
            out.push('[');
            for (index, item) in items.iter().enumerate() {
                if index > 0 {
                    out.push(',');
                }
                encode(item, out);
            }
            out.push(']');
        }
        Js::Map(entries) => {
            out.push_str("{\"$map\":[");
            for (index, (key, item)) in entries.iter().enumerate() {
                if index > 0 {
                    out.push(',');
                }
                out.push('[');
                encode(key, out);
                out.push(',');
                encode(item, out);
                out.push(']');
            }
            out.push_str("]}");
        }
        Js::Obj(fields) => encode_object(fields, out),
    }
}

pub fn encode_number(n: f64, out: &mut String) {
    if n.is_nan() {
        out.push_str("{\"$num\":\"NaN\"}");
    } else if n.is_infinite() {
        out.push_str(if n > 0.0 {
            "{\"$num\":\"Infinity\"}"
        } else {
            "{\"$num\":\"-Infinity\"}"
        });
    } else if n == 0.0 && n.is_sign_negative() {
        out.push_str("{\"$num\":\"-0\"}");
    } else {
        out.push_str(&number_to_string(n));
    }
}

pub fn encode_object(fields: &Obj, out: &mut String) {
    let mut indexed: Vec<(u32, &String, &Js)> = fields
        .iter()
        .filter_map(|(key, item)| array_index(key).map(|index| (index, key, item)))
        .collect();
    indexed.sort_by_key(|(index, _, _)| *index);
    let named = fields.iter().filter(|(key, _)| array_index(key).is_none());
    out.push('{');
    let ordered = indexed
        .into_iter()
        .map(|(_, key, item)| (key, item))
        .chain(named);
    for (position, (key, item)) in ordered.enumerate() {
        if position > 0 {
            out.push(',');
        }
        quote(key, out);
        out.push(':');
        encode(item, out);
    }
    out.push('}');
}

pub fn encoded(value: &Js) -> String {
    let mut out = String::new();
    encode(value, &mut out);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_coerce_as_javascript() {
        assert_eq!(string_to_number(" 5 "), 5.0);
        assert_eq!(string_to_number(""), 0.0);
        assert!(string_to_number("inf").is_nan());
        assert_eq!(string_to_number("0x10"), 16.0);
        assert_eq!(string_to_number(".5e1"), 5.0);
        assert!(string_to_number("1e").is_nan());
        assert_eq!(Js::str("5").plus_number(0.0), Js::str("50"));
        assert_eq!(Js::Null.plus_number(2.0), Js::Num(2.0));
    }

    #[test]
    fn keys_enumerate_in_v8_order() {
        let mut fields = Obj::new();
        fields.insert("b".into(), Js::Num(1.0));
        fields.insert("2".into(), Js::Num(2.0));
        fields.insert("01".into(), Js::Num(3.0));
        fields.insert("1".into(), Js::Num(-0.0));
        assert_eq!(
            encoded(&Js::Obj(fields)),
            "{\"1\":{\"$num\":\"-0\"},\"2\":2,\"b\":1,\"01\":3}"
        );
    }

    #[test]
    fn min_keeps_negative_zero() {
        assert!(math_min(-0.0, 0.0).is_sign_negative());
        assert!(math_min(f64::NAN, 1.0).is_nan());
    }
}
