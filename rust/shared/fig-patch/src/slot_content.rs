//! `packages/fig/src/record-patch/slot-content.ts`: tracking slot content frames assigned by
//! instances, releasing orphaned frames, and placing new slot content frames on the internal
//! canvas.

use std::collections::{HashMap, HashSet};

use js_value::{JsObject, JsValue};

use crate::fields::{Guid, guid_to_string, is_unset_guid};

/// `assignedSlotContent(value)`: `value?.slotContentIdValue?.guid` unless unset.
fn assigned_slot_content(value: Option<&JsValue>) -> Option<Guid> {
    let JsValue::Object(obj) = value? else {
        return None;
    };
    let JsValue::Object(slot) = obj.get("slotContentIdValue")? else {
        return None;
    };
    let guid = Guid::from_js(slot.get("guid")?)?;
    if is_unset_guid(&guid) {
        None
    } else {
        Some(guid)
    }
}

/// `forEachOverrideRecord(record, visit)`: visits `record` and every nested `symbolOverrides`.
fn visit_override_records(record: &JsObject, visit: &mut impl FnMut(&JsObject)) {
    visit(record);
    if let Some(JsValue::Object(sd)) = record.get("symbolData")
        && let Some(JsValue::Array(overrides)) = sd.get("symbolOverrides")
    {
        for item in overrides {
            if let JsValue::Object(nested) = item {
                visit_override_records(nested, visit);
            }
        }
    }
}

/// `assignedSlotContentIds(record)`: content frames a record assigns, to its own slots and through
/// its overrides to the slots of instances nested in it, as `session:local`.
pub fn assigned_slot_content_ids(record: &JsObject) -> Vec<String> {
    let mut ids = Vec::new();
    visit_override_records(record, &mut |entry| {
        let Some(JsValue::Array(assignments)) = entry.get("componentPropAssignments") else {
            return;
        };
        for item in assignments {
            let JsValue::Object(assignment) = item else {
                continue;
            };
            let var_val = match assignment.get("varValue") {
                Some(JsValue::Object(vv)) => vv.get("value"),
                _ => None,
            };
            let guid = assigned_slot_content(var_val)
                .or_else(|| assigned_slot_content(assignment.get("value")));
            if let Some(guid) = guid {
                ids.push(guid_to_string(&guid));
            }
        }
    });
    ids
}

/// Minimal archive entry view for `released_slot_content`.
pub struct SlotEntry<'a, V> {
    pub id: Option<&'a str>,
    pub kind: Option<&'a str>,
    pub value: &'a V,
}

/// `releasedSlotContent(archive, written, removed, decode, below)`.
pub fn released_slot_content<V>(
    archive: &[SlotEntry<'_, V>],
    written: &HashMap<String, JsObject>,
    removed: &HashSet<String>,
    mut decode: impl FnMut(&V) -> Result<JsObject, String>,
    mut below: impl FnMut(&[String]) -> HashSet<String>,
) -> Result<HashSet<String>, String> {
    let mut kept = HashSet::new();
    for record in written.values() {
        for id in assigned_slot_content_ids(record) {
            kept.insert(id);
        }
    }
    let mut released = HashSet::new();
    let collect_roots = |ids: &HashSet<String>,
                         decode: &mut dyn FnMut(&V) -> Result<JsObject, String>,
                         released: &HashSet<String>|
     -> Result<Vec<String>, String> {
        let mut out = Vec::new();
        for entry in archive {
            if entry.kind == Some("INSTANCE")
                && let Some(id) = entry.id
                && ids.contains(id)
            {
                let decoded = decode(entry.value)?;
                for content_id in assigned_slot_content_ids(&decoded) {
                    if !kept.contains(&content_id)
                        && !released.contains(&content_id)
                        && !removed.contains(&content_id)
                    {
                        out.push(content_id);
                    }
                }
            }
        }
        Ok(out)
    };
    let mut initial: HashSet<String> = written.keys().cloned().collect();
    initial.extend(removed.iter().cloned());
    let mut pending = collect_roots(&initial, &mut decode, &released)?;
    while !pending.is_empty() {
        let gone: HashSet<String> = below(&pending)
            .into_iter()
            .filter(|id| !released.contains(id) && !removed.contains(id))
            .collect();
        for id in &gone {
            released.insert(id.clone());
        }
        pending = collect_roots(&gone, &mut decode, &released)?;
    }
    Ok(released)
}

/// Entry shape mutated by `place_new_slot_content`.
pub struct PlacedSlotEntry<V> {
    pub id: Option<String>,
    pub parent: Option<String>,
    pub parent_index: Option<JsObject>,
    pub value: V,
}

/// `placeNewSlotContent(entries, archiveIds)`: new content frames go after the last record on
/// their canvas, as new variables do.
pub fn place_new_slot_content<V>(
    entries: &mut [PlacedSlotEntry<V>],
    archive_ids: &HashSet<String>,
    mut record_mut: impl FnMut(&mut V) -> Option<&mut JsObject>,
) -> Result<(), String> {
    let mut placed_indices = Vec::new();
    for (idx, entry) in entries.iter_mut().enumerate() {
        let is_archived = entry.id.as_ref().is_some_and(|id| archive_ids.contains(id));
        if entry.parent.is_some()
            && !is_archived
            && let Some(rec) = record_mut(&mut entry.value)
            && matches!(rec.get("isSlotContent"), Some(JsValue::Bool(true)))
        {
            placed_indices.push(idx);
        }
    }
    if placed_indices.is_empty() {
        return Ok(());
    }
    let mut last: HashMap<String, Vec<u16>> = HashMap::new();
    for entry in entries.iter() {
        let Some(parent) = &entry.parent else {
            continue;
        };
        let Some(pi) = &entry.parent_index else {
            continue;
        };
        let Some(JsValue::String(pos)) = pi.get("position") else {
            continue;
        };
        if pos.is_empty() {
            continue;
        }
        let replace = match last.get(parent) {
            None => true,
            Some(prev) => pos.as_slice() > prev.as_slice(),
        };
        if replace {
            last.insert(parent.clone(), pos.clone());
        }
    }
    for idx in placed_indices {
        let Some(parent) = entries[idx].parent.clone() else {
            continue;
        };
        let prev = last.get(&parent).map(Vec::as_slice);
        let position = sg_order_keys::key_between(prev, None)
            .ok_or_else(|| "Error: failed to compute slot content order key".to_owned())?;
        if let Some(rec) = record_mut(&mut entries[idx].value)
            && let Some(JsValue::Object(pi)) = rec.get("parentIndex").cloned()
        {
            let mut next_pi = pi;
            next_pi.insert("position", JsValue::String(position.clone()));
            rec.insert("parentIndex", JsValue::Object(next_pi.clone()));
            entries[idx].parent_index = Some(next_pi);
        }
        last.insert(parent, position);
    }
    Ok(())
}
