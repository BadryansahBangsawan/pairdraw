//! Checks the crate against V8's own answers, stored by `tests/fixtures/generate.mjs`.

use js_value::ops::{
    get, nullish, parse_int10, same_value_zero, strict_equals, string_to_bigint, string_to_number,
    to_int32, to_js_string, to_number, to_uint8, to_uint32, truthy, type_of,
};
use js_value::{JsObject, JsValue, from_marker_json, to_marker_json};
use serde_json::Value;

fn cases() -> Value {
    let path = format!("{}/tests/fixtures/cases.json", env!("CARGO_MANIFEST_DIR"));
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("{path}: {e}"))
}

fn list<'a>(v: &'a Value, key: &str) -> &'a Vec<Value> {
    v[key]
        .as_array()
        .unwrap_or_else(|| panic!("{key} is a list"))
}

fn units(v: &Value) -> Vec<u16> {
    v.as_array()
        .expect("code units")
        .iter()
        .map(|u| u16::try_from(u.as_u64().expect("a code unit")).expect("a code unit"))
        .collect()
}

fn num(n: f64) -> String {
    if n == 0.0 && n.is_sign_negative() {
        "-0".into()
    } else {
        js_json::number_to_string(n)
    }
}

/// The fixture's `{error}` or value, against a Rust result.
fn check<T: PartialEq + std::fmt::Debug>(
    got: Result<T, String>,
    expected: &Value,
    value: impl Fn(&Value) -> T,
    what: &str,
) {
    match expected.get("error").and_then(Value::as_str) {
        Some(message) => assert_eq!(got.err().as_deref(), Some(message), "{what}"),
        None => assert_eq!(got.ok(), Some(value(expected)), "{what}"),
    }
}

fn values() -> Vec<JsValue> {
    list(&cases(), "values")
        .iter()
        .map(|case| from_marker_json(case["marker"].as_str().expect("marker")).expect("decodes"))
        .collect()
}

/// The zone the recorded dates were spelled in, nine hours ahead of UTC.
const ZONE: &str = "Asia/Jayapura";

#[test]
fn conversions_match_node() {
    // Read in a process of its own, because `TZ` belongs to the whole program.
    if std::env::var("TZ").as_deref() != Ok(ZONE) {
        let run = std::process::Command::new(std::env::current_exe().expect("the test program"))
            .args(["--exact", "conversions_match_node"])
            .env("TZ", ZONE)
            .output()
            .expect("it starts");
        assert!(
            run.status.success(),
            "{}",
            String::from_utf8_lossy(&run.stdout)
        );
        return;
    }
    let all = cases();
    for case in list(&all, "values") {
        let marker = case["marker"].as_str().expect("marker");
        let v = from_marker_json(marker).expect("decodes");
        assert_eq!(
            type_of(&v),
            case["typeof"].as_str().expect("typeof"),
            "{marker}"
        );
        assert_eq!(
            truthy(&v),
            case["truthy"].as_bool().expect("bool"),
            "{marker}"
        );
        let string = to_js_string(&v).map_err(|e| {
            if e.starts_with("unsupported") {
                "unsupported".to_owned()
            } else {
                e
            }
        });
        check(string, &case["string"], units, &format!("String({marker})"));
        check(
            to_number(&v).map(num),
            &case["number"],
            |n| n.as_str().expect("number").to_owned(),
            &format!("+{marker}"),
        );
    }
}

#[test]
fn property_reads_match_node() {
    let all = cases();
    let keys = [
        "length",
        "0",
        "1",
        "2",
        "01",
        "byteLength",
        "size",
        "a",
        "b",
        "4294967294",
        "-1",
        "missing",
    ];
    for case in list(&all, "values") {
        let marker = case["marker"].as_str().expect("marker");
        let v = from_marker_json(marker).expect("decodes");
        for (key, expected) in keys.iter().zip(list(case, "get")) {
            let got = get(&v, key);
            let what = format!("({marker})[{key}]");
            if expected.get("inherited").is_some() {
                assert_eq!(got, Ok(JsValue::Undefined), "{what}");
            } else if let Some(message) = expected.get("error").and_then(Value::as_str) {
                assert_eq!(got.err().as_deref(), Some(message), "{what}");
            } else {
                let want = expected["value"].as_str().expect("value");
                assert_eq!(
                    got.map(|g| to_marker_json(&g)).as_deref(),
                    Ok(want),
                    "{what}"
                );
            }
        }
    }
}

#[test]
fn equality_matches_node() {
    let values = values();
    for pair in list(&cases(), "pairs") {
        let at = |i: usize| &values[usize::try_from(pair[i].as_u64().expect("index")).expect("i")];
        let (a, b) = (at(0), at(1));
        if pair[0] == pair[1] && type_of(a) == "object" && !matches!(a, JsValue::Null) {
            // The same object twice: identity, which values do not carry.
            continue;
        }
        assert_eq!(strict_equals(a, b), pair[2] == true, "{a:?} === {b:?}");
        assert_eq!(
            same_value_zero(a, b),
            pair[3] == true,
            "{a:?} SameValueZero {b:?}"
        );
    }
}

#[test]
fn parsers_match_node() {
    for case in list(&cases(), "texts") {
        let text = units(&case["text"]);
        let what = String::from_utf16_lossy(&text);
        assert_eq!(
            num(string_to_number(&text)),
            case["number"],
            "Number({what:?})"
        );
        assert_eq!(
            num(parse_int10(&text)),
            case["parseInt"],
            "parseInt({what:?})"
        );
        check(
            string_to_bigint(&text),
            &case["bigint"],
            |v| v.as_str().expect("bigint").to_owned(),
            &format!("BigInt({what:?})"),
        );
    }
}

#[test]
fn integer_conversions_match_node() {
    for case in list(&cases(), "numbers") {
        let n = string_to_number(&js_value::units(case["n"].as_str().expect("n")));
        assert_eq!(
            Some(u64::from(to_uint32(n))),
            case["uint32"].as_u64(),
            "{n}>>>0"
        );
        assert_eq!(
            Some(i64::from(to_int32(n))),
            case["int32"].as_i64(),
            "{n}|0"
        );
        assert_eq!(
            Some(u64::from(to_uint8(n))),
            case["uint8"].as_u64(),
            "uint8 {n}"
        );
    }
}

#[test]
fn marker_json_round_trips_as_node() {
    for case in list(&cases(), "roundTrips") {
        let text = case["text"].as_str().expect("text");
        let back = from_marker_json(text).map(|v| to_marker_json(&v));
        assert_eq!(
            back.as_deref(),
            Ok(case["back"].as_str().expect("back")),
            "{text}"
        );
    }
}

#[test]
fn objects_keep_javascript_key_order() {
    let mut object: JsObject = [("b", JsValue::Null), ("1", JsValue::Null)]
        .into_iter()
        .collect();
    object.insert("0", JsValue::Bool(true));
    object.insert("b", JsValue::Bool(false));
    object.insert("a", JsValue::Null);
    let keys: Vec<String> = object.keys().map(String::from_utf16_lossy).collect();
    assert_eq!(keys, ["0", "1", "b", "a"]);
    assert_eq!(object.get("b"), Some(&JsValue::Bool(false)));
    assert_eq!(object.remove("1"), Some(JsValue::Null));
    assert_eq!(object.len(), 3);
    assert!(!object.is_empty() && nullish(&JsValue::Undefined));
}
