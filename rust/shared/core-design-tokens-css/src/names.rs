//! `names.ts`, the mode helpers of `stylesheet.ts`, and `variableUnit` of `tokens/values.ts`:
//! the names and units the token reader gives the document's variables and modes.

#![forbid(unsafe_code)]

use indexmap::IndexMap;
use js_value::JsValue;
use scene_graph::scene::Graph;
use scene_graph::scene::variables::model::{Collection, Mode, VarType, Variable};
use scene_graph::types::JsString;
use twirlwind::theme_namespaces;

pub(crate) fn text(value: &JsString) -> String {
    String::from_utf16_lossy(&value.0)
}

pub(crate) fn js_text(value: &JsValue) -> Option<String> {
    match value {
        JsValue::String(units) => Some(String::from_utf16_lossy(units)),
        _ => None,
    }
}

/// `Object` truthiness of a rest field: `!!collection.key`.
pub(crate) fn truthy(value: &JsValue) -> bool {
    match value {
        JsValue::Undefined | JsValue::Null => false,
        JsValue::Bool(value) => *value,
        JsValue::Number(number) => *number != 0.0 && !number.is_nan(),
        JsValue::String(units) => !units.is_empty(),
        _ => true,
    }
}

pub(crate) fn rest<'a>(variable: &'a Variable, key: &str) -> Option<&'a JsValue> {
    variable
        .rest
        .iter()
        .find(|(name, _)| name.0.iter().copied().eq(key.encode_utf16()))
        .map(|(_, value)| value)
}

pub(crate) fn collection_rest<'a>(collection: &'a Collection, key: &str) -> Option<&'a JsValue> {
    collection
        .rest
        .iter()
        .find(|(name, _)| name.0.iter().copied().eq(key.encode_utf16()))
        .map(|(_, value)| value)
}

/// `isLibraryCollection`: the collection has an asset key.
pub fn is_library_collection(collection: &Collection) -> bool {
    collection_rest(collection, "key").is_some_and(truthy)
}

/// `collectionVariables(graph)`: every live collection's variables, in each collection's order.
pub fn collection_variables(graph: &Graph) -> Vec<Variable> {
    let vars = graph.vars();
    let mut out = Vec::new();
    for collection in vars.collections().values() {
        if collection.is_deleted() {
            continue;
        }
        for id in &collection.variable_ids {
            if let Some(variable) = vars.variables().get(id) {
                out.push(variable.clone());
            }
        }
    }
    out
}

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

fn namespace_word(word: &str) -> Option<&'static str> {
    for namespace in theme_namespaces() {
        if *namespace == word {
            return Some(namespace);
        }
    }
    Some(match word {
        "colors" | "colour" | "colours" => "color",
        "space" => "spacing",
        "radii" | "rounded" | "corner" | "corners" => "radius",
        "font-size" => "text",
        "line-height" => "leading",
        "letter-spacing" => "tracking",
        "fonts" | "font-family" => "font",
        "weight" => "font-weight",
        "shadows" => "shadow",
        _ => return None,
    })
}

/// The Tailwind namespace a token belongs to.
pub fn variable_namespace(variable: &Variable) -> Option<String> {
    if variable.type_ == VarType::Color {
        return Some("color".into());
    }
    let mut from_scopes: Vec<&'static str> = Vec::new();
    if let Some(JsValue::Array(items)) = rest(variable, "scopes") {
        for item in items {
            if let Some(scope) = js_text(item)
                && let Some(namespace) = scope_namespace(&scope)
                && !from_scopes.contains(&namespace)
            {
                from_scopes.push(namespace);
            }
        }
    }
    if from_scopes.len() == 1
        && let Some(only) = from_scopes.first()
    {
        return Some((*only).into());
    }
    let name = text(&variable.name);
    let first = name.split('/').next().unwrap_or("");
    let slug = core_token_stylesheet::token_slug(first).ok()?;
    namespace_word(&slug).map(str::to_string)
}

/// The unit a FLOAT token is written in.
pub fn variable_unit(variable: &Variable) -> String {
    if variable.type_ != VarType::Float {
        return "none".into();
    }
    if let Some(unit) = rest(variable, "unit").and_then(js_text) {
        return unit;
    }
    let scopes: Vec<String> = match rest(variable, "scopes") {
        Some(JsValue::Array(items)) => items.iter().filter_map(js_text).collect(),
        _ => Vec::new(),
    };
    if !scopes.is_empty()
        && scopes
            .iter()
            .all(|scope| matches!(scope.as_str(), "OPACITY" | "FONT_STYLE" | "FONT_VARIATIONS"))
    {
        return "none".into();
    }
    if variable_namespace(variable).as_deref() == Some("font-weight") {
        "none".into()
    } else {
        "px".into()
    }
}

/// The name `codeSyntax.WEB` gives the token, if it gives one.
pub fn explicit_css_name(variable: &Variable) -> Option<String> {
    let syntax = rest(variable, "codeSyntax")?;
    let JsValue::Object(object) = syntax else {
        return None;
    };
    let web = object.get("WEB")?;
    dom_css_tokens::parse_css_name(&js_text(web).unwrap_or_default())
}

/// `Gray/50` as COLOR is `color-gray-50`; `Space/small` is `spacing-small`.
pub fn derive_css_name(variable: &Variable) -> String {
    let namespace = variable_namespace(variable);
    let name = text(&variable.name);
    let mut segments: Vec<String> = name
        .split('/')
        .filter_map(|segment| core_token_stylesheet::token_slug(segment).ok())
        .filter(|segment| !segment.is_empty())
        .collect();
    if segments.len() > 1
        && let Some(namespace) = namespace.as_deref()
        && segments.first().and_then(|segment| namespace_word(segment)) == Some(namespace)
    {
        segments.remove(0);
    }
    let body = segments
        .iter()
        .enumerate()
        .filter(|(index, segment)| {
            let next = segments.get(index + 1);
            next.is_none_or(|next| {
                next.as_str() != segment.as_str() && !next.starts_with(&format!("{segment}-"))
            })
        })
        .map(|(_, segment)| segment.as_str())
        .collect::<Vec<_>>()
        .join("-");
    let body = if body.is_empty() {
        "token".to_string()
    } else {
        body
    };
    match namespace {
        None => body,
        Some(namespace) => {
            if body == namespace || body.starts_with(&format!("{namespace}-")) {
                body
            } else {
                format!("{namespace}-{body}")
            }
        }
    }
}

/// Document-wide custom property names, without `--`.
pub fn variable_css_names(variables: &[Variable]) -> IndexMap<String, String> {
    let mut names: IndexMap<String, String> = IndexMap::new();
    let mut taken: Vec<String> = Vec::new();
    for variable in variables {
        let Some(name) = explicit_css_name(variable) else {
            continue;
        };
        if taken.contains(&name) {
            continue;
        }
        names.insert(text(&variable.id), name.clone());
        taken.push(name);
    }
    for variable in variables {
        let id = text(&variable.id);
        if names.contains_key(&id) {
            continue;
        }
        let base = derive_css_name(variable);
        let mut name = base.clone();
        let mut n = 2;
        while taken.contains(&name) {
            name = format!("{base}-{n}");
            n += 1;
        }
        names.insert(id, name.clone());
        taken.push(name);
    }
    names
}

/// The `WEB` snippet that names a token.
pub fn css_name_code_syntax(name: &str) -> String {
    format!("var(--{name})")
}

fn namespaces_by_length() -> Vec<&'static str> {
    let mut list: Vec<&'static str> = theme_namespaces().to_vec();
    list.sort_by_key(|name| std::cmp::Reverse(name.len()));
    list
}

/// The variable name a custom property reads as.
pub fn css_name_variable_name(name: &str) -> String {
    for namespace in namespaces_by_length() {
        if let Some(rest) = name.strip_prefix(&format!("{namespace}-")) {
            return format!("{namespace}/{rest}");
        }
    }
    name.to_string()
}

/// The mode's name as an identifier.
pub fn mode_slug(collection: &Collection, mode: &Mode) -> String {
    let plain = |candidate: &Mode| {
        let slug = core_token_stylesheet::token_slug(&text(&candidate.name)).unwrap_or_default();
        if !slug.is_empty() {
            return slug;
        }
        let id = core_token_stylesheet::token_slug(&text(&candidate.mode_id)).unwrap_or_default();
        format!("mode-{}", if id.is_empty() { "unnamed".into() } else { id })
    };
    let mut taken: Vec<String> = Vec::new();
    for candidate in &collection.modes {
        let base = plain(candidate);
        let mut slug = base.clone();
        let mut n = 2;
        while taken.contains(&slug) {
            slug = format!("{base}-{n}");
            n += 1;
        }
        if candidate.mode_id == mode.mode_id {
            return slug;
        }
        taken.push(slug);
    }
    plain(mode)
}

/// The attribute a collection's manual modes are switched by.
pub fn default_mode_attribute_name(collection: &Collection) -> String {
    let slug = core_token_stylesheet::token_slug(&text(&collection.name)).unwrap_or_default();
    format!(
        "data-{}",
        if slug.is_empty() { "mode".into() } else { slug }
    )
}

/// The attribute that puts an element in a mode with no condition of its own.
pub fn mode_attribute(collection: &Collection, mode: &Mode) -> (String, String) {
    let name = collection_rest(collection, "modeAttribute")
        .and_then(js_text)
        .unwrap_or_else(|| default_mode_attribute_name(collection));
    (name, mode_slug(collection, mode))
}

/// The scope a mode applies in when it names none.
pub fn default_mode_condition(collection: &Collection, mode: &Mode) -> String {
    let (name, value) = mode_attribute(collection, mode);
    format!("[{name}=\"{value}\"]")
}
