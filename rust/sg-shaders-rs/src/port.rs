//! The Rust port of `packages/scene-graph/src/shaders/`.
//!
//! JavaScript semantics the port keeps: `\s` and `trim()` use ECMAScript white space (which
//! includes U+FEFF, unlike Rust's `char::is_whitespace`), `\w` is ASCII (`u` flag without `i`),
//! `Number(string)` follows `StringToNumber`, and `Math.min`/`Math.max` propagate NaN and order
//! signed zeros.

#![forbid(unsafe_code)]

use std::collections::HashSet;
use std::sync::LazyLock;

use regex::Regex;
use serde_json::{Map, Value, json};
use sg_shaders::SHADER_SOURCE_MAX_BYTES;

use crate::js;

const SHADER_MAX_UNIFORMS: usize = 16;
const SHADER_MAX_UNIFORM_FLOATS: u32 = 64;

/// ECMAScript `WhiteSpace` and `LineTerminator`, the set `\s` and `trim()` use.
const JS_SPACE: &str = r"\t\n\x0B\x0C\r \x{A0}\x{1680}\x{2000}-\x{200A}\x{2028}\x{2029}\x{202F}\x{205F}\x{3000}\x{FEFF}";

static DECLARATION: LazyLock<Option<Regex>> = LazyLock::new(|| {
    let s = format!("[{JS_SPACE}]");
    let pattern = format!(
        r"^{s}*uniform{s}+(?:(?:highp|mediump|lowp){s}+)?([A-Za-z_][A-Za-z0-9_]*){s}+([A-Za-z_][A-Za-z0-9_]*){s}*(\[[^\]]*\])?{s}*;"
    );
    Regex::new(&pattern).ok()
});

fn is_js_space(c: char) -> bool {
    matches!(
        c,
        '\t' | '\n' | '\u{0B}' | '\u{0C}' | '\r' | ' ' | '\u{A0}' | '\u{1680}' | '\u{2000}'
            ..='\u{200A}'
                | '\u{2028}'
                | '\u{2029}'
                | '\u{202F}'
                | '\u{205F}'
                | '\u{3000}'
                | '\u{FEFF}'
    )
}

fn js_trim(s: &str) -> &str {
    s.trim_matches(is_js_space)
}

fn is_word(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

fn components_of(ty: &str) -> Option<u32> {
    Some(match ty {
        "float" | "int" | "bool" => 1,
        "vec2" | "ivec2" | "bvec2" => 2,
        "vec3" | "ivec3" | "bvec3" => 3,
        "vec4" | "ivec4" | "bvec4" | "mat2" => 4,
        "mat3" => 9,
        "mat4" => 16,
        "sampler2D" => 0,
        _ => return None,
    })
}

/// The automatic input `name` names and `AUTOMATIC_TYPES[name]`, for the own keys of that table.
fn automatic_type(name: &str) -> Option<(&'static str, &'static str)> {
    Some(match name {
        "resolution" => ("resolution", "vec2"),
        "mouse" => ("mouse", "vec2"),
        "time" => ("time", "float"),
        "sdf" => ("sdf", "sampler2D"),
        "object" => ("object", "sampler2D"),
        _ => return None,
    })
}

/// `Object.prototype` names, which `name in AUTOMATIC_TYPES` finds: the value read is the
/// function or object the prototype holds, printed into the error as JS prints it.
const PROTOTYPE_KEYS: [&str; 12] = [
    "constructor",
    "__proto__",
    "toString",
    "valueOf",
    "hasOwnProperty",
    "isPrototypeOf",
    "propertyIsEnumerable",
    "toLocaleString",
    "__defineGetter__",
    "__defineSetter__",
    "__lookupGetter__",
    "__lookupSetter__",
];

fn prototype_expected(name: &str) -> Option<String> {
    match name {
        "__proto__" => Some("[object Object]".into()),
        "constructor" => Some("function Object() { [native code] }".into()),
        name if PROTOTYPE_KEYS.contains(&name) => {
            Some(format!("function {name}() {{ [native code] }}"))
        }
        _ => None,
    }
}

fn kind_of(ty: &str) -> &'static str {
    if ty == "sampler2D" {
        "sampler"
    } else if matches!(ty, "bool" | "bvec2" | "bvec3" | "bvec4") {
        "boolean"
    } else if ty.starts_with("vec") || ty.starts_with("ivec") || ty.starts_with("bvec") {
        "vector"
    } else {
        "number"
    }
}

/// `/@(sdf|object)\b/.test(comment)`.
fn has_sampler_directive(comment: &str) -> bool {
    ["@sdf", "@object"].iter().any(|needle| {
        comment
            .match_indices(needle)
            .any(|(at, m)| !comment[at + m.len()..].chars().next().is_some_and(is_word))
    })
}

fn uniform_text(comment: &str) -> Vec<String> {
    let text = comment
        .strip_prefix("/**")
        .or_else(|| comment.strip_prefix("/*"))
        .unwrap_or(comment);
    let text = text.strip_suffix("*/").unwrap_or(text);
    text.split('\n')
        .map(|line| {
            let line = line.trim_start_matches(is_js_space);
            let line = line.strip_prefix('*').unwrap_or(line);
            js_trim(line).to_string()
        })
        .filter(|line| !line.is_empty())
        .collect()
}

fn unquote(value: &str) -> &str {
    let trimmed = js_trim(value);
    let mut chars = trimmed.chars();
    if let (Some(first), Some(last)) = (chars.next(), chars.next_back())
        && first == last
        && (first == '"' || first == '\'')
    {
        return &trimmed[1..trimmed.len() - 1];
    }
    trimmed
}

fn all_digits(s: &str, radix: u32) -> bool {
    !s.is_empty() && s.chars().all(|c| c.is_digit(radix))
}

/// Whether `s` is a `StrDecimalLiteral` without sign or `Infinity`.
fn is_decimal(s: &str) -> bool {
    let (mantissa, exponent) = match s.find(['e', 'E']) {
        Some(i) => (&s[..i], Some(&s[i + 1..])),
        None => (s, None),
    };
    if let Some(exp) = exponent {
        let exp = exp.strip_prefix(['+', '-']).unwrap_or(exp);
        if !all_digits(exp, 10) {
            return false;
        }
    }
    match mantissa.split_once('.') {
        Some((int, frac)) => {
            (int.is_empty() || all_digits(int, 10))
                && (frac.is_empty() || all_digits(frac, 10))
                && !(int.is_empty() && frac.is_empty())
        }
        None => all_digits(mantissa, 10),
    }
}

/// `Number('0x…')` for any digit count: the exact digits, then one rounding, as V8 converts.
fn radix_number(digits: &str, radix: u32) -> f64 {
    if digits.is_empty() {
        return f64::NAN;
    }
    // Little-endian limbs of nine decimal digits.
    let mut limbs: Vec<u64> = vec![0];
    for c in digits.chars() {
        let Some(digit) = c.to_digit(radix) else {
            return f64::NAN;
        };
        let mut carry = u64::from(digit);
        for limb in &mut limbs {
            let v = *limb * u64::from(radix) + carry;
            *limb = v % 1_000_000_000;
            carry = v / 1_000_000_000;
        }
        if carry > 0 {
            limbs.push(carry);
        }
    }
    let mut text = String::new();
    for (i, limb) in limbs.iter().rev().enumerate() {
        if i == 0 {
            text.push_str(&limb.to_string());
        } else {
            text.push_str(&format!("{limb:09}"));
        }
    }
    text.parse::<f64>().unwrap_or(f64::NAN)
}

/// JS `Number(string)`.
fn string_to_number(raw: &str) -> f64 {
    let s = js_trim(raw);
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
        if let Some(digits) = s.strip_prefix(prefix) {
            if !all_digits(digits, radix) {
                return f64::NAN;
            }
            return radix_number(digits, radix);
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
    if !is_decimal(body) {
        return f64::NAN;
    }
    body.parse::<f64>().map_or(f64::NAN, |n| sign * n)
}

/// `/^-?(?:\d+\.?\d*|\.\d+)(?:[eE][+-]?\d+)?$/u`.
fn is_plain_number(value: &str) -> bool {
    is_decimal(value.strip_prefix('-').unwrap_or(value))
}

fn number_value(raw: &str) -> Option<f64> {
    let value = unquote(raw);
    if !is_plain_number(value) {
        return None;
    }
    let parsed = string_to_number(value);
    parsed.is_finite().then_some(parsed)
}

fn vector_value(raw: &str, components: u32) -> Option<Vec<f64>> {
    let values: Vec<f64> = unquote(raw)
        .split(|c: char| is_js_space(c) || c == ',')
        .filter(|value| !value.is_empty())
        .map(string_to_number)
        .collect();
    if values.len() != components as usize {
        return None;
    }
    values
        .iter()
        .all(|value| value.is_finite())
        .then_some(values)
}

/// JS `Math.min` of two finite numbers.
fn js_min(a: f64, b: f64) -> f64 {
    if a == b {
        if a.is_sign_negative() { a } else { b }
    } else {
        a.min(b)
    }
}

/// JS `Math.max` of two finite numbers.
fn js_max(a: f64, b: f64) -> f64 {
    if a == b {
        if a.is_sign_negative() { b } else { a }
    } else {
        a.max(b)
    }
}

struct Uniform {
    ty: String,
    kind: &'static str,
    components: u32,
    automatic: Option<&'static str>,
    min: Option<f64>,
    max: Option<f64>,
    /// Every field in JS insertion order.
    fields: Map<String, Value>,
}

impl Uniform {
    fn set(&mut self, key: &str, value: Value) {
        self.fields.insert(key.to_string(), value);
    }

    fn set_min(&mut self, value: f64) {
        self.min = Some(value);
        self.set("min", js::number(value));
    }

    fn set_max(&mut self, value: f64) {
        self.max = Some(value);
        self.set("max", js::number(value));
    }
}

fn default_for(uniform: &Uniform, raw: &str) -> Result<Value, String> {
    if uniform.kind == "sampler" {
        return Err("A sampler uniform cannot have a default".into());
    }
    if uniform.kind == "color" {
        let value = unquote(raw).to_lowercase();
        let hex = value.strip_prefix('#').unwrap_or("");
        let ok = value.starts_with('#')
            && matches!(hex.len(), 3 | 4 | 6 | 8)
            && hex.chars().all(|c| matches!(c, '0'..='9' | 'a'..='f'));
        return if ok {
            Ok(Value::String(value))
        } else {
            Err("A color default must be a hex color".into())
        };
    }
    if uniform.ty == "bool" {
        let value = unquote(raw).to_lowercase();
        return match value.as_str() {
            "true" | "1" => Ok(Value::Bool(true)),
            "false" | "0" => Ok(Value::Bool(false)),
            _ => Err("A boolean default must be true or false".into()),
        };
    }
    if uniform.components > 1 {
        return vector_value(raw, uniform.components)
            .map(|values| Value::Array(values.into_iter().map(js::number).collect()))
            .ok_or_else(|| {
                format!(
                    "A {} default needs {} numbers",
                    uniform.ty, uniform.components
                )
            });
    }
    number_value(raw)
        .map(js::number)
        .ok_or_else(|| format!("A {} default must be a number", uniform.ty))
}

/// `applyDirective`: `Ok(Some(automatic))`, `Ok(None)`, or the error that stops the uniform.
fn apply_directive(
    uniform: &mut Uniform,
    name: &str,
    rest: &str,
) -> Result<Option<&'static str>, String> {
    let text = js_trim(rest);
    if let Some(expected) = prototype_expected(name) {
        return Err(format!(
            "@{name} requires a {expected} uniform, not {}",
            uniform.ty
        ));
    }
    if let Some((automatic, expected)) = automatic_type(name) {
        if uniform.ty == expected {
            return Ok(Some(automatic));
        }
        return Err(format!(
            "@{name} requires a {expected} uniform, not {}",
            uniform.ty
        ));
    }
    match name {
        "color" => {
            uniform.kind = "color";
            uniform.set("kind", json!("color"));
        }
        "label" => uniform.set("label", Value::String(unquote(text).to_string())),
        "default" => {
            let value = default_for(uniform, text)?;
            uniform.set("default", value);
        }
        "min" | "max" => {
            let value = number_value(text).ok_or_else(|| format!("@{name} needs a number"))?;
            if name == "min" {
                uniform.set_min(value)
            } else {
                uniform.set_max(value)
            }
        }
        "range" => {
            let limits: Vec<&str> = text
                .split(|c: char| is_js_space(c) || c == ',')
                .filter(|s| !s.is_empty())
                .collect();
            let bad = || "@range needs a minimum and a maximum".to_string();
            if limits.len() != 2 {
                return Err(bad());
            }
            let (Some(low), Some(high)) = (number_value(limits[0]), number_value(limits[1])) else {
                return Err(bad());
            };
            uniform.set_min(js_min(low, high));
            uniform.set_max(js_max(low, high));
        }
        _ => {}
    }
    Ok(None)
}

/// `line.split(/(?=@[A-Za-z_])/u)`.
fn directive_chunks(line: &str) -> Vec<&str> {
    let bytes = line.as_bytes();
    let mut chunks = Vec::new();
    let mut start = 0;
    for q in 1..bytes.len() {
        if bytes[q] == b'@'
            && bytes
                .get(q + 1)
                .is_some_and(|b| b.is_ascii_alphabetic() || *b == b'_')
        {
            chunks.push(&line[start..q]);
            start = q;
        }
    }
    chunks.push(&line[start..]);
    chunks
}

fn apply_directives(uniform: &mut Uniform, comment: &str) -> Option<String> {
    for line in uniform_text(comment) {
        for chunk in directive_chunks(&line) {
            let Some(body) = chunk.strip_prefix('@') else {
                continue;
            };
            if !body.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_') {
                continue;
            }
            let end = body.find(|c: char| !is_word(c)).unwrap_or(body.len());
            match apply_directive(uniform, &body[..end], &body[end..]) {
                Err(error) => return Some(error),
                Ok(Some(automatic)) => {
                    uniform.automatic = Some(automatic);
                    uniform.set("automatic", json!(automatic));
                }
                Ok(None) => {}
            }
        }
    }
    None
}

fn read_uniform(
    caps: &regex::Captures<'_>,
    comment_above: &str,
    names: &mut HashSet<String>,
    fail: &mut dyn FnMut(String),
) -> Option<Uniform> {
    let ty = caps.get(1).map_or("", |m| m.as_str());
    let name = caps.get(2).map_or("", |m| m.as_str());
    if caps.get(3).is_some_and(|m| !m.as_str().is_empty()) {
        fail(format!("Array uniform {name} is not supported"));
        return None;
    }
    let Some(components) = components_of(ty) else {
        fail(format!("Unsupported uniform type {ty}"));
        return None;
    };
    if ty == "sampler2D" && !has_sampler_directive(comment_above) {
        fail(format!(
            "Sampler uniform {name} needs @sdf or @object; other textures are not supported"
        ));
        return None;
    }
    if names.contains(name) {
        fail(format!("Uniform {name} is declared more than once"));
        return None;
    }
    let kind = kind_of(ty);
    let mut fields = Map::new();
    fields.insert("name".into(), json!(name));
    fields.insert("type".into(), json!(ty));
    fields.insert("kind".into(), json!(kind));
    fields.insert("components".into(), json!(components));
    let mut uniform = Uniform {
        ty: ty.to_string(),
        kind,
        components,
        automatic: None,
        min: None,
        max: None,
        fields,
    };
    if let Some(error) = apply_directives(&mut uniform, comment_above) {
        fail(error);
        return None;
    }
    if uniform.kind == "sampler"
        && uniform
            .automatic
            .is_some_and(|a| a != "sdf" && a != "object")
    {
        fail(format!(
            "Sampler uniform {name} can only be an SDF or an object"
        ));
        return None;
    }
    if let (Some(min), Some(max)) = (uniform.min, uniform.max)
        && min > max
    {
        uniform.set_min(max);
        uniform.set_max(min);
    }
    names.insert(name.to_string());
    Some(uniform)
}

fn result(uniforms: &[Uniform], error: Option<String>) -> Value {
    let list: Vec<Value> = uniforms
        .iter()
        .map(|u| Value::Object(u.fields.clone()))
        .collect();
    json!({ "uniforms": list, "error": error })
}

/// Port of `parseShaderUniforms` (`packages/scene-graph/src/shaders/directives.ts:273`).
pub fn parse_shader_uniforms(source: String) -> Result<serde_json::Value, String> {
    let bytes = source.len();
    if bytes > SHADER_SOURCE_MAX_BYTES {
        let error =
            format!("Shader source is {bytes} bytes; the limit is {SHADER_SOURCE_MAX_BYTES}");
        return Ok(result(&[], Some(error)));
    }

    let mut uniforms: Vec<Uniform> = Vec::new();
    let mut names = HashSet::new();
    let mut failure: Option<String> = None;
    let mut fail = |message: String| {
        failure.get_or_insert(message);
    };

    let lines: Vec<&str> = source.split('\n').collect();
    let mut comment: Option<String> = None;
    let mut comment_end: isize = -1;
    let mut in_comment = false;
    let mut comment_start = String::new();
    for (index, line) in lines.iter().enumerate() {
        let index = index as isize;
        if in_comment {
            match line.find("*/") {
                None => {
                    comment_start.push_str(line);
                    comment_start.push('\n');
                }
                Some(end) => {
                    comment_start.push_str(&line[..end]);
                    comment = Some(std::mem::take(&mut comment_start));
                    comment_end = index;
                    in_comment = false;
                }
            }
            continue;
        }
        if let Some(start) = line.find("/*") {
            match line[start + 2..].find("*/").map(|i| i + start + 2) {
                None => {
                    in_comment = true;
                    comment_start = format!("{}\n", &line[start..]);
                }
                Some(end) => {
                    comment = Some(line[start..end + 2].to_string());
                    comment_end = index;
                }
            }
            continue;
        }
        if js_trim(line).is_empty() {
            continue;
        }

        let Some(caps) = DECLARATION.as_ref().and_then(|re| re.captures(line)) else {
            comment = None;
            comment_end = -1;
            if line.trim_start_matches(is_js_space).starts_with("uniform") {
                fail(format!(
                    "Cannot read uniform declaration: {}",
                    js_trim(line)
                ));
            }
            continue;
        };

        let comment_above = match &comment {
            Some(text) if comment_end == index - 1 => text.clone(),
            _ => String::new(),
        };
        comment = None;
        comment_end = -1;

        if let Some(uniform) = read_uniform(&caps, &comment_above, &mut names, &mut fail) {
            uniforms.push(uniform);
        }
    }

    if let Some(message) = failure {
        return Ok(result(&uniforms, Some(message)));
    }
    if uniforms.len() > SHADER_MAX_UNIFORMS {
        let error = format!(
            "Shader declares {} uniforms; the limit is {SHADER_MAX_UNIFORMS}",
            uniforms.len()
        );
        return Ok(result(&uniforms, Some(error)));
    }
    let floats: u32 = uniforms.iter().map(|u| u.components).sum();
    if floats > SHADER_MAX_UNIFORM_FLOATS {
        let error = format!(
            "Shader uniforms take {floats} floats; the limit is {SHADER_MAX_UNIFORM_FLOATS}"
        );
        return Ok(result(&uniforms, Some(error)));
    }
    if uniforms
        .iter()
        .filter(|u| u.automatic == Some("sdf"))
        .count()
        > 1
    {
        return Ok(result(
            &uniforms,
            Some("A shader can have only one @sdf uniform".into()),
        ));
    }
    let samplers: Vec<&Uniform> = uniforms.iter().filter(|u| u.kind == "sampler").collect();
    if samplers
        .iter()
        .filter(|u| u.automatic == Some("object"))
        .count()
        > 1
    {
        return Ok(result(
            &uniforms,
            Some("A shader can have only one @object uniform".into()),
        ));
    }
    let object_at = samplers.iter().position(|u| u.automatic == Some("object"));
    if object_at.is_some_and(|at| at > 0) {
        let error = "An @object uniform must be the first sampler a shader declares";
        return Ok(result(&uniforms, Some(error.into())));
    }
    Ok(result(&uniforms, None))
}

/// Port of `shaderSourceKey` (`packages/scene-graph/src/shaders/model.ts:111`).
pub fn shader_source_key(source: String) -> Result<String, String> {
    Ok(sg_shaders::shader_source_key(&source))
}

/// JS `ToNumber` of a value that crossed as JSON.
fn to_number(value: Option<&Value>) -> f64 {
    let Some(value) = value else { return f64::NAN };
    if js::is_undefined(value) {
        return f64::NAN;
    }
    if let Some(n) = js::as_number(value) {
        return n;
    }
    match value {
        Value::Null => 0.0,
        Value::Bool(b) => f64::from(u8::from(*b)),
        Value::String(s) => string_to_number(s),
        Value::Array(items) => match items.as_slice() {
            [] => 0.0,
            [only] => match only {
                Value::Null => 0.0,
                Value::Array(_) | Value::String(_) | Value::Number(_) | Value::Bool(_) => {
                    string_to_number(&array_join(items))
                }
                _ => f64::NAN,
            },
            _ => f64::NAN,
        },
        _ => f64::NAN,
    }
}

/// `String(array)` for arrays of primitives and nested arrays.
fn array_join(items: &[Value]) -> String {
    items
        .iter()
        .map(|item| match item {
            Value::Null => String::new(),
            Value::Bool(b) => b.to_string(),
            Value::String(s) => s.clone(),
            Value::Array(inner) => array_join(inner),
            other => {
                js::as_number(other).map_or_else(|| "[object Object]".into(), js::number_to_string)
            }
        })
        .collect::<Vec<_>>()
        .join(",")
}

/// JS `Math.max` / `Math.min` over numbers: NaN wins, then signed zeros are ordered.
fn js_extreme(values: &[f64], max: bool) -> f64 {
    let mut out = if max {
        f64::NEG_INFINITY
    } else {
        f64::INFINITY
    };
    for &v in values {
        if v.is_nan() {
            return f64::NAN;
        }
        out = if max { js_max(out, v) } else { js_min(out, v) };
    }
    out
}

/// `rgba[i]` for a plain JS ArrayLike value: an array, a byte marker, or an object with indexes.
fn rgba_at(rgba: &Value, index: usize) -> Value {
    match rgba {
        Value::Array(items) => items.get(index).cloned().unwrap_or_else(js::undefined),
        Value::Object(o) => {
            if let Some(Value::Array(bytes)) = o.get("$bytes") {
                bytes.get(index).cloned().unwrap_or_else(js::undefined)
            } else {
                o.get(&index.to_string())
                    .cloned()
                    .unwrap_or_else(js::undefined)
            }
        }
        _ => js::undefined(),
    }
}

/// Port of `shaderFrameEncoding` (`packages/scene-graph/src/shaders/still.ts:36`): JPEG when
/// every alpha is opaque, PNG otherwise.
pub fn shader_frame_encoding(rgba: Value) -> Result<serde_json::Value, String> {
    let length = match &rgba {
        Value::Null => {
            return Err("TypeError: Cannot read properties of null (reading 'length')".into());
        }
        Value::Array(items) => items.len() as f64,
        Value::String(text) => text.encode_utf16().count() as f64,
        Value::Object(o) => {
            if let Some(Value::Array(bytes)) = o.get("$bytes") {
                bytes.len() as f64
            } else if js::is_undefined(&rgba) {
                return Err(
                    "TypeError: Cannot read properties of undefined (reading 'length')".into(),
                );
            } else {
                o.get("length").map_or(0.0, |value| match value {
                    Value::Number(n) => n.as_f64().unwrap_or(f64::NAN),
                    Value::String(s) => s.trim().parse::<f64>().unwrap_or(f64::NAN),
                    Value::Bool(b) => f64::from(u8::from(*b)),
                    _ => f64::NAN,
                })
            }
        }
        _ => 0.0,
    };
    let mut alpha = 3.0;
    while alpha < length {
        let value = rgba_at(&rgba, alpha as usize);
        let opaque = matches!(&value, Value::Number(n) if n.as_f64() == Some(255.0));
        if !opaque {
            return Ok(json!({ "type": "image/png" }));
        }
        alpha += 4.0;
    }
    Ok(json!({ "type": "image/jpeg", "quality": 0.9 }))
}

/// Port of `shaderFramePixels` (`packages/scene-graph/src/shaders/still.ts:17`).
pub fn shader_frame_pixels(size: serde_json::Value) -> Result<serde_json::Value, String> {
    let get = |key: &str| -> Result<f64, String> {
        match &size {
            Value::Null => Err(format!(
                "TypeError: Cannot read properties of null (reading '{key}')"
            )),
            v if js::is_undefined(v) => Err(format!(
                "TypeError: Cannot read properties of undefined (reading '{key}')"
            )),
            Value::Object(map) if js::as_number(&size).is_none() => Ok(to_number(map.get(key))),
            _ => Ok(f64::NAN),
        }
    };
    let width = get("width")?;
    let height = get("height")?;
    let scale = js_extreme(
        &[2.0, 2048.0 / js_extreme(&[width, height, 1.0], true)],
        false,
    );
    Ok(json!({
        "width": js::number(js_extreme(&[1.0, js::math_round(width * scale)], true)),
        "height": js::number(js_extreme(&[1.0, js::math_round(height * scale)], true)),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_directives() {
        let out =
            parse_shader_uniforms("/** @range 10, 0 @label 'Steps' */\nuniform int u;".into());
        assert_eq!(
            out,
            Ok(
                json!({"uniforms": [{"name": "u", "type": "int", "kind": "number", "components": 1,
                "min": 0, "max": 10, "label": "Steps"}], "error": null})
            )
        );
    }

    #[test]
    fn numbers_follow_js() {
        assert_eq!(string_to_number("0x10"), 16.0);
        assert!(string_to_number("inf").is_nan());
        assert!(is_plain_number("1."));
        assert!(!is_plain_number("+1"));
        assert_eq!(number_value("\"-.5e1\""), Some(-5.0));
    }

    #[test]
    fn frame_pixels() {
        assert_eq!(
            shader_frame_pixels(json!({"width": 42, "height": 42})),
            Ok(json!({"width": 84, "height": 84}))
        );
        assert!(shader_frame_pixels(Value::Null).is_err());
        assert_eq!(
            shader_source_key(String::new()),
            Ok("da39a3ee5e6b4b0d3255bfef95601890afd80709".into())
        );
    }
}
