//! The `tokens` RPC command (`packages/core/src/rpc/variables-command.ts`) for the `css` and
//! `tailwind` formats: `exportTokenStylesheet` (`core/src/tools/codegen/tokens.ts`) over
//! `buildTokenStylesheet` (`dom-css/src/tokens/stylesheet.ts`) with the names of
//! `tokens/names.ts` and the units of `tokens/values.ts`, as the headless CLI runs it.
//!
//! The TS checks every declaration and mode condition by parsing it with `@acemir/cssom`
//! (`tokens/validate.ts`). Here a string that plainly parses as written (a name of letters,
//! digits, `_` and `-`; a value without `;`, braces, `!`, comments, backslashes outside a string
//! the exporter quoted, or unbalanced brackets and quotes) passes, as the parser passes it; any
//! other string is refused, as is the `dtcg` format there (written by `design_tokens`). Number
//! formulas do export: `formulaToCSS` (`dom-css/src/tokens/formula.ts`) is `formula_to_css`
//! below, and lone surrogates survive the stylesheet as UTF-16 units.

#![forbid(unsafe_code)]

use indexmap::IndexMap;
use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

pub use js_out::V;
use js_value::JsValue;
use regex::Regex;
use scene_graph::scene::Graph;
use scene_graph::scene::variables::formula::tree::{
    FormulaFold, FormulaNode, Literal as FormulaLiteral, fold_formula,
};
use scene_graph::scene::variables::{Collection, Mode, VarType, VarValue, Variable};
use scene_graph::types::JsString;
use unicode_normalization::UnicodeNormalization;

type R<T> = Result<T, String>;

fn text(s: &JsString) -> R<String> {
    Ok(String::from_utf16_lossy(&s.0))
}

fn rest<'a>(rest: &'a [(JsString, JsValue)], key: &str) -> Option<&'a JsValue> {
    rest.iter()
        .find(|(k, _)| k.0.iter().copied().eq(key.encode_utf16()))
        .map(|(_, v)| v)
}

fn js_str(value: &JsValue) -> R<Option<String>> {
    match value {
        JsValue::String(units) => Ok(Some(String::from_utf16_lossy(units))),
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

/// `SCOPE_NAMESPACES` followed by the `Object.prototype` members a non-string scope can name:
/// those read a method (printed as its source text) or, for `__proto__`, the prototype itself.
fn scope_namespace(scope: &str) -> Option<&'static str> {
    if let Some(value) = object_member(scope) {
        return Some(value);
    }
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

/// `String(Object.prototype[key])` for the members an object literal reads through: a method
/// prints as its source text and `__proto__` as the prototype.
fn object_member(key: &str) -> Option<&'static str> {
    Some(match key {
        "constructor" => "function Object() { [native code] }",
        "__proto__" => "[object Object]",
        "toString" => "function toString() { [native code] }",
        "toLocaleString" => "function toLocaleString() { [native code] }",
        "valueOf" => "function valueOf() { [native code] }",
        "hasOwnProperty" => "function hasOwnProperty() { [native code] }",
        "isPrototypeOf" => "function isPrototypeOf() { [native code] }",
        "propertyIsEnumerable" => "function propertyIsEnumerable() { [native code] }",
        "__defineGetter__" => "function __defineGetter__() { [native code] }",
        "__defineSetter__" => "function __defineSetter__() { [native code] }",
        "__lookupGetter__" => "function __lookupGetter__() { [native code] }",
        "__lookupSetter__" => "function __lookupSetter__() { [native code] }",
        _ => return None,
    })
}

/// `String(value)` for the values a scope, unit or code syntax can hold.
fn js_to_string(value: &JsValue) -> String {
    match value {
        JsValue::Undefined => "undefined".into(),
        JsValue::Null => "null".into(),
        JsValue::Bool(flag) => flag.to_string(),
        JsValue::Number(number) => js_json::number_to_string(*number),
        JsValue::String(units) => String::from_utf16_lossy(units),
        JsValue::Array(items) => items.iter().map(js_to_string).collect::<Vec<_>>().join(","),
        JsValue::Object(_) => "[object Object]".into(),
        _ => "[object Object]".into(),
    }
}

/// `NAMESPACE_WORDS[word]`. `constructor` reads `Object.prototype` there, so the namespace is the
/// function's source text.
fn namespace_word(word: &str) -> R<Option<&'static str>> {
    if let Some(namespace) = object_member(word) {
        return Ok(Some(namespace));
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
            // `SCOPE_NAMESPACES[scope]`: a property key, so a list is joined with commas and any
            // other value reads as its string form; an unknown key names no namespace.
            scopes.push(match item {
                JsValue::String(units) => String::from_utf16_lossy(units),
                _ => js_to_string(item),
            });
        }
    }
    let web = rest(&variable.rest, "codeSyntax").and_then(|syntax| member(syntax, "WEB"));
    let explicit = match web {
        None | Some(JsValue::Undefined | JsValue::Null) => None,
        Some(JsValue::String(units)) => parse_css_name(&String::from_utf16_lossy(units)),
        Some(_) => return Err("TypeError: value.charCodeAt is not a function".into()),
    };
    let unit = match rest(&variable.rest, "unit") {
        None | Some(JsValue::Undefined | JsValue::Null) => None,
        Some(value) => {
            let unit = js_to_string(value);
            if unit.is_empty() { None } else { Some(unit) }
        }
    };
    Ok(Token {
        variable,
        name: text(&variable.name)?,
        scopes,
        explicit,
        unit,
    })
}

/// `validate.name(name)`: a CSS identifier for a custom property, and a declaration with it.
pub fn validator_name(name: &str) -> bool {
    let Some(first) = name.chars().next() else {
        return false;
    };
    if !(first.is_ascii_alphanumeric() || first == '_') {
        return false;
    }
    if name
        .chars()
        .any(|c| c.is_whitespace() || matches!(c, ',' | '(' | ')' | '"' | '\'' | ':' | '/'))
    {
        return false;
    }
    validator_declaration(name, "0")
}

/// `parseCSSName(snippet)`: `var(--brand)`, `var(--brand, red)` and `--brand` all name `brand`.
fn parse_css_name(snippet: &str) -> Option<String> {
    let trimmed = trim_js(snippet);
    if let Some(inner) = trimmed.strip_prefix("var(") {
        let inner = inner.strip_suffix(')')?;
        let word = inner
            .split(|c: char| c.is_whitespace() || c == ',')
            .find(|word| !word.is_empty())?;
        return word
            .strip_prefix("--")
            .filter(|name| !name.is_empty())
            .map(str::to_owned);
    }
    if trimmed
        .chars()
        .any(|c| c.is_whitespace() || matches!(c, ',' | '(' | ')' | '"' | '\''))
    {
        return None;
    }
    trimmed
        .strip_prefix("--")
        .filter(|name| !name.is_empty())
        .map(str::to_owned)
}

/// `variableNamespace(variable)`.
fn variable_namespace(token: &Token<'_>) -> R<Option<&'static str>> {
    if token.variable.type_ == VarType::Color {
        return Ok(Some("color"));
    }
    namespace_of(&token.name, &token.scopes)
}

/// `variableNamespace` over the name and scopes, so a formula reference does not need a `Token`.
fn namespace_of(name: &str, scopes: &[String]) -> R<Option<&'static str>> {
    let mut from_scopes: Vec<Option<&'static str>> = Vec::new();
    for scope in scopes {
        let namespace = scope_namespace(scope);
        if !from_scopes.contains(&namespace) {
            from_scopes.push(namespace);
        }
    }
    if let [Some(only)] = from_scopes[..] {
        return Ok(Some(only));
    }
    let first = name.split('/').next().unwrap_or_default();
    namespace_word(&token_slug(first)?)
}

/// `variableUnit(variable)` for a reference target: read without the code-syntax checks a
/// `Token` also performs, as `formulaToCSS` only asks for the unit.
fn unit_of_variable(variable: &Variable) -> R<String> {
    if variable.type_ != VarType::Float {
        return Ok("none".into());
    }
    if let Some(unit) = rest(&variable.rest, "unit")
        .map(js_str)
        .transpose()?
        .flatten()
    {
        return Ok(unit);
    }
    let mut scopes = Vec::new();
    if let Some(JsValue::Array(items)) = rest(&variable.rest, "scopes") {
        for item in items {
            scopes.push(match item {
                JsValue::String(units) => String::from_utf16_lossy(units),
                _ => js_to_string(item),
            });
        }
    }
    if !scopes.is_empty()
        && scopes
            .iter()
            .all(|scope| UNITLESS_SCOPES.contains(&scope.as_str()))
    {
        return Ok("none".into());
    }
    let name = text(&variable.name)?;
    Ok(if namespace_of(&name, &scopes)? == Some("font-weight") {
        "none".into()
    } else {
        "px".into()
    })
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

/// `validate.declaration(name, value)`: the custom property parses as one declaration, and its
/// value reads back unchanged. Uses the ported `@acemir/cssom` parse, as the headless validator.
fn trim_js(text: &str) -> &str {
    text.trim_matches(|c: char| c.is_whitespace() || c == '\u{feff}')
}

pub fn validator_declaration(name: &str, value: &str) -> bool {
    use dom_css_import::cssom::{Rule, parse};
    let css = format!(":root{{--{name}:{value}}}");
    let rules = parse(&css);
    if rules.len() != 1 {
        return false;
    }
    let Rule::Style(rule) = &rules[0] else {
        return false;
    };
    if rule.style.declarations.len() != 1 {
        return false;
    }
    let declaration = &rule.style.declarations[0];
    let expected = format!("--{name}");
    declaration.name == expected
        && !declaration.important
        && trim_js(&declaration.value) == trim_js(value)
        && !rule.selector_text.is_empty()
}

/// `validate.condition(condition)`: a selector or an `@media`/`@supports`/`@container` prelude
/// that wraps exactly one rule.
pub fn validator_condition(condition: &str) -> bool {
    use dom_css_import::cssom::{Rule, parse};
    let trimmed = trim_js(condition);
    if trimmed.starts_with('@') {
        let query = ["@media", "@supports", "@container"].iter().any(|rule| {
            trimmed.starts_with(&format!("{rule} ")) || trimmed.starts_with(&format!("{rule}("))
        });
        if !query {
            return false;
        }
        let rules = parse(&format!("{trimmed}{{:root{{--t:0}}}}"));
        return rules.len() == 1 && matches!(&rules[0], Rule::Group(inner) if inner.len() == 1);
    }
    let rules = parse(&format!("{trimmed}{{--t:0}}"));
    if rules.len() != 1 {
        return false;
    }
    let Rule::Style(rule) = &rules[0] else {
        return false;
    };
    !rule.selector_text.is_empty() && rule.style.declarations.len() == 1
}

// --- the stylesheet (`tokens/stylesheet.ts`) -------------------------------------------------

/// UTF-16 text: the stylesheet keeps a lone surrogate a JSON escape writes back exactly.
type U = Vec<u16>;

fn u(text: &str) -> U {
    text.encode_utf16().collect()
}

fn merge(parts: &[&[u16]]) -> U {
    let mut out = Vec::new();
    for part in parts {
        out.extend_from_slice(part);
    }
    out
}

#[derive(Clone)]
struct Declaration {
    name: String,
    value: U,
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
        Some(value) => js_to_string(value),
    };
    Ok(format!("[{name}=\"{}\"]", mode_slug(collection, mode)?))
}

fn quote_units(value: &[u16]) -> U {
    let mut out = u("\"");
    for unit in value {
        match unit {
            0x5c => out.extend(u("\\\\")),
            0x22 => out.extend(u("\\\"")),
            0x0a => out.extend(u("\\a ")),
            _ => out.push(*unit),
        }
    }
    out.extend(u("\""));
    out
}

fn color_css(color: &scene_graph::types::Color, profile: &str) -> R<String> {
    let value = serde_json::json!({ "r": color.r, "g": color.g, "b": color.b, "a": color.a });
    sg_color::color_to_document_css(value, Some(profile.to_owned()))
}

// --- formulas (`tokens/formula.ts`) ---------------------------------------------------------

#[derive(Clone, Debug)]
enum Term {
    Literal(f64),
    Css {
        text: String,
        precedence: u8,
        dimension: bool,
    },
}

const ATOM: u8 = 3;

/// `formulaToCSS`: `Ok(Ok(css))` is the calc() text, `Ok(Err(issue))` a value CSS cannot carry,
/// and `Err` the one fatal error the fold can raise (a formula deeper than the limit).
fn formula_to_css(
    node: &FormulaNode,
    variable: &Variable,
    variables: &IndexMap<JsString, Variable>,
    names: &HashMap<JsString, String>,
) -> R<Result<String, &'static str>> {
    let unit = unit_of_variable(variable)?;
    let dimension = unit != "none";
    let mut context = FormulaContext {
        variables,
        names,
        unit,
    };
    let term = match fold_formula(node, &mut context, 0) {
        Ok(term) => term,
        Err(error) if error.starts_with("VariableFormulaError:") => return Err(error),
        Err(issue) => return Ok(Err(issue_static(&issue))),
    };
    if let Term::Literal(value) = term {
        return Ok(Ok(write(Term::Literal(value), dimension, &context)));
    }
    let Term::Css {
        text,
        dimension: result_dimension,
        ..
    } = term
    else {
        unreachable!()
    };
    if result_dimension != dimension {
        return Ok(Err(if dimension {
            "has a formula without a unit"
        } else {
            "has a formula with a unit"
        }));
    }
    Ok(Ok(format!("calc({text})")))
}

/// The unsupported messages are fixed strings in the TS; anything else is unexpected.
fn issue_static(message: &str) -> &'static str {
    const MESSAGES: [&str; 10] = [
        "mixes true/false into a number",
        "mixes text or a color into a number",
        "uses logic that CSS has no form for",
        "refers to a variable that does not exist",
        "uses a variable that is not a number",
        "adds a length to a plain number",
        "divides by a length",
        "multiplies two lengths",
        "has a formula without a unit",
        "has a formula with a unit",
    ];
    MESSAGES
        .iter()
        .find(|known| **known == message)
        .copied()
        .unwrap_or("uses an expression that CSS token export does not support")
}

struct FormulaContext<'a> {
    variables: &'a IndexMap<JsString, Variable>,
    names: &'a HashMap<JsString, String>,
    unit: String,
}

impl FormulaFold<Term> for FormulaContext<'_> {
    fn literal(&mut self, value: &FormulaLiteral) -> Result<Term, String> {
        match value {
            FormulaLiteral::Num(value) => Ok(Term::Literal(*value)),
            FormulaLiteral::Bool(_) => Err("mixes true/false into a number".to_owned()),
            FormulaLiteral::Str(_) | FormulaLiteral::Color(_) => {
                Err("mixes text or a color into a number".to_owned())
            }
        }
    }

    fn reference(&mut self, id: &JsString) -> Result<Term, String> {
        let Some(target) = self.variables.get(id) else {
            return Err("refers to a variable that does not exist".to_owned());
        };
        let Some(name) = self.names.get(id) else {
            return Err("refers to a variable that does not exist".to_owned());
        };
        if target.type_ != VarType::Float {
            return Err("uses a variable that is not a number".to_owned());
        }
        let dimension = unit_of_variable(target)? != "none";
        Ok(Term::Css {
            text: format!("var(--{name})"),
            precedence: ATOM,
            dimension,
        })
    }

    fn operation(&mut self, operator: &JsString, operands: Vec<Term>) -> Result<Term, String> {
        let operator = String::from_utf16(&operator.0).unwrap_or_default();
        if operator == "negate" && operands.len() == 1 {
            let Some(term) = operands.into_iter().next() else {
                return Err("uses logic that CSS has no form for".to_owned());
            };
            return Ok(negate(term, self));
        }
        if operands.len() != 2
            || !matches!(
                operator.as_str(),
                "add" | "subtract" | "multiply" | "divide"
            )
        {
            return Err("uses logic that CSS has no form for".to_owned());
        }
        let mut operands = operands.into_iter();
        let (Some(a), Some(b)) = (operands.next(), operands.next()) else {
            return Err("uses logic that CSS has no form for".to_owned());
        };
        if let (Term::Literal(a), Term::Literal(b)) = (&a, &b) {
            let value = match operator.as_str() {
                "add" => a + b,
                "subtract" => a - b,
                "multiply" => a * b,
                _ => a / b,
            };
            return Ok(Term::Literal(value));
        }
        binary(&operator, a, b, self)
    }
}

fn negate(term: Term, context: &FormulaContext<'_>) -> Term {
    if let Term::Literal(value) = term {
        return Term::Literal(-value);
    }
    let Term::Css {
        text, dimension, ..
    } = term
    else {
        unreachable!()
    };
    Term::Css {
        text: format!(
            "-1 * {}",
            grouped(
                &Term::Css {
                    text,
                    precedence: ATOM,
                    dimension,
                },
                false,
                2,
                context,
            )
        ),
        precedence: 2,
        dimension,
    }
}

fn binary(operator: &str, a: Term, b: Term, context: &FormulaContext<'_>) -> Result<Term, String> {
    let (symbol, precedence) = match operator {
        "add" => ("+", 1),
        "subtract" => ("-", 1),
        "multiply" => ("*", 2),
        _ => ("/", 2),
    };
    let right_below = if operator == "subtract" || operator == "divide" {
        precedence + 1
    } else {
        precedence
    };
    let a_dimension = matches!(
        &a,
        Term::Css {
            dimension: true,
            ..
        }
    );
    let b_dimension = matches!(
        &b,
        Term::Css {
            dimension: true,
            ..
        }
    );
    if precedence == 1
        && matches!((&a, &b), (Term::Css { .. }, Term::Css { .. }))
        && a_dimension != b_dimension
    {
        return Err("adds a length to a plain number".to_owned());
    }
    if operator == "divide" && b_dimension {
        return Err("divides by a length".to_owned());
    }
    if operator == "multiply" && a_dimension && b_dimension {
        return Err("multiplies two lengths".to_owned());
    }
    let dimension = a_dimension || b_dimension;
    // Addition gives a unit to a literal beside a length; a factor is always plain.
    let literal_dimension = precedence == 1;
    let left = grouped(&a, literal_dimension, precedence, context);
    let right = grouped(&b, literal_dimension, right_below, context);
    Ok(Term::Css {
        text: format!("{left} {symbol} {right}"),
        precedence,
        dimension,
    })
}

fn write(term: Term, dimension: bool, context: &FormulaContext<'_>) -> String {
    match term {
        Term::Css { text, .. } => text,
        Term::Literal(value) => {
            if dimension {
                token_number_to_css(value, &context.unit)
            } else {
                trim_number(value)
            }
        }
    }
}

fn grouped(term: &Term, dimension: bool, below: u8, context: &FormulaContext<'_>) -> String {
    match term {
        Term::Css {
            text, precedence, ..
        } if *precedence < below => format!("({text})"),
        _ => write(term.clone(), dimension, context),
    }
}

enum ModeCss {
    Css(U, bool),
    Issue(&'static str),
}

/// `modeValue(variable, value, modeId, names, variables, profile)`.
fn mode_value(
    token: &Token<'_>,
    value: Option<&VarValue>,
    mode_id: &JsString,
    names: &HashMap<JsString, String>,
    variables: &IndexMap<JsString, Variable>,
    profile: &str,
) -> R<ModeCss> {
    let variable = token.variable;
    let mode_key = text(mode_id)?;
    if let Some(expression) = rest(&variable.rest, "expressions").and_then(|e| member(e, &mode_key))
        && !matches!(expression, JsValue::Undefined | JsValue::Null)
    {
        return match member(expression, "css") {
            None | Some(JsValue::Undefined) => {
                Err("TypeError: Cannot read properties of undefined (reading 'issue')".into())
            }
            Some(JsValue::String(units)) => Ok(ModeCss::Css(units.clone(), false)),
            Some(_) => Ok(ModeCss::Issue("undefined")),
        };
    }
    let Some(value) = value.filter(|v| !matches!(v, VarValue::Undefined)) else {
        return Ok(ModeCss::Issue("has no value in this mode"));
    };
    let boolean = ModeCss::Issue("is a boolean, which CSS has no value for");
    match value {
        VarValue::Formula { node, .. } if variable.type_ == VarType::Float => {
            match formula_to_css(node, variable, variables, names)? {
                Ok(css) => Ok(ModeCss::Css(u(&css), false)),
                Err(issue) => Ok(ModeCss::Issue(issue)),
            }
        }
        VarValue::Formula { .. } | VarValue::Compose { .. } | VarValue::Unsupported { .. } => {
            Ok(if variable.type_ == VarType::Boolean {
                boolean
            } else {
                ModeCss::Issue("uses an expression that CSS token export does not support")
            })
        }
        VarValue::Alias(id) => Ok(match names.get(id) {
            Some(target) => ModeCss::Css(u(&format!("var(--{target})")), false),
            None => ModeCss::Issue("aliases a variable that does not exist"),
        }),
        VarValue::Color(color) if variable.type_ == VarType::Color => {
            Ok(ModeCss::Css(u(&color_css(color, profile)?), false))
        }
        VarValue::Num(n) if variable.type_ == VarType::Float => Ok(ModeCss::Css(
            u(&token_number_to_css(*n, &variable_unit(token)?)),
            false,
        )),
        VarValue::Str(s) if variable.type_ == VarType::String => {
            Ok(if variable_namespace(token)? == Some("font") {
                ModeCss::Css(s.0.clone(), false)
            } else {
                ModeCss::Css(quote_units(&s.0), true)
            })
        }
        _ if variable.type_ == VarType::Boolean => Ok(boolean),
        _ => Ok(ModeCss::Issue("has a value that does not match its type")),
    }
}

fn block(selector: &str, declarations: &[Declaration], indent: &str) -> U {
    let lead = u(indent);
    let body: Vec<U> = declarations
        .iter()
        .map(|d| merge(&[&lead, &u("  --"), &u(&d.name), &u(": "), &d.value, &u(";")]))
        .collect();
    let mut lines = Vec::new();
    for line in &body {
        lines.push(line.as_slice());
    }
    merge(&[
        &lead,
        &u(selector),
        &u(" {\n"),
        &lines.join(u("\n").as_slice()),
        &u("\n"),
        &lead,
        &u("}"),
    ])
}

fn css_comment(parts: &[&[u16]]) -> U {
    let body = merge(parts);
    let mut out = u("/* ");
    let mut at = 0;
    while at < body.len() {
        if body[at] == 0x2a && body.get(at + 1) == Some(&0x2f) {
            out.extend(u("* /"));
            at += 2;
            continue;
        }
        out.push(body[at]);
        at += 1;
    }
    out.extend(u(" */"));
    out
}

struct Scope<'g> {
    collection: &'g Collection,
    mode: &'g Mode,
    condition: String,
    declarations: Vec<Declaration>,
}

fn mode_block(scope: &Scope<'_>) -> R<U> {
    let comment = css_comment(&[&scope.collection.name.0, &u(": "), &scope.mode.name.0]);
    Ok(merge(&[
        &comment,
        &u("\n"),
        &block(&scope.condition, &scope.declarations, ""),
    ]))
}

fn custom_variant(name: &str, condition: &str) -> String {
    format!("@custom-variant {name} (&:where({condition}, {condition} *));")
}

/// `buildTokenStylesheet(graph, { format, include }, validator)`: the CSS and the issue messages.
fn build(g: &Graph, tailwind: bool, include: &HashSet<JsString>) -> R<(U, Vec<String>)> {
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
        match mode_value(token, value, mode_id, &names, tables.variables(), &profile)? {
            ModeCss::Issue(issue) => {
                issues.push(format!("{} {issue}", token.name));
                Ok(None)
            }
            ModeCss::Css(css, _quoted) => {
                if validator_declaration(&name, &String::from_utf16_lossy(&css)) {
                    Ok(Some(Declaration { name, value: css }))
                } else {
                    issues.push(format!(
                        "{} is not a valid CSS declaration: --{name}: {}",
                        token.name,
                        String::from_utf16_lossy(&css)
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
            let condition = match mode.condition.value() {
                Some(condition) => String::from_utf16_lossy(&condition.0),
                None => default_mode_condition(collection, mode)?,
            };
            if !validator_condition(&condition) {
                issues.push(format!(
                    "{}: {} has a condition that is not a selector or a @media, @supports or @container query: {condition}",
                    text(&collection.name)?,
                    text(&mode.name)?,
                ));
                continue;
            }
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

    let mut sections: Vec<U> = Vec::new();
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
        sections.push(u(&lines.join("\n")));
    }
    let mut css: U = Vec::new();
    if !sections.is_empty() {
        let parts: Vec<&[u16]> = sections.iter().map(Vec::as_slice).collect();
        css = merge(&[&parts.join(u("\n\n").as_slice()), &u("\n")]);
    }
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
        return Err("Error: dtcg is written as design token files".into());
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
        (Vec::new(), Vec::new())
    } else {
        build(g, format == Some("tailwind"), &ids)?
    };
    Ok(V::Obj(vec![
        ("css", V::Str(css)),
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
    Ok(String::from_utf16_lossy(&build(g, tailwind, &include)?.0))
}

/// `tokensCommand.execute` as the driver encodes it: the stylesheet formats are a `V`, the `dtcg`
/// format is the design-token export (`files`, `issues`) beside an empty stylesheet, as TS returns.
pub fn tokens_command_codec(
    g: &Graph,
    format: Option<&str>,
    collection: Option<&str>,
    type_: Option<&str>,
) -> R<String> {
    if format.filter(|f| !f.is_empty()) == Some("dtcg") {
        let export = design_tokens::export::export_design_tokens(g)?;
        let mut issues = Vec::new();
        for issue in export.issues {
            issues.push(design_tokens::port::design_token_issue_message(issue)?);
        }
        let tables = g.vars();
        let token_count = tables
            .variables()
            .values()
            .filter(|variable| {
                variable.deleted.value() != Some(&true)
                    && tables
                        .collections()
                        .get(&variable.collection_id)
                        .is_none_or(|c| c.deleted.value() != Some(&true))
            })
            .count();
        let mut files = Vec::new();
        for file in export.files {
            files.push(serde_json::json!({ "path": file.path, "content": file.content }));
        }
        let mut result = serde_json::Map::new();
        result.insert("css".into(), serde_json::Value::String(String::new()));
        result.insert("tokenCount".into(), serde_json::json!(token_count));
        result.insert("issues".into(), serde_json::Value::Array(issues));
        result.insert("files".into(), serde_json::Value::Array(files));
        return Ok(serde_json::Value::Object(result).to_string());
    }
    Ok(tokens_command(g, format, collection, type_)?.codec())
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
        assert_eq!(parse_css_name("var(--brand)"), Some("brand".into()));
        assert_eq!(parse_css_name("bg-red-500"), None);
        Ok(())
    }

    #[test]
    fn checks_declarations_and_conditions() {
        assert!(validator_declaration("color-x", "#F4F5F7"));
        assert!(validator_declaration("x", "\"a;b\""));
        assert!(validator_declaration("x", "url(data:image/png;base64,AA)"));
        assert!(!validator_declaration("x", "a;b"));
        assert!(!validator_declaration("x", "red !important"));
        assert!(!validator_declaration("x", "("));
        assert!(validator_condition("[data-x=\"dark\"]"));
        assert!(validator_condition("@media (min-width: 10px)"));
        assert!(!validator_condition("@page x"));
        assert!(validator_name("brand"));
        assert!(!validator_name("a b"));
    }
}
