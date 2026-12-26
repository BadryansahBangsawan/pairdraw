//! Verdicts of the real xmldom 0.9.12 under Node, in `EXPECTED` (one JSON line each): for each
//! source, either the first non-warning `onError` level or a dump of `documentElement`
//! (`tagName`, `localName`, attributes as UTF-16 units, child node types, `textContent`). Made by
//! parsing each source with `new DOMParser({ onError })` whose handler throws on non-warnings.

use serde_json::{Value, json};

use crate::{Document, Level, NodeId, NodeKind, parse_from_string};

const EXPECTED: &str = r##"{"s":"<a/>","root":{"tag":"a","local":"a","attrs":[],"kids":[],"text":[]}}
{"s":"","level":"fatalError"}
{"s":"x","level":"fatalError"}
{"s":"<a>","level":"fatalError"}
{"s":"<a></b>","level":"fatalError"}
{"s":"<a/><b/>","level":"fatalError"}
{"s":"<a/></a>","root":{"tag":"a","local":"a","attrs":[],"kids":[],"text":[]}}
{"s":"<a/></a></a>","level":"error"}
{"s":"<a/></a><!--c-->","root":{"tag":"a","local":"a","attrs":[],"kids":[],"text":[]}}
{"s":"<a/> ","root":{"tag":"a","local":"a","attrs":[],"kids":[],"text":[]}}
{"s":" <a/>","level":"error"}
{"s":"﻿<a/>","level":"error"}
{"s":"<a b/>","root":{"tag":"a","local":"a","attrs":[["b",[98]]],"kids":[],"text":[]}}
{"s":"<a b c=\"1\"/>","root":{"tag":"a","local":"a","attrs":[["b",[98]],["c",[49]]],"kids":[],"text":[]}}
{"s":"<a b=c d=\"1\"/>","root":{"tag":"a","local":"a","attrs":[["b",[99]],["d",[49]]],"kids":[],"text":[]}}
{"s":"<a b= >","level":"fatalError"}
{"s":"<a b=\"1\" b=\"2\"/>","level":"fatalError"}
{"s":"<a b=\"<\"/>","level":"fatalError"}
{"s":"<a xmlns:p=\"u\" xmlns:q=\"u\" p:x=\"1\" q:x=\"2\" r=\"3\"/>","root":{"tag":"a","local":"a","attrs":[["xmlns:p",[117]],["xmlns:q",[117]],["q:x",[50]],["r",[51]]],"kids":[],"text":[]}}
{"s":"<p:a/>","level":"fatalError"}
{"s":"<p:a xmlns:p=\"u\"/>","root":{"tag":"p:a","local":"a","attrs":[["xmlns:p",[117]]],"kids":[],"text":[]}}
{"s":"<a xmlns:p=\"\"><p:b/></a>","level":"fatalError"}
{"s":"<xmlns/>","level":"fatalError"}
{"s":"<a xml:lang=\"en\"/>","root":{"tag":"a","local":"a","attrs":[["xml:lang",[101,110]]],"kids":[],"text":[]}}
{"s":"<a xmlns:xml=\"bad\"/>","root":{"tag":"a","local":"a","attrs":[["xmlns:xml",[98,97,100]]],"kids":[],"text":[]}}
{"s":"<a>&amp;&#65;&#x1F600;&#xD800;&#99999999999;&#x110000;& b</a>","root":{"tag":"a","local":"a","attrs":[],"kids":[{"type":3}],"text":[38,65,55357,56832,55296,62841,57343,56320,56320,38,32,98]}}
{"s":"<a>&bogus;</a>","level":"error"}
{"s":"<a>&amp</a>","level":"error"}
{"s":"<a>&aä;</a>","level":"error"}
{"s":"<a b=\"x\ty&#10; \r\n\"/>","root":{"tag":"a","local":"a","attrs":[["b",[120,32,121,10,32,32]]],"kids":[],"text":[]}}
{"s":"<?xml version=\"1.0\"?><a/>","root":{"tag":"a","local":"a","attrs":[],"kids":[],"text":[]}}
{"s":" <?xml version=\"1.0\"?><a/>","level":"fatalError"}
{"s":"<?XML version=\"1.0\"?><a/>","level":"fatalError"}
{"s":"<a><?xml x?></a>","level":"fatalError"}
{"s":"<!-- a -- b --><a/>","level":"fatalError"}
{"s":"<a/><![CDATA[x]]>","root":{"tag":"a","local":"a","attrs":[],"kids":[],"text":[]}}
{"s":"<![CDATA[x]]><a/>","level":"fatalError"}
{"s":"<a>t<![CDATA[c]]><!--n--><b>u</b>v</a>","root":{"tag":"a","local":"a","attrs":[],"kids":[{"type":3},{"type":4},{"type":8},{"tag":"b","local":"b","attrs":[],"kids":[{"type":3}],"text":[117]},{"type":3}],"text":[116,99,117,118]}}
{"s":"<!DOCTYPE a [<!ENTITY x \"y\"><!ELEMENT a (#PCDATA|b)*><!ATTLIST a b (x|y) \"x\"><?p q?>%pe;]><a/>","root":{"tag":"a","local":"a","attrs":[],"kids":[],"text":[]}}
{"s":"<!DOCTYPE a [<!BAD>]><a/>","level":"fatalError"}
{"s":"<!DOCTYPE a><!DOCTYPE b><a/>","level":"fatalError"}
{"s":"<a></a\nfoo>","level":"error"}
{"s":"<ab=\"1\"/>","root":{"tag":"a","local":"a","attrs":[["b",[49]]],"kids":[],"text":[]}}
{"s":"<a b=\"1\"/ >","root":{"tag":"a","local":"a","attrs":[["b",[49]]],"kids":[],"text":[]}}
{"s":"<a<b/>","level":"error"}
{"s":"<a:b:c xmlns:a=\"u\"/>","level":"error"}
{"s":"<ä𝌆/>","root":{"tag":"ä𝌆","local":"ä𝌆","attrs":[],"kids":[],"text":[]}}
"##;

fn dump(doc: &Document, id: NodeId) -> Value {
    let Some(e) = doc.element(id) else {
        let kind = match doc.node(id).map(|n| &n.kind) {
            Some(NodeKind::Text(_)) => 3,
            Some(NodeKind::CData(_)) => 4,
            Some(NodeKind::ProcessingInstruction(_)) => 7,
            Some(NodeKind::Comment(_)) => 8,
            _ => 0,
        };
        return json!({ "type": kind });
    };
    let attrs: Vec<Value> = e
        .attributes
        .iter()
        .map(|a| json!([a.name, a.value]))
        .collect();
    let kids: Vec<Value> = doc.children(id).iter().map(|&c| dump(doc, c)).collect();
    json!({
        "tag": e.tag_name,
        "local": e.local_name,
        "attrs": attrs,
        "kids": kids,
        "text": doc.text_content(id),
    })
}

#[test]
fn matches_xmldom_verdicts_and_trees() {
    let mut checked = 0;
    for line in EXPECTED.lines() {
        let expected: Value = serde_json::from_str(line).expect("fixture line");
        let source = expected["s"].as_str().expect("source");
        let actual = match parse_from_string(source) {
            Ok(doc) => {
                let root = doc.document_element().expect("root");
                json!({ "s": source, "root": dump(&doc, root) })
            }
            Err(e) => {
                let level = match e.level {
                    Level::Error => "error",
                    Level::FatalError => "fatalError",
                };
                json!({ "s": source, "level": level })
            }
        };
        assert_eq!(actual, expected, "source {source:?}");
        checked += 1;
    }
    assert_eq!(checked, 47);
}

#[test]
fn normalizes_line_endings() {
    let text = crate::normalize_line_endings("a\r\nb\r\u{85}c\rd\u{85}e\u{2028}f\u{2029}g");
    assert_eq!(text, "a\nb\nc\nd\ne\nf\ng");
}

#[test]
fn reads_the_text_of_deeply_nested_elements() {
    let depth = 200_000;
    let source = format!(
        "{}b{}",
        "<e>a".repeat(depth),
        "</e>c".repeat(depth - 1) + "</e>"
    );
    let doc = parse_from_string(&source).expect("well-formed");
    let text = doc.text_content(doc.document_element().expect("root"));
    let expected = "a".repeat(depth) + "b" + &"c".repeat(depth - 1);
    assert_eq!(String::from_utf16_lossy(&text), expected);
}
