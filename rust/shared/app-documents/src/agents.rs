//! MCP agent session identity (`src/app/automation/agents.ts`).

use serde_json::{Map, Value};

pub const MAX_SESSION_ID: usize = 128;
pub const MAX_AGENT_CLIENT_LENGTH: usize = 40;
pub const AGENT_KINDS: [&str; 3] = ["mcp", "acp", "harness"];
pub const MCP_AGENT_IDLE_MS: u64 = 20_000;
pub const MCP_AGENT_GONE_MS: u64 = 10 * 60_000;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AgentSession {
    pub session: String,
    pub kind: String,
    pub client: Option<String>,
    pub chat: Option<String>,
    pub call: Option<String>,
}

impl AgentSession {
    pub fn to_json(&self) -> Value {
        let mut map = Map::new();
        map.insert("session".into(), Value::String(self.session.clone()));
        map.insert("kind".into(), Value::String(self.kind.clone()));
        if let Some(client) = &self.client {
            map.insert("client".into(), Value::String(client.clone()));
        }
        if let Some(chat) = &self.chat {
            map.insert("chat".into(), Value::String(chat.clone()));
        }
        if let Some(call) = &self.call {
            map.insert("call".into(), Value::String(call.clone()));
        }
        Value::Object(map)
    }
}

fn is_chat_id(text: &str) -> bool {
    (16..=64).contains(&text.len())
        && text
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

/// `readAgentSession`: unknown keys are dropped; invalid optional fields become absent; an invalid
/// session or kind rejects the whole value.
pub fn read_agent_session(value: &Value) -> Option<AgentSession> {
    let object = value.as_object()?;
    let session = object.get("session")?.as_str()?.to_owned();
    if session.is_empty() || session.chars().count() > MAX_SESSION_ID {
        return None;
    }
    let kind = object.get("kind")?.as_str()?;
    if !AGENT_KINDS.contains(&kind) {
        return None;
    }
    let client = object
        .get("client")
        .and_then(Value::as_str)
        .and_then(|text| {
            let trimmed = text.trim();
            if trimmed.chars().count() <= MAX_AGENT_CLIENT_LENGTH {
                Some(trimmed.to_owned())
            } else {
                None
            }
        });
    let chat = object
        .get("chat")
        .and_then(Value::as_str)
        .filter(|text| is_chat_id(text))
        .map(str::to_owned);
    let call = object.get("call").and_then(Value::as_str).and_then(|text| {
        if !text.is_empty() && text.chars().count() <= MAX_SESSION_ID {
            Some(text.to_owned())
        } else {
            None
        }
    });
    Some(AgentSession {
        session,
        kind: kind.to_owned(),
        client,
        chat,
        call,
    })
}

/// `attachCaller`: a missing agent is anonymous MCP; anonymous or CLI callers rest after a quiet
/// spell so their agent leaves the canvas.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AgentCaller {
    pub session: String,
    pub kind: String,
    pub client: Option<String>,
    pub chat: Option<String>,
    pub call: Option<String>,
    pub expires_quiet: bool,
}

pub fn attach_caller(agent: Option<&AgentSession>) -> AgentCaller {
    match agent {
        None => AgentCaller {
            session: "anonymous".into(),
            kind: "mcp".into(),
            client: None,
            chat: None,
            call: None,
            expires_quiet: true,
        },
        Some(agent) => {
            let expires_quiet =
                agent.session == "anonymous" || agent.client.as_deref() == Some("CLI");
            AgentCaller {
                session: agent.session.clone(),
                kind: agent.kind.clone(),
                client: agent.client.clone(),
                chat: agent.chat.clone(),
                call: agent.call.clone(),
                expires_quiet,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn reads_agent_session() {
        let session = read_agent_session(&json!({
            "session": "abc", "kind": "mcp", "client": " Claude ", "extra": 1
        }))
        .expect("valid");
        assert_eq!(session.client.as_deref(), Some("Claude"));
        assert_eq!(
            session.to_json(),
            json!({"session": "abc", "kind": "mcp", "client": "Claude"})
        );
        assert!(read_agent_session(&json!(true)).is_none());
        assert!(read_agent_session(&json!({"session": "", "kind": "mcp"})).is_none());
        assert!(read_agent_session(&json!({"session": "s", "kind": "bad"})).is_none());
        let session = read_agent_session(&json!({
            "session": "s", "kind": "acp", "chat": "0123456789abcdef"
        }))
        .expect("valid");
        assert_eq!(session.chat.as_deref(), Some("0123456789abcdef"));
        let session = read_agent_session(&json!({
            "session": "s", "kind": "harness", "chat": "xyz", "call": ""
        }))
        .expect("valid");
        assert!(session.chat.is_none());
        assert!(session.call.is_none());
    }

    #[test]
    fn attaches_anonymous_and_cli_callers() {
        let anonymous = attach_caller(None);
        assert_eq!(anonymous.session, "anonymous");
        assert!(anonymous.expires_quiet);
        let cli = attach_caller(Some(&AgentSession {
            session: "s".into(),
            kind: "mcp".into(),
            client: Some("CLI".into()),
            chat: None,
            call: None,
        }));
        assert!(cli.expires_quiet);
        let desktop = attach_caller(Some(&AgentSession {
            session: "s".into(),
            kind: "mcp".into(),
            client: Some("Pairdraw".into()),
            chat: None,
            call: None,
        }));
        assert!(!desktop.expires_quiet);
    }
}
