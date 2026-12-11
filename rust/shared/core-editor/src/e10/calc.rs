//! The `calc` tool (`tools/calc.ts`) and its evaluator (`tools/calc/expression.ts`). No crate
//! reproduces `jsep` 1.4.0 with its ternary plugin and its error messages, so the parser is a
//! literal mirror of `jsep.js` (same names, same flow, same `at character N` positions).

use js_value::JsValue;

use super::describe::round;
use super::host::Host;
use crate::R;
use crate::e8::value::{V, obj, units};

/// The deepest nesting either side follows; V8 throws a `RangeError` past its own limit, which
/// no port can match to the frame.
const MAX_DEPTH: usize = 2000;
const STACK_OVERFLOW: &str = "Maximum call stack size exceeded";

type Text = Vec<u16>;
type Res<T> = Result<T, Text>;

fn t(text: &str) -> Text {
    units(text)
}

fn cat(parts: &[&[u16]]) -> Text {
    parts.concat()
}

/// The functions the tool documents, in `FUNCTIONS` order.
pub const CALC_FUNCTIONS: [&str; 8] =
    ["min", "max", "floor", "ceil", "round", "abs", "sqrt", "pow"];

const BINARY_OPERATORS: [&str; 6] = ["+", "-", "*", "/", "%", "**"];

/// `jsep.binary_ops`: the precedence of an operator.
fn binary_precedence(op: &[u16]) -> Option<u32> {
    let op = String::from_utf16(op).ok()?;
    Some(match op.as_str() {
        "||" | "??" => 1,
        "&&" => 2,
        "|" => 3,
        "^" => 4,
        "&" => 5,
        "==" | "!=" | "===" | "!==" => 6,
        "<" | ">" | "<=" | ">=" => 7,
        "<<" | ">>" | ">>>" => 8,
        "+" | "-" => 9,
        "*" | "/" | "%" => 10,
        "**" => 11,
        _ => return None,
    })
}

const MAX_BINOP_LEN: usize = 3;
const MAX_UNOP_LEN: usize = 1;

fn is_unary_op(op: &[u16]) -> bool {
    matches!(op, [c] if matches!(u8::try_from(*c), Ok(b'-' | b'!' | b'~' | b'+')))
}

/// A node of the syntax tree, by the `type` the evaluator tells apart.
#[derive(Clone, Debug)]
enum Node {
    Literal(Lit, Text),
    Identifier(Text),
    Member,
    Array,
    Compound,
    Conditional,
    This,
    Sequence,
    Unary(Text, Box<Node>),
    Binary(Text, Box<Node>, Box<Node>),
    Call(Box<Node>, Vec<Node>),
}

#[derive(Clone, Debug)]
enum Lit {
    Num(f64),
    Other,
}

const SPACE: i32 = 32;
const TAB: i32 = 9;
const LF: i32 = 10;
const CR: i32 = 13;
const PERIOD: i32 = 46;
const COMMA: i32 = 44;
const SQUOTE: i32 = 39;
const DQUOTE: i32 = 34;
const OPAREN: i32 = 40;
const CPAREN: i32 = 41;
const OBRACK: i32 = 91;
const CBRACK: i32 = 93;
const QUMARK: i32 = 63;
const SEMCOL: i32 = 59;
const COLON: i32 = 58;

fn is_decimal_digit(c: i32) -> bool {
    (48..=57).contains(&c)
}

fn is_identifier_start(c: i32) -> bool {
    (65..=90).contains(&c) || (97..=122).contains(&c) || c >= 128 || c == 36 || c == 95
}

fn is_identifier_part(c: i32) -> bool {
    is_identifier_start(c) || is_decimal_digit(c)
}

/// One entry of the binary-expression stack.
enum Entry {
    Node(Node),
    Op(Text, u32, bool),
}

struct Jsep {
    expr: Text,
    index: usize,
    depth: usize,
}

impl Jsep {
    /// `this.code`: `-1` stands for `NaN` past the end.
    fn code(&self) -> i32 {
        self.expr.get(self.index).map_or(-1, |c| i32::from(*c))
    }

    fn code_at(&self, index: usize) -> i32 {
        self.expr.get(index).map_or(-1, |c| i32::from(*c))
    }

    /// `this.char`.
    fn char(&self) -> Text {
        self.expr
            .get(self.index)
            .map(|c| vec![*c])
            .unwrap_or_default()
    }

    fn error<T>(&self, message: &[u16]) -> Res<T> {
        Err(cat(&[
            message,
            &t(" at character "),
            &t(&self.index.to_string()),
        ]))
    }

    fn enter(&mut self) -> Res<()> {
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            return Err(t(STACK_OVERFLOW));
        }
        Ok(())
    }

    fn gobble_spaces(&mut self) {
        while matches!(self.code(), SPACE | TAB | LF | CR) {
            self.index += 1;
        }
    }

    fn parse(&mut self) -> Res<Node> {
        let mut nodes = self.gobble_expressions(None)?;
        Ok(if nodes.len() == 1 {
            nodes.remove(0)
        } else {
            Node::Compound
        })
    }

    fn gobble_expressions(&mut self, until: Option<i32>) -> Res<Vec<Node>> {
        let mut nodes = Vec::new();
        while self.index < self.expr.len() {
            let ch = self.code();
            if ch == SEMCOL || ch == COMMA {
                self.index += 1;
            } else if let Some(node) = self.gobble_expression()? {
                nodes.push(node);
            } else if self.index < self.expr.len() {
                if Some(ch) == until {
                    break;
                }
                return self.error(&cat(&[&t("Unexpected \""), &self.char(), &t("\"")]));
            }
        }
        Ok(nodes)
    }

    /// `gobbleExpression` with the ternary plugin's `after-expression` hook.
    fn gobble_expression(&mut self) -> Res<Option<Node>> {
        self.enter()?;
        let result = self.gobble_expression_inner();
        self.depth -= 1;
        result
    }

    fn gobble_expression_inner(&mut self) -> Res<Option<Node>> {
        let mut node = self.gobble_binary_expression()?;
        self.gobble_spaces();
        if node.is_some() && self.code() == QUMARK {
            self.index += 1;
            if self.gobble_expression()?.is_none() {
                return self.error(&t("Expected expression"));
            }
            self.gobble_spaces();
            if self.code() == COLON {
                self.index += 1;
                if self.gobble_expression()?.is_none() {
                    return self.error(&t("Expected expression"));
                }
                node = Some(Node::Conditional);
            } else {
                return self.error(&t("Expected :"));
            }
        }
        Ok(node)
    }

    fn gobble_binary_op(&mut self) -> Option<Text> {
        self.gobble_spaces();
        let end = (self.index + MAX_BINOP_LEN).min(self.expr.len());
        let mut to_check: Text = self.expr[self.index..end].to_vec();
        while !to_check.is_empty() {
            if binary_precedence(&to_check).is_some()
                && (!is_identifier_start(self.code())
                    || (self.index + to_check.len() < self.expr.len()
                        && !is_identifier_part(self.code_at(self.index + to_check.len()))))
            {
                self.index += to_check.len();
                return Some(to_check);
            }
            to_check.pop();
        }
        None
    }

    fn gobble_binary_expression(&mut self) -> Res<Option<Node>> {
        let Some(left) = self.gobble_token()? else {
            return Ok(None);
        };
        let Some(biop) = self.gobble_binary_op() else {
            return Ok(Some(left));
        };
        let prec = binary_precedence(&biop).unwrap_or(0);
        let right_a = biop == t("**");
        let Some(right) = self.gobble_token()? else {
            return self.error(&cat(&[&t("Expected expression after "), &biop]));
        };
        let mut stack = vec![
            Entry::Node(left),
            Entry::Op(biop, prec, right_a),
            Entry::Node(right),
        ];
        while let Some(biop) = self.gobble_binary_op() {
            let prec = binary_precedence(&biop).unwrap_or(0);
            if prec == 0 {
                self.index -= biop.len();
                break;
            }
            let right_a = biop == t("**");
            let cur_biop = biop.clone();
            let compare_prev = |prev: &Entry| match prev {
                Entry::Op(_, prev_prec, prev_right) => {
                    if right_a && *prev_right {
                        prec > *prev_prec
                    } else {
                        prec <= *prev_prec
                    }
                }
                Entry::Node(_) => false,
            };
            while stack.len() > 2 && compare_prev(&stack[stack.len() - 2]) {
                let (Some(Entry::Node(right)), Some(Entry::Op(op, _, _)), Some(Entry::Node(left))) =
                    (stack.pop(), stack.pop(), stack.pop())
                else {
                    return Err(t("jsep: malformed stack"));
                };
                stack.push(Entry::Node(Node::Binary(
                    op,
                    Box::new(left),
                    Box::new(right),
                )));
            }
            let Some(node) = self.gobble_token()? else {
                return self.error(&cat(&[&t("Expected expression after "), &cur_biop]));
            };
            stack.push(Entry::Op(biop, prec, right_a));
            stack.push(Entry::Node(node));
        }
        let Some(Entry::Node(mut node)) = stack.pop() else {
            return Err(t("jsep: malformed stack"));
        };
        while stack.len() > 1 {
            let (Some(Entry::Op(op, _, _)), Some(Entry::Node(left))) = (stack.pop(), stack.pop())
            else {
                return Err(t("jsep: malformed stack"));
            };
            node = Node::Binary(op, Box::new(left), Box::new(node));
        }
        Ok(Some(node))
    }

    fn gobble_token(&mut self) -> Res<Option<Node>> {
        self.enter()?;
        let result = self.gobble_token_inner();
        self.depth -= 1;
        result
    }

    fn gobble_token_inner(&mut self) -> Res<Option<Node>> {
        self.gobble_spaces();
        let ch = self.code();
        if is_decimal_digit(ch) || ch == PERIOD {
            return self.gobble_numeric_literal().map(Some);
        }
        let node = if ch == SQUOTE || ch == DQUOTE {
            Some(self.gobble_string_literal()?)
        } else if ch == OBRACK {
            self.index += 1;
            self.gobble_arguments(CBRACK)?;
            Some(Node::Array)
        } else {
            let end = (self.index + MAX_UNOP_LEN).min(self.expr.len());
            let mut to_check: Text = self.expr[self.index..end].to_vec();
            while !to_check.is_empty() {
                if is_unary_op(&to_check)
                    && (!is_identifier_start(self.code())
                        || (self.index + to_check.len() < self.expr.len()
                            && !is_identifier_part(self.code_at(self.index + to_check.len()))))
                {
                    self.index += to_check.len();
                    let Some(argument) = self.gobble_token()? else {
                        return self.error(&t("missing unaryOp argument"));
                    };
                    return Ok(Some(Node::Unary(to_check, Box::new(argument))));
                }
                to_check.pop();
            }
            if is_identifier_start(ch) {
                let name = self.gobble_identifier()?;
                Some(match String::from_utf16(&name).as_deref() {
                    Ok("true" | "false" | "null") => Node::Literal(Lit::Other, name),
                    Ok("this") => Node::This,
                    _ => Node::Identifier(name),
                })
            } else if ch == OPAREN {
                self.gobble_group()?
            } else {
                None
            }
        };
        match node {
            None => Ok(None),
            Some(node) => self.gobble_token_property(node).map(Some),
        }
    }

    fn gobble_token_property(&mut self, mut node: Node) -> Res<Node> {
        self.gobble_spaces();
        let mut ch = self.code();
        while ch == PERIOD || ch == OBRACK || ch == OPAREN || ch == QUMARK {
            let mut optional = false;
            if ch == QUMARK {
                if self.code_at(self.index + 1) != PERIOD {
                    break;
                }
                optional = true;
                self.index += 2;
                self.gobble_spaces();
                ch = self.code();
            }
            self.index += 1;
            if ch == OBRACK {
                if self.gobble_expression()?.is_none() {
                    return self.error(&cat(&[&t("Unexpected \""), &self.char(), &t("\"")]));
                }
                self.gobble_spaces();
                if self.code() != CBRACK {
                    return self.error(&t("Unclosed ["));
                }
                self.index += 1;
                node = Node::Member;
            } else if ch == OPAREN {
                let args = self.gobble_arguments(CPAREN)?;
                node = Node::Call(Box::new(node), args.into_iter().flatten().collect());
            } else if ch == PERIOD || optional {
                if optional {
                    self.index -= 1;
                }
                self.gobble_spaces();
                self.gobble_identifier()?;
                node = Node::Member;
            }
            self.gobble_spaces();
            ch = self.code();
        }
        Ok(node)
    }

    fn gobble_numeric_literal(&mut self) -> Res<Node> {
        let mut number: Text = Vec::new();
        let take = |this: &mut Self, number: &mut Text| {
            number.push(this.expr[this.index]);
            this.index += 1;
        };
        while is_decimal_digit(self.code()) {
            take(self, &mut number);
        }
        if self.code() == PERIOD {
            take(self, &mut number);
            while is_decimal_digit(self.code()) {
                take(self, &mut number);
            }
        }
        let mut ch = self.code();
        if ch == 101 || ch == 69 {
            take(self, &mut number);
            ch = self.code();
            if ch == 43 || ch == 45 {
                take(self, &mut number);
            }
            while is_decimal_digit(self.code()) {
                take(self, &mut number);
            }
            if !is_decimal_digit(self.code_at(self.index - 1)) {
                return self.error(&cat(&[
                    &t("Expected exponent ("),
                    &number,
                    &self.char(),
                    &t(")"),
                ]));
            }
        }
        let ch_code = self.code();
        if is_identifier_start(ch_code) {
            return self.error(&cat(&[
                &t("Variable names cannot start with a number ("),
                &number,
                &self.char(),
                &t(")"),
            ]));
        } else if ch_code == PERIOD || (number.len() == 1 && number[0] == 46) {
            return self.error(&t("Unexpected period"));
        }
        Ok(Node::Literal(Lit::Num(parse_float(&number)), number))
    }

    fn gobble_string_literal(&mut self) -> Res<Node> {
        let start = self.index;
        let quote = self.code();
        self.index += 1;
        let mut text: Text = Vec::new();
        let mut closed = false;
        while self.index < self.expr.len() {
            let ch = self.code();
            self.index += 1;
            if ch == quote {
                closed = true;
                break;
            } else if ch == 92 {
                let escaped = self.code();
                self.index += 1;
                match u8::try_from(escaped) {
                    Ok(b'n') => text.push(10),
                    Ok(b'r') => text.push(13),
                    Ok(b't') => text.push(9),
                    Ok(b'b') => text.push(8),
                    Ok(b'f') => text.push(12),
                    Ok(b'v') => text.push(11),
                    _ => {
                        if let Ok(unit) = u16::try_from(escaped) {
                            text.push(unit);
                        }
                    }
                }
            } else if let Ok(unit) = u16::try_from(ch) {
                text.push(unit);
            }
        }
        if !closed {
            return self.error(&cat(&[&t("Unclosed quote after \""), &text, &t("\"")]));
        }
        let end = self.index.min(self.expr.len());
        Ok(Node::Literal(Lit::Other, self.expr[start..end].to_vec()))
    }

    fn gobble_identifier(&mut self) -> Res<Text> {
        let start = self.index;
        if is_identifier_start(self.code()) {
            self.index += 1;
        } else {
            return self.error(&cat(&[&t("Unexpected "), &self.char()]));
        }
        while self.index < self.expr.len() && is_identifier_part(self.code()) {
            self.index += 1;
        }
        Ok(self.expr[start..self.index].to_vec())
    }

    /// `gobbleArguments`: `None` stands for a hole in an array.
    fn gobble_arguments(&mut self, termination: i32) -> Res<Vec<Option<Node>>> {
        let mut args: Vec<Option<Node>> = Vec::new();
        let mut closed = false;
        let mut separator_count = 0usize;
        while self.index < self.expr.len() {
            self.gobble_spaces();
            let ch = self.code();
            if ch == termination {
                closed = true;
                self.index += 1;
                if termination == CPAREN && separator_count != 0 && separator_count >= args.len() {
                    return self.error(&cat(&[
                        &t("Unexpected token "),
                        &[u16::try_from(termination).unwrap_or(0)],
                    ]));
                }
                break;
            } else if ch == COMMA {
                self.index += 1;
                separator_count += 1;
                if separator_count != args.len() {
                    if termination == CPAREN {
                        return self.error(&t("Unexpected token ,"));
                    } else if termination == CBRACK {
                        while args.len() < separator_count {
                            args.push(None);
                        }
                    }
                }
            } else if args.len() != separator_count && separator_count != 0 {
                return self.error(&t("Expected comma"));
            } else {
                match self.gobble_expression()? {
                    Some(Node::Compound) | None => return self.error(&t("Expected comma")),
                    Some(node) => args.push(Some(node)),
                }
            }
        }
        if !closed {
            return self.error(&cat(&[
                &t("Expected "),
                &[u16::try_from(termination).unwrap_or(0)],
            ]));
        }
        Ok(args)
    }

    fn gobble_group(&mut self) -> Res<Option<Node>> {
        self.index += 1;
        let mut nodes = self.gobble_expressions(Some(CPAREN))?;
        if self.code() == CPAREN {
            self.index += 1;
            Ok(match nodes.len() {
                0 => None,
                1 => Some(nodes.remove(0)),
                _ => Some(Node::Sequence),
            })
        } else {
            self.error(&t("Unclosed ("))
        }
    }
}

/// `parseFloat` of the digits `gobbleNumericLiteral` collects: `NaN` when the mantissa has none.
fn parse_float(number: &[u16]) -> f64 {
    let text = String::from_utf16_lossy(number);
    let (mantissa, exponent) = match text.find(['e', 'E']) {
        Some(at) => (&text[..at], &text[at..]),
        None => (text.as_str(), ""),
    };
    let (int, frac) = mantissa.split_once('.').unwrap_or((mantissa, ""));
    if int.is_empty() && frac.is_empty() {
        return f64::NAN;
    }
    let int = if int.is_empty() { "0" } else { int };
    let frac = if frac.is_empty() { "0" } else { frac };
    format!("{int}.{frac}{exponent}")
        .parse()
        .unwrap_or(f64::NAN)
}

/// The name of a node the evaluator refuses.
fn describe_node(node: &Node) -> Text {
    t(match node {
        Node::Identifier(_) => "a name",
        Node::Member => "property access",
        Node::Array => "an array",
        Node::Compound => "more than one expression",
        Node::Conditional => "a conditional",
        Node::This => "this",
        Node::Sequence => "'SequenceExpression'",
        Node::Literal(..) => "'Literal'",
        Node::Unary(..) => "'UnaryExpression'",
        Node::Binary(..) => "'BinaryExpression'",
        Node::Call(..) => "'CallExpression'",
    })
}

fn describe_arity(minimum: usize, maximum: Option<usize>) -> String {
    match maximum {
        Some(maximum) if maximum == minimum => {
            format!("{minimum} argument{}", if minimum == 1 { "" } else { "s" })
        }
        None => format!("at least {minimum} argument(s)"),
        Some(maximum) => format!("{minimum} to {maximum} arguments"),
    }
}

/// `Math.min` of two numbers.
fn smaller(left: f64, right: f64) -> f64 {
    if left.is_nan() || right.is_nan() {
        f64::NAN
    } else if left == 0.0 && right == 0.0 {
        if left.is_sign_negative() { left } else { right }
    } else if left < right {
        left
    } else {
        right
    }
}

/// `Math.max` of two numbers.
fn larger(left: f64, right: f64) -> f64 {
    if left.is_nan() || right.is_nan() {
        f64::NAN
    } else if left == 0.0 && right == 0.0 {
        if left.is_sign_negative() { right } else { left }
    } else if left > right {
        left
    } else {
        right
    }
}

/// `base ** exponent`: `Math.pow`, which differs from `powf` for a base of one or minus one
/// and an infinite exponent.
fn power(base: f64, exponent: f64) -> f64 {
    if exponent.is_nan() || (base.abs() == 1.0 && exponent.is_infinite()) {
        f64::NAN
    } else {
        base.powf(exponent)
    }
}

fn call_function(callee: &Node, arguments: &[Node], depth: usize) -> Res<f64> {
    let Node::Identifier(name) = callee else {
        return Err(cat(&[&t("Cannot call "), &describe_node(callee)]));
    };
    let name = String::from_utf16_lossy(name);
    let (minimum, maximum) = match name.as_str() {
        "min" | "max" => (1, None),
        "floor" | "ceil" | "round" | "abs" | "sqrt" => (1, Some(1)),
        "pow" => (2, Some(2)),
        _ => {
            return Err(t(&format!(
                "Unknown function '{name}'; supported: {}",
                CALC_FUNCTIONS.join(", ")
            )));
        }
    };
    let mut args = Vec::with_capacity(arguments.len());
    for argument in arguments {
        args.push(evaluate_node(argument, depth + 1)?);
    }
    if args.len() < minimum || maximum.is_some_and(|m| args.len() > m) {
        return Err(t(&format!(
            "'{name}' takes {}, received {}",
            describe_arity(minimum, maximum),
            args.len()
        )));
    }
    Ok(match name.as_str() {
        "min" => args.iter().copied().reduce(smaller).unwrap_or(f64::NAN),
        "max" => args.iter().copied().reduce(larger).unwrap_or(f64::NAN),
        "floor" => args[0].floor(),
        "ceil" => args[0].ceil(),
        "round" => round(args[0]),
        "abs" => args[0].abs(),
        "sqrt" => args[0].sqrt(),
        _ => power(args[0], args[1]),
    })
}

fn evaluate_node(node: &Node, depth: usize) -> Res<f64> {
    if depth > MAX_DEPTH {
        return Err(t(STACK_OVERFLOW));
    }
    match node {
        Node::Literal(Lit::Num(value), _) => Ok(*value),
        Node::Literal(Lit::Other, raw) => Err(cat(&[&t("'"), raw, &t("' is not a number")])),
        Node::Unary(operator, argument) => match String::from_utf16_lossy(operator).as_str() {
            "-" => Ok(-evaluate_node(argument, depth + 1)?),
            "+" => evaluate_node(argument, depth + 1),
            _ => Err(cat(&[&t("Unsupported operator '"), operator, &t("'")])),
        },
        Node::Binary(operator, left, right) => {
            let name = String::from_utf16_lossy(operator);
            if !BINARY_OPERATORS.contains(&name.as_str()) {
                return Err(t(&format!(
                    "Unsupported operator '{name}'; supported: {}",
                    BINARY_OPERATORS.join(" ")
                )));
            }
            let left = evaluate_node(left, depth + 1)?;
            let right = evaluate_node(right, depth + 1)?;
            Ok(match name.as_str() {
                "+" => left + right,
                "-" => left - right,
                "*" => left * right,
                "/" => left / right,
                "%" => left % right,
                _ => power(left, right),
            })
        }
        Node::Call(callee, arguments) => call_function(callee, arguments, depth),
        other => Err(cat(&[
            &t("Expression uses "),
            &describe_node(other),
            &t(", which calc does not accept"),
        ])),
    }
}

/// `evaluateExpression`.
fn evaluate_expression(source: &[u16]) -> Res<f64> {
    if source
        .iter()
        .all(|u| char::from_u32(u32::from(*u)).is_some_and(js_value::ops::is_js_space))
    {
        return Err(t("Expression is empty"));
    }
    let mut parser = Jsep {
        expr: source.to_vec(),
        index: 0,
        depth: 0,
    };
    let tree = parser.parse()?;
    evaluate_node(&tree, 0)
}

/// `evalExpr`.
fn eval_expr(expr: &[u16]) -> V {
    let outcome = match evaluate_expression(expr) {
        Ok(result) if result.is_finite() => Ok(result),
        Ok(result) => Err(cat(&[
            &t("Produced "),
            &t(if result.is_nan() {
                "NaN"
            } else if result > 0.0 {
                "Infinity"
            } else {
                "-Infinity"
            }),
        ])),
        Err(message) => Err(message),
    };
    match outcome {
        Ok(result) => obj(vec![
            ("expr", V::Str(expr.to_vec())),
            ("result", V::Num(result)),
        ]),
        Err(message) => obj(vec![
            ("expr", V::Str(expr.to_vec())),
            ("error", V::Str(message)),
        ]),
    }
}

/// `expressionListSchema`: a JSON array of expressions.
fn expression_list() -> valibot::Schema {
    valibot::pipe(
        valibot::string(),
        [
            valibot::Item::Action(valibot::parse_json()),
            valibot::Item::Schema(valibot::array(valibot::string())),
        ],
    )
}

pub fn calc(_host: &mut Host<'_>, input: &JsValue) -> R<V> {
    let JsValue::Object(object) = input else {
        return Err("TypeError: calc takes an object".to_owned());
    };
    let Some(JsValue::String(expr)) = object.get("expr") else {
        return Err("TypeError: calc takes expr".to_owned());
    };
    let parsed = valibot::safe_parse(&expression_list(), JsValue::String(expr.clone()));
    if !parsed.success
        && parsed
            .issues
            .iter()
            .flatten()
            .any(|issue| issue.path.is_some())
    {
        return Ok(obj(vec![
            ("expr", V::Str(expr.clone())),
            (
                "error",
                V::Str(t("A JSON array of expressions must contain only strings")),
            ),
        ]));
    }
    let exprs: Vec<Text> = match (parsed.success, parsed.output) {
        (true, JsValue::Array(items)) => items
            .into_iter()
            .filter_map(|item| match item {
                JsValue::String(text) => Some(text),
                _ => None,
            })
            .collect(),
        _ => vec![expr.clone()],
    };
    if exprs.len() == 1 {
        return Ok(eval_expr(&exprs[0]));
    }
    Ok(obj(vec![(
        "results",
        V::Arr(exprs.iter().map(|e| eval_expr(e)).collect()),
    )]))
}
