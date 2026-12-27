//! `export.ts` and the page preparation of `prepare.ts`/`document.ts`: the page SVG per planned
//! spec, then one jsPDF document whose pages svg2pdf draws in the sandbox.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use core_font_host::FontHost;
use core_svg_export::{RenderColorSpace, SvgExportOptions, SvgFontAlias, SvgFontRequest};
use js_sandbox::{Limits, Sandbox};
use scene_graph::scene::Graph;
use scene_graph::scene::geometry::ancestor_turn::VisualBounds;
use serde_json::{Value, json};

use crate::dom::Dom;
use crate::fonts::{PdfFontEmbedding, PdfFontFace, PdfFontReport, plan_font_embedding};
use crate::harness::{ADAPTER, ENTRY, PRELUDE};
use crate::plan::PdfPageSpec;
use crate::plan::plan_pdf_pages;
use crate::prepare::{pdf_font_faces, pdf_written_characters, prepare_pdf_fonts};

pub(crate) const BUNDLE: &str = include_str!("../vendor/pdf/pdf.bundle.js.txt");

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
    /// An optional LCG seed (`seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0`) matching
    /// `rust/parity/flows/ts/interpreter.ts`'s `withFixedClock`. When `None`, the default
    /// mulberry32 / `pinned_random` path is unchanged.
    pub random_lcg_seed: Option<u32>,
    pub timeout: Option<Duration>,
}

impl PdfExportOptions {
    /// The real clock and a random seed, as TS's export reads `Date` and `Math.random`, for a
    /// shipped program; `None` in a parity driver, whose recordings pin both. `offset_minutes`
    /// gives the minutes local time is ahead of UTC at a moment in milliseconds.
    #[must_use]
    pub fn live(offset_minutes: impl Fn(f64) -> i32) -> Option<Self> {
        let [a, b, c, d, ..] = scene_graph::scene::uuid::random_uuid_bytes()?;
        let since_epoch = SystemTime::now().duration_since(UNIX_EPOCH).ok()?;
        let clock = i64::try_from(since_epoch.as_millis()).ok()?;
        Some(Self {
            clock_millis: Some(clock),
            utc_offset_minutes: Some(offset_minutes(clock as f64)),
            random_seed: Some(u32::from_le_bytes([a, b, c, d])),
            ..Self::default()
        })
    }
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
    prepare_pages_with_alias(graph, specs, host, color_space, None)
}

/// `preparePage` (`export.ts:56`) with an optional `font_alias` callback (for `embed_fonts`).
pub fn prepare_pages_with_alias(
    graph: &Graph,
    specs: &[PdfPageSpec],
    host: &FontHost,
    color_space: RenderColorSpace,
    font_alias: Option<SvgFontAlias<'_>>,
) -> Result<Vec<PreparedPage>, String> {
    let mut prepared = Vec::with_capacity(specs.len());
    for spec in specs {
        let options = SvgExportOptions {
            xml_declaration: false,
            color_space,
            font_alias,
            ..SvgExportOptions::default()
        };
        let svg = match spec.clip {
            Some(clip) => core_svg_layout::render_region_to_laid_out_svg(
                graph,
                &spec.page_id,
                &clip,
                &options,
                host,
            )?,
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
        "lcgSeed": options.random_lcg_seed,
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
        .run_host_entry_async_with_bytes(
            &source,
            &input.to_string(),
            callback,
            Box::new(crate::pixels::answer),
            options.timeout,
        )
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
    source.push_str(crate::pixels::asking_bundle(BUNDLE));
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
    let baked = bake_for_export(graph, &page_node_ids(&specs)?)?;
    let graph = baked.as_ref().unwrap_or(graph);
    let pages = prepare_pages(graph, &specs, host, RenderColorSpace::Srgb)?;
    render_pages_to_pdf(&pages, options)
}

/// Every node a planned export names (`specs.flatMap(spec => spec.nodeIds)`).
fn page_node_ids(specs: &[PdfPageSpec]) -> Result<Vec<scene_graph::types::JsString>, String> {
    Ok(specs
        .iter()
        .flat_map(|spec| spec.node_ids.iter().cloned())
        .collect())
}

/// `document.ts`'s `bakeAdjustedImages` step: the graph with every adjusted image paint baked
/// to the PNG the raster pipeline draws, when any layer the export names has one.
fn bake_for_export(
    graph: &Graph,
    node_ids: &[scene_graph::types::JsString],
) -> Result<Option<Graph>, String> {
    if !core_raster_export::adjusted_images::has_adjusted_image_paints(graph, node_ids) {
        return Ok(None);
    }
    pairdraw_renderer::adjusted_images::bake_adjusted_images(graph, node_ids)
}

/// Full `exportPDFDocument` (`document.ts:25` + `export.ts:97`): prepares fonts on `host` (if
/// `prepare_fonts` is true), optionally plans and embeds static/variable/fallback fonts with
/// HarfBuzz instance cutting and jsPDF refusal re-preparation, and renders the PDF.
pub fn export_pdf_document(
    graph: &Graph,
    specs: &[PdfPageSpec],
    host: &mut FontHost,
    color_space: RenderColorSpace,
    embed_fonts: bool,
    explicit_fonts: Option<&[PdfFontFace]>,
    options: &PdfExportOptions,
) -> Result<Option<PdfExportResult>, String> {
    let node_ids = page_node_ids(specs)?;
    let baked = bake_for_export(graph, &node_ids)?;
    let graph = baked.as_ref().unwrap_or(graph);
    let readiness = prepare_pdf_fonts(host, graph, specs)?;
    // `preparePDFFonts` (`prepare.ts`) makes a jsPDF document to read Arabic presentation forms
    // before the export makes its own, consuming the pinned random sequence's first values.
    let prewarm = !pdf_written_characters(graph, &node_ids)?.is_empty();
    let embedding: Option<Rc<RefCell<PdfFontEmbedding>>> = if embed_fonts {
        let faces = match explicit_fonts {
            Some(explicit) => explicit.to_vec(),
            None => pdf_font_faces(host, &readiness),
        };
        Some(Rc::new(RefCell::new(plan_font_embedding(&faces))))
    } else {
        None
    };

    let prepare_with =
        |embedding: &Option<Rc<RefCell<PdfFontEmbedding>>>| -> Result<Vec<PreparedPage>, String> {
            if let Some(emb) = embedding {
                let alias_fn =
                    |req: &SvgFontRequest| emb.borrow_mut().resolve_alias(host, req, true);
                prepare_pages_with_alias(
                    graph,
                    specs,
                    host,
                    color_space,
                    Some(&alias_fn as SvgFontAlias<'_>),
                )
            } else {
                prepare_pages(graph, specs, host, color_space)
            }
        };

    let mut pages = prepare_with(&embedding)?;
    if pages.is_empty() {
        return Ok(None);
    }

    let mut cut_ok = true;
    if let Some(emb) = &embedding {
        cut_ok = emb.borrow_mut().cut_font_instances();
        if !cut_ok {
            pages = prepare_with(&embedding)?;
        }
    }
    let _ = cut_ok;

    let clock = options.clock_millis.unwrap_or(PDF_CLOCK_MILLIS);
    let random = options.pinned_random.unwrap_or(PDF_PINNED_RANDOM);
    let offset = options.utc_offset_minutes.unwrap_or(0);
    let fonts_json: Vec<Value> = embedding
        .as_ref()
        .map(|emb| {
            emb.borrow()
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
        "lcgSeed": options.random_lcg_seed,
        "prewarm": prewarm,
        "pages": pages
            .iter()
            .map(|page| json!({
                "svg": page.svg,
                "width": page.width,
                "height": page.height,
                "orientation": crate::orientation_of(page.width, page.height),
            }))
            .collect::<Vec<_>>(),
        "fonts": fonts_json,
    });

    let mut dom = Dom::new();
    dom.set_pages(pages.iter().map(|page| page.svg.clone()).collect());

    let callback = Box::new(move |name: &str, args: &str| {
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
        .run_host_entry_async_with_bytes(
            &source,
            &input.to_string(),
            callback,
            Box::new(crate::pixels::answer),
            options.timeout,
        )
        .map_err(|error| error.to_string())?;
    let reply: Value = serde_json::from_str(&reply).map_err(|error| error.to_string())?;
    if let Some(error) = reply.get("error").and_then(Value::as_str) {
        return Err(error.to_owned());
    }
    let refused = parse_refused(&reply);
    if !refused.is_empty()
        && let Some(emb) = &embedding
    {
        emb.borrow_mut().apply_registration_results(&refused);
        let new_pages = prepare_with(&embedding)?;
        if new_pages.is_empty() {
            return Ok(None);
        }
        // Re-run with the kept faces and re-prepared pages (without refused font aliases).
        let kept_fonts: Vec<Value> = emb
            .borrow()
            .faces
            .iter()
            .map(|face| json!({ "alias": face.alias, "data": BASE64.encode(&face.data) }))
            .collect();
        let retry_input = json!({
            "title": options.title,
            "clock": clock,
            "offset": offset,
            "random": random,
            "seed": options.random_seed,
            "lcgSeed": options.random_lcg_seed,
            "prewarm": prewarm,
            "pages": new_pages
                .iter()
                .map(|page| json!({
                    "svg": page.svg,
                    "width": page.width,
                    "height": page.height,
                    "orientation": crate::orientation_of(page.width, page.height),
                }))
                .collect::<Vec<_>>(),
            "fonts": kept_fonts,
        });
        let mut retry_dom = Dom::new();
        retry_dom.set_pages(new_pages.iter().map(|page| page.svg.clone()).collect());
        let retry_cb = Box::new(move |name: &str, args: &str| {
            if name == "tan" {
                let args: Vec<Value> =
                    serde_json::from_str(args).map_err(|error| error.to_string())?;
                let value = args.first().and_then(Value::as_f64);
                return Ok(json!(value.map(f64::tan)).to_string());
            }
            retry_dom.handle(name, args)
        });
        let retry_sandbox = Sandbox::new(Limits::default()).map_err(|error| error.to_string())?;
        let retry_reply = retry_sandbox
            .run_host_entry_async(&source, &retry_input.to_string(), retry_cb, options.timeout)
            .map_err(|error| error.to_string())?;
        let retry_reply: Value =
            serde_json::from_str(&retry_reply).map_err(|error| error.to_string())?;
        if let Some(error) = retry_reply.get("error").and_then(Value::as_str) {
            return Err(error.to_owned());
        }
        let data = decode_reply_data(&retry_reply)?;
        let report = Some(emb.borrow().report.clone());
        return Ok(Some(PdfExportResult {
            data,
            pages: new_pages
                .iter()
                .map(|page| PdfPageOutput {
                    label: page.spec.label.clone(),
                    width: page.width,
                    height: page.height,
                })
                .collect(),
            fonts: report,
            refused,
        }));
    }

    if let Some(emb) = &embedding {
        emb.borrow_mut().apply_registration_results(&[]);
    }
    let data = decode_reply_data(&reply)?;
    let report = embedding.map(|emb| emb.borrow().report.clone());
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

fn parse_refused(reply: &Value) -> Vec<RefusedFace> {
    reply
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
        .unwrap_or_default()
}

fn decode_reply_data(reply: &Value) -> Result<Vec<u8>, String> {
    let data = reply
        .get("data")
        .and_then(Value::as_str)
        .ok_or_else(|| "the PDF engine returned no data".to_owned())?;
    BASE64
        .decode(data)
        .map_err(|error| format!("the PDF engine returned invalid base64: {error}"))
}
