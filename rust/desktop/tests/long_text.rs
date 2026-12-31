//! A long text takes time in proportion to its length wherever its glyphs are made: in a save, in
//! an export and in a picture of it.

use std::time::{Duration, Instant};

use pairdraw_desktop::document::Document;
use pairdraw_desktop::export::{ExportRequestOptions, ExportTarget, export_target};
use scene_graph::types::{JsString, decode_node_patch};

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

/// Makes something of `sentence` repeated to `LENGTH` characters and to twice that. A busy machine
/// only ever slows a run down, so the fastest of several counts.
fn takes_twice_as_long(what: &str, sentence: &str, more: &str, make: fn(&mut Document) -> Vec<u8>) {
    // A picture loads the text's font, which a file only shapes with when it is there.
    export(&mut document(sentence, sentence.len(), more).0, "png");
    let mut fastest = [Duration::MAX; 2];
    let mut ratio = f64::MAX;
    for round in 0..6 {
        for (fastest, length) in fastest.iter_mut().zip([LENGTH, 2 * LENGTH]) {
            let mut document = document(sentence, length, more).0;
            document.layout(None).expect("layout");
            let start = Instant::now();
            let made = make(&mut document);
            *fastest = start.elapsed().min(*fastest);
            assert!(!made.is_empty(), "{what}");
        }
        ratio = fastest[1].as_secs_f64() / fastest[0].as_secs_f64();
        if round > 1 && ratio < DOUBLE {
            return;
        }
    }
    panic!("{what}: twice the text takes {ratio:.1} times as long, {fastest:?}");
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
