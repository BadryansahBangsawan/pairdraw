//! Replays the PDF exports `capture.ts` recorded and compares every byte (ADR-045).
//!
//! For each `<name>.json` in the fixture directory it rebuilds the recorded scene graph, plans the
//! PDF pages with `core-pdf-export`, renders each page's SVG with the Rust SVG export, and writes
//! the PDF through jsPDF and svg2pdf.js in the sandbox. The result must equal `<name>.pdf` byte for
//! byte; a difference is a port bug, not a tolerance.
//!
//! Usage: `pdf-parity [fixture-dir] [name-prefix ...]`

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::process::ExitCode;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use core_pdf_export::{PdfExportOptions, PdfFontFace, PdfMode, PdfPlanInput, plan_pdf_pages};
use core_svg_export::RenderColorSpace;
use scene_graph::types::JsString;
use serde::Deserialize;

#[derive(Debug, Deserialize)]
struct ExplicitFontFace {
    family: String,
    style: String,
    #[serde(default)]
    file: u32,
    #[serde(default)]
    missing: Option<String>,
    #[serde(default)]
    data: Option<String>,
}

#[derive(Debug, Deserialize)]
struct DocumentFont {
    family: String,
    style: String,
    data: String,
}

#[derive(Debug, Deserialize)]
struct Fixture {
    name: String,
    request: Request,
    scene: String,
    #[serde(default)]
    images: BTreeMap<String, String>,
    #[serde(default)]
    pages: serde_json::Value,
    #[serde(default)]
    fonts: serde_json::Value,
    #[serde(default, rename = "explicitFonts")]
    explicit_fonts: Option<Vec<ExplicitFontFace>>,
    #[serde(default, rename = "documentFonts")]
    document_fonts: Option<Vec<DocumentFont>>,
}

#[derive(Debug, Deserialize)]
struct Request {
    mode: String,
    #[serde(default)]
    ids: Option<Vec<String>>,
    #[serde(default)]
    title: Option<String>,
    #[serde(default, rename = "embedFonts")]
    embed_fonts: Option<bool>,
}

fn mode_of(mode: &str) -> Result<PdfMode, String> {
    match mode {
        "single" => Ok(PdfMode::Single),
        "frames" => Ok(PdfMode::Frames),
        "pages" => Ok(PdfMode::Pages),
        other => Err(format!("unknown PDF mode {other:?}")),
    }
}

fn replay(fixture: &Fixture, expected: &[u8]) -> Result<(Vec<u8>, Vec<String>), String> {
    let embed_fonts = fixture.request.embed_fonts.unwrap_or(false);
    let mut graph = sg_script::build_graph(&fixture.scene, sg_script::no_extra_ops)?;
    for (hash, encoded) in &fixture.images {
        let bytes = BASE64
            .decode(encoded)
            .map_err(|error| format!("{}: image {hash}: {error}", fixture.name))?;
        graph.images.insert(JsString::from(hash.as_str()), bytes);
    }
    let page_id = graph
        .get_pages(false)
        .first()
        .cloned()
        .ok_or_else(|| format!("{}: no design page", fixture.name))?;
    let input = PdfPlanInput {
        mode: mode_of(&fixture.request.mode)?,
        ids: fixture
            .request
            .ids
            .as_ref()
            .map(|ids| ids.iter().map(|id| JsString::from(id.as_str())).collect()),
        page_ids: None,
        current_page_id: page_id,
    };
    let specs =
        plan_pdf_pages(&graph, &input).map_err(|error| format!("{}: {error}", fixture.name))?;
    // One headless TS process registers a document's fonts, then runs `renderer.loadFonts()`:
    // the default face and the emoji metrics face are loaded into the font manager.
    let mut host = core_font_host::FontHost::new_empty()?;
    if let Some(fonts) = &fixture.document_fonts {
        for font in fonts {
            let bytes = BASE64
                .decode(&font.data)
                .map_err(|error| format!("{}: document font: {error}", fixture.name))?;
            host.register_font_file(&font.family, &font.style, &bytes)?;
        }
    }
    host.load_font(core_font_host::DEFAULT_FONT_FAMILY, "Regular", "")?;
    host.load_font(core_font_host::EMOJI_METRICS_FAMILY, "Regular", "")?;
    // Load the document's faces; the host's manager updates its faces and render names in place.
    core_pdf_export::prepare_pdf_fonts(&mut host, &graph, &specs)?;
    let explicit_fonts: Option<Vec<PdfFontFace>> = match &fixture.explicit_fonts {
        Some(list) => {
            let mut faces = Vec::with_capacity(list.len());
            for face in list {
                let data =
                    match &face.data {
                        Some(encoded) => Some(BASE64.decode(encoded).map_err(|error| {
                            format!("{}: explicit font: {error}", fixture.name)
                        })?),
                        None => None,
                    };
                faces.push(PdfFontFace {
                    family: face.family.clone(),
                    style: face.style.clone(),
                    file: face.file,
                    data,
                    missing: face.missing.clone(),
                });
            }
            Some(faces)
        }
        None => None,
    };
    let mut notes = Vec::new();
    let options = PdfExportOptions {
        title: fixture.request.title.clone(),
        fonts: None,
        ..PdfExportOptions::default()
    };
    let result = core_pdf_export::export_pdf_document(
        &graph,
        &specs,
        &mut host,
        RenderColorSpace::Srgb,
        embed_fonts,
        explicit_fonts.as_deref(),
        &options,
    )
    .map_err(|error| format!("{}: {error}", fixture.name))?
    .ok_or_else(|| format!("{}: no page has anything visible", fixture.name))?;
    if !fixture.fonts.is_null() {
        let actual_fonts = result.fonts.as_ref().map(|report| {
            serde_json::json!({
                "embedded": report.embedded,
                "fallback": report.fallback.iter().map(|fb| serde_json::json!({
                    "face": fb.face,
                    "reason": fb.reason,
                })).collect::<Vec<_>>(),
            })
        });
        if actual_fonts.as_ref() != Some(&fixture.fonts) {
            return Err(format!(
                "{}: font report differs:\n  expected: {}\n  actual:   {}",
                fixture.name,
                fixture.fonts,
                actual_fonts.unwrap_or(serde_json::Value::Null)
            ));
        }
    }
    if result.pages.len() != fixture.pages.as_array().map_or(0, Vec::len) {
        notes.push(format!(
            "page count {} vs {}",
            result.pages.len(),
            fixture.pages.as_array().map_or(0, Vec::len)
        ));
    }
    if result.data.len() != expected.len() {
        notes.push(format!("bytes {} vs {}", result.data.len(), expected.len()));
    }
    Ok((result.data, notes))
}

fn first_difference(left: &[u8], right: &[u8]) -> Option<usize> {
    let shorter = left.len().min(right.len());
    (0..shorter)
        .find(|index| left[*index] != right[*index])
        .or({
            if left.len() == right.len() {
                None
            } else {
                Some(shorter)
            }
        })
}

fn main() -> ExitCode {
    if let Err(error) = core_font_host::FontHost::configure_recorded_web_fonts(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../fonts/responses"),
    ) {
        eprintln!("fonts: {error}");
        return ExitCode::FAILURE;
    }
    if std::env::args().any(|arg| arg == "--print-source") {
        print!("{}", core_pdf_export::sandbox_source());
        return ExitCode::SUCCESS;
    }
    let mut args = std::env::args().skip(1);
    let directory = args
        .next()
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("rust/target/pdf-parity/capture"));
    let prefixes: Vec<String> = args.collect();
    let mut names: Vec<PathBuf> = match std::fs::read_dir(&directory) {
        Ok(entries) => entries
            .filter_map(|entry| entry.ok().map(|entry| entry.path()))
            .filter(|path| {
                path.extension()
                    .is_some_and(|extension| extension == "json")
            })
            .collect(),
        Err(error) => {
            eprintln!("cannot read {}: {error}", directory.display());
            return ExitCode::FAILURE;
        }
    };
    names.sort();
    let mut exact = 0usize;
    let mut total = 0usize;
    let mut failed: Vec<String> = Vec::new();
    for path in names {
        let Some(name) = path
            .file_stem()
            .and_then(|stem| stem.to_str())
            .map(str::to_owned)
        else {
            continue;
        };
        if !prefixes.is_empty() && !prefixes.iter().any(|prefix| name.starts_with(prefix)) {
            continue;
        }
        total += 1;
        let pdf_path = path.with_extension("pdf");
        let outcome = (|| -> Result<bool, String> {
            let recorded = std::fs::read(&path)
                .map_err(|error| format!("{name}: reading the fixture: {error}"))?;
            let fixture: Fixture = serde_json::from_slice(&recorded)
                .map_err(|error| format!("{name}: parsing the fixture: {error}"))?;
            let expected = std::fs::read(&pdf_path)
                .map_err(|error| format!("{name}: reading the recorded PDF: {error}"))?;
            let (data, notes) = replay(&fixture, &expected)?;
            if let Some(out) = std::env::var_os("PDF_PARITY_OUT") {
                let out = std::path::Path::new(&out).to_path_buf();
                let _ = std::fs::create_dir_all(&out);
                let _ = std::fs::write(out.join(format!("{name}.pdf")), &data);
            }
            if data == expected {
                println!("{name}: exact ({} bytes)", data.len());
                for note in notes {
                    println!("  note: {note}");
                }
                Ok(true)
            } else {
                let at = first_difference(&data, &expected);
                Err(format!(
                    "{name}: differs (first difference at {at:?}, {} vs {} bytes): {}",
                    data.len(),
                    expected.len(),
                    at.map(|index| format!(
                        "replayed {} , recorded {}",
                        data.get(index).map_or(0, |byte| *byte),
                        expected.get(index).map_or(0, |byte| *byte)
                    ))
                    .unwrap_or_default()
                ))
            }
        })();
        match outcome {
            Ok(true) => exact += 1,
            Ok(false) => {}
            Err(message) => {
                eprintln!("{message}");
                failed.push(message);
            }
        }
    }
    println!("{exact}/{total} exact");
    if failed.is_empty() && exact == total {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}
