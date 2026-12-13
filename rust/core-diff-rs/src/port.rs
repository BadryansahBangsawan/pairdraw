//! The Rust port of the patch text helpers in `packages/core/src/tools/analyze/diff/format.ts`:
//! `formatOperations` writes diff operations as hunks and `parseOperations` reads them back; and
//! of `jsxPatch` (`jsx.ts`), on the jsdiff 8.0.4 mirror in `rust/shared/jsdiff`.
//! Operations cross as the bindings' marker JSON and are read as [`JsValue`], with V8's property
//! reads and `String(x)`.

#![forbid(unsafe_code)]

use std::sync::LazyLock;

use js_value::{JsObject, JsValue, ops, units};
use regex::Regex;

fn arg(value: &serde_json::Value) -> Result<JsValue, String> {
    js_value::from_marker_json(&value.to_string())
}

fn out(value: &JsValue) -> Result<serde_json::Value, String> {
    serde_json::from_str(&js_value::to_marker_json(value)).map_err(|e| e.to_string())
}

/// A field of an operation as a template literal writes it.
fn text(operation: &JsValue, key: &str) -> Result<Vec<u16>, String> {
    ops::to_js_string(&ops::get(operation, key)?)
}

/// `operation[key].map((source) => prefix + source)`.
fn prefixed(operation: &JsValue, key: &str, prefix: u16) -> Result<Vec<Vec<u16>>, String> {
    let list = ops::get(operation, key)?;
    ops::check_readable(&list, "map")?;
    let JsValue::Array(items) = list else {
        return Err(format!(
            "TypeError: operation.{key}.map is not a function or its return value is not iterable"
        ));
    };
    items
        .iter()
        .map(|item| {
            let mut line = vec![prefix];
            line.extend(ops::to_js_string(item)?);
            Ok(line)
        })
        .collect()
}

fn header(parts: &[&[u16]]) -> Vec<u16> {
    parts.concat()
}

fn format_operation(operation: &JsValue) -> Result<Vec<Vec<u16>>, String> {
    let kind = ops::get(operation, "kind")?;
    let path = || text(operation, "path");
    let is = |name: &str| ops::strict_equals(&kind, &JsValue::string(name));
    if is("update") {
        let mut lines = vec![header(&[
            &units("@@ "),
            &path()?,
            &units(" #"),
            &text(operation, "id")?,
        ])];
        lines.extend(prefixed(operation, "removed", u16::from(b'-'))?);
        lines.extend(prefixed(operation, "added", u16::from(b'+'))?);
        return Ok(lines);
    }
    if is("remove") {
        return Ok(vec![header(&[
            &units("@@ "),
            &path()?,
            &units(" #"),
            &text(operation, "id")?,
            &units(" removed"),
        ])]);
    }
    if is("move") {
        return Ok(vec![header(&[
            &units("@@ "),
            &path()?,
            &units(" #"),
            &text(operation, "id")?,
            &units(" moved to "),
            &text(operation, "index")?,
        ])]);
    }
    let mut lines = vec![header(&[
        &units("@@ "),
        &path()?,
        &units(" added to #"),
        &text(operation, "parentId")?,
        &units(" at "),
        &text(operation, "index")?,
    ])];
    let jsx = ops::get(operation, "jsx")?;
    let JsValue::String(jsx) = &jsx else {
        let kind = if matches!(jsx, JsValue::Undefined) {
            "undefined"
        } else if matches!(jsx, JsValue::Null) {
            "null"
        } else {
            return Err("TypeError: operation.jsx.split is not a function".into());
        };
        return Err(format!(
            "TypeError: Cannot read properties of {kind} (reading 'split')"
        ));
    };
    for line in jsx.split(|&u| u == u16::from(b'\n')) {
        let mut body = vec![u16::from(b'+')];
        body.extend_from_slice(line);
        lines.push(body);
    }
    Ok(lines)
}

/// Port of `formatOperations` (`packages/core/src/tools/analyze/diff/format.ts:36`).
pub fn format_operations(operations: serde_json::Value) -> Result<serde_json::Value, String> {
    let operations = arg(&operations)?;
    let JsValue::Array(operations) = &operations else {
        if let JsValue::Undefined | JsValue::Null = operations {
            let kind = if matches!(operations, JsValue::Undefined) {
                "undefined"
            } else {
                "null"
            };
            return Err(format!(
                "TypeError: Cannot read properties of {kind} (reading 'flatMap')"
            ));
        }
        return Err("TypeError: operations.flatMap is not a function".into());
    };
    let mut lines = Vec::new();
    for operation in operations {
        lines.extend(format_operation(operation)?);
    }
    out(&JsValue::String(lines.join(&u16::from(b'\n'))))
}

/// `.` in a JavaScript regex without the `s` flag.
const ANY: &str = r"[^\n\r\u{2028}\u{2029}]";
/// `\S` in a JavaScript regex.
const NON_SPACE: &str = r"[^\t\n\x0B\x0C\r \u{a0}\u{1680}\u{2000}-\u{200a}\u{2028}\u{2029}\u{202f}\u{205f}\u{3000}\u{feff}]";

#[derive(Clone, Copy)]
enum Header {
    Add,
    Remove,
    Move,
    Update,
}

/// `HEADERS` in `format.ts`, in order.
static HEADERS: LazyLock<Vec<(Header, Regex)>> = LazyLock::new(|| {
    let headers = [
        (Header::Add, "^@@ (ANY*) added to #(NON+) at ([0-9]+)$"),
        (Header::Remove, "^@@ (ANY*) #(NON+) removed$"),
        (Header::Move, "^@@ (ANY*) #(NON+) moved to ([0-9]+)$"),
        (Header::Update, "^@@ (ANY*) #(NON+)$"),
    ];
    headers
        .into_iter()
        .filter_map(|(kind, pattern)| {
            let pattern = pattern.replace("ANY", ANY).replace("NON", NON_SPACE);
            Regex::new(&pattern).ok().map(|regex| (kind, regex))
        })
        .collect()
});

fn object(fields: Vec<(&str, JsValue)>) -> JsValue {
    let mut object = JsObject::new();
    for (key, value) in fields {
        object.insert(key, value);
    }
    JsValue::Object(object)
}

fn parse_header(line: &str) -> Option<JsValue> {
    for (kind, pattern) in HEADERS.iter() {
        let Some(m) = pattern.captures(line) else {
            continue;
        };
        let group = |i: usize| JsValue::string(m.get(i).map_or("", |g| g.as_str()));
        let number = |i: usize| {
            JsValue::Number(ops::string_to_number(&units(
                m.get(i).map_or("", |g| g.as_str()),
            )))
        };
        return Some(match kind {
            Header::Add => object(vec![
                ("kind", JsValue::string("add")),
                ("path", group(1)),
                ("parentId", group(2)),
                ("index", number(3)),
                ("jsx", JsValue::string("")),
            ]),
            Header::Remove => object(vec![
                ("kind", JsValue::string("remove")),
                ("path", group(1)),
                ("id", group(2)),
            ]),
            Header::Move => object(vec![
                ("kind", JsValue::string("move")),
                ("path", group(1)),
                ("id", group(2)),
                ("index", number(3)),
            ]),
            Header::Update => object(vec![
                ("kind", JsValue::string("update")),
                ("path", group(1)),
                ("id", group(2)),
                ("removed", JsValue::Array(Vec::new())),
                ("added", JsValue::Array(Vec::new())),
            ]),
        });
    }
    None
}

fn push_string(object: &mut JsObject, key: &str, line: &str) {
    if let Some(JsValue::Array(items)) = object.get_mut(key) {
        items.push(JsValue::string(line));
    }
}

fn add_body_line(operation: &mut JsValue, line: &str) -> bool {
    let JsValue::Object(fields) = operation else {
        return false;
    };
    let kind = |name: &str| fields.get("kind") == Some(&JsValue::string(name));
    let (is_update, is_add) = (kind("update"), kind("add"));
    let marker = line.chars().next();
    let body = line.get(1..).unwrap_or("");
    match marker {
        Some('-') if is_update => push_string(fields, "removed", body),
        Some('+') if is_update => push_string(fields, "added", body),
        Some('+') if is_add => {
            let jsx = match fields.get("jsx") {
                Some(JsValue::String(jsx)) if !jsx.is_empty() => {
                    format!("{}\n{body}", String::from_utf16_lossy(jsx))
                }
                _ => body.to_owned(),
            };
            fields.insert("jsx", JsValue::string(&jsx));
        }
        _ => return false,
    }
    true
}

/// Port of `parseOperations` (`packages/core/src/tools/analyze/diff/format.ts:77`).
pub fn parse_operations(text: String) -> Result<Vec<serde_json::Value>, String> {
    let mut operations: Vec<JsValue> = Vec::new();
    for (index, raw) in text.split('\n').enumerate() {
        let line = raw.strip_suffix('\r').unwrap_or(raw);
        if line.trim_matches(ops::is_js_space).is_empty() {
            continue;
        }
        if line.starts_with("@@ ") {
            let Some(operation) = parse_header(line) else {
                return Err(format!(
                    "Line {}: unrecognized hunk header: {line}",
                    index + 1
                ));
            };
            operations.push(operation);
            continue;
        }
        let added = operations
            .last_mut()
            .is_some_and(|current| add_body_line(current, line));
        if !added {
            return Err(format!("Line {}: unexpected line: {line}", index + 1));
        }
    }
    operations.iter().map(out).collect()
}

/// `${jsx}\n` for a truthy source, `''` otherwise, as `jsxPatch`'s `lines` writes it.
fn terminated(jsx: &JsValue) -> Result<Vec<u16>, String> {
    if !ops::truthy(jsx) {
        return Ok(Vec::new());
    }
    let mut text = ops::to_js_string(jsx)?;
    text.push(u16::from(b'\n'));
    Ok(text)
}

/// Port of `jsxPatch` (`packages/core/src/tools/analyze/diff/jsx.ts:7`).
pub fn jsx_patch(
    from_name: serde_json::Value,
    to_name: serde_json::Value,
    from_jsx: serde_json::Value,
    to_jsx: serde_json::Value,
) -> Result<serde_json::Value, String> {
    let (from_jsx, to_jsx) = (arg(&from_jsx)?, arg(&to_jsx)?);
    if ops::strict_equals(&from_jsx, &to_jsx) {
        return Ok(serde_json::Value::Null);
    }
    let (old, new) = (terminated(&from_jsx)?, terminated(&to_jsx)?);
    let (from_name, to_name) = (
        ops::to_js_string(&arg(&from_name)?)?,
        ops::to_js_string(&arg(&to_name)?)?,
    );
    let options = jsdiff::PatchOptions {
        context: 3,
        header_options: Some(jsdiff::FILE_HEADERS_ONLY),
    };
    let patch =
        jsdiff::create_two_files_patch(&from_name, &to_name, &old, &new, None, None, options);
    out(&patch.map_or(JsValue::Undefined, JsValue::String))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_a_patch() -> Result<(), String> {
        let patch = "@@ /Card #1:2\n-rounded={12}\n+rounded={16}\n@@ /Card/Price added to #1:2 at 3\n+<A>\n+</A>\n@@ /x #1:5 moved to 0\n@@ /y #1:8 removed";
        let operations = parse_operations(patch.into())?;
        assert_eq!(operations.len(), 4);
        assert_eq!(operations[1]["jsx"], serde_json::json!("<A>\n</A>"));
        assert_eq!(
            format_operations(serde_json::Value::Array(operations))?,
            serde_json::json!(patch)
        );
        Ok(())
    }

    #[test]
    fn rejects_stray_lines() {
        assert_eq!(HEADERS.len(), 4);
        assert!(parse_operations("+x".into()).is_err());
        assert!(parse_operations("@@ nothing".into()).is_err());
        assert!(parse_operations("@@ /a #1 removed\n+x".into()).is_err());
    }

    #[test]
    fn header_takes_the_last_marker() -> Result<(), String> {
        let operations = parse_operations("@@ a #b removed #c removed".into())?;
        assert_eq!(operations[0]["path"], serde_json::json!("a #b removed"));
        Ok(())
    }

    #[test]
    fn jsx_patch_line_terminates_both_sources() -> Result<(), String> {
        let patch = |a: &str, b: &str| jsx_patch("n".into(), "n".into(), a.into(), b.into());
        assert_eq!(patch("<A/>", "<A/>")?, serde_json::Value::Null);
        assert_eq!(
            patch("<A/>", "")?,
            serde_json::json!("--- n\n+++ n\n@@ -1,1 +0,0 @@\n-<A/>\n")
        );
        Ok(())
    }
}
