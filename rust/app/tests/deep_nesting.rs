//! A document nested deeper than the layout engine can lay out is refused, as the TypeScript CLI
//! refuses it (`packages/core/src/layout.ts:436`): one error line, exit code 1.

use std::process::Command;

const REFUSED: &str =
    "✗ Layers nest more than 128 auto-layout frames deep, which the layout engine cannot lay out.";

/// `command` on a file holding `text`: what the command wrote to stderr, and its exit code.
fn run(command: &str, file: &str, text: &str) -> (String, Option<i32>) {
    let path = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join(file);
    std::fs::write(&path, text).expect("write");
    let output = Command::new(env!("CARGO_BIN_EXE_pairdraw"))
        .arg(command)
        .arg(&path)
        .env("PAIRDRAW_RUST_ONLY", "1")
        .env("NO_COLOR", "1")
        .output()
        .expect("run");
    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_owned();
    (stderr, output.status.code())
}

/// A `.pen` document of `depth` frames, each inside the one before.
fn nested_pen(depth: usize, layout: &str) -> String {
    let frame =
        |i: usize| format!(r#"{{"type":"frame","id":"f{i}",{layout}"width":10,"height":10"#);
    let open: String = (1..depth).map(|i| frame(i) + r#","children":["#).collect();
    let close = "]}".repeat(depth - 1);
    format!(
        r#"{{"version":"2.8","children":[{open}{}}}{close}]}}"#,
        frame(0)
    )
}

#[test]
fn a_document_nested_200_frames_deep_is_refused_with_an_error() {
    let (stderr, code) = run("info", "deep200.pen", &nested_pen(200, ""));
    assert_eq!((stderr.as_str(), code), (REFUSED, Some(1)));
}

#[test]
fn a_document_nested_3000_frames_deep_is_refused_with_an_error() {
    let (stderr, code) = run("info", "deep3000.pen", &nested_pen(3000, ""));
    assert_eq!((stderr.as_str(), code), (REFUSED, Some(1)));
}

/// Without auto layout nothing refuses the nesting: the TS CLI opens the same document.
#[test]
fn a_document_nested_4000_frames_deep_without_auto_layout_opens() {
    let text = nested_pen(4000, r#""layout":"none","#);
    assert_eq!(run("info", "none4000.pen", &text), (String::new(), Some(0)));
}
