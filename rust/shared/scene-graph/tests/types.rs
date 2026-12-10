//! The generated node types against the TS side (`rust/parity/scene-graph/types/`): every dumped
//! fixture node decodes and encodes back to its exact canonical text, and every generated partial
//! or whole node in `ill-typed.json` gets the TS checker's verdict, error string for error string.

use std::fs;
use std::path::{Path, PathBuf};

use js_json::Json;
use scene_graph::types::{decode_node, decode_node_patch, encode_node, encode_node_patch};

fn types_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../parity/scene-graph/types")
}

fn read_json(path: &Path) -> Json {
    let text = fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let units: Vec<u16> = text.encode_utf16().collect();
    js_json::parse(&units).unwrap_or_else(|| panic!("{} is not JSON", path.display()))
}

fn text(json: &Json) -> String {
    match json {
        Json::Str(s) => String::from_utf16_lossy(s),
        other => panic!("expected a string, got {other:?}"),
    }
}

#[test]
fn fixture_nodes_round_trip() {
    let mut files: Vec<PathBuf> = fs::read_dir(types_dir().join("fixtures"))
        .expect("fixtures folder")
        .map(|e| e.expect("entry").path())
        .filter(|p| p.extension().is_some_and(|x| x == "json"))
        .collect();
    files.sort();
    assert!(!files.is_empty(), "no fixture dumps");
    let mut nodes = 0;
    for file in &files {
        let dump = read_json(file);
        let Json::Arr(texts) = &dump else {
            panic!("{} is not an array", file.display())
        };
        for (i, json) in texts.iter().enumerate() {
            let canonical = text(json);
            nodes += 1;
            let node = decode_node(&canonical)
                .unwrap_or_else(|e| panic!("{} node {i}: {e}", file.display()));
            assert_eq!(
                encode_node(&node),
                canonical,
                "{} node {i} does not encode back",
                file.display()
            );
        }
    }
    eprintln!("{nodes} fixture nodes round-trip");
    assert!(nodes > 1000);
}

#[test]
fn ill_typed_entries_match_the_ts_checker() {
    let table = read_json(&types_dir().join("ill-typed.json"));
    let Some(Json::Arr(entries)) = table.get("entries") else {
        panic!("ill-typed.json has no entries")
    };
    let (mut errors, mut valid) = (0, 0);
    for (i, entry) in entries.iter().enumerate() {
        let mode = entry.get("mode").map(text).unwrap_or_default();
        let input = entry.get("input").map(text).unwrap_or_default();
        let expected = match entry.get("error") {
            Some(Json::Str(s)) => Some(String::from_utf16_lossy(s)),
            _ => None,
        };
        let actual = if mode == "fields" {
            decode_node_patch(&input).map(|p| encode_node_patch(&p))
        } else {
            decode_node(&input).map(|n| encode_node(&n))
        };
        match (expected, actual) {
            (Some(want), Err(got)) => {
                assert_eq!(got, want, "entry {i}: {input}");
                errors += 1;
            }
            (None, Ok(encoded)) => {
                let canonical = entry.get("canonical").map(text).unwrap_or_default();
                assert_eq!(encoded, canonical, "entry {i}: {input}");
                valid += 1;
            }
            (want, got) => panic!("entry {i}: TS {want:?}, Rust {got:?}: {input}"),
        }
    }
    assert!(
        errors >= 300 && valid >= 100,
        "{errors} errors, {valid} valid"
    );
}
