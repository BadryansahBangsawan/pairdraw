//! The table of tools against the manifest the server lists.

use app_presence::tools::{ASK_TOOL, Layers, Work, call_kind, touched_layers};
use serde_json::{Value, json};

/// Every tool of the manifest, once for each `action` it takes, with the arguments that select it.
fn calls() -> Vec<(String, Value, bool)> {
    let manifest: Value =
        serde_json::from_str(include_str!("../../../mcp-cases/manifest.json")).expect("manifest");
    let mut calls = Vec::new();
    for tool in manifest["tools"].as_array().expect("tools") {
        let name = tool["name"].as_str().expect("a name").to_owned();
        let only_reads = tool["annotations"]["readOnlyHint"] == true;
        match tool["inputSchema"]["properties"]["action"]["enum"].as_array() {
            Some(actions) => {
                for action in actions {
                    calls.push((name.clone(), json!({ "action": action }), only_reads));
                }
            }
            None => calls.push((name, json!({}), only_reads)),
        }
    }
    calls
}

#[test]
fn every_tool_and_action_of_the_manifest_is_in_the_table() {
    let missing: Vec<String> = calls()
        .into_iter()
        .filter(|(tool, args, _)| call_kind(tool, args).is_none())
        .map(|(tool, args, _)| format!("{tool} {args}"))
        .collect();
    assert_eq!(
        missing,
        Vec::<String>::new(),
        "add these to `call_kind` in src/tools.rs"
    );
}

#[test]
fn the_manifest_offers_the_question_tool_under_the_tables_name() {
    assert!(calls().iter().any(|(tool, ..)| tool == ASK_TOOL));
}

#[test]
fn a_tool_that_only_reads_never_shows_as_drawing() {
    for (tool, args, only_reads) in calls() {
        let (work, _) = call_kind(&tool, &args).expect("in the table");
        if only_reads {
            assert!(
                matches!(work, Work::Reads | Work::Plans | Work::Asks),
                "{tool} {args} shows as {work:?}"
            );
        }
    }
}

#[test]
fn a_new_tool_or_action_is_unknown() {
    assert_eq!(call_kind("paint_the_town", &json!({})), None);
    assert_eq!(call_kind("page", &json!({ "action": "delete" })), None);
    assert_eq!(call_kind("page", &json!({})), None);
}

#[test]
fn the_arguments_decide_what_some_tools_do() {
    let kind = |tool: &str, args: Value| call_kind(tool, &args).expect("in the table");
    assert_eq!(
        kind("update_node", json!({"id": "1:2", "x": 4})).0,
        Work::Draws
    );
    assert_eq!(
        kind("update_node", json!({"id": "1:2", "text": "Hi"})).0,
        Work::Writes
    );
    assert_eq!(kind("lint", json!({})).0, Work::Reads);
    assert_eq!(kind("lint", json!({"fix": true})).0, Work::Draws);
    assert_eq!(kind("get_style", json!({})), (Work::Plans, Layers::None));
}

#[test]
fn the_layers_are_those_the_call_names_then_those_it_made() {
    let made = json!({"id": "9:1", "nodes": [{"id": "9:2"}, {"id": "9:1"}]});
    assert_eq!(
        touched_layers(
            "render",
            &json!({"parent_id": "1:2", "jsx": "<Frame/>"}),
            Some(&made)
        ),
        ["1:2", "9:1", "9:2"]
    );
    // What a reading call answers with is not what it worked at.
    assert_eq!(
        touched_layers("describe", &json!({"ids": ["1:2", "1:3"]}), Some(&made)),
        ["1:2", "1:3"]
    );
    assert_eq!(
        touched_layers(
            "find_nodes",
            &json!({"name": "Card"}),
            Some(&json!([{"id": "3:4"}]))
        ),
        ["3:4"]
    );
    assert_eq!(
        touched_layers("variables", &json!({"action": "create", "id": "V:1"}), None),
        Vec::<String>::new()
    );
}

#[test]
fn the_operations_of_a_batch_name_its_layers_also_as_text() {
    let operations = json!([{"id": "1:2", "props": {"x": 1}}, {"id": "1:3", "props": {}}]);
    let as_text = operations.to_string();
    for operations in [operations, Value::String(as_text)] {
        assert_eq!(
            touched_layers("batch_update", &json!({ "operations": operations }), None),
            ["1:2", "1:3"]
        );
    }
}
