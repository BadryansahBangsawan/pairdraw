//! Byte-range Kiwi message scanner for `packages/fig/src/record-patch/index.ts`
//! (`scanMessage`, `figRecordBytes`, `appendFigRecordBytes`) and `record-pages.ts` (`scanRecord`).

use std::collections::{HashMap, HashSet};

use fig_kiwi::container::{FIG_DATA_LIMITS, inflate_chunk};
use js_value::{JsObject, JsValue};
use kiwi::{Compiled, Kind, Schema, decode_binary_schema};

use crate::fields::{Guid, guid_to_string};

fn truncated() -> String {
    "Unexpected end of Kiwi message".into()
}

fn invalid_message() -> String {
    "Attempted to parse invalid message".into()
}

struct Reader<'a> {
    data: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self { data, at: 0 }
    }

    fn remaining(&self) -> usize {
        self.data.len().saturating_sub(self.at)
    }

    fn byte(&mut self) -> Result<u8, String> {
        let b = *self.data.get(self.at).ok_or_else(truncated)?;
        self.at += 1;
        Ok(b)
    }

    fn var_uint(&mut self) -> Result<u32, String> {
        let mut i = self.at;
        let mut value: u32 = 0;
        for shift in [0, 7, 14, 21, 28] {
            let b = u32::from(self.data.get(i).copied().unwrap_or(0));
            i += 1;
            value |= (b & 127).wrapping_shl(shift);
            if b <= 127 {
                break;
            }
        }
        if i > self.data.len() {
            return Err(truncated());
        }
        self.at = i;
        Ok(value)
    }

    fn var_float(&mut self) -> Result<(), String> {
        let index = self.at;
        if self.data.get(index) == Some(&0) {
            self.at = index + 1;
            return Ok(());
        }
        if index + 4 > self.data.len() {
            return Err(truncated());
        }
        self.at = index + 4;
        Ok(())
    }

    fn var_uint64(&mut self) -> Result<(), String> {
        let mut shift = 0;
        let mut byte = self.byte()?;
        while byte & 128 != 0 && shift < 56 {
            shift += 7;
            byte = self.byte()?;
        }
        Ok(())
    }

    fn skip_byte_array(&mut self) -> Result<(), String> {
        let length = self.var_uint()? as usize;
        if length > self.remaining() {
            return Err(truncated());
        }
        self.at += length;
        Ok(())
    }

    fn skip_string(&mut self) -> Result<(), String> {
        let end = self
            .data
            .get(self.at..)
            .and_then(|rest| rest.iter().position(|b| *b == 0))
            .map(|end| self.at + end)
            .ok_or_else(|| "Unterminated string in Kiwi message".to_owned())?;
        self.at = end + 1;
        Ok(())
    }
}

/// Encode an unsigned 32-bit integer as a Kiwi varUint.
pub fn var_uint(mut value: u32) -> Vec<u8> {
    let mut out = Vec::with_capacity(5);
    loop {
        let byte = (value & 127) as u8;
        value >>= 7;
        out.push(if value != 0 { byte | 128 } else { byte });
        if value == 0 {
            break;
        }
    }
    out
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
    Message(usize),
}

struct SField {
    name: String,
    id: u32,
    is_array: bool,
    ty: Ty,
}

struct SDef {
    name: String,
    fields: Vec<SField>,
    by_id: HashMap<u32, usize>,
    names: HashMap<u32, String>,
}

/// Schema tables for fast byte-range scanning + skipping.
pub struct Scanner {
    defs: Vec<SDef>,
    by_name: HashMap<String, usize>,
}

impl Scanner {
    pub fn new(schema: &Schema) -> Result<Self, String> {
        let mut by_name = HashMap::new();
        for (i, def) in schema.definitions.iter().enumerate() {
            by_name.insert(def.name.clone(), i);
        }
        let mut defs = Vec::with_capacity(schema.definitions.len());
        for def in &schema.definitions {
            let mut fields = Vec::new();
            let mut by_id = HashMap::new();
            let mut names = HashMap::new();
            if def.kind == Some(Kind::Enum) {
                for f in &def.fields {
                    names.insert(f.value, f.name.clone());
                }
            } else {
                for f in &def.fields {
                    let ty = match f.ty.as_deref() {
                        Some("bool") => Ty::Bool,
                        Some("byte") => Ty::Byte,
                        Some("int") => Ty::Int,
                        Some("uint") => Ty::Uint,
                        Some("float") => Ty::Float,
                        Some("string") => Ty::Str,
                        Some("int64") => Ty::Int64,
                        Some("uint64") => Ty::Uint64,
                        Some(other) => {
                            let idx = *by_name
                                .get(other)
                                .ok_or_else(|| format!("Invalid type {other:?}"))?;
                            match schema.definitions[idx].kind {
                                Some(Kind::Enum) => Ty::Enum(idx),
                                Some(Kind::Struct) => Ty::Struct(idx),
                                Some(Kind::Message) => Ty::Message(idx),
                                None => return Err(format!("Invalid type {other:?}")),
                            }
                        }
                        None => return Err("Missing field type".into()),
                    };
                    let idx = fields.len();
                    by_id.insert(f.value, idx);
                    fields.push(SField {
                        name: f.name.clone(),
                        id: f.value,
                        is_array: f.is_array,
                        ty,
                    });
                }
            }
            defs.push(SDef {
                name: def.name.clone(),
                fields,
                by_id,
                names,
            });
        }
        Ok(Self { defs, by_name })
    }

    pub fn def_id(&self, name: &str) -> Result<usize, String> {
        self.by_name
            .get(name)
            .copied()
            .ok_or_else(|| format!("Invalid definition {name:?}"))
    }

    pub fn message_blobs_field(&self) -> Result<Option<(u32, String)>, String> {
        let msg = &self.defs[self.def_id("Message")?];
        for f in &msg.fields {
            if f.name == "blobs" {
                let def_idx = match f.ty {
                    Ty::Struct(d) | Ty::Message(d) | Ty::Enum(d) => d,
                    _ => return Ok(None),
                };
                return Ok(Some((f.id, self.defs[def_idx].name.clone())));
            }
        }
        Ok(None)
    }

    fn skip_field(&self, field: &SField, bb: &mut Reader<'_>) -> Result<(), String> {
        if !field.is_array {
            return self.skip_value(field.ty, bb);
        }
        if matches!(field.ty, Ty::Byte) {
            return bb.skip_byte_array();
        }
        let count = bb.var_uint()? as usize;
        if count > bb.remaining() {
            return Err(format!(
                "Kiwi array declares {count} items, more than the bytes left in the message ({})",
                bb.remaining()
            ));
        }
        for _ in 0..count {
            self.skip_value(field.ty, bb)?;
        }
        Ok(())
    }

    fn skip_value(&self, ty: Ty, bb: &mut Reader<'_>) -> Result<(), String> {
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
                for inner in &self.defs[d].fields {
                    self.skip_field(inner, bb)?;
                }
            }
            Ty::Message(d) => {
                let target = &self.defs[d];
                loop {
                    let id = bb.var_uint()?;
                    if id == 0 {
                        break;
                    }
                    let at = target.by_id.get(&id).ok_or_else(invalid_message)?;
                    self.skip_field(&target.fields[*at], bb)?;
                }
            }
        }
        Ok(())
    }
}

/// One part of a scanned encoded Kiwi message, in original wire order.
#[derive(Clone, Debug)]
pub enum EncodedPart {
    Bytes(Vec<u8>),
    Records { field_id: u32, type_name: String },
    Blobs { field_id: u32, type_name: String },
}

/// One scanned record from `nodeChanges`: head metadata plus its raw encoded bytes.
#[derive(Clone, Debug)]
pub struct ScannedRecord {
    pub guid: Option<Guid>,
    pub id: Option<String>,
    pub parent_index: Option<JsObject>,
    pub parent: Option<String>,
    pub kind: Option<String>,
    pub symbol_data: Option<JsValue>,
    pub value: Vec<u8>,
}

/// `ScannedMessage`: parts in order, scanned records, and raw blob byte slices.
#[derive(Clone, Debug)]
pub struct ScannedMessage {
    pub parts: Vec<EncodedPart>,
    pub records: Vec<ScannedRecord>,
    pub blobs: Vec<Vec<u8>>,
    pub has_blobs: bool,
}

fn decode_sub_value(compiled: &Compiled, def_name: &str, bytes: &[u8]) -> Result<JsValue, String> {
    let idx = compiled.definition(&def_name.encode_utf16().collect::<Vec<u16>>())?;
    Ok(compiled.decode(idx, bytes)?.to_js())
}

fn scan_record(
    scanner: &Scanner,
    compiled: &Compiled,
    def_idx: usize,
    bb: &mut Reader<'_>,
    read_symbol_data: bool,
) -> Result<ScannedRecord, String> {
    let begin = bb.at;
    let target = &scanner.defs[def_idx];
    let mut guid: Option<Guid> = None;
    let mut id: Option<String> = None;
    let mut parent_index: Option<JsObject> = None;
    let mut parent: Option<String> = None;
    let mut kind: Option<String> = None;
    let mut symbol_data: Option<JsValue> = None;

    loop {
        let field_id = bb.var_uint()?;
        if field_id == 0 {
            break;
        }
        let field = target
            .by_id
            .get(&field_id)
            .map(|at| &target.fields[*at])
            .ok_or_else(|| "Attempted to parse invalid record".to_owned())?;
        let name = if field.is_array {
            ""
        } else {
            field.name.as_str()
        };
        match name {
            "guid" => {
                let start = bb.at;
                scanner.skip_field(field, bb)?;
                if let Ty::Struct(d) | Ty::Message(d) = field.ty {
                    let val =
                        decode_sub_value(compiled, &scanner.defs[d].name, &bb.data[start..bb.at])?;
                    guid = Guid::from_js(&val);
                    id = guid.as_ref().map(guid_to_string);
                }
            }
            "parentIndex" => {
                let start = bb.at;
                scanner.skip_field(field, bb)?;
                if let Ty::Struct(d) | Ty::Message(d) = field.ty {
                    let val =
                        decode_sub_value(compiled, &scanner.defs[d].name, &bb.data[start..bb.at])?;
                    if let JsValue::Object(obj) = val {
                        parent = obj
                            .get("guid")
                            .and_then(Guid::from_js)
                            .map(|g| guid_to_string(&g));
                        parent_index = Some(obj);
                    }
                }
            }
            "type" => {
                let raw = bb.var_uint()?;
                if let Ty::Enum(d) = field.ty {
                    kind = scanner.defs[d].names.get(&raw).cloned();
                }
            }
            "symbolData" if read_symbol_data => {
                let start = bb.at;
                scanner.skip_field(field, bb)?;
                if let Ty::Struct(d) | Ty::Message(d) = field.ty {
                    symbol_data = Some(decode_sub_value(
                        compiled,
                        &scanner.defs[d].name,
                        &bb.data[start..bb.at],
                    )?);
                }
            }
            _ => scanner.skip_field(field, bb)?,
        }
    }
    Ok(ScannedRecord {
        guid,
        id,
        parent_index,
        parent,
        kind,
        symbol_data,
        value: bb.data[begin..bb.at].to_vec(),
    })
}

/// `scanMessage(codec, data, readSymbolData)`.
pub fn scan_message(
    schema: &Schema,
    compiled: &Compiled,
    data: &[u8],
    read_symbol_data: bool,
) -> Result<ScannedMessage, String> {
    let scanner = Scanner::new(schema)?;
    let msg_idx = scanner.def_id("Message")?;
    let msg = &scanner.defs[msg_idx];
    let mut bb = Reader::new(data);
    let mut parts = Vec::new();
    let mut records = Vec::new();
    let mut blobs = Vec::new();
    let mut has_blobs = false;

    loop {
        let start = bb.at;
        let id = bb.var_uint()?;
        if id == 0 {
            break;
        }
        let field = msg
            .by_id
            .get(&id)
            .map(|at| &msg.fields[*at])
            .ok_or_else(invalid_message)?;
        let is_records = field.name == "nodeChanges" && field.is_array;
        let is_blobs = field.name == "blobs" && field.is_array;
        if !is_records && !is_blobs {
            scanner.skip_field(field, &mut bb)?;
            parts.push(EncodedPart::Bytes(data[start..bb.at].to_vec()));
            continue;
        }
        let (Ty::Struct(def_idx) | Ty::Message(def_idx) | Ty::Enum(def_idx)) = field.ty else {
            return Err(format!("Kiwi {} holds no messages", field.name));
        };
        let type_name = scanner.defs[def_idx].name.clone();
        let count = bb.var_uint()?;
        for _ in 0..count {
            if is_records {
                records.push(scan_record(
                    &scanner,
                    compiled,
                    def_idx,
                    &mut bb,
                    read_symbol_data,
                )?);
            } else {
                let begin = bb.at;
                scanner.skip_value(field.ty, &mut bb)?;
                blobs.push(data[begin..bb.at].to_vec());
            }
        }
        if is_blobs {
            has_blobs = true;
            parts.push(EncodedPart::Blobs {
                field_id: id,
                type_name,
            });
        } else {
            parts.push(EncodedPart::Records {
                field_id: id,
                type_name,
            });
        }
    }
    if records.is_empty() {
        return Err("No nodes found in .fig file".into());
    }
    Ok(ScannedMessage {
        parts,
        records,
        blobs,
        has_blobs,
    })
}

/// `figRecordBytes(schemaDeflated, dataRaw, ids)`.
pub fn fig_record_bytes(
    schema_deflated: &[u8],
    data_raw: &[u8],
    ids: &[String],
) -> Result<Vec<Vec<u8>>, String> {
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    let inflated = inflate_chunk(schema_deflated, &FIG_DATA_LIMITS)?;
    let schema = decode_binary_schema(&inflated)?;
    let compiled = Compiled::new(&schema, None)?;
    let scanned = scan_message(&schema, &compiled, data_raw, false)?;
    let wanted: HashSet<&str> = ids.iter().map(String::as_str).collect();
    Ok(scanned
        .records
        .into_iter()
        .filter(|r| r.id.as_deref().is_some_and(|id| wanted.contains(id)))
        .map(|r| r.value)
        .collect())
}

/// `appendFigRecordBytes(schemaDeflated, message, chunks)`.
pub fn append_fig_record_bytes(
    schema_deflated: &[u8],
    message: &[u8],
    chunks: &[Vec<u8>],
) -> Result<Vec<u8>, String> {
    if chunks.is_empty() {
        return Ok(message.to_vec());
    }
    let inflated = inflate_chunk(schema_deflated, &FIG_DATA_LIMITS)?;
    let schema = decode_binary_schema(&inflated)?;
    let scanner = Scanner::new(&schema)?;
    let msg_idx = scanner.def_id("Message")?;
    let msg = &scanner.defs[msg_idx];
    let mut bb = Reader::new(message);
    loop {
        let key = bb.var_uint()?;
        let field = msg
            .by_id
            .get(&key)
            .map(|at| &msg.fields[*at])
            .ok_or_else(invalid_message)?;
        if field.name == "nodeChanges" && field.is_array {
            let count_start = bb.at;
            let count = bb.var_uint()?;
            let count_end = bb.at;
            let (Ty::Struct(_) | Ty::Message(_) | Ty::Enum(_)) = field.ty else {
                return Err("Kiwi nodeChanges holds no messages".into());
            };
            for _ in 0..count {
                scanner.skip_value(field.ty, &mut bb)?;
            }
            let records_end = bb.at;
            let new_count = var_uint(count + chunks.len() as u32);
            let mut out = Vec::with_capacity(
                message.len() + new_count.len() + chunks.iter().map(Vec::len).sum::<usize>(),
            );
            out.extend_from_slice(&message[..count_start]);
            out.extend_from_slice(&new_count);
            out.extend_from_slice(&message[count_end..records_end]);
            for chunk in chunks {
                out.extend_from_slice(chunk);
            }
            out.extend_from_slice(&message[records_end..]);
            return Ok(out);
        }
        if key == 0 {
            break;
        }
        scanner.skip_field(field, &mut bb)?;
    }
    Err("The archive message has no records".into())
}
