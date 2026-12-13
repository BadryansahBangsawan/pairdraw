//! The Rust port of `packages/fig/src/node-change/path/`.
//!
//! `encodePathCommandsBlob` reads its commands as JavaScript does: a coordinate is any value, and
//! the arithmetic on it follows JS coercion (`null` is 0, `-null` is -0, a string or array
//! coordinate is converted, and a quadratic's control point adds to a string current point by
//! concatenation). `bakeGlyphScale` walks a geometry blob as `transformGeometryBlob`
//! (`packages/scene-graph/src/copy.ts:167`) does.

#![forbid(unsafe_code)]

use serde_json::Value;

use crate::js;

const CMD_CLOSE: u8 = 0;
const CMD_MOVE_TO: u8 = 1;
const CMD_LINE_TO: u8 = 2;
const CMD_CUBIC_TO: u8 = 4;

/// The JavaScript values a coordinate can hold, as far as arithmetic tells them apart.
#[derive(Clone, Debug)]
enum Js {
    Undefined,
    Null,
    Bool(bool),
    Num(f64),
    Str(String),
    /// An object or array, by what `String(value)` prints for it.
    Obj(String),
    BigInt,
}

const BIGINT_MIX: &str = "TypeError: Cannot mix BigInt and other types, use explicit conversions";

impl Js {
    fn from_value(value: &Value) -> Js {
        match value {
            Value::Null => Js::Null,
            Value::Bool(b) => Js::Bool(*b),
            Value::Number(n) => Js::Num(n.as_f64().unwrap_or(f64::NAN)),
            Value::String(s) => Js::Str(s.clone()),
            Value::Array(items) => Js::Obj(array_string(items)),
            Value::Object(o) => {
                if js::is_undefined(value) {
                    Js::Undefined
                } else if let Some(n) = js::as_number(value) {
                    Js::Num(n)
                } else if o.len() == 1 && o.contains_key("$bigint") {
                    Js::BigInt
                } else if let Some(units) = js::string_units(value) {
                    Js::Str(String::from_utf16_lossy(&units))
                } else if let (1, Some(Value::Array(bytes))) = (o.len(), o.get("$bytes")) {
                    Js::Obj(array_string(bytes))
                } else {
                    Js::Obj("[object Object]".into())
                }
            }
        }
    }

    /// `value ?? 0`.
    fn or_zero(self) -> Js {
        match self {
            Js::Undefined | Js::Null => Js::Num(0.0),
            other => other,
        }
    }

    fn to_number(&self) -> Result<f64, String> {
        Ok(match self {
            Js::Undefined => f64::NAN,
            Js::Null => 0.0,
            Js::Bool(b) => f64::from(u8::from(*b)),
            Js::Num(n) => *n,
            Js::Str(s) | Js::Obj(s) => string_to_number(s),
            Js::BigInt => return Err(BIGINT_MIX.into()),
        })
    }

    /// `String(value)` for an array element (`null` and `undefined` print nothing).
    fn element_string(&self) -> String {
        match self {
            Js::Undefined | Js::Null => String::new(),
            Js::Bool(b) => b.to_string(),
            Js::Num(n) => js::number_to_string(*n),
            Js::Str(s) | Js::Obj(s) => s.clone(),
            Js::BigInt => String::new(),
        }
    }
}

fn array_string(items: &[Value]) -> String {
    items
        .iter()
        .map(|item| Js::from_value(item).element_string())
        .collect::<Vec<_>>()
        .join(",")
}

/// JS `StringToNumber`.
fn string_to_number(text: &str) -> f64 {
    let is_space = |c: char| {
        matches!(
            c,
            '\t' | '\n' | '\u{b}' | '\u{c}' | '\r' | ' ' | '\u{a0}' | '\u{1680}' | '\u{2000}'
                ..='\u{200a}'
                    | '\u{2028}'
                    | '\u{2029}'
                    | '\u{202f}'
                    | '\u{205f}'
                    | '\u{3000}'
                    | '\u{feff}'
        )
    };
    let s = text.trim_matches(is_space);
    if s.is_empty() {
        return 0.0;
    }
    match s {
        "Infinity" | "+Infinity" => return f64::INFINITY,
        "-Infinity" => return f64::NEG_INFINITY,
        _ => {}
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
            if digits.is_empty() || !digits.chars().all(|c| c.is_digit(radix)) {
                return f64::NAN;
            }
            return digits.chars().fold(0.0, |acc, c| {
                acc * f64::from(radix) + f64::from(c.to_digit(radix).unwrap_or(0))
            });
        }
    }
    let body = s.strip_prefix(['+', '-']).unwrap_or(s);
    let (mantissa, exponent) = match body.find(['e', 'E']) {
        Some(at) => (&body[..at], Some(&body[at + 1..])),
        None => (body, None),
    };
    let (int, frac) = mantissa.split_once('.').unwrap_or((mantissa, ""));
    let digits = |d: &str| d.chars().all(|c| c.is_ascii_digit());
    let mantissa_ok = digits(int) && digits(frac) && !(int.is_empty() && frac.is_empty());
    let exponent_ok = exponent.is_none_or(|e| {
        let e = e.strip_prefix(['+', '-']).unwrap_or(e);
        !e.is_empty() && digits(e)
    });
    if !mantissa_ok || !exponent_ok {
        return f64::NAN;
    }
    s.parse().unwrap_or(f64::NAN)
}

/// `a + n` where `n` is a number: a string or object on the left concatenates.
fn add(a: &Js, n: f64) -> Result<Js, String> {
    Ok(match a {
        Js::Str(s) | Js::Obj(s) => Js::Str(format!("{s}{}", js::number_to_string(n))),
        other => Js::Num(other.to_number()? + n),
    })
}

/// `-v`, keeping `undefined` (`negY`).
fn neg_y(v: Js) -> Result<Js, String> {
    Ok(match v {
        Js::Undefined => Js::Undefined,
        Js::BigInt => Js::BigInt,
        other => Js::Num(-other.to_number()?),
    })
}

fn push_f32(bytes: &mut Vec<u8>, value: f64) {
    bytes.extend_from_slice(&(value as f32).to_le_bytes());
}

/// A command's property: only plain objects have any.
fn prop(command: &Value, key: &str) -> Js {
    match command {
        Value::Object(o) if js::as_number(command).is_none() && !js::is_undefined(command) => {
            o.get(key).map_or(Js::Undefined, Js::from_value)
        }
        _ => Js::Undefined,
    }
}

fn command_type(command: &Value) -> Result<Option<&str>, String> {
    match command {
        Value::Null => Err("TypeError: Cannot read properties of null (reading 'type')".into()),
        _ if js::is_undefined(command) => {
            Err("TypeError: Cannot read properties of undefined (reading 'type')".into())
        }
        Value::Object(o) if js::as_number(command).is_none() => {
            Ok(o.get("type").and_then(Value::as_str))
        }
        _ => Ok(None),
    }
}

/// Port of `encodePathCommandsBlob` (`packages/fig/src/node-change/path/commands.ts:32`).
pub fn encode_path_commands_blob(commands: Value, scale: Value) -> Result<Value, String> {
    // `commands.reduce(...)` reads the array; anything else throws V8's message first.
    let commands = match commands {
        Value::Array(items) => items,
        Value::Null => {
            return Err("TypeError: Cannot read properties of null (reading 'reduce')".into());
        }
        value if js::is_undefined(&value) => {
            return Err("TypeError: Cannot read properties of undefined (reading 'reduce')".into());
        }
        _ => return Err("TypeError: commands.reduce is not a function".into()),
    };
    let scale = match Js::from_value(&scale) {
        Js::Undefined => Js::Num(1.0),
        other => other,
    };
    let mut length = 0;
    for command in &commands {
        length += match command_type(command)? {
            Some("M" | "L") => 9,
            Some("C" | "Q") => 25,
            Some("Z") => 1,
            _ => 0,
        };
    }
    let mut bytes = Vec::with_capacity(length);
    let push = |bytes: &mut Vec<u8>, value: Js| -> Result<(), String> {
        let value = value.or_zero();
        if matches!(value, Js::BigInt) || matches!(scale, Js::BigInt) {
            return Err(BIGINT_MIX.into());
        }
        push_f32(bytes, value.to_number()? / scale.to_number()?);
        Ok(())
    };
    let mut cur_x = Js::Num(0.0);
    let mut cur_y = Js::Num(0.0);
    for command in &commands {
        let p = |key: &str| prop(command, key);
        match command_type(command)? {
            Some(kind @ ("M" | "L")) => {
                bytes.push(if kind == "M" {
                    CMD_MOVE_TO
                } else {
                    CMD_LINE_TO
                });
                push(&mut bytes, p("x"))?;
                push(&mut bytes, neg_y(p("y"))?)?;
                cur_x = p("x").or_zero();
                cur_y = p("y").or_zero();
            }
            Some("C") => {
                bytes.push(CMD_CUBIC_TO);
                for (x, y) in [("x1", "y1"), ("x2", "y2"), ("x", "y")] {
                    push(&mut bytes, p(x))?;
                    push(&mut bytes, neg_y(p(y))?)?;
                }
                cur_x = p("x").or_zero();
                cur_y = p("y").or_zero();
            }
            Some("Q") => {
                let (qx1, qy1) = (p("x1").or_zero(), p("y1").or_zero());
                let (qx, qy) = (p("x").or_zero(), p("y").or_zero());
                let third = |to: &Js, from: &Js| -> Result<f64, String> {
                    Ok((2.0 / 3.0) * (to.to_number()? - from.to_number()?))
                };
                bytes.push(CMD_CUBIC_TO);
                push(&mut bytes, add(&cur_x, third(&qx1, &cur_x)?)?)?;
                push(&mut bytes, neg_y(add(&cur_y, third(&qy1, &cur_y)?)?)?)?;
                push(&mut bytes, add(&qx, third(&qx1, &qx)?)?)?;
                push(&mut bytes, neg_y(add(&qy, third(&qy1, &qy)?)?)?)?;
                push(&mut bytes, qx.clone())?;
                push(&mut bytes, neg_y(qy.clone())?)?;
                cur_x = qx;
                cur_y = qy;
            }
            Some("Z") => bytes.push(CMD_CLOSE),
            _ => {}
        }
    }
    Ok(serde_json::json!({ "$bytes": bytes }))
}

/// The bytes of a `Uint8Array` and whether it is a Node `Buffer`, whose `slice()` shares the
/// input's memory; otherwise the `TypeError` `blob.slice()` or `new DataView` throws.
fn uint8_array(blob: &Value) -> Result<(Vec<u8>, &'static str), String> {
    if let Value::Object(o) = blob
        && o.len() == 1
    {
        for marker in ["$bytes", "$buffer"] {
            if let Some(Value::Array(items)) = o.get(marker) {
                let bytes = items
                    .iter()
                    .map(|b| b.as_u64().and_then(|b| u8::try_from(b).ok()).unwrap_or(0))
                    .collect();
                return Ok((bytes, marker));
            }
        }
    }
    Err(match blob {
        Value::Null => "TypeError: Cannot read properties of null (reading 'slice')".into(),
        _ if js::is_undefined(blob) => {
            "TypeError: Cannot read properties of undefined (reading 'slice')".into()
        }
        _ => "TypeError: First argument to DataView constructor must be an ArrayBuffer".into(),
    })
}

/// `transformGeometryBlob(blob, m00, m01, m10, m11)` (`packages/scene-graph/src/copy.ts:167`).
fn transform_geometry_blob(mut out: Vec<u8>, m00: f64, m01: f64, m10: f64, m11: f64) -> Vec<u8> {
    let read = |out: &[u8], at: usize| {
        let mut word = [0; 4];
        word.copy_from_slice(&out[at..at + 4]);
        f64::from(f32::from_le_bytes(word))
    };
    let write = |out: &mut [u8], at: usize, value: f64| {
        let mut word = Vec::with_capacity(4);
        push_f32(&mut word, value);
        out[at..at + 4].copy_from_slice(&word);
    };
    let mut offset = 0;
    while offset < out.len() {
        let command = out[offset];
        offset += 1;
        let coords = match command {
            0 => 0,
            1 | 2 => 1,
            3 => 2,
            4 => 3,
            _ => break,
        };
        for _ in 0..coords {
            if offset + 8 > out.len() {
                break;
            }
            let x = read(&out, offset);
            let y = read(&out, offset + 4);
            write(&mut out, offset, m00 * x + m01 * y + 0.0);
            write(&mut out, offset + 4, m10 * x + m11 * y + 0.0);
            offset += 8;
        }
    }
    out
}

/// Port of `bakeGlyphScale` (`packages/fig/src/node-change/path/commands.ts:109`).
pub fn bake_glyph_scale(
    blob: &mut Value,
    scale_x: f64,
    scale_y: f64,
    rotation: f64,
) -> Result<Value, String> {
    if scale_x == 1.0 && scale_y == 1.0 {
        return Ok(blob.clone());
    }
    let cos = rotation.cos();
    let sin = rotation.sin();
    let m00 = scale_x * cos * cos + scale_y * sin * sin;
    let m01 = (scale_y - scale_x) * sin * cos;
    let m11 = scale_x * sin * sin + scale_y * cos * cos;
    // `blob.slice(...)` runs before any DataView is made: a value without `slice` throws there,
    // and one with it (an array, a string) reaches the DataView's own type check.
    let is_buffer = blob
        .as_object()
        .is_some_and(|o| o.contains_key("$bytes") || o.contains_key("$buffer"));
    if !is_buffer {
        return Err(match blob {
            Value::Null => "TypeError: Cannot read properties of null (reading 'slice')".into(),
            value if js::is_undefined(value) => {
                "TypeError: Cannot read properties of undefined (reading 'slice')".into()
            }
            Value::Array(_) | Value::String(_) => {
                "TypeError: First argument to DataView constructor must be an ArrayBuffer".into()
            }
            _ => "TypeError: blob.slice is not a function".into(),
        });
    }
    let (bytes, marker) = uint8_array(blob)?;
    let out = serde_json::json!({ marker: transform_geometry_blob(bytes, m00, m01, m01, m11) });
    if marker == "$buffer" {
        *blob = out.clone();
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn hex(v: &Value) -> String {
        v["$bytes"]
            .as_array()
            .map(|b| {
                b.iter()
                    .map(|x| format!("{:02x}", x.as_u64().unwrap_or(0)))
                    .collect()
            })
            .unwrap_or_default()
    }

    #[test]
    fn encodes_the_test_outline() {
        let outline = vec![
            json!({"type": "M", "x": 2, "y": 4}),
            json!({"type": "L", "x": 6, "y": -8}),
            json!({"type": "C", "x1": 2, "y1": -4, "x2": 6, "y2": 8, "x": 10, "y": 12}),
            json!({"type": "Q", "x1": 16, "y1": 18, "x": 22, "y": 24}),
            json!({"type": "Z"}),
        ];
        let out = encode_path_commands_blob(json!(outline), json!(2)).unwrap_or_default();
        assert_eq!(
            hex(&out),
            "010000803f000000c0020000404000008040040000803f0000004000004040000080c00000a0400000c0c0040000e040000000c100001041000020c100003041000040c100"
        );
    }

    #[test]
    fn coerces_like_javascript() {
        assert_eq!(string_to_number(" 12.5 "), 12.5);
        assert_eq!(string_to_number("0x10"), 16.0);
        assert!(string_to_number("inf").is_nan());
        assert_eq!(string_to_number(""), 0.0);
        assert!(encode_path_commands_blob(json!([null]), js::undefined()).is_err());
    }

    #[test]
    fn identity_scale_returns_the_blob() {
        assert_eq!(
            bake_glyph_scale(&mut json!("x"), 1.0, 1.0, 0.0),
            Ok(json!("x"))
        );
        assert!(bake_glyph_scale(&mut json!("x"), 2.0, 1.0, 0.0).is_err());
        let mut buffer = json!({"$buffer": [1, 0, 0, 128, 63, 0, 0, 0, 64]});
        let out = bake_glyph_scale(&mut buffer, 2.0, 2.0, 0.0);
        assert_eq!(out, Ok(json!({"$buffer": [1, 0, 0, 0, 64, 0, 0, 128, 64]})));
        assert_eq!(buffer, json!({"$buffer": [1, 0, 0, 0, 64, 0, 0, 128, 64]}));
    }
}
