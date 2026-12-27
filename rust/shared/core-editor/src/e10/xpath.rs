//! `query_nodes` (`tools/read/query.ts`) over `queryByXPath` (`packages/core/src/xpath.ts`).
//!
//! The original hands the page to fontoxpath (XPath 3.1). Here the selector is parsed and
//! evaluated over a data model of the same shape: a document node holding the page, each layer an
//! element named by its type, and the attributes `QUERYABLE_ATTRS` lists.
//!
//! The language surface is the one fontoxpath 3.34.0 registers for `evaluateXPathToNodes` with no
//! options: every axis, name and kind test, the operators of XPath 3.1, `for`/`let`/`some`/`every`,
//! `if`, maps, arrays, lookups, function items, `instance of`, `cast as` and `castable as`, and
//! every function in `fn`, `xs`, `math`, `map`, `array` and `fontoxpath`. Constructs fontoxpath
//! refuses in an XPath context word the same errors here (`treat as`, `empty-sequence()`,
//! `namespace-node()`, `switch`, updating expressions, node constructors); their lists live in
//! this lane's log.

mod ast;
mod casts;
mod datetime;
mod eval;
mod functions;
mod lexer;
mod parser;
mod signatures;
mod tree;
mod value;
mod xpattern;
mod xpattern_data;

use std::cell::RefCell;

use js_value::JsValue;
use scene_graph::scene::Graph;
use scene_graph::types::JsString;

use self::ast::Expr;
use self::eval::{Eval, Focus};
use self::lexer::{Tok, blank, lex};
use self::tree::{Node, Tree};
use self::value::Item;

use super::args;
use super::host::Host;
use crate::R;
use crate::e8::value::{V, obj, s};

/// A refusal fontoxpath words itself; the tool returns it as `{error}`.
pub(crate) enum Failure {
    /// The message `queryNodes` wraps in `XPath error: `.
    Query(String),
    /// Syntax the subset parser could not read; replaced by fontoxpath's caret text.
    Syntax,
    /// A port limitation with no recorded fontoxpath behaviour.
    Other(String),
}

type Q<T> = Result<T, Failure>;

thread_local! {
    /// `fn:trace` output while a parity script captures it.
    static TRACE_OUTPUT: RefCell<Option<String>> = const { RefCell::new(None) };
}

/// The instant `new Date()` reads for `current-*` while the parity driver pins it.
static PINNED_NOW: std::sync::atomic::AtomicI64 = std::sync::atomic::AtomicI64::new(i64::MIN);

/// Pins the clock the `current-*` functions read, as the driver's fixed `Date` does.
pub fn set_now(millis: Option<i64>) {
    PINNED_NOW.store(
        millis.unwrap_or(i64::MIN),
        std::sync::atomic::Ordering::Relaxed,
    );
}

/// The pinned instant in milliseconds, when the driver pinned one.
pub(crate) fn pinned_now() -> Option<i64> {
    let millis = PINNED_NOW.load(std::sync::atomic::Ordering::Relaxed);
    (millis != i64::MIN).then_some(millis)
}

/// Collects `fn:trace` output for the next evaluation.
pub fn start_trace() {
    TRACE_OUTPUT.with(|output| *output.borrow_mut() = Some(String::new()));
}

/// The output collected since [`start_trace`], when it is collecting.
pub fn take_trace() -> Option<String> {
    TRACE_OUTPUT.with(|output| output.borrow_mut().take())
}

/// Appends one `console.log` call's text, as `fn:trace` makes it.
pub(crate) fn push_trace(message: &str) {
    TRACE_OUTPUT.with(|output| {
        if let Some(buffer) = output.borrow_mut().as_mut() {
            buffer.push_str(message);
            buffer.push('\n');
        }
    });
}

/// The expectation list fontoxpath prints where an expression starts (a statement position).
const EXPECTED_INPUT: &str = r#"module,for,let,some,every,switch,typeswitch,if,insert,delete,rename,replace,copy,-,+,validate,(#,.,[0-9]+,",',$,(,Q,[A-Z_a-z\xC0-\xD6\xD8-\xF6\xF8-\u02FF\u0370-\u037D\u037F-\u1FFF\u200C\u200D\u2070-\u218F\u2C00-\u2FEF\u3001-\uD7FF\uF900-\uFDCF\uFDF0-\uFFFD],[\uD800-\uDB7F],<,<!--,<?,document,element,attribute,namespace,text,comment,processing-instruction,function,map,[,array,``[,?,parent::,ancestor::,preceding-sibling::,preceding::,ancestor-or-self::,..,child::,descendant::,attribute::,self::,descendant-or-self::,following-sibling::,following::,document-node(,schema-element,schema-attribute(,processing-instruction(,processing-instruction(),comment(),text(),namespace-node(),node(),*:,*,/,//"#;

/// fontoxpath's fresh node-test list for `@` at the start of an expression.
const EXPECTED_NODE_TEST: &str = r#"document-node(,element,attribute,schema-element,schema-attribute(,processing-instruction(,processing-instruction(),comment(),text(),namespace-node(),node(),*:,*,Q,[A-Z_a-z\xC0-\xD6\xD8-\xF6\xF8-\u02FF\u0370-\u037D\u037F-\u1FFF\u200C\u200D\u2070-\u218F\u2C00-\u2FEF\u3001-\uD7FF\uF900-\uFDCF\uFDF0-\uFFFD],[\uD800-\uDB7F]"#;

/// fontoxpath's `prsc` `or` combinators each cache their first failure's expected list for the
/// rest of the process. Two caches are observable: the expression-start `or` and the operand/path
/// `or`; other errors (`in`, end of input) have their own fixed lists.
static START_EXPECTED: std::sync::OnceLock<std::sync::Mutex<Option<String>>> =
    std::sync::OnceLock::new();
static PATH_EXPECTED: std::sync::OnceLock<std::sync::Mutex<Option<String>>> =
    std::sync::OnceLock::new();

fn cached(slot: &std::sync::OnceLock<std::sync::Mutex<Option<String>>>) -> Option<String> {
    slot.get_or_init(|| std::sync::Mutex::new(None))
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .clone()
}

fn remember(
    slot: &std::sync::OnceLock<std::sync::Mutex<Option<String>>>,
    expected: &str,
) -> String {
    let mutex = slot.get_or_init(|| std::sync::Mutex::new(None));
    let mut value = mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    value.get_or_insert_with(|| expected.to_owned()).clone()
}

/// An expression-start failure that stops before entering a path (whitespace, a stray `)`).
fn start_expected(natural: &str) -> String {
    recall(&START_EXPECTED, natural)
}

/// An expression-start failure that reaches the operand/path branch; that branch's cache can win.
fn start_or_path_expected(natural: &str) -> String {
    if let Some(start) = cached(&START_EXPECTED) {
        return start;
    }
    let path = recall(&PATH_EXPECTED, natural);
    remember(&START_EXPECTED, &path)
}

fn recall(slot: &std::sync::OnceLock<std::sync::Mutex<Option<String>>>, natural: &str) -> String {
    cached(slot).unwrap_or_else(|| remember(slot, natural))
}

/// A failure inside the operand/path alternative (`//F*`, `1 +`).
fn path_expected(natural: &str) -> String {
    recall(&PATH_EXPECTED, natural)
}

/// The expectation list where an expression is expected after an operator or `in`: the statement
/// list without `module` (that keyword only starts a whole query).
const EXPECTED_EXPRESSION: &str = r#"for,let,some,every,switch,typeswitch,if,insert,delete,rename,replace,copy,-,+,validate,(#,.,[0-9]+,",',$,(,Q,[A-Z_a-z\xC0-\xD6\xD8-\xF6\xF8-\u02FF\u0370-\u037D\u037F-\u1FFF\u200C\u200D\u2070-\u218F\u2C00-\u2FEF\u3001-\uD7FF\uF900-\uFDCF\uFDF0-\uFFFD],[\uD800-\uDB7F],<,<!--,<?,document,element,attribute,namespace,text,comment,processing-instruction,function,map,[,array,``[,?,parent::,ancestor::,preceding-sibling::,preceding::,ancestor-or-self::,..,child::,descendant::,attribute::,self::,descendant-or-self::,following-sibling::,following::,document-node(,schema-element,schema-attribute(,processing-instruction(,processing-instruction(),comment(),text(),namespace-node(),node(),*:,*,/,//"#;

/// The expectation list fontoxpath prints where an operand is expected after an operator.
const EXPECTED_OPERAND: &str = r#"-,+,validate,(#,.,[0-9]+,",',$,(,Q,[A-Z_a-z\xC0-\xD6\xD8-\xF6\xF8-\u02FF\u0370-\u037D\u037F-\u1FFF\u200C\u200D\u2070-\u218F\u2C00-\u2FEF\u3001-\uD7FF\uF900-\uFDCF\uFDF0-\uFFFD],[\uD800-\uDB7F],<,<!--,<?,document,element,attribute,namespace,text,comment,processing-instruction,function,map,[,array,``[,?,parent::,ancestor::,preceding-sibling::,preceding::,ancestor-or-self::,..,child::,descendant::,attribute::,self::,descendant-or-self::,following-sibling::,following::,document-node(,schema-element,schema-attribute(,processing-instruction(,processing-instruction(),comment(),text(),namespace-node(),node(),*:,*,/,//"#;

/// The fontoxpath message for a parse that stalled at `position` (a character index).
fn message_at(selector: &str, position: usize, expected: &str) -> Failure {
    let chars: Vec<char> = selector.chars().collect();
    let position = position.min(chars.len());
    let mut line = 1;
    let mut line_start = 0;
    for (index, character) in chars[..position].iter().enumerate() {
        if *character == '\n' {
            line += 1;
            line_start = index + 1;
        }
    }
    let line_text: String = chars[line_start..]
        .iter()
        .take_while(|character| **character != '\n')
        .collect();
    let column = position - line_start + 1;
    let label = format!("{line}: ");
    let spaces = " ".repeat(label.chars().count() + column - 1);
    Failure::Query(format!(
        "{label}{line_text}\n{spaces}^\n\nError: XPST0003: Failed to parse script. Expected {expected}\n  at <>:{line}:{column} - {line}:{}",
        column + 1
    ))
}

/// The longest prefix of `chars` that lexes and parses whole.
fn longest_complete(chars: &[char]) -> usize {
    let mut best = 0;
    for index in 1..=chars.len() {
        let prefix: String = chars[..index].iter().collect();
        if parser::parses_whole(&prefix) {
            best = index;
        }
    }
    best
}

/// Whether a `[` predicate is still open, skipping quoted strings as the lexer does.
fn predicate_open(chars: &[char]) -> bool {
    let mut depth = 0_i64;
    let mut at = 0;
    while at < chars.len() {
        let character = chars[at];
        if character == '[' {
            depth += 1;
            at += 1;
        } else if character == ']' {
            if depth > 0 {
                depth -= 1;
            }
            at += 1;
        } else if character == '"' || character == '\'' {
            let quote = character;
            at += 1;
            loop {
                match chars.get(at) {
                    None => break,
                    Some(found) if *found == quote => {
                        if chars.get(at + 1) == Some(&quote) {
                            at += 2;
                        } else {
                            at += 1;
                            break;
                        }
                    }
                    Some(_) => at += 1,
                }
            }
        } else {
            at += 1;
        }
    }
    depth > 0
}

fn skip_space(chars: &[char], mut at: usize) -> usize {
    while matches!(chars.get(at), Some(' ' | '\t' | '\n' | '\r')) {
        at += 1;
    }
    at
}

/// The character offset just past `token`, when `chars` at `start` reads as that token.
fn advance(chars: &[char], start: usize, token: &Tok) -> Option<usize> {
    let text_len = |text: &str| {
        let expected: Vec<char> = text.chars().collect();
        chars[start..]
            .starts_with(&expected)
            .then_some(start + expected.len())
    };
    match token {
        Tok::Name(name) => text_len(name),
        Tok::Sym(sym) => text_len(sym),
        Tok::Var(name) => text_len(&format!("${name}")),
        Tok::BracedName { ns, local } => text_len(&format!("Q{{{ns}}}{local}")),
        Tok::Num(_, _) => {
            let mut at = start;
            while chars.get(at).is_some_and(char::is_ascii_digit) {
                at += 1;
            }
            if chars.get(at) == Some(&'.') {
                at += 1;
                while chars.get(at).is_some_and(char::is_ascii_digit) {
                    at += 1;
                }
            }
            if matches!(chars.get(at), Some('e' | 'E')) {
                let mut probe = at + 1;
                if matches!(chars.get(probe), Some('+' | '-')) {
                    probe += 1;
                }
                if chars.get(probe).is_some_and(char::is_ascii_digit) {
                    at = probe;
                    while chars.get(at).is_some_and(char::is_ascii_digit) {
                        at += 1;
                    }
                }
            }
            Some(at)
        }
        Tok::Str(_) => {
            let quote = *chars.get(start)?;
            let mut at = start + 1;
            loop {
                match chars.get(at)? {
                    found if *found == quote => {
                        if chars.get(at + 1) == Some(&quote) {
                            at += 2;
                        } else {
                            return Some(at + 1);
                        }
                    }
                    _ => at += 1,
                }
            }
        }
    }
}

/// The stalls fontoxpath words with an expectation list of its own instead of "end of input":
/// inside unbalanced parentheses, at a token that cannot start an expression, and right after an
/// operator inside a predicate (`//FRAME[@x=`), where peggy's caret sits at the token it wanted.
/// `expression` is `fontoxpath:evaluate`'s XQuery source, whose expression start expects an
/// operand; the entry point's XPath script reports the prolog keywords it could start instead.
fn stalled_failure(selector: &str, expression: bool) -> Option<Failure> {
    if selector.is_empty() {
        return expression.then(|| message_at(selector, 0, EXPECTED_OPERAND));
    }
    let chars: Vec<char> = selector.chars().collect();
    if chars
        .iter()
        .all(|character| matches!(character, ' ' | '\t' | '\n' | '\r'))
    {
        let expected = if expression {
            EXPECTED_OPERAND.to_owned()
        } else {
            start_expected(EXPECTED_INPUT)
        };
        return Some(message_at(selector, chars.len(), &expected));
    }
    let best = longest_complete(&chars);
    if best == 0 {
        let mut depth = 0_i64;
        let mut first_close = None;
        for (index, character) in chars.iter().enumerate() {
            match character {
                '(' => depth += 1,
                ')' => {
                    depth -= 1;
                    if depth < 0 && first_close.is_none() {
                        first_close = Some(index);
                    }
                }
                _ => {}
            }
        }
        if depth > 0 {
            let expected = if expression {
                EXPECTED_OPERAND.to_owned()
            } else {
                start_or_path_expected(EXPECTED_OPERAND)
            };
            return Some(message_at(selector, chars.len(), &expected));
        }
        if let Some(index) = first_close {
            let expected = if expression {
                EXPECTED_OPERAND.to_owned()
            } else {
                start_expected(EXPECTED_INPUT)
            };
            return Some(message_at(selector, index, &expected));
        }
    }
    if lex(selector).is_err() {
        return predicate_open(&chars).then(|| message_at(selector, chars.len(), EXPECTED_OPERAND));
    }
    let rest: Vec<char> = chars[best..].to_vec();
    let rest_text: String = rest.iter().collect();
    let rest_tokens = match lex(&rest_text) {
        Ok(tokens) => tokens,
        Err(_) => {
            return predicate_open(&rest)
                .then(|| message_at(selector, chars.len(), EXPECTED_OPERAND));
        }
    };
    if matches!(rest_tokens.first()?, Tok::Sym("*")) {
        // A name test followed by `*` (`//F*`) stalls at the end where an operand is expected.
        let expected = path_expected(EXPECTED_OPERAND);
        return Some(message_at(selector, chars.len(), &expected));
    }
    if expression && parser::is_operator(rest_tokens.first()?) {
        // A complete expression followed by an operator (`1 +`) wants an operand: at the token
        // that cannot start one (`1 + )`), else at the end.
        let mut offset = 0;
        let mut seen_operator = false;
        for token in &rest_tokens {
            offset = skip_space(&rest, offset);
            let start = offset;
            offset = advance(&rest, start, token)?;
            if !seen_operator {
                seen_operator = parser::is_operator(token);
                continue;
            }
            if matches!(token, Tok::Sym(")") | Tok::Sym("]") | Tok::Sym(",")) {
                let expected = path_expected(EXPECTED_OPERAND);
                return Some(message_at(selector, best + start, &expected));
            }
            seen_operator = false;
        }
        let expected = path_expected(EXPECTED_OPERAND);
        return Some(message_at(selector, chars.len(), &expected));
    }
    if !matches!(rest_tokens.first()?, Tok::Sym("[")) {
        return None;
    }
    let mut offset = 0;
    let mut pending = false;
    let mut pending_input = false;
    let mut pending_without_lhs = false;
    let mut ends_operand = false;
    let mut brackets = 0_i64;
    for token in &rest_tokens {
        offset = skip_space(&rest, offset);
        let start = offset;
        offset = advance(&rest, start, token)?;
        match token {
            Tok::Sym("[") => {
                brackets += 1;
                pending = false;
                pending_without_lhs = false;
                ends_operand = false;
            }
            Tok::Sym("]") if brackets > 0 => {
                if pending {
                    if pending_without_lhs {
                        return Some(message_at(selector, best, "end of input"));
                    }
                    let expected = if pending_input {
                        EXPECTED_EXPRESSION
                    } else {
                        EXPECTED_OPERAND
                    };
                    return Some(message_at(selector, best + start, expected));
                }
                brackets -= 1;
            }
            _ if brackets == 0 => pending = false,
            _ if pending => {
                if parser::is_operator(token) {
                    if pending_without_lhs {
                        return Some(message_at(selector, best, "end of input"));
                    }
                    let expected = if pending_input {
                        EXPECTED_EXPRESSION
                    } else {
                        EXPECTED_OPERAND
                    };
                    return Some(message_at(selector, best + start, expected));
                }
                pending = false;
                pending_input = false;
                pending_without_lhs = false;
            }
            _ => {
                if parser::is_operator(token) && !matches!(token, Tok::Sym("*")) {
                    pending = true;
                    pending_input = matches!(token, Tok::Sym(","));
                    pending_without_lhs = !ends_operand;
                } else {
                    ends_operand = !matches!(token, Tok::Sym("(") | Tok::Sym(","));
                }
            }
        }
    }
    pending.then(|| {
        message_at(
            selector,
            chars.len(),
            if pending_input {
                EXPECTED_EXPRESSION
            } else {
                EXPECTED_OPERAND
            },
        )
    })
}

/// Incomplete `for`/`some`/`every` bindings word their own expectation (`in`).
fn keyword_failure(selector: &str) -> Option<Failure> {
    let tokens = lex(selector).ok()?;
    let at_end = |expected: &str| message_at(selector, selector.chars().count(), expected);
    match tokens.as_slice() {
        [Tok::Name(keyword), Tok::Var(_)]
            if matches!(keyword.as_str(), "for" | "some" | "every") =>
        {
            Some(at_end("in"))
        }
        [Tok::Name(keyword), Tok::Var(_), Tok::Name(last)]
            if matches!(keyword.as_str(), "for" | "some" | "every") && last == "in" =>
        {
            Some(at_end(EXPECTED_EXPRESSION))
        }
        _ => None,
    }
}

/// Lexer-level stalls fontoxpath words itself: an open comment expects `:)`, a lone quote
/// expects an expression at the end, and a number glued to a name expects one at that name.
fn lex_failure(selector: &str) -> Option<Failure> {
    let chars: Vec<char> = selector.chars().collect();
    let mut depth = 0_i64;
    let mut at = 0;
    while at < chars.len() {
        if chars[at] == '(' && chars.get(at + 1) == Some(&':') {
            depth += 1;
            at += 2;
        } else if chars[at] == ':' && chars.get(at + 1) == Some(&')') && depth > 0 {
            depth -= 1;
            at += 2;
        } else {
            at += 1;
        }
    }
    if depth > 0 {
        return Some(message_at(selector, chars.len(), ":)"));
    }
    let trimmed = selector.trim();
    if trimmed == "'" || trimmed == "\"" {
        let expected = start_or_path_expected(trimmed);
        return Some(message_at(selector, chars.len(), &expected));
    }
    let start = chars
        .iter()
        .position(|c| !matches!(c, ' ' | '\t' | '\n' | '\r'))?;
    let mut number_end = start;
    let mut digits = 0;
    while chars
        .get(number_end)
        .is_some_and(|c| c.is_ascii_digit() || *c == '.')
    {
        if chars[number_end].is_ascii_digit() {
            digits += 1;
        }
        number_end += 1;
    }
    if digits > 0
        && chars
            .get(number_end)
            .is_some_and(|c| c.is_alphabetic() || *c == '_')
    {
        let expected = start_or_path_expected("no alphabetical characters after numeric literal");
        return Some(message_at(selector, number_end, &expected));
    }
    None
}

fn syntax_failure(selector: &str) -> Failure {
    syntax_failure_with(selector, false)
}

/// `fontoxpath:evaluate` parses its source as XQuery 3.1, so an expression start expects an
/// operand where the entry point's XPath script reports the prolog keywords it could start.
fn evaluate_syntax_failure(selector: &str) -> Failure {
    syntax_failure_with(selector, true)
}

fn syntax_failure_with(selector: &str, expression: bool) -> Failure {
    if let Some(failure) = keyword_failure(selector) {
        return failure;
    }
    if let Some(failure) = lex_failure(selector) {
        return failure;
    }
    if selector.trim() == "@" || selector.trim() == "@@" {
        let expected = start_or_path_expected(EXPECTED_NODE_TEST);
        let position = if selector.trim() == "@" {
            selector.chars().count()
        } else {
            1
        };
        return message_at(selector, position, &expected);
    }
    if let Some(failure) = stalled_failure(selector, expression) {
        return failure;
    }
    let chars: Vec<char> = selector.chars().collect();
    let best = longest_complete(&chars);
    message_at(selector, best, "end of input")
}

fn parse(selector: &str) -> Q<Expr> {
    match parser::parse(selector) {
        Ok(expr) => Ok(expr),
        Err(Failure::Syntax) => Err(syntax_failure(selector)),
        Err(other) => Err(other),
    }
}

/// `evaluateXPathToNodes(selector, document)`: the nodes, in document order.
fn evaluate(tree: &Tree<'_>, selector: &str, expr: &Expr) -> Q<Vec<Node>> {
    let mut evaluator = Eval::new(tree);
    let focus = Focus::new(Some(Item::Node(Node::Doc)), 1, 1);
    let items = evaluator.eval(expr, &focus, &Vec::new())?;
    let mut nodes = Vec::new();
    for item in items {
        match item {
            Item::Node(node) => nodes.push(node),
            _ => {
                return Err(Failure::Query(format!(
                    "Expected XPath {selector} to resolve to a sequence of Nodes."
                )));
            }
        }
    }
    tree.sort(nodes)
}

/// The pages named `page_name`, or every page for an empty name.
fn pages_named(graph: &Graph, page_name: &[u16]) -> Vec<JsString> {
    graph
        .get_pages(false)
        .into_iter()
        .filter(|id| {
            page_name.is_empty()
                || graph
                    .node(id)
                    .is_some_and(|n| n.name.value().is_some_and(|name| name.0 == page_name))
        })
        .collect()
}

fn query(graph: &Graph, selector: &str, pages: &[JsString], limit: f64) -> Q<Vec<JsString>> {
    if pages.is_empty() {
        return Ok(Vec::new());
    }
    if selector.is_empty() {
        return Err(Failure::Query(
            "Failed to execute 'evaluateXPath': xpathExpression must be a string or an element depicting an XQueryX DOM tree."
                .to_owned(),
        ));
    }
    let expr = parse(selector)?;
    let mut results: Vec<JsString> = Vec::new();
    for page in pages {
        let tree = Tree::new(graph, page);
        for node in evaluate(&tree, selector, &expr)? {
            if results.len() as f64 >= limit {
                break;
            }
            match node {
                Node::Element(id) => {
                    if tree.kind(&id) != "CANVAS" {
                        results.push(id);
                    }
                }
                // The original reads `.type` of a wrapper that holds no layer.
                _ => {
                    return Err(Failure::Query(
                        "Cannot read properties of undefined (reading 'type')".to_owned(),
                    ));
                }
            }
        }
        if results.len() as f64 >= limit {
            break;
        }
    }
    Ok(results)
}

/// The evaluator for the RPC's `query` command over `pages`: node ids, or the error text the app
/// would throw.
pub(crate) fn query_ids(
    g: &Graph,
    selector: &str,
    pages: &[JsString],
    limit: f64,
) -> Result<Vec<JsString>, String> {
    query(g, selector, pages, limit).map_err(|failure| match failure {
        Failure::Query(message) | Failure::Other(message) => message,
        // Unreachable: every `parser::parse` caller maps `Failure::Syntax` to fontoxpath's text.
        Failure::Syntax => "XPath syntax was not reported by the parser (internal)".to_owned(),
    })
}

pub fn query_nodes(host: &mut Host<'_>, input: &JsValue) -> R<V> {
    let selector = args::text(input, "selector").unwrap_or_default();
    let page = args::text(input, "page");
    let limit = args::num(input, "limit").unwrap_or(1000.0);
    let current_name = {
        let current = host.current_page()?;
        match host.get(&current, "name")? {
            V::Str(name) => name,
            _ => Vec::new(),
        }
    };
    host.fresh()?;
    let wanted = page.clone().unwrap_or(current_name);
    let pages = pages_named(host.g, &wanted);
    let found = query(host.g, &String::from_utf16_lossy(&selector), &pages, limit);
    match found {
        Ok(ids) => {
            let mut nodes = Vec::new();
            for id in &ids {
                let Some(node) = host.g.node(id) else {
                    continue;
                };
                let mut fields = vec![
                    ("id", V::Str(id.0.clone())),
                    (
                        "name",
                        V::Str(node.name.value().cloned().unwrap_or_default().0),
                    ),
                    ("type", s(crate::kind(node))),
                ];
                if crate::kind(node) == "TEXT" {
                    fields.push((
                        "text",
                        V::Str(node.text.value().cloned().unwrap_or_default().0),
                    ));
                }
                nodes.push(obj(fields));
            }
            Ok(obj(vec![
                ("count", V::Num(nodes.len() as f64)),
                ("nodes", V::Arr(nodes)),
            ]))
        }
        Err(Failure::Other(message)) => Err(message),
        // Unreachable: every `parser::parse` caller maps `Failure::Syntax` to fontoxpath's text.
        Err(Failure::Syntax) => {
            Err("XPath syntax was not reported by the parser (internal)".to_owned())
        }
        Err(Failure::Query(message)) => {
            let mut text = "XPath error: ".encode_utf16().collect::<Vec<u16>>();
            text.extend(message.encode_utf16());
            Ok(obj(vec![("error", V::Str(text))]))
        }
    }
}

/// Unused marker kept so `blank` stays imported for the syntax frontier.
#[allow(dead_code)]
fn _blank_marker(text: &str) -> bool {
    blank(text)
}
