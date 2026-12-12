//! Differential fuzz for `parseJSXAttributes`: every source in the fixture, checked against the
//! result the TS function gave for it (each attribute's name and source, or the error text).
//!
//! The fixture is written by `rust/target/lanes/M1E-scratch/gen-attributes-fuzz.mjs`, which draws
//! 6000 sources from the grammar's hard corners (identifiers with `-`/`:`/Unicode, string,
//! expression and bare values, nested braces and elements, unbalanced braces and quotes, spreads,
//! comments, NBSP and other whitespace, `=` runs) and records `parseJSXAttributes`'s answer. The
//! port runs the pinned real Lezer parser, so recovery matches by construction; this test keeps
//! it that way across the wrapper and the wire.

use design_jsx::attributes::parse_jsx_attributes;
use serde_json::Value;

#[test]
fn matches_every_fuzzed_source() {
    let text = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/jsx-attributes-fuzz.jsonl"
    ))
    .expect("the fixture");
    let mut mismatches = 0usize;
    let mut by_kind: std::collections::BTreeMap<String, usize> = std::collections::BTreeMap::new();
    let mut first: Vec<String> = Vec::new();
    let mut total = 0usize;
    for line in text.lines() {
        let case: Value = serde_json::from_str(line).expect("a case");
        let source = case["source"].as_str().expect("a source");
        let got =
            parse_jsx_attributes(&source.encode_utf16().collect::<Vec<_>>()).map(|attributes| {
                attributes
                    .into_iter()
                    .map(|attribute| {
                        (
                            String::from_utf16_lossy(&attribute.name),
                            String::from_utf16_lossy(&attribute.source),
                        )
                    })
                    .collect::<Vec<(String, String)>>()
            });
        total += 1;
        let problem = if let Some(expected) = case.get("error").and_then(Value::as_str) {
            (got.as_ref().err().map(String::as_str) != Some(expected))
                .then(|| format!("{source:?}: expected error {expected:?}, got {got:?}"))
        } else {
            let want: Vec<(String, String)> = case["ok"]
                .as_array()
                .expect("an attribute list")
                .iter()
                .map(|attribute| {
                    (
                        attribute["name"].as_str().unwrap_or_default().to_owned(),
                        attribute["source"].as_str().unwrap_or_default().to_owned(),
                    )
                })
                .collect();
            match &got {
                Ok(ours) if *ours == want => None,
                other => Some(format!("{source:?}: expected {want:?}, got {other:?}")),
            }
        };
        if let Some(problem) = problem {
            mismatches += 1;
            let kind = case["kind"].as_str().unwrap_or("?").to_owned();
            *by_kind.entry(kind).or_default() += 1;
            if first.len() < 12 {
                first.push(problem);
            }
        }
    }
    assert!(
        mismatches == 0,
        "{mismatches} of {total} fuzzed sources differ: {by_kind:?}\n{}",
        first.join("\n")
    );
}
