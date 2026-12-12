//! Differential cases: each line carries an ESTree node, a language, options and the code esrap
//! 2.3.13 prints. Generated from the installed package by `rust/target/lanes/M1D-scratch/
//! esrap-corpus.mjs`; the same corpus is extended as visitors land.

use std::fs;

use esrap::{print, Language, Options, Quotes};
use serde_json::Value;

#[test]
fn matches_esrap_on_the_corpus() {
    let mut failures = Vec::new();
    let mut total = 0;
    let mut lines = Vec::new();
    for name in ["corpus.jsonl", "corpus-acorn.jsonl", "corpus-jsx.jsonl"] {
        let path = format!("{}/tests/{name}", env!("CARGO_MANIFEST_DIR"));
        let text = fs::read_to_string(path).expect("corpus");
        lines.extend(text.lines().map(str::to_owned).collect::<Vec<_>>());
    }
    for line in lines.iter().filter(|line| !line.trim().is_empty()) {
        let case: Value = serde_json::from_str(line).expect("case");
        let language = match case["language"].as_str() {
            Some("tsx") => Language::Tsx,
            _ => Language::Ts,
        };
        let options = Options {
            indent: case["options"]["indent"]
                .as_str()
                .unwrap_or("\t")
                .to_string(),
            quotes: match case["options"]["quotes"].as_str() {
                Some("double") => Quotes::Double,
                _ => Quotes::Single,
            },
        };
        let expected = case["expected"].as_str().unwrap_or_default();
        total += 1;
        match print(&case["node"], language, &options) {
            Ok(code) if code == expected => {}
            Ok(code) => failures.push(format!(
                "case {total}\nexpected {:?}\ngot      {:?}",
                expected, code
            )),
            Err(error) => failures.push(format!(
                "case {total} threw {error:?}\nexpected {expected:?}"
            )),
        }
    }
    assert!(
        failures.is_empty(),
        "{} of {total} differ:\n{}",
        failures.len(),
        failures.join("\n")
    );
}
