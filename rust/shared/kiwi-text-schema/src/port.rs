//! The Rust port of `packages/kiwi/src/schema-runtime/`: the Kiwi schema text parser, the binary
//! schema encoder, and the schema lookups.
//!
//! The originals take a `Schema` from TypeScript callers but run as plain JavaScript, so an
//! argument of any shape reaches them. [`Js`] models the JavaScript value an argument arrives as,
//! and the helpers next to it do what property reads, `<`, `ToNumber` and the typed-array stores
//! do to it, so a malformed argument fails, or quietly writes zeros, where the original does.

#![forbid(unsafe_code)]

use std::borrow::Cow;
use std::collections::HashMap;

use serde_json::{Map, Value, json};

use crate::js;

const KINDS: [&str; 3] = ["ENUM", "STRUCT", "MESSAGE"];
/// Wire order of the native types in a binary schema (`binary.ts`).
const WIRE_TYPES: [&str; 8] = [
    "bool", "byte", "int", "uint", "float", "string", "int64", "uint64",
];
/// Types every text schema has (`parser.ts`).
const NATIVE_TYPES: [&str; 8] = [
    "bool", "byte", "float", "int", "int64", "string", "uint", "uint64",
];
const RESERVED_NAMES: [&str; 2] = ["ByteBuffer", "package"];
/// Writing this key on a plain object sets its prototype instead of storing a value.
const PROTO: &str = "__proto__";
/// Where V8 runs out of stack for the recursive struct check; only a struct named `__proto__`
/// that holds itself gets there, because the check cannot mark that name as visited.
const STACK_LIMIT: usize = 10_000;

// ---------------------------------------------------------------------------------------------
// JavaScript values

#[derive(Clone, Debug)]
enum Js {
    Undefined,
    Null,
    Bool(bool),
    Num(f64),
    Str(Vec<u16>),
    Arr(Vec<Js>),
    Obj(Vec<(String, Js)>),
}

fn units(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

fn marker(o: &Map<String, Value>) -> Option<(&str, &Value)> {
    if o.len() != 1 {
        return None;
    }
    let (key, value) = o.iter().next()?;
    matches!(
        key.as_str(),
        "$undefined"
            | "$utf16"
            | "$num"
            | "$bigint"
            | "$date"
            | "$bytes"
            | "$buffer"
            | "$map"
            | "$set"
            | "$object"
    )
    .then_some((key.as_str(), value))
}

fn object_of(o: &Map<String, Value>) -> Js {
    Js::Obj(o.iter().map(|(k, v)| (k.clone(), from_value(v))).collect())
}

/// The JavaScript value a structured argument stands for, markers decoded.
fn from_value(v: &Value) -> Js {
    match v {
        Value::Null => Js::Null,
        Value::Bool(b) => Js::Bool(*b),
        Value::Number(n) => Js::Num(n.as_f64().unwrap_or(f64::NAN)),
        Value::String(s) => Js::Str(units(s)),
        Value::Array(items) => Js::Arr(items.iter().map(from_value).collect()),
        Value::Object(o) => match marker(o) {
            None => object_of(o),
            Some(("$undefined", _)) => Js::Undefined,
            // `index.cjs` revives these with `Number(text)`; Rust's float parser reads the same
            // four spellings ("NaN", "Infinity", "-Infinity", "-0").
            Some(("$num", n)) => Js::Num(
                n.as_str()
                    .and_then(|t| t.parse::<f64>().ok())
                    .unwrap_or(f64::NAN),
            ),
            Some(("$utf16", _)) => Js::Str(js::string_units(v).unwrap_or_default()),
            Some(("$bytes", b)) => Js::Arr(
                b.as_array()
                    .map(|a| {
                        a.iter()
                            .map(|x| Js::Num(x.as_f64().unwrap_or(0.0)))
                            .collect()
                    })
                    .unwrap_or_default(),
            ),
            Some(("$bigint", b)) => Js::Num(
                b.as_str()
                    .and_then(|s| s.parse::<f64>().ok())
                    .unwrap_or(f64::NAN),
            ),
            Some(("$object", inner)) => inner.as_object().map_or(Js::Obj(Vec::new()), object_of),
            // Dates, maps, sets and buffers have none of the properties these functions read.
            Some(_) => Js::Obj(Vec::new()),
        },
    }
}

fn type_error_reading(v: &Js, key: &str) -> Option<String> {
    let what = match v {
        Js::Undefined => "undefined",
        Js::Null => "null",
        _ => return None,
    };
    Some(format!(
        "TypeError: Cannot read properties of {what} (reading '{key}')"
    ))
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

/// `v[key]`.
fn get<'a>(v: &'a Js, key: &str) -> Result<Cow<'a, Js>, String> {
    if let Some(e) = type_error_reading(v, key) {
        return Err(e);
    }
    Ok(match v {
        Js::Str(u) => Cow::Owned(if key == "length" {
            Js::Num(u.len() as f64)
        } else {
            array_index(key)
                .and_then(|i| u.get(i))
                .map_or(Js::Undefined, |c| Js::Str(vec![*c]))
        }),
        Js::Arr(items) if key == "length" => Cow::Owned(Js::Num(items.len() as f64)),
        Js::Arr(items) => array_index(key)
            .and_then(|i| items.get(i))
            .map_or(Cow::Owned(Js::Undefined), Cow::Borrowed),
        Js::Obj(entries) => entries
            .iter()
            .find(|(k, _)| k == key)
            .map_or(Cow::Owned(Js::Undefined), |(_, v)| Cow::Borrowed(v)),
        _ => Cow::Owned(Js::Undefined),
    })
}

fn get_index(v: &Js, i: usize) -> Result<Cow<'_, Js>, String> {
    get(v, &i.to_string())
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
    if let Ok(n) = u128::from_str_radix(digits, radix) {
        return n as f64;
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

/// `String(v)`, as `+` and property keys convert a value.
fn to_string16(v: &Js) -> Vec<u16> {
    match v {
        Js::Undefined => units("undefined"),
        Js::Null => units("null"),
        Js::Bool(b) => units(if *b { "true" } else { "false" }),
        Js::Num(n) => units(&js::number_to_string(*n)),
        Js::Str(u) => u.clone(),
        Js::Obj(_) => units("[object Object]"),
        Js::Arr(items) => {
            let mut out = Vec::new();
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push(u16::from(b','));
                }
                if !matches!(item, Js::Undefined | Js::Null) {
                    out.extend(to_string16(item));
                }
            }
            out
        }
    }
}

/// `Number(v)`.
fn to_number(v: &Js) -> f64 {
    match v {
        Js::Undefined | Js::Obj(_) => f64::NAN,
        Js::Null => 0.0,
        Js::Bool(b) => f64::from(u8::from(*b)),
        Js::Num(n) => *n,
        Js::Str(u) => string_to_number(u),
        Js::Arr(_) => string_to_number(&to_string16(v)),
    }
}

fn truthy(v: &Js) -> bool {
    match v {
        Js::Undefined | Js::Null => false,
        Js::Bool(b) => *b,
        Js::Num(n) => *n != 0.0 && !n.is_nan(),
        Js::Str(u) => !u.is_empty(),
        Js::Arr(_) | Js::Obj(_) => true,
    }
}

/// `list.indexOf(v)` over string constants.
fn index_of(list: &[&str], v: &Js) -> Option<usize> {
    match v {
        Js::Str(u) => list.iter().position(|item| units(item) == *u),
        _ => None,
    }
}

/// `i < v.length`.
fn below_length(i: usize, v: &Js) -> Result<bool, String> {
    Ok((i as f64) < to_number(get(v, "length")?.as_ref()))
}

fn to_uint32(n: f64) -> u32 {
    if !n.is_finite() {
        return 0;
    }
    n.trunc().rem_euclid(f64::from(u32::MAX) + 1.0) as u32
}

fn to_int32(n: f64) -> i32 {
    to_uint32(n).cast_signed()
}

fn lossy(u: &[u16]) -> String {
    String::from_utf16_lossy(u)
}

// ---------------------------------------------------------------------------------------------
// ByteBuffer writes (`bb.ts`)

/// `uint8Array[i] = n`.
fn write_byte(out: &mut Vec<u8>, n: f64) {
    out.push(if n.is_finite() {
        n.trunc().rem_euclid(256.0) as u8
    } else {
        0
    });
}

fn push_var_uint(out: &mut Vec<u8>, mut value: u32) {
    loop {
        let byte = (value & 127) as u8;
        value >>= 7;
        out.push(if value == 0 { byte } else { byte | 128 });
        if value == 0 {
            return;
        }
    }
}

fn write_var_uint(out: &mut Vec<u8>, v: &Js) -> Result<(), String> {
    let n = to_number(v);
    if n < 0.0 || n > f64::from(u32::MAX) {
        return Err(format!("Outside uint range: {}", lossy(&to_string16(v))));
    }
    push_var_uint(out, to_uint32(n));
    Ok(())
}

fn write_var_int(out: &mut Vec<u8>, n: f64) -> Result<(), String> {
    if n < f64::from(i32::MIN) || n > f64::from(i32::MAX) {
        return Err(format!("Outside int range: {}", js::number_to_string(n)));
    }
    let i = to_int32(n);
    push_var_uint(out, (i.wrapping_shl(1) ^ (i >> 31)).cast_unsigned());
    Ok(())
}

fn write_string(out: &mut Vec<u8>, v: &Js) -> Result<(), String> {
    let length = to_number(get(v, "length")?.as_ref());
    let Js::Str(u) = v else {
        if 0.0 < length {
            return Err("TypeError: value.charCodeAt is not a function".to_owned());
        }
        out.push(0);
        return Ok(());
    };
    let mut i = 0;
    while i < u.len() {
        let a = u32::from(u[i]);
        let code_point = if !(0xd800..0xe000).contains(&a) {
            a
        } else {
            match u.get(i + 1).map(|b| u32::from(*b)) {
                Some(b) if a < 0xdc00 && (0xdc00..0xe000).contains(&b) => {
                    i += 1;
                    ((a - 0xd800) << 10) + (b - 0xdc00) + 0x10000
                }
                _ => 0xfffd,
            }
        };
        if code_point == 0 {
            return Err("Cannot encode a string containing the null character".to_owned());
        }
        let c = char::from_u32(code_point).unwrap_or('\u{fffd}');
        let mut buffer = [0; 4];
        out.extend_from_slice(c.encode_utf8(&mut buffer).as_bytes());
        i += 1;
    }
    out.push(0);
    Ok(())
}

/// Port of `encodeBinarySchema` (`packages/kiwi/src/schema-runtime/binary.ts:72`).
pub fn encode_binary_schema(schema: serde_json::Value) -> Result<serde_json::Value, String> {
    let schema = from_value(&schema);
    let mut out = Vec::new();
    let definitions = get(&schema, "definitions")?;
    let definitions = definitions.as_ref();
    write_var_uint(&mut out, get(definitions, "length")?.as_ref())?;

    let mut definition_index: HashMap<Vec<u16>, f64> = HashMap::new();
    let mut i = 0;
    while below_length(i, definitions)? {
        let definition = get_index(definitions, i)?;
        let key = to_string16(get(definition.as_ref(), "name")?.as_ref());
        if key != units(PROTO) {
            definition_index.insert(key, i as f64);
        }
        i += 1;
    }

    let mut i = 0;
    while below_length(i, definitions)? {
        let definition = get_index(definitions, i)?;
        let definition = definition.as_ref();
        write_string(&mut out, get(definition, "name")?.as_ref())?;
        let kind = index_of(&KINDS, get(definition, "kind")?.as_ref());
        write_byte(&mut out, kind.map_or(-1.0, |k| k as f64));
        let fields = get(definition, "fields")?;
        let fields = fields.as_ref();
        write_var_uint(&mut out, get(fields, "length")?.as_ref())?;

        let mut j = 0;
        while below_length(j, fields)? {
            let field = get_index(fields, j)?;
            let field = field.as_ref();
            let field_type = get(field, "type")?;
            let wire_type = index_of(&WIRE_TYPES, field_type.as_ref());
            write_string(&mut out, get(field, "name")?.as_ref())?;
            // A name missing from the index reads `undefined` or an `Object.prototype` member;
            // either is NaN as a number, written as 0.
            let type_id = match wire_type {
                Some(t) => -(t as f64) - 1.0,
                None => definition_index
                    .get(&to_string16(field_type.as_ref()))
                    .copied()
                    .unwrap_or(f64::NAN),
            };
            write_var_int(&mut out, type_id)?;
            let is_array = truthy(get(field, "isArray")?.as_ref());
            write_byte(&mut out, if is_array { 1.0 } else { 0.0 });
            write_var_uint(&mut out, get(field, "value")?.as_ref())?;
            j += 1;
        }
        i += 1;
    }
    // A `Uint8Array` crosses the bindings as a `$bytes` marker.
    Ok(json!({ "$bytes": out }))
}

// ---------------------------------------------------------------------------------------------
// Lookups (`validate.ts`)

/// `list.find((item) => item.name === name)`, as an index.
fn find_by_name(list: &Js, name: &str, expression: &str) -> Result<Option<usize>, String> {
    get(list, "find")?;
    let Js::Arr(items) = list else {
        return Err(format!("TypeError: {expression}.find is not a function"));
    };
    let name = units(name);
    for (i, item) in items.iter().enumerate() {
        if matches!(get(item, "name")?.as_ref(), Js::Str(u) if *u == name) {
            return Ok(Some(i));
        }
    }
    Ok(None)
}

fn find_definition_index(schema: &Js, name: &str) -> Result<Option<usize>, String> {
    find_by_name(
        get(schema, "definitions")?.as_ref(),
        name,
        "schema.definitions",
    )
}

/// `value[key]` on the structured argument itself, so a result keeps its markers.
fn member<'a>(value: &'a Value, key: &str) -> Option<&'a Value> {
    let o = value.as_object()?;
    match marker(o) {
        Some(("$object", inner)) => inner.as_object()?.get(key),
        _ => o.get(key),
    }
}

fn element(value: Option<&Value>, i: usize) -> Option<&Value> {
    value?.as_array()?.get(i)
}

/// Port of `findDefinition` (`packages/kiwi/src/schema-runtime/validate.ts:4`).
pub fn find_definition(
    schema: serde_json::Value,
    name: String,
) -> Result<Option<serde_json::Value>, String> {
    let found = find_definition_index(&from_value(&schema), &name)?;
    Ok(found.and_then(|i| element(member(&schema, "definitions"), i).cloned()))
}

/// Port of `findField` (`packages/kiwi/src/schema-runtime/validate.ts:8`).
pub fn find_field(
    schema: serde_json::Value,
    definition_name: String,
    field_name: String,
) -> Result<Option<serde_json::Value>, String> {
    let js_schema = from_value(&schema);
    let Some(d) = find_definition_index(&js_schema, &definition_name)? else {
        return Ok(None);
    };
    let definitions = get(&js_schema, "definitions")?;
    let definition = get_index(definitions.as_ref(), d)?;
    let fields = get(definition.as_ref(), "fields")?;
    let Some(f) = find_by_name(fields.as_ref(), &field_name, "findDefinition(...)?.fields")? else {
        return Ok(None);
    };
    let definition = element(member(&schema, "definitions"), d);
    Ok(element(definition.and_then(|v| member(v, "fields")), f).cloned())
}

/// Port of `quote` (`packages/kiwi/src/schema-runtime/util.ts:1`).
pub fn quote(text: String) -> Result<String, String> {
    Ok(quoted(&text))
}

fn quoted(text: &str) -> String {
    serde_json::to_string(text).unwrap_or_default()
}

/// `for (const item of value)`: array items, string code points, or the TypeError V8 raises.
fn iterable(value: &Js, expression: &str) -> Result<Vec<Js>, String> {
    match value {
        Js::Arr(items) => Ok(items.clone()),
        Js::Str(units) => {
            let mut out = Vec::new();
            let mut i = 0;
            while i < units.len() {
                let first = units[i];
                if (0xd800..=0xdbff).contains(&first)
                    && i + 1 < units.len()
                    && (0xdc00..=0xdfff).contains(&units[i + 1])
                {
                    out.push(Js::Str(vec![first, units[i + 1]]));
                    i += 2;
                } else {
                    out.push(Js::Str(vec![first]));
                    i += 1;
                }
            }
            Ok(out)
        }
        _ => Err(format!("TypeError: {expression} is not iterable")),
    }
}

/// `Set.has`/`Set.add` equality (SameValueZero): NaN equals NaN, `+0` equals `-0`, strings by
/// value, objects by identity (distinct JSON values are distinct objects).
fn same_value_zero(a: &Js, b: &Js) -> bool {
    match (a, b) {
        (Js::Num(x), Js::Num(y)) => x == y || (x.is_nan() && y.is_nan()),
        (Js::Str(x), Js::Str(y)) => x == y,
        (Js::Bool(x), Js::Bool(y)) => x == y,
        (Js::Undefined, Js::Undefined) | (Js::Null, Js::Null) => true,
        _ => false,
    }
}

fn hex4(value: u16) -> Vec<u16> {
    let text = format!("{value:04x}");
    text.encode_utf16().collect()
}

/// `JSON.stringify(value)` as a string; `undefined` stays the template's `undefined`.
fn json_stringify(value: &Js) -> Vec<u16> {
    match value {
        Js::Undefined => units("undefined"),
        Js::Null => units("null"),
        Js::Bool(b) => units(if *b { "true" } else { "false" }),
        Js::Num(n) => {
            if n.is_finite() {
                units(&js::number_to_string(*n))
            } else {
                units("null")
            }
        }
        Js::Str(text) => json_quote_units(text),
        Js::Arr(items) => {
            let mut out = units("[");
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.extend(units(","));
                }
                if matches!(item, Js::Undefined) {
                    out.extend(units("null"));
                } else {
                    out.extend(json_stringify(item));
                }
            }
            out.extend(units("]"));
            out
        }
        Js::Obj(entries) => {
            let mut out = units("{");
            let mut first = true;
            for (key, item) in entries {
                if matches!(item, Js::Undefined) {
                    continue;
                }
                if !first {
                    out.extend(units(","));
                }
                first = false;
                out.extend(json_quote_units(&units(key)));
                out.extend(units(":"));
                out.extend(json_stringify(item));
            }
            out.extend(units("}"));
            out
        }
    }
}

fn json_quote_units(text: &[u16]) -> Vec<u16> {
    let mut out = units("\"");
    let mut i = 0;
    while i < text.len() {
        let c = text[i];
        match c {
            0x22 => out.extend(units("\\\"")),
            0x5c => out.extend(units("\\\\")),
            0x08 => out.extend(units("\\b")),
            0x09 => out.extend(units("\\t")),
            0x0a => out.extend(units("\\n")),
            0x0c => out.extend(units("\\f")),
            0x0d => out.extend(units("\\r")),
            c if c < 0x20 => {
                out.extend(units("\\u"));
                out.extend(hex4(c));
            }
            0xd800..=0xdbff if i + 1 < text.len() && (0xdc00..=0xdfff).contains(&text[i + 1]) => {
                out.push(c);
                out.push(text[i + 1]);
                i += 1;
            }
            0xd800..=0xdfff => {
                out.extend(units("\\u"));
                out.extend(hex4(c));
            }
            c => out.push(c),
        }
        i += 1;
    }
    out.push(0x22);
    out
}

fn display(units: &[u16]) -> String {
    String::from_utf16_lossy(units)
}

fn strict_num_equals(value: &Js, expected: f64) -> bool {
    matches!(value, Js::Num(n) if *n == expected)
}

fn find_definition_js(schema: &Js, name: &str) -> Result<Option<Js>, String> {
    let Some(index) = find_definition_index(schema, name)? else {
        return Ok(None);
    };
    let definitions = get(schema, "definitions")?;
    Ok(Some(get_index(definitions.as_ref(), index)?.into_owned()))
}

fn find_field_js(
    schema: &Js,
    definition_name: &str,
    field_name: &str,
) -> Result<Option<Js>, String> {
    let Some(definition_index) = find_definition_index(schema, definition_name)? else {
        return Ok(None);
    };
    let definitions = get(schema, "definitions")?;
    let definition = get_index(definitions.as_ref(), definition_index)?;
    let fields = get(definition.as_ref(), "fields")?;
    let Some(field_index) =
        find_by_name(fields.as_ref(), field_name, "findDefinition(...)?.fields")?
    else {
        return Ok(None);
    };
    let definition = get_index(definitions.as_ref(), definition_index)?;
    let fields = get(definition.as_ref(), "fields")?;
    Ok(Some(get_index(fields.as_ref(), field_index)?.into_owned()))
}

/// Port of `validateSchema` (`packages/kiwi/src/schema-runtime/validate.ts:55`).
pub fn validate_schema(schema: serde_json::Value) -> Result<(), String> {
    let js = from_value(&schema);
    let definitions = get(&js, "definitions")?;
    for definition in iterable(definitions.as_ref(), "schema.definitions")? {
        validate_unique_field_names(&definition)?;
        let kind = get(&definition, "kind")?;
        if matches!(kind.as_ref(), Js::Str(units) if *units == self::units("ENUM")) {
            validate_unique_enum_values(&definition)?;
        }
    }
    Ok(())
}

fn validate_unique_field_names(definition: &Js) -> Result<(), String> {
    let mut seen: Vec<Js> = Vec::new();
    let fields = get(definition, "fields")?;
    for field in iterable(fields.as_ref(), "definition.fields")? {
        let name = get(&field, "name")?.into_owned();
        if seen.iter().any(|item| same_value_zero(item, &name)) {
            let _ = get(&field, "line")?;
            let _ = get(&field, "column")?;
            let definition_name = get(definition, "name")?;
            return Err(format!(
                "The field {} is defined twice in {}",
                display(&json_stringify(&name)),
                display(&json_stringify(definition_name.as_ref())),
            ));
        }
        seen.push(name);
    }
    Ok(())
}

fn validate_unique_enum_values(definition: &Js) -> Result<(), String> {
    let mut seen: Vec<Js> = Vec::new();
    let fields = get(definition, "fields")?;
    for field in iterable(fields.as_ref(), "definition.fields")? {
        let value = get(&field, "value")?.into_owned();
        if seen.iter().any(|item| same_value_zero(item, &value)) {
            let _ = get(&field, "line")?;
            let _ = get(&field, "column")?;
            let definition_name = get(definition, "name")?;
            return Err(format!(
                "The enum value {} is used twice in {}",
                display(&to_string16(&value)),
                display(&json_stringify(definition_name.as_ref())),
            ));
        }
        seen.push(value);
    }
    Ok(())
}

/// Port of `expectFieldNumber` (`packages/kiwi/src/schema-runtime/validate.ts:14`).
pub fn expect_field_number(
    schema: serde_json::Value,
    definition_name: String,
    field_name: String,
    expected_value: f64,
) -> Result<(), String> {
    let js = from_value(&schema);
    let field = find_field_js(&js, &definition_name, &field_name)?;
    let Some(field) = field.filter(truthy) else {
        return Err(format!("Missing field {definition_name}.{field_name}"));
    };
    let value = get(&field, "value")?.into_owned();
    if !strict_num_equals(&value, expected_value) {
        return Err(format!(
            "Expected {definition_name}.{field_name} to use field {}, got {}",
            js::number_to_string(expected_value),
            display(&to_string16(&value)),
        ));
    }
    Ok(())
}

/// Port of `expectEnumValue` (`packages/kiwi/src/schema-runtime/validate.ts:31`).
pub fn expect_enum_value(
    schema: serde_json::Value,
    enum_name: String,
    member_name: String,
    expected_value: f64,
) -> Result<(), String> {
    let js = from_value(&schema);
    let definition = find_definition_js(&js, &enum_name)?;
    let Some(definition) = definition.filter(truthy) else {
        return Err(format!("Missing enum {enum_name}"));
    };
    let kind = get(&definition, "kind")?.into_owned();
    if !matches!(kind, Js::Str(ref units) if *units == self::units("ENUM")) {
        return Err(format!(
            "{enum_name} is a {}, not an enum",
            display(&to_string16(&kind))
        ));
    }
    let fields = get(&definition, "fields")?;
    let Some(member_index) = find_by_name(fields.as_ref(), &member_name, "definition.fields")?
    else {
        return Err(format!("Missing enum member {enum_name}.{member_name}"));
    };
    let field = get_index(fields.as_ref(), member_index)?.into_owned();
    let value = get(&field, "value")?.into_owned();
    if !strict_num_equals(&value, expected_value) {
        return Err(format!(
            "Expected {enum_name}.{member_name} to use value {}, got {}",
            js::number_to_string(expected_value),
            display(&to_string16(&value)),
        ));
    }
    Ok(())
}

// ---------------------------------------------------------------------------------------------
// Text schema parser (`parser.ts`)

struct Token {
    text: String,
    line: i64,
    column: i64,
}

struct Field {
    name: String,
    line: i64,
    column: i64,
    field_type: Option<String>,
    is_array: bool,
    is_deprecated: bool,
    value: i64,
}

struct Definition {
    name: String,
    line: i64,
    column: i64,
    kind: &'static str,
    fields: Vec<Field>,
}

fn is_word(c: Option<&char>) -> bool {
    c.is_some_and(|c| c.is_ascii_alphanumeric() || *c == '_')
}

/// Where the tokenizer's regex, tried at `q`, ends its match; its alternatives in order:
/// `(?:-|\b)\d+\b`, `[=;{}]`, `\[\]`, `\[deprecated\]`, `\b[A-Za-z_][A-Za-z0-9_]*\b`, `\/\/.*`,
/// `\s+`. `\b`, `\d` and `\w` are ASCII-only (no `u` flag).
fn match_at(s: &[char], q: usize) -> Option<usize> {
    let at = |i: usize| s.get(i);
    let boundary = |i: usize| is_word(i.checked_sub(1).and_then(|p| s.get(p))) != is_word(s.get(i));
    let digits_from = |i: usize| {
        s[i.min(s.len())..]
            .iter()
            .take_while(|c| c.is_ascii_digit())
            .count()
    };
    let number_from = |i: usize| {
        let k = digits_from(i);
        (k > 0 && !is_word(at(i + k))).then_some(i + k)
    };
    if at(q) == Some(&'-')
        && let Some(end) = number_from(q + 1)
    {
        return Some(end);
    }
    if boundary(q)
        && let Some(end) = number_from(q)
    {
        return Some(end);
    }
    let rest = &s[q..];
    if matches!(at(q), Some('=' | ';' | '{' | '}')) {
        return Some(q + 1);
    }
    if rest.starts_with(&['[', ']']) {
        return Some(q + 2);
    }
    let deprecated: Vec<char> = "[deprecated]".chars().collect();
    if rest.starts_with(&deprecated) {
        return Some(q + deprecated.len());
    }
    if boundary(q) && at(q).is_some_and(|c| c.is_ascii_alphabetic() || *c == '_') {
        return Some(q + rest.iter().take_while(|c| is_word(Some(*c))).count());
    }
    if rest.starts_with(&['/', '/']) {
        let line_end = |c: &&char| !matches!(**c, '\n' | '\r' | '\u{2028}' | '\u{2029}');
        return Some(q + rest.iter().take_while(line_end).count());
    }
    let spaces = rest.iter().take_while(|c| is_js_space(**c)).count();
    (spaces > 0).then_some(q + spaces)
}

/// `text.split(regex)`: unmatched text and matches, alternating.
fn split_parts(s: &[char]) -> Vec<String> {
    let mut parts = Vec::new();
    let (mut p, mut q) = (0, 0);
    while q < s.len() {
        match match_at(s, q) {
            Some(e) if e != p => {
                parts.push(s[p..q].iter().collect());
                parts.push(s[q..e].iter().collect());
                p = e;
                q = p;
            }
            _ => q += 1,
        }
    }
    parts.push(s[p..].iter().collect());
    parts
}

fn tokenize(text: &str) -> Result<Vec<Token>, String> {
    let chars: Vec<char> = text.chars().collect();
    let mut tokens = Vec::new();
    let (mut line, mut column) = (0_i64, 0_i64);
    for (i, part) in split_parts(&chars).iter().enumerate() {
        if i & 1 == 1 {
            let skipped = part.starts_with("//") || part.chars().last().is_some_and(is_js_space);
            if !skipped {
                tokens.push(Token {
                    text: part.clone(),
                    line: line + 1,
                    column: column + 1,
                });
            }
        } else if !part.is_empty() {
            return Err(format!("Syntax error {}", quoted(part)));
        }
        let lines: Vec<&str> = part.split('\n').collect();
        if lines.len() > 1 {
            column = 0;
        }
        line += lines.len() as i64 - 1;
        let last = lines.last().map_or(0, |l| l.encode_utf16().count());
        column += last as i64;
    }
    tokens.push(Token {
        text: String::new(),
        line,
        column,
    });
    Ok(tokens)
}

fn is_identifier(t: &str) -> bool {
    let mut chars = t.chars();
    chars
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

fn is_integer(t: &str) -> bool {
    let digits = t.strip_prefix('-').unwrap_or(t);
    !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit())
}

struct Parser {
    tokens: Vec<Token>,
    index: usize,
}

impl Parser {
    fn current(&self) -> Result<&Token, String> {
        self.tokens.get(self.index).ok_or_else(|| {
            "TypeError: Cannot read properties of undefined (reading 'text')".to_owned()
        })
    }

    fn eat(&mut self, test: impl Fn(&str) -> bool) -> Result<bool, String> {
        if test(&self.current()?.text) {
            self.index += 1;
            return Ok(true);
        }
        Ok(false)
    }

    fn expect_token(&mut self, test: impl Fn(&str) -> bool, expected: &str) -> Result<(), String> {
        if !self.eat(test)? {
            let token = self.current()?;
            return Err(format!(
                "Expected {expected} but found {}",
                quoted(&token.text)
            ));
        }
        Ok(())
    }

    fn take(&self) -> Result<(String, i64, i64), String> {
        let t = self.current()?;
        Ok((t.text.clone(), t.line, t.column))
    }

    fn parse(mut self) -> Result<(Option<String>, Vec<Definition>), String> {
        let mut definitions = Vec::new();
        let mut package = None;
        if self.eat(|t| t == "package")? {
            package = Some(self.current()?.text.clone());
            self.expect_token(is_identifier, "identifier")?;
            self.expect_token(|t| t == ";", "\";\"")?;
        }
        while self.index < self.tokens.len() && !self.eat(str::is_empty)? {
            let kind = if self.eat(|t| t == "enum")? {
                "ENUM"
            } else if self.eat(|t| t == "struct")? {
                "STRUCT"
            } else if self.eat(|t| t == "message")? {
                "MESSAGE"
            } else {
                let token = self.current()?;
                return Err(format!("Unexpected token {}", quoted(&token.text)));
            };
            let (name, line, column) = self.take()?;
            self.expect_token(is_identifier, "identifier")?;
            self.expect_token(|t| t == "{", "\"{\"")?;

            let mut fields: Vec<Field> = Vec::new();
            while !self.eat(|t| t == "}")? {
                let mut field_type = None;
                let mut is_array = false;
                if kind != "ENUM" {
                    field_type = Some(self.current()?.text.clone());
                    self.expect_token(is_identifier, "identifier")?;
                    is_array = self.eat(|t| t == "[]")?;
                }
                let (field_name, field_line, field_column) = self.take()?;
                self.expect_token(is_identifier, "identifier")?;

                let mut value = None;
                if kind != "STRUCT" {
                    self.expect_token(|t| t == "=", "\"=\"")?;
                    let (text, _, _) = self.take()?;
                    self.expect_token(is_integer, "integer")?;
                    let n = to_int32(text.parse::<f64>().unwrap_or(f64::NAN));
                    if n.to_string() != text {
                        return Err(format!("Invalid integer {}", quoted(&text)));
                    }
                    value = Some(i64::from(n));
                }

                let is_deprecated = self.eat(|t| t == "[deprecated]")?;
                if is_deprecated && kind != "MESSAGE" {
                    return Err("Cannot deprecate this field".to_owned());
                }
                self.expect_token(|t| t == ";", "\";\"")?;
                let next = fields.len() as i64 + 1;
                fields.push(Field {
                    name: field_name,
                    line: field_line,
                    column: field_column,
                    field_type,
                    is_array,
                    is_deprecated,
                    value: value.unwrap_or(next),
                });
            }
            definitions.push(Definition {
                name,
                line,
                column,
                kind,
                fields,
            });
        }
        Ok((package, definitions))
    }
}

fn verify(definitions: &[Definition]) -> Result<(), String> {
    let mut defined: Vec<&str> = NATIVE_TYPES.to_vec();
    let mut by_name: HashMap<&str, &Definition> = HashMap::new();
    for definition in definitions {
        let name = definition.name.as_str();
        if defined.contains(&name) {
            return Err(format!("The type {} is defined twice", quoted(name)));
        }
        if RESERVED_NAMES.contains(&name) {
            return Err(format!("The type name {} is reserved", quoted(name)));
        }
        defined.push(name);
        by_name.insert(name, definition);
    }

    for definition in definitions {
        if definition.kind == "ENUM" || definition.fields.is_empty() {
            continue;
        }
        for field in &definition.fields {
            let field_type = field.field_type.as_deref().unwrap_or_default();
            if !defined.contains(&field_type) {
                return Err(format!(
                    "The type {} is not defined for field {}",
                    quoted(field_type),
                    quoted(&field.name)
                ));
            }
        }
        let mut values = Vec::new();
        for field in &definition.fields {
            if values.contains(&field.value) {
                return Err(format!(
                    "The id for field {} is used twice",
                    quoted(&field.name)
                ));
            }
            if field.value <= 0 {
                return Err(format!(
                    "The id for field {} must be positive",
                    quoted(&field.name)
                ));
            }
            values.push(field.value);
        }
    }

    // Structs must not contain themselves. The original recurses; this keeps its frames on a
    // stack: each is a struct and the index of its next field to look at.
    let mut state: HashMap<&str, u8> = HashMap::new();
    for root in definitions {
        let mut stack: Vec<(&Definition, usize)> = Vec::new();
        enter(&root.name, &by_name, &mut state, &mut stack)?;
        while let Some((definition, next)) = stack.pop() {
            let field = definition.fields[next..]
                .iter()
                .enumerate()
                .find(|(_, f)| !f.is_array);
            match field {
                Some((offset, f)) => {
                    stack.push((definition, next + offset + 1));
                    if stack.len() >= STACK_LIMIT {
                        return Err("RangeError: Maximum call stack size exceeded".to_owned());
                    }
                    let field_type = f.field_type.as_deref().unwrap_or_default();
                    enter(field_type, &by_name, &mut state, &mut stack)?;
                }
                None if definition.name != PROTO => {
                    state.insert(&definition.name, 2);
                }
                None => {}
            }
        }
    }
    Ok(())
}

/// The start of `check(name)`: refuses a struct already being checked, and pushes a frame for
/// one not checked yet.
fn enter<'a>(
    name: &str,
    by_name: &HashMap<&str, &'a Definition>,
    state: &mut HashMap<&'a str, u8>,
    stack: &mut Vec<(&'a Definition, usize)>,
) -> Result<(), String> {
    let Some(definition) = by_name.get(name).copied() else {
        return Ok(());
    };
    if definition.kind != "STRUCT" {
        return Ok(());
    }
    match state.get(name) {
        Some(1) => Err(format!(
            "Recursive nesting of {} is not allowed",
            quoted(name)
        )),
        Some(2) => Ok(()),
        _ => {
            if name != PROTO {
                state.insert(&definition.name, 1);
            }
            stack.push((definition, 0));
            Ok(())
        }
    }
}

/// Port of `parseSchema` (`packages/kiwi/src/schema-runtime/parser.ts:283`).
pub fn parse_schema(text: String) -> Result<serde_json::Value, String> {
    let tokens = tokenize(&text)?;
    let (package, definitions) = Parser { tokens, index: 0 }.parse()?;
    verify(&definitions)?;
    let definitions: Vec<Value> = definitions
        .iter()
        .map(|d| {
            let fields: Vec<Value> = d
                .fields
                .iter()
                .map(|f| {
                    json!({
                        "name": f.name,
                        "line": f.line,
                        "column": f.column,
                        "type": f.field_type,
                        "isArray": f.is_array,
                        "isDeprecated": f.is_deprecated,
                        "value": f.value,
                    })
                })
                .collect();
            json!({
                "name": d.name,
                "line": d.line,
                "column": d.column,
                "kind": d.kind,
                "fields": fields,
            })
        })
        .collect();
    Ok(json!({ "package": package, "definitions": definitions }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bytes(v: &Value) -> Vec<u64> {
        v["$bytes"]
            .as_array()
            .map(|a| a.iter().filter_map(Value::as_u64).collect())
            .unwrap_or_default()
    }

    #[test]
    fn parses_and_encodes_a_message() {
        let schema = parse_schema("message A { int x = 1; }".to_owned());
        let schema = schema.unwrap_or(Value::Null);
        assert_eq!(schema["definitions"][0]["fields"][0]["column"], 17);
        let encoded = encode_binary_schema(schema).unwrap_or(Value::Null);
        assert_eq!(bytes(&encoded), [1, 65, 0, 2, 1, 120, 0, 5, 0, 1]);
    }

    #[test]
    fn struct_fields_count_up_and_references_resolve() {
        let text = "package p; struct P { float x; float y; } message M { P[] ps = 3; }";
        let schema = parse_schema(text.to_owned()).unwrap_or(Value::Null);
        assert_eq!(schema["package"], "p");
        assert_eq!(schema["definitions"][0]["fields"][1]["value"], 2);
        let encoded = bytes(&encode_binary_schema(schema).unwrap_or(Value::Null));
        // `P` is definition 0, written as zigzag 0; `ps` is an array.
        assert_eq!(&encoded[encoded.len() - 3..], [0, 1, 3]);
    }

    #[test]
    fn reports_parse_errors_as_the_original() {
        let err = |t: &str| parse_schema(t.to_owned()).err().unwrap_or_default();
        assert_eq!(err("straße"), "Syntax error \"ß\"");
        assert_eq!(err("x"), "Unexpected token \"x\"");
        assert_eq!(err("message A { int x = 01; }"), "Invalid integer \"01\"");
        assert_eq!(
            err("enum E { A = 1 [deprecated]; }"),
            "Cannot deprecate this field"
        );
        assert_eq!(
            err("struct S { S s; }"),
            "Recursive nesting of \"S\" is not allowed"
        );
        assert_eq!(
            err("struct S { T t; }"),
            "The type \"T\" is not defined for field \"t\""
        );
        assert_eq!(
            err("message M { int a = 0; }"),
            "The id for field \"a\" must be positive"
        );
        assert_eq!(err("enum int {}"), "The type \"int\" is defined twice");
        assert_eq!(
            err("enum package {}"),
            "The type name \"package\" is reserved"
        );
        assert_eq!(
            err("struct __proto__ { __proto__ p; }"),
            "RangeError: Maximum call stack size exceeded"
        );
    }

    #[test]
    fn malformed_schemas_fail_where_javascript_does() {
        let enc = |v: Value| encode_binary_schema(v).err().unwrap_or_default();
        assert_eq!(
            enc(json!(null)),
            "TypeError: Cannot read properties of null (reading 'definitions')"
        );
        assert_eq!(
            enc(json!(["a", 1])),
            "TypeError: Cannot read properties of undefined (reading 'length')"
        );
        let one_null_field =
            json!({"definitions": [{"name": "A", "kind": "ENUM", "fields": [null]}]});
        assert_eq!(
            enc(one_null_field),
            "TypeError: Cannot read properties of null (reading 'type')"
        );
        // A number has no length, so it is written as an empty string.
        let encoded = encode_binary_schema(json!({"definitions": [{"name": 5, "fields": []}]}));
        assert_eq!(bytes(&encoded.unwrap_or(Value::Null)), [1, 0, 255, 0]);
    }

    #[test]
    fn lookups_return_the_argument_values() {
        let schema = json!({"definitions": [{"name": "A", "fields": [{"name": "x", "line": {"$num": "NaN"}}]}]});
        let field = find_field(schema.clone(), "A".to_owned(), "x".to_owned());
        assert_eq!(
            field.ok().flatten(),
            Some(json!({"name": "x", "line": {"$num": "NaN"}}))
        );
        assert_eq!(find_definition(schema, "B".to_owned()).ok().flatten(), None);
        let err = find_definition(json!({"a": "b"}), "A".to_owned())
            .err()
            .unwrap_or_default();
        assert_eq!(
            err,
            "TypeError: Cannot read properties of undefined (reading 'find')"
        );
    }

    #[test]
    fn numbers_convert_as_javascript() {
        assert_eq!(string_to_number(&units(" 0x1F ")), 31.0);
        assert!(string_to_number(&units("inf")).is_nan());
        assert_eq!(string_to_number(&units("-.5e1")), -5.0);
        assert_eq!(string_to_number(&units("")), 0.0);
        assert_eq!(quoted("a\"\n\u{1}"), "\"a\\\"\\n\\u0001\"");
    }
}
