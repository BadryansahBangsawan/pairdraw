//! The pure helpers of `packages/core/src/prototype/` that the napi unit could not bridge on
//! their own, as named `fn` ops over JavaScript values: `sameReaction` on
//! [`js_value::JsValue`] equality, `dissolveEasing` on the ported easing, and `evaluateVariable`
//! (`variables.ts`), whose alias resolver crosses as a callback.
//!
//! Ops are `(name, args) -> Result<JsValue, String>`; `None` means the op is not one of these.

use js_value::JsValue;

use crate::port::proto::{ease, is_equal, omit_id};
use crate::port::rt::{self, R, V};

/// A resolved variable value at play time (`variables.ts:5`).
pub type ResolvedValue = JsValue;

/// `evaluateVariable(value, resolveAlias)`'s outcome (`variables.ts:9`): the value, or why not.
#[derive(Clone, Debug, PartialEq)]
pub enum Evaluation {
    Ok(ResolvedValue),
    Refused(String),
}

fn is_color(value: &ResolvedValue) -> bool {
    match value {
        JsValue::Object(o) => o.get("r").is_some(),
        _ => false,
    }
}

fn member<'a>(value: &'a ResolvedValue, key: &str) -> Option<&'a ResolvedValue> {
    match value {
        JsValue::Object(o) => o.get(key),
        _ => None,
    }
}

/// `number(value, key)`, an absent member read as undefined.
fn number_of(value: &ResolvedValue, key: &str) -> f64 {
    match member(value, key) {
        Some(v) => rt::n(v).unwrap_or(f64::NAN),
        None => f64::NAN,
    }
}

fn equal(a: &ResolvedValue, b: &ResolvedValue) -> bool {
    if is_color(a) && is_color(b) {
        return ["r", "g", "b", "a"]
            .iter()
            .all(|key| number_of(a, key) == number_of(b, key));
    }
    is_equal(a, b)
}

/// `stringOf(value)`: the value as text, or null for a colour.
fn string_of(value: &ResolvedValue) -> Option<String> {
    match value {
        JsValue::String(s) => Some(String::from_utf16_lossy(s)),
        JsValue::Number(n) => Some(js_json::number_to_string(*n)),
        JsValue::Bool(b) => Some(b.to_string()),
        _ => None,
    }
}

/// `typeof value === 'number'` for every value, else the function's error.
fn numbers(fn_name: &str, values: &[&ResolvedValue]) -> Result<Vec<f64>, String> {
    let mut out = Vec::with_capacity(values.len());
    for value in values {
        match value {
            JsValue::Number(n) => out.push(*n),
            _ => return Err(format!("{fn_name} needs numbers")),
        }
    }
    Ok(out)
}

/// `typeof value === 'boolean'` for every value, else the function's error.
fn booleans(fn_name: &str, values: &[&ResolvedValue]) -> Result<Vec<bool>, String> {
    let mut out = Vec::with_capacity(values.len());
    for value in values {
        match value {
            JsValue::Bool(b) => out.push(*b),
            _ => return Err(format!("{fn_name} needs booleans")),
        }
    }
    Ok(out)
}

fn arithmetic(fn_name: &str, values: &[&ResolvedValue]) -> R<Evaluation> {
    let refuse = |reason: String| Ok(Evaluation::Refused(reason));
    if values.len() < 2 {
        return refuse(format!("{fn_name} needs two values"));
    }
    let (left, right) = (values[0], values[1]);
    let is_text = |v: &ResolvedValue| matches!(v, JsValue::String(_));
    if fn_name == "ADDITION" && (is_text(left) || is_text(right)) {
        return match (string_of(left), string_of(right)) {
            (Some(a), Some(b)) => Ok(Evaluation::Ok(JsValue::string(&format!("{a}{b}")))),
            _ => refuse("ADDITION cannot join a colour".to_owned()),
        };
    }
    let operands = match numbers(fn_name, &[left, right]) {
        Ok(n) => n,
        Err(reason) => return refuse(reason),
    };
    let (a, b) = (operands[0], operands[1]);
    let value = match fn_name {
        "ADDITION" => a + b,
        "SUBTRACTION" => a - b,
        "MULTIPLY" => a * b,
        _ => {
            if b == 0.0 {
                return refuse("DIVIDE by zero".to_owned());
            }
            a / b
        }
    };
    Ok(Evaluation::Ok(JsValue::Number(value)))
}

fn comparison(fn_name: &str, values: &[&ResolvedValue]) -> R<Evaluation> {
    let refuse = |reason: String| Ok(Evaluation::Refused(reason));
    if values.len() < 2 {
        return refuse(format!("{fn_name} needs two values"));
    }
    let (left, right) = (values[0], values[1]);
    if fn_name == "EQUALS" {
        return Ok(Evaluation::Ok(JsValue::Bool(equal(left, right))));
    }
    if fn_name == "NOT_EQUAL" {
        return Ok(Evaluation::Ok(JsValue::Bool(!equal(left, right))));
    }
    let operands = match numbers(fn_name, &[left, right]) {
        Ok(n) => n,
        Err(reason) => return refuse(reason),
    };
    let (a, b) = (operands[0], operands[1]);
    let value = match fn_name {
        "LESS_THAN" => a < b,
        "LESS_THAN_OR_EQUAL" => a <= b,
        "GREATER_THAN" => a > b,
        _ => a >= b,
    };
    Ok(Evaluation::Ok(JsValue::Bool(value)))
}

fn not(values: &[&ResolvedValue]) -> R<Evaluation> {
    let operands = match booleans("NOT", values) {
        Ok(b) => b,
        Err(reason) => return Ok(Evaluation::Refused(reason)),
    };
    match operands.first() {
        Some(first) => Ok(Evaluation::Ok(JsValue::Bool(!first))),
        None => Ok(Evaluation::Refused("NOT needs a value".to_owned())),
    }
}

fn conversion(fn_name: &str, values: &[&ResolvedValue]) -> R<Evaluation> {
    let refuse = |reason: String| Ok(Evaluation::Refused(reason));
    let Some(first) = values.first() else {
        return refuse(format!("{fn_name} needs a value"));
    };
    if fn_name == "IS_TRUTHY" {
        return Ok(Evaluation::Ok(JsValue::Bool(rt::truthy(first))));
    }
    if fn_name == "STRINGIFY" {
        return match string_of(first) {
            Some(text) => Ok(Evaluation::Ok(JsValue::string(&text))),
            None => refuse("STRINGIFY cannot write a colour as text".to_owned()),
        };
    }
    if fn_name == "NEGATE" {
        return match numbers(fn_name, &[first]) {
            Ok(n) => Ok(Evaluation::Ok(JsValue::Number(-n[0]))),
            Err(reason) => refuse(reason),
        };
    }
    if !is_color(first) || values.len() < 2 {
        return refuse("COMPOSE_COLOR needs a colour and an opacity".to_owned());
    }
    let opacity = match numbers(fn_name, &[values[1]]) {
        Ok(n) => n[0],
        Err(reason) => return refuse(reason),
    };
    let mut composed = match first {
        JsValue::Object(o) => o.clone(),
        _ => js_value::JsObject::new(),
    };
    composed.insert("a", JsValue::Number(opacity / 100.0));
    Ok(Evaluation::Ok(JsValue::Object(composed)))
}

fn evaluate_function(fn_name: &str, values: &[&ResolvedValue]) -> R<Evaluation> {
    match fn_name {
        "ADDITION" | "SUBTRACTION" | "MULTIPLY" | "DIVIDE" => arithmetic(fn_name, values),
        "EQUALS"
        | "NOT_EQUAL"
        | "LESS_THAN"
        | "LESS_THAN_OR_EQUAL"
        | "GREATER_THAN"
        | "GREATER_THAN_OR_EQUAL" => comparison(fn_name, values),
        "NOT" => not(values),
        "IS_TRUTHY" | "STRINGIFY" | "NEGATE" | "COMPOSE_COLOR" => conversion(fn_name, values),
        _ => Ok(Evaluation::Refused(format!(
            "Unsupported expression function {fn_name}"
        ))),
    }
}

/// `evaluateLazily(fn, args, resolveAlias)` (`variables.ts:124`).
fn evaluate_lazily(
    fn_name: &str,
    args: &[V],
    resolve_alias: &mut dyn FnMut(&str) -> Option<ResolvedValue>,
) -> R<Evaluation> {
    if fn_name == "TERNARY" {
        if args.len() < 3 {
            return Ok(Evaluation::Refused("TERNARY needs three values".to_owned()));
        }
        let condition = evaluate(args.first().unwrap_or(&V::Undefined), resolve_alias)?;
        let Evaluation::Ok(value) = condition else {
            return Ok(condition);
        };
        return match value {
            JsValue::Bool(true) => evaluate(args.get(1).unwrap_or(&V::Undefined), resolve_alias),
            JsValue::Bool(false) => evaluate(args.get(2).unwrap_or(&V::Undefined), resolve_alias),
            _ => Ok(Evaluation::Refused("TERNARY needs booleans".to_owned())),
        };
    }
    for argument in args {
        let result = evaluate(argument, resolve_alias)?;
        let Evaluation::Ok(value) = result else {
            return Ok(result);
        };
        let JsValue::Bool(flag) = value else {
            return Ok(Evaluation::Refused(format!("{fn_name} needs booleans")));
        };
        if flag == (fn_name == "OR") {
            return Ok(Evaluation::Ok(JsValue::Bool(flag)));
        }
    }
    Ok(Evaluation::Ok(JsValue::Bool(fn_name == "AND")))
}

/// `evaluateVariable(value, resolveAlias)` (`variables.ts:170`).
pub fn evaluate(
    value: &V,
    resolve_alias: &mut dyn FnMut(&str) -> Option<ResolvedValue>,
) -> R<Evaluation> {
    let kind = rt::get(value, "kind")?;
    let tag = match &kind {
        V::String(units) => String::from_utf16_lossy(units),
        _ => String::new(),
    };
    if tag == "alias" {
        let id = rt::get(value, "variableId")?;
        let id = match &id {
            V::String(units) => String::from_utf16_lossy(units),
            _ => String::new(),
        };
        return Ok(match resolve_alias(&id) {
            Some(resolved) => Evaluation::Ok(resolved),
            None => Evaluation::Refused(format!("Variable {id} has no value here")),
        });
    }
    if tag != "expression" {
        // `value.value`: a member missing from the object reads as undefined.
        if rt::get(value, "value").is_err() {
            return Ok(Evaluation::Ok(JsValue::Undefined));
        }
        return Ok(Evaluation::Ok(match rt::get(value, "value")? {
            V::Bool(b) => JsValue::Bool(b),
            V::Number(n) => JsValue::Number(n),
            V::String(s) => JsValue::String(s),
            V::Null => JsValue::Null,
            V::Undefined => JsValue::Undefined,
            other => js_value::from_marker_json(&js_value::to_marker_json(&other))
                .unwrap_or(JsValue::Undefined),
        }));
    }
    let fn_value = rt::get(value, "fn")?;
    let fn_name = match &fn_value {
        V::String(units) => String::from_utf16_lossy(units),
        _ => String::new(),
    };
    let args = match rt::get(value, "args")? {
        V::Array(items) => items,
        _ => Vec::new(),
    };
    if matches!(fn_name.as_str(), "TERNARY" | "AND" | "OR") {
        return evaluate_lazily(&fn_name, &args, resolve_alias);
    }
    let mut evaluated: Vec<ResolvedValue> = Vec::with_capacity(args.len());
    for argument in &args {
        match evaluate(argument, resolve_alias)? {
            Evaluation::Ok(value) => evaluated.push(value),
            refused => return Ok(refused),
        }
    }
    let refs: Vec<&ResolvedValue> = evaluated.iter().collect();
    evaluate_function(&fn_name, &refs)
}

/// `sameReaction(a, b)` without the id: `isEqual(omit(a, ['id']), omit(b, ['id']))`.
pub fn same_reaction(a: &V, b: &V) -> bool {
    is_equal(&omit_id(a), &omit_id(b))
}

/// `dissolveEasing(progress)`: `easingAt('EASE_OUT', progress)`.
pub fn dissolve_easing(progress: f64) -> R<f64> {
    let ease_out = V::string("EASE_OUT");
    ease(&ease_out, progress, &V::Object(js_value::JsObject::new()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn eval(text: &str) -> Evaluation {
        let value: V = rt::from_wire(&serde_json::from_str(text).unwrap()).unwrap();
        evaluate(&value, &mut |_| None).unwrap()
    }

    #[test]
    fn adds_numbers_and_joins_text() {
        assert_eq!(
            eval(
                r#"{"kind":"expression","fn":"ADDITION","args":[{"kind":"number","value":2},{"kind":"number","value":3}]}"#
            ),
            Evaluation::Ok(JsValue::Number(5.0))
        );
        assert_eq!(
            eval(
                r#"{"kind":"expression","fn":"ADDITION","args":[{"kind":"string","value":"a"},{"kind":"number","value":3}]}"#
            ),
            Evaluation::Ok(JsValue::string("a3"))
        );
    }

    #[test]
    fn ternary_evaluates_only_its_taken_branch() {
        assert_eq!(
            eval(
                r#"{"kind":"expression","fn":"TERNARY","args":[{"kind":"boolean","value":false},{"kind":"expression","fn":"DIVIDE","args":[{"kind":"number","value":1},{"kind":"number","value":0}]},{"kind":"number","value":7}]}"#
            ),
            Evaluation::Ok(JsValue::Number(7.0))
        );
    }

    #[test]
    fn divides_by_zero_as_a_refusal() {
        assert_eq!(
            eval(
                r#"{"kind":"expression","fn":"DIVIDE","args":[{"kind":"number","value":1},{"kind":"number","value":0}]}"#
            ),
            Evaluation::Refused("DIVIDE by zero".to_owned())
        );
    }

    #[test]
    fn an_alias_without_a_value_is_refused() {
        assert_eq!(
            eval(r#"{"kind":"alias","variableId":"v"}"#),
            Evaluation::Refused("Variable v has no value here".to_owned())
        );
    }
}
