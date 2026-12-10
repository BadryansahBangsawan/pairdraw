//! Port of `packages/pen/src/imports.ts`: `withImports` and `importedDocument`.

use std::collections::HashSet;

use js_value::{JsObject, JsValue};

use crate::assets::{IMPORTED_IMAGE_PREFIX, is_data_url, is_document_asset_path};
use crate::read::js::{array_at, entries, get, js_string, obj, s, set, text_at};
use crate::read::vars::is_var_ref;

/// A `.pen` document another one imports, as the importing document names its contents (`PenImport`).
#[derive(Clone, Debug)]
pub struct PenImport {
    pub path: String,
    pub doc: JsValue,
}

fn imported_image_url(alias: &str, url: &str) -> String {
    if is_data_url(url) {
        return url.to_owned();
    }
    if is_document_asset_path(url) || url.starts_with(IMPORTED_IMAGE_PREFIX) {
        return format!("{IMPORTED_IMAGE_PREFIX}{alias}/{url}");
    }
    url.to_owned()
}

fn is_structural_field(key: &str) -> bool {
    matches!(key, "id" | "ref" | "slot" | "children" | "descendants")
}

struct Renaming<'a> {
    alias: &'a str,
    variables: HashSet<String>,
}

impl<'a> Renaming<'a> {
    fn id(&self, raw: &str) -> String {
        format!("{}:{raw}", self.alias)
    }

    fn value(&self, raw: &JsValue) -> JsValue {
        if let JsValue::String(units) = raw {
            let text = crate::read::js::units_text(units);
            if is_var_ref(raw) {
                let name = &text[1..];
                if self.variables.contains(name) {
                    return s(&format!("${}", self.id(name)));
                }
                return raw.clone();
            }
            return raw.clone();
        }
        if let JsValue::Array(items) = raw {
            return JsValue::Array(items.iter().map(|item| self.value(item)).collect());
        }
        if let JsValue::Object(map) = raw {
            let mut out = JsObject::new();
            for (k, v) in map.iter() {
                out.insert(k, self.value(v));
            }
            let mut result = JsValue::Object(out);
            if text_at(raw, "type").as_deref() == Some("image")
                && let Some(url) = text_at(raw, "url")
            {
                set(&mut result, "url", s(&imported_image_url(self.alias, &url)));
            }
            return result;
        }
        raw.clone()
    }
}

fn rename_override(override_val: &JsValue, names: &Renaming<'_>) -> JsValue {
    let mut renamed = obj(vec![]);
    for (key, field) in entries(override_val) {
        if !is_structural_field(&key) {
            set(&mut renamed, &key, names.value(field));
        }
    }
    if let Some(id_val) = get(override_val, "id").filter(|v| !matches!(v, JsValue::Undefined)) {
        set(&mut renamed, "id", s(&names.id(&js_string(id_val))));
    }
    if let Some(ref_val) = get(override_val, "ref").filter(|v| !matches!(v, JsValue::Undefined)) {
        set(&mut renamed, "ref", s(&names.id(&js_string(ref_val))));
    }
    if let Some(slot_val) = get(override_val, "slot").filter(|v| !matches!(v, JsValue::Undefined)) {
        if let JsValue::Array(items) = slot_val {
            let mapped = items.iter().map(|v| s(&names.id(&js_string(v)))).collect();
            set(&mut renamed, "slot", JsValue::Array(mapped));
        } else {
            set(&mut renamed, "slot", slot_val.clone());
        }
    }
    if let Some(children) = get(override_val, "children").filter(|v| js_value::ops::truthy(v))
        && let JsValue::Array(items) = children
    {
        let mapped = items
            .iter()
            .map(|child| rename_node(child, names))
            .collect();
        set(&mut renamed, "children", JsValue::Array(mapped));
    }
    if let Some(descendants) = get(override_val, "descendants").filter(|v| js_value::ops::truthy(v))
    {
        let mut out = obj(vec![]);
        for (path, inner) in entries(descendants) {
            let renamed_path = path
                .split('/')
                .map(|part| names.id(part))
                .collect::<Vec<_>>()
                .join("/");
            set(&mut out, &renamed_path, rename_override(inner, names));
        }
        set(&mut renamed, "descendants", out);
    }
    renamed
}

fn rename_node(node: &JsValue, names: &Renaming<'_>) -> JsValue {
    let mut out = rename_override(node, names);
    let kind = get(node, "type").cloned().unwrap_or(JsValue::Undefined);
    let id_str = get(node, "id")
        .map(js_string)
        .unwrap_or_else(|| "undefined".into());
    set(&mut out, "type", kind);
    set(&mut out, "id", s(&names.id(&id_str)));
    out
}

fn merge_themes(themes: &[Option<&JsValue>]) -> JsValue {
    let mut merged: Vec<(String, Vec<JsValue>)> = Vec::new();
    for axes in themes.iter().flatten() {
        for (axis, values) in entries(axes) {
            let list = match values {
                JsValue::Array(items) => items.as_slice(),
                _ => continue,
            };
            let entry = match merged.iter_mut().find(|(k, _)| k == &axis) {
                Some((_, existing)) => existing,
                None => {
                    merged.push((axis.clone(), Vec::new()));
                    let idx = merged.len() - 1;
                    &mut merged[idx].1
                }
            };
            for item in list {
                if !entry.iter().any(|existing| existing == item) {
                    entry.push(item.clone());
                }
            }
        }
    }
    if merged.is_empty() {
        return JsValue::Undefined;
    }
    let mut out = obj(vec![]);
    for (axis, values) in merged {
        set(&mut out, &axis, JsValue::Array(values));
    }
    out
}

fn is_variable_value(value: &JsValue) -> bool {
    match value {
        JsValue::String(_) | JsValue::Number(_) | JsValue::Bool(_) => true,
        JsValue::Array(items) => items.iter().all(|item| matches!(item, JsValue::Object(_))),
        _ => false,
    }
}

/// `withImports(doc, imports)` (`imports.ts:114`).
pub fn with_imports(doc: &JsValue, imports: &[(String, PenImport)]) -> JsValue {
    if imports.is_empty() {
        return doc.clone();
    }
    let mut variables = obj(vec![]);
    for (_, entry) in imports {
        if let Some(vars) = get(&entry.doc, "variables") {
            for (k, v) in entries(vars) {
                set(&mut variables, &k, v.clone());
            }
        }
    }
    if let Some(vars) = get(doc, "variables") {
        for (k, v) in entries(vars) {
            set(&mut variables, &k, v.clone());
        }
    }
    let mut theme_sources: Vec<Option<&JsValue>> = Vec::with_capacity(1 + imports.len());
    theme_sources.push(get(doc, "themes"));
    for (_, entry) in imports {
        theme_sources.push(get(&entry.doc, "themes"));
    }
    let themes = merge_themes(&theme_sources);
    let mut children: Vec<JsValue> = array_at(doc, "children").unwrap_or(&[]).to_vec();
    for (_, entry) in imports {
        children.extend_from_slice(array_at(&entry.doc, "children").unwrap_or(&[]));
    }
    let mut out = doc.clone();
    set(&mut out, "imports", JsValue::Undefined);
    set(&mut out, "themes", themes);
    set(&mut out, "variables", variables);
    set(&mut out, "children", JsValue::Array(children));
    out
}

/// `importedDocument(alias, path, doc, imports)` (`imports.ts:135`).
pub fn imported_document(
    alias: &str,
    path: &str,
    doc: &JsValue,
    imports: &[(String, PenImport)],
) -> PenImport {
    let flat = with_imports(doc, imports);
    let var_names: HashSet<String> = get(&flat, "variables")
        .map(|v| entries(v).into_iter().map(|(k, _)| k).collect())
        .unwrap_or_default();
    let names = Renaming {
        alias,
        variables: var_names,
    };
    let mut variables = obj(vec![]);
    if let Some(vars) = get(&flat, "variables") {
        for (name, variable) in entries(vars) {
            let orig_value = get(variable, "value")
                .cloned()
                .unwrap_or(JsValue::Undefined);
            let renamed_value = names.value(&orig_value);
            let mut copy = variable.clone();
            let final_val = if is_variable_value(&renamed_value) {
                renamed_value
            } else {
                orig_value
            };
            set(&mut copy, "value", final_val);
            set(&mut variables, &names.id(&name), copy);
        }
    }
    let children: Vec<JsValue> = array_at(&flat, "children")
        .unwrap_or(&[])
        .iter()
        .map(|node| rename_node(node, &names))
        .collect();
    let mut out_doc = flat;
    set(&mut out_doc, "variables", variables);
    set(&mut out_doc, "children", JsValue::Array(children));
    PenImport {
        path: path.to_owned(),
        doc: out_doc,
    }
}
