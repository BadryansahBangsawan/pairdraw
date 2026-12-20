//! `src/app/editor/tokens/copy.ts`: copies the document's variables as a stylesheet and names
//! what had to be left out. The clipboard and toasts are seams.

use scene_graph::scene::Graph;
use serde_json::Value;

use crate::text::ui_message;
use crate::tokens::sheet_patch::token_stylesheet;

/// The clipboard and toast calls `copyTokens` makes.
pub trait TokenCopyHost {
    /// `copyPendingText(css, FORMAT_LABELS[format])`; the label is `None` for a format
    /// `FORMAT_LABELS` has no entry for, which JS passes on as `undefined`.
    fn copy_pending_text(&mut self, text: &str, format_label: Option<&str>) -> Result<(), String>;
    fn notice(&mut self, level: NoticeLevel, message: &str);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoticeLevel {
    Info,
    Warning,
    Error,
}

fn text_of(units: &scene_graph::types::JsString) -> String {
    String::from_utf16_lossy(&units.0)
}

/// The variable, or the collection and mode, an issue is about.
pub fn issue_subject(graph: &Graph, issue: &Value) -> String {
    let variable_id = issue.get("variableId").and_then(Value::as_str);
    if let Some(id) = variable_id
        && let Some(variable) = graph
            .vars()
            .variables()
            .get(&scene_graph::types::JsString::from(id))
    {
        return text_of(&variable.name);
    }
    let collection_id = issue.get("collectionId").and_then(Value::as_str);
    let collection = collection_id.and_then(|id| {
        graph
            .vars()
            .collections()
            .get(&scene_graph::types::JsString::from(id))
    });
    let mode_id = issue.get("modeId").and_then(Value::as_str);
    let mode = collection.and_then(|collection| {
        collection
            .modes
            .iter()
            .find(|mode| mode_id.is_some_and(|id| text_of(&mode.mode_id) == id))
    });
    match (collection, mode) {
        (Some(collection), Some(mode)) => {
            format!("{}: {}", text_of(&collection.name), text_of(&mode.name))
        }
        _ => issue
            .get("message")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned(),
    }
}

fn uniq(values: Vec<String>) -> Vec<String> {
    let mut seen = std::collections::HashSet::new();
    values
        .into_iter()
        .filter(|value| seen.insert(value.clone()))
        .collect()
}

/// Copy the document's variables as a stylesheet, and name what had to be left out.
pub fn copy_tokens(
    graph: &Graph,
    format: &str,
    locale: &str,
    host: &mut impl TokenCopyHost,
) -> Result<(), String> {
    let format_label = match format {
        "css" => Some("CSS"),
        "tailwind" => Some("Tailwind CSS"),
        _ => None,
    };
    let (css, issues) = token_stylesheet(graph, format)?;
    // `copyPendingText` gets a promise of the CSS: a host sees the attempt even when the
    // stylesheet turns out empty and the promise rejects with NothingToCopyError. The browser
    // reports an empty stylesheet as its own error, which is not raised to the caller.
    let copy_result = host.copy_pending_text(&css, format_label);
    if let Err(error) = copy_result
        && !css.is_empty()
    {
        return Err(error);
    }
    if issues.is_empty() {
        return Ok(());
    }
    let names = uniq(
        issues
            .iter()
            .map(|issue| issue_subject(graph, issue))
            .collect(),
    );
    let message = ui_message(
        "notifications",
        "tokensLeftOut",
        locale,
        &[("names", names.join(", "))],
    );
    if let Some(message) = message {
        host.notice(NoticeLevel::Warning, &message);
    }
    Ok(())
}
