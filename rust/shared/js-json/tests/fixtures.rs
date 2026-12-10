//! Checks the crate against V8's own answers, stored as fixtures from Node (see `src/lib.rs`).

use js_json::{Json, number_to_string, parse, stringify};
use serde_json::Value;

fn fixture(name: &str) -> Value {
    let path = format!("{}/tests/fixtures/{name}", env!("CARGO_MANIFEST_DIR"));
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("{path}: {e}"))
}

fn units(v: &Value) -> Vec<u16> {
    let items = v.as_array().expect("an array of code units");
    items
        .iter()
        .map(|u| u16::try_from(u.as_u64().expect("a code unit")).expect("a code unit"))
        .collect()
}

#[test]
fn parse_then_stringify_matches_node() {
    let cases = fixture("parse.json");
    let cases = cases.as_array().expect("an array of cases");
    assert!(cases.len() > 1000);
    for case in cases {
        let text = units(&case["text"]);
        let expected = (!case["result"].is_null()).then(|| units(&case["result"]));
        let got = parse(&text).map(|value| stringify(&value));
        assert_eq!(
            got.as_deref().map(String::from_utf16_lossy),
            expected.as_deref().map(String::from_utf16_lossy),
            "JSON.parse({:?})",
            String::from_utf16_lossy(&text)
        );
        assert_eq!(got, expected);
    }
}

#[test]
fn numbers_print_as_node() {
    let cases = fixture("numbers.json");
    let cases = cases.as_array().expect("an array of cases");
    assert!(cases.len() > 6000);
    for case in cases {
        let half = |i: usize| case[i].as_u64().expect("a 32-bit half");
        let x = f64::from_bits((half(0) << 32) | half(1));
        assert_eq!(
            number_to_string(x),
            case[2].as_str().expect("a string"),
            "{x:e}"
        );
    }
}

#[test]
fn nests_a_million_levels_as_v8_does() {
    let depth = 1_000_000;
    let text: Vec<u16> = std::iter::repeat_n(u16::from(b'['), depth)
        .chain(std::iter::repeat_n(u16::from(b']'), depth))
        .collect();
    let value = parse(&text).expect("V8 parses it");
    assert_eq!(stringify(&value), text);
    let mut unclosed = text.clone();
    unclosed.pop();
    assert_eq!(parse(&unclosed), None);
    drop(value);
    assert!(matches!(parse(&[0x30]), Some(Json::Num(n)) if n == 0.0));
}
