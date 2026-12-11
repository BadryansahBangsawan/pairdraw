//! Port of `packages/fig/src/document/variables.ts` (`materializeVariableResources`) with what it
//! reads: `document/resource-reference.ts`, `node-change/variable/{formula,metadata,token,
//! unsupported}.ts` and `readNodeChangePluginData` / `extractPluginData` of
//! `node-change/plugin-data.ts`.
//!
//! A `NodeChange` is a [`JsObject`], as in `metadata.rs`. A value the TS keeps as it is read but
//! the graph's typed model cannot hold (a color with a missing channel, a non-string name) is
//! refused with an `unsupported:` error rather than coerced.

use indexmap::IndexMap;
use js_value::{JsObject, JsValue, ops};
use scene_graph::scene::Graph;
use scene_graph::scene::plugin_data::{PluginDataField, PluginDataRole, schema};
use scene_graph::scene::variables::formula::check::infer_type;
use scene_graph::scene::variables::formula::schema::is_variable_formula;
use scene_graph::scene::variables::formula::tree::{FormulaNode, Literal, MAX_FORMULA_DEPTH};
use scene_graph::scene::variables::model::Operand;
use scene_graph::scene::variables::{
    Collection, Mode, VarType, VarValue, Variable, modes_in_listed_order,
};
use scene_graph::types::{Color, Field, JsString, Record, Val};
use valibot::{self as vb, Schema};

static UNDEFINED: JsValue = JsValue::Undefined;

/// Which reporters `materializeVariableResources` is given. One that is not given makes the
/// matching case throw, as in TS.
#[derive(Clone, Copy, Debug, Default)]
pub struct VariableResourceReporters {
    pub on_unsupported: bool,
    pub on_unsupported_expression: bool,
    pub on_unsupported_type: bool,
}

/// Which reporter a call went to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReportKind {
    Unsupported,
    Expression,
    Type,
}

/// What the reporters were called with, each kind in call order; `sequence` is the order of the
/// calls across kinds.
#[derive(Debug, Default)]
pub struct VariableResourceReports {
    pub unsupported: Vec<JsObject>,
    pub expressions: Vec<JsObject>,
    pub types: Vec<JsObject>,
    pub sequence: Vec<ReportKind>,
}

/// An error as a script prints it: `name: message`.
#[derive(Debug)]
enum Fail {
    /// `UnsupportedExpressionError`.
    Unsupported(String),
    Error(String),
    Type(String),
    Vali(String),
    /// A value the typed model cannot hold.
    Port(String),
}

impl Fail {
    fn message(&self) -> &str {
        match self {
            Fail::Unsupported(m) | Fail::Error(m) | Fail::Type(m) | Fail::Vali(m) => m,
            Fail::Port(m) => m,
        }
    }

    fn text(&self) -> String {
        match self {
            Fail::Unsupported(m) => format!("UnsupportedExpressionError: {m}"),
            Fail::Error(m) => format!("Error: {m}"),
            Fail::Type(m) => format!("TypeError: {m}"),
            Fail::Vali(m) => format!("ValiError: {m}"),
            Fail::Port(m) => format!("unsupported: {m}"),
        }
    }
}

type VR<T> = Result<T, Fail>;

// --- JavaScript reads --------------------------------------------------------------------------

/// `value?.key`.
fn get<'a>(value: &'a JsValue, key: &str) -> &'a JsValue {
    match value {
        JsValue::Object(object) => object.get(key).unwrap_or(&UNDEFINED),
        _ => &UNDEFINED,
    }
}

fn truthy(value: &JsValue) -> bool {
    ops::truthy(value)
}

fn nullish(value: &JsValue) -> bool {
    ops::nullish(value)
}

fn str_of(value: &JsValue) -> Option<&[u16]> {
    match value {
        JsValue::String(s) => Some(s),
        _ => None,
    }
}

fn is_str(value: &JsValue, text: &str) -> bool {
    str_of(value).is_some_and(|s| s.iter().copied().eq(text.encode_utf16()))
}

/// `String(value)` / a template literal.
fn js_string(value: &JsValue) -> String {
    ops::to_js_string(value)
        .map(|u| String::from_utf16_lossy(&u))
        .unwrap_or_default()
}

fn items(value: &JsValue) -> &[JsValue] {
    match value {
        JsValue::Array(items) => items,
        _ => &[],
    }
}

/// `guidToString(guid)`: reading `sessionID` of `undefined` or `null` throws.
fn guid_string(guid: &JsValue) -> VR<String> {
    match guid {
        JsValue::Undefined => Err(Fail::Type(
            "Cannot read properties of undefined (reading 'sessionID')".into(),
        )),
        JsValue::Null => Err(Fail::Type(
            "Cannot read properties of null (reading 'sessionID')".into(),
        )),
        other => Ok(format!(
            "{}:{}",
            js_string(get(other, "sessionID")),
            js_string(get(other, "localID"))
        )),
    }
}

fn js_str(text: &str) -> JsValue {
    JsValue::string(text)
}

fn string_or_undefined(value: &JsValue) -> JsValue {
    if matches!(value, JsValue::String(_)) {
        value.clone()
    } else {
        JsValue::Undefined
    }
}

fn js_string_value(value: &JsValue, what: &str) -> VR<JsString> {
    match value {
        JsValue::String(s) => Ok(JsString(s.clone())),
        _ => Err(Fail::Port(format!("{what} is not a string"))),
    }
}

/// `value ?? fallback` where the result must be a string.
fn string_or(value: &JsValue, fallback: &str, what: &str) -> VR<JsString> {
    if nullish(value) {
        Ok(JsString::from(fallback))
    } else {
        js_string_value(value, what)
    }
}

// --- Plugin data -------------------------------------------------------------------------------

fn css_text(value: &JsValue) -> Option<JsValue> {
    schema::trimmed_text(value, 1000)
}

const TOKEN_UNITS: [&str; 7] = ["none", "px", "rem", "%", "ms", "s", "deg"];

fn token_schema(value: &JsValue) -> Option<JsValue> {
    schema::Obj::new(value)?
        .opt("unit", |v| schema::picklist(v, &TOKEN_UNITS))?
        .opt("expressions", |v| {
            schema::record(v, |entry| {
                schema::Obj::new(entry)?
                    .req("css", css_text)?
                    .opt("resolved", |r| schema::finite(r).map(JsValue::Number))?
                    .end()
            })
        })?
        .end()
}

fn mode_conditions_schema(value: &JsValue) -> Option<JsValue> {
    schema::record(value, css_text)
}

/// `v.pipe(v.string(), v.trim(), v.maxLength(100), v.regex(MODE_ATTRIBUTE_PATTERN))`.
fn mode_attribute_schema(value: &JsValue) -> Option<JsValue> {
    let text = schema::trim(schema::string(value)?);
    if text.len() > 100 {
        return None;
    }
    let word = |u: u16| u8::try_from(u).is_ok_and(|b| b.is_ascii_alphanumeric() || b == b'_');
    let (first, rest) = text.split_first()?;
    let starts = u8::try_from(*first).is_ok_and(|b| b.is_ascii_alphabetic() || b == b'_');
    let rest_ok = rest.iter().all(|u| word(*u) || *u == u16::from(b'-'));
    (starts && rest_ok).then(|| JsValue::String(text.to_vec()))
}

const TOKEN: PluginDataField = PluginDataField::json("token", PluginDataRole::Format, token_schema);
const MODE_CONDITIONS: PluginDataField = PluginDataField::json(
    "modeConditions",
    PluginDataRole::Format,
    mode_conditions_schema,
);
const MODE_ATTRIBUTE: PluginDataField = PluginDataField::json(
    "modeAttribute",
    PluginDataRole::Format,
    mode_attribute_schema,
);
const TOKEN_KEYS: [&str; 3] = ["token", "modeConditions", "modeAttribute"];

/// `readNodeChangePluginData(nc, field)`.
fn read_nc_plugin_data(nc: &JsObject, field: &PluginDataField) -> Option<JsValue> {
    let entries = nc.get("pluginData")?;
    let entry = items(entries).iter().find(|entry| {
        is_str(get(entry, "pluginID"), "pairdraw") && is_str(get(entry, "key"), field.key)
    })?;
    let value = match get(entry, "value") {
        JsValue::String(s) => Some(JsString(s.clone())),
        _ => None,
    };
    field.decode(value.as_ref())
}

/// `extractPluginData(nc)` as the entries' own values.
fn extract_plugin_data(nc: &JsObject) -> Vec<JsValue> {
    let entries = nc.get("pluginData").map_or(&[][..], items);
    entries
        .iter()
        .map(|entry| {
            let mut out = JsObject::new();
            out.insert("pluginId", get(entry, "pluginID").clone());
            out.insert("key", get(entry, "key").clone());
            out.insert("value", get(entry, "value").clone());
            JsValue::Object(out)
        })
        .collect()
}

/// `withoutTokenPluginData(entries)`.
fn without_token_plugin_data(entries: Vec<JsValue>) -> Vec<JsValue> {
    entries
        .into_iter()
        .filter(|entry| {
            let ours = is_str(get(entry, "pluginId"), "pairdraw")
                || is_str(get(entry, "pluginId"), "open-pencil");
            !(ours && TOKEN_KEYS.iter().any(|key| is_str(get(entry, "key"), key)))
        })
        .collect()
}

fn plugin_data_value(entries: Vec<JsValue>) -> JsValue {
    if entries.is_empty() {
        JsValue::Undefined
    } else {
        JsValue::Array(entries)
    }
}

// --- Resource references -----------------------------------------------------------------------

/// `createResourceResolver(resources)`.
struct Resolver {
    keys: IndexMap<Vec<u16>, IndexMap<Vec<u16>, String>>,
}

impl Resolver {
    fn new(resources: &[JsObject]) -> VR<Resolver> {
        let mut keys: IndexMap<Vec<u16>, IndexMap<Vec<u16>, String>> = IndexMap::new();
        for resource in resources {
            let guid = resource.get("guid").unwrap_or(&UNDEFINED);
            let Some(key) = resource.get("key").and_then(str_of) else {
                continue;
            };
            if !truthy(guid) {
                continue;
            }
            let versions = keys.entry(key.to_vec()).or_default();
            let version = resource
                .get("version")
                .and_then(str_of)
                .map(<[u16]>::to_vec)
                .unwrap_or_default();
            let id = guid_string(guid)?;
            if versions
                .get(&version)
                .is_some_and(|existing| *existing != id)
            {
                return Err(Fail::Error(format!(
                    "Ambiguous resource {} version {}",
                    String::from_utf16_lossy(key),
                    String::from_utf16_lossy(&version)
                )));
            }
            versions.insert(version, id);
        }
        Ok(Resolver { keys })
    }

    /// `resolve(reference)`.
    fn resolve(&self, reference: &JsValue) -> VR<Option<String>> {
        let guid = get(reference, "guid");
        if truthy(guid) {
            return guid_string(guid).map(Some);
        }
        let asset = get(reference, "assetRef");
        if !truthy(asset) {
            return Ok(None);
        }
        let versions = str_of(get(asset, "key")).and_then(|key| self.keys.get(key));
        let version = get(asset, "version");
        if truthy(version) {
            return Ok(str_of(version)
                .and_then(|v| versions.and_then(|m| m.get(v)))
                .cloned());
        }
        if let Some(found) = versions.and_then(|m| m.get(&Vec::<u16>::new())) {
            return Ok(Some(found.clone()));
        }
        Ok(versions
            .filter(|m| m.len() == 1)
            .and_then(|m| m.values().next().cloned()))
    }
}

// --- Variable values ---------------------------------------------------------------------------

const FIGMA_FORMULA_FUNCTIONS: [(&str, &str); 17] = [
    ("ADDITION", "add"),
    ("SUBTRACTION", "subtract"),
    ("MULTIPLY", "multiply"),
    ("DIVIDE", "divide"),
    ("NEGATE", "negate"),
    ("EQUALS", "equal"),
    ("NOT_EQUAL", "notEqual"),
    ("LESS_THAN", "less"),
    ("LESS_THAN_OR_EQUAL", "lessOrEqual"),
    ("GREATER_THAN", "greater"),
    ("GREATER_THAN_OR_EQUAL", "greaterOrEqual"),
    ("AND", "and"),
    ("OR", "or"),
    ("NOT", "not"),
    ("STRINGIFY", "text"),
    ("IS_TRUTHY", "truthy"),
    ("TERNARY", "if"),
];

/// `formulaOperatorOfFigmaFunction(name)`.
fn formula_operator(function: &JsValue) -> Option<&'static str> {
    FIGMA_FORMULA_FUNCTIONS
        .iter()
        .find(|(name, _)| is_str(function, name))
        .map(|(_, operator)| *operator)
}

fn color_js(color: &Color) -> JsValue {
    let mut out = JsObject::new();
    out.insert("r", JsValue::Number(color.r));
    out.insert("g", JsValue::Number(color.g));
    out.insert("b", JsValue::Number(color.b));
    out.insert("a", JsValue::Number(color.a));
    JsValue::Object(out)
}

fn alias_js(id: &JsString) -> JsValue {
    let mut out = JsObject::new();
    out.insert("aliasId", JsValue::String(id.0.clone()));
    JsValue::Object(out)
}

fn node_js(node: &FormulaNode) -> JsValue {
    match node {
        FormulaNode::Lit(Literal::Num(n)) => JsValue::Number(*n),
        FormulaNode::Lit(Literal::Str(s)) => JsValue::String(s.0.clone()),
        FormulaNode::Lit(Literal::Bool(b)) => JsValue::Bool(*b),
        FormulaNode::Lit(Literal::Color(c)) => color_js(c),
        FormulaNode::Alias(id) => alias_js(id),
        FormulaNode::Op { operator, operands } => {
            let mut out = JsObject::new();
            out.insert("operator", JsValue::String(operator.0.clone()));
            out.insert(
                "operands",
                JsValue::Array(operands.iter().map(node_js).collect()),
            );
            JsValue::Object(out)
        }
    }
}

/// A value of `valueOf`, as the checks of the color expression read it.
fn value_js(value: &VarValue) -> JsValue {
    match value {
        VarValue::Undefined => JsValue::Undefined,
        VarValue::Num(n) => JsValue::Number(*n),
        VarValue::Str(s) => JsValue::String(s.0.clone()),
        VarValue::Bool(b) => JsValue::Bool(*b),
        VarValue::Color(c) => color_js(c),
        VarValue::Alias(id) => alias_js(id),
        VarValue::Formula { type_, node } => {
            let mut out = JsObject::new();
            out.insert("expression", js_str("FORMULA"));
            out.insert("type", js_str(type_.as_str()));
            out.insert("value", node_js(node));
            JsValue::Object(out)
        }
        VarValue::Compose { .. } | VarValue::Unsupported { .. } => JsValue::Undefined,
    }
}

fn color_expression_schema() -> Schema {
    let finite = || vb::pipe(vb::number(), [vb::finite().into()]);
    let alias = || vb::object([("aliasId", vb::string())]);
    let color = || {
        vb::object([
            ("r", finite()),
            ("g", finite()),
            ("b", finite()),
            ("a", finite()),
        ])
    };
    vb::object([
        ("expression", vb::literal(js_str("COMPOSE_COLOR"))),
        ("color", vb::union([alias(), color()])),
        ("opacity", vb::union([alias(), finite()])),
    ])
}

/// `variableColorExpressionSchema` applied by `v.parse`.
fn compose_color(color: &VarValue, opacity: &VarValue) -> VR<VarValue> {
    let mut input = JsObject::new();
    input.insert("expression", js_str("COMPOSE_COLOR"));
    input.insert("color", value_js(color));
    input.insert("opacity", value_js(opacity));
    let parsed = vb::safe_parse(&color_expression_schema(), JsValue::Object(input));
    if !parsed.success {
        let message = parsed
            .issues
            .and_then(|issues| issues.into_iter().next())
            .map(|issue| issue.message)
            .unwrap_or_default();
        return Err(Fail::Vali(message));
    }
    let out = &parsed.output;
    let operand_color = || -> VR<Operand<Color>> {
        let c = get(out, "color");
        if let JsValue::String(id) = get(c, "aliasId") {
            return Ok(Operand::Alias(JsString(id.clone())));
        }
        Ok(Operand::Value(read_color(c)?))
    };
    let color = operand_color()?;
    let o = get(out, "opacity");
    let opacity = match (get(o, "aliasId"), o) {
        (JsValue::String(id), _) => Operand::Alias(JsString(id.clone())),
        (_, JsValue::Number(n)) => Operand::Value(*n),
        _ => {
            return Err(Fail::Port(
                "opacity is neither a number nor an alias".into(),
            ));
        }
    };
    Ok(VarValue::Compose { color, opacity })
}

fn read_color(value: &JsValue) -> VR<Color> {
    let channel = |key: &str| match get(value, key) {
        JsValue::Number(n) => Ok(*n),
        _ => Err(Fail::Port(format!("color channel {key} is not a number"))),
    };
    Ok(Color {
        r: channel("r")?,
        g: channel("g")?,
        b: channel("b")?,
        a: channel("a")?,
    })
}

/// `entry.dataType ?? entry.resolvedDataType`.
fn data_type(entry: &JsValue) -> &JsValue {
    let data_type = get(entry, "dataType");
    if nullish(data_type) {
        get(entry, "resolvedDataType")
    } else {
        data_type
    }
}

fn resolved(resolver: &Resolver, reference: &JsValue) -> VR<Option<String>> {
    resolver.resolve(reference)
}

/// `valueOf(entry, resolve, depth)`.
fn value_of(entry: &JsValue, resolver: &Resolver, depth: usize) -> VR<VarValue> {
    if depth > MAX_FORMULA_DEPTH {
        return Err(Fail::Error(
            "Variable expression is too deeply nested".into(),
        ));
    }
    if nullish(entry) {
        let what = if matches!(entry, JsValue::Null) {
            "null"
        } else {
            "undefined"
        };
        return Err(Fail::Type(format!(
            "Cannot destructure property 'value' of 'entry' as it is {what}."
        )));
    }
    let value = get(entry, "value");
    if !truthy(value) {
        return Err(Fail::Error("Missing variable value".into()));
    }
    let kind = data_type(entry);
    if is_str(kind, "ALIAS") {
        return match resolved(resolver, get(value, "alias"))? {
            Some(id) if !id.is_empty() => Ok(VarValue::Alias(JsString::from(id.as_str()))),
            _ => Err(Fail::Error("Unresolved variable alias".into())),
        };
    }
    if is_str(kind, "COLOR") && truthy(get(value, "colorValue")) {
        return Ok(VarValue::Color(read_color(get(value, "colorValue"))?));
    }
    if is_str(kind, "BOOLEAN") && !matches!(get(value, "boolValue"), JsValue::Undefined) {
        return match get(value, "boolValue") {
            JsValue::Bool(b) => Ok(VarValue::Bool(*b)),
            _ => Err(Fail::Port("boolValue is not a boolean".into())),
        };
    }
    if is_str(kind, "STRING") && !matches!(get(value, "textValue"), JsValue::Undefined) {
        return js_string_value(get(value, "textValue"), "textValue").map(VarValue::Str);
    }
    if is_str(kind, "FLOAT") && !matches!(get(value, "floatValue"), JsValue::Undefined) {
        return match get(value, "floatValue") {
            JsValue::Number(n) => Ok(VarValue::Num(*n)),
            _ => Err(Fail::Port("floatValue is not a number".into())),
        };
    }
    if is_str(kind, "EXPRESSION") {
        return expression_value(entry, resolver, depth);
    }
    Err(Fail::Error(format!(
        "Unsupported variable value {}",
        js_string(kind)
    )))
}

fn expression_value(entry: &JsValue, resolver: &Resolver, depth: usize) -> VR<VarValue> {
    let value = get(entry, "value");
    if !truthy(value) {
        return Err(Fail::Error("Missing expression".into()));
    }
    let expression = get(value, "expressionValue");
    if is_str(get(expression, "expressionFunction"), "COMPOSE_COLOR") {
        return color_expression(entry, resolver, depth);
    }
    let function = get(expression, "expressionFunction");
    let Some(operator) = formula_operator(function) else {
        if !truthy(function) {
            return Err(Fail::Error("Missing variable expression function".into()));
        }
        return Err(Fail::Unsupported(format!(
            "Unsupported variable expression {}",
            js_string(function)
        )));
    };
    let mut operands = Vec::new();
    for arg in items(get(expression, "expressionArguments")) {
        if is_str(data_type(arg), "ALIAS")
            && resolved(resolver, get(get(arg, "value"), "alias"))?.is_none_or(|id| id.is_empty())
        {
            return Err(Fail::Unsupported(format!(
                "{operator} uses a variable this document lacks"
            )));
        }
        operands.push(formula_operand(value_of(arg, resolver, depth + 1)?)?);
    }
    let node = FormulaNode::Op {
        operator: JsString::from(operator),
        operands,
    };
    // Figma writes the result type; a formula of references alone would otherwise leave it open.
    let written = VarType::parse(str_of(get(entry, "resolvedDataType")).unwrap_or_default());
    let type_ = written.or_else(|| infer_type(&node, &|_| None).unwrap_or_default());
    let mut formula = JsObject::new();
    formula.insert("expression", js_str("FORMULA"));
    formula.insert(
        "type",
        type_.map_or(JsValue::Undefined, |t| js_str(t.as_str())),
    );
    formula.insert("value", node_js(&node));
    let candidate = Val::revive(js_value::to_json(&JsValue::Object(formula)));
    match type_ {
        Some(type_) if is_variable_formula(&candidate) => Ok(VarValue::Formula { type_, node }),
        _ => Err(Fail::Unsupported(format!("Invalid {operator} expression"))),
    }
}

/// `formulaOperand(operand)`.
fn formula_operand(operand: VarValue) -> VR<FormulaNode> {
    Ok(match operand {
        VarValue::Num(n) => FormulaNode::Lit(Literal::Num(n)),
        VarValue::Str(s) => FormulaNode::Lit(Literal::Str(s)),
        VarValue::Bool(b) => FormulaNode::Lit(Literal::Bool(b)),
        VarValue::Color(c) => FormulaNode::Lit(Literal::Color(c)),
        VarValue::Alias(id) => FormulaNode::Alias(id),
        VarValue::Formula { node, .. } => node,
        VarValue::Compose { .. } => {
            return Err(Fail::Unsupported(
                "Unsupported nested COMPOSE_COLOR expression".into(),
            ));
        }
        VarValue::Unsupported { .. } | VarValue::Undefined => {
            return Err(Fail::Port("a variable value without a kind".into()));
        }
    })
}

fn color_expression(entry: &JsValue, resolver: &Resolver, depth: usize) -> VR<VarValue> {
    let expression = get(get(entry, "value"), "expressionValue");
    let args = items(get(expression, "expressionArguments"));
    if args.len() != 2 {
        return Err(Fail::Unsupported(
            "Unsupported variable expression COMPOSE_COLOR".into(),
        ));
    }
    if args.iter().any(|arg| is_str(data_type(arg), "EXPRESSION")) {
        return Err(Fail::Unsupported(
            "Unsupported nested color expression".into(),
        ));
    }
    let color = value_of(&args[0], resolver, depth + 1)?;
    let opacity = value_of(&args[1], resolver, depth + 1)?;
    compose_color(&color, &opacity)
}

/// `mapUnsupportedExpressionReferences(entry, alias, mode)` with the callbacks the reader gives:
/// the aliases resolved and the mode keys, in the order the walk visits them.
fn walk_unsupported(
    data: &JsValue,
    resolver: &Resolver,
    references: &mut Vec<Option<JsString>>,
    modes: &mut Vec<String>,
) -> VR<()> {
    let value = get(data, "value");
    if !truthy(value) {
        return Ok(());
    }
    let alias = get(value, "alias");
    if truthy(alias) {
        references.push(
            resolver
                .resolve(alias)?
                .map(|id| JsString::from(id.as_str())),
        );
    }
    let mut nested: Vec<&JsValue> = Vec::new();
    nested.extend(items(get(
        get(value, "expressionValue"),
        "expressionArguments",
    )));
    nested.extend(items(get(get(value, "colorArrayValue"), "colors")));
    let font = get(value, "fontStyleValue");
    nested.extend([
        get(font, "asString"),
        get(font, "asFloat"),
        get(font, "asVariations"),
    ]);
    for item in items(get(get(value, "mapValue"), "values")) {
        let guid = get(item, "guidKey");
        if truthy(guid) {
            modes.push(guid_string(guid)?);
        }
        nested.push(get(item, "value"));
    }
    for child in nested {
        if truthy(child) {
            walk_unsupported(child, resolver, references, modes)?;
        }
    }
    Ok(())
}

// --- Collections and variables -----------------------------------------------------------------

fn type_is(resource: &JsObject, name: &str) -> bool {
    resource.get("type").is_some_and(|t| is_str(t, name))
}

struct Run<'a> {
    reporters: VariableResourceReporters,
    reports: &'a mut VariableResourceReports,
}

impl Run<'_> {
    /// `report(resource, reason)`.
    fn report(&mut self, resource: &JsObject, reason: &str) -> Result<(), String> {
        if self.reporters.on_unsupported {
            self.reports.unsupported.push(resource.clone());
            self.reports.sequence.push(ReportKind::Unsupported);
            return Ok(());
        }
        Err(format!(
            "Error: Unsupported document resource {}: {reason}",
            js_string(resource.get("type").unwrap_or(&UNDEFINED))
        ))
    }
}

/// Whether every value the model stores from `value` has the type it is stored as (see
/// `holdsOnlyModelableValues` in `rust/parity/fig/graph.ts`).
pub fn holds_only_modelable_values(value: &JsValue) -> bool {
    match value {
        JsValue::Array(items) => items.iter().all(holds_only_modelable_values),
        JsValue::Object(object) => {
            let kind = |key: &str, ok: fn(&JsValue) -> bool| {
                matches!(get(value, key), JsValue::Undefined) || ok(get(value, key))
            };
            if !kind("boolValue", |v| matches!(v, JsValue::Bool(_)))
                || !kind("floatValue", |v| matches!(v, JsValue::Number(_)))
                || !kind("textValue", |v| matches!(v, JsValue::String(_)))
            {
                return false;
            }
            let color = get(value, "colorValue");
            if truthy(color) {
                if !matches!(color, JsValue::Object(_)) {
                    return false;
                }
                for channel in ["r", "g", "b", "a"] {
                    if !matches!(get(color, channel), JsValue::Number(_)) {
                        return false;
                    }
                }
            }
            if let JsValue::Array(modes) = get(value, "variableSetModes") {
                for mode in modes {
                    if !matches!(mode, JsValue::Object(_))
                        || !matches!(get(mode, "name"), JsValue::String(_))
                    {
                        return false;
                    }
                    let sort = get(mode, "sortPosition");
                    if truthy(sort) && !matches!(sort, JsValue::String(_)) {
                        return false;
                    }
                }
            }
            object.iter().all(|(_, v)| holds_only_modelable_values(v))
        }
        _ => true,
    }
}

/// `materializeVariableResources(graph, resources, reporters)`.
pub fn materialize_variable_resources(
    graph: &mut Graph,
    resources: &[JsObject],
    reporters: VariableResourceReporters,
    reports: &mut VariableResourceReports,
) -> Result<(), String> {
    let mut run = Run { reporters, reports };
    for resource in resources {
        if !type_is(resource, "VARIABLE_SET") {
            continue;
        }
        let modes = items(resource.get("variableSetModes").unwrap_or(&UNDEFINED));
        let guid = resource.get("guid").unwrap_or(&UNDEFINED);
        if !truthy(guid) || modes.is_empty() {
            run.report(resource, "missing collection identity or modes")?;
            continue;
        }
        let collection = read_collection(resource, guid, modes).map_err(|f| f.text())?;
        graph.add_collection(collection)?;
    }
    add_variables(graph, resources, &mut run)
}

fn read_collection(resource: &JsObject, guid: &JsValue, modes: &[JsValue]) -> VR<Collection> {
    let plugin_data = without_token_plugin_data(extract_plugin_data(resource));
    let conditions = read_nc_plugin_data(resource, &MODE_CONDITIONS);
    let id = guid_string(guid)?;
    let name = string_or(
        resource.get("name").unwrap_or(&UNDEFINED),
        "Variables",
        "collection name",
    )?;
    let mut built = Vec::with_capacity(modes.len());
    for mode in modes {
        let mode_id = guid_string(get(mode, "id"))?;
        let condition = match &conditions {
            Some(JsValue::Object(object)) => match object.get(mode_id.as_str()) {
                Some(JsValue::String(s)) => Field::Value(JsString(s.clone())),
                _ => Field::Undefined,
            },
            _ => Field::Undefined,
        };
        let sort_position = match get(mode, "sortPosition") {
            JsValue::String(s) if !s.is_empty() => Field::Value(JsString(s.clone())),
            other if truthy(other) => {
                return Err(Fail::Port("sortPosition is not a string".into()));
            }
            _ => Field::Absent,
        };
        built.push(Mode {
            mode_id: JsString::from(mode_id.as_str()),
            name: js_string_value(get(mode, "name"), "mode name")?,
            condition,
            sort_position,
        });
    }
    let default_mode_id = modes_in_listed_order(&built)
        .first()
        .map(|mode| mode.mode_id.clone())
        .ok_or_else(|| Fail::Port("a collection without modes".into()))?;
    let key = |name: &str| string_or_undefined(resource.get(name).unwrap_or(&UNDEFINED));
    let rest = vec![
        (
            JsString::from("modeAttribute"),
            read_nc_plugin_data(resource, &MODE_ATTRIBUTE).unwrap_or(JsValue::Undefined),
        ),
        (JsString::from("pluginData"), plugin_data_value(plugin_data)),
        (JsString::from("key"), key("key")),
        (JsString::from("version"), key("version")),
    ];
    let deleted = if truthy(resource.get("isSoftDeleted").unwrap_or(&UNDEFINED)) {
        Field::Value(true)
    } else {
        Field::Absent
    };
    Ok(Collection {
        id: JsString::from(id.as_str()),
        name,
        modes: built,
        default_mode_id,
        variable_ids: Vec::new(),
        deleted,
        rest,
    })
}

/// `isModeledVariableType(type)`.
fn modeled_type(value: &JsValue) -> Option<VarType> {
    str_of(value).and_then(VarType::parse)
}

/// `variableCollectionId(variable, resolve)`.
fn variable_collection_id(variable: &JsObject, resolver: &Resolver) -> VR<Option<String>> {
    let set = variable.get("variableSetID").unwrap_or(&UNDEFINED);
    if truthy(set) {
        return resolver.resolve(set);
    }
    let guid = get(variable.get("parentIndex").unwrap_or(&UNDEFINED), "guid");
    if truthy(guid) {
        guid_string(guid).map(Some)
    } else {
        Ok(None)
    }
}

fn add_variables(
    graph: &mut Graph,
    resources: &[JsObject],
    run: &mut Run<'_>,
) -> Result<(), String> {
    let resolver = Resolver::new(resources).map_err(|f| f.text())?;
    for resource in resources {
        if !type_is(resource, "VARIABLE") {
            continue;
        }
        let type_value = resource.get("variableResolvedType").unwrap_or(&UNDEFINED);
        let Some(type_) = modeled_type(type_value) else {
            if run.reporters.on_unsupported_type {
                run.reports.types.push(resource.clone());
                run.reports.sequence.push(ReportKind::Type);
            } else {
                run.report(
                    resource,
                    &format!("unsupported type {}", js_string(type_value)),
                )?;
            }
            continue;
        };
        let collection_id = variable_collection_id(resource, &resolver).map_err(|f| f.text())?;
        let collection = collection_id
            .as_deref()
            .filter(|id| !id.is_empty())
            .and_then(|id| graph.vars().collections().get(&JsString::from(id)));
        let guid = resource.get("guid").unwrap_or(&UNDEFINED);
        let (Some(collection), Some(collection_id), true) =
            (collection, collection_id.as_deref(), truthy(guid))
        else {
            run.report(resource, "unresolved collection or identity")?;
            continue;
        };
        let mode_ids: Vec<JsString> = collection.modes.iter().map(|m| m.mode_id.clone()).collect();
        let collection_deleted = collection.is_deleted();
        let collection_id = JsString::from(collection_id);
        let values = match mode_values(resource, &mode_ids, &resolver, run) {
            Ok(values) => values,
            Err(fail) => {
                run.report(resource, fail.message())?;
                continue;
            }
        };
        let variable = read_variable(
            resource,
            guid,
            type_,
            collection_id,
            values,
            collection_deleted,
        )
        .map_err(|f| f.text())?;
        graph.add_variable(variable)?;
    }
    Ok(())
}

/// `readVariableMetadata(nc)` and `readVariableToken(nc, valuesByMode)` with the fields around them.
fn read_variable(
    resource: &JsObject,
    guid: &JsValue,
    type_: VarType,
    collection_id: JsString,
    values: Record<VarValue>,
    collection_deleted: bool,
) -> VR<Variable> {
    let id = guid_string(guid)?;
    let name = string_or(
        resource.get("name").unwrap_or(&UNDEFINED),
        "Variable",
        "variable name",
    )?;
    let prop = |key: &str| resource.get(key).unwrap_or(&UNDEFINED);
    let description = if !nullish(prop("description")) {
        prop("description")
    } else if !nullish(prop("symbolDescription")) {
        prop("symbolDescription")
    } else {
        &UNDEFINED
    };
    let description = string_or(description, "", "description")?;
    let scopes: Vec<JsValue> = items(prop("variableScopes"))
        .iter()
        .filter(|scope| {
            str_of(scope).is_some_and(|s| {
                VARIABLE_SCOPES
                    .iter()
                    .any(|known| known.encode_utf16().eq(s.iter().copied()))
            })
        })
        .cloned()
        .collect();
    let mut code_syntax = JsObject::new();
    for entry in items(get(prop("codeSyntax"), "entries")) {
        let platform = get(entry, "platform");
        let value = get(entry, "value");
        if CODE_SYNTAX_PLATFORMS.iter().any(|p| is_str(platform, p))
            && truthy(value)
            && let Some(name) = str_of(platform)
        {
            code_syntax.insert(name, value.clone());
        }
    }
    let plugin_data = without_token_plugin_data(extract_plugin_data(resource));
    let stored = read_nc_plugin_data(resource, &TOKEN);
    let expressions = stored_expressions(stored.as_ref(), &values);
    let unit = stored
        .as_ref()
        .map_or(JsValue::Undefined, |s| get(s, "unit").clone());
    let mut rest = vec![
        (
            JsString::from("scopes"),
            if scopes.is_empty() {
                JsValue::Undefined
            } else {
                JsValue::Array(scopes)
            },
        ),
        (
            JsString::from("codeSyntax"),
            if code_syntax.is_empty() {
                JsValue::Undefined
            } else {
                JsValue::Object(code_syntax)
            },
        ),
        (JsString::from("pluginData"), plugin_data_value(plugin_data)),
    ];
    for name in ["key", "version"] {
        if let JsValue::String(s) = prop(name) {
            rest.push((JsString::from(name), JsValue::String(s.clone())));
        }
    }
    rest.push((JsString::from("unit"), unit));
    rest.push((JsString::from("expressions"), expressions));
    let deleted = if truthy(prop("isSoftDeleted")) || collection_deleted {
        Field::Value(true)
    } else {
        Field::Absent
    };
    Ok(Variable {
        id: JsString::from(id.as_str()),
        name,
        type_,
        collection_id,
        values_by_mode: values,
        description,
        hidden_from_publishing: matches!(prop("isPublishable"), JsValue::Bool(false)),
        deleted,
        rest,
    })
}

/// `.fig` stores numbers as float32, so compare at that precision.
fn same_number(a: f64, b: Option<f64>) -> bool {
    b.is_some_and(|b| (a as f32) == (b as f32))
}

/// The `expressions` of `readVariableToken`: those of modes the variable has a value for, and a
/// number's only when it is still the one they resolved to.
fn stored_expressions(stored: Option<&JsValue>, values: &Record<VarValue>) -> JsValue {
    let Some(JsValue::Object(expressions)) = stored.map(|s| get(s, "expressions")) else {
        return JsValue::Undefined;
    };
    let mut kept = JsObject::new();
    for (mode, expression) in expressions.iter() {
        let Some(value) = values.0.iter().find(|(k, _)| k.0 == mode).map(|(_, v)| v) else {
            continue;
        };
        let keeps = match value {
            VarValue::Num(n) => {
                let resolved = match get(expression, "resolved") {
                    JsValue::Number(r) => Some(*r),
                    _ => None,
                };
                same_number(*n, resolved)
            }
            _ => true,
        };
        if keeps {
            kept.insert(mode, expression.clone());
        }
    }
    if kept.is_empty() {
        JsValue::Undefined
    } else {
        JsValue::Object(kept)
    }
}

const VARIABLE_SCOPES: [&str; 23] = [
    "ALL_SCOPES",
    "TEXT_CONTENT",
    "CORNER_RADIUS",
    "WIDTH_HEIGHT",
    "GAP",
    "ALL_FILLS",
    "FRAME_FILL",
    "SHAPE_FILL",
    "TEXT_FILL",
    "STROKE",
    "STROKE_FLOAT",
    "EFFECT_FLOAT",
    "EFFECT_COLOR",
    "OPACITY",
    "FONT_STYLE",
    "FONT_FAMILY",
    "FONT_SIZE",
    "LINE_HEIGHT",
    "LETTER_SPACING",
    "PARAGRAPH_SPACING",
    "PARAGRAPH_INDENT",
    "FONT_VARIATIONS",
    "TRANSFORM",
];

const CODE_SYNTAX_PLATFORMS: [&str; 3] = ["WEB", "ANDROID", "iOS"];

/// `modeValues(resource, modes, resolve, onUnsupportedExpression)`.
fn mode_values(
    resource: &JsObject,
    modes: &[JsString],
    resolver: &Resolver,
    run: &mut Run<'_>,
) -> VR<Record<VarValue>> {
    let entries = items(get(
        resource.get("variableDataValues").unwrap_or(&UNDEFINED),
        "entries",
    ));
    if entries.is_empty() {
        return Err(Fail::Error("Missing mode values".into()));
    }
    let mut values: Record<VarValue> = Record::default();
    for entry in entries {
        let mode_id = JsString::from(guid_string(get(entry, "modeID"))?.as_str());
        if !modes.contains(&mode_id) {
            return Err(Fail::Error("Unknown mode".into()));
        }
        let data = get(entry, "variableData");
        let value = match value_of(data, resolver, 0) {
            Ok(value) => value,
            Err(Fail::Unsupported(_)) if run.reporters.on_unsupported_expression => {
                unsupported_value(resource, &mode_id, data, resolver, run)?
            }
            Err(other) => return Err(other),
        };
        if let VarValue::Formula { type_, .. } = &value
            && !is_str(
                resource.get("variableResolvedType").unwrap_or(&UNDEFINED),
                type_.as_str(),
            )
        {
            return Err(Fail::Error(format!(
                "Expression result type does not match {}",
                js_string(resource.get("variableResolvedType").unwrap_or(&UNDEFINED))
            )));
        }
        values.insert(mode_id, value);
    }
    Ok(values)
}

/// The `UNSUPPORTED` value kept for an expression this reader does not evaluate, and the report.
fn unsupported_value(
    resource: &JsObject,
    mode_id: &JsString,
    data: &JsValue,
    resolver: &Resolver,
    run: &mut Run<'_>,
) -> VR<VarValue> {
    let mut references = Vec::new();
    let mut modes = Vec::new();
    walk_unsupported(data, resolver, &mut references, &mut modes)?;
    let function = match get(
        get(get(data, "value"), "expressionValue"),
        "expressionFunction",
    ) {
        value if nullish(value) => JsString::default(),
        value => JsString(ops::to_js_string(value).map_err(Fail::Port)?),
    };
    let copy = match data {
        JsValue::Object(object) => JsValue::Object(object.clone()),
        other => other.clone(),
    };
    let guid = resource.get("guid").unwrap_or(&UNDEFINED);
    let source_id = if truthy(guid) {
        guid_string(guid)?
    } else {
        String::new()
    };
    let mut diagnostic = JsObject::new();
    diagnostic.insert("sourceId", js_str(&source_id));
    diagnostic.insert("modeId", JsValue::String(mode_id.0.clone()));
    diagnostic.insert("reason", js_str("unsupported-variable-expression"));
    run.reports.expressions.push(diagnostic);
    run.reports.sequence.push(ReportKind::Expression);
    Ok(VarValue::Unsupported {
        function,
        value: copy,
        references,
        modes: modes.iter().map(|m| JsString::from(m.as_str())).collect(),
    })
}
