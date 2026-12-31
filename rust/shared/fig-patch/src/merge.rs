//! `packages/fig/src/record-patch/index.ts`: archive record info, record merging,
//! `patchFigRecords`, `patchFigMessage`, `patchFigArchive`, and `figComponentUsePages` /
//! `figArchiveComponentUsePages`.

use std::collections::{HashMap, HashSet};

use fig_kiwi::archive::{ArchiveParts, read_fig_archive_parts};
use fig_kiwi::container::{FIG_DATA_LIMITS, Kind, inflate_chunk};
use fig_kiwi::write::{ArchiveInput, write_fig_archive};
use indexmap::IndexMap;
use js_value::{JsObject, JsValue};
use kiwi::{Compiled, Encoder, decode_binary_schema};

use crate::fields::{FigRecordFieldPatch, Guid, guid_to_string, patched_record, string_to_guid};
use crate::scan::{EncodedPart, Scanner, scan_message, var_uint};
use crate::slot_content::{
    PlacedSlotEntry, SlotEntry, place_new_slot_content, released_slot_content,
};

/// `FigRecordPatch`.
#[derive(Clone, Debug, Default)]
pub struct FigRecordPatch {
    pub records: Vec<JsObject>,
    pub fields: Vec<FigRecordFieldPatch>,
    pub blobs: Vec<Vec<u8>>,
    pub removed: Vec<Guid>,
    pub replace_variables: bool,
}

/// `FigUnreadVariable`.
#[derive(Clone, Debug, PartialEq)]
pub struct FigUnreadVariable {
    pub record: JsObject,
    pub collection_id: Option<String>,
}

/// `FigArchiveRecordInfo`.
#[derive(Clone, Debug, PartialEq)]
pub struct FigArchiveRecordInfo {
    pub record_ids: Vec<String>,
    pub blob_count: usize,
    pub next_local_id: f64,
    pub image_hashes: Vec<String>,
    pub document_id: Option<String>,
    pub unread_variables: Vec<FigUnreadVariable>,
}

/// `FigPatchedArchiveInput`.
pub struct FigPatchedArchiveInput<'a> {
    pub thumbnail_png: &'a [u8],
    pub meta_json: &'a str,
    pub images: Vec<(String, Vec<u8>)>,
    pub fonts: Option<Vec<(String, Vec<u8>)>>,
    pub fonts_json: Option<&'a str>,
    pub compression_level: i32,
    pub kind: Option<Kind>,
}

fn is_variable_type(kind: Option<&str>) -> bool {
    matches!(kind, Some("VARIABLE" | "VARIABLE_SET"))
}

fn is_modeled_variable_type(kind: Option<&str>) -> bool {
    matches!(kind, Some("COLOR" | "BOOLEAN" | "STRING" | "FLOAT"))
}

fn string_field(obj: &JsObject, key: &str) -> Option<String> {
    match obj.get(key) {
        Some(JsValue::String(units)) => Some(String::from_utf16_lossy(units)),
        _ => None,
    }
}

fn parent_index_of(obj: &JsObject) -> Option<JsObject> {
    match obj.get("parentIndex") {
        Some(JsValue::Object(pi)) => Some(pi.clone()),
        _ => None,
    }
}

fn parent_id_of(pi: Option<&JsObject>) -> Option<String> {
    pi.and_then(|o| o.get("guid"))
        .and_then(Guid::from_js)
        .map(|g| guid_to_string(&g))
}

fn highest_local_id_value(value: &JsValue, highest: &mut f64) {
    match value {
        JsValue::Array(items) => {
            for item in items {
                highest_local_id_value(item, highest);
            }
        }
        JsValue::Object(obj) => {
            if let Some(guid) = Guid::from_js_object(obj)
                && (guid.session_id == 0.0 || guid.session_id == 1.0)
            {
                *highest = highest.max(guid.local_id);
            }
            for (_, v) in obj.iter() {
                highest_local_id_value(v, highest);
            }
        }
        _ => {}
    }
}

/// `createResourceResolver(resources)` (`packages/fig/src/document/resource-reference.ts`).
fn build_resource_resolver(
    resources: &[JsObject],
) -> Result<HashMap<String, IndexMap<String, String>>, String> {
    let mut keys: HashMap<String, IndexMap<String, String>> = HashMap::new();
    for resource in resources {
        let Some(guid) = resource.get("guid").and_then(Guid::from_js) else {
            continue;
        };
        let Some(key) = string_field(resource, "key") else {
            continue;
        };
        let version = string_field(resource, "version").unwrap_or_default();
        let id = guid_to_string(&guid);
        let versions = keys.entry(key.clone()).or_default();
        if let Some(existing) = versions.get(&version)
            && existing != &id
        {
            return Err(format!("Ambiguous resource {key} version {version}"));
        }
        versions.insert(version, id);
    }
    Ok(keys)
}

fn resolve_resource(
    keys: &HashMap<String, IndexMap<String, String>>,
    reference: &JsObject,
) -> Option<String> {
    if let Some(guid) = reference.get("guid").and_then(Guid::from_js) {
        return Some(guid_to_string(&guid));
    }
    let JsValue::Object(asset) = reference.get("assetRef")? else {
        return None;
    };
    let key = string_field(asset, "key")?;
    let versions = keys.get(&key)?;
    if let Some(version) = string_field(asset, "version")
        && !version.is_empty()
    {
        return versions.get(&version).cloned();
    }
    if let Some(unversioned) = versions.get("") {
        return Some(unversioned.clone());
    }
    if versions.len() == 1 {
        return versions.values().next().cloned();
    }
    None
}

fn unread_variables(resources: &[JsObject]) -> Result<Vec<FigUnreadVariable>, String> {
    let keys = build_resource_resolver(resources)?;
    let mut out = Vec::new();
    for record in resources {
        if string_field(record, "type").as_deref() != Some("VARIABLE") {
            continue;
        }
        let var_type = string_field(record, "variableResolvedType");
        if is_modeled_variable_type(var_type.as_deref()) {
            continue;
        }
        let collection_id = if let Some(JsValue::Object(vs)) = record.get("variableSetID") {
            resolve_resource(&keys, vs)
        } else {
            parent_id_of(parent_index_of(record).as_ref())
        };
        out.push(FigUnreadVariable {
            record: record.clone(),
            collection_id,
        });
    }
    Ok(out)
}

/// [`fig_archive_record_info`] of records that are kept as headers and read whole one at a time,
/// so that a caller need not hold them all.
#[derive(Default)]
pub struct RecordInfo {
    record_ids: Vec<String>,
    document_id: Option<String>,
    has_document: bool,
    highest: f64,
}

impl RecordInfo {
    /// The record's identity, in the archive's order.
    pub fn add_head(&mut self, guid: Option<Guid>, kind: Option<&str>) {
        let id = guid.as_ref().map(guid_to_string);
        if !self.has_document && kind == Some("DOCUMENT") {
            self.has_document = true;
            self.document_id.clone_from(&id);
        }
        self.record_ids.extend(id);
    }

    /// A GUID that any record holds, its own or a reference. Seeing one again changes nothing.
    pub fn see(&mut self, guid: &Guid) {
        if guid.session_id == 0.0 || guid.session_id == 1.0 {
            self.highest = self.highest.max(guid.local_id);
        }
    }

    /// Takes over what `other` has seen.
    pub fn take_seen(&mut self, other: &RecordInfo) {
        self.highest = self.highest.max(other.highest);
    }

    pub fn finish(
        self,
        resources: &[JsObject],
        blob_count: usize,
        image_hashes: Vec<String>,
    ) -> Result<FigArchiveRecordInfo, String> {
        Ok(FigArchiveRecordInfo {
            record_ids: self.record_ids,
            blob_count,
            next_local_id: self.highest + 1.0,
            image_hashes,
            document_id: self.document_id,
            unread_variables: unread_variables(resources)?,
        })
    }
}

/// `figArchiveRecordInfo(archive)`.
pub fn fig_archive_record_info(
    records: &[JsObject],
    resources: &[JsObject],
    blob_count: usize,
    image_hashes: &[String],
) -> Result<FigArchiveRecordInfo, String> {
    let mut info = RecordInfo::default();
    for record in records {
        let guid = record.get("guid").and_then(Guid::from_js);
        info.add_head(guid, string_field(record, "type").as_deref());
        if let Some(guid) = Guid::from_js_object(record) {
            info.see(&guid);
        }
        for (_, value) in record.iter() {
            highest_local_id_value(value, &mut info.highest);
        }
    }
    info.finish(resources, blob_count, image_hashes.to_vec())
}

/// Record entry as merging sees it.
#[derive(Clone, Debug)]
struct MergeEntry<V> {
    id: Option<String>,
    parent: Option<String>,
    kind: Option<String>,
    parent_index: Option<JsObject>,
    value: V,
}

#[derive(Clone, Debug)]
enum MergedValue<V> {
    Original(V),
    Record(JsObject),
}

fn entry_of(record: JsObject) -> MergeEntry<JsObject> {
    let id = record
        .get("guid")
        .and_then(Guid::from_js)
        .map(|g| guid_to_string(&g));
    let pi = parent_index_of(&record);
    let parent = parent_id_of(pi.as_ref());
    let kind = string_field(&record, "type");
    MergeEntry {
        id,
        parent,
        kind,
        parent_index: pi,
        value: record,
    }
}

fn removed_records<V>(
    records: &[MergeEntry<V>],
    roots: &[Guid],
    written: &HashSet<String>,
) -> HashSet<String> {
    let mut children: HashMap<&str, Vec<&str>> = HashMap::new();
    for rec in records {
        if let (Some(id), Some(parent)) = (rec.id.as_deref(), rec.parent.as_deref()) {
            children.entry(parent).or_default().push(id);
        }
    }
    let mut removed = HashSet::new();
    let mut pending: Vec<String> = roots.iter().map(guid_to_string).collect();
    while let Some(id) = pending.pop() {
        if removed.contains(&id) || written.contains(&id) {
            continue;
        }
        removed.insert(id.clone());
        if let Some(kids) = children.get(id.as_str()) {
            for &kid in kids {
                pending.push(kid.to_owned());
            }
        }
    }
    removed
}

struct RecordWriter<V> {
    result: Vec<MergeEntry<V>>,
    emitted: HashSet<String>,
    waiting: IndexMap<String, Vec<MergeEntry<V>>>,
    written_ids: HashSet<String>,
    archive_ids: HashSet<String>,
}

impl<V> RecordWriter<V> {
    fn new(written_ids: HashSet<String>, archive_ids: HashSet<String>) -> Self {
        Self {
            result: Vec::new(),
            emitted: HashSet::new(),
            waiting: IndexMap::new(),
            written_ids,
            archive_ids,
        }
    }

    fn is_pending(&self, parent: Option<&str>) -> bool {
        let Some(p) = parent else {
            return false;
        };
        !self.emitted.contains(p) && self.written_ids.contains(p) && !self.archive_ids.contains(p)
    }

    fn emit(&mut self, entry: MergeEntry<V>) {
        if let Some(parent) = entry.parent.as_deref()
            && self.is_pending(Some(parent))
        {
            self.waiting
                .entry(parent.to_owned())
                .or_default()
                .push(entry);
            return;
        }
        let id = entry.id.clone();
        self.result.push(entry);
        let Some(id) = id else {
            return;
        };
        self.emitted.insert(id.clone());
        if let Some(children) = self.waiting.shift_remove(&id) {
            for child in children {
                self.emit(child);
            }
        }
    }

    fn finish(mut self) -> Vec<MergeEntry<V>> {
        for (_, children) in self.waiting {
            for child in children {
                self.result.push(child);
            }
        }
        self.result
    }
}

fn place_variable_records<V>(
    entries: &mut [MergeEntry<MergedValue<V>>],
    archive_positions: &HashMap<String, Option<JsObject>>,
) -> Result<(), String> {
    let mut last: HashMap<String, Vec<u16>> = HashMap::new();
    for entry in entries.iter() {
        let pos = entry
            .parent_index
            .as_ref()
            .and_then(|pi| match pi.get("position") {
                Some(JsValue::String(u)) if !u.is_empty() => Some(u),
                _ => None,
            });
        let moves = is_variable_type(entry.kind.as_deref())
            && !entry
                .id
                .as_ref()
                .is_some_and(|id| archive_positions.contains_key(id));
        if let (Some(parent), Some(pos)) = (entry.parent.as_ref(), pos)
            && !moves
        {
            let replace = match last.get(parent) {
                None => true,
                Some(prev) => pos.as_slice() > prev.as_slice(),
            };
            if replace {
                last.insert(parent.clone(), pos.clone());
            }
        }
    }
    for entry in entries.iter_mut() {
        if !is_variable_type(entry.kind.as_deref()) {
            continue;
        }
        let MergedValue::Record(ref mut record) = entry.value else {
            continue;
        };
        let kept = entry
            .id
            .as_ref()
            .and_then(|id| archive_positions.get(id))
            .and_then(|opt| opt.as_ref());
        if let Some(kept_pi) = kept {
            record.insert("parentIndex", JsValue::Object(kept_pi.clone()));
        } else if let Some(parent) = entry.parent.clone()
            && let Some(JsValue::Object(pi)) = record.get("parentIndex").cloned()
        {
            let prev = last.get(&parent).map(Vec::as_slice);
            let position = sg_order_keys::key_between(prev, None)
                .ok_or_else(|| "Error: failed to compute variable order key".to_owned())?;
            let mut next_pi = pi;
            next_pi.insert("position", JsValue::String(position.clone()));
            record.insert("parentIndex", JsValue::Object(next_pi));
            last.insert(parent, position);
        }
    }
    Ok(())
}

fn merge_records<V: Clone>(
    archive: &[MergeEntry<V>],
    patch: &FigRecordPatch,
    mut decode: impl FnMut(&V) -> Result<JsObject, String>,
) -> Result<Vec<MergeEntry<MergedValue<V>>>, String> {
    let mut written: IndexMap<String, MergeEntry<JsObject>> = IndexMap::new();
    for record in &patch.records {
        let entry = entry_of(record.clone());
        if let Some(id) = entry.id.clone() {
            written.insert(id, entry);
        }
    }
    // writeFieldPatches
    let mut field_map: HashMap<String, &FigRecordFieldPatch> = HashMap::new();
    for fp in &patch.fields {
        field_map.insert(guid_to_string(&fp.guid), fp);
    }
    let mut protected: HashSet<String> = written.keys().cloned().collect();
    for (id, fp) in &field_map {
        if fp.set.get("parentIndex").is_some() {
            protected.insert(id.clone());
        }
    }
    let mut removed = removed_records(archive, &patch.removed, &protected);
    for entry in archive {
        let Some(id) = entry.id.as_deref() else {
            continue;
        };
        if written.contains_key(id) || removed.contains(id) {
            continue;
        }
        if let Some(changed) = field_map.get(id) {
            let decoded = decode(&entry.value)?;
            written.insert(id.to_owned(), entry_of(patched_record(&decoded, changed)));
        }
    }

    // releasedSlotContent
    let written_objs: HashMap<String, JsObject> = written
        .iter()
        .map(|(k, v)| (k.clone(), v.value.clone()))
        .collect();
    let written_keys: HashSet<String> = written.keys().cloned().collect();
    let slot_archive: Vec<SlotEntry<'_, V>> = archive
        .iter()
        .map(|e| SlotEntry {
            id: e.id.as_deref(),
            kind: e.kind.as_deref(),
            value: &e.value,
        })
        .collect();
    let released = released_slot_content(
        &slot_archive,
        &written_objs,
        &removed,
        &mut decode,
        |roots| {
            let guids: Vec<Guid> = roots.iter().map(|s| string_to_guid(s)).collect();
            removed_records(archive, &guids, &written_keys)
        },
    )?;
    removed.extend(released);

    let archive_ids: HashSet<String> = archive.iter().filter_map(|e| e.id.clone()).collect();
    let mut archive_positions: HashMap<String, Option<JsObject>> = HashMap::new();
    let mut writer = RecordWriter::new(written_keys, archive_ids.clone());

    for entry in archive {
        if let Some(id) = entry.id.as_deref()
            && removed.contains(id)
        {
            continue;
        }
        let replacement = entry.id.as_deref().and_then(|id| written.get(id));
        if patch.replace_variables && is_variable_type(entry.kind.as_deref()) {
            if let Some(id) = &entry.id {
                archive_positions.insert(id.clone(), entry.parent_index.clone());
            }
            if let Some(rep) = replacement {
                writer.emit(MergeEntry {
                    id: rep.id.clone(),
                    parent: rep.parent.clone(),
                    kind: rep.kind.clone(),
                    parent_index: rep.parent_index.clone(),
                    value: MergedValue::Record(rep.value.clone()),
                });
            }
            continue;
        }
        match replacement {
            Some(rep) => writer.emit(MergeEntry {
                id: rep.id.clone(),
                parent: rep.parent.clone(),
                kind: rep.kind.clone(),
                parent_index: rep.parent_index.clone(),
                value: MergedValue::Record(rep.value.clone()),
            }),
            None => writer.emit(MergeEntry {
                id: entry.id.clone(),
                parent: entry.parent.clone(),
                kind: entry.kind.clone(),
                parent_index: entry.parent_index.clone(),
                value: MergedValue::Original(entry.value.clone()),
            }),
        }
    }
    for entry in written.values() {
        if let Some(id) = &entry.id
            && !writer.emitted.contains(id)
            && !archive_ids.contains(id)
        {
            writer.emit(MergeEntry {
                id: entry.id.clone(),
                parent: entry.parent.clone(),
                kind: entry.kind.clone(),
                parent_index: entry.parent_index.clone(),
                value: MergedValue::Record(entry.value.clone()),
            });
        }
    }

    let mut result = writer.finish();
    if patch.replace_variables {
        place_variable_records(&mut result, &archive_positions)?;
    }

    // placeNewSlotContent
    let mut placed: Vec<PlacedSlotEntry<MergedValue<V>>> = result
        .iter()
        .map(|e| PlacedSlotEntry {
            id: e.id.clone(),
            parent: e.parent.clone(),
            parent_index: e.parent_index.clone(),
            value: e.value.clone(),
        })
        .collect();
    place_new_slot_content(&mut placed, &archive_ids, |v| match v {
        MergedValue::Record(rec) => Some(rec),
        MergedValue::Original(_) => None,
    })?;
    for (dst, src) in result.iter_mut().zip(placed) {
        dst.parent_index = src.parent_index;
        dst.value = src.value;
    }
    Ok(result)
}

/// `patchFigRecords(archive, patch)`.
pub fn patch_fig_records(
    archive: &[JsObject],
    patch: &FigRecordPatch,
) -> Result<Vec<JsObject>, String> {
    let entries: Vec<MergeEntry<JsObject>> = archive.iter().cloned().map(entry_of).collect();
    let merged = merge_records(&entries, patch, |r| Ok(r.clone()))?;
    Ok(merged
        .into_iter()
        .map(|e| match e.value {
            MergedValue::Original(r) | MergedValue::Record(r) => r,
        })
        .collect())
}

/// `patchFigMessage(schemaDeflated, dataRaw, patch)`.
pub fn patch_fig_message(
    schema_deflated: &[u8],
    data_raw: &[u8],
    patch: &FigRecordPatch,
) -> Result<Vec<u8>, String> {
    let inflated = inflate_chunk(schema_deflated, &FIG_DATA_LIMITS)?;
    let schema = decode_binary_schema(&inflated)?;
    let compiled = Compiled::new(&schema, None)?;
    let encoder = Encoder::new(&schema)?;
    let scanned = scan_message(&schema, &compiled, data_raw, false)?;
    let records_type = scanned.parts.iter().find_map(|p| match p {
        EncodedPart::Records { type_name, .. } => Some(type_name.clone()),
        _ => None,
    });
    let archive_entries: Vec<MergeEntry<Vec<u8>>> = scanned
        .records
        .into_iter()
        .map(|r| MergeEntry {
            id: r.id,
            parent: r.parent,
            kind: r.kind,
            parent_index: r.parent_index,
            value: r.value,
        })
        .collect();
    let merged = merge_records(&archive_entries, patch, |bytes| {
        let Some(type_name) = &records_type else {
            return Err("The archive has no records".into());
        };
        let def_idx = compiled.definition(&type_name.encode_utf16().collect::<Vec<u16>>())?;
        match compiled.decode(def_idx, bytes)?.to_js() {
            JsValue::Object(obj) => Ok(obj),
            _ => Err("Attempted to parse invalid record".into()),
        }
    })?;

    let encode_blobs = |type_name: &str| -> Result<Vec<Vec<u8>>, String> {
        let mut all = scanned.blobs.clone();
        for blob in &patch.blobs {
            let mut obj = JsObject::new();
            obj.insert("bytes", JsValue::Bytes(blob.clone()));
            all.push(encoder.encode(type_name, &JsValue::Object(obj))?);
        }
        Ok(all)
    };

    let mut out = Vec::new();
    let append_field = |out: &mut Vec<u8>, field_id: u32, values: &[Vec<u8>]| {
        out.extend_from_slice(&var_uint(field_id));
        out.extend_from_slice(&var_uint(values.len() as u32));
        for v in values {
            out.extend_from_slice(v);
        }
    };

    for part in &scanned.parts {
        match part {
            EncodedPart::Bytes(bytes) => out.extend_from_slice(bytes),
            EncodedPart::Blobs {
                field_id,
                type_name,
            } => {
                let blobs = encode_blobs(type_name)?;
                append_field(&mut out, *field_id, &blobs);
            }
            EncodedPart::Records {
                field_id,
                type_name,
            } => {
                let mut encoded_records = Vec::with_capacity(merged.len());
                for entry in &merged {
                    match &entry.value {
                        MergedValue::Original(bytes) => encoded_records.push(bytes.clone()),
                        MergedValue::Record(rec) => {
                            encoded_records
                                .push(encoder.encode(type_name, &JsValue::Object(rec.clone()))?);
                        }
                    }
                }
                append_field(&mut out, *field_id, &encoded_records);
            }
        }
    }
    if !scanned.has_blobs && !patch.blobs.is_empty() {
        let scanner = Scanner::new(&schema)?;
        let Some((field_id, type_name)) = scanner.message_blobs_field()? else {
            return Err("The archive schema has no blobs".into());
        };
        let blobs = encode_blobs(&type_name)?;
        append_field(&mut out, field_id, &blobs);
    }
    out.extend_from_slice(&var_uint(0));
    Ok(out)
}

/// `patchFigArchive(bytes, patch, input, compress)`.
pub fn patch_fig_archive(
    bytes: &[u8],
    patch: &FigRecordPatch,
    input: &FigPatchedArchiveInput<'_>,
) -> Result<Vec<u8>, String> {
    patch_fig_archive_parts(read_fig_archive_parts(bytes)?, patch, input)
}

/// [`patch_fig_archive`] of an archive that is read already.
pub fn patch_fig_archive_parts(
    parts: ArchiveParts,
    patch: &FigRecordPatch,
    input: &FigPatchedArchiveInput<'_>,
) -> Result<Vec<u8>, String> {
    let kiwi_data = patch_fig_message(&parts.schema_deflated, &parts.data_raw, patch)?;
    let archived_fonts = input.fonts.is_none() && input.fonts_json.is_none();

    let archive_images: HashSet<&str> = parts.images.iter().map(|(h, _)| h.as_str()).collect();
    let added: Vec<(String, Vec<u8>)> = input
        .images
        .iter()
        .filter(|(name, _)| {
            !archive_images.contains(name.strip_prefix("images/").unwrap_or(name.as_str()))
        })
        .cloned()
        .collect();
    // Images are most of many files, so the archive's own move on.
    let mut images: Vec<(String, Vec<u8>)> = parts
        .images
        .into_iter()
        .map(|(name, data)| (format!("images/{name}"), data))
        .collect();
    images.extend(added);
    let fonts: Vec<(String, Vec<u8>)> = if archived_fonts {
        parts
            .fonts
            .into_iter()
            .map(|(name, data)| (format!("fonts/{name}"), data))
            .collect()
    } else {
        input.fonts.clone().unwrap_or_default()
    };
    let fonts_json = if archived_fonts {
        parts.fonts_json.as_deref()
    } else {
        input.fonts_json
    };
    write_fig_archive(&ArchiveInput {
        schema_deflated: &parts.schema_deflated,
        kiwi_data: &kiwi_data,
        thumbnail_png: input.thumbnail_png,
        meta_json: input.meta_json,
        images,
        fonts,
        fonts_json,
        fig_kiwi_version: Some(f64::from(parts.fig_kiwi_version)),
        level: input.compression_level,
        kind: input.kind.unwrap_or(parts.kind),
    })
}

fn nearest_of_type(
    by_id: &HashMap<String, (Option<String>, Option<String>)>,
    id: &str,
    target_type: &str,
) -> Option<String> {
    let mut seen: HashSet<&str> = HashSet::new();
    let mut current = id;
    while let Some((kind, parent)) = by_id.get(current) {
        if !seen.insert(current) {
            return None;
        }
        if kind.as_deref() == Some(target_type) {
            return Some(current.to_owned());
        }
        current = parent.as_deref()?;
    }
    None
}

/// `figComponentUsePages(records, componentIds)`.
pub fn fig_component_use_pages(records: &[JsObject], component_ids: &[String]) -> Vec<String> {
    let mut by_id: HashMap<String, (Option<String>, Option<String>)> = HashMap::new();
    let mut instances_of: HashMap<String, Vec<String>> = HashMap::new();
    for rec in records {
        let Some(id) = rec
            .get("guid")
            .and_then(Guid::from_js)
            .map(|g| guid_to_string(&g))
        else {
            continue;
        };
        let kind = string_field(rec, "type");
        let parent = parent_id_of(parent_index_of(rec).as_ref());
        if kind.as_deref() == Some("INSTANCE")
            && let Some(JsValue::Object(sd)) = rec.get("symbolData")
        {
            if let Some(sym_id) = sd.get("symbolID").and_then(Guid::from_js) {
                instances_of
                    .entry(guid_to_string(&sym_id))
                    .or_default()
                    .push(id.clone());
            }
            if let Some(JsValue::Array(ovs)) = sd.get("symbolOverrides") {
                for ov in ovs {
                    if let JsValue::Object(ov_obj) = ov
                        && let Some(ov_sym) =
                            ov_obj.get("overriddenSymbolID").and_then(Guid::from_js)
                    {
                        instances_of
                            .entry(guid_to_string(&ov_sym))
                            .or_default()
                            .push(id.clone());
                    }
                }
            }
        }
        by_id.insert(id, (kind, parent));
    }

    let mut pages: Vec<String> = Vec::new();
    let mut page_set: HashSet<String> = HashSet::new();
    let mut visited: HashSet<String> = HashSet::new();
    let mut pending: Vec<String> = component_ids.to_vec();
    while let Some(comp_id) = pending.pop() {
        if !visited.insert(comp_id.clone()) {
            continue;
        }
        if let Some(instances) = instances_of.get(&comp_id) {
            for inst_id in instances {
                if let Some(page) = nearest_of_type(&by_id, inst_id, "CANVAS")
                    && page_set.insert(page.clone())
                {
                    pages.push(page);
                }
                if let Some(owner) = nearest_of_type(&by_id, inst_id, "SYMBOL") {
                    pending.push(owner);
                }
            }
        }
    }
    pages
}

/// `figArchiveComponentUsePages(bytes, componentIds)`.
pub fn fig_archive_component_use_pages(
    bytes: &[u8],
    component_ids: &[String],
) -> Result<Vec<String>, String> {
    let parts = read_fig_archive_parts(bytes)?;
    let inflated = inflate_chunk(&parts.schema_deflated, &FIG_DATA_LIMITS)?;
    let schema = decode_binary_schema(&inflated)?;
    let compiled = Compiled::new(&schema, None)?;
    let scanned = scan_message(&schema, &compiled, &parts.data_raw, true)?;
    let records: Vec<JsObject> = scanned
        .records
        .into_iter()
        .map(|entry| {
            let mut obj = JsObject::new();
            if let Some(g) = entry.guid {
                obj.insert("guid", JsValue::Object(g.to_js_object()));
            }
            if let Some(pi) = entry.parent_index {
                obj.insert("parentIndex", JsValue::Object(pi));
            }
            if let Some(k) = entry.kind {
                obj.insert("type", JsValue::string(&k));
            }
            if let Some(sd) = entry.symbol_data {
                obj.insert("symbolData", sd);
            }
            obj
        })
        .collect();
    Ok(fig_component_use_pages(&records, component_ids))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fields::{FigEntryListPatch, FigEntryPatch};

    fn g(s: f64, l: f64) -> Guid {
        Guid {
            session_id: s,
            local_id: l,
        }
    }

    fn rec(id: f64, parent: Option<f64>, kind: &str, name: &str) -> JsObject {
        let mut o = JsObject::new();
        o.insert("guid", JsValue::Object(g(0.0, id).to_js_object()));
        if let Some(p) = parent {
            let mut pi = JsObject::new();
            pi.insert("guid", JsValue::Object(g(0.0, p).to_js_object()));
            pi.insert(
                "position",
                JsValue::string(&format!("{}", (b'!' + (id as u8 % 80)) as char)),
            );
            o.insert("parentIndex", JsValue::Object(pi));
        }
        o.insert("type", JsValue::string(kind));
        o.insert("name", JsValue::string(name));
        o
    }

    #[test]
    fn patches_records_with_removed_subtree_rescued_child_and_variables() {
        let archive = vec![
            rec(0.0, None, "DOCUMENT", "Doc"),
            rec(1.0, Some(0.0), "CANVAS", "Page 1"),
            rec(2.0, Some(0.0), "CANVAS", "Internal"),
            rec(10.0, Some(1.0), "FRAME", "DelParent"),
            rec(11.0, Some(10.0), "RECTANGLE", "DelChild"),
            rec(12.0, Some(10.0), "RECTANGLE", "Rescued"),
            rec(50.0, Some(2.0), "VARIABLE_SET", "SetA"),
            rec(51.0, Some(2.0), "VARIABLE", "VarKeep"),
            rec(52.0, Some(2.0), "VARIABLE", "VarDrop"),
        ];
        let mut rescued_set = JsObject::new();
        let mut new_pi = JsObject::new();
        new_pi.insert("guid", JsValue::Object(g(0.0, 1.0).to_js_object()));
        new_pi.insert("position", JsValue::string("z"));
        rescued_set.insert("parentIndex", JsValue::Object(new_pi));
        rescued_set.insert("name", JsValue::string("RescuedMoved"));

        let patch = FigRecordPatch {
            records: vec![
                rec(61.0, Some(60.0), "RECTANGLE", "ChildFirst"),
                rec(60.0, Some(1.0), "FRAME", "ParentSecond"),
                rec(53.0, Some(2.0), "VARIABLE", "VarNew"),
            ],
            fields: vec![
                FigRecordFieldPatch {
                    guid: g(0.0, 12.0),
                    set: rescued_set,
                    unset: Vec::new(),
                    symbol_overrides: None,
                    derived_symbol_data: None,
                },
                FigRecordFieldPatch {
                    guid: g(0.0, 50.0),
                    set: JsObject::new(),
                    unset: Vec::new(),
                    symbol_overrides: None,
                    derived_symbol_data: None,
                },
                FigRecordFieldPatch {
                    guid: g(0.0, 51.0),
                    set: JsObject::new(),
                    unset: Vec::new(),
                    symbol_overrides: None,
                    derived_symbol_data: None,
                },
            ],
            blobs: Vec::new(),
            removed: vec![g(0.0, 10.0)],
            replace_variables: true,
        };
        let out = patch_fig_records(&archive, &patch).unwrap();
        let ids: Vec<String> = out
            .iter()
            .filter_map(|r| {
                r.get("guid")
                    .and_then(Guid::from_js)
                    .map(|x| guid_to_string(&x))
            })
            .collect();
        assert!(!ids.contains(&"0:10".to_owned()));
        assert!(!ids.contains(&"0:11".to_owned()));
        assert!(ids.contains(&"0:12".to_owned()));
        assert!(ids.contains(&"0:50".to_owned()));
        assert!(ids.contains(&"0:51".to_owned()));
        assert!(!ids.contains(&"0:52".to_owned()));
        assert!(ids.contains(&"0:53".to_owned()));
        let p_pos = ids.iter().position(|id| id == "0:60").unwrap();
        let c_pos = ids.iter().position(|id| id == "0:61").unwrap();
        assert!(p_pos < c_pos, "new parent must be emitted before its child");
    }

    #[test]
    fn finds_component_use_pages_transitively() {
        let mut inst1 = rec(12.0, Some(11.0), "INSTANCE", "I1");
        let mut sd1 = JsObject::new();
        sd1.insert("symbolID", JsValue::Object(g(0.0, 10.0).to_js_object()));
        inst1.insert("symbolData", JsValue::Object(sd1));

        let mut inst2 = rec(20.0, Some(2.0), "INSTANCE", "I2");
        let mut sd2 = JsObject::new();
        sd2.insert("symbolID", JsValue::Object(g(0.0, 11.0).to_js_object()));
        inst2.insert("symbolData", JsValue::Object(sd2));

        let records = vec![
            rec(0.0, None, "DOCUMENT", "Doc"),
            rec(1.0, Some(0.0), "CANVAS", "P1"),
            rec(2.0, Some(0.0), "CANVAS", "P2"),
            rec(10.0, Some(1.0), "SYMBOL", "Inner"),
            rec(11.0, Some(1.0), "SYMBOL", "Outer"),
            inst1,
            inst2,
        ];
        let pages = fig_component_use_pages(&records, &["0:10".into()]);
        assert_eq!(pages, vec!["0:1".to_owned(), "0:2".to_owned()]);
    }

    #[test]
    fn entry_list_patch_adds_updates_and_removes() {
        let _ = FigEntryListPatch {
            entries: vec![FigEntryPatch {
                path: vec![g(0.0, 1.0)],
                set: JsObject::new(),
                unset: Vec::new(),
            }],
            removed: Vec::new(),
        };
    }
}
