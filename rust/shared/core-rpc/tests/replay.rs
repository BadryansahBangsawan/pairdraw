//! The answers of the TypeScript commands (`record.ts`, `answers.json.gz`) against the port's:
//! the same graphs, commands and arguments, compared value for value and key for key in order.

use std::io::Read as _;

use core_editor::e9::open_session_with_fonts;
use core_rpc::{FontStatusSource, Host, execute, web_app_result};
use fig_session::Populate;
use scene_graph::scene::Graph;
use serde_json::{Value, json};

fn answers() -> Value {
    let mut text = String::new();
    flate2::read::GzDecoder::new(&include_bytes!("answers.json.gz")[..])
        .read_to_string(&mut text)
        .expect("gzip");
    serde_json::from_str(&text).expect("JSON")
}

fn script_graph(script: &Value) -> Graph {
    sg_script::build_graph(&script.to_string(), |script, graph, name, op| {
        sg_variable_ops::variable_ops(script, graph, name, op)
            .or_else(|| sg_instance_ops::instance_ops(script, graph, name, op))
    })
    .expect("graph")
}

/// The graph of a recorded source and the diagnostics its reader reported.
fn graph_of(source: &Value) -> (Graph, Vec<Value>) {
    let Some(file) = source["fig"].as_str() else {
        let diagnostics = source["diagnostics"].as_array().cloned();
        return (script_graph(&source["script"]), diagnostics.expect("list"));
    };
    let path = format!(
        "{}/../../parity/fixtures/{file}",
        env!("CARGO_MANIFEST_DIR")
    );
    let populate = if source["all"] == json!(true) {
        Populate::All
    } else {
        Populate::FirstPage
    };
    let bytes = std::fs::read(path).expect("fixture");
    let (session, _, _) = open_session_with_fonts(&bytes, populate).expect("session");
    let diagnostics = session.diagnostics().to_vec();
    (session.graph, diagnostics)
}

/// The answer as text, so that the order of the keys counts, an error with its own mark.
fn shown(answer: &Result<Value, String>) -> String {
    match answer {
        Ok(value) => value.to_string(),
        Err(message) => format!("error: {message}"),
    }
}

/// A recorded answer: read first, as JSON has several spellings of one number.
fn recorded(text: &str) -> Value {
    serde_json::from_str(text).expect("JSON")
}

/// Where two answers part, or `None` for equal ones.
fn difference(expected: &str, actual: &str) -> Option<String> {
    if expected == actual {
        return None;
    }
    let at = expected
        .chars()
        .zip(actual.chars())
        .take_while(|(left, right)| left == right)
        .count();
    let near =
        |text: &str| -> String { text.chars().skip(at.saturating_sub(80)).take(240).collect() };
    Some(format!(
        "\n  expected {}\n  actual   {}",
        near(expected),
        near(actual)
    ))
}

/// The font manager of `record.ts`.
struct Fonts;

impl FontStatusSource for Fonts {
    fn loaded_source(&self, family: &str, style: &str) -> Option<String> {
        match (family, style) {
            ("Inter", "Regular") => Some("bundled".to_owned()),
            ("Roboto", "Bold") => Some("local".to_owned()),
            _ => None,
        }
    }
    fn is_family_loaded(&self, family: &str) -> bool {
        matches!(family, "Inter" | "Roboto")
    }
    fn unavailable_reason(&self, family: &str, _: &str) -> Option<String> {
        (family == "Roboto").then(|| "not-found".to_owned())
    }
}

#[test]
fn answers_as_the_typescript_commands_do() {
    let answers = answers();
    let mut count = 0;
    let mut different = Vec::new();
    for source in answers["graphs"].as_array().expect("graphs") {
        let name = source["name"].as_str().expect("name");
        let (graph, diagnostics) = graph_of(source);
        let host = Host {
            diagnostics: &diagnostics,
            fonts: None,
        };
        let mut check =
            |what: &str, expected: &Result<Value, String>, actual: &Result<Value, String>| {
                if let Some(text) = difference(&shown(expected), &shown(actual)) {
                    different.push(format!("{name}: {what}{text}"));
                }
            };
        for case in source["cases"].as_array().expect("cases") {
            count += 1;
            let command = case["command"].as_str().expect("command");
            let args = &case["args"];
            let expected = match (case["ok"].as_str(), case["error"].as_str()) {
                (Some(text), None) => Ok(recorded(text)),
                (None, Some(message)) => Err(message.to_owned()),
                _ => panic!("{case}"),
            };
            let unknown = || Err(format!("Unknown command: {command}"));
            let awaited = execute(&graph, command, args, &host).unwrap_or_else(unknown);
            check(&format!("{command} {args}"), &expected, &awaited);
            let sent = web_app_result(&graph, command, args, &host).unwrap_or_else(unknown);
            let promised = case["late"] == json!(true);
            let expected = if promised { Ok(json!({})) } else { expected };
            check(
                &format!("{command} {args}, as the web app sends"),
                &expected,
                &sent,
            );
        }
        let host = Host {
            fonts: Some(&Fonts),
            ..host
        };
        let faces = execute(&graph, "font-status", &json!({}), &host).expect("known");
        let expected = Ok(recorded(source["faces"].as_str().expect("faces")));
        check("font-status with a font manager", &expected, &faces);
    }
    assert!(count > 1900, "{count} answers");
    assert!(
        different.is_empty(),
        "{} differences in {count} answers\n{}",
        different.len(),
        different.join("\n")
    );
}

/// `node` cuts a text after 200 UTF-16 units, which can halve an emoji. The app then sends
/// `"\ud83d…"`; a Rust string has U+FFFD in its place.
#[test]
fn half_an_emoji_becomes_the_replacement_character() {
    let text = format!("{}😀", "x".repeat(199));
    let graph = script_graph(&json!([
        { "op": "createNodeWithId", "id": "1:1", "type": "TEXT", "parent": "0:2",
          "overrides": { "text": text } }
    ]));
    let answer = execute(&graph, "node", &json!({ "id": "1:1" }), &Host::default())
        .expect("known")
        .expect("answer");
    assert_eq!(
        answer["text"].as_str(),
        Some(format!("{}\u{fffd}…", "x".repeat(199)).as_str())
    );
}
