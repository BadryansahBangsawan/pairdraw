//! Compares the Rust CLI's raster exports with the TypeScript CLI's reference PNGs
//! (`rust/parity/render/manifest.tsv`, ADR-040: each channel within 2 on every pixel).
//!
//!     png-parity <manifest.tsv> <export-dir>
//!
//! Each line prints `exact`, or the pixels that differ, the largest channel difference and the box
//! those pixels cover; the exit code is 0 only while every channel of every file is within 2.

use std::env;
use std::fs;
use std::path::Path;
use std::process::ExitCode;

use core_raster_export::{RgbaImage, decode_png};

/// ADR-040's bound: each channel of every pixel within this many levels.
const ADR040_MAX_CHANNEL_DIFF: u8 = 2;

struct Comparison {
    differing_pixels: u64,
    largest_diff: u8,
    over_bound: u64,
    box_: Option<(u32, u32, u32, u32)>,
}

fn compare(reference: &RgbaImage, export: &RgbaImage) -> Comparison {
    let mut result = Comparison {
        differing_pixels: 0,
        largest_diff: 0,
        over_bound: 0,
        box_: None,
    };
    let pixels =
        usize::try_from(u64::from(reference.width) * u64::from(reference.height)).unwrap_or(0);
    for pixel in 0..pixels {
        let at = pixel * 4;
        let Some(reference_pixel) = reference.data.get(at..at + 4) else {
            break;
        };
        let Some(export_pixel) = export.data.get(at..at + 4) else {
            break;
        };
        let mut pixel_diff = 0u8;
        for channel in 0..4 {
            let difference = reference_pixel[channel].abs_diff(export_pixel[channel]);
            pixel_diff = pixel_diff.max(difference);
            result.largest_diff = result.largest_diff.max(difference);
        }
        if pixel_diff == 0 {
            continue;
        }
        result.differing_pixels += 1;
        if pixel_diff > ADR040_MAX_CHANNEL_DIFF {
            result.over_bound += 1;
        }
        let x = u32::try_from(pixel % reference.width as usize).unwrap_or(0);
        let y = u32::try_from(pixel / reference.width as usize).unwrap_or(0);
        result.box_ = Some(match result.box_ {
            Some((x0, y0, x1, y1)) => (x0.min(x), y0.min(y), x1.max(x + 1), y1.max(y + 1)),
            None => (x, y, x + 1, y + 1),
        });
    }
    result
}

fn load(path: &Path) -> Result<RgbaImage, String> {
    let bytes = fs::read(path).map_err(|error| format!("{}: {error}", path.display()))?;
    decode_png(&bytes).map_err(|error| format!("{}: {error}", path.display()))
}

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    let (Some(manifest), Some(export_dir)) = (args.first(), args.get(1)) else {
        eprintln!("usage: png-parity <manifest.tsv> <export-dir>");
        return ExitCode::from(2);
    };
    let manifest = Path::new(manifest);
    let reference_root = manifest.parent().unwrap_or(Path::new("."));
    let text = match fs::read_to_string(manifest) {
        Ok(text) => text,
        Err(error) => {
            eprintln!("{}: {error}", manifest.display());
            return ExitCode::from(2);
        }
    };
    let mut files = 0;
    let mut exact = 0;
    let mut failed = 0;
    for line in text.lines().skip(1) {
        let fields: Vec<&str> = line.split('\t').collect();
        if fields.len() < 4 {
            eprintln!("bad manifest line: {line}");
            failed += 1;
            continue;
        }
        let (fixture, page, scale, file) = (fields[0], fields[1], fields[2], fields[3]);
        let name = Path::new(file)
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        let label = format!("{fixture} {page} @{scale}");
        files += 1;
        let reference = match load(&reference_root.join(file)) {
            Ok(image) => image,
            Err(error) => {
                println!("{label}: {error}");
                failed += 1;
                continue;
            }
        };
        let export = match load(&Path::new(export_dir).join(&name)) {
            Ok(image) => image,
            Err(error) => {
                println!("{label}: {error}");
                failed += 1;
                continue;
            }
        };
        if (reference.width, reference.height) != (export.width, export.height) {
            println!(
                "{label}: size {}×{} in the reference, {}×{} in the export",
                reference.width, reference.height, export.width, export.height
            );
            failed += 1;
            continue;
        }
        let comparison = compare(&reference, &export);
        if comparison.differing_pixels == 0 {
            exact += 1;
            println!("{label}: exact");
            continue;
        }
        let cover = comparison
            .box_
            .map_or(String::new(), |(x, y, right, bottom)| {
                format!(", {}x{} at {x},{y}", right - x, bottom - y)
            });
        println!(
            "{label}: {} pixels differ, largest channel difference {}{cover}, {} over {}",
            comparison.differing_pixels,
            comparison.largest_diff,
            comparison.over_bound,
            ADR040_MAX_CHANNEL_DIFF
        );
        if comparison.over_bound > 0 {
            failed += 1;
        }
    }
    println!("{exact}/{files} exports exact, {failed} over ADR-040");
    if failed == 0 {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}
