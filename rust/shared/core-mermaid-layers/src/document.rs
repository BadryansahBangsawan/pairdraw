//! `mermaidFormat.readDocument` (`mermaidToSceneGraph`): a Mermaid file as a design of its own.

use scene_graph::scene::Graph;
use scene_graph::types::{JsString, NodeField, NodePatch, Slot};

use crate::{Placement, add_flowchart};

/// A fresh graph with the flowchart's layers on its first page. The caller has installed the font
/// host the labels are measured with, and computes the layouts.
///
/// # Errors
/// The text holds no flowchart or does not parse, or the graph refuses a layer.
pub fn read_flowchart_document(text: &str) -> Result<Graph, String> {
    // `detectMermaidDiagram` (`packages/mermaid/src/detect.ts`), before anything is parsed.
    let code = mermaid::prepare_source(text).code;
    let first = code.trim_start();
    let flowchart = ["graph", "flowchart"].iter().any(|keyword| {
        first
            .strip_prefix(keyword)
            .is_some_and(|rest| !rest.starts_with(|c: char| c.is_ascii_alphanumeric() || c == '_'))
    });
    if !flowchart {
        return Err("Error: This file holds no Mermaid flowchart".to_owned());
    }
    let chart = mermaid::parse_flowchart(text).map_err(|error| format!("Error: {error}"))?;
    let mut graph = core_editor::e9::fresh_pen_graph()?;
    let page = graph
        .get_pages(false)
        .into_iter()
        .next()
        .ok_or_else(|| "A new document has no page".to_owned())?;
    if let Some(title) = &chart.title {
        graph.update_node(
            &page,
            NodePatch(vec![NodeField::Name(Slot::Value(JsString::from(
                title.as_str(),
            )))]),
        )?;
    }
    add_flowchart(&mut graph, &page, &chart, Placement::default())?;
    Ok(graph)
}
