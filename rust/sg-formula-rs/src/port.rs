//! The Rust port of `packages/scene-graph/src/variables/formula/`: the tokenizer and the value
//! type check. Positions are UTF-16 code units, read as V8 reads a sticky `lastIndex`.

#![forbid(unsafe_code)]

use std::sync::LazyLock;

use js_value::{JsValue, ops};
use scene_graph::scene::variables::formula::signatures::Operator;

use crate::js;

const FORMULA_ERROR: &str = "Formulas use numbers, text, true or false, and colors";
const KEYWORDS: [&str; 3] = ["and", "or", "not"];
const CALLS: [&str; 3] = ["text", "truthy", "if"];

static LETTER: LazyLock<regex::Regex> = LazyLock::new(|| {
    regex::Regex::new(r"^[\p{L}_$]$").unwrap_or_else(|e| unreachable!("valid pattern: {e}"))
});
static NUMERIC: LazyLock<regex::Regex> = LazyLock::new(|| {
    regex::Regex::new(r"^\p{N}$").unwrap_or_else(|e| unreachable!("valid pattern: {e}"))
});

/// Port of `isFormulaOperation` (`packages/scene-graph/src/variables/formula/tree.ts:15`):
/// `typeof node === 'object' && 'operator' in node`. `null` reaches the `in` operator and throws,
/// as the TypeScript does.
pub fn is_formula_operation(node: serde_json::Value) -> Result<bool, String> {
    let node = arg(&node)?;
    match &node {
        JsValue::Object(object) => Ok(object.get("operator").is_some()),
        JsValue::Null => {
            Err("TypeError: Cannot use 'in' operator to search for 'operator' in null".into())
        }
        _ => Ok(false),
    }
}

/// `Object.prototype` names, which a plain-object `SIGNATURES[operator]` lookup finds first.
const PROTOTYPE_KEYS: [&str; 12] = [
    "constructor",
    "__proto__",
    "toString",
    "valueOf",
    "hasOwnProperty",
    "isPrototypeOf",
    "propertyIsEnumerable",
    "toLocaleString",
    "__defineGetter__",
    "__defineSetter__",
    "__lookupGetter__",
    "__lookupSetter__",
];

/// Port of `formulaOverloads` (`packages/scene-graph/src/variables/formula/signatures.ts:249`):
/// `SIGNATURES[operator].overloads`, where a prototype member reads as `undefined` and an unknown
/// operator throws on the missing signature.
pub fn formula_overloads(operator: String) -> Result<serde_json::Value, String> {
    let name: Vec<u16> = operator.encode_utf16().collect();
    let Some(formula) = Operator::parse(&scene_graph::types::JsString(name)) else {
        if PROTOTYPE_KEYS.contains(&operator.as_str()) {
            return Ok(js::undefined());
        }
        return Err("TypeError: Cannot read properties of undefined (reading 'overloads')".into());
    };
    let overloads: Vec<serde_json::Value> = formula
        .overloads()
        .into_iter()
        .map(|(operands, result)| {
            serde_json::json!({
                "operands": operands.into_iter().map(|t| t.as_str()).collect::<Vec<_>>(),
                "result": result.as_str(),
            })
        })
        .collect();
    Ok(serde_json::Value::Array(overloads))
}

/// Port of `isFormulaReference` (`variables/formula/tree.ts:38`), with the same `null` throw.
pub fn is_formula_reference(node: serde_json::Value) -> Result<bool, String> {
    let node = arg(&node)?;
    match &node {
        JsValue::Object(object) => Ok(object.get("aliasId").is_some()),
        JsValue::Null => {
            Err("TypeError: Cannot use 'in' operator to search for 'aliasId' in null".into())
        }
        _ => Ok(false),
    }
}

fn arg(value: &serde_json::Value) -> Result<JsValue, String> {
    js_value::from_marker_json(&value.to_string())
}

fn out(value: &JsValue) -> Result<serde_json::Value, String> {
    serde_json::from_str(&js_value::to_marker_json(value)).map_err(|e| e.to_string())
}

/// Port of `formulaValueType` (`packages/scene-graph/src/variables/formula/check.ts:68`).
pub fn formula_value_type(value: serde_json::Value) -> Result<String, String> {
    let value = arg(&value)?;
    let finite = |o: &js_value::JsObject, k: &str| matches!(o.get(k), Some(JsValue::Number(n)) if n.is_finite());
    Ok(match &value {
        JsValue::Number(_) => "FLOAT",
        JsValue::Bool(_) => "BOOLEAN",
        JsValue::String(_) => "STRING",
        JsValue::Object(o) if ["r", "g", "b", "a"].iter().all(|k| finite(o, k)) => "COLOR",
        _ => return Err(FORMULA_ERROR.to_string()),
    }
    .to_string())
}

/// The code point at `at` as a `/u` regex reads it: a surrogate pair is one character.
fn code_point(s: &[u16], at: usize) -> Option<(u32, usize)> {
    let unit = u32::from(*s.get(at)?);
    if (0xd800..0xdc00).contains(&unit)
        && let Some(&low) = s.get(at + 1)
        && (0xdc00..0xe000).contains(&low)
    {
        return Some((
            0x10000 + ((unit - 0xd800) << 10) + (u32::from(low) - 0xdc00),
            2,
        ));
    }
    Some((unit, 1))
}

fn class(re: &regex::Regex, cp: u32) -> bool {
    char::from_u32(cp).is_some_and(|c| re.is_match(c.encode_utf8(&mut [0; 4])))
}

fn is_letter(cp: u32) -> bool {
    class(&LETTER, cp)
}

fn is_word(cp: u32) -> bool {
    is_letter(cp) || class(&NUMERIC, cp)
}

/// `/u` sticky matching starts at a pair's lead surrogate when `lastIndex` points inside it.
fn unicode_start(s: &[u16], at: usize) -> usize {
    let trail = s.get(at).is_some_and(|u| (0xdc00..0xe000).contains(u));
    let lead = at > 0 && s.get(at - 1).is_some_and(|u| (0xd800..0xdc00).contains(u));
    if trail && lead { at - 1 } else { at }
}

fn is_hex(s: &[u16], from: usize, count: usize) -> bool {
    s.get(from..from + count).is_some_and(|run| {
        run.iter()
            .all(|&u| u < 128 && (u as u8).is_ascii_hexdigit())
    })
}

fn color_len(s: &[u16], at: usize) -> Option<usize> {
    let p = unicode_start(s, at);
    if s.get(p) != Some(&u16::from(b'#')) {
        return None;
    }
    [8, 6].into_iter().find_map(|n| {
        let ahead = code_point(s, p + 1 + n).is_some_and(|(cp, _)| is_word(cp));
        (is_hex(s, p + 1, n) && !ahead).then_some(n + 1)
    })
}

fn digits(s: &[u16], from: usize) -> usize {
    s[from.min(s.len())..]
        .iter()
        .take_while(|&&u| (u16::from(b'0')..=u16::from(b'9')).contains(&u))
        .count()
}

fn number_len(s: &[u16], at: usize) -> Option<usize> {
    let dot = u16::from(b'.');
    let lead = digits(s, at);
    let mut end = if lead > 0 {
        let after = at + lead;
        if s.get(after) == Some(&dot) {
            after + 1 + digits(s, after + 1)
        } else {
            after
        }
    } else if s.get(at) == Some(&dot) && digits(s, at + 1) > 0 {
        at + 1 + digits(s, at + 1)
    } else {
        return None;
    };
    if matches!(s.get(end), Some(&u) if u == u16::from(b'e') || u == u16::from(b'E')) {
        let sign = usize::from(
            matches!(s.get(end + 1), Some(&u) if u == u16::from(b'+') || u == u16::from(b'-')),
        );
        let exp = digits(s, end + 1 + sign);
        if exp > 0 {
            end += 1 + sign + exp;
        }
    }
    Some(end - at)
}

fn word_len(s: &[u16], at: usize) -> Option<usize> {
    let p = unicode_start(s, at);
    let (_, mut len) = code_point(s, p).filter(|&(cp, _)| is_letter(cp))?;
    while let Some((_, n)) = code_point(s, p + len).filter(|&(cp, _)| is_word(cp)) {
        len += n;
    }
    Some(len)
}

fn operator_len(s: &[u16], at: usize) -> Option<usize> {
    let two = s.get(at..at + 2).and_then(|p| String::from_utf16(p).ok());
    if two.is_some_and(|t| ["<=", ">=", "==", "!=", "&&", "||"].contains(&t.as_str())) {
        return Some(2);
    }
    s.get(at)
        .is_some_and(|&u| u < 128 && b"-+*/<>!".contains(&(u as u8)))
        .then_some(1)
}

fn word_kind(word: &[u16]) -> &'static str {
    let lower = String::from_utf16_lossy(word).to_lowercase();
    if KEYWORDS.contains(&lower.as_str()) {
        "keyword"
    } else if CALLS.contains(&lower.to_lowercase().as_str()) {
        "function"
    } else if lower == "true" || lower == "false" {
        "bool"
    } else {
        "name"
    }
}

/// `ToLength(at)`, as a regex reads `lastIndex`; `None` past the end, where matching fails.
fn last_index(at: f64, len: usize) -> Option<usize> {
    let index = if at.is_nan() {
        0.0
    } else {
        at.trunc().max(0.0)
    };
    (index <= len as f64).then_some(index as usize)
}

/// `String.prototype.slice` bounds.
fn slice_bound(x: f64, len: usize) -> usize {
    let x = if x.is_nan() { 0.0 } else { x.trunc() };
    let len = len as f64;
    (if x < 0.0 {
        (len + x).max(0.0)
    } else {
        x.min(len)
    }) as usize
}

struct Token {
    kind: &'static str,
    text: Vec<u16>,
    from: f64,
    to: f64,
}

impl Token {
    fn json(&self) -> serde_json::Value {
        serde_json::json!({
            "kind": self.kind,
            "text": js::utf16_string(&self.text),
            "from": js::number(self.from),
            "to": js::number(self.to),
        })
    }
}

/// A string runs to its unescaped closing quote, or, while it is still being typed, to the end.
fn string_end(s: &[u16], at: usize) -> usize {
    let mut index = at + 1;
    while index < s.len() {
        if s[index] == u16::from(b'\\') {
            index += 1;
        } else if s[index] == u16::from(b'"') {
            return index + 1;
        }
        index += 1;
    }
    s.len()
}

/// A reference runs to its `}`, or, while it is still being typed, to the next `{` or the end.
fn reference_end(s: &[u16], at: usize) -> usize {
    s.iter()
        .enumerate()
        .skip(at + 1)
        .find_map(|(i, &u)| match u {
            0x7d => Some(i + 1),
            0x7b => Some(i),
            _ => None,
        })
        .unwrap_or(s.len())
}

fn read_token(s: &[u16], at: f64) -> Token {
    let token = |kind, length: usize| {
        let (start, end) = (
            slice_bound(at, s.len()),
            slice_bound(at + length as f64, s.len()),
        );
        Token {
            kind,
            text: s[start..end.max(start)].to_vec(),
            from: at,
            to: at + length as f64,
        }
    };
    let char_at = (at.fract() == 0.0 && at >= 0.0 && at < s.len() as f64)
        .then(|| s[at as usize])
        .and_then(|u| u8::try_from(u).ok());
    let i = at as usize;
    match char_at {
        Some(b'{') => return token("reference", reference_end(s, i) - i),
        Some(b'"') => return token("string", string_end(s, i) - i),
        Some(b'(' | b')') => return token("paren", 1),
        Some(b',') => return token("comma", 1),
        _ => {}
    }
    let Some(start) = last_index(at, s.len()) else {
        return token("invalid", 1);
    };
    if let Some(n) = color_len(s, start) {
        return token("color", n);
    }
    if let Some(n) = number_len(s, start) {
        return token("number", n);
    }
    if let Some(n) = word_len(s, start) {
        let p = unicode_start(s, start);
        return token(word_kind(&s[p..p + n]), n);
    }
    match operator_len(s, start) {
        Some(n) => token("operator", n),
        None => token("invalid", 1),
    }
}

/// Port of `readFormulaToken` (`packages/scene-graph/src/variables/formula/tokens.ts:71`).
pub fn read_formula_token(source: String, at: f64) -> Result<serde_json::Value, String> {
    let s = js_value::units(&source);
    Ok(read_token(&s, at).json())
}

fn is_space(u: u16) -> bool {
    char::from_u32(u32::from(u)).is_some_and(ops::is_js_space)
}

/// Port of `formulaTokens` (`packages/scene-graph/src/variables/formula/tokens.ts:94`).
pub fn formula_tokens(source: String) -> Result<Vec<serde_json::Value>, String> {
    let s = js_value::units(&source);
    let mut tokens = Vec::new();
    let mut at = 0;
    while at < s.len() {
        let space = s[at..].iter().take_while(|&&u| is_space(u)).count();
        if space > 0 {
            at += space;
            continue;
        }
        let token = read_token(&s, at as f64);
        at = token.to as usize;
        tokens.push(token.json());
    }
    Ok(tokens)
}

fn trim(s: &[u16]) -> Vec<u16> {
    let start = s.iter().take_while(|&&u| is_space(u)).count();
    let end = s.len()
        - s[start..]
            .iter()
            .rev()
            .take_while(|&&u| is_space(u))
            .count();
    s[start..end].to_vec()
}

/// Port of `formulaTokenName` (`packages/scene-graph/src/variables/formula/tokens.ts:111`).
pub fn formula_token_name(token: serde_json::Value) -> Result<serde_json::Value, String> {
    let token = arg(&token)?;
    ops::check_readable(&token, "kind")?;
    let text = ops::get(&token, "text")?;
    if ops::get(&token, "kind")? != JsValue::string("reference") {
        return out(&text);
    }
    let units = match &text {
        JsValue::String(units) => units,
        other => {
            ops::check_readable(other, "slice")?;
            return Err("TypeError: token.text.endsWith is not a function".to_string());
        }
    };
    let end = if units.last() == Some(&u16::from(b'}')) {
        units.len().saturating_sub(1)
    } else {
        units.len()
    };
    let name = units.get(1..end.max(1)).unwrap_or_default();
    Ok(js::utf16_string(&trim(name)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(source: &str) -> Vec<String> {
        formula_tokens(source.to_string())
            .unwrap_or_default()
            .iter()
            .map(|t| format!("{}:{}", t["kind"].as_str().unwrap_or(""), t["text"]))
            .collect()
    }

    #[test]
    fn tokenizes_a_formula() {
        assert_eq!(
            kinds("if({a} >= 1.5e3, \"x\", #ff00ffaa) and NOT b"),
            [
                "function:\"if\"",
                "paren:\"(\"",
                "reference:\"{a}\"",
                "operator:\">=\"",
                "number:\"1.5e3\"",
                "comma:\",\"",
                "string:\"\\\"x\\\"\"",
                "comma:\",\"",
                "color:\"#ff00ffaa\"",
                "paren:\")\"",
                "keyword:\"and\"",
                "keyword:\"NOT\"",
                "name:\"b\"",
            ]
        );
    }

    #[test]
    fn reads_inside_a_surrogate_pair_from_its_lead() {
        let token = read_formula_token("a\u{1D400}\u{1D401}b".to_string(), 2.0).unwrap_or_default();
        assert_eq!(token["kind"], "name");
        assert_eq!(token["to"], 7);
    }

    #[test]
    fn value_types() {
        assert_eq!(
            formula_value_type(serde_json::json!(true)),
            Ok("BOOLEAN".to_string())
        );
        assert_eq!(
            formula_value_type(serde_json::json!({"r": 1, "g": 0, "b": 0, "a": 1})),
            Ok("COLOR".to_string())
        );
        assert!(formula_value_type(serde_json::json!({"r": "1"})).is_err());
    }

    #[test]
    fn token_names() {
        let name = formula_token_name(serde_json::json!({"kind": "reference", "text": "{ a }"}));
        assert_eq!(name, Ok(serde_json::json!("a")));
    }
}
