//! The clients Settings → MCP sets up, in the order it lists them.

use js_json::Json;

/// The command `npm install -g @pairdraw/mcp` puts on the PATH, which clients start.
pub const MCP_CLIENT_COMMAND: &str = "pairdraw-mcp";

/// The name every client knows the server by, so its tool names match the docs.
pub const MCP_CLIENT_ENTRY: &str = "pairdraw";

pub fn text(value: &str) -> Json {
    Json::Str(value.encode_utf16().collect())
}

pub fn object(entries: Vec<(&str, Json)>) -> Json {
    let mut out = Vec::new();
    for (key, value) in entries {
        js_json::set_key(&mut out, key.encode_utf16().collect(), value);
    }
    Json::Obj(out)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum McpClientId {
    ClaudeCode,
    ClaudeDesktop,
    Codex,
    GeminiCli,
    Opencode,
    Kiro,
    Cursor,
    VsCode,
    Agy,
    Omp,
}

impl McpClientId {
    /// The kebab-case id the webview and shell use.
    pub fn as_str(self) -> &'static str {
        match self {
            McpClientId::ClaudeCode => "claude-code",
            McpClientId::ClaudeDesktop => "claude-desktop",
            McpClientId::Codex => "codex",
            McpClientId::GeminiCli => "gemini-cli",
            McpClientId::Opencode => "opencode",
            McpClientId::Kiro => "kiro",
            McpClientId::Cursor => "cursor",
            McpClientId::VsCode => "vs-code",
            McpClientId::Agy => "agy",
            McpClientId::Omp => "omp",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Some(match id {
            "claude-code" => McpClientId::ClaudeCode,
            "claude-desktop" => McpClientId::ClaudeDesktop,
            "codex" => McpClientId::Codex,
            "gemini-cli" => McpClientId::GeminiCli,
            "opencode" => McpClientId::Opencode,
            "kiro" => McpClientId::Kiro,
            "cursor" => McpClientId::Cursor,
            "vs-code" => McpClientId::VsCode,
            "agy" => McpClientId::Agy,
            "omp" => McpClientId::Omp,
            _ => return None,
        })
    }
}

/// A client that keeps its servers in a JSON (with comments) object under `container`.
#[derive(Clone, Debug)]
pub enum McpFormat {
    Json {
        container: &'static str,
        entry: Json,
    },
    Toml,
}

#[derive(Clone, Debug)]
pub struct McpClient {
    pub id: McpClientId,
    /// The product's own name, which is not translated.
    pub name: &'static str,
    pub format: McpFormat,
    /// What the entry starts: [`MCP_CLIENT_COMMAND`], or the absolute path of the program the app
    /// ships.
    pub command: String,
}

fn empty_args() -> Json {
    Json::Arr(Vec::new())
}

/// The ids in the order Settings → MCP lists them.
pub const CLIENT_ORDER: [McpClientId; 10] = [
    McpClientId::ClaudeCode,
    McpClientId::ClaudeDesktop,
    McpClientId::Codex,
    McpClientId::GeminiCli,
    McpClientId::Agy,
    McpClientId::Opencode,
    McpClientId::Kiro,
    McpClientId::Cursor,
    McpClientId::VsCode,
    McpClientId::Omp,
];

/// The clients Settings → MCP sets up, in the order it lists them.
pub fn mcp_clients() -> Vec<McpClient> {
    CLIENT_ORDER.into_iter().map(mcp_client).collect()
}

pub fn mcp_client(id: McpClientId) -> McpClient {
    mcp_client_for(id, MCP_CLIENT_COMMAND)
}

/// The client, with an entry that starts `program`.
pub fn mcp_client_for(id: McpClientId, program: &str) -> McpClient {
    let command = || text(program);
    let owned = program.to_owned();
    match id {
        McpClientId::ClaudeCode => McpClient {
            id,
            name: "Claude Code",
            format: McpFormat::Json {
                container: "mcpServers",
                entry: object(vec![
                    ("type", text("stdio")),
                    ("command", command()),
                    ("args", empty_args()),
                ]),
            },
            command: owned,
        },
        McpClientId::ClaudeDesktop => McpClient {
            id,
            name: "Claude Desktop",
            format: McpFormat::Json {
                container: "mcpServers",
                entry: object(vec![("command", command())]),
            },
            command: owned,
        },
        McpClientId::Codex => McpClient {
            id,
            name: "Codex",
            format: McpFormat::Toml,
            command: owned,
        },
        McpClientId::GeminiCli => McpClient {
            id,
            name: "Gemini CLI",
            format: McpFormat::Json {
                container: "mcpServers",
                entry: object(vec![("command", command())]),
            },
            command: owned,
        },
        McpClientId::Agy => McpClient {
            id,
            name: "agy",
            format: McpFormat::Json {
                container: "mcpServers",
                entry: object(vec![("command", command())]),
            },
            command: owned,
        },
        McpClientId::Opencode => McpClient {
            id,
            name: "OpenCode",
            format: McpFormat::Json {
                container: "mcp",
                entry: object(vec![
                    ("type", text("local")),
                    ("command", Json::Arr(vec![command()])),
                    ("enabled", Json::Bool(true)),
                ]),
            },
            command: owned,
        },
        McpClientId::Kiro => McpClient {
            id,
            name: "Kiro",
            format: McpFormat::Json {
                container: "mcpServers",
                entry: object(vec![("command", command()), ("args", empty_args())]),
            },
            command: owned,
        },
        McpClientId::Cursor => McpClient {
            id,
            name: "Cursor",
            format: McpFormat::Json {
                container: "mcpServers",
                entry: object(vec![("command", command())]),
            },
            command: owned,
        },
        McpClientId::VsCode => McpClient {
            id,
            name: "VS Code",
            format: McpFormat::Json {
                container: "servers",
                entry: object(vec![("type", text("stdio")), ("command", command())]),
            },
            command: owned,
        },
        McpClientId::Omp => McpClient {
            id,
            name: "omp",
            format: McpFormat::Json {
                container: "mcpServers",
                entry: object(vec![
                    ("type", text("stdio")),
                    ("command", command()),
                    ("args", empty_args()),
                ]),
            },
            command: owned,
        },
    }
}
