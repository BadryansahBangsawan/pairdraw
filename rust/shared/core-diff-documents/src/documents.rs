//! `documents.ts`: page matching by name and a patch per page.

use serde_json::Value;
use serde_json::json;

use scene_graph::scene::Graph;
use scene_graph::types::JsString;

use crate::format::format_operations;
use crate::operations::operations;
use crate::projection::{DiffMatch, ProjectOptions, ProjectedNode, jsx_for, project_tree};
use crate::text::js_text;

/// `page` limits the diff to one page by name; `depth` bounds each page tree (default: unlimited).
pub struct DiffOptions {
    pub page: Option<String>,
    pub depth: f64,
}

impl Default for DiffOptions {
    fn default() -> Self {
        DiffOptions {
            page: None,
            depth: f64::INFINITY,
        }
    }
}

pub struct PageDiff {
    pub name: String,
    pub status: &'static str,
    pub diff: Option<String>,
}

pub struct DocumentDiff {
    pub pages: Vec<PageDiff>,
    /// All page patches joined, or `None` when no page that both documents have differs.
    pub diff: Option<String>,
    /// Whether the documents differ, including pages only one of them has.
    pub changed: bool,
}

impl DocumentDiff {
    #[must_use]
    pub fn to_json(&self) -> Value {
        let pages = self
            .pages
            .iter()
            .map(|page| {
                json!({
                    "name": page.name,
                    "status": page.status,
                    "diff": page.diff,
                })
            })
            .collect::<Vec<_>>();
        json!({ "pages": pages, "diff": self.diff, "changed": self.changed })
    }
}

fn page_ids(graph: &Graph) -> Vec<(String, JsString)> {
    graph
        .get_pages(false)
        .iter()
        .filter_map(|id| {
            graph.node(id).map(|node| {
                let name = node.name.value().map_or_else(String::new, js_text);
                (name, id.clone())
            })
        })
        .collect()
}

fn page_status(before: bool, after: bool, diff: Option<&String>) -> &'static str {
    if !before {
        "added"
    } else if !after {
        "removed"
    } else if diff.is_some() {
        "changed"
    } else {
        "unchanged"
    }
}

fn page_diff(
    before: &ProjectedNode,
    after: &ProjectedNode,
    after_graph: &Graph,
) -> Result<Option<String>, String> {
    let mut jsx = |id: &str| jsx_for(after_graph, id);
    let operations = operations(before, after, &mut jsx)?;
    Ok(if operations.is_empty() {
        None
    } else {
        Some(format_operations(&operations))
    })
}

/// `diffDocuments(before, after, options)`.
///
/// # Errors
/// A reader's or printer's error while projecting or writing a page.
pub fn diff_documents(
    before: &Graph,
    after: &Graph,
    options: &DiffOptions,
) -> Result<DocumentDiff, String> {
    let before_pages = page_ids(before);
    let after_pages = page_ids(after);
    let mut names: Vec<String> = Vec::new();
    for (name, _) in before_pages.iter().chain(after_pages.iter()) {
        if !names.iter().any(|existing| existing == name) {
            names.push(name.clone());
        }
    }
    let lookup = |pages: &[(String, JsString)], name: &str| {
        pages
            .iter()
            .find(|(page, _)| page == name)
            .map(|(_, id)| id.clone())
    };
    let project = ProjectOptions {
        match_: DiffMatch::Path,
        depth: options.depth,
    };
    let mut pages = Vec::new();
    for name in names {
        if let Some(page) = &options.page
            && page != &name
        {
            continue;
        }
        let before_page = lookup(&before_pages, &name);
        let after_page = lookup(&after_pages, &name);
        let from = match &before_page {
            Some(id) => project_tree(before, id, &project)?,
            None => None,
        };
        let to = match &after_page {
            Some(id) => project_tree(after, id, &project)?,
            None => None,
        };
        let diff = match (&from, &to) {
            (Some(from), Some(to)) => page_diff(from, to, after)?,
            _ => None,
        };
        let status = page_status(before_page.is_some(), after_page.is_some(), diff.as_ref());
        pages.push(PageDiff { name, status, diff });
    }
    let patches: Vec<&String> = pages.iter().filter_map(|page| page.diff.as_ref()).collect();
    let diff = if patches.is_empty() {
        None
    } else {
        Some(
            patches
                .iter()
                .map(|patch| patch.as_str())
                .collect::<Vec<_>>()
                .join("\n"),
        )
    };
    let changed = pages.iter().any(|page| page.status != "unchanged");
    Ok(DocumentDiff {
        pages,
        diff,
        changed,
    })
}
