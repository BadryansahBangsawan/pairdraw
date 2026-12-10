//! The few Valibot 1.5 rules the plugin-data decoders use, on values `JSON.parse` made: each
//! helper returns the schema's output, or `None` where `safeParse` fails.
//!
//! - `v.object` accepts any non-null object, arrays included (an array has none of the keys), and
//!   writes a new object in the schema's key order; [`Obj`] builds it.
//! - `v.record` accepts the same inputs and copies own keys other than `__proto__`, `prototype`
//!   and `constructor` ([`record`]).
//! - `v.number` refuses NaN, which JSON cannot hold anyway.

use js_json::Json;
use js_value::{JsObject, JsValue, ops};

/// A decoder: the output of a schema, or `None` when it fails.
pub type Decode = fn(&JsValue) -> Option<JsValue>;

/// `JSON.parse(text)` as plain values (no codec markers); `None` where it throws.
pub fn parse_json(text: &[u16]) -> Option<JsValue> {
    js_json::parse(text).map(|json| plain(&json))
}

/// A parsed JSON value as a plain value, codec markers left as the objects they are.
pub fn plain(json: &Json) -> JsValue {
    match json {
        Json::Null => JsValue::Null,
        Json::Bool(b) => JsValue::Bool(*b),
        Json::Num(n) => JsValue::Number(*n),
        Json::Str(s) => JsValue::String(s.clone()),
        Json::Arr(items) => JsValue::Array(items.iter().map(plain).collect()),
        Json::Obj(entries) => {
            let mut object = JsObject::new();
            for (key, value) in entries {
                object.insert(key, plain(value));
            }
            JsValue::Object(object)
        }
    }
}

/// `JSON.stringify(value)` of a value that is not `undefined` at the top.
pub fn stringify(value: &JsValue) -> Vec<u16> {
    let mut out = Vec::new();
    write_json(value, &mut out);
    out
}

fn push(out: &mut Vec<u16>, text: &str) {
    out.extend(text.encode_utf16());
}

fn write_json(value: &JsValue, out: &mut Vec<u16>) {
    match value {
        JsValue::Null | JsValue::Undefined => push(out, "null"),
        JsValue::Bool(b) => push(out, if *b { "true" } else { "false" }),
        JsValue::Number(n) if n.is_finite() => push(out, &js_json::number_to_string(*n)),
        JsValue::Number(_) => push(out, "null"),
        JsValue::String(s) => js_json::quote(s, out),
        JsValue::Array(items) => {
            out.push(u16::from(b'['));
            for (at, item) in items.iter().enumerate() {
                if at > 0 {
                    out.push(u16::from(b','));
                }
                write_json(item, out);
            }
            out.push(u16::from(b']'));
        }
        JsValue::Object(object) => {
            out.push(u16::from(b'{'));
            let mut first = true;
            for (key, item) in object.iter() {
                if matches!(item, JsValue::Undefined) {
                    continue;
                }
                if !first {
                    out.push(u16::from(b','));
                }
                first = false;
                js_json::quote(key, out);
                out.push(u16::from(b':'));
                write_json(item, out);
            }
            out.push(u16::from(b'}'));
        }
        // Script values are plain JSON; a `Map` or `Set` would print as `{}`.
        _ => push(out, "{}"),
    }
}

/// `v.string()`.
pub fn string(value: &JsValue) -> Option<&[u16]> {
    match value {
        JsValue::String(s) => Some(s),
        _ => None,
    }
}

/// `v.number()`.
pub fn number(value: &JsValue) -> Option<f64> {
    match value {
        JsValue::Number(n) if !n.is_nan() => Some(*n),
        _ => None,
    }
}

/// `v.pipe(v.number(), v.finite())`.
pub fn finite(value: &JsValue) -> Option<f64> {
    number(value).filter(|n| n.is_finite())
}

/// `v.boolean()`.
pub fn boolean(value: &JsValue) -> Option<JsValue> {
    matches!(value, JsValue::Bool(_)).then(|| value.clone())
}

/// `v.picklist(values)` over strings.
pub fn picklist(value: &JsValue, values: &[&str]) -> Option<JsValue> {
    let s = string(value)?;
    values
        .iter()
        .any(|v| v.encode_utf16().eq(s.iter().copied()))
        .then(|| value.clone())
}

fn is_space(unit: u16) -> bool {
    char::from_u32(u32::from(unit)).is_some_and(ops::is_js_space)
}

/// `String.prototype.trim`.
pub fn trim(units: &[u16]) -> &[u16] {
    let start = units
        .iter()
        .position(|u| !is_space(*u))
        .unwrap_or(units.len());
    let end = units
        .iter()
        .rposition(|u| !is_space(*u))
        .map_or(start, |e| e + 1);
    &units[start..end]
}

/// `v.pipe(v.string(), v.trim(), v.nonEmpty(), v.maxLength(max))`.
pub fn trimmed_text(value: &JsValue, max: usize) -> Option<JsValue> {
    let text = trim(string(value)?);
    (!text.is_empty() && text.len() <= max).then(|| JsValue::String(text.to_vec()))
}

/// `v.pipe(v.string(), v.nonEmpty())`.
pub fn non_empty(value: &JsValue) -> Option<JsValue> {
    string(value)
        .filter(|s| !s.is_empty())
        .map(|_| value.clone())
}

/// `v.string()` as an output.
pub fn any_string(value: &JsValue) -> Option<JsValue> {
    string(value).map(|_| value.clone())
}

/// `v.number()` as an output.
pub fn any_number(value: &JsValue) -> Option<JsValue> {
    number(value).map(|_| value.clone())
}

/// `v.array(item)` with `v.minLength(min)` and `v.maxLength(max)` on the output.
pub fn array(
    value: &JsValue,
    min: usize,
    max: usize,
    item: impl Fn(&JsValue) -> Option<JsValue>,
) -> Option<JsValue> {
    let JsValue::Array(items) = value else {
        return None;
    };
    let out: Vec<JsValue> = items.iter().map(item).collect::<Option<_>>()?;
    (min <= out.len() && out.len() <= max).then_some(JsValue::Array(out))
}

/// `v.record(v.string(), item)`.
pub fn record(value: &JsValue, item: impl Fn(&JsValue) -> Option<JsValue>) -> Option<JsValue> {
    let mut out = JsObject::new();
    match value {
        JsValue::Object(object) => {
            for (key, entry) in object.iter() {
                if ["__proto__", "prototype", "constructor"]
                    .iter()
                    .any(|k| k.encode_utf16().eq(key.iter().copied()))
                {
                    continue;
                }
                out.insert(key, item(entry)?);
            }
        }
        JsValue::Array(items) => {
            for (at, entry) in items.iter().enumerate() {
                out.insert(at.to_string().as_str(), item(entry)?);
            }
        }
        _ => return None,
    }
    Some(JsValue::Object(out))
}

/// A `v.object` under construction: the input and the output written so far.
pub struct Obj<'a> {
    input: Option<&'a JsObject>,
    out: JsObject,
}

impl<'a> Obj<'a> {
    /// The input as `v.object` takes it: an object, or an array, which has none of the keys.
    pub fn new(value: &'a JsValue) -> Option<Self> {
        let input = match value {
            JsValue::Object(object) => Some(object),
            JsValue::Array(_) => None,
            _ => return None,
        };
        Some(Self {
            input,
            out: JsObject::new(),
        })
    }

    fn get(&self, key: &str) -> Option<&'a JsValue> {
        self.input.and_then(|o| o.get(key))
    }

    /// A required key.
    pub fn req(mut self, key: &str, f: impl Fn(&JsValue) -> Option<JsValue>) -> Option<Self> {
        let value = f(self.get(key)?)?;
        self.out.insert(key, value);
        Some(self)
    }

    /// `v.optional(schema)`: an absent key stays absent.
    pub fn opt(mut self, key: &str, f: impl Fn(&JsValue) -> Option<JsValue>) -> Option<Self> {
        if let Some(value) = self.get(key) {
            let value = f(value)?;
            self.out.insert(key, value);
        }
        Some(self)
    }

    /// `v.optional(schema, default)`: an absent key reads `default`.
    pub fn opt_or(
        mut self,
        key: &str,
        default: JsValue,
        f: impl Fn(&JsValue) -> Option<JsValue>,
    ) -> Option<Self> {
        let value = f(self.get(key).unwrap_or(&default))?;
        self.out.insert(key, value);
        Some(self)
    }

    /// `v.fallback(schema, fallback)`: a failing or absent key reads `fallback`.
    pub fn or(
        mut self,
        key: &str,
        fallback: JsValue,
        f: impl Fn(&JsValue) -> Option<JsValue>,
    ) -> Option<Self> {
        let value = self.get(key).and_then(f).unwrap_or(fallback);
        self.out.insert(key, value);
        Some(self)
    }

    /// `v.fallback(v.optional(schema), undefined)`: absent stays absent, a failing value reads
    /// `undefined`.
    pub fn opt_or_undefined(
        mut self,
        key: &str,
        f: impl Fn(&JsValue) -> Option<JsValue>,
    ) -> Option<Self> {
        if let Some(value) = self.get(key) {
            self.out.insert(key, f(value).unwrap_or(JsValue::Undefined));
        }
        Some(self)
    }

    /// The output object.
    pub fn end(self) -> Option<JsValue> {
        Some(JsValue::Object(self.out))
    }
}

/// `value[key]` of an output object.
pub fn member<'v>(value: &'v JsValue, key: &str) -> Option<&'v JsValue> {
    match value {
        JsValue::Object(object) => object.get(key),
        _ => None,
    }
}

/// A JS string literal as UTF-16.
pub fn units(text: &str) -> JsValue {
    JsValue::String(text.encode_utf16().collect())
}
