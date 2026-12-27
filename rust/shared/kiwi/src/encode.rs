//! The Kiwi writer of `packages/kiwi/src/schema-runtime/` (`bb.ts` writes, `interpreter.ts`
//! `encode`): a message or struct of JavaScript values written through the compiled tables of a
//! binary schema, field by field in the schema's order. Records the `.fig` writer builds are
//! well typed, so a value of the wrong shape is refused with a plain error rather than with the
//! exact `TypeError` the original's `Uint8Array` writes would raise.

use std::collections::HashMap;

use js_value::ops::{to_int32, to_number, to_uint32};
use js_value::{JsObject, JsValue};

use crate::schema::{Kind, NATIVE, Schema};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Ty {
    Native(usize),
    Def(usize),
}

struct CField {
    name: String,
    id: u32,
    is_array: bool,
    ty: Ty,
}

struct CDef {
    name: String,
    kind: Kind,
    fields: Vec<CField>,
    /// The place of each field by the UTF-16 units of its name, unless two share one.
    places: Option<HashMap<Vec<u16>, usize>>,
    /// An enum's values by member name.
    values: HashMap<String, u32>,
}

/// `compileSchemaTables(schema)`, for writing.
pub struct Encoder {
    defs: Vec<CDef>,
    by_name: HashMap<String, usize>,
}

fn push_var_uint(out: &mut Vec<u8>, mut value: u32) {
    loop {
        let byte = (value & 127) as u8;
        value >>= 7;
        out.push(if value != 0 { byte | 128 } else { byte });
        if value == 0 {
            break;
        }
    }
}

fn number_of(value: &JsValue) -> Result<f64, String> {
    match value {
        JsValue::BigInt(_) => {
            Err("TypeError: Cannot mix BigInt and other types, use explicit conversions".into())
        }
        other => to_number(other),
    }
}

fn write_string(out: &mut Vec<u8>, value: &JsValue) -> Result<(), String> {
    let JsValue::String(units) = value else {
        return Err("TypeError: value.charCodeAt is not a function".into());
    };
    let mut i = 0;
    while i < units.len() {
        let a = u32::from(units[i]);
        let code = if !(0xd800..0xe000).contains(&a) {
            a
        } else {
            match units.get(i + 1).map(|b| u32::from(*b)) {
                Some(b) if a < 0xdc00 && (0xdc00..0xe000).contains(&b) => {
                    i += 1;
                    (a << 10) + b - ((0xd800 << 10) + 0xdc00 - 0x10000)
                }
                _ => 0xfffd,
            }
        };
        if code == 0 {
            return Err("Error: Cannot encode a string containing the null character".into());
        }
        let c = char::from_u32(code).unwrap_or('\u{fffd}');
        let mut buf = [0; 4];
        out.extend_from_slice(c.encode_utf8(&mut buf).as_bytes());
        i += 1;
    }
    out.push(0);
    Ok(())
}

fn big_of(value: &JsValue, name: &str) -> Result<i128, String> {
    let digits = match value {
        JsValue::String(units) => String::from_utf16_lossy(units),
        JsValue::BigInt(digits) => digits.clone(),
        other => {
            return Err(format!(
                "Error: Expected bigint but got {}: {}",
                js_value::ops::type_of(other),
                js_value::ops::to_js_string(other)
                    .map(|u| String::from_utf16_lossy(&u))
                    .unwrap_or_default()
            ));
        }
    };
    digits
        .trim()
        .parse()
        .map_err(|_| format!("Error: Outside {name} range: {digits}"))
}

fn write_uint64(out: &mut Vec<u8>, mut value: i128) -> Result<(), String> {
    if value < 0 || value > i128::from(u64::MAX) {
        return Err(format!("Error: Outside uint64 range: {value}"));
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
        return Err(format!("Error: Outside int64 range: {value}"));
    }
    write_uint64(out, if value < 0 { !(value << 1) } else { value << 1 })
}

impl Encoder {
    pub fn new(schema: &Schema) -> Result<Self, String> {
        let by_name: HashMap<String, usize> = schema
            .definitions
            .iter()
            .enumerate()
            .map(|(i, d)| (d.name.clone(), i))
            .collect();
        let mut defs = Vec::with_capacity(schema.definitions.len());
        for definition in &schema.definitions {
            let kind = definition
                .kind
                .ok_or_else(|| format!("Error: Invalid kind for {}", definition.name))?;
            let mut fields = Vec::new();
            let mut values = HashMap::new();
            for field in &definition.fields {
                if kind == Kind::Enum {
                    values.insert(field.name.clone(), field.value);
                    continue;
                }
                let name = field.ty.as_deref().unwrap_or_default();
                let ty = match NATIVE.iter().position(|n| *n == name) {
                    Some(n) => Ty::Native(n),
                    None => Ty::Def(
                        *by_name
                            .get(name)
                            .ok_or_else(|| format!("Error: Invalid type \"{name}\""))?,
                    ),
                };
                fields.push(CField {
                    name: field.name.clone(),
                    id: field.value,
                    is_array: field.is_array,
                    ty,
                });
            }
            let places: HashMap<Vec<u16>, usize> = fields
                .iter()
                .enumerate()
                .map(|(place, field)| (js_value::units(&field.name), place))
                .collect();
            defs.push(CDef {
                name: definition.name.clone(),
                kind,
                places: Some(places).filter(|places| places.len() == fields.len()),
                fields,
                values,
            });
        }
        Ok(Self { defs, by_name })
    }

    /// `encodeMessage` for the definition named `root`.
    pub fn encode(&self, root: &str, message: &JsValue) -> Result<Vec<u8>, String> {
        let def = *self
            .by_name
            .get(root)
            .ok_or_else(|| format!("Error: Invalid type \"{root}\""))?;
        let mut out = Vec::new();
        self.encode_def(def, message, &mut out)?;
        Ok(out)
    }

    fn encode_def(&self, def: usize, message: &JsValue, out: &mut Vec<u8>) -> Result<(), String> {
        let target = &self.defs[def];
        let is_message = target.kind == Kind::Message;
        let object: Option<&JsObject> = match message {
            JsValue::Object(object) => Some(object),
            _ => None,
        };
        // A node's message has hundreds of fields and an object a few of them, so the object's own
        // keys are looked up instead of every field.
        if is_message && let Some(places) = &target.places {
            let mut present: Vec<(usize, &JsValue)> = object
                .into_iter()
                .flat_map(JsObject::iter)
                .filter(|(_, value)| !matches!(value, JsValue::Undefined | JsValue::Null))
                .filter_map(|(key, value)| Some((*places.get(key)?, value)))
                .collect();
            present.sort_unstable_by_key(|(place, _)| *place);
            for (place, value) in present {
                let field = &target.fields[place];
                push_var_uint(out, field.id);
                self.write(field, value, out)?;
            }
            out.push(0);
            return Ok(());
        }
        for field in &target.fields {
            let value = object.and_then(|o| o.get(field.name.as_str()));
            match value {
                Some(JsValue::Undefined | JsValue::Null) | None => {
                    if !is_message {
                        return Err(format!("Error: Missing required field \"{}\"", field.name));
                    }
                }
                Some(value) => {
                    if is_message {
                        push_var_uint(out, field.id);
                    }
                    self.write(field, value, out)?;
                }
            }
        }
        if is_message {
            out.push(0);
        }
        Ok(())
    }

    fn write(&self, field: &CField, value: &JsValue, out: &mut Vec<u8>) -> Result<(), String> {
        if !field.is_array {
            return self.write_value(field, value, out);
        }
        if field.ty == Ty::Native(1) {
            match value {
                JsValue::Bytes(bytes) | JsValue::Buffer(bytes) => {
                    push_var_uint(out, bytes.len() as u32);
                    out.extend_from_slice(bytes);
                }
                JsValue::Array(items) => {
                    push_var_uint(out, items.len() as u32);
                    for item in items {
                        out.push(to_uint32(number_of(item)?) as u8);
                    }
                }
                _ => return Err("TypeError: Expected byte array".into()),
            }
            return Ok(());
        }
        let JsValue::Array(items) = value else {
            return Err("TypeError: values is not iterable".into());
        };
        push_var_uint(out, items.len() as u32);
        for item in items {
            self.write_value(field, item, out)?;
        }
        Ok(())
    }

    fn write_value(
        &self,
        field: &CField,
        value: &JsValue,
        out: &mut Vec<u8>,
    ) -> Result<(), String> {
        match field.ty {
            Ty::Native(0 | 1) => {
                let byte = match value {
                    JsValue::Bool(b) => u8::from(*b),
                    other => to_uint32(number_of(other)?) as u8,
                };
                out.push(byte);
            }
            Ty::Native(2) => {
                let n = number_of(value)?;
                if !(-2_147_483_648.0..=2_147_483_647.0).contains(&n) {
                    return Err(format!(
                        "Error: Outside int range: {}",
                        js_json::number_to_string(n)
                    ));
                }
                let v = to_int32(n);
                push_var_uint(out, ((v << 1) ^ (v >> 31)).cast_unsigned());
            }
            Ty::Native(3) => {
                let n = number_of(value)?;
                if !(0.0..=4_294_967_295.0).contains(&n) {
                    return Err(format!(
                        "Error: Outside uint range: {}",
                        js_json::number_to_string(n)
                    ));
                }
                push_var_uint(out, to_uint32(n));
            }
            Ty::Native(4) => {
                let f = number_of(value)? as f32;
                let bits = f.to_bits().rotate_left(9);
                if bits & 255 == 0 {
                    out.push(0);
                } else {
                    out.extend_from_slice(&bits.to_le_bytes());
                }
            }
            Ty::Native(5) => write_string(out, value)?,
            Ty::Native(6) => write_int64(out, big_of(value, "int64")?)?,
            Ty::Native(_) => write_uint64(out, big_of(value, "uint64")?)?,
            Ty::Def(d) => {
                let target = &self.defs[d];
                if target.kind != Kind::Enum {
                    return self.encode_def(d, value, out);
                }
                let encoded = match value {
                    JsValue::String(units) => target.values.get(&String::from_utf16_lossy(units)),
                    _ => None,
                };
                let Some(encoded) = encoded else {
                    let shown = match value {
                        JsValue::String(units) => {
                            let mut quoted = Vec::new();
                            js_json::quote(units, &mut quoted);
                            String::from_utf16_lossy(&quoted)
                        }
                        other => js_value::ops::to_js_string(other)
                            .map(|u| String::from_utf16_lossy(&u))
                            .unwrap_or_default(),
                    };
                    return Err(format!(
                        "Error: Invalid value {shown} for enum \"{}\"",
                        target.name
                    ));
                };
                push_var_uint(out, *encoded);
            }
        }
        Ok(())
    }
}
