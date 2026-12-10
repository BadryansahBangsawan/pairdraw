//! Object keys are UTF-16 code units, as in JavaScript: a key holding a lone surrogate
//! (`JSON.parse('{"\\ud83d":1}')`) is kept, read and reported exactly. The Node fixtures in
//! `issues.rs` compare through lossy text, so these cases are checked here instead.

use js_value::{JsObject, JsValue};
use valibot::*;

const LONE: [u16; 1] = [0xd83d];

fn input(value: JsValue) -> JsValue {
    let mut object = JsObject::new();
    object.insert(&LONE[..], value);
    JsValue::Object(object)
}

#[test]
fn record_keeps_a_lone_surrogate_key() {
    let result = safe_parse(&record(string(), number()), input(JsValue::Number(1.0)));
    assert!(result.success);
    assert_eq!(result.output, input(JsValue::Number(1.0)));
}

#[test]
fn record_reports_a_lone_surrogate_key_in_its_path() {
    let result = safe_parse(&record(string(), number()), input(JsValue::string("x")));
    let issues = result.issues.unwrap_or_default();
    let path = issues
        .first()
        .and_then(|issue| issue.path.clone())
        .unwrap_or_default();
    assert_eq!(
        path.first().map(|item| item.key.clone()),
        Some(JsValue::String(LONE.to_vec()))
    );
    assert_eq!(
        path.first().map(|item| item.value.clone()),
        Some(JsValue::string("x"))
    );
}

#[test]
fn loose_object_keeps_a_lone_surrogate_key() {
    let result = safe_parse(&loose_object([]), input(JsValue::Number(2.0)));
    assert!(result.success);
    assert_eq!(result.output, input(JsValue::Number(2.0)));
}

#[test]
fn strict_object_reports_a_lone_surrogate_key() {
    let result = safe_parse(&strict_object([]), input(JsValue::Number(3.0)));
    let issues = result.issues.unwrap_or_default();
    assert_eq!(
        issues.first().map(|issue| issue.input.clone()),
        Some(JsValue::String(LONE.to_vec()))
    );
}
