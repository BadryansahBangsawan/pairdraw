//! Recursive-descent parser for the XPath 3.1 surface `query_nodes` reaches.

use super::Failure;
use super::ast::*;
use super::lexer::{NumKind, Tok, lex};

pub(crate) const FN_NS: &str = "http://www.w3.org/2005/xpath-functions";
pub(crate) const XS_NS: &str = "http://www.w3.org/2001/XMLSchema";
pub(crate) const MATH_NS: &str = "http://www.w3.org/2005/xpath-functions/math";
pub(crate) const MAP_NS: &str = "http://www.w3.org/2005/xpath-functions/map";
pub(crate) const ARRAY_NS: &str = "http://www.w3.org/2005/xpath-functions/array";
const ERR_NS: &str = "http://www.w3.org/2005/xqt-errors";
const LOCAL_NS: &str = "http://www.w3.org/2005/xquery-local-functions";
const FONTOXPATH_NS: &str = "http://fontoxml.com/fontoxpath";

pub(crate) fn prefix_ns(prefix: &str) -> Option<&'static str> {
    match prefix {
        "fn" => Some(FN_NS),
        "xs" => Some(XS_NS),
        "math" => Some(MATH_NS),
        "map" => Some(MAP_NS),
        "array" => Some(ARRAY_NS),
        "err" => Some(ERR_NS),
        "local" => Some(LOCAL_NS),
        "fontoxpath" => Some(FONTOXPATH_NS),
        _ => None,
    }
}

fn unresolved(prefix: &str) -> Failure {
    Failure::Query(format!(
        "XPST0081: The prefix {prefix} could not be resolved."
    ))
}

/// Splits a lexed name into prefix and local part.
fn split_name(name: &str) -> (Option<&str>, &str) {
    match name.split_once(':') {
        Some((prefix, local)) => (Some(prefix), local),
        None => (None, name),
    }
}

pub(crate) fn resolve_function(name: &str) -> Result<QName, Failure> {
    match split_name(name) {
        (None, local) => Ok(QName {
            ns: Some(FN_NS.to_owned()),
            prefix: String::new(),
            local: local.to_owned(),
        }),
        (Some(prefix), local) => match prefix_ns(prefix) {
            Some(ns) => Ok(QName {
                ns: Some(ns.to_owned()),
                prefix: prefix.to_owned(),
                local: local.to_owned(),
            }),
            None => Err(unresolved(prefix)),
        },
    }
}

fn kind_test_name(name: &str) -> bool {
    matches!(
        name,
        "node"
            | "text"
            | "comment"
            | "processing-instruction"
            | "element"
            | "attribute"
            | "document-node"
            | "namespace-node"
            | "schema-element"
            | "schema-attribute"
    )
}

fn xquery_only(what: &str) -> Failure {
    let _ = what;
    Failure::Query(
        "XPST0003: Use of XQuery functionality is not allowed in XPath context".to_owned(),
    )
}

fn refused(what: &str) -> Failure {
    Failure::Query(format!("No selector counterpart for: {what}."))
}

struct Parser {
    tokens: Vec<Tok>,
    at: usize,
    /// `fontoxpath:evaluate` parses its source as XQuery: `switch` and `typeswitch` are allowed,
    /// where the entry point's XPath language refuses them.
    xquery: bool,
}

type Q<T> = Result<T, Failure>;

impl Parser {
    fn peek(&self) -> Option<&Tok> {
        self.tokens.get(self.at)
    }

    fn peek_at(&self, offset: usize) -> Option<&Tok> {
        self.tokens.get(self.at + offset)
    }

    fn sym(&mut self, sym: &str) -> bool {
        if self.peek().is_some_and(|t| t.is_sym(sym)) {
            self.at += 1;
            true
        } else {
            false
        }
    }

    fn word(&mut self, word: &str) -> bool {
        if self.peek().and_then(Tok::name) == Some(word) {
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
            Err(Failure::Syntax)
        }
    }

    fn expect_word(&mut self, word: &str) -> Q<()> {
        if self.word(word) {
            Ok(())
        } else {
            Err(Failure::Syntax)
        }
    }

    fn at_end(&self) -> bool {
        self.at >= self.tokens.len()
    }

    // ------------------------------------------------------------ expressions

    fn expression(&mut self) -> Q<Expr> {
        let first = self.expr_single()?;
        if !self.sym(",") {
            return Ok(first);
        }
        let mut items = vec![first];
        loop {
            items.push(self.expr_single()?);
            if !self.sym(",") {
                break;
            }
        }
        Ok(Expr::Sequence(items))
    }

    fn expr_single(&mut self) -> Q<Expr> {
        match self.peek().and_then(Tok::name) {
            Some("for") if matches!(self.peek_at(1), Some(Tok::Var(_))) => self.for_expr(),
            Some("let") if matches!(self.peek_at(1), Some(Tok::Var(_))) => self.let_expr(),
            Some("some") if matches!(self.peek_at(1), Some(Tok::Var(_))) => self.quantified(false),
            Some("every") if matches!(self.peek_at(1), Some(Tok::Var(_))) => self.quantified(true),
            Some("if") if matches!(self.peek_at(1), Some(Tok::Sym("("))) => self.if_expr(),
            Some("switch") if matches!(self.peek_at(1), Some(Tok::Sym("("))) => {
                if self.xquery {
                    self.switch_expr()
                } else if self.tokens[self.at..]
                    .iter()
                    .any(|token| token.name() == Some("case"))
                {
                    Err(xquery_only("switch"))
                } else {
                    Err(Failure::Syntax)
                }
            }
            Some("typeswitch") if matches!(self.peek_at(1), Some(Tok::Sym("("))) => {
                if self.tokens[self.at..]
                    .iter()
                    .any(|token| token.name() == Some("case"))
                {
                    Err(xquery_only("typeswitch"))
                } else {
                    Err(Failure::Syntax)
                }
            }
            _ => self.or_expr(),
        }
    }

    /// `SwitchExpr ::= "switch" "(" Expr ")" SwitchCaseClause+ "default" "return" ExprSingle`
    /// (`SwitchCaseClause ::= ("case" SwitchCaseOperand)+ "return" ExprSingle`), XQuery only.
    fn switch_expr(&mut self) -> Q<Expr> {
        self.expect_word("switch")?;
        self.expect("(")?;
        let operand = self.expression()?;
        self.expect(")")?;
        let mut cases = Vec::new();
        while self.word("case") {
            let mut operands = vec![self.expr_single()?];
            while self.word("case") {
                operands.push(self.expr_single()?);
            }
            self.expect_word("return")?;
            cases.push((operands, self.expr_single()?));
        }
        self.expect_word("default")?;
        self.expect_word("return")?;
        let default = self.expr_single()?;
        Ok(Expr::Switch {
            operand: Box::new(operand),
            cases,
            default: Box::new(default),
        })
    }

    fn for_expr(&mut self) -> Q<Expr> {
        self.expect_word("for")?;
        let mut binds = Vec::new();
        loop {
            let name = match self.peek() {
                Some(Tok::Var(name)) => name.clone(),
                _ => return Err(Failure::Syntax),
            };
            self.at += 1;
            self.expect_word("in")?;
            let expr = self.expr_single()?;
            binds.push(VarBind { name, expr });
            if !self.sym(",") {
                break;
            }
        }
        self.expect_word("return")?;
        let body = self.expr_single()?;
        Ok(Expr::For {
            binds,
            body: Box::new(body),
        })
    }

    fn let_expr(&mut self) -> Q<Expr> {
        self.expect_word("let")?;
        let mut binds = Vec::new();
        loop {
            let name = match self.peek() {
                Some(Tok::Var(name)) => name.clone(),
                _ => return Err(Failure::Syntax),
            };
            self.at += 1;
            self.expect(":=")?;
            let expr = self.expr_single()?;
            binds.push(VarBind { name, expr });
            if !self.sym(",") {
                break;
            }
        }
        self.expect_word("return")?;
        let body = self.expr_single()?;
        Ok(Expr::Let {
            binds,
            body: Box::new(body),
        })
    }

    fn quantified(&mut self, every: bool) -> Q<Expr> {
        self.at += 1;
        let mut binds = Vec::new();
        loop {
            let name = match self.peek() {
                Some(Tok::Var(name)) => name.clone(),
                _ => return Err(Failure::Syntax),
            };
            self.at += 1;
            self.expect_word("in")?;
            let expr = self.expr_single()?;
            binds.push(VarBind { name, expr });
            if !self.sym(",") {
                break;
            }
        }
        self.expect_word("satisfies")?;
        let body = self.expr_single()?;
        Ok(Expr::Quantified {
            every,
            binds,
            body: Box::new(body),
        })
    }

    fn if_expr(&mut self) -> Q<Expr> {
        self.expect_word("if")?;
        self.expect("(")?;
        let condition = self.expression()?;
        self.expect(")")?;
        self.expect_word("then")?;
        let then = self.expr_single()?;
        self.expect_word("else")?;
        let otherwise = self.expr_single()?;
        Ok(Expr::If {
            condition: Box::new(condition),
            then: Box::new(then),
            otherwise: Box::new(otherwise),
        })
    }

    fn or_expr(&mut self) -> Q<Expr> {
        let mut left = self.and_expr()?;
        while self.word("or") {
            let right = self.and_expr()?;
            left = Expr::Binary {
                op: BinOp::Or,
                left: Box::new(left),
                right: Box::new(right),
            };
        }
        Ok(left)
    }

    fn and_expr(&mut self) -> Q<Expr> {
        let mut left = self.comparison()?;
        while self.word("and") {
            let right = self.comparison()?;
            left = Expr::Binary {
                op: BinOp::And,
                left: Box::new(left),
                right: Box::new(right),
            };
        }
        Ok(left)
    }

    fn comparison(&mut self) -> Q<Expr> {
        let left = self.string_concat()?;
        let op = match self.peek() {
            Some(Tok::Sym(sym)) => match *sym {
                "=" => Some(BinOp::General("=")),
                "!=" => Some(BinOp::General("!=")),
                "<" => Some(BinOp::General("<")),
                "<=" => Some(BinOp::General("<=")),
                ">" => Some(BinOp::General(">")),
                ">=" => Some(BinOp::General(">=")),
                "<<" => Some(BinOp::NodeCompare("<<")),
                ">>" => Some(BinOp::NodeCompare(">>")),
                _ => None,
            },
            Some(Tok::Name(name)) => match name.as_str() {
                "eq" => Some(BinOp::Value("eq")),
                "ne" => Some(BinOp::Value("ne")),
                "lt" => Some(BinOp::Value("lt")),
                "le" => Some(BinOp::Value("le")),
                "gt" => Some(BinOp::Value("gt")),
                "ge" => Some(BinOp::Value("ge")),
                "is" => Some(BinOp::NodeCompare("is")),
                _ => None,
            },
            _ => None,
        };
        match op {
            Some(op) => {
                self.at += 1;
                let right = self.string_concat()?;
                Ok(Expr::Binary {
                    op,
                    left: Box::new(left),
                    right: Box::new(right),
                })
            }
            None => Ok(left),
        }
    }

    fn string_concat(&mut self) -> Q<Expr> {
        let mut left = self.range()?;
        while self.sym("||") {
            let right = self.range()?;
            left = Expr::Binary {
                op: BinOp::Concat,
                left: Box::new(left),
                right: Box::new(right),
            };
        }
        Ok(left)
    }

    fn range(&mut self) -> Q<Expr> {
        let left = self.additive()?;
        if self.word("to") {
            let right = self.additive()?;
            return Ok(Expr::Binary {
                op: BinOp::Range,
                left: Box::new(left),
                right: Box::new(right),
            });
        }
        Ok(left)
    }

    fn additive(&mut self) -> Q<Expr> {
        let mut left = self.multiplicative()?;
        loop {
            let op = if self.sym("+") {
                "add"
            } else if self.sym("-") {
                "subtract"
            } else {
                return Ok(left);
            };
            let right = self.multiplicative()?;
            left = Expr::Binary {
                op: BinOp::Arith(op),
                left: Box::new(left),
                right: Box::new(right),
            };
        }
    }

    fn multiplicative(&mut self) -> Q<Expr> {
        let mut left = self.union_expr()?;
        loop {
            let op = if self.sym("*") {
                "multiply"
            } else if self.word("div") {
                "div"
            } else if self.word("idiv") {
                "idiv"
            } else if self.word("mod") {
                "mod"
            } else {
                return Ok(left);
            };
            let right = self.union_expr()?;
            left = Expr::Binary {
                op: BinOp::Arith(op),
                left: Box::new(left),
                right: Box::new(right),
            };
        }
    }

    fn union_expr(&mut self) -> Q<Expr> {
        let mut left = self.intersect_expr()?;
        loop {
            if self.sym("|") || self.word("union") {
                let right = self.intersect_expr()?;
                left = Expr::Binary {
                    op: BinOp::Union,
                    left: Box::new(left),
                    right: Box::new(right),
                };
            } else {
                return Ok(left);
            }
        }
    }

    fn intersect_expr(&mut self) -> Q<Expr> {
        let mut left = self.instance_of()?;
        loop {
            let op = if self.word("intersect") {
                BinOp::Intersect
            } else if self.word("except") {
                BinOp::Except
            } else {
                return Ok(left);
            };
            let right = self.instance_of()?;
            left = Expr::Binary {
                op,
                left: Box::new(left),
                right: Box::new(right),
            };
        }
    }

    fn instance_of(&mut self) -> Q<Expr> {
        let left = self.treat()?;
        if self.word("instance") {
            self.expect_word("of")?;
            let ty = self.sequence_type()?;
            return Ok(Expr::InstanceOf {
                expr: Box::new(left),
                ty,
            });
        }
        Ok(left)
    }

    fn treat(&mut self) -> Q<Expr> {
        let left = self.castable()?;
        if self.word("treat") {
            self.expect_word("as")?;
            let _ = self.sequence_type()?;
            return Err(refused("treatExpr"));
        }
        Ok(left)
    }

    fn castable(&mut self) -> Q<Expr> {
        let left = self.cast_expr()?;
        if self.word("castable") {
            self.expect_word("as")?;
            let ty = self.single_type()?;
            return Ok(Expr::Castable {
                expr: Box::new(left),
                ty,
            });
        }
        Ok(left)
    }

    fn cast_expr(&mut self) -> Q<Expr> {
        let left = self.arrow()?;
        if self.word("cast") {
            self.expect_word("as")?;
            let ty = self.single_type()?;
            return Ok(Expr::Cast {
                expr: Box::new(left),
                ty,
            });
        }
        Ok(left)
    }

    fn arrow(&mut self) -> Q<Expr> {
        let mut left = self.unary()?;
        while self.sym("=>") {
            let target = self.arrow_target()?;
            let args = self.argument_list()?;
            left = match target {
                ArrowTarget::Name(name) => Expr::Arrow {
                    left: Box::new(left),
                    name,
                    args,
                },
                ArrowTarget::Expr(callee) => Expr::ArrowDynamic {
                    left: Box::new(left),
                    callee: Box::new(callee),
                    args,
                },
            };
        }
        Ok(left)
    }

    fn arrow_target(&mut self) -> Q<ArrowTarget> {
        match self.peek().cloned() {
            Some(Tok::Name(name)) => {
                self.at += 1;
                Ok(ArrowTarget::Name(resolve_function(&name)?))
            }
            Some(Tok::BracedName { ns, local }) => {
                self.at += 1;
                Ok(ArrowTarget::Name(QName {
                    ns: Some(ns),
                    prefix: String::new(),
                    local,
                }))
            }
            Some(Tok::Sym("(")) => {
                self.at += 1;
                let expr = self.expression()?;
                self.expect(")")?;
                Ok(ArrowTarget::Expr(expr))
            }
            Some(Tok::Var(name)) => {
                self.at += 1;
                Ok(ArrowTarget::Expr(Expr::Var(name)))
            }
            _ => Err(Failure::Syntax),
        }
    }

    fn unary(&mut self) -> Q<Expr> {
        if self.sym("-") {
            return Ok(Expr::Unary {
                minus: true,
                operand: Box::new(self.unary()?),
            });
        }
        if self.sym("+") {
            return Ok(Expr::Unary {
                minus: false,
                operand: Box::new(self.unary()?),
            });
        }
        self.simple_map()
    }

    fn simple_map(&mut self) -> Q<Expr> {
        let mut left = self.path()?;
        while self.sym("!") {
            let right = self.path()?;
            left = Expr::Binary {
                op: BinOp::SimpleMap,
                left: Box::new(left),
                right: Box::new(right),
            };
        }
        Ok(left)
    }

    fn path(&mut self) -> Q<Expr> {
        let mut start = PathStart::Context;
        let mut steps = Vec::new();
        if self.sym("//") {
            start = PathStart::Root;
            steps.push(descendant_or_self());
            steps.push(self.step()?);
        } else if self.sym("/") {
            start = PathStart::Root;
            if !self.starts_step() {
                return Ok(Expr::Path { start, steps });
            }
            steps.push(self.step()?);
        } else if self.starts_axis_step() {
            steps.push(self.axis_step()?);
        } else {
            let first = self.postfix()?;
            steps.push(Step {
                kind: StepKind::Expr(first),
                predicates: Vec::new(),
            });
        }
        loop {
            if self.sym("//") {
                steps.push(descendant_or_self());
            } else if !self.sym("/") {
                break;
            }
            steps.push(self.step()?);
        }
        if steps.len() == 1
            && matches!(start, PathStart::Context)
            && steps[0].predicates.is_empty()
            && let StepKind::Expr(expr) = &steps[0].kind
        {
            return Ok(expr.clone());
        }
        Ok(Expr::Path { start, steps })
    }

    fn starts_step(&self) -> bool {
        matches!(
            self.peek(),
            Some(Tok::Name(_) | Tok::BracedName { .. } | Tok::Str(_) | Tok::Num(..) | Tok::Var(_))
                | Some(Tok::Sym("@" | ".." | "*" | "(" | "?" | "[" | "."))
        )
    }

    fn starts_axis_step(&self) -> bool {
        match self.peek() {
            Some(Tok::Sym("@" | ".." | "*")) => true,
            Some(Tok::BracedName { .. }) => true,
            Some(Tok::Name(name)) => {
                if matches!(
                    name.as_str(),
                    "insert" | "delete" | "rename" | "replace" | "copy" | "validate"
                ) {
                    return false;
                }
                if matches!(
                    name.as_str(),
                    "element"
                        | "attribute"
                        | "text"
                        | "document"
                        | "comment"
                        | "processing-instruction"
                        | "namespace"
                ) && self.starts_constructor()
                {
                    return false;
                }
                match self.peek_at(1) {
                    Some(Tok::Sym("::")) => true,
                    Some(Tok::Sym("(")) => kind_test_name(name),
                    Some(Tok::Sym("{")) => false,
                    Some(Tok::Sym("#")) => false,
                    _ => true,
                }
            }
            _ => false,
        }
    }

    /// `element Name {`, `attribute @Name {`, `text {`, `processing-instruction "x" {`, ...
    fn starts_constructor(&self) -> bool {
        matches!(self.peek_at(1), Some(Tok::Sym("{")))
            || (matches!(
                self.peek_at(1),
                Some(Tok::Name(_) | Tok::Str(_) | Tok::BracedName { .. })
            ) && matches!(self.peek_at(2), Some(Tok::Sym("{"))))
    }

    fn step(&mut self) -> Q<Step> {
        if self.starts_axis_step() {
            self.axis_step()
        } else {
            let expr = self.postfix()?;
            Ok(Step {
                kind: StepKind::Expr(expr),
                predicates: Vec::new(),
            })
        }
    }

    fn axis_step(&mut self) -> Q<Step> {
        let (axis, test) = self.axis_and_test()?;
        let mut step = Step {
            kind: StepKind::Axis(axis, test),
            predicates: Vec::new(),
        };
        while self.sym("[") {
            let predicate = self.expression()?;
            self.expect("]")?;
            step.predicates.push(predicate);
        }
        Ok(step)
    }

    fn axis_and_test(&mut self) -> Q<(Axis, NodeTest)> {
        if self.sym("@") {
            let test = self.node_test()?;
            return Ok((Axis::Attribute, test));
        }
        if self.sym("..") {
            return Ok((Axis::Parent, NodeTest::AnyKind));
        }
        if let Some(Tok::Name(name)) = self.peek().cloned()
            && matches!(self.peek_at(1), Some(Tok::Sym("::")))
        {
            {
                self.at += 2;
                let axis = match name.as_str() {
                    "child" => Axis::Child,
                    "descendant" => Axis::Descendant,
                    "attribute" => Axis::Attribute,
                    "self" => Axis::Self_,
                    "descendant-or-self" => Axis::DescendantOrSelf,
                    "following-sibling" => Axis::FollowingSibling,
                    "following" => Axis::Following,
                    "namespace" => return Err(Failure::Syntax),
                    "parent" => Axis::Parent,
                    "ancestor" => Axis::Ancestor,
                    "preceding-sibling" => Axis::PrecedingSibling,
                    "preceding" => Axis::Preceding,
                    "ancestor-or-self" => Axis::AncestorOrSelf,
                    _ => return Err(Failure::Syntax),
                };
                let test = self.node_test()?;
                return Ok((axis, test));
            }
        }
        if self.sym("*") {
            // `*` and `*:local`
            if self.sym(":") {
                let local = match self.peek().cloned() {
                    Some(Tok::Name(name)) => name,
                    _ => return Err(Failure::Syntax),
                };
                self.at += 1;
                return Ok((
                    Axis::Child,
                    NodeTest::Name(NameTest {
                        ns: None,
                        local: Some(local),
                        any_ns: true,
                    }),
                ));
            }
            return Ok((Axis::Child, NodeTest::AnyName));
        }
        if let Some(Tok::Name(name)) = self.peek().cloned()
            && matches!(self.peek_at(1), Some(Tok::Sym(":")))
            && matches!(self.peek_at(2), Some(Tok::Sym("*")))
        {
            {
                self.at += 3;
                let ns = match prefix_ns(&name) {
                    Some(ns) => ns.to_owned(),
                    None => return Err(unresolved(&name)),
                };
                return Ok((
                    Axis::Child,
                    NodeTest::Name(NameTest {
                        ns: Some(ns),
                        local: None,
                        any_ns: false,
                    }),
                ));
            }
        }
        let test = self.node_test()?;
        let axis = if matches!(test, NodeTest::Attribute(_)) {
            Axis::Attribute
        } else {
            Axis::Child
        };
        Ok((axis, test))
    }

    fn node_test(&mut self) -> Q<NodeTest> {
        match self.peek().cloned() {
            Some(Tok::Sym("*")) => {
                self.at += 1;
                Ok(NodeTest::AnyName)
            }
            Some(Tok::BracedName { ns, local }) => {
                self.at += 1;
                Ok(NodeTest::Name(NameTest {
                    ns: if ns.is_empty() { None } else { Some(ns) },
                    local: Some(local),
                    any_ns: false,
                }))
            }
            Some(Tok::Name(name)) => {
                self.at += 1;
                if self.sym("(") {
                    let test = self.kind_test(&name)?;
                    return Ok(test);
                }
                let (prefix, local) = split_name(&name);
                match prefix {
                    None => Ok(NodeTest::Name(NameTest {
                        ns: None,
                        local: Some(local.to_owned()),
                        any_ns: false,
                    })),
                    Some(prefix) => {
                        let ns = match prefix_ns(prefix) {
                            Some(ns) => ns.to_owned(),
                            None => return Err(unresolved(prefix)),
                        };
                        Ok(NodeTest::Name(NameTest {
                            ns: Some(ns),
                            local: Some(local.to_owned()),
                            any_ns: false,
                        }))
                    }
                }
            }
            _ => Err(Failure::Syntax),
        }
    }

    fn kind_test(&mut self, name: &str) -> Q<NodeTest> {
        match name {
            "node" => {
                self.expect(")")?;
                Ok(NodeTest::AnyKind)
            }
            "text" => {
                self.expect(")")?;
                Ok(NodeTest::Text)
            }
            "comment" => {
                self.expect(")")?;
                Ok(NodeTest::Comment)
            }
            "processing-instruction" => {
                if !self.sym(")") {
                    match self.peek().cloned() {
                        Some(Tok::Str(_) | Tok::Name(_)) => self.at += 1,
                        _ => return Err(Failure::Syntax),
                    }
                    self.expect(")")?;
                }
                Ok(NodeTest::ProcessingInstruction)
            }
            "element" | "attribute" => {
                let inner = if self.sym(")") {
                    None
                } else {
                    let test = self.node_test()?;
                    self.expect(")")?;
                    match test {
                        NodeTest::AnyName => Some(NameTest {
                            ns: None,
                            local: None,
                            any_ns: true,
                        }),
                        NodeTest::Name(name) => Some(name),
                        _ => return Err(Failure::Syntax),
                    }
                };
                Ok(if name == "element" {
                    NodeTest::Element(inner)
                } else {
                    NodeTest::Attribute(inner)
                })
            }
            "document-node" => {
                self.expect(")")?;
                Ok(NodeTest::Document)
            }
            "namespace-node" => Err(refused("namespaceTest")),
            "schema-element" => {
                self.skip_kind_args()?;
                Ok(NodeTest::SchemaElement)
            }
            "schema-attribute" => {
                self.skip_kind_args()?;
                Ok(NodeTest::SchemaAttribute)
            }
            _ => Err(Failure::Syntax),
        }
    }

    fn skip_kind_args(&mut self) -> Q<()> {
        let mut depth = 0_i64;
        loop {
            match self.peek() {
                Some(Tok::Sym("(")) => {
                    depth += 1;
                    self.at += 1;
                }
                Some(Tok::Sym(")")) => {
                    depth -= 1;
                    self.at += 1;
                    if depth == 0 {
                        return Ok(());
                    }
                }
                Some(_) if depth > 0 => self.at += 1,
                _ => return Err(Failure::Syntax),
            }
        }
    }

    fn postfix(&mut self) -> Q<Expr> {
        let mut expr = self.primary()?;
        let mut predicates = Vec::new();
        loop {
            if self.sym("[") {
                predicates.push(self.expression()?);
                self.expect("]")?;
            } else if self.sym("(") {
                let args = self.arguments()?;
                if !predicates.is_empty() {
                    expr = Expr::Filter {
                        base: Box::new(expr),
                        predicates: std::mem::take(&mut predicates),
                    };
                }
                expr = Expr::DynamicCall {
                    callee: Box::new(expr),
                    args,
                };
            } else if self.sym("?*") {
                expr = Expr::Lookup {
                    base: Box::new(expr),
                    key: LookupKey::Wildcard,
                };
            } else if self.sym("?") {
                let key = self.lookup_key()?;
                if !predicates.is_empty() {
                    expr = Expr::Filter {
                        base: Box::new(expr),
                        predicates: std::mem::take(&mut predicates),
                    };
                }
                expr = Expr::Lookup {
                    base: Box::new(expr),
                    key,
                };
            } else {
                break;
            }
        }
        if !predicates.is_empty() {
            expr = Expr::Filter {
                base: Box::new(expr),
                predicates,
            };
        }
        Ok(expr)
    }

    fn lookup_key(&mut self) -> Q<LookupKey> {
        match self.peek().cloned() {
            Some(Tok::Name(name)) => {
                self.at += 1;
                Ok(LookupKey::Name(name))
            }
            Some(Tok::Num(value, _)) => {
                self.at += 1;
                Ok(LookupKey::Number(value))
            }
            Some(Tok::Sym("?*")) => {
                self.at += 1;
                Ok(LookupKey::Wildcard)
            }
            Some(Tok::Sym("(")) => {
                self.at += 1;
                let expr = self.expression()?;
                self.expect(")")?;
                Ok(LookupKey::Expr(Box::new(expr)))
            }
            Some(Tok::Str(text)) => {
                self.at += 1;
                Ok(LookupKey::Expr(Box::new(Expr::Lit(Lit::Str(text)))))
            }
            _ => Err(Failure::Syntax),
        }
    }

    fn arguments(&mut self) -> Q<Vec<Expr>> {
        let mut args = Vec::new();
        if self.sym(")") {
            return Ok(args);
        }
        loop {
            args.push(self.expr_single()?);
            if self.sym(")") {
                return Ok(args);
            }
            self.expect(",")?;
        }
    }

    fn argument_list(&mut self) -> Q<Vec<Expr>> {
        self.expect("(")?;
        self.arguments()
    }

    fn primary(&mut self) -> Q<Expr> {
        match self.peek().cloned() {
            Some(Tok::Num(value, kind)) => {
                self.at += 1;
                Ok(Expr::Lit(match kind {
                    NumKind::Integer => Lit::Integer(value),
                    NumKind::Decimal => Lit::Decimal(value),
                    NumKind::Double => Lit::Double(value),
                }))
            }
            Some(Tok::Str(text)) => {
                self.at += 1;
                Ok(Expr::Lit(Lit::Str(text)))
            }
            Some(Tok::Var(name)) => {
                self.at += 1;
                Ok(Expr::Var(name))
            }
            Some(Tok::Sym(".")) => {
                self.at += 1;
                Ok(Expr::ContextItem)
            }
            Some(Tok::Sym("(")) => {
                self.at += 1;
                if self.sym(")") {
                    return Ok(Expr::Sequence(Vec::new()));
                }
                let inner = self.expression()?;
                self.expect(")")?;
                Ok(inner)
            }
            Some(Tok::Sym("?*")) => {
                self.at += 1;
                Ok(Expr::Lookup {
                    base: Box::new(Expr::ContextItem),
                    key: LookupKey::Wildcard,
                })
            }
            Some(Tok::Sym("?")) => {
                self.at += 1;
                let key = self.lookup_key()?;
                Ok(Expr::Lookup {
                    base: Box::new(Expr::ContextItem),
                    key,
                })
            }
            Some(Tok::Sym("[")) => {
                self.at += 1;
                let mut members = Vec::new();
                if self.sym("]") {
                    return Ok(Expr::ArraySquare(members));
                }
                loop {
                    members.push(self.expr_single()?);
                    if self.sym("]") {
                        return Ok(Expr::ArraySquare(members));
                    }
                    self.expect(",")?;
                }
            }
            Some(Tok::Sym("::")) | Some(Tok::Sym("..")) => Err(Failure::Syntax),
            Some(Tok::BracedName { ns, local }) => {
                self.at += 1;
                if self.sym("#") {
                    let arity = self.arity()?;
                    return Ok(Expr::NamedFunctionRef {
                        name: QName {
                            ns: Some(ns),
                            prefix: String::new(),
                            local,
                        },
                        arity,
                    });
                }
                if self.sym("(") {
                    let args = self.arguments()?;
                    return Ok(Expr::Call {
                        name: QName {
                            ns: Some(ns),
                            prefix: String::new(),
                            local,
                        },
                        args,
                    });
                }
                Err(Failure::Syntax)
            }
            Some(Tok::Name(name)) => {
                self.at += 1;
                if matches!(
                    name.as_str(),
                    "element"
                        | "attribute"
                        | "text"
                        | "document"
                        | "comment"
                        | "processing-instruction"
                        | "namespace"
                ) {
                    self.skip_constructor_body();
                    return match name.as_str() {
                        "element" | "attribute" => Ok(Expr::NodeConstructor(
                            if name == "element" {
                                "element"
                            } else {
                                "attribute"
                            }
                            .to_owned(),
                        )),
                        "document" => Err(refused("computedDocumentConstructor")),
                        "namespace" => Err(refused("computedNamespaceConstructor")),
                        _ => Err(xquery_only("node constructor")),
                    };
                }
                if self.is_update_expression(&name) {
                    return match name.as_str() {
                        "insert" | "delete" | "rename" | "replace" => Err(Failure::Query(
                            "XUST0001: Updating expressions should be evaluated as updating expressions"
                                .to_owned(),
                        )),
                        "copy" => Err(Failure::Query(
                            "XUTY0013: The source expression of a copy modify expression must return a single node."
                                .to_owned(),
                        )),
                        _ => Err(refused("validateExpr")),
                    };
                }
                if self.sym("#") {
                    let arity = self.arity()?;
                    return Ok(Expr::NamedFunctionRef {
                        name: resolve_function(&name)?,
                        arity,
                    });
                }
                if self.sym("(") {
                    if name == "function" {
                        return self.inline_function();
                    }
                    let args = self.arguments()?;
                    return Ok(Expr::Call {
                        name: resolve_function(&name)?,
                        args,
                    });
                }
                if self.sym("{") {
                    if name == "map" {
                        return self.map_constructor();
                    }
                    if name == "array" {
                        let expr = self.expression()?;
                        self.expect("}")?;
                        return Ok(Expr::ArrayCurly(vec![expr]));
                    }
                    if matches!(
                        name.as_str(),
                        "element"
                            | "attribute"
                            | "text"
                            | "document"
                            | "comment"
                            | "processing-instruction"
                            | "namespace"
                    ) {
                        return self.constructor(&name);
                    }
                    return Err(Failure::Syntax);
                }
                match name.as_str() {
                    "map" | "array" => Err(Failure::Syntax),
                    _ => Err(Failure::Syntax),
                }
            }
            _ => Err(Failure::Syntax),
        }
    }

    /// `insert node ...`, `delete node ...`, `rename node ...`, `replace node ...`,
    /// `copy $x := ...`, `validate { ... }`, as opposed to calls like `replace(...)`.
    fn is_update_expression(&self, name: &str) -> bool {
        match name {
            "insert" | "delete" | "rename" | "replace" => {
                self.peek().and_then(Tok::name) == Some("node")
            }
            "copy" => matches!(self.peek(), Some(Tok::Var(_))),
            "validate" => matches!(self.peek(), Some(Tok::Sym("{"))),
            _ => false,
        }
    }

    /// Consumes the name and brace-delimited body of a computed constructor.
    fn skip_constructor_body(&mut self) {
        if matches!(
            self.peek(),
            Some(Tok::Name(_) | Tok::Str(_) | Tok::BracedName { .. })
        ) {
            self.at += 1;
        }
        if self.sym("{") {
            let mut depth = 1_i64;
            while let Some(token) = self.peek() {
                if token.is_sym("{") {
                    depth += 1;
                } else if token.is_sym("}") {
                    depth -= 1;
                    if depth == 0 {
                        self.at += 1;
                        return;
                    }
                }
                self.at += 1;
            }
        }
    }

    fn arity(&mut self) -> Q<usize> {
        match self.peek().cloned() {
            Some(Tok::Num(value, _)) if value >= 0.0 && value.fract() == 0.0 => {
                self.at += 1;
                Ok(value as usize)
            }
            _ => Err(Failure::Syntax),
        }
    }

    fn map_constructor(&mut self) -> Q<Expr> {
        let mut entries = Vec::new();
        if self.sym("}") {
            return Ok(Expr::MapConstructor(entries));
        }
        loop {
            let key = self.expr_single()?;
            self.expect(":")?;
            let value = self.expr_single()?;
            entries.push((key, value));
            if self.sym("}") {
                return Ok(Expr::MapConstructor(entries));
            }
            self.expect(",")?;
        }
    }

    fn inline_function(&mut self) -> Q<Expr> {
        let mut params = Vec::new();
        if !self.sym(")") {
            loop {
                let name = match self.peek().cloned() {
                    Some(Tok::Var(name)) => name,
                    _ => return Err(Failure::Syntax),
                };
                self.at += 1;
                let ty = if self.word("as") {
                    Some(self.sequence_type()?)
                } else {
                    None
                };
                params.push(Param { name, ty });
                if self.sym(")") {
                    break;
                }
                self.expect(",")?;
            }
        }
        let arity = params.len();
        if self.word("as") {
            let _ = self.sequence_type()?;
        }
        self.expect("{")?;
        let body = self.expression()?;
        self.expect("}")?;
        Ok(Expr::InlineFunction {
            params,
            body: Box::new(body),
            arity,
        })
    }

    fn constructor(&mut self, kind: &str) -> Q<Expr> {
        // `element name { ... }`, `attribute name { ... }`, `text { ... }`, ...
        let named = matches!(
            kind,
            "element" | "attribute" | "namespace" | "processing-instruction"
        );
        if named {
            if self.sym("{") {
                let _ = self.expression()?;
                self.expect("}")?;
            } else {
                match self.peek().cloned() {
                    Some(Tok::Name(_) | Tok::BracedName { .. }) => self.at += 1,
                    Some(Tok::Str(_)) => self.at += 1,
                    _ => return Err(Failure::Syntax),
                }
                self.expect("{")?;
                let _ = self.expression()?;
                self.expect("}")?;
            }
            return Ok(Expr::NodeConstructor(kind.to_owned()));
        }
        let _ = self.expression()?;
        self.expect("}")?;
        Ok(Expr::NodeConstructor(kind.to_owned()))
    }

    // ------------------------------------------------------------ types

    fn single_type(&mut self) -> Q<SingleType> {
        let local = self.type_name()?;
        let optional = self.sym("?");
        Ok(SingleType { local, optional })
    }

    fn type_name(&mut self) -> Q<String> {
        match self.peek().cloned() {
            Some(Tok::BracedName { ns, local }) => {
                self.at += 1;
                if ns != XS_NS {
                    return Err(refused("atomicType"));
                }
                Ok(local)
            }
            Some(Tok::Name(name)) => {
                self.at += 1;
                let (prefix, local) = split_name(&name);
                match prefix {
                    Some("xs") => Ok(local.to_owned()),
                    Some(other) => Err(unresolved(other)),
                    None => Err(Failure::Query(format!(
                        "XPST0051: The type \"{name}\" could not be found"
                    ))),
                }
            }
            _ => Err(Failure::Syntax),
        }
    }

    fn sequence_type(&mut self) -> Q<SeqType> {
        let item = match self.peek().cloned() {
            Some(Tok::Name(name))
                if name == "empty-sequence" && matches!(self.peek_at(1), Some(Tok::Sym("("))) =>
            {
                self.at += 2;
                self.expect(")")?;
                return Err(refused("voidSequenceType"));
            }
            Some(Tok::Name(name))
                if matches!(self.peek_at(1), Some(Tok::Sym("("))) && kind_test_name(&name) =>
            {
                self.at += 2;
                let test = self.kind_test(&name)?;
                if name == "document-node" {
                    // document-node(element(...)) is XQuery-only.
                    if !matches!(test, NodeTest::Document) {
                        return Err(Failure::Syntax);
                    }
                }
                ItemType::Node(test)
            }
            Some(Tok::Name(name)) if matches!(self.peek_at(1), Some(Tok::Sym("("))) => {
                self.at += 2;
                match name.as_str() {
                    "item" => {
                        self.expect(")")?;
                        ItemType::AnyItem
                    }
                    "map" => {
                        self.expect("*")?;
                        self.expect(")")?;
                        ItemType::Map
                    }
                    "array" => {
                        self.expect("*")?;
                        self.expect(")")?;
                        ItemType::Array
                    }
                    "function" => {
                        self.expect("*")?;
                        self.expect(")")?;
                        ItemType::Function(None)
                    }
                    _ => return Err(Failure::Syntax),
                }
            }
            Some(Tok::Name(_) | Tok::BracedName { .. }) => ItemType::Atomic(self.type_name()?),
            _ => return Err(Failure::Syntax),
        };
        let occurs = if self.sym("?") {
            Occur::Optional
        } else if self.sym("*") {
            Occur::ZeroOrMore
        } else if self.sym("+") {
            Occur::OneOrMore
        } else {
            Occur::One
        };
        Ok(SeqType { item, occurs })
    }
}

enum ArrowTarget {
    Name(QName),
    Expr(Expr),
}

fn descendant_or_self() -> Step {
    Step {
        kind: StepKind::Axis(Axis::DescendantOrSelf, NodeTest::AnyKind),
        predicates: Vec::new(),
    }
}

pub(crate) fn parse(source: &str) -> Result<Expr, Failure> {
    parse_in(source, false)
}

/// Parses `source` as `fontoxpath:evaluate` does: XQuery, so `switch` is a construct rather than
/// a refusal.
pub(crate) fn parse_xquery(source: &str) -> Result<Expr, Failure> {
    parse_in(source, true)
}

fn parse_in(source: &str, xquery: bool) -> Result<Expr, Failure> {
    let tokens = lex(source)?;
    if tokens.is_empty() {
        return Err(Failure::Syntax);
    }
    let mut parser = Parser {
        tokens,
        at: 0,
        xquery,
    };
    let expr = parser.expression()?;
    if !parser.at_end() {
        return Err(Failure::Syntax);
    }
    Ok(expr)
}

/// Whether `source` parses whole, used to find the furthest complete prefix of a syntax error.
pub(crate) fn parses_whole(source: &str) -> bool {
    parse(source).is_ok()
}

pub(crate) fn is_operator(token: &Tok) -> bool {
    match token {
        Tok::Sym(sym) => matches!(
            *sym,
            "+" | "-" | "*" | "=" | "!=" | "<" | "<=" | ">" | ">=" | "|" | "," | "/"
        ),
        _ => false,
    }
}
