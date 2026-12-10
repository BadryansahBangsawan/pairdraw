//! Port of `packages/pen/src/library.ts`: `withUsedImports`, `createLibraryRoots`,
//! `markLibraryRoots`, and `importedComponentIds`.

use std::collections::{HashMap, HashSet};

use js_value::JsValue;
use scene_graph::scene::Graph;
use scene_graph::types::{decode_node, encode_node};

use crate::imports::{PenImport, with_imports};
use crate::read::Build;
use crate::read::js::{array_at, entries, get, js_string, key, obj, s, set, text_at, units_text};
use crate::read::vars::theme_of;

/// An imported component the document draws, as it went on the library page (`LibraryRoot`).
#[derive(Clone, Debug)]
pub struct LibraryRoot {
    pub id: String,
    pub alias: String,
    pub path: String,
}

#[derive(Clone)]
struct Owner {
    alias: String,
    path: String,
    root: JsValue,
    theme: Option<JsValue>,
}

fn named_components(node: &JsValue, found: &mut Vec<String>) {
    if let Some(r) = text_at(node, "ref") {
        found.push(r);
    }
    if let Some(slot) = array_at(node, "slot") {
        for item in slot {
            found.push(js_string(item));
        }
    }
    if let Some(children) = array_at(node, "children") {
        for child in children {
            named_components(child, found);
        }
    }
    if let Some(descendants) = get(node, "descendants") {
        for (_, override_val) in entries(descendants) {
            named_components(override_val, found);
        }
    }
}

fn merge_theme(outer: Option<&JsValue>, inner: Option<&JsValue>) -> Option<JsValue> {
    let outer = outer.filter(|v| js_value::ops::truthy(v));
    let inner = inner.filter(|v| js_value::ops::truthy(v));
    if outer.is_none() && inner.is_none() {
        return None;
    }
    let mut merged = obj(vec![]);
    for source in [outer, inner].into_iter().flatten() {
        for (k, v) in entries(source) {
            set(&mut merged, &k, v.clone());
        }
    }
    Some(merged)
}

fn visit_owners(
    alias: &str,
    path: &str,
    nodes: &[JsValue],
    root: Option<&JsValue>,
    theme: Option<&JsValue>,
    owners: &mut HashMap<String, Owner>,
) {
    for node in nodes {
        let reusable = get(node, "reusable").is_some_and(js_value::ops::truthy);
        let own = root.or(if reusable { Some(node) } else { None });
        if reusable && let Some(own_node) = own {
            let id = get(node, "id")
                .map(js_string)
                .unwrap_or_else(|| "undefined".into());
            owners.insert(
                id,
                Owner {
                    alias: alias.to_owned(),
                    path: path.to_owned(),
                    root: own_node.clone(),
                    theme: theme.cloned(),
                },
            );
        }
        let next_theme = if own.is_some() {
            theme.cloned()
        } else {
            merge_theme(theme, get(node, "theme"))
        };
        if let Some(children) = array_at(node, "children") {
            visit_owners(alias, path, children, own, next_theme.as_ref(), owners);
        }
    }
}

fn component_owners(imports: &[(String, PenImport)]) -> HashMap<String, Owner> {
    let mut owners = HashMap::new();
    for (alias, entry) in imports {
        let children = array_at(&entry.doc, "children").unwrap_or(&[]);
        visit_owners(alias, &entry.path, children, None, None, &mut owners);
    }
    owners
}

fn used_roots(doc: &JsValue, imports: &[(String, PenImport)]) -> Result<Vec<Owner>, String> {
    let owners = component_owners(imports);
    let mut pending = Vec::new();
    let Some(children) = array_at(doc, "children") else {
        return Err("TypeError: doc.children is not iterable".to_owned());
    };
    for node in children {
        named_components(node, &mut pending);
    }
    let mut roots: Vec<(String, Owner)> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    let mut index = 0;
    while index < pending.len() {
        let id = pending[index].clone();
        index += 1;
        let Some(owner) = owners.get(&id) else {
            continue;
        };
        let root_id = get(&owner.root, "id")
            .map(js_string)
            .unwrap_or_else(|| "undefined".into());
        if !seen.insert(root_id.clone()) {
            continue;
        }
        named_components(&owner.root, &mut pending);
        roots.push((root_id, owner.clone()));
    }
    Ok(roots.into_iter().map(|(_, owner)| owner).collect())
}

/// `withUsedImports(doc, imports)` (`library.ts:80`).
pub fn with_used_imports(
    doc: &JsValue,
    imports: &[(String, PenImport)],
) -> Result<JsValue, String> {
    if imports.is_empty() {
        return Ok(doc.clone());
    }
    let mut out = with_imports(doc, imports);
    let mut children = array_at(doc, "children").unwrap_or(&[]).to_vec();
    for owner in used_roots(doc, imports)? {
        children.push(owner.root);
    }
    set(&mut out, "children", JsValue::Array(children));
    Ok(out)
}

/// `createLibraryRoots(doc, imports, build, create)` (`library.ts:93`).
pub fn create_library_roots<F>(
    g: &mut Graph,
    doc: &JsValue,
    imports: &[(String, PenImport)],
    build: &mut Build,
    mut create: F,
) -> Result<Vec<LibraryRoot>, String>
where
    F: FnMut(&mut Graph, &JsValue, &str, &mut Build) -> Result<String, String>,
{
    let roots = used_roots(doc, imports)?;
    if roots.is_empty() {
        return Ok(Vec::new());
    }
    let page_id = units_text(&g.library_definitions_page()?.0);
    let mut out = Vec::with_capacity(roots.len());
    for owner in roots {
        let outer = owner
            .theme
            .as_ref()
            .map(|theme| build.ctx.enter_theme(&theme_of(theme)));
        let created = create(g, &owner.root, &page_id, build);
        if let Some(outer) = outer {
            build.ctx.leave_theme(outer);
        }
        let id = created?;
        out.push(LibraryRoot {
            id,
            alias: owner.alias,
            path: owner.path,
        });
    }
    Ok(out)
}

/// `libraryName(value, allowed, max)` (`library.ts:113`), operating on UTF-16 code units as JS does.
fn library_name(value: &str, is_allowed: impl Fn(u16) -> bool, max: usize) -> String {
    let mut name = String::new();
    for unit in value.encode_utf16() {
        if is_allowed(unit) {
            if let Some(c) = char::from_u32(u32::from(unit)) {
                name.push(c);
            }
        } else {
            name.push('_');
        }
    }
    let prefixed = if name
        .as_bytes()
        .first()
        .is_some_and(u8::is_ascii_alphanumeric)
    {
        name
    } else {
        format!("x{name}")
    };
    prefixed.chars().take(max).collect()
}

fn is_library_id_unit(u: u16) -> bool {
    u < 128
        && matches!(u as u8, b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'.' | b'_' | b':' | b'-')
}

fn is_asset_key_unit(u: u16) -> bool {
    u < 128
        && matches!(u as u8, b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'.' | b'_' | b':' | b'/' | b'-')
}

/// `penLibraryId(alias)` (`library.ts:119`).
pub fn pen_library_id(alias: &str) -> String {
    library_name(&format!("pen:{alias}"), is_library_id_unit, 128)
}

/// `penLibraryAssetKey(alias, id)` (`library.ts:124`).
fn pen_library_asset_key(alias: &str, id: &str) -> String {
    let prefix = format!("{alias}:");
    let own = id.strip_prefix(&prefix).unwrap_or(id);
    library_name(own, is_asset_key_unit, 256)
}

/// `markLibraryRoots(graph, roots)` (`library.ts:135`).
pub fn mark_library_roots(g: &mut Graph, roots: &[LibraryRoot]) -> Result<(), String> {
    for root_spec in roots {
        let root_key = key(&root_spec.id);
        if g.node(&root_key).is_none() {
            continue;
        }
        let library_id = pen_library_id(&root_spec.alias);
        let mut queue = vec![root_spec.id.clone()];
        let mut idx = 0;
        while idx < queue.len() {
            let current_id = queue[idx].clone();
            idx += 1;
            let current_key = key(&current_id);
            let Some(node_ref) = g.node(&current_key) else {
                continue;
            };
            let mut node = js_value::from_marker_json(&encode_node(node_ref))?;
            let node_type = text_at(&node, "type").unwrap_or_default();
            if current_id == root_spec.id
                || node_type == "COMPONENT"
                || node_type == "COMPONENT_SET"
            {
                let asset_key = pen_library_asset_key(&root_spec.alias, &current_id);
                set(
                    &mut node,
                    "librarySource",
                    obj(vec![
                        (
                            "identity",
                            obj(vec![
                                ("libraryId", s(&library_id)),
                                ("assetKey", s(&asset_key)),
                                ("revisionId", s(&root_spec.path)),
                            ]),
                        ),
                        ("sourceNodeId", JsValue::Null),
                        ("readOnly", JsValue::Bool(true)),
                    ]),
                );
                g.replace_in_place(decode_node(&js_value::to_marker_json(&node))?)?;
            }
            for child_key in g.get_children(&current_key) {
                queue.push(units_text(&child_key.0));
            }
        }
        if let Some(root_ref) = g.node(&root_key) {
            let mut root = js_value::from_marker_json(&encode_node(root_ref))?;
            set(&mut root, "locked", JsValue::Bool(true));
            g.replace_in_place(decode_node(&js_value::to_marker_json(&root))?)?;
        }
    }
    Ok(())
}

/// `importedComponentIds(graph, imports)` (`library.ts:160`).
pub fn imported_component_ids(g: &Graph, imports: Option<&JsValue>) -> Vec<String> {
    let Some(imports) = imports else {
        return Vec::new();
    };
    let aliases = entries(imports);
    if aliases.is_empty() {
        return Vec::new();
    }
    let mut paths: HashMap<String, String> = HashMap::new();
    for (alias, path_val) in aliases {
        paths.insert(pen_library_id(&alias), js_string(path_val));
    }
    let mut ids: Vec<String> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    fn visit(
        g: &Graph,
        node_key: &scene_graph::types::JsString,
        paths: &HashMap<String, String>,
        ids: &mut Vec<String>,
        seen: &mut HashSet<String>,
    ) {
        if let Some(node_ref) = g.node(node_key)
            && let Ok(node) = js_value::from_marker_json(&encode_node(node_ref))
            && let Some(identity) = get(&node, "librarySource").and_then(|ls| get(ls, "identity"))
            && let Some(lib_id) = text_at(identity, "libraryId")
            && let Some(rev_id) = text_at(identity, "revisionId")
            && paths.get(&lib_id).is_some_and(|p| p == &rev_id)
        {
            let id = units_text(&node_key.0);
            if seen.insert(id.clone()) {
                ids.push(id);
            }
        }
        for child in g.get_children(node_key) {
            visit(g, &child, paths, ids, seen);
        }
    }
    for page in g.get_pages(true) {
        for node_key in g.get_children(&page) {
            visit(g, &node_key, &paths, &mut ids, &mut seen);
        }
    }
    ids
}
