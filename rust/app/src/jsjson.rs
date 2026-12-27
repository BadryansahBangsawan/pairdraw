//! `JSON.stringify(value, null, 2)`: JS number spelling (`1e+21`, `-1.7976931348623157e+308`)
//! and JS string escapes, over `serde_json` values that keep key order.

use serde_json::Value;

/// `String(n)` / `Number.prototype.toString()` for a finite double (V8's digits, the even one
/// on a tie), and `null` for what `JSON.stringify` cannot spell.
pub fn number(n: f64) -> String {
    if n.is_nan() || n.is_infinite() {
        return "null".into();
    }
    js_json::number_to_string(n)
}

/// JSON the engine wrote. Rust text holds no half of a surrogate pair, which a text of a document
/// may: it is read as U+FFFD, as the web app's command line prints it to a terminal.
pub fn parse(text: &str) -> Result<Value, String> {
    match serde_json::from_str(text) {
        Ok(value) => Ok(value),
        Err(error) => js_json::parse(&text.encode_utf16().collect::<Vec<u16>>())
            .as_ref()
            .map(value_of)
            .ok_or_else(|| error.to_string()),
    }
}

fn value_of(json: &js_json::Json) -> Value {
    use js_json::Json;
    match json {
        Json::Null => Value::Null,
        Json::Bool(value) => Value::Bool(*value),
        Json::Num(value) => Value::from(*value),
        Json::Str(units) => Value::String(String::from_utf16_lossy(units)),
        Json::Arr(items) => Value::Array(items.iter().map(value_of).collect()),
        Json::Obj(entries) => Value::Object(
            entries
                .iter()
                .map(|(key, value)| (String::from_utf16_lossy(key), value_of(value)))
                .collect(),
        ),
    }
}

fn string(s: &str, out: &mut String) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
}

fn write(value: &Value, indent: usize, out: &mut String) {
    match value {
        Value::Null => out.push_str("null"),
        Value::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        Value::Number(n) => match (n.as_i64(), n.as_u64(), n.as_f64()) {
            (Some(i), _, _) => out.push_str(&number(i as f64)),
            (_, Some(u), _) => out.push_str(&number(u as f64)),
            (_, _, Some(f)) => out.push_str(&number(f)),
            _ => out.push_str("null"),
        },
        Value::String(s) => string(s, out),
        Value::Array(items) => {
            if items.is_empty() {
                out.push_str("[]");
                return;
            }
            out.push_str("[\n");
            for (i, item) in items.iter().enumerate() {
                out.push_str(&" ".repeat(indent + 2));
                write(item, indent + 2, out);
                if i + 1 < items.len() {
                    out.push(',');
                }
                out.push('\n');
            }
            out.push_str(&" ".repeat(indent));
            out.push(']');
        }
        Value::Object(map) => {
            if map.is_empty() {
                out.push_str("{}");
                return;
            }
            out.push_str("{\n");
            let count = map.len();
            for (i, (key, item)) in map.iter().enumerate() {
                out.push_str(&" ".repeat(indent + 2));
                string(key, out);
                out.push_str(": ");
                write(item, indent + 2, out);
                if i + 1 < count {
                    out.push(',');
                }
                out.push('\n');
            }
            out.push_str(&" ".repeat(indent));
            out.push('}');
        }
    }
}

/// `JSON.stringify(value, null, 2)`.
pub fn pretty(value: &Value) -> String {
    let mut out = String::new();
    write(value, 0, &mut out);
    out
}

#[cfg(test)]
mod tests {
    use super::{number, parse};

    #[test]
    fn half_a_character_is_read() {
        let value = parse(r#"{"name":"a\ud800b","y":21}"#).expect("a value");
        assert_eq!(value["name"], "a\u{FFFD}b");
        assert_eq!(value["y"].as_f64(), Some(21.0));
        assert!(parse("{").is_err());
    }

    #[test]
    fn js_number_spelling() {
        assert_eq!(number(f64::MAX), "1.7976931348623157e+308");
        assert_eq!(number(-f64::MAX), "-1.7976931348623157e+308");
        assert_eq!(number(1e21), "1e+21");
        assert_eq!(number(1e20), "100000000000000000000");
        assert_eq!(number(0.5), "0.5");
        assert_eq!(number(1e-7), "1e-7");
        assert_eq!(number(0.000001), "0.000001");
        assert_eq!(number(42.0), "42");
        assert_eq!(number(-3.25), "-3.25");
        assert_eq!(number(123.456), "123.456");
        assert_eq!(number(f64::from(92.72_f32)), "92.72000122070312");
    }
}
