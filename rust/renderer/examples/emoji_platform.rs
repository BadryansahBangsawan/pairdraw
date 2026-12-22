//! ADR-049 proof: draws the list `rust/parity/render/emoji-platform/capture.ts` captured with the
//! renderer's `rasterize_platform_emoji` and compares each image with the TS one (ADR-040: every
//! channel of every pixel within 2). Exits 1 when any emoji is over, fails or differs in size.
//!
//! Usage, from the worktree root: cargo run --release --manifest-path rust/renderer/Cargo.toml
//! --example emoji_platform -- [capture-dir]

use std::path::PathBuf;
use std::process::ExitCode;

use pairdraw_renderer::text::emoji::raster::{EMOJI_IMAGE_SIZE, rasterize_platform_emoji};
use serde_json::Value;
use skia_safe::{AlphaType, ColorSpace, ColorType, Image, ImageInfo};

const SIZE: usize = EMOJI_IMAGE_SIZE as usize;

fn rgba(image: &Image) -> Result<Vec<u8>, String> {
    let info = ImageInfo::new(
        (image.width(), image.height()),
        ColorType::RGBA8888,
        AlphaType::Unpremul,
        Some(ColorSpace::new_srgb()),
    );
    let row = image.width() as usize * 4;
    let mut pixels = vec![0u8; row * image.height() as usize];
    if !image.read_pixels(
        &info,
        &mut pixels,
        row,
        (0, 0),
        skia_safe::image::CachingHint::Allow,
    ) {
        return Err("could not read the image".to_owned());
    }
    Ok(pixels)
}

/// Differing pixels, pixels over ADR-040 and the largest channel difference.
fn compare(a: &[u8], b: &[u8]) -> (usize, usize, u8) {
    let (mut differing, mut over, mut largest) = (0, 0, 0);
    for (a, b) in a.as_chunks::<4>().0.iter().zip(b.as_chunks::<4>().0) {
        let worst = a
            .iter()
            .zip(b)
            .map(|(a, b)| a.abs_diff(*b))
            .max()
            .unwrap_or(0);
        differing += usize::from(worst > 0);
        over += usize::from(worst > 2);
        largest = largest.max(worst);
    }
    (differing, over, largest)
}

/// The box of the pixels with any alpha, as `left,top..right,bottom` (inclusive).
fn ink(pixels: &[u8]) -> String {
    let mut bounds: Option<(usize, usize, usize, usize)> = None;
    for (index, pixel) in pixels.as_chunks::<4>().0.iter().enumerate() {
        if pixel[3] > 0 {
            let (x, y) = (index % SIZE, index / SIZE);
            let (left, top, right, bottom) = bounds.unwrap_or((x, y, x, y));
            bounds = Some((left.min(x), top.min(y), right.max(x), bottom.max(y)));
        }
    }
    bounds.map_or_else(
        || "blank".to_owned(),
        |(left, top, right, bottom)| format!("{left},{top}..{right},{bottom}"),
    )
}

fn run() -> Result<bool, String> {
    let directory = std::env::args().nth(1).map_or_else(
        || PathBuf::from("rust/target/render-parity/emoji-platform"),
        PathBuf::from,
    );
    let read = |name: &str| {
        std::fs::read(directory.join(name)).map_err(|error| format!("{name}: {error}"))
    };
    let info: Value =
        serde_json::from_slice(&read("cases.json")?).map_err(|error| error.to_string())?;
    let cases = info["cases"].as_array().ok_or("cases.json has no cases")?;
    println!(
        "TS: Chromium {} ({}), {}",
        info["browser"], info["channel"], info["platform"]
    );
    println!(
        "group\tcodepoints\tsize\tdiffering\tover-2\tlargest\tts-ink\trust-ink\tts-width\tresult"
    );
    let (mut within, mut exact) = (0, 0);
    for case in cases {
        let group = case["group"].as_str().ok_or("case without a group")?;
        let text = case["text"].as_str().ok_or("case without a text")?;
        let file = case["file"].as_str().ok_or("TS returned no image")?;
        let codepoints = text
            .chars()
            .map(|c| format!("{:X}", c as u32))
            .collect::<Vec<_>>()
            .join("_");
        let ts = read(file)?;
        let width = case["metrics"]["width"].as_f64().unwrap_or(f64::NAN);
        match rasterize_platform_emoji(text) {
            Ok(image) => {
                let rust = rgba(&image)?;
                std::fs::write(directory.join(file.replace(".ts.", ".rust.")), &rust)
                    .map_err(|error| error.to_string())?;
                if rust.len() != ts.len() {
                    println!(
                        "{group}\t{codepoints}\t{}x{} against {} bytes\tSIZE",
                        image.width(),
                        image.height(),
                        ts.len()
                    );
                    continue;
                }
                let (differing, over, largest) = compare(&ts, &rust);
                within += usize::from(largest <= 2);
                exact += usize::from(largest == 0);
                println!(
                    "{group}\t{codepoints}\t{}x{}\t{differing}\t{over}\t{largest}\t{}\t{}\t{width:.2}\t{}",
                    image.width(),
                    image.height(),
                    ink(&ts),
                    ink(&rust),
                    if largest <= 2 { "ok" } else { "OVER" }
                );
            }
            Err(error) => println!(
                "{group}\t{codepoints}\t-\t-\t-\t-\t{}\t-\t{width:.2}\tERROR {error}",
                ink(&ts)
            ),
        }
    }
    println!(
        "{within}/{} within ADR-040, {exact} byte-identical",
        cases.len()
    );
    Ok(within == cases.len())
}

fn main() -> ExitCode {
    match run() {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::from(2)
        }
    }
}
