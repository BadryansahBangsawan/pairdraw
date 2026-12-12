//! Golden tokenizer cases from acorn 8.18.0's `tokenizer` (`rust/target/lanes/M1D-scratch/
//! acorn-tokens.mjs`): hand snippets plus real export/emit sources, with acorn's own token
//! labels, values, offsets and error messages.

use std::fs;

use acorn::lexer::{tokenize, Value};
use acorn::token::Type;
use serde_json::{json, Map, Value as Json};

fn token_json(token: &acorn::lexer::Token) -> Json {
    let mut object = Map::new();
    object.insert("kind".into(), Json::String(token.kind.label().to_string()));
    object.insert("value".into(), value_json(&token.value));
    object.insert("start".into(), json!(token.start));
    object.insert("end".into(), json!(token.end));
    Json::Object(object)
}

fn value_json(value: &Value) -> Json {
    match value {
        Value::None => Json::Null,
        Value::Num(number) => {
            if number.is_finite() {
                if number.fract() == 0.0 && number.abs() < 9_007_199_254_740_992.0 {
                    json!(*number as i64)
                } else {
                    json!(number)
                }
            } else if number.is_nan() {
                json!({"$num": "NaN"})
            } else {
                json!({"$num": if *number > 0.0 { "Infinity" } else { "-Infinity" }})
            }
        }
        Value::BigInt(text) => json!({"$bigint": text}),
        Value::Str(text) | Value::Word(text) => Json::String(String::from_utf16_lossy(text)),
        Value::Op(text) => Json::String(String::from_utf16_lossy(text)),
        Value::Regex { pattern, flags } => json!({
            "pattern": String::from_utf16_lossy(pattern),
            "flags": String::from_utf16_lossy(flags),
            "value": {},
        }),
    }
}

#[test]
fn matches_acorn_tokens() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/tokens-golden.jsonl");
    let text = fs::read_to_string(path).expect("golden");
    let mut failures = Vec::new();
    let mut total = 0;
    for line in text.lines().filter(|line| !line.trim().is_empty()) {
        let case: Json = serde_json::from_str(line).expect("case");
        let name = case["name"].as_str().unwrap_or("?");
        let source = case["text"].as_str().unwrap_or("");
        total += 1;
        match tokenize(source) {
            Ok(tokens) => {
                let Some(expected) = case.get("ok").and_then(Json::as_array) else {
                    failures.push(format!(
                        "{name}: acorn threw, rust returned {} tokens",
                        tokens.len()
                    ));
                    continue;
                };
                let actual: Vec<Json> = tokens.iter().map(token_json).collect();
                if &actual != expected {
                    let mut detail = String::new();
                    for (index, (a, b)) in actual.iter().zip(expected.iter()).enumerate() {
                        if a != b {
                            detail = format!("token {index}: expected {b}, got {a}");
                            break;
                        }
                    }
                    if detail.is_empty() {
                        detail = format!("lengths {} vs {}", actual.len(), expected.len());
                    }
                    failures.push(format!("{name}: {detail}"));
                }
            }
            Err(error) => {
                let Some(expected) = case.get("error").and_then(Json::as_str) else {
                    failures.push(format!("{name}: rust threw {error:?}"));
                    continue;
                };
                if error != expected {
                    failures.push(format!(
                        "{name}: expected error {expected:?}, got {error:?}"
                    ));
                }
            }
        }
    }
    assert!(
        failures.is_empty(),
        "{} of {total} differ:\n{:#?}",
        failures.len(),
        failures
    );
}

#[test]
fn eof_is_the_last_token() {
    let tokens = tokenize("").expect("tokens");
    assert_eq!(tokens.last().map(|token| token.kind), Some(Type::Eof));
}
