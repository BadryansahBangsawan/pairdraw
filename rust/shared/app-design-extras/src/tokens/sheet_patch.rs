//! `packages/core/src/io/formats/design-tokens/css/sync.ts`: writes the document's variables into
//! a stylesheet in place (`patchTokenStylesheet`) and generates the stylesheet it patches
//! (`syncTokenStylesheet`). The TS functions live in `@pairdraw/core`; no shared crate exports
//! them, so the app crate carries this port, built on `dom-css-tokens` and `core-design-tokens-css`.
//! `core-token-stylesheet` returns its issues as message strings only; numbered-name issues are
//! rebuilt here with their variable and mode, and other messages keep the variable they name.

use core_design_tokens_css::names::{derive_css_name, explicit_css_name, mode_attribute};
use core_design_tokens_css::{
    collection_variables, known_tokens, names_font, read_css_token_value, rewrite_css_token_value,
    same_css_token_value, values::CssTokenValue, variable_css_names,
};
use dom_css_tokens::{Scope, read_custom_properties};
use indexmap::IndexMap;
use scene_graph::scene::Graph;
use scene_graph::scene::variables::model::{VarValue, Variable};
use serde_json::{Map, Value, json};
use std::collections::{HashMap, HashSet};

fn text_of(units: &scene_graph::types::JsString) -> String {
    String::from_utf16_lossy(&units.0)
}

/// A custom property's value as `sameCSSTokenValue`/`rewriteCSSTokenValue` read it.
fn css_value_json(value: &CssTokenValue) -> Value {
    let mut out = Map::new();
    match value {
        CssTokenValue::Color { color, notation } => {
            out.insert("kind".into(), json!("color"));
            out.insert("color".into(), color.clone());
            out.insert("notation".into(), json!(notation));
        }
        CssTokenValue::Number { value, unit } => {
            out.insert("kind".into(), json!("number"));
            out.insert("value".into(), json!(value));
            out.insert("unit".into(), json!(unit));
        }
        CssTokenValue::String { value } => {
            out.insert("kind".into(), json!("string"));
            out.insert("value".into(), json!(value));
        }
        CssTokenValue::Font { family } => {
            out.insert("kind".into(), json!("font"));
            out.insert("family".into(), json!(family));
        }
        CssTokenValue::Reference { name } => {
            out.insert("kind".into(), json!("reference"));
            out.insert("name".into(), json!(name));
        }
        CssTokenValue::Expression { css, unit } => {
            out.insert("kind".into(), json!("expression"));
            out.insert("css".into(), json!(css));
            out.insert(
                "unit".into(),
                unit.as_ref().map_or(Value::Null, |unit| json!(unit)),
            );
        }
        CssTokenValue::Other { css } => {
            out.insert("kind".into(), json!("other"));
            out.insert("css".into(), json!(css));
        }
    }
    Value::Object(out)
}

/// The stylesheet with the document's variables written in, and what it could not write.
#[derive(Clone, Debug)]
pub struct TokenStylesheetSync {
    pub css: String,
    /// Declarations whose value changed.
    pub updated: usize,
    /// Declarations added for variables the stylesheet did not have.
    pub added: usize,
    /// Variables the token stylesheet could not write, as it reports them.
    pub issues: Vec<Value>,
}

/// A generated custom property declaration's value.
fn declaration_lines(values: &[(&String, &String)], indent: &str) -> String {
    let mut out = String::new();
    for (name, value) in values {
        out.push_str(&format!("{indent}--{name}: {value};\n"));
    }
    out
}

fn new_block(scope: &Scope, values: &[(&String, &String)]) -> String {
    let label = match &scope.label {
        Some(label) => format!("/* {}: {} */\n", label.collection, label.mode),
        None => String::new(),
    };
    let condition = scope.condition.as_deref();
    match condition {
        None => format!(":root {{\n{}}}\n", declaration_lines(values, "  ")),
        Some(condition) if !condition.starts_with('@') => format!(
            "{label}{condition} {{\n{}}}\n",
            declaration_lines(values, "  ")
        ),
        Some(condition) => format!(
            "{label}{condition} {{\n  :root {{\n{}  }}\n}}\n",
            declaration_lines(values, "    ")
        ),
    }
}

struct Edit {
    start: usize,
    end: usize,
    text: String,
    order: usize,
}

/// The byte index of a UTF-16 offset in `css`, as the parser reports spans.
fn byte_at(css: &str, unit: usize) -> usize {
    let mut seen = 0usize;
    for (byte, character) in css.char_indices() {
        if seen >= unit {
            return byte;
        }
        seen += character.len_utf16();
    }
    css.len()
}

fn append_to_block(css: &str, scope: &Scope, values: &[(&String, &String)], edits: &mut Vec<Edit>) {
    let order = edits.len();
    let insert_at = byte_at(css, scope.insert_at);
    if let Some(last) = scope.declarations.last() {
        let last_end = byte_at(css, last.end);
        let between = css.get(last_end..insert_at).unwrap_or("");
        if !between.contains(';') {
            edits.push(Edit {
                start: last_end,
                end: last_end,
                text: ";".into(),
                order,
            });
        }
    }
    let order = edits.len();
    let line_start = css
        .get(..insert_at)
        .and_then(|before| before.rfind('\n'))
        .map_or(0, |at| at + 1);
    let line = css.get(line_start..insert_at).unwrap_or("");
    if line.trim().is_empty() {
        edits.push(Edit {
            start: line_start,
            end: line_start,
            text: declaration_lines(values, &scope.indent),
            order,
        });
    } else {
        let inline: Vec<String> = values
            .iter()
            .map(|(name, value)| format!(" --{name}: {value};"))
            .collect();
        edits.push(Edit {
            start: insert_at,
            end: insert_at,
            text: format!("{} ", inline.join("")),
            order,
        });
    }
}

fn apply_edits(css: &str, edits: &mut [Edit]) -> String {
    edits.sort_by_key(|edit| (edit.start, edit.order));
    let mut out = String::new();
    let mut at = 0usize;
    for edit in edits.iter() {
        if edit.start < at {
            continue;
        }
        out.push_str(css.get(at..edit.start).unwrap_or(""));
        out.push_str(&edit.text);
        at = edit.end;
    }
    out.push_str(css.get(at..).unwrap_or(""));
    out
}

/// `patchTokenStylesheet(graph, source, generated)`.
pub fn patch_token_stylesheet(
    graph: &Graph,
    source: &str,
    generated: &str,
) -> Result<(String, usize, usize), String> {
    let mut wanted: IndexMap<String, (Scope, IndexMap<String, String>)> = IndexMap::new();
    let generated_sheet = read_custom_properties(generated);
    for scope in generated_sheet.scopes {
        let key = scope.condition.clone().unwrap_or_default();
        if let Some(entry) = wanted.get_mut(&key) {
            for declaration in &scope.declarations {
                entry
                    .1
                    .insert(declaration.name.clone(), declaration.value.clone());
            }
        } else {
            let mut values = IndexMap::new();
            for declaration in &scope.declarations {
                values.insert(declaration.name.clone(), declaration.value.clone());
            }
            wanted.insert(key, (scope, values));
        }
    }
    let base = wanted
        .get("")
        .map(|(_, values)| values.clone())
        .unwrap_or_default();
    let known = known_tokens(graph);
    let profile = text_of(&graph.document_color_space);
    let _ = mode_attribute;

    let expected = |key: &str, name: &str| -> Option<String> {
        if key.is_empty() {
            return base.get(name).cloned();
        }
        if let Some(value) = wanted.get(key).and_then(|(_, values)| values.get(name)) {
            return Some(value.clone());
        }
        let variable = known.by_css_name.get(name)?;
        let mode = known.by_condition.get(key)?;
        if variable.collection.id == mode.collection.id {
            base.get(name).cloned()
        } else {
            None
        }
    };

    let mut edits: Vec<Edit> = Vec::new();
    let mut present: HashMap<String, HashSet<String>> = HashMap::new();
    let mut last_scope: IndexMap<String, usize> = IndexMap::new();
    let mut updated = 0usize;
    let target = read_custom_properties(source);
    for (scope_index, scope) in target.scopes.iter().enumerate() {
        let key = scope.condition.clone().unwrap_or_default();
        last_scope.insert(key.clone(), scope_index);
        let names = present.entry(key.clone()).or_default();
        for declaration in &scope.declarations {
            names.insert(declaration.name.clone());
            let Some(want) = expected(&key, &declaration.name) else {
                continue;
            };
            let font = names_font(&declaration.name);
            let previous =
                css_value_json(&read_css_token_value(&declaration.value, font, &profile)?);
            let next = css_value_json(&read_css_token_value(&want, font, &profile)?);
            if same_css_token_value(&previous, &next)? {
                continue;
            }
            edits.push(Edit {
                start: byte_at(source, declaration.start),
                end: byte_at(source, declaration.end),
                text: rewrite_css_token_value(&previous, &next, &want, &profile)?,
                order: edits.len(),
            });
            updated += 1;
        }
    }

    // The base set as this push leaves it, which every mode's block inherits.
    let mut inherited: IndexMap<String, String> = IndexMap::new();
    for scope in &target.scopes {
        if scope.condition.is_none() {
            for declaration in &scope.declarations {
                inherited.insert(declaration.name.clone(), declaration.value.clone());
            }
        }
    }
    for (name, value) in &base {
        inherited.insert(name.clone(), value.clone());
    }
    let inherits = |key: &str, name: &str, value: &str| -> Result<bool, String> {
        if key.is_empty() {
            return Ok(false);
        }
        let Some(from) = inherited.get(name) else {
            return Ok(false);
        };
        let font = names_font(name);
        same_css_token_value(
            &css_value_json(&read_css_token_value(from, font, &profile)?),
            &css_value_json(&read_css_token_value(value, font, &profile)?),
        )
    };

    let mut added = 0usize;
    let mut blocks: Vec<String> = Vec::new();
    for (key, (scope, values)) in &wanted {
        let mut missing: Vec<(&String, &String)> = Vec::new();
        for (name, value) in values {
            let present_name = present.get(key).is_some_and(|names| names.contains(name));
            if present_name || inherits(key, name, value)? {
                continue;
            }
            missing.push((name, value));
        }
        if missing.is_empty() {
            continue;
        }
        added += missing.len();
        match last_scope.get(key) {
            Some(index) => {
                let scope = &target.scopes[*index];
                append_to_block(source, scope, &missing, &mut edits);
            }
            None => blocks.push(new_block(scope, &missing)),
        }
    }

    let mut css = apply_edits(source, &mut edits);
    if !blocks.is_empty() {
        let separator = if css.is_empty() {
            ""
        } else if css.ends_with('\n') {
            "\n"
        } else {
            "\n\n"
        };
        css = format!("{css}{separator}{}", blocks.join("\n"));
    }
    Ok((css, updated, added))
}

fn default_mode_of(graph: &Graph, variable: &Variable) -> String {
    graph
        .vars()
        .collections()
        .get(&variable.collection_id)
        .map(|collection| text_of(&collection.default_mode_id))
        .unwrap_or_default()
}

fn value_in_mode(variable: &Variable, mode_id: &str, fallback: Option<&str>) -> Option<VarValue> {
    let direct = variable
        .values_by_mode
        .0
        .iter()
        .find(|(mode, _)| text_of(mode) == mode_id)
        .map(|(_, value)| value.clone())
        .filter(|value| !matches!(value, VarValue::Undefined));
    if direct.is_some() {
        return direct;
    }
    fallback.and_then(|fallback| {
        variable
            .values_by_mode
            .0
            .iter()
            .find(|(mode, _)| text_of(mode) == fallback)
            .map(|(_, value)| value.clone())
            .filter(|value| !matches!(value, VarValue::Undefined))
    })
}

/// The TS `declare` issue suffix for an unknown-type variable in one mode, or `None` when it
/// writes a declaration (alias or CSS expression).
fn unknown_type_issue(
    value: Option<&VarValue>,
    names: &IndexMap<String, String>,
) -> Option<&'static str> {
    match value {
        None | Some(VarValue::Undefined) => Some("has no value in this mode"),
        Some(
            VarValue::Formula { .. } | VarValue::Compose { .. } | VarValue::Unsupported { .. },
        ) => Some("uses an expression that CSS token export does not support"),
        Some(VarValue::Alias(id)) => {
            if names.contains_key(&text_of(id)) {
                None
            } else {
                Some("aliases a variable that does not exist")
            }
        }
        Some(_) => Some("has a value that does not match its type"),
    }
}

/// Structured `TokenStylesheetIssue`s from `core-token-stylesheet`'s message strings.
fn structured_issues(graph: &Graph, messages: &[String]) -> Vec<Value> {
    let variables = collection_variables(graph);
    let names = variable_css_names(&variables);
    let default_mode = |collection_id: &scene_graph::types::JsString| -> String {
        graph
            .vars()
            .collections()
            .get(collection_id)
            .map(|collection| text_of(&collection.default_mode_id))
            .unwrap_or_default()
    };
    let collections: Vec<_> = graph
        .vars()
        .collections()
        .values()
        .filter(|collection| collection.deleted.value() != Some(&true))
        .collect();
    let mut sites: std::collections::HashMap<String, Vec<(String, String)>> =
        std::collections::HashMap::new();
    for variable in &variables {
        if !crate::values::has_unknown_type(variable) {
            continue;
        }
        let mut list = Vec::new();
        let default_mode_id = default_mode_of(graph, variable);
        let default_value = value_in_mode(variable, &default_mode_id, None);
        if let Some(suffix) = unknown_type_issue(default_value.as_ref(), &names) {
            list.push((default_mode_id.clone(), suffix.to_owned()));
        }
        for collection in &collections {
            if variable.collection_id != collection.id {
                continue;
            }
            let collection_default = text_of(&collection.default_mode_id);
            for mode in &collection.modes {
                let mode_id = text_of(&mode.mode_id);
                if mode_id == collection_default {
                    continue;
                }
                let value = value_in_mode(variable, &mode_id, Some(&collection_default));
                if let Some(suffix) = unknown_type_issue(value.as_ref(), &names) {
                    list.push((mode_id, suffix.to_owned()));
                }
            }
        }
        sites.insert(text_of(&variable.id), list);
    }
    let mut cursors: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
    let mut issues = Vec::new();
    for message in messages {
        let mut issue = Map::new();
        let mut message = message.clone();
        if let Some(rest) = message.strip_prefix('"')
            && let Some(quoted) = rest.find("\" is written --")
        {
            let name = &rest[..quoted];
            if let Some(variable) = variables
                .iter()
                .find(|variable| text_of(&variable.name) == name)
            {
                issue.insert("variableId".into(), json!(text_of(&variable.id)));
                issue.insert(
                    "modeId".into(),
                    json!(default_mode(&variable.collection_id)),
                );
            }
        } else if let Some(variable) = variables
            .iter()
            .filter(|variable| message.starts_with(&format!("{} ", text_of(&variable.name))))
            .max_by_key(|variable| text_of(&variable.name).len())
        {
            let id = text_of(&variable.id);
            issue.insert("variableId".into(), json!(id));
            if let Some(list) = sites.get(&id) {
                let cursor = cursors.entry(id.clone()).or_insert(0);
                if let Some((mode_id, suffix)) = list.get(*cursor) {
                    *cursor += 1;
                    issue.insert("modeId".into(), json!(mode_id));
                    message = format!("{} {suffix}", text_of(&variable.name));
                } else {
                    issue.insert(
                        "modeId".into(),
                        json!(default_mode(&variable.collection_id)),
                    );
                }
            } else {
                issue.insert(
                    "modeId".into(),
                    json!(default_mode(&variable.collection_id)),
                );
            }
        }
        issue.insert("message".into(), json!(message));
        // Keep `message` as the first key, matching `TokenStylesheetIssue`'s order.
        let mut ordered = Map::new();
        if let Some(value) = issue.shift_remove("message") {
            ordered.insert("message".into(), value);
        }
        for (key, value) in issue {
            ordered.insert(key, value);
        }
        issues.push(Value::Object(ordered));
    }
    issues
}

/// `modeBlock` nests a mode's declarations in `:root` when its condition is an at-rule
/// (`@media`, `@supports`, `@container`). `core-token-stylesheet`'s `mode_block` writes the
/// declarations directly inside the at-rule, so the generated CSS is wrapped back to the TS
/// shape here; the shared crate needs the same fix.
fn wrap_at_rule_mode_blocks(css: &str) -> String {
    let lines: Vec<&str> = css.split_inclusive('\n').collect();
    let mut out = String::with_capacity(css.len() + 64);
    let mut index = 0usize;
    while index < lines.len() {
        let line = lines[index];
        let trimmed = line.trim_end();
        let is_at_rule = (trimmed.starts_with("@media ")
            || trimmed.starts_with("@supports ")
            || trimmed.starts_with("@container "))
            && trimmed.ends_with('{');
        if !is_at_rule {
            out.push_str(line);
            index += 1;
            continue;
        }
        let mut end = index + 1;
        while end < lines.len() && !lines[end].starts_with('}') {
            end += 1;
        }
        let body = &lines[index + 1..end.min(lines.len())];
        let direct = !body.is_empty()
            && body
                .iter()
                .all(|body_line| body_line.starts_with("  --") || body_line.trim().is_empty());
        if !direct || end >= lines.len() {
            out.push_str(line);
            index += 1;
            continue;
        }
        out.push_str(line);
        out.push_str("  :root {\n");
        for body_line in body {
            if !body_line.trim().is_empty() {
                out.push_str("  ");
            }
            out.push_str(body_line);
        }
        out.push_str("  }\n");
        out.push_str(lines[end]);
        index = end + 1;
    }
    out
}

/// `tokenStylesheet(graph, { format })`: the stylesheet and its issues, in `format` (`css` or
/// `tailwind`).
pub fn token_stylesheet(graph: &Graph, format: &str) -> Result<(String, Vec<Value>), String> {
    // TS's `buildTokenStylesheet` only checks `format === 'tailwind'`; any other value is CSS.
    let format = if format == "tailwind" {
        "tailwind"
    } else {
        "css"
    };
    let codec = core_token_stylesheet::tokens_command_codec(graph, Some(format), None, None)?;
    let parsed: Value = serde_json::from_str(&codec)
        .map_err(|error| format!("Invalid token stylesheet: {error}"))?;
    let mut css = wrap_at_rule_mode_blocks(parsed.get("css").and_then(Value::as_str).unwrap_or(""));
    let mut messages: Vec<String> = parsed
        .get("issues")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(str::to_owned)
        .collect();
    // TS `buildTokenStylesheet` lists every variable named by a live collection, even when the
    // variable's own collection id is missing or deleted; `core-token-stylesheet` drops those.
    let variables = collection_variables(graph);
    let names = variable_css_names(&variables);
    let profile = String::from_utf16_lossy(&graph.document_color_space.0);
    if profile == "srgb" {
        for variable in &variables {
            let modes = crate::values::missing_alpha_modes(variable);
            if modes.is_empty() {
                continue;
            }
            let name = names
                .get(&text_of(&variable.id))
                .cloned()
                .unwrap_or_else(|| text_of(&variable.id));
            for mode in modes {
                let Some(VarValue::Color(color)) = variable
                    .values_by_mode
                    .0
                    .iter()
                    .find(|(key, _)| text_of(key) == mode)
                    .map(|(_, value)| value)
                else {
                    continue;
                };
                let hex = sg_color::color_to_hex(json!({
                    "r": color.r,
                    "g": color.g,
                    "b": color.b,
                    "a": color.a,
                }))
                .unwrap_or_default();
                let rgb = sg_color::color_to_css(json!({
                    "r": color.r,
                    "g": color.g,
                    "b": color.b,
                }))
                .unwrap_or_default();
                if !hex.is_empty() && !rgb.is_empty() {
                    css = css.replace(&format!("--{name}: {hex};"), &format!("--{name}: {rgb};"));
                }
            }
        }
    }
    let mut numbered = Vec::new();
    for variable in &variables {
        let Some(name) = names.get(&text_of(&variable.id)) else {
            continue;
        };
        let base = derive_css_name(variable);
        if explicit_css_name(variable).is_none() && *name != base {
            numbered.push(format!(
                "\"{}\" is written --{name}: --{base} is taken",
                text_of(&variable.name)
            ));
        }
    }
    messages.retain(|message| !(message.starts_with('"') && message.contains("\" is written --")));
    numbered.extend(messages);
    let mut messages = numbered;
    for variable in collection_variables(graph) {
        if graph
            .vars()
            .collections()
            .get(&variable.collection_id)
            .is_some()
        {
            continue;
        }
        if variable
            .values_by_mode
            .0
            .iter()
            .any(|(mode, _)| mode.0.is_empty())
        {
            continue;
        }
        messages.push(format!(
            "{} has no value in this mode",
            text_of(&variable.name)
        ));
    }
    let issues = structured_issues(graph, &messages);
    Ok((css, issues))
}

/// `syncTokenStylesheet(graph, source)`: the stylesheet patched with the document's variables and
/// what the token stylesheet could not write.
pub fn sync_token_stylesheet(graph: &Graph, source: &str) -> Result<TokenStylesheetSync, String> {
    let (generated, issues) = token_stylesheet(graph, "css")?;
    let (css, updated, added) = patch_token_stylesheet(graph, source, &generated)?;
    Ok(TokenStylesheetSync {
        css,
        updated,
        added,
        issues,
    })
}
