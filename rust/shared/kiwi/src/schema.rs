//! `decodeBinarySchema` (`schema-runtime/binary.ts`) and the schema object it returns.

use js_value::{JsObject, JsValue};

use crate::reader::Reader;

/// The native type names, by `~type` in a binary schema.
pub(crate) const NATIVE: [&str; 8] = [
    "bool", "byte", "int", "uint", "float", "string", "int64", "uint64",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Enum,
    Struct,
    Message,
}

impl Kind {
    fn name(self) -> &'static str {
        match self {
            Kind::Enum => "ENUM",
            Kind::Struct => "STRUCT",
            Kind::Message => "MESSAGE",
        }
    }
}

/// A field as `decodeBinarySchema` returns it; `ty` is `null` for an enum member.
#[derive(Clone, Debug, PartialEq)]
pub struct Field {
    pub name: String,
    pub ty: Option<String>,
    pub is_array: bool,
    pub value: u32,
}

/// A definition; `kind` is `undefined` for a kind byte past `MESSAGE`.
#[derive(Clone, Debug, PartialEq)]
pub struct Definition {
    pub name: String,
    pub kind: Option<Kind>,
    pub fields: Vec<Field>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Schema {
    pub definitions: Vec<Definition>,
}

/// `decodeBinarySchema(bytes)`.
pub fn decode_binary_schema(bytes: &[u8]) -> Result<Schema, String> {
    let mut bb = Reader::new(bytes);
    let count = bb.var_uint()?;
    let mut raw: Vec<(Definition, Vec<i32>)> = Vec::new();
    for _ in 0..count {
        let name = bb.string()?;
        let kind = match bb.byte()? {
            0 => Some(Kind::Enum),
            1 => Some(Kind::Struct),
            2 => Some(Kind::Message),
            _ => None,
        };
        let field_count = bb.var_uint()?;
        let mut fields = Vec::new();
        let mut types = Vec::new();
        for _ in 0..field_count {
            let name = bb.string()?;
            let ty = bb.var_int()?;
            let is_array = bb.byte()? & 1 == 1;
            let value = bb.var_uint()?;
            fields.push(Field {
                name,
                ty: None,
                is_array,
                value,
            });
            types.push(ty);
        }
        raw.push((Definition { name, kind, fields }, types));
    }
    // Bind type names afterwards
    let names: Vec<String> = raw.iter().map(|(d, _)| d.name.clone()).collect();
    let mut definitions = Vec::with_capacity(raw.len());
    for (mut definition, types) in raw {
        if definition.kind != Some(Kind::Enum) {
            for (field, ty) in definition.fields.iter_mut().zip(types) {
                let name = if ty < 0 {
                    NATIVE.get((!ty) as usize).map(|n| (*n).to_owned())
                } else {
                    names.get(ty as usize).cloned()
                };
                field.ty = Some(name.ok_or_else(|| format!("Invalid type {ty}"))?);
            }
        }
        definitions.push(definition);
    }
    Ok(Schema { definitions })
}

fn number(n: u32) -> JsValue {
    JsValue::Number(f64::from(n))
}

impl Schema {
    /// The schema object `decodeBinarySchema` returns.
    pub fn to_js(&self) -> JsValue {
        let definitions = self
            .definitions
            .iter()
            .map(|definition| {
                let fields = definition
                    .fields
                    .iter()
                    .map(|field| {
                        JsValue::Object(JsObject::from_iter([
                            ("name", JsValue::string(&field.name)),
                            ("line", number(0)),
                            ("column", number(0)),
                            (
                                "type",
                                field.ty.as_deref().map_or(JsValue::Null, JsValue::string),
                            ),
                            ("isArray", JsValue::Bool(field.is_array)),
                            ("isDeprecated", JsValue::Bool(false)),
                            ("value", number(field.value)),
                        ]))
                    })
                    .collect();
                JsValue::Object(JsObject::from_iter([
                    ("name", JsValue::string(&definition.name)),
                    ("line", number(0)),
                    ("column", number(0)),
                    (
                        "kind",
                        definition
                            .kind
                            .map_or(JsValue::Undefined, |k| JsValue::string(k.name())),
                    ),
                    ("fields", JsValue::Array(fields)),
                ]))
            })
            .collect();
        JsValue::Object(JsObject::from_iter([
            ("package", JsValue::Null),
            ("definitions", JsValue::Array(definitions)),
        ]))
    }
}
