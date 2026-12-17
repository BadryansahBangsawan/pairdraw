//! Proves the colour-emoji fixtures of lane GAP1C (`rust/target/render-parity/gap1c`):
//!
//! 1. Replays each recorded emoji paragraph picture (`emoji/*.skp`) on Skia m158 and compares the
//!    unpremultiplied result with the image Rust's `rasterize_noto_emoji` builds: byte-identical.
//! 2. Replays each fixture picture with its embedded TS emoji images replaced by that m158 replay
//!    (built from the same unpremultiplied bytes) and compares it with the Rust renderer's pixels:
//!    byte-identical, where the unreplaced picture differs at the emoji edges.
//!
//!     gap1c-probe <gap1c-capture-dir>

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::process::ExitCode;

use core_font_host::{FontHost, NOTO_COLOR_EMOJI_FAMILY, bundled_faces};
use pairdraw_renderer::text::emoji::raster::rasterize_noto_emoji;
use pairdraw_renderer::{SkiaState, render_scene_to_canvas, sk_matrix};
use scene_graph::types::JsString;
use serde::Deserialize;
use skia_safe::image::CachingHint;
use skia_safe::{AlphaType, Canvas, ColorSpace, ColorType, ImageInfo};

unsafe extern "C" {
    fn gap1c_clear_replacements();
    fn gap1c_add_replacement(
        unpremul: *const u8,
        unpremul_len: usize,
        reference: *const u8,
        reference_len: usize,
    ) -> bool;
    fn gap1c_play_plain(
        data: *const u8,
        size: usize,
        width: i32,
        height: i32,
        pixels: *mut u8,
        row_bytes: usize,
    ) -> bool;
    fn gap1c_play_unpremul(
        data: *const u8,
        size: usize,
        width: i32,
        height: i32,
        pixels: *mut u8,
        row_bytes: usize,
    ) -> bool;
    fn gap1c_play_replaced(
        data: *const u8,
        size: usize,
        width: i32,
        height: i32,
        pixels: *mut u8,
        row_bytes: usize,
        substituted: *mut i32,
        ambiguous: *mut i32,
        worst: *mut i32,
    ) -> bool;
}

#[derive(Deserialize)]
struct Scene {
    #[serde(rename = "pageId")]
    page_id: String,
    width: usize,
    height: usize,
    matrix: [f64; 9],
    #[serde(rename = "supersampledOutput")]
    supersampled_output: Option<[f64; 9]>,
    #[serde(rename = "documentColorSpace")]
    document_color_space: Option<String>,
    images: BTreeMap<String, String>,
    script: String,
}

struct Stats {
    differing: usize,
    largest: u8,
}

fn compare(left: &[u8], right: &[u8]) -> Stats {
    let mut differing = 0;
    let mut largest = 0u8;
    for (l, r) in left
        .as_chunks::<4>()
        .0
        .iter()
        .zip(right.as_chunks::<4>().0.iter())
    {
        let mut differs = false;
        for channel in 0..4 {
            let difference = l[channel].abs_diff(r[channel]);
            if difference != 0 {
                differs = true;
                largest = largest.max(difference);
            }
        }
        if differs {
            differing += 1;
        }
    }
    Stats { differing, largest }
}

fn describe(stats: &Stats) -> String {
    if stats.differing == 0 {
        "exact".to_owned()
    } else {
        format!(
            "{} pixels differ, largest channel difference {}",
            stats.differing, stats.largest
        )
    }
}

/// The independent CanvasKit scalar unpremultiply rule (ADR-047), written here so the proof
/// never shares the implementation under test.
fn unpremultiply_rule(pixels: &mut [u8]) {
    const INV_255: f32 = 1.0 / 255.0;
    for pixel in pixels.as_chunks_mut::<4>().0 {
        let alpha = pixel[3];
        if alpha == 255 {
            continue;
        }
        if alpha == 0 {
            pixel[0] = 0;
            pixel[1] = 0;
            pixel[2] = 0;
            continue;
        }
        let alpha_f = f32::from(alpha) * INV_255;
        let inverse = 1.0 / alpha_f;
        for channel in &mut pixel[0..3] {
            let value = (f32::from(*channel) * INV_255 * inverse * 255.0).clamp(0.0, 255.0);
            *channel = (value + 0.5) as u8;
        }
    }
}

/// Replays a picture on the surface CanvasKit's `MakeSurface(160, 160)` makes: RGBA8888,
/// unpremultiplied, sRGB.
fn play_unpremul(bytes: &[u8], width: usize, height: usize) -> Result<Vec<u8>, String> {
    let row = width * 4;
    let mut pixels = vec![0u8; row * height];
    let (wide, tall) = (
        i32::try_from(width).map_err(|error| error.to_string())?,
        i32::try_from(height).map_err(|error| error.to_string())?,
    );
    // SAFETY: `pixels` holds `row * height` bytes, the size the shim draws into; it reads `bytes`
    // only during the call.
    let ok = unsafe {
        gap1c_play_unpremul(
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
        Err("Skia could not draw the picture on an unpremultiplied surface".to_owned())
    }
}

fn play_plain(bytes: &[u8], width: usize, height: usize) -> Result<Vec<u8>, String> {
    let row = width * 4;
    let mut pixels = vec![0u8; row * height];
    let (wide, tall) = (
        i32::try_from(width).map_err(|error| error.to_string())?,
        i32::try_from(height).map_err(|error| error.to_string())?,
    );
    // SAFETY: `pixels` holds `row * height` bytes, the size the shim draws into; it reads `bytes`
    // only during the call.
    let ok = unsafe {
        gap1c_play_plain(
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
        Err("Skia could not read or draw the picture".to_owned())
    }
}

fn play_replaced(
    bytes: &[u8],
    width: usize,
    height: usize,
) -> Result<(Vec<u8>, i32, i32, i32), String> {
    let row = width * 4;
    let mut pixels = vec![0u8; row * height];
    let (wide, tall) = (
        i32::try_from(width).map_err(|error| error.to_string())?,
        i32::try_from(height).map_err(|error| error.to_string())?,
    );
    let mut substituted = 0;
    let mut ambiguous = 0;
    let mut worst = 0;
    // SAFETY: `pixels` holds `row * height` bytes, the size the shim draws into; it reads `bytes`
    // only during the call; the three counters are separate locals written once by the shim.
    let ok = unsafe {
        gap1c_play_replaced(
            bytes.as_ptr(),
            bytes.len(),
            wide,
            tall,
            pixels.as_mut_ptr(),
            row,
            &mut substituted,
            &mut ambiguous,
            &mut worst,
        )
    };
    if ok {
        Ok((pixels, substituted, ambiguous, worst))
    } else {
        Err("Skia could not read or draw the picture".to_owned())
    }
}

fn read_rgba_unpremul(
    image: &skia_safe::Image,
    width: i32,
    height: i32,
) -> Result<Vec<u8>, String> {
    let info = ImageInfo::new(
        (width, height),
        ColorType::RGBA8888,
        AlphaType::Unpremul,
        Some(ColorSpace::new_srgb()),
    );
    let mut pixels = vec![0u8; (width * height * 4) as usize];
    if !image.read_pixels(
        &info,
        &mut pixels,
        (width * 4) as usize,
        (0, 0),
        CachingHint::Allow,
    ) {
        return Err("could not read the emoji image pixels".to_owned());
    }
    Ok(pixels)
}

/// The font host a capture's render draws with: the bundled faces plus the recorded Noto Color
/// Emoji face the TS capture drew with (the committed full TTF, ADR-043).
fn probe_host() -> Result<FontHost, String> {
    let root =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../parity/fonts/responses");
    let noto = fs::read(root.join("fonts/NotoColorEmoji-Regular.ttf"))
        .map_err(|error| format!("the recorded Noto Color Emoji file did not load: {error}"))?;
    let mut host = FontHost::new()?;
    for face in bundled_faces() {
        let _ = host.load_bundled(face.family, face.style)?;
    }
    host.register_font_file(NOTO_COLOR_EMOJI_FAMILY, "Regular", &noto)?;
    Ok(host)
}

fn render_scene(scene: &Scene) -> Result<Vec<u8>, String> {
    let mut graph = sg_script::build_graph(&scene.script, sg_script::no_extra_ops)?;
    for (hash, encoded) in &scene.images {
        graph
            .images
            .insert(JsString::from(hash.as_str()), decode_base64(encoded)?);
    }
    graph.document_color_space =
        JsString::from(scene.document_color_space.as_deref().unwrap_or("srgb"));

    pairdraw_renderer::configure_recorded_web_fonts(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../parity/fonts/responses"),
    )?;
    let page_id = JsString::from(scene.page_id.as_str());
    let node_ids = graph
        .node(&page_id)
        .and_then(|node| node.child_ids.value().cloned())
        .unwrap_or_default();
    let mut state = SkiaState::new();
    state.use_document_color_space(Some(&graph.document_color_space));
    state.supersampled_output = scene.supersampled_output;
    state.export_fonts_settled = true;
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

fn decode_base64(text: &str) -> Result<Vec<u8>, String> {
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

fn prove_emoji(dir: &Path, failed: &mut bool) -> Result<(), String> {
    let emoji_dir = dir.join("emoji");
    let manifest = fs::read_to_string(emoji_dir.join("manifest.tsv"))
        .map_err(|error| format!("emoji/manifest.tsv: {error}"))?;
    let host = probe_host()?;
    let faces = host.faces();
    let mut count = 0usize;
    for line in manifest.lines().filter(|line| !line.is_empty()) {
        let fields: Vec<&str> = line.split('\t').collect();
        let [key, text, ..] = fields[..] else {
            return Err(format!("bad emoji manifest line: {line}"));
        };
        let skp = fs::read(emoji_dir.join(format!("{key}.skp")))
            .map_err(|error| format!("{key}.skp: {error}"))?;
        let ts_premul = fs::read(emoji_dir.join(format!("{key}.rgba")))
            .map_err(|error| format!("{key}.rgba: {error}"))?;
        if ts_premul.len() != 160 * 160 * 4 {
            return Err(format!("{key}.rgba: {} bytes", ts_premul.len()));
        }
        let played_premul = play_plain(&skp, 160, 160)?;
        let played_unpremul = play_unpremul(&skp, 160, 160)?;
        let mut ts_unpremul = ts_premul.clone();
        // The probe's own scalar rule, deliberately not `core_raster_export`'s.
        unpremultiply_rule(&mut ts_unpremul);

        let image = rasterize_noto_emoji(faces, text)
            .ok_or_else(|| format!("{key}: Rust rasterize_noto_emoji returned none"))?;
        let rust_unpremul = read_rgba_unpremul(&image, 160, 160)?;

        let replay_vs_rust = compare(&played_unpremul, &rust_unpremul);
        let engine_premul = compare(&played_premul, &ts_premul);
        let engine_unpremul = compare(&played_unpremul, &ts_unpremul);
        println!(
            "{key} {text}: m158 unpremul replay vs Rust raster {}; CanvasKit vs m158 premul {}; unpremul {}",
            describe(&replay_vs_rust),
            describe(&engine_premul),
            describe(&engine_unpremul)
        );
        if replay_vs_rust.differing != 0 {
            *failed = true;
        }
        let ok = unsafe {
            gap1c_add_replacement(
                played_unpremul.as_ptr(),
                played_unpremul.len(),
                ts_premul.as_ptr(),
                ts_premul.len(),
            )
        };
        if !ok {
            return Err(format!("{key}: could not register the replacement image"));
        }
        count += 1;
    }
    if count == 0 {
        return Err("no emoji rasters recorded".to_owned());
    }
    Ok(())
}

fn prove_fixtures(dir: &Path, failed: &mut bool) -> Result<(), String> {
    let manifest = fs::read_to_string(dir.join("manifest.tsv"))
        .map_err(|error| format!("manifest.tsv: {error}"))?;
    let mut substituted_any = false;
    for line in manifest.lines().filter(|line| !line.is_empty()) {
        let fields: Vec<&str> = line.split('\t').collect();
        let [name, _class, ..] = fields[..] else {
            return Err(format!("bad manifest line: {line}"));
        };
        let scene_text = fs::read_to_string(dir.join(format!("{name}.scene.json")))
            .map_err(|error| format!("{name}.scene.json: {error}"))?;
        let scene: Scene =
            serde_json::from_str(&scene_text).map_err(|error| format!("{name}: {error}"))?;
        let skp = fs::read(dir.join(format!("{name}.skp")))
            .map_err(|error| format!("{name}.skp: {error}"))?;
        let rendered = render_scene(&scene)?;
        let original = play_plain(&skp, scene.width, scene.height)?;
        let before = compare(&original, &rendered);
        let (replaced, substituted, ambiguous, worst) =
            play_replaced(&skp, scene.width, scene.height)?;
        let after = compare(&replaced, &rendered);
        println!(
            "{name}: played picture before replacement {}; after replacement {} \
             (substituted {substituted}, ambiguous {ambiguous}, match worst {worst})",
            describe(&before),
            describe(&after)
        );
        if substituted > 0 {
            substituted_any = true;
        }
        if after.differing != 0 || ambiguous != 0 || worst != 0 {
            *failed = true;
        }
    }
    if !substituted_any {
        return Err("no fixture embedded an emoji image to substitute".to_owned());
    }
    Ok(())
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().collect();
    let Some(dir) = args.get(1) else {
        eprintln!("usage: gap1c-probe <gap1c-capture-dir>");
        return ExitCode::from(2);
    };
    let dir = Path::new(dir);
    let mut failed = false;
    // SAFETY: the shim's replacement table is only read and written on this thread.
    unsafe { gap1c_clear_replacements() };
    if let Err(error) = prove_emoji(dir, &mut failed) {
        eprintln!("{error}");
        return ExitCode::FAILURE;
    }
    if let Err(error) = prove_fixtures(dir, &mut failed) {
        eprintln!("{error}");
        return ExitCode::FAILURE;
    }
    if failed {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}
