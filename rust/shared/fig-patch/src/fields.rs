//! `packages/fig/src/record-patch/fields.ts`: field-level record patches and entry-list patching
//! for `symbolOverrides` and `derivedSymbolData`.

use std::collections::{HashMap, HashSet};

use js_json::number_to_string;
use js_value::{JsObject, JsValue};

/// A Figma GUID (`{ sessionID, localID }`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Guid {
    pub session_id: f64,
    pub local_id: f64,
}

pub const UNSET_GUID_PART: f64 = 4_294_967_295.0;

impl Guid {
    pub fn to_js_object(self) -> JsObject {
        let mut obj = JsObject::new();
        obj.insert("sessionID", JsValue::Number(self.session_id));
        obj.insert("localID", JsValue::Number(self.local_id));
        obj
    }

    pub fn from_js_object(obj: &JsObject) -> Option<Self> {
        let session_id = match obj.get("sessionID") {
            Some(JsValue::Number(n)) => *n,
            _ => return None,
        };
        let local_id = match obj.get("localID") {
            Some(JsValue::Number(n)) => *n,
            _ => return None,
        };
        Some(Self {
            session_id,
            local_id,
        })
    }

    pub fn from_js(value: &JsValue) -> Option<Self> {
        match value {
            JsValue::Object(obj) => Self::from_js_object(obj),
            _ => None,
        }
    }
}

/// `guidToString(guid)`: `${sessionID}:${localID}`.
pub fn guid_to_string(guid: &Guid) -> String {
    format!(
        "{}:{}",
        number_to_string(guid.session_id),
        number_to_string(guid.local_id)
    )
}

fn js_parse_int_10(text: &str) -> f64 {
    let s = text.trim_start();
    let bytes = s.as_bytes();
    let mut i = 0;
    let sign = if i < bytes.len() && bytes[i] == b'-' {
        i += 1;
        -1.0
    } else if i < bytes.len() && bytes[i] == b'+' {
        i += 1;
        1.0
    } else {
        1.0
    };
    let start = i;
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        i += 1;
    }
    if i == start {
        return f64::NAN;
    }
    let val = s[start..i].parse::<f64>().unwrap_or(f64::NAN);
    if val == 0.0 && sign < 0.0 {
        -0.0
    } else {
        sign * val
    }
}

/// `stringToGuid(str)` (`packages/kiwi/src/fig/guid.ts:17`).
pub fn string_to_guid(text: &str) -> Guid {
    let stripped = text
        .strip_prefix("VariableID:")
        .or_else(|| text.strip_prefix("VariableCollectionId:"))
        .unwrap_or(text);
    if let Some((a, b)) = stripped.split_once(':')
        && !a.is_empty()
        && !b.is_empty()
        && a.bytes().all(|c| c.is_ascii_digit())
        && b.bytes().all(|c| c.is_ascii_digit())
    {
        return Guid {
            session_id: js_parse_int_10(a),
            local_id: js_parse_int_10(b),
        };
    }
    let mut parts = text.split(':');
    let session_id = parts.next().map_or(f64::NAN, js_parse_int_10);
    let local_id = parts.next().map_or(f64::NAN, js_parse_int_10);
    Guid {
        session_id,
        local_id,
    }
}

/// `isUnsetGuid(guid)`.
pub fn is_unset_guid(guid: &Guid) -> bool {
    guid.session_id == UNSET_GUID_PART && guid.local_id == UNSET_GUID_PART
}

/// One entry of a list addressed by layer path: the fields an edit set on it and dropped.
#[derive(Clone, Debug, PartialEq)]
pub struct FigEntryPatch {
    pub path: Vec<Guid>,
    pub set: JsObject,
    pub unset: Vec<String>,
}

/// What an edit changed in a list of entries addressed by layer path.
#[derive(Clone, Debug, PartialEq)]
pub struct FigEntryListPatch {
    pub entries: Vec<FigEntryPatch>,
    pub removed: Vec<Vec<Guid>>,
}

/// Fields an edit changed in a record the archive holds.
#[derive(Clone, Debug, PartialEq)]
pub struct FigRecordFieldPatch {
    pub guid: Guid,
    pub set: JsObject,
    pub unset: Vec<String>,
    pub symbol_overrides: Option<FigEntryListPatch>,
    pub derived_symbol_data: Option<FigEntryListPatch>,
}

/// `entryPathKey(path)`: a layer path as a key, matching entries across lists.
pub fn entry_path_key(path: &[Guid]) -> String {
    path.iter()
        .map(guid_to_string)
        .collect::<Vec<_>>()
        .join("/")
}

/// Extract `entry.guidPath?.guids` from a `JsObject`.
pub fn entry_guids(entry: &JsObject) -> Vec<Guid> {
    let Some(JsValue::Object(gp)) = entry.get("guidPath") else {
        return Vec::new();
    };
    let Some(JsValue::Array(guids)) = gp.get("guids") else {
        return Vec::new();
    };
    guids.iter().filter_map(Guid::from_js).collect()
}

fn guid_path_value(path: &[Guid]) -> JsValue {
    let mut gp = JsObject::new();
    gp.insert(
        "guids",
        JsValue::Array(
            path.iter()
                .map(|g| JsValue::Object(g.to_js_object()))
                .collect(),
        ),
    );
    JsValue::Object(gp)
}

/// `patchedEntries(list, patch)`: `list` with the patch's entries merged in by path.
fn patched_entries(list: &[JsValue], patch: &FigEntryListPatch) -> Vec<JsValue> {
    let removed: HashSet<String> = patch.removed.iter().map(|p| entry_path_key(p)).collect();
    let mut result: Vec<JsObject> = Vec::new();
    for item in list {
        if let JsValue::Object(obj) = item {
            let key = entry_path_key(&entry_guids(obj));
            if !removed.contains(&key) {
                result.push(obj.clone());
            }
        }
    }
    let mut at: HashMap<String, usize> = HashMap::new();
    for (index, entry) in result.iter().enumerate() {
        at.insert(entry_path_key(&entry_guids(entry)), index);
    }
    for change in &patch.entries {
        let key = entry_path_key(&change.path);
        let existing = at.get(&key).copied();
        let mut merged = match existing {
            Some(index) => result[index].clone(),
            None => {
                let mut obj = JsObject::new();
                obj.insert("guidPath", guid_path_value(&change.path));
                obj
            }
        };
        for (k, v) in change.set.iter() {
            merged.insert(k, v.clone());
        }
        for field in &change.unset {
            merged.remove(field.as_str());
        }
        match existing {
            Some(index) => result[index] = merged,
            None => {
                at.insert(key, result.len());
                result.push(merged);
            }
        }
    }
    result.into_iter().map(JsValue::Object).collect()
}

/// `patchedRecord(record, patch)`: an archive record with an edit's fields merged in.
pub fn patched_record(record: &JsObject, patch: &FigRecordFieldPatch) -> JsObject {
    let mut merged = record.clone();
    for (k, v) in patch.set.iter() {
        merged.insert(k, v.clone());
    }
    for field in &patch.unset {
        merged.remove(field.as_str());
    }
    if let Some(overrides_patch) = &patch.symbol_overrides
        && let Some(JsValue::Object(mut symbol_data)) = merged.get("symbolData").cloned()
    {
        let patched_list = {
            let existing = match symbol_data.get("symbolOverrides") {
                Some(JsValue::Array(arr)) => arr.as_slice(),
                _ => &[],
            };
            patched_entries(existing, overrides_patch)
        };
        symbol_data.insert("symbolOverrides", JsValue::Array(patched_list));
        merged.insert("symbolData", JsValue::Object(symbol_data));
    }
    if let Some(derived_patch) = &patch.derived_symbol_data {
        let existing = match merged.get("derivedSymbolData") {
            Some(JsValue::Array(arr)) => arr.clone(),
            _ => Vec::new(),
        };
        merged.insert(
            "derivedSymbolData",
            JsValue::Array(patched_entries(&existing, derived_patch)),
        );
    }
    merged
}

#[cfg(test)]
mod tests {
    use super::*;

    fn g(s: f64, l: f64) -> Guid {
        Guid {
            session_id: s,
            local_id: l,
        }
    }

    #[test]
    fn patches_fields_and_symbol_overrides() {
        let mut rec = JsObject::new();
        rec.insert("guid", JsValue::Object(g(0.0, 5.0).to_js_object()));
        rec.insert("name", JsValue::string("Old"));
        rec.insert("opacity", JsValue::Number(0.5));
        let mut ov = JsObject::new();
        ov.insert("guidPath", guid_path_value(&[g(0.0, 10.0)]));
        ov.insert("name", JsValue::string("Child"));
        let mut sd = JsObject::new();
        sd.insert("symbolID", JsValue::Object(g(0.0, 2.0).to_js_object()));
        sd.insert("symbolOverrides", JsValue::Array(vec![JsValue::Object(ov)]));
        rec.insert("symbolData", JsValue::Object(sd));

        let mut set = JsObject::new();
        set.insert("name", JsValue::string("New"));
        let mut ov_set = JsObject::new();
        ov_set.insert("visible", JsValue::Bool(false));
        let patch = FigRecordFieldPatch {
            guid: g(0.0, 5.0),
            set,
            unset: vec!["opacity".into()],
            symbol_overrides: Some(FigEntryListPatch {
                entries: vec![FigEntryPatch {
                    path: vec![g(0.0, 10.0)],
                    set: ov_set,
                    unset: Vec::new(),
                }],
                removed: Vec::new(),
            }),
            derived_symbol_data: None,
        };
        let out = patched_record(&rec, &patch);
        assert_eq!(out.get("name"), Some(&JsValue::string("New")));
        assert!(out.get("opacity").is_none());
        let Some(JsValue::Object(out_sd)) = out.get("symbolData") else {
            panic!("missing symbolData");
        };
        let Some(JsValue::Array(ovs)) = out_sd.get("symbolOverrides") else {
            panic!("missing symbolOverrides");
        };
        assert_eq!(ovs.len(), 1);
    }

    #[test]
    fn string_to_guid_matches_js_parse_int() {
        assert_eq!(string_to_guid("0:1.5"), g(0.0, 1.0));
        assert_eq!(string_to_guid("0:1.7976931348623157e+308"), g(0.0, 1.0));
        assert_eq!(string_to_guid("-7:0"), g(-7.0, 0.0));
        assert_eq!(string_to_guid("VariableID:12:34"), g(12.0, 34.0));
        assert!(string_to_guid("bad").session_id.is_nan());
    }
}
