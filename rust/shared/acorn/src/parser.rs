//! acorn 8.18.0's parser (`dist/acorn.mjs`), a direct transliteration that builds ESTree nodes as
//! `serde_json` objects in acorn's insertion order (`type`, `start`, `end`, then the properties
//! each parse method adds). The app parses modules only (`sourceType: "module"`, `"latest"`), no
//! locations, comments, ranges or callbacks.

use std::collections::HashSet;

use serde_json::{json, Map, Value};

use crate::lexer::{spell, Lexer, Value as TokValue};
use crate::token::Type;

pub const SCOPE_TOP: u32 = 1;
pub const SCOPE_FUNCTION: u32 = 2;
pub const SCOPE_ASYNC: u32 = 4;
pub const SCOPE_GENERATOR: u32 = 8;
pub const SCOPE_ARROW: u32 = 16;
pub const SCOPE_SIMPLE_CATCH: u32 = 32;
pub const SCOPE_SUPER: u32 = 64;
pub const SCOPE_DIRECT_SUPER: u32 = 128;
pub const SCOPE_CLASS_STATIC_BLOCK: u32 = 256;
pub const SCOPE_CLASS_FIELD_INIT: u32 = 512;
pub const SCOPE_SWITCH: u32 = 1024;
pub const SCOPE_VAR: u32 = SCOPE_TOP | SCOPE_FUNCTION | SCOPE_CLASS_STATIC_BLOCK;

pub const FUNC_STATEMENT: u32 = 1;
pub const FUNC_HANGING_STATEMENT: u32 = 2;
pub const FUNC_NULLABLE_ID: u32 = 4;

pub fn function_flags(is_async: bool, generator: bool) -> u32 {
    SCOPE_FUNCTION
        | if is_async { SCOPE_ASYNC } else { 0 }
        | if generator { SCOPE_GENERATOR } else { 0 }
}

pub const BIND_NONE: u32 = 0;
pub const BIND_VAR: u32 = 1;
pub const BIND_LEXICAL: u32 = 2;
pub const BIND_FUNCTION: u32 = 3;
pub const BIND_SIMPLE_CATCH: u32 = 4;
pub const BIND_OUTSIDE: u32 = 5;

static EMPTY_SCOPE: Scope = Scope {
    flags: 0,
    var: Vec::new(),
    lexical: Vec::new(),
    functions: Vec::new(),
};

#[derive(Clone, Default)]
pub struct Scope {
    pub flags: u32,
    pub var: Vec<String>,
    pub lexical: Vec<String>,
    pub functions: Vec<String>,
}

#[derive(Clone)]
pub struct Label {
    pub name: Option<String>,
    pub kind: Option<&'static str>,
    pub statement_start: usize,
}

#[derive(Default)]
pub struct DestructuringErrors {
    pub shorthand_assign: isize,
    pub trailing_comma: isize,
    pub parenthesized_assign: isize,
    pub parenthesized_bind: isize,
    pub double_proto: isize,
}

impl DestructuringErrors {
    pub fn new() -> Self {
        DestructuringErrors {
            shorthand_assign: -1,
            trailing_comma: -1,
            parenthesized_assign: -1,
            parenthesized_bind: -1,
            double_proto: -1,
        }
    }
}

pub type Node = Map<String, Value>;

pub struct Parser {
    pub lexer: Lexer,
    pub scopes: Vec<Scope>,
    pub labels: Vec<Label>,
    pub undefined_exports: Vec<(String, usize)>,
    pub exports: HashSet<String>,
    pub potential_arrow_at: isize,
    pub potential_arrow_in_for_await: bool,
    pub yield_pos: usize,
    pub await_pos: usize,
    pub await_ident_pos: usize,
    pub in_module: bool,
    pub strict: bool,
    pub ecma_version: i32,
    pub ambient: bool,
    pub no_ts_instantiation: bool,
    pub class_constructor_allows_super: bool,
    pub allow_parameter_properties: bool,
}

impl Parser {
    pub fn new(source: &str) -> Self {
        let lexer = Lexer::new(source);
        let ecma_version = lexer.ecma_version;
        Parser {
            lexer,
            scopes: vec![Scope {
                flags: SCOPE_TOP,
                ..Scope::default()
            }],
            labels: Vec::new(),
            undefined_exports: Vec::new(),
            exports: HashSet::new(),
            potential_arrow_at: -1,
            potential_arrow_in_for_await: false,
            yield_pos: 0,
            await_pos: 0,
            await_ident_pos: 0,
            in_module: true,
            strict: true,
            ecma_version,
            ambient: false,
            no_ts_instantiation: false,
            class_constructor_allows_super: false,
            allow_parameter_properties: false,
        }
    }

    // ---- token and node utilities (acorn pp$9, pp$2) --------------------------------------

    pub fn start_node(&self) -> Node {
        self.start_node_at(self.lexer.start)
    }

    pub fn start_node_at(&self, pos: usize) -> Node {
        let mut node = Map::new();
        node.insert("type".into(), json!(""));
        node.insert("start".into(), json!(pos));
        node.insert("end".into(), json!(0));
        let line_info = crate::lexer::get_line_info(&self.lexer.input, pos);
        let mut loc = Map::new();
        loc.insert(
            "start".into(),
            json!({"line": line_info.0, "column": line_info.1}),
        );
        node.insert("loc".into(), Value::Object(loc));
        node
    }

    pub(crate) fn finish_loc(&self, node: &mut Node, pos: usize) {
        let line_info = crate::lexer::get_line_info(&self.lexer.input, pos);
        let end = json!({"line": line_info.0, "column": line_info.1});
        if let Some(Value::Object(loc)) = node.get_mut("loc") {
            loc.insert("end".into(), end);
        } else {
            let start = node.get("start").and_then(Value::as_u64).unwrap_or(0) as usize;
            let start_info = crate::lexer::get_line_info(&self.lexer.input, start);
            let mut loc = Map::new();
            loc.insert(
                "start".into(),
                json!({"line": start_info.0, "column": start_info.1}),
            );
            loc.insert("end".into(), end);
            node.insert("loc".into(), Value::Object(loc));
        }
    }

    pub fn finish_node(&self, mut node: Node, kind: &str) -> Value {
        node.insert("type".into(), json!(kind));
        node.insert("end".into(), json!(self.lexer.last_tok_end));
        self.finish_loc(&mut node, self.lexer.last_tok_end);
        Value::Object(node)
    }

    pub fn finish_node_at(&self, mut node: Node, kind: &str, pos: usize) -> Value {
        node.insert("type".into(), json!(kind));
        node.insert("end".into(), json!(pos));
        self.finish_loc(&mut node, pos);
        Value::Object(node)
    }

    #[allow(clippy::should_implement_trait)]
    pub fn next(&mut self) -> Result<(), String> {
        self.lexer.next().map(|_| ())
    }

    pub fn eat(&mut self, kind: Type) -> Result<bool, String> {
        if self.lexer.kind == kind {
            self.next()?;
            Ok(true)
        } else {
            Ok(false)
        }
    }

    pub(crate) fn word(&self) -> Option<String> {
        match &self.lexer.value {
            TokValue::Word(word) => Some(spell(word)),
            _ => None,
        }
    }

    pub fn is_contextual(&self, name: &str) -> bool {
        self.lexer.kind == Type::Name
            && !self.lexer.contains_esc
            && self.word().as_deref() == Some(name)
    }

    pub fn eat_contextual(&mut self, name: &str) -> Result<bool, String> {
        if !self.is_contextual(name) {
            return Ok(false);
        }
        self.next()?;
        Ok(true)
    }

    pub fn expect_contextual(&mut self, name: &str) -> Result<(), String> {
        if !self.eat_contextual(name)? {
            return Err(self.unexpected(self.lexer.start));
        }
        Ok(())
    }

    pub fn can_insert_semicolon(&self) -> bool {
        self.lexer.kind == Type::Eof
            || self.lexer.kind == Type::BraceR
            || crate::lexer::has_line_break_at(
                &self.lexer.input,
                self.lexer.last_tok_end,
                self.lexer.start,
            )
    }

    pub fn insert_semicolon(&self) -> bool {
        self.can_insert_semicolon()
    }

    pub fn semicolon(&mut self) -> Result<(), String> {
        if !self.eat(Type::Semi)? && !self.insert_semicolon() {
            return Err(self.unexpected(self.lexer.start));
        }
        Ok(())
    }

    pub fn after_trailing_comma(&mut self, kind: Type, not_next: bool) -> Result<bool, String> {
        if self.lexer.kind == kind {
            if !not_next {
                self.next()?;
            }
            Ok(true)
        } else {
            Ok(false)
        }
    }

    pub fn expect(&mut self, kind: Type) -> Result<(), String> {
        if !self.eat(kind)? {
            return Err(self.unexpected(self.lexer.start));
        }
        Ok(())
    }

    pub fn unexpected(&self, pos: usize) -> String {
        self.lexer.raise(pos, "Unexpected token")
    }

    pub fn raise(&self, pos: usize, message: &str) -> String {
        self.lexer.raise(pos, message)
    }

    // ---- scopes (acorn pp$3) --------------------------------------------------------------

    pub fn enter_scope(&mut self, flags: u32) {
        self.scopes.push(Scope {
            flags,
            ..Scope::default()
        });
    }

    pub fn declare_name(
        &mut self,
        name: &str,
        binding_type: u32,
        pos: usize,
    ) -> Result<(), String> {
        let mut redeclared = false;
        if binding_type == BIND_LEXICAL {
            let scope = self
                .scopes
                .last_mut()
                .ok_or_else(|| "Missing scope".to_string())?;
            redeclared = scope.lexical.iter().any(|n| n == name)
                || scope.functions.iter().any(|n| n == name)
                || scope.var.iter().any(|n| n == name);
            scope.lexical.push(name.to_string());
            if self.in_module && scope.flags & SCOPE_TOP != 0 {
                self.undefined_exports.retain(|(export, _)| export != name);
            }
        } else if binding_type == BIND_SIMPLE_CATCH {
            let scope = self
                .scopes
                .last_mut()
                .ok_or_else(|| "Missing scope".to_string())?;
            scope.lexical.push(name.to_string());
        } else if binding_type == BIND_FUNCTION {
            let treat = self.treat_functions_as_var();
            let scope = self
                .scopes
                .last_mut()
                .ok_or_else(|| "Missing scope".to_string())?;
            redeclared = scope.lexical.iter().any(|n| n == name)
                || (!treat && scope.var.iter().any(|n| n == name));
            scope.functions.push(name.to_string());
        } else {
            for index in (0..self.scopes.len()).rev() {
                let (flags, lexical_clash, function_clash, treat) = {
                    let scope = &self.scopes[index];
                    let lexical_clash = scope.lexical.iter().any(|n| n == name)
                        && !(scope.flags & SCOPE_SIMPLE_CATCH != 0
                            && scope.lexical.first().map(String::as_str) == Some(name));
                    let treat = scope.flags & SCOPE_FUNCTION != 0
                        || (!self.in_module && scope.flags & SCOPE_TOP != 0);
                    let function_clash = !treat && scope.functions.iter().any(|n| n == name);
                    (scope.flags, lexical_clash, function_clash, treat)
                };
                let _ = treat;
                if lexical_clash || function_clash {
                    redeclared = true;
                    break;
                }
                self.scopes[index].var.push(name.to_string());
                if self.in_module && flags & SCOPE_TOP != 0 {
                    self.undefined_exports.retain(|(export, _)| export != name);
                }
                if flags & SCOPE_VAR != 0 {
                    break;
                }
            }
        }
        if redeclared {
            return Err(self.raise(
                pos,
                &format!("Identifier '{name}' has already been declared"),
            ));
        }
        Ok(())
    }

    pub(crate) fn declare_type_name(&mut self, id: &Value) {
        let name = id
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        if name.is_empty() {
            return;
        }
        if let Some(scope) = self.scopes.first_mut() {
            if !scope.lexical.contains(&name) {
                scope.lexical.push(name.clone());
            }
        }
        self.undefined_exports.retain(|(export, _)| *export != name);
    }

    pub fn check_local_export(&mut self, id: &Value) -> Result<(), String> {
        let name = id
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        let start = node_start(id);
        let declared = self
            .scopes
            .first()
            .map(|scope| scope.lexical.contains(&name) || scope.var.contains(&name))
            .unwrap_or(false);
        if !declared
            && !self
                .undefined_exports
                .iter()
                .any(|(export, _)| *export == name)
        {
            self.undefined_exports.push((name, start));
        }
        Ok(())
    }

    pub fn exit_scope(&mut self) {
        self.scopes.pop();
    }

    pub fn current_scope(&self) -> &Scope {
        self.scopes.last().unwrap_or(&EMPTY_SCOPE)
    }

    pub fn current_var_scope(&self) -> &Scope {
        self.scopes
            .iter()
            .rev()
            .find(|scope| scope.flags & SCOPE_VAR != 0)
            .unwrap_or(&EMPTY_SCOPE)
    }

    pub fn current_this_scope(&self) -> &Scope {
        self.scopes
            .iter()
            .rev()
            .find(|scope| {
                scope.flags & (SCOPE_VAR | SCOPE_CLASS_FIELD_INIT | SCOPE_CLASS_STATIC_BLOCK) != 0
                    && scope.flags & SCOPE_ARROW == 0
            })
            .unwrap_or(&EMPTY_SCOPE)
    }

    pub fn in_function(&self) -> bool {
        self.current_var_scope().flags & SCOPE_FUNCTION != 0
    }

    pub fn in_generator(&self) -> bool {
        self.current_var_scope().flags & SCOPE_GENERATOR != 0
    }

    pub fn in_async(&self) -> bool {
        self.current_var_scope().flags & SCOPE_ASYNC != 0
    }

    pub fn can_await(&self) -> bool {
        for scope in self.scopes.iter().rev() {
            if scope.flags & (SCOPE_CLASS_STATIC_BLOCK | SCOPE_CLASS_FIELD_INIT) != 0 {
                return false;
            }
            if scope.flags & SCOPE_FUNCTION != 0 {
                return scope.flags & SCOPE_ASYNC != 0;
            }
        }
        (self.in_module && self.ecma_version >= 13) || false
    }

    pub fn allow_return(&self) -> bool {
        self.in_function()
    }

    pub fn allow_super(&self) -> bool {
        self.current_this_scope().flags & SCOPE_SUPER != 0
    }

    pub fn allow_direct_super(&self) -> bool {
        self.current_this_scope().flags & SCOPE_DIRECT_SUPER != 0
    }

    pub fn treat_functions_as_var(&self) -> bool {
        let flags = self.current_scope().flags;
        (flags & (SCOPE_TOP | SCOPE_FUNCTION)) == SCOPE_TOP
    }

    pub fn allow_new_dot_target(&self) -> bool {
        for scope in self.scopes.iter().rev() {
            let flags = scope.flags;
            if flags & (SCOPE_CLASS_STATIC_BLOCK | SCOPE_CLASS_FIELD_INIT) != 0
                || (flags & SCOPE_FUNCTION != 0 && flags & SCOPE_ARROW == 0)
            {
                return true;
            }
        }
        false
    }

    pub fn in_class_static_block(&self) -> bool {
        self.current_var_scope().flags & SCOPE_CLASS_STATIC_BLOCK != 0
    }

    // ---- destructuring errors (acorn pp$9) ------------------------------------------------

    pub fn check_pattern_errors(
        &self,
        errors: &DestructuringErrors,
        is_assign: bool,
    ) -> Result<(), String> {
        if errors.trailing_comma > -1 {
            return Err(self.raise(
                errors.trailing_comma as usize,
                "Comma is not permitted after the rest element",
            ));
        }
        let parens = if is_assign {
            errors.parenthesized_assign
        } else {
            errors.parenthesized_bind
        };
        if parens > -1 {
            return Err(self.raise(
                parens as usize,
                if is_assign {
                    "Assigning to rvalue"
                } else {
                    "Parenthesized pattern"
                },
            ));
        }
        Ok(())
    }

    pub fn check_expression_errors(
        &self,
        errors: &DestructuringErrors,
        and_throw: bool,
    ) -> Result<bool, String> {
        if !and_throw {
            return Ok(errors.shorthand_assign >= 0 || errors.double_proto >= 0);
        }
        if errors.shorthand_assign >= 0 {
            return Err(self.raise(
                errors.shorthand_assign as usize,
                "Shorthand property assignments are valid only in destructuring patterns",
            ));
        }
        if errors.double_proto >= 0 {
            return Err(self.raise(
                errors.double_proto as usize,
                "Redefinition of __proto__ property",
            ));
        }
        Ok(false)
    }

    pub fn is_simple_assign_target(&self, expr: &Value) -> bool {
        match node_type(expr) {
            "ParenthesizedExpression" => self
                .child(expr, "expression")
                .is_some_and(|inner| self.is_simple_assign_target(inner)),
            "TSAsExpression"
            | "TSTypeAssertion"
            | "TSNonNullExpression"
            | "TSSatisfiesExpression" => self
                .child(expr, "expression")
                .or_else(|| self.child(expr, "argument"))
                .is_some_and(|inner| self.is_simple_assign_target(inner)),
            "Identifier" | "MemberExpression" => true,
            _ => false,
        }
    }

    pub(crate) fn child<'a>(&self, node: &'a Value, key: &str) -> Option<&'a Value> {
        node.as_object().and_then(|object| object.get(key))
    }

    // ---- entry points ---------------------------------------------------------------------

    pub fn parse(&mut self) -> Result<Value, String> {
        let mut node = self.start_node();
        self.next()?;
        self.parse_top_level(&mut node)
    }

    pub(crate) fn parse_top_level(&mut self, node: &mut Node) -> Result<Value, String> {
        let mut body: Vec<Value> = Vec::new();
        while self.lexer.kind != Type::Eof {
            let statement = self.parse_statement(None, true)?;
            body.push(statement);
        }
        if let Some((name, start)) = self.undefined_exports.first().cloned() {
            return Err(self.raise(start, &format!("Export '{name}' is not defined")));
        }
        node.insert("body".into(), Value::Array(body));
        self.next()?;
        node.insert("sourceType".into(), json!("module"));
        Ok(self.finish_node(node.clone(), "Program"))
    }

    pub(crate) fn parse_statement(
        &mut self,
        context: Option<&str>,
        top_level: bool,
    ) -> Result<Value, String> {
        let mut start_kind = self.lexer.kind;
        let mut forced_kind: Option<String> = None;
        if self.is_let(context) {
            start_kind = Type::Var;
            forced_kind = Some("let".into());
        }
        let mut node = self.start_node();
        if let Some(value) = self.ts_parse_statement_start(&mut node, context, top_level)? {
            return Ok(value);
        }
        match start_kind {
            Type::Break | Type::Continue => {
                self.parse_break_continue_statement(&mut node, start_kind)
            }
            Type::Debugger => {
                self.next()?;
                self.semicolon()?;
                Ok(self.finish_node(node, "DebuggerStatement"))
            }
            Type::Do => self.parse_do_statement(&mut node),
            Type::For => self.parse_for_statement(&mut node),
            Type::Function => {
                if context.is_some()
                    && (self.strict || (context != Some("if") && context != Some("label")))
                {
                    return Err(self.unexpected(self.lexer.start));
                }
                self.parse_function_statement(&mut node, false, context.is_none())
            }
            Type::Class => {
                if context.is_some() {
                    return Err(self.unexpected(self.lexer.start));
                }
                self.parse_class(node, true)
            }
            Type::If => self.parse_if_statement(&mut node),
            Type::Return => self.parse_return_statement(&mut node),
            Type::Switch => self.parse_switch_statement(&mut node),
            Type::Throw => self.parse_throw_statement(&mut node),
            Type::Try => self.parse_try_statement(&mut node),
            Type::Var => self.parse_var_statement(&mut node, forced_kind.as_deref()),
            Type::Const => self.parse_var_statement(&mut node, forced_kind.as_deref()),
            Type::While => self.parse_while_statement(&mut node),
            Type::With => self.parse_with_statement(&mut node),
            Type::BraceL => self.parse_block_node(true, node),
            Type::Semi => {
                self.next()?;
                Ok(self.finish_node(node, "EmptyStatement"))
            }
            Type::Export | Type::Import => {
                if !top_level {
                    return Err(self.raise(
                        self.lexer.start,
                        "'import' and 'export' may only appear at the top level",
                    ));
                }
                if !self.in_module {
                    return Err(self.raise(
                        self.lexer.start,
                        "'import' and 'export' may appear only with 'sourceType: module'",
                    ));
                }
                if start_kind == Type::Import {
                    self.parse_import(&mut node)
                } else {
                    self.parse_export(&mut node)
                }
            }
            _ => {
                if self.is_async_function() {
                    if context.is_some() {
                        return Err(self.unexpected(self.lexer.start));
                    }
                    self.next()?;
                    return self.parse_function_statement(&mut node, true, context.is_none());
                }
                let maybe_name = self.word();
                let expression = self.parse_expression(false, None)?;
                if start_kind == Type::Name
                    && node_type(&expression) == "Identifier"
                    && self.eat(Type::Colon)?
                {
                    return self
                        .parse_labeled_statement(&mut node, maybe_name, expression, context);
                }
                node.insert("expression".into(), expression);
                self.semicolon()?;
                Ok(self.finish_node(node, "ExpressionStatement"))
            }
        }
    }

    pub(crate) fn parse_do_statement(&mut self, node: &mut Node) -> Result<Value, String> {
        self.next()?;
        self.labels.push(Label {
            name: None,
            kind: Some("loop"),
            statement_start: 0,
        });
        node.insert("body".into(), self.parse_statement(Some("do"), false)?);
        self.labels.pop();
        self.expect(Type::While)?;
        node.insert("test".into(), self.parse_paren_expression()?);
        self.eat(Type::Semi)?;
        Ok(self.finish_node(node.clone(), "DoWhileStatement"))
    }

    pub(crate) fn parse_if_statement(&mut self, node: &mut Node) -> Result<Value, String> {
        self.next()?;
        node.insert("test".into(), self.parse_paren_expression()?);
        node.insert(
            "consequent".into(),
            self.parse_statement(Some("if"), false)?,
        );
        node.insert(
            "alternate".into(),
            if self.eat(Type::Else)? {
                self.parse_statement(Some("if"), false)?
            } else {
                Value::Null
            },
        );
        Ok(self.finish_node(node.clone(), "IfStatement"))
    }

    pub(crate) fn parse_return_statement(&mut self, node: &mut Node) -> Result<Value, String> {
        if !self.allow_return() {
            return Err(self.raise(self.lexer.start, "'return' outside of function"));
        }
        self.next()?;
        if self.eat(Type::Semi)? || self.insert_semicolon() {
            node.insert("argument".into(), Value::Null);
        } else {
            node.insert("argument".into(), self.parse_expression(false, None)?);
            self.semicolon()?;
        }
        Ok(self.finish_node(node.clone(), "ReturnStatement"))
    }

    pub(crate) fn parse_switch_statement(&mut self, node: &mut Node) -> Result<Value, String> {
        self.next()?;
        node.insert("discriminant".into(), self.parse_paren_expression()?);
        node.insert("cases".into(), Value::Array(Vec::new()));
        self.expect(Type::BraceL)?;
        self.labels.push(Label {
            name: None,
            kind: Some("switch"),
            statement_start: 0,
        });
        self.enter_scope(SCOPE_SWITCH);
        let mut cases: Vec<Value> = Vec::new();
        let mut current: Option<Node> = None;
        let mut saw_default = false;
        while self.lexer.kind != Type::BraceR {
            if matches!(self.lexer.kind, Type::Case | Type::Default) {
                let is_case = self.lexer.kind == Type::Case;
                if let Some(open) = current.take() {
                    cases.push(self.finish_node(open, "SwitchCase"));
                }
                let mut case_node = self.start_node();
                case_node.insert("consequent".into(), Value::Array(Vec::new()));
                self.next()?;
                if is_case {
                    case_node.insert("test".into(), self.parse_expression(false, None)?);
                } else {
                    if saw_default {
                        return Err(
                            self.raise(self.lexer.last_tok_start, "Multiple default clauses")
                        );
                    }
                    saw_default = true;
                    case_node.insert("test".into(), Value::Null);
                }
                self.expect(Type::Colon)?;
                current = Some(case_node);
            } else {
                let Some(case_node) = current.as_mut() else {
                    return Err(self.unexpected(self.lexer.start));
                };
                let statement = self.parse_statement(None, false)?;
                if let Some(Value::Array(consequent)) = case_node.get_mut("consequent") {
                    consequent.push(statement);
                }
            }
        }
        self.exit_scope();
        if let Some(open) = current.take() {
            cases.push(self.finish_node(open, "SwitchCase"));
        }
        self.next()?;
        self.labels.pop();
        node.insert("cases".into(), Value::Array(cases));
        Ok(self.finish_node(node.clone(), "SwitchStatement"))
    }

    pub(crate) fn parse_throw_statement(&mut self, node: &mut Node) -> Result<Value, String> {
        self.next()?;
        if crate::lexer::has_line_break_at(
            &self.lexer.input,
            self.lexer.last_tok_end,
            self.lexer.start,
        ) {
            return Err(self.raise(self.lexer.last_tok_end, "Illegal newline after throw"));
        }
        node.insert("argument".into(), self.parse_expression(false, None)?);
        self.semicolon()?;
        Ok(self.finish_node(node.clone(), "ThrowStatement"))
    }

    pub(crate) fn parse_try_statement(&mut self, node: &mut Node) -> Result<Value, String> {
        self.next()?;
        node.insert(
            "block".into(),
            self.parse_block_node(true, self.start_node())?,
        );
        let mut handler = Value::Null;
        if self.lexer.kind == Type::Catch {
            let mut clause = self.start_node();
            self.next()?;
            if self.eat(Type::ParenL)? {
                let mut param = self.parse_binding_atom()?;
                if self.lexer.kind == Type::Colon {
                    let annotation = self.ts_parse_type_annotation()?;
                    let end = annotation.get("end").cloned();
                    let end_loc = annotation
                        .get("loc")
                        .and_then(|loc| loc.get("end"))
                        .cloned();
                    if let Some(object) = param.as_object_mut() {
                        object.insert("typeAnnotation".into(), annotation);
                        if let Some(end) = end {
                            object.insert("end".into(), end);
                        }
                        if let Some(end_loc) = end_loc {
                            if let Some(loc) = object.get_mut("loc").and_then(Value::as_object_mut)
                            {
                                loc.insert("end".into(), end_loc);
                            }
                        }
                    }
                }
                self.check_lval_pattern(&param)?;
                clause.insert("param".into(), param);
                self.expect(Type::ParenR)?;
            } else {
                if self.ecma_version < 10 {
                    return Err(self.unexpected(self.lexer.start));
                }
                clause.insert("param".into(), Value::Null);
            }
            clause.insert(
                "body".into(),
                self.parse_block_node(true, self.start_node())?,
            );
            handler = self.finish_node(clause, "CatchClause");
        }
        let finalizer = if self.eat(Type::Finally)? {
            self.parse_block_node(true, self.start_node())?
        } else {
            Value::Null
        };
        if handler.is_null() && finalizer.is_null() {
            return Err(self.raise(
                node_start(&Value::Object(node.clone())),
                "Missing catch or finally clause",
            ));
        }
        node.insert("handler".into(), handler);
        node.insert("finalizer".into(), finalizer);
        Ok(self.finish_node(node.clone(), "TryStatement"))
    }

    pub(crate) fn parse_while_statement(&mut self, node: &mut Node) -> Result<Value, String> {
        self.next()?;
        node.insert("test".into(), self.parse_paren_expression()?);
        self.labels.push(Label {
            name: None,
            kind: Some("loop"),
            statement_start: 0,
        });
        node.insert("body".into(), self.parse_statement(Some("while"), false)?);
        self.labels.pop();
        Ok(self.finish_node(node.clone(), "WhileStatement"))
    }

    pub(crate) fn parse_with_statement(&mut self, node: &mut Node) -> Result<Value, String> {
        if self.strict {
            return Err(self.raise(self.lexer.start, "'with' in strict mode"));
        }
        self.next()?;
        node.insert("object".into(), self.parse_paren_expression()?);
        node.insert("body".into(), self.parse_statement(Some("with"), false)?);
        Ok(self.finish_node(node.clone(), "WithStatement"))
    }

    pub(crate) fn parse_paren_expression(&mut self) -> Result<Value, String> {
        self.expect(Type::ParenL)?;
        let value = self.parse_expression(false, None)?;
        self.expect(Type::ParenR)?;
        Ok(value)
    }

    pub(crate) fn parse_import(&mut self, node: &mut Node) -> Result<Value, String> {
        self.next()?;
        let mut import_kind = "value";
        if self.is_contextual("type") {
            import_kind = "type";
            self.next()?;
        }
        node.insert("importKind".into(), json!(import_kind));
        if self.lexer.kind == Type::String {
            node.insert("specifiers".into(), Value::Array(Vec::new()));
            node.insert("source".into(), self.parse_expr_atom(None, false)?);
        } else {
            node.insert(
                "specifiers".into(),
                Value::Array(self.parse_import_specifiers()?),
            );
            self.expect_contextual("from")?;
            if self.lexer.kind != Type::String {
                return Err(self.unexpected(self.lexer.start));
            }
            node.insert("source".into(), self.parse_expr_atom(None, false)?);
        }
        if self.lexer.kind == Type::With {
            self.next()?;
            self.expect(Type::BraceL)?;
            let mut attributes: Vec<Value> = Vec::new();
            while !self.eat(Type::BraceR)? {
                let mut attribute = self.start_node();
                let key = if self.lexer.kind == Type::String {
                    self.parse_literal_public()?
                } else {
                    self.parse_ident_public(true)?
                };
                attribute.insert("key".into(), key);
                self.expect(Type::Colon)?;
                if self.lexer.kind != Type::String {
                    return Err(self.unexpected(self.lexer.start));
                }
                attribute.insert("value".into(), self.parse_literal_public()?);
                attributes.push(self.finish_node(attribute, "ImportAttribute"));
                if !self.eat(Type::Comma)? {
                    self.expect(Type::BraceR)?;
                    break;
                }
            }
            node.insert("attributes".into(), Value::Array(attributes));
        }
        self.semicolon()?;
        Ok(self.finish_node(node.clone(), "ImportDeclaration"))
    }

    pub(crate) fn parse_import_specifiers(&mut self) -> Result<Vec<Value>, String> {
        let mut nodes: Vec<Value> = Vec::new();
        let mut first = true;
        if self.lexer.kind == Type::Name {
            let mut specifier = self.start_node();
            let local = self.parse_ident(false)?;
            self.check_lval_simple_bind(&local, BIND_LEXICAL, None)?;
            specifier.insert("local".into(), local);
            nodes.push(self.finish_node(specifier, "ImportDefaultSpecifier"));
            if !self.eat(Type::Comma)? {
                return Ok(nodes);
            }
        }
        if self.lexer.kind == Type::Star {
            let mut specifier = self.start_node();
            self.next()?;
            self.expect_contextual("as")?;
            let local = self.parse_ident(false)?;
            self.check_lval_simple_bind(&local, BIND_LEXICAL, None)?;
            specifier.insert("local".into(), local);
            nodes.push(self.finish_node(specifier, "ImportNamespaceSpecifier"));
            return Ok(nodes);
        }
        self.expect(Type::BraceL)?;
        while !self.eat(Type::BraceR)? {
            if !first {
                self.expect(Type::Comma)?;
                if self.after_trailing_comma(Type::BraceR, false)? {
                    break;
                }
            } else {
                first = false;
            }
            let mut specifier = self.start_node();
            let mut specifier_kind = "value";
            if self.is_contextual("type")
                && !matches!(self.peek_kind_public(), Type::Comma | Type::BraceR)
            {
                specifier_kind = "type";
                self.next()?;
            }
            let imported = self.parse_module_export_name()?;
            let local = if self.eat_contextual("as")? {
                self.parse_ident(false)?
            } else {
                imported.clone()
            };
            self.check_lval_simple_bind(&local, BIND_LEXICAL, None)?;
            specifier.insert("imported".into(), imported);
            specifier.insert("local".into(), local);
            specifier.insert("importKind".into(), json!(specifier_kind));
            nodes.push(self.finish_node(specifier, "ImportSpecifier"));
        }
        Ok(nodes)
    }

    pub(crate) fn parse_module_export_name(&mut self) -> Result<Value, String> {
        if self.ecma_version >= 13 && self.lexer.kind == Type::String {
            return self.parse_literal();
        }
        self.parse_ident(true)
    }

    pub(crate) fn parse_export(&mut self, node: &mut Node) -> Result<Value, String> {
        self.next()?;
        let mut export_kind = "value";
        if self.is_contextual("type") && self.ts_type_keyword_starts_export_list() {
            export_kind = "type";
            self.next()?;
        } else if matches!(self.word().as_deref(), Some("type") | Some("interface"))
            || (self.word().as_deref() == Some("declare")
                && matches!(
                    self.ts_peek_word_public().as_deref(),
                    Some("type") | Some("interface")
                ))
        {
            export_kind = "type";
        }
        node.insert("exportKind".into(), json!(export_kind));
        if self.eat(Type::Star)? {
            if self.eat_contextual("as")? {
                node.insert("exported".into(), self.parse_module_export_name()?);
            } else {
                node.insert("exported".into(), Value::Null);
            }
            self.expect_contextual("from")?;
            if self.lexer.kind != Type::String {
                return Err(self.unexpected(self.lexer.start));
            }
            node.insert("source".into(), self.parse_expr_atom(None, false)?);
            self.semicolon()?;
            return Ok(self.finish_node(node.clone(), "ExportAllDeclaration"));
        }
        if self.eat(Type::Default)? {
            let declaration = self.parse_export_default_declaration()?;
            node.insert("declaration".into(), declaration);
            return Ok(self.finish_node(node.clone(), "ExportDefaultDeclaration"));
        }
        if self.should_parse_export_statement() {
            let declaration = self.parse_statement(None, true)?;
            node.insert("declaration".into(), declaration);
            node.insert("specifiers".into(), Value::Array(Vec::new()));
            node.insert("source".into(), Value::Null);
            return Ok(self.finish_node(node.clone(), "ExportNamedDeclaration"));
        }
        node.insert("declaration".into(), Value::Null);
        node.insert(
            "specifiers".into(),
            Value::Array(self.parse_export_specifiers()?),
        );
        if self.eat_contextual("from")? {
            if self.lexer.kind != Type::String {
                return Err(self.unexpected(self.lexer.start));
            }
            node.insert("source".into(), self.parse_expr_atom(None, false)?);
        } else {
            let specs = node
                .get("specifiers")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            for specifier in &specs {
                let local = specifier.get("local").cloned().unwrap_or(Value::Null);
                if let Some(object) = local.as_object() {
                    let check = object.clone();
                    self.check_unreserved(&check)?;
                }
                self.check_local_export(&local)?;
                if node_type(&local) == "Literal" {
                    return Err(self.raise(
                        node_start(&local),
                        "A string literal cannot be used as an exported binding without `from`.",
                    ));
                }
            }
            node.insert("source".into(), Value::Null);
        }
        self.semicolon()?;
        Ok(self.finish_node(node.clone(), "ExportNamedDeclaration"))
    }

    pub(crate) fn should_parse_export_statement(&self) -> bool {
        matches!(
            self.lexer.kind,
            Type::Var | Type::Const | Type::Class | Type::Function
        ) || self.is_let(None)
            || self.is_async_function()
            || (self.lexer.kind == Type::Name
                && matches!(
                    self.word().as_deref(),
                    Some("type")
                        | Some("interface")
                        | Some("enum")
                        | Some("namespace")
                        | Some("module")
                        | Some("declare")
                        | Some("abstract")
                        | Some("global")
                ))
    }

    pub(crate) fn parse_export_default_declaration(&mut self) -> Result<Value, String> {
        if self.lexer.kind == Type::Function {
            let node = self.start_node();
            self.next()?;
            return self.parse_function(
                node,
                FUNC_STATEMENT | FUNC_NULLABLE_ID,
                false,
                false,
                false,
            );
        }
        if self.is_async_function() {
            let node = self.start_node();
            self.next()?;
            self.next()?;
            return self.parse_function(
                node,
                FUNC_STATEMENT | FUNC_NULLABLE_ID,
                false,
                true,
                false,
            );
        }
        if self.lexer.kind == Type::Class {
            let node = self.start_node();
            self.next()?;
            return self.parse_class(node, true);
        }
        let declaration = self.parse_maybe_assign(false, None)?;
        self.semicolon()?;
        Ok(declaration)
    }

    pub(crate) fn parse_export_specifiers(&mut self) -> Result<Vec<Value>, String> {
        let mut nodes: Vec<Value> = Vec::new();
        let mut first = true;
        self.expect(Type::BraceL)?;
        while !self.eat(Type::BraceR)? {
            if !first {
                self.expect(Type::Comma)?;
                if self.after_trailing_comma(Type::BraceR, false)? {
                    break;
                }
            } else {
                first = false;
            }
            let mut specifier = self.start_node();
            let mut specifier_kind = "value";
            if self.is_contextual("type")
                && !matches!(self.peek_kind_public(), Type::Comma | Type::BraceR)
            {
                specifier_kind = "type";
                self.next()?;
            }
            let local = self.parse_module_export_name()?;
            specifier.insert("local".into(), local.clone());
            if self.eat_contextual("as")? {
                specifier.insert("exported".into(), self.parse_module_export_name()?);
            } else {
                specifier.insert("exported".into(), local);
            }
            specifier.insert("exportKind".into(), json!(specifier_kind));
            nodes.push(self.finish_node(specifier, "ExportSpecifier"));
        }
        Ok(nodes)
    }

    pub(crate) fn parse_template(&mut self, is_tagged: bool) -> Result<Value, String> {
        let mut node = self.start_node();
        self.next()?;
        node.insert("expressions".into(), Value::Array(Vec::new()));
        let mut expressions: Vec<Value> = Vec::new();
        let mut quasis: Vec<Value> = Vec::new();
        let mut current = self.parse_template_element(is_tagged)?;
        quasis.push(current.clone());
        loop {
            let tail = current
                .get("tail")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            if tail {
                break;
            }
            if self.lexer.kind == Type::Eof {
                return Err(self.raise(self.lexer.pos, "Unterminated template literal"));
            }
            self.expect(Type::DollarBraceL)?;
            expressions.push(self.parse_expression(false, None)?);
            self.expect(Type::BraceR)?;
            current = self.parse_template_element(is_tagged)?;
            quasis.push(current.clone());
        }
        self.next()?;
        node.insert("expressions".into(), Value::Array(expressions));
        node.insert("quasis".into(), Value::Array(quasis));
        Ok(self.finish_node(node, "TemplateLiteral"))
    }

    pub(crate) fn parse_template_element(&mut self, is_tagged: bool) -> Result<Value, String> {
        let mut element = self.start_node();
        let mut value = Map::new();
        if self.lexer.kind == Type::InvalidTemplate {
            if !is_tagged {
                return Err(self.raise(
                    self.lexer.start,
                    "Bad escape sequence in untagged template literal",
                ));
            }
            let raw = match &self.lexer.value {
                TokValue::Str(text) => spell(text),
                _ => String::new(),
            };
            value.insert("raw".into(), json!(raw.replace("\r\n", "\n")));
            value.insert("cooked".into(), Value::Null);
        } else {
            let raw = spell(&self.lexer.input[self.lexer.start..self.lexer.end]);
            value.insert("raw".into(), json!(raw.replace("\r\n", "\n")));
            let cooked = match &self.lexer.value {
                TokValue::Str(text) => json!(spell(text)),
                _ => Value::Null,
            };
            value.insert("cooked".into(), cooked);
        }
        element.insert("value".into(), Value::Object(value));
        self.next()?;
        element.insert("tail".into(), json!(self.lexer.kind == Type::BackQuote));
        Ok(self.finish_node(element, "TemplateElement"))
    }

    pub(crate) fn parse_new(&mut self) -> Result<Value, String> {
        if self.lexer.contains_esc {
            return Err(self.raise(self.lexer.start, "Escape sequence in keyword new"));
        }
        let mut node = self.start_node();
        self.next()?;
        if self.ecma_version >= 6 && self.lexer.kind == Type::Dot {
            let mut meta =
                self.start_node_at(node.get("start").and_then(Value::as_u64).unwrap_or(0) as usize);
            meta.insert("name".into(), json!("new"));
            node.insert("meta".into(), self.finish_node(meta, "Identifier"));
            self.next()?;
            let contains_esc = self.lexer.contains_esc;
            node.insert("property".into(), self.parse_ident(true)?);
            let name = node
                .get("property")
                .and_then(|property| property.get("name"))
                .and_then(Value::as_str)
                .unwrap_or("");
            if name != "target" {
                return Err(self.raise(
                    node.get("property")
                        .and_then(|p| p.get("start"))
                        .and_then(Value::as_u64)
                        .unwrap_or(0) as usize,
                    "The only valid meta property for new is 'new.target'",
                ));
            }
            if contains_esc {
                return Err(self.raise(
                    node.get("start").and_then(Value::as_u64).unwrap_or(0) as usize,
                    "'new.target' must not contain escaped characters",
                ));
            }
            if !self.allow_new_dot_target() {
                return Err(self.raise(
                    node.get("start").and_then(Value::as_u64).unwrap_or(0) as usize,
                    "'new.target' can only be used in functions and class static block",
                ));
            }
            return Ok(self.finish_node(node, "MetaProperty"));
        }
        let start_pos = self.lexer.start;
        let callee_atom = self.parse_expr_atom(None, false)?;
        let callee = self.parse_subscripts(callee_atom, start_pos, true, false)?;
        if node_type(&callee) == "Super" {
            return Err(self.raise(start_pos, "Invalid use of 'super'"));
        }
        node.insert("callee".into(), callee);
        if self.lexer.kind == Type::Relational {
            self.lexer.in_type = true;
            let type_arguments = self.ts_parse_type_arguments();
            self.lexer.in_type = false;
            let type_arguments = type_arguments?;
            node.insert("typeArguments".into(), type_arguments);
        }
        if self.eat(Type::ParenL)? {
            let arguments = self.parse_expr_list(Type::ParenR, true, false, None)?;
            node.insert("arguments".into(), Value::Array(arguments));
        } else {
            node.insert("arguments".into(), Value::Array(Vec::new()));
        }
        Ok(self.finish_node(node, "NewExpression"))
    }

    pub(crate) fn parse_expr_import(&mut self) -> Result<Value, String> {
        if self.lexer.contains_esc {
            return Err(self.raise(self.lexer.start, "Escape sequence in keyword import"));
        }
        let mut node = self.start_node();
        self.next()?;
        if self.lexer.kind == Type::ParenL {
            self.next()?;
            let source = self.parse_maybe_assign(false, None)?;
            node.insert("source".into(), source);
            if !self.eat(Type::ParenR)? {
                self.expect(Type::Comma)?;
                if !self.after_trailing_comma(Type::ParenR, false)? {
                    self.parse_maybe_assign(false, None)?;
                    if !self.eat(Type::ParenR)? {
                        self.expect(Type::Comma)?;
                        if !self.after_trailing_comma(Type::ParenR, false)? {
                            return Err(self.unexpected(self.lexer.start));
                        }
                    }
                }
            }
            return Ok(self.finish_node(node, "ImportExpression"));
        }
        if self.lexer.kind == Type::Dot {
            let start = node.get("start").and_then(Value::as_u64).unwrap_or(0) as usize;
            let mut meta = self.start_node_at(start);
            meta.insert("name".into(), json!("import"));
            node.insert("meta".into(), self.finish_node(meta, "Identifier"));
            self.next()?;
            let contains_esc = self.lexer.contains_esc;
            node.insert("property".into(), self.parse_ident(true)?);
            let name = node
                .get("property")
                .and_then(|property| property.get("name"))
                .and_then(Value::as_str)
                .unwrap_or("");
            if name != "meta" {
                return Err(self.raise(
                    node.get("property")
                        .and_then(|p| p.get("start"))
                        .and_then(Value::as_u64)
                        .unwrap_or(0) as usize,
                    "The only valid meta property for import is 'import.meta'",
                ));
            }
            if contains_esc {
                return Err(self.raise(start, "'import.meta' must not contain escaped characters"));
            }
            return Ok(self.finish_node(node.clone(), "MetaProperty"));
        }
        Err(self.unexpected(self.lexer.start))
    }

    pub(crate) fn parse_function(
        &mut self,
        mut node: Node,
        flags: u32,
        allow_expression_body: bool,
        is_async: bool,
        _for_init: bool,
    ) -> Result<Value, String> {
        self.init_function(&mut node);
        if self.lexer.kind == Type::Star && flags & FUNC_HANGING_STATEMENT != 0 {
            return Err(self.unexpected(self.lexer.start));
        }
        node.insert("generator".into(), json!(self.eat(Type::Star)?));
        node.insert("async".into(), json!(is_async));
        if flags & FUNC_STATEMENT != 0 {
            let id = if flags & FUNC_NULLABLE_ID != 0 && self.lexer.kind != Type::Name {
                Value::Null
            } else {
                self.parse_ident(false)?
            };
            node.insert("id".into(), id);
        }
        let old_yield = self.yield_pos;
        let old_await = self.await_pos;
        let old_await_ident = self.await_ident_pos;
        self.yield_pos = 0;
        self.await_pos = 0;
        self.await_ident_pos = 0;
        let generator = node
            .get("generator")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        self.enter_scope(function_flags(is_async, generator));
        if flags & FUNC_STATEMENT == 0 {
            node.insert(
                "id".into(),
                if self.lexer.kind == Type::Name {
                    self.parse_ident(false)?
                } else {
                    Value::Null
                },
            );
        }
        if self.lexer.kind == Type::Relational {
            let type_parameters = self.ts_parse_type_parameters()?;
            node.insert("typeParameters".into(), type_parameters);
        }
        self.expect(Type::ParenL)?;
        let params = self.parse_binding_list(Type::ParenR, false, self.ecma_version >= 8)?;
        node.insert("params".into(), Value::Array(params));
        self.check_yield_await_in_default_params()?;
        if let Some(return_type) = self.ts_parse_return_type()? {
            node.insert("returnType".into(), return_type);
        }
        if flags & FUNC_STATEMENT != 0 && !allow_expression_body && self.lexer.kind != Type::BraceL
        {
            self.semicolon()?;
            self.yield_pos = old_yield;
            self.await_pos = old_await;
            self.await_ident_pos = old_await_ident;
            return Ok(self.finish_node(node, "TSDeclareFunction"));
        }
        self.parse_function_body(&mut node, allow_expression_body, false)?;
        self.yield_pos = old_yield;
        self.await_pos = old_await;
        self.await_ident_pos = old_await_ident;
        Ok(self.finish_node(
            node,
            if flags & FUNC_STATEMENT != 0 {
                "FunctionDeclaration"
            } else {
                "FunctionExpression"
            },
        ))
    }

    pub(crate) fn parse_class(&mut self, node: Node, is_statement: bool) -> Result<Value, String> {
        self.parse_class_with_node(node, is_statement)
    }

    pub(crate) fn parse_class_with_node(
        &mut self,
        mut node: Node,
        is_statement: bool,
    ) -> Result<Value, String> {
        self.next()?;
        let old_strict = self.strict;
        self.strict = true;
        if self.lexer.kind == Type::Name {
            let id = self.parse_ident(false)?;
            if is_statement {
                self.check_lval_simple_bind(&id, BIND_LEXICAL, None)?;
            }
            node.insert("id".into(), id);
            if self.lexer.kind == Type::Relational {
                let type_parameters = self.ts_parse_type_parameters()?;
                node.insert("typeParameters".into(), type_parameters);
            }
        } else if is_statement {
            return Err(self.unexpected(self.lexer.start));
        } else {
            node.insert("id".into(), Value::Null);
        }
        let super_class = if self.eat(Type::Extends)? {
            self.no_ts_instantiation = true;
            let mut super_class = self.parse_expr_subscripts(None, false)?;
            self.no_ts_instantiation = false;
            if self.lexer.kind == Type::Relational {
                self.lexer.in_type = true;
                let arguments = self.ts_parse_type_arguments();
                self.lexer.in_type = false;
                if let Ok(arguments) = arguments {
                    if is_statement {
                        node.insert("superTypeParameters".into(), arguments);
                    } else {
                        let start = node_start(&super_class);
                        let mut wrapped = self.start_node_at(start);
                        wrapped.insert("expression".into(), super_class);
                        wrapped.insert("typeArguments".into(), arguments);
                        super_class = self.finish_node(wrapped, "TSInstantiationExpression");
                    }
                }
            }
            super_class
        } else {
            Value::Null
        };
        let allows_direct_super = !super_class.is_null();
        node.insert("superClass".into(), super_class);
        let previous_allows_direct_super = self.class_constructor_allows_super;
        self.class_constructor_allows_super = allows_direct_super;
        let mut implements: Vec<Value> = Vec::new();
        if self.eat_contextual("implements")? {
            loop {
                let heritage_start = self.lexer.start;
                let expression = self.parse_ident(true)?;
                let mut heritage = self.start_node_at(heritage_start);
                heritage.insert("expression".into(), expression);
                if self.lexer.kind == Type::Relational {
                    self.lexer.in_type = true;
                    let arguments = self.ts_parse_type_arguments();
                    self.lexer.in_type = false;
                    if let Ok(arguments) = arguments {
                        heritage.insert("typeParameters".into(), arguments);
                    }
                }
                implements.push(self.finish_node(heritage, "TSExpressionWithTypeArguments"));
                if !self.eat(Type::Comma)? {
                    break;
                }
            }
        }
        if !implements.is_empty() {
            node.insert("implements".into(), Value::Array(implements));
        }
        let mut body = self.start_node();
        body.insert("body".into(), Value::Array(Vec::new()));
        self.expect(Type::BraceL)?;
        let mut elements: Vec<Value> = Vec::new();
        while self.lexer.kind != Type::BraceR {
            if self.eat(Type::Semi)? {
                continue;
            }
            let element = self.parse_class_element()?;
            elements.push(element);
        }
        self.strict = old_strict;
        self.class_constructor_allows_super = previous_allows_direct_super;
        self.next()?;
        body.insert("body".into(), Value::Array(elements));
        node.insert("body".into(), self.finish_node(body, "ClassBody"));
        Ok(self.finish_node(
            node,
            if is_statement {
                "ClassDeclaration"
            } else {
                "ClassExpression"
            },
        ))
    }

    pub(crate) fn parse_class_element(&mut self) -> Result<Value, String> {
        let mut node = self.start_node();
        let mut accessibility: Option<String> = None;
        let mut is_declare = false;
        let mut is_readonly = false;
        let mut is_override = false;
        let mut is_abstract = false;
        let mut is_accessor = false;
        let mut is_static = false;
        loop {
            match self.word().as_deref() {
                Some("static") if !self.lexer.contains_esc => {
                    let snapshot = self.lexer.snapshot();
                    self.next()?;
                    if self.ecma_version >= 13 && self.eat(Type::BraceL)? {
                        return self.parse_class_static_block(&mut node);
                    }
                    if !(self.is_class_element_name_start() || self.lexer.kind == Type::Star) {
                        self.lexer.restore(snapshot);
                        break;
                    }
                    is_static = true;
                }
                Some("private") | Some("public") | Some("protected")
                    if !self.lexer.contains_esc =>
                {
                    accessibility = self.word();
                    self.next()?;
                }
                Some("declare") if !self.lexer.contains_esc => {
                    is_declare = true;
                    self.next()?;
                }
                Some("readonly") if !self.lexer.contains_esc => {
                    is_readonly = true;
                    self.next()?;
                }
                Some("override") if !self.lexer.contains_esc => {
                    is_override = true;
                    self.next()?;
                }
                Some("abstract") if !self.lexer.contains_esc => {
                    is_abstract = true;
                    self.next()?;
                }
                Some("accessor") if !self.lexer.contains_esc => {
                    is_accessor = true;
                    self.next()?;
                }
                _ => break,
            }
        }
        if let Some(accessibility) = accessibility {
            node.insert("accessibility".into(), json!(accessibility));
        }
        if is_declare {
            node.insert("declare".into(), json!(true));
        }
        if is_readonly {
            node.insert("readonly".into(), json!(true));
        }
        if is_override {
            node.insert("override".into(), json!(true));
        }
        if is_abstract {
            node.insert("abstract".into(), json!(true));
        }
        if is_accessor {
            node.insert("accessor".into(), json!(true));
        }
        let mut key_name = String::new();
        let mut is_generator = false;
        let mut is_async = false;
        let mut kind = "method".to_string();
        node.insert("static".into(), json!(is_static));
        if key_name.is_empty() && self.ecma_version >= 8 && self.eat_contextual("async")? {
            if (self.is_class_element_name_start() || self.lexer.kind == Type::Star)
                && !self.can_insert_semicolon()
            {
                is_async = true;
            } else {
                key_name = "async".into();
            }
        }
        if key_name.is_empty() && (self.ecma_version >= 9 || !is_async) && self.eat(Type::Star)? {
            is_generator = true;
        }
        if key_name.is_empty() && !is_async && !is_generator {
            let last_value = self.word();
            if self.eat_contextual("get")? || self.eat_contextual("set")? {
                if self.is_class_element_name_start() {
                    kind = last_value.unwrap_or_default();
                } else {
                    key_name = last_value.unwrap_or_default();
                }
            }
        }
        if !key_name.is_empty() {
            node.insert("computed".into(), json!(false));
            let mut key = self.start_node_at(self.lexer.last_tok_start);
            key.insert("name".into(), json!(key_name));
            node.insert("key".into(), self.finish_node(key, "Identifier"));
        } else if self.lexer.kind == Type::PrivateId {
            node.insert("computed".into(), json!(false));
            node.insert("key".into(), self.parse_private_ident()?);
        } else {
            self.parse_property_name(&mut node)?;
        }
        let computed = node
            .get("computed")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let key = node.get("key").cloned().unwrap_or(Value::Null);
        let key_is_constructor = !computed
            && ((node_type(&key) == "Identifier"
                && key.get("name").and_then(Value::as_str) == Some("constructor"))
                || (node_type(&key) == "Literal"
                    && key.get("value").and_then(Value::as_str) == Some("constructor")));
        let method_form = self.lexer.kind == Type::ParenL
            || self.lexer.kind == Type::Relational
            || kind != "method"
            || is_generator
            || is_async;
        if method_form {
            let is_constructor = !is_static && key_is_constructor;
            let allows_direct_super = is_constructor && self.class_constructor_allows_super;
            node.insert(
                "kind".into(),
                json!(if is_constructor {
                    "constructor"
                } else {
                    kind.as_str()
                }),
            );
            if self.lexer.kind == Type::Relational {
                let type_parameters = self.ts_parse_type_parameters()?;
                node.insert("typeParameters".into(), type_parameters);
            }
            let mut value = self.start_node();
            self.init_function(&mut value);
            value.insert("generator".into(), json!(is_generator));
            value.insert("async".into(), json!(is_async));
            self.enter_scope(
                function_flags(is_async, is_generator)
                    | SCOPE_SUPER
                    | if allows_direct_super {
                        SCOPE_DIRECT_SUPER
                    } else {
                        0
                    },
            );
            self.expect(Type::ParenL)?;
            let previous_parameter_properties = self.allow_parameter_properties;
            self.allow_parameter_properties = true;
            let params = self.parse_binding_list(Type::ParenR, false, self.ecma_version >= 8);
            self.allow_parameter_properties = previous_parameter_properties;
            value.insert("params".into(), Value::Array(params?));
            if let Some(return_type) = self.ts_parse_return_type()? {
                value.insert("returnType".into(), return_type);
            }
            let bodyless = self.lexer.kind != Type::BraceL;
            if bodyless {
                self.semicolon()?;
                self.exit_scope();
                node.insert("value".into(), self.finish_node(value, "TSDeclareMethod"));
            } else {
                self.parse_function_body(&mut value, false, true)?;
                node.insert(
                    "value".into(),
                    self.finish_node(value, "FunctionExpression"),
                );
            }
            return Ok(self.finish_node(node, "MethodDefinition"));
        }
        if self.lexer.kind == Type::Question {
            self.next()?;
            node.insert("optional".into(), json!(true));
        } else if self.lexer.kind == Type::Prefix {
            let is_bang = matches!(&self.lexer.value, crate::lexer::Value::Op(op) if crate::lexer::spell(op) == "!");
            if is_bang {
                self.next()?;
                node.insert("definite".into(), json!(true));
            }
        }
        if self.lexer.kind == Type::Colon {
            let annotation = self.ts_parse_type_annotation()?;
            node.insert("typeAnnotation".into(), annotation);
        }
        if self.eat(Type::Eq)? {
            self.enter_scope(SCOPE_CLASS_FIELD_INIT | SCOPE_SUPER);
            node.insert("value".into(), self.parse_maybe_assign(false, None)?);
            self.exit_scope();
        } else {
            node.insert("value".into(), Value::Null);
        }
        self.semicolon()?;
        Ok(self.finish_node(node, "PropertyDefinition"))
    }

    pub(crate) fn is_class_element_name_start(&self) -> bool {
        matches!(
            self.lexer.kind,
            Type::Name | Type::PrivateId | Type::Num | Type::String | Type::BracketL
        ) || self.lexer.kind.keyword().is_some()
    }

    pub(crate) fn parse_class_static_block(&mut self, node: &mut Node) -> Result<Value, String> {
        node.insert("body".into(), Value::Array(Vec::new()));
        let old_labels = self.labels.clone();
        self.labels = Vec::new();
        self.enter_scope(SCOPE_CLASS_STATIC_BLOCK | SCOPE_SUPER);
        let mut body: Vec<Value> = Vec::new();
        while self.lexer.kind != Type::BraceR {
            body.push(self.parse_statement(None, false)?);
        }
        self.next()?;
        self.exit_scope();
        self.labels = old_labels;
        node.insert("body".into(), Value::Array(body));
        Ok(self.finish_node(node.clone(), "StaticBlock"))
    }

    pub(crate) fn parse_yield(&mut self, for_init: bool) -> Result<Value, String> {
        if self.yield_pos == 0 {
            self.yield_pos = self.lexer.start;
        }
        let mut node = self.start_node();
        self.next()?;
        let no_argument = self.lexer.kind == Type::Semi
            || self.can_insert_semicolon()
            || (self.lexer.kind != Type::Star && !self.lexer.kind.starts_expr());
        if no_argument {
            node.insert("delegate".into(), json!(false));
            node.insert("argument".into(), Value::Null);
        } else {
            let delegate = self.eat(Type::Star)?;
            node.insert("delegate".into(), json!(delegate));
            node.insert("argument".into(), self.parse_maybe_assign(for_init, None)?);
        }
        Ok(self.finish_node(node, "YieldExpression"))
    }

    pub(crate) fn parse_await(&mut self, for_init: bool) -> Result<Value, String> {
        if self.await_pos == 0 {
            self.await_pos = self.lexer.start;
        }
        let mut node = self.start_node();
        self.next()?;
        node.insert(
            "argument".into(),
            self.parse_maybe_unary(None, true, false, for_init)?,
        );
        Ok(self.finish_node(node, "AwaitExpression"))
    }

    pub(crate) fn parse_break_continue_statement(
        &mut self,
        node: &mut Node,
        kind: Type,
    ) -> Result<Value, String> {
        let is_break = kind == Type::Break;
        let keyword = if is_break { "break" } else { "continue" };
        self.next()?;
        if self.eat(Type::Semi)? || self.insert_semicolon() {
            node.insert("label".into(), Value::Null);
        } else if self.lexer.kind != Type::Name {
            return Err(self.unexpected(self.lexer.start));
        } else {
            let label = self.parse_ident(false)?;
            node.insert("label".into(), label);
            self.semicolon()?;
        }
        let mut found = self.labels.len();
        for (index, label) in self.labels.iter().enumerate() {
            let matches = match node.get("label") {
                None | Some(Value::Null) => true,
                Some(Value::Object(object)) => {
                    object.get("name").and_then(Value::as_str) == label.name.as_deref()
                }
                _ => false,
            };
            if matches {
                let labelled = label.name.is_some();
                if label.kind.is_some() && (is_break || label.kind == Some("loop")) {
                    found = index;
                    break;
                }
                if labelled && is_break {
                    found = index;
                    break;
                }
            }
        }
        if found == self.labels.len() {
            let start = node.get("start").and_then(Value::as_u64).unwrap_or(0) as usize;
            return Err(self.raise(start, &format!("Unsyntactic {keyword}")));
        }
        Ok(self.finish_node(
            node.clone(),
            if is_break {
                "BreakStatement"
            } else {
                "ContinueStatement"
            },
        ))
    }

    pub(crate) fn parse_labeled_statement(
        &mut self,
        node: &mut Node,
        maybe_name: Option<String>,
        expression: Value,
        context: Option<&str>,
    ) -> Result<Value, String> {
        let name = maybe_name.clone().unwrap_or_default();
        for label in &self.labels {
            if label.name.as_deref() == Some(name.as_str()) {
                let start = expression
                    .as_object()
                    .and_then(|object| object.get("start"))
                    .and_then(Value::as_u64)
                    .unwrap_or(0) as usize;
                return Err(self.raise(start, &format!("Label '{name}' is already declared")));
            }
        }
        let kind = if self.lexer.kind.is_loop() {
            Some("loop")
        } else if self.lexer.kind == Type::Switch {
            Some("switch")
        } else {
            None
        };
        let start = node.get("start").and_then(Value::as_u64).unwrap_or(0) as usize;
        for label in self.labels.iter_mut().rev() {
            if label.statement_start == start {
                label.statement_start = self.lexer.start;
                label.kind = kind;
            } else {
                break;
            }
        }
        self.labels.push(Label {
            name: Some(name.clone()),
            kind,
            statement_start: self.lexer.start,
        });
        let inner_context = match context {
            Some(existing) if existing.contains("label") => existing.to_string(),
            Some(existing) => format!("{existing}label"),
            None => "label".into(),
        };
        let body = self.parse_statement(Some(&inner_context), false)?;
        self.labels.pop();
        node.insert("body".into(), body);
        node.insert("label".into(), expression);
        Ok(self.finish_node(node.clone(), "LabeledStatement"))
    }

    pub(crate) fn parse_block_node(
        &mut self,
        create_scope: bool,
        mut node: Node,
    ) -> Result<Value, String> {
        node.insert("body".into(), Value::Array(Vec::new()));
        self.expect(Type::BraceL)?;
        if create_scope {
            self.enter_scope(0);
        }
        let mut body: Vec<Value> = Vec::new();
        while self.lexer.kind != Type::BraceR {
            let statement = self.parse_statement(None, false)?;
            body.push(statement);
        }
        self.next()?;
        if create_scope {
            self.exit_scope();
        }
        node.insert("body".into(), Value::Array(body));
        Ok(self.finish_node(node, "BlockStatement"))
    }

    pub(crate) fn parse_var_statement(
        &mut self,
        node: &mut Node,
        kind_override: Option<&str>,
    ) -> Result<Value, String> {
        let kind = match kind_override {
            Some(kind) => kind.to_string(),
            None => self
                .word()
                .unwrap_or_else(|| self.lexer.kind.keyword().unwrap_or("").to_string()),
        };
        self.next()?;
        self.parse_var(node, false, &kind)?;
        self.semicolon()?;
        Ok(self.finish_node(node.clone(), "VariableDeclaration"))
    }

    // Filled in by the next batches.

    // ---- expressions (acorn pp$5) ---------------------------------------------------------

    pub fn parse_expression(
        &mut self,
        for_init: bool,
        errors: Option<&mut DestructuringErrors>,
    ) -> Result<Value, String> {
        let start_pos = self.lexer.start;
        let mut expression = self.parse_maybe_assign(for_init, errors)?;
        if self.lexer.kind == Type::Comma {
            let mut node = self.start_node_at(start_pos);
            let mut expressions = vec![expression];
            while self.eat(Type::Comma)? {
                expressions.push(self.parse_maybe_assign(for_init, None)?);
            }
            node.insert("expressions".into(), Value::Array(expressions));
            expression = self.finish_node(node, "SequenceExpression");
        }
        Ok(expression)
    }

    pub(crate) fn parse_maybe_assign(
        &mut self,
        for_init: bool,
        errors: Option<&mut DestructuringErrors>,
    ) -> Result<Value, String> {
        if self.is_contextual("yield") && self.in_generator() {
            return self.parse_yield(false);
        }
        let mut own = false;
        let mut old_paren_assign = -1;
        let mut old_trailing_comma = -1;
        let mut old_double_proto = -1;
        let mut owned = DestructuringErrors::new();
        let errors_ref: &mut DestructuringErrors = match errors {
            Some(existing) => {
                old_paren_assign = existing.parenthesized_assign;
                old_trailing_comma = existing.trailing_comma;
                old_double_proto = existing.double_proto;
                existing.parenthesized_assign = -1;
                existing.trailing_comma = -1;
                existing
            }
            None => {
                own = true;
                &mut owned
            }
        };
        let start_pos = self.lexer.start;
        if self.lexer.kind == Type::ParenL || self.lexer.kind == Type::Name {
            self.potential_arrow_at = self.lexer.start as isize;
            self.potential_arrow_in_for_await = for_init;
        }
        let mut left = self.parse_maybe_conditional(for_init, errors_ref)?;
        if self.lexer.kind.is_assign() {
            let mut node = self.start_node_at(start_pos);
            let operator = match &self.lexer.value {
                TokValue::Op(op) => spell(op),
                _ => self.lexer.kind.keyword().unwrap_or("").to_string(),
            };
            node.insert("operator".into(), json!(operator));
            if self.lexer.kind == Type::Eq {
                left = self.to_assignable(&left, false, Some(errors_ref))?;
            }
            if !own {
                errors_ref.parenthesized_assign = -1;
                errors_ref.trailing_comma = -1;
                errors_ref.double_proto = -1;
            }
            let left_start = left
                .as_object()
                .and_then(|object| object.get("start"))
                .and_then(Value::as_u64)
                .unwrap_or(0) as isize;
            if errors_ref.shorthand_assign >= left_start {
                errors_ref.shorthand_assign = -1;
            }
            if self.lexer.kind == Type::Eq {
                self.check_lval_pattern(&left)?;
            } else {
                self.check_lval_simple(&left)?;
            }
            node.insert("left".into(), left);
            self.next()?;
            node.insert("right".into(), self.parse_maybe_assign(for_init, None)?);
            if old_double_proto > -1 {
                errors_ref.double_proto = old_double_proto;
            }
            return Ok(self.finish_node(node, "AssignmentExpression"));
        }
        if own {
            self.check_expression_errors(errors_ref, true)?;
        }
        if old_paren_assign > -1 {
            errors_ref.parenthesized_assign = old_paren_assign;
        }
        if old_trailing_comma > -1 {
            errors_ref.trailing_comma = old_trailing_comma;
        }
        Ok(left)
    }

    pub(crate) fn parse_maybe_conditional(
        &mut self,
        for_init: bool,
        errors: &mut DestructuringErrors,
    ) -> Result<Value, String> {
        let start_pos = self.lexer.start;
        let expression = self.parse_expr_ops(for_init, errors)?;
        if self.check_expression_errors(errors, false)? {
            return Ok(expression);
        }
        let is_arrow = node_type(&expression) == "ArrowFunctionExpression"
            && node_start(&expression) == start_pos;
        if !is_arrow && self.eat(Type::Question)? {
            let mut node = self.start_node_at(start_pos);
            node.insert("test".into(), expression);
            node.insert("consequent".into(), self.parse_maybe_assign(false, None)?);
            self.expect(Type::Colon)?;
            node.insert("alternate".into(), self.parse_maybe_assign(for_init, None)?);
            return Ok(self.finish_node(node, "ConditionalExpression"));
        }
        Ok(expression)
    }

    pub(crate) fn parse_expr_ops(
        &mut self,
        for_init: bool,
        errors: &mut DestructuringErrors,
    ) -> Result<Value, String> {
        let start_pos = self.lexer.start;
        let expression = self.parse_maybe_unary(Some(errors), false, false, for_init)?;
        if self.check_expression_errors(errors, false)? {
            return Ok(expression);
        }
        if node_start(&expression) == start_pos
            && node_type(&expression) == "ArrowFunctionExpression"
        {
            return Ok(expression);
        }
        self.parse_expr_op(expression, start_pos, -1, for_init)
    }

    pub(crate) fn parse_expr_op(
        &mut self,
        left: Value,
        left_start: usize,
        min_prec: i32,
        for_init: bool,
    ) -> Result<Value, String> {
        if !self.can_insert_semicolon() {
            if let Some(converted) = self.ts_parse_as_expression(left.clone(), left_start)? {
                return self.parse_expr_op(converted, left_start, min_prec, for_init);
            }
        }
        let mut prec = match self.lexer.kind.binop() {
            Some(prec) => i32::from(prec),
            None => return Ok(left),
        };
        if for_init && self.lexer.kind == Type::In {
            return Ok(left);
        }
        if prec <= min_prec {
            return Ok(left);
        }
        let logical = matches!(self.lexer.kind, Type::LogicalOr | Type::LogicalAnd);
        let coalesce = self.lexer.kind == Type::Coalesce;
        if coalesce {
            prec = i32::from(Type::LogicalAnd.binop().unwrap_or(2));
        }
        let operator = match &self.lexer.value {
            TokValue::Op(op) => spell(op),
            _ => self.lexer.kind.keyword().unwrap_or("").to_string(),
        };
        self.next()?;
        let start_pos = self.lexer.start;
        let unary = self.parse_maybe_unary(None, false, false, for_init)?;
        let right = self.parse_expr_op(unary, start_pos, prec, for_init)?;
        let mut node = self.start_node_at(left_start);
        if node_type(&right) == "PrivateIdentifier" {
            return Err(self.raise(
                node_start(&right),
                "Private identifier can only be left side of binary expression",
            ));
        }
        node.insert("left".into(), left);
        node.insert("operator".into(), json!(operator));
        node.insert("right".into(), right);
        let combined = self.finish_node(
            node,
            if logical || coalesce {
                "LogicalExpression"
            } else {
                "BinaryExpression"
            },
        );
        if (logical && self.lexer.kind == Type::Coalesce)
            || (coalesce && matches!(self.lexer.kind, Type::LogicalOr | Type::LogicalAnd))
        {
            return Err(self.raise(
                self.lexer.start,
                "Logical expressions and coalesce expressions cannot be mixed. Wrap either by parentheses",
            ));
        }
        self.parse_expr_op(combined, left_start, min_prec, for_init)
    }

    pub(crate) fn parse_maybe_unary(
        &mut self,
        errors: Option<&mut DestructuringErrors>,
        saw_unary: bool,
        inc_dec: bool,
        for_init: bool,
    ) -> Result<Value, String> {
        let start_pos = self.lexer.start;
        let mut saw_unary = saw_unary;
        let mut expression;
        if self.is_contextual("await") && self.can_await() {
            expression = self.parse_await(for_init)?;
            saw_unary = true;
        } else if self.lexer.kind.prefix() {
            let mut node = self.start_node();
            let update = self.lexer.kind == Type::IncDec;
            let operator = operator_text(&self.lexer.value, self.lexer.kind);
            node.insert("operator".into(), json!(operator));
            node.insert("prefix".into(), json!(true));
            self.next()?;
            node.insert(
                "argument".into(),
                self.parse_maybe_unary(None, true, update, for_init)?,
            );
            if let Some(errors) = errors {
                self.check_expression_errors(errors, true)?;
            }
            if update {
                let argument = node.get("argument").cloned().unwrap_or(Value::Null);
                self.check_lval_simple(&argument)?;
            }
            expression = self.finish_node(
                node,
                if update {
                    "UpdateExpression"
                } else {
                    "UnaryExpression"
                },
            );
        } else {
            expression = self.parse_expr_subscripts(errors, for_init)?;
            while self.lexer.kind.postfix() && !self.can_insert_semicolon() {
                let mut node = self.start_node_at(start_pos);
                node.insert(
                    "operator".into(),
                    json!(operator_text(&self.lexer.value, self.lexer.kind)),
                );
                node.insert("prefix".into(), json!(false));
                node.insert("argument".into(), expression);
                self.next()?;
                expression = self.finish_node(node, "UpdateExpression");
            }
        }
        let is_arrow = node_type(&expression) == "ArrowFunctionExpression"
            && node_start(&expression) == start_pos;
        if !inc_dec && !is_arrow && self.eat(Type::StarStar)? {
            if saw_unary {
                return Err(self.unexpected(self.lexer.last_tok_start));
            }
            let right = self.parse_maybe_unary(None, false, false, for_init)?;
            let mut node = self.start_node_at(start_pos);
            if node_type(&right) == "PrivateIdentifier" {
                return Err(self.raise(
                    node_start(&right),
                    "Private identifier can only be left side of binary expression",
                ));
            }
            node.insert("left".into(), expression);
            node.insert("operator".into(), json!("**"));
            node.insert("right".into(), right);
            expression = self.finish_node(node, "BinaryExpression");
        }
        Ok(expression)
    }

    pub(crate) fn parse_expr_subscripts(
        &mut self,
        errors: Option<&mut DestructuringErrors>,
        for_init: bool,
    ) -> Result<Value, String> {
        let start_pos = self.lexer.start;
        let expression = self.parse_expr_atom(errors, for_init)?;
        if node_type(&expression) == "ArrowFunctionExpression"
            && spell(&self.lexer.input[self.lexer.last_tok_start..self.lexer.last_tok_end]) != ")"
        {
            return Ok(expression);
        }
        self.parse_subscripts(expression, start_pos, false, for_init)
    }

    pub(crate) fn parse_subscripts(
        &mut self,
        mut base: Value,
        start_pos: usize,
        no_calls: bool,
        for_init: bool,
    ) -> Result<Value, String> {
        let maybe_async_arrow = base
            .as_object()
            .and_then(|object| object.get("name"))
            .and_then(Value::as_str)
            == Some("async")
            && node_type(&base) == "Identifier"
            && node_end(&base) == self.lexer.last_tok_end
            && !self.can_insert_semicolon()
            && node_end(&base) - node_start(&base) == 5
            && self.potential_arrow_at == node_start(&base) as isize;
        let mut optional_chained = false;
        loop {
            let element = self.parse_subscript(
                &base,
                start_pos,
                no_calls,
                maybe_async_arrow,
                optional_chained,
                for_init,
            )?;
            let optional = element
                .as_object()
                .and_then(|object| object.get("optional"))
                .and_then(Value::as_bool)
                .unwrap_or(false);
            if optional {
                optional_chained = true;
            }
            if element == base || node_type(&element) == "ArrowFunctionExpression" {
                if optional_chained {
                    let mut chain = self.start_node_at(start_pos);
                    chain.insert("expression".into(), element);
                    return Ok(self.finish_node(chain, "ChainExpression"));
                }
                return Ok(element);
            }
            base = element;
        }
    }

    pub(crate) fn parse_subscript(
        &mut self,
        base: &Value,
        start_pos: usize,
        no_calls: bool,
        maybe_async_arrow: bool,
        optional_chained: bool,
        for_init: bool,
    ) -> Result<Value, String> {
        let optional = self.eat(Type::QuestionDot)?;
        if no_calls && optional {
            return Err(self.raise(
                self.lexer.last_tok_start,
                "Optional chaining cannot appear in the callee of new expressions",
            ));
        }
        let computed = self.eat(Type::BracketL)?;
        if computed
            || (optional && self.lexer.kind != Type::ParenL && self.lexer.kind != Type::BackQuote)
            || self.eat(Type::Dot)?
        {
            let mut node = self.start_node_at(start_pos);
            node.insert("object".into(), base.clone());
            if computed {
                node.insert("property".into(), self.parse_expression(false, None)?);
                self.expect(Type::BracketR)?;
            } else if self.lexer.kind == Type::PrivateId && node_type(base) != "Super" {
                node.insert("property".into(), self.parse_private_ident()?);
            } else {
                node.insert("property".into(), self.parse_ident(true)?);
            }
            node.insert("computed".into(), json!(computed));
            node.insert("optional".into(), json!(optional));
            return Ok(self.finish_node(node, "MemberExpression"));
        }
        if !no_calls && !self.no_ts_instantiation && self.at_lt() {
            let snapshot = self.lexer.snapshot();
            let type_start = self.lexer.start;
            let type_arguments = {
                self.lexer.in_type = true;
                let parsed = self.ts_parse_type_arguments();
                self.lexer.in_type = false;
                parsed
            };
            if let Ok(type_arguments) = type_arguments {
                if self.lexer.kind == Type::ParenL {
                    self.expect(Type::ParenL)?;
                    let mut node = self.start_node_at(start_pos);
                    node.insert("callee".into(), base.clone());
                    node.insert("arguments".into(), Value::Array(Vec::new()));
                    if optional_chained || optional {
                        node.insert("optional".into(), json!(optional));
                    }
                    node.insert("typeArguments".into(), type_arguments.clone());
                    let old_yield = self.yield_pos;
                    let old_await = self.await_pos;
                    let old_await_ident = self.await_ident_pos;
                    self.yield_pos = 0;
                    self.await_pos = 0;
                    self.await_ident_pos = 0;
                    let mut errors = DestructuringErrors::new();
                    let expr_list =
                        self.parse_expr_list(Type::ParenR, true, false, Some(&mut errors))?;
                    self.check_expression_errors(&errors, true)?;
                    self.yield_pos = old_yield.max(self.yield_pos);
                    self.await_pos = old_await.max(self.await_pos);
                    self.await_ident_pos = old_await_ident.max(self.await_ident_pos);
                    node.insert("arguments".into(), Value::Array(expr_list));
                    return Ok(self.finish_node(node, "CallExpression"));
                }
                if self.lexer.kind == Type::BackQuote {
                    let mut node = self.start_node_at(start_pos);
                    node.insert("tag".into(), base.clone());
                    node.insert("quasi".into(), self.parse_template(true)?);
                    node.insert("typeArguments".into(), type_arguments);
                    return Ok(self.finish_node(node, "TaggedTemplateExpression"));
                }
                let mut node = self.start_node_at(type_start);
                node.insert("expression".into(), base.clone());
                node.insert("typeArguments".into(), type_arguments);
                return Ok(self.finish_node(node, "TSInstantiationExpression"));
            }
            self.lexer.restore(snapshot);
        }
        if !no_calls && self.eat(Type::ParenL)? {
            let old_yield = self.yield_pos;
            let old_await = self.await_pos;
            let old_await_ident = self.await_ident_pos;
            self.yield_pos = 0;
            self.await_pos = 0;
            self.await_ident_pos = 0;
            let mut errors = DestructuringErrors::new();
            let expr_list = self.parse_expr_list(Type::ParenR, true, false, Some(&mut errors))?;
            if maybe_async_arrow
                && !optional
                && !self.can_insert_semicolon()
                && self.eat(Type::Arrow)?
            {
                self.check_pattern_errors(&errors, false)?;
                if self.await_ident_pos > 0 {
                    return Err(self.raise(
                        self.await_ident_pos,
                        "Cannot use 'await' as identifier inside an async function",
                    ));
                }
                self.yield_pos = old_yield;
                self.await_pos = old_await;
                self.await_ident_pos = old_await_ident;
                return self.parse_arrow_expression(
                    self.start_node_at(start_pos),
                    expr_list,
                    true,
                    for_init,
                );
            }
            self.check_expression_errors(&errors, true)?;
            self.yield_pos = old_yield.max(self.yield_pos);
            self.await_pos = old_await.max(self.await_pos);
            self.await_ident_pos = old_await_ident.max(self.await_ident_pos);
            let mut node = self.start_node_at(start_pos);
            node.insert("callee".into(), base.clone());
            node.insert("arguments".into(), Value::Array(expr_list));
            node.insert("optional".into(), json!(optional));
            return Ok(self.finish_node(node, "CallExpression"));
        }
        if self.lexer.kind == Type::BackQuote {
            let mut node = self.start_node_at(start_pos);
            node.insert("tag".into(), base.clone());
            node.insert("quasi".into(), self.parse_template(true)?);
            return Ok(self.finish_node(node, "TaggedTemplateExpression"));
        }
        if let Some(non_null) = self.ts_parse_non_null(base.clone())? {
            return Ok(non_null);
        }
        Ok(base.clone())
    }

    pub(crate) fn at_lt(&self) -> bool {
        self.lexer.kind == Type::Relational
            && matches!(&self.lexer.value, TokValue::Op(op) if spell(op) == "<")
    }

    pub(crate) fn peek_kind_public(&mut self) -> Type {
        let snapshot = self.lexer.snapshot();
        let result = if self.next().is_ok() {
            self.lexer.kind
        } else {
            Type::Eof
        };
        self.lexer.restore(snapshot);
        result
    }

    pub(crate) fn ts_peek_word_public(&mut self) -> Option<String> {
        let snapshot = self.lexer.snapshot();
        let result = if self.next().is_ok() {
            self.word()
        } else {
            None
        };
        self.lexer.restore(snapshot);
        result
    }

    pub(crate) fn parse_binding_list_public(&mut self) -> Result<Vec<Value>, String> {
        self.parse_binding_list(Type::ParenR, false, true)
    }

    pub(crate) fn parse_maybe_unary_public(&mut self, for_init: bool) -> Result<Value, String> {
        self.parse_maybe_unary(None, false, false, for_init)
    }

    pub(crate) fn parse_arrow_expression_with_return(
        &mut self,
        mut node: Node,
        params: Vec<Value>,
        is_async: bool,
        _for_init: bool,
    ) -> Result<Value, String> {
        let old_yield = self.yield_pos;
        let old_await = self.await_pos;
        let old_await_ident = self.await_ident_pos;
        self.enter_scope(function_flags(is_async, false) | SCOPE_ARROW);
        self.init_function(&mut node);
        node.insert("async".into(), json!(is_async));
        self.yield_pos = 0;
        self.await_pos = 0;
        self.await_ident_pos = 0;
        let params = self.to_assignable_list(params, true)?;
        node.insert("params".into(), Value::Array(params));
        self.parse_function_body(&mut node, true, false)?;
        self.yield_pos = old_yield;
        self.await_pos = old_await;
        self.await_ident_pos = old_await_ident;
        Ok(self.finish_node(node, "ArrowFunctionExpression"))
    }

    pub(crate) fn parse_function_body_for_arrow(&mut self, node: &mut Node) -> Result<(), String> {
        self.enter_scope(function_flags(false, false) | SCOPE_ARROW);
        self.parse_function_body(node, true, false)
    }

    pub(crate) fn parse_maybe_assign_inner(&mut self, for_init: bool) -> Result<Value, String> {
        self.parse_maybe_assign(for_init, None)
    }

    pub(crate) fn parse_maybe_assign_inner_with_errors(
        &mut self,
        for_init: bool,
        errors: Option<&mut DestructuringErrors>,
    ) -> Result<Value, String> {
        self.parse_maybe_assign(for_init, errors)
    }

    pub(crate) fn parse_ident_inner(&mut self, liberal: bool) -> Result<Value, String> {
        self.parse_ident(liberal)
    }

    pub(crate) fn parse_binding_atom_inner(&mut self) -> Result<Value, String> {
        self.parse_binding_atom()
    }

    pub(crate) fn parse_maybe_default_inner(
        &mut self,
        start: usize,
        left: Option<Value>,
    ) -> Result<Value, String> {
        self.parse_maybe_default(start, left)
    }

    pub(crate) fn parse_ident(&mut self, liberal: bool) -> Result<Value, String> {
        let node = self.parse_ident_node()?;
        self.next_ignore(liberal)?;
        if !liberal {
            self.check_unreserved(&node)?;
            if node.get("name").and_then(Value::as_str) == Some("await")
                && self.await_ident_pos == 0
            {
                self.await_ident_pos =
                    node.get("start").and_then(Value::as_u64).unwrap_or(0) as usize;
            }
        }
        let start = node.get("start").and_then(Value::as_u64).unwrap_or(0) as usize;
        Ok(self.finish_node_at(node, "Identifier", self.lexer.last_tok_end.max(start)))
    }

    pub(crate) fn parse_ident_node(&mut self) -> Result<Node, String> {
        let mut node = self.start_node();
        if self.lexer.kind == Type::Name {
            node.insert("name".into(), json!(self.word().unwrap_or_default()));
        } else if let Some(keyword) = self.lexer.kind.keyword() {
            node.insert("name".into(), json!(keyword));
            if (keyword == "class" || keyword == "function")
                && (self.lexer.last_tok_end != self.lexer.last_tok_start + 1
                    || self.lexer.input.get(self.lexer.last_tok_start) != Some(&46))
            {
                self.lexer.context.pop();
            }
            self.lexer.kind = Type::Name;
        } else {
            return Err(self.unexpected(self.lexer.start));
        }
        Ok(node)
    }

    pub(crate) fn parse_private_ident(&mut self) -> Result<Value, String> {
        let mut node = self.start_node();
        if self.lexer.kind == Type::PrivateId {
            node.insert(
                "name".into(),
                json!(match &self.lexer.value {
                    TokValue::Word(word) => spell(word),
                    _ => String::new(),
                }),
            );
        } else {
            return Err(self.unexpected(self.lexer.start));
        }
        self.next()?;
        Ok(self.finish_node(node, "PrivateIdentifier"))
    }

    /// `parser.next(ignoreEscapeSequenceInKeyword)`.
    pub(crate) fn next_ignore(&mut self, ignore_escape: bool) -> Result<(), String> {
        if !ignore_escape {
            if let Some(keyword) = self.lexer.kind.keyword() {
                if self.lexer.contains_esc {
                    return Err(self.raise(
                        self.lexer.start,
                        &format!("Escape sequence in keyword {keyword}"),
                    ));
                }
            }
        }
        self.next()
    }

    pub(crate) fn check_unreserved(&self, node: &Node) -> Result<(), String> {
        let name = node.get("name").and_then(Value::as_str).unwrap_or("");
        let start = node.get("start").and_then(Value::as_u64).unwrap_or(0) as usize;
        if self.in_generator() && name == "yield" {
            return Err(self.raise(start, "Cannot use 'yield' as identifier inside a generator"));
        }
        if self.in_async() && name == "await" {
            return Err(self.raise(
                start,
                "Cannot use 'await' as identifier inside an async function",
            ));
        }
        if self.current_this_scope().flags & SCOPE_VAR == 0 && name == "arguments" {
            return Err(self.raise(start, "Cannot use 'arguments' in class field initializer"));
        }
        if self.in_class_static_block() && (name == "arguments" || name == "await") {
            return Err(self.raise(
                start,
                &format!("Cannot use {name} in class static initialization block"),
            ));
        }
        if crate::token::keyword_type(name).is_some() {
            return Err(self.raise(start, &format!("Unexpected keyword '{name}'")));
        }
        const STRICT_RESERVED: [&str; 13] = [
            "enum",
            "await",
            "implements",
            "interface",
            "let",
            "package",
            "private",
            "protected",
            "public",
            "static",
            "yield",
            "eval",
            "arguments",
        ];
        if STRICT_RESERVED.contains(&name) {
            if !self.in_async() && name == "await" {
                return Err(self.raise(
                    start,
                    "Cannot use keyword 'await' outside an async function",
                ));
            }
            if name == "eval" || name == "arguments" {
                return Err(self.raise(start, &format!("Binding '{name}' in strict mode")));
            }
            return Err(self.raise(start, &format!("The keyword '{name}' is reserved")));
        }
        Ok(())
    }
    pub(crate) fn parse_expr_atom(
        &mut self,
        errors: Option<&mut DestructuringErrors>,
        for_init: bool,
    ) -> Result<Value, String> {
        if self.lexer.kind == Type::Slash {
            self.lexer.read_regexp_token()?;
        }
        let can_be_arrow = self.potential_arrow_at == self.lexer.start as isize;
        match self.lexer.kind {
            Type::Super => {
                if !self.allow_super() {
                    return Err(self.raise(self.lexer.start, "'super' keyword outside a method"));
                }
                let node = self.start_node();
                self.next()?;
                if self.lexer.kind == Type::ParenL && !self.allow_direct_super() {
                    return Err(self.raise(
                        node.get("start").and_then(Value::as_u64).unwrap_or(0) as usize,
                        "super() call outside constructor of a subclass",
                    ));
                }
                if !matches!(self.lexer.kind, Type::Dot | Type::BracketL | Type::ParenL) {
                    return Err(self.unexpected(self.lexer.start));
                }
                Ok(self.finish_node(node, "Super"))
            }
            Type::This => {
                let node = self.start_node();
                self.next()?;
                Ok(self.finish_node(node, "ThisExpression"))
            }
            Type::Name => {
                let start_pos = self.lexer.start;
                let contains_esc = self.lexer.contains_esc;
                let id = self.parse_ident(false)?;
                if self.ecma_version >= 8
                    && !contains_esc
                    && id.get("name").and_then(Value::as_str) == Some("async")
                    && !self.can_insert_semicolon()
                    && self.eat(Type::Function)?
                {
                    self.lexer.override_context(crate::lexer::Ctx::FExpr);
                    return self.parse_function(
                        self.start_node_at(start_pos),
                        0,
                        false,
                        true,
                        for_init,
                    );
                }
                if can_be_arrow
                    && !self.can_insert_semicolon()
                    && id.get("name").and_then(Value::as_str) == Some("async")
                    && matches!(self.lexer.kind, Type::ParenL | Type::Relational)
                {
                    let snapshot = self.lexer.snapshot();
                    let type_parameters = if self.lexer.kind == Type::Relational {
                        self.ts_parse_type_parameters().ok()
                    } else {
                        None
                    };
                    if self.lexer.kind == Type::ParenL {
                        self.next()?;
                        if let Ok(mut params) = self.parse_binding_list(Type::ParenR, false, true) {
                            for param in &mut params {
                                if node_type(param) == "RestElement"
                                    && param.get("typeAnnotation").is_some()
                                {
                                    let argument =
                                        param.get("argument").cloned().unwrap_or(Value::Null);
                                    if let (Some(end), Some(end_loc)) = (
                                        argument.get("end").cloned(),
                                        argument.get("loc").and_then(|loc| loc.get("end")).cloned(),
                                    ) {
                                        if let Some(object) = param.as_object_mut() {
                                            object.insert("end".into(), end);
                                            if let Some(loc) =
                                                object.get_mut("loc").and_then(Value::as_object_mut)
                                            {
                                                loc.insert("end".into(), end_loc);
                                            }
                                        }
                                    }
                                }
                            }
                            if let Ok(return_type) = self.ts_parse_return_type() {
                                if self.lexer.kind == Type::Arrow {
                                    self.next()?;
                                    let mut arrow = self.ts_parse_arrow_with_return(
                                        self.start_node_at(start_pos),
                                        params,
                                        true,
                                        return_type,
                                    )?;
                                    if let Some(type_parameters) = type_parameters {
                                        if let Some(object) = arrow.as_object_mut()
                                            as Option<&mut serde_json::Map<String, Value>>
                                        {
                                            object.insert("typeParameters".into(), type_parameters);
                                        }
                                    }
                                    return Ok(arrow);
                                }
                            }
                        }
                    }
                    self.lexer.restore(snapshot);
                }
                if can_be_arrow && !self.can_insert_semicolon() {
                    if self.eat(Type::Arrow)? {
                        return self.parse_arrow_expression(
                            self.start_node_at(start_pos),
                            vec![id],
                            false,
                            for_init,
                        );
                    }
                    if self.ecma_version >= 8
                        && id.get("name").and_then(Value::as_str) == Some("async")
                        && self.lexer.kind == Type::Name
                        && !contains_esc
                        && (!self.potential_arrow_in_for_await
                            || self.word().as_deref() != Some("of")
                            || self.lexer.contains_esc)
                    {
                        let param = self.parse_ident(false)?;
                        if self.can_insert_semicolon() || !self.eat(Type::Arrow)? {
                            return Err(self.unexpected(self.lexer.start));
                        }
                        return self.parse_arrow_expression(
                            self.start_node_at(start_pos),
                            vec![param],
                            true,
                            for_init,
                        );
                    }
                }
                Ok(id)
            }
            Type::Regexp => {
                let (pattern, flags) = match &self.lexer.value {
                    TokValue::Regex { pattern, flags } => (pattern.clone(), flags.clone()),
                    _ => (Vec::new(), Vec::new()),
                };
                let mut node = self.parse_literal()?;
                if let Some(object) = node.as_object_mut() {
                    let mut regex = Map::new();
                    regex.insert("pattern".into(), json!(spell(&pattern)));
                    regex.insert("flags".into(), json!(spell(&flags)));
                    object.insert("regex".into(), Value::Object(regex));
                }
                Ok(node)
            }
            Type::Num | Type::String => self.parse_literal(),
            Type::Null | Type::True | Type::False => {
                let mut node = self.start_node();
                let value = if self.lexer.kind == Type::Null {
                    Value::Null
                } else {
                    json!(self.lexer.kind == Type::True)
                };
                node.insert("value".into(), value);
                node.insert("raw".into(), json!(self.lexer.kind.keyword().unwrap_or("")));
                self.next()?;
                Ok(self.finish_node(node, "Literal"))
            }
            Type::ParenL => {
                let start = self.lexer.start;
                let expression = self.parse_paren_and_distinguish(can_be_arrow, for_init)?;
                if let Some(errors) = errors {
                    if errors.parenthesized_assign < 0 && !self.is_simple_assign_target(&expression)
                    {
                        errors.parenthesized_assign = start as isize;
                    }
                    if errors.parenthesized_bind < 0 {
                        errors.parenthesized_bind = start as isize;
                    }
                }
                Ok(expression)
            }
            Type::BracketL => {
                let mut node = self.start_node();
                self.next()?;
                let elements = self.parse_expr_list(Type::BracketR, true, true, errors)?;
                node.insert("elements".into(), Value::Array(elements));
                Ok(self.finish_node(node, "ArrayExpression"))
            }
            Type::BraceL => {
                self.lexer.override_context(crate::lexer::Ctx::BExpr);
                self.parse_obj(false, errors)
            }
            Type::Function => {
                let node = self.start_node();
                self.next()?;
                self.parse_function(node, 0, false, false, for_init)
            }
            Type::Class => self.parse_class(self.start_node(), false),
            Type::New => self.parse_new(),
            Type::BackQuote => self.parse_template(false),
            Type::Import => self.parse_expr_import(),
            Type::Relational if self.at_lt() => self.ts_parse_angle_expression(),
            _ => Err(self.unexpected(self.lexer.start)),
        }
    }

    pub(crate) fn parse_literal(&mut self) -> Result<Value, String> {
        let mut node = self.start_node();
        let value = match &self.lexer.value {
            TokValue::Num(number) => json!(number),
            TokValue::BigInt(text) => json!({"$bigint": text}),
            TokValue::Str(text) => json!(spell(text)),
            TokValue::Regex { .. } => Value::Object(Map::new()),
            _ => Value::Null,
        };
        node.insert("value".into(), value);
        let raw = spell(&self.lexer.input[self.lexer.start..self.lexer.end]);
        node.insert("raw".into(), json!(raw));
        if raw.ends_with('n') {
            let bigint = match &self.lexer.value {
                TokValue::BigInt(text) => text.clone(),
                _ => raw.trim_end_matches('n').replace('_', ""),
            };
            node.insert("bigint".into(), json!(bigint));
        }
        self.next()?;
        Ok(self.finish_node(node, "Literal"))
    }

    pub(crate) fn parse_paren_and_distinguish(
        &mut self,
        can_be_arrow: bool,
        for_init: bool,
    ) -> Result<Value, String> {
        let start_pos = self.lexer.start;
        let allow_trailing_comma = self.ecma_version >= 8;
        self.next()?;
        let inner_start = self.lexer.start;
        let mut expr_list: Vec<Value> = Vec::new();
        let mut first = true;
        let mut last_is_comma = false;
        let errors = DestructuringErrors::new();
        let old_yield = self.yield_pos;
        let old_await = self.await_pos;
        self.yield_pos = 0;
        self.await_pos = 0;
        let mut spread_start = None;
        while self.lexer.kind != Type::ParenR {
            if first {
                first = false;
            } else {
                self.expect(Type::Comma)?;
            }
            if allow_trailing_comma && self.after_trailing_comma(Type::ParenR, true)? {
                last_is_comma = true;
                break;
            } else if self.lexer.kind == Type::Ellipsis {
                spread_start = Some(self.lexer.start);
                let mut rest = self.parse_rest_binding()?;
                if self.lexer.kind == Type::Colon {
                    let annotation = self.ts_parse_type_annotation()?;
                    if let Some(object) = rest.as_object_mut() {
                        let end = annotation.get("end").cloned();
                        let end_loc = annotation
                            .get("loc")
                            .and_then(|loc| loc.get("end"))
                            .cloned();
                        object.insert("typeAnnotation".into(), annotation);
                        if let Some(end) = end {
                            object.insert("end".into(), end);
                        }
                        if let Some(end_loc) = end_loc {
                            if let Some(loc) = object.get_mut("loc").and_then(Value::as_object_mut)
                            {
                                loc.insert("end".into(), end_loc);
                            }
                        }
                    }
                }
                expr_list.push(rest);
                if self.lexer.kind == Type::Comma {
                    return Err(self.raise(
                        self.lexer.start,
                        "Comma is not permitted after the rest element",
                    ));
                }
                break;
            } else {
                let item = self.ts_parse_paren_item(can_be_arrow)?;
                expr_list.push(item);
            }
        }
        let inner_end = self.lexer.last_tok_end;
        self.expect(Type::ParenR)?;
        if can_be_arrow && !self.can_insert_semicolon() {
            if self.lexer.kind == Type::Colon {
                let snapshot = self.lexer.snapshot();
                if let Ok(return_type) = self.ts_parse_return_type() {
                    if self.lexer.kind == Type::Arrow {
                        self.check_pattern_errors(&errors, false)?;
                        self.check_yield_await_in_default_params()?;
                        self.yield_pos = old_yield;
                        self.await_pos = old_await;
                        self.next()?;
                        return self.ts_parse_arrow_with_return(
                            self.start_node_at(start_pos),
                            expr_list,
                            false,
                            return_type,
                        );
                    }
                }
                self.lexer.restore(snapshot);
            } else if self.eat(Type::Arrow)? {
                self.check_pattern_errors(&errors, false)?;
                self.check_yield_await_in_default_params()?;
                self.yield_pos = old_yield;
                self.await_pos = old_await;
                return self.parse_arrow_expression(
                    self.start_node_at(start_pos),
                    expr_list,
                    false,
                    for_init,
                );
            }
        }
        if expr_list.is_empty() || last_is_comma {
            return Err(self.unexpected(self.lexer.last_tok_start));
        }
        if let Some(spread_start) = spread_start {
            return Err(self.unexpected(spread_start));
        }
        self.check_expression_errors(&errors, true)?;
        self.yield_pos = old_yield.max(self.yield_pos);
        self.await_pos = old_await.max(self.await_pos);
        if expr_list.len() > 1 {
            let mut node = self.start_node_at(inner_start);
            node.insert("expressions".into(), Value::Array(expr_list));
            Ok(self.finish_node_at(node, "SequenceExpression", inner_end))
        } else {
            Ok(expr_list.remove(0))
        }
    }

    pub(crate) fn check_yield_await_in_default_params(&self) -> Result<(), String> {
        if self.yield_pos != 0 && (self.await_pos == 0 || self.yield_pos < self.await_pos) {
            return Err(self.raise(self.yield_pos, "Yield expression cannot be a default value"));
        }
        if self.await_pos != 0 {
            return Err(self.raise(self.await_pos, "Await expression cannot be a default value"));
        }
        Ok(())
    }

    pub(crate) fn parse_expr_list(
        &mut self,
        close: Type,
        allow_trailing_comma: bool,
        allow_empty: bool,
        mut errors: Option<&mut DestructuringErrors>,
    ) -> Result<Vec<Value>, String> {
        let mut elements: Vec<Value> = Vec::new();
        let mut first = true;
        while !self.eat(close)? {
            if !first {
                self.expect(Type::Comma)?;
                if allow_trailing_comma && self.after_trailing_comma(close, false)? {
                    break;
                }
            } else {
                first = false;
            }
            let element = if allow_empty && self.lexer.kind == Type::Comma {
                Value::Null
            } else if self.lexer.kind == Type::Ellipsis {
                let spread = self.parse_spread(errors.as_deref_mut())?;
                if let Some(errors) = errors.as_deref_mut() {
                    if self.lexer.kind == Type::Comma && errors.trailing_comma < 0 {
                        errors.trailing_comma = self.lexer.start as isize;
                    }
                }
                spread
            } else {
                self.parse_maybe_assign(false, errors.as_deref_mut())?
            };
            elements.push(element);
        }
        Ok(elements)
    }

    pub(crate) fn parse_spread(
        &mut self,
        errors: Option<&mut DestructuringErrors>,
    ) -> Result<Value, String> {
        let mut node = self.start_node();
        self.next()?;
        node.insert("argument".into(), self.parse_maybe_assign(false, errors)?);
        Ok(self.finish_node(node, "SpreadElement"))
    }

    pub(crate) fn parse_rest_binding(&mut self) -> Result<Value, String> {
        let mut node = self.start_node();
        self.next()?;
        if self.ecma_version == 6 && self.lexer.kind != Type::Name {
            return Err(self.unexpected(self.lexer.start));
        }
        node.insert("argument".into(), self.parse_binding_atom()?);
        Ok(self.finish_node(node, "RestElement"))
    }

    pub(crate) fn parse_binding_atom(&mut self) -> Result<Value, String> {
        if self.ecma_version >= 6 {
            match self.lexer.kind {
                Type::BracketL => {
                    let mut node = self.start_node();
                    self.next()?;
                    let elements = self.parse_binding_list(Type::BracketR, true, true)?;
                    node.insert("elements".into(), Value::Array(elements));
                    return Ok(self.finish_node(node, "ArrayPattern"));
                }
                Type::BraceL => return self.parse_obj(true, None),
                _ => {}
            }
        }
        self.parse_ident(false)
    }

    pub(crate) fn parse_binding_list(
        &mut self,
        close: Type,
        allow_empty: bool,
        allow_trailing_comma: bool,
    ) -> Result<Vec<Value>, String> {
        let mut elements: Vec<Value> = Vec::new();
        let mut first = true;
        while !self.eat(close)? {
            if first {
                first = false;
            } else {
                self.expect(Type::Comma)?;
            }
            if allow_empty && self.lexer.kind == Type::Comma {
                elements.push(Value::Null);
            } else if allow_trailing_comma && self.after_trailing_comma(close, false)? {
                break;
            } else if self.lexer.kind == Type::Ellipsis {
                let mut rest = self.parse_rest_binding()?;
                if self.lexer.kind == Type::Colon {
                    let annotation = self.ts_parse_type_annotation()?;
                    let end = annotation.get("end").cloned().unwrap_or(Value::Null);
                    let loc_end = annotation
                        .get("loc")
                        .and_then(|loc| loc.get("end"))
                        .cloned()
                        .unwrap_or(Value::Null);
                    if let Some(object) = rest.as_object_mut() {
                        object.insert("typeAnnotation".into(), annotation);
                        object.insert("end".into(), end);
                        if let Some(Value::Object(loc)) = object.get_mut("loc") {
                            loc.insert("end".into(), loc_end);
                        }
                    }
                }
                elements.push(rest);
                if self.lexer.kind == Type::Comma {
                    return Err(self.raise(
                        self.lexer.start,
                        "Comma is not permitted after the rest element",
                    ));
                }
                self.expect(close)?;
                break;
            } else {
                let start = self.lexer.start;
                let mut accessibility: Option<String> = None;
                let mut is_readonly = false;
                let mut is_override = false;
                while self.allow_parameter_properties {
                    match self.word().as_deref() {
                        Some("private") | Some("public") | Some("protected")
                            if !self.lexer.contains_esc =>
                        {
                            accessibility = self.word();
                            self.next()?;
                        }
                        Some("readonly") if !self.lexer.contains_esc => {
                            is_readonly = true;
                            self.next()?;
                        }
                        Some("override") if !self.lexer.contains_esc => {
                            is_override = true;
                            self.next()?;
                        }
                        _ => break,
                    }
                }
                let is_parameter_property = accessibility.is_some() || is_readonly || is_override;
                let atom_start = self.lexer.start;
                let atom = if self.lexer.kind == Type::This {
                    let mut identifier = self.start_node();
                    identifier.insert("name".into(), json!("this"));
                    self.next()?;
                    self.finish_node(identifier, "Identifier")
                } else {
                    self.parse_binding_atom()?
                };
                let atom = self.ts_parse_optional_and_annotation(atom)?;
                let atom_has_annotation = atom.get("typeAnnotation").is_some();
                let mut element = self.parse_maybe_default(atom_start, Some(atom))?;
                if is_parameter_property
                    && !atom_has_annotation
                    && node_type(&element) == "AssignmentPattern"
                {
                    let (line, column) = crate::lexer::get_line_info(&self.lexer.input, start);
                    if let Some(object) = element.as_object_mut() {
                        object.insert("start".into(), json!(start));
                        if let Some(loc) = object.get_mut("loc").and_then(Value::as_object_mut) {
                            if let Some(start_loc) =
                                loc.get_mut("start").and_then(Value::as_object_mut)
                            {
                                start_loc.insert("line".into(), json!(line));
                                start_loc.insert("column".into(), json!(column));
                            }
                        }
                    }
                }
                if is_parameter_property {
                    let mut property = self.start_node_at(start);
                    if let Some(accessibility) = accessibility {
                        property.insert("accessibility".into(), json!(accessibility));
                    }
                    if is_readonly {
                        property.insert("readonly".into(), json!(true));
                    }
                    if is_override {
                        property.insert("override".into(), json!(true));
                    }
                    let _ = atom_start;
                    property.insert("parameter".into(), element);
                    elements.push(self.finish_node(property, "TSParameterProperty"));
                } else {
                    elements.push(element);
                }
            }
        }
        Ok(elements)
    }

    pub(crate) fn parse_maybe_default(
        &mut self,
        start_pos: usize,
        left: Option<Value>,
    ) -> Result<Value, String> {
        let left = match left {
            Some(left) => left,
            None => self.parse_binding_atom()?,
        };
        if self.ecma_version < 6 || !self.eat(Type::Eq)? {
            return Ok(left);
        }
        let mut node = self.start_node_at(start_pos);
        node.insert("left".into(), left);
        node.insert("right".into(), self.parse_maybe_assign(false, None)?);
        Ok(self.finish_node(node, "AssignmentPattern"))
    }

    pub(crate) fn parse_var_id(
        &mut self,
        declaration: &mut Node,
        kind: &str,
    ) -> Result<(), String> {
        let id = if kind == "using" || kind == "await using" {
            self.parse_ident(false)?
        } else {
            self.parse_binding_atom()?
        };
        let id = if self.lexer.kind == Type::Colon {
            let annotation = self.ts_parse_type_annotation()?;
            let mut object = id.as_object().cloned().unwrap_or_default();
            let end = annotation.get("end").cloned().unwrap_or(Value::Null);
            let loc_end = annotation
                .get("loc")
                .and_then(|loc| loc.get("end"))
                .cloned()
                .unwrap_or(Value::Null);
            object.insert("typeAnnotation".into(), annotation);
            object.insert("end".into(), end);
            if let Some(Value::Object(loc)) = object.get_mut("loc") {
                loc.insert("end".into(), loc_end);
            }
            Value::Object(object)
        } else {
            id
        };
        let binding = if kind == "var" {
            BIND_VAR
        } else {
            BIND_LEXICAL
        };
        self.check_lval_pattern_bind(&id, binding, None)?;
        declaration.insert("id".into(), id);
        Ok(())
    }

    pub(crate) fn parse_var(
        &mut self,
        node: &mut Node,
        is_for: bool,
        kind: &str,
    ) -> Result<(), String> {
        let mut declarations: Vec<Value> = Vec::new();
        loop {
            let mut declarator = self.start_node();
            self.parse_var_id(&mut declarator, kind)?;
            if self.eat(Type::Eq)? {
                declarator.insert("init".into(), self.parse_maybe_assign(is_for, None)?);
            } else if kind == "const"
                && !self.ambient
                && !(self.lexer.kind == Type::In
                    || (self.ecma_version >= 6 && self.is_contextual("of")))
            {
                return Err(self.unexpected(self.lexer.start));
            } else {
                declarator.insert("init".into(), Value::Null);
            }
            declarations.push(self.finish_node(declarator, "VariableDeclarator"));
            if !self.eat(Type::Comma)? {
                break;
            }
        }
        node.insert("declarations".into(), Value::Array(declarations));
        node.insert("kind".into(), json!(kind));
        Ok(())
    }

    #[allow(clippy::wrong_self_convention)]
    pub(crate) fn to_assignable(
        &mut self,
        node: &Value,
        is_binding: bool,
        _errors: Option<&mut DestructuringErrors>,
    ) -> Result<Value, String> {
        let mut object = match node.as_object() {
            Some(object) => object.clone(),
            None => return Ok(node.clone()),
        };
        let kind = object
            .get("type")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        match kind.as_str() {
            "Identifier" => {}
            "ObjectPattern" | "ArrayPattern" => {}
            "AssignmentPattern" => {
                let left = object.get("left").cloned().unwrap_or(Value::Null);
                let converted = self.to_assignable(&left, is_binding, None)?;
                object.insert("left".into(), converted);
            }
            "RestElement" => {
                let argument = object.get("argument").cloned().unwrap_or(Value::Null);
                let converted = self.to_assignable(&argument, is_binding, None)?;
                object.insert("argument".into(), converted);
            }
            "ObjectExpression" => {
                object.insert("type".into(), json!("ObjectPattern"));
                let properties = object
                    .get("properties")
                    .and_then(Value::as_array)
                    .cloned()
                    .unwrap_or_default();
                let mut converted = Vec::new();
                for property in properties {
                    converted.push(self.to_assignable(&property, is_binding, None)?);
                }
                object.insert("properties".into(), Value::Array(converted));
            }
            "Property" => {
                let value = object.get("value").cloned().unwrap_or(Value::Null);
                let converted = self.to_assignable(&value, is_binding, None)?;
                object.insert("value".into(), converted);
            }
            "ArrayExpression" => {
                object.insert("type".into(), json!("ArrayPattern"));
                let elements = object
                    .get("elements")
                    .and_then(Value::as_array)
                    .cloned()
                    .unwrap_or_default();
                let mut converted = Vec::new();
                for element in elements {
                    if element.is_null() {
                        converted.push(Value::Null);
                    } else {
                        converted.push(self.to_assignable(&element, is_binding, None)?);
                    }
                }
                object.insert("elements".into(), Value::Array(converted));
            }
            "SpreadElement" => {
                object.insert("type".into(), json!("RestElement"));
                let argument = object.get("argument").cloned().unwrap_or(Value::Null);
                let converted = self.to_assignable(&argument, is_binding, None)?;
                object.insert("argument".into(), converted);
            }
            "AssignmentExpression" => {
                if object.get("operator").and_then(Value::as_str) != Some("=") {
                    return Err(self.raise(
                        object
                            .get("left")
                            .and_then(|left| left.get("end"))
                            .and_then(Value::as_u64)
                            .unwrap_or(0) as usize,
                        "Only '=' operator can be used for specifying default value.",
                    ));
                }
                object.insert("type".into(), json!("AssignmentPattern"));
                object.remove("operator");
                let left = object.get("left").cloned().unwrap_or(Value::Null);
                let converted = self.to_assignable(&left, is_binding, None)?;
                object.insert("left".into(), converted);
            }
            "ParenthesizedExpression" => {
                let expression = object.get("expression").cloned().unwrap_or(Value::Null);
                return self.to_assignable(&expression, is_binding, _errors);
            }
            "ChainExpression" => {
                return Err(self.raise(
                    node_start(node),
                    "Optional chaining cannot appear in left-hand side",
                ));
            }
            "MemberExpression" if is_binding => {
                return Err(self.raise(node_start(node), "Assigning to rvalue"));
            }
            "MemberExpression" => {}
            "TSAsExpression"
            | "TSTypeAssertion"
            | "TSNonNullExpression"
            | "TSSatisfiesExpression" => {
                let key = if object.contains_key("expression") {
                    "expression"
                } else {
                    "argument"
                };
                let inner = object.get(key).cloned().unwrap_or(Value::Null);
                let converted = self.to_assignable(&inner, is_binding, _errors)?;
                object.insert(key.into(), converted);
            }
            "TSTypeCastExpression" => {
                let mut expression = object.get("expression").cloned().unwrap_or(Value::Null);
                let annotation = object.get("typeAnnotation").cloned().unwrap_or(Value::Null);
                if let Some(expression_object) = expression.as_object_mut() {
                    let end = annotation.get("end").cloned();
                    let end_loc = annotation
                        .get("loc")
                        .and_then(|loc| loc.get("end"))
                        .cloned();
                    expression_object.insert("typeAnnotation".into(), annotation);
                    if let Some(end) = end {
                        expression_object.insert("end".into(), end);
                    }
                    if let Some(end_loc) = end_loc {
                        if let Some(loc) = expression_object
                            .get_mut("loc")
                            .and_then(Value::as_object_mut)
                        {
                            loc.insert("end".into(), end_loc);
                        }
                    }
                }
                return self.to_assignable(&expression, is_binding, _errors);
            }
            _ => return Err(self.raise(node_start(node), "Assigning to rvalue")),
        }
        Ok(Value::Object(object))
    }

    #[allow(clippy::wrong_self_convention)]
    pub(crate) fn to_assignable_list(
        &mut self,
        list: Vec<Value>,
        is_binding: bool,
    ) -> Result<Vec<Value>, String> {
        let mut converted = Vec::new();
        for element in list {
            if element.is_null() {
                converted.push(Value::Null);
            } else {
                converted.push(self.to_assignable(&element, is_binding, None)?);
            }
        }
        Ok(converted)
    }

    pub(crate) fn check_lval_simple(&mut self, node: &Value) -> Result<(), String> {
        self.check_lval_simple_bind(node, BIND_NONE, None)
    }

    pub(crate) fn check_lval_simple_bind(
        &mut self,
        node: &Value,
        binding_type: u32,
        mut clashes: Option<&mut HashSet<String>>,
    ) -> Result<(), String> {
        let is_bind = binding_type != BIND_NONE;
        if matches!(
            node_type(node),
            "TSAsExpression"
                | "TSTypeAssertion"
                | "TSNonNullExpression"
                | "TSSatisfiesExpression"
                | "TSTypeCastExpression"
        ) {
            let inner = node
                .get("expression")
                .or_else(|| node.get("argument"))
                .cloned()
                .unwrap_or(Value::Null);
            return self.check_lval_simple_bind(&inner, binding_type, clashes);
        }
        match node_type(node) {
            "Identifier" => {
                let name = node
                    .get("name")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string();
                let start = node_start(node);
                const STRICT_BIND: [&str; 13] = [
                    "enum",
                    "await",
                    "implements",
                    "interface",
                    "let",
                    "package",
                    "private",
                    "protected",
                    "public",
                    "static",
                    "yield",
                    "eval",
                    "arguments",
                ];
                if self.strict && STRICT_BIND.contains(&name.as_str()) {
                    return Err(self.raise(
                        start,
                        &format!(
                            "{}{} in strict mode",
                            if is_bind { "Binding " } else { "Assigning to " },
                            name
                        ),
                    ));
                }
                if is_bind {
                    if binding_type == BIND_LEXICAL && name == "let" {
                        return Err(
                            self.raise(start, "let is disallowed as a lexically bound name")
                        );
                    }
                    if let Some(clashes) = clashes.as_deref_mut() {
                        if !clashes.insert(name.clone()) {
                            return Err(self.raise(start, "Argument name clash"));
                        }
                    }
                    if binding_type != BIND_OUTSIDE {
                        self.declare_name(&name, binding_type, start)?;
                    }
                }
            }
            "ChainExpression" => {
                return Err(self.raise(
                    node_start(node),
                    "Optional chaining cannot appear in left-hand side",
                ))
            }
            "MemberExpression" => {
                if is_bind {
                    return Err(self.raise(node_start(node), "Binding member expression"));
                }
            }
            "ParenthesizedExpression" => {
                if is_bind {
                    return Err(self.raise(node_start(node), "Binding parenthesized expression"));
                }
                let expression = node.get("expression").cloned().unwrap_or(Value::Null);
                self.check_lval_simple_bind(&expression, binding_type, clashes)?;
            }
            _ => {
                return Err(self.raise(
                    node_start(node),
                    &format!(
                        "{} rvalue",
                        if is_bind { "Binding" } else { "Assigning to" }
                    ),
                ))
            }
        }
        Ok(())
    }

    pub(crate) fn check_lval_pattern(&mut self, node: &Value) -> Result<(), String> {
        self.check_lval_pattern_bind(node, BIND_NONE, None)
    }

    pub(crate) fn check_lval_pattern_bind(
        &mut self,
        node: &Value,
        binding_type: u32,
        mut clashes: Option<&mut HashSet<String>>,
    ) -> Result<(), String> {
        match node_type(node) {
            "ObjectPattern" => {
                let properties = node
                    .get("properties")
                    .and_then(Value::as_array)
                    .cloned()
                    .unwrap_or_default();
                for property in properties {
                    self.check_lval_inner_pattern_bind(
                        &property,
                        binding_type,
                        clashes.as_deref_mut(),
                    )?;
                }
            }
            "ArrayPattern" => {
                let elements = node
                    .get("elements")
                    .and_then(Value::as_array)
                    .cloned()
                    .unwrap_or_default();
                for element in elements {
                    if !element.is_null() {
                        self.check_lval_inner_pattern_bind(
                            &element,
                            binding_type,
                            clashes.as_deref_mut(),
                        )?;
                    }
                }
            }
            _ => self.check_lval_simple_bind(node, binding_type, clashes)?,
        }
        Ok(())
    }

    pub(crate) fn check_lval_inner_pattern_bind(
        &mut self,
        node: &Value,
        binding_type: u32,
        clashes: Option<&mut HashSet<String>>,
    ) -> Result<(), String> {
        match node_type(node) {
            "Property" => {
                let value = node.get("value").cloned().unwrap_or(Value::Null);
                self.check_lval_inner_pattern_bind(&value, binding_type, clashes)?;
            }
            "AssignmentPattern" => {
                let left = node.get("left").cloned().unwrap_or(Value::Null);
                self.check_lval_pattern_bind(&left, binding_type, clashes)?;
            }
            "RestElement" => {
                let argument = node.get("argument").cloned().unwrap_or(Value::Null);
                self.check_lval_pattern_bind(&argument, binding_type, clashes)?;
            }
            "TSParameterProperty" => {
                let parameter = node.get("parameter").cloned().unwrap_or(Value::Null);
                self.check_lval_inner_pattern_bind(&parameter, binding_type, clashes)?;
            }
            "TSAsExpression"
            | "TSTypeAssertion"
            | "TSNonNullExpression"
            | "TSTypeCastExpression" => {
                let inner = node
                    .get("expression")
                    .or_else(|| node.get("argument"))
                    .cloned()
                    .unwrap_or(Value::Null);
                self.check_lval_inner_pattern_bind(&inner, binding_type, clashes)?;
            }
            _ => self.check_lval_pattern_bind(node, binding_type, clashes)?,
        }
        Ok(())
    }

    pub(crate) fn parse_for_statement(&mut self, node: &mut Node) -> Result<Value, String> {
        self.next()?;
        let mut await_at = -1isize;
        if self.ecma_version >= 9 && self.can_await() && self.eat_contextual("await")? {
            await_at = self.lexer.last_tok_start as isize;
        }
        self.labels.push(Label {
            name: None,
            kind: Some("loop"),
            statement_start: 0,
        });
        self.enter_scope(0);
        self.expect(Type::ParenL)?;
        if self.lexer.kind == Type::Semi {
            if await_at > -1 {
                return Err(self.unexpected(await_at as usize));
            }
            return self.parse_for(node, Value::Null);
        }
        let is_let = self.is_let(None);
        if matches!(self.lexer.kind, Type::Var | Type::Const) || is_let {
            let mut declaration = self.start_node();
            let kind = if is_let {
                "let".to_string()
            } else {
                self.word().unwrap_or_default()
            };
            self.next()?;
            self.parse_var(&mut declaration, true, &kind)?;
            let init = self.finish_node(declaration, "VariableDeclaration");
            return self.parse_for_after_init(node, init, await_at);
        }
        let starts_with_let = self.is_contextual("let");
        let errors = DestructuringErrors::new();
        let init_pos = self.lexer.start;
        let mut errors = errors;
        let init = if await_at > -1 {
            self.parse_expr_subscripts(Some(&mut errors), true)?
        } else {
            self.parse_expression(true, Some(&mut errors))?
        };
        let is_for_of = self.ecma_version >= 6 && self.is_contextual("of");
        if is_for_of {
            node.insert("await".into(), json!(await_at > -1));
        }
        if self.lexer.kind == Type::In || is_for_of {
            if self.lexer.kind == Type::In && await_at > -1 {
                return Err(self.unexpected(await_at as usize));
            }
            if starts_with_let && is_for_of {
                return Err(self.raise(
                    node_start(&init),
                    "The left-hand side of a for-of loop may not start with 'let'.",
                ));
            }
            let init = self.to_assignable(&init, false, Some(&mut errors))?;
            self.check_lval_pattern(&init)?;
            return self.parse_for_in(node, init);
        }
        self.check_expression_errors(&errors, true)?;
        if await_at > -1 {
            return Err(self.unexpected(await_at as usize));
        }
        let _ = init_pos;
        self.parse_for(node, init)
    }

    pub(crate) fn parse_for_after_init(
        &mut self,
        node: &mut Node,
        init: Value,
        await_at: isize,
    ) -> Result<Value, String> {
        let declarations = init.get("declarations").and_then(Value::as_array);
        let single = declarations.is_some_and(|list| list.len() == 1);
        if single
            && (self.lexer.kind == Type::In || (self.ecma_version >= 6 && self.is_contextual("of")))
        {
            if self.lexer.kind == Type::In && self.ecma_version >= 9 && await_at > -1 {
                return Err(self.unexpected(await_at as usize));
            }
            if self.lexer.kind == Type::In {
                return self.parse_for_in(node, init);
            }
            node.insert("await".into(), json!(await_at > -1));
            return self.parse_for_in(node, init);
        }
        if await_at > -1 {
            return Err(self.unexpected(await_at as usize));
        }
        self.parse_for(node, init)
    }

    pub(crate) fn parse_for(&mut self, node: &mut Node, init: Value) -> Result<Value, String> {
        node.insert("init".into(), init);
        self.expect(Type::Semi)?;
        node.insert(
            "test".into(),
            if self.lexer.kind == Type::Semi {
                Value::Null
            } else {
                self.parse_expression(false, None)?
            },
        );
        self.expect(Type::Semi)?;
        node.insert(
            "update".into(),
            if self.lexer.kind == Type::ParenR {
                Value::Null
            } else {
                self.parse_expression(false, None)?
            },
        );
        self.expect(Type::ParenR)?;
        node.insert("body".into(), self.parse_statement(Some("for"), false)?);
        self.exit_scope();
        self.labels.pop();
        Ok(self.finish_node(node.clone(), "ForStatement"))
    }

    pub(crate) fn parse_for_in(&mut self, node: &mut Node, init: Value) -> Result<Value, String> {
        let is_for_in = self.lexer.kind == Type::In;
        self.next()?;
        node.insert("left".into(), init);
        node.insert(
            "right".into(),
            if is_for_in {
                self.parse_expression(false, None)?
            } else {
                self.parse_maybe_assign(false, None)?
            },
        );
        self.expect(Type::ParenR)?;
        node.insert("body".into(), self.parse_statement(Some("for"), false)?);
        self.exit_scope();
        self.labels.pop();
        Ok(self.finish_node(
            node.clone(),
            if is_for_in {
                "ForInStatement"
            } else {
                "ForOfStatement"
            },
        ))
    }

    pub(crate) fn is_let(&self, _context: Option<&str>) -> bool {
        self.ecma_version >= 6 && self.is_contextual("let")
    }

    pub(crate) fn is_async_function(&self) -> bool {
        self.ecma_version >= 8 && self.is_contextual("async")
    }

    pub(crate) fn parse_function_statement(
        &mut self,
        node: &mut Node,
        is_async: bool,
        declaration: bool,
    ) -> Result<Value, String> {
        self.next()?;
        let flags = FUNC_STATEMENT
            | if declaration {
                0
            } else {
                FUNC_HANGING_STATEMENT
            };
        self.parse_function(node.clone(), flags, false, is_async, false)
    }

    pub(crate) fn parse_obj(
        &mut self,
        is_pattern: bool,
        mut errors: Option<&mut DestructuringErrors>,
    ) -> Result<Value, String> {
        let mut node = self.start_node();
        let mut first = true;
        let mut properties: Vec<Value> = Vec::new();
        self.next()?;
        while !self.eat(Type::BraceR)? {
            if !first {
                self.expect(Type::Comma)?;
                if self.after_trailing_comma(Type::BraceR, false)? {
                    break;
                }
            } else {
                first = false;
            }
            let property = self.parse_property(is_pattern, errors.as_deref_mut())?;
            properties.push(property);
        }
        node.insert("properties".into(), Value::Array(properties));
        Ok(self.finish_node(
            node,
            if is_pattern {
                "ObjectPattern"
            } else {
                "ObjectExpression"
            },
        ))
    }

    pub(crate) fn parse_property(
        &mut self,
        is_pattern: bool,
        errors: Option<&mut DestructuringErrors>,
    ) -> Result<Value, String> {
        let mut property = self.start_node();
        if self.ecma_version >= 9 && self.eat(Type::Ellipsis)? {
            if is_pattern {
                property.insert("argument".into(), self.parse_ident(false)?);
                if self.lexer.kind == Type::Comma {
                    return Err(self.raise(
                        self.lexer.start,
                        "Comma is not permitted after the rest element",
                    ));
                }
                return Ok(self.finish_node(property, "RestElement"));
            }
            property.insert("argument".into(), self.parse_maybe_assign(false, None)?);
            return Ok(self.finish_node(property, "SpreadElement"));
        }
        let mut is_generator = false;
        let mut is_async = false;
        let start_pos = self.lexer.start;
        if self.ecma_version >= 6 {
            property.insert("method".into(), json!(false));
            property.insert("shorthand".into(), json!(false));
            if !is_pattern {
                is_generator = self.eat(Type::Star)?;
            }
        }
        let contains_esc = self.lexer.contains_esc;
        self.parse_property_name(&mut property)?;
        if !is_pattern
            && !contains_esc
            && self.ecma_version >= 8
            && !is_generator
            && self.is_async_prop(&property)
        {
            is_async = true;
            is_generator = self.ecma_version >= 9 && self.eat(Type::Star)?;
            self.parse_property_name(&mut property)?;
        }
        self.parse_property_value(
            &mut property,
            is_pattern,
            is_generator,
            is_async,
            start_pos,
            contains_esc,
            errors,
        )?;
        Ok(self.finish_node(property, "Property"))
    }

    pub(crate) fn parse_property_name(&mut self, property: &mut Node) -> Result<(), String> {
        if self.ecma_version >= 6 {
            if self.eat(Type::BracketL)? {
                property.insert("computed".into(), json!(true));
                let key = self.parse_maybe_assign(false, None)?;
                property.insert("key".into(), key);
                self.expect(Type::BracketR)?;
                return Ok(());
            }
            property.insert("computed".into(), json!(false));
        }
        let key = if matches!(self.lexer.kind, Type::Num | Type::String) {
            self.parse_expr_atom(None, false)?
        } else {
            self.parse_ident(true)?
        };
        property.insert("key".into(), key);
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn parse_property_value(
        &mut self,
        property: &mut Node,
        is_pattern: bool,
        is_generator: bool,
        is_async: bool,
        start_pos: usize,
        contains_esc: bool,
        errors: Option<&mut DestructuringErrors>,
    ) -> Result<(), String> {
        if (is_generator || is_async) && self.lexer.kind == Type::Colon {
            return Err(self.unexpected(self.lexer.start));
        }
        if self.eat(Type::Colon)? {
            let value = if is_pattern {
                self.parse_maybe_default(self.lexer.start, None)?
            } else {
                self.parse_maybe_assign(false, errors)?
            };
            property.insert("value".into(), value);
            property.insert("kind".into(), json!("init"));
            return Ok(());
        }
        if self.ecma_version >= 6 && matches!(self.lexer.kind, Type::ParenL | Type::Relational) {
            if is_pattern {
                return Err(self.unexpected(self.lexer.start));
            }
            property.insert("method".into(), json!(true));
            let mut pending_type_parameters = None;
            if self.lexer.kind == Type::Relational {
                pending_type_parameters = Some(self.ts_parse_type_parameters()?);
            }
            let mut value = self.parse_method(is_generator, is_async, false)?;
            if let Some(type_parameters) = pending_type_parameters {
                if let Some(object) = value.as_object_mut() {
                    object.insert("typeParameters".into(), type_parameters);
                }
            }
            let value = value;
            property.insert("value".into(), value);
            property.insert("kind".into(), json!("init"));
            return Ok(());
        }
        let key = property.get("key").cloned().unwrap_or(Value::Null);
        let key_name = key
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        let computed = property
            .get("computed")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        if !is_pattern
            && !contains_esc
            && self.ecma_version >= 5
            && !computed
            && node_type(&key) == "Identifier"
            && (key_name == "get" || key_name == "set")
            && !matches!(self.lexer.kind, Type::Comma | Type::BraceR | Type::Eq)
        {
            if is_generator || is_async {
                return Err(self.unexpected(self.lexer.start));
            }
            self.parse_getter_setter(property)?;
            return Ok(());
        }
        if self.ecma_version >= 6 && !computed && node_type(&key) == "Identifier" {
            if is_generator || is_async {
                return Err(self.unexpected(self.lexer.start));
            }
            let mut key_node = match key.as_object() {
                Some(object) => object.clone(),
                None => Map::new(),
            };
            if !key_node.contains_key("end") {
                key_node.insert("end".into(), json!(0));
            }
            let key_node = Value::Object(key_node);
            let key_map = match key_node.as_object() {
                Some(object) => object.clone(),
                None => Map::new(),
            };
            let check = key_map.clone();
            self.check_unreserved(&check)?;
            if self.lexer.kind == Type::Eq && errors.is_some() {
                if let Some(errors) = errors {
                    if errors.shorthand_assign < 0 {
                        errors.shorthand_assign = self.lexer.start as isize;
                    }
                }
                let value = self.parse_maybe_default(start_pos, Some(Value::Object(key_map)))?;
                property.insert("value".into(), value);
            } else if is_pattern {
                let value = self.parse_maybe_default(start_pos, Some(Value::Object(key_map)))?;
                property.insert("value".into(), value);
            } else {
                property.insert("value".into(), Value::Object(key_map));
            }
            property.insert("kind".into(), json!("init"));
            property.insert("shorthand".into(), json!(true));
            return Ok(());
        }
        Err(self.unexpected(self.lexer.start))
    }

    pub(crate) fn is_async_prop(&self, property: &Node) -> bool {
        let key = property.get("key").cloned().unwrap_or(Value::Null);
        let computed = property
            .get("computed")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        !computed
            && node_type(&key) == "Identifier"
            && key.get("name").and_then(Value::as_str) == Some("async")
            && (self.lexer.kind == Type::Name
                || self.lexer.kind == Type::Num
                || self.lexer.kind == Type::String
                || self.lexer.kind == Type::BracketL
                || self.lexer.kind.keyword().is_some()
                || (self.ecma_version >= 9 && self.lexer.kind == Type::Star))
            && !crate::lexer::has_line_break_at(
                &self.lexer.input,
                self.lexer.last_tok_end,
                self.lexer.start,
            )
    }

    pub(crate) fn parse_getter_setter(&mut self, property: &mut Node) -> Result<(), String> {
        let kind = property
            .get("key")
            .and_then(|key| key.get("name"))
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        self.parse_property_name(property)?;
        let value = self.parse_method(false, false, false)?;
        property.insert("value".into(), value);
        property.insert("kind".into(), json!(kind));
        Ok(())
    }

    pub(crate) fn init_function(&mut self, node: &mut Node) {
        node.insert("id".into(), Value::Null);
        if self.ecma_version >= 6 {
            node.insert("generator".into(), json!(false));
            node.insert("expression".into(), json!(false));
        }
        if self.ecma_version >= 8 {
            node.insert("async".into(), json!(false));
        }
    }

    pub(crate) fn parse_method(
        &mut self,
        is_generator: bool,
        is_async: bool,
        allow_direct_super: bool,
    ) -> Result<Value, String> {
        let mut node = self.start_node();
        let old_yield = self.yield_pos;
        let old_await = self.await_pos;
        let old_await_ident = self.await_ident_pos;
        self.init_function(&mut node);
        node.insert("generator".into(), json!(is_generator));
        node.insert("async".into(), json!(is_async));
        self.yield_pos = 0;
        self.await_pos = 0;
        self.await_ident_pos = 0;
        self.enter_scope(
            function_flags(is_async, is_generator)
                | SCOPE_SUPER
                | if allow_direct_super {
                    SCOPE_DIRECT_SUPER
                } else {
                    0
                },
        );
        self.expect(Type::ParenL)?;
        let params = self.parse_binding_list(Type::ParenR, false, self.ecma_version >= 8)?;
        node.insert("params".into(), Value::Array(params));
        self.check_yield_await_in_default_params()?;
        if let Some(return_type) = self.ts_parse_return_type()? {
            node.insert("returnType".into(), return_type);
        }
        self.parse_function_body(&mut node, false, true)?;
        self.yield_pos = old_yield;
        self.await_pos = old_await;
        self.await_ident_pos = old_await_ident;
        Ok(self.finish_node(node, "FunctionExpression"))
    }

    pub(crate) fn parse_arrow_expression(
        &mut self,
        mut node: Node,
        params: Vec<Value>,
        is_async: bool,
        _for_init: bool,
    ) -> Result<Value, String> {
        let old_yield = self.yield_pos;
        let old_await = self.await_pos;
        let old_await_ident = self.await_ident_pos;
        self.enter_scope(function_flags(is_async, false) | SCOPE_ARROW);
        self.init_function(&mut node);
        node.insert("async".into(), json!(is_async));
        self.yield_pos = 0;
        self.await_pos = 0;
        self.await_ident_pos = 0;
        let params = self.to_assignable_list(params, true)?;
        node.insert("params".into(), Value::Array(params));
        if let Some(return_type) = self.ts_parse_return_type()? {
            node.insert("returnType".into(), return_type);
        }
        self.parse_function_body(&mut node, true, false)?;
        self.yield_pos = old_yield;
        self.await_pos = old_await;
        self.await_ident_pos = old_await_ident;
        Ok(self.finish_node(node, "ArrowFunctionExpression"))
    }

    pub(crate) fn parse_function_body(
        &mut self,
        node: &mut Node,
        is_arrow_function: bool,
        is_method: bool,
    ) -> Result<(), String> {
        let is_expression = is_arrow_function && self.lexer.kind != Type::BraceL;
        let old_strict = self.strict;
        if is_expression {
            node.insert("body".into(), self.parse_maybe_assign(false, None)?);
            node.insert("expression".into(), json!(true));
            self.check_params(node, false)?;
        } else {
            let old_labels = self.labels.clone();
            self.labels = Vec::new();
            let simple = node
                .get("params")
                .and_then(Value::as_array)
                .is_some_and(|params| params.iter().all(|param| node_type(param) == "Identifier"));
            self.check_params(node, simple)?;
            if self.strict {
                if let Some(id) = node.get("id").cloned().filter(|id| !id.is_null()) {
                    self.check_lval_simple(&id)?;
                }
            }
            let mut body = self.parse_block_node(true, self.start_node())?;
            if let Some(statements) = body
                .as_object_mut()
                .and_then(|object| object.get_mut("body"))
                .and_then(Value::as_array_mut)
            {
                self.adapt_directive_prologue(statements);
            }
            node.insert("body".into(), body);
            node.insert("expression".into(), json!(false));
            self.labels = old_labels;
        }
        let _ = (is_method, old_strict);
        self.exit_scope();
        Ok(())
    }

    pub(crate) fn check_params(
        &mut self,
        node: &Node,
        allow_duplicates: bool,
    ) -> Result<(), String> {
        let params = node
            .get("params")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        let mut clashes: HashSet<String> = HashSet::new();
        for param in &params {
            self.check_lval_inner_pattern_bind(
                param,
                BIND_VAR,
                if allow_duplicates {
                    None
                } else {
                    Some(&mut clashes)
                },
            )?;
        }
        Ok(())
    }

    pub(crate) fn adapt_directive_prologue(&self, statements: &mut [Value]) {
        for statement in statements.iter_mut() {
            if node_type(statement) != "ExpressionStatement" {
                break;
            }
            let Some(object) = statement.as_object_mut() else {
                break;
            };
            let expression = object.get("expression").cloned().unwrap_or(Value::Null);
            if node_type(&expression) != "Literal"
                || !expression.get("value").is_some_and(Value::is_string)
            {
                break;
            }
            let start = object.get("start").and_then(Value::as_u64).unwrap_or(0) as usize;
            let first = self.lexer.input.get(start).copied();
            if first != Some(34) && first != Some(39) {
                break;
            }
            let raw = expression.get("raw").and_then(Value::as_str).unwrap_or("");
            let directive = if raw.len() >= 2 {
                raw[1..raw.len() - 1].to_string()
            } else {
                String::new()
            };
            object.insert("directive".into(), json!(directive));
        }
    }
}

/// `parseModule(source)`: acorn parsing a module with `ecmaVersion: "latest"`.
pub fn parse_module(source: &str) -> Result<Value, String> {
    Parser::new(source).parse()
}

pub fn node_start(node: &Value) -> usize {
    node.as_object()
        .and_then(|object| object.get("start"))
        .and_then(Value::as_u64)
        .unwrap_or(0) as usize
}

pub fn node_end(node: &Value) -> usize {
    node.as_object()
        .and_then(|object| object.get("end"))
        .and_then(Value::as_u64)
        .unwrap_or(0) as usize
}

fn operator_text(value: &TokValue, kind: Type) -> String {
    match value {
        TokValue::Op(op) => spell(op),
        TokValue::Word(word) => spell(word),
        _ => kind.keyword().unwrap_or("").to_string(),
    }
}

pub fn node_type(node: &Value) -> &str {
    node.as_object()
        .and_then(|object| object.get("type"))
        .and_then(Value::as_str)
        .unwrap_or("")
}
