//! `query_nodes` (`tools/read/query.ts`) over `queryByXPath` (`packages/core/src/xpath.ts`).
//!
//! The original hands the page to fontoxpath (XPath 3.1). Here the queries are read by a parser
//! for the subset below and evaluated over the same tree: a document node holding the page, each
//! layer an element named by its type, and the attributes `QUERYABLE_ATTRS` lists.
//!
//! In: `/` and `//` paths; the axes child, descendant, descendant-or-self, self, parent, ancestor,
//! ancestor-or-self, following-sibling, preceding-sibling and attribute, with the `@`, `.`, `..`
//! shorthands; name tests, `*`, `node()`, `text()`; predicates (a number is a position); `|`;
//! `or`, `and`; the general (`= != < <= > >=`) and value (`eq ne lt le gt ge`) comparisons;
//! `+ - * div mod` and unary signs; string and number literals; sequences; and the functions
//! `not true false boolean string number contains starts-with ends-with string-length
//! normalize-space lower-case upper-case concat substring count position last exists empty name
//! local-name`, with an optional `fn:` prefix. A comparison follows fontoxpath: an attribute's
//! text is cast to the other operand's type. The errors fontoxpath words itself that are kept:
//! the empty selector, an unbound variable, an unknown prefix, a failed cast, and a result that is
//! not nodes.
//!
//! Out, as `Unported: ...`: the messages of syntax errors (fontoxpath's come from a generated
//! parser), unknown functions and arities, `for` / `let` / `if` / `some` / `every`, maps, arrays,
//! `except` / `intersect` / `!` / `=>`, casts, regular expressions, the `xs:` / `map:` / `array:`
//! / `math:` namespaces, the axes `following` and `preceding`, and every function not listed.

use std::collections::HashMap;

use js_value::JsValue;
use scene_graph::scene::Graph;
use scene_graph::types::JsString;

use super::args;
use super::host::Host;
use crate::R;
use crate::e8::value::{self, V, obj, s};

/// `QUERYABLE_ATTRS`.
const ATTRIBUTES: [&str; 27] = [
    "id",
    "name",
    "width",
    "height",
    "x",
    "y",
    "visible",
    "opacity",
    "cornerRadius",
    "fontSize",
    "fontFamily",
    "fontWeight",
    "textDirection",
    "layoutMode",
    "layoutDirection",
    "itemSpacing",
    "paddingTop",
    "paddingBottom",
    "paddingLeft",
    "paddingRight",
    "strokeWeight",
    "rotation",
    "locked",
    "blendMode",
    "text",
    "lineHeight",
    "letterSpacing",
];

fn unported(what: &str) -> String {
    format!("Unported: XPath {what} (slice E10)")
}

/// A refusal fontoxpath words itself; the tool returns it as `{error}`.
enum Failure {
    /// The message `queryNodes` wraps in `XPath error: `.
    Query(String),
    Other(String),
}

type Q<T> = Result<T, Failure>;

fn out_of_subset<T>(what: &str) -> Q<T> {
    Err(Failure::Other(unported(what)))
}

const FN_NS: &str = "Q{http://www.w3.org/2005/xpath-functions}";

/// fontoxpath's `XPST0017` text: a function called with an arity its registry does not hold,
/// with the signatures it suggests for that name (the lists fontoxpath answers; an unregistered
/// name suggests nothing).
fn unknown_arity(name: &str, arity: usize) -> Failure {
    let signatures: &[&str] = match name {
        "not" => &["not (item()*)"],
        "count" => &[
            "count (item()*)",
            "round (xs:numeric?)",
            "round (xs:numeric?, xs:integer)",
        ],
        "contains" => &[
            "Q{http://www.w3.org/2005/xpath-functions/map}contains (map(*), xs:anyAtomicType)",
            "contains (xs:string?, xs:string?, xs:string?)",
            "contains (xs:string?, xs:string?)",
        ],
        "starts-with" => &[
            "starts-with (xs:string?, xs:string?)",
            "starts-with (xs:string?, xs:string?, xs:string)",
            "ends-with (xs:string?, xs:string?)",
            "ends-with (xs:string?, xs:string?, xs:string)",
        ],
        "translate" => &["translate (xs:string?, xs:string, xs:string)"],
        "name" => &[
            "name (node()?)",
            "name ()",
            "Q{http://www.w3.org/2001/XMLSchema}Name (xs:anyAtomicType?)",
        ],
        "local-name" => &["local-name (node()?)", "local-name ()"],
        "substring" => &[
            "substring (xs:string?, xs:double)",
            "substring (xs:string?, xs:double, xs:double)",
            "Q{http://www.w3.org/2001/XMLSchema}string (xs:anyAtomicType?)",
            "string (item()?)",
            "string ()",
        ],
        "concat" => &["concat (xs:anyAtomicType?, xs:anyAtomicType?, ...)"],
        "boolean" => &[
            "boolean (item()*)",
            "Q{http://www.w3.org/2001/XMLSchema}boolean (xs:anyAtomicType?)",
        ],
        _ => &[],
    };
    let suggestion = match signatures {
        [] => "No similar functions found.".to_owned(),
        [only] => format!("Did you mean \"{}\"?", signature_text(only)),
        [rest @ .., last] => {
            let listed: Vec<String> = rest
                .iter()
                .map(|signature| format!("\"{}\"", signature_text(signature)))
                .collect();
            format!(
                "Did you mean {} or \"{}\"?",
                listed.join(", "),
                signature_text(last)
            )
        }
    };
    let function = format!("{FN_NS}{name}");
    Failure::Query(format!(
        "XPST0017: Function {function} with arity of {arity} not registered. {suggestion}"
    ))
}

/// A signature the way fontoxpath writes it: the namespace URI in `Q{...}` form, one prefix
/// shared by every entry of the list.
fn signature_text(signature: &str) -> String {
    if signature.starts_with("Q{") {
        return signature.to_owned();
    }
    format!("{FN_NS}{signature}")
}

// ---------------------------------------------------------------- the tree

#[derive(Clone, PartialEq, Debug)]
enum Node {
    Doc,
    Element(JsString),
    Attribute(JsString, usize),
}

struct Tree<'g> {
    graph: &'g Graph,
    page: JsString,
    order: HashMap<JsString, usize>,
    parents: HashMap<JsString, Node>,
    attributes: HashMap<JsString, Vec<(&'static str, String)>>,
}

fn number_text(value: f64) -> String {
    emit::js::number_to_string(value)
}

fn lossy(text: &[u16]) -> String {
    String::from_utf16_lossy(text)
}

/// `String(value)` of an attribute value; `None` for what the original skips or cannot spell.
fn attribute_text(value: &V) -> Q<Option<String>> {
    Ok(match value {
        V::Undef | V::Null => None,
        V::Str(text) => Some(lossy(text)),
        V::Num(n) => Some(number_text(*n)),
        V::Bool(b) => Some(b.to_string()),
        _ => return out_of_subset("an attribute that is not text, a number or a boolean"),
    })
}

impl<'g> Tree<'g> {
    fn new(graph: &'g Graph, page: &JsString) -> Q<Self> {
        let mut tree = Tree {
            graph,
            page: page.clone(),
            order: HashMap::new(),
            parents: HashMap::new(),
            attributes: HashMap::new(),
        };
        let mut next = 0;
        tree.parents.insert(page.clone(), Node::Doc);
        tree.walk(page, &mut next);
        Ok(tree)
    }

    fn walk(&mut self, id: &JsString, next: &mut usize) {
        self.order.insert(id.clone(), *next);
        *next += 1;
        for child in self.children_ids(id) {
            self.parents
                .insert(child.clone(), Node::Element(id.clone()));
            self.walk(&child, next);
        }
    }

    fn children_ids(&self, id: &JsString) -> Vec<JsString> {
        self.graph
            .node(id)
            .and_then(|node| node.child_ids.value().cloned())
            .unwrap_or_default()
            .into_iter()
            .filter(|child| self.graph.node(child).is_some())
            .collect()
    }

    fn type_of(&self, id: &JsString) -> String {
        self.graph
            .node(id)
            .map(|node| crate::kind(node).to_owned())
            .unwrap_or_default()
    }

    /// `getAttrs(wrapped)`: the queryable attributes the layer has a value for.
    fn attributes_of(&mut self, id: &JsString) -> Q<Vec<(&'static str, String)>> {
        if let Some(found) = self.attributes.get(id) {
            return Ok(found.clone());
        }
        let Some(node) = self.graph.node(id) else {
            return Ok(Vec::new());
        };
        let fields = value::node_object(node);
        let font_size = match fields.get("fontSize") {
            V::Num(n) => n,
            _ => f64::NAN,
        };
        let length = |key: &str| -> Option<f64> {
            let length = fields.get(key);
            let amount = match length.get("value") {
                V::Num(n) => n,
                _ => return None,
            };
            match length.get("unit") {
                V::Str(unit) if lossy(&unit) == "PIXELS" => Some(amount),
                _ => Some(amount / 100.0 * font_size),
            }
        };
        let mut found = Vec::new();
        for name in ATTRIBUTES {
            let raw = match name {
                "lineHeight" | "letterSpacing" => match fields.get(name) {
                    V::Undef | V::Null => V::Undef,
                    _ => length(name).map_or(V::Undef, V::Num),
                },
                _ => fields.get(name),
            };
            if let Some(text) = attribute_text(&raw)? {
                found.push((name, text));
            }
        }
        self.attributes.insert(id.clone(), found.clone());
        Ok(found)
    }

    fn name_of(&self, node: &Node, tree_attrs: Option<&str>) -> Option<String> {
        match node {
            Node::Doc => Some("#document".to_owned()),
            Node::Element(id) => Some(self.type_of(id)),
            Node::Attribute(_, _) => tree_attrs.map(str::to_owned),
        }
    }

    fn children(&self, node: &Node) -> Vec<Node> {
        match node {
            Node::Doc => vec![Node::Element(self.page.clone())],
            Node::Element(id) => self
                .children_ids(id)
                .into_iter()
                .map(Node::Element)
                .collect(),
            Node::Attribute(..) => Vec::new(),
        }
    }

    fn parent(&self, node: &Node) -> Option<Node> {
        match node {
            Node::Doc => None,
            Node::Element(id) => self.parents.get(id).cloned(),
            Node::Attribute(id, _) => Some(Node::Element(id.clone())),
        }
    }

    /// Document order: the document, an element before its attributes, then its children.
    fn position(&self, node: &Node) -> (usize, usize) {
        match node {
            Node::Doc => (0, 0),
            Node::Element(id) => (self.order.get(id).map_or(usize::MAX, |o| o + 1), 0),
            Node::Attribute(id, index) => {
                (self.order.get(id).map_or(usize::MAX, |o| o + 1), index + 1)
            }
        }
    }

    fn descendants(&self, node: &Node, out: &mut Vec<Node>) {
        for child in self.children(node) {
            out.push(child.clone());
            self.descendants(&child, out);
        }
    }

    fn sorted(&self, mut nodes: Vec<Node>) -> Vec<Node> {
        nodes.sort_by_key(|node| self.position(node));
        nodes.dedup();
        nodes
    }
}

// ---------------------------------------------------------------- the language

#[derive(Clone, Debug, PartialEq)]
enum Tok {
    Name(String),
    Str(String),
    Num(f64),
    Var(String),
    Sym(&'static str),
}

fn is_name_start(c: char) -> bool {
    c.is_ascii_alphabetic() || c == '_'
}

fn is_name_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.')
}

fn lex(source: &str) -> Q<Vec<Tok>> {
    let chars: Vec<char> = source.chars().collect();
    let mut tokens = Vec::new();
    let mut at = 0;
    while at < chars.len() {
        let c = chars[at];
        if matches!(c, ' ' | '\t' | '\n' | '\r') {
            at += 1;
        } else if c == '"' || c == '\'' {
            let mut text = String::new();
            at += 1;
            loop {
                match chars.get(at) {
                    None => return out_of_subset("syntax"),
                    Some(&q) if q == c => {
                        if chars.get(at + 1) == Some(&c) {
                            text.push(c);
                            at += 2;
                        } else {
                            at += 1;
                            break;
                        }
                    }
                    Some(&other) => {
                        text.push(other);
                        at += 1;
                    }
                }
            }
            tokens.push(Tok::Str(text));
        } else if c.is_ascii_digit()
            || (c == '.' && chars.get(at + 1).is_some_and(char::is_ascii_digit))
        {
            let start = at;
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
            let text: String = chars[start..at].iter().collect();
            match text.parse::<f64>() {
                Ok(n) => tokens.push(Tok::Num(n)),
                Err(_) => return out_of_subset("syntax"),
            }
            if chars.get(at).is_some_and(|c| is_name_start(*c)) {
                return out_of_subset("syntax");
            }
        } else if is_name_start(c) {
            let start = at;
            while chars.get(at).is_some_and(|c| is_name_char(*c)) {
                at += 1;
            }
            // A trailing `-` or `.` belongs to what follows, as in `a-1`; names here never do.
            let name: String = chars[start..at].iter().collect();
            if chars.get(at) == Some(&':') && chars.get(at + 1) != Some(&':') {
                let local_start = at + 1;
                let mut end = local_start;
                while chars.get(end).is_some_and(|c| is_name_char(*c)) {
                    end += 1;
                }
                if end == local_start || !chars.get(local_start).is_some_and(|c| is_name_start(*c))
                {
                    return out_of_subset("syntax");
                }
                if name == "fn" && chars.get(end) == Some(&'(') {
                    tokens.push(Tok::Name(chars[local_start..end].iter().collect()));
                    at = end;
                    continue;
                }
                if matches!(
                    name.as_str(),
                    "fn" | "xs" | "math" | "map" | "array" | "err" | "xml" | "local"
                ) {
                    return out_of_subset("namespaces");
                }
                return Err(Failure::Query(format!(
                    "XPST0081: The prefix {name} could not be resolved."
                )));
            }
            tokens.push(Tok::Name(name));
        } else {
            let two: String = chars[at..(at + 2).min(chars.len())].iter().collect();
            let sym = match two.as_str() {
                "//" => Some("//"),
                "::" => Some("::"),
                ".." => Some(".."),
                "!=" => Some("!="),
                "<=" => Some("<="),
                ">=" => Some(">="),
                _ => None,
            };
            if let Some(sym) = sym {
                tokens.push(Tok::Sym(sym));
                at += 2;
                continue;
            }
            let sym = match c {
                '/' => "/",
                '[' => "[",
                ']' => "]",
                '(' => "(",
                ')' => ")",
                '@' => "@",
                ',' => ",",
                '$' => {
                    let start = at + 1;
                    let mut end = start;
                    while chars.get(end).is_some_and(|c| is_name_char(*c)) {
                        end += 1;
                    }
                    if end == start || !is_name_start(chars[start]) {
                        return out_of_subset("syntax");
                    }
                    tokens.push(Tok::Var(chars[start..end].iter().collect()));
                    at = end;
                    continue;
                }
                '|' => "|",
                '=' => "=",
                '<' => "<",
                '>' => ">",
                '+' => "+",
                '-' => "-",
                '*' => "*",
                '.' => ".",
                _ => return out_of_subset("syntax"),
            };
            tokens.push(Tok::Sym(sym));
            at += 1;
        }
    }
    Ok(tokens)
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Axis {
    Child,
    Descendant,
    DescendantOrSelf,
    Self_,
    Parent,
    Ancestor,
    AncestorOrSelf,
    FollowingSibling,
    PrecedingSibling,
    Attribute,
}

#[derive(Clone, Debug)]
enum Test {
    Name(String),
    Any,
    AnyKind,
    Text,
}

#[derive(Clone, Debug)]
enum Expr {
    Num(f64),
    Str(String),
    Path { absolute: bool, steps: Vec<Step> },
    Call(String, Vec<Expr>),
    Or(Box<Expr>, Box<Expr>),
    And(Box<Expr>, Box<Expr>),
    General(&'static str, Box<Expr>, Box<Expr>),
    Value(&'static str, Box<Expr>, Box<Expr>),
    Arith(char, Box<Expr>, Box<Expr>),
    Negate(Box<Expr>),
    Union(Box<Expr>, Box<Expr>),
    Sequence(Vec<Expr>),
}

#[derive(Clone, Debug)]
struct Step {
    /// `Some` for an axis step; `None` for a primary expression step.
    axis: Option<(Axis, Test)>,
    primary: Option<Box<Expr>>,
    predicates: Vec<Expr>,
}

struct Parser {
    tokens: Vec<Tok>,
    at: usize,
}

impl Parser {
    fn peek(&self) -> Option<&Tok> {
        self.tokens.get(self.at)
    }

    fn peek_at(&self, offset: usize) -> Option<&Tok> {
        self.tokens.get(self.at + offset)
    }

    fn sym(&mut self, sym: &str) -> bool {
        if matches!(self.peek(), Some(Tok::Sym(s)) if *s == sym) {
            self.at += 1;
            true
        } else {
            false
        }
    }

    fn word(&mut self, word: &str) -> bool {
        if matches!(self.peek(), Some(Tok::Name(n)) if n == word) {
            self.at += 1;
            true
        } else {
            false
        }
    }

    fn expect(&mut self, sym: &str) -> Q<()> {
        if self.sym(sym) {
            Ok(())
        } else {
            out_of_subset("syntax")
        }
    }

    fn expression(&mut self) -> Q<Expr> {
        let first = self.or()?;
        if matches!(self.peek(), Some(Tok::Sym(","))) {
            let mut items = vec![first];
            while self.sym(",") {
                items.push(self.or()?);
            }
            return Ok(Expr::Sequence(items));
        }
        Ok(first)
    }

    fn or(&mut self) -> Q<Expr> {
        let mut left = self.and()?;
        while self.word("or") {
            left = Expr::Or(Box::new(left), Box::new(self.and()?));
        }
        Ok(left)
    }

    fn and(&mut self) -> Q<Expr> {
        let mut left = self.comparison()?;
        while self.word("and") {
            left = Expr::And(Box::new(left), Box::new(self.comparison()?));
        }
        Ok(left)
    }

    fn comparison(&mut self) -> Q<Expr> {
        let left = self.additive()?;
        for op in ["=", "!=", "<=", ">=", "<", ">"] {
            if self.sym(op) {
                return Ok(Expr::General(
                    op,
                    Box::new(left),
                    Box::new(self.additive()?),
                ));
            }
        }
        for op in ["eq", "ne", "lt", "le", "gt", "ge"] {
            if self.word(op) {
                return Ok(Expr::Value(op, Box::new(left), Box::new(self.additive()?)));
            }
        }
        Ok(left)
    }

    fn additive(&mut self) -> Q<Expr> {
        let mut left = self.multiplicative()?;
        loop {
            let op = if self.sym("+") {
                '+'
            } else if self.sym("-") {
                '-'
            } else {
                return Ok(left);
            };
            left = Expr::Arith(op, Box::new(left), Box::new(self.multiplicative()?));
        }
    }

    fn multiplicative(&mut self) -> Q<Expr> {
        let mut left = self.unary()?;
        loop {
            let op = if self.sym("*") {
                '*'
            } else if self.word("div") {
                '/'
            } else if self.word("mod") {
                '%'
            } else {
                return Ok(left);
            };
            left = Expr::Arith(op, Box::new(left), Box::new(self.unary()?));
        }
    }

    fn unary(&mut self) -> Q<Expr> {
        if self.sym("-") {
            return Ok(Expr::Negate(Box::new(self.unary()?)));
        }
        if self.sym("+") {
            return self.unary();
        }
        self.union()
    }

    fn union(&mut self) -> Q<Expr> {
        let mut left = self.path()?;
        while self.sym("|") || self.word("union") {
            left = Expr::Union(Box::new(left), Box::new(self.path()?));
        }
        Ok(left)
    }

    fn path(&mut self) -> Q<Expr> {
        let mut steps = Vec::new();
        let absolute;
        if self.sym("//") {
            absolute = true;
            steps.push(descendant_or_self_step());
        } else if self.sym("/") {
            absolute = true;
            if !self.starts_step() {
                return Ok(Expr::Path { absolute, steps });
            }
        } else {
            absolute = false;
        }
        steps.push(self.step()?);
        loop {
            if self.sym("//") {
                steps.push(descendant_or_self_step());
            } else if !self.sym("/") {
                break;
            }
            steps.push(self.step()?);
        }
        if !absolute
            && steps.len() == 1
            && steps[0].axis.is_none()
            && steps[0].predicates.is_empty()
            && let Some(primary) = steps[0].primary.clone()
        {
            return Ok(*primary);
        }
        Ok(Expr::Path { absolute, steps })
    }

    fn starts_step(&self) -> bool {
        matches!(
            self.peek(),
            Some(
                Tok::Name(_)
                    | Tok::Str(_)
                    | Tok::Num(_)
                    | Tok::Var(_)
                    | Tok::Sym("@" | "." | ".." | "*" | "(")
            )
        ) && !matches!(self.peek(), Some(Tok::Name(n)) if matches!(n.as_str(), "and" | "or" | "div" | "mod" | "eq" | "ne" | "lt" | "le" | "gt" | "ge" | "union"))
    }

    fn step(&mut self) -> Q<Step> {
        let mut axis_step = None;
        let mut primary = None;
        match self.peek().cloned() {
            Some(Tok::Sym("@")) => {
                self.at += 1;
                axis_step = Some((Axis::Attribute, self.node_test()?));
            }
            Some(Tok::Sym(".")) => {
                self.at += 1;
                axis_step = Some((Axis::Self_, Test::AnyKind));
            }
            Some(Tok::Sym("..")) => {
                self.at += 1;
                axis_step = Some((Axis::Parent, Test::AnyKind));
            }
            Some(Tok::Sym("*")) => {
                self.at += 1;
                axis_step = Some((Axis::Child, Test::Any));
            }
            Some(Tok::Var(name)) => {
                return Err(Failure::Query(format!(
                    "XPST0008, The variable {name} is not in scope."
                )));
            }
            Some(Tok::Num(n)) => {
                self.at += 1;
                primary = Some(Box::new(Expr::Num(n)));
            }
            Some(Tok::Str(text)) => {
                self.at += 1;
                primary = Some(Box::new(Expr::Str(text)));
            }
            Some(Tok::Sym("(")) => {
                self.at += 1;
                if self.sym(")") {
                    primary = Some(Box::new(Expr::Sequence(Vec::new())));
                } else {
                    let inner = self.expression()?;
                    self.expect(")")?;
                    primary = Some(Box::new(match inner {
                        Expr::Sequence(items) => Expr::Sequence(items),
                        other => Expr::Sequence(vec![other]),
                    }));
                }
            }
            Some(Tok::Name(name)) => {
                if matches!(self.peek_at(1), Some(Tok::Sym("::"))) {
                    let axis = match name.as_str() {
                        "child" => Axis::Child,
                        "descendant" => Axis::Descendant,
                        "descendant-or-self" => Axis::DescendantOrSelf,
                        "self" => Axis::Self_,
                        "parent" => Axis::Parent,
                        "ancestor" => Axis::Ancestor,
                        "ancestor-or-self" => Axis::AncestorOrSelf,
                        "following-sibling" => Axis::FollowingSibling,
                        "preceding-sibling" => Axis::PrecedingSibling,
                        "attribute" => Axis::Attribute,
                        _ => return out_of_subset("axes"),
                    };
                    self.at += 2;
                    axis_step = Some((axis, self.node_test()?));
                } else if matches!(self.peek_at(1), Some(Tok::Sym("("))) {
                    if matches!(name.as_str(), "node" | "text") {
                        axis_step = Some((Axis::Child, self.node_test()?));
                    } else {
                        self.at += 2;
                        let mut arguments = Vec::new();
                        if !self.sym(")") {
                            loop {
                                arguments.push(self.or()?);
                                if self.sym(")") {
                                    break;
                                }
                                self.expect(",")?;
                            }
                        }
                        primary = Some(Box::new(Expr::Call(name, arguments)));
                    }
                } else {
                    axis_step = Some((Axis::Child, self.node_test()?));
                }
            }
            _ => return out_of_subset("syntax"),
        }
        let mut predicates = Vec::new();
        while self.sym("[") {
            predicates.push(self.expression()?);
            self.expect("]")?;
        }
        Ok(Step {
            axis: axis_step,
            primary,
            predicates,
        })
    }

    fn node_test(&mut self) -> Q<Test> {
        match self.peek().cloned() {
            Some(Tok::Sym("*")) => {
                self.at += 1;
                Ok(Test::Any)
            }
            Some(Tok::Name(name)) => {
                self.at += 1;
                if matches!(name.as_str(), "node" | "text") && self.sym("(") {
                    self.expect(")")?;
                    return Ok(if name == "node" {
                        Test::AnyKind
                    } else {
                        Test::Text
                    });
                }
                if self.sym("(") {
                    return out_of_subset("kind tests");
                }
                Ok(Test::Name(name))
            }
            _ => out_of_subset("syntax"),
        }
    }
}

fn descendant_or_self_step() -> Step {
    Step {
        axis: Some((Axis::DescendantOrSelf, Test::AnyKind)),
        primary: None,
        predicates: Vec::new(),
    }
}

// ---------------------------------------------------------------- evaluation

#[derive(Clone, Debug)]
enum Item {
    Node(Node),
    Str(String),
    Num(f64),
    Bool(bool),
}

#[derive(Clone, Debug)]
enum Atom {
    /// An attribute's value, or a string.
    Untyped(String),
    Str(String),
    Num(f64),
    Bool(bool),
}

struct Focus {
    item: Option<Item>,
    position: usize,
    size: usize,
}

struct Eval<'t, 'g> {
    tree: &'t mut Tree<'g>,
}

/// `xs:double` of a lexical string, as a cast of an untyped value does.
fn cast_double(text: &str) -> Option<f64> {
    let trimmed = text.trim_matches([' ', '\t', '\n', '\r']);
    match trimmed {
        "INF" | "+INF" => return Some(f64::INFINITY),
        "-INF" => return Some(f64::NEG_INFINITY),
        "NaN" => return Some(f64::NAN),
        _ => {}
    }
    let body = trimmed.strip_prefix(['+', '-']).unwrap_or(trimmed);
    let (mantissa, exponent) = match body.find(['e', 'E']) {
        Some(at) => (&body[..at], Some(&body[at + 1..])),
        None => (body, None),
    };
    let digits = |part: &str| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit());
    let mantissa_ok = match mantissa.split_once('.') {
        Some((whole, fraction)) => {
            (digits(whole) || whole.is_empty())
                && (digits(fraction) || fraction.is_empty())
                && !(whole.is_empty() && fraction.is_empty())
        }
        None => digits(mantissa),
    };
    let exponent_ok = exponent.is_none_or(|e| digits(e.strip_prefix(['+', '-']).unwrap_or(e)));
    if mantissa_ok && exponent_ok {
        trimmed.parse().ok()
    } else {
        None
    }
}

fn cast_failure<T>(text: &str) -> Q<T> {
    Err(Failure::Query(format!(
        "FORG0001: Cannot cast {text} to xs:double, pattern validation failed."
    )))
}

impl Eval<'_, '_> {
    fn atomize(&mut self, item: &Item) -> Q<Atom> {
        Ok(match item {
            Item::Str(text) => Atom::Str(text.clone()),
            Item::Num(n) => Atom::Num(*n),
            Item::Bool(b) => Atom::Bool(*b),
            // No layer holds a text node, so its string value is empty.
            Item::Node(Node::Doc | Node::Element(_)) => Atom::Untyped(String::new()),
            Item::Node(Node::Attribute(id, index)) => {
                let attributes = self.tree.attributes_of(id)?;
                Atom::Untyped(attributes[*index].1.clone())
            }
        })
    }

    fn string_of(&mut self, items: &[Item]) -> Q<String> {
        match items {
            [] => Ok(String::new()),
            [item] => Ok(match self.atomize(item)? {
                Atom::Untyped(text) | Atom::Str(text) => text,
                Atom::Num(n) => number_text(n),
                Atom::Bool(b) => b.to_string(),
            }),
            _ => out_of_subset("a sequence where one value is expected"),
        }
    }

    fn number_of(&mut self, items: &[Item]) -> Q<f64> {
        match items {
            [] => Ok(f64::NAN),
            [item] => match self.atomize(item)? {
                Atom::Num(n) => Ok(n),
                Atom::Untyped(text) => cast_double(&text).map_or_else(|| cast_failure(&text), Ok),
                Atom::Bool(b) => Ok(f64::from(u8::from(b))),
                Atom::Str(text) => cast_double(&text).map_or_else(|| cast_failure(&text), Ok),
            },
            _ => out_of_subset("a sequence where one value is expected"),
        }
    }

    fn truth(&mut self, items: &[Item]) -> Q<bool> {
        match items {
            [] => Ok(false),
            [Item::Node(_), ..] => Ok(true),
            [Item::Bool(b)] => Ok(*b),
            [Item::Str(text)] => Ok(!text.is_empty()),
            [Item::Num(n)] => Ok(*n != 0.0 && !n.is_nan()),
            _ => out_of_subset("the boolean value of a sequence"),
        }
    }

    fn compare_atoms(&mut self, op: &str, left: &Atom, right: &Atom) -> Q<bool> {
        let ordering = |order: Option<std::cmp::Ordering>, op: &str| -> bool {
            use std::cmp::Ordering::{Equal, Greater, Less};
            match (op, order) {
                ("!=", None) => true,
                (_, None) => false,
                ("=", Some(o)) => o == Equal,
                ("!=", Some(o)) => o != Equal,
                ("<", Some(o)) => o == Less,
                ("<=", Some(o)) => o != Greater,
                (">", Some(o)) => o == Greater,
                (">=", Some(o)) => o != Less,
                _ => false,
            }
        };
        match (left, right) {
            (Atom::Num(a), Atom::Num(b)) => Ok(ordering(a.partial_cmp(b), op)),
            (Atom::Num(a), Atom::Untyped(text)) => match cast_double(text) {
                Some(b) => Ok(ordering(a.partial_cmp(&b), op)),
                None => cast_failure(text),
            },
            (Atom::Untyped(text), Atom::Num(b)) => match cast_double(text) {
                Some(a) => Ok(ordering(a.partial_cmp(b), op)),
                None => cast_failure(text),
            },
            (Atom::Untyped(a) | Atom::Str(a), Atom::Untyped(b) | Atom::Str(b)) => {
                Ok(ordering(Some(a.cmp(b)), op))
            }
            (Atom::Bool(a), Atom::Bool(b)) => Ok(ordering(Some(a.cmp(b)), op)),
            (Atom::Untyped(text), Atom::Bool(b)) | (Atom::Bool(b), Atom::Untyped(text)) => {
                let parsed = match text.trim_matches([' ', '\t', '\n', '\r']) {
                    "true" | "1" => true,
                    "false" | "0" => false,
                    _ => {
                        return Err(Failure::Query(format!(
                            "FORG0001: Cannot cast {text} to xs:boolean, pattern validation failed."
                        )));
                    }
                };
                let order = if matches!(left, Atom::Bool(_)) {
                    Some(b.cmp(&parsed))
                } else {
                    Some(parsed.cmp(b))
                };
                Ok(ordering(order, op))
            }
            _ => out_of_subset("a comparison of values of different types"),
        }
    }

    fn general(&mut self, op: &str, left: &[Item], right: &[Item]) -> Q<bool> {
        let left: Vec<Atom> = left.iter().map(|i| self.atomize(i)).collect::<Q<_>>()?;
        let right: Vec<Atom> = right.iter().map(|i| self.atomize(i)).collect::<Q<_>>()?;
        for a in &left {
            for b in &right {
                if self.compare_atoms(op, a, b)? {
                    return Ok(true);
                }
            }
        }
        Ok(false)
    }

    fn eval(&mut self, expr: &Expr, focus: &Focus) -> Q<Vec<Item>> {
        Ok(match expr {
            Expr::Num(n) => vec![Item::Num(*n)],
            Expr::Str(text) => vec![Item::Str(text.clone())],
            Expr::Sequence(items) => {
                let mut out = Vec::new();
                for item in items {
                    out.extend(self.eval(item, focus)?);
                }
                out
            }
            Expr::Or(a, b) => {
                let left = self.eval(a, focus)?;
                if self.truth(&left)? {
                    vec![Item::Bool(true)]
                } else {
                    let right = self.eval(b, focus)?;
                    vec![Item::Bool(self.truth(&right)?)]
                }
            }
            Expr::And(a, b) => {
                let left = self.eval(a, focus)?;
                if !self.truth(&left)? {
                    vec![Item::Bool(false)]
                } else {
                    let right = self.eval(b, focus)?;
                    vec![Item::Bool(self.truth(&right)?)]
                }
            }
            Expr::General(op, a, b) => {
                let left = self.eval(a, focus)?;
                let right = self.eval(b, focus)?;
                vec![Item::Bool(self.general(op, &left, &right)?)]
            }
            Expr::Value(op, a, b) => {
                let left = self.eval(a, focus)?;
                let right = self.eval(b, focus)?;
                if left.is_empty() || right.is_empty() {
                    return Ok(Vec::new());
                }
                if left.len() > 1 || right.len() > 1 {
                    return out_of_subset("a value comparison of sequences");
                }
                let symbol = match *op {
                    "eq" => "=",
                    "ne" => "!=",
                    "lt" => "<",
                    "le" => "<=",
                    "gt" => ">",
                    _ => ">=",
                };
                let (a, b) = (self.atomize(&left[0])?, self.atomize(&right[0])?);
                vec![Item::Bool(self.compare_atoms(symbol, &a, &b)?)]
            }
            Expr::Arith(op, a, b) => {
                let left = self.eval(a, focus)?;
                let right = self.eval(b, focus)?;
                if left.is_empty() || right.is_empty() {
                    return Ok(Vec::new());
                }
                let (x, y) = (self.number_of(&left)?, self.number_of(&right)?);
                vec![Item::Num(match op {
                    '+' => x + y,
                    '-' => x - y,
                    '*' => x * y,
                    '/' => x / y,
                    _ => x % y,
                })]
            }
            Expr::Negate(inner) => {
                let value = self.eval(inner, focus)?;
                if value.is_empty() {
                    return Ok(Vec::new());
                }
                vec![Item::Num(-self.number_of(&value)?)]
            }
            Expr::Union(a, b) => {
                let mut nodes = Vec::new();
                for side in [a, b] {
                    for item in self.eval(side, focus)? {
                        match item {
                            Item::Node(node) => nodes.push(node),
                            _ => return out_of_subset("a union of values that are not nodes"),
                        }
                    }
                }
                self.tree
                    .sorted(nodes)
                    .into_iter()
                    .map(Item::Node)
                    .collect()
            }
            Expr::Call(name, arguments) => self.call(name, arguments, focus)?,
            Expr::Path { absolute, steps } => self.path(*absolute, steps, focus)?,
        })
    }

    fn argument(&mut self, arguments: &[Expr], index: usize, focus: &Focus) -> Q<Vec<Item>> {
        match arguments.get(index) {
            Some(expr) => self.eval(expr, focus),
            None => Ok(focus.item.clone().into_iter().collect()),
        }
    }

    fn call(&mut self, name: &str, arguments: &[Expr], focus: &Focus) -> Q<Vec<Item>> {
        let count = arguments.len();
        let arity = |wanted: &[usize]| -> Q<()> {
            if wanted.contains(&count) {
                Ok(())
            } else {
                Err(unknown_arity(name, count))
            }
        };
        Ok(match name {
            "true" | "false" => {
                arity(&[0])?;
                vec![Item::Bool(name == "true")]
            }
            "not" => {
                arity(&[1])?;
                let value = self.eval(&arguments[0], focus)?;
                vec![Item::Bool(!self.truth(&value)?)]
            }
            "boolean" => {
                arity(&[1])?;
                let value = self.eval(&arguments[0], focus)?;
                vec![Item::Bool(self.truth(&value)?)]
            }
            "exists" | "empty" => {
                arity(&[1])?;
                let value = self.eval(&arguments[0], focus)?;
                vec![Item::Bool(value.is_empty() == (name == "empty"))]
            }
            "count" => {
                arity(&[1])?;
                vec![Item::Num(self.eval(&arguments[0], focus)?.len() as f64)]
            }
            "position" => {
                arity(&[0])?;
                vec![Item::Num(focus.position as f64)]
            }
            "last" => {
                arity(&[0])?;
                vec![Item::Num(focus.size as f64)]
            }
            "string" => {
                arity(&[0, 1])?;
                let value = self.argument(arguments, 0, focus)?;
                vec![Item::Str(self.string_of(&value)?)]
            }
            "number" => {
                arity(&[0, 1])?;
                let value = self.argument(arguments, 0, focus)?;
                let number = match value.as_slice() {
                    [] => f64::NAN,
                    _ => match self.number_of(&value) {
                        Ok(n) => n,
                        Err(Failure::Query(_)) => f64::NAN,
                        Err(other) => return Err(other),
                    },
                };
                vec![Item::Num(number)]
            }
            "contains" | "starts-with" | "ends-with" => {
                arity(&[2])?;
                let a = self.eval(&arguments[0], focus)?;
                let b = self.eval(&arguments[1], focus)?;
                let (a, b) = (self.string_of(&a)?, self.string_of(&b)?);
                vec![Item::Bool(match name {
                    "contains" => a.contains(&b),
                    "starts-with" => a.starts_with(&b),
                    _ => a.ends_with(&b),
                })]
            }
            "string-length" => {
                arity(&[0, 1])?;
                let value = self.argument(arguments, 0, focus)?;
                vec![Item::Num(self.string_of(&value)?.chars().count() as f64)]
            }
            "normalize-space" => {
                arity(&[0, 1])?;
                let value = self.argument(arguments, 0, focus)?;
                let text = self.string_of(&value)?;
                vec![Item::Str(
                    text.split([' ', '\t', '\n', '\r'])
                        .filter(|part| !part.is_empty())
                        .collect::<Vec<_>>()
                        .join(" "),
                )]
            }
            "lower-case" | "upper-case" => {
                arity(&[1])?;
                let value = self.eval(&arguments[0], focus)?;
                let text = self.string_of(&value)?;
                vec![Item::Str(if name == "lower-case" {
                    text.to_lowercase()
                } else {
                    text.to_uppercase()
                })]
            }
            "concat" => {
                if count < 2 {
                    return Err(unknown_arity(name, count));
                }
                let mut text = String::new();
                for argument in arguments {
                    let value = self.eval(argument, focus)?;
                    text.push_str(&self.string_of(&value)?);
                }
                vec![Item::Str(text)]
            }
            "name" | "local-name" => {
                arity(&[0, 1])?;
                let value = self.argument(arguments, 0, focus)?;
                let text = match value.as_slice() {
                    [Item::Node(node)] => match node {
                        Node::Doc => String::new(),
                        Node::Element(_) => self.tree.name_of(node, None).unwrap_or_default(),
                        Node::Attribute(id, index) => {
                            self.tree.attributes_of(id)?[*index].0.to_owned()
                        }
                    },
                    [] => String::new(),
                    _ => return out_of_subset("a name of something that is not a node"),
                };
                vec![Item::Str(text)]
            }
            "substring" => {
                arity(&[2, 3])?;
                let source = self.eval(&arguments[0], focus)?;
                let text = self.string_of(&source)?;
                let start = self.eval(&arguments[1], focus)?;
                let start = round_half_up(self.number_of(&start)?);
                let length = match arguments.get(2) {
                    Some(expr) => {
                        let value = self.eval(expr, focus)?;
                        round_half_up(self.number_of(&value)?)
                    }
                    None => f64::INFINITY,
                };
                let chars: Vec<char> = text.chars().collect();
                let end = start + length;
                let kept: String = chars
                    .iter()
                    .enumerate()
                    .filter(|(index, _)| {
                        let position = (*index + 1) as f64;
                        position >= start && position < end
                    })
                    .map(|(_, c)| *c)
                    .collect();
                vec![Item::Str(kept)]
            }
            _ => return Err(unknown_arity(name, count)),
        })
    }

    fn axis(&mut self, axis: Axis, from: &Node) -> Q<Vec<Node>> {
        let tree = &*self.tree;
        Ok(match axis {
            Axis::Child => tree.children(from),
            Axis::Descendant => {
                let mut out = Vec::new();
                tree.descendants(from, &mut out);
                out
            }
            Axis::DescendantOrSelf => {
                let mut out = vec![from.clone()];
                tree.descendants(from, &mut out);
                out
            }
            Axis::Self_ => vec![from.clone()],
            Axis::Parent => tree.parent(from).into_iter().collect(),
            Axis::Ancestor | Axis::AncestorOrSelf => {
                let mut out = Vec::new();
                if axis == Axis::AncestorOrSelf {
                    out.push(from.clone());
                }
                let mut current = tree.parent(from);
                while let Some(node) = current {
                    current = tree.parent(&node);
                    out.push(node);
                }
                out
            }
            Axis::FollowingSibling | Axis::PrecedingSibling => {
                let Some(parent) = tree.parent(from) else {
                    return Ok(Vec::new());
                };
                if matches!(from, Node::Attribute(..)) {
                    return Ok(Vec::new());
                }
                let siblings = tree.children(&parent);
                let at = siblings.iter().position(|n| n == from);
                match (at, axis) {
                    (Some(at), Axis::FollowingSibling) => siblings[at + 1..].to_vec(),
                    (Some(at), _) => siblings[..at].to_vec(),
                    (None, _) => Vec::new(),
                }
            }
            Axis::Attribute => match from {
                Node::Element(id) => {
                    let count = self.tree.attributes_of(id)?.len();
                    (0..count).map(|i| Node::Attribute(id.clone(), i)).collect()
                }
                _ => Vec::new(),
            },
        })
    }

    fn passes(&mut self, node: &Node, axis: Axis, test: &Test) -> Q<bool> {
        let principal_attribute = axis == Axis::Attribute;
        Ok(match test {
            Test::AnyKind => true,
            Test::Text => false,
            Test::Any => {
                if principal_attribute {
                    matches!(node, Node::Attribute(..))
                } else {
                    matches!(node, Node::Element(_))
                }
            }
            Test::Name(wanted) => match node {
                Node::Element(_) if !principal_attribute => {
                    self.tree.name_of(node, None).as_deref() == Some(wanted.as_str())
                }
                Node::Attribute(id, index) if principal_attribute => {
                    self.tree.attributes_of(id)?[*index].0 == wanted
                }
                _ => false,
            },
        })
    }

    fn apply_predicates(&mut self, items: Vec<Item>, predicates: &[Expr]) -> Q<Vec<Item>> {
        let mut items = items;
        for predicate in predicates {
            let size = items.len();
            let mut kept = Vec::new();
            for (index, item) in items.iter().enumerate() {
                let focus = Focus {
                    item: Some(item.clone()),
                    position: index + 1,
                    size,
                };
                let value = self.eval(predicate, &focus)?;
                let keep = match value.as_slice() {
                    // A number is a position test; the sequence `(1, 2)` filters like `(1)`,
                    // as fontoxpath does.
                    [Item::Num(n), ..] => *n == (index + 1) as f64,
                    _ => self.truth(&value)?,
                };
                if keep {
                    kept.push(item.clone());
                }
            }
            items = kept;
        }
        Ok(items)
    }

    fn path(&mut self, absolute: bool, steps: &[Step], focus: &Focus) -> Q<Vec<Item>> {
        let mut current: Vec<Item> = if absolute {
            vec![Item::Node(Node::Doc)]
        } else {
            match &focus.item {
                Some(item) => vec![item.clone()],
                None => return out_of_subset("a path with no context"),
            }
        };
        for step in steps {
            let mut next: Vec<Item> = Vec::new();
            for item in &current {
                match (&step.axis, &step.primary) {
                    (Some((axis, test)), _) => {
                        let Item::Node(from) = item else {
                            return out_of_subset("a path step on a value that is not a node");
                        };
                        let mut found = Vec::new();
                        for node in self.axis(*axis, from)? {
                            if self.passes(&node, *axis, test)? {
                                found.push(node);
                            }
                        }
                        let reverse = matches!(
                            axis,
                            Axis::Ancestor
                                | Axis::AncestorOrSelf
                                | Axis::Parent
                                | Axis::PrecedingSibling
                        );
                        let mut ordered: Vec<Item> = if reverse {
                            let mut nodes = self.tree.sorted(found);
                            nodes.reverse();
                            nodes.into_iter().map(Item::Node).collect()
                        } else {
                            self.tree
                                .sorted(found)
                                .into_iter()
                                .map(Item::Node)
                                .collect()
                        };
                        ordered = self.apply_predicates(ordered, &step.predicates)?;
                        next.extend(ordered);
                    }
                    (None, Some(primary)) => {
                        let inner = Focus {
                            item: Some(item.clone()),
                            position: 1,
                            size: 1,
                        };
                        let value = self.eval(primary, &inner)?;
                        next.extend(self.apply_predicates(value, &step.predicates)?);
                    }
                    _ => return out_of_subset("syntax"),
                }
            }
            if next.iter().all(|item| matches!(item, Item::Node(_))) && !next.is_empty() {
                let nodes = next
                    .into_iter()
                    .filter_map(|item| match item {
                        Item::Node(node) => Some(node),
                        _ => None,
                    })
                    .collect();
                next = self
                    .tree
                    .sorted(nodes)
                    .into_iter()
                    .map(Item::Node)
                    .collect();
            }
            current = next;
        }
        Ok(current)
    }
}

/// `fn:round` for `substring`: halves go up.
fn round_half_up(value: f64) -> f64 {
    (value + 0.5).floor()
}

fn parse(selector: &str) -> Q<Expr> {
    match parse_inner(selector) {
        Ok(expr) => Ok(expr),
        Err(Failure::Other(reason)) if reason == unported("syntax") => {
            Err(syntax_failure(selector))
        }
        Err(other) => Err(other),
    }
}

fn parse_inner(selector: &str) -> Q<Expr> {
    let tokens = lex(selector)?;
    if tokens.is_empty() {
        return out_of_subset("syntax");
    }
    let mut parser = Parser { tokens, at: 0 };
    let expr = parser.expression()?;
    if parser.at != parser.tokens.len() {
        return out_of_subset("syntax");
    }
    Ok(expr)
}

/// Whether `selector` parses whole, used to find the furthest complete prefix of a syntax error.
fn complete(selector: &str) -> bool {
    let Ok(tokens) = lex(selector) else {
        return false;
    };
    if tokens.is_empty() {
        return false;
    }
    let mut parser = Parser { tokens, at: 0 };
    match parser.expression() {
        Ok(_) => parser.at == parser.tokens.len(),
        Err(_) => false,
    }
}

/// fontoxpath's syntax-error text (`XPST0003`) for a selector the subset parser rejects: the
/// source line with a caret at the token the parse stalled on, the parser's expectation list, and
/// that token's position.
///
/// The expectation list fontoxpath prints where an expression starts (a statement position).
const EXPECTED_INPUT: &str = r#"module,for,let,some,every,switch,typeswitch,if,insert,delete,rename,replace,copy,-,+,validate,(#,.,[0-9]+,",',$,(,Q,[A-Z_a-z\xC0-\xD6\xD8-\xF6\xF8-\u02FF\u0370-\u037D\u037F-\u1FFF\u200C\u200D\u2070-\u218F\u2C00-\u2FEF\u3001-\uD7FF\uF900-\uFDCF\uFDF0-\uFFFD],[\uD800-\uDB7F],<,<!--,<?,document,element,attribute,namespace,text,comment,processing-instruction,function,map,[,array,``[,?,parent::,ancestor::,preceding-sibling::,preceding::,ancestor-or-self::,..,child::,descendant::,attribute::,self::,descendant-or-self::,following-sibling::,following::,document-node(,schema-element,schema-attribute(,processing-instruction(,processing-instruction(),comment(),text(),namespace-node(),node(),*:,*,/,//"#;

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
        if complete(&prefix) {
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
        Tok::Num(_) => {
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

fn is_operator(token: &Tok) -> bool {
    match token {
        Tok::Sym(sym) => matches!(
            *sym,
            "+" | "-" | "*" | "=" | "!=" | "<" | "<=" | ">" | ">=" | "|" | "," | "/"
        ),
        _ => false,
    }
}

/// The stalls fontoxpath words with an expectation list of its own instead of "end of input":
/// inside unbalanced parentheses, at a token that cannot start an expression, and right after an
/// operator inside a predicate (`//FRAME[@x=`), where peggy's caret sits at the token it wanted.
fn stalled_failure(selector: &str) -> Option<Failure> {
    if selector.is_empty() {
        return None;
    }
    let chars: Vec<char> = selector.chars().collect();
    if chars
        .iter()
        .all(|character| matches!(character, ' ' | '\t' | '\n' | '\r'))
    {
        return Some(message_at(selector, chars.len(), EXPECTED_INPUT));
    }
    let best = longest_complete(&chars);
    if best == 0 {
        // Nothing parsed whole: an unbalanced parenthesis left the parser where an expression
        // may start again, and peggy's furthest expectation is there.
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
            return Some(message_at(selector, chars.len(), EXPECTED_INPUT));
        }
        if let Some(index) = first_close {
            return Some(message_at(selector, index, EXPECTED_INPUT));
        }
    }
    if lex(selector).is_err() {
        // An unterminated string or an unrecognised character: the parser read to the end.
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
    if !matches!(rest_tokens.first()?, Tok::Sym("[")) {
        return None;
    }
    let mut offset = 0;
    let mut pending = false;
    let mut brackets = 0_i64;
    for token in &rest_tokens {
        offset = skip_space(&rest, offset);
        let start = offset;
        offset = advance(&rest, start, token)?;
        match token {
            Tok::Sym("[") => {
                brackets += 1;
                pending = false;
            }
            Tok::Sym("]") if brackets > 0 => {
                if pending {
                    return Some(message_at(selector, best + start, EXPECTED_OPERAND));
                }
                brackets -= 1;
            }
            _ if brackets == 0 => pending = false,
            _ if pending => {
                if is_operator(token) {
                    return Some(message_at(selector, best + start, EXPECTED_OPERAND));
                }
                pending = false;
            }
            _ => {
                if is_operator(token) && !matches!(token, Tok::Sym("*")) {
                    pending = true;
                }
            }
        }
    }
    pending.then(|| message_at(selector, chars.len(), EXPECTED_OPERAND))
}

fn syntax_failure(selector: &str) -> Failure {
    if let Some(failure) = stalled_failure(selector) {
        return failure;
    }
    let chars: Vec<char> = selector.chars().collect();
    let best = longest_complete(&chars);
    message_at(selector, best, "end of input")
}

/// `evaluateXPathToNodes(selector, document)`: the nodes, in document order.
fn evaluate(tree: &mut Tree<'_>, selector: &str, expr: &Expr) -> Q<Vec<Node>> {
    let focus = Focus {
        item: Some(Item::Node(Node::Doc)),
        position: 1,
        size: 1,
    };
    let items = Eval { tree }.eval(expr, &focus)?;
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
    Ok(tree.sorted(nodes))
}

fn query(graph: &Graph, selector: &str, page_name: &[u16], limit: f64) -> Q<Vec<JsString>> {
    let pages: Vec<JsString> = graph
        .get_pages(false)
        .into_iter()
        .filter(|id| {
            page_name.is_empty()
                || graph
                    .node(id)
                    .is_some_and(|n| n.name.value().is_some_and(|name| name.0 == page_name))
        })
        .collect();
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
    for page in &pages {
        let mut tree = Tree::new(graph, page)?;
        for node in evaluate(&mut tree, selector, &expr)? {
            if results.len() as f64 >= limit {
                break;
            }
            match node {
                Node::Element(id) => {
                    if tree.type_of(&id) != "CANVAS" {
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

/// The evaluator for the RPC's `query` command: node ids, or the error text the app would throw.
pub(crate) fn query_ids(
    g: &Graph,
    selector: &str,
    page_name: &[u16],
    limit: f64,
) -> Result<Vec<JsString>, String> {
    query(g, selector, page_name, limit).map_err(|failure| match failure {
        Failure::Query(message) | Failure::Other(message) => message,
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
    let found = query(host.g, &lossy(&selector), &wanted, limit);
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
        Err(Failure::Query(message)) => {
            let mut text = "XPath error: ".encode_utf16().collect::<Vec<u16>>();
            text.extend(message.encode_utf16());
            Ok(obj(vec![("error", V::Str(text))]))
        }
        Err(Failure::Other(message)) => Err(message),
    }
}
