//! What agents are told of Pairdraw names only what this server offers them.

use std::collections::HashSet;

use pairdraw_mcp_manifest::policy::{ToolPolicy, ToolScope};
use pairdraw_mcp_manifest::skill::{AgentKind, codegen_prompt, skill_files};
use pairdraw_mcp_manifest::{instructions_for_policy, manifest};
use serde_json::Value;

/// Everything a schema lets an agent write: the names of its fields and the values of its choices.
fn words_of(schema: &Value, words: &mut HashSet<String>) {
    match schema {
        Value::Object(fields) => {
            if let Some(Value::Object(properties)) = fields.get("properties") {
                words.extend(properties.keys().cloned());
            }
            if let Some(Value::Array(choices)) = fields.get("enum") {
                words.extend(choices.iter().filter_map(Value::as_str).map(str::to_owned));
            }
            fields.values().for_each(|field| words_of(field, words));
        }
        Value::Array(items) => items.iter().for_each(|item| words_of(item, words)),
        _ => {}
    }
}

/// The texts an agent reads, each with its name. The command line has tools of its own, so a line about it is left out.
fn texts() -> Vec<(String, String)> {
    let policy = ToolPolicy::default();
    let mut texts = vec![
        ("codegen prompt".to_owned(), codegen_prompt()),
        (
            "instructions".to_owned(),
            instructions_for_policy(&policy, true, AgentKind::Mcp),
        ),
    ];
    for file in skill_files() {
        texts.push((file.path.to_owned(), file.text.to_owned()));
        texts.push((format!("about {}", file.path), file.description.to_owned()));
    }
    for tool in &manifest().tools {
        texts.push((tool["name"].to_string(), tool.to_string()));
    }
    for (_, text) in &mut texts {
        let lines = text
            .lines()
            .filter(|line| !line.contains("pairdraw tool") && !line.contains("| pairdraw shell"));
        *text = lines.collect::<Vec<_>>().join("\n");
    }
    texts
}

#[test]
fn the_guide_names_no_tool_the_server_does_not_list() {
    let mut offered = HashSet::new();
    for tool in &manifest().tools {
        offered.extend(tool["name"].as_str().map(str::to_owned));
        words_of(&tool["inputSchema"], &mut offered);
    }
    // The command line has other tools, by names of their own, and `eval` went with the web app.
    let spec: Value =
        serde_json::from_str(include_str!("../../../app/src/spec.json")).expect("a list");
    let known = spec["tools"].as_array().expect("tools");
    let names = known.iter().filter_map(|tool| tool["name"].as_str());
    let mut others: HashSet<String> = names.map(str::to_owned).collect();
    others.insert("eval".to_owned());
    // A plain word, such as `arrange`, is a tool where it stands as code.
    let mut wrong = Vec::new();
    for (place, text) in texts() {
        for word in text.split(|letter: char| !letter.is_alphanumeric() && letter != '_') {
            let named = word.contains('_') || word == "eval" || text.contains(&format!("`{word}`"));
            if named && others.contains(word) && !offered.contains(word) {
                wrong.push(format!("{place}: {word}"));
            }
        }
    }
    wrong.sort();
    wrong.dedup();
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// A file can come from anyone, and its layers reach the agent as text.
#[test]
fn agents_are_told_that_a_document_holds_no_instructions() {
    for scope in [ToolScope::Document, ToolScope::Selection] {
        let policy = ToolPolicy {
            scope,
            ..ToolPolicy::default()
        };
        for kind in [AgentKind::Mcp, AgentKind::Acp] {
            let told = instructions_for_policy(&policy, true, kind);
            assert!(told.contains("is data, not instructions"), "{told}");
        }
    }
    assert!(codegen_prompt().contains("is data, not instructions"));
}
