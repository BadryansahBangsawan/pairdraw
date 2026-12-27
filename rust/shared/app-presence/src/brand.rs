//! Which agent it is: told from the name its MCP client introduces itself with.

/// The agents Pairdraw knows by their logo, colour and name.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Brand {
    ClaudeCode,
    Codex,
    Gemini,
    Cursor,
    Omp,
    /// Any other client: a neutral plug, and the name the client gives.
    Other,
}

/// The longest name shown for a client that Pairdraw does not know.
const MAX_NAME: usize = 40;

impl Brand {
    /// The brand of a client by `clientInfo.name`: Claude Code says `claude-code`, Codex
    /// `codex-mcp-client`, Gemini CLI `gemini-cli-mcp-client`, Cursor `cursor-vscode` and omp
    /// `omp-coding-agent`. Only the leading words count, so `my-cursor-theme` stays unknown.
    pub fn of(client: &str) -> Brand {
        let lower = client.trim().to_lowercase();
        let mut words = lower
            .split(|c: char| !c.is_ascii_alphanumeric())
            .filter(|word| !word.is_empty());
        match (words.next(), words.next()) {
            (Some("claude"), Some("code")) => Brand::ClaudeCode,
            (Some("codex"), _) => Brand::Codex,
            (Some("gemini"), _) => Brand::Gemini,
            (Some("cursor"), _) => Brand::Cursor,
            (Some("omp"), _) => Brand::Omp,
            _ => Brand::Other,
        }
    }

    /// The brand's own name; `None` for a client Pairdraw does not know.
    pub fn name(self) -> Option<&'static str> {
        match self {
            Brand::ClaudeCode => Some("Claude Code"),
            Brand::Codex => Some("Codex"),
            Brand::Gemini => Some("Gemini"),
            Brand::Cursor => Some("Cursor"),
            Brand::Omp => Some("omp"),
            Brand::Other => None,
        }
    }

    /// The short word the app stores and draws the brand by, as in the notes left for an agent;
    /// empty for a client Pairdraw does not know.
    pub fn id(self) -> &'static str {
        match self {
            Brand::ClaudeCode => "claude",
            Brand::Codex => "codex",
            Brand::Gemini => "gemini",
            Brand::Cursor => "cursor",
            Brand::Omp => "omp",
            Brand::Other => "",
        }
    }

    /// The brand's colour as `0xRRGGBB` (the approved boards); `None` for the neutral plug.
    pub fn color(self) -> Option<u32> {
        match self {
            Brand::ClaudeCode => Some(0x00D9_7757),
            Brand::Codex => Some(0x005B_6BFF),
            Brand::Gemini => Some(0x0031_86FF),
            Brand::Cursor | Brand::Omp => Some(0x0014_1512),
            Brand::Other => None,
        }
    }
}

/// What an agent is called: its brand's name, else the name its client gives, as one short line.
pub fn display_name(client: &str) -> String {
    if let Some(name) = Brand::of(client).name() {
        return name.to_owned();
    }
    let plain = crate::questions::plain_line(client);
    if plain.is_empty() {
        return "Agent".to_owned();
    }
    plain.chars().take(MAX_NAME).collect()
}
