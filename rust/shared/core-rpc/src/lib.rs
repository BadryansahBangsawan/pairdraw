//! The read commands of `/rpc` (`packages/core/src/rpc/`): JSON arguments in, the JSON answer
//! out. The app and the CLI call [`execute`], the answer of the awaited command. The web app's
//! bridge (`src/app/automation/bridge/rpc-handler.ts`) forgets to await and sends `{}` for
//! `font-status`, `query` and `tokens`; [`web_app_result`] keeps that for the comparison with its
//! recordings, and nothing else calls it. The difference is deliberate.
//!
//! The commands themselves are `core_editor::e11::rpc`. This crate reads the arguments as
//! JavaScript reads them, wrong types included, and writes the answers as `JSON.stringify` does.
//! A lone surrogate, which JSON text can escape and a Rust string cannot hold, becomes U+FFFD.

#![forbid(unsafe_code)]

mod args;
mod json;

use core_editor::e8::value::V;
use core_editor::e11::{rpc, with_reader_diagnostics};
use core_editor::error::message_text;
use scene_graph::scene::Graph;
use serde_json::{Map, Value};

pub use core_font_readiness::FontStatusSource;

use args::Reader;

/// The commands [`execute`] answers.
pub const COMMANDS: [&str; 14] = [
    "info",
    "font-status",
    "pages",
    "tree",
    "find",
    "query",
    "node",
    "variables",
    "tokens",
    "analyze_colors",
    "analyze_typography",
    "analyze_spacing",
    "analyze_clusters",
    "analyze_overlaps",
];

/// What the commands read besides the graph.
#[derive(Clone, Copy, Default)]
pub struct Host<'a> {
    /// The reader's diagnostics of the document (`fig_session::Session::diagnostics`), for `info`.
    pub diagnostics: &'a [Value],
    /// The loaded fonts, for `font-status`; the caller loads the document's faces first. Without
    /// it the answer is the headless one, from the bundled fonts.
    pub fonts: Option<&'a dyn FontStatusSource>,
}

/// A command's failure: what `execute` throws, or what the promise it returned rejects with.
enum Failure {
    Thrown(String),
    Rejected(String),
}

/// `await executeRPCCommand(graph, name, args)`: the answer or the error's message; `None` for a
/// command that is not one of [`COMMANDS`].
pub fn execute(
    graph: &Graph,
    name: &str,
    args: &Value,
    host: &Host<'_>,
) -> Option<Result<Value, String>> {
    COMMANDS.contains(&name).then(|| {
        run(graph, name, args, host).map_err(|failure| match failure {
            Failure::Thrown(message) | Failure::Rejected(message) => message,
        })
    })
}

/// The `result` the web app sends for the command, or the error's message. `handleRPCFallback`
/// does not await the command, so the commands that return a promise (`font-status`, `query` and
/// `tokens`) answer `{}`, whatever the promise gives. Only the recorded comparison drives it.
pub fn web_app_result(
    graph: &Graph,
    name: &str,
    args: &Value,
    host: &Host<'_>,
) -> Option<Result<Value, String>> {
    match name {
        "font-status" | "query" => Some(Ok(Value::Object(Map::new()))),
        "tokens" => Some(match run(graph, name, args, host) {
            Err(Failure::Thrown(message)) => Err(message),
            Ok(_) | Err(Failure::Rejected(_)) => Ok(Value::Object(Map::new())),
        }),
        _ => execute(graph, name, args, host),
    }
}

fn run(graph: &Graph, name: &str, args: &Value, host: &Host<'_>) -> Result<Value, Failure> {
    let read = Reader::new(args);
    let command = |args: &rpc::Args| {
        rpc::execute(graph, name, args)
            .map_err(|error| Failure::Thrown(message_text(&error).to_owned()))
    };
    let answer = match name {
        "info" => {
            let diagnostics = host.diagnostics.iter().map(json::to_js_json).collect();
            with_reader_diagnostics(diagnostics, || command(&rpc::Args::default()))
        }
        "font-status" => match host.fonts {
            Some(fonts) => rpc::font_status_with(graph, fonts)
                .map_err(|error| Failure::Rejected(message_text(&error).to_owned())),
            None => command(&rpc::Args::default()),
        },
        "query" => read
            .command(name)
            .map_err(Failure::Thrown)
            .and_then(|args| command(&args))
            .map(|answer| match (read.selector_error(), &answer) {
                // The empty selector fails wherever another type would, with a page to search.
                (Some(message), V::Obj(_)) => V::Obj(vec![(units("error"), V::Str(message))]),
                _ => answer,
            }),
        "tokens" => {
            let args = read.command(name).map_err(Failure::Thrown)?;
            // An unknown type throws before the promise that refuses the collection.
            command(&args).and_then(|answer| match read.bad_collection() {
                Some(message) => Err(Failure::Rejected(message)),
                None => Ok(answer),
            })
        }
        "analyze_overlaps" => {
            let args = read.command(name).map_err(Failure::Thrown)?;
            if read.bad_node_types() && overlaps_have_page(graph, &args) {
                return Err(Failure::Thrown("raw.split is not a function".to_owned()));
            }
            command(&args)
        }
        _ => read
            .command(name)
            .map_err(Failure::Thrown)
            .and_then(|args| command(&args)),
    }?;
    Ok(json::from_v(&answer))
}

fn units(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

/// Whether `analyze_overlaps` finds the page it scans: the id asked for as it is, the page with
/// the name asked for, or the first page.
fn overlaps_have_page(graph: &Graph, args: &rpc::Args) -> bool {
    let named = |key: &str| {
        args.text
            .iter()
            .find(|(name, _)| *name == key)
            .map(|(_, text)| core_editor::js_trim(&text.0).to_vec())
            .filter(|text| !text.is_empty())
    };
    let pages = graph.get_pages(false);
    match (named("page_id"), named("page")) {
        (Some(_), _) => true,
        (None, Some(name)) => pages
            .iter()
            .filter_map(|id| graph.node(id))
            .any(|page| page.name.value().is_some_and(|text| text.0 == name)),
        (None, None) => !pages.is_empty(),
    }
}
