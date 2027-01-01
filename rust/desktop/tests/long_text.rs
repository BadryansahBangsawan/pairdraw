//! A long text takes time in proportion to its length wherever its glyphs are made: in a save, in
//! an export and in a picture of it, when it is opened, when an agent
//! writes it and with each letter typed into it.

use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use pairdraw_desktop::document::Document;
use pairdraw_desktop::export::{ExportRequestOptions, ExportTarget, export_target};
use pairdraw_desktop::mcp::DesktopMcpBridge;
use pairdraw_desktop::{Modifiers, PointerKind, headless_app, headless_shell, headless_window};
use pairdraw_mcp_server::ToolCallRequest;
use scene_graph::types::{JsString, decode_node_patch};
use serde_json::{Value, json};
use slint::ComponentHandle as _;

/// How much longer twice the text may take. In proportion is 2; every character reading the whole
/// text again is 4.
const DOUBLE: f64 = 2.8;

/// A document with one text of about `length` characters: `sentence` over and over.
fn document(sentence: &str, length: usize, more: &str) -> (Document, JsString) {
    let mut document = Document::blank().expect("a document");
    let page = document.first_page().expect("a page");
    let text = sentence.repeat(length / sentence.encode_utf16().count());
    let text = serde_json::to_string(&text).expect("json");
    let patch = format!(r#"{{"text":{text},"fontSize":14,"width":600,"height":100{more}}}"#);
    let patch = decode_node_patch(&patch).expect("patch");
    let id = document
        .graph_mut()
        .create_node("TEXT", &page, &patch)
        .expect("a text");
    (document, id)
}

fn save(document: &mut Document) -> Vec<u8> {
    document.fig_bytes("Long", None).expect("saved")
}

fn export(document: &mut Document, format: &str) -> Vec<u8> {
    let page_id = document.first_page().expect("a page");
    export_target(
        document.graph_mut(),
        &page_id.clone(),
        &ExportTarget::Page { page_id },
        format,
        &ExportRequestOptions {
            pdf_clock_millis: Some(0),
            pdf_utc_offset_minutes: Some(0),
            pdf_pinned_random: Some(0.5),
            ..ExportRequestOptions::default()
        },
        None,
    )
    .expect("exported")
    .main_bytes
}

/// A picture loads the text's font. A file only shapes with it when it is there, and without it nothing is measured.
fn load_font(sentence: &str, more: &str) {
    export(&mut document(sentence, sentence.len(), more).0, "png");
}

/// Makes something of `sentence` repeated to `LENGTH` characters and to twice that.
fn takes_twice_as_long(what: &str, sentence: &str, more: &str, make: fn(&mut Document) -> Vec<u8>) {
    load_font(sentence, more);
    in_proportion(what, |length| {
        let mut document = document(sentence, length, more).0;
        document.layout(None).expect("layout");
        let start = Instant::now();
        let made = make(&mut document);
        let took = start.elapsed();
        assert!(!made.is_empty(), "{what}");
        took
    });
}

/// Compares how long `work` takes for `LENGTH` characters and for twice that. A busy machine only ever slows a run
/// down, so the fastest of several counts.
fn in_proportion(what: &str, mut work: impl FnMut(usize) -> Duration) {
    /// One at a time: the other tests of this file would slow a run down as well.
    static ALONE: Mutex<()> = Mutex::new(());
    let _alone = ALONE.lock().unwrap_or_else(PoisonError::into_inner);
    let mut fastest = [Duration::MAX; 2];
    let mut ratio = f64::MAX;
    for round in 0..6 {
        for (fastest, length) in fastest.iter_mut().zip([LENGTH, 2 * LENGTH]) {
            *fastest = work(length).min(*fastest);
        }
        ratio = fastest[1].as_secs_f64() / fastest[0].as_secs_f64();
        if round > 1 && ratio < DOUBLE {
            println!("{what}: {fastest:?}");
            return;
        }
    }
    panic!("{what}: twice the text takes {ratio:.1} times as long, {fastest:?}");
}

/// A folder with an empty document, for the tests that need a window.
struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let folder = std::env::temp_dir().join(format!("pairdraw-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&folder).expect("a folder");
        std::fs::write(
            folder.join("empty.pen"),
            r#"{"version":"2.8","children":[]}"#,
        )
        .expect("a document");
        Self(folder)
    }

    fn open(&self) {
        let path = self.0.join("empty.pen");
        pairdraw_desktop::open_headless(&path.to_string_lossy(), 1280.0, 800.0).expect("open");
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

const LENGTH: usize = 40_000;
const WORDS: &str = "The quick brown fox jumps over the lazy dog. ";
const EMOJI: &str = "The \u{1f44d}\u{1f3fd} and 1\u{fe0f}\u{20e3} x. ";

#[test]
fn saving_a_long_text() {
    takes_twice_as_long("words", WORDS, "", save);
    takes_twice_as_long("emoji", EMOJI, "", save);
    let lined = r#","textCase":"UPPER","textDecoration":"UNDERLINE""#;
    takes_twice_as_long("capitals", WORDS, lined, save);
}

#[test]
fn a_picture_of_a_long_text() {
    takes_twice_as_long("png", EMOJI, "", |document| export(document, "png"));
}

#[test]
fn exporting_a_long_text() {
    takes_twice_as_long("svg", WORDS, "", |document| export(document, "svg"));
    takes_twice_as_long("pdf", WORDS, "", |document| export(document, "pdf"));
}

/// An agent draws a long text and then writes another one into it, until the window shows it.
fn an_agent_writes_a_long_text() {
    let folder = Folder::new("agent");
    let mut bridge = DesktopMcpBridge::default();
    let mut call = |tool: &str, args: Value| {
        let agent = json!({ "session": "s", "kind": "mcp", "client": "a-client" });
        let request = ToolCallRequest {
            command: "tool".to_owned(),
            args: json!({ "name": tool, "args": args, "agent": agent }),
            cancelled: Arc::default(),
        };
        let shell = headless_shell().expect("shell");
        let reply = bridge.handle_request(&mut shell.borrow_mut(), request);
        assert!(reply.ok, "{tool}: {:?}", reply.error);
        reply.result.expect("a result")
    };
    for (what, sentence) in [("words", WORDS), ("emoji", EMOJI)] {
        in_proportion(&format!("an agent's {what}"), |length| {
            folder.open();
            let window = headless_window().expect("window");
            let units = sentence.encode_utf16().count();
            let text = sentence.repeat(length / units);
            let jsx = format!("<Text w={{600}} size={{14}}>{{{}}}</Text>", json!(text));
            let start = Instant::now();
            let made = call("render", json!({ "jsx": jsx }));
            window.window().take_snapshot().expect("a picture");
            let args = json!({ "id": made["id"], "text": format!("{text}x") });
            call("set_text", args);
            window.window().take_snapshot().expect("a picture");
            let took = start.elapsed();
            let node = call("get_node", json!({ "id": made["id"] }));
            assert!(
                node["height"]
                    .as_f64()
                    .is_some_and(|height| height > 5_000.0),
                "no lines"
            );
            took
        });
    }
}

#[test]
fn opening_a_long_text() {
    load_font(EMOJI, "");
    in_proportion("opening", |length| {
        let bytes = save(&mut document(EMOJI, length, "").0);
        let start = Instant::now();
        let mut opened = Document::open_fig(&bytes).expect("opens");
        opened.layout(None).expect("layout");
        start.elapsed()
    });
}

/// One letter typed at the end of a long text, until the window shows it.
fn typing_into_a_long_text() {
    let folder = Folder::new("typing");
    in_proportion("typing", |length| {
        folder.open();
        let shell = headless_shell().expect("shell");
        shell.borrow_mut().choose_tool("TEXT");
        for kind in [PointerKind::Move, PointerKind::Down, PointerKind::Up] {
            let mut shell = shell.borrow_mut();
            shell.canvas_pointer(kind, 600.0, 200.0, 0, Modifiers::default());
        }
        let window = headless_window().expect("window");
        let shows = |text: &str| {
            window.set_edit_text(text.into());
            shell.borrow_mut().text_edited(text, text.len(), text.len());
            window.window().take_snapshot().expect("a picture");
        };
        let text = WORDS.repeat(length / WORDS.len());
        shows(&text);
        let start = Instant::now();
        shows(&format!("{text}x"));
        let took = start.elapsed();
        let app = headless_app().expect("app");
        let app = app.borrow();
        let typed = app.input.text.as_ref().expect("typing");
        assert_eq!(typed.text.len(), text.len() + 1);
        took
    });
}

/// Both in one test: all windows of a process live on one thread.
#[test]
fn a_long_text_in_the_window() {
    let parts: [(&str, fn()); 2] = [
        ("agent", an_agent_writes_a_long_text),
        ("typing", typing_into_a_long_text),
    ];
    let failed: Vec<&str> = parts
        .into_iter()
        .filter(|(_, part)| std::panic::catch_unwind(part).is_err())
        .map(|(name, _)| name)
        .collect();
    assert!(failed.is_empty(), "failed: {failed:?}");
}
