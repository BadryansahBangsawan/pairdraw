//! The Figma Kiwi schema (`schema/fig.kiwi`, kept in this crate as `port/schema.rs`) parsed into tables, its binary form, and the
//! message reader and writer of `schema-runtime/interpreter.ts` and `bb.ts` over those tables.

use std::collections::HashMap;
use std::sync::OnceLock;

use serde_json::Value;

use super::jsv::{self, Js};
use fig_kiwi::fig_schema::FIG_SCHEMA_TEXT as SCHEMA_TEXT;

const NATIVE: [&str; 8] = [
    "bool", "byte", "int", "uint", "float", "string", "int64", "uint64",
];

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Enum,
    Struct,
    Message,
}

#[derive(Clone, Copy)]
enum Ty {
    Native(usize),
    Def(usize),
}

struct Field {
    name: String,
    id: u32,
    is_array: bool,
    ty: Ty,
}

struct Def {
    name: String,
    kind: Kind,
    fields: Vec<Field>,
    by_id: HashMap<u32, usize>,
    names: HashMap<u32, String>,
    values: HashMap<String, u32>,
}

pub struct Schema {
    defs: Vec<Def>,
    message: usize,
}

/// The schema, parsed once. The text is fixed and well formed, so only its grammar is read.
pub fn schema() -> &'static Schema {
    static SCHEMA: OnceLock<Schema> = OnceLock::new();
    SCHEMA.get_or_init(|| parse(SCHEMA_TEXT))
}

fn parse(text: &str) -> Schema {
    type RawField = (String, String, bool, u32);
    let mut raw: Vec<(String, Kind, Vec<RawField>)> = Vec::new();
    for line in text.lines().map(str::trim).filter(|l| !l.is_empty()) {
        let words: Vec<&str> = line
            .split(|c: char| c.is_whitespace() || c == ';' || c == '=')
            .filter(|w| !w.is_empty())
            .collect();
        match words.as_slice() {
            ["enum", name, "{"] => raw.push(((*name).into(), Kind::Enum, Vec::new())),
            ["struct", name, "{"] => raw.push(((*name).into(), Kind::Struct, Vec::new())),
            ["message", name, "{"] => raw.push(((*name).into(), Kind::Message, Vec::new())),
            ["}"] => {}
            words => {
                let Some((_, kind, fields)) = raw.last_mut() else {
                    continue;
                };
                let next = fields.len() as u32 + 1;
                let field = match (*kind, words) {
                    (Kind::Enum, [name, value]) => (
                        (*name).into(),
                        String::new(),
                        false,
                        value.parse().unwrap_or(0),
                    ),
                    (_, [ty, name, rest @ ..]) => {
                        let (ty, is_array) =
                            ty.strip_suffix("[]").map_or((*ty, false), |t| (t, true));
                        let value = rest.first().and_then(|v| v.parse().ok()).unwrap_or(next);
                        ((*name).into(), ty.into(), is_array, value)
                    }
                    _ => continue,
                };
                fields.push(field);
            }
        }
    }
    let index: HashMap<&str, usize> = raw
        .iter()
        .enumerate()
        .map(|(i, (name, _, _))| (name.as_str(), i))
        .collect();
    let defs = raw
        .iter()
        .map(|(name, kind, raw_fields)| {
            let mut def = Def {
                name: name.clone(),
                kind: *kind,
                fields: Vec::new(),
                by_id: HashMap::new(),
                names: HashMap::new(),
                values: HashMap::new(),
            };
            for (fname, ty, is_array, value) in raw_fields {
                if *kind == Kind::Enum {
                    def.names.insert(*value, fname.clone());
                    def.values.insert(fname.clone(), *value);
                }
                let ty = NATIVE.iter().position(|n| n == ty).map_or_else(
                    || Ty::Def(index.get(ty.as_str()).copied().unwrap_or(0)),
                    Ty::Native,
                );
                def.by_id.insert(*value, def.fields.len());
                def.fields.push(Field {
                    name: fname.clone(),
                    id: *value,
                    is_array: *is_array,
                    ty,
                });
            }
            def
        })
        .collect();
    Schema {
        defs,
        message: index.get("Message").copied().unwrap_or(0),
    }
}

// ---------------------------------------------------------------------------------------------
// Writing (`bb.ts`)

fn write_var_uint_n(out: &mut Vec<u8>, mut value: u32) {
    loop {
        let byte = (value & 127) as u8;
        value >>= 7;
        out.push(if value != 0 { byte | 128 } else { byte });
        if value == 0 {
            break;
        }
    }
}

fn mix_error() -> String {
    "TypeError: Cannot mix BigInt and other types, use explicit conversions".into()
}

/// `writeVarUint(value)` for a value of any type.
fn write_var_uint(out: &mut Vec<u8>, value: &Js) -> Result<(), String> {
    let n = jsv::compare_number(value);
    if n < 0.0 || n > f64::from(u32::MAX) {
        return Err(format!("Outside uint range: {}", jsv::to_string(value)?));
    }
    if matches!(value, Js::BigInt(_)) {
        return Err(mix_error());
    }
    write_var_uint_n(out, jsv::to_uint32(jsv::to_number(value)?));
    Ok(())
}

fn write_var_int(out: &mut Vec<u8>, value: &Js) -> Result<(), String> {
    let n = jsv::compare_number(value);
    if n < -2_147_483_648.0 || n > 2_147_483_647.0 {
        return Err(format!("Outside int range: {}", jsv::to_string(value)?));
    }
    if matches!(value, Js::BigInt(_)) {
        return Err(mix_error());
    }
    let v = jsv::to_int32(jsv::to_number(value)?);
    write_var_uint_n(out, ((v << 1) ^ (v >> 31)).cast_unsigned());
    Ok(())
}

fn write_var_float(out: &mut Vec<u8>, value: &Js) -> Result<(), String> {
    let f = jsv::to_number(value)? as f32;
    let bits = f.to_bits().rotate_left(9);
    if bits & 255 == 0 {
        out.push(0);
    } else {
        out.extend_from_slice(&bits.to_le_bytes());
    }
    Ok(())
}

/// `BigInt` of a kiwi 64-bit field's value; past i128 it is outside `range` for either writer.
fn bigint_of(value: &Js, range: &str) -> Result<i128, String> {
    let digits = match value {
        Js::String(u) => jsv::string_to_bigint(u)?,
        Js::BigInt(b) => b.clone(),
        other => {
            return Err(format!(
                "Expected bigint but got {}: {}",
                jsv::type_of(other),
                jsv::to_string(other)?
            ));
        }
    };
    digits
        .parse()
        .map_err(|_| format!("Outside {range} range: {digits}"))
}

fn write_uint64(out: &mut Vec<u8>, mut value: i128) -> Result<(), String> {
    if value < 0 || value > i128::from(u64::MAX) {
        return Err(format!("Outside uint64 range: {value}"));
    }
    let mut i = 0;
    while value > 127 && i < 8 {
        out.push(((value & 127) as u8) | 128);
        value >>= 7;
        i += 1;
    }
    out.push((value & 255) as u8);
    Ok(())
}

fn write_int64(out: &mut Vec<u8>, value: i128) -> Result<(), String> {
    if value < i128::from(i64::MIN) || value > i128::from(i64::MAX) {
        return Err(format!("Outside int64 range: {value}"));
    }
    write_uint64(out, if value < 0 { !(value << 1) } else { value << 1 })
}

fn write_string(out: &mut Vec<u8>, value: &Js) -> Result<(), String> {
    let Js::String(u) = value else {
        if 0.0 < jsv::compare_number(&jsv::get(value, "length")?) {
            return Err("TypeError: value.charCodeAt is not a function".into());
        }
        out.push(0);
        return Ok(());
    };
    let mut i = 0;
    while i < u.len() {
        let a = u32::from(u[i]);
        let code = if !(0xd800..0xe000).contains(&a) {
            a
        } else {
            match u.get(i + 1).map(|b| u32::from(*b)) {
                Some(b) if a < 0xdc00 && (0xdc00..0xe000).contains(&b) => {
                    i += 1;
                    (a << 10) + b - ((0xd800 << 10) + 0xdc00 - 0x10000)
                }
                _ => 0xfffd,
            }
        };
        let c = char::from_u32(code).unwrap_or('\u{fffd}');
        if c == '\0' {
            return Err("Cannot encode a string containing the null character".into());
        }
        let mut buf = [0; 4];
        out.extend_from_slice(c.encode_utf8(&mut buf).as_bytes());
        i += 1;
    }
    out.push(0);
    Ok(())
}

impl Schema {
    /// The binary schema, as `encodeBinarySchema` writes it.
    pub fn binary(&self) -> Vec<u8> {
        let mut out = Vec::new();
        write_var_uint_n(&mut out, self.defs.len() as u32);
        for def in &self.defs {
            out.extend_from_slice(def.name.as_bytes());
            out.push(0);
            out.push(match def.kind {
                Kind::Enum => 0,
                Kind::Struct => 1,
                Kind::Message => 2,
            });
            write_var_uint_n(&mut out, def.fields.len() as u32);
            for field in &def.fields {
                out.extend_from_slice(field.name.as_bytes());
                out.push(0);
                let ty: i32 = match (def.kind, field.ty) {
                    (Kind::Enum, _) => 0,
                    (_, Ty::Native(n)) => !(n as i32),
                    (_, Ty::Def(d)) => d as i32,
                };
                write_var_uint_n(&mut out, ((ty << 1) ^ (ty >> 31)).cast_unsigned());
                out.push(u8::from(field.is_array));
                write_var_uint_n(&mut out, field.id);
            }
        }
        out
    }

    pub fn encode_message(&self, message: &Js) -> Result<Vec<u8>, String> {
        let mut out = Vec::new();
        self.encode(self.message, message, &mut out)?;
        Ok(out)
    }

    fn encode(&self, def: usize, message: &Js, out: &mut Vec<u8>) -> Result<(), String> {
        let target = &self.defs[def];
        let is_message = target.kind == Kind::Message;
        for field in &target.fields {
            let value = jsv::get(message, &field.name)?;
            if !jsv::nullish(&value) {
                if is_message {
                    write_var_uint_n(out, field.id);
                }
                self.write(field, &value, out)?;
            } else if !is_message {
                return Err(format!("Missing required field \"{}\"", field.name));
            }
        }
        if is_message {
            out.push(0);
        }
        Ok(())
    }

    fn write(&self, field: &Field, value: &Js, out: &mut Vec<u8>) -> Result<(), String> {
        if !field.is_array {
            return self.write_value(field, value, out);
        }
        if matches!(field.ty, Ty::Native(1)) {
            let items: Vec<Js> = match value {
                Js::Bytes(data) | Js::Buffer(data) => {
                    data.iter().map(|b| Js::Number(f64::from(*b))).collect()
                }
                Js::Array(items) => items.clone(),
                _ => return Err("TypeError: Expected byte array".into()),
            };
            write_var_uint_n(out, items.len() as u32);
            for item in &items {
                out.push(jsv::to_uint8(item)?);
            }
            return Ok(());
        }
        write_var_uint(out, &jsv::get(value, "length")?)?;
        let items: Vec<Js> = match value {
            Js::Array(items) => items.clone(),
            Js::Bytes(data) | Js::Buffer(data) => {
                data.iter().map(|b| Js::Number(f64::from(*b))).collect()
            }
            Js::String(u) => char::decode_utf16(u.iter().copied())
                .map(|c| match c {
                    Ok(c) => Js::String(c.encode_utf16(&mut [0; 2]).to_vec()),
                    Err(e) => Js::String(vec![e.unpaired_surrogate()]),
                })
                .collect(),
            _ => return Err("TypeError: values is not iterable".into()),
        };
        for item in &items {
            self.write_value(field, item, out)?;
        }
        Ok(())
    }

    fn write_value(&self, field: &Field, value: &Js, out: &mut Vec<u8>) -> Result<(), String> {
        match field.ty {
            Ty::Native(0 | 1) => out.push(jsv::to_uint8(value)?),
            Ty::Native(2) => write_var_int(out, value)?,
            Ty::Native(3) => write_var_uint(out, value)?,
            Ty::Native(4) => write_var_float(out, value)?,
            Ty::Native(5) => write_string(out, value)?,
            Ty::Native(6) => write_int64(out, bigint_of(value, "int64")?)?,
            Ty::Native(_) => write_uint64(out, bigint_of(value, "uint64")?)?,
            Ty::Def(d) => {
                let target = &self.defs[d];
                if target.kind != Kind::Enum {
                    return self.encode(d, value, out);
                }
                let encoded = match value {
                    Js::String(u) => target.values.get(&String::from_utf16_lossy(u)),
                    Js::BigInt(_) => {
                        return Err("TypeError: Do not know how to serialize a BigInt".into());
                    }
                    _ => None,
                };
                let Some(encoded) = encoded else {
                    let shown = match value {
                        Js::String(units) => {
                            let mut quoted = Vec::new();
                            js_json::quote(units, &mut quoted);
                            String::from_utf16_lossy(&quoted)
                        }
                        other => jsv::to_string(other)?,
                    };
                    return Err(format!(
                        "Invalid value {shown} for enum \"{}\"",
                        target.name
                    ));
                };
                write_var_uint_n(out, *encoded);
            }
        }
        Ok(())
    }

    /// `decodeMessage` through the shared Kiwi decoder (`rust/shared/kiwi`), reading this
    /// schema's binary form back as `decodeBinarySchema` would; the schema marks no field
    /// deprecated, so the binary form loses nothing a decode reads.
    pub fn decode_message(&self, data: &[u8]) -> Result<Value, String> {
        static DECODED: OnceLock<Result<::kiwi::Schema, String>> = OnceLock::new();
        static TABLES: OnceLock<Result<(::kiwi::Compiled<'static>, usize), String>> =
            OnceLock::new();
        let tables = TABLES.get_or_init(|| {
            let decoded = DECODED
                .get_or_init(|| ::kiwi::decode_binary_schema(&self.binary()))
                .as_ref()
                .map_err(String::clone)?;
            let tables = ::kiwi::Compiled::new(decoded, None)?;
            let message = tables.definition(&jsv::units("Message"))?;
            Ok((tables, message))
        });
        let (tables, message) = tables.as_ref().map_err(String::clone)?;
        jsv::to_value(&tables.decode(*message, data)?.to_js())
    }
}
