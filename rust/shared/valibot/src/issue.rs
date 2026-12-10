//! Valibot's issues: `_stringify` and `_addIssue`.

use js_value::JsValue;

use crate::{Dataset, Message};

/// Whether a path item points at a key or at its value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Origin {
    Key,
    Value,
}

/// One step of an issue's path.
#[derive(Clone, Debug, PartialEq)]
pub struct PathItem {
    /// `"object"` or `"array"`.
    pub type_: &'static str,
    pub origin: Origin,
    pub input: JsValue,
    /// A string for object keys, a number for array indexes.
    pub key: JsValue,
    pub value: JsValue,
}

/// One Valibot issue.
#[derive(Clone, Debug, PartialEq)]
pub struct Issue {
    /// `"schema"`, `"validation"` or `"transformation"`.
    pub kind: &'static str,
    /// The schema's or action's `type`, such as `"number"` or `"min_value"`.
    pub type_: &'static str,
    pub input: JsValue,
    pub expected: Option<String>,
    pub received: String,
    pub message: String,
    pub path: Option<Vec<PathItem>>,
    /// A union's issues from its options.
    pub issues: Option<Vec<Issue>>,
}

/// What `addIssue` takes in a `rawCheck`; each field overrides Valibot's default.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct IssueInfo {
    pub label: Option<String>,
    pub input: Option<JsValue>,
    pub expected: Option<String>,
    pub received: Option<String>,
    pub message: Option<String>,
    pub path: Option<Vec<PathItem>>,
}

/// `_stringify`: a string in quotes, a number, bigint or boolean as text, an object as its
/// constructor's name, and `typeof` otherwise.
pub fn stringify(input: &JsValue) -> String {
    match input {
        JsValue::String(s) => format!("\"{}\"", String::from_utf16_lossy(s)),
        JsValue::Number(n) => js_json::number_to_string(*n),
        JsValue::BigInt(digits) => digits.clone(),
        JsValue::Bool(b) => b.to_string(),
        JsValue::Null => "null".into(),
        JsValue::Undefined => "undefined".into(),
        JsValue::Object(_) => "Object".into(),
        JsValue::Array(_) => "Array".into(),
        JsValue::Map(_) => "Map".into(),
        JsValue::Set(_) => "Set".into(),
        JsValue::Bytes(_) => "Uint8Array".into(),
        JsValue::Buffer(_) => "Buffer".into(),
        JsValue::Date(_) => "Date".into(),
    }
}

/// The parts of a schema or action `_addIssue` reads.
pub(crate) struct Context<'a> {
    pub kind: &'static str,
    pub type_: &'static str,
    pub expects: Option<String>,
    pub message: Option<&'a Message>,
}

/// `_addIssue(context, label, dataset, config, other)`.
pub(crate) fn add_issue(context: &Context, label: &str, dataset: &mut Dataset, other: IssueInfo) {
    add_issue_with(context, label, dataset, other, None);
}

/// `_addIssue` with a union's nested issues, which a message function sees.
pub(crate) fn add_issue_with(
    context: &Context,
    label: &str,
    dataset: &mut Dataset,
    other: IssueInfo,
    issues: Option<Vec<Issue>>,
) {
    let input = other.input.unwrap_or_else(|| dataset.value.clone());
    let expected = other.expected.or_else(|| context.expects.clone());
    let received = other.received.unwrap_or_else(|| stringify(&input));
    let message = match expected.as_deref() {
        Some(e) if !e.is_empty() => {
            format!("Invalid {label}: Expected {e} but received {received}")
        }
        _ => format!("Invalid {label}: Received {received}"),
    };
    let mut issue = Issue {
        kind: context.kind,
        type_: context.type_,
        input,
        expected,
        received,
        message,
        path: other.path,
        issues,
    };
    match (other.message, context.message) {
        (Some(text), _) => issue.message = text,
        (None, Some(Message::Text(text))) => issue.message = text.clone(),
        (None, Some(Message::Func(message))) => issue.message = message(&issue),
        (None, None) => {}
    }
    if context.kind == "schema" {
        dataset.typed = false;
    }
    dataset.issues.get_or_insert_with(Vec::new).push(issue);
}
