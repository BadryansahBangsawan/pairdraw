//! Every case is checked against `fixtures/expected.json`, Valibot 1.5.0's own results under Node,
//! written by `fixtures/generate.mjs` (run from the worktree root:
//! `node rust/shared/valibot/tests/fixtures/generate.mjs > rust/shared/valibot/tests/fixtures/expected.json`).
//! The case names and inputs here match that script's.

use js_value::{JsObject, JsValue};
use serde_json::{Value, json};
use valibot::*;

fn s(text: &str) -> JsValue {
    JsValue::string(text)
}

fn n(x: f64) -> JsValue {
    JsValue::Number(x)
}

fn obj(items: &[(&str, JsValue)]) -> JsValue {
    JsValue::Object(items.iter().cloned().collect::<JsObject>())
}

fn arr(items: &[JsValue]) -> JsValue {
    JsValue::Array(items.to_vec())
}

/// The script's `enc`.
fn enc(value: &JsValue) -> Value {
    match value {
        JsValue::Undefined => json!("<undefined>"),
        JsValue::Null => Value::Null,
        JsValue::Bool(b) => json!(b),
        JsValue::Number(x) if !x.is_finite() => {
            json!(format!("<{}>", js_json::number_to_string(*x)))
        }
        JsValue::Number(x) if *x == 0.0 && x.is_sign_negative() => json!("<-0>"),
        JsValue::Number(x) if x.fract() == 0.0 && x.abs() < 1e15 => json!(*x as i64),
        JsValue::Number(x) => json!(x),
        JsValue::String(u) => json!(String::from_utf16_lossy(u)),
        JsValue::BigInt(d) => json!(format!("<{d}n>")),
        JsValue::Array(items) => Value::Array(items.iter().map(enc).collect()),
        JsValue::Object(o) => Value::Object(
            o.iter()
                .map(|(k, v)| (String::from_utf16_lossy(k), enc(v)))
                .collect(),
        ),
        JsValue::Map(_) => json!("<Map>"),
        JsValue::Set(_) => json!("<Set>"),
        JsValue::Bytes(_) => json!("<Uint8Array>"),
        JsValue::Buffer(_) => json!("<Buffer>"),
        JsValue::Date(_) => json!("<Date>"),
    }
}

fn issue(i: &Issue) -> Value {
    let origin = |o: Origin| if o == Origin::Key { "key" } else { "value" };
    json!({
        "kind": i.kind,
        "type": i.type_,
        "input": enc(&i.input),
        "expected": i.expected,
        "received": i.received,
        "message": i.message,
        "path": i.path.as_ref().map(|p| p.iter().map(|p| json!([p.type_, origin(p.origin), enc(&p.key), enc(&p.value)])).collect::<Vec<_>>()),
        "issues": i.issues.as_ref().map(|all| all.iter().map(issue).collect::<Vec<_>>()),
    })
}

fn result(r: &SafeParse) -> Value {
    json!({
        "success": r.success,
        "typed": r.typed,
        "output": enc(&r.output),
        "issues": r.issues.as_ref().map(|all| all.iter().map(issue).collect::<Vec<_>>()),
    })
}

fn expected() -> Value {
    serde_json::from_str(include_str!("fixtures/expected.json")).unwrap_or(Value::Null)
}

fn cases() -> Vec<(&'static str, Schema, JsValue)> {
    let num = number;
    let three = || {
        object([
            ("a", num()),
            ("b", optional(string())),
            ("c", optional_with(num(), n(7.0))),
        ])
    };
    let variant_ab = || {
        variant(
            "type",
            [
                object([("type", literal(s("a"))), ("x", num())]),
                object([("type", literal(s("b"))), ("y", string())]),
            ],
        )
    };
    let min_max = || pipe(num(), [min_value(0.0).into(), max_value(10.0).into()]);
    let trimmed = || pipe(string(), [trim().into(), min_length(1.0).into()]);
    vec![
        ("number_string", num(), s("1")),
        ("number_nan", num(), n(f64::NAN)),
        ("number_ok", num(), n(5.0)),
        ("string_number", string(), n(5.0)),
        ("boolean_null", boolean(), JsValue::Null),
        ("unknown_undefined", unknown(), JsValue::Undefined),
        (
            "min_entries_null",
            pipe(unknown(), [min_entries(1.0).into()]),
            JsValue::Null,
        ),
        (
            "min_entries_undefined",
            pipe(unknown(), [min_entries(1.0).into()]),
            JsValue::Undefined,
        ),
        ("stringify_quote", num(), s("a\"b")),
        ("stringify_object", num(), obj(&[])),
        ("stringify_array", num(), arr(&[])),
        ("stringify_undefined", num(), JsValue::Undefined),
        ("stringify_bigint", num(), JsValue::BigInt("10".into())),
        ("stringify_true", num(), JsValue::Bool(true)),
        ("stringify_map", num(), JsValue::Map(Vec::new())),
        ("stringify_set", num(), JsValue::Set(Vec::new())),
        ("stringify_bytes", num(), JsValue::Bytes(vec![1])),
        (
            "stringify_date",
            num(),
            JsValue::Date("1970-01-01T00:00:00.000Z".into()),
        ),
        ("stringify_big_number", string(), n(1e21)),
        ("stringify_neg_zero", string(), n(-0.0)),
        (
            "object_issues",
            three(),
            obj(&[("a", s("x")), ("b", n(5.0)), ("extra", n(1.0))]),
        ),
        ("object_missing", three(), obj(&[])),
        ("object_null", object([("a", num())]), JsValue::Null),
        ("object_array_input", object([("a", num())]), arr(&[])),
        (
            "strict_object",
            strict_object([("a", num())]),
            obj(&[("a", n(1.0)), ("z", n(2.0)), ("y", n(3.0))]),
        ),
        (
            "loose_object",
            loose_object([("a", num())]),
            obj(&[("a", n(1.0)), ("z", n(2.0))]),
        ),
        (
            "array_items",
            array(num()),
            arr(&[n(1.0), s("2"), JsValue::Null]),
        ),
        (
            "nested_path",
            object([("list", array(object([("v", num())])))]),
            obj(&[("list", arr(&[obj(&[("v", n(1.0))]), obj(&[("v", s("x"))])]))]),
        ),
        ("tuple_short", tuple([num(), string()]), arr(&[n(1.0)])),
        (
            "tuple_long",
            tuple([num(), string()]),
            arr(&[n(1.0), s("a"), n(3.0)]),
        ),
        ("union_untyped", union([num(), literal(s("none"))]), s("x")),
        ("union_ok", union([num(), literal(s("none"))]), s("none")),
        (
            "union_typed",
            union([object([("a", num())]), object([("b", string())])]),
            obj(&[("a", s("x")), ("b", n(1.0))]),
        ),
        (
            "union_one_typed",
            union([object([("a", num())]), string()]),
            obj(&[("a", s("x"))]),
        ),
        ("variant_unknown", variant_ab(), obj(&[("type", s("c"))])),
        (
            "variant_option",
            variant_ab(),
            obj(&[("type", s("b")), ("y", n(1.0))]),
        ),
        (
            "variant_missing",
            variant("type", [object([("type", literal(s("a")))])]),
            obj(&[]),
        ),
        ("picklist", picklist_str(["NONE", "ANGLE"]), s("X")),
        (
            "record_values",
            record(string(), num()),
            obj(&[("a", n(1.0)), ("b", s("x"))]),
        ),
        (
            "record_keys",
            record(pipe(string(), [min_length(2.0).into()]), num()),
            obj(&[("a", n(1.0)), ("bb", n(2.0))]),
        ),
        ("nullable_null", nullable(num()), JsValue::Null),
        ("nullable_string", nullable(num()), s("x")),
        (
            "optional_default",
            optional_with(num(), n(3.0)),
            JsValue::Undefined,
        ),
        ("min_max_low", min_max(), n(-1.0)),
        ("min_max_high", min_max(), n(11.0)),
        ("finite", pipe(num(), [finite().into()]), n(f64::INFINITY)),
        ("integer", pipe(num(), [integer().into()]), n(1.5)),
        (
            "pipe_continues",
            pipe(num(), [min_value(5.0).into(), integer().into()]),
            n(1.5),
        ),
        (
            "pipe_breaks",
            pipe(
                string(),
                [
                    min_length(3.0).into(),
                    trim().into(),
                    min_length(1.0).into(),
                ],
            ),
            s("a"),
        ),
        (
            "min_length",
            pipe(string(), [min_length(3.0).into()]),
            s("ab"),
        ),
        (
            "length",
            pipe(array(num()), [length(3.0).into()]),
            arr(&[n(1.0)]),
        ),
        (
            "length_after_issue",
            pipe(array(num()), [length(3.0).into()]),
            arr(&[s("x")]),
        ),
        ("non_empty", pipe(string(), [non_empty().into()]), s("")),
        (
            "non_empty_message",
            pipe(string(), [non_empty().message("Expected text").into()]),
            s(""),
        ),
        ("trim_ok", trimmed(), s("  ab ")),
        ("trim_empty", trimmed(), s("   ")),
        (
            "transform",
            pipe(
                string(),
                [transform(|v| match v {
                    JsValue::String(u) => n(u.len() as f64),
                    other => other,
                })
                .into()],
            ),
            s("abc"),
        ),
        (
            "check_message",
            pipe(
                num(),
                [check(|v| matches!(v, JsValue::Number(x) if *x > 2.0))
                    .message("too small")
                    .into()],
            ),
            n(1.0),
        ),
        (
            "check_default",
            pipe(
                num(),
                [check(|v| matches!(v, JsValue::Number(x) if *x > 2.0)).into()],
            ),
            n(1.0),
        ),
        (
            "raw_check",
            pipe(
                unknown(),
                [raw_check(|_| {
                    vec![IssueInfo {
                        message: Some("bad".into()),
                        ..IssueInfo::default()
                    }]
                })
                .into()],
            ),
            n(5.0),
        ),
        (
            "raw_check_label",
            pipe(
                unknown(),
                [raw_check(|_| {
                    vec![IssueInfo {
                        label: Some("thing".into()),
                        expected: Some("x".into()),
                        ..IssueInfo::default()
                    }]
                })
                .into()],
            ),
            n(5.0),
        ),
        (
            "parse_json_shape",
            pipe(
                string(),
                [parse_json().into(), object([("a", num())]).into()],
            ),
            s("{\"a\":\"x\"}"),
        ),
        (
            "parse_json_marker",
            pipe(string(), [parse_json().into()]),
            s("{\"$num\":\"NaN\"}"),
        ),
        (
            "description",
            pipe(string(), [description("text").into()]),
            s("a"),
        ),
        (
            "custom_type_message",
            num().message("need a number"),
            s("x"),
        ),
        (
            "lazy_recursive",
            tree(),
            obj(&[
                ("name", s("a")),
                (
                    "children",
                    arr(&[
                        obj(&[("name", n(1.0))]),
                        obj(&[
                            ("name", s("b")),
                            ("children", arr(&[obj(&[("name", n(2.0))])])),
                        ]),
                    ]),
                ),
            ]),
        ),
        (
            "lazy_ok",
            tree(),
            obj(&[
                ("name", s("a")),
                (
                    "children",
                    arr(&[obj(&[("name", s("b")), ("extra", n(1.0))])]),
                ),
            ]),
        ),
        (
            "lazy_by_input",
            lazy(|input| match input {
                JsValue::String(_) => string(),
                _ => number(),
            }),
            JsValue::Bool(true),
        ),
        (
            "lazy_expects",
            union([lazy(|_| number()), string()]),
            JsValue::Bool(true),
        ),
        ("min_entries_object", entries2(), obj(&[("a", n(1.0))])),
        (
            "min_entries_ok",
            entries2(),
            obj(&[("a", n(1.0)), ("b", n(2.0))]),
        ),
        ("min_entries_after_issue", entries2(), obj(&[("a", s("x"))])),
        (
            "min_entries_array",
            pipe(array(num()), [min_entries(1.0).into()]),
            arr(&[]),
        ),
        (
            "min_entries_string",
            pipe(string(), [min_entries(3.0).into()]),
            s("ab"),
        ),
        (
            "min_entries_message",
            pipe(object([]), [min_entries(1.0).message("need one").into()]),
            obj(&[]),
        ),
        (
            "max_length_string",
            pipe(string(), [max_length(2.0).into()]),
            s("abc"),
        ),
        (
            "max_length_array",
            pipe(array(num()), [max_length(1.0).into()]),
            arr(&[n(1.0), n(2.0)]),
        ),
        (
            "max_length_ok",
            pipe(string(), [non_empty().into(), max_length(3.0).into()]),
            s("abc"),
        ),
        ("strict_tuple_ok", pair(), arr(&[n(1.0), n(2.0)])),
        (
            "strict_tuple_extra",
            pair(),
            arr(&[n(1.0), n(2.0), n(3.0), n(4.0)]),
        ),
        ("strict_tuple_short", pair(), arr(&[n(1.0)])),
        (
            "strict_tuple_item_and_extra",
            pair(),
            arr(&[s("x"), n(2.0), n(3.0)]),
        ),
        (
            "strict_tuple_finite_and_extra",
            strict_tuple([fin()]),
            arr(&[n(f64::INFINITY), n(2.0)]),
        ),
        ("strict_tuple_not_array", strict_tuple([num()]), s("x")),
        (
            "strict_tuple_message",
            strict_tuple([num()]).message("one item"),
            arr(&[n(1.0), n(2.0)]),
        ),
        (
            "union_message_fn_untyped",
            union([string(), num()]).message_with(said),
            JsValue::Bool(true),
        ),
        (
            "union_message_fn_typed",
            union([
                pipe(num(), [min_value(5.0).into()]),
                pipe(num(), [max_value(1.0).into()]),
            ])
            .message_with(said),
            n(3.0),
        ),
        (
            "union_message_fn_single",
            union([num(), pipe(string(), [min_length(3.0).into()])]).message_with(said),
            s("ab"),
        ),
        (
            "union_message_fn_ok",
            union([string(), num()]).message_with(said),
            n(1.0),
        ),
        (
            "transform_rows_ok",
            paint_transform(),
            rows(&[1.0, 0.0, 0.0], &[0.0, 1.0, 0.0]),
        ),
        (
            "transform_rows_extra_row",
            paint_transform(),
            arr(&[
                arr(&[n(1.0), n(0.0), n(0.0)]),
                arr(&[n(0.0), n(1.0), n(0.0)]),
                arr(&[n(0.0), n(0.0), n(1.0)]),
            ]),
        ),
        (
            "transform_rows_extra_value",
            paint_transform(),
            rows(&[1.0, 0.0, 0.0, 9.0], &[0.0, 1.0, 0.0]),
        ),
        (
            "transform_rows_short",
            paint_transform(),
            rows(&[1.0, 0.0], &[0.0, 1.0, 0.0]),
        ),
        (
            "transform_rows_infinite",
            paint_transform(),
            rows(&[1.0, 0.0, f64::INFINITY], &[0.0, 1.0, 0.0]),
        ),
        ("transform_fields_ok", paint_transform(), fields(&[], 0.0)),
        (
            "transform_fields_extra",
            paint_transform(),
            fields(&[("x", n(1.0))], 0.0),
        ),
        (
            "transform_fields_nan",
            paint_transform(),
            fields(&[], f64::NAN),
        ),
        ("transform_string", paint_transform(), s("x")),
        ("transform_null", paint_transform(), JsValue::Null),
    ]
}

fn fin() -> Schema {
    pipe(number(), [finite().into()])
}

fn pair() -> Schema {
    strict_tuple([number(), number()])
}

/// The script's `said`: reads the issue's `received` and nested issues.
fn said(issue: &Issue) -> String {
    let count = issue
        .issues
        .as_ref()
        .map_or("no".to_owned(), |all| all.len().to_string());
    format!("said {} with {count} issues", issue.received)
}

fn rows(a: &[f64], b: &[f64]) -> JsValue {
    let row = |r: &[f64]| arr(&r.iter().map(|x| n(*x)).collect::<Vec<_>>());
    arr(&[row(a), row(b)])
}

const MATRIX_KEYS: [&str; 6] = ["m00", "m01", "m02", "m10", "m11", "m12"];

fn fields(extra: &[(&str, JsValue)], m12: f64) -> JsValue {
    let mut items: Vec<(&str, JsValue)> = MATRIX_KEYS
        .iter()
        .zip([1.0, 0.0, 0.0, 0.0, 1.0, m12])
        .map(|(k, x)| (*k, n(x)))
        .collect();
    items.extend(extra.iter().cloned());
    obj(&items)
}

/// The script's `paintTransform` (`packages/scene-graph/src/paints/schema.ts`).
fn paint_transform() -> Schema {
    let row = || strict_tuple([fin(), fin(), fin()]);
    let to_fields = transform(|rows| {
        let JsValue::Array(rows) = rows else {
            return rows;
        };
        let cells = rows.iter().flat_map(|row| match row {
            JsValue::Array(items) => items.clone(),
            _ => Vec::new(),
        });
        let mut out = JsObject::new();
        for (key, value) in MATRIX_KEYS.iter().zip(cells) {
            out.insert(*key, value);
        }
        JsValue::Object(out)
    });
    let matrix = strict_object(MATRIX_KEYS.map(|k| (k, fin())));
    union([
        pipe(strict_tuple([row(), row()]), [to_fields.into()]),
        matrix,
    ])
    .message_with(|issue| {
        format!(
            "Expected [[a, b, c], [d, e, f]] or {{ m00, m01, m02, m10, m11, m12 }} but received {}",
            issue.received
        )
    })
}

/// The script's `tree`: an object whose `children` hold more of itself through `lazy`.
fn tree() -> Schema {
    object([
        ("name", string()),
        ("children", optional(array(lazy(|_| tree())))),
    ])
}

fn entries2() -> Schema {
    pipe(record(string(), number()), [min_entries(2.0).into()])
}

#[test]
fn safe_parse_matches_valibot() {
    let expected = expected();
    for (name, schema, input) in cases() {
        let want = &expected[name];
        if let Some(error) = want.get("thrown").and_then(Value::as_str) {
            assert_eq!(
                try_safe_parse(&schema, input),
                Err(error.to_owned()),
                "case {name}"
            );
        } else {
            assert_eq!(result(&safe_parse(&schema, input)), *want, "case {name}");
        }
    }
}

#[test]
fn abort_early_and_is() {
    let expected = expected();
    let ab = object([("a", number()), ("b", number())]);
    let config = Config {
        abort_early: true,
        abort_pipe_early: false,
    };
    let early = safe_parse_with(&ab, obj(&[("a", s("x")), ("b", s("y"))]), config);
    assert_eq!(result(&early), expected["abort_early"]);
    assert_eq!(
        json!(is(&ab, &obj(&[("a", n(1.0)), ("b", s("y"))]))),
        expected["is_false"]
    );
    assert_eq!(
        json!(is(&ab, &obj(&[("a", n(1.0)), ("b", n(2.0))]))),
        expected["is_true"]
    );
}

#[test]
fn parse_json_error_kind() {
    let r = safe_parse(&pipe(string(), [parse_json().into()]), s("{"));
    let issues = r.issues.unwrap_or_default();
    let got: Vec<Value> = issues
        .iter()
        .map(|i| json!([i.kind, i.type_, i.expected]))
        .collect();
    assert_eq!(Value::Array(got), expected()["parse_json_error"]);
    // The text is V8's own (`js_json::parse_error`).
    assert_eq!(
        issues[0].received,
        "\"Expected property name or '}' in JSON at position 1 (line 1 column 2)\""
    );
}
