//! The Rust port of `packages/dom-css/src/tokens/`, minus the four exports that parse with
//! css-tree (`parseFeatureCondition`, `modeConditionName`, `readCustomProperties`,
//! `modeConditionKey`), which stay in TypeScript.
//!
//! `value_nodes` is postcss-value-parser 4.2.0's `parse`, step for step on UTF-16 code units,
//! quirks included: after the first function closes, the parser's parent is the root holder,
//! which changes how whitespace before `/` is kept. Structured arguments are read as the
//! JavaScript values their `index.cjs` markers stand for.

#![forbid(unsafe_code)]

use std::collections::HashSet;
use std::sync::LazyLock;

use regex::Regex;
use serde_json::{Map, Value, json};
use unicode_normalization::UnicodeNormalization;

use crate::js;

// ---------------------------------------------------------------------------------------------
// JavaScript values

/// The JavaScript value a structured argument stands for.
enum V<'a> {
    Undef,
    Null,
    Bool(bool),
    Num(f64),
    BigInt(&'a str),
    Str(Vec<u16>),
    Arr(&'a [Value]),
    Obj(&'a Map<String, Value>),
    JsMap(&'a [Value]),
    Set(&'a [Value]),
    Bytes(&'a [Value]),
    Date,
    Buffer,
}

fn list(v: &Value) -> &[Value] {
    v.as_array().map_or(&[], Vec::as_slice)
}

fn view(v: Option<&Value>) -> V<'_> {
    let Some(v) = v else { return V::Undef };
    match v {
        Value::Null => V::Null,
        Value::Bool(b) => V::Bool(*b),
        Value::Number(n) => V::Num(n.as_f64().unwrap_or(f64::NAN)),
        Value::String(s) => V::Str(s.encode_utf16().collect()),
        Value::Array(items) => V::Arr(items),
        Value::Object(o) => {
            let Some((key, inner)) = o.iter().next().filter(|_| o.len() == 1) else {
                return V::Obj(o);
            };
            match key.as_str() {
                "$undefined" => V::Undef,
                // `index.cjs` revives these with `Number(text)`: "NaN", "Infinity", "-0", ...
                "$num" => V::Num(
                    inner
                        .as_str()
                        .and_then(|t| t.parse().ok())
                        .unwrap_or(f64::NAN),
                ),
                "$utf16" => V::Str(js::string_units(v).unwrap_or_default()),
                "$bigint" => V::BigInt(inner.as_str().unwrap_or_default()),
                "$map" => V::JsMap(list(inner)),
                "$set" => V::Set(list(inner)),
                "$bytes" => V::Bytes(list(inner)),
                "$date" => V::Date,
                "$buffer" => V::Buffer,
                "$object" => inner.as_object().map_or(V::Obj(o), V::Obj),
                _ => V::Obj(o),
            }
        }
    }
}

fn type_error(message: &str) -> String {
    format!("TypeError: {message}")
}

/// `v[key]` for the property names these functions read, none of which a prototype supplies.
fn get<'a>(v: Option<&'a Value>, key: &str) -> Result<Option<&'a Value>, String> {
    match view(v) {
        V::Undef => Err(type_error(&format!(
            "Cannot read properties of undefined (reading '{key}')"
        ))),
        V::Null => Err(type_error(&format!(
            "Cannot read properties of null (reading '{key}')"
        ))),
        V::Obj(o) => Ok(o.get(key)),
        _ => Ok(None),
    }
}

fn is_nullish(v: Option<&Value>) -> bool {
    matches!(view(v), V::Undef | V::Null)
}

/// `a === b` for values read from the arguments: objects are distinct references.
fn strict_equal(a: Option<&Value>, b: Option<&Value>) -> bool {
    match (view(a), view(b)) {
        (V::Undef, V::Undef) | (V::Null, V::Null) => true,
        (V::Bool(x), V::Bool(y)) => x == y,
        (V::Num(x), V::Num(y)) => x == y,
        (V::Str(x), V::Str(y)) => x == y,
        (V::BigInt(x), V::BigInt(y)) => x == y,
        _ => false,
    }
}

/// `${v}`: what a template literal writes for a value.
fn to_js_string(v: Option<&Value>) -> Result<String, String> {
    let join = |items: &[Value]| -> Result<String, String> {
        let parts = items
            .iter()
            .map(|x| match view(Some(x)) {
                V::Undef | V::Null => Ok(String::new()),
                _ => to_js_string(Some(x)),
            })
            .collect::<Result<Vec<_>, _>>()?;
        Ok(parts.join(","))
    };
    Ok(match view(v) {
        V::Undef => "undefined".into(),
        V::Null => "null".into(),
        V::Bool(b) => b.to_string(),
        V::Num(n) => js::number_to_string(n),
        V::BigInt(digits) => digits.into(),
        V::Str(units) => String::from_utf16_lossy(&units),
        V::Arr(items) | V::Bytes(items) => join(items)?,
        // A JSON object's own `toString` is never callable, and `valueOf` gives the object back.
        V::Obj(o) if o.contains_key("toString") => {
            return Err(type_error("Cannot convert object to primitive value"));
        }
        V::Obj(_) => "[object Object]".into(),
        V::JsMap(_) => "[object Map]".into(),
        V::Set(_) => "[object Set]".into(),
        V::Buffer => "[object ArrayBuffer]".into(),
        V::Date => "Invalid Date".into(),
    })
}

/// A string argument as code units, or the `TypeError` a string method call gives.
fn string_units(v: Option<&Value>, method: &str) -> Result<Vec<u16>, String> {
    match view(v) {
        V::Str(units) => Ok(units),
        V::Undef => Err(type_error(&format!(
            "Cannot read properties of undefined (reading '{method}')"
        ))),
        V::Null => Err(type_error(&format!(
            "Cannot read properties of null (reading '{method}')"
        ))),
        _ => Err(type_error(&format!("value.{method} is not a function"))),
    }
}

// ---------------------------------------------------------------------------------------------
// postcss-value-parser

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Root,
    Word,
    Str,
    Div,
    Space,
    Comment,
    Function,
    UnicodeRange,
}

struct Node {
    kind: Kind,
    value: Vec<u16>,
    start: i64,
    end: i64,
    unclosed: bool,
    nodes: Vec<usize>,
}

/// The parser's `parent`: none yet, the root holder (after a function closed), or a function.
#[derive(Clone, Copy)]
enum Parent {
    None,
    Root,
    Function(usize),
}

const SPACE_MAX: u16 = 32;

fn is_space(code: Option<u16>) -> bool {
    code.is_some_and(|c| c <= SPACE_MAX)
}

fn is(code: Option<u16>, c: u8) -> bool {
    code == Some(u16::from(c))
}

fn index_of(haystack: &[u16], needle: &[u16], from: i64) -> i64 {
    let from = usize::try_from(from.max(0)).unwrap_or(usize::MAX);
    if from > haystack.len() {
        return -1;
    }
    haystack[from..]
        .windows(needle.len())
        .position(|w| w == needle)
        .map_or(-1, |i| (from + i) as i64)
}

/// JS `slice(start, end)` on code units, for indexes already non-negative.
fn slice(units: &[u16], start: i64, end: i64) -> Vec<u16> {
    let len = units.len() as i64;
    let start = start.clamp(0, len) as usize;
    let end = end.clamp(0, len) as usize;
    if start >= end {
        Vec::new()
    } else {
        units[start..end].to_vec()
    }
}

struct Parser {
    value: Vec<u16>,
    arena: Vec<Node>,
}

impl Parser {
    fn at(&self, i: i64) -> Option<u16> {
        usize::try_from(i)
            .ok()
            .and_then(|i| self.value.get(i))
            .copied()
    }

    fn push(&mut self, into: usize, kind: Kind, value: Vec<u16>, start: i64, end: i64) -> usize {
        let id = self.arena.len();
        self.arena.push(Node {
            kind,
            value,
            start,
            end,
            unclosed: false,
            nodes: Vec::new(),
        });
        self.arena[into].nodes.push(id);
        id
    }

    fn is_calc(&self, parent: Parent) -> bool {
        matches!(parent, Parent::Function(f) if self.arena[f].value == units("calc"))
    }

    /// Where the closing `quote` of a string or `url(` starting before `next + 1` is, appending
    /// one when there is none, as the original does.
    fn closing(&mut self, mut next: i64, quote: u16) -> (i64, bool) {
        loop {
            next = index_of(&self.value, &[quote], next + 1);
            if next == -1 {
                self.value.push(quote);
                return (self.value.len() as i64 - 1, true);
            }
            let mut escape = false;
            let mut at = next;
            while is(self.at(at - 1), b'\\') {
                at -= 1;
                escape = !escape;
            }
            if !escape {
                return (next, false);
            }
        }
    }
}

fn units(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

static UNICODE_RANGE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i-u)^[a-f0-9?-]+$").unwrap_or_else(|_| unreachable!("valid pattern"))
});

/// postcss-value-parser's `parse(input)`: the arena and the root's index (0).
fn value_nodes(input: &[u16]) -> Vec<Node> {
    let mut p = Parser {
        value: input.to_vec(),
        arena: vec![Node {
            kind: Kind::Root,
            value: Vec::new(),
            start: 0,
            end: 0,
            unclosed: false,
            nodes: Vec::new(),
        }],
    };
    let max = input.len() as i64;
    let mut pos: i64 = 0;
    let mut stack: Vec<usize> = vec![0];
    let mut tokens = 0usize;
    let mut balanced = 0usize;
    let mut parent = Parent::None;
    let mut name: Vec<u16> = Vec::new();
    let mut before: i64 = 0;
    while pos < max {
        let code = p.at(pos);
        if is_space(code) {
            let mut next = pos;
            let mut code;
            loop {
                next += 1;
                code = p.at(next);
                if !is_space(code) {
                    break;
                }
            }
            let token = next - pos;
            let prev = p.arena[tokens].nodes.last().copied();
            let absorbs_slash = is(code, b'/')
                && !is(p.at(next + 1), b'*')
                && match parent {
                    Parent::None => true,
                    Parent::Root => false,
                    Parent::Function(_) => !p.is_calc(parent),
                };
            if is(code, b')') && balanced > 0 {
                // The original keeps this as the function's `after`, which no export reads.
            } else if let Some(prev) = prev.filter(|&i| p.arena[i].kind == Kind::Div) {
                p.arena[prev].end += token;
            } else if is(code, b',') || is(code, b':') || absorbs_slash {
                before = token;
            } else {
                let text = slice(&p.value, pos, next);
                p.push(tokens, Kind::Space, text, pos, next);
            }
            pos = next;
        } else if is(code, b'\'') || is(code, b'"') {
            let quote = code.unwrap_or_default();
            let (next, unclosed) = p.closing(pos, quote);
            let text = slice(&p.value, pos + 1, next);
            let end = if unclosed { next } else { next + 1 };
            let id = p.push(tokens, Kind::Str, text, pos, end);
            p.arena[id].unclosed = unclosed;
            pos = next + 1;
        } else if is(code, b'/') && is(p.at(pos + 1), b'*') {
            let found = index_of(&p.value, &units("*/"), pos);
            let (next, end, unclosed) = if found == -1 {
                let len = p.value.len() as i64;
                (len, len, true)
            } else {
                (found, found + 2, false)
            };
            let text = slice(&p.value, pos + 2, next);
            let id = p.push(tokens, Kind::Comment, text, pos, end);
            p.arena[id].unclosed = unclosed;
            pos = next + 2;
        } else if (is(code, b'/') || is(code, b'*')) && p.is_calc(parent) {
            let text = slice(&p.value, pos, pos + 1);
            p.push(tokens, Kind::Word, text, pos - before, pos + 1);
            pos += 1;
        } else if is(code, b'/') || is(code, b',') || is(code, b':') {
            let text = slice(&p.value, pos, pos + 1);
            p.push(tokens, Kind::Div, text, pos - before, pos + 1);
            before = 0;
            pos += 1;
        } else if is(code, b'(') {
            let mut next = pos;
            let mut code;
            loop {
                next += 1;
                code = p.at(next);
                if !is_space(code) {
                    break;
                }
            }
            let open = pos;
            let start = pos - name.len() as i64;
            let token = p.push(tokens, Kind::Function, name.clone(), start, 0);
            pos = next;
            if name == units("url") && !is(code, b'\'') && !is(code, b'"') {
                let (next, unclosed) = p.closing(next - 1, u16::from(b')'));
                let mut ws = next;
                loop {
                    ws -= 1;
                    if !is_space(p.at(ws)) {
                        break;
                    }
                }
                if open < ws {
                    if pos != ws + 1 {
                        let text = slice(&p.value, pos, ws + 1);
                        p.push(token, Kind::Word, text, pos, ws + 1);
                    }
                    if unclosed && ws + 1 != next {
                        let text = slice(&p.value, ws + 1, next);
                        p.push(token, Kind::Space, text, ws + 1, next);
                    }
                }
                pos = next + 1;
                p.arena[token].end = if unclosed { next } else { pos };
                p.arena[token].unclosed = unclosed;
            } else {
                balanced += 1;
                p.arena[token].end = pos + 1;
                stack.push(token);
                tokens = token;
                parent = Parent::Function(token);
            }
            name.clear();
        } else if is(code, b')') && balanced > 0 {
            pos += 1;
            balanced -= 1;
            if let Some(top) = stack.pop() {
                p.arena[top].end = pos;
            }
            tokens = stack.last().copied().unwrap_or(0);
            parent = if balanced == 0 {
                Parent::Root
            } else {
                Parent::Function(tokens)
            };
        } else {
            let mut next = pos;
            let mut code = code;
            loop {
                if is(code, b'\\') {
                    next += 1;
                }
                next += 1;
                code = p.at(next);
                let stops = is_space(code)
                    || b"'\",:/(".iter().any(|&c| is(code, c))
                    || (is(code, b'*') && p.is_calc(parent))
                    || (is(code, b')') && balanced > 0);
                if next >= max || stops {
                    break;
                }
            }
            let token = slice(&p.value, pos, next);
            if is(code, b'(') {
                name = token;
            } else {
                let first = token.first().copied();
                let rest = String::from_utf16_lossy(&slice(&token, 2, token.len() as i64));
                let kind = if (is(first, b'u') || is(first, b'U'))
                    && is(token.get(1).copied(), b'+')
                    && !rest.contains('\u{FFFD}')
                    && UNICODE_RANGE.is_match(&rest)
                {
                    Kind::UnicodeRange
                } else {
                    Kind::Word
                };
                p.push(tokens, kind, token, pos, next);
            }
            pos = next;
        }
    }
    let len = p.value.len() as i64;
    for &open in stack.iter().skip(1) {
        p.arena[open].unclosed = true;
        p.arena[open].end = len;
    }
    p.arena
}

fn is_digit(code: Option<u16>) -> bool {
    code.is_some_and(|c| (u16::from(b'0')..=u16::from(b'9')).contains(&c))
}

/// postcss-value-parser's `unit(word)` is truthy: the word starts like a CSS number.
fn like_number(word: &[u16]) -> bool {
    let at = |i: usize| word.get(i).copied();
    match at(0) {
        c if is(c, b'+') || is(c, b'-') => is_digit(at(1)) || (is(at(1), b'.') && is_digit(at(2))),
        c if is(c, b'.') => is_digit(at(1)),
        c => is_digit(c),
    }
}

fn starts_with(units: &[u16], prefix: &str) -> bool {
    units.starts_with(&self::units(prefix))
}

// ---------------------------------------------------------------------------------------------
// Exports

/// Port of `featureConditionCSS` (`packages/dom-css/src/tokens/conditions.ts:63`).
pub fn feature_condition_css(arg0: Value) -> Result<String, String> {
    let arg = Some(&arg0);
    if let kind @ (V::Undef | V::Null) = view(arg) {
        let what = if matches!(kind, V::Null) {
            "null"
        } else {
            "undefined"
        };
        return Err(type_error(&format!(
            "Cannot destructure property 'rule' of 'object {what}' as it is {what}."
        )));
    }
    let (rule, feature, value) = (get(arg, "rule")?, get(arg, "feature")?, get(arg, "value")?);
    let kind = get(value, "type")?;
    let written = if strict_equal(kind, Some(&json!("keyword"))) {
        to_js_string(get(value, "name")?)?
    } else {
        let number = to_js_string(get(value, "value")?)?;
        number + &to_js_string(get(value, "unit")?)?
    };
    Ok(format!(
        "@{} ({}: {written})",
        to_js_string(rule)?,
        to_js_string(feature)?
    ))
}

/// Port of `cssValueTokens` (`packages/dom-css/src/tokens/expression.ts:51`).
pub fn css_value_tokens(source: String) -> Result<Vec<Value>, String> {
    let source = units(&source);
    let arena = value_nodes(&source);
    let mut tokens = Vec::new();
    let mut push = |kind: &str, from: i64, to: i64| {
        let text = js::utf16_string(&slice(&source, from, to));
        tokens.push(json!({ "kind": kind, "text": text, "from": from, "to": to }));
    };
    let mut todo: Vec<(usize, usize)> = vec![(0, 0)];
    // An explicit stack of (function, next child) so deep nesting cannot overflow.
    while let Some((parent, child)) = todo.pop() {
        let Some(&id) = arena[parent].nodes.get(child) else {
            if parent != 0 && !arena[parent].unclosed {
                let end = arena[parent].end;
                push("paren", end - 1, end);
            }
            continue;
        };
        todo.push((parent, child + 1));
        let node = &arena[id];
        match node.kind {
            Kind::Function => {
                let reference = node.value == units("var")
                    && !node.unclosed
                    && node.nodes.len() == 1
                    && node.nodes.first().is_some_and(|&a| {
                        arena[a].kind == Kind::Word && starts_with(&arena[a].value, "--")
                    });
                if reference {
                    push("reference", node.start, node.end);
                    continue;
                }
                let open = node.start + node.value.len() as i64;
                if !node.value.is_empty() {
                    push("function", node.start, open);
                }
                push("paren", open, open + 1);
                todo.push((id, 0));
            }
            Kind::Word => {
                let kind = if starts_with(&node.value, "--") {
                    "property"
                } else if ["+", "-", "*", "/"]
                    .iter()
                    .any(|op| node.value == units(op))
                {
                    "operator"
                } else if like_number(&node.value) {
                    "number"
                } else {
                    "keyword"
                };
                push(kind, node.start, node.end);
            }
            Kind::Div => {
                let kind = if node.value == units("/") {
                    "operator"
                } else {
                    "separator"
                };
                push(kind, node.start, node.end);
            }
            Kind::Str => push("string", node.start, node.end),
            _ => {}
        }
    }
    Ok(tokens)
}

/// Port of `cssTokenProperty` (`packages/dom-css/src/tokens/expression.ts:81`).
pub fn css_token_property(token: Value) -> Result<Value, String> {
    let token = Some(&token);
    let kind = get(token, "kind")?;
    if !strict_equal(kind, Some(&json!("reference")))
        && !strict_equal(kind, Some(&json!("property")))
    {
        return Ok(js::undefined());
    }
    let text = get(token, "text")?;
    let text = if is_nullish(text) {
        Vec::new()
    } else {
        string_units(text, "charCodeAt")?
    };
    Ok(match css_name(&text) {
        Some(name) => js::utf16_string(&[units("--"), name].concat()),
        None => js::undefined(),
    })
}

static CASE_JOIN: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(\p{Ll})(\p{Lu})").unwrap_or_else(|_| unreachable!("valid pattern"))
});
static WORD_BREAK: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"[^\p{L}\p{N}]+").unwrap_or_else(|_| unreachable!("valid pattern"))
});

/// Port of `tokenSlug` (`packages/dom-css/src/tokens/names.ts:55`).
pub fn token_slug(text: String) -> Result<String, String> {
    let normalized: String = text.nfkc().collect();
    let joined = CASE_JOIN
        .replace_all(&normalized, "${1} ${2}")
        .to_lowercase();
    let words: Vec<&str> = WORD_BREAK
        .split(&joined)
        .filter(|w| !w.is_empty())
        .collect();
    Ok(words.join("-"))
}

/// `parseCSSName` on code units.
fn css_name(snippet: &[u16]) -> Option<Vec<u16>> {
    let arena = value_nodes(snippet);
    let nodes: Vec<usize> = arena[0]
        .nodes
        .iter()
        .copied()
        .filter(|&i| arena[i].kind != Kind::Space)
        .collect();
    let [node] = nodes[..] else { return None };
    let word = if arena[node].kind == Kind::Function && arena[node].value == units("var") {
        arena[node]
            .nodes
            .iter()
            .copied()
            .find(|&i| arena[i].kind != Kind::Space)?
    } else {
        node
    };
    let word = &arena[word];
    (word.kind == Kind::Word && starts_with(&word.value, "--") && word.value.len() > 2)
        .then(|| word.value[2..].to_vec())
}

/// Port of `parseCSSName` (`packages/dom-css/src/tokens/names.ts:78`).
pub fn parse_css_name(snippet: Option<String>) -> Result<Value, String> {
    let snippet = units(snippet.as_deref().unwrap_or_default());
    Ok(css_name(&snippet).map_or_else(js::undefined, |name| js::utf16_string(&name)))
}

/// Port of `cssNameCodeSyntax` (`packages/dom-css/src/tokens/names.ts:145`).
pub fn css_name_code_syntax(name: String) -> Result<String, String> {
    Ok(format!("var(--{name})"))
}

/// twirlwind's `themeNamespaces`, longest first; the sort is stable, so ties keep their order.
const NAMESPACES_BY_LENGTH: [&str; 20] = [
    "inset-shadow",
    "font-weight",
    "drop-shadow",
    "perspective",
    "breakpoint",
    "container",
    "tab-size",
    "tracking",
    "leading",
    "spacing",
    "animate",
    "radius",
    "shadow",
    "color",
    "aspect",
    "font",
    "text",
    "blur",
    "zoom",
    "ease",
];

/// Port of `cssNameVariableName` (`packages/dom-css/src/tokens/names.ts:158`).
pub fn css_name_variable_name(name: String) -> Result<String, String> {
    let found = NAMESPACES_BY_LENGTH
        .iter()
        .find(|ns| name.starts_with(&format!("{ns}-")));
    Ok(match found {
        Some(ns) => format!("{ns}/{}", &name[ns.len() + 1..]),
        None => name,
    })
}

/// `tokenSlug(v)` for a value that may not be a string.
fn slug_of(v: Option<&Value>) -> Result<String, String> {
    token_slug(String::from_utf16_lossy(&string_units(v, "normalize")?))
}

/// Port of `defaultModeAttributeName` (`packages/dom-css/src/tokens/stylesheet.ts:80`).
pub fn default_mode_attribute_name(collection: Value) -> Result<String, String> {
    attribute_name(Some(&collection))
}

fn attribute_name(collection: Option<&Value>) -> Result<String, String> {
    let slug = slug_of(get(collection, "name")?)?;
    Ok(format!(
        "data-{}",
        if slug.is_empty() { "mode" } else { &slug }
    ))
}

/// `plainSlug` of a mode: its name slugged, else its id.
fn plain_slug(mode: Option<&Value>) -> Result<String, String> {
    if let kind @ (V::Undef | V::Null) = view(mode) {
        let what = if matches!(kind, V::Null) {
            "null"
        } else {
            "undefined"
        };
        return Err(type_error(&format!(
            "Cannot destructure property 'name' of 'object {what}' as it is {what}."
        )));
    }
    let slug = slug_of(get(mode, "name")?)?;
    if !slug.is_empty() {
        return Ok(slug);
    }
    let id = slug_of(get(mode, "modeId")?)?;
    Ok(format!(
        "mode-{}",
        if id.is_empty() { "unnamed" } else { &id }
    ))
}

/// What `for (const x of v)` visits, or the `TypeError` for a value that is not iterable.
fn iterate(v: Option<&Value>) -> Result<Vec<Value>, String> {
    Ok(match view(v) {
        V::Arr(items) | V::Bytes(items) | V::Set(items) => items.to_vec(),
        V::JsMap(pairs) => pairs.to_vec(),
        V::Str(units) => char::decode_utf16(units.iter().copied())
            .map(|c| {
                c.map_or_else(
                    |e| js::utf16_string(&[e.unpaired_surrogate()]),
                    |c| json!(c.to_string()),
                )
            })
            .collect(),
        _ => return Err(type_error("collection.modes is not iterable")),
    })
}

fn mode_slug(collection: Option<&Value>, mode: Option<&Value>) -> Result<String, String> {
    let mut taken = HashSet::new();
    for candidate in iterate(get(collection, "modes")?)? {
        let base = plain_slug(Some(&candidate))?;
        let mut slug = base.clone();
        let mut n = 2;
        while taken.contains(&slug) {
            slug = format!("{base}-{n}");
            n += 1;
        }
        if strict_equal(get(Some(&candidate), "modeId")?, get(mode, "modeId")?) {
            return Ok(slug);
        }
        taken.insert(slug);
    }
    plain_slug(mode)
}

/// Port of `modeAttribute` (`packages/dom-css/src/tokens/stylesheet.ts:85`).
pub fn mode_attribute(collection: Value, mode: Value) -> Result<Value, String> {
    let (name, value) = attribute(Some(&collection), Some(&mode))?;
    Ok(json!({ "name": name, "value": value }))
}

fn attribute(collection: Option<&Value>, mode: Option<&Value>) -> Result<(Value, String), String> {
    let own = get(collection, "modeAttribute")?;
    let name = match own {
        Some(own) if !is_nullish(Some(own)) => own.clone(),
        _ => Value::String(attribute_name(collection)?),
    };
    Ok((name, mode_slug(collection, mode)?))
}

/// Port of `defaultModeCondition` (`packages/dom-css/src/tokens/stylesheet.ts:96`).
pub fn default_mode_condition(collection: Value, mode: Value) -> Result<String, String> {
    let (name, value) = attribute(Some(&collection), Some(&mode))?;
    Ok(format!("[{}=\"{value}\"]", to_js_string(Some(&name))?))
}

/// Port of `parseWithBrowser` (`packages/dom-css/src/tokens/validate.ts:83`).
pub fn parse_with_browser(css_text: String) -> Result<Value, String> {
    // Node has no constructable stylesheets: the original fails before reading its argument.
    let _ = css_text;
    Err("ReferenceError: CSSStyleSheet is not defined".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(source: &str) -> Vec<String> {
        css_value_tokens(source.into())
            .unwrap_or_default()
            .iter()
            .map(|t| format!("{}:{}", t["kind"].as_str().unwrap_or("?"), t["text"]))
            .collect()
    }

    #[test]
    fn tokens_of_a_value() {
        assert_eq!(
            kinds("clamp(1rem, var(--a))"),
            [
                "function:\"clamp\"",
                "paren:\"(\"",
                "number:\"1rem\"",
                "separator:\", \"",
                "reference:\"var(--a)\"",
                "paren:\")\""
            ]
        );
        assert_eq!(
            kinds("var(--x"),
            ["function:\"var\"", "paren:\"(\"", "property:\"--x\""]
        );
    }

    #[test]
    fn names_and_slugs() {
        assert_eq!(
            parse_css_name(Some("var(--brand, red)".into())),
            Ok(json!("brand"))
        );
        assert_eq!(parse_css_name(Some("--".into())), Ok(js::undefined()));
        assert_eq!(
            token_slug("Text/2xl brandPrimary".into()),
            Ok("text-2xl-brand-primary".into())
        );
        assert_eq!(
            css_name_variable_name("font-weight-bold".into()),
            Ok("font-weight/bold".into())
        );
    }

    #[test]
    fn mode_attributes() {
        let collection = json!({ "name": "Theme", "modes": [{ "name": "Dark", "modeId": "1" }, { "name": "dark!", "modeId": "2" }] });
        assert_eq!(
            default_mode_condition(collection, json!({ "modeId": "2" })),
            Ok("[data-theme=\"dark-2\"]".into())
        );
        assert!(feature_condition_css(Value::Null).is_err());
    }
}
