//! The XPath evaluator: paths and axes, predicates, operators, sequence types and function calls
//! over the values in `value.rs`.

use std::cmp::Ordering;
use std::collections::HashMap;
use std::rc::Rc;

use super::Failure;
use super::ast::*;
use super::casts;
use super::datetime::{DateTime, Duration};
use super::functions;
use super::parser::XS_NS;
use super::tree::{Node, Tree};
use super::value::{
    AKind, AValue, Atomic, Env, FnValue, Item, MapValue, atomize, atomize_all, compare_atoms, ebv,
    numeric_of, sequence_instance,
};

pub(crate) struct Focus {
    pub item: Option<Item>,
    pub position: usize,
    pub size: usize,
}

impl Focus {
    pub fn new(item: Option<Item>, position: usize, size: usize) -> Self {
        Focus {
            item,
            position,
            size,
        }
    }
}

pub(crate) struct Eval<'t, 'g> {
    pub tree: &'t Tree<'g>,
    pub generated: HashMap<Node, usize>,
    pub now: DateTime,
    depth: usize,
}

impl<'t, 'g> Eval<'t, 'g> {
    pub fn new(tree: &'t Tree<'g>) -> Self {
        Eval {
            tree,
            generated: HashMap::new(),
            now: now(),
            depth: 0,
        }
    }

    pub fn eval(&mut self, expr: &Expr, focus: &Focus, env: &Env) -> Result<Vec<Item>, Failure> {
        self.depth += 1;
        if self.depth > 512 {
            self.depth -= 1;
            return Err(Failure::Other(
                "XPath expression is too deeply nested".to_owned(),
            ));
        }
        let result = self.eval_inner(expr, focus, env);
        self.depth -= 1;
        result
    }

    fn eval_inner(&mut self, expr: &Expr, focus: &Focus, env: &Env) -> Result<Vec<Item>, Failure> {
        Ok(match expr {
            Expr::Sequence(items) => {
                let mut out = Vec::new();
                for item in items {
                    out.extend(self.eval(item, focus, env)?);
                }
                out
            }
            Expr::Lit(lit) => vec![Item::Atom(match lit {
                Lit::Integer(value) => Atomic::number(AKind::Integer, *value),
                Lit::Decimal(value) => Atomic::number(AKind::Decimal, *value),
                Lit::Double(value) => Atomic::number(AKind::Double, *value),
                Lit::Str(text) => Atomic::string(AKind::String, text.clone()),
            })],
            Expr::Var(name) => match env.iter().rev().find(|(bound, _)| bound == name) {
                Some((_, value)) => value.clone(),
                None => {
                    return Err(Failure::Query(format!(
                        "XPST0008, The variable {name} is not in scope."
                    )));
                }
            },
            Expr::ContextItem => match &focus.item {
                Some(item) => vec![item.clone()],
                None => {
                    return Err(Failure::Query(
                        "XPDY0002: The context item is absent".to_owned(),
                    ));
                }
            },
            Expr::Path { start, steps } => {
                let mut current: Vec<Item> = match start {
                    PathStart::Root => vec![Item::Node(Node::Doc)],
                    PathStart::Context => match &focus.item {
                        Some(item) => vec![item.clone()],
                        None => {
                            return Err(Failure::Query(
                                "XPDY0002: The context item is absent".to_owned(),
                            ));
                        }
                    },
                };
                for step in steps {
                    current = self.apply_step(step, current, env)?;
                }
                current
            }
            Expr::Filter { base, predicates } => {
                let items = self.eval(base, focus, env)?;
                self.filter(items, predicates, env)?
            }
            Expr::Call { name, args } => {
                let mut evaluated = Vec::with_capacity(args.len());
                for arg in args {
                    evaluated.push(self.eval(arg, focus, env)?);
                }
                self.call(name, &evaluated, focus, env)?
            }
            Expr::DynamicCall { callee, args } => {
                let callee = self.eval(callee, focus, env)?;
                let mut evaluated = Vec::with_capacity(args.len());
                for arg in args {
                    evaluated.push(self.eval(arg, focus, env)?);
                }
                self.dynamic_call(callee, &evaluated, env)?
            }
            Expr::NamedFunctionRef { name, arity } => {
                vec![Item::Func(Rc::new(self.named_function(name, *arity)?))]
            }
            Expr::InlineFunction {
                params,
                body,
                arity,
            } => {
                vec![Item::Func(Rc::new(FnValue::Inline {
                    params: params.clone(),
                    arity: *arity,
                    body: Rc::new((**body).clone()),
                    env: env.clone(),
                }))]
            }
            Expr::Unary { minus, operand } => {
                let value = self.eval(operand, focus, env)?;
                if value.is_empty() {
                    return Ok(Vec::new());
                }
                if value.len() > 1 {
                    return Err(Failure::Query(
                        "XPTY0004: the operands of the \"unaryOp\" operator should be empty or singleton."
                            .to_owned(),
                    ));
                }
                let atom = atomize(&value[0], self.tree)?;
                let number = match &atom.value {
                    AValue::Num(n) => *n,
                    AValue::Str(text) if atom.kind.is_string_like() => {
                        Atomic::cast_double(text).unwrap_or(f64::NAN)
                    }
                    _ => f64::NAN,
                };
                let kind = if atom.kind.is_numeric() {
                    atom.kind
                } else {
                    AKind::Double
                };
                vec![Item::Atom(Atomic::number(
                    kind,
                    if *minus { -number } else { number },
                ))]
            }
            Expr::Binary { op, left, right } => self.binary(*op, left, right, focus, env)?,
            Expr::If {
                condition,
                then,
                otherwise,
            } => {
                let value = self.eval(condition, focus, env)?;
                if ebv(&value)? {
                    self.eval(then, focus, env)?
                } else {
                    self.eval(otherwise, focus, env)?
                }
            }
            Expr::Switch {
                operand,
                cases,
                default,
            } => {
                let value = self.eval(operand, focus, env)?;
                let switch_atoms = atomize_all(&value, self.tree)?;
                if switch_atoms.len() > 1 {
                    return Err(Failure::Query(
                        "XPTY0004: The switch operand must be a single atomic value.".to_owned(),
                    ));
                }
                for (operands, result) in cases {
                    let mut matched = false;
                    for case in operands {
                        let case_value = self.eval(case, focus, env)?;
                        let case_atoms = atomize_all(&case_value, self.tree)?;
                        matched = match (switch_atoms.as_slice(), case_atoms.as_slice()) {
                            ([], []) => true,
                            ([left], [right]) => {
                                matches!(compare_atoms(left, right), Ok(Some(Ordering::Equal)))
                            }
                            _ => false,
                        };
                        if matched {
                            break;
                        }
                    }
                    if matched {
                        return self.eval(result, focus, env);
                    }
                }
                self.eval(default, focus, env)?
            }
            Expr::For { binds, body } => self.for_expr(binds, body, focus, env)?,
            Expr::Let { binds, body } => {
                let mut scope = env.clone();
                for bind in binds {
                    let value = self.eval(&bind.expr, focus, &scope)?;
                    scope.push((bind.name.clone(), value));
                }
                self.eval(body, focus, &scope)?
            }
            Expr::Quantified { every, binds, body } => {
                self.quantified(*every, binds, body, focus, env)?
            }
            Expr::MapConstructor(entries) => {
                let mut map: Vec<(Atomic, Vec<Item>)> = Vec::new();
                for (key, value) in entries {
                    let key_items = self.eval(key, focus, env)?;
                    let key_atom = match key_items.as_slice() {
                        [item] => atomize(item, self.tree)?,
                        _ => {
                            return Err(Failure::Query(
                                "XPTY0004: A key of a map should be a single atomizable value."
                                    .to_owned(),
                            ));
                        }
                    };
                    let value_items = self.eval(value, focus, env)?;
                    match map
                        .iter_mut()
                        .find(|(existing, _)| super::value::same_key(existing, &key_atom))
                    {
                        Some((_, slot)) => *slot = value_items,
                        None => map.push((key_atom, value_items)),
                    }
                }
                vec![Item::Map(Rc::new(MapValue { entries: map }))]
            }
            Expr::ArraySquare(members) => {
                let mut values = Vec::with_capacity(members.len());
                for member in members {
                    match self.eval(member, focus, env)?.as_slice() {
                        [item] => values.push(vec![item.clone()]),
                        _ => {
                            return Err(Failure::Query(
                                "XPTY0004: The expression to build an array from should return a single item."
                                    .to_owned(),
                            ));
                        }
                    }
                }
                vec![Item::Array(Rc::new(super::value::ArrayValue {
                    members: values,
                }))]
            }
            Expr::ArrayCurly(items) => {
                let flat = self.eval(&items[0], focus, env)?;
                vec![Item::Array(Rc::new(super::value::ArrayValue {
                    members: flat.into_iter().map(|item| vec![item]).collect(),
                }))]
            }
            Expr::Lookup { base, key } => {
                let items = self.eval(base, focus, env)?;
                self.lookup(items, key, focus, env)?
            }
            Expr::Arrow { left, name, args } => {
                let arity = args.len() + 1;
                if !functions::registered(name, arity) {
                    let display = if name.prefix.is_empty() {
                        QName {
                            ns: None,
                            prefix: String::new(),
                            local: name.local.clone(),
                        }
                    } else {
                        name.clone()
                    };
                    return Err(functions::unknown_function(&display, arity));
                }
                let first = self.eval(left, focus, env)?;
                let mut evaluated = vec![first];
                for arg in args {
                    evaluated.push(self.eval(arg, focus, env)?);
                }
                self.call(name, &evaluated, focus, env)?
            }
            Expr::ArrowDynamic { left, callee, args } => {
                let callee = self.eval(callee, focus, env)?;
                let first = self.eval(left, focus, env)?;
                let mut evaluated = vec![first];
                for arg in args {
                    evaluated.push(self.eval(arg, focus, env)?);
                }
                self.dynamic_call(callee, &evaluated, env)?
            }
            Expr::InstanceOf { expr, ty } => {
                let value = self.eval(expr, focus, env)?;
                vec![Item::Atom(Atomic::boolean(sequence_instance(
                    &value, ty, self.tree,
                )))]
            }
            Expr::Cast { expr, ty } => self.cast_expr(expr, ty, focus, env)?,
            Expr::Castable { expr, ty } => {
                let value = self.eval(expr, focus, env)?;
                let ok = self.try_cast_value(&value, ty).is_ok();
                vec![Item::Atom(Atomic::boolean(ok))]
            }
            Expr::NodeConstructor(kind) => {
                let method = if kind == "attribute" {
                    "createAttributeNS"
                } else {
                    "createElementNS"
                };
                return Err(super::tree::js_missing(method));
            }
        })
    }

    fn for_expr(
        &mut self,
        binds: &[VarBind],
        body: &Expr,
        focus: &Focus,
        env: &Env,
    ) -> Result<Vec<Item>, Failure> {
        let mut rows: Vec<Env> = vec![env.clone()];
        for bind in binds {
            let mut next = Vec::new();
            for scope in &rows {
                for value in self.eval(&bind.expr, focus, scope)? {
                    let mut bound = scope.clone();
                    bound.push((bind.name.clone(), vec![value]));
                    next.push(bound);
                }
            }
            rows = next;
        }
        let mut out = Vec::new();
        for scope in rows {
            out.extend(self.eval(body, focus, &scope)?);
        }
        Ok(out)
    }

    fn quantified(
        &mut self,
        every: bool,
        binds: &[VarBind],
        body: &Expr,
        focus: &Focus,
        env: &Env,
    ) -> Result<Vec<Item>, Failure> {
        let mut rows: Vec<Env> = vec![env.clone()];
        for bind in binds {
            let mut next = Vec::new();
            for scope in &rows {
                for value in self.eval(&bind.expr, focus, scope)? {
                    let mut bound = scope.clone();
                    bound.push((bind.name.clone(), vec![value]));
                    next.push(bound);
                }
            }
            rows = next;
        }
        for scope in rows {
            let value = self.eval(body, focus, &scope)?;
            let truth = ebv(&value)?;
            if every && !truth {
                return Ok(vec![Item::Atom(Atomic::boolean(false))]);
            }
            if !every && truth {
                return Ok(vec![Item::Atom(Atomic::boolean(true))]);
            }
        }
        Ok(vec![Item::Atom(Atomic::boolean(every))])
    }

    fn binary(
        &mut self,
        op: BinOp,
        left: &Expr,
        right: &Expr,
        focus: &Focus,
        env: &Env,
    ) -> Result<Vec<Item>, Failure> {
        match op {
            BinOp::Or => {
                let value = self.eval(left, focus, env)?;
                if ebv(&value)? {
                    Ok(vec![Item::Atom(Atomic::boolean(true))])
                } else {
                    let value = self.eval(right, focus, env)?;
                    Ok(vec![Item::Atom(Atomic::boolean(ebv(&value)?))])
                }
            }
            BinOp::And => {
                let value = self.eval(left, focus, env)?;
                if !ebv(&value)? {
                    Ok(vec![Item::Atom(Atomic::boolean(false))])
                } else {
                    let value = self.eval(right, focus, env)?;
                    Ok(vec![Item::Atom(Atomic::boolean(ebv(&value)?))])
                }
            }
            BinOp::General(symbol) => {
                let a = self.eval(left, focus, env)?;
                let b = self.eval(right, focus, env)?;
                let a = atomize_all(&a, self.tree)?;
                let b = atomize_all(&b, self.tree)?;
                let name = general_name(symbol);
                for x in &a {
                    for y in &b {
                        let order =
                            compare_atoms(x, y).map_err(|failure| rename_op(failure, name))?;
                        let hit = match (order, symbol) {
                            (None, "!=") => true,
                            (None, _) => false,
                            (Some(order), "=") => order == Ordering::Equal,
                            (Some(order), "!=") => order != Ordering::Equal,
                            (Some(order), "<") => order == Ordering::Less,
                            (Some(order), "<=") => order != Ordering::Greater,
                            (Some(order), ">") => order == Ordering::Greater,
                            (Some(order), _) => order != Ordering::Less,
                        };
                        if hit {
                            return Ok(vec![Item::Atom(Atomic::boolean(true))]);
                        }
                    }
                }
                Ok(vec![Item::Atom(Atomic::boolean(false))])
            }
            BinOp::Value(symbol) => {
                let a = self.eval(left, focus, env)?;
                let b = self.eval(right, focus, env)?;
                if a.is_empty() || b.is_empty() {
                    return Ok(Vec::new());
                }
                if a.len() > 1 || b.len() > 1 {
                    return Err(Failure::Query(
                        "XPTY0004: Sequences to compare are not singleton.".to_owned(),
                    ));
                }
                let x = atomize(&a[0], self.tree)?;
                let y = atomize(&b[0], self.tree)?;
                let name = value_name(symbol);
                let order = compare_atoms(&x, &y).map_err(|failure| rename_op(failure, name))?;
                let hit = match (order, symbol) {
                    (Some(order), "eq") => order == Ordering::Equal,
                    (Some(order), "ne") => order != Ordering::Equal,
                    (Some(order), "lt") => order == Ordering::Less,
                    (Some(order), "le") => order != Ordering::Greater,
                    (Some(order), "gt") => order == Ordering::Greater,
                    (Some(order), "ge") => order != Ordering::Less,
                    _ => false,
                };
                Ok(vec![Item::Atom(Atomic::boolean(hit))])
            }
            BinOp::NodeCompare(symbol) => {
                let a = self.eval(left, focus, env)?;
                let b = self.eval(right, focus, env)?;
                if a.is_empty() || b.is_empty() {
                    return Ok(Vec::new());
                }
                if a.len() > 1 || b.len() > 1 {
                    return Err(Failure::Query(
                        "XPTY0004: Sequences to compare are not singleton".to_owned(),
                    ));
                }
                let (Item::Node(x), Item::Node(y)) = (&a[0], &b[0]) else {
                    return Err(Failure::Query(
                        "XPTY0004: Sequences to compare are not nodes".to_owned(),
                    ));
                };
                if symbol != "is" {
                    // fontoxpath's `<</>>` answers an empty sequence for distinct nodes and
                    // false for the same node.
                    return Ok(if x == y {
                        vec![Item::Atom(Atomic::boolean(false))]
                    } else {
                        Vec::new()
                    });
                }
                Ok(vec![Item::Atom(Atomic::boolean(x == y))])
            }
            BinOp::Arith(op) => {
                let a = self.eval(left, focus, env)?;
                let b = self.eval(right, focus, env)?;
                self.arithmetic(op, &a, &b)
            }
            BinOp::Union | BinOp::Intersect | BinOp::Except => {
                let a = self.eval(left, focus, env)?;
                let b = self.eval(right, focus, env)?;
                let mut left_nodes = nodes_only(a)?;
                let right_nodes = nodes_only(b)?;
                let result = match op {
                    BinOp::Union => {
                        left_nodes.extend(right_nodes);
                        left_nodes
                    }
                    BinOp::Intersect => left_nodes
                        .into_iter()
                        .filter(|n| right_nodes.contains(n))
                        .collect(),
                    _ => left_nodes
                        .into_iter()
                        .filter(|n| !right_nodes.contains(n))
                        .collect(),
                };
                Ok(self
                    .tree
                    .sort(result)?
                    .into_iter()
                    .map(Item::Node)
                    .collect())
            }
            BinOp::Range => {
                let a = self.eval(left, focus, env)?;
                let b = self.eval(right, focus, env)?;
                let start = integer_arg(&a, "to")?;
                let end = integer_arg(&b, "to")?;
                let mut out = Vec::new();
                let mut value = start;
                while value <= end {
                    out.push(Item::Atom(Atomic::number(AKind::Integer, value)));
                    value += 1.0;
                }
                Ok(out)
            }
            BinOp::Concat => {
                let a = self.eval(left, focus, env)?;
                let b = self.eval(right, focus, env)?;
                let mut text = self.string_of_sequence(&a)?;
                text.push_str(&self.string_of_sequence(&b)?);
                Ok(vec![Item::Atom(Atomic::string(AKind::String, text))])
            }
            BinOp::SimpleMap => {
                let values = self.eval(left, focus, env)?;
                let mut out = Vec::new();
                for value in values {
                    let inner = Focus::new(Some(value), 1, 1);
                    out.extend(self.eval(right, &inner, env)?);
                }
                Ok(out)
            }
        }
    }

    pub fn string_of_sequence(&self, items: &[Item]) -> Result<String, Failure> {
        match items {
            [] => Ok(String::new()),
            [item] => item.string_value(self.tree),
            _ => Err(Failure::Query(
                "XPTY0004: The string value of a sequence longer than one item is not defined."
                    .to_owned(),
            )),
        }
    }

    fn arithmetic(
        &mut self,
        op: &str,
        left: &[Item],
        right: &[Item],
    ) -> Result<Vec<Item>, Failure> {
        if left.is_empty() || right.is_empty() {
            return Ok(Vec::new());
        }
        let op_label = format!("{op}Op");
        if left.len() > 1 || right.len() > 1 {
            return Err(Failure::Query(format!(
                "XPTY0004: the operands of the \"{op_label}\" operator should be empty or singleton."
            )));
        }
        let a = atomize(&left[0], self.tree)?;
        let b = atomize(&right[0], self.tree)?;
        let type_error = || {
            Failure::Query(format!(
                "XPTY0004: {op_label} not available for types {} and {}",
                a.kind_name(),
                b.kind_name()
            ))
        };
        // Date/time and duration arithmetic.
        if a.kind.is_date_like()
            || b.kind.is_date_like()
            || a.kind.is_duration_like()
            || b.kind.is_duration_like()
        {
            if let Some(result) = temporal_arithmetic(op, &a, &b) {
                return result.map(|atom| vec![Item::Atom(atom)]);
            }
            return Err(type_error());
        }
        if a.kind == AKind::Boolean || b.kind == AKind::Boolean {
            return Err(type_error());
        }
        let x = match numeric_of(&a) {
            Ok(value) => value,
            Err(_) if a.kind.is_string_like() && a.kind != AKind::Untyped => {
                return Err(type_error());
            }
            Err(failure) => return Err(failure),
        };
        let y = match numeric_of(&b) {
            Ok(value) => value,
            Err(_) if b.kind.is_string_like() && b.kind != AKind::Untyped => {
                return Err(type_error());
            }
            Err(failure) => return Err(failure),
        };
        let kind = numeric_kind(a.kind, b.kind);
        let value = match op {
            "add" => x + y,
            "subtract" => x - y,
            "multiply" => x * y,
            "div" => {
                if y == 0.0 {
                    if x == 0.0 || x.is_nan() {
                        f64::NAN
                    } else if x > 0.0 {
                        f64::INFINITY
                    } else {
                        f64::NEG_INFINITY
                    }
                } else {
                    x / y
                }
            }
            "idiv" => {
                if y == 0.0 {
                    return Err(Failure::Query(
                        "FOAR0001: Divisor of idiv operator cannot be (-)0".to_owned(),
                    ));
                }
                let quotient = (x / y).trunc();
                return Ok(vec![Item::Atom(Atomic::number(AKind::Integer, quotient))]);
            }
            _ => {
                if y == 0.0 {
                    f64::NAN
                } else {
                    x % y
                }
            }
        };
        Ok(vec![Item::Atom(Atomic::number(kind, value))])
    }

    fn cast_expr(
        &mut self,
        expr: &Expr,
        ty: &SingleType,
        focus: &Focus,
        env: &Env,
    ) -> Result<Vec<Item>, Failure> {
        let value = self.eval(expr, focus, env)?;
        self.try_cast_value(&value, ty)
    }

    fn try_cast_value(&mut self, value: &[Item], ty: &SingleType) -> Result<Vec<Item>, Failure> {
        if value.is_empty() {
            if ty.optional {
                return Ok(Vec::new());
            }
            return Err(Failure::Query(
                "XPTY0004: Sequence to cast is empty while target type is singleton.".to_owned(),
            ));
        }
        if value.len() > 1 {
            return Err(Failure::Query(
                "XPTY0004: Sequence to cast is not singleton or empty.".to_owned(),
            ));
        }
        let atom = atomize(&value[0], self.tree)?;
        Ok(vec![Item::Atom(casts::cast(&atom, &ty.local)?)])
    }

    fn lookup(
        &mut self,
        items: Vec<Item>,
        key: &LookupKey,
        focus: &Focus,
        env: &Env,
    ) -> Result<Vec<Item>, Failure> {
        let mut out = Vec::new();
        for item in items {
            match key {
                LookupKey::Wildcard => match &item {
                    Item::Map(map) => {
                        for (_, value) in &map.entries {
                            out.extend(value.clone());
                        }
                    }
                    Item::Array(array) => {
                        for member in &array.members {
                            out.extend(member.clone());
                        }
                    }
                    _ => {
                        return Err(Failure::Query(
                            "XPTY0004: The lookup operator is only supported for maps and arrays."
                                .to_owned(),
                        ));
                    }
                },
                LookupKey::Name(name) => {
                    if matches!(item, Item::Array(_)) {
                        return Err(Failure::Query(
                            "XPTY0004: The key specifier is not an integer.".to_owned(),
                        ));
                    }
                    let Item::Map(map) = &item else {
                        return Err(Failure::Query(
                            "XPTY0004: The lookup operator is only supported for maps and arrays."
                                .to_owned(),
                        ));
                    };
                    let atomic = Atomic::string(AKind::String, name.clone());
                    if let Some((_, value)) = map
                        .entries
                        .iter()
                        .find(|(existing, _)| super::value::same_key(existing, &atomic))
                    {
                        out.extend(value.clone());
                    }
                }
                LookupKey::Number(number) => {
                    let index = *number;
                    match &item {
                        Item::Array(array) => {
                            if index.fract() == 0.0
                                && index >= 1.0
                                && (index as usize) <= array.members.len()
                            {
                                out.extend(array.members[index as usize - 1].clone());
                            }
                        }
                        Item::Map(map) => {
                            let atomic = Atomic::number(AKind::Integer, index);
                            if let Some((_, value)) = map
                                .entries
                                .iter()
                                .find(|(existing, _)| super::value::same_key(existing, &atomic))
                            {
                                out.extend(value.clone());
                            }
                        }
                        _ => {
                            return Err(Failure::Query(
                                "XPTY0004: The lookup operator is only supported for maps and arrays."
                                    .to_owned(),
                            ));
                        }
                    }
                }
                LookupKey::Expr(expr) => {
                    let keys = self.eval(expr, focus, env)?;
                    for key in keys {
                        let atom = atomize(&key, self.tree)?;
                        match &item {
                            Item::Array(array) => {
                                let Some(number) = atom.as_number() else {
                                    return Err(Failure::Query(
                                        "XPTY0004: The key specifier is not an integer.".to_owned(),
                                    ));
                                };
                                if number.fract() == 0.0
                                    && number >= 1.0
                                    && (number as usize) <= array.members.len()
                                {
                                    out.extend(array.members[number as usize - 1].clone());
                                }
                            }
                            Item::Map(map) => {
                                if let Some((_, value)) = map
                                    .entries
                                    .iter()
                                    .find(|(existing, _)| super::value::same_key(existing, &atom))
                                {
                                    out.extend(value.clone());
                                }
                            }
                            _ => {
                                return Err(Failure::Query(
                                    "XPTY0004: The lookup operator is only supported for maps and arrays."
                                        .to_owned(),
                                ));
                            }
                        }
                    }
                }
            }
        }
        Ok(out)
    }

    fn filter(
        &mut self,
        items: Vec<Item>,
        predicates: &[Expr],
        env: &Env,
    ) -> Result<Vec<Item>, Failure> {
        let mut items = items;
        for predicate in predicates {
            let size = items.len();
            let mut kept = Vec::with_capacity(size);
            for (index, item) in items.iter().enumerate() {
                let focus = Focus::new(Some(item.clone()), index + 1, size);
                let value = self.eval(predicate, &focus, env)?;
                if predicate_keeps(&value, index + 1)? {
                    kept.push(item.clone());
                }
            }
            items = kept;
        }
        Ok(items)
    }

    fn apply_step(
        &mut self,
        step: &Step,
        input: Vec<Item>,
        env: &Env,
    ) -> Result<Vec<Item>, Failure> {
        let mut out = Vec::new();
        for item in &input {
            match &step.kind {
                StepKind::Axis(axis, test) => {
                    let Item::Node(from) = item else {
                        return Err(Failure::Query(
                            "XPTY0019: The / operator is not allowed on atomic values.".to_owned(),
                        ));
                    };
                    let mut nodes: Vec<Item> = Vec::new();
                    for node in self.tree.axis(*axis, from) {
                        if self.node_test_matches(&node, *axis, test)? {
                            nodes.push(Item::Node(node));
                        }
                    }
                    let filtered = self.filter(nodes, &step.predicates, env)?;
                    out.extend(filtered);
                }
                StepKind::Expr(expr) => {
                    let focus = Focus::new(Some(item.clone()), 1, 1);
                    let value = self.eval(expr, &focus, env)?;
                    out.extend(self.filter(value, &step.predicates, env)?);
                }
            }
        }
        if !out.is_empty() && out.iter().all(|item| matches!(item, Item::Node(_))) {
            let nodes: Vec<Node> = out
                .into_iter()
                .filter_map(|item| match item {
                    Item::Node(node) => Some(node),
                    _ => None,
                })
                .collect();
            return Ok(self.tree.sort(nodes)?.into_iter().map(Item::Node).collect());
        }
        Ok(out)
    }

    fn node_test_matches(&self, node: &Node, axis: Axis, test: &NodeTest) -> Result<bool, Failure> {
        let principal_attribute = axis.principal_attribute();
        Ok(match test {
            NodeTest::AnyKind => true,
            NodeTest::AnyName => {
                if principal_attribute {
                    matches!(node, Node::Attribute(..))
                } else {
                    matches!(node, Node::Element(_))
                }
            }
            NodeTest::Name(name) => match node {
                Node::Element(id) => {
                    if principal_attribute {
                        false
                    } else {
                        let local = self.tree.kind(id);
                        name.local.as_deref().is_none_or(|wanted| wanted == local)
                    }
                }
                Node::Attribute(id, index) => {
                    if !principal_attribute {
                        false
                    } else {
                        let attrs = self.tree.attributes(id);
                        attrs.get(*index).is_some_and(|(found, _)| {
                            name.local.as_deref().is_none_or(|wanted| wanted == *found)
                        })
                    }
                }
                Node::Doc => false,
            },
            NodeTest::Document => matches!(node, Node::Doc),
            NodeTest::Element(inner) => match node {
                Node::Element(id) => {
                    if principal_attribute {
                        false
                    } else {
                        match inner {
                            None => true,
                            Some(name) => {
                                let local = self.tree.kind(id);
                                name.local.as_deref().is_none_or(|wanted| wanted == local)
                            }
                        }
                    }
                }
                _ => false,
            },
            NodeTest::Attribute(inner) => match node {
                Node::Attribute(id, index) => match inner {
                    None => true,
                    Some(name) => self
                        .tree
                        .attributes(id)
                        .get(*index)
                        .is_some_and(|(found, _)| {
                            name.local.as_deref().is_none_or(|wanted| wanted == *found)
                        }),
                },
                _ => false,
            },
            NodeTest::Text | NodeTest::Comment | NodeTest::ProcessingInstruction => false,
            NodeTest::SchemaElement | NodeTest::SchemaAttribute => false,
        })
    }

    // ------------------------------------------------------------ calls

    pub fn named_function(&self, name: &QName, arity: usize) -> Result<FnValue, Failure> {
        if let Some(ns) = &name.ns
            && ns == XS_NS
            && casts::known_type(&name.local)
            && arity == 1
        {
            return Ok(FnValue::Named {
                name: name.clone(),
                arity,
            });
        }
        if functions::registered(name, arity) {
            return Ok(FnValue::Named {
                name: name.clone(),
                arity,
            });
        }
        Err(functions::unknown_function(name, arity))
    }

    pub fn call(
        &mut self,
        name: &QName,
        args: &[Vec<Item>],
        focus: &Focus,
        env: &Env,
    ) -> Result<Vec<Item>, Failure> {
        let _ = (focus, env);
        let Some(ns) = &name.ns else {
            return Err(functions::unknown_function(name, args.len()));
        };
        if ns == XS_NS {
            if args.len() != 1 || !casts::known_type(&name.local) {
                return Err(functions::unknown_function(name, args.len()));
            }
            if args[0].is_empty() {
                return Ok(Vec::new());
            }
            if args[0].len() > 1 {
                return Err(Failure::Query(
                    "XPTY0004: Sequence to cast is not singleton or empty.".to_owned(),
                ));
            }
            if matches!(name.local.as_str(), "NMTOKENS" | "IDREFS" | "ENTITIES") {
                let atom = atomize(&args[0][0], self.tree)?;
                let kind = match name.local.as_str() {
                    "NMTOKENS" => AKind::NmToken,
                    "IDREFS" => AKind::Idref,
                    _ => AKind::Entity,
                };
                let text = atom.string_value();
                for token in text.split_whitespace() {
                    if !token
                        .chars()
                        .all(|c| c.is_alphanumeric() || matches!(c, '.' | '-' | '_' | ':'))
                    {
                        return Err(super::value::cast_failure(
                            token,
                            &format!("xs:{}", name.local),
                        ));
                    }
                }
                // fontoxpath keeps a list type as one atomic value, not one item per token.
                return Ok(vec![Item::Atom(Atomic::string(kind, text))]);
            }
            let atom = atomize(&args[0][0], self.tree)?;
            return Ok(vec![Item::Atom(casts::cast(&atom, &name.local)?)]);
        }
        functions::call(self, name, args, focus)
    }

    pub fn dynamic_call(
        &mut self,
        callee: Vec<Item>,
        args: &[Vec<Item>],
        env: &Env,
    ) -> Result<Vec<Item>, Failure> {
        let func = match callee.as_slice() {
            [Item::Func(func)] => func.clone(),
            _ => {
                return Err(Failure::Query(
                    "XPTY0004: The provided value is not a function item.".to_owned(),
                ));
            }
        };
        if func.arity() != args.len() {
            return Err(Failure::Query(format!(
                "XPTY0004: The function item has an arity of {} while {} arguments were provided.",
                func.arity(),
                args.len()
            )));
        }
        self.invoke(&func, args, env)
    }

    pub fn invoke(
        &mut self,
        func: &FnValue,
        args: &[Vec<Item>],
        env: &Env,
    ) -> Result<Vec<Item>, Failure> {
        match func {
            FnValue::Named { name, arity } => {
                let _ = arity;
                let dummy = Focus::new(None, 1, 1);
                self.call(name, args, &dummy, env)
            }
            FnValue::Native { function, .. } => (function.0)(self, args),
            FnValue::Inline {
                params,
                body,
                env: captured,
                ..
            } => {
                let mut scope = captured.clone();
                for (param, value) in params.iter().zip(args) {
                    let value = match &param.ty {
                        Some(ty) => self.convert_argument(value, ty, "anonymous function")?,
                        None => value.clone(),
                    };
                    scope.push((param.name.clone(), value));
                }
                let focus = Focus::new(None, 1, 1);
                self.eval(body, &focus, &scope)
            }
        }
    }

    /// fontoxpath's function conversion rules for one argument.
    pub fn convert_argument(
        &mut self,
        value: &[Item],
        ty: &SeqType,
        function: &str,
    ) -> Result<Vec<Item>, Failure> {
        let wanted = match &ty.item {
            ItemType::Atomic(name) => Some(name.as_str()),
            _ => None,
        };
        let Some(wanted) = wanted else {
            if sequence_instance(value, ty, self.tree) {
                return Ok(value.to_vec());
            }
            return Err(Failure::Query(format!(
                "XPTY0004 Unable to cast argument to type {} while calling {function}",
                type_label(ty)
            )));
        };
        let mut out = Vec::with_capacity(value.len());
        for item in value {
            let atom = atomize(item, self.tree)?;
            let converted = if super::value::atomic_instance(&atom, wanted)
                && !(wanted != "untypedAtomic" && atom.kind == AKind::Untyped)
            {
                atom
            } else if atom.kind == AKind::Untyped || argued_string_to_atomic(&atom, wanted) {
                casts::cast(&atom, wanted).map_err(|failure| {
                    conversion_failure(&atom, type_label(ty), function, failure)
                })?
            } else if atom.kind.is_numeric() && numeric_target(wanted) {
                casts::cast(&atom, wanted).map_err(|failure| {
                    conversion_failure(&atom, type_label(ty), function, failure)
                })?
            } else {
                return Err(Failure::Query(format!(
                    "XPTY0004 Unable to cast argument of type {} to type {} while calling {function}",
                    atom.kind_name(),
                    type_label(ty)
                )));
            };
            out.push(Item::Atom(converted));
        }
        Ok(out)
    }

    // ------------------------------------------------------------ helpers for functions

    pub fn generate_id(&mut self, node: &Node) -> String {
        let next = self.generated.len() + 1;
        let id = *self.generated.entry(node.clone()).or_insert(next);
        format!("id{id}")
    }
}

fn argued_string_to_atomic(atom: &Atomic, wanted: &str) -> bool {
    atom.kind.is_string_like()
        && !atom.kind.is_numeric()
        && matches!(wanted, "anyURI" | "string" | "untypedAtomic" | "QName")
}

fn numeric_target(wanted: &str) -> bool {
    matches!(wanted, "double" | "float" | "decimal" | "integer")
}

fn type_label(ty: &SeqType) -> String {
    let base = match &ty.item {
        ItemType::AnyItem => "item()".to_owned(),
        ItemType::Atomic(name) => format!("xs:{name}"),
        ItemType::Node(test) => format_node_test(test),
        ItemType::Map => "map(*)".to_owned(),
        ItemType::Array => "array(*)".to_owned(),
        ItemType::Function(_) => "function(*)".to_owned(),
    };
    format!(
        "{base}{}",
        match ty.occurs {
            Occur::One => "",
            Occur::Optional => "?",
            Occur::ZeroOrMore => "*",
            Occur::OneOrMore => "+",
        }
    )
}

fn format_node_test(test: &NodeTest) -> String {
    match test {
        NodeTest::AnyKind => "node()".to_owned(),
        NodeTest::AnyName => "*".to_owned(),
        NodeTest::Name(name) => name.local.clone().unwrap_or_else(|| "*".to_owned()),
        NodeTest::Document => "document-node()".to_owned(),
        NodeTest::Element(_) => "element()".to_owned(),
        NodeTest::Attribute(_) => "attribute()".to_owned(),
        NodeTest::Text => "text()".to_owned(),
        NodeTest::Comment => "comment()".to_owned(),
        NodeTest::ProcessingInstruction => "processing-instruction()".to_owned(),
        NodeTest::SchemaElement | NodeTest::SchemaAttribute => "node()".to_owned(),
    }
}

fn conversion_failure(atom: &Atomic, target: String, function: &str, failure: Failure) -> Failure {
    match failure {
        Failure::Query(text) if text.starts_with("XPTY0004") => Failure::Query(format!(
            "XPTY0004 Unable to cast argument of type {} to type {target} while calling {function}",
            atom.kind_name()
        )),
        other => other,
    }
}

fn rename_op(failure: Failure, op: &str) -> Failure {
    match failure {
        Failure::Query(text) if text.contains("eqOp not available") => {
            Failure::Query(text.replace("eqOp", op))
        }
        other => other,
    }
}

fn general_name(symbol: &str) -> &'static str {
    match symbol {
        "=" | "!=" => "eqOp",
        "<" => "ltOp",
        "<=" => "leOp",
        ">" => "gtOp",
        _ => "geOp",
    }
}

fn value_name(symbol: &str) -> &'static str {
    match symbol {
        "eq" => "eqOp",
        "ne" => "neOp",
        "lt" => "ltOp",
        "le" => "leOp",
        "gt" => "gtOp",
        _ => "geOp",
    }
}

fn numeric_kind(a: AKind, b: AKind) -> AKind {
    if a == AKind::Double || b == AKind::Double {
        AKind::Double
    } else if a == AKind::Float || b == AKind::Float {
        AKind::Float
    } else if a == AKind::Decimal || b == AKind::Decimal {
        AKind::Decimal
    } else if a == AKind::Untyped || b == AKind::Untyped {
        AKind::Double
    } else {
        AKind::Integer
    }
}

fn temporal_arithmetic(op: &str, a: &Atomic, b: &Atomic) -> Option<Result<Atomic, Failure>> {
    let date_like = |kind: AKind| kind.is_date_like();
    let duration_like = |kind: AKind| kind.is_duration_like();
    let time_of = |atom: &Atomic| match &atom.value {
        AValue::Time(value) => Some(value.clone()),
        _ => None,
    };
    let duration_of = |atom: &Atomic| match &atom.value {
        AValue::Duration(value) => Some(value.clone()),
        _ => None,
    };
    Some(match (op, a.kind, b.kind) {
        ("add", k, d) | ("add", d, k) if date_like(k) && duration_like(d) => {
            let value = time_of(if date_like(a.kind) { a } else { b })?;
            let duration = duration_of(if duration_like(a.kind) { a } else { b })?;
            let moved = value
                .add_months(duration.months)
                .add_seconds(duration.seconds);
            Ok(Atomic::datetime(k, moved))
        }
        ("subtract", k, d) if date_like(k) && duration_like(d) => {
            let value = time_of(a)?;
            let duration = duration_of(b)?;
            let moved = value
                .add_months(-duration.months)
                .add_seconds(-duration.seconds);
            Ok(Atomic::datetime(k, moved))
        }
        ("subtract", k, other)
            if date_like(k)
                && date_like(other)
                && matches!(k, AKind::Date | AKind::DateTime | AKind::DateTimeStamp) =>
        {
            let start = time_of(b)?;
            let end = time_of(a)?;
            let seconds = if end.compare(&start) == Some(Ordering::Equal) {
                0.0
            } else {
                end.instant_public() - start.instant_public()
            };
            Ok(Atomic::duration(
                AKind::DayTimeDuration,
                Duration { months: 0, seconds },
            ))
        }
        ("multiply", d, n) if duration_like(d) && n.is_numeric() => {
            let duration = duration_of(a)?;
            let factor = numeric_of(b).ok()?;
            Ok(Atomic::duration(d, duration.multiply(factor)))
        }
        ("multiply", n, d) if duration_like(d) && n.is_numeric() => {
            let duration = duration_of(b)?;
            let factor = numeric_of(a).ok()?;
            Ok(Atomic::duration(d, duration.multiply(factor)))
        }
        ("div", d, n) if duration_like(d) && n.is_numeric() => {
            let duration = duration_of(a)?;
            let factor = numeric_of(b).ok()?;
            Some(Ok(Atomic::duration(d, duration.multiply(1.0 / factor))))?
        }
        ("add", d, e) | ("add", e, d) if duration_like(d) && duration_like(e) && d == e => {
            let left = duration_of(a)?;
            let right = duration_of(b)?;
            Ok(Atomic::duration(d, left.add(&right)))
        }
        ("subtract", d, e) if duration_like(d) && duration_like(e) && d == e => {
            let left = duration_of(a)?;
            let right = duration_of(b)?;
            Ok(Atomic::duration(
                d,
                Duration {
                    months: left.months - right.months,
                    seconds: left.seconds - right.seconds,
                },
            ))
        }
        _ => return None,
    })
}

fn predicate_keeps(value: &[Item], position: usize) -> Result<bool, Failure> {
    match value.first() {
        Some(Item::Atom(atom)) if atom.kind.is_numeric() => Ok(atom
            .as_number()
            .is_some_and(|number| number == position as f64)),
        _ => ebv(value),
    }
}

fn nodes_only(items: Vec<Item>) -> Result<Vec<Node>, Failure> {
    let mut nodes = Vec::new();
    for item in items {
        match item {
            Item::Node(node) => nodes.push(node),
            _ => {
                // fontoxpath fails inside its own node-set helper for a non-node operand.
                return Err(Failure::Query(
                    "Cannot read properties of undefined (reading 'Ta')".to_owned(),
                ));
            }
        }
    }
    Ok(nodes)
}

fn integer_arg(items: &[Item], op: &str) -> Result<f64, Failure> {
    match items {
        [] => Err(Failure::Query(format!(
            "XPTY0004: the operands of the \"{op}\" operator should be empty or singleton."
        ))),
        [Item::Atom(atom)] => match atom.as_number() {
            Some(number) if atom.kind == AKind::Integer => Ok(number),
            _ => Err(Failure::Query(
                "XPTY0004: The arguments of the range operator must be integers.".to_owned(),
            )),
        },
        [_] => Err(Failure::Query(
            "XPTY0004: The arguments of the range operator must be integers.".to_owned(),
        )),
        _ => Err(Failure::Query(
            "XPTY0004: The arguments of the range operator must be integers.".to_owned(),
        )),
    }
}

fn now() -> DateTime {
    // `new Date()`: the driver's fixed instant, else the pinned or wall clock.
    let millis = super::pinned_now()
        .or_else(|| {
            std::env::var("RUST_ANYTHING_NOW_MS")
                .ok()
                .and_then(|value| value.parse::<i64>().ok())
        })
        .unwrap_or_else(|| {
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |duration| duration.as_millis() as i64)
        });
    let seconds = millis as f64 / 1000.0;
    let days = (seconds / 86_400.0).floor() as i64;
    let rest = seconds - days as f64 * 86_400.0;
    let (year, month, day) = super::datetime::civil_from_days(days);
    DateTime {
        year,
        month,
        day,
        hour: (rest / 3600.0).floor() as u32,
        minute: ((rest % 3600.0) / 60.0).floor() as u32,
        second: rest % 60.0,
        offset: Some(0),
    }
}

impl DateTime {
    pub fn instant_public(&self) -> f64 {
        let days = super::datetime::days_from_civil(self.year, self.month, self.day);
        days as f64 * 86_400.0 + self.hour as f64 * 3600.0 + self.minute as f64 * 60.0 + self.second
            - self.offset.unwrap_or(0) as f64 * 60.0
    }
}
