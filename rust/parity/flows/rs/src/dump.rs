//! The canonical document dump (`rust/parity/flows/ts/dump.ts`, `SCHEMA.md`): ids remapped in
//! creation order, floats rounded to 1e-4, keys sorted, timestamps removed, printed as
//! `JSON.stringify(value, null, 2) + '\n'` with JavaScript's number formatting.

use std::collections::BTreeMap;

use core_editor::e8::value::{OtherKind, V};

/// A plain JSON value whose object keys are kept in order, so the canonical dump can reproduce
/// the exact key order `JSON.stringify` writes.
#[derive(Debug, Clone, PartialEq)]
pub enum Json {
    Null,
    Bool(bool),
    Num(f64),
    Str(String),
    Arr(Vec<Json>),
    Obj(Vec<(String, Json)>),
}

impl Json {
    pub fn get(&self, key: &str) -> Option<&Json> {
        match self {
            Json::Obj(entries) => entries
                .iter()
                .find(|(k, _)| k == key)
                .map(|(_, value)| value),
            _ => None,
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            Json::Str(value) => Some(value),
            _ => None,
        }
    }

    pub fn as_array(&self) -> Option<&[Json]> {
        match self {
            Json::Arr(items) => Some(items),
            _ => None,
        }
    }

    pub fn obj(entries: Vec<(String, Json)>) -> Json {
        Json::Obj(entries)
    }
}

/// Converts an RPC command result (`core_editor::e8::value::V`) as `rust/app/src/rpc.rs`'s
/// `value_json` does: undefined members are omitted, non-finite numbers become null, sets and
/// maps write as `{}`.
pub fn json_from_v(value: &V) -> Json {
    match value {
        V::Undef | V::Null | V::Mixed | V::Func => Json::Null,
        V::Other(OtherKind::Date(text)) => {
            if text == "Invalid" {
                Json::Null
            } else {
                Json::Str(text.clone())
            }
        }
        V::Other(OtherKind::Set(_) | OtherKind::Map(_)) => Json::Obj(Vec::new()),
        V::Other(OtherKind::BigInt(_) | OtherKind::Other) => Json::Null,
        V::Bool(flag) => Json::Bool(*flag),
        V::Num(number) => {
            if number.is_finite() {
                Json::Num(*number)
            } else {
                Json::Null
            }
        }
        V::Str(units) => Json::Str(String::from_utf16_lossy(units)),
        V::Node(id) => Json::Str(String::from_utf16_lossy(&id.0)),
        V::Bytes(bytes) => Json::Arr(
            bytes
                .iter()
                .map(|byte| Json::Num(f64::from(*byte)))
                .collect(),
        ),
        V::Arr(items) => Json::Arr(items.iter().map(json_from_v).collect()),
        V::Obj(fields) => {
            let mut entries = Vec::with_capacity(fields.len());
            for (key, item) in fields {
                if matches!(item, V::Undef) {
                    continue;
                }
                entries.push((String::from_utf16_lossy(key), json_from_v(item)));
            }
            Json::Obj(entries)
        }
    }
}

/// The raw pieces both the live app and the CLI produce.
#[derive(Debug, Clone)]
pub struct RawDocument {
    pub page: Json,
    pub tree: Json,
    pub nodes: Vec<Json>,
    pub selection: Vec<String>,
    pub comments: Vec<Json>,
}

const TIMESTAMP_KEYS: &[&str] = &[
    "createdAt",
    "created_at",
    "updatedAt",
    "updated_at",
    "modifiedAt",
    "modified_at",
    "exportedAt",
    "exported_at",
    "savedAt",
    "saved_at",
    "lastModified",
    "lastModifiedAt",
    "timestamp",
];

const ID_KEYS: &[&str] = &["id", "parentId", "nodeId", "pageId"];

fn is_timestamp(key: &str) -> bool {
    TIMESTAMP_KEYS.contains(&key)
}

fn is_id_key(key: &str) -> bool {
    ID_KEYS.contains(&key)
}

/// Compares strings by UTF-16 code units as JavaScript's `<` and `Array.prototype.sort` do.
pub fn cmp_utf16(a: &str, b: &str) -> std::cmp::Ordering {
    a.encode_utf16().cmp(b.encode_utf16())
}

fn round_float(value: f64) -> f64 {
    if !value.is_finite() {
        return value;
    }
    let rounded = ((value * 1e4) + 0.5).floor() / 1e4;
    if rounded == 0.0 { 0.0 } else { rounded }
}

/// `session:local` ids carry the process's creation counter; the local number is creation order,
/// while sessions are random per process (or per file loader) and only break ties.
fn parse_creation_id(id: &str) -> Option<(&str, f64)> {
    let (session, local) = id.rsplit_once(':')?;
    if local.is_empty() || !local.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    let local = local.parse::<f64>().ok()?;
    Some((session, local))
}

fn collect_ids(raw: &RawDocument) -> Result<Vec<String>, String> {
    let page_id = raw
        .page
        .get("id")
        .and_then(Json::as_str)
        .ok_or_else(|| "raw document page has no id".to_owned())?
        .to_owned();
    fn add_id(
        ordered: &mut Vec<String>,
        seen: &mut std::collections::BTreeSet<String>,
        id: String,
    ) {
        if seen.insert(id.clone()) {
            ordered.push(id);
        }
    }
    let mut ordered = Vec::new();
    let mut seen = std::collections::BTreeSet::new();
    add_id(&mut ordered, &mut seen, page_id);

    let tree_entries = raw.tree.as_array().unwrap_or(&[]);
    let mut tree_order = Vec::new();
    let mut all: Vec<String> = Vec::new();
    let mut all_seen = std::collections::BTreeSet::new();
    let mut push_all = |id: &str| {
        if all_seen.insert(id.to_owned()) {
            all.push(id.to_owned());
        }
    };
    fn walk(
        entries: &[Json],
        tree_order: &mut Vec<String>,
        push_all: &mut dyn FnMut(&str),
    ) -> Result<(), String> {
        for entry in entries {
            let id = entry
                .get("id")
                .and_then(Json::as_str)
                .ok_or_else(|| "a tree entry has no id".to_owned())?;
            tree_order.push(id.to_owned());
            push_all(id);
            if let Some(children) = entry.get("children").and_then(Json::as_array) {
                walk(children, tree_order, push_all)?;
            }
        }
        Ok(())
    }
    walk(tree_entries, &mut tree_order, &mut push_all)?;
    for node in &raw.nodes {
        let id = node
            .get("id")
            .and_then(Json::as_str)
            .ok_or_else(|| "a node detail has no id".to_owned())?;
        push_all(id);
    }
    for id in &raw.selection {
        push_all(id);
    }

    let page_seen = raw
        .page
        .get("id")
        .and_then(Json::as_str)
        .map(str::to_owned)
        .unwrap_or_default();
    // Cross-session nodes (pasted from another graph) can share a local counter; tree order breaks
    // that tie deterministically, matching `ts/dump.ts:124-130`.
    let tree_rank: BTreeMap<&str, usize> = tree_order
        .iter()
        .enumerate()
        .map(|(index, id)| (id.as_str(), index))
        .collect();
    let mut counted: Vec<(&str, f64, usize, &str)> = Vec::new();
    for id in &all {
        if id == &page_seen {
            continue;
        }
        if let Some((session, local)) = parse_creation_id(id) {
            let rank = tree_rank.get(id.as_str()).copied().unwrap_or(usize::MAX);
            counted.push((session, local, rank, id.as_str()));
        }
    }
    counted.sort_by(|a, b| {
        a.1.partial_cmp(&b.1)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.2.cmp(&b.2))
            .then_with(|| cmp_utf16(a.0, b.0))
            .then_with(|| cmp_utf16(a.3, b.3))
    });
    for (_, _, _, id) in counted {
        add_id(&mut ordered, &mut seen, id.to_owned());
    }
    for id in &tree_order {
        add_id(&mut ordered, &mut seen, id.clone());
    }
    let mut remaining: Vec<String> = all
        .iter()
        .filter(|id| !seen.contains(*id))
        .cloned()
        .collect();
    remaining.sort_by(|a, b| cmp_utf16(a, b));
    for id in remaining {
        add_id(&mut ordered, &mut seen, id);
    }
    Ok(ordered)
}

fn remap_ids(raw: &RawDocument, ordered: &[String]) -> BTreeMap<String, String> {
    let mut ids: BTreeMap<String, String> = ordered
        .iter()
        .enumerate()
        .map(|(index, id)| (id.clone(), format!("n{}", index + 1)))
        .collect();
    let page_id = raw
        .page
        .get("id")
        .and_then(Json::as_str)
        .unwrap_or_default();
    let page_canonical = ids.get(page_id).cloned().unwrap_or_else(|| "n1".to_owned());
    for node in &raw.nodes {
        let Some(parent) = node.get("parent") else {
            continue;
        };
        let parent_type = parent
            .get("type")
            .and_then(Json::as_str)
            .unwrap_or_default();
        if parent_type != "PAGE" && parent_type != "CANVAS" {
            continue;
        }
        let Some(parent_id) = parent.get("id").and_then(Json::as_str) else {
            continue;
        };
        ids.entry(parent_id.to_owned())
            .or_insert_with(|| page_canonical.clone());
    }
    ids
}

fn normalize(value: &Json, ids: &BTreeMap<String, String>, key: Option<&str>) -> Json {
    match value {
        Json::Num(number) => Json::Num(round_float(*number)),
        Json::Str(text) => {
            if key.is_some_and(is_id_key)
                && let Some(mapped) = ids.get(text)
            {
                return Json::Str(mapped.clone());
            }
            Json::Str(text.clone())
        }
        Json::Arr(items) => Json::Arr(
            items
                .iter()
                .map(|item| normalize(item, ids, None))
                .collect(),
        ),
        Json::Obj(entries) => {
            let mut sorted: Vec<&(String, Json)> = entries.iter().collect();
            sorted.sort_by(|a, b| cmp_utf16(&a.0, &b.0));
            let mut out = Vec::with_capacity(entries.len());
            for (child_key, child) in sorted {
                if is_timestamp(child_key) {
                    continue;
                }
                out.push((
                    child_key.clone(),
                    normalize(child, ids, Some(child_key.as_str())),
                ));
            }
            Json::Obj(out)
        }
        other => other.clone(),
    }
}

fn id_order(id: Option<&str>) -> Option<f64> {
    let id = id?;
    let rest = id.strip_prefix('n')?;
    if rest.is_empty() || !rest.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    rest.parse::<f64>().ok()
}

fn sort_nodes(nodes: &mut [Json]) {
    nodes.sort_by(|a, b| {
        let order_a = id_order(a.get("id").and_then(Json::as_str));
        let order_b = id_order(b.get("id").and_then(Json::as_str));
        match (order_a, order_b) {
            (Some(x), Some(y)) => x.partial_cmp(&y).unwrap_or(std::cmp::Ordering::Equal),
            (Some(_), None) => std::cmp::Ordering::Less,
            (None, Some(_)) => std::cmp::Ordering::Greater,
            (None, None) => std::cmp::Ordering::Equal,
        }
    });
}

/// The canonical dump text: `JSON.stringify({page, tree, nodes, selection}, null, 2) + '\n'`.
pub fn canonical_dump(raw: &RawDocument) -> Result<String, String> {
    let ordered = collect_ids(raw)?;
    let ids = remap_ids(raw, &ordered);
    let page_id = raw.page.get("id").cloned().unwrap_or(Json::Null);
    let page_name = raw.page.get("name").cloned().unwrap_or(Json::Null);
    let page = normalize(
        &Json::obj(vec![
            ("id".to_owned(), page_id),
            ("name".to_owned(), page_name),
        ]),
        &ids,
        None,
    );
    let tree = normalize(&raw.tree, &ids, None);
    let mut nodes = match normalize(&Json::Arr(raw.nodes.clone()), &ids, None) {
        Json::Arr(items) => items,
        _ => Vec::new(),
    };
    sort_nodes(&mut nodes);
    let mut selection_ids: Vec<String> = raw
        .selection
        .iter()
        .map(|id| ids.get(id).cloned().unwrap_or_else(|| id.clone()))
        .collect();
    selection_ids.sort();
    selection_ids.dedup();
    selection_ids.sort_by(|a, b| {
        let order_a = id_order(Some(a));
        let order_b = id_order(Some(b));
        match (order_a, order_b) {
            (Some(x), Some(y)) if x != y => x.partial_cmp(&y).unwrap_or(std::cmp::Ordering::Equal),
            (Some(_), None) => std::cmp::Ordering::Less,
            (None, Some(_)) => std::cmp::Ordering::Greater,
            _ => cmp_utf16(a, b),
        }
    });
    let selection = Json::Arr(selection_ids.into_iter().map(Json::Str).collect());
    let mut top = vec![
        ("page".to_owned(), page),
        ("tree".to_owned(), tree),
        ("nodes".to_owned(), Json::Arr(nodes)),
        ("selection".to_owned(), selection),
    ];
    if !raw.comments.is_empty() {
        let comments = normalize(&Json::Arr(raw.comments.clone()), &ids, None);
        top.push(("comments".to_owned(), comments));
    }
    let canonical = Json::obj(top);
    let mut out = String::new();
    write_json(&canonical, 0, &mut out);
    out.push('\n');
    Ok(out)
}

fn write_json(value: &Json, indent: usize, out: &mut String) {
    match value {
        Json::Null => out.push_str("null"),
        Json::Bool(flag) => out.push_str(if *flag { "true" } else { "false" }),
        Json::Num(number) => out.push_str(&json_number(*number)),
        Json::Str(text) => write_js_string(text, out),
        Json::Arr(items) => {
            if items.is_empty() {
                out.push_str("[]");
                return;
            }
            out.push_str("[\n");
            for (index, item) in items.iter().enumerate() {
                if index > 0 {
                    out.push_str(",\n");
                }
                push_indent(out, indent + 2);
                write_json(item, indent + 2, out);
            }
            out.push('\n');
            push_indent(out, indent);
            out.push(']');
        }
        Json::Obj(entries) => {
            if entries.is_empty() {
                out.push_str("{}");
                return;
            }
            out.push_str("{\n");
            for (index, (key, item)) in entries.iter().enumerate() {
                if index > 0 {
                    out.push_str(",\n");
                }
                push_indent(out, indent + 2);
                write_js_string(key, out);
                out.push_str(": ");
                write_json(item, indent + 2, out);
            }
            out.push('\n');
            push_indent(out, indent);
            out.push('}');
        }
    }
}

fn push_indent(out: &mut String, spaces: usize) {
    for _ in 0..spaces {
        out.push(' ');
    }
}

fn json_number(number: f64) -> String {
    if !number.is_finite() {
        return "null".to_owned();
    }
    if number == 0.0 {
        return "0".to_owned();
    }
    js_json::number_to_string(number)
}

fn write_js_string(text: &str, out: &mut String) {
    out.push('"');
    for ch in text.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{0008}' => out.push_str("\\b"),
            '\u{000c}' => out.push_str("\\f"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            ch if (ch as u32) < 0x20 => {
                use std::fmt::Write as _;
                let _ = write!(out, "\\u{:04x}", ch as u32);
            }
            ch => out.push(ch),
        }
    }
    out.push('"');
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(text: &str) -> Json {
        Json::Str(text.to_owned())
    }

    fn obj(entries: &[(&str, Json)]) -> Json {
        Json::Obj(
            entries
                .iter()
                .map(|(key, value)| ((*key).to_owned(), value.clone()))
                .collect(),
        )
    }

    #[test]
    fn remaps_ids_by_creation_order_not_tree_order() {
        let tree = Json::Arr(vec![obj(&[
            ("id", s("13:5")),
            ("name", s("C")),
            (
                "children",
                Json::Arr(vec![obj(&[("id", s("13:4")), ("name", s("Label"))])]),
            ),
        ])]);
        let nodes = vec![
            obj(&[("id", s("13:5")), ("name", s("C"))]),
            obj(&[("id", s("13:4")), ("name", s("Label"))]),
        ];
        let raw = RawDocument {
            page: obj(&[("id", s("0:1")), ("name", s("Page 1"))]),
            tree,
            nodes,
            selection: vec!["13:5".to_owned()],
            comments: Vec::new(),
        };
        let dump = canonical_dump(&raw).expect("dump");
        let value: serde_json::Value = serde_json::from_str(&dump).expect("json");
        assert_eq!(value["nodes"][0]["id"], "n2");
        assert_eq!(value["nodes"][0]["name"], "Label");
        assert_eq!(value["nodes"][1]["id"], "n3");
        assert_eq!(value["nodes"][1]["name"], "C");
        assert_eq!(value["selection"][0], "n3");
        assert!(dump.ends_with("}\n"));
        assert!(dump.starts_with("{\n  \"page\": {\n"));
    }

    #[test]
    fn rounds_floats_drops_timestamps_and_sorts_keys() {
        let raw = RawDocument {
            page: obj(&[
                ("name", s("Page 1")),
                ("id", s("7:1")),
                ("createdAt", Json::Num(1.0)),
            ]),
            tree: Json::Arr(vec![obj(&[
                ("id", s("7:2")),
                ("updatedAt", Json::Num(2.0)),
                ("x", Json::Num(1.23456)),
                ("y", Json::Num(-2.0)),
            ])]),
            nodes: vec![],
            selection: vec![],
            comments: Vec::new(),
        };
        let dump = canonical_dump(&raw).expect("dump");
        assert!(dump.contains("\"x\": 1.2346"), "{dump}");
        assert!(dump.contains("\"y\": -2\n"), "{dump}");
        assert!(!dump.contains("createdAt"));
        assert!(!dump.contains("updatedAt"));
        let page_pos = dump.find("\"name\"").expect("name");
        let id_pos = dump.find("\"id\"").expect("id");
        assert!(
            id_pos < page_pos,
            "normalized keys sort id before name: {dump}"
        );
    }

    #[test]
    fn prints_numbers_like_javascript() {
        assert_eq!(json_number(100.0), "100");
        assert_eq!(json_number(81.4692), "81.4692");
        assert_eq!(json_number(-0.0), "0");
        assert_eq!(json_number(f64::NAN), "null");
    }
}
