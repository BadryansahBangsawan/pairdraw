//! Plays every captured SkPicture (`rust/parity/render/capture.ts`) with Skia m158 and renders the
//! same scene with the Rust renderer on the same Skia: the two must match on every byte, and the
//! render must match CanvasKit's own pixels too (ADR-042).
//!
//!     renderer-parity <capture-dir> [name-prefix ...]
//!
//! Each fixture prints `exact`, or the number of pixels that differ and the largest channel
//! difference, for the played picture and for `.direct.rgba`. The exit code is 0 only when every
//! selected fixture is exact both ways.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::process::ExitCode;

// Links the Skia libraries the shim calls.
use skia_safe as _;
use skia_safe::{AlphaType, Canvas, ColorSpace, ColorType, ImageInfo};

use overlay::OverlayFile;
use pairdraw_renderer::labels::cache::LabelCache;
use pairdraw_renderer::overlays::render_overlays_layer;
use pairdraw_renderer::{SkiaState, render_scene_to_canvas, sk_matrix};
use scene_graph::types::JsString;
use serde::Deserialize;

mod overlay;

unsafe extern "C" {
    /// `calib_play` of `rust/parity/render/calib/player-m158/src/shim.cpp`, compiled here as it is.
    fn calib_play(
        data: *const u8,
        size: usize,
        width: i32,
        height: i32,
        pixels: *mut u8,
        row_bytes: usize,
    ) -> bool;
}

/// What `<name>.scene.json` records of the renderer's input (`capture.ts`).
#[derive(Deserialize)]
struct Scene {
    #[serde(rename = "pageId")]
    page_id: String,
    width: usize,
    height: usize,
    matrix: [f64; 9],
    /// `supersampledOutput.outputFromWorld`: the export's output-from-world matrix at 2×, or null.
    #[serde(rename = "supersampledOutput")]
    supersampled_output: Option<[f64; 9]>,
    #[serde(rename = "documentColorSpace")]
    document_color_space: Option<String>,
    /// `stickyPlaceholder`: the text an editing capture draws an empty sticky's body as.
    #[serde(rename = "stickyPlaceholder", default)]
    sticky_placeholder: Option<String>,
    images: BTreeMap<String, String>,
    script: String,
}

struct Comparison {
    differing: usize,
    largest: u8,
    /// The box the differing pixels cover, which names the layer that drew them.
    box_: Option<(usize, usize, usize, usize)>,
}

fn main() -> ExitCode {
    if let Err(error) = pairdraw_renderer::configure_recorded_web_fonts(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../parity/fonts/responses"),
    ) {
        eprintln!("fonts: {error}");
        return ExitCode::FAILURE;
    }
    let args: Vec<String> = std::env::args().collect();
    let Some(dir) = args.get(1) else {
        eprintln!("usage: renderer-parity <capture-dir> [name-prefix ...]");
        return ExitCode::from(2);
    };
    let prefixes = &args[2..];
    let dir = Path::new(dir);
    let manifest = match fs::read_to_string(dir.join("manifest.tsv")) {
        Ok(text) => text,
        Err(err) => {
            eprintln!("manifest.tsv: {err}");
            return ExitCode::FAILURE;
        }
    };
    let mut selected = 0;
    let mut failures = 0;
    for line in manifest.lines().filter(|line| !line.is_empty()) {
        let fields: Vec<&str> = line.split('\t').collect();
        let [name, _class, ..] = fields[..] else {
            eprintln!("bad manifest line: {line}");
            return ExitCode::FAILURE;
        };
        if !prefixes.is_empty() && !prefixes.iter().any(|prefix| name.starts_with(prefix)) {
            continue;
        }
        selected += 1;
        match run(dir, name) {
            Ok((picture, direct)) => {
                if picture.differing == 0 {
                    println!("{name}: exact");
                } else {
                    println!("{name}: {}", describe("skp", &picture));
                }
                if direct.differing == 0 {
                    println!("{name}: direct exact");
                } else {
                    println!("{name}: {}", describe("direct", &direct));
                }
                if picture.differing != 0 || direct.differing != 0 {
                    failures += 1;
                }
            }
            Err(error) => {
                eprintln!("{name}: {error}");
                failures += 1;
            }
        }
    }
    if selected == 0 {
        eprintln!("no fixture selected");
        return ExitCode::FAILURE;
    }
    println!("{}/{selected} fixtures exact", selected - failures);
    if failures == 0 {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

/// Plays the fixture's picture, renders its scene, and compares both against the Rust pixels.
fn run(dir: &Path, name: &str) -> Result<(Comparison, Comparison), String> {
    if dir.join(format!("{name}.overlay.json")).exists() {
        return run_overlay(dir, name);
    }
    let scene = read_scene(&dir.join(format!("{name}.scene.json")))?;
    let picture =
        fs::read(dir.join(format!("{name}.skp"))).map_err(|err| format!("{name}.skp: {err}"))?;
    let canvas_kit = fs::read(dir.join(format!("{name}.direct.rgba")))
        .map_err(|err| format!("{name}.direct.rgba: {err}"))?;
    let played = play(&picture, scene.width, scene.height)?;
    if played.len() != canvas_kit.len() {
        return Err(format!(
            "the played picture is {} bytes, .direct.rgba is {}",
            played.len(),
            canvas_kit.len()
        ));
    }
    let rendered = render(&scene)?;
    Ok((
        compare(&played, &rendered, scene.width)?,
        compare(&canvas_kit, &rendered, scene.width)?,
    ))
}

/// A screen-pass fixture: the recorded picture and CanvasKit's pixels against the Rust overlay
/// layer, drawn on the same Skia.
fn run_overlay(dir: &Path, name: &str) -> Result<(Comparison, Comparison), String> {
    let path = dir.join(format!("{name}.overlay.json"));
    let text = fs::read_to_string(&path).map_err(|err| format!("{}: {err}", path.display()))?;
    let file: OverlayFile =
        serde_json::from_str(&text).map_err(|err| format!("{}: {err}", path.display()))?;
    let picture =
        fs::read(dir.join(format!("{name}.skp"))).map_err(|err| format!("{name}.skp: {err}"))?;
    let canvas_kit = fs::read(dir.join(format!("{name}.direct.rgba")))
        .map_err(|err| format!("{name}.direct.rgba: {err}"))?;
    let played = play(&picture, file.width, file.height)?;
    if std::env::var_os("R10_DUMP").is_some() {
        fs::write(dir.join(format!("{name}.played.rgba")), &played)
            .map_err(|err| format!("{name}.played.rgba: {err}"))?;
    }
    if played.len() != canvas_kit.len() {
        return Err(format!(
            "the played picture is {} bytes, .direct.rgba is {}",
            played.len(),
            canvas_kit.len()
        ));
    }
    let rendered = render_overlay(&file)?;
    if std::env::var_os("R10_DUMP").is_some() {
        fs::write(dir.join(format!("{name}.rust.rgba")), &rendered)
            .map_err(|err| format!("{name}.rust.rgba: {err}"))?;
    }
    Ok((
        compare(&played, &rendered, file.width)?,
        compare(&canvas_kit, &rendered, file.width)?,
    ))
}

/// The scene the capture drew, with the editor state's overlay layer on top.
fn render_overlay(file: &OverlayFile) -> Result<Vec<u8>, String> {
    let mut graph = sg_script::build_graph(&file.script, sg_script::no_extra_ops)?;
    let snapshot_nodes = node_count(&file.script)?;
    let built_nodes = graph.nodes().count();
    if built_nodes != snapshot_nodes {
        if let Ok(output) = sg_script::run_graph_script(&file.script)
            && let Some(at) = output.find("\"error\":")
        {
            let end = output[at..].find('}').map_or(output.len(), |end| at + end);
            return Err(format!("the script failed: {}", &output[at..end]));
        }
        return Err(format!(
            "the script builds {built_nodes} nodes, the snapshot holds {snapshot_nodes}"
        ));
    }
    for (hash, encoded) in &file.images {
        graph
            .images
            .insert(JsString::from(hash.as_str()), decode_base64(encoded)?);
    }
    graph.document_color_space = file.document_color_space();

    let screen = file.screen_state();
    let (Ok(width), Ok(height)) = (i32::try_from(file.width), i32::try_from(file.height)) else {
        return Err("bad surface size".to_owned());
    };
    let mut state = SkiaState::new();
    state.use_document_color_space(Some(&graph.document_color_space));
    state.export_fonts_settled = true;
    state.connector_label_placeholder = file.connector_label_placeholder.clone();
    state.now_ms = file.now_ms;
    state.flashes = file
        .flashes
        .iter()
        .map(|flash| pairdraw_renderer::Flash {
            node_id: JsString::from(flash.node_id.as_str()),
            start_time: flash.start_time,
        })
        .collect();
    let row_bytes = file.width * 4;
    let mut pixels = vec![0u8; row_bytes * file.height];
    let info = ImageInfo::new(
        (width, height),
        ColorType::RGBA8888,
        AlphaType::Premul,
        ColorSpace::new_srgb(),
    );
    {
        let canvas = Canvas::from_raster_direct(&info, &mut pixels, Some(row_bytes), None)
            .ok_or("Skia could not make the raster canvas")?;
        let mut cache = LabelCache::new();
        render_overlays_layer(&mut state, &canvas, &graph, &screen, &mut cache);
    }
    if let Some(failure) = state.draw_failures.first() {
        return Err(format!(
            "node {} failed to draw: {}",
            failure.node_id, failure.message
        ));
    }
    Ok(pixels)
}

fn read_scene(path: &Path) -> Result<Scene, String> {
    let text = fs::read_to_string(path).map_err(|err| format!("{}: {err}", path.display()))?;
    serde_json::from_str(&text).map_err(|err| format!("{}: {err}", path.display()))
}

/// The scene's graph, its images, and its document colour space, rendered on the same Skia.
fn render(scene: &Scene) -> Result<Vec<u8>, String> {
    let mut graph = sg_script::build_graph(&scene.script, sg_script::no_extra_ops)?;
    let snapshot_nodes = node_count(&scene.script)?;
    let built_nodes = graph.nodes().count();
    if built_nodes != snapshot_nodes {
        return Err(format!(
            "the script builds {built_nodes} nodes, the snapshot holds {snapshot_nodes}"
        ));
    }
    for (hash, encoded) in &scene.images {
        graph
            .images
            .insert(JsString::from(hash.as_str()), decode_base64(encoded)?);
    }
    graph.document_color_space =
        JsString::from(scene.document_color_space.as_deref().unwrap_or("srgb"));
    let page_id = JsString::from(scene.page_id.as_str());

    let mut state = SkiaState::new();
    state.use_document_color_space(Some(&graph.document_color_space));
    state.supersampled_output = scene.supersampled_output;
    state.sticky_placeholder = scene.sticky_placeholder.clone();
    // The capture renders the raster export (`headlessRenderNodes` → `prepareForExport`), so its
    // fonts are resolved with the recorded provider responses and settled.
    state.export_fonts_settled = true;
    let node_ids = graph
        .node(&page_id)
        .and_then(|node| node.child_ids.value().cloned())
        .unwrap_or_default();
    state.resolve_fonts(&graph, &node_ids)?;

    let (Ok(width), Ok(height)) = (i32::try_from(scene.width), i32::try_from(scene.height)) else {
        return Err("bad surface size".to_owned());
    };
    let row_bytes = scene.width * 4;
    let mut pixels = vec![0u8; row_bytes * scene.height];
    let info = ImageInfo::new(
        (width, height),
        ColorType::RGBA8888,
        AlphaType::Premul,
        ColorSpace::new_srgb(),
    );
    {
        let canvas = Canvas::from_raster_direct(&info, &mut pixels, Some(row_bytes), None)
            .ok_or("Skia could not make the raster canvas")?;
        canvas.clear(skia_safe::Color::TRANSPARENT);
        canvas.concat(&sk_matrix(&scene.matrix));
        render_scene_to_canvas(&mut state, &canvas, &graph, &page_id);
    }
    if let Some(failure) = state.draw_failures.first() {
        return Err(format!(
            "node {} failed to draw: {}",
            failure.node_id, failure.message
        ));
    }
    Ok(pixels)
}

/// The node count the recorded snapshot holds, which the script must rebuild.
fn node_count(script: &str) -> Result<usize, String> {
    let parsed: serde_json::Value =
        serde_json::from_str(script).map_err(|err| format!("script: {err}"))?;
    let nodes = parsed
        .get(0)
        .and_then(|op| op.get("nodes"))
        .and_then(|nodes| nodes.as_array());
    match nodes {
        Some(nodes) => Ok(nodes.len()),
        None => Err("the script's first op holds no nodes".to_owned()),
    }
}

fn play(bytes: &[u8], width: usize, height: usize) -> Result<Vec<u8>, String> {
    let row = width * 4;
    let mut pixels = vec![0u8; row * height];
    let wide = i32::try_from(width).map_err(|err| err.to_string())?;
    let tall = i32::try_from(height).map_err(|err| err.to_string())?;
    // SAFETY: `pixels` holds `row * height` bytes, the size the shim draws into; the shim reads
    // `bytes` only during the call.
    let ok = unsafe {
        calib_play(
            bytes.as_ptr(),
            bytes.len(),
            wide,
            tall,
            pixels.as_mut_ptr(),
            row,
        )
    };
    if ok {
        Ok(pixels)
    } else {
        Err("Skia could not read or draw the picture".into())
    }
}

/// How a comparison reads: `exact`, or how many pixels differ, the largest difference on any
/// channel, and the box those pixels cover.
fn describe(source: &str, comparison: &Comparison) -> String {
    let mut text = format!(
        "{source} {} pixels differ, largest channel difference {}",
        comparison.differing, comparison.largest
    );
    if let Some((min_x, min_y, max_x, max_y)) = comparison.box_ {
        text.push_str(&format!(
            " in {}x{} at {min_x},{min_y}",
            max_x - min_x + 1,
            max_y - min_y + 1
        ));
    }
    text
}

/// Premultiplied RGBA, sRGB: how many pixels differ, the largest difference on any channel, and
/// the box that holds every differing pixel.
fn compare(reference: &[u8], rendered: &[u8], width: usize) -> Result<Comparison, String> {
    if reference.len() != rendered.len() {
        return Err(format!(
            "{} bytes against {}",
            reference.len(),
            rendered.len()
        ));
    }
    let (reference, _) = reference.as_chunks::<4>();
    let (rendered, _) = rendered.as_chunks::<4>();
    let mut differing = 0;
    let mut largest = 0;
    let mut box_: Option<(usize, usize, usize, usize)> = None;
    for (index, (left, right)) in reference.iter().zip(rendered.iter()).enumerate() {
        let mut pixel_differs = false;
        for channel in 0..4 {
            let difference = left[channel].abs_diff(right[channel]);
            if difference != 0 {
                pixel_differs = true;
                largest = largest.max(difference);
            }
        }
        if pixel_differs {
            differing += 1;
            let (x, y) = (index % width, index / width);
            box_ = Some(match box_ {
                None => (x, y, x, y),
                Some((min_x, min_y, max_x, max_y)) => {
                    (min_x.min(x), min_y.min(y), max_x.max(x), max_y.max(y))
                }
            });
        }
    }
    Ok(Comparison {
        differing,
        largest,
        box_,
    })
}

/// `js-base64`'s standard and URL alphabets, for the encoded images `capture.ts` writes.
pub(crate) fn decode_base64(text: &str) -> Result<Vec<u8>, String> {
    let mut out = Vec::with_capacity(text.len() / 4 * 3);
    let mut buffer = 0u32;
    let mut bits = 0u32;
    for byte in text.bytes() {
        let value = match byte {
            b'A'..=b'Z' => byte - b'A',
            b'a'..=b'z' => byte - b'a' + 26,
            b'0'..=b'9' => byte - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            b'=' | b'\n' | b'\r' | b' ' => continue,
            other => return Err(format!("bad base64 byte {other:#04x}")),
        };
        buffer = (buffer << 6) | u32::from(value);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((buffer >> bits) as u8);
            buffer &= (1 << bits) - 1;
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_decodes_padding_and_urls() {
        assert_eq!(decode_base64("aGVsbG8=").unwrap(), b"hello");
        assert_eq!(decode_base64("aGVsbG8").unwrap(), b"hello");
        assert_eq!(decode_base64("_-8=").unwrap(), vec![0xff, 0xef]);
        assert!(decode_base64("a$b").is_err());
    }

    #[test]
    fn a_differing_channel_counts_its_pixel_once() {
        let reference = [0u8, 0, 0, 0, 10, 10, 10, 10];
        let rendered = [0u8, 0, 0, 0, 12, 10, 7, 10];
        let comparison = compare(&reference, &rendered, 2).expect("the same length");
        assert_eq!(comparison.differing, 1);
        assert_eq!(comparison.largest, 3);
        assert_eq!(comparison.box_, Some((1, 0, 1, 0)));
    }

    #[test]
    fn equal_pixels_are_exact() {
        let pixels = [1u8, 2, 3, 4];
        let comparison = compare(&pixels, &pixels, 1).expect("the same length");
        assert_eq!(comparison.differing, 0);
        assert_eq!(comparison.largest, 0);
    }
}
