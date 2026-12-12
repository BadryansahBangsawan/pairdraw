//! Golden TS ASTs from `@sveltejs/acorn-typescript` 1.0.13 on acorn 8.18.0
//! (`rust/target/lanes/M1D-scratch/ts-ast.mjs`).

use std::fs;

use acorn::parser::parse_module;
use serde_json::Value;

fn canonical(value: &Value) -> Value {
    match value {
        Value::Number(number) => {
            let n = number.as_f64().unwrap_or(f64::NAN);
            if n.fract() == 0.0
                && n.abs() < 9_007_199_254_740_992.0
                && !(n == 0.0 && n.is_sign_negative())
            {
                Value::from(n as i64)
            } else {
                value.clone()
            }
        }
        Value::Array(items) => Value::Array(items.iter().map(canonical).collect()),
        Value::Object(object) => Value::Object(
            object
                .iter()
                .map(|(k, v)| (k.clone(), canonical(v)))
                .collect(),
        ),
        other => other.clone(),
    }
}

fn first_difference(actual: &Value, expected: &Value, path: &str) -> String {
    match (actual, expected) {
        (Value::Object(a), Value::Object(e)) => {
            for (key, value) in e {
                match a.get(key) {
                    Some(actual_value) => {
                        let result =
                            first_difference(actual_value, value, &format!("{path}.{key}"));
                        if !result.is_empty() {
                            return result;
                        }
                    }
                    None => return format!("{path}.{key}: missing, expected {value}"),
                }
            }
            for key in a.keys() {
                if !e.contains_key(key) {
                    return format!("{path}.{key}: unexpected {}", a[key]);
                }
            }
            String::new()
        }
        (Value::Array(a), Value::Array(e)) => {
            if a.len() != e.len() {
                return format!("{path}: length {} vs {}", a.len(), e.len());
            }
            for (index, (a, e)) in a.iter().zip(e.iter()).enumerate() {
                let result = first_difference(a, e, &format!("{path}[{index}]"));
                if !result.is_empty() {
                    return result;
                }
            }
            String::new()
        }
        _ => {
            if actual == expected {
                String::new()
            } else {
                format!("{path}: got {actual}, expected {expected}")
            }
        }
    }
}

#[test]
fn matches_acorn_typescript_ast() {
    let mut text = fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/ts-ast-golden.jsonl"
    ))
    .expect("golden");
    text.push_str(
        &fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/ts-files-golden.jsonl"
        ))
        .expect("files golden"),
    );
    let mut failures = Vec::new();
    let mut total = 0;
    for line in text.lines().filter(|line| !line.trim().is_empty()) {
        let case: Value = serde_json::from_str(line).expect("case");
        let source = case["text"].as_str().unwrap_or("");
        let label = case["name"].as_str().unwrap_or(source);
        total += 1;
        match parse_module(source) {
            Ok(ast) => {
                let Some(expected) = case.get("ok") else {
                    failures.push(format!("{label}: acorn-typescript threw, rust parsed"));
                    continue;
                };
                let actual = canonical(&ast);
                let expected = canonical(expected);
                if actual != expected {
                    failures.push(format!(
                        "{label}: {}",
                        first_difference(&actual, &expected, "$")
                    ));
                }
            }
            Err(error) => {
                let Some(expected) = case.get("error").and_then(Value::as_str) else {
                    failures.push(format!("{label}: rust threw {error:?}"));
                    continue;
                };
                if error != expected {
                    failures.push(format!("{label}: expected {expected:?}, got {error:?}"));
                }
            }
        }
    }
    assert!(
        failures.is_empty(),
        "{} of {total} differ:\n{}",
        failures.len(),
        failures.join("\n")
    );
}
