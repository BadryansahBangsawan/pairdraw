// Valibot 1.5.0 (https://github.com/open-circle/valibot), the part the ported exports use, mirrored
// in Rust from `node_modules/valibot/dist/index.mjs`. Its license:
//
// MIT License
//
// Copyright (c) Fabian Hiller
//
// Permission is hereby granted, free of charge, to any person obtaining a copy
// of this software and associated documentation files (the "Software"), to deal
// in the Software without restriction, including without limitation the rights
// to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
// copies of the Software, and to permit persons to whom the Software is
// furnished to do so, subject to the following conditions:
//
// The above copyright notice and this permission notice shall be included in all
// copies or substantial portions of the Software.
//
// THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
// IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
// FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
// AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
// LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
// OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
// SOFTWARE.

//! Valibot 1.5.0 schemas checked against [`JsValue`] input, with Valibot's issues.
//!
//! Build a [`Schema`] once with the builder functions, named as Valibot's (`object`, `array`,
//! `union`, `pipe`, ...), then call [`safe_parse`] or [`is`]. A [`SafeParse`] holds the output and
//! the [`Issue`]s in Valibot's order, with its default messages (`Invalid type: Expected number
//! but received "1"`), paths and nested union issues. `transform`, `check` and `raw_check` take
//! Rust closures.
//!
//! `lazy` takes a Rust closure that builds the schema for the input, which is how a recursive
//! schema refers to itself.
//!
//! A schema's custom message is fixed text ([`Schema::message`]) or a function of the issue
//! ([`Schema::message_with`]), as Valibot's `message` argument.
//!
//! Not mirrored: async schemas, the global and per-language message stores, `lang`, message
//! functions on actions (an action's custom message is fixed text), function defaults (a default is a value: values
//! have no identity here), and the `requirement` field of an issue. Object entry keys that name
//! `Object.prototype` members (`constructor`, `toString`, ...) or `__proto__` are not supported:
//! `key in input` sees only own properties, a string's or array's `length` and indexes, a typed
//! array's `length`, `byteLength` and indexes, and a `Map`'s or `Set`'s `size`. A `parseJson`
//! issue's `received` is not V8's `SyntaxError` text but `"SyntaxError"`. `minEntries` counts no keys of `null` or `undefined` where Valibot's
//! `Object.keys` throws (only reachable after a schema that lets them through as typed).

#![forbid(unsafe_code)]

mod issue;
mod run;
mod vocab;

use std::rc::Rc;

pub use issue::{Issue, IssueInfo, Origin, PathItem, stringify};
use js_value::JsValue;
pub use vocab::*;

/// A Valibot schema: built once, checked many times.
#[derive(Clone)]
pub struct Schema(Rc<Node>);

#[derive(Clone)]
struct Node {
    kind: Kind,
    message: Option<Message>,
}

/// A schema's custom message: fixed text, or a function of the issue it is written for.
#[derive(Clone)]
pub(crate) enum Message {
    Text(String),
    Func(MessageFn),
}

/// A message function: takes the issue with Valibot's default message and returns the text.
pub(crate) type MessageFn = Rc<dyn Fn(&Issue) -> String>;

#[derive(Clone, Copy, PartialEq, Eq)]
enum ObjectMode {
    Object,
    Strict,
    Loose,
}

#[derive(Clone)]
enum Kind {
    Object(ObjectMode, Vec<(String, Schema)>),
    Array(Schema),
    /// The items, and whether an extra item is an issue (`strictTuple`).
    Tuple(Vec<Schema>, bool),
    Union(Vec<Schema>),
    Variant(String, Vec<Schema>),
    Picklist(Vec<JsValue>),
    Literal(JsValue),
    Record(Schema, Schema),
    Number,
    String,
    Boolean,
    Unknown,
    Optional(Schema, Option<JsValue>),
    Nullable(Schema, Option<JsValue>),
    /// The first schema, then the rest of the pipe.
    Pipe(Schema, Vec<Item>),
    Lazy(Getter),
}

type Getter = Rc<dyn Fn(&JsValue) -> Schema>;

/// One step of a [`pipe`] after its first schema: an action or another schema.
#[derive(Clone)]
pub enum Item {
    Schema(Schema),
    Action(Action),
}

impl From<Schema> for Item {
    fn from(schema: Schema) -> Self {
        Item::Schema(schema)
    }
}

impl From<Action> for Item {
    fn from(action: Action) -> Self {
        Item::Action(action)
    }
}

/// A pipe action: a validation, a transformation or metadata.
#[derive(Clone)]
pub struct Action {
    kind: ActionKind,
    message: Option<Message>,
}

type Transform = Rc<dyn Fn(JsValue) -> JsValue>;
type Check = Rc<dyn Fn(&JsValue) -> bool>;
type RawCheck = Rc<dyn Fn(&Dataset) -> Vec<IssueInfo>>;

#[derive(Clone)]
enum ActionKind {
    MinValue(JsValue),
    MaxValue(JsValue),
    Finite,
    Integer,
    MinLength(f64),
    MaxLength(f64),
    MinEntries(f64),
    Length(f64),
    NonEmpty,
    Trim,
    Transform(Transform),
    Check(Check),
    RawCheck(RawCheck),
    ParseJson,
    Description,
}

/// What a schema run carries: Valibot's dataset.
#[derive(Clone, Debug, PartialEq)]
pub struct Dataset {
    pub typed: bool,
    pub value: JsValue,
    pub issues: Option<Vec<Issue>>,
    /// The error `safeParse` itself throws rather than returning, such as `min_entries` on
    /// `null`.
    pub thrown: Option<String>,
}

/// Valibot's `abortEarly` and `abortPipeEarly`; both off by default.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Config {
    pub abort_early: bool,
    pub abort_pipe_early: bool,
}

/// What [`safe_parse`] returns.
#[derive(Clone, Debug, PartialEq)]
pub struct SafeParse {
    pub typed: bool,
    pub success: bool,
    pub output: JsValue,
    pub issues: Option<Vec<Issue>>,
}

/// `v.safeParse(schema, input)`.
pub fn safe_parse(schema: &Schema, input: JsValue) -> SafeParse {
    safe_parse_with(schema, input, Config::default())
}

/// `v.safeParse(schema, input, config)`.
pub fn safe_parse_with(schema: &Schema, input: JsValue, config: Config) -> SafeParse {
    let dataset = schema.run(Dataset::of(input), config);
    SafeParse {
        typed: dataset.typed,
        success: dataset.issues.is_none(),
        output: dataset.value,
        issues: dataset.issues,
    }
}

/// `v.safeParse` with the errors it throws kept: `Err` is what TS would throw, such as
/// `min_entries` on `null`.
pub fn try_safe_parse(schema: &Schema, input: JsValue) -> Result<SafeParse, String> {
    let dataset = schema.run(Dataset::of(input), Config::default());
    if let Some(error) = dataset.thrown {
        return Err(error);
    }
    Ok(SafeParse {
        typed: dataset.typed,
        success: dataset.issues.is_none(),
        output: dataset.value,
        issues: dataset.issues,
    })
}

/// `v.is(schema, input)`: checks with `abortEarly`.
pub fn is(schema: &Schema, input: &JsValue) -> bool {
    let config = Config {
        abort_early: true,
        abort_pipe_early: false,
    };
    schema
        .run(Dataset::of(input.clone()), config)
        .issues
        .is_none()
}

impl Dataset {
    fn of(value: JsValue) -> Self {
        Dataset {
            typed: false,
            value,
            issues: None,
            thrown: None,
        }
    }
}

impl Schema {
    fn new(kind: Kind) -> Self {
        Schema(Rc::new(Node {
            kind,
            message: None,
        }))
    }

    /// The schema with a custom message, as Valibot's `message` argument.
    pub fn message(&self, text: &str) -> Self {
        let mut node = (*self.0).clone();
        node.message = Some(Message::Text(text.to_owned()));
        Schema(Rc::new(node))
    }

    /// The schema with a message function, as Valibot's `message` argument when it is a function:
    /// it gets the issue, with its default message, and returns the text.
    pub fn message_with(&self, message: impl Fn(&Issue) -> String + 'static) -> Self {
        let mut node = (*self.0).clone();
        node.message = Some(Message::Func(Rc::new(message)));
        Schema(Rc::new(node))
    }

    /// The schema whose properties a pipe copies: the pipe's first one.
    fn head(&self) -> &Schema {
        match &self.0.kind {
            Kind::Pipe(first, _) => first.head(),
            _ => self,
        }
    }

    /// Valibot's `type` property.
    pub fn type_name(&self) -> &'static str {
        match &self.head().0.kind {
            Kind::Object(ObjectMode::Object, _) => "object",
            Kind::Object(ObjectMode::Strict, _) => "strict_object",
            Kind::Object(ObjectMode::Loose, _) => "loose_object",
            Kind::Array(_) => "array",
            Kind::Tuple(_, false) => "tuple",
            Kind::Tuple(_, true) => "strict_tuple",
            Kind::Union(_) => "union",
            Kind::Variant(..) => "variant",
            Kind::Picklist(_) => "picklist",
            Kind::Literal(_) => "literal",
            Kind::Record(..) => "record",
            Kind::Number => "number",
            Kind::String => "string",
            Kind::Boolean => "boolean",
            Kind::Unknown => "unknown",
            Kind::Optional(..) => "optional",
            Kind::Nullable(..) => "nullable",
            Kind::Pipe(..) => "pipe",
            Kind::Lazy(_) => "lazy",
        }
    }

    /// Valibot's `expects` property.
    pub fn expects(&self) -> String {
        match &self.head().0.kind {
            Kind::Object(..) | Kind::Variant(..) | Kind::Record(..) => "Object".into(),
            Kind::Array(_) | Kind::Tuple(..) => "Array".into(),
            Kind::Union(options) => join_expects(options.iter().map(Schema::expects), "|"),
            Kind::Picklist(options) => join_expects(options.iter().map(stringify), "|"),
            Kind::Literal(value) => stringify(value),
            Kind::Number => "number".into(),
            Kind::String => "string".into(),
            Kind::Boolean => "boolean".into(),
            Kind::Unknown | Kind::Lazy(_) => "unknown".into(),
            Kind::Optional(wrapped, _) => format!("({} | undefined)", wrapped.expects()),
            Kind::Nullable(wrapped, _) => format!("({} | null)", wrapped.expects()),
            Kind::Pipe(first, _) => first.expects(),
        }
    }

    /// Valibot's `default` property: `optional` and `nullable` defaults, through a pipe.
    fn default_value(&self) -> Option<&JsValue> {
        match &self.head().0.kind {
            Kind::Optional(_, default) | Kind::Nullable(_, default) => default.as_ref(),
            _ => None,
        }
    }

    /// The entries of an object schema, through a pipe.
    fn entries(&self) -> &[(String, Schema)] {
        match &self.head().0.kind {
            Kind::Object(_, entries) => entries,
            _ => &[],
        }
    }
}

/// `_joinExpects`: distinct values, joined in parentheses when more than one, `never` for none.
fn join_expects(values: impl Iterator<Item = String>, separator: &str) -> String {
    let mut list: Vec<String> = Vec::new();
    for value in values {
        if !list.contains(&value) {
            list.push(value);
        }
    }
    match list.len() {
        0 => "never".into(),
        1 => list.remove(0),
        _ => format!("({})", list.join(&format!(" {separator} "))),
    }
}

fn entries(items: impl IntoIterator<Item = (&'static str, Schema)>) -> Vec<(String, Schema)> {
    items.into_iter().map(|(k, s)| (k.to_owned(), s)).collect()
}

/// `v.object({...})`: unknown keys are dropped.
pub fn object(items: impl IntoIterator<Item = (&'static str, Schema)>) -> Schema {
    Schema::new(Kind::Object(ObjectMode::Object, entries(items)))
}

/// `v.strictObject({...})`: an unknown key is an issue.
pub fn strict_object(items: impl IntoIterator<Item = (&'static str, Schema)>) -> Schema {
    Schema::new(Kind::Object(ObjectMode::Strict, entries(items)))
}

/// `v.looseObject({...})`: unknown keys are kept.
pub fn loose_object(items: impl IntoIterator<Item = (&'static str, Schema)>) -> Schema {
    Schema::new(Kind::Object(ObjectMode::Loose, entries(items)))
}

/// `v.array(item)`.
pub fn array(item: Schema) -> Schema {
    Schema::new(Kind::Array(item))
}

/// `v.tuple([...])`: extra items are dropped.
pub fn tuple(items: impl IntoIterator<Item = Schema>) -> Schema {
    Schema::new(Kind::Tuple(items.into_iter().collect(), false))
}

/// `v.strictTuple([...])`: an extra item is an issue.
pub fn strict_tuple(items: impl IntoIterator<Item = Schema>) -> Schema {
    Schema::new(Kind::Tuple(items.into_iter().collect(), true))
}

/// `v.union([...])`.
pub fn union(options: impl IntoIterator<Item = Schema>) -> Schema {
    Schema::new(Kind::Union(options.into_iter().collect()))
}

/// `v.variant(key, [...])`: every option is an object schema (or a nested variant) with `key`.
pub fn variant(key: &str, options: impl IntoIterator<Item = Schema>) -> Schema {
    Schema::new(Kind::Variant(key.to_owned(), options.into_iter().collect()))
}

/// `v.picklist([...])`.
pub fn picklist(options: impl IntoIterator<Item = JsValue>) -> Schema {
    Schema::new(Kind::Picklist(options.into_iter().collect()))
}

/// `v.picklist([...])` of strings.
pub fn picklist_str<'a>(options: impl IntoIterator<Item = &'a str>) -> Schema {
    picklist(options.into_iter().map(JsValue::string))
}

/// `v.literal(value)`.
pub fn literal(value: JsValue) -> Schema {
    Schema::new(Kind::Literal(value))
}

/// `v.record(key, value)`.
pub fn record(key: Schema, value: Schema) -> Schema {
    Schema::new(Kind::Record(key, value))
}

/// `v.number()`: NaN is not a number.
pub fn number() -> Schema {
    Schema::new(Kind::Number)
}

/// `v.string()`.
pub fn string() -> Schema {
    Schema::new(Kind::String)
}

/// `v.boolean()`.
pub fn boolean() -> Schema {
    Schema::new(Kind::Boolean)
}

/// `v.unknown()`.
pub fn unknown() -> Schema {
    Schema::new(Kind::Unknown)
}

fn some_default(default: JsValue) -> Option<JsValue> {
    (default != JsValue::Undefined).then_some(default)
}

/// `v.optional(wrapped)`.
pub fn optional(wrapped: Schema) -> Schema {
    Schema::new(Kind::Optional(wrapped, None))
}

/// `v.optional(wrapped, default)`; a function default is given as the value it returns.
pub fn optional_with(wrapped: Schema, default: JsValue) -> Schema {
    Schema::new(Kind::Optional(wrapped, some_default(default)))
}

/// `v.nullable(wrapped)`.
pub fn nullable(wrapped: Schema) -> Schema {
    Schema::new(Kind::Nullable(wrapped, None))
}

/// `v.nullable(wrapped, default)`.
pub fn nullable_with(wrapped: Schema, default: JsValue) -> Schema {
    Schema::new(Kind::Nullable(wrapped, some_default(default)))
}

/// `v.lazy(getter)`: the schema `getter` returns for the input, built on every run.
pub fn lazy(getter: impl Fn(&JsValue) -> Schema + 'static) -> Schema {
    Schema::new(Kind::Lazy(Rc::new(getter)))
}

/// `v.pipe(first, ...rest)`.
pub fn pipe(first: Schema, rest: impl IntoIterator<Item = Item>) -> Schema {
    Schema::new(Kind::Pipe(first, rest.into_iter().collect()))
}

impl Action {
    fn new(kind: ActionKind) -> Self {
        Action {
            kind,
            message: None,
        }
    }

    /// The action with a custom message, as Valibot's `message` argument.
    pub fn message(mut self, text: &str) -> Self {
        self.message = Some(Message::Text(text.to_owned()));
        self
    }
}

/// `v.minValue(requirement)`.
pub fn min_value(requirement: f64) -> Action {
    Action::new(ActionKind::MinValue(JsValue::Number(requirement)))
}

/// `v.maxValue(requirement)`.
pub fn max_value(requirement: f64) -> Action {
    Action::new(ActionKind::MaxValue(JsValue::Number(requirement)))
}

/// `v.finite()`.
pub fn finite() -> Action {
    Action::new(ActionKind::Finite)
}

/// `v.integer()`.
pub fn integer() -> Action {
    Action::new(ActionKind::Integer)
}

/// `v.minLength(requirement)`.
pub fn min_length(requirement: f64) -> Action {
    Action::new(ActionKind::MinLength(requirement))
}

/// `v.maxLength(requirement)`.
pub fn max_length(requirement: f64) -> Action {
    Action::new(ActionKind::MaxLength(requirement))
}

/// `v.minEntries(requirement)`: at least `requirement` own enumerable keys.
pub fn min_entries(requirement: f64) -> Action {
    Action::new(ActionKind::MinEntries(requirement))
}

/// `v.length(requirement)`.
pub fn length(requirement: f64) -> Action {
    Action::new(ActionKind::Length(requirement))
}

/// `v.nonEmpty()`.
pub fn non_empty() -> Action {
    Action::new(ActionKind::NonEmpty)
}

/// `v.trim()`.
pub fn trim() -> Action {
    Action::new(ActionKind::Trim)
}

/// `v.transform(operation)`.
pub fn transform(operation: impl Fn(JsValue) -> JsValue + 'static) -> Action {
    Action::new(ActionKind::Transform(Rc::new(operation)))
}

/// `v.check(requirement)`.
pub fn check(requirement: impl Fn(&JsValue) -> bool + 'static) -> Action {
    Action::new(ActionKind::Check(Rc::new(requirement)))
}

/// `v.rawCheck(action)`: the closure returns the issues it would `addIssue`, in order.
pub fn raw_check(action: impl Fn(&Dataset) -> Vec<IssueInfo> + 'static) -> Action {
    Action::new(ActionKind::RawCheck(Rc::new(action)))
}

/// `v.parseJson()`: `JSON.parse` of the string.
pub fn parse_json() -> Action {
    Action::new(ActionKind::ParseJson)
}

/// `v.description(text)`: metadata, skipped when checking.
pub fn description(_text: &str) -> Action {
    Action::new(ActionKind::Description)
}
