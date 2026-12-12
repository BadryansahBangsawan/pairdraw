//! TypeScript syntax over the acorn parser (`@sveltejs/acorn-typescript` 1.0.13): the type
//! grammar, annotations, type parameters/arguments, declarations, modifiers and the expressions
//! TypeScript adds. Nodes keep acorn-typescript's TSESTree shape.

use serde_json::{json, Map, Value};

use crate::parser::{node_start, node_type, Parser};
use crate::token::Type;

impl Parser {
    // ---- token helpers --------------------------------------------------------------------

    pub(crate) fn ts_is(&self, word: &str) -> bool {
        if self.lexer.contains_esc {
            return false;
        }
        self.ts_word().as_deref() == Some(word)
    }

    pub(crate) fn ts_next(&mut self) -> Result<(), String> {
        self.next()
    }

    fn ts_expect(&mut self, kind: Type) -> Result<(), String> {
        self.expect(kind)
    }

    fn ts_word(&self) -> Option<String> {
        match &self.lexer.value {
            crate::lexer::Value::Word(word) => Some(crate::lexer::spell(word)),
            _ => None,
        }
    }

    fn start_at(&self, pos: usize) -> Map<String, Value> {
        self.start_node_at(pos)
    }

    fn finish(&self, node: Map<String, Value>, kind: &str) -> Value {
        self.finish_node(node, kind)
    }

    // ---- type annotations ----------------------------------------------------------------

    /// `tsParseTypeAnnotation`: a `:` and the type after it, as a `TSTypeAnnotation`.
    pub(crate) fn ts_parse_type_annotation(&mut self) -> Result<Value, String> {
        let start = self.lexer.start;
        let start_node = self.start_at(start);
        self.ts_expect(Type::Colon)?;
        let type_annotation = self.ts_parse_type()?;
        let mut node = start_node;
        node.insert("typeAnnotation".into(), type_annotation);
        Ok(self.finish(node, "TSTypeAnnotation"))
    }

    /// The `?` of an optional parameter/member, then a type annotation when one follows.
    pub(crate) fn ts_parse_optional_and_annotation(
        &mut self,
        mut node: Value,
    ) -> Result<Value, String> {
        if self.lexer.kind == Type::Question {
            if let Some(object) = node.as_object_mut() {
                object.insert("optional".into(), json!(true));
            }
            self.ts_next()?;
        }
        if self.lexer.kind == Type::Colon {
            let annotation = self.ts_parse_type_annotation()?;
            extend_to(&mut node, &annotation);
            if let Some(object) = node.as_object_mut() {
                object.insert("typeAnnotation".into(), annotation);
            }
        }
        Ok(node)
    }

    /// A return type (`: T`) when present, as the function node's `returnType`.
    pub(crate) fn ts_parse_return_type(&mut self) -> Result<Option<Value>, String> {
        if self.lexer.kind != Type::Colon {
            return Ok(None);
        }
        Ok(Some(self.ts_parse_type_annotation()?))
    }

    // ---- the type grammar ----------------------------------------------------------------

    /// `tsParseType`: a conditional type or anything below it.
    pub(crate) fn ts_parse_type(&mut self) -> Result<Value, String> {
        let previous = self.lexer.in_type;
        self.lexer.in_type = true;
        let result = self.ts_parse_type_inner();
        self.lexer.in_type = previous;
        result
    }

    fn ts_parse_type_inner(&mut self) -> Result<Value, String> {
        let start = self.lexer.start;
        if self.ts_word().as_deref() == Some("asserts") && !self.lexer.contains_esc {
            self.ts_next()?;
            let parameter_start = self.lexer.start;
            let name = self.ts_word().unwrap_or_default();
            let mut parameter = self.start_at(parameter_start);
            parameter.insert("name".into(), json!(name));
            self.ts_next()?;
            let parameter = self.finish(parameter, "Identifier");
            let mut node = self.start_at(start);
            node.insert("parameterName".into(), parameter);
            if self.ts_is("is") {
                self.ts_next()?;
                let annotation_start = self.lexer.start;
                let annotation_type = self.ts_parse_type()?;
                let mut annotation = self.start_at(annotation_start);
                annotation.insert("typeAnnotation".into(), annotation_type);
                node.insert(
                    "typeAnnotation".into(),
                    self.finish(annotation, "TSTypeAnnotation"),
                );
            }
            if !node.contains_key("typeAnnotation") {
                node.insert("typeAnnotation".into(), Value::Null);
            }
            node.insert("asserts".into(), json!(true));
            return Ok(self.finish(node, "TSTypePredicate"));
        }
        if self.lexer.kind == Type::Name {
            let snapshot = self.lexer.snapshot();
            let name = self.ts_word().unwrap_or_default();
            let parameter_start = self.lexer.start;
            let _ = self.ts_next();
            let is_predicate = self.ts_is("is");
            self.lexer.restore(snapshot);
            if is_predicate {
                let mut parameter = self.start_at(parameter_start);
                parameter.insert("name".into(), json!(name));
                self.ts_next()?;
                let parameter = self.finish(parameter, "Identifier");
                self.ts_next()?;
                let annotation_start = self.lexer.start;
                let annotation_type = self.ts_parse_type()?;
                let mut annotation = self.start_at(annotation_start);
                annotation.insert("typeAnnotation".into(), annotation_type);
                let annotation = self.finish(annotation, "TSTypeAnnotation");
                let mut node = self.start_at(start);
                node.insert("parameterName".into(), parameter);
                node.insert("typeAnnotation".into(), annotation);
                node.insert("asserts".into(), json!(false));
                return Ok(self.finish(node, "TSTypePredicate"));
            }
        }
        let check_type = self.ts_parse_non_conditional_type()?;
        if self.ts_is("extends") && !self.lexer.contains_esc {
            self.ts_next()?;
            let extends_type = self.ts_parse_non_conditional_type()?;
            self.ts_expect(Type::Question)?;
            let true_type = self.ts_parse_type()?;
            self.ts_expect(Type::Colon)?;
            let false_type = self.ts_parse_type()?;
            let mut node = self.start_at(start);
            node.insert("checkType".into(), check_type);
            node.insert("extendsType".into(), extends_type);
            node.insert("trueType".into(), true_type);
            node.insert("falseType".into(), false_type);
            return Ok(self.finish(node, "TSConditionalType"));
        }
        Ok(check_type)
    }

    fn ts_parse_non_conditional_type(&mut self) -> Result<Value, String> {
        let start = self.lexer.start;
        if self.lexer.kind == Type::Relational {
            let snapshot = self.lexer.snapshot();
            if let Ok(type_parameters) = self.ts_parse_type_parameters() {
                if self.lexer.kind == Type::ParenL {
                    self.ts_next()?;
                    let mut parameters: Vec<Value> = Vec::new();
                    while self.lexer.kind != Type::ParenR {
                        parameters.push(self.ts_parse_parameter()?);
                        if self.lexer.kind == Type::Comma {
                            self.ts_next()?;
                        } else {
                            break;
                        }
                    }
                    self.ts_expect(Type::ParenR)?;
                    return self.ts_parse_function_type_tail(
                        start,
                        parameters,
                        Some(type_parameters),
                    );
                }
            }
            self.lexer.restore(snapshot);
        }
        self.ts_parse_union_type()
    }

    fn ts_parse_union_type(&mut self) -> Result<Value, String> {
        let start = self.lexer.start;
        while self.lexer.kind == Type::BitwiseOr {
            self.ts_next()?;
        }
        let first = self.ts_parse_intersection_type()?;
        if self.lexer.kind != Type::BitwiseOr {
            return Ok(first);
        }
        let mut types = vec![first];
        while self.lexer.kind == Type::BitwiseOr {
            self.ts_next()?;
            types.push(self.ts_parse_intersection_type()?);
        }
        let mut node = self.start_at(start);
        node.insert("types".into(), Value::Array(types));
        Ok(self.finish(node, "TSUnionType"))
    }

    fn ts_parse_intersection_type(&mut self) -> Result<Value, String> {
        let start = self.lexer.start;
        while self.lexer.kind == Type::BitwiseAnd {
            self.ts_next()?;
        }
        let first = self.ts_parse_type_operator()?;
        if self.lexer.kind != Type::BitwiseAnd {
            return Ok(first);
        }
        let mut types = vec![first];
        while self.lexer.kind == Type::BitwiseAnd {
            self.ts_next()?;
            types.push(self.ts_parse_type_operator()?);
        }
        let mut node = self.start_at(start);
        node.insert("types".into(), Value::Array(types));
        Ok(self.finish(node, "TSIntersectionType"))
    }

    fn ts_parse_type_operator(&mut self) -> Result<Value, String> {
        let word = self.ts_word();
        if matches!(
            word.as_deref(),
            Some("keyof") | Some("unique") | Some("readonly")
        ) && !self.lexer.contains_esc
        {
            let start = self.lexer.start;
            self.ts_next()?;
            let type_annotation = self.ts_parse_type_operator()?;
            let mut node = self.start_at(start);
            node.insert("operator".into(), json!(word.unwrap_or_default()));
            node.insert("typeAnnotation".into(), type_annotation);
            return Ok(self.finish(node, "TSTypeOperator"));
        }
        if word.as_deref() == Some("infer") && !self.lexer.contains_esc {
            let start = self.lexer.start;
            self.ts_next()?;
            let type_parameter = self.ts_parse_type_parameter()?;
            let mut node = self.start_at(start);
            node.insert("typeParameter".into(), type_parameter);
            return Ok(self.finish(node, "TSInferType"));
        }
        self.ts_parse_postfix_type()
    }

    fn ts_parse_postfix_type(&mut self) -> Result<Value, String> {
        let start = self.lexer.start;
        let mut base = self.ts_parse_primary_type()?;
        loop {
            if self.lexer.kind == Type::BracketL && !self.can_insert_semicolon() {
                let bracket_start = self.lexer.start;
                self.ts_next()?;
                if self.lexer.kind == Type::BracketR {
                    self.ts_next()?;
                    let mut node = self.start_at(start);
                    node.insert("elementType".into(), base);
                    base = self.finish(node, "TSArrayType");
                } else {
                    let index_type = self.ts_parse_type()?;
                    self.ts_expect(Type::BracketR)?;
                    let mut node = self.start_at(start);
                    node.insert("objectType".into(), base);
                    node.insert("indexType".into(), index_type);
                    base = self.finish(node, "TSIndexedAccessType");
                    let _ = bracket_start;
                }
            } else {
                return Ok(base);
            }
        }
    }

    fn ts_parse_primary_type(&mut self) -> Result<Value, String> {
        let start = self.lexer.start;
        if matches!(self.lexer.kind, Type::Prefix | Type::PlusMin) {
            let is_minus = matches!(&self.lexer.value, crate::lexer::Value::Op(op) if crate::lexer::spell(op) == "-");
            if is_minus {
                let snapshot = self.lexer.snapshot();
                self.ts_next()?;
                if self.lexer.kind == Type::Num {
                    let literal = self.parse_literal_public()?;
                    let mut unary = self.start_at(start);
                    unary.insert("operator".into(), json!("-"));
                    unary.insert("prefix".into(), json!(true));
                    unary.insert("argument".into(), literal);
                    let unary = self.finish(unary, "UnaryExpression");
                    let mut node = self.start_at(start);
                    node.insert("literal".into(), unary);
                    return Ok(self.finish(node, "TSLiteralType"));
                }
                self.lexer.restore(snapshot);
            }
        }
        match self.lexer.kind {
            Type::Import => return self.ts_parse_import_type(),
            Type::New => return self.ts_parse_constructor_type(),
            Type::BackQuote => return self.ts_parse_template_literal_type(),
            Type::ParenL => return self.ts_parse_paren_type(),
            Type::BraceL => return self.ts_parse_type_literal(),
            Type::BracketL => return self.ts_parse_tuple_type(),
            Type::This => {
                self.ts_next()?;
                return Ok(self.finish(self.start_at(start), "TSThisType"));
            }
            Type::Null => {
                self.ts_next()?;
                return Ok(self.finish(self.start_at(start), "TSNullKeyword"));
            }
            Type::True | Type::False => {
                let mut literal = self.start_at(start);
                let value = json!(self.lexer.kind == Type::True);
                literal.insert("value".into(), value);
                literal.insert("raw".into(), json!(self.lexer.kind.keyword().unwrap_or("")));
                self.ts_next()?;
                let literal = self.finish(literal, "Literal");
                let mut node = self.start_at(start);
                node.insert("literal".into(), literal);
                return Ok(self.finish(node, "TSLiteralType"));
            }
            Type::Typeof => {
                self.ts_next()?;
                let mut node = self.start_at(start);
                node.insert("exprName".into(), self.ts_parse_type_query_entity()?);
                if let Some(arguments) = self.ts_parse_type_arguments_if_present()? {
                    node.insert("typeArguments".into(), arguments);
                }
                return Ok(self.finish(node, "TSTypeQuery"));
            }
            Type::String | Type::Num => {
                let literal = self.parse_literal_public()?;
                let mut node = self.start_at(start);
                node.insert("literal".into(), literal);
                return Ok(self.finish(node, "TSLiteralType"));
            }
            _ => {}
        }
        let word = self.ts_word();
        if let Some(word) = word {
            let keyword = match word.as_str() {
                "any" => Some("TSAnyKeyword"),
                "boolean" => Some("TSBooleanKeyword"),
                "bigint" => Some("TSBigIntKeyword"),
                "never" => Some("TSNeverKeyword"),
                "number" => Some("TSNumberKeyword"),
                "object" => Some("TSObjectKeyword"),
                "string" => Some("TSStringKeyword"),
                "symbol" => Some("TSSymbolKeyword"),
                "undefined" => Some("TSUndefinedKeyword"),
                "unknown" => Some("TSUnknownKeyword"),
                "void" => Some("TSVoidKeyword"),
                _ => None,
            };
            if let Some(keyword) = keyword {
                self.ts_next()?;
                return Ok(self.finish(self.start_at(start), keyword));
            }
            if !self.lexer.contains_esc {
                let name = self.ts_parse_entity_name()?;
                let mut node = self.start_at(start);
                node.insert("typeName".into(), name);
                if let Some(arguments) = self.ts_parse_type_arguments_if_present()? {
                    node.insert("typeArguments".into(), arguments);
                }
                return Ok(self.finish(node, "TSTypeReference"));
            }
        }
        Err(self.unexpected(self.lexer.start))
    }

    fn ts_parse_type_query_entity(&mut self) -> Result<Value, String> {
        if self.lexer.kind == Type::Import {
            return self.ts_parse_import_type();
        }
        let mut name = self.ts_parse_entity_name()?;
        if self.lexer.kind == Type::ParenL {
            // `typeof import("m")` is a TSImportType, not a call.
        }
        if name_type(&name) == "TSImportType" {
            return Ok(name);
        }
        name = match name {
            Value::Object(object) => Value::Object(object),
            other => other,
        };
        Ok(name)
    }

    fn ts_parse_paren_type(&mut self) -> Result<Value, String> {
        let start = self.lexer.start;
        let snapshot = self.lexer.snapshot();
        let saved_in_type = self.lexer.in_type;
        self.lexer.in_type = true;
        self.ts_expect(Type::ParenL)?;
        let mut parameters: Vec<Value> = Vec::new();
        let mut failed = false;
        while self.lexer.kind != Type::ParenR {
            match self.ts_parse_parameter() {
                Ok(parameter) => parameters.push(parameter),
                Err(_) => {
                    failed = true;
                    break;
                }
            }
            if self.lexer.kind == Type::Comma {
                self.ts_next()?;
            } else {
                break;
            }
        }
        let arrow_ok = if failed {
            false
        } else {
            self.ts_expect(Type::ParenR).is_ok() && self.lexer.kind == Type::Arrow
        };
        if arrow_ok {
            return self.ts_parse_function_type_tail(start, parameters, None);
        }
        self.lexer.restore(snapshot);
        self.lexer.in_type = saved_in_type;
        // A parenthesized type.
        self.ts_expect(Type::ParenL)?;
        let inner = self.ts_parse_type()?;
        self.ts_expect(Type::ParenR)?;
        let mut node = self.start_at(start);
        node.insert("typeAnnotation".into(), inner);
        Ok(self.finish(node, "TSParenthesizedType"))
    }

    fn ts_parse_function_type_tail(
        &mut self,
        start: usize,
        parameters: Vec<Value>,
        type_parameters: Option<Value>,
    ) -> Result<Value, String> {
        let arrow_start = self.lexer.start;
        self.ts_expect(Type::Arrow)?;
        let return_type = self.ts_parse_type()?;
        let mut annotation = self.start_at(arrow_start);
        annotation.insert("typeAnnotation".into(), return_type);
        let annotation = self.finish(annotation, "TSTypeAnnotation");
        let mut node = self.start_at(start);
        if let Some(type_parameters) = type_parameters {
            node.insert("typeParameters".into(), type_parameters);
        }
        node.insert("parameters".into(), Value::Array(parameters));
        node.insert("typeAnnotation".into(), annotation);
        Ok(self.finish(node, "TSFunctionType"))
    }

    pub(crate) fn parse_literal_public(&mut self) -> Result<Value, String> {
        self.parse_literal()
    }

    fn ts_parse_entity_name(&mut self) -> Result<Value, String> {
        let mut node = self.parse_ident_public(true)?;
        while self.lexer.kind == Type::Dot {
            self.ts_next()?;
            let right = self.parse_ident_public(true)?;
            let mut qualified = self.start_at(node_start(&node));
            qualified.insert("left".into(), node);
            qualified.insert("right".into(), right);
            node = self.finish(qualified, "TSQualifiedName");
        }
        Ok(node)
    }

    pub(crate) fn parse_ident_public(&mut self, liberal: bool) -> Result<Value, String> {
        self.parse_ident_inner(liberal)
    }

    fn ts_parse_type_arguments_if_present(&mut self) -> Result<Option<Value>, String> {
        if self.lexer.kind != Type::Relational {
            return Ok(None);
        }
        let text = match &self.lexer.value {
            crate::lexer::Value::Op(op) => crate::lexer::spell(op),
            _ => String::new(),
        };
        if text != "<" {
            return Ok(None);
        }
        self.ts_parse_type_arguments().map(Some)
    }

    /// `tsParseTypeArguments`: `<T, U>` as a `TSTypeParameterInstantiation`.
    pub(crate) fn ts_parse_type_arguments(&mut self) -> Result<Value, String> {
        let start = self.lexer.start;
        let mut node = self.start_at(start);
        self.ts_expect(Type::Relational)?;
        let mut params: Vec<Value> = Vec::new();
        while self.lexer.kind != Type::Relational {
            params.push(self.ts_parse_type()?);
            if self.lexer.kind == Type::Comma {
                self.ts_next()?;
            } else {
                break;
            }
        }
        self.ts_expect(Type::Relational)?;
        node.insert("params".into(), Value::Array(params));
        Ok(self.finish(node, "TSTypeParameterInstantiation"))
    }

    fn ts_parse_type_literal(&mut self) -> Result<Value, String> {
        let start = self.lexer.start;
        self.ts_expect(Type::BraceL)?;
        if self.ts_is_mapped_type_start() {
            let node = self.ts_parse_mapped_type(start)?;
            self.ts_expect(Type::BraceR)?;
            return Ok(self.finish(node, "TSMappedType"));
        }
        let mut members: Vec<Value> = Vec::new();
        while self.lexer.kind != Type::BraceR {
            let mut member = self.ts_parse_type_member()?;
            if self.lexer.kind == Type::Comma || self.lexer.kind == Type::Semi {
                self.ts_next()?;
                let end = self.lexer.last_tok_end;
                let loc = crate::lexer::get_line_info(&self.lexer.input, end);
                if let Some(object) = member.as_object_mut() {
                    object.insert("end".into(), json!(end));
                    if let Some(Value::Object(loc_map)) = object.get_mut("loc") {
                        loc_map.insert("end".into(), json!({"line": loc.0, "column": loc.1}));
                    }
                }
            }
            members.push(member);
        }
        self.ts_expect(Type::BraceR)?;
        let mut node = self.start_at(start);
        node.insert("members".into(), Value::Array(members));
        Ok(self.finish(node, "TSTypeLiteral"))
    }

    fn ts_is_mapped_type_start(&mut self) -> bool {
        let snapshot = self.lexer.snapshot();
        let mut result = false;
        if self.ts_word().as_deref() == Some("readonly") {
            if self.ts_next().is_ok()
                && self.lexer.kind == Type::BracketL
                && self.ts_next().is_ok()
                && self.lexer.kind == Type::Name
                && self.ts_next().is_ok()
            {
                result = self.ts_word().as_deref() == Some("in");
            }
        } else if self.lexer.kind == Type::PlusMin
            && matches!(
                &self.lexer.value,
                crate::lexer::Value::Op(op) if matches!(crate::lexer::spell(op).as_str(), "+" | "-")
            )
        {
            if self.ts_next().is_ok()
                && self.ts_word().as_deref() == Some("readonly")
                && self.ts_next().is_ok()
                && self.lexer.kind == Type::BracketL
                && self.ts_next().is_ok()
                && self.lexer.kind == Type::Name
                && self.ts_next().is_ok()
            {
                result = self.ts_word().as_deref() == Some("in");
            }
        } else if self.lexer.kind == Type::BracketL
            && self.ts_next().is_ok()
            && self.lexer.kind == Type::Name
            && self.ts_next().is_ok()
        {
            result = self.ts_word().as_deref() == Some("in");
        }
        self.lexer.restore(snapshot);
        result
    }

    fn ts_parse_mapped_type(&mut self, start: usize) -> Result<Map<String, Value>, String> {
        let mut node = self.start_at(start);
        if self.ts_word().as_deref() == Some("readonly") {
            self.ts_next()?;
            node.insert("readonly".into(), json!(true));
        } else if self.lexer.kind == Type::PlusMin
            && matches!(
                &self.lexer.value,
                crate::lexer::Value::Op(op) if matches!(crate::lexer::spell(op).as_str(), "+" | "-")
            )
        {
            let sign = match &self.lexer.value {
                crate::lexer::Value::Op(op) => crate::lexer::spell(op),
                _ => String::new(),
            };
            let snapshot = self.lexer.snapshot();
            self.ts_next()?;
            if self.ts_word().as_deref() == Some("readonly") {
                self.ts_next()?;
                node.insert("readonly".into(), json!(sign));
            } else {
                self.lexer.restore(snapshot);
            }
        }
        self.ts_expect(Type::BracketL)?;
        let parameter_start = self.lexer.start;
        let name = match &self.lexer.value {
            crate::lexer::Value::Word(word) => crate::lexer::spell(word),
            _ => String::new(),
        };
        self.ts_next()?;
        let mut parameter = self.start_at(parameter_start);
        parameter.insert("name".into(), json!(name));
        if !self.ts_is("in") {
            return Err(self.unexpected(self.lexer.start));
        }
        self.ts_next()?;
        let constraint = self.ts_parse_type()?;
        parameter.insert("constraint".into(), constraint);
        let parameter = self.finish(parameter, "TSTypeParameter");
        node.insert("typeParameter".into(), parameter);
        self.ts_expect(Type::BracketR)?;
        if self.ts_is("as") {
            self.ts_next()?;
            node.insert("nameType".into(), self.ts_parse_type()?);
        } else {
            node.insert("nameType".into(), Value::Null);
        }
        if self.lexer.kind == Type::Question {
            self.ts_next()?;
            node.insert("optional".into(), json!(true));
        } else if self.lexer.kind == Type::PlusMin {
            let text = match &self.lexer.value {
                crate::lexer::Value::Op(op) => crate::lexer::spell(op),
                _ => String::new(),
            };
            if matches!(text.as_str(), "+" | "-") {
                self.ts_next()?;
                if self.lexer.kind == Type::Question {
                    self.ts_next()?;
                    node.insert("optional".into(), json!(text));
                }
            }
        }
        if self.lexer.kind == Type::Colon {
            self.ts_next()?;
            node.insert("typeAnnotation".into(), self.ts_parse_type()?);
        }
        Ok(node)
    }

    fn ts_parse_type_member(&mut self) -> Result<Value, String> {
        let member_start = self.lexer.start;
        let readonly = if self.ts_is("readonly") {
            self.ts_next()?;
            true
        } else {
            false
        };
        if matches!(self.lexer.kind, Type::ParenL | Type::Relational) {
            let mut node = self.start_at(member_start);
            if readonly {
                node.insert("readonly".into(), json!(true));
            }
            if self.lexer.kind == Type::Relational {
                node.insert("typeParameters".into(), self.ts_parse_type_parameters()?);
            }
            self.ts_expect(Type::ParenL)?;
            let mut parameters: Vec<Value> = Vec::new();
            while self.lexer.kind != Type::ParenR {
                parameters.push(self.ts_parse_parameter()?);
                if self.lexer.kind == Type::Comma {
                    self.ts_next()?;
                } else {
                    break;
                }
            }
            self.ts_expect(Type::ParenR)?;
            node.insert("parameters".into(), Value::Array(parameters));
            if let Some(return_type) = self.ts_parse_return_type()? {
                node.insert("typeAnnotation".into(), return_type);
            }
            if self.lexer.kind == Type::Comma || self.lexer.kind == Type::Semi {
                self.ts_next()?;
            }
            return Ok(self.finish(node, "TSCallSignatureDeclaration"));
        }
        if self.lexer.kind == Type::BracketL {
            let snapshot = self.lexer.snapshot();
            match self.ts_parse_index_signature_member(member_start, readonly) {
                Ok(signature) => return Ok(signature),
                Err(_) => self.lexer.restore(snapshot),
            }
        }
        let start = member_start;
        if self.lexer.kind == Type::New {
            let mut id = self.start_at(start);
            id.insert("name".into(), json!("new"));
            self.ts_next()?;
            let id = self.finish(id, "Identifier");
            if matches!(self.lexer.kind, Type::ParenL | Type::Relational) {
                let mut node = self.start_at(start);
                if self.lexer.kind == Type::Relational {
                    node.insert("typeParameters".into(), self.ts_parse_type_parameters()?);
                }
                self.ts_expect(Type::ParenL)?;
                let mut parameters: Vec<Value> = Vec::new();
                while self.lexer.kind != Type::ParenR {
                    parameters.push(self.ts_parse_parameter()?);
                    if self.lexer.kind == Type::Comma {
                        self.ts_next()?;
                    } else {
                        break;
                    }
                }
                self.ts_expect(Type::ParenR)?;
                node.insert("parameters".into(), Value::Array(parameters));
                if let Some(return_type) = self.ts_parse_return_type()? {
                    node.insert("typeAnnotation".into(), return_type);
                }
                if self.lexer.kind == Type::Comma || self.lexer.kind == Type::Semi {
                    self.ts_next()?;
                }
                return Ok(self.finish(node, "TSConstructSignatureDeclaration"));
            }
            let mut node = self.start_at(start);
            node.insert("key".into(), id);
            if self.lexer.kind == Type::Question {
                self.ts_next()?;
                node.insert("optional".into(), json!(true));
            }
            if self.lexer.kind == Type::Colon {
                node.insert("typeAnnotation".into(), self.ts_parse_type_annotation()?);
            }
            return Ok(self.finish(node, "TSPropertySignature"));
        }
        let computed = self.lexer.kind == Type::BracketL;
        let key = if computed {
            self.ts_next()?;
            let key = if self.lexer.kind == Type::Name {
                self.parse_ident_public(true)?
            } else {
                self.ts_parse_type()?
            };
            self.ts_expect(Type::BracketR)?;
            key
        } else if matches!(self.lexer.kind, Type::String | Type::Num) {
            self.parse_literal_public()?
        } else {
            self.parse_ident_public(self.options_allow_reserved())?
        };
        let mut member_kind = "method".to_string();
        let mut key = key;
        if !computed
            && node_type(&key) == "Identifier"
            && matches!(
                key.get("name").and_then(Value::as_str),
                Some("get") | Some("set")
            )
            && !self.can_insert_semicolon()
            && matches!(
                self.lexer.kind,
                Type::Name | Type::String | Type::Num | Type::BracketL
            )
        {
            member_kind = key
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or("method")
                .to_string();
            key = if self.lexer.kind == Type::BracketL {
                self.ts_next()?;
                let inner = if self.lexer.kind == Type::Name {
                    self.parse_ident_public(true)?
                } else {
                    self.ts_parse_type()?
                };
                self.ts_expect(Type::BracketR)?;
                inner
            } else if matches!(self.lexer.kind, Type::String | Type::Num) {
                self.parse_literal_public()?
            } else {
                self.parse_ident_public(self.options_allow_reserved())?
            };
        }
        let mut member_optional = false;
        if self.lexer.kind == Type::Question {
            self.ts_next()?;
            member_optional = true;
        }
        if self.lexer.kind == Type::ParenL || self.lexer.kind == Type::Relational {
            // Method signature.
            let mut type_parameters = None;
            if self.lexer.kind == Type::Relational {
                type_parameters = Some(self.ts_parse_type_parameters()?);
            }
            self.ts_expect(Type::ParenL)?;
            let mut parameters: Vec<Value> = Vec::new();
            while self.lexer.kind != Type::ParenR {
                parameters.push(self.ts_parse_parameter()?);
                if self.lexer.kind == Type::Comma {
                    self.ts_next()?;
                } else {
                    break;
                }
            }
            self.ts_expect(Type::ParenR)?;
            let return_type = self.ts_parse_return_type()?;
            let mut node = self.start_at(start);
            node.insert("computed".into(), json!(computed));
            node.insert("key".into(), key);
            if member_optional {
                node.insert("optional".into(), json!(true));
            }
            if let Some(type_parameters) = type_parameters {
                node.insert("typeParameters".into(), type_parameters);
            }
            node.insert("parameters".into(), Value::Array(parameters));
            if let Some(return_type) = return_type {
                node.insert("typeAnnotation".into(), return_type);
            }
            node.insert("kind".into(), json!(member_kind));
            return Ok(self.finish(node, "TSMethodSignature"));
        }
        let mut node = self.start_at(start);
        node.insert("computed".into(), json!(computed));
        if readonly {
            node.insert("readonly".into(), json!(true));
        }
        node.insert("key".into(), key);
        if member_optional {
            node.insert("optional".into(), json!(true));
        }
        if self.lexer.kind == Type::Colon {
            node.insert("typeAnnotation".into(), self.ts_parse_type_annotation()?);
        }
        Ok(self.finish(node, "TSPropertySignature"))
    }

    fn ts_parse_index_signature_member(
        &mut self,
        start: usize,
        readonly: bool,
    ) -> Result<Value, String> {
        self.ts_next()?;
        let mut parameters = vec![self.ts_parse_index_parameter()?];
        while self.lexer.kind == Type::Comma {
            self.ts_next()?;
            parameters.push(self.ts_parse_index_parameter()?);
        }
        self.ts_expect(Type::BracketR)?;
        let annotation = self.ts_parse_type_annotation()?;
        let mut node = self.start_at(start);
        if readonly {
            node.insert("readonly".into(), json!(true));
        }
        node.insert(
            "parameters".into(),
            Value::Array(std::mem::take(&mut parameters)),
        );
        node.insert("typeAnnotation".into(), annotation);
        Ok(self.finish(node, "TSIndexSignature"))
    }

    fn ts_parse_index_parameter(&mut self) -> Result<Value, String> {
        let start = self.lexer.start;
        let name = self.parse_ident_public(false)?;
        let annotation = self.ts_parse_type_annotation()?;
        let mut param = self.start_at(start);
        param.insert(
            "name".into(),
            json!(name.get("name").and_then(Value::as_str).unwrap_or("")),
        );
        param.insert("typeAnnotation".into(), annotation);
        Ok(self.finish(param, "Identifier"))
    }

    fn ts_parse_tuple_type(&mut self) -> Result<Value, String> {
        let start = self.lexer.start;
        self.ts_expect(Type::BracketL)?;
        let mut elements: Vec<Value> = Vec::new();
        while self.lexer.kind != Type::BracketR {
            elements.push(self.ts_parse_tuple_element()?);
            if self.lexer.kind == Type::Comma {
                self.ts_next()?;
            } else {
                break;
            }
        }
        self.ts_expect(Type::BracketR)?;
        let mut node = self.start_at(start);
        node.insert("elementTypes".into(), Value::Array(elements));
        Ok(self.finish(node, "TSTupleType"))
    }

    fn ts_parse_tuple_element(&mut self) -> Result<Value, String> {
        let named = self.lexer.kind == Type::Name
            && match self.peek_after_name() {
                Type::Colon => true,
                Type::Question => self.peek_after_question_after_name() == Type::Colon,
                _ => false,
            };
        if named {
            let start = self.lexer.start;
            let label = self.parse_ident_public(false)?;
            let mut node = self.start_at(start);
            node.insert("label".into(), label);
            if self.lexer.kind == Type::Question {
                self.ts_next()?;
                node.insert("optional".into(), json!(true));
            } else {
                node.insert("optional".into(), json!(false));
            }
            self.ts_expect(Type::Colon)?;
            node.insert("elementType".into(), self.ts_parse_type()?);
            return Ok(self.finish(node, "TSNamedTupleMember"));
        }
        if self.lexer.kind == Type::Ellipsis {
            let start = self.lexer.start;
            self.ts_next()?;
            let annotation = self.ts_parse_type()?;
            let mut node = self.start_at(start);
            node.insert("typeAnnotation".into(), annotation);
            return Ok(self.finish(node, "TSRestType"));
        }
        let start = self.lexer.start;
        let element = self.ts_parse_type()?;
        if self.lexer.kind == Type::Question {
            self.ts_next()?;
            let mut node = self.start_at(start);
            node.insert("typeAnnotation".into(), element);
            return Ok(self.finish(node, "TSOptionalType"));
        }
        Ok(element)
    }

    fn peek_after_question_after_name(&mut self) -> Type {
        let snapshot = self.lexer.snapshot();
        let result = if self.ts_next().is_ok() && self.ts_next().is_ok() {
            self.lexer.kind
        } else {
            Type::Eof
        };
        self.lexer.restore(snapshot);
        result
    }

    fn peek_after_name(&mut self) -> Type {
        let snapshot = self.lexer.snapshot();
        let _ = self.ts_next();
        let kind = self.lexer.kind;
        self.lexer.restore(snapshot);
        kind
    }

    fn ts_parse_template_literal_type(&mut self) -> Result<Value, String> {
        let start = self.lexer.start;
        self.ts_expect(Type::BackQuote)?;
        let mut expressions: Vec<Value> = Vec::new();
        let mut quasis: Vec<Value> = Vec::new();
        loop {
            if self.lexer.kind == Type::BackQuote {
                break;
            }
            let raw = match &self.lexer.value {
                crate::lexer::Value::Str(text) => crate::lexer::spell(text),
                _ => String::new(),
            };
            let element_start = self.lexer.start;
            let mut element = self.start_at(element_start);
            let mut value = Map::new();
            value.insert("raw".into(), json!(raw));
            value.insert("cooked".into(), json!(raw));
            element.insert("value".into(), Value::Object(value));
            self.ts_next()?;
            let tail = self.lexer.kind == Type::BackQuote;
            element.insert("tail".into(), json!(tail));
            let element = self.finish(element, "TemplateElement");
            quasis.push(element);
            if tail {
                break;
            }
            self.ts_expect(Type::DollarBraceL)?;
            expressions.push(self.ts_parse_type()?);
            self.ts_expect(Type::BraceR)?;
        }
        self.ts_expect(Type::BackQuote)?;
        let mut template = self.start_at(start);
        template.insert("expressions".into(), Value::Array(expressions));
        template.insert("quasis".into(), Value::Array(quasis));
        let template = self.finish(template, "TemplateLiteral");
        let mut node = self.start_at(start);
        node.insert("literal".into(), template);
        Ok(self.finish(node, "TSLiteralType"))
    }

    fn ts_parse_import_type(&mut self) -> Result<Value, String> {
        let start = self.lexer.start;
        self.ts_next()?;
        self.ts_expect(Type::ParenL)?;
        let argument = if self.lexer.kind == Type::String {
            self.parse_literal_public()?
        } else {
            self.ts_parse_type()?
        };
        self.ts_expect(Type::ParenR)?;
        let mut node = self.start_at(start);
        node.insert("argument".into(), argument);
        if self.lexer.kind == Type::Dot {
            self.ts_next()?;
            node.insert("qualifier".into(), self.ts_parse_entity_name()?);
        }
        if let Some(arguments) = self.ts_parse_type_arguments_if_present()? {
            node.insert("typeArguments".into(), arguments);
        }
        Ok(self.finish(node, "TSImportType"))
    }

    fn ts_parse_constructor_type(&mut self) -> Result<Value, String> {
        let start = self.lexer.start;
        self.ts_next()?;
        let mut type_parameters = None;
        if self.lexer.kind == Type::Relational {
            type_parameters = Some(self.ts_parse_type_parameters()?);
        }
        self.ts_expect(Type::ParenL)?;
        let mut parameters: Vec<Value> = Vec::new();
        while self.lexer.kind != Type::ParenR {
            parameters.push(self.ts_parse_parameter()?);
            if self.lexer.kind == Type::Comma {
                self.ts_next()?;
            } else {
                break;
            }
        }
        self.ts_expect(Type::ParenR)?;
        let arrow_start = self.lexer.start;
        self.ts_expect(Type::Arrow)?;
        let return_type = self.ts_parse_type()?;
        let mut annotation = self.start_at(arrow_start);
        annotation.insert("typeAnnotation".into(), return_type);
        let annotation = self.finish(annotation, "TSTypeAnnotation");
        let mut node = self.start_at(start);
        node.insert("abstract".into(), json!(false));
        if let Some(type_parameters) = type_parameters {
            node.insert("typeParameters".into(), type_parameters);
        }
        node.insert("parameters".into(), Value::Array(parameters));
        node.insert("typeAnnotation".into(), annotation);
        Ok(self.finish(node, "TSConstructorType"))
    }

    /// A parameter in a function type or signature.
    pub(crate) fn ts_parse_parameter(&mut self) -> Result<Value, String> {
        if self.lexer.kind == Type::Ellipsis {
            let start = self.lexer.start;
            self.ts_next()?;
            let argument = self.parse_binding_atom_public()?;
            let mut node = self.start_at(start);
            node.insert("argument".into(), argument);
            if self.lexer.kind == Type::Colon {
                let annotation = self.ts_parse_type_annotation()?;
                node.insert("typeAnnotation".into(), annotation);
            }
            return Ok(self.finish(node, "RestElement"));
        }
        let start = self.lexer.start;
        let atom = if self.lexer.kind == Type::This {
            let mut identifier = self.start_node();
            identifier.insert("name".into(), json!("this"));
            self.ts_next()?;
            self.finish(identifier, "Identifier")
        } else {
            self.parse_binding_atom_public()?
        };
        let atom = self.ts_parse_optional_and_annotation(atom)?;
        self.parse_maybe_default_public(start, atom)
    }

    pub(crate) fn parse_binding_atom_public(&mut self) -> Result<Value, String> {
        self.parse_binding_atom_inner()
    }

    pub(crate) fn parse_maybe_default_public(
        &mut self,
        start: usize,
        left: Value,
    ) -> Result<Value, String> {
        self.parse_maybe_default_inner(start, Some(left))
    }

    pub(crate) fn options_allow_reserved(&self) -> bool {
        true
    }

    // ---- type parameters -----------------------------------------------------------------

    /// `<T extends C = D, in out U>` as a `TSTypeParameterDeclaration`.
    pub(crate) fn ts_parse_type_parameters(&mut self) -> Result<Value, String> {
        let start = self.lexer.start;
        self.ts_expect(Type::Relational)?;
        let mut params: Vec<Value> = Vec::new();
        while self.lexer.kind != Type::Relational {
            params.push(self.ts_parse_type_parameter()?);
            if self.lexer.kind == Type::Comma {
                self.ts_next()?;
            } else {
                break;
            }
        }
        self.ts_expect(Type::Relational)?;
        let mut node = self.start_at(start);
        node.insert("params".into(), Value::Array(params));
        Ok(self.finish(node, "TSTypeParameterDeclaration"))
    }

    pub(crate) fn ts_parse_type_parameter(&mut self) -> Result<Value, String> {
        let start = self.lexer.start;
        let mut node = self.start_at(start);
        let mut flags: Vec<String> = Vec::new();
        while matches!(
            self.ts_word().as_deref(),
            Some("const") | Some("in") | Some("out")
        ) {
            flags.push(self.ts_word().unwrap_or_default());
            self.ts_next()?;
        }
        let name = match &self.lexer.value {
            crate::lexer::Value::Word(word) => crate::lexer::spell(word),
            _ => String::new(),
        };
        if name.is_empty() {
            return Err(self.unexpected(self.lexer.start));
        }
        self.ts_next()?;
        node.insert("name".into(), json!(name));
        for flag in flags {
            node.insert(flag, json!(true));
        }
        if self.ts_is("extends") {
            self.ts_next()?;
            node.insert("constraint".into(), self.ts_parse_type()?);
        }
        if self.lexer.kind == Type::Eq {
            self.ts_next()?;
            node.insert("default".into(), self.ts_parse_type()?);
        }
        Ok(self.finish(node, "TSTypeParameter"))
    }
}

impl Parser {
    fn ts_peek_word(&mut self) -> Option<String> {
        let snapshot = self.lexer.snapshot();
        let result = if self.ts_next().is_ok() {
            self.ts_word()
        } else {
            None
        };
        self.lexer.restore(snapshot);
        result
    }

    pub(crate) fn ts_peek_kind_public(&mut self) -> Type {
        let snapshot = self.lexer.snapshot();
        let result = if self.ts_next().is_ok() {
            self.lexer.kind
        } else {
            Type::Eof
        };
        self.lexer.restore(snapshot);
        result
    }

    fn ts_peek_kind(&mut self) -> Type {
        let snapshot = self.lexer.snapshot();
        let result = if self.ts_next().is_ok() {
            self.lexer.kind
        } else {
            Type::Eof
        };
        self.lexer.restore(snapshot);
        result
    }

    /// `export type { A }` / `export type *` keep exportKind "type"; `export type T = …` is a
    /// declaration.
    pub(crate) fn ts_type_keyword_starts_export_list(&mut self) -> bool {
        matches!(self.ts_peek_kind(), Type::BraceL | Type::Star)
    }

    /// A statement that only TypeScript starts, parsed before acorn's dispatch.
    pub(crate) fn ts_parse_statement_start(
        &mut self,
        node: &mut Map<String, Value>,
        context: Option<&str>,
        _top_level: bool,
    ) -> Result<Option<Value>, String> {
        let word = if self.lexer.kind == Type::Name {
            self.ts_word()
        } else {
            None
        };
        if self.lexer.contains_esc {
            return Ok(None);
        }
        match word.as_deref() {
            Some("type") if matches!(self.ts_peek_kind(), Type::Name) => {
                self.ts_next()?;
                let id = self.parse_ident_public(false)?;
                self.declare_type_name(&id);
                let mut result = std::mem::take(node);
                result.insert("id".into(), id);
                if self.lexer.kind == Type::Relational {
                    result.insert("typeParameters".into(), self.ts_parse_type_parameters()?);
                }
                self.ts_expect(Type::Eq)?;
                result.insert("typeAnnotation".into(), self.ts_parse_type()?);
                self.semicolon()?;
                Ok(Some(self.finish(result, "TSTypeAliasDeclaration")))
            }
            Some("interface") => {
                let mut result = std::mem::take(node);
                self.ts_next()?;
                let id = self.parse_ident_public(false)?;
                self.declare_type_name(&id);
                result.insert("id".into(), id);
                if self.lexer.kind == Type::Relational {
                    result.insert("typeParameters".into(), self.ts_parse_type_parameters()?);
                }
                let mut extends: Vec<Value> = Vec::new();
                if self.eat(Type::Extends)? {
                    loop {
                        let start = self.lexer.start;
                        let expression = self.ts_parse_entity_name()?;
                        let mut heritage = self.start_at(start);
                        heritage.insert("expression".into(), expression);
                        if let Some(arguments) = self.ts_parse_type_arguments_if_present_public()? {
                            heritage.insert("typeParameters".into(), arguments);
                        }
                        extends.push(self.finish(heritage, "TSExpressionWithTypeArguments"));
                        if self.lexer.kind != Type::Comma {
                            break;
                        }
                        self.ts_next()?;
                    }
                    result.insert("extends".into(), Value::Array(extends));
                }
                let body_start = self.lexer.start;
                self.ts_expect(Type::BraceL)?;
                let mut members: Vec<Value> = Vec::new();
                while self.lexer.kind != Type::BraceR {
                    let mut member = self.ts_parse_type_member()?;
                    if self.lexer.kind == Type::Comma || self.lexer.kind == Type::Semi {
                        self.ts_next()?;
                        let end = self.lexer.last_tok_end;
                        let loc = crate::lexer::get_line_info(&self.lexer.input, end);
                        if let Some(object) = member.as_object_mut() {
                            object.insert("end".into(), json!(end));
                            if let Some(Value::Object(loc_map)) = object.get_mut("loc") {
                                loc_map
                                    .insert("end".into(), json!({"line": loc.0, "column": loc.1}));
                            }
                        }
                    }
                    members.push(member);
                }
                self.ts_expect(Type::BraceR)?;
                let mut body = self.start_at(body_start);
                body.insert("body".into(), Value::Array(members));
                result.insert("body".into(), self.finish(body, "TSInterfaceBody"));
                Ok(Some(self.finish(result, "TSInterfaceDeclaration")))
            }
            Some("enum") => {
                let result = std::mem::take(node);
                Ok(Some(self.ts_parse_enum(result, false)?))
            }
            Some("const") if self.ts_peek_word().as_deref() == Some("enum") => {
                let result = std::mem::take(node);
                Ok(Some(self.ts_parse_enum(result, true)?))
            }
            Some("namespace") | Some("module") => {
                let snapshot = self.lexer.snapshot();
                let _ = self.ts_next();
                let follows_declaration = (self.lexer.kind == Type::Name
                    || (word.as_deref() == Some("module") && self.lexer.kind == Type::String))
                    && matches!(self.ts_peek_kind_public(), Type::BraceL | Type::Dot);
                self.lexer.restore(snapshot);
                if !follows_declaration {
                    return Ok(None);
                }
                let result = std::mem::take(node);
                Ok(Some(self.ts_parse_module(result)?))
            }
            Some("global") if self.ts_peek_kind() == Type::BraceL => {
                let mut result = std::mem::take(node);
                self.ts_next()?;
                result.insert("global".into(), json!(true));
                result.insert("id".into(), self.parse_ident_public(true)?);
                result.insert("body".into(), self.ts_parse_module_block()?);
                Ok(Some(self.finish(result, "TSModuleDeclaration")))
            }
            Some("declare")
                if {
                    let snapshot = self.lexer.snapshot();
                    let _ = self.ts_next();
                    let next_word = self.ts_word();
                    let ok = matches!(
                        next_word.as_deref(),
                        Some("type")
                            | Some("interface")
                            | Some("enum")
                            | Some("namespace")
                            | Some("module")
                            | Some("global")
                            | Some("class")
                            | Some("abstract")
                            | Some("function")
                            | Some("const")
                            | Some("let")
                            | Some("var")
                    ) || matches!(
                        self.lexer.kind,
                        Type::Function | Type::Class | Type::Const | Type::Var
                    );
                    self.lexer.restore(snapshot);
                    ok
                } =>
            {
                self.ts_next()?;
                self.ambient = true;
                let inner = self.parse_statement(context, false);
                self.ambient = false;
                let inner = inner?;
                let mut object = match inner.as_object() {
                    Some(object) => object.clone(),
                    None => return Ok(None),
                };
                let outer_start = node.get("start").cloned().unwrap_or(Value::Null);
                let outer_loc_start = node
                    .get("loc")
                    .and_then(|loc| loc.get("start"))
                    .cloned()
                    .unwrap_or(Value::Null);
                object.insert("start".into(), outer_start);
                if let Some(Value::Object(loc)) = object.get_mut("loc") {
                    loc.insert("start".into(), outer_loc_start);
                }
                if node_type(&Value::Object(object.clone())) == "ExportNamedDeclaration" {
                    return Ok(Some(Value::Object(object)));
                }
                object.insert("declare".into(), json!(true));
                Ok(Some(Value::Object(object)))
            }
            Some("abstract") if self.ts_peek_word().as_deref() == Some("class") => {
                let result = std::mem::take(node);
                self.ts_next()?;
                Ok(Some(self.ts_parse_abstract_class(result)?))
            }
            _ => Ok(None),
        }
    }

    fn ts_parse_abstract_class(&mut self, node: Map<String, Value>) -> Result<Value, String> {
        let mut node = node;
        node.insert("abstract".into(), json!(true));
        self.ts_parse_class_body(node)
    }

    pub(crate) fn ts_parse_class_body(
        &mut self,
        node: Map<String, Value>,
    ) -> Result<Value, String> {
        self.parse_class_with_node(node, true)
    }

    fn ts_parse_enum(
        &mut self,
        mut node: Map<String, Value>,
        is_const: bool,
    ) -> Result<Value, String> {
        if is_const {
            self.ts_next()?;
            node.insert("const".into(), json!(true));
        }
        self.ts_next()?;
        let id = self.parse_ident_public(false)?;
        self.declare_type_name(&id);
        node.insert("id".into(), id);
        self.ts_expect(Type::BraceL)?;
        let mut members: Vec<Value> = Vec::new();
        while self.lexer.kind != Type::BraceR {
            let start = self.lexer.start;
            let id = if matches!(self.lexer.kind, Type::String | Type::Num) {
                self.parse_literal_public()?
            } else {
                self.parse_ident_public(true)?
            };
            let mut member = self.start_at(start);
            member.insert("id".into(), id);
            if self.lexer.kind == Type::Eq {
                self.ts_next()?;
                member.insert("initializer".into(), self.parse_maybe_assign_public(false)?);
            }
            members.push(self.finish(member, "TSEnumMember"));
            if self.lexer.kind == Type::Comma {
                self.ts_next()?;
            } else {
                break;
            }
        }
        self.ts_expect(Type::BraceR)?;
        node.insert("members".into(), Value::Array(members));
        Ok(self.finish(node, "TSEnumDeclaration"))
    }

    fn ts_parse_module(&mut self, mut node: Map<String, Value>) -> Result<Value, String> {
        self.ts_next()?;
        let id = self.parse_ident_public(true)?;
        self.declare_type_name(&id);
        node.insert("id".into(), id);
        if self.lexer.kind == Type::Dot {
            // A qualified name nests module declarations.
            self.ts_next()?;
            let mut inner = self.start_at(self.lexer.start);
            let inner_value = self.ts_parse_module_after_id(inner.clone())?;
            node.insert("body".into(), inner_value);
            let _ = &mut inner;
            return Ok(self.finish(node, "TSModuleDeclaration"));
        }
        if self.lexer.kind == Type::BraceL {
            node.insert("body".into(), self.ts_parse_module_block()?);
        } else if matches!(self.lexer.kind, Type::String) {
            let id = self.parse_literal_public()?;
            node.insert("id".into(), id);
            node.insert("body".into(), self.ts_parse_module_block()?);
        } else {
            node.insert("body".into(), Value::Null);
        }
        Ok(self.finish(node, "TSModuleDeclaration"))
    }

    fn ts_parse_module_after_id(&mut self, mut node: Map<String, Value>) -> Result<Value, String> {
        if self.lexer.kind == Type::BraceL {
            node.insert("body".into(), self.ts_parse_module_block()?);
        } else {
            node.insert("body".into(), Value::Null);
        }
        Ok(self.finish(node, "TSModuleDeclaration"))
    }

    fn ts_parse_module_block(&mut self) -> Result<Value, String> {
        let start = self.lexer.start;
        let mut node = self.start_at(start);
        self.ts_expect(Type::BraceL)?;
        let mut body: Vec<Value> = Vec::new();
        while self.lexer.kind != Type::BraceR {
            body.push(self.parse_statement(None, true)?);
        }
        self.ts_expect(Type::BraceR)?;
        node.insert("body".into(), Value::Array(body));
        Ok(self.finish(node, "TSModuleBlock"))
    }

    pub(crate) fn parse_maybe_assign_public(&mut self, for_init: bool) -> Result<Value, String> {
        self.parse_maybe_assign_inner(for_init)
    }

    pub(crate) fn ts_parse_type_arguments_if_present_public(
        &mut self,
    ) -> Result<Option<Value>, String> {
        self.ts_parse_type_arguments_if_present()
    }

    /// `parseParenItem`: an arrow parameter's `?` and type annotation.
    pub(crate) fn ts_parse_paren_item(&mut self, can_be_arrow: bool) -> Result<Value, String> {
        if can_be_arrow {
            let snapshot = self.lexer.snapshot();
            let start = self.lexer.start;
            if let Ok(atom) = self.parse_binding_atom_inner() {
                {
                    let is_parameter = if self.lexer.kind == Type::Colon {
                        true
                    } else if self.lexer.kind == Type::Question {
                        matches!(
                            self.ts_peek_kind_public(),
                            Type::Colon | Type::Comma | Type::ParenR | Type::Eq
                        )
                    } else {
                        false
                    };
                    if is_parameter {
                        let mut atom = atom;
                        if self.lexer.kind == Type::Question {
                            self.ts_next()?;
                            if let Some(object) = atom.as_object_mut() {
                                object.insert("optional".into(), json!(true));
                            }
                        }
                        if self.lexer.kind == Type::Colon {
                            let annotation_start = self.lexer.start;
                            let type_annotation = self.ts_parse_type_annotation()?;
                            let mut node = self.start_at(annotation_start);
                            node.insert("expression".into(), atom);
                            node.insert("typeAnnotation".into(), type_annotation);
                            let cast = self.finish(node, "TSTypeCastExpression");
                            let mut errors = crate::parser::DestructuringErrors::new();
                            return self.ts_parse_default_or_assign(start, cast, &mut errors);
                        }
                        let mut errors = crate::parser::DestructuringErrors::new();
                        let value = self.ts_parse_default_or_assign(start, atom, &mut errors)?;
                        return Ok(value);
                    }
                }
            }
            self.lexer.restore(snapshot);
        }
        let mut errors = crate::parser::DestructuringErrors::new();
        let item = self.parse_maybe_assign_inner_with_errors(false, Some(&mut errors))?;
        if self.lexer.kind == Type::Colon {
            let start = self.lexer.start;
            let type_annotation = self.ts_parse_type_annotation()?;
            let mut node = self.start_at(start);
            node.insert("expression".into(), item);
            node.insert("typeAnnotation".into(), type_annotation);
            return Ok(self.finish(node, "TSTypeCastExpression"));
        }
        Ok(item)
    }

    fn ts_parse_default_or_assign(
        &mut self,
        start: usize,
        left: Value,
        _errors: &mut crate::parser::DestructuringErrors,
    ) -> Result<Value, String> {
        if self.lexer.kind == Type::Eq {
            self.parse_maybe_default_public(start, left)
        } else {
            Ok(left)
        }
    }

    /// `<T>(…) =>` generic arrows and `<T>expr` type assertions.
    pub(crate) fn ts_parse_arrow_with_return(
        &mut self,
        node: Map<String, Value>,
        params: Vec<Value>,
        is_async: bool,
        return_type: Option<Value>,
    ) -> Result<Value, String> {
        let mut node = node;
        if let Some(return_type) = return_type {
            node.insert("returnType".into(), return_type);
        }
        self.parse_arrow_expression_with_return(node, params, is_async, true)
    }

    pub(crate) fn ts_parse_angle_expression(&mut self) -> Result<Value, String> {
        let start = self.lexer.start;
        let snapshot = self.lexer.snapshot();
        self.lexer.in_type = true;
        if self.ts_expect(Type::Relational).is_ok() {
            if let Ok(type_parameters) = self.ts_parse_type_parameters_body(start) {
                if self.lexer.kind == Type::ParenL {
                    self.ts_expect(Type::ParenL)?;
                    let params = self.parse_binding_list_public();
                    if let Ok(params) = params {
                        let return_type = self.ts_parse_return_type()?;
                        if self.lexer.kind == Type::Arrow {
                            self.lexer.in_type = false;
                            self.ts_next()?;
                            let mut node = self.start_at(start);
                            node.insert("id".into(), Value::Null);
                            node.insert("expression".into(), json!(false));
                            node.insert("generator".into(), json!(false));
                            node.insert("async".into(), json!(false));
                            node.insert("params".into(), Value::Array(params));
                            if let Some(return_type) = return_type {
                                node.insert("returnType".into(), return_type);
                            }
                            node.insert("typeParameters".into(), type_parameters);
                            self.parse_function_body_for_arrow(&mut node)?;
                            return Ok(self.finish(node, "ArrowFunctionExpression"));
                        }
                    }
                }
            }
        }
        self.lexer.restore(snapshot);
        self.lexer.in_type = true;
        self.ts_expect(Type::Relational)?;
        let type_annotation = self.ts_parse_type()?;
        self.ts_expect(Type::Relational)?;
        self.lexer.in_type = false;
        let expression = self.parse_maybe_unary_public(false)?;
        let mut node = self.start_at(start);
        node.insert("expression".into(), expression);
        node.insert("typeAnnotation".into(), type_annotation);
        Ok(self.finish(node, "TSTypeAssertion"))
    }

    fn ts_parse_type_parameters_body(&mut self, start: usize) -> Result<Value, String> {
        // The opening `<` was already consumed.
        let mut params: Vec<Value> = Vec::new();
        while self.lexer.kind != Type::Relational {
            params.push(self.ts_parse_type_parameter()?);
            if self.lexer.kind == Type::Comma {
                self.ts_next()?;
            } else {
                break;
            }
        }
        self.ts_expect(Type::Relational)?;
        let mut node = self.start_at(start);
        node.insert("params".into(), Value::Array(params));
        Ok(self.finish(node, "TSTypeParameterDeclaration"))
    }

    /// The `as`/`satisfies` operator after an expression.
    pub(crate) fn ts_parse_as_expression(
        &mut self,
        expression: Value,
        start: usize,
    ) -> Result<Option<Value>, String> {
        let word = self.ts_word();
        if self.lexer.contains_esc
            || !matches!(word.as_deref(), Some("as") | Some("satisfies"))
            || self.lexer.kind != Type::Name
        {
            return Ok(None);
        }
        let operator = word.unwrap_or_default();
        self.ts_next()?;
        let type_annotation = self.ts_parse_type()?;
        let mut node = self.start_at(start);
        node.insert("expression".into(), expression);
        node.insert("typeAnnotation".into(), type_annotation);
        Ok(Some(self.finish(
            node,
            if operator == "as" {
                "TSAsExpression"
            } else {
                "TSSatisfiesExpression"
            },
        )))
    }

    /// A postfix `!` after an expression.
    pub(crate) fn ts_parse_non_null(&mut self, expression: Value) -> Result<Option<Value>, String> {
        if self.lexer.kind != Type::Prefix {
            return Ok(None);
        }
        let text = match &self.lexer.value {
            crate::lexer::Value::Op(op) => crate::lexer::spell(op),
            _ => String::new(),
        };
        if text != "!" || self.can_insert_semicolon() {
            return Ok(None);
        }
        let start = node_start(&expression);
        self.ts_next()?;
        let mut node = self.start_at(start);
        node.insert("expression".into(), expression);
        Ok(Some(self.finish(node, "TSNonNullExpression")))
    }
}

/// Sets `node.end`/`node.loc.end` to `end_node`'s end, as acorn-typescript does when it extends a
/// node over its type annotation.
fn name_type(node: &Value) -> &str {
    node.get("type").and_then(Value::as_str).unwrap_or("")
}

fn extend_to(node: &mut Value, end_node: &Value) {
    let end = end_node.get("end").cloned().unwrap_or(Value::Null);
    let loc_end = end_node
        .get("loc")
        .and_then(|loc| loc.get("end"))
        .cloned()
        .unwrap_or(Value::Null);
    if let Some(object) = node.as_object_mut() {
        object.insert("end".into(), end);
        if let Some(Value::Object(loc)) = object.get_mut("loc") {
            loc.insert("end".into(), loc_end);
        }
    }
}
