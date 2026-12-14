//! `plan.ts`: which PDF pages an export makes, pure over the scene graph.

use scene_graph::scene::Graph;
use scene_graph::scene::geometry::ancestor_turn::VisualBounds;
use scene_graph::types::{JsString, NodeType};

/// Most pages one PDF may hold (`plan.ts:11`).
pub const MAX_PDF_PAGES: usize = 200;

/// One PDF page: these nodes of this design page, sized to their bounds (`plan.ts:15`).
#[derive(Clone, Debug, PartialEq)]
pub struct PdfPageSpec {
    pub page_id: JsString,
    pub node_ids: Vec<JsString>,
    /// Name of the frame or design page the PDF page comes from.
    pub label: Option<String>,
    /// A slice's box: the page content under it, clipped, is the page.
    pub clip: Option<VisualBounds>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PdfMode {
    Single,
    Frames,
    Pages,
}

/// `PDFPlanInput` (`plan.ts:23`).
#[derive(Clone, Debug)]
pub struct PdfPlanInput {
    pub mode: PdfMode,
    /// `single`: the nodes on the one PDF page. `frames`: one PDF page for each.
    pub ids: Option<Vec<JsString>>,
    /// `pages`: the design pages to export, in order.
    pub page_ids: Option<Vec<JsString>>,
    pub current_page_id: JsString,
}

/// `PDFPlanError` (`plan.ts:33`): the request names something missing or exports nothing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PdfPlanError(pub String);

impl std::fmt::Display for PdfPlanError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for PdfPlanError {}

fn node_visible(graph: &Graph, id: &JsString) -> bool {
    graph
        .node(id)
        .and_then(|node| node.visible.value().copied())
        .unwrap_or(false)
}

fn node_type(graph: &Graph, id: &JsString) -> Option<NodeType> {
    graph.node(id).and_then(|node| node.type_.value().copied())
}

fn node_name(graph: &Graph, id: &JsString) -> Option<String> {
    graph
        .node(id)
        .and_then(|node| node.name.value())
        .and_then(JsString::to_rust)
}

fn child_ids(graph: &Graph, id: &JsString) -> Vec<JsString> {
    graph
        .node(id)
        .and_then(|node| node.child_ids.value().cloned())
        .unwrap_or_default()
}

/// `pageIdOfNode` (`plan.ts:44`): the design page a node sits on, through its ancestors.
fn page_id_of_node(graph: &Graph, node_id: &JsString) -> Option<JsString> {
    let mut current = Some(node_id.clone());
    let mut guard = 0usize;
    while let Some(id) = current {
        guard += 1;
        if guard > 100_000 {
            return None;
        }
        let node = graph.node(&id)?;
        if node.type_.value() == Some(&NodeType::Canvas) {
            return Some(id);
        }
        current = node.parent_id.value().cloned().flatten();
    }
    None
}

fn visible_children(graph: &Graph, page_id: &JsString, include_slices: bool) -> Vec<JsString> {
    child_ids(graph, page_id)
        .into_iter()
        .filter(|id| {
            if !node_visible(graph, id) {
                return false;
            }
            include_slices || node_type(graph, id) != Some(NodeType::Slice)
        })
        .collect()
}

fn content_bounds(graph: &Graph, node_ids: &[JsString]) -> Result<Option<VisualBounds>, String> {
    scene_graph::scene::geometry::visual::compute_descendant_visual_bounds(
        node_ids,
        &|id| graph.node(id),
        &mut |id| {
            graph.node(id).map_or((0.0, 0.0), |node| {
                scene_graph::matrix::map_point(&graph.world_matrix_of(node), 0.0, 0.0)
            })
        },
    )
}

fn slice_page_spec(
    graph: &Graph,
    page_id: &JsString,
    slice_id: &JsString,
    clip: Option<VisualBounds>,
) -> Result<PdfPageSpec, String> {
    let slice = graph.node(slice_id);
    let page = graph.node(page_id);
    let clip = match clip {
        Some(clip) => Some(clip),
        None => content_bounds(graph, std::slice::from_ref(slice_id))?,
    };
    Ok(PdfPageSpec {
        page_id: page_id.clone(),
        node_ids: page
            .and_then(|node| node.child_ids.value().cloned())
            .unwrap_or_default(),
        label: slice
            .and_then(|node| node.name.value())
            .and_then(JsString::to_rust),
        clip,
    })
}

fn plan_single_pdf_page(graph: &Graph, input: &PdfPlanInput) -> Result<PdfPageSpec, String> {
    let ids = match &input.ids {
        Some(ids) if !ids.is_empty() => ids.clone(),
        _ => visible_children(graph, &input.current_page_id, false),
    };
    let slice_box = if ids.len() == 1 {
        core_svg_export::slice_region(graph, &ids)?
    } else {
        None
    };
    if let Some(slice_box) = slice_box
        && let Some(first) = ids.first()
    {
        let page_id =
            page_id_of_node(graph, first).unwrap_or_else(|| input.current_page_id.clone());
        return slice_page_spec(graph, &page_id, first, Some(slice_box));
    }
    Ok(PdfPageSpec {
        page_id: input.current_page_id.clone(),
        node_ids: ids,
        label: None,
        clip: None,
    })
}

fn plan_frame_pdf_pages(graph: &Graph, input: &PdfPlanInput) -> Result<Vec<PdfPageSpec>, String> {
    let ids = match &input.ids {
        Some(ids) if !ids.is_empty() => ids.clone(),
        _ => visible_children(graph, &input.current_page_id, true),
    };
    let mut specs = Vec::with_capacity(ids.len());
    for id in ids {
        let Some(node) = graph.node(&id) else {
            return Err(PdfPlanError(format!("Node \"{}\" not found", spelled(&id))).0);
        };
        let page_id = page_id_of_node(graph, &id).unwrap_or_else(|| input.current_page_id.clone());
        if node.type_.value() == Some(&NodeType::Slice) {
            specs.push(slice_page_spec(graph, &page_id, &id, None)?);
            continue;
        }
        specs.push(PdfPageSpec {
            page_id,
            node_ids: vec![id],
            label: node.name.value().and_then(JsString::to_rust),
            clip: None,
        });
    }
    Ok(specs)
}

fn plan_document_pdf_pages(
    graph: &Graph,
    input: &PdfPlanInput,
) -> Result<Vec<PdfPageSpec>, String> {
    let design_pages = graph.get_pages(false);
    let selected = match &input.page_ids {
        Some(page_ids) if !page_ids.is_empty() => {
            let mut selected = Vec::with_capacity(page_ids.len());
            for id in page_ids {
                if !design_pages.contains(id) {
                    return Err(PdfPlanError(format!("Page \"{}\" not found", spelled(id))).0);
                }
                selected.push(id.clone());
            }
            selected
        }
        _ => design_pages,
    };
    let mut specs = Vec::new();
    for page in selected {
        let ids = visible_children(graph, &page, false);
        if !ids.is_empty() {
            specs.push(PdfPageSpec {
                label: node_name(graph, &page),
                page_id: page,
                node_ids: ids,
                clip: None,
            });
        }
    }
    Ok(specs)
}

fn spelled(id: &JsString) -> String {
    id.to_rust().unwrap_or_else(|| id.spelled())
}

/// `planPDFPages` (`plan.ts:171`): the pages an export makes, or why it makes none.
pub fn plan_pdf_pages(
    graph: &Graph,
    input: &PdfPlanInput,
) -> Result<Vec<PdfPageSpec>, PdfPlanError> {
    let specs = match input.mode {
        PdfMode::Single => {
            let spec = plan_single_pdf_page(graph, input).map_err(PdfPlanError)?;
            vec![spec]
        }
        PdfMode::Frames => plan_frame_pdf_pages(graph, input).map_err(PdfPlanError)?,
        PdfMode::Pages => plan_document_pdf_pages(graph, input).map_err(PdfPlanError)?,
    };
    if specs.iter().all(|spec| spec.node_ids.is_empty()) {
        return Err(PdfPlanError("No visible nodes to export".to_owned()));
    }
    if specs.len() > MAX_PDF_PAGES {
        return Err(PdfPlanError(format!(
            "{} PDF pages requested, the limit is {MAX_PDF_PAGES}. Export fewer frames or pages.",
            specs.len()
        )));
    }
    Ok(specs)
}
