//! The variable tables' values (`types.ts:1366-1560`): variables, collections and their modes,
//! read from marker JSON with the S3 driver's checker errors and written as canonical text.
//!
//! A value is a literal (`Color | number | string | boolean`), an alias, or one of the expression
//! forms (`COMPOSE_COLOR`, `FORMULA`, `UNSUPPORTED`). Optional members the graph never reads
//! (`scopes`, `codeSyntax`, ...) are kept as `unknown` payloads in their own order.

use js_json::{array_index, quote};
use js_value::JsValue;

use super::formula::signatures::Operator;
use super::formula::tree::{FormulaNode, Literal as FormulaLiteral, MAX_FORMULA_DEPTH};
use crate::types::value::{Unknown, Val, dec_unknown, enc_num, enc_units, enc_unknown};
use crate::types::{Color, Field, JsString, Record};

/// `VariableType`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VarType {
    Color,
    Float,
    String,
    Boolean,
}

impl VarType {
    pub fn as_str(self) -> &'static str {
        match self {
            VarType::Color => "COLOR",
            VarType::Float => "FLOAT",
            VarType::String => "STRING",
            VarType::Boolean => "BOOLEAN",
        }
    }

    pub fn parse(text: &[u16]) -> Option<Self> {
        match String::from_utf16_lossy(text).as_str() {
            "COLOR" => Some(VarType::Color),
            "FLOAT" => Some(VarType::Float),
            "STRING" => Some(VarType::String),
            "BOOLEAN" => Some(VarType::Boolean),
            _ => None,
        }
    }
}

/// A stored `VariableValue`; `Undefined` is what `addMode` copies from a variable with no values.
#[derive(Clone, Debug, PartialEq)]
pub enum VarValue {
    Undefined,
    Num(f64),
    Str(JsString),
    Bool(bool),
    Color(Color),
    Alias(JsString),
    /// `VariableFormula`.
    Formula {
        type_: VarType,
        node: FormulaNode,
    },
    /// `VariableColorExpression`.
    Compose {
        color: Operand<Color>,
        opacity: Operand<f64>,
    },
    /// `VariableUnsupportedExpression`.
    Unsupported {
        function: JsString,
        value: Unknown,
        references: Vec<Option<JsString>>,
        modes: Vec<JsString>,
    },
}

/// A `COMPOSE_COLOR` operand: a value or an alias.
#[derive(Clone, Debug, PartialEq)]
pub enum Operand<T> {
    Value(T),
    Alias(JsString),
}

impl VarValue {
    /// A resolved formula value as a stored literal.
    pub fn from_literal(value: FormulaLiteral) -> VarValue {
        match value {
            FormulaLiteral::Num(n) => VarValue::Num(n),
            FormulaLiteral::Str(s) => VarValue::Str(s),
            FormulaLiteral::Bool(b) => VarValue::Bool(b),
            FormulaLiteral::Color(c) => VarValue::Color(c),
        }
    }

    /// The literal a formula reads, for the literal kinds.
    pub fn as_literal(&self) -> Option<FormulaLiteral> {
        Some(match self {
            VarValue::Num(n) => FormulaLiteral::Num(*n),
            VarValue::Str(s) => FormulaLiteral::Str(s.clone()),
            VarValue::Bool(b) => FormulaLiteral::Bool(*b),
            VarValue::Color(c) => FormulaLiteral::Color(c.clone()),
            _ => return None,
        })
    }

    /// `variableValueReferences(value)`. The checker refuses formulas deeper than the fold walks,
    /// so the fold cannot fail here.
    pub fn references(&self) -> Vec<JsString> {
        match self {
            VarValue::Alias(id) => vec![id.clone()],
            VarValue::Formula { node, .. } => {
                super::formula::tree::formula_references(node).unwrap_or_default()
            }
            VarValue::Compose { color, opacity } => {
                let mut refs = Vec::new();
                if let Operand::Alias(id) = color {
                    refs.push(id.clone());
                }
                if let Operand::Alias(id) = opacity {
                    refs.push(id.clone());
                }
                refs
            }
            VarValue::Unsupported { references, .. } => {
                references.iter().flatten().cloned().collect()
            }
            _ => Vec::new(),
        }
    }
}

/// A resolved `VariableLiteral`.
pub type Literal = VarValue;

/// `Variable`.
#[derive(Clone, Debug, PartialEq)]
pub struct Variable {
    pub id: JsString,
    pub name: JsString,
    pub type_: VarType,
    pub collection_id: JsString,
    pub values_by_mode: Record<VarValue>,
    pub description: JsString,
    pub hidden_from_publishing: bool,
    /// `deleted?: true`.
    pub deleted: Field<bool>,
    /// The optional members the graph never reads, in their own order.
    pub rest: Vec<(JsString, JsValue)>,
}

/// `VariableCollectionMode`.
#[derive(Clone, Debug, PartialEq)]
pub struct Mode {
    pub mode_id: JsString,
    pub name: JsString,
    pub condition: Field<JsString>,
    pub sort_position: Field<JsString>,
}

/// `VariableCollection`.
#[derive(Clone, Debug, PartialEq)]
pub struct Collection {
    pub id: JsString,
    pub name: JsString,
    pub modes: Vec<Mode>,
    pub default_mode_id: JsString,
    pub variable_ids: Vec<JsString>,
    pub deleted: Field<bool>,
    pub rest: Vec<(JsString, JsValue)>,
}

impl Variable {
    pub fn is_deleted(&self) -> bool {
        matches!(self.deleted, Field::Value(true))
    }
}

impl Collection {
    pub fn is_deleted(&self) -> bool {
        matches!(self.deleted, Field::Value(true))
    }
}

// --- Checking and reading ----------------------------------------------------------------------

const VARIABLE_REST: [&str; 7] = [
    "scopes",
    "codeSyntax",
    "unit",
    "expressions",
    "pluginData",
    "key",
    "version",
];
const COLLECTION_REST: [&str; 4] = ["modeAttribute", "pluginData", "key", "version"];

fn text(units: &[u16]) -> String {
    String::from_utf16_lossy(units)
}

/// `JSON.stringify(key)`.
fn quoted(key: &[u16]) -> String {
    let mut out = Vec::new();
    quote(key, &mut out);
    String::from_utf16_lossy(&out)
}

fn member(path: &str, name: &str) -> String {
    format!("{path}.{name}")
}

fn entry(path: &str, key: &[u16]) -> String {
    format!("{path}[{}]", quoted(key))
}

fn expected(path: &str, desc: &str) -> String {
    format!("InvalidVariable: {path}: expected {desc}")
}

fn unknown(path: &str) -> String {
    format!("InvalidVariable: {path}: unknown field")
}

fn missing(path: &str) -> String {
    format!("InvalidVariable: {path}: missing")
}

/// An object's own keys in JavaScript order: array-index keys first, ascending.
fn js_order(entries: Vec<(Vec<u16>, Val)>) -> Vec<(Vec<u16>, Val)> {
    let (mut index, named): (Vec<_>, Vec<_>) = entries
        .into_iter()
        .partition(|(k, _)| array_index(k).is_some());
    index.sort_by_key(|(k, _)| array_index(k));
    index.extend(named);
    index
}

fn string(v: Val, path: &str) -> Result<JsString, String> {
    match v {
        Val::Str(s) => Ok(JsString(s)),
        _ => Err(expected(path, "string")),
    }
}

fn optional_string(v: Val, path: &str) -> Result<Field<JsString>, String> {
    match v {
        Val::Undefined => Ok(Field::Undefined),
        v => string(v, path).map(Field::Value),
    }
}

fn deleted(v: Val, path: &str) -> Result<Field<bool>, String> {
    match v {
        Val::Undefined => Ok(Field::Undefined),
        Val::Bool(true) => Ok(Field::Value(true)),
        _ => Err(expected(path, "true")),
    }
}

fn number(v: &Val) -> Option<f64> {
    match v {
        Val::Num(n) => Some(*n),
        _ => None,
    }
}

/// The plain object's members by name, when its keys are exactly `names`.
fn exactly<'a>(entries: &'a [(Vec<u16>, Val)], names: &[&str]) -> Option<Vec<&'a Val>> {
    if entries.len() != names.len() {
        return None;
    }
    names
        .iter()
        .map(|name| {
            entries
                .iter()
                .find(|(k, _)| text(k) == *name)
                .map(|(_, v)| v)
        })
        .collect()
}

/// Operators the checker passes on to the evaluator: the table's, and any other ASCII word that
/// is not a member of `Object.prototype` (reading those from the table would find a function).
fn operator_name(name: &[u16]) -> bool {
    let text = text(name);
    !text.is_empty()
        && text.chars().all(|c| c.is_ascii_alphabetic())
        && ![
            "constructor",
            "hasOwnProperty",
            "isPrototypeOf",
            "propertyIsEnumerable",
            "toString",
            "valueOf",
            "toLocaleString",
        ]
        .contains(&text.as_str())
}

fn alias_of(v: &Val) -> Option<JsString> {
    let Val::Obj(entries) = v else {
        return None;
    };
    match exactly(entries, &["aliasId"])?.as_slice() {
        [Val::Str(id)] => Some(JsString(id.clone())),
        _ => None,
    }
}

fn color_of(v: &Val, finite: bool) -> Option<Color> {
    let Val::Obj(entries) = v else {
        return None;
    };
    let [r, g, b, a] = exactly(entries, &["r", "g", "b", "a"])?
        .into_iter()
        .map(number)
        .collect::<Option<Vec<f64>>>()?[..]
    else {
        return None;
    };
    if finite && ![r, g, b, a].iter().all(|x| x.is_finite()) {
        return None;
    }
    Some(Color { a, b, g, r })
}

/// A formula node: a literal, an alias, an operation, or a color with four number channels. A
/// tree deeper than `MAX_FORMULA_DEPTH` is refused, as the fold every reader runs would refuse it.
fn read_node(v: &Val, depth: usize) -> Option<FormulaNode> {
    if depth > MAX_FORMULA_DEPTH {
        return None;
    }
    match v {
        Val::Num(n) => Some(FormulaNode::Lit(FormulaLiteral::Num(*n))),
        Val::Str(s) => Some(FormulaNode::Lit(FormulaLiteral::Str(JsString(s.clone())))),
        Val::Bool(b) => Some(FormulaNode::Lit(FormulaLiteral::Bool(*b))),
        Val::Obj(entries) => {
            if let Some(id) = alias_of(v) {
                return Some(FormulaNode::Alias(id));
            }
            if let Some([Val::Str(operator), Val::Arr(items)]) =
                exactly(entries, &["operator", "operands"]).as_deref()
            {
                if !operator_name(operator) {
                    return None;
                }
                let name = JsString(operator.clone());
                if Operator::parse(&name).is_some_and(|o| o.arity() != items.len()) {
                    return None;
                }
                let operands = items
                    .iter()
                    .map(|item| read_node(item, depth + 1))
                    .collect::<Option<Vec<_>>>()?;
                return Some(FormulaNode::Op {
                    operator: name,
                    operands,
                });
            }
            color_of(v, false).map(|c| FormulaNode::Lit(FormulaLiteral::Color(c)))
        }
        _ => None,
    }
}

/// An expression value: `FORMULA`, `COMPOSE_COLOR` or `UNSUPPORTED`, each with exactly its keys.
fn read_expression(entries: &[(Vec<u16>, Val)]) -> Option<VarValue> {
    let kind = entries
        .iter()
        .find(|(k, _)| text(k) == "expression")
        .map(|(_, v)| v)?;
    let Val::Str(kind) = kind else {
        return None;
    };
    match text(kind).as_str() {
        "FORMULA" => match exactly(entries, &["expression", "type", "value"])?.as_slice() {
            [_, Val::Str(type_), value] => Some(VarValue::Formula {
                type_: VarType::parse(type_)?,
                node: read_node(value, 0)?,
            }),
            _ => None,
        },
        "COMPOSE_COLOR" => {
            let [_, color, opacity] = exactly(entries, &["expression", "color", "opacity"])?[..]
            else {
                return None;
            };
            let color = match alias_of(color) {
                Some(id) => Operand::Alias(id),
                None => Operand::Value(color_of(color, true)?),
            };
            let opacity = match (alias_of(opacity), opacity) {
                (Some(id), _) => Operand::Alias(id),
                (None, Val::Num(n)) if n.is_finite() => Operand::Value(*n),
                _ => return None,
            };
            Some(VarValue::Compose { color, opacity })
        }
        "UNSUPPORTED" => {
            let [
                _,
                Val::Str(function),
                value,
                Val::Arr(references),
                Val::Arr(modes),
            ] = exactly(
                entries,
                &["expression", "function", "value", "references", "modes"],
            )?[..]
            else {
                return None;
            };
            if !matches!(value, Val::Obj(_)) {
                return None;
            }
            let references = references
                .iter()
                .map(|r| match r {
                    Val::Str(s) => Some(Some(JsString(s.clone()))),
                    Val::Null => Some(None),
                    _ => None,
                })
                .collect::<Option<Vec<_>>>()?;
            let modes = modes
                .iter()
                .map(|m| match m {
                    Val::Str(s) => Some(JsString(s.clone())),
                    _ => None,
                })
                .collect::<Option<Vec<_>>>()?;
            Some(VarValue::Unsupported {
                function: JsString(function.clone()),
                value: dec_unknown(value.clone(), &crate::types::value::Path::Root, "").ok()?,
                references,
                modes,
            })
        }
        _ => None,
    }
}

/// A formula node a script gives (`checkNode`), as `read_value` reads one inside a `FORMULA`.
pub fn read_formula_node(v: Val, path: &str) -> Result<FormulaNode, String> {
    read_node(&v, 0).ok_or_else(|| expected(path, "VariableFormulaNode"))
}

/// A `VariableValue` a script gives: a literal, an alias, or an expression.
pub fn read_value(v: Val, path: &str) -> Result<VarValue, String> {
    match v {
        Val::Num(n) => Ok(VarValue::Num(n)),
        Val::Str(s) => Ok(VarValue::Str(JsString(s))),
        Val::Bool(b) => Ok(VarValue::Bool(b)),
        Val::Obj(ref entries) => {
            if let Some(id) = alias_of(&v) {
                return Ok(VarValue::Alias(id));
            }
            if let Some(color) = color_of(&v, false) {
                return Ok(VarValue::Color(color));
            }
            read_expression(entries).ok_or_else(|| expected(path, "VariableValue"))
        }
        _ => Err(expected(path, "VariableValue")),
    }
}

fn values_by_mode(v: Val, path: &str) -> Result<Record<VarValue>, String> {
    let Val::Obj(entries) = v else {
        return Err(expected(path, "Record<string, VariableValue>"));
    };
    let mut record = Record::default();
    for (key, value) in js_order(entries) {
        let at = entry(path, &key);
        record.insert(JsString(key), read_value(value, &at)?);
    }
    Ok(record)
}

fn strings(v: Val, path: &str) -> Result<Vec<JsString>, String> {
    let Val::Arr(items) = v else {
        return Err(expected(path, "string[]"));
    };
    items
        .into_iter()
        .enumerate()
        .map(|(i, item)| string(item, &format!("{path}[{i}]")))
        .collect()
}

fn need<T>(slot: Option<T>, path: &str, name: &str) -> Result<T, String> {
    slot.ok_or_else(|| missing(&member(path, name)))
}

/// A whole `Variable` a script gives (`addVariable`).
pub fn read_variable(v: Val) -> Result<Variable, String> {
    let path = "(variable)";
    let Val::Obj(entries) = v else {
        return Err(expected(path, "Variable"));
    };
    let (mut id, mut name, mut type_, mut collection, mut values) = (None, None, None, None, None);
    let (mut description, mut hidden) = (None, None);
    let mut del = Field::Absent;
    let mut rest = Vec::new();
    for (key, value) in js_order(entries) {
        let key_name = text(&key);
        let at = member(path, &key_name);
        match key_name.as_str() {
            "id" => id = Some(string(value, &at)?),
            "name" => name = Some(string(value, &at)?),
            "type" => match &value {
                Val::Str(s) => {
                    type_ = Some(VarType::parse(s).ok_or_else(|| expected(&at, "VariableType"))?)
                }
                _ => return Err(expected(&at, "VariableType")),
            },
            "collectionId" => collection = Some(string(value, &at)?),
            "valuesByMode" => values = Some(values_by_mode(value, &at)?),
            "description" => description = Some(string(value, &at)?),
            "hiddenFromPublishing" => match value {
                Val::Bool(b) => hidden = Some(b),
                _ => return Err(expected(&at, "boolean")),
            },
            "deleted" => del = deleted(value, &at)?,
            other if VARIABLE_REST.contains(&other) => rest.push((
                JsString(key.clone()),
                dec_unknown(value, &crate::types::value::Path::Root, "")?,
            )),
            _ => return Err(unknown(&entry(path, &key))),
        }
    }
    Ok(Variable {
        id: need(id, path, "id")?,
        name: need(name, path, "name")?,
        type_: need(type_, path, "type")?,
        collection_id: need(collection, path, "collectionId")?,
        values_by_mode: need(values, path, "valuesByMode")?,
        description: need(description, path, "description")?,
        hidden_from_publishing: need(hidden, path, "hiddenFromPublishing")?,
        deleted: del,
        rest,
    })
}

fn read_mode(v: Val, path: &str) -> Result<Mode, String> {
    let Val::Obj(entries) = v else {
        return Err(expected(path, "VariableCollectionMode"));
    };
    let (mut mode_id, mut name) = (None, None);
    let (mut condition, mut sort_position) = (Field::Absent, Field::Absent);
    for (key, value) in js_order(entries) {
        let key_name = text(&key);
        match key_name.as_str() {
            "modeId" => mode_id = Some(string(value, &member(path, "modeId"))?),
            "name" => name = Some(string(value, &member(path, "name"))?),
            "condition" => condition = optional_string(value, &member(path, "condition"))?,
            "sortPosition" => {
                sort_position = optional_string(value, &member(path, "sortPosition"))?;
            }
            _ => return Err(unknown(&entry(path, &key))),
        }
    }
    Ok(Mode {
        mode_id: need(mode_id, path, "modeId")?,
        name: need(name, path, "name")?,
        condition,
        sort_position,
    })
}

/// A whole `VariableCollection` a script gives (`addCollection`).
pub fn read_collection(v: Val) -> Result<Collection, String> {
    let path = "(collection)";
    let Val::Obj(entries) = v else {
        return Err(expected(path, "VariableCollection"));
    };
    let (mut id, mut name, mut modes, mut default_mode, mut ids) = (None, None, None, None, None);
    let mut del = Field::Absent;
    let mut rest = Vec::new();
    for (key, value) in js_order(entries) {
        let key_name = text(&key);
        let at = member(path, &key_name);
        match key_name.as_str() {
            "id" => id = Some(string(value, &at)?),
            "name" => name = Some(string(value, &at)?),
            "modes" => {
                let Val::Arr(items) = value else {
                    return Err(expected(&at, "VariableCollectionMode[]"));
                };
                let list: Result<Vec<Mode>, String> = items
                    .into_iter()
                    .enumerate()
                    .map(|(i, item)| read_mode(item, &format!("{at}[{i}]")))
                    .collect();
                modes = Some(list?);
            }
            "defaultModeId" => default_mode = Some(string(value, &at)?),
            "variableIds" => ids = Some(strings(value, &at)?),
            "deleted" => del = deleted(value, &at)?,
            other if COLLECTION_REST.contains(&other) => rest.push((
                JsString(key.clone()),
                dec_unknown(value, &crate::types::value::Path::Root, "")?,
            )),
            _ => return Err(unknown(&entry(path, &key))),
        }
    }
    Ok(Collection {
        id: need(id, path, "id")?,
        name: need(name, path, "name")?,
        modes: need(modes, path, "modes")?,
        default_mode_id: need(default_mode, path, "defaultModeId")?,
        variable_ids: need(ids, path, "variableIds")?,
        deleted: del,
        rest,
    })
}

// --- Canonical text ----------------------------------------------------------------------------

fn push(out: &mut Vec<u16>, text: &str) {
    out.extend(text.encode_utf16());
}

/// A color with its keys sorted, as the canonical text writes typed objects.
pub fn enc_color(c: &Color, out: &mut Vec<u16>) {
    for (i, (key, n)) in [("a", c.a), ("b", c.b), ("g", c.g), ("r", c.r)]
        .into_iter()
        .enumerate()
    {
        push(out, if i == 0 { "{\"" } else { ",\"" });
        push(out, key);
        push(out, "\":");
        enc_num(n, out);
    }
    push(out, "}");
}

/// `encodeVariableValue(value)` of the S3 driver: expression objects with sorted keys.
pub fn enc_value(value: &VarValue, out: &mut Vec<u16>) {
    match value {
        VarValue::Undefined => push(out, r#"{"$undefined":true}"#),
        VarValue::Num(n) => enc_num(*n, out),
        VarValue::Str(s) => enc_units(&s.0, out),
        VarValue::Bool(b) => push(out, if *b { "true" } else { "false" }),
        VarValue::Color(c) => enc_color(c, out),
        VarValue::Alias(id) => enc_alias(id, out),
        VarValue::Formula { type_, node } => {
            push(out, r#"{"expression":"FORMULA","type":""#);
            push(out, type_.as_str());
            push(out, r#"","value":"#);
            enc_node(node, out);
            push(out, "}");
        }
        VarValue::Compose { color, opacity } => {
            push(out, r#"{"color":"#);
            match color {
                Operand::Value(c) => enc_color(c, out),
                Operand::Alias(id) => enc_alias(id, out),
            }
            push(out, r#","expression":"COMPOSE_COLOR","opacity":"#);
            match opacity {
                Operand::Value(n) => enc_num(*n, out),
                Operand::Alias(id) => enc_alias(id, out),
            }
            push(out, "}");
        }
        VarValue::Unsupported {
            function,
            value,
            references,
            modes,
        } => {
            push(out, r#"{"expression":"UNSUPPORTED","function":"#);
            enc_units(&function.0, out);
            push(out, r#","modes":["#);
            for (i, mode) in modes.iter().enumerate() {
                if i > 0 {
                    push(out, ",");
                }
                enc_units(&mode.0, out);
            }
            push(out, r#"],"references":["#);
            for (i, reference) in references.iter().enumerate() {
                if i > 0 {
                    push(out, ",");
                }
                match reference {
                    Some(id) => enc_units(&id.0, out),
                    None => push(out, "null"),
                }
            }
            push(out, r#"],"value":"#);
            enc_unknown(value, out);
            push(out, "}");
        }
    }
}

fn enc_alias(id: &JsString, out: &mut Vec<u16>) {
    push(out, "{\"aliasId\":");
    enc_units(&id.0, out);
    push(out, "}");
}

/// A formula node with sorted keys: `{"operands":[...],"operator":...}` for an operation.
pub fn enc_node(node: &FormulaNode, out: &mut Vec<u16>) {
    match node {
        FormulaNode::Lit(FormulaLiteral::Num(n)) => enc_num(*n, out),
        FormulaNode::Lit(FormulaLiteral::Str(s)) => enc_units(&s.0, out),
        FormulaNode::Lit(FormulaLiteral::Bool(b)) => push(out, if *b { "true" } else { "false" }),
        FormulaNode::Lit(FormulaLiteral::Color(c)) => enc_color(c, out),
        FormulaNode::Alias(id) => enc_alias(id, out),
        FormulaNode::Op { operator, operands } => {
            push(out, r#"{"operands":["#);
            for (i, operand) in operands.iter().enumerate() {
                if i > 0 {
                    push(out, ",");
                }
                enc_node(operand, out);
            }
            push(out, r#"],"operator":"#);
            enc_units(&operator.0, out);
            push(out, "}");
        }
    }
}

/// A resolved formula value as the driver writes it.
pub fn enc_literal(value: &FormulaLiteral, out: &mut Vec<u16>) {
    enc_value(&VarValue::from_literal(value.clone()), out);
}

/// One member of a typed object: its key and its written value.
struct Member(Vec<u16>, Vec<u16>);

fn str_member(name: &str, value: &JsString) -> Member {
    let mut out = Vec::new();
    enc_units(&value.0, &mut out);
    Member(name.encode_utf16().collect(), out)
}

fn field_member(name: &str, value: &Field<JsString>) -> Option<Member> {
    match value {
        Field::Absent => None,
        Field::Undefined => Some(Member(
            name.encode_utf16().collect(),
            r#"{"$undefined":true}"#.encode_utf16().collect(),
        )),
        Field::Value(v) => Some(str_member(name, v)),
    }
}

fn deleted_member(value: &Field<bool>) -> Option<Member> {
    let text = match value {
        Field::Absent => return None,
        Field::Undefined => r#"{"$undefined":true}"#,
        Field::Value(true) => "true",
        Field::Value(false) => "false",
    };
    Some(Member(
        "deleted".encode_utf16().collect(),
        text.encode_utf16().collect(),
    ))
}

fn rest_members(rest: &[(JsString, JsValue)]) -> Vec<Member> {
    rest.iter()
        .map(|(key, value)| {
            let mut out = Vec::new();
            enc_unknown(value, &mut out);
            Member(key.0.clone(), out)
        })
        .collect()
}

/// Members sorted by UTF-16 code units, as `{"key":value,...}`.
fn write_members(mut members: Vec<Member>, out: &mut Vec<u16>) {
    members.sort_by(|a, b| a.0.cmp(&b.0));
    out.push(u16::from(b'{'));
    for (i, Member(key, value)) in members.iter().enumerate() {
        if i > 0 {
            out.push(u16::from(b','));
        }
        quote(key, out);
        out.push(u16::from(b':'));
        out.extend_from_slice(value);
    }
    out.push(u16::from(b'}'));
}

fn ids_text(ids: &[JsString]) -> Vec<u16> {
    let mut out = vec![u16::from(b'[')];
    for (i, id) in ids.iter().enumerate() {
        if i > 0 {
            out.push(u16::from(b','));
        }
        enc_units(&id.0, &mut out);
    }
    out.push(u16::from(b']'));
    out
}

/// `encodeVariable(variable)` of the S3 driver.
pub fn enc_variable(v: &Variable, out: &mut Vec<u16>) {
    let mut values = vec![u16::from(b'{')];
    for (i, (mode, value)) in v.values_by_mode.0.iter().enumerate() {
        if i > 0 {
            values.push(u16::from(b','));
        }
        quote(&mode.0, &mut values);
        values.push(u16::from(b':'));
        enc_value(value, &mut values);
    }
    values.push(u16::from(b'}'));
    let mut members = vec![
        str_member("id", &v.id),
        str_member("name", &v.name),
        str_member("type", &JsString::from(v.type_.as_str())),
        str_member("collectionId", &v.collection_id),
        Member("valuesByMode".encode_utf16().collect(), values),
        str_member("description", &v.description),
        Member(
            "hiddenFromPublishing".encode_utf16().collect(),
            (if v.hidden_from_publishing {
                "true"
            } else {
                "false"
            })
            .encode_utf16()
            .collect(),
        ),
    ];
    members.extend(deleted_member(&v.deleted));
    members.extend(rest_members(&v.rest));
    write_members(members, out);
}

fn enc_mode(m: &Mode, out: &mut Vec<u16>) {
    let mut members = vec![
        str_member("modeId", &m.mode_id),
        str_member("name", &m.name),
    ];
    members.extend(field_member("condition", &m.condition));
    members.extend(field_member("sortPosition", &m.sort_position));
    write_members(members, out);
}

/// `encodeCollection(collection)` of the S3 driver.
pub fn enc_collection(c: &Collection, out: &mut Vec<u16>) {
    let mut modes = vec![u16::from(b'[')];
    for (i, mode) in c.modes.iter().enumerate() {
        if i > 0 {
            modes.push(u16::from(b','));
        }
        enc_mode(mode, &mut modes);
    }
    modes.push(u16::from(b']'));
    let mut members = vec![
        str_member("id", &c.id),
        str_member("name", &c.name),
        Member("modes".encode_utf16().collect(), modes),
        str_member("defaultModeId", &c.default_mode_id),
        Member(
            "variableIds".encode_utf16().collect(),
            ids_text(&c.variable_ids),
        ),
    ];
    members.extend(deleted_member(&c.deleted));
    members.extend(rest_members(&c.rest));
    write_members(members, out);
}

/// The modes of a collection as the canonical text writes them.
pub fn enc_modes(modes: &[Mode], out: &mut Vec<u16>) {
    out.push(u16::from(b'['));
    for (i, mode) in modes.iter().enumerate() {
        if i > 0 {
            out.push(u16::from(b','));
        }
        enc_mode(mode, out);
    }
    out.push(u16::from(b']'));
}
