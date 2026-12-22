//! `exportDesignTokens` (`packages/core/src/io/formats/design-tokens/export.ts`): the document's
//! variables as W3C design tokens, one file per collection mode, and a resolver that ties them
//! together. A formula variable that resolves to no value declines the export, and text and
//! effect style tokens are written beside the collections (`styles.rs`).

use std::collections::HashMap;

use js_value::JsValue;
use scene_graph::scene::Graph;
use scene_graph::scene::variables::formula::print::{PrintOptions, print_formula};
use scene_graph::scene::variables::{Collection, Mode, VarType, VarValue, Variable};
use scene_graph::types::JsString;
use serde_json::{Map, Value, json};

use crate::port;

/// The key Pairdraw's own token data is kept under in `$extensions`.
pub const PAIRDRAW_EXTENSION: &str = "dev.pairdraw";
/// The resolver document version DTCG 2025.10 requires.
pub const RESOLVER_VERSION: &str = "2025-11-01";
/// The resolver document's file name, as DTCG recommends.
pub const RESOLVER_FILE: &str = "tokens.resolver.json";
/// The styles file, one set beside the collections.
pub const STYLES_FILE: &str = "styles.tokens.json";

pub struct ExportFile {
    pub path: String,
    pub content: Value,
}

pub struct DesignTokenExport {
    pub files: Vec<ExportFile>,
    pub issues: Vec<Value>,
}

fn text(value: &JsString) -> String {
    String::from_utf16_lossy(&value.0)
}

fn units(value: &JsValue) -> Option<String> {
    match value {
        JsValue::String(units) => Some(String::from_utf16_lossy(units)),
        _ => None,
    }
}

fn rest<'a>(variable: &'a Variable, key: &str) -> Option<&'a JsValue> {
    variable
        .rest
        .iter()
        .find(|(name, _)| name.0.iter().copied().eq(key.encode_utf16()))
        .map(|(_, value)| value)
}

fn js_json(value: &JsValue) -> Option<Value> {
    serde_json::from_str(&js_value::to_marker_json(value)).ok()
}

/// A field the way `omitBy(value === undefined)` keeps it: absent for `undefined`, else its JSON,
/// including a `null` the variable stores.
fn field_value(value: &JsValue) -> Option<Value> {
    match value {
        JsValue::Undefined => None,
        other => js_json(other),
    }
}

/// `tokenSlug`'s words: lowercase, split at a lowercase-to-uppercase step and at non-letters.
fn token_slug(text: &str) -> String {
    let mut spaced = String::new();
    let mut previous: Option<char> = None;
    for c in text.chars() {
        if let Some(prev) = previous
            && prev.is_lowercase()
            && c.is_uppercase()
        {
            spaced.push(' ');
        }
        spaced.push(c);
        previous = Some(c);
    }
    spaced
        .to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .collect::<Vec<_>>()
        .join("-")
}

/// `variableUnit`: the unit a FLOAT token is written in.
fn variable_unit(variable: &Variable) -> String {
    if variable.type_ != VarType::Float {
        return "none".into();
    }
    if let Some(unit) = rest(variable, "unit") {
        // `if (variable.unit) return variable.unit`: JavaScript truthiness, and a unit that is
        // not a code unit string still counts as a unit for the token type.
        match unit {
            JsValue::String(units) => {
                if !units.is_empty() {
                    return String::from_utf16_lossy(units);
                }
            }
            JsValue::Undefined | JsValue::Null | JsValue::Bool(false) => {}
            JsValue::Number(number) if *number == 0.0 || number.is_nan() => {}
            _ => return "none".into(),
        }
    }
    let scopes: Vec<String> = match rest(variable, "scopes") {
        Some(JsValue::Array(items)) => items.iter().filter_map(units).collect(),
        _ => Vec::new(),
    };
    if !scopes.is_empty()
        && scopes
            .iter()
            .all(|scope| matches!(scope.as_str(), "OPACITY" | "FONT_STYLE" | "FONT_VARIATIONS"))
    {
        return "none".into();
    }
    // A scope names its namespace; only without one does the name's first word.
    let mut from_scopes: Vec<&'static str> = Vec::new();
    for scope in &scopes {
        if let Some(namespace) = scope_namespace(scope)
            && !from_scopes.contains(&namespace)
        {
            from_scopes.push(namespace);
        }
    }
    let namespace = if from_scopes.len() == 1 {
        from_scopes.first().copied()
    } else {
        let first = text(&variable.name);
        let first = first.split('/').next().unwrap_or("");
        namespace_word(&token_slug(first))
    };
    if namespace == Some("font-weight") {
        "none".into()
    } else {
        "px".into()
    }
}

/// `SCOPE_NAMESPACES` (`tokens/names.ts`).
fn scope_namespace(scope: &str) -> Option<&'static str> {
    Some(match scope {
        "CORNER_RADIUS" => "radius",
        "GAP" | "WIDTH_HEIGHT" => "spacing",
        "FONT_SIZE" => "text",
        "LINE_HEIGHT" => "leading",
        "LETTER_SPACING" => "tracking",
        "FONT_FAMILY" => "font",
        "FONT_STYLE" => "font-weight",
        "EFFECT_FLOAT" => "blur",
        _ => return None,
    })
}

/// `NAMESPACE_WORDS` for the first name segment, as far as the unit choice reads it.
fn namespace_word(word: &str) -> Option<&'static str> {
    Some(match word {
        "color" | "colors" | "colour" | "colours" => "color",
        "space" | "spacing" => "spacing",
        "radius" | "radii" | "rounded" | "corner" | "corners" => "radius",
        "text" | "font-size" => "text",
        "leading" | "line-height" => "leading",
        "tracking" | "letter-spacing" => "tracking",
        "font" | "fonts" | "font-family" => "font",
        "weight" | "font-weight" => "font-weight",
        "shadow" | "shadows" => "shadow",
        "blur" => "blur",
        _ => return None,
    })
}

/// `namesFontFamily`: a string token that names fonts and nothing else.
fn names_font_family(variable: &Variable) -> bool {
    let scopes: Vec<String> = match rest(variable, "scopes") {
        Some(JsValue::Array(items)) => items.iter().filter_map(units).collect(),
        _ => Vec::new(),
    };
    !scopes.is_empty() && scopes.iter().all(|scope| scope == "FONT_FAMILY")
}

/// The DTCG type a variable is written as, chosen so Figma can import it.
fn variable_token_type(variable: &Variable) -> &'static str {
    match variable.type_ {
        VarType::Color => "color",
        VarType::Boolean => "number",
        VarType::String if names_font_family(variable) => "fontFamily",
        VarType::String => "string",
        VarType::Float => {
            let unit = variable_unit(variable);
            if unit == "px" || unit == "rem" {
                "dimension"
            } else if unit == "ms" || unit == "s" {
                "duration"
            } else {
                "number"
            }
        }
    }
}

fn color_json(color: &scene_graph::types::Color) -> Value {
    json!({ "r": color.r, "g": color.g, "b": color.b, "a": color.a })
}

/// `literalTokenValue`: a variable's own value in the shape its token type takes.
fn literal_token_value(
    variable: &Variable,
    value: &VarValue,
    profile: &str,
) -> Result<Value, String> {
    match value {
        VarValue::Color(color) => {
            port::color_token_value(color_json(color), Value::String(profile.into()))
        }
        VarValue::Bool(flag) => Ok(json!(if *flag { 1 } else { 0 })),
        VarValue::Str(text) => Ok(Value::String(text_of(text))),
        VarValue::Num(number) => match variable_token_type(variable) {
            "dimension" => port::dimension_token_value(*number),
            "duration" => {
                let value = if variable_unit(variable) == "ms" {
                    number / 1000.0
                } else {
                    *number
                };
                let value = port::trim_number(value)?;
                Ok(json!({ "value": value, "unit": "s" }))
            }
            _ => Ok(json!(port::trim_number(*number)?)),
        },
        VarValue::Undefined => Ok(Value::Null),
        VarValue::Alias(_)
        | VarValue::Formula { .. }
        | VarValue::Compose { .. }
        | VarValue::Unsupported { .. } => Err("Error: a value that did not resolve".into()),
    }
}

pub fn text_of(value: &JsString) -> String {
    String::from_utf16_lossy(&value.0)
}

/// `tokenSegment`: a name segment as a DTCG token name.
fn token_segment(segment: &str) -> String {
    let replaced: String = segment
        .chars()
        .map(|c| if matches!(c, '{' | '}' | '.') { '-' } else { c })
        .collect();
    let trimmed = replaced.trim_start_matches('$');
    if trimmed.is_empty() {
        "token".into()
    } else {
        trimmed.to_owned()
    }
}

pub fn token_path(name: &str) -> Vec<String> {
    let mut segments: Vec<String> = name
        .split('/')
        .map(|segment| segment.trim_matches(js_value::ops::is_js_space))
        .filter(|segment| !segment.is_empty())
        .map(token_segment)
        .collect();
    if segments.is_empty() {
        segments.push("token".into());
    }
    segments
}

/// `fileSegment` through the shared port, which knows every character file systems refuse.
fn file_segment(name: &str) -> String {
    port::file_segment(name.to_owned()).unwrap_or_else(|_| "Untitled".into())
}

pub fn token_reference(path: &[String]) -> String {
    format!("{{{}}}", path.join("."))
}

pub fn path_name(path: &[String]) -> String {
    path.iter()
        .filter(|segment| *segment != "$root")
        .cloned()
        .collect::<Vec<_>>()
        .join("/")
}

/// `numberedName`: `name`, or the first of `name 2`, `name 3`… that `taken` does not hold.
fn numbered_name(name: &str, taken: &[String]) -> String {
    if !taken.iter().any(|candidate| candidate == name) {
        return name.to_owned();
    }
    let mut index = 2;
    loop {
        let candidate = format!("{name} {index}");
        if !taken.contains(&candidate) {
            return candidate;
        }
        index += 1;
    }
}

/// Names made distinct by numbering repeats: `Theme`, `Theme 2`.
fn distinct(names: Vec<String>, reserved: &[String]) -> Vec<String> {
    let mut taken: Vec<String> = reserved.to_vec();
    names
        .into_iter()
        .map(|name| {
            let candidate = numbered_name(&name, &taken);
            taken.push(candidate.clone());
            candidate
        })
        .collect()
}

/// `placeTokens`: a path another entry extends places it at `$root`; a repeated position is a
/// duplicate.
pub fn place_tokens(entries: &[(usize, Vec<String>)]) -> (Vec<(usize, Vec<String>)>, Vec<usize>) {
    let mut groups: Vec<String> = Vec::new();
    for (_, path) in entries {
        for length in 1..path.len() {
            groups.push(path[..length].join("\u{0}"));
        }
    }
    let mut placed = Vec::new();
    let mut taken: Vec<String> = Vec::new();
    let mut duplicates = Vec::new();
    for (key, path) in entries {
        let mut position = path.clone();
        if groups.contains(&path.join("\u{0}")) {
            position.push("$root".into());
        }
        let id = position.join("\u{0}");
        if taken.contains(&id) {
            duplicates.push(*key);
            continue;
        }
        taken.push(id);
        placed.push((*key, position));
    }
    (placed, duplicates)
}

/// A collection's placed variables: the variable id and its token path.
type PlacedVariable = (String, Vec<String>);
/// Every collection's placed variables, by collection id.
type PlacedByCollection = Vec<(String, Vec<PlacedVariable>)>;

/// `Object` key order: an array index first, ascending, as JavaScript lists plain objects.
fn array_index(key: &str) -> Option<u32> {
    let canonical = key == "0" || (!key.starts_with('0') && !key.is_empty());
    if canonical && key.bytes().all(|byte| byte.is_ascii_digit()) {
        key.parse::<u32>().ok().filter(|index| *index != u32::MAX)
    } else {
        None
    }
}

/// `object[key] = value` on a plain object: an array index takes its ascending place.
fn insert_js(map: &mut Map<String, Value>, key: String, value: Value) {
    let Some(index) = array_index(&key) else {
        map.insert(key, value);
        return;
    };
    let mut entries: Vec<(String, Value)> = std::mem::take(map).into_iter().collect();
    let at = entries
        .iter()
        .position(|(existing, _)| array_index(existing).is_none_or(|other| other > index))
        .unwrap_or(entries.len());
    entries.insert(at, (key, value));
    *map = entries.into_iter().collect();
}

/// `tokenTree`: nests tokens into groups by their placed paths.
pub fn token_tree(tokens: &[(Vec<String>, Value)]) -> Map<String, Value> {
    let mut root = Map::new();
    for (path, token) in tokens {
        let mut group = &mut root;
        for segment in &path[..path.len().saturating_sub(1)] {
            if !group.contains_key(segment) {
                insert_js(group, segment.clone(), Value::Object(Map::new()));
            }
            let Some(entry) = group.get_mut(segment) else {
                // INFALLIBLE: insert_js put the segment there.
                return root;
            };
            if !entry.is_object() {
                *entry = Value::Object(Map::new());
            }
            let Value::Object(object) = entry else {
                // INFALLIBLE: the entry was made an object just above.
                return root;
            };
            group = object;
        }
        insert_js(
            group,
            path.last().cloned().unwrap_or_else(|| "token".into()),
            token.clone(),
        );
    }
    root
}

fn mode_extension(collection: &Collection, mode: &Mode) -> Value {
    let mut fields = Map::new();
    fields.insert("collection".into(), Value::String(text(&collection.name)));
    fields.insert("mode".into(), Value::String(text(&mode.name)));
    fields.insert(
        "default".into(),
        Value::Bool(mode.mode_id == collection.default_mode_id),
    );
    if let Some(condition) = mode.condition.value() {
        fields.insert("condition".into(), Value::String(text_of(condition)));
    }
    if let Some(attribute) = member(&collection.rest, "modeAttribute").and_then(field_value) {
        fields.insert("modeAttribute".into(), attribute);
    }
    let mut extensions = Map::new();
    extensions.insert(PAIRDRAW_EXTENSION.into(), Value::Object(fields));
    Value::Object(extensions)
}

fn member<'a>(members: &'a [(JsString, JsValue)], key: &str) -> Option<&'a JsValue> {
    members
        .iter()
        .find(|(name, _)| name.0.iter().copied().eq(key.encode_utf16()))
        .map(|(_, value)| value)
}

/// Pairdraw's own token fields, which DTCG has no place for.
fn pairdraw_fields(
    variable: &Variable,
    mode_id: &JsString,
    formula: Option<&str>,
) -> Option<Value> {
    let mut fields = Map::new();
    if let Some(formula) = formula {
        fields.insert("formula".into(), Value::String(formula.to_owned()));
    }
    if let Some(unit) = rest(variable, "unit").and_then(field_value) {
        fields.insert("unit".into(), unit);
    }
    if let Some(JsValue::Object(expressions)) = rest(variable, "expressions")
        && let Some(JsValue::Object(expression)) = expressions.get(&mode_id.0)
        && let Some(css) = expression.get("css")
        && let Some(css) = field_value(css)
    {
        fields.insert("expression".into(), css);
    }
    if let Some(scopes) = rest(variable, "scopes").and_then(field_value) {
        fields.insert("scopes".into(), scopes);
    }
    if let Some(code_syntax) = rest(variable, "codeSyntax").and_then(field_value) {
        fields.insert("codeSyntax".into(), code_syntax);
    }
    if variable.hidden_from_publishing {
        fields.insert("hiddenFromPublishing".into(), Value::Bool(true));
    }
    (!fields.is_empty()).then(|| Value::Object(fields))
}

/// A variable's value in one mode as a token.
fn variable_token(
    graph: &Graph,
    references: &HashMap<String, Vec<String>>,
    collection_of: &HashMap<String, String>,
    issues: &mut Vec<Value>,
    collection: &Collection,
    mode: &Mode,
    variable: &Variable,
) -> Result<Option<Value>, String> {
    let mode_id = &mode.mode_id;
    let Some(value) = variable.values_by_mode.get(&text(mode_id)) else {
        issues.push(json!({ "kind": "missing-value", "collection": text(&collection.name), "mode": text(&mode.name), "token": text(&variable.name) }));
        return Ok(None);
    };
    let mut figma = Map::new();
    let mut formula_text: Option<String> = None;
    let token_value = match value {
        VarValue::Formula { node, .. } => {
            let resolved = graph.resolve_variable(&variable.id, Some(mode_id), None);
            let missing = value
                .references()
                .iter()
                .any(|id| !references.contains_key(&text(id)));
            if missing || resolved.is_none() {
                issues.push(json!({ "kind": "missing-alias", "collection": text(&collection.name), "mode": text(&mode.name), "token": text(&variable.name) }));
                return Ok(None);
            }
            let reference = |id: &JsString| -> Vec<u16> {
                let path = references.get(&text(id)).map(Vec::as_slice).unwrap_or(&[]);
                token_reference(path).encode_utf16().collect()
            };
            let types = |id: &JsString| graph.vars().variables().get(id).map(|v| v.type_);
            let options = PrintOptions {
                width: None,
                display: None,
                type_: Some(&types),
            };
            let printed = print_formula(node, &reference, &options)?;
            formula_text = Some(String::from_utf16_lossy(&printed));
            // The check above returned for no value; a graph that resolves differently reaches
            // no recorded case, and must not panic.
            let Some(resolved) = resolved else {
                return Err("Error: a formula variable resolved to no value".into());
            };
            literal_token_value(variable, &resolved, &text(&graph.document_color_space))?
        }
        VarValue::Compose { .. } | VarValue::Unsupported { .. } => {
            issues.push(json!({ "kind": "unsupported-expression", "collection": text(&collection.name), "mode": text(&mode.name), "token": text(&variable.name) }));
            return Ok(None);
        }
        VarValue::Alias(alias) => {
            let path = references.get(&text(alias));
            let target = graph.vars().variables().get(alias);
            let (Some(path), Some(target)) = (path, target) else {
                issues.push(json!({ "kind": "missing-alias", "collection": text(&collection.name), "mode": text(&mode.name), "token": text(&variable.name) }));
                return Ok(None);
            };
            if collection_of.get(&text(alias)) != Some(&text(&collection.id)) {
                let mut alias_data = Map::new();
                alias_data.insert(
                    "targetVariableName".into(),
                    Value::String(text(&target.name)),
                );
                if let Some(target_collection) = collection_of.get(&text(alias)).and_then(|id| {
                    graph
                        .vars()
                        .collections()
                        .get(&JsString(id.encode_utf16().collect()))
                }) {
                    alias_data.insert(
                        "targetVariableSetName".into(),
                        Value::String(text(&target_collection.name)),
                    );
                }
                figma.insert("com.figma.aliasData".into(), Value::Object(alias_data));
            }
            Value::String(token_reference(path))
        }
        value => literal_token_value(variable, value, &text(&graph.document_color_space))?,
    };
    let unknown_type = variable
        .rest
        .iter()
        .any(|(key, _)| String::from_utf16_lossy(&key.0) == "__pairdraw_unknown_type");
    if variable.type_ == VarType::Boolean && !unknown_type {
        figma.insert("com.figma.type".into(), Value::String("boolean".into()));
    }
    if let Some(fields) = pairdraw_fields(variable, mode_id, formula_text.as_deref()) {
        figma.insert(PAIRDRAW_EXTENSION.into(), fields);
    }
    let mut token = Map::new();
    token.insert(
        "$type".into(),
        Value::String(variable_token_type(variable).into()),
    );
    token.insert("$value".into(), token_value);
    if !variable.description.0.is_empty() {
        token.insert(
            "$description".into(),
            Value::String(text(&variable.description)),
        );
    }
    if !figma.is_empty() {
        token.insert("$extensions".into(), Value::Object(figma));
    }
    Ok(Some(Value::Object(token)))
}

/// `withOriginalName`: keeps a name the token path could not hold in Pairdraw's extension.
pub fn with_original_name(token: Value, name: &str, path: &[String]) -> Value {
    if path_name(path) == name {
        return token;
    }
    let mut token = match token {
        Value::Object(map) => map,
        other => return other,
    };
    let mut extensions = match token.remove("$extensions") {
        Some(Value::Object(map)) => map,
        _ => Map::new(),
    };
    let mut own = match extensions.remove(PAIRDRAW_EXTENSION) {
        Some(Value::Object(map)) => map,
        _ => Map::new(),
    };
    own.insert("name".into(), Value::String(name.into()));
    extensions.insert(PAIRDRAW_EXTENSION.into(), Value::Object(own));
    token.insert("$extensions".into(), Value::Object(extensions));
    Value::Object(token)
}

struct CollectionFiles {
    name: String,
    modes: Vec<(String, String, bool)>,
}

fn resolver_document(collections: &[CollectionFiles], styles_path: Option<&str>) -> Value {
    let mut sets = Map::new();
    let mut modifiers = Map::new();
    let mut order = Vec::new();
    let pointer = |name: &str| name.replace('~', "~0").replace('/', "~1");
    for CollectionFiles { name, modes } in collections {
        if modes.len() == 1 {
            sets.insert(name.clone(), json!({ "sources": [{ "$ref": modes[0].1 }] }));
            order.push(json!({ "$ref": format!("#/sets/{}", pointer(name)) }));
            continue;
        }
        let mut contexts = Map::new();
        for (mode_name, path, _) in modes {
            contexts.insert(mode_name.clone(), json!([{ "$ref": path }]));
        }
        let default = modes
            .iter()
            .find(|(_, _, is_default)| *is_default)
            .map(|(name, _, _)| name.clone())
            .unwrap_or_else(|| modes[0].0.clone());
        modifiers.insert(
            name.clone(),
            json!({ "contexts": contexts, "default": default }),
        );
        order.push(json!({ "$ref": format!("#/modifiers/{}", pointer(name)) }));
    }
    if let Some(styles_path) = styles_path {
        sets.insert(
            "Styles".into(),
            json!({ "sources": [{ "$ref": styles_path }] }),
        );
        order.push(json!({ "$ref": "#/sets/Styles" }));
    }
    let mut resolver = Map::new();
    resolver.insert("version".into(), Value::String(RESOLVER_VERSION.into()));
    if !sets.is_empty() {
        resolver.insert("sets".into(), Value::Object(sets));
    }
    if !modifiers.is_empty() {
        resolver.insert("modifiers".into(), Value::Object(modifiers));
    }
    resolver.insert("resolutionOrder".into(), Value::Array(order));
    Value::Object(resolver)
}

/// `exportDesignTokens(graph)`: one file per collection mode, and a resolver when anything is
/// written. Text and effect style tokens are written beside the collections (`styles.rs`).
pub fn export_design_tokens(graph: &Graph) -> Result<DesignTokenExport, String> {
    let mut issues: Vec<Value> = Vec::new();
    let collections: Vec<&Collection> = graph
        .live_collections()
        .iter()
        .filter_map(|id| graph.vars().collections().get(id))
        .collect();
    let mut references: HashMap<String, Vec<String>> = HashMap::new();
    let mut collection_of: HashMap<String, String> = HashMap::new();
    let mut placed_by_collection: PlacedByCollection = Vec::new();
    for collection in &collections {
        let variables: Vec<&Variable> = collection
            .variable_ids
            .iter()
            .filter_map(|id| graph.vars().variables().get(id))
            .collect();
        let entries: Vec<(usize, Vec<String>)> = variables
            .iter()
            .enumerate()
            .map(|(index, variable)| (index, token_path(&text(&variable.name))))
            .collect();
        let (placed, duplicates) = place_tokens(&entries);
        for index in duplicates {
            issues.push(json!({
                "kind": "duplicate-path",
                "collection": text(&collection.name),
                "token": text(&variables[index].name),
            }));
        }
        let mut placed_variables = Vec::new();
        for (index, path) in placed {
            let variable = variables[index];
            references.insert(text(&variable.id), path.clone());
            collection_of.insert(text(&variable.id), text(&collection.id));
            placed_variables.push((text(&variable.id), path));
        }
        placed_by_collection.push((text(&collection.id), placed_variables));
    }
    let folders = distinct(
        collections
            .iter()
            .map(|collection| file_segment(&text(&collection.name)))
            .collect(),
        &[],
    );
    let collection_names = distinct(
        collections
            .iter()
            .map(|collection| text(&collection.name))
            .collect(),
        &[],
    );
    let mut files: Vec<ExportFile> = Vec::new();
    let mut collection_files: Vec<CollectionFiles> = Vec::new();
    for (index, collection) in collections.iter().enumerate() {
        let file_names = distinct(
            collection
                .modes
                .iter()
                .map(|mode| file_segment(&text(&mode.name)))
                .collect(),
            &[],
        );
        let mode_names = distinct(
            collection
                .modes
                .iter()
                .map(|mode| text(&mode.name))
                .collect(),
            &[],
        );
        let placed = placed_by_collection
            .iter()
            .find(|(id, _)| *id == text(&collection.id))
            .map(|(_, placed)| placed.clone())
            .unwrap_or_default();
        let mut files_for_collection = Vec::new();
        for (mode_index, mode) in collection.modes.iter().enumerate() {
            let path = format!("{}/{}.tokens.json", folders[index], file_names[mode_index]);
            let mut tokens: Vec<(Vec<String>, Value)> = Vec::new();
            for (variable_id, token_at) in &placed {
                let Some(variable) = collection
                    .variable_ids
                    .iter()
                    .filter_map(|id| graph.vars().variables().get(id))
                    .find(|variable| text(&variable.id) == *variable_id)
                else {
                    continue;
                };
                if let Some(token) = variable_token(
                    graph,
                    &references,
                    &collection_of,
                    &mut issues,
                    collection,
                    mode,
                    variable,
                )? {
                    tokens.push((
                        token_at.clone(),
                        with_original_name(token, &text(&variable.name), token_at),
                    ));
                }
            }
            let mut content = token_tree(&tokens);
            content.insert("$extensions".into(), mode_extension(collection, mode));
            files.push(ExportFile {
                path: path.clone(),
                content: Value::Object(content),
            });
            files_for_collection.push((
                mode_names[mode_index].clone(),
                path,
                mode.mode_id == collection.default_mode_id,
            ));
        }
        collection_files.push(CollectionFiles {
            name: collection_names[index].clone(),
            modes: files_for_collection,
        });
    }
    let styles = crate::styles::style_tokens(graph, &references, &mut issues);
    let styles_path = styles.as_ref().map(|(path, _)| path.clone());
    if let Some((path, content)) = styles {
        files.push(ExportFile { path, content });
    }
    if !files.is_empty() {
        files.push(ExportFile {
            path: RESOLVER_FILE.into(),
            content: resolver_document(&collection_files, styles_path.as_deref()),
        });
    }
    Ok(DesignTokenExport { files, issues })
}
