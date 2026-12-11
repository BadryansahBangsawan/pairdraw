//! `JSON.stringify` (pretty and compact) with JS number spelling (`js_json::number_to_string`)
//! and preserved object key order.

use serde_json::Value;

pub fn number(n: f64) -> String {
    if n.is_nan() || n.is_infinite() {
        return "null".to_owned();
    }
    js_json::number_to_string(n)
}

fn write_string(s: &str, out: &mut String) {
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
            c if (c as u32) < 0x20 => {
                use std::fmt::Write as _;
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

fn write_value(value: &Value, indent: Option<usize>, out: &mut String) {
    match value {
        Value::Null => out.push_str("null"),
        Value::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        Value::Number(n) => match (n.as_i64(), n.as_u64(), n.as_f64()) {
            (Some(i), _, _) => out.push_str(&number(i as f64)),
            (_, Some(u), _) => out.push_str(&number(u as f64)),
            (_, _, Some(f)) => out.push_str(&number(f)),
            _ => out.push_str("null"),
        },
        Value::String(s) => write_string(s, out),
        Value::Array(items) => {
            if items.is_empty() {
                out.push_str("[]");
                return;
            }
            match indent {
                Some(ind) => {
                    out.push_str("[\n");
                    for (i, item) in items.iter().enumerate() {
                        for _ in 0..(ind + 2) {
                            out.push(' ');
                        }
                        write_value(item, Some(ind + 2), out);
                        if i + 1 < items.len() {
                            out.push(',');
                        }
                        out.push('\n');
                    }
                    for _ in 0..ind {
                        out.push(' ');
                    }
                    out.push(']');
                }
                None => {
                    out.push('[');
                    for (i, item) in items.iter().enumerate() {
                        if i > 0 {
                            out.push(',');
                        }
                        write_value(item, None, out);
                    }
                    out.push(']');
                }
            }
        }
        Value::Object(map) => {
            if map.is_empty() {
                out.push_str("{}");
                return;
            }
            let count = map.len();
            match indent {
                Some(ind) => {
                    out.push_str("{\n");
                    for (i, (k, v)) in map.iter().enumerate() {
                        for _ in 0..(ind + 2) {
                            out.push(' ');
                        }
                        write_string(k, out);
                        out.push_str(": ");
                        write_value(v, Some(ind + 2), out);
                        if i + 1 < count {
                            out.push(',');
                        }
                        out.push('\n');
                    }
                    for _ in 0..ind {
                        out.push(' ');
                    }
                    out.push('}');
                }
                None => {
                    out.push('{');
                    for (i, (k, v)) in map.iter().enumerate() {
                        if i > 0 {
                            out.push(',');
                        }
                        write_string(k, out);
                        out.push(':');
                        write_value(v, None, out);
                    }
                    out.push('}');
                }
            }
        }
    }
}

/// `JSON.stringify(value, null, 2)`.
pub fn pretty(value: &Value) -> String {
    let mut out = String::new();
    write_value(value, Some(0), &mut out);
    out
}

/// `JSON.stringify(value)`.
pub fn compact(value: &Value) -> String {
    let mut out = String::new();
    write_value(value, None, &mut out);
    out
}
