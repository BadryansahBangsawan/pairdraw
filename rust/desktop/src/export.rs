//! Export services for PNG, JPG, WEBP, SVG, PDF, JSX, and HTML (milestone 4, slice U6).
//!
//! Reuses the shared export crates (`core-export`, `core-svg-layout`, `core-pdf-export`,
//! `design-jsx`, `dom-css-project`, `dom-css-bundle`, `core-token-stylesheet`) and writes
//! files atomically through `desktop_services::write_document_bytes`.

use std::path::Path;

use desktop_services::write_document_bytes;
use scene_graph::scene::Graph;
use scene_graph::types::{JsString, NodeType};
use serde::{Deserialize, Serialize};

/// HTML export settings matching TS `HTMLExportSettings` (`src/app/document/export/html.ts`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HtmlExportSettings {
    /// `"standalone"` or `"fragment"`.
    pub html: String,
    /// `"inline"` or `"tailwind"`.
    pub style: String,
    /// `"inline"` or `"external"`.
    pub assets: String,
    pub layer_names: bool,
    pub layer_ids: bool,
}

impl Default for HtmlExportSettings {
    fn default() -> Self {
        Self {
            html: "standalone".to_owned(),
            style: "inline".to_owned(),
            assets: "inline".to_owned(),
            layer_names: true,
            layer_ids: false,
        }
    }
}

/// Current local timezone offset from UTC in minutes (for matching JS `Date.getTimezoneOffset()`).
#[must_use]
pub fn local_utc_offset_minutes() -> i32 {
    use chrono::Offset as _;
    chrono::Local::now().offset().fix().local_minus_utc() / 60
}

/// Settings persisted under `pairdraw:html-export`.
pub const HTML_EXPORT_PREF_KEY: &str = "pairdraw:html-export";

/// Options for one export call.
#[derive(Clone, Debug)]
pub struct ExportRequestOptions {
    pub scale: f64,
    pub quality: Option<u32>,
    pub html: HtmlExportSettings,
    /// Optional override for PDF export clock (ms since epoch) for deterministic flow runs.
    pub pdf_clock_millis: Option<i64>,
    /// Optional override for PDF export UTC offset in minutes.
    pub pdf_utc_offset_minutes: Option<i32>,
    /// Optional override for PDF export pinned random constant.
    pub pdf_pinned_random: Option<f64>,
    /// Optional override for PDF export random seed (mulberry32).
    pub pdf_random_seed: Option<u32>,
    /// Optional override for PDF export LCG random seed (matches `flows/ts/interpreter.ts`).
    pub pdf_random_lcg_seed: Option<u32>,
    /// Whether to embed the output stem as PDF `/Title` metadata.
    pub pdf_include_title: bool,
    /// A PNG on the page's colour instead of a transparent ground.
    pub solid_background: bool,
}

impl Default for ExportRequestOptions {
    fn default() -> Self {
        Self {
            scale: 1.0,
            quality: None,
            html: HtmlExportSettings::default(),
            pdf_clock_millis: None,
            pdf_utc_offset_minutes: None,
            pdf_pinned_random: None,
            pdf_random_seed: None,
            pdf_random_lcg_seed: None,
            pdf_include_title: false,
            solid_background: false,
        }
    }
}

/// Export target: the current selection (`ids` non-empty) or the given page (`ids` empty).
#[derive(Clone, Debug)]
pub enum ExportTarget {
    Selection { ids: Vec<JsString> },
    Page { page_id: JsString },
}

/// Output bytes plus any sidecar assets (e.g., HTML external image files).
#[derive(Clone, Debug)]
pub struct ExportOutput {
    pub main_bytes: Vec<u8>,
    pub extension: &'static str,
    pub assets: Vec<(String, Vec<u8>)>,
}

/// Formats supported in the native export dialog / panel (`EXTRA_EXPORT_FORMATS_INCLUDED = false`).
pub const SUPPORTED_EXPORT_FORMATS: [(&str, &str); 7] = [
    ("png", "PNG"),
    ("jpg", "JPG"),
    ("webp", "WEBP"),
    ("svg", "SVG"),
    ("pdf", "PDF"),
    ("jsx", "JSX"),
    ("html", "HTML"),
];

/// Formats whose export options include a scale multiplier.
pub fn format_supports_scale(format: &str) -> bool {
    matches!(
        format.to_ascii_lowercase().as_str(),
        "png" | "jpg" | "jpeg" | "webp"
    )
}

/// Formats whose export options include a quality percentage (0..=100).
pub fn format_supports_quality(format: &str) -> bool {
    matches!(
        format.to_ascii_lowercase().as_str(),
        "jpg" | "jpeg" | "webp"
    )
}

/// Formats that always write 8-bit sRGB pixels or operators regardless of document profile.
pub fn format_maps_to_srgb(format: &str) -> bool {
    matches!(
        format.to_ascii_lowercase().as_str(),
        "jpg" | "jpeg" | "webp" | "pdf"
    )
}

/// Base name for an export target (`getExportBaseName`, `src/app/document/export/files.ts`).
pub fn export_base_name(graph: &Graph, target: &ExportTarget) -> String {
    match target {
        ExportTarget::Selection { ids } if ids.len() == 1 => graph
            .node(&ids[0])
            .and_then(|node| node.name.value())
            .map(|name| name.spelled())
            .filter(|name| !name.is_empty())
            .unwrap_or_else(|| "Export".to_owned()),
        ExportTarget::Selection { .. } => "Export".to_owned(),
        ExportTarget::Page { page_id } => graph
            .node(page_id)
            .and_then(|node| node.name.value())
            .map(|name| name.spelled())
            .filter(|name| !name.is_empty())
            .unwrap_or_else(|| "Page".to_owned()),
    }
}

/// Export file name (`getExportFileName`, `src/app/document/export/files.ts`).
pub fn export_file_name(base_name: &str, format: &str, scale: f64) -> String {
    let ext = normalize_extension(format);
    if format_supports_scale(ext) {
        let scale_text = if (scale.fract()).abs() < f64::EPSILON {
            format!("{}", scale as i64)
        } else {
            format!("{scale}")
        };
        format!("{base_name}@{scale_text}x.{ext}")
    } else {
        format!("{base_name}.{ext}")
    }
}

/// Normalized lowercase extension for a format identifier.
pub fn normalize_extension(format: &str) -> &'static str {
    match format.to_ascii_lowercase().as_str() {
        "png" => "png",
        "jpg" | "jpeg" => "jpg",
        "webp" => "webp",
        "svg" => "svg",
        "pdf" => "pdf",
        "jsx" => "jsx",
        "html" => "html",
        _ => "png",
    }
}

/// Finds the CANVAS page owning `id` (`findPageId`, `io/subgraph.ts`).
fn find_page_id(graph: &Graph, id: &JsString) -> Option<JsString> {
    let mut current = graph.node(id);
    while let Some(node) = current {
        let Some(parent_id) = node.parent_id.value().and_then(|parent| parent.as_ref()) else {
            return (node.type_.value() == Some(&NodeType::Canvas))
                .then(|| node.id.value().cloned())
                .flatten();
        };
        let parent = graph.node(parent_id)?;
        if parent.type_.value() == Some(&NodeType::Canvas) {
            return parent.id.value().cloned();
        }
        current = Some(parent);
    }
    None
}

/// Resolves `(page_id, node_ids, is_selection)` for an export target, omitting slices for pages.
fn resolve_target_nodes(
    graph: &Graph,
    current_page_id: &JsString,
    target: &ExportTarget,
) -> Result<(JsString, Vec<JsString>, bool), String> {
    match target {
        ExportTarget::Selection { ids } if !ids.is_empty() => {
            let valid: Vec<JsString> = ids
                .iter()
                .filter(|id| graph.node(id).is_some())
                .cloned()
                .collect();
            if valid.is_empty() {
                return Err("Nothing to export.".to_owned());
            }
            let page_id = find_page_id(graph, &valid[0]).unwrap_or_else(|| current_page_id.clone());
            Ok((page_id, valid, true))
        }
        ExportTarget::Selection { .. } => resolve_target_nodes(
            graph,
            current_page_id,
            &ExportTarget::Page {
                page_id: current_page_id.clone(),
            },
        ),
        ExportTarget::Page { page_id } => {
            let Some(page) = graph.node(page_id) else {
                return Err("Nothing to export.".to_owned());
            };
            let ids = page
                .child_ids
                .value()
                .cloned()
                .unwrap_or_default()
                .into_iter()
                .filter(|id| {
                    graph.node(id).and_then(|node| node.type_.value().copied())
                        != Some(NodeType::Slice)
                })
                .collect::<Vec<_>>();
            if ids.is_empty() {
                return Err("Nothing to export.".to_owned());
            }
            Ok((page_id.clone(), ids, false))
        }
    }
}

/// Color space of the document for SVG / PDF exports.
fn document_color_space(graph: &Graph) -> core_svg_export::RenderColorSpace {
    if String::from_utf16_lossy(&graph.document_color_space.0) == "display-p3" {
        core_svg_export::RenderColorSpace::DisplayP3
    } else {
        core_svg_export::RenderColorSpace::Srgb
    }
}

/// Copy as SVG: the target's markup, in sRGB whatever the document's colour space.
pub(crate) fn copy_svg(
    graph: &mut Graph,
    current_page_id: &JsString,
    target: &ExportTarget,
) -> Result<ExportOutput, String> {
    let (page_id, node_ids, _) = resolve_target_nodes(graph, current_page_id, target)?;
    export_svg(
        graph,
        &page_id,
        &node_ids,
        core_svg_export::RenderColorSpace::Srgb,
    )
}

fn export_svg(
    graph: &mut Graph,
    page_id: &JsString,
    node_ids: &[JsString],
    color_space: core_svg_export::RenderColorSpace,
) -> Result<ExportOutput, String> {
    let svg_options = core_svg_export::SvgExportOptions {
        color_space,
        ..Default::default()
    };
    let host = core_font_host::install_shared()?;
    core_export::resolve_svg_fonts(&mut host.borrow_mut(), graph, page_id, node_ids)?;
    let svg = {
        let shared = host.borrow();
        core_svg_layout::render_nodes_to_laid_out_svg(
            graph,
            page_id,
            node_ids,
            &svg_options,
            &shared,
        )?
    }
    .ok_or_else(|| "Nothing to export.".to_owned())?;
    Ok(ExportOutput {
        main_bytes: svg.into_bytes(),
        extension: "svg",
        assets: Vec::new(),
    })
}

/// `rgba` as a PNG.
fn encode_png(rgba: &[u8], width: u32, height: u32) -> Result<Vec<u8>, String> {
    let info = skia_safe::ImageInfo::new(
        (width as i32, height as i32),
        skia_safe::ColorType::RGBA8888,
        skia_safe::AlphaType::Unpremul,
        None,
    );
    skia_safe::images::raster_from_data(&info, skia_safe::Data::new_copy(rgba), width as usize * 4)
        .and_then(|image| image.encode(None, skia_safe::EncodedImageFormat::PNG, None))
        .map(|png| png.as_bytes().to_vec())
        .ok_or_else(|| "The picture could not be written.".to_owned())
}

/// The PNG `bytes` over the colour of `page_id`.
fn on_page_color(graph: &Graph, page_id: &JsString, bytes: &[u8]) -> Result<Vec<u8>, String> {
    let (_, mut picture) = core_export::decode_raster(bytes)?;
    let color = pairdraw_renderer::export::page_color(graph, page_id);
    let ground = [color.r * 255.0, color.g * 255.0, color.b * 255.0];
    for pixel in picture.data.as_chunks_mut::<4>().0 {
        let alpha = f64::from(pixel[3]) / 255.0;
        for (channel, under) in pixel.iter_mut().zip(ground) {
            *channel = (f64::from(*channel) * alpha + under * (1.0 - alpha)).round() as u8;
        }
        pixel[3] = 255;
    }
    encode_png(&picture.data, picture.width, picture.height)
}

/// Exports `target` from `graph` into `format` (`png`, `jpg`, `webp`, `svg`, `pdf`, `jsx`, `html`).
pub fn export_target(
    graph: &mut Graph,
    current_page_id: &JsString,
    target: &ExportTarget,
    format: &str,
    options: &ExportRequestOptions,
    output_stem: Option<&str>,
) -> Result<ExportOutput, String> {
    let format_lower = format.to_ascii_lowercase();
    let (page_id, node_ids, is_selection) = resolve_target_nodes(graph, current_page_id, target)?;

    match format_lower.as_str() {
        "png" | "jpg" | "jpeg" | "webp" => {
            let fmt_key = if format_lower == "jpeg" {
                "jpg"
            } else {
                format_lower.as_str()
            };
            let raster_format = core_export::raster_format(fmt_key)
                .ok_or_else(|| format!("Unsupported export format: {format}"))?;
            let single = if is_selection && node_ids.len() == 1 {
                Some(&node_ids[0])
            } else {
                None
            };
            let render_options = pairdraw_renderer::export::RenderOptions {
                scale: options.scale.clamp(0.01, 16.0),
                format: raster_format,
                quality: if format_supports_quality(fmt_key) {
                    Some(options.quality.unwrap_or(90).clamp(0, 100))
                } else {
                    None
                },
                // Matches `export_raster` in CLI: page trims transparent margins; single node does not.
                trim_transparent: single.is_none(),
            };
            let data =
                core_export::render_nodes(graph, &page_id, single, &node_ids, &render_options)?
                    .ok_or_else(|| "Nothing to export.".to_owned())?;
            let data = if options.solid_background && fmt_key == "png" {
                on_page_color(graph, &page_id, &data)?
            } else {
                data
            };
            Ok(ExportOutput {
                main_bytes: data,
                extension: normalize_extension(fmt_key),
                assets: Vec::new(),
            })
        }
        "svg" => {
            let color_space = document_color_space(graph);
            export_svg(graph, &page_id, &node_ids, color_space)
        }
        "pdf" => {
            let mode = if is_selection && node_ids.len() > 1 {
                core_pdf_export::PdfMode::Frames
            } else {
                core_pdf_export::PdfMode::Single
            };
            let specs = core_pdf_export::plan_pdf_pages(
                graph,
                &core_pdf_export::PdfPlanInput {
                    mode,
                    ids: Some(node_ids.clone()),
                    page_ids: None,
                    current_page_id: page_id.clone(),
                },
            )
            .map_err(|error| error.0)?;
            let color_space = document_color_space(graph);
            let host = core_font_host::process_host()?;
            // The app pins nothing, so its PDFs carry the real moment; a flow run passes its own.
            let live =
                core_pdf_export::PdfExportOptions::live(js_value::date_text::local_offset_minutes)
                    .unwrap_or_default();
            let pdf_options = core_pdf_export::PdfExportOptions {
                title: options
                    .pdf_include_title
                    .then(|| output_stem.map(str::to_owned))
                    .flatten(),
                clock_millis: options.pdf_clock_millis.or(live.clock_millis),
                utc_offset_minutes: options.pdf_utc_offset_minutes.or(live.utc_offset_minutes),
                pinned_random: options.pdf_pinned_random,
                random_seed: options.pdf_random_seed.or(live.random_seed),
                random_lcg_seed: options.pdf_random_lcg_seed,
                ..Default::default()
            };
            let result = {
                let mut host = host.borrow_mut();
                core_pdf_export::export_pdf_document(
                    graph,
                    &specs,
                    &mut host,
                    color_space,
                    true,
                    None,
                    &pdf_options,
                )?
            }
            .ok_or_else(|| "Nothing to export.".to_owned())?;
            if result.data.is_empty() {
                return Err("Nothing to export.".to_owned());
            }
            Ok(ExportOutput {
                main_bytes: result.data,
                extension: "pdf",
                assets: Vec::new(),
            })
        }
        "jsx" => {
            let jsx = if is_selection && node_ids.len() == 1 {
                design_jsx::export::node::scene_node_to_jsx(graph, &node_ids[0])?
            } else {
                design_jsx::export::node::selection_to_jsx(graph, &node_ids)?
            };
            if jsx.is_empty() {
                return Err("Nothing to export.".to_owned());
            }
            Ok(ExportOutput {
                main_bytes: jsx.into_bytes(),
                extension: "jsx",
                assets: Vec::new(),
            })
        }
        "html" => {
            let project_options = dom_css_project::ProjectOptions {
                include_source_ids: options.html.layer_ids,
                include_layer_names: options.html.layer_names,
                vector_element: Some(&dom_css_project::vector::vector_element),
                tokens: true,
                shown: None,
            };
            let document = dom_css_project::scene_nodes_to_design_document(
                graph,
                &node_ids,
                &project_options,
            )?;
            if document.children.is_empty() {
                return Err("Nothing to export.".to_owned());
            }
            let standalone = options.html.html == "standalone";
            let tailwind = options.html.style == "tailwind";
            let token_css = if standalone && !tailwind && !document.stylesheet_variables.is_empty()
            {
                core_token_stylesheet::token_stylesheet_for(
                    graph,
                    "css",
                    &document.stylesheet_variables,
                )?
            } else {
                String::new()
            };
            let stem = output_stem.unwrap_or("export");
            let bundle = dom_css_bundle::export_html_bundle(
                &document,
                &dom_css_bundle::Options {
                    html: if standalone {
                        dom_css_bundle::HtmlMode::Standalone
                    } else {
                        dom_css_bundle::HtmlMode::Fragment
                    },
                    style: if tailwind {
                        dom_css_bundle::CssStyle::Tailwind
                    } else {
                        dom_css_bundle::CssStyle::Inline
                    },
                    assets: if options.html.assets == "external" {
                        dom_css_bundle::AssetMode::External
                    } else {
                        dom_css_bundle::AssetMode::Inline
                    },
                    asset_base_path: format!("{stem}.assets"),
                    token_css,
                },
            )?;
            let entry = bundle
                .files
                .iter()
                .find(|file| file.path == bundle.entrypoint)
                .ok_or_else(|| "Nothing to export.".to_owned())?;
            if entry.content.is_empty() {
                return Err("Nothing to export.".to_owned());
            }
            let assets = bundle
                .files
                .iter()
                .filter(|file| file.path != bundle.entrypoint)
                .map(|file| (file.path.clone(), file.content.clone()))
                .collect();
            Ok(ExportOutput {
                main_bytes: entry.content.clone(),
                extension: "html",
                assets,
            })
        }
        _ => Err(format!("Unsupported export format: {format}")),
    }
}

/// Writes an [`ExportOutput`] atomically to `path` (and sidecar assets relative to `path`'s parent).
pub fn write_export_output(path: &Path, output: &ExportOutput) -> Result<(), String> {
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        std::fs::create_dir_all(parent)
            .map_err(|error| format!("Could not create export directory: {error}"))?;
    }
    write_document_bytes(path, &output.main_bytes).map_err(|error| error.message)?;
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    for (rel_path, bytes) in &output.assets {
        let asset_path = parent.join(rel_path);
        if let Some(dir) = asset_path.parent().filter(|p| !p.as_os_str().is_empty()) {
            std::fs::create_dir_all(dir)
                .map_err(|error| format!("Could not create asset directory: {error}"))?;
        }
        write_document_bytes(&asset_path, bytes).map_err(|error| error.message)?;
    }
    Ok(())
}

/// The Design JSX of the selected layers, for the Code panel.
pub fn generate_code_preview(
    graph: &Graph,
    node_ids: &[JsString],
) -> Result<(String, Vec<Option<String>>), String> {
    let (code, layers) =
        design_jsx::export::node::selection_to_jsx_with_layers(graph, node_ids, true)?;
    let layers = layers
        .into_iter()
        .map(|id| id.as_ref().map(JsString::spelled))
        .collect();
    Ok((code, layers))
}

/// Renders a PNG preview thumbnail for the Export section (max width ~480 px, max scale 2x).
pub fn render_export_preview_png(
    graph: &mut Graph,
    current_page_id: &JsString,
    target: &ExportTarget,
) -> Result<Option<Vec<u8>>, String> {
    let (page_id, node_ids, is_selection) = resolve_target_nodes(graph, current_page_id, target)?;
    let mut max_w = 0.0f64;
    for id in &node_ids {
        if let Some(node) = graph.node(id)
            && let Some(w) = node.width.value().copied()
        {
            max_w = max_w.max(w);
        }
    }
    let scale = if max_w > 0.0 {
        (480.0 / max_w).clamp(0.1, 2.0)
    } else {
        1.0
    };
    let raster_format = core_export::raster_format("png")
        .ok_or_else(|| "PNG export format unavailable.".to_owned())?;
    let single = if is_selection && node_ids.len() == 1 {
        Some(&node_ids[0])
    } else {
        None
    };
    let options = pairdraw_renderer::export::RenderOptions {
        scale,
        format: raster_format,
        quality: None,
        trim_transparent: single.is_none(),
    };
    core_export::render_nodes(graph, &page_id, single, &node_ids, &options)
}
