//! `cssValueTokens`, `cssTokenProperty` (`packages/dom-css/src/tokens/expression.ts`) and
//! `parseCSSName` (`packages/dom-css/src/tokens/names.ts`), on the shared postcss-value-parser
//! mirror `sg-css::vp`.

#![forbid(unsafe_code)]

use sg_css::vp::{Kind, Node, parse, units};

/// What a piece of a CSS value is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ValueTokenKind {
    Reference,
    Property,
    Function,
    Paren,
    Number,
    Operator,
    Separator,
    String,
    Keyword,
}

impl ValueTokenKind {
    pub fn as_str(self) -> &'static str {
        match self {
            ValueTokenKind::Reference => "reference",
            ValueTokenKind::Property => "property",
            ValueTokenKind::Function => "function",
            ValueTokenKind::Paren => "paren",
            ValueTokenKind::Number => "number",
            ValueTokenKind::Operator => "operator",
            ValueTokenKind::Separator => "separator",
            ValueTokenKind::String => "string",
            ValueTokenKind::Keyword => "keyword",
        }
    }
}

/// One token of a CSS value, with its source range in UTF-16 units.
#[derive(Clone, Debug)]
pub struct ValueToken {
    pub kind: ValueTokenKind,
    pub text: String,
    pub from: usize,
    pub to: usize,
}

fn text(units: &[u16]) -> String {
    String::from_utf16_lossy(units)
}

fn is_digit(unit: Option<u16>) -> bool {
    matches!(unit, Some(0x0030..=0x0039))
}

/// postcss-value-parser's `unit(word)` is truthy: the word starts like a CSS number.
fn like_number(word: &[u16]) -> bool {
    let at = |index: usize| word.get(index).copied();
    match at(0) {
        Some(0x002b | 0x002d) => is_digit(at(1)) || (at(1) == Some(0x002e) && is_digit(at(2))),
        Some(0x002e) => is_digit(at(1)),
        Some(_) => is_digit(at(0)),
        None => false,
    }
}

fn is_reference(node: &Node) -> bool {
    node.kind == Kind::Function
        && node.value == units("var")
        && !node.unclosed
        && node.nodes.len() == 1
        && node.nodes[0].kind == Kind::Word
        && node.nodes[0].value.starts_with(&units("--"))
}

fn word_kind(word: &[u16]) -> ValueTokenKind {
    if word.starts_with(&units("--")) {
        ValueTokenKind::Property
    } else if word.len() == 1 && matches!(word[0], 0x002b | 0x002d | 0x002a | 0x002f) {
        ValueTokenKind::Operator
    } else if like_number(word) {
        ValueTokenKind::Number
    } else {
        ValueTokenKind::Keyword
    }
}

/// The tokens of one CSS value, in order and with their source ranges.
pub fn value_tokens(source: &str) -> Vec<ValueToken> {
    enum Work<'a> {
        List(&'a [Node], usize),
        Close(usize, usize),
    }
    let source_units = units(source);
    let nodes = parse(&source_units);
    let mut tokens = Vec::new();
    let push = |tokens: &mut Vec<ValueToken>, kind: ValueTokenKind, from: usize, to: usize| {
        tokens.push(ValueToken {
            kind,
            text: String::from_utf16_lossy(
                &source_units[from.min(source_units.len())..to.min(source_units.len())],
            ),
            from,
            to,
        });
    };
    // (nodes, next child) and closing parens, so deep nesting cannot overflow the stack.
    let mut todo: Vec<Work<'_>> = vec![Work::List(&nodes, 0)];
    while let Some(work) = todo.pop() {
        match work {
            Work::Close(from, to) => push(&mut tokens, ValueTokenKind::Paren, from, to),
            Work::List(list, child) => {
                let Some(node) = list.get(child) else {
                    continue;
                };
                todo.push(Work::List(list, child + 1));
                match node.kind {
                    Kind::Function => {
                        if is_reference(node) {
                            push(&mut tokens, ValueTokenKind::Reference, node.start, node.end);
                            continue;
                        }
                        let open = node.start + node.value.len();
                        if !node.value.is_empty() {
                            push(&mut tokens, ValueTokenKind::Function, node.start, open);
                        }
                        push(&mut tokens, ValueTokenKind::Paren, open, open + 1);
                        if !node.unclosed {
                            todo.push(Work::Close(node.end.saturating_sub(1), node.end));
                        }
                        todo.push(Work::List(&node.nodes, 0));
                    }
                    Kind::Word => {
                        let kind = word_kind(&node.value);
                        push(&mut tokens, kind, node.start, node.end);
                    }
                    Kind::Div => {
                        let kind = if node.value == units("/") {
                            ValueTokenKind::Operator
                        } else {
                            ValueTokenKind::Separator
                        };
                        push(&mut tokens, kind, node.start, node.end);
                    }
                    Kind::Str => {
                        push(&mut tokens, ValueTokenKind::String, node.start, node.end);
                    }
                    _ => {}
                }
            }
        }
    }
    tokens
}

/// Whether a function in the value is unterminated: `hasUnclosedFunction`.
pub fn has_unclosed_function(source: &str) -> bool {
    fn walk(nodes: &[Node]) -> bool {
        nodes
            .iter()
            .any(|node| (node.kind == Kind::Function && node.unclosed) || walk(&node.nodes))
    }
    walk(&parse(&units(source)))
}

/// The CSS property a token unit applies to, or none for a unitless number.
pub fn unit_property(unit: &str) -> Option<&'static str> {
    match unit {
        "px" | "rem" | "%" => Some("width"),
        "ms" | "s" => Some("transition-duration"),
        "deg" => Some("rotate"),
        _ => None,
    }
}

/// One reason an expression is not a usable CSS value (`cssExpressionProblem`).
pub enum ExpressionProblem {
    Unclosed,
    Syntax,
    NegatedReference(String),
    UnknownToken(String),
    Invalid(Option<String>),
}

impl ExpressionProblem {
    pub fn kind(&self) -> &'static str {
        match self {
            ExpressionProblem::Unclosed => "unclosed",
            ExpressionProblem::Syntax => "syntax",
            ExpressionProblem::NegatedReference(_) => "negated-reference",
            ExpressionProblem::UnknownToken(_) => "unknown-token",
            ExpressionProblem::Invalid(_) => "invalid",
        }
    }

    pub fn detail(&self) -> Option<&str> {
        match self {
            ExpressionProblem::Unclosed | ExpressionProblem::Syntax => None,
            ExpressionProblem::NegatedReference(value) | ExpressionProblem::UnknownToken(value) => {
                Some(value)
            }
            ExpressionProblem::Invalid(value) => value.as_deref(),
        }
    }
}

/// `cssExpressionProblem`: why `css` cannot become a declaration for `unit`, if it cannot.
/// `supported` stands in for the host's `CSS.supports(property, css)`.
pub fn css_expression_problem(
    css: &str,
    unit: &str,
    tokens: &[String],
    supported: Option<bool>,
) -> Option<ExpressionProblem> {
    if !core_token_stylesheet::validator_declaration("token", css) {
        return Some(if has_unclosed_function(css) {
            ExpressionProblem::Unclosed
        } else {
            ExpressionProblem::Syntax
        });
    }
    let parsed = value_tokens(css);
    if let Some(at) = parsed
        .iter()
        .position(|token| token.kind == ValueTokenKind::Function && token.text == "-var")
        && let Some(property) = parsed[at..].iter().find_map(token_property)
    {
        return Some(ExpressionProblem::NegatedReference(property));
    }
    for token in &parsed {
        if let Some(property) = token_property(token)
            && !tokens.iter().any(|known| known == &property)
        {
            return Some(ExpressionProblem::UnknownToken(property));
        }
    }
    if supported == Some(false) {
        return Some(ExpressionProblem::Invalid(
            unit_property(unit).map(str::to_owned),
        ));
    }
    None
}

/// `parseCSSName(snippet)`: the custom property a snippet names, without `--`.
pub fn parse_css_name(snippet: &str) -> Option<String> {
    let text_units = units(snippet);
    let nodes = parse(&text_units);
    let nodes: Vec<&Node> = nodes
        .iter()
        .filter(|node| node.kind != Kind::Space)
        .collect();
    let [node] = nodes[..] else {
        return None;
    };
    let word = if node.kind == Kind::Function && node.value == units("var") {
        node.nodes.iter().find(|child| child.kind != Kind::Space)?
    } else {
        node
    };
    (word.kind == Kind::Word && word.value.starts_with(&units("--")) && word.value.len() > 2)
        .then(|| text(&word.value[2..]))
}

/// `cssTokenProperty`: the custom property a value token names, `--` included.
pub fn token_property(token: &ValueToken) -> Option<String> {
    if !matches!(
        token.kind,
        ValueTokenKind::Reference | ValueTokenKind::Property
    ) {
        return None;
    }
    parse_css_name(&token.text).map(|name| format!("--{name}"))
}
