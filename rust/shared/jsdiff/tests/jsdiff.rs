//! Expected results come from jsdiff 8.0.4 under Node: `cases.json` is written by
//! `generate.mjs` next to this file (run from the worktree root:
//! `node rust/shared/jsdiff/tests/generate.mjs`).

use jsdiff::*;
use serde_json::Value;

fn text(value: &Value) -> Vec<u16> {
    match value {
        Value::String(s) => s.encode_utf16().collect(),
        Value::Array(items) => items
            .iter()
            .map(|n| n.as_u64().and_then(|n| u16::try_from(n).ok()).unwrap_or(0))
            .collect(),
        _ => Vec::new(),
    }
}

fn optional(value: &Value) -> Option<Vec<u16>> {
    (!value.is_null()).then(|| text(value))
}

fn cases() -> Value {
    serde_json::from_str(include_str!("cases.json")).unwrap()
}

#[test]
fn patches_match_jsdiff() {
    let cases = cases();
    let patches = cases["patches"].as_array().unwrap();
    assert_eq!(patches.len(), 92);
    for case in patches {
        let options = PatchOptions {
            context: usize::try_from(case["context"].as_u64().unwrap()).unwrap(),
            header_options: (case["headers"] == "file").then_some(FILE_HEADERS_ONLY),
        };
        let patch = create_two_files_patch(
            &text(&case["oldName"]),
            &text(&case["newName"]),
            &text(&case["old"]),
            &text(&case["new"]),
            optional(&case["oldHeader"]).as_deref(),
            optional(&case["newHeader"]).as_deref(),
            options,
        );
        assert_eq!(
            patch.map(|p| String::from_utf16_lossy(&p)),
            Some(String::from_utf16_lossy(&text(&case["patch"]))),
            "{}",
            case["name"]
        );
        assert_eq!(
            create_two_files_patch(
                &text(&case["oldName"]),
                &text(&case["newName"]),
                &text(&case["old"]),
                &text(&case["new"]),
                optional(&case["oldHeader"]).as_deref(),
                optional(&case["newHeader"]).as_deref(),
                options,
            ),
            Some(text(&case["patch"])),
            "{} (code units)",
            case["name"]
        );
    }
}

#[test]
fn changes_match_jsdiff() {
    let cases = cases();
    let lists = cases["changes"].as_array().unwrap();
    assert_eq!(lists.len(), 23);
    for case in lists {
        let expected: Vec<Change> = case["changes"]
            .as_array()
            .unwrap()
            .iter()
            .map(|c| Change {
                count: usize::try_from(c["count"].as_u64().unwrap()).unwrap(),
                added: c["added"].as_bool().unwrap(),
                removed: c["removed"].as_bool().unwrap(),
                value: text(&c["value"]),
            })
            .collect();
        assert_eq!(
            diff_lines(&text(&case["old"]), &text(&case["new"])),
            Some(expected),
            "{}",
            case["name"]
        );
    }
}

#[test]
fn tokenizer_keeps_separators_with_their_lines() {
    let values = |old: &str, new: &str| {
        let (old, new): (Vec<u16>, Vec<u16>) =
            (old.encode_utf16().collect(), new.encode_utf16().collect());
        diff_lines(&old, &new)
            .unwrap()
            .into_iter()
            .map(|change| (change.count, String::from_utf16_lossy(&change.value)))
            .collect::<Vec<_>>()
    };
    assert_eq!(values("", ""), []);
    assert_eq!(
        values("a\r\nb\rc\n\n", "a\r\nb\rc\n\n"),
        [(3, "a\r\nb\rc\n\n".to_owned())]
    );
    assert_eq!(values("\r\r\n", "\r\r\n"), [(1, "\r\r\n".to_owned())]);
}

#[test]
fn format_moves_empty_hunks_one_line_up() {
    let patch = StructuredPatch {
        old_file_name: text(&Value::from("a")),
        new_file_name: text(&Value::from("a")),
        old_header: None,
        new_header: None,
        hunks: vec![Hunk {
            old_start: 1,
            old_lines: 0,
            new_start: 1,
            new_lines: 1,
            lines: vec![text(&Value::from("+x"))],
        }],
    };
    let expected = format!(
        "Index: a\n{}\n--- a\n+++ a\n@@ -0,0 +1,1 @@\n+x\n",
        "=".repeat(67)
    );
    assert_eq!(
        String::from_utf16_lossy(&format_patch(&patch, None)),
        expected
    );
    assert_eq!(
        String::from_utf16_lossy(&format_patch(&patch, Some(OMIT_HEADERS))),
        "@@ -0,0 +1,1 @@\n+x\n"
    );
}
