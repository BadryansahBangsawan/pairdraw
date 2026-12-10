//! Checks the crate against V8's own answers, stored as fixtures from Node (see `src/lib.rs`).

use js_object::{OBJECT_PROTOTYPE_KEYS, inherited};
use serde_json::{Map, Value};

fn fixture(name: &str) -> Value {
    let path = format!("{}/tests/fixtures/{name}", env!("CARGO_MANIFEST_DIR"));
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("{path}: {e}"))
}

#[test]
fn names_match_node() {
    let names = fixture("object-prototype-names.json");
    let expected: Vec<&str> = names
        .as_array()
        .expect("an array of names")
        .iter()
        .map(|v| v.as_str().expect("a name"))
        .collect();
    assert_eq!(OBJECT_PROTOTYPE_KEYS.as_slice(), expected.as_slice());
}

#[test]
fn strings_match_node() {
    let strings = fixture("object-prototype-strings.json");
    let expected: &Map<String, Value> = strings.as_object().expect("an object");
    assert_eq!(expected.len(), OBJECT_PROTOTYPE_KEYS.len());
    for (key, text) in expected {
        let got = inherited(key).map(|v| v.to_js_string());
        assert_eq!(got.as_deref(), text.as_str(), "String(({{}})[{key:?}])");
    }
    assert_eq!(inherited("hasOwn"), None);
}
