//! `compileSchemaTables` (`schema-runtime/interpreter.ts`) for a decoded binary schema: its
//! reader, skipper, header decoding and `decodeWhole`.

use std::collections::HashMap;

use js_value::{JsObject, JsValue};

use crate::reader::Reader;
use crate::schema::{Kind, NATIVE, Schema};

#[derive(Clone, Copy)]
enum Ty {
    Bool,
    Byte,
    Int,
    Uint,
    Float,
    Str,
    Int64,
    Uint64,
    Enum(usize),
    Struct(usize),
    /// A message, or a definition whose kind is `undefined`, which reads like one.
    Message(usize),
}

struct CompiledField {
    name: String,
    is_array: bool,
    ty: Ty,
    kept: bool,
}

struct CompiledDefinition {
    kind: Option<Kind>,
    fields: Vec<CompiledField>,
    by_id: HashMap<u32, usize>,
    names: HashMap<u32, String>,
    header: bool,
}

/// What `headers?.[name]` reads from the header fields a codec was compiled with.
enum Kept<'a> {
    Absent,
    Names(&'a [Vec<u16>]),
    Text(&'a [u16]),
    /// A value without `includes`, such as what a plain object inherits from `Object.prototype`.
    NotArray,
}

/// An own value of the header fields object.
pub enum HeaderValue {
    /// An array: its string items.
    Names(Vec<Vec<u16>>),
    /// A string, whose `includes` finds a substring.
    Text(Vec<u16>),
    Undefined,
    /// Anything else, which has no `includes` to call.
    Other,
}

/// The header fields of `compileSchema(schema, headers)`: the object's own keys and values.
pub type Headers = Vec<(Vec<u16>, HeaderValue)>;

fn kept<'a>(headers: Option<&'a Headers>, name: &str) -> Kept<'a> {
    let Some(headers) = headers else {
        return Kept::Absent;
    };
    let key: Vec<u16> = name.encode_utf16().collect();
    match headers.iter().rev().find(|(k, _)| *k == key) {
        Some((_, HeaderValue::Names(names))) => Kept::Names(names),
        Some((_, HeaderValue::Text(text))) => Kept::Text(text),
        Some((_, HeaderValue::Undefined)) => Kept::Absent,
        Some((_, HeaderValue::Other)) => Kept::NotArray,
        None if js_object::is_object_prototype_key(name) => Kept::NotArray,
        None => Kept::Absent,
    }
}

/// A decoded value; objects remember where a header began so `decodeWhole` can read it again.
pub enum Decoded {
    Leaf(JsValue),
    Array(Vec<Decoded>),
    Object {
        entries: Vec<(Vec<u16>, Decoded)>,
        header: Option<(usize, usize)>,
    },
}

/// `result[key] = value` on a plain object: array-index keys first, ascending; an existing key
/// keeps its place. `__proto__` sets the prototype instead and adds no own property.
fn assign(entries: &mut Vec<(Vec<u16>, Decoded)>, key: &str, value: Decoded) {
    if key == "__proto__" {
        return;
    }
    let key: Vec<u16> = key.encode_utf16().collect();
    if let Some(slot) = entries.iter_mut().find(|(k, _)| *k == key) {
        slot.1 = value;
        return;
    }
    let at = match js_json::array_index(&key) {
        Some(index) => entries
            .iter()
            .position(|(k, _)| js_json::array_index(k).is_none_or(|other| other > index))
            .unwrap_or(entries.len()),
        None => entries.len(),
    };
    entries.insert(at, (key, value));
}

impl Decoded {
    pub fn to_js(&self) -> JsValue {
        match self {
            Decoded::Leaf(value) => value.clone(),
            Decoded::Array(items) => JsValue::Array(items.iter().map(Decoded::to_js).collect()),
            Decoded::Object { entries, .. } => {
                let mut object = JsObject::new();
                for (key, value) in entries {
                    object.insert(key, value.to_js());
                }
                JsValue::Object(object)
            }
        }
    }
}

/// What [`Compiled::scan_record_heads`] keeps of a record.
#[derive(Default)]
pub struct RecordScan {
    pub guid: Option<Decoded>,
    pub parent_index: Option<Decoded>,
    /// The name of the enum value the `type` field holds, when the schema has one.
    pub kind: Option<String>,
    pub symbol_data: Option<Decoded>,
}

pub struct Compiled<'s> {
    definitions: Vec<CompiledDefinition>,
    by_name: HashMap<&'s str, usize>,
}

fn invalid_message() -> String {
    "Attempted to parse invalid message".into()
}

/// `JSON.stringify(text)`.
fn quote(text: &[u16]) -> String {
    let mut out = Vec::new();
    js_json::quote(text, &mut out);
    String::from_utf16_lossy(&out)
}

impl<'s> Compiled<'s> {
    /// `compileSchemaTables(schema, headers)`.
    pub fn new(schema: &'s Schema, headers: Option<&Headers>) -> Result<Self, String> {
        let defs = &schema.definitions;
        let mut by_name: HashMap<&str, usize> = HashMap::new();
        for (index, definition) in defs.iter().enumerate() {
            by_name.insert(definition.name.as_str(), index);
        }
        let mut definitions: Vec<CompiledDefinition> = defs
            .iter()
            .map(|definition| {
                let mut names = HashMap::new();
                if definition.kind == Some(Kind::Enum) {
                    for field in &definition.fields {
                        names.insert(field.value, field.name.clone());
                    }
                }
                let header = definition.kind == Some(Kind::Message)
                    && !matches!(kept(headers, &definition.name), Kept::Absent);
                CompiledDefinition {
                    kind: definition.kind,
                    fields: Vec::new(),
                    by_id: HashMap::new(),
                    names,
                    header,
                }
            })
            .collect();
        for (index, definition) in defs.iter().enumerate() {
            if definition.kind == Some(Kind::Enum) {
                continue;
            }
            let keep = kept(headers, &definition.name);
            for field in &definition.fields {
                let type_name = field.ty.as_deref().unwrap_or_default();
                let ty = match NATIVE.iter().position(|n| *n == type_name) {
                    Some(0) => Ty::Bool,
                    Some(1) => Ty::Byte,
                    Some(2) => Ty::Int,
                    Some(3) => Ty::Uint,
                    Some(4) => Ty::Float,
                    Some(5) => Ty::Str,
                    Some(6) => Ty::Int64,
                    Some(_) => Ty::Uint64,
                    None => {
                        let target = by_name.get(type_name).copied().ok_or_else(|| {
                            let (ty, name) = (quote(&units(type_name)), quote(&units(&field.name)));
                            format!("Invalid type {ty} for field {name}")
                        })?;
                        match defs[target].kind {
                            Some(Kind::Enum) => Ty::Enum(target),
                            Some(Kind::Struct) => Ty::Struct(target),
                            _ => Ty::Message(target),
                        }
                    }
                };
                let kept = match keep {
                    Kept::Absent => true,
                    Kept::Names(names) => names.contains(&units(&field.name)),
                    Kept::Text(text) => {
                        let name = units(&field.name);
                        name.is_empty() || text.windows(name.len()).any(|w| w == name)
                    }
                    Kept::NotArray => {
                        return Err("TypeError: kept.includes is not a function".into());
                    }
                };
                let target = &mut definitions[index];
                target.by_id.insert(field.value, target.fields.len());
                target.fields.push(CompiledField {
                    name: field.name.clone(),
                    is_array: field.is_array,
                    ty,
                    kept,
                });
            }
        }
        Ok(Compiled {
            definitions,
            by_name,
        })
    }

    /// `definition(name)`: the last definition of that name.
    pub fn definition(&self, name: &[u16]) -> Result<usize, String> {
        self.by_name
            .iter()
            .find(|(n, _)| n.encode_utf16().eq(name.iter().copied()))
            .map(|(_, index)| *index)
            .ok_or_else(|| format!("Invalid type {}", quote(name)))
    }

    /// `decode(definition, new ByteBuffer(bytes))`.
    pub fn decode(&self, definition: usize, bytes: &[u8]) -> Result<Decoded, String> {
        self.decode_at(definition, &mut Reader::new(bytes), false)
    }

    /// `decodeWhole` of every header `value` holds, depth first in key order.
    pub fn wholes(&self, value: &Decoded, bytes: &[u8]) -> Result<Vec<Decoded>, String> {
        let mut out = Vec::new();
        self.visit(value, bytes, &mut out)?;
        Ok(out)
    }

    fn visit(&self, value: &Decoded, bytes: &[u8], out: &mut Vec<Decoded>) -> Result<(), String> {
        match value {
            Decoded::Leaf(_) => {}
            Decoded::Array(items) => {
                for item in items {
                    self.visit(item, bytes, out)?;
                }
            }
            Decoded::Object { entries, header } => {
                if let Some((definition, start)) = *header {
                    let mut bb = Reader {
                        data: bytes,
                        at: start,
                    };
                    out.push(self.decode_at(definition, &mut bb, true)?);
                }
                for (_, item) in entries {
                    self.visit(item, bytes, out)?;
                }
            }
        }
        Ok(())
    }

    /// The records of `field_name` in a message, each read down to the fields a page lookup
    /// needs and skipped past otherwise: `scannedRecords` of `record-patch/record-pages.ts`,
    /// which walks the message by hand instead of decoding it. Needs a codec compiled without
    /// header fields.
    pub fn scan_record_heads(
        &self,
        message: usize,
        field_name: &str,
        bytes: &[u8],
    ) -> Result<Vec<RecordScan>, String> {
        let mut bb = Reader::new(bytes);
        let target = &self.definitions[message];
        let mut records = Vec::new();
        loop {
            let id = bb.var_uint()?;
            if id == 0 {
                break;
            }
            let field = target
                .by_id
                .get(&id)
                .map(|at| &target.fields[*at])
                .ok_or_else(invalid_message)?;
            if field.name != field_name || !field.is_array {
                self.skip(field, &mut bb)?;
                continue;
            }
            let (Ty::Enum(record) | Ty::Struct(record) | Ty::Message(record)) = field.ty else {
                return Err(format!("Kiwi {} holds no messages", field.name));
            };
            let mut count = bb.var_uint()?;
            while count > 0 {
                records.push(self.scan_record(record, &mut bb)?);
                count -= 1;
            }
        }
        Ok(records)
    }

    fn scan_record(&self, index: usize, bb: &mut Reader) -> Result<RecordScan, String> {
        let target = &self.definitions[index];
        let mut scan = RecordScan::default();
        loop {
            let id = bb.var_uint()?;
            if id == 0 {
                break;
            }
            let field = target
                .by_id
                .get(&id)
                .map(|at| &target.fields[*at])
                .ok_or_else(|| "Attempted to parse invalid record".to_owned())?;
            let name = if field.is_array {
                ""
            } else {
                field.name.as_str()
            };
            match name {
                "guid" => scan.guid = Some(self.read(field, bb, false)?),
                "parentIndex" => scan.parent_index = Some(self.read(field, bb, false)?),
                "type" => {
                    let value = bb.var_uint()?;
                    scan.kind = match field.ty {
                        Ty::Enum(d) | Ty::Struct(d) | Ty::Message(d) => {
                            self.definitions[d].names.get(&value).cloned()
                        }
                        _ => None,
                    };
                }
                "symbolData" => scan.symbol_data = Some(self.read(field, bb, false)?),
                _ => self.skip(field, bb)?,
            }
        }
        Ok(scan)
    }

    fn decode_at(&self, index: usize, bb: &mut Reader, whole: bool) -> Result<Decoded, String> {
        let target = &self.definitions[index];
        let mut entries = Vec::new();
        if target.kind == Some(Kind::Struct) {
            for field in &target.fields {
                let value = self.read(field, bb, whole)?;
                assign(&mut entries, &field.name, value);
            }
            return Ok(Decoded::Object {
                entries,
                header: None,
            });
        }
        let as_header = target.header && !whole;
        let header = as_header.then_some((index, bb.at));
        loop {
            let id = bb.var_uint()?;
            if id == 0 {
                break;
            }
            let field = target
                .by_id
                .get(&id)
                .map(|at| &target.fields[*at])
                .ok_or_else(invalid_message)?;
            if as_header && !field.kept {
                self.skip(field, bb)?;
            } else {
                let value = self.read(field, bb, whole)?;
                assign(&mut entries, &field.name, value);
            }
        }
        Ok(Decoded::Object { entries, header })
    }

    fn read(&self, field: &CompiledField, bb: &mut Reader, whole: bool) -> Result<Decoded, String> {
        if !field.is_array {
            return self.read_value(field.ty, bb, whole);
        }
        if matches!(field.ty, Ty::Byte) {
            return Ok(Decoded::Leaf(JsValue::Bytes(bb.byte_array()?.to_vec())));
        }
        let length = array_length(bb)?;
        let mut values = Vec::with_capacity(length);
        for _ in 0..length {
            values.push(self.read_value(field.ty, bb, whole)?);
        }
        Ok(Decoded::Array(values))
    }

    fn read_value(&self, ty: Ty, bb: &mut Reader, whole: bool) -> Result<Decoded, String> {
        let number = |n: f64| Decoded::Leaf(JsValue::Number(n));
        Ok(match ty {
            Ty::Bool => Decoded::Leaf(JsValue::Bool(bb.byte()? != 0)),
            Ty::Byte => number(f64::from(bb.byte()?)),
            Ty::Int => number(f64::from(bb.var_int()?)),
            Ty::Uint => number(f64::from(bb.var_uint()?)),
            Ty::Float => number(f64::from(bb.var_float()?)),
            Ty::Str => Decoded::Leaf(JsValue::string(&bb.string()?)),
            Ty::Int64 => Decoded::Leaf(JsValue::BigInt(bb.var_int64()?.to_string())),
            Ty::Uint64 => Decoded::Leaf(JsValue::BigInt(bb.var_uint64()?.to_string())),
            Ty::Enum(d) => {
                let value = bb.var_uint()?;
                Decoded::Leaf(
                    self.definitions[d]
                        .names
                        .get(&value)
                        .map_or(JsValue::Undefined, |name| JsValue::string(name)),
                )
            }
            Ty::Struct(d) | Ty::Message(d) => self.decode_at(d, bb, whole)?,
        })
    }

    fn skip(&self, field: &CompiledField, bb: &mut Reader) -> Result<(), String> {
        if !field.is_array {
            return self.skip_value(field.ty, bb);
        }
        if matches!(field.ty, Ty::Byte) {
            bb.byte_array()?;
            return Ok(());
        }
        for _ in 0..array_length(bb)? {
            self.skip_value(field.ty, bb)?;
        }
        Ok(())
    }

    fn skip_value(&self, ty: Ty, bb: &mut Reader) -> Result<(), String> {
        match ty {
            Ty::Bool | Ty::Byte => {
                bb.byte()?;
            }
            Ty::Int | Ty::Uint | Ty::Enum(_) => {
                bb.var_uint()?;
            }
            Ty::Float => {
                bb.var_float()?;
            }
            Ty::Str => bb.skip_string()?,
            Ty::Int64 | Ty::Uint64 => {
                bb.var_uint64()?;
            }
            Ty::Struct(d) => {
                for inner in &self.definitions[d].fields {
                    self.skip(inner, bb)?;
                }
            }
            Ty::Message(d) => {
                let target = &self.definitions[d];
                loop {
                    let id = bb.var_uint()?;
                    if id == 0 {
                        break;
                    }
                    let at = target.by_id.get(&id).ok_or_else(invalid_message)?;
                    self.skip(&target.fields[*at], bb)?;
                }
            }
        }
        Ok(())
    }
}

fn units(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

/// `arrayLength`: a declared length no larger than the bytes left.
fn array_length(bb: &mut Reader) -> Result<usize, String> {
    let length = bb.var_uint()?;
    let remaining = bb.remaining();
    if length as usize > remaining {
        return Err(format!(
            "Kiwi array declares {length} items, more than the bytes left in the message ({remaining})"
        ));
    }
    Ok(length as usize)
}
