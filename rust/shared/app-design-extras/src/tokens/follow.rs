//! `src/app/editor/tokens/follow.ts`: follows the stylesheet each document loaded into the store
//! records, from the moment it loads, and stops watching it when the store goes away. The UI
//! calls [`recorded_token_css`] on `preparation:finished` and [`stop_following_token_css`] on
//! store dispose.

use scene_graph::scene::Graph;
use scene_graph::scene::token_sources::read_token_sources;
use serde_json::Value;

use super::css_sync::{TokenCssHost, TokenCssState, restore_token_css_link, set_token_css_link};
use crate::from_js;

/// Loads that put a whole document in the store, after which its recorded link is followed.
const DOCUMENT_LOADS: [&str; 4] = [
    "document-open",
    "document-reload",
    "recovery-restore",
    "storage-open",
];

/// `followRecordedTokenCSS`: follows the stylesheet a document records once it is loaded,
/// watching it again if it was watched, and drops a link the new document does not record.
pub fn recorded_token_css(
    graph: &Graph,
    state: &mut TokenCssState,
    host: &mut impl TokenCssHost,
    result_status: &str,
    result_kind: Option<&str>,
) -> Result<(), String> {
    if result_status != "completed"
        || !result_kind.is_some_and(|kind| DOCUMENT_LOADS.contains(&kind))
    {
        return Ok(());
    }
    let recorded: Vec<Value> = read_token_sources(graph)
        .iter()
        .map(from_js)
        .filter(|source| source.get("kind").and_then(Value::as_str) == Some("css"))
        .collect();
    if recorded.is_empty() && !state.linked {
        return Ok(());
    }
    if let Some(link) = state.link.clone()
        && !recorded
            .iter()
            .any(|source| source.get("id").and_then(Value::as_str) == Some(link.id.as_str()))
    {
        set_token_css_link(state, host, None);
    }
    restore_token_css_link(graph, state, host)
}

/// `stopFollowingTokenCSS(store)`: stops watching the stylesheet a linked store follows.
pub fn stop_following_token_css(state: &mut TokenCssState, host: &mut impl TokenCssHost) {
    if !state.linked {
        return;
    }
    set_token_css_link(state, host, None);
}
