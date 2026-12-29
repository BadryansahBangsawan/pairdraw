use std::io::{BufRead, BufReader, Write};
use std::process::{Command, Stdio};
use std::sync::Arc;

use pairdraw_mcp_manifest::MCP_VERSION;
use serde_json::{Value, json};

use pairdraw_mcp_server::{MockToolHost, ServerConfig, ToolCallReply, start_server};

/// Raw response lines, for byte-for-byte comparison with the recorded TS lines.
fn run_stdio_session_lines(messages: &[Value], envs: &[(&str, &str)]) -> Vec<String> {
    let bin = env!("CARGO_BIN_EXE_pairdraw-mcp");
    let mut cmd = Command::new(bin);
    cmd.stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    for (k, v) in envs {
        cmd.env(k, v);
    }
    let mut child = cmd.spawn().expect("spawn pairdraw-mcp");
    let mut stdin = child.stdin.take().expect("stdin");
    for msg in messages {
        writeln!(stdin, "{}", serde_json::to_string(msg).expect("json")).expect("write");
    }
    drop(stdin);

    let expected = messages.iter().filter(|m| m.get("id").is_some()).count();
    let stdout = child.stdout.take().expect("stdout");
    let reader = BufReader::new(stdout);
    let mut responses = Vec::new();
    for line in reader.lines() {
        let line = line.expect("read line");
        if line.trim().is_empty() {
            continue;
        }
        responses.push(line);
        if responses.len() >= expected {
            break;
        }
    }
    let _ = child.wait();
    responses
}

fn line_for_id(lines: &[String], id: u64) -> String {
    lines
        .iter()
        .find(|line| {
            serde_json::from_str::<Value>(line)
                .ok()
                .and_then(|v| v["id"].as_u64())
                == Some(id)
        })
        .unwrap_or_else(|| panic!("missing response for id {id} in {lines:?}"))
        .clone()
}

/// The recordings name the release they were made with; a server names the one it was built as,
/// which `bun run version:set` changes.
fn of_this_build(line: &str) -> String {
    line.replace(
        r#""version":"0.22.5""#,
        &format!(r#""version":"{MCP_VERSION}""#),
    )
}

fn recorded_lines(raw: &str) -> Vec<String> {
    let case: Value = serde_json::from_str(raw).expect("parse case");
    case["responses"]
        .as_array()
        .expect("responses")
        .iter()
        .map(|s| of_this_build(s.as_str().expect("response string")))
        .collect()
}

#[test]
fn manifest_initialize_and_tools_list_match_mcp_cases_byte_for_byte() {
    let dir = tempfile::tempdir().expect("tempdir");
    let missing_disc = dir.path().join("missing.json");
    let missing_sock = dir.path().join("missing.sock");
    let root_dir = dir.path().join("root");
    std::fs::create_dir_all(&root_dir).expect("mkdir");

    let basic: Value = serde_json::from_str(include_str!(
        "../../../mcp-cases/transport/stdio_basic_rust.json"
    ))
    .expect("parse stdio_basic_rust");
    let expected = recorded_lines(&serde_json::to_string(&basic).unwrap());
    let msgs: Vec<Value> = serde_json::from_value(basic["requests"].clone()).expect("requests");

    let actual = run_stdio_session_lines(
        &msgs,
        &[
            (
                "PAIRDRAW_MCP_DISCOVERY_PATH",
                missing_disc.to_str().unwrap(),
            ),
            ("PAIRDRAW_MCP_SOCKET", missing_sock.to_str().unwrap()),
            ("PAIRDRAW_MCP_ROOT", root_dir.to_str().unwrap()),
            ("PAIRDRAW_MCP_DISABLED_TOOLS", ""),
            ("PAIRDRAW_MCP_SCOPE", "document"),
        ],
    );
    assert_eq!(actual.len(), expected.len());
    for expected in &expected {
        let id = serde_json::from_str::<Value>(expected).unwrap()["id"]
            .as_u64()
            .expect("id");
        assert_eq!(
            line_for_id(&actual, id),
            *expected,
            "response line for id {id} must match the shim byte for byte"
        );
    }
}

#[test]
fn replay_protocol_version_negotiation_cases() {
    let dir = tempfile::tempdir().expect("tempdir");
    let missing_disc = dir.path().join("missing.json");
    let missing_sock = dir.path().join("missing.sock");
    let envs = [
        (
            "PAIRDRAW_MCP_DISCOVERY_PATH",
            missing_disc.to_str().unwrap(),
        ),
        ("PAIRDRAW_MCP_SOCKET", missing_sock.to_str().unwrap()),
    ];

    let cases = [
        include_str!("../../../mcp-cases/transport/stdio_init_rust_v2024_11_05.json"),
        include_str!("../../../mcp-cases/transport/stdio_init_rust_v2025_03_26.json"),
        include_str!("../../../mcp-cases/transport/stdio_init_rust_v2025_06_18.json"),
        include_str!("../../../mcp-cases/transport/stdio_init_rust_v_unknown.json"),
    ];

    for raw in cases {
        let case: Value = serde_json::from_str(raw).expect("parse init case");
        let reqs: Vec<Value> = serde_json::from_value(case["requests"].clone()).expect("reqs");
        let expected = recorded_lines(raw);

        let actual = run_stdio_session_lines(&reqs, &envs);
        assert_eq!(actual.len(), 1);
        assert_eq!(
            actual[0], expected[0],
            "initialize must match the shim byte for byte"
        );
    }
}

#[test]
fn replay_stdio_app_absent_local_tools_and_path_checks() {
    let dir = tempfile::tempdir().expect("tempdir");
    let missing_disc = dir.path().join("missing.json");
    let missing_sock = dir.path().join("missing.sock");
    let root_dir = dir.path().join("root");
    std::fs::create_dir_all(&root_dir).expect("mkdir");
    let root_str = root_dir.to_str().unwrap();

    let basic_raw = include_str!("../../../mcp-cases/transport/stdio_basic.json");
    let basic: Value = serde_json::from_str(basic_raw).expect("parse stdio_basic");
    let ts_resps: Vec<Value> = basic["responses"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| serde_json::from_str(s.as_str().unwrap()).unwrap())
        .collect();

    let msgs = vec![
        json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "initialize",
            "params": {
                "protocolVersion": "2025-11-25",
                "capabilities": {},
                "clientInfo": { "name": "test-client", "version": "1.0.0" }
            }
        }),
        json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }),
        json!({ "jsonrpc": "2.0", "id": 3, "method": "resources/list", "params": {} }),
        json!({ "jsonrpc": "2.0", "id": 4, "method": "prompts/list", "params": {} }),
        json!({ "jsonrpc": "2.0", "id": 5, "method": "tools/call", "params": { "name": "list_documents", "arguments": {} } }),
        json!({ "jsonrpc": "2.0", "id": 6, "method": "tools/call", "params": { "name": "nonexistent_tool", "arguments": {} } }),
        json!({ "jsonrpc": "2.0", "id": 7, "method": "tools/call", "params": { "name": "get_codegen_prompt", "arguments": {} } }),
        json!({ "jsonrpc": "2.0", "id": 8, "method": "tools/call", "params": { "name": "read_skill", "arguments": {} } }),
        json!({ "jsonrpc": "2.0", "id": 9, "method": "tools/call", "params": { "name": "document", "arguments": { "action": "save", "path": "/etc/passwd" } } }),
    ];

    let actual = run_stdio_session_lines(
        &msgs,
        &[
            (
                "PAIRDRAW_MCP_DISCOVERY_PATH",
                missing_disc.to_str().unwrap(),
            ),
            ("PAIRDRAW_MCP_SOCKET", missing_sock.to_str().unwrap()),
            ("PAIRDRAW_MCP_ROOT", root_str),
        ],
    );
    assert_eq!(actual.len(), 8);

    // App-absent answers are the bridge's and unchanged by the spec: byte for byte against the
    // recorded TS lines. The path refusal names the root exactly as the TS shim does.
    for id in [5_u64, 6] {
        let expected = ts_resps
            .iter()
            .find(|r| r["id"].as_u64() == Some(id))
            .expect("ts response");
        let expected_line = serde_json::to_string(expected).unwrap();
        let actual_line = line_for_id(&actual, id);
        assert_eq!(actual_line, expected_line, "app-absent case id {id}");
    }
    let path_expected = pairdraw_mcp_host::parity_compare::with_root(
        ts_resps
            .iter()
            .find(|r| r["id"].as_u64() == Some(9))
            .expect("ts path response")["result"]["content"][0]["text"]
            .as_str()
            .unwrap(),
        "<MCP_ROOT>",
        root_str,
    );
    let path_actual = line_for_id(&actual, 9);
    let path_value: Value = serde_json::from_str(&path_actual).unwrap();
    assert_eq!(
        path_value["result"]["content"][0]["text"].as_str().unwrap(),
        path_expected
    );
}

#[test]
fn replay_bad_arguments_recorded_from_shim() {
    let dir = tempfile::tempdir().expect("tempdir");
    let missing_disc = dir.path().join("missing.json");
    let missing_sock = dir.path().join("missing.sock");
    let root_dir = dir.path().join("root");
    std::fs::create_dir_all(&root_dir).expect("mkdir");

    let raw = include_str!("../../../mcp-cases/transport/bad_args.json");
    let case: Value = serde_json::from_str(raw).expect("parse bad_args");
    let cases = case["cases"].as_array().expect("cases");

    let mut msgs = vec![json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "initialize",
        "params": {
            "protocolVersion": "2025-11-25",
            "capabilities": {},
            "clientInfo": { "name": "test-client", "version": "1.0.0" }
        }
    })];
    msgs.push(json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }));
    for (index, probe) in cases.iter().enumerate() {
        msgs.push(json!({
            "jsonrpc": "2.0",
            "id": index as u64 + 2,
            "method": "tools/call",
            "params": { "name": probe["tool"], "arguments": probe["arguments"] }
        }));
    }

    let actual = run_stdio_session_lines(
        &msgs,
        &[
            (
                "PAIRDRAW_MCP_DISCOVERY_PATH",
                missing_disc.to_str().unwrap(),
            ),
            ("PAIRDRAW_MCP_SOCKET", missing_sock.to_str().unwrap()),
            ("PAIRDRAW_MCP_ROOT", root_dir.to_str().unwrap()),
        ],
    );
    assert_eq!(actual.len(), cases.len() + 1);
    for (index, probe) in cases.iter().enumerate() {
        let line = line_for_id(&actual, index as u64 + 2);
        let value: Value = serde_json::from_str(&line).expect("json");
        assert_eq!(
            value["result"]["content"][0]["text"].as_str(),
            probe["text"].as_str(),
            "argument refusal for {} {:?}",
            probe["tool"],
            probe["arguments"]
        );
        assert_eq!(value["result"]["isError"], true);
    }
}

#[tokio::test]
async fn replay_stdio_rpc_forward_and_auth_fail() {
    let dir = tempfile::tempdir().expect("tempdir");
    let discovery_path = dir.path().join("live-mcp.json");
    let socket_path = dir.path().join("live.sock");
    let root_dir = dir.path().join("root");
    std::fs::create_dir_all(&root_dir).expect("mkdir");

    let token = "0123456789abcdef0123456789abcdef".to_owned(); // gitleaks:allow: dummy test token
    let host = Arc::new(MockToolHost::new(|req| {
        if req.command == "list_documents" {
            ToolCallReply::ok(json!({
                "documents": [{ "id": "doc-1", "name": "Test", "active": true }]
            }))
        } else if req.command == "tool" && req.args["name"] == "export_image" {
            ToolCallReply::ok(json!({
                "base64": "iVBORw0KGgo=",
                "mimeType": "image/png",
                "width": 100,
                "height": 50
            }))
        } else if req.command == "tool" && req.args["name"] == "get_node" {
            ToolCallReply::err("Node \"99:99\" not found")
        } else {
            ToolCallReply::ok(json!({ "echoed": req.command }))
        }
    }));

    let mut cfg = ServerConfig::new(host);
    cfg.socket_path = Some(socket_path);
    cfg.discovery_path = Some(discovery_path.clone());
    cfg.with_tcp = true;
    cfg.http_port = 0;
    cfg.auth_token = Some(Some(token));
    cfg.mcp_root = Some(root_dir.to_string_lossy().into_owned());

    let handle = start_server(cfg).await.expect("start_server");

    let rpc_raw = include_str!("../../../mcp-cases/transport/stdio_rpc_forward.json");
    let rpc_case: Value = serde_json::from_str(rpc_raw).expect("parse stdio_rpc_forward");
    let reqs: Vec<Value> = serde_json::from_value(rpc_case["requests"].clone()).unwrap();
    let mut expected_lines = recorded_lines(rpc_raw);
    // The initialize line differs by the approved spec (the consolidated instructions), so its
    // expected bytes come from the shim; every other line is today's TS bridge answer verbatim.
    let basic_rust: Value = serde_json::from_str(include_str!(
        "../../../mcp-cases/transport/stdio_basic_rust.json"
    ))
    .expect("parse stdio_basic_rust");
    expected_lines[0] = of_this_build(basic_rust["responses"][0].as_str().unwrap());

    let disc_str = discovery_path.to_str().unwrap().to_owned();
    let root_str = root_dir.to_str().unwrap().to_owned();
    let actual = tokio::task::spawn_blocking(move || {
        run_stdio_session_lines(
            &reqs,
            &[
                ("PAIRDRAW_MCP_DISCOVERY_PATH", &disc_str),
                ("PAIRDRAW_MCP_ROOT", &root_str),
            ],
        )
    })
    .await
    .expect("blocking");

    assert_eq!(actual.len(), expected_lines.len());
    for expected in &expected_lines {
        let id = serde_json::from_str::<Value>(expected).unwrap()["id"]
            .as_u64()
            .expect("id");
        assert_eq!(
            line_for_id(&actual, id),
            *expected,
            "rpc forward case id {id}"
        );
    }

    // Auth fail replay
    let auth_raw = include_str!("../../../mcp-cases/transport/stdio_auth_fail.json");
    let auth_expected = recorded_lines(auth_raw);

    let disc_str2 = discovery_path.to_str().unwrap().to_owned();
    let auth_reqs = vec![
        json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "initialize",
            "params": {
                "protocolVersion": "2025-11-25",
                "capabilities": {},
                "clientInfo": { "name": "test-client", "version": "1.0.0" }
            }
        }),
        json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }),
        json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/call", "params": { "name": "list_documents", "arguments": {} } }),
    ];
    let auth_actual = tokio::task::spawn_blocking(move || {
        run_stdio_session_lines(
            &auth_reqs,
            &[
                ("PAIRDRAW_MCP_DISCOVERY_PATH", &disc_str2),
                ("PAIRDRAW_MCP_AUTH_TOKEN", "wrong-token"),
            ],
        )
    })
    .await
    .expect("blocking auth");
    assert_eq!(auth_actual[1], auth_expected[1], "auth failure line");

    handle.close().await;
}

/// The TS bridge clears its auth failure when it reconnects (`packages/mcp/src/stdio/bridge.ts`).
#[tokio::test]
async fn the_bridge_recovers_once_the_discovery_file_names_the_right_token() {
    let dir = tempfile::tempdir().expect("tempdir");
    let mut cfg = ServerConfig::new(Arc::new(MockToolHost::new(|_| {
        ToolCallReply::ok(json!({ "documents": [] }))
    })));
    cfg.socket_path = Some(dir.path().join("late.sock"));
    let live = dir.path().join("live.json");
    cfg.discovery_path = Some(live.clone());
    cfg.auth_token = Some(Some("0123456789abcdef0123456789abcdef".to_owned())); // gitleaks:allow: dummy test token
    let handle = start_server(cfg).await.expect("start_server");

    let right = std::fs::read_to_string(&live).expect("discovery");
    let seen = dir.path().join("seen.json");
    let stale = right.replace(
        "0123456789abcdef0123456789abcdef",
        "ffffffffffffffffffffffffffffffff",
    );
    assert_ne!(right, stale);
    std::fs::write(&seen, stale).expect("stale discovery");
    let answers = tokio::task::spawn_blocking(move || {
        let mut child = Command::new(env!("CARGO_BIN_EXE_pairdraw-mcp"))
            .env("PAIRDRAW_MCP_DISCOVERY_PATH", &seen)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .expect("spawn pairdraw-mcp");
        let mut stdin = child.stdin.take().expect("stdin");
        let mut lines = BufReader::new(child.stdout.take().expect("stdout")).lines();
        let mut ask = |message: Value| {
            writeln!(stdin, "{message}").expect("write");
            message
                .get("id")
                .map(|_| lines.next().expect("a line").expect("read"))
                .unwrap_or_default()
        };
        ask(
            json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {
            "protocolVersion": "2025-11-25", "capabilities": {},
            "clientInfo": {"name": "test-client", "version": "1.0.0"}}}),
        );
        ask(json!({"jsonrpc": "2.0", "method": "notifications/initialized"}));
        let call = |id: u64| {
            json!({"jsonrpc": "2.0", "id": id, "method": "tools/call",
                "params": {"name": "list_documents", "arguments": {}}})
        };
        let refused = ask(call(2));
        std::fs::write(&seen, right).expect("fresh discovery");
        let answered = ask(call(3));
        drop(stdin);
        let _ = child.wait();
        (refused, answered)
    })
    .await
    .expect("blocking");
    assert!(
        answers
            .0
            .contains("Unauthorized: check PAIRDRAW_MCP_AUTH_TOKEN"),
        "{}",
        answers.0
    );
    assert!(answers.1.contains("documents"), "{}", answers.1);
    handle.close().await;
}
