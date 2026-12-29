//! `compileSchemaTables` (`schema-runtime/interpreter.ts`) for a decoded binary schema: its
//! reader, skipper, header decoding and `decodeWhole`.

use std::borrow::Cow;
use std::collections::HashMap;

use js_value::{JsObject, JsValue};

use crate::reader::Reader;
use crate::schema::{Kind, NATIVE, Schema};

fn type_code(ty: Ty) -> f64 {
    match ty {
        Ty::Bool => 0.0,
        Ty::Byte => 1.0,
        Ty::Int => 2.0,
        Ty::Uint => 3.0,
        Ty::Float => 4.0,
        Ty::Str => 5.0,
        Ty::Int64 => 6.0,
        Ty::Uint64 => 7.0,
        Ty::Enum(_) => 8.0,
        Ty::Struct(_) => 9.0,
        Ty::Message(_) => 10.0,
    }
}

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
    id: u32,
    is_array: bool,
    ty: Ty,
    kept: bool,
}

struct CompiledDefinition {
    name: String,
    kind: Option<Kind>,
    fields: Vec<CompiledField>,
    by_id: HashMap<u32, usize>,
    names: HashMap<u32, String>,
    /// An enum's members in schema order (`values` in the compiled tables).
    ordered_values: Vec<(String, u32)>,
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
        /// `Object.setPrototypeOf` result of assigning `__proto__`, which adds no own property.
        proto: Option<Box<Decoded>>,
    },
}

/// What a codec makes of the values it reads: [`Decoded`], or a caller's own form, which saves
/// the way over it.
pub trait Build: Sized {
    /// The fields of an object being read.
    type Fields: Default;

    fn leaf(value: JsValue) -> Self;
    fn text(value: &str) -> Self;
    fn array(items: Vec<Self>) -> Self;
    /// `result[key] = value`.
    fn assign(fields: &mut Self::Fields, key: &str, value: Self);
    /// An object; `header` says where it began when only its header fields were read.
    fn object(fields: Self::Fields, header: Option<(usize, usize)>) -> Self;
}

/// A [`Decoded`] object's own entries, and its prototype.
#[derive(Default)]
pub struct DecodedFields {
    entries: Vec<(Vec<u16>, Decoded)>,
    proto: Option<Box<Decoded>>,
}

impl Build for Decoded {
    type Fields = DecodedFields;

    fn leaf(value: JsValue) -> Self {
        Decoded::Leaf(value)
    }

    fn text(value: &str) -> Self {
        Decoded::Leaf(JsValue::string(value))
    }

    fn array(items: Vec<Self>) -> Self {
        Decoded::Array(items)
    }

    fn assign(fields: &mut DecodedFields, key: &str, value: Self) {
        assign(&mut fields.entries, key, value, &mut fields.proto);
    }

    fn object(fields: DecodedFields, header: Option<(usize, usize)>) -> Self {
        Decoded::Object {
            entries: fields.entries,
            header,
            proto: fields.proto,
        }
    }
}

/// The depth beyond which a decode reports V8's stack overflow instead of recursing.
pub const MAX_DECODE_DEPTH: usize = 256;

/// `result[key] = value` on a plain object: array-index keys first, ascending; an existing key
/// keeps its place. `__proto__` sets the prototype instead and adds no own property.
fn assign(
    entries: &mut Vec<(Vec<u16>, Decoded)>,
    key: &str,
    value: Decoded,
    proto: &mut Option<Box<Decoded>>,
) {
    if key == "__proto__" {
        if matches!(value, Decoded::Object { .. }) {
            *proto = Some(Box::new(value));
        }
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
    /// The prototype an assigned `__proto__` set, when one did.
    pub fn prototype(&self) -> Option<&Decoded> {
        match self {
            Decoded::Object { proto, .. } => proto.as_deref(),
            _ => None,
        }
    }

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

/// A page of `extractFigPageManifest`: its identity, name, position and internal flag.
#[derive(Clone, Debug, PartialEq)]
pub struct PageManifestEntry {
    pub source_id: String,
    pub name: String,
    pub position: Option<String>,
    pub internal_only: bool,
}

/// A `nodeChanges` candidate before the document/parent filter.
struct PageCandidate {
    source_id: String,
    parent_id: Option<String>,
    position: Option<String>,
    phase: Option<String>,
    kind: Option<String>,
    name: String,
    internal_only: bool,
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
    by_name: HashMap<Cow<'s, str>, usize>,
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
                let mut ordered_values = Vec::new();
                if definition.kind == Some(Kind::Enum) {
                    for field in &definition.fields {
                        names.insert(field.value, field.name.clone());
                        ordered_values.push((field.name.clone(), field.value));
                    }
                }
                let header = definition.kind == Some(Kind::Message)
                    && !matches!(kept(headers, &definition.name), Kept::Absent);
                CompiledDefinition {
                    name: definition.name.clone(),
                    kind: definition.kind,
                    fields: Vec::new(),
                    by_id: HashMap::new(),
                    names,
                    ordered_values,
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
                    id: field.value,
                    is_array: field.is_array,
                    ty,
                    kept,
                });
            }
        }
        Ok(Compiled {
            definitions,
            by_name: by_name
                .into_iter()
                .map(|(name, index)| (Cow::Borrowed(name), index))
                .collect(),
        })
    }

    /// The same without its hold on the schema.
    pub fn into_owned(self) -> Compiled<'static> {
        Compiled {
            definitions: self.definitions,
            by_name: self
                .by_name
                .into_iter()
                .map(|(name, index)| (Cow::Owned(name.into_owned()), index))
                .collect(),
        }
    }

    /// The compiled tables as data, for the `schemaTables` op: the same projection the TS
    /// driver returns (`decode.ts`), so a case proves the instruction table matches.
    pub fn tables_dump(&self) -> JsValue {
        let name_value = |name: &str| JsValue::String(units(name));
        let definitions = self
            .definitions
            .iter()
            .map(|definition| {
                let mut object = JsObject::new();
                object.insert("name", name_value(&definition.name));
                object.insert(
                    "kind",
                    match definition.kind {
                        Some(Kind::Enum) => name_value("ENUM"),
                        Some(Kind::Struct) => name_value("STRUCT"),
                        Some(Kind::Message) => name_value("MESSAGE"),
                        None => JsValue::Undefined,
                    },
                );
                object.insert("header", JsValue::Bool(definition.header));
                let fields = definition
                    .fields
                    .iter()
                    .map(|field| {
                        let mut object = JsObject::new();
                        object.insert("name", name_value(&field.name));
                        object.insert("id", JsValue::Number(f64::from(field.id)));
                        object.insert("isArray", JsValue::Bool(field.is_array));
                        object.insert("isDeprecated", JsValue::Bool(false));
                        object.insert("type", JsValue::Number(type_code(field.ty)));
                        object.insert(
                            "definition",
                            match field.ty {
                                Ty::Enum(target) | Ty::Struct(target) | Ty::Message(target) => {
                                    name_value(&self.definitions[target].name)
                                }
                                _ => JsValue::Null,
                            },
                        );
                        object.insert("kept", JsValue::Bool(field.kept));
                        JsValue::Object(object)
                    })
                    .collect();
                object.insert("fields", JsValue::Array(fields));
                let max_id = definition.fields.iter().map(|field| field.id).max();
                object.insert(
                    "byId",
                    JsValue::Array(
                        (0..max_id.map_or(0, |id| id as usize + 1))
                            .map(|id| {
                                definition
                                    .fields
                                    .iter()
                                    .find(|field| field.id == id as u32)
                                    .map_or(JsValue::Null, |field| name_value(&field.name))
                            })
                            .collect(),
                    ),
                );
                let max_value = definition.names.keys().copied().max();
                object.insert(
                    "names",
                    JsValue::Array(
                        (0..max_value.map_or(0, |value| value as usize + 1))
                            .map(|value| {
                                definition
                                    .names
                                    .get(&(value as u32))
                                    .map_or(JsValue::Null, |name| name_value(name))
                            })
                            .collect(),
                    ),
                );
                let values = definition
                    .ordered_values
                    .iter()
                    .map(|(name, value)| {
                        JsValue::Array(vec![name_value(name), JsValue::Number(f64::from(*value))])
                    })
                    .collect();
                object.insert("values", JsValue::Array(values));
                JsValue::Object(object)
            })
            .collect();
        JsValue::Array(definitions)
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
        self.decode_checked(definition, bytes)
    }

    /// [`Compiled::decode`] with a depth check: nesting past [`MAX_DECODE_DEPTH`] reports the
    /// `RangeError` V8's stack overflow throws instead of overflowing Rust's stack.
    pub fn decode_checked(&self, definition: usize, bytes: &[u8]) -> Result<Decoded, String> {
        self.decode_at(definition, &mut Reader::new(bytes), false, 0)
    }

    /// [`Compiled::decode`] of a message whose array `name` may be most of it: `make` gets each
    /// item as soon as it is read, and what it makes of them comes beside the rest of the
    /// message. No items come when `name` holds no array.
    pub fn decode_items<T>(
        &self,
        definition: usize,
        bytes: &[u8],
        name: &str,
        mut make: impl FnMut(Decoded) -> T,
    ) -> Result<(Decoded, Option<Vec<T>>), String> {
        let target = &self.definitions[definition];
        let mut entries = <Decoded as Build>::Fields::default();
        let mut made = None;
        if target.kind == Some(Kind::Struct) || target.header {
            let mut whole = self.decode(definition, bytes)?;
            if let Decoded::Object { entries, .. } = &mut whole
                && let Some(at) = entries.iter().position(|(key, value)| {
                    matches!(value, Decoded::Array(_))
                        && name.encode_utf16().eq(key.iter().copied())
                })
                && let (_, Decoded::Array(items)) = entries.remove(at)
            {
                made = Some(items.into_iter().map(make).collect());
            }
            return Ok((whole, made));
        }
        let bb = &mut Reader::new(bytes);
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
            let is_named = field.name == name;
            if is_named && field.is_array && !matches!(field.ty, Ty::Byte) {
                let length = array_length(bb)?;
                let mut items = Vec::with_capacity(length);
                for _ in 0..length {
                    items.push(make(self.read_value(field.ty, bb, false, 0)?));
                }
                made = Some(items);
            } else {
                // Of two fields with one name the later stands.
                if is_named {
                    made = None;
                }
                let value = self.read(field, bb, false, 0)?;
                Decoded::assign(&mut entries, &field.name, value);
            }
        }
        Ok((Decoded::object(entries, None), made))
    }

    /// The two definitions `extractFigPageManifest` looks up before it reads any byte, so a
    /// missing definition is reported ahead of an argument the scan would not accept.
    pub fn check_page_manifest(&self) -> Result<(), String> {
        self.definition(&units("Message"))?;
        self.definition(&units("NodeChange"))?;
        Ok(())
    }

    /// `extractFigPageManifest` (`page-manifest.ts`): a `Message` of `nodeChanges` scanned for
    /// its document and pages, the page bytes never materialized as objects.
    pub fn extract_page_manifest(&self, bytes: &[u8]) -> Result<Vec<PageManifestEntry>, String> {
        let message = self.definition(&units("Message"))?;
        let node_change = self.definition(&units("NodeChange"))?;
        if self.definitions[message].kind != Some(Kind::Message)
            || self.definitions[node_change].kind != Some(Kind::Message)
        {
            return Ok(Vec::new());
        }
        let mut reader = Reader::new(bytes);
        let mut candidates: Vec<PageCandidate> = Vec::new();
        loop {
            let id = reader.var_uint()?;
            if id == 0 {
                break;
            }
            let target = &self.definitions[message];
            let Some(at) = target.by_id.get(&id) else {
                return Err(format!("Invalid field {id} in Kiwi Message"));
            };
            let field = &target.fields[*at];
            if field.name != "nodeChanges" || !field.is_array {
                self.skip(field, &mut reader)?;
                continue;
            }
            // `page-manifest.ts` reads the length with plain `readVarUint`, unguarded.
            for _ in 0..reader.var_uint()? {
                if let Some(candidate) = self.scan_node_change(&mut reader, node_change)? {
                    candidates.push(candidate);
                }
            }
            break;
        }
        let document = candidates
            .iter()
            .find(|candidate| {
                candidate.kind.as_deref() == Some("DOCUMENT")
                    && candidate.phase.as_deref() != Some("REMOVED")
            })
            .map(|candidate| candidate.source_id.clone());
        let mut pages: Vec<&PageCandidate> = candidates
            .iter()
            .filter(|candidate| {
                candidate.kind.as_deref() == Some("CANVAS")
                    && candidate.phase.as_deref() != Some("REMOVED")
                    && document
                        .as_ref()
                        .is_none_or(|document| candidate.parent_id.as_ref() == Some(document))
            })
            .collect();
        pages.sort_by(|a, b| {
            let left: Vec<u16> = a
                .position
                .clone()
                .unwrap_or_default()
                .encode_utf16()
                .collect();
            let right: Vec<u16> = b
                .position
                .clone()
                .unwrap_or_default()
                .encode_utf16()
                .collect();
            left.cmp(&right)
        });
        Ok(pages
            .into_iter()
            .map(|candidate| PageManifestEntry {
                source_id: candidate.source_id.clone(),
                name: candidate.name.clone(),
                position: candidate.position.clone(),
                internal_only: candidate.internal_only,
            })
            .collect())
    }

    fn scan_node_change(
        &self,
        reader: &mut Reader,
        node_change: usize,
    ) -> Result<Option<PageCandidate>, String> {
        let mut source_session: Option<u32> = None;
        let mut source_local: Option<u32> = None;
        let mut parent_session: Option<u32> = None;
        let mut parent_local: Option<u32> = None;
        let mut position_offset: Option<usize> = None;
        let mut phase: Option<String> = None;
        let mut kind: Option<String> = None;
        let mut name: Option<String> = None;
        let mut internal_only = false;
        loop {
            let id = reader.var_uint()?;
            if id == 0 {
                break;
            }
            let target = &self.definitions[node_change];
            let Some(at) = target.by_id.get(&id) else {
                return Err(format!("Invalid field {id} in Kiwi NodeChange"));
            };
            let field = &target.fields[*at];
            match field.name.as_str() {
                "guid" => {
                    source_session = Some(reader.var_uint()?);
                    source_local = Some(reader.var_uint()?);
                }
                "parentIndex" => {
                    parent_session = Some(reader.var_uint()?);
                    parent_local = Some(reader.var_uint()?);
                    position_offset = Some(reader.at);
                    reader.skip_string()?;
                }
                "phase" => phase = self.enum_name(reader, field)?,
                "type" => kind = self.enum_name(reader, field)?,
                "name" => {
                    if kind.as_deref() == Some("DOCUMENT") || kind.as_deref() == Some("CANVAS") {
                        name = Some(reader.string()?);
                    } else {
                        reader.skip_string()?;
                    }
                }
                "internalOnly" => internal_only = reader.byte()? != 0,
                _ => self.skip(field, reader)?,
            }
        }
        let (Some(source_session), Some(source_local)) = (source_session, source_local) else {
            return Ok(None);
        };
        if kind.as_deref() != Some("DOCUMENT") && kind.as_deref() != Some("CANVAS") {
            return Ok(None);
        }
        let position = match position_offset {
            None => None,
            Some(offset) => {
                let end = reader.at;
                reader.at = offset;
                let text = reader.string()?;
                reader.at = end;
                Some(text)
            }
        };
        let parent_id = match (parent_session, parent_local) {
            (Some(session), Some(local)) => Some(format!("{session}:{local}")),
            _ => None,
        };
        Ok(Some(PageCandidate {
            source_id: format!("{source_session}:{source_local}"),
            parent_id,
            position,
            phase,
            kind,
            name: name.unwrap_or_else(|| "Page".into()),
            internal_only,
        }))
    }

    fn enum_name(
        &self,
        reader: &mut Reader,
        field: &CompiledField,
    ) -> Result<Option<String>, String> {
        let value = reader.var_uint()?;
        match field.ty {
            Ty::Enum(target) if self.definitions[target].kind == Some(Kind::Enum) => {
                Ok(self.definitions[target].names.get(&value).cloned())
            }
            _ => Ok(None),
        }
    }

    /// `decodeWhole` of every header `value` holds, depth first in key order.
    pub fn wholes(&self, value: &Decoded, bytes: &[u8]) -> Result<Vec<Decoded>, String> {
        let mut out = Vec::new();
        self.visit(value, bytes, &mut out)?;
        Ok(out)
    }

    /// `decodeWhole` of the header that `Decoded::Object` says began at `header`.
    pub fn whole_at<B: Build>(&self, header: (usize, usize), bytes: &[u8]) -> Result<B, String> {
        let (definition, at) = header;
        self.decode_at(definition, &mut Reader { data: bytes, at }, true, 0)
    }

    fn visit(&self, value: &Decoded, bytes: &[u8], out: &mut Vec<Decoded>) -> Result<(), String> {
        match value {
            Decoded::Leaf(_) => {}
            Decoded::Array(items) => {
                for item in items {
                    self.visit(item, bytes, out)?;
                }
            }
            Decoded::Object {
                entries, header, ..
            } => {
                if let Some(header) = *header {
                    out.push(self.whole_at(header, bytes)?);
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
                "guid" => scan.guid = Some(self.read(field, bb, false, 0)?),
                "parentIndex" => scan.parent_index = Some(self.read(field, bb, false, 0)?),
                "type" => {
                    let value = bb.var_uint()?;
                    scan.kind = match field.ty {
                        Ty::Enum(d) | Ty::Struct(d) | Ty::Message(d) => {
                            self.definitions[d].names.get(&value).cloned()
                        }
                        _ => None,
                    };
                }
                "symbolData" => scan.symbol_data = Some(self.read(field, bb, false, 0)?),
                _ => self.skip(field, bb)?,
            }
        }
        Ok(scan)
    }

    fn decode_at<B: Build>(
        &self,
        index: usize,
        bb: &mut Reader,
        whole: bool,
        depth: usize,
    ) -> Result<B, String> {
        if depth > MAX_DECODE_DEPTH {
            return Err("RangeError: Maximum call stack size exceeded".into());
        }
        let target = &self.definitions[index];
        let mut fields = B::Fields::default();
        if target.kind == Some(Kind::Struct) {
            for field in &target.fields {
                let value = self.read(field, bb, whole, depth)?;
                B::assign(&mut fields, &field.name, value);
            }
            return Ok(B::object(fields, None));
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
                let value = self.read(field, bb, whole, depth)?;
                B::assign(&mut fields, &field.name, value);
            }
        }
        Ok(B::object(fields, header))
    }

    fn read<B: Build>(
        &self,
        field: &CompiledField,
        bb: &mut Reader,
        whole: bool,
        depth: usize,
    ) -> Result<B, String> {
        if !field.is_array {
            return self.read_value(field.ty, bb, whole, depth);
        }
        if matches!(field.ty, Ty::Byte) {
            return Ok(B::leaf(JsValue::Bytes(bb.byte_array()?.to_vec())));
        }
        let length = array_length(bb)?;
        let mut values = Vec::with_capacity(length);
        for _ in 0..length {
            values.push(self.read_value(field.ty, bb, whole, depth)?);
        }
        Ok(B::array(values))
    }

    fn read_value<B: Build>(
        &self,
        ty: Ty,
        bb: &mut Reader,
        whole: bool,
        depth: usize,
    ) -> Result<B, String> {
        let number = |n: f64| B::leaf(JsValue::Number(n));
        Ok(match ty {
            Ty::Bool => B::leaf(JsValue::Bool(bb.byte()? != 0)),
            Ty::Byte => number(f64::from(bb.byte()?)),
            Ty::Int => number(f64::from(bb.var_int()?)),
            Ty::Uint => number(f64::from(bb.var_uint()?)),
            Ty::Float => number(f64::from(bb.var_float()?)),
            Ty::Str => B::text(&bb.string()?),
            Ty::Int64 => B::leaf(JsValue::BigInt(bb.var_int64()?.to_string())),
            Ty::Uint64 => B::leaf(JsValue::BigInt(bb.var_uint64()?.to_string())),
            Ty::Enum(d) => {
                let value = bb.var_uint()?;
                self.definitions[d]
                    .names
                    .get(&value)
                    .map_or_else(|| B::leaf(JsValue::Undefined), |name| B::text(name))
            }
            Ty::Struct(d) | Ty::Message(d) => self.decode_at(d, bb, whole, depth + 1)?,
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
