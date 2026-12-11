//! The `tokens` RPC command (`packages/core/src/rpc/variables-command.ts`) for the `css` and
//! `tailwind` formats: `exportTokenStylesheet` (`core/src/tools/codegen/tokens.ts`) over
//! `buildTokenStylesheet` (`dom-css/src/tokens/stylesheet.ts`) with the names of
//! `tokens/names.ts` and the units of `tokens/values.ts`, as the headless CLI runs it.
//!
//! The TS checks every declaration and mode condition by parsing it with `@acemir/cssom`
//! (`tokens/validate.ts`). Here a string that plainly parses as written (a name of letters,
//! digits, `_` and `-`; a value without `;`, braces, `!`, comments, backslashes outside a string
//! the exporter quoted, or unbalanced brackets and quotes) passes, as the parser passes it; any
//! other string is refused as `Unported`, as are number formulas (`formulaToCSS`), the `dtcg`
//! format, a mode with a condition of its own, a `WEB` code syntax that is not a plain `--name`
//! or `var(--name)`, non-finite color channels, and text with lone surrogates.

#![forbid(unsafe_code)]

use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

pub use js_out::V;
use js_value::JsValue;
use regex::Regex;
use scene_graph::scene::Graph;
use scene_graph::scene::variables::{Collection, Mode, VarType, VarValue, Variable};
use scene_graph::types::JsString;
use unicode_normalization::UnicodeNormalization;

type R<T> = Result<T, String>;

fn unported(what: impl std::fmt::Display) -> String {
    format!("Unported: {what}")
}

fn text(s: &JsString) -> R<String> {
    String::from_utf16(&s.0).map_err(|_| unported("text with a lone surrogate"))
}

fn rest<'a>(rest: &'a [(JsString, JsValue)], key: &str) -> Option<&'a JsValue> {
    rest.iter()
        .find(|(k, _)| k.0.iter().copied().eq(key.encode_utf16()))
        .map(|(_, v)| v)
}

fn js_str(value: &JsValue) -> R<Option<String>> {
    match value {
        JsValue::String(units) => String::from_utf16(units)
            .map(Some)
            .map_err(|_| unported("text with a lone surrogate")),
        _ => Ok(None),
    }
}

fn member<'a>(value: &'a JsValue, key: &str) -> Option<&'a JsValue> {
    match value {
        JsValue::Object(object) => object.get(key),
        _ => None,
    }
}

// --- names (`tokens/names.ts`) -------------------------------------------------------------

/// `themeNamespaces` of twirlwind 0.4.1.
const THEME_NAMESPACES: [&str; 20] = [
    "color",
    "font",
    "text",
    "font-weight",
    "tracking",
    "leading",
    "tab-size",
    "breakpoint",
    "container",
    "spacing",
    "radius",
    "shadow",
    "inset-shadow",
    "drop-shadow",
    "blur",
    "perspective",
    "zoom",
    "aspect",
    "ease",
    "animate",
];

/// The names an object literal inherits from `Object.prototype`.
const OBJECT_MEMBERS: [&str; 12] = [
    "constructor",
    "__proto__",
    "toString",
    "toLocaleString",
    "valueOf",
    "hasOwnProperty",
    "isPrototypeOf",
    "propertyIsEnumerable",
    "__defineGetter__",
    "__defineSetter__",
    "__lookupGetter__",
    "__lookupSetter__",
];

/// `SCOPE_NAMESPACES`.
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

/// `NAMESPACE_WORDS[word]`. `constructor` reads `Object.prototype` there and is refused.
fn namespace_word(word: &str) -> R<Option<&'static str>> {
    if word == "constructor" {
        return Err(unported("a token group named constructor"));
    }
    if let Some(namespace) = THEME_NAMESPACES.iter().find(|n| **n == word) {
        return Ok(Some(namespace));
    }
    Ok(Some(match word {
        "colors" | "colour" | "colours" => "color",
        "space" => "spacing",
        "radii" | "rounded" | "corner" | "corners" => "radius",
        "font-size" => "text",
        "line-height" => "leading",
        "letter-spacing" => "tracking",
        "fonts" | "font-family" => "font",
        "weight" => "font-weight",
        "shadows" => "shadow",
        _ => return Ok(None),
    }))
}

static CASE_JOIN: LazyLock<Option<Regex>> = LazyLock::new(|| Regex::new(r"(\p{Ll})(\p{Lu})").ok());
static WORD_BREAK: LazyLock<Option<Regex>> = LazyLock::new(|| Regex::new(r"[^\p{L}\p{N}]+").ok());

/// `tokenSlug(text)`.
pub fn token_slug(text: &str) -> R<String> {
    let (Some(case_join), Some(word_break)) = (CASE_JOIN.as_ref(), WORD_BREAK.as_ref()) else {
        return Err("tokenSlug: pattern".into());
    };
    let normalized: String = text.nfkc().collect();
    let joined = case_join
        .replace_all(&normalized, "${1} ${2}")
        .to_lowercase();
    let words: Vec<&str> = word_break
        .split(&joined)
        .filter(|w| !w.is_empty())
        .collect();
    Ok(words.join("-"))
}

/// What a token needs from its variable, read once.
struct Token<'g> {
    variable: &'g Variable,
    name: String,
    scopes: Vec<String>,
    explicit: Option<String>,
    unit: Option<String>,
}

fn token(variable: &Variable) -> R<Token<'_>> {
    let mut scopes = Vec::new();
    if let Some(JsValue::Array(items)) = rest(&variable.rest, "scopes") {
        for item in items {
            // `SCOPE_NAMESPACES[scope]` reads a property: an object's own names are refused, and
            // a value that is not a string or a list names no scope, as an unknown string does.
            match (js_str(item)?, item) {
                (Some(scope), _) if OBJECT_MEMBERS.contains(&scope.as_str()) => {
                    return Err(unported("a scope named like an Object member"));
                }
                (Some(scope), _) => scopes.push(scope),
                (None, JsValue::Array(_)) => return Err(unported("a scope that is a list")),
                (None, _) => scopes.push(String::new()),
            }
        }
    }
    let web = rest(&variable.rest, "codeSyntax").and_then(|syntax| member(syntax, "WEB"));
    let explicit = match web {
        None | Some(JsValue::Undefined | JsValue::Null) => None,
        Some(value) => match js_str(value)? {
            Some(snippet) => parse_css_name(&snippet)?,
            None => return Err(unported("a WEB code syntax that is not a string")),
        },
    };
    let unit = match rest(&variable.rest, "unit") {
        None | Some(JsValue::Undefined | JsValue::Null) => None,
        Some(value) => match js_str(value)? {
            Some(unit) if unit.is_empty() => None,
            Some(unit) => Some(unit),
            None => return Err(unported("a unit that is not a string")),
        },
    };
    Ok(Token {
        variable,
        name: text(&variable.name)?,
        scopes,
        explicit,
        unit,
    })
}

fn plain_name_char(c: char) -> bool {
    c.is_alphanumeric() || c == '-' || c == '_'
}

/// `parseCSSName(snippet)` for the snippets that are plainly one word or one `var()`.
fn parse_css_name(snippet: &str) -> R<Option<String>> {
    let trimmed = snippet.trim_matches([' ', '\t', '\n', '\r', '\u{c}']);
    if trimmed.is_empty() {
        return Ok(None);
    }
    let inner = trimmed
        .strip_prefix("var(")
        .and_then(|rest| rest.strip_suffix(')'))
        .map(|inner| inner.trim_matches([' ', '\t', '\n', '\r', '\u{c}']));
    let word = inner.unwrap_or(trimmed);
    if !word.chars().all(plain_name_char) {
        return Err(unported("a WEB code syntax beyond a plain name"));
    }
    Ok(word
        .strip_prefix("--")
        .filter(|name| !name.is_empty())
        .map(str::to_owned))
}

/// `variableNamespace(variable)`.
fn variable_namespace(token: &Token<'_>) -> R<Option<&'static str>> {
    if token.variable.type_ == VarType::Color {
        return Ok(Some("color"));
    }
    let mut from_scopes: Vec<Option<&'static str>> = Vec::new();
    for scope in &token.scopes {
        let namespace = scope_namespace(scope);
        if !from_scopes.contains(&namespace) {
            from_scopes.push(namespace);
        }
    }
    if let [Some(only)] = from_scopes[..] {
        return Ok(Some(only));
    }
    let first = token.name.split('/').next().unwrap_or_default();
    namespace_word(&token_slug(first)?)
}

/// `deriveCSSName(variable)`.
fn derive_css_name(token: &Token<'_>) -> R<String> {
    let namespace = variable_namespace(token)?;
    let mut segments = Vec::new();
    for part in token.name.split('/') {
        let slug = token_slug(part)?;
        if !slug.is_empty() {
            segments.push(slug);
        }
    }
    if segments.len() > 1
        && let Some(namespace) = namespace
        && namespace_word(&segments[0])? == Some(namespace)
    {
        segments.remove(0);
    }
    let kept: Vec<&str> = segments
        .iter()
        .enumerate()
        .filter(|(index, segment)| match segments.get(index + 1) {
            None => true,
            Some(next) => next != *segment && !next.starts_with(&format!("{segment}-")),
        })
        .map(|(_, segment)| segment.as_str())
        .collect();
    let body = if kept.is_empty() {
        "token".to_string()
    } else {
        kept.join("-")
    };
    match namespace {
        Some(namespace) if body != namespace && !body.starts_with(&format!("{namespace}-")) => {
            Ok(format!("{namespace}-{body}"))
        }
        _ => Ok(body),
    }
}

/// `variableCSSNames(variables)`.
fn variable_css_names(tokens: &[Token<'_>]) -> R<HashMap<JsString, String>> {
    let mut names = HashMap::new();
    let mut taken = HashSet::new();
    for token in tokens {
        let Some(name) = &token.explicit else {
            continue;
        };
        if taken.contains(name) {
            continue;
        }
        names.insert(token.variable.id.clone(), name.clone());
        taken.insert(name.clone());
    }
    for token in tokens {
        if names.contains_key(&token.variable.id) {
            continue;
        }
        let base = derive_css_name(token)?;
        let mut name = base.clone();
        let mut n = 2;
        while taken.contains(&name) {
            name = format!("{base}-{n}");
            n += 1;
        }
        names.insert(token.variable.id.clone(), name.clone());
        taken.insert(name);
    }
    Ok(names)
}

// --- values (`tokens/values.ts`) -----------------------------------------------------------

const UNITLESS_SCOPES: [&str; 3] = ["OPACITY", "FONT_STYLE", "FONT_VARIATIONS"];

/// `variableUnit(variable)`.
fn variable_unit(token: &Token<'_>) -> R<String> {
    if token.variable.type_ != VarType::Float {
        return Ok("none".into());
    }
    if let Some(unit) = &token.unit {
        return Ok(unit.clone());
    }
    if !token.scopes.is_empty()
        && token
            .scopes
            .iter()
            .all(|scope| UNITLESS_SCOPES.contains(&scope.as_str()))
    {
        return Ok("none".into());
    }
    Ok(if variable_namespace(token)? == Some("font-weight") {
        "none".into()
    } else {
        "px".into()
    })
}

/// `String(Number(value.toFixed(6)))`.
fn trim_number(value: f64) -> String {
    if !value.is_finite() || value.abs() >= 1e21 {
        return js_json::number_to_string(value);
    }
    let fixed = format!("{value:.6}");
    js_json::number_to_string(fixed.parse::<f64>().unwrap_or(f64::NAN))
}

/// `tokenNumberToCSS(value, unit)`.
fn token_number_to_css(value: f64, unit: &str) -> String {
    let value = if unit == "rem" { value / 16.0 } else { value };
    let number = trim_number(value);
    if unit == "none" || number == "0" {
        number
    } else {
        format!("{number}{unit}")
    }
}

// --- the validator (`tokens/validate.ts`) ----------------------------------------------------

fn balanced(value: &str) -> bool {
    let mut depth = 0i32;
    let mut quote: Option<char> = None;
    for c in value.chars() {
        match quote {
            Some(q) if c == q => quote = None,
            Some(_) => {}
            None => match c {
                '"' | '\'' => quote = Some(c),
                '(' => depth += 1,
                ')' => {
                    depth -= 1;
                    if depth < 0 {
                        return false;
                    }
                }
                _ => {}
            },
        }
    }
    depth == 0 && quote.is_none()
}

/// `validate.declaration(name, value)` where the answer is plain.
fn declaration_is_valid(name: &str, value: &str, quoted: bool) -> R<bool> {
    if name.is_empty() || !name.chars().all(plain_name_char) {
        return Err(unported(format!(
            "checking the custom property name --{name}"
        )));
    }
    if quoted {
        return if value.chars().any(|c| matches!(c, '\r' | '\u{c}' | '\0')) {
            Err(unported("checking a string with a CR, FF or NUL"))
        } else {
            Ok(true)
        };
    }
    let trimmed = value.trim_matches([' ', '\t', '\n', '\r', '\u{c}']);
    let plain = !trimmed.is_empty()
        && value
            .chars()
            .all(|c| c.is_alphanumeric() || " #.,%()+-*/_\"'".contains(c) || (c as u32) >= 0x80)
        && !value.contains("/*")
        && !value.chars().any(|c| matches!(c, '\u{80}'..='\u{9f}'))
        && balanced(value);
    if plain {
        Ok(true)
    } else {
        Err(unported(format!(
            "checking the value {value:?} with the CSS parser"
        )))
    }
}

// --- the stylesheet (`tokens/stylesheet.ts`) -------------------------------------------------

#[derive(Clone)]
struct Declaration {
    name: String,
    value: String,
}

/// `modeSlug(collection, mode)`.
fn mode_slug(collection: &Collection, mode: &Mode) -> R<String> {
    let plain = |m: &Mode| -> R<String> {
        let slug = token_slug(&text(&m.name)?)?;
        if !slug.is_empty() {
            return Ok(slug);
        }
        let id = token_slug(&text(&m.mode_id)?)?;
        Ok(format!(
            "mode-{}",
            if id.is_empty() {
                "unnamed"
            } else {
                id.as_str()
            }
        ))
    };
    let mut taken = HashSet::new();
    for candidate in &collection.modes {
        let base = plain(candidate)?;
        let mut slug = base.clone();
        let mut n = 2;
        while taken.contains(&slug) {
            slug = format!("{base}-{n}");
            n += 1;
        }
        if candidate.mode_id == mode.mode_id {
            return Ok(slug);
        }
        taken.insert(slug);
    }
    plain(mode)
}

/// `defaultModeCondition(collection, mode)`, checked as `validate.condition` would.
fn default_mode_condition(collection: &Collection, mode: &Mode) -> R<String> {
    let name = match rest(&collection.rest, "modeAttribute") {
        None | Some(JsValue::Undefined | JsValue::Null) => {
            let slug = token_slug(&text(&collection.name)?)?;
            format!(
                "data-{}",
                if slug.is_empty() {
                    "mode"
                } else {
                    slug.as_str()
                }
            )
        }
        Some(value) => match js_str(value)? {
            Some(name)
                if name.starts_with(|c: char| c.is_alphabetic() || c == '_')
                    && name.chars().all(plain_name_char) =>
            {
                name
            }
            _ => return Err(unported("checking a mode attribute with the CSS parser")),
        },
    };
    Ok(format!("[{name}=\"{}\"]", mode_slug(collection, mode)?))
}

fn quote_string(value: &str) -> String {
    format!(
        "\"{}\"",
        value
            .replace('\\', "\\\\")
            .replace('"', "\\\"")
            .replace('\n', "\\a ")
    )
}

fn color_css(color: &scene_graph::types::Color, profile: &str) -> R<String> {
    if ![color.r, color.g, color.b, color.a]
        .iter()
        .all(|c| c.is_finite())
    {
        return Err(unported("a color channel that is not finite"));
    }
    let value = serde_json::json!({ "r": color.r, "g": color.g, "b": color.b, "a": color.a });
    sg_color::color_to_document_css(value, Some(profile.to_owned()))
}

enum ModeCss {
    Css(String, bool),
    Issue(&'static str),
}

/// `modeValue(variable, value, modeId, names, variables, profile)`.
fn mode_value(
    token: &Token<'_>,
    value: Option<&VarValue>,
    mode_id: &JsString,
    names: &HashMap<JsString, String>,
    profile: &str,
) -> R<ModeCss> {
    let variable = token.variable;
    let mode_key = text(mode_id)?;
    if let Some(expression) = rest(&variable.rest, "expressions").and_then(|e| member(e, &mode_key))
        && !matches!(expression, JsValue::Undefined | JsValue::Null)
    {
        return match member(expression, "css").map(js_str).transpose()?.flatten() {
            Some(css) => Ok(ModeCss::Css(css, false)),
            None => Err(unported("a token expression without CSS text")),
        };
    }
    let Some(value) = value.filter(|v| !matches!(v, VarValue::Undefined)) else {
        return Ok(ModeCss::Issue("has no value in this mode"));
    };
    let boolean = ModeCss::Issue("is a boolean, which CSS has no value for");
    match value {
        VarValue::Formula { .. } if variable.type_ == VarType::Float => {
            Err(unported("a number formula as calc()"))
        }
        VarValue::Formula { .. } | VarValue::Compose { .. } | VarValue::Unsupported { .. } => {
            Ok(if variable.type_ == VarType::Boolean {
                boolean
            } else {
                ModeCss::Issue("uses an expression that CSS token export does not support")
            })
        }
        VarValue::Alias(id) => Ok(match names.get(id) {
            Some(target) => ModeCss::Css(format!("var(--{target})"), false),
            None => ModeCss::Issue("aliases a variable that does not exist"),
        }),
        VarValue::Color(color) if variable.type_ == VarType::Color => {
            Ok(ModeCss::Css(color_css(color, profile)?, false))
        }
        VarValue::Num(n) if variable.type_ == VarType::Float => Ok(ModeCss::Css(
            token_number_to_css(*n, &variable_unit(token)?),
            false,
        )),
        VarValue::Str(s) if variable.type_ == VarType::String => {
            let s = text(s)?;
            Ok(if variable_namespace(token)? == Some("font") {
                ModeCss::Css(s, false)
            } else {
                ModeCss::Css(quote_string(&s), true)
            })
        }
        _ if variable.type_ == VarType::Boolean => Ok(boolean),
        _ => Ok(ModeCss::Issue("has a value that does not match its type")),
    }
}

fn block(selector: &str, declarations: &[Declaration], indent: &str) -> String {
    let body: Vec<String> = declarations
        .iter()
        .map(|d| format!("{indent}  --{}: {};", d.name, d.value))
        .collect();
    format!("{indent}{selector} {{\n{}\n{indent}}}", body.join("\n"))
}

fn css_comment(text: &str) -> String {
    format!("/* {} */", text.replace("*/", "* /"))
}

struct Scope<'g> {
    collection: &'g Collection,
    mode: &'g Mode,
    condition: String,
    declarations: Vec<Declaration>,
}

fn mode_block(scope: &Scope<'_>) -> R<String> {
    let comment = css_comment(&format!(
        "{}: {}",
        text(&scope.collection.name)?,
        text(&scope.mode.name)?
    ));
    Ok(format!(
        "{comment}\n{}",
        block(&scope.condition, &scope.declarations, "")
    ))
}

fn custom_variant(name: &str, condition: &str) -> String {
    format!("@custom-variant {name} (&:where({condition}, {condition} *));")
}

/// `buildTokenStylesheet(graph, { format, include }, validator)`: the CSS and the issue messages.
fn build(g: &Graph, tailwind: bool, include: &HashSet<JsString>) -> R<(String, Vec<String>)> {
    let tables = g.vars();
    let profile = text(&g.document_color_space)?;
    let collections: Vec<&Collection> = tables.collections().values().collect();
    let mut all = Vec::new();
    for collection in &collections {
        if collection.deleted.value() == Some(&true) {
            continue;
        }
        for id in &collection.variable_ids {
            if let Some(variable) = tables.variables().get(id) {
                all.push(token(variable)?);
            }
        }
    }
    let names = variable_css_names(&all)?;
    let variables: Vec<&Token<'_>> = all
        .iter()
        .filter(|t| include.contains(&t.variable.id))
        .collect();
    let default_mode_of = |variable: &Variable| -> JsString {
        tables
            .collections()
            .get(&variable.collection_id)
            .map(|c| c.default_mode_id.clone())
            .unwrap_or_default()
    };
    let value_of = |variable: &'_ Variable, mode: &JsString| -> Option<VarValue> {
        variable
            .values_by_mode
            .0
            .iter()
            .find(|(m, _)| m == mode)
            .map(|(_, v)| v.clone())
    };
    let mut issues: Vec<String> = Vec::new();
    let declare = |issues: &mut Vec<String>,
                   token: &Token<'_>,
                   mode_id: &JsString,
                   value: Option<&VarValue>|
     -> R<Option<Declaration>> {
        let name = match names.get(&token.variable.id) {
            Some(name) => name.clone(),
            None => text(&token.variable.id)?,
        };
        match mode_value(token, value, mode_id, &names, &profile)? {
            ModeCss::Issue(issue) => {
                issues.push(format!("{} {issue}", token.name));
                Ok(None)
            }
            ModeCss::Css(css, quoted) => {
                if declaration_is_valid(&name, &css, quoted)? {
                    Ok(Some(Declaration { name, value: css }))
                } else {
                    issues.push(format!(
                        "{} is not a valid CSS declaration: --{name}: {css}",
                        token.name
                    ));
                    Ok(None)
                }
            }
        }
    };

    // `numberedNameIssues`.
    for token in &variables {
        let Some(name) = names.get(&token.variable.id) else {
            continue;
        };
        let base = derive_css_name(token)?;
        if token.explicit.is_some() || *name == base {
            continue;
        }
        issues.push(format!(
            "\"{}\" is written --{name}: --{base} is taken",
            token.name
        ));
    }

    let mut defaults: HashMap<JsString, Declaration> = HashMap::new();
    let mut theme = Vec::new();
    let mut root = Vec::new();
    for token in &variables {
        let mode_id = default_mode_of(token.variable);
        let value = value_of(token.variable, &mode_id);
        let Some(declaration) = declare(&mut issues, token, &mode_id, value.as_ref())? else {
            continue;
        };
        defaults.insert(token.variable.id.clone(), declaration.clone());
        if tailwind && variable_namespace(token)?.is_some() {
            theme.push(declaration);
        } else {
            root.push(declaration);
        }
    }

    let mut scopes: Vec<Scope<'_>> = Vec::new();
    for collection in &collections {
        for mode in &collection.modes {
            if mode.mode_id == collection.default_mode_id {
                continue;
            }
            if mode.condition.value().is_some() {
                return Err(unported("a mode with a condition of its own"));
            }
            let condition = default_mode_condition(collection, mode)?;
            // `modeDeclarations(collection, mode)`.
            let own = |variable: &Variable| variable.collection_id == collection.id;
            let value_in = |variable: &Variable| -> Option<VarValue> {
                if own(variable) {
                    value_of(variable, &mode.mode_id)
                        .filter(|v| !matches!(v, VarValue::Undefined))
                        .or_else(|| value_of(variable, &collection.default_mode_id))
                } else {
                    value_of(variable, &default_mode_of(variable))
                }
            };
            let mut in_mode: HashMap<JsString, Declaration> = HashMap::new();
            let mut scoped: HashMap<JsString, Declaration> = HashMap::new();
            for token in variables.iter().filter(|t| own(t.variable)) {
                let value = value_in(token.variable);
                let Some(declaration) = declare(&mut issues, token, &mode.mode_id, value.as_ref())?
                else {
                    continue;
                };
                in_mode.insert(token.variable.id.clone(), declaration.clone());
                if defaults.get(&token.variable.id).map(|d| &d.value) != Some(&declaration.value) {
                    scoped.insert(token.variable.id.clone(), declaration);
                }
            }
            let mut grew = true;
            while grew {
                grew = false;
                for token in &variables {
                    let id = &token.variable.id;
                    let references = value_in(token.variable)
                        .map(|v| v.references())
                        .unwrap_or_default();
                    if scoped.contains_key(id) || !references.iter().any(|r| scoped.contains_key(r))
                    {
                        continue;
                    }
                    let Some(declaration) = in_mode.get(id).or_else(|| defaults.get(id)) else {
                        continue;
                    };
                    scoped.insert(id.clone(), declaration.clone());
                    grew = true;
                }
            }
            let declarations: Vec<Declaration> = variables
                .iter()
                .filter_map(|t| scoped.get(&t.variable.id).cloned())
                .collect();
            if !declarations.is_empty() {
                scopes.push(Scope {
                    collection,
                    mode,
                    condition,
                    declarations,
                });
            }
        }
    }

    let mut sections = Vec::new();
    if !theme.is_empty() {
        sections.push(block("@theme", &theme, ""));
    }
    if !root.is_empty() {
        sections.push(block(":root", &root, ""));
    }
    for scope in &scopes {
        sections.push(mode_block(scope)?);
    }
    if tailwind && !scopes.is_empty() {
        let plain: Vec<String> = scopes
            .iter()
            .map(|s| mode_slug(s.collection, s.mode))
            .collect::<R<_>>()?;
        let mut variants = Vec::new();
        for (index, name) in plain.iter().enumerate() {
            let shared = plain.iter().filter(|other| *other == name).count() > 1;
            variants.push(if shared {
                format!(
                    "{}-{name}",
                    token_slug(&text(&scopes[index].collection.name)?)?
                )
            } else {
                name.clone()
            });
        }
        let lines: Vec<String> = scopes
            .iter()
            .zip(&variants)
            .map(|(scope, name)| custom_variant(name, &scope.condition))
            .collect();
        sections.push(lines.join("\n"));
    }
    let css = if sections.is_empty() {
        String::new()
    } else {
        format!("{}\n", sections.join("\n\n"))
    };
    Ok((css, issues))
}

const VARIABLE_TYPES: [&str; 4] = ["COLOR", "FLOAT", "STRING", "BOOLEAN"];

/// `tokensCommand.execute(graph, { format, collection, type })` for the stylesheet formats.
pub fn tokens_command(
    g: &Graph,
    format: Option<&str>,
    collection: Option<&str>,
    type_: Option<&str>,
) -> R<V> {
    let format = format.filter(|f| !f.is_empty());
    if format == Some("dtcg") {
        return Err(unported("the dtcg format (design token files)"));
    }
    if let Some(format) = format
        && format != "css"
        && format != "tailwind"
    {
        return Err(format!(
            "Error: Unknown token format: {format}. Use css, tailwind, or dtcg."
        ));
    }
    let wanted_type = match type_.filter(|t| !t.is_empty()) {
        None => None,
        Some(value) => {
            let upper = value.to_uppercase();
            match VARIABLE_TYPES.iter().find(|t| **t == upper) {
                Some(found) => Some(*found),
                None => {
                    return Err(format!(
                        "Error: Unknown variable type: {value}. Use {}.",
                        VARIABLE_TYPES.join(", ")
                    ));
                }
            }
        }
    };
    let tables = g.vars();
    let query = collection.map(str::to_lowercase);
    let mut collection_ids = HashSet::new();
    for c in tables.collections().values() {
        if c.deleted.value() == Some(&true) {
            continue;
        }
        if query
            .as_ref()
            .is_none_or(|q| text(&c.name).is_ok_and(|n| n.to_lowercase().contains(q.as_str())))
        {
            if query.is_some() {
                text(&c.name)?;
            }
            collection_ids.insert(c.id.clone());
        }
    }
    let mut ids = HashSet::new();
    for variable in tables.variables().values() {
        let collection_deleted = tables
            .collections()
            .get(&variable.collection_id)
            .is_some_and(|c| c.deleted.value() == Some(&true));
        if variable.deleted.value() == Some(&true) || collection_deleted {
            continue;
        }
        if !collection_ids.contains(&variable.collection_id) {
            continue;
        }
        if wanted_type.is_some_and(|t| variable.type_.as_str() != t) {
            continue;
        }
        ids.insert(variable.id.clone());
    }
    let (css, issues) = if ids.is_empty() {
        (String::new(), Vec::new())
    } else {
        build(g, format == Some("tailwind"), &ids)?
    };
    Ok(V::Obj(vec![
        ("css", V::Str(css.encode_utf16().collect())),
        ("tokenCount", V::Num(ids.len() as f64)),
        (
            "issues",
            V::Arr(
                issues
                    .into_iter()
                    .map(|i| V::Str(i.encode_utf16().collect()))
                    .collect(),
            ),
        ),
    ]))
}

/// `tokenStylesheet(graph, { format, include })`: the stylesheet for the tokens a projection
/// references, in plain CSS or the Tailwind `@theme` form.
pub fn token_stylesheet_for(g: &Graph, format: &str, include: &[JsString]) -> R<String> {
    let tailwind = match format {
        "css" => false,
        "tailwind" => true,
        other => {
            return Err(format!(
                "Error: Unknown token format: {other}. Use css, tailwind, or dtcg."
            ));
        }
    };
    let include: HashSet<JsString> = include.iter().cloned().collect();
    Ok(build(g, tailwind, &include)?.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slugs_and_numbers() -> R<()> {
        assert_eq!(token_slug("Text/2xl")?, "text-2xl");
        assert_eq!(token_slug("brandPrimary")?, "brand-primary");
        assert_eq!(token_number_to_css(24.0, "rem"), "1.5rem");
        assert_eq!(token_number_to_css(0.1 + 0.2, "px"), "0.3px");
        assert_eq!(token_number_to_css(-0.0, "px"), "0");
        assert_eq!(parse_css_name("var(--brand)")?, Some("brand".into()));
        assert_eq!(parse_css_name("bg-red-500")?, None);
        Ok(())
    }

    #[test]
    fn checks_plain_values() {
        assert_eq!(declaration_is_valid("color-x", "#F4F5F7", false), Ok(true));
        assert_eq!(declaration_is_valid("x", "\"a;b\"", true), Ok(true));
        assert!(declaration_is_valid("x", "a;b", false).is_err());
        assert!(declaration_is_valid("x", "(", false).is_err());
    }
}
