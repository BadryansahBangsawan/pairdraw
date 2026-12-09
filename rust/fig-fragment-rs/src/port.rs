//! The Rust port of `packages/fig/src/document/fragment.ts`.

#![forbid(unsafe_code)]

mod jsv;

use serde_json::{Map, Value, json};
use std::collections::HashSet;

use jsv::{Res, defined, prop, strict_equals, to_js_string, truthy};

/// `GENERATED_FRAME_TYPES` from `packages/scene-graph/src/generated/index.ts`.
const GENERATED_FRAME_TYPES: [&str; 3] = ["SHAPE_WITH_TEXT", "STICKY", "CONNECTOR"];

const UNSUPPORTED_FRAGMENT_TYPES: [&str; 12] = [
    "STYLE",
    "STYLE_SET",
    "INTERNAL_ONLY_NODE",
    "WIDGET",
    "STAMP",
    "SHAPE_WITH_TEXT",
    "CODE_BLOCK",
    "TABLE_NODE",
    "TABLE_CELL",
    "SECTION_OVERLAY",
    "SLIDE",
    "VARIABLE_COLLECTION",
];

/// `isUnsupportedFigFragmentType` (`packages/fig/src/node-classification.ts`).
fn unsupported(kind: Option<&Value>) -> bool {
    let kind = match kind {
        None | Some(Value::Null) => "",
        Some(Value::String(s)) => s.as_str(),
        Some(_) => return false,
    };
    UNSUPPORTED_FRAGMENT_TYPES.contains(&kind) && !GENERATED_FRAME_TYPES.contains(&kind)
}

/// `guidToString` (`packages/kiwi/src/fig/guid.ts`).
fn guid_to_string(guid: Option<&Value>) -> Res<String> {
    let session = prop(guid, "sessionID")?;
    let local = prop(guid, "localID")?;
    Ok(format!(
        "{}:{}",
        to_js_string(session.as_ref()),
        to_js_string(local.as_ref())
    ))
}

fn is_type(node: &Value, kind: &str) -> Res<bool> {
    Ok(strict_equals(
        prop(Some(node), "type")?.as_ref(),
        Some(&json!(kind)),
    ))
}

/// The own properties of an object node, for the assignments the original makes in place.
fn fields(node: &mut Value) -> Option<&mut Map<String, Value>> {
    let object = node.as_object_mut()?;
    if jsv::marker(object).is_some_and(|(key, _)| key == "$object") {
        return object.get_mut("$object").and_then(Value::as_object_mut);
    }
    Some(object)
}

/// Replaces or appends a property, as a JS assignment does.
fn assign(node: &mut Value, key: &str, value: Value) {
    if let Some(object) = fields(node) {
        match object.get_mut(key) {
            Some(slot) => *slot = value,
            None => {
                object.insert(key.to_owned(), value);
            }
        }
    }
}

struct Index {
    ids: HashSet<String>,
    reserved: HashSet<String>,
    children: HashSet<String>,
    local_id: u64,
}

impl Index {
    fn new(changes: &[Value]) -> Res<Self> {
        let mut index = Index {
            ids: HashSet::new(),
            reserved: HashSet::new(),
            children: HashSet::new(),
            local_id: 0,
        };
        for node in changes {
            let guid = prop(Some(node), "guid")?;
            if !truthy(guid.as_ref()) {
                return Err("Clipboard fragment node has no GUID".into());
            }
            let id = guid_to_string(guid.as_ref())?;
            if index.ids.contains(&id) {
                return Err(format!("Duplicate fragment source {id}"));
            }
            index.ids.insert(id.clone());
            index.reserved.insert(id);
            let parent_index = prop(Some(node), "parentIndex")?;
            if truthy(parent_index.as_ref()) {
                let parent = guid_to_string(prop(parent_index.as_ref(), "guid")?.as_ref())?;
                index.reserved.insert(parent.clone());
                index.children.insert(parent);
            }
            let symbol_data = prop(Some(node), "symbolData")?;
            let symbol_id = match symbol_data.as_ref() {
                None | Some(Value::Null) => None,
                data => prop(data, "symbolID")?,
            };
            if truthy(symbol_id.as_ref()) {
                index.reserved.insert(guid_to_string(symbol_id.as_ref())?);
            }
        }
        Ok(index)
    }

    fn allocate(&mut self) -> Value {
        while self.reserved.contains(&format!("0:{}", self.local_id)) {
            self.local_id += 1;
        }
        let guid = json!({ "sessionID": 0, "localID": self.local_id });
        self.reserved.insert(format!("0:{}", self.local_id));
        self.local_id += 1;
        guid
    }
}

fn normalize_missing_component(
    node: &mut Value,
    index: &Index,
    options: Option<&Value>,
) -> Res<()> {
    let symbol_data = prop(Some(node), "symbolData")?;
    if !is_type(node, "INSTANCE")? || !truthy(symbol_data.as_ref()) {
        return Ok(());
    }
    let symbol = guid_to_string(prop(symbol_data.as_ref(), "symbolID")?.as_ref())?;
    if index.ids.contains(&symbol) {
        return Ok(());
    }
    let other_keys = match symbol_data.as_ref() {
        Some(Value::Object(o)) => o.keys().any(|key| key != "symbolID"),
        Some(Value::String(s)) => !s.is_empty(),
        Some(Value::Array(items)) => !items.is_empty(),
        _ => false,
    };
    let has_claims = other_keys
        || prop(Some(node), "componentPropAssignments")?.is_some()
        || truthy(prop(Some(node), "derivedSymbolData")?.as_ref());
    let detach = match options {
        None => false,
        options => strict_equals(
            prop(options, "missingComponent")?.as_ref(),
            Some(&json!("detach-empty")),
        ),
    };
    let guid = prop(Some(node), "guid")?;
    if !detach
        || !truthy(guid.as_ref())
        || index.children.contains(&guid_to_string(guid.as_ref())?)
        || has_claims
    {
        return Err(format!("Missing fragment component {symbol}"));
    }
    assign(node, "type", json!("FRAME"));
    if let Some(object) = fields(node) {
        object.shift_remove("symbolData");
    }
    Ok(())
}

/// Port of `normalizeFigFragment` (`packages/fig/src/document/fragment.ts:105`).
pub fn normalize_fig_fragment(
    source: serde_json::Value,
    options: serde_json::Value,
) -> Result<Vec<serde_json::Value>, String> {
    let options = defined(&options).cloned();
    let source = match defined(&source) {
        None => {
            return Err("TypeError: Cannot read properties of undefined (reading 'filter')".into());
        }
        Some(Value::Null) => {
            return Err("TypeError: Cannot read properties of null (reading 'filter')".into());
        }
        Some(Value::Array(items)) => items,
        Some(_) => return Err("TypeError: source.filter is not a function".into()),
    };
    let mut changes = Vec::new();
    for node in source {
        if !unsupported(prop(defined(node), "type")?.as_ref()) {
            changes.push(node.clone());
        }
    }
    let mut index = Index::new(&changes)?;
    let mut documents = Vec::new();
    for node in &changes {
        if is_type(node, "DOCUMENT")? {
            documents.push(node);
        }
    }
    if documents.len() > 1 {
        return Err("Multiple fragment documents".into());
    }
    let document_guid = match documents.first() {
        Some(document) => match prop(Some(document), "guid")? {
            Some(Value::Null) | None => index.allocate(),
            Some(guid) => guid,
        },
        None => index.allocate(),
    };
    if documents.is_empty() {
        changes.insert(0, json!({ "type": "DOCUMENT", "guid": document_guid }));
    }
    let document_id = guid_to_string(Some(&document_guid))?;
    let mut fragment_page: Option<Value> = None;
    for node in &mut changes {
        if is_type(node, "DOCUMENT")? {
            continue;
        }
        let parent_index = prop(Some(node), "parentIndex")?;
        let parent = match parent_index.as_ref() {
            None | Some(Value::Null) => None,
            p => prop(p, "guid")?,
        };
        let position = || -> Res<Value> {
            let position = match parent_index.as_ref() {
                None | Some(Value::Null) => None,
                p => prop(p, "position")?,
            };
            Ok(match position {
                None | Some(Value::Null) => json!("!"),
                Some(p) => p,
            })
        };
        if is_type(node, "CANVAS")? {
            let value = json!({ "guid": document_guid, "position": position()? });
            assign(node, "parentIndex", value);
        } else if !truthy(parent.as_ref())
            || !index.ids.contains(&guid_to_string(parent.as_ref())?)
            || guid_to_string(parent.as_ref())? == document_id
        {
            let page = match &fragment_page {
                Some(page) => page.clone(),
                None => {
                    let page = index.allocate();
                    fragment_page = Some(page.clone());
                    page
                }
            };
            let value = json!({ "guid": page, "position": position()? });
            assign(node, "parentIndex", value);
        }
        normalize_missing_component(node, &index, options.as_ref())?;
    }
    if let Some(page) = fragment_page {
        changes.push(json!({
            "type": "CANVAS",
            "guid": page,
            "name": "Clipboard",
            "parentIndex": { "guid": document_guid, "position": "!" }
        }));
    }
    Ok(changes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::js;

    #[test]
    fn wraps_loose_nodes_in_a_clipboard_page() {
        let source = json!([{ "guid": { "sessionID": 0, "localID": 0 }, "type": "FRAME" }]);
        let out = normalize_fig_fragment(source, js::undefined()).unwrap_or_default();
        assert_eq!(out.len(), 3);
        assert_eq!(out[0]["type"], "DOCUMENT");
        assert_eq!(out[0]["guid"]["localID"], 1);
        assert_eq!(out[2]["name"], "Clipboard");
        assert_eq!(out[1]["parentIndex"]["guid"]["localID"], 2);
    }

    #[test]
    fn rejects_duplicates_and_missing_components() {
        let guid = json!({ "sessionID": 0, "localID": 1 });
        let dup = json!([{ "guid": guid, "type": "FRAME" }, { "guid": guid, "type": "FRAME" }]);
        let err = normalize_fig_fragment(dup, js::undefined());
        assert_eq!(err, Err("Duplicate fragment source 0:1".to_owned()));
        let missing = json!([{ "guid": guid, "type": "INSTANCE", "symbolData": { "symbolID": { "sessionID": 0, "localID": 9 } } }]);
        let detached =
            normalize_fig_fragment(missing, json!({ "missingComponent": "detach-empty" }))
                .unwrap_or_default();
        assert_eq!(detached[1]["type"], "FRAME");
        assert!(detached[1].get("symbolData").is_none());
    }
}
