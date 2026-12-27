//! `design-tokens/project.ts`: which stylesheets a project folder's tokens come from, and one
//! stylesheet as a token bundle with the shadcn/ui mode names (`readCSSDesignTokens` itself is
//! `shared/core-design-tokens-css`). `importDesignSystemFiles` waits on an editor-level apply,
//! because `importTokensIntoGraph` lays out bound layers.

#![forbid(unsafe_code)]

use std::sync::LazyLock;

use js_value::{JsObject, JsValue, ops};
use regex::Regex;
use scene_graph::scene::Graph;

use core_design_tokens_css::{ReadOptions, read_css_design_tokens};

use crate::R;

type Text = Vec<u16>;

static CONFIG_FILE: LazyLock<Option<Regex>> =
    LazyLock::new(|| Regex::new(r"^tailwind\.config\.(?:js|ts|mjs|cjs|cts|mts)$").ok());
static THEME: LazyLock<Option<Regex>> = LazyLock::new(|| Regex::new(r"@theme\b").ok());
static CUSTOM_PROPERTY: LazyLock<Option<Regex>> =
    LazyLock::new(|| Regex::new(r"(?:^|[^\w-])--[\w-]+\s*:").ok());

fn text(value: &JsValue) -> Option<Text> {
    match value {
        JsValue::String(units) => Some(units.clone()),
        _ => None,
    }
}

fn string_of(text: &Text) -> String {
    String::from_utf16_lossy(text)
}

fn member<'a>(value: &'a JsValue, key: &str) -> Option<&'a JsValue> {
    match value {
        JsValue::Object(object) => object.get(key),
        _ => None,
    }
}

fn list(value: &JsValue) -> Vec<JsValue> {
    match value {
        JsValue::Array(items) => items.clone(),
        _ => Vec::new(),
    }
}

fn obj(pairs: Vec<(&str, JsValue)>) -> JsValue {
    let mut out = JsObject::new();
    for (key, value) in pairs {
        out.insert(key, value);
    }
    JsValue::Object(out)
}

fn undefined() -> JsValue {
    JsValue::Undefined
}

fn issue(pairs: Vec<(&str, JsValue)>) -> JsValue {
    obj(pairs)
}

fn marker(value: &JsValue) -> String {
    js_value::to_marker_json(value)
}

fn add_issue(issues: &mut Vec<JsValue>, next: JsValue) {
    let text = marker(&next);
    if !issues.iter().any(|existing| marker(existing) == text) {
        issues.push(next);
    }
}

/// `posix.normalize`: forward slashes, no `.` or `..` segments, no trailing slash.
pub(crate) fn normalize_path(path: &str) -> String {
    let mut absolute = false;
    let mut parts: Vec<&str> = Vec::new();
    let mut segments = path.replace('\\', "/");
    if segments.starts_with('/') {
        absolute = true;
    }
    for segment in segments.split('/') {
        if segment.is_empty() || segment == "." {
            continue;
        }
        if segment == ".." {
            if matches!(parts.last(), Some(last) if *last != "..") {
                parts.pop();
            } else if !absolute {
                parts.push("..");
            }
            continue;
        }
        parts.push(segment);
    }
    segments = parts.join("/");
    if absolute {
        format!("/{segments}")
    } else {
        segments
    }
}

pub(crate) fn basename_of(path: &str) -> String {
    normalize_path(path)
        .rsplit('/')
        .next()
        .unwrap_or_default()
        .to_string()
}

fn is_config_file(path: &str) -> bool {
    CONFIG_FILE
        .as_ref()
        .is_some_and(|pattern| pattern.is_match(&basename_of(path)))
}

fn declares_custom_properties(text: &str) -> bool {
    THEME.as_ref().is_some_and(|pattern| pattern.is_match(text))
        || CUSTOM_PROPERTY
            .as_ref()
            .is_some_and(|pattern| pattern.is_match(text))
}

fn file_path(file: &JsValue) -> Text {
    text(member(file, "path").unwrap_or(&JsValue::Undefined)).unwrap_or_default()
}

fn file_text(file: &JsValue) -> Text {
    text(member(file, "text").unwrap_or(&JsValue::Undefined)).unwrap_or_default()
}

fn is_stylesheet(file: &JsValue) -> bool {
    basename_of(&string_of(&file_path(file))).ends_with(".css")
}

enum Manifest {
    Absent,
    Invalid(Text),
    Valid {
        path: Text,
        css: Option<String>,
        config: Option<String>,
    },
}

/// `manifestSchema`: a loose object whose optional `tailwind` is a loose object with optional
/// string `css` and `config`.
fn manifest(files: &[JsValue]) -> Manifest {
    let Some(found) = files
        .iter()
        .find(|file| normalize_path(&string_of(&file_path(file))) == "components.json")
    else {
        return Manifest::Absent;
    };
    let path = file_path(found);
    let raw = string_of(&file_text(found));
    let Ok(serde_json::Value::Object(object)) = serde_json::from_str::<serde_json::Value>(&raw)
    else {
        return Manifest::Invalid(path);
    };
    let mut css = None;
    let mut config = None;
    if let Some(tailwind) = object.get("tailwind") {
        let serde_json::Value::Object(tailwind) = tailwind else {
            return Manifest::Invalid(path);
        };
        for key in ["css", "config"] {
            match tailwind.get(key) {
                None | Some(serde_json::Value::Null) => {}
                Some(serde_json::Value::String(value)) => {
                    if key == "css" {
                        css = Some(value.clone());
                    } else {
                        config = Some(value.clone());
                    }
                }
                Some(_) => return Manifest::Invalid(path),
            }
        }
    }
    Manifest::Valid { path, css, config }
}

/// `designSystemStylesheets(folder)`.
pub fn design_system_stylesheets(folder: &JsValue) -> R<JsValue> {
    // TS spreads `folder.issues` as given: a folder without the array fails as a TypeError.
    if !matches!(member(folder, "issues"), Some(JsValue::Array(_))) {
        return Err("TypeError: folder.issues is not iterable".to_owned());
    }
    let mut issues: Vec<JsValue> = list(member(folder, "issues").unwrap_or(&JsValue::Undefined));
    let mut files = Vec::new();
    for file in list(member(folder, "files").unwrap_or(&JsValue::Undefined)) {
        let path = file_path(&file);
        let path_text = string_of(&path);
        if !design_tokens::port::confined_design_system_path(path_text.clone())? {
            add_issue(
                &mut issues,
                issue(vec![
                    ("kind", JsValue::string("escaped-path")),
                    ("path", JsValue::String(path)),
                ]),
            );
            continue;
        }
        if is_config_file(&path_text) {
            add_issue(
                &mut issues,
                issue(vec![
                    ("kind", JsValue::string("unsupported-config")),
                    ("path", JsValue::String(path.clone())),
                ]),
            );
        }
        files.push(file);
    }
    let mut manifest_path = undefined();
    let mut named: Option<Option<String>> = Some(None);
    if let Manifest::Invalid(path) = manifest(&files) {
        add_issue(
            &mut issues,
            issue(vec![
                ("kind", JsValue::string("invalid-manifest")),
                ("path", JsValue::String(path.clone())),
            ]),
        );
        manifest_path = JsValue::String(path);
    }
    if let Manifest::Valid { path, css, config } = manifest(&files) {
        manifest_path = JsValue::String(path);
        if let Some(config) = config {
            let trimmed = config.trim().to_string();
            if !trimmed.is_empty() {
                if !design_tokens::port::confined_design_system_path(trimmed.clone())? {
                    add_issue(
                        &mut issues,
                        issue(vec![
                            ("kind", JsValue::string("escaped-path")),
                            ("path", JsValue::string(&trimmed)),
                        ]),
                    );
                } else if is_config_file(&trimmed) {
                    add_issue(
                        &mut issues,
                        issue(vec![
                            ("kind", JsValue::string("unsupported-config")),
                            ("path", JsValue::string(&trimmed)),
                        ]),
                    );
                }
            }
        }
        named = Some(match css {
            Some(css) => {
                let trimmed = css.trim().to_string();
                if trimmed.is_empty() {
                    None
                } else if !design_tokens::port::confined_design_system_path(trimmed.clone())? {
                    add_issue(
                        &mut issues,
                        issue(vec![
                            ("kind", JsValue::string("escaped-path")),
                            ("path", JsValue::string(&trimmed)),
                        ]),
                    );
                    None
                } else {
                    Some(normalize_path(&trimmed))
                }
            }
            None => None,
        });
    }
    let css: Vec<JsValue> = files
        .iter()
        .filter(|file| is_stylesheet(file))
        .cloned()
        .collect();
    let stylesheets: Vec<JsValue> = match &named {
        None => Vec::new(),
        Some(None) => css
            .into_iter()
            .filter(|file| declares_custom_properties(&string_of(&file_text(file))))
            .collect(),
        Some(Some(named)) => {
            let found = css
                .into_iter()
                .find(|file| normalize_path(&string_of(&file_path(file))) == *named);
            if found.is_none() {
                add_issue(
                    &mut issues,
                    issue(vec![
                        ("kind", JsValue::string("missing-file")),
                        ("file", JsValue::string(named)),
                        ("from", JsValue::string("components.json")),
                    ]),
                );
            }
            found.into_iter().collect()
        }
    };
    Ok(obj(vec![
        ("stylesheets", JsValue::Array(stylesheets)),
        ("issues", JsValue::Array(issues)),
        ("manifestPath", manifest_path),
    ]))
}

/// `renameShadcnModes`: a `:root` and `.dark` pair becomes Light and Dark.
fn rename_shadcn_modes(bundle: &mut JsValue) {
    let Some(collections) = member(bundle, "collections").and_then(|value| match value {
        JsValue::Array(items) => Some(items.clone()),
        _ => None,
    }) else {
        return;
    };
    let mut renamed = Vec::new();
    for mut collection in collections {
        let modes = member(&collection, "modes")
            .and_then(|value| match value {
                JsValue::Array(items) => Some(items.clone()),
                _ => None,
            })
            .unwrap_or_default();
        let name_of = |mode: &JsValue| text(member(mode, "name").unwrap_or(&JsValue::Undefined));
        let condition = |mode: &JsValue| match member(mode, "condition") {
            Some(JsValue::String(units)) => Some(string_of(units)),
            _ => None,
        };
        let is_default =
            |mode: &JsValue| ops::truthy(member(mode, "isDefault").unwrap_or(&JsValue::Undefined));
        let base = modes.iter().position(|mode| {
            is_default(mode)
                && name_of(mode) == Some("Default".encode_utf16().collect::<Vec<_>>())
                && condition(mode).is_none()
        });
        let dark = modes.iter().position(|mode| {
            name_of(mode) == Some("dark".encode_utf16().collect::<Vec<_>>())
                && condition(mode).as_deref() == Some(".dark")
        });
        let taken: Vec<Option<Text>> = modes.iter().map(name_of).collect();
        let has = |name: &str| {
            taken.iter().any(|existing| {
                existing.as_deref() == Some(name.encode_utf16().collect::<Vec<_>>().as_slice())
            })
        };
        if let (Some(base), Some(dark)) = (base, dark)
            && !has("Light")
            && !has("Dark")
        {
            let mut updated = modes.clone();
            if let JsValue::Object(object) = &mut updated[base] {
                object.insert("name", JsValue::string("Light"));
            }
            if let JsValue::Object(object) = &mut updated[dark] {
                object.insert("name", JsValue::string("Dark"));
            }
            if let JsValue::Object(object) = &mut collection {
                object.insert("modes", JsValue::Array(updated));
            }
        }
        renamed.push(collection);
    }
    if let JsValue::Object(object) = bundle {
        object.insert("collections", JsValue::Array(renamed));
    }
}

/// `readDesignSystemStylesheet(graph, file, issues)`: the bundle with shadcn names, its issues
/// added to `issues` and returned too.
pub fn read_design_system_stylesheet(
    graph: &Graph,
    file: &JsValue,
    mut issues: Vec<JsValue>,
) -> R<(JsValue, Vec<JsValue>)> {
    let path = string_of(&file_path(file));
    let text = string_of(&file_text(file));
    let bundle = read_css_design_tokens(
        graph,
        &text,
        ReadOptions {
            file: path,
            profile: String::from_utf16_lossy(&graph.document_color_space.0),
            resolve: std::collections::HashMap::new(),
        },
    )?;
    let mut bundle = js_value::from_marker_json(&bundle.to_string())?;
    rename_shadcn_modes(&mut bundle);
    for next in list(member(&bundle, "issues").unwrap_or(&JsValue::Undefined)) {
        add_issue(&mut issues, next);
    }
    Ok((bundle, issues))
}

/// `importStylesheet` (`commands/tokens.ts`): one stylesheet read, planned and applied, with the bound
/// layers laid out. Answers with the import's result, whose `issues` are those of the reading.
pub fn import_stylesheet(
    editor: &mut crate::Editor,
    graph: &mut Graph,
    css: &str,
    file: &str,
) -> R<JsValue> {
    let bundle = read_css_design_tokens(
        graph,
        css,
        ReadOptions {
            file: file.to_owned(),
            profile: String::from_utf16_lossy(&graph.document_color_space.0),
            resolve: std::collections::HashMap::new(),
        },
    )?;
    let bundle = js_value::from_marker_json(&bundle.to_string())?;
    let options = crate::e9::tokens::default_options(graph, &bundle)?;
    let plan = crate::e9::tokens::plan_token_import(graph, &bundle, &options)?;
    let (mut result, changed) = crate::e9::tokens::apply_token_import_changed(graph, &plan)?;
    if !changed.is_empty() {
        editor.reconcile_variable_layouts(graph, &crate::e7::Scope::Variables(changed))?;
    }
    if let JsValue::Object(result) = &mut result {
        let issues = member(&bundle, "issues").cloned();
        result.insert("issues", issues.unwrap_or(JsValue::Array(Vec::new())));
    }
    Ok(result)
}

/// `importDesignSystemFiles(graph, folder)`: every stylesheet read, planned and applied, with the
/// bound layers laid out after each file whose values changed.
pub fn import_design_system_files(
    editor: &mut crate::Editor,
    graph: &mut Graph,
    folder: &JsValue,
) -> R<JsValue> {
    let found = design_system_stylesheets(folder)?;
    let mut issues = match member(&found, "issues") {
        Some(JsValue::Array(items)) => items.clone(),
        _ => Vec::new(),
    };
    let files = match member(&found, "stylesheets") {
        Some(JsValue::Array(items)) => items.clone(),
        _ => Vec::new(),
    };
    let manifest =
        member(&found, "manifestPath").filter(|value| !matches!(value, JsValue::Undefined));
    let components =
        member(folder, "componentsPath").filter(|value| !matches!(value, JsValue::Undefined));
    if manifest.is_some() || components.is_some() {
        let path = manifest
            .or(components)
            .cloned()
            .unwrap_or_else(|| JsValue::string("components.json"));
        add_issue(
            &mut issues,
            issue(vec![
                ("kind", JsValue::string("components-not-imported")),
                ("path", path),
            ]),
        );
    }
    let mut collection_ids: Vec<JsValue> = Vec::new();
    let mut variable_ids: Vec<JsValue> = Vec::new();
    for file in files {
        let (bundle, next_issues) = read_design_system_stylesheet(graph, &file, issues)?;
        issues = next_issues;
        let options = crate::e9::tokens::default_options(graph, &bundle)?;
        let plan = crate::e9::tokens::plan_token_import(graph, &bundle, &options)?;
        let skipped = crate::e9::tokens::plan_js(&plan);
        if let Some(JsValue::Array(skips)) = member(&skipped, "skipped") {
            for skip in skips.clone() {
                add_issue(
                    &mut issues,
                    issue(vec![
                        ("kind", JsValue::string("unsupported-value")),
                        ("path", JsValue::String(file_path(&file))),
                        (
                            "name",
                            member(&skip, "name").cloned().unwrap_or(JsValue::Undefined),
                        ),
                        (
                            "reason",
                            member(&skip, "reason")
                                .cloned()
                                .unwrap_or(JsValue::Undefined),
                        ),
                    ]),
                );
            }
        }
        let (result, changed) = crate::e9::tokens::apply_token_import_changed(graph, &plan)?;
        if !changed.is_empty() {
            editor.reconcile_variable_layouts(graph, &crate::e7::Scope::Variables(changed))?;
        }
        if let Some(JsValue::Array(ids)) = member(&result, "collectionIds") {
            collection_ids.extend(ids.clone());
        }
        if let Some(JsValue::Array(ids)) = member(&result, "variableIds") {
            variable_ids.extend(ids.clone());
        }
    }
    Ok(obj(vec![
        ("collectionIds", JsValue::Array(collection_ids)),
        ("variableIds", JsValue::Array(variable_ids)),
        ("issues", JsValue::Array(issues)),
    ]))
}
