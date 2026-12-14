//! `export.ts` and the page preparation of `prepare.ts`/`document.ts`: the page SVG per planned
//! spec, then one jsPDF document whose pages svg2pdf draws in the sandbox.

use std::time::Duration;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use core_font_host::FontHost;
use core_svg_export::{RenderColorSpace, SvgExportOptions};
use js_sandbox::{Limits, Sandbox};
use scene_graph::scene::Graph;
use scene_graph::scene::geometry::ancestor_turn::VisualBounds;
use serde_json::{Value, json};

use crate::dom::Dom;
use crate::fonts::{PdfFontEmbedding, PdfFontReport};
use crate::harness::{ADAPTER, ENTRY, PRELUDE};
use crate::plan::PdfPageSpec;
use crate::plan::plan_pdf_pages;

const BUNDLE: &str = include_str!("../vendor/pdf/pdf.bundle.js.txt");

/// The instant the recorder pins (`capture.ts` `FIXED_NOW`).
pub const PDF_CLOCK_MILLIS: i64 = 1_767_323_045_000;
/// The constant `Math.random` the recorder pins (`capture.ts` `PINNED_RANDOM`).
pub const PDF_PINNED_RANDOM: f64 = 0.5;

/// One page ready to draw: its markup and the size its content bounds give it.
#[derive(Clone, Debug, PartialEq)]
pub struct PreparedPage {
    pub spec: PdfPageSpec,
    pub svg: String,
    pub width: f64,
    pub height: f64,
}

/// What `renderPagesToPDFDetailed` returns (`export.ts:20`).
#[derive(Clone, Debug, PartialEq)]
pub struct PdfExportResult {
    pub data: Vec<u8>,
    /// The pages written, in order. Pages with nothing visible are skipped.
    pub pages: Vec<PdfPageOutput>,
    /// The embedding report, when fonts were planned.
    pub fonts: Option<PdfFontReport>,
    /// Faces the sandbox refused, which TS re-prepares the pages without (`export.ts:124`).
    pub refused: Vec<RefusedFace>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PdfPageOutput {
    pub label: Option<String>,
    pub width: f64,
    pub height: f64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RefusedFace {
    pub alias: String,
    pub reason: String,
}

/// The options `renderPagesToPDFDetailed` takes (`export.ts:24`), with the embedding already
/// planned as `document.ts` plans it.
#[derive(Clone, Debug, Default)]
pub struct PdfExportOptions {
    pub title: Option<String>,
    pub fonts: Option<PdfFontEmbedding>,
    pub clock_millis: Option<i64>,
    /// Minutes the pinned local time is ahead of UTC; the recorder's `TZ` sets it.
    pub utc_offset_minutes: Option<i32>,
    /// The constant `Math.random` returns, when no seed is given.
    pub pinned_random: Option<f64>,
    /// A mulberry32 seed for `Math.random` (`record.ts`'s sequence), resets at the entry point.
    pub random_seed: Option<u32>,
    pub timeout: Option<Duration>,
}

fn content_bounds(
    graph: &Graph,
    node_ids: &[scene_graph::types::JsString],
) -> Result<Option<VisualBounds>, String> {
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

/// `preparePage` (`export.ts:56`): each spec's SVG and size; a spec with nothing visible is
/// skipped.
pub fn prepare_pages(
    graph: &Graph,
    specs: &[PdfPageSpec],
    host: &FontHost,
    color_space: RenderColorSpace,
) -> Result<Vec<PreparedPage>, String> {
    let mut prepared = Vec::with_capacity(specs.len());
    for spec in specs {
        let options = SvgExportOptions {
            xml_declaration: false,
            color_space,
            ..SvgExportOptions::default()
        };
        let svg = match spec.clip {
            Some(clip) => {
                core_svg_export::render_region_svg(graph, &spec.page_id, &clip, &options)?
            }
            None => core_svg_layout::render_nodes_to_laid_out_svg(
                graph,
                &spec.page_id,
                &spec.node_ids,
                &options,
                host,
            )?,
        };
        let Some(svg) = svg else {
            continue;
        };
        let bounds = match spec.clip {
            Some(clip) => Some(clip),
            None => content_bounds(graph, &spec.node_ids)?,
        };
        let Some(bounds) = bounds else {
            continue;
        };
        let width = bounds.max_x - bounds.min_x;
        let height = bounds.max_y - bounds.min_y;
        if width <= 0.0 || height <= 0.0 {
            continue;
        }
        prepared.push(PreparedPage {
            spec: spec.clone(),
            svg,
            width,
            height,
        });
    }
    Ok(prepared)
}

/// `renderPagesToPDFDetailed` (`export.ts:78`): one jsPDF page per prepared page, drawn with
/// svg2pdf in the sandbox. `None` when no page has anything visible.
pub fn render_pages_to_pdf(
    pages: &[PreparedPage],
    options: &PdfExportOptions,
) -> Result<Option<PdfExportResult>, String> {
    if pages.is_empty() {
        return Ok(None);
    }
    let clock = options.clock_millis.unwrap_or(PDF_CLOCK_MILLIS);
    let random = options.pinned_random.unwrap_or(PDF_PINNED_RANDOM);
    let offset = options.utc_offset_minutes.unwrap_or(0);
    let fonts: Vec<Value> = options
        .fonts
        .as_ref()
        .map(|embedding| {
            embedding
                .faces
                .iter()
                .map(|face| json!({ "alias": face.alias, "data": BASE64.encode(&face.data) }))
                .collect()
        })
        .unwrap_or_default();
    let input = json!({
        "title": options.title,
        "clock": clock,
        "offset": offset,
        "random": random,
        "seed": options.random_seed,
        "pages": pages
            .iter()
            .map(|page| json!({
                "svg": page.svg,
                "width": page.width,
                "height": page.height,
                "orientation": crate::orientation_of(page.width, page.height),
            }))
            .collect::<Vec<_>>(),
        "fonts": fonts,
    });

    let mut dom = Dom::new();
    dom.set_pages(pages.iter().map(|page| page.svg.clone()).collect());
    let callback = Box::new(move |name: &str, args: &str| {
        // The prelude routes `Math.tan` here so it matches the reference host's system library.
        if name == "tan" {
            let args: Vec<Value> = serde_json::from_str(args).map_err(|error| error.to_string())?;
            let value = args.first().and_then(Value::as_f64);
            return Ok(json!(value.map(f64::tan)).to_string());
        }
        dom.handle(name, args)
    });

    let source = sandbox_source();

    let sandbox = Sandbox::new(Limits::default()).map_err(|error| error.to_string())?;
    let reply = sandbox
        .run_host_entry_async(&source, &input.to_string(), callback, options.timeout)
        .map_err(|error| error.to_string())?;
    let reply: Value = serde_json::from_str(&reply).map_err(|error| error.to_string())?;
    if let Some(error) = reply.get("error").and_then(Value::as_str) {
        return Err(error.to_owned());
    }
    let data = reply
        .get("data")
        .and_then(Value::as_str)
        .ok_or_else(|| "the PDF engine returned no data".to_owned())?;
    let data = BASE64
        .decode(data)
        .map_err(|error| format!("the PDF engine returned invalid base64: {error}"))?;
    let refused: Vec<RefusedFace> = reply
        .get("failed")
        .and_then(Value::as_array)
        .map(|failed| {
            failed
                .iter()
                .filter_map(|face| {
                    Some(RefusedFace {
                        alias: face.get("alias")?.as_str()?.to_owned(),
                        reason: face.get("reason")?.as_str()?.to_owned(),
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    let mut fonts = options.fonts.clone();
    let report = fonts.as_mut().map(|embedding| {
        for face in &refused {
            embedding.drop_refused(&face.alias, &face.reason);
        }
        embedding.report.clone()
    });
    Ok(Some(PdfExportResult {
        data,
        pages: pages
            .iter()
            .map(|page| PdfPageOutput {
                label: page.spec.label.clone(),
                width: page.width,
                height: page.height,
            })
            .collect(),
        fonts: report,
        refused,
    }))
}

/// The JavaScript the sandbox evaluates for one export: the prelude, the vendored bundle, the DOM
/// adapter and the entry point.
pub fn sandbox_source() -> String {
    let mut source =
        String::with_capacity(PRELUDE.len() + BUNDLE.len() + ADAPTER.len() + ENTRY.len());
    source.push_str(PRELUDE);
    source.push_str(BUNDLE);
    source.push_str(ADAPTER);
    source.push_str(ENTRY);
    source
}

/// Plans and draws in one call, as `exportPDFDocument` does.
pub fn export_graph_pdf(
    graph: &Graph,
    input: &crate::plan::PdfPlanInput,
    host: &FontHost,
    options: &PdfExportOptions,
) -> Result<Option<PdfExportResult>, String> {
    let specs = plan_pdf_pages(graph, input).map_err(|error| error.0)?;
    let pages = prepare_pages(graph, &specs, host, RenderColorSpace::Srgb)?;
    render_pages_to_pdf(&pages, options)
}
